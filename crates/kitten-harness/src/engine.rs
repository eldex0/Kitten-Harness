//! Local Kitten executable and training support. No shell is used.
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{self, Receiver},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

pub const STAGES: [(&str, &str); 4] = [
    ("mixed", "Mixte"),
    ("pretrain", "Préentraînement"),
    ("fim", "Remplissage de code"),
    ("instruct", "Instructions"),
];

#[derive(Clone, Debug, Deserialize)]
pub struct Settings {
    pub seq: usize,
    pub batch: usize,
    pub lr: f64,
    pub stage: String,
    pub seed: u64,
    #[serde(default)]
    pub documents: bool,
    model: serde_json::Value,
}
#[derive(Clone, Debug, Deserialize)]
pub struct State {
    pub step: usize,
    pub settings: Settings,
    pub corpus_hash: String,
    #[serde(default)]
    pub tokenizer: kitten_tokenizer::Tokenizer,
}
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub dir: PathBuf,
    pub state: State,
    pub resumable: bool,
}
impl Snapshot {
    pub fn context(&self) -> usize {
        self.state.settings.model["context"].as_u64().unwrap_or(0) as usize
    }
    pub fn session(&self) -> &Path {
        if self
            .dir
            .file_name()
            .is_some_and(|s| s.to_string_lossy().starts_with("step-"))
        {
            self.dir.parent().unwrap_or(&self.dir)
        } else {
            &self.dir
        }
    }
    pub fn name(&self) -> String {
        filename(self.session())
    }
    pub fn title(&self) -> String {
        format!(
            "{}  ·  {} pas",
            session_label(&self.name()),
            self.state.step
        )
    }
}
pub fn session_label(name: &str) -> String {
    match name
        .strip_prefix("studio-")
        .and_then(|id| id.parse::<u64>().ok())
    {
        Some(stamp) => format!("Session {:06}", stamp % 1_000_000),
        None => name.to_owned(),
    }
}

pub fn filename(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}

pub fn root() -> Result<PathBuf> {
    let exe = env::current_exe()?;
    for dir in exe.ancestors().skip(1) {
        if dir.join("configs/mini.json").is_file() && dir.join("data").is_dir() {
            return Ok(dir.to_owned());
        }
    }
    bail!("Placez Kitten Harness dans le dossier du projet contenant configs et data.")
}
pub fn cli(root: &Path) -> PathBuf {
    let name = if cfg!(windows) {
        "kitten.exe"
    } else {
        "kitten"
    };
    let beside = root.join(name);
    if beside.is_file() {
        beside
    } else {
        root.join("target/release").join(name)
    }
}

pub fn command(root: &Path, cuda: bool) -> Result<Command> {
    let exe = cli(root);
    ensure!(
        exe.is_file(),
        "Moteur introuvable. Compilez kitten-cli en mode release."
    );
    let mut cmd = Command::new(exe);
    cmd.current_dir(root);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    if cuda {
        cmd.arg("--cuda");
        let toolkit = root.join("target/cuda");
        if toolkit.join("include").is_dir() {
            let paths = env::var_os("PATH").unwrap_or_default();
            let bins = [toolkit.join("bin/x64"), toolkit.join("bin")];
            cmd.env("CUDA_PATH", toolkit).env(
                "PATH",
                env::join_paths(bins.into_iter().chain(env::split_paths(&paths)))?,
            );
        }
    }
    Ok(cmd)
}

pub struct Reply {
    pub text: String,
    pub detail: String,
}
pub fn execute(mut cmd: Command) -> Receiver<Result<Reply>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let result = cmd.output().context("Démarrage du moteur").and_then(|o| {
            if !o.status.success() {
                let error = String::from_utf8_lossy(&o.stderr);
                bail!(
                    "Kitten ({}) · {}",
                    o.status,
                    error.trim().chars().take(500).collect::<String>()
                );
            }
            Ok(Reply {
                text: String::from_utf8_lossy(&o.stdout)
                    .trim_end_matches(['\r', '\n'])
                    .to_string(),
                detail: String::from_utf8_lossy(&o.stderr).trim().to_owned(),
            })
        });
        let _ = tx.send(result);
    });
    rx
}

fn entries(dir: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|d| d.path())
}

