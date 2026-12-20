use super::*;
use anyhow::{Context as _, Result, ensure};
use kitten_datasets::{Corpus, Split};
use std::{path::Path, sync::mpsc};

#[derive(Default)]
pub struct TrainingTools {
    preview: Option<Preview>,
}
struct Preview {
    name: String,
    rx: Receiver<Result<Corpus>>,
    result: Option<Result<Corpus>>,
}

fn split_name(s: Split) -> &'static str {
    match s {
        Split::Train => "Entraînement",
        Split::Validation => "Validation",
        Split::Test => "Test",
    }
}
impl TrainingTools {
    pub fn preview(&mut self, path: PathBuf) {
        let (tx, rx) = mpsc::channel();
        self.preview = Some(Preview {
            name: filename(&path),
            rx,
            result: None,
        });
        std::thread::spawn(move || {
            let _ = tx.send(Corpus::read(&path));
        });
    }
    pub fn preview_window(&mut self, ctx: &Context) {
        let Some(preview) = &mut self.preview else {
            return;
        };
        if preview.result.is_none() {
            match preview.rx.try_recv() {
                Ok(r) => preview.result = Some(r),
                Err(TryRecvError::Disconnected) => {
                    preview.result = Some(Err(anyhow::anyhow!("Lecture interrompue.")))
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            }
        }
        let mut open = true;
        Window::new(tr("Aperçu du corpus"))
            .open(&mut open)
            .default_width(620.)
            .default_height(440.)
            .vscroll(true)
            .show(ctx, |ui| {
                let p = colors(ui);
                ui.label(bold(&preview.name, 16.));
                match &preview.result {
                    None => {
                        ui.spinner();
                    }
                    Some(Err(e)) => {
                        ui.label(muted(format!("Corpus invalide. {e:#}")).color(p.orange));
                    }
                    Some(Ok(c)) => {
                        ui.horizontal_wrapped(|ui| {
                            for s in [Split::Train, Split::Validation, Split::Test] {
                                badge(
                                    ui,
                                    &format!(
                                        "{} · {}",
                                        split_name(s),
                                        count(c.partition(s).count())
                                    ),
                                    p.mint,
                                );
                            }
                        });
                        ui.label(muted(format!(
                            "{} premiers exemples sur {} · {} doublon(s) ignoré(s)",
                            c.samples.len().min(10),
                            count(c.samples.len()),
                            c.duplicates
                        )));
                        for (n, s) in c.samples.iter().take(10).enumerate() {
                            ui.separator();
                            ui.label(
                                bold(
                                    format!(
                                        "{} · {} · {} · {}",
                                        n + 1,
                                        split_name(s.split),
                                        s.source,
                                        s.license
                                    ),
                                    13.,
                                )
                                .color(p.accent_bright),
                            );
                            if let Some(q) = &s.instruction {
                                ui.label(bold("Instruction", 13.));
                                ui.add(Label::new(q).wrap());
                            }
                            ui.label(bold(
                                if s.instruction.is_some() {
                                    "Réponse"
                                } else {
                                    "Texte"
                                },
                                13.,
                            ));
                            ui.add(Label::new(RichText::new(&s.text).monospace()).wrap());
                        }
                    }
                }
            });
        if !open {
            self.preview = None;
        }
    }
}

impl Harness {
    pub(super) fn check_training(&mut self, launch: bool) {
        if self.job.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let root = self.root.clone();
        let plan = self.plan.clone();
        let cuda = self.prefs.cuda;
        let checkpoint = self
            .models
            .iter()
            .find(|m| m.name() == "dialogue-fr")
            .or(self.models.first())
            .map(|m| m.dir.clone());
        self.notice = None;
        self.job = Some(Job {
            task: Task::Check { launch },
            rx,
        });
        std::thread::spawn(move || {
            let _ = tx.send(preflight(&root, &plan, cuda, checkpoint.as_deref()));
        });
    }
}

fn preflight(root: &Path, plan: &Plan, cuda: bool, checkpoint: Option<&Path>) -> Result<Reply> {
    let mut cmd = command(root, cuda)?;
    ensure!(
        plan.data.is_file() && plan.data.extension().is_some_and(|e| e == "jsonl"),
        "Choisissez un fichier .jsonl lisible."
    );
    let corpus = Corpus::read(&plan.data).context("Corrigez le corpus JSONL avant de démarrer")?;
    if plan.mode == Mode::Resume {
        ensure!(
            plan.source
                .as_ref()
                .is_some_and(|s| s.state.corpus_hash == corpus.hash),
            "Le corpus a changé. Sélectionnez le fichier utilisé par la sauvegarde."
        );
    }
    let dir = root.join("runs");
    std::fs::create_dir_all(&dir)
        .context("Choisissez un dossier d’installation accessible en écriture")?;
    let probe = tempfile::NamedTempFile::new_in(&dir)
        .context("Vérifiez les droits d’écriture du dossier runs")?;
    std::io::Write::write_all(&mut probe.as_file(), "Kitten".as_bytes())
        .context("Écriture impossible dans runs")?;
    probe.close()?;
    let disk = disk_check(&dir, plan)?;
    let device = if cuda { "CUDA" } else { "CPU" };
    if let Some(cp) = checkpoint {
        cmd.arg("--checkpoint")
            .arg(cp)
            .args(["--max-new", "1", "chat", "salut"]);
    } else {
        ensure!(
            !cuda,
            "Pour tester CUDA, restaurez une sauvegarde Mini fournie ou choisissez CPU."
        );
        cmd.args(["inspect", "configs/mini.json"]);
    }
    let result = cmd
        .output()
        .context("Impossible de démarrer kitten. Vérifiez le moteur fourni.")?;
    ensure!(
        result.status.success(),
        "Échec du test {device}. {} {}",
        if cuda {
            "Vérifiez les pilotes et CUDA, ou choisissez CPU."
        } else {
            "Vérifiez le moteur et les fichiers de Mini."
        },
        String::from_utf8_lossy(&result.stderr)
            .chars()
            .take(220)
            .collect::<String>()
    );
    Ok(Reply {
        text: format!(
            "Vérification réussie · {device} · {} exemples · Écriture dans runs validée · {disk}",
            count(corpus.samples.len())
        ),
        detail: String::new(),
    })
}

#[cfg(windows)]
fn disk_check(dir: &Path, plan: &Plan) -> Result<String> {
    use std::{os::windows::ffi::OsStrExt, ptr::null_mut};
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<_> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut bytes = 0u64;
    // The path is null terminated and the output pointer lives through the call.
    ensure!(
        unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut bytes, null_mut(), null_mut()) } != 0,
        "Impossible de lire l’espace libre du volume de runs."
    );
    let end = plan
        .start()
        .checked_add(plan.steps)
        .context("Trop de pas")?;
    ensure!(
        plan.every > 0,
        "Choisissez une fréquence de sauvegarde positive."
    );
    let saves = end.div_ceil(plan.every) - plan.start() / plan.every;
    // A Mini checkpoint currently occupies ~1.65 MiB plus metrics.
    let estimate = saves as u64 * 2 + (plan.steps as u64 * 512).div_ceil(1 << 20) + 2;
    let free = bytes >> 20;
    ensure!(
        free >= estimate,
        "Espace insuffisant. Prévoyez environ {estimate} Mio pour {saves} sauvegardes. Libérez de l’espace ou augmentez l’intervalle."
    );
    Ok(format!(
        "{} Mio libres · ≈ {} Mio prévus",
        count(free as usize),
        count(estimate as usize)
    ))
}
#[cfg(not(windows))]
fn disk_check(_: &Path, _: &Plan) -> Result<String> {
    Ok("Espace disque à vérifier manuellement".into())
}

