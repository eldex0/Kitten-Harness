#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod code_blocks;
mod compare;
mod connection_page;
#[cfg(test)]
mod connection_tests;
mod connections;
#[cfg(windows)]
mod dialogs;
mod engine;
mod generation;
#[cfg(windows)]
mod gguf;
mod history;
mod i18n;
mod languages;
use i18n::tr;
mod layout;
mod training_tools;
mod writing;
use history::{History, Preferences};
mod pages;
mod storage;
mod theme;
mod view;
#[cfg(windows)]
mod window_chrome;
mod workspace;
use eframe::egui::*;
use engine::*;
use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, TryRecvError},
    time::Duration,
};
use theme::{badge, card_frame, colors, eyebrow, nav_link, pill_button};
use view::*;
use workspace::Studio;

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum Page {
    Chat,
    Training,
    Models,
    Preferences,
    Connections,
}
enum Task {
    Check { launch: bool },
    Compare { index: usize },
    Train { target: usize, stopping: bool },
    Answer { label: String },
}
struct Job {
    task: Task,
    rx: Receiver<anyhow::Result<Reply>>,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Message {
    label: String,
    text: String,
    detail: String,
}

struct Harness {
    studio: Studio,
    layout: layout::LayoutState,
    writing: writing::Writing,
    generation: Option<generation::Generation>,
    comparison: compare::Comparison,
    training: training_tools::TrainingTools,
    connections: connections::Connections,
    root: PathBuf,
    models: Vec<Snapshot>,
    selected: Option<Snapshot>,
    page: Page,
    plan: Plan,
    trace: Trace,
    files: Vec<PathBuf>,
    job: Option<Job>,
    #[cfg(windows)]
    dialog: Option<dialogs::Dialog>,
    prefs: Preferences,
    history: History,
    notice: Option<(String, bool)>,
    closing: bool,
    prompt: String,
    messages: Vec<Message>,
    tool: usize,
    run_status: String,
}
impl Harness {
    fn new(ctx: &Context, root: PathBuf) -> Self {
        let studio = Studio::new(ctx, &root);
        let models = snapshots(&root);
        let loaded = Preferences::load(&root);
        let error = loaded
            .as_ref()
            .err()
            .map(|e| (format!("Préférences illisibles. {e}"), true));
        let mut prefs = loaded.unwrap_or_else(|_| Preferences {
            remember: false,
            ..Preferences::default()
        });
        let selected = models
            .iter()
            .find(|s| {
                prefs
                    .model
                    .as_ref()
                    .is_some_and(|(name, step)| s.name() == *name && s.state.step == *step)
            })
            .or_else(|| {
                models
                    .iter()
                    .find(|s| s.name() == "dialogue-fr" && s.state.step == 4000)
            })
            .or_else(|| {
                models
                    .iter()
                    .find(|s| s.name() == "documents" && s.state.step == 6000)
            })
            .or_else(|| models.first())
            .cloned();
        prefs.model = selected.as_ref().map(|m| (m.name(), m.state.step));
        let latest = models
            .iter()
            .find(|s| s.name().starts_with("studio-"))
            .or(selected.as_ref());
        let trace = latest
            .map(|s| Trace::open(s.session().to_owned()))
            .unwrap_or_default();
        let notice = (!cli(&root).is_file()).then(|| {
            (
                "Moteur kitten introuvable. Compilez kitten-cli en mode release.".into(),
                true,
            )
        });
        let connections = connections::Connections::load(&root);
        let connection_error = connections.as_ref().err().map(|_| {
            (
                "Profils illisibles. Vérifiez runs/connections.json avant d’ajouter une connexion."
                    .to_owned(),
                true,
            )
        });
        Self {
            studio,
            layout: layout::LayoutState::load(&root),
            writing: writing::Writing::load(&root),
            generation: None,
            comparison: Default::default(),
            training: Default::default(),
            connections: connections.unwrap_or_default(),
            models,
            selected,
            files: datasets(&root),
            plan: Plan::new(&root),
            history: History::load(&root),
            root,
            trace,
            page: prefs.start,
            job: None,
            #[cfg(windows)]
            dialog: None,
            prefs,
            notice: connection_error.or(notice).or(error),
            closing: false,
            prompt: String::new(),
            messages: vec![],
            tool: 0,
            run_status: "Historique".into(),
        }
    }