pub fn snapshots(root: &Path) -> Vec<Snapshot> {
    let Ok(mini) = crate::storage::read_bounded(&root.join("configs/mini.json"), 64 * 1024)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .context("Mini")
    else {
        return vec![];
    };
    let mut out = Vec::new();
    for session in entries(&root.join("runs")).filter(|p| p.is_dir()) {
        for dir in entries(&session).chain([session.clone()]) {
            if filename(&dir).starts_with('.') || !dir.join("model.safetensors").is_file() {
                continue;
            }
            let Ok(bytes) = crate::storage::read_bounded(&dir.join("state.json"), 2 * 1024 * 1024)
            else {
                continue;
            };
            let Ok(state) = serde_json::from_slice::<State>(&bytes) else {
                continue;
            };
            if state.settings.model != mini
                || !STAGES.iter().any(|(s, _)| *s == state.settings.stage)
            {
                continue;
            }
            let resumable = dir.join("network.bin").is_file() && dir.join("adam.bin").is_file();
            out.push(Snapshot {
                dir,
                state,
                resumable,
            });
        }
    }
    out.sort_by_cached_key(|s| {
        std::cmp::Reverse(
            s.dir
                .join("state.json")
                .metadata()
                .and_then(|m| m.modified())
                .ok(),
        )
    });
    out
}
pub fn datasets(root: &Path) -> Vec<PathBuf> {
    let mut files: Vec<_> = entries(&root.join("data"))
        .filter(|p| p.extension().is_some_and(|s| s == "jsonl") && p.is_file())
        .collect();
    files.sort();
    files
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    New,
    Resume,
    Adapt,
}
#[derive(Clone)]
pub struct Plan {
    pub data: PathBuf,
    pub steps: usize,
    pub every: usize,
    pub seq: usize,
    pub batch: usize,
    pub lr: f64,
    pub stage: usize,
    pub documents: bool,
    pub seed: u64,
    pub mode: Mode,
    pub source: Option<Snapshot>,
}
impl Plan {
    pub fn new(root: &Path) -> Self {
        Self {
            data: root.join("data/demo.jsonl"),
            steps: 400,
            every: 100,
            seq: 48,
            batch: 2,
            lr: 0.003,
            stage: 0,
            documents: false,
            seed: 42,
            mode: Mode::New,
            source: None,
        }
    }
    pub fn use_snapshot(&mut self, root: &Path, s: Snapshot, mode: Mode) {
        let settings = &s.state.settings;
        self.batch = settings.batch;
        self.seq = settings.seq;
        self.documents = settings.documents;
        self.lr = settings.lr;
        self.seed = settings.seed;
        self.stage = STAGES
            .iter()
            .position(|(id, _)| *id == settings.stage)
            .unwrap_or_default();
        self.mode = mode;
        if mode == Mode::Resume {
            let custom = crate::storage::read_bounded(&s.session().join("corpus.path"), 64 * 1024)
                .ok()
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .map(|s| root.join(s));
            if let Some(path) = datasets(root)
                .into_iter()
                .chain(custom)
                .chain([self.data.clone()])
                .find(|p| {
                    crate::storage::read_bounded(p, 16 * 1024 * 1024)
                        .is_ok_and(|b| format!("{:x}", Sha256::digest(&b)) == s.state.corpus_hash)
                })
            {
                self.data = path;
            }
        }
        self.source = Some(s);
    }
    pub fn start(&self) -> usize {
        if self.mode == Mode::Resume {
            self.source.as_ref().map_or(0, |s| s.state.step)
        } else {
            0
        }
    }
    pub fn prepare(&self, root: &Path, cuda: bool) -> Result<(Command, PathBuf)> {
        ensure!(
            self.data.is_file() && self.data.extension().is_some_and(|e| e == "jsonl"),
            "Choisissez un fichier de données JSONL."
        );
        ensure!(
            (1..=1_000_000).contains(&self.steps) && self.every > 0 && self.every <= 1_000_000,
            "Nombre de pas ou fréquence invalide."
        );
        ensure!(
            self.lr.is_finite() && self.lr > 0. && self.lr <= 1. && self.stage < STAGES.len(),
            "Réglages invalides."
        );
        ensure!(
            !self.documents || self.batch == 1,
            "Un document par fenêtre nécessite un lot de 1."
        );
        let mut cmd = command(root, cuda)?;
        let end = self
            .start()
            .checked_add(self.steps)
            .context("Trop de pas")?;
        cmd.arg("train").arg("--data").arg(&self.data).args([
            "--steps",
            &end.to_string(),
            "--save-every",
            &self.every.to_string(),
            "--lr",
            &self.lr.to_string(),
            "--seq",
            &self.seq.to_string(),
            "--seed",
            &self.seed.to_string(),
            "--stage",
            STAGES[self.stage].0,
            "--batch",
            &self.batch.to_string(),
        ]);
        if self.documents {
            cmd.arg("--documents");
        }
        if self.mode != Mode::New {
            let s = self
                .source
                .as_ref()
                .context("Choisissez une sauvegarde dans Modèles.")?;
            ensure!(s.resumable, "Cette sauvegarde est réservée à l’inférence.");
            cmd.arg(if self.mode == Mode::Resume {
                "--resume"
            } else {
                "--init-from"
            })
            .arg(&s.dir);
        }
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
        let dir = root.join("runs").join(format!("studio-{stamp}"));
        fs::create_dir_all(root.join("runs"))?;
        fs::create_dir(&dir)?;
        fs::write(
            dir.join("corpus.path"),
            self.data
                .strip_prefix(root)
                .unwrap_or(&self.data)
                .to_string_lossy()
                .as_bytes(),
        )?;
        cmd.arg("--out")
            .arg(&dir)
            .arg("--stop-file")
            .arg(dir.join("STOP"));
        Ok((cmd, dir))
    }
}

