//! Import a GGUF into the Ollama instance on this PC.
use anyhow::{Context as _, Result, ensure};
use reqwest::{
    blocking::{Body, Client},
    redirect,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::OpenOptions,
    io::{Read, Seek, SeekFrom},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Duration,
};

const OLLAMA_ORIGIN: &str = "http://127.0.0.1:11434";

#[derive(Debug)]
pub struct ImportedModel {
    pub id: String,
    pub name: String,
}

#[derive(Default)]
pub struct Import {
    pending: Option<Receiver<Result<ImportedModel>>>,
}

impl Import {
    pub fn running(&self) -> bool {
        self.pending.is_some()
    }

    pub fn start(&mut self, file: PathBuf) -> Result<()> {
        ensure!(!self.running(), "Une importation est déjà en cours.");
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("import-gguf".into())
            .spawn(move || {
                let _ = tx.send(import(OLLAMA_ORIGIN, &file));
            })?;
        self.pending = Some(rx);
        Ok(())
    }

    pub fn poll(&mut self, ctx: &eframe::egui::Context) -> Option<Result<ImportedModel>> {
        match self.pending.as_ref()?.try_recv() {
            Ok(result) => {
                self.pending = None;
                Some(result)
            }
            Err(TryRecvError::Disconnected) => {
                self.pending = None;
                Some(Err(anyhow::anyhow!("Importation interrompue.")))
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(150));
                None
            }
        }
    }
}

fn import(origin: &str, path: &Path) -> Result<ImportedModel> {
    ensure!(
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("gguf")),
        "Sélectionnez un fichier .gguf."
    );
    let stem = path
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("Modèle local");
    ensure!(
        !stem
            .rsplit_once("-of-")
            .is_some_and(|(_, total)| total.parse::<u32>().is_ok_and(|n| n > 1)),
        "Chargez les GGUF en plusieurs parties dans Ollama ou LM Studio, puis détectez le modèle."
    );
    // Share reads only while hashing and uploading this same file.
    let mut file = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(path)
        .context("Impossible d’ouvrir le fichier GGUF")?;
    let metadata = file.metadata()?;
    ensure!(
        metadata.is_file() && metadata.len() >= 24,
        "Le fichier GGUF est incomplet."
    );
    let mut magic = [0; 4];
    file.read_exact(&mut magic)?;
    ensure!(
        &magic == b"GGUF",
        "Le fichier n’a pas un en-tête GGUF valide."
    );
    let client = Client::builder()
        .no_proxy()
        .redirect(redirect::Policy::none())
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(30 * 60))
        .build()?;
    let version = client
        .get(format!("{origin}/api/version"))
        .timeout(Duration::from_secs(4))
        .send()
        .context("Démarrez Ollama sur ce PC puis relancez l’importation")?;
    ensure!(
        version.status().is_success(),
        "Ollama ne répond pas sur son port local habituel."
    );
    file.seek(SeekFrom::Start(0))?;
    let mut hash = Sha256::new();
    let mut bytes = vec![0; 256 * 1024];
    loop {
        let n = file.read(&mut bytes)?;
        if n == 0 {
            break;
        }
        hash.update(&bytes[..n]);
    }
    let digest = format!("sha256:{:x}", hash.finalize());
    let blob = format!("{origin}/api/blobs/{digest}");
    let status = client.head(&blob).send()?.status();
    if status.as_u16() == 404 {
        file.seek(SeekFrom::Start(0))?;
        let status = client
            .post(&blob)
            .body(Body::sized(file, metadata.len()))
            .send()?
            .status();
        ensure!(
            status.is_success(),
            "Ollama a refusé la copie du fichier (HTTP {}). Vérifiez l’espace disque.",
            status.as_u16()
        );
    } else {
        ensure!(
            status.is_success(),
            "Ollama a refusé la vérification du fichier (HTTP {}).",
            status.as_u16()
        );
    }

    let id = format!("harness-local-{}", uuid::Uuid::new_v4().simple());
    let mut request = client
        .post(format!("{origin}/api/create"))
        .json(&json!({"model":id,"files":{"model.gguf":digest},"stream":false}))
        .send()
        .context("Ollama n’a pas terminé la création du modèle")?;
    ensure!(
        request.status().is_success(),
        "Ollama a refusé la création (HTTP {}). Vérifiez la compatibilité du modèle.",
        request.status().as_u16()
    );
    let mut reply = Vec::new();
    request.by_ref().take(64 * 1024).read_to_end(&mut reply)?;
    let value: Value = serde_json::from_slice(&reply).context("Réponse Ollama invalide")?;
    ensure!(
        value["status"] == "success",
        "Ollama n’a pas confirmé la création du modèle."
    );
    let name = stem
        .trim()
        .chars()
        .filter(|ch| !ch.is_control())
        .take(48)
        .collect::<String>();
    Ok(ImportedModel { id, name })
}

#[test]
fn import_uploads_only_the_selected_gguf_and_registers_a_local_model() {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("Modèle test.gguf");
    let bytes = [b"GGUF".as_slice(), &[0u8; 20]].concat();
    std::fs::write(&path, &bytes).unwrap();
    let digest = format!("sha256:{:x}", Sha256::digest(&bytes));
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", socket.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let payloads = [
            (
                "GET /api/version".to_owned(),
                "200 OK",
                r#"{"version":"test"}"#,
            ),
            (format!("HEAD /api/blobs/{digest}"), "404 Not Found", ""),
            (format!("POST /api/blobs/{digest}"), "201 Created", ""),
            (
                "POST /api/create".to_owned(),
                "200 OK",
                r#"{"status":"success"}"#,
            ),
        ];
        let mut model = None;
        for (index, (request, status, body)) in payloads.into_iter().enumerate() {
            let (mut client, _) = socket.accept().unwrap();
            client
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(&client);
            let mut line = String::new();
            assert_ne!(reader.read_line(&mut line).unwrap(), 0);
            assert!(line.starts_with(&request), "{line}");
            let mut size = 0;
            loop {
                line.clear();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    size = value.trim().parse().unwrap();
                }
            }
            let mut incoming = vec![0; size];
            reader.read_exact(&mut incoming).unwrap();
            if index == 2 {
                assert_eq!(incoming, bytes);
            }
            if index == 3 {
                let data: Value = serde_json::from_slice(&incoming).unwrap();
                assert_eq!(data["files"]["model.gguf"], digest);
                model = Some(data["model"].as_str().unwrap().to_owned());
            }
            write!(
                client,
                "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
        model.unwrap()
    });
    let result = import(&origin, &path).unwrap();
    assert_eq!(result.id, server.join().unwrap());
    assert_eq!(result.name, "Modèle test");
    assert!(result.id.starts_with("harness-local-"));
    std::fs::write(&path, [0; 24]).unwrap();
    assert!(
        import(&origin, &path)
            .unwrap_err()
            .to_string()
            .contains("en-tête GGUF")
    );
}