    fn refresh(&mut self) {
        self.models = snapshots(&self.root);
        self.files = datasets(&self.root);
        if self.connections.active.is_none()
            && self.job.is_none()
            && self
                .selected
                .as_ref()
                .is_none_or(|s| !s.dir.join("model.safetensors").exists())
        {
            self.selected = self.models.first().cloned();
            self.new_chat();
        }
    }
    fn begin(&mut self) {
        match self.plan.prepare(&self.root, self.prefs.cuda) {
            Ok((cmd, dir)) => {
                self.trace = Trace::open(dir);
                self.run_status = "En cours".into();
                self.job = Some(Job {
                    task: Task::Train {
                        target: self.plan.start() + self.plan.steps,
                        stopping: false,
                    },
                    rx: execute(cmd),
                });
                self.notice = None;
            }
            Err(e) => self.notice = Some((format!("{e:#}"), true)),
        }
    }
    fn request_close(&mut self, ctx: &Context) {
        #[cfg(windows)]
        if self.dialog.is_some() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            return;
        }
        if self.job.is_none() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else if !self.closing {
            self.closing = true;
            if matches!(
                self.job,
                Some(Job {
                    task: Task::Answer { .. },
                    ..
                })
            ) {
                self.stop_answer();
            } else {
                self.stop();
            }
        }
    }
    fn stop(&mut self) {
        if let Some(Job {
            task: Task::Train { stopping, .. },
            ..
        }) = &mut self.job
        {
            match std::fs::write(self.trace.session.join("STOP"), []) {
                Ok(()) => {
                    *stopping = true;
                    self.run_status = "Sauvegarde…".into();
                }
                Err(e) => {
                    self.closing = false;
                    self.notice = Some((e.to_string(), true));
                }
            }
        }
    }
    fn send(&mut self) -> anyhow::Result<()> {
        anyhow::ensure!(self.job.is_none(), "Un calcul est en cours.");
        let (tool, label) = TOOLS[self.tool];
        let generation = generation::Generation::default();
        if self.connections.active.is_some() {
            let profile = self.connections.current().ok_or_else(|| {
                anyhow::anyhow!("Connexion absente. Discussion en lecture seule.")
            })?;
            let rx = profile.send(
                tool,
                &self.messages,
                &self.prompt,
                self.connections.limit,
                generation.clone(),
            )?;
            let label = format!("{} · {} · {label}", profile.name, profile.model);
            self.messages.push(Message {
                label: "Vous".into(),
                text: std::mem::take(&mut self.prompt),
                detail: TOOLS[self.tool].1.into(),
            });
            self.notice = None;
            self.save_chat();
            self.generation = Some(generation);
            self.job = Some(Job {
                task: Task::Answer { label },
                rx,
            });
            return Ok(());
        }
        let model = self
            .selected
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Aucun modèle chargé"))?;
        let mut cmd = command(&self.root, self.prefs.cuda)?;
        cmd.arg("--checkpoint")
            .arg(&model.dir)
            .args(["--max-new", &self.prefs.limit.to_string()]);
        if tool != "evaluate" {
            cmd.arg("--stream");
        }
        if self.prefs.grammar && matches!(tool, "generate" | "fix" | "evaluate") {
            cmd.arg("--rust-expr");
        }
        let rx = if tool == "evaluate" {
            execute({
                cmd.arg(tool);
                cmd
            })
        } else {
            anyhow::ensure!(!self.prompt.trim().is_empty(), "Saisissez une demande.");
            let context = if tool == "chat" {
                self.messages[self.context_start()..]
                    .iter()
                    .map(|m| m.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                String::new()
            };
            let request = generation::private_request(&mut cmd, tool, &self.prompt, &context)?;
            generation::launch(cmd, generation.clone(), request)?
        };
        if tool != "evaluate" {
            self.messages.push(Message {
                label: "Vous".into(),
                text: std::mem::take(&mut self.prompt),
                detail: label.into(),
            });
        }
        self.notice = None;
        self.save_chat();
        self.generation = Some(generation);
        self.job = Some(Job {
            task: Task::Answer {
                label: format!("Kitten Mini  ·  {label}"),
            },
            rx,
        });
        Ok(())
    }
    fn context_start(&self) -> usize {
        if self.tool != 0 {
            return self.messages.len();
        }
        if self.connections.active.is_some() {
            return generation::context_start(&self.messages, None);
        }
        let Some(model) = &self.selected else {
            return self.messages.len();
        };
        if model.context() == 0 {
            return self.messages.len().saturating_sub(6);
        }
        let tokenizer = &model.state.tokenizer;
        if self.prompt.len() > 48_000 {
            return self.messages.len();
        }
        let budget = model
            .context()
            .saturating_sub(self.prefs.limit + 2 + tokenizer.encode(&self.prompt).len());
        generation::context_start(&self.messages, Some((tokenizer, budget)))
    }

    fn stop_answer(&mut self) {
        let Some(generation) = self.generation.as_ref() else {
            return;
        };
        generation.stop();
        if self.connections.active.is_some()
            && let Some(Job {
                task: Task::Answer { label },
                ..
            }) = self.job.take()
        {
            let text = generation.text();
            self.generation = None;
            self.finish_answer(label, text, "Génération interrompue dans le Harness".into());
        }
    }

    fn finish_answer(&mut self, label: String, text: String, detail: String) {
        if text.is_empty() && detail.starts_with("Génération interrompue") {
            self.notice = Some((detail, false));
            return;
        }
        self.messages.push(Message {
            label,
            text: if text.is_empty() {
                "(Réponse vide)".into()
            } else {
                text
            },
            detail,
        });
        self.save_chat();
    }
    fn poll(&mut self, ctx: &Context) {
        if matches!(
            &self.job,
            Some(Job {
                task: Task::Train { .. },
                ..
            })
        ) {
            let before = self.trace.points.len();
            self.trace.read();
            if self.trace.points[before..]
                .iter()
                .any(|m| m.validation_loss.is_some())
            {
                self.refresh();
            }
        }
        let Some(job) = self.job.as_ref() else { return };
        let result = match job.rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Disconnected) => {
                Err(anyhow::anyhow!("Le processus s’est interrompu."))
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(120));
                return;
            }
        };
        let task = self.job.take().unwrap().task;
        match task {
            Task::Check { launch } => match result {
                Ok(_) if launch && !self.closing => self.begin(),
                Ok(reply) => self.notice = Some((reply.text, false)),
                Err(e) => self.notice = Some((format!("{e:#}"), true)),
            },
            Task::Compare { index } => {
                self.comparison
                    .complete(index, result, &mut self.job, self.closing)
            }
            Task::Train { target, .. } => {
                self.trace.read();
                self.refresh();
                let saved = self
                    .models
                    .iter()
                    .filter(|s| s.session() == self.trace.session)
                    .max_by_key(|s| s.state.step)
                    .cloned();
                self.run_status = "Erreur".into();
                match (result, saved) {
                    (Ok(_), Some(s)) => {
                        self.run_status = if s.state.step < target {
                            "Arrêté"
                        } else {
                            "Terminé"
                        }
                        .into();
                        self.notice = Some((
                            format!(
                                "Sauvegarde créée au pas {}. Kitten Mini est prêt dans l’assistant.",
                                count(s.state.step)
                            ),
                            false,
                        ));
                        if self.plan.mode == Mode::Resume {
                            self.plan.source = Some(s.clone());
                        }
                        self.selected = Some(s);
                        self.connections.active = None;
                        self.new_chat();
                    }
                    (Err(e), _) => self.notice = Some((format!("{e:#}"), true)),
                    _ => self.notice = Some(("Sauvegarde finale introuvable.".into(), true)),
                }
            }
            Task::Answer { label } => {
                let live = self.generation.take().unwrap_or_default();
                if live.stopped() {
                    self.finish_answer(label, live.text(), "Génération interrompue".into());
                } else {
                    match result {
                        Ok(output) => {
                            let Reply { text, detail } = output;
                            self.finish_answer(label, text, detail);
                        }
                        Err(e) => self.notice = Some((format!("{e:#}"), true)),
                    }
                }
            }
        }
        ctx.request_repaint();
    }
}
const TOOLS: [(&str, &str); 5] = [
    ("chat", "Discussion"),
    ("generate", "Générer"),
    ("fix", "Corriger"),
    ("explain", "Expliquer"),
    ("evaluate", "Évaluer"),
];