#[derive(Default, Clone, Copy, Deserialize, Debug)]
pub struct Metric {
    pub step: usize,
    pub loss: f64,
    pub validation_loss: Option<f64>,
    pub tokens_per_s: f64,
    pub elapsed_s: f64,
}
#[derive(Default)]
pub struct Trace {
    pub session: PathBuf,
    pub points: Vec<Metric>,
    offset: u64,
}
impl Trace {
    pub fn open(dir: PathBuf) -> Self {
        let mut trace = Self {
            session: dir,
            ..Default::default()
        };
        trace.read();
        trace
    }
    pub fn read(&mut self) {
        let Ok(file) = fs::File::open(self.session.join("metrics.jsonl")) else {
            return;
        };
        let mut file = BufReader::new(file);
        if file.seek(SeekFrom::Start(self.offset)).is_err() {
            return;
        }
        const MAX_LINE: u64 = 64 * 1024;
        let mut line = Vec::new();
        loop {
            line.clear();
            let Ok(n) = (&mut file).take(MAX_LINE).read_until(b'\n', &mut line) else {
                break;
            };
            if n == 0 {
                break;
            }
            if !line.ends_with(b"\n") {
                if n as u64 == MAX_LINE
                    && let Ok(skipped) = file.skip_until(b'\n')
                {
                    self.offset += (n + skipped) as u64;
                    continue;
                }
                break;
            }
            self.offset += n as u64;
            if let Ok(sample) = serde_json::from_slice::<Metric>(&line) {
                self.points.push(sample);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_line_is_not_lost() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("metrics.jsonl");
        let row = r#"{"step":3,"loss":1.0,"tokens_per_s":10.0,"elapsed_s":0.3}"#;
        fs::write(&path, row).unwrap();
        let mut trace = Trace::open(dir.path().to_owned());
        assert!(trace.points.is_empty());
        fs::write(path, format!("{row}\n")).unwrap();
        trace.read();
        trace.read();
        assert_eq!(trace.points.len(), 1);
    }
    #[test]
    fn creates_independent_runs() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("data")).unwrap();
        fs::write(root.join("data/demo.jsonl"), "{}").unwrap();
        fs::write(
            root.join(if cfg!(windows) {
                "kitten.exe"
            } else {
                "kitten"
            }),
            [],
        )
        .unwrap();
        let mut p = Plan::new(root);
        let (cmd, out) = p.prepare(root, false).unwrap();
        assert!(out.starts_with(root.join("runs")));
        assert_eq!(
            PathBuf::from(fs::read_to_string(out.join("corpus.path")).unwrap()),
            Path::new("data").join("demo.jsonl")
        );
        assert!(cmd.get_args().any(|arg| arg == "--stop-file"));
        p.mode = Mode::Resume;
        assert!(p.prepare(root, false).is_err());
    }
}