fn eta(data: &[Metric], start: usize, target: usize) -> Option<(u64, u64)> {
    let last = data.last()?;
    let steps = last.step.checked_sub(start)?;
    if steps < 5 || last.step >= target || last.elapsed_s <= 0. {
        return None;
    }
    let mean = last.elapsed_s / steps as f64;
    let recent = data
        .get(data.len().saturating_sub(101))
        .filter(|m| m.step < last.step)
        .map_or(mean, |m| {
            (last.elapsed_s - m.elapsed_s) / (last.step - m.step) as f64
        });
    let remaining = (target - last.step) as f64;
    Some((
        (mean.min(recent) * remaining * 0.9).ceil() as u64,
        (mean.max(recent) * remaining * 1.1).ceil() as u64,
    ))
}
#[cfg(windows)]
fn clock_range(min: u64, max: u64) -> String {
    use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};
    // GetLocalTime initializes all fields of SYSTEMTIME.
    let mut now = std::mem::MaybeUninit::<SYSTEMTIME>::uninit();
    let now = unsafe {
        GetLocalTime(now.as_mut_ptr());
        now.assume_init()
    };
    let time = |delay: u64| {
        let s = (now.wHour as u64 * 3600 + now.wMinute as u64 * 60 + now.wSecond as u64)
            .saturating_add(delay);
        let day = if s >= 86400 {
            format!(" +{} j", s / 86400)
        } else {
            String::new()
        };
        format!("{:02}:{:02}:{:02}{day}", s / 3600 % 24, s / 60 % 60, s % 60)
    };
    format!("{} – {}", time(min), time(max))
}
#[cfg(not(windows))]
fn clock_range(min: u64, max: u64) -> String {
    format!("dans {min} à {max} s")
}