impl eframe::App for Harness {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.writing.remember(self.history.active, &self.prompt);
        if let Err(e) = self
            .writing
            .save_drafts(&self.root, self.prefs.remember && self.prefs.keep_drafts)
        {
            eprintln!("Brouillons non enregistrés. {e}");
        }
        if let Err(e) = self.layout.save(&self.root) {
            eprintln!("Disposition non enregistrée. {e}");
        }
    }
    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        i18n::select(&self.prefs.locale);
        let previous = self.prefs.clone();
        if self.connections.editor.pending.is_some() {
            self.connections.editor.poll();
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        #[cfg(windows)]
        if let Some(result) = self.connections.import.poll(ctx) {
            match result {
                Ok(model) => {
                    let editor = &mut self.connections.editor;
                    editor.draft.model = model.id;
                    editor.available.clear();
                    editor.filter.clear();
                    if editor.draft.name == "Ollama" && !model.name.is_empty() {
                        editor.draft.name = model.name;
                    }
                    self.connections.editor.status = Some((
                        "Modèle importé dans Ollama. Cliquez sur Enregistrer et utiliser.".into(),
                        false,
                    ));
                }
                Err(error) => self.connections.editor.status = Some((format!("{error:#}"), true)),
            }
        }
        self.poll(ctx);
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.job.is_some() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
            self.request_close(ctx);
        }
        if self.closing && self.job.is_none() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        self.workspace(ctx, frame);
        self.writing.show(ctx, &self.root, &mut self.prompt);
        self.layout.capture(ctx);
        self.training.preview_window(ctx);
        #[cfg(windows)]
        self.update_dialog(ctx, frame);
        if let Some(model) = &self.selected {
            self.prefs.model = Some((model.name(), model.state.step));
        }
        if self.prefs != previous
            && let Err(e) = self.prefs.save(&self.root)
        {
            self.notice = Some((format!("Paramètres non enregistrés. {e}"), true));
        }
        if (previous.keep_drafts && !self.prefs.keep_drafts
            || previous.remember && !self.prefs.remember)
            && let Err(e) = self.writing.save_drafts(&self.root, false)
        {
            self.notice = Some((format!("Brouillons non effacés. {e}"), true));
        }
        if self.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}
fn main() -> eframe::Result {
    let saved = root()
        .ok()
        .map(|dir| layout::LayoutState::load(&dir))
        .unwrap_or_default();
    let (viewport, centered) = saved.viewport();
    let options = eframe::NativeOptions {
        viewport: viewport
            .with_min_inner_size([840., 540.])
            .with_icon(workspace::icon_data())
            .with_decorations(false),
        centered,
        ..Default::default()
    };
    eframe::run_native(
        "Kitten Harness",
        options,
        Box::new(|cc| Ok(Box::new(Harness::new(&cc.egui_ctx, root()?)))),
    )
}