fn plateau(data: &[Metric]) -> Option<(usize, f64, f64)> {
    let mut points = data
        .iter()
        .filter_map(|m| Some((m.step, m.validation_loss?)))
        .filter(|(_, v)| v.is_finite());
    let mut best = points.next()?;
    let mut stale = 0;
    let mut latest = best.1;
    for (step, loss) in points {
        latest = loss;
        if loss < best.1 {
            best = (step, loss);
            stale = 0;
        } else {
            stale += 1;
        }
    }
    (stale >= 3).then_some((best.0, best.1, latest))
}
pub(super) fn guidance(ui: &mut Ui, data: &[Metric], start: usize, target: usize) {
    let p = colors(ui);
    if let Some((lo, hi)) = eta(data, start, target) {
        ui.label(bold(format!("Fin estimée · {}", clock_range(lo, hi)), 13.).color(p.mint))
            .on_hover_text(
                "Estimation selon les rythmes moyen et récent, sauvegardes passées comprises.",
            );
    } else {
        ui.label(muted("Calcul de l’heure de fin après les premiers pas…"));
    }
    if let Some((step, best, loss)) = plateau(data) {
        ui.label(muted(format!("Validation sans progrès depuis au moins 3 mesures. Meilleure perte {best:.4} au pas {step}, dernière {loss:.4}. Vous pouvez arrêter et sauvegarder, ou laisser continuer.")).color(p.orange));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn estimate_counts_resume_steps_and_pauses() {
        let mut d = vec![Metric {
            step: 105,
            elapsed_s: 5.,
            ..Default::default()
        }];
        assert_eq!(eta(&d, 100, 115), Some((9, 11)));
        d.push(Metric {
            step: 110,
            elapsed_s: 20.,
            ..Default::default()
        });
        assert_eq!(eta(&d, 100, 115), Some((9, 17)));
        assert!(eta(&d, 100, 110).is_none());
    }
    #[test]
    fn only_validation_counts_and_improvement_resets_warning() {
        let mut d = vec![];
        for (i, v) in [Some(1.), Some(1.1), None, Some(1.), None]
            .into_iter()
            .enumerate()
        {
            d.push(Metric {
                step: i,
                validation_loss: v,
                ..Default::default()
            })
        }
        assert!(plateau(&d).is_none());
        d.push(Metric {
            step: 5,
            validation_loss: Some(1.2),
            ..Default::default()
        });
        assert_eq!(plateau(&d), Some((0, 1., 1.2)));
        d.push(Metric {
            step: 6,
            validation_loss: Some(0.9),
            ..Default::default()
        });
        assert!(plateau(&d).is_none());
    }
}
