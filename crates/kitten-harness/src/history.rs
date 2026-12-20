//! Local conversations. Only IDs generated here are used to construct paths.
use super::*;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Preferences {
    pub locale: String,
    pub cuda: bool,
    pub grammar: bool,
    pub limit: usize,
    pub compact: bool,
    pub remember: bool,
    pub keep_drafts: bool,
    pub start: Page,
    pub model: Option<(String, usize)>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            locale: "fr".into(),
            cuda: false,
            grammar: false,
            limit: 48,
            compact: false,
            remember: true,
            keep_drafts: false,
            start: Page::Chat,
            model: None,
        }
    }
}
pub(super) fn store(path: &Path, value: &impl Serialize) -> Result<()> {
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut tmp, value)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}
impl Preferences {
    pub fn load(root: &Path) -> Result<Self> {
        let path = root.join("runs/preferences.json");
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        let mut prefs: Self = serde_json::from_slice(&storage::read_bounded(&path, 64 * 1024)?)?;
        prefs.limit = prefs.limit.clamp(1, 1024);
        Ok(prefs)
    }
    pub fn save(&self, root: &Path) -> Result<()> {
        store(&root.join("runs/preferences.json"), self)
    }
}

#[derive(Serialize, Deserialize)]
struct Conversation {
    model: (String, usize),
    #[serde(default, skip_serializing_if = "Option::is_none")]
    connection: Option<String>,
    tool: usize,
    messages: Vec<Message>,
}
struct Entry {
    id: u128,
    title: String,
    model: String,
}
struct Variant {
    id: Option<u128>,
    messages: Vec<Message>,
    prompt: String,
    tool: usize,
    model: Option<Snapshot>,
    connection: Option<String>,
}
type Snippets = Vec<(usize, String)>;
#[derive(Default)]
struct Search {
    query: String,
    hits: std::collections::HashMap<u128, Snippets>,
    pending: Option<Receiver<(u128, Snippets)>>,
}
#[derive(Default)]
pub(super) struct History {
    pub active: Option<u128>,
    entries: Vec<Entry>,
    confirm: Option<u128>,
    query: String,
    trash: Vec<Entry>,
    show_trash: bool,
    search: Search,
    pub jump: Option<usize>,
    variant: Option<Variant>,
    original: bool,
}

impl Entry {
    fn matches(&self, query: &str) -> bool {
        query.is_empty()
            || self.title.to_lowercase().contains(query)
            || self.model.to_lowercase().contains(query)
    }
}

#[cfg(any(windows, test))]
pub(super) fn transcript(messages: &[Message]) -> String {
    let mut text = String::new();
    for msg in messages {
        text.push_str(&msg.label);
        text.push_str("\n\n");
        text.push_str(&msg.text);
        text.push_str("\n\n");
    }
    text
}
fn folder(root: &Path) -> PathBuf {
    root.join("runs/history")
}
fn path(root: &Path, id: u128) -> PathBuf {
    folder(root).join(format!("{id}.json"))
}
fn read(root: &Path, id: u128) -> Result<Conversation> {
    let file = path(root, id);
    read_file(&file)
}
fn read_file(file: &Path) -> Result<Conversation> {
    Ok(serde_json::from_slice(&storage::read_bounded(
        file,
        32 * 1024 * 1024,
    )?)?)
}
impl History {
    pub fn load(root: &Path) -> Self {
        Self {
            entries: Self::scan(&folder(root)),
            trash: Self::scan(&root.join("runs/trash")),
            ..Default::default()
        }
    }
    fn scan(dir: &Path) -> Vec<Entry> {
        let mut entries = Vec::new();
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let Some(id) = path.file_stem().and_then(|s| s.to_str()?.parse().ok()) else {
                continue;
            };
            if path != dir.join(format!("{id}.json")) {
                continue;
            }
            let Ok(c) = read_file(&path) else { continue };
            let modified = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(UNIX_EPOCH);
            entries.push((
                modified,
                Entry {
                    id,
                    title: title(&c.messages),
                    model: if c.connection.is_some() {
                        c.model.0
                    } else {
                        format!("{} · {} pas", c.model.0, count(c.model.1))
                    },
                },
            ));
        }
        entries.sort_by_key(|(time, e)| std::cmp::Reverse((*time, e.id)));
        entries.into_iter().map(|(_, e)| e).collect()
    }
}
fn title(messages: &[Message]) -> String {
    let label = messages.first().map_or("", |m| m.text.trim());
    label
        .lines()
        .next()
        .unwrap_or("Discussion")
        .chars()
        .take(60)
        .collect()
}
impl Harness {
    pub(super) fn new_chat(&mut self) {
        self.writing.remember(self.history.active, &self.prompt);
        self.history.variant = None;
        self.history.jump = None;
        self.history.search = Search::default();
        self.history.active = None;
        self.history.confirm = None;
        self.history.query.clear();
        self.messages.clear();
        self.prompt.clear();
    }
    pub(super) fn save_chat(&mut self) {
        if !self.prefs.remember || self.messages.is_empty() {
            return;
        }
        let (model, model_label) = if let Some(profile) = self.connections.current() {
            let label = format!("{} · {}", profile.name, profile.model);
            ((label.clone(), 0), label)
        } else if self.connections.active.is_none()
            && let Some(m) = &self.selected
        {
            ((m.name(), m.state.step), m.title())
        } else {
            return;
        };
        let id = self.history.active.unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        });
        let chat = Conversation {
            model,
            connection: self.connections.active.clone(),
            tool: self.tool,
            messages: std::mem::take(&mut self.messages),
        };
        let result = store(&path(&self.root, id), &chat);
        self.messages = chat.messages;
        if let Err(e) = result {
            self.notice = Some((format!("Discussion non enregistrée. {e}"), true));
            return;
        }
        self.history.active = Some(id);
        self.history.search = Search::default();
        self.history.entries.retain(|e| e.id != id);
        self.history.entries.insert(
            0,
            Entry {
                id,
                title: title(&self.messages),
                model: model_label,
            },
        );
    }
    pub(super) fn open_chat(&mut self, id: u128) -> Result<()> {
        let c = read(&self.root, id)?;
        self.writing.remember(self.history.active, &self.prompt);
        self.history.variant = None;
        self.history.jump = None;
        let matching = self
            .models
            .iter()
            .find(|m| m.name() == c.model.0 && m.state.step == c.model.1)
            .cloned();
        self.history.active = Some(id);
        self.history.confirm = None;
        self.messages = c.messages;
        self.prompt = self.writing.draft(id);
        self.tool = c.tool.min(TOOLS.len() - 1);
        self.connections.active = c.connection;
        if self.connections.active.is_none() {
            self.selected = matching;
        } else if self.tool == 4 {
            self.tool = 0;
        }
        self.notice = (!self.can_chat()).then(|| {
            (
                "Le modèle d’origine est absent. Discussion en lecture seule.".into(),
                true,
            )
        });
        Ok(())
    }
    pub(super) fn edit_message(&mut self, index: usize) {
        if self.job.is_some() || !self.can_chat() {
            return;
        }
        let Some(m) = self.messages.get(index).filter(|m| m.label == "Vous") else {
            return;
        };
        let tool = TOOLS
            .iter()
            .position(|(_, label)| *label == m.detail)
            .unwrap_or(0)
            .min(3);
        let prompt = m.text.clone();
        let prefix = self.messages[..index].to_vec();
        self.history.variant = Some(Variant {
            id: self.history.active.take(),
            messages: std::mem::replace(&mut self.messages, prefix),
            prompt: std::mem::replace(&mut self.prompt, prompt),
            tool: std::mem::replace(&mut self.tool, tool),
            model: self.selected.clone(),
            connection: self.connections.active.clone(),
        });
        self.history.original = false;
        self.history.confirm = None;
        self.history.jump = None;
        self.notice = None;
    }

    fn swap_variant(&mut self) {
        if let Some(v) = &mut self.history.variant {
            std::mem::swap(&mut self.messages, &mut v.messages);
            std::mem::swap(&mut self.prompt, &mut v.prompt);
            std::mem::swap(&mut self.tool, &mut v.tool);
            std::mem::swap(&mut self.history.active, &mut v.id);
            std::mem::swap(&mut self.selected, &mut v.model);
            std::mem::swap(&mut self.connections.active, &mut v.connection);
            self.history.original = !self.history.original;
            self.history.confirm = None;
            self.history.jump = None;
        }
    }

    pub(super) fn copy_with_model(&mut self, model: Snapshot) {
        let original = Variant {
            id: self.history.active.take(),
            messages: self.messages.clone(),
            prompt: self.prompt.clone(),
            tool: self.tool,
            model: self.selected.replace(model),
            connection: self.connections.active.take(),
        };
        self.history.variant = Some(original);
        self.history.original = false;
        self.history.jump = None;
        self.history.confirm = None;
        self.tool = 0;
        self.notice = Some((
            format!(
                "Variante créée · {} messages copiés. Le contexte transmis est indiqué dans la discussion.",
                self.messages.len()
            ),
            false,
        ));
    }

    pub(super) fn variant_controls(&mut self, ui: &mut Ui) {
        if self.history.variant.is_none() {
            return;
        }
        ui.add_enabled_ui(self.job.is_none(), |ui| {
            ui.horizontal_wrapped(|ui| {
                let original = self.history.original;
                let first = nav_link(ui, "Original", original).clicked();
                let second = nav_link(ui, "Variante", !original).clicked();
                if (first && !original) || (second && original) {
                    self.swap_variant();
                }
                if !self.prefs.remember {
                    ui.label(muted("En mémoire uniquement"));
                } else if self.history.active.is_none() {
                    ui.label(muted("Nouvelle version à l’envoi"));
                }
            });
        });
    }

    fn remove_chat(&mut self, id: u128) -> Result<()> {
        let bin = self.root.join("runs/trash");
        fs::create_dir_all(&bin)?;
        let dest = bin.join(format!("{id}.json"));
        ensure!(!dest.try_exists()?, "Discussion déjà dans la corbeille.");
        fs::rename(path(&self.root, id), dest)?;
        if self.history.active == Some(id) {
            self.new_chat();
        }
        if let Some(i) = self.history.entries.iter().position(|v| v.id == id) {
            let entry = self.history.entries.remove(i);
            self.history.trash.insert(0, entry);
        }
        self.history.confirm = None;
        self.history.search = Search::default();
        Ok(())
    }
    fn trash_action(&mut self, id: u128, restore: bool) -> Result<()> {
        let src = self.root.join("runs/trash").join(format!("{id}.json"));
        let i = self
            .history
            .trash
            .iter()
            .position(|v| v.id == id)
            .ok_or_else(|| anyhow::anyhow!("Discussion introuvable."))?;
        if restore {
            let dest = path(&self.root, id);
            ensure!(
                !dest.try_exists()?,
                "Un échange existe déjà avec cet identifiant."
            );
            fs::create_dir_all(folder(&self.root))?;
            fs::rename(src, dest)?;
            let entry = self.history.trash.remove(i);
            self.history.entries.insert(0, entry);
            self.history.show_trash = false;
            self.history.query.clear();
        } else {
            fs::remove_file(src)?;
            self.history.trash.remove(i);
            self.writing.forget_draft(id);
        }
        self.history.confirm = None;
        self.history.search = Search::default();
        Ok(())
    }

    fn search_messages(&mut self, ctx: &Context, query: &str) {
        let s = &mut self.history.search;
        if let Some(rx) = &s.pending {
            loop {
                match rx.try_recv() {
                    Ok((id, hits)) => {
                        s.hits.insert(id, hits);
                    }
                    Err(TryRecvError::Empty) => {
                        ctx.request_repaint_after(Duration::from_millis(100));
                        break;
                    }
                    Err(TryRecvError::Disconnected) => {
                        s.pending = None;
                        break;
                    }
                }
            }
        }
        if query == s.query {
            return;
        }
        *s = Search {
            query: query.into(),
            ..Default::default()
        };
        if query.is_empty() {
            return;
        }
        let ids = self
            .history
            .entries
            .iter()
            .map(|e| e.id)
            .collect::<Vec<_>>();
        let query = query.to_owned();
        let root = self.root.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        s.pending = Some(rx);
        ctx.request_repaint_after(Duration::from_millis(100));
        std::thread::spawn(move || {
            for id in ids {
                let hits = read(&root, id)
                    .map(|c| snippets(&c.messages, &query))
                    .unwrap_or_default();
                if tx.send((id, hits)).is_err() {
                    break;
                }
            }
        });
    }

    pub(super) fn history_panel(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        let mut open = None;
        let mut remove = None;
        let mut trash_action = None;
        card_frame(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            eyebrow(ui, tr("Historique"), p.accent_bright);
            if !self.prefs.remember {
                ui.label(muted("Enregistrement désactivé."));
                return;
            }
            ui.add_enabled_ui(self.job.is_none(), |ui| {
                ui.set_width(ui.available_width());
                let bin = self.history.show_trash;
                let label = if bin {
                    "Retour aux discussions".into()
                } else {
                    format!("Corbeille ({})", self.history.trash.len())
                };
                if ui.small_button(label).clicked() {
                    self.history.show_trash = !bin;
                    self.history.confirm = None;
                }
                if self.history.show_trash {
                    ui.label(muted("Conservation jusqu’à la suppression définitive."));
                    for entry in &self.history.trash {
                        ui.separator();
                        ui.label(bold(&entry.title, 13.));
                        ui.label(muted(&entry.model));
                        if self.history.confirm == Some(entry.id) {
                            ui.label(muted("Effacer définitivement ?").color(p.orange));
                            ui.horizontal_wrapped(|ui| {
                                if ui.button("Effacer").clicked() {
                                    trash_action = Some((entry.id, false));
                                }
                                if ui.button(tr("Annuler")).clicked() {
                                    self.history.confirm = None;
                                }
                            });
                        } else {
                            ui.horizontal_wrapped(|ui| {
                                if ui.small_button(tr("Restaurer")).clicked() {
                                    trash_action = Some((entry.id, true));
                                }
                                if ui.small_button(tr("Supprimer")).clicked() {
                                    self.history.confirm = Some(entry.id);
                                }
                            });
                        }
                    }
                    return;
                }
                if self.history.entries.is_empty() {
                    ui.label(muted("Vos discussions seront enregistrées sur ce PC."));
                    return;
                }
                ui.add(
                    TextEdit::singleline(&mut self.history.query)
                        .hint_text(tr("Titre, modèle ou message…"))
                        .desired_width(f32::INFINITY),
                );
                let query = self.history.query.trim().to_lowercase();
                self.search_messages(ui.ctx(), &query);
                let mut found = false;
                for entry in &self.history.entries {
                    let hits = self.history.search.hits.get(&entry.id);
                    if !entry.matches(&query) && hits.is_none_or(|h| h.is_empty()) {
                        continue;
                    }
                    found = true;
                    let active = self.history.active == Some(entry.id);
                    if row_widget(ui, &entry.title, active, p.accent_bright)
                        .on_hover_text(format!("{}\n{}", entry.title, entry.model))
                        .clicked()
                        && !active
                    {
                        open = Some((entry.id, None));
                    }
                    if let Some(hits) = hits {
                        for (index, snippet) in hits {
                            if ui
                                .add(
                                    Label::new(muted(snippet).color(p.mint))
                                        .wrap()
                                        .sense(Sense::click()),
                                )
                                .on_hover_text("Aller au message")
                                .clicked()
                            {
                                open = Some((entry.id, Some(*index)));
                            }
                        }
                    }
                    if active {
                        if self.history.confirm == Some(entry.id) {
                            ui.label(muted("Déplacer dans la corbeille ?"));
                            ui.horizontal_wrapped(|ui| {
                                if ui.button("Confirmer").clicked() {
                                    remove = Some(entry.id);
                                }
                                if ui.button(tr("Annuler")).clicked() {
                                    self.history.confirm = None;
                                }
                            });
                        } else if ui.small_button(tr("Supprimer")).clicked() {
                            self.history.confirm = Some(entry.id);
                        }
                    }
                }
                if self.history.search.pending.is_some() {
                    ui.spinner();
                } else if !found {
                    ui.label(muted("Aucune discussion trouvée."));
                }
            });
        });
        if let Some((id, jump)) = open {
            if self.history.active != Some(id)
                && let Err(e) = self.open_chat(id)
            {
                self.notice = Some((format!("Lecture impossible. {e}"), true));
            } else {
                self.history.jump = jump;
            }
        }
        if let Some(id) = remove
            && let Err(e) = self.remove_chat(id)
        {
            self.notice = Some((format!("Déplacement impossible. {e}"), true));
        }
        if let Some((id, restore)) = trash_action
            && let Err(e) = self.trash_action(id, restore)
        {
            self.notice = Some((format!("Corbeille inaccessible. {e}"), true));
        }
    }
}

fn snippets(messages: &[Message], query: &str) -> Vec<(usize, String)> {
    messages
        .iter()
        .enumerate()
        .filter_map(|(i, m)| {
            let folded = m.text.to_lowercase();
            let start = folded.find(query)?;
            let skip = folded[..start].chars().count().saturating_sub(24);
            let snippet = m
                .text
                .chars()
                .skip(skip)
                .take(90)
                .collect::<String>()
                .replace(['\n', '\r'], " ");
            Some((
                i,
                format!(
                    "{} · {snippet}",
                    if m.label == "Vous" { "Vous" } else { "IA" }
                ),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    #[test]
    fn search_matches_title_or_model_and_export_omits_diagnostics() {
        let entry = Entry {
            id: 1,
            title: "Générer une addition".into(),
            model: "Documents · 6 000 pas".into(),
        };
        assert!(entry.matches("générer"));
        assert!(entry.matches("documents"));
        assert!(!entry.matches("invisible"));
        let message = Message {
            label: "Vous".into(),
            text: "Bonjour\nété".into(),
            detail: "invisible".into(),
        };
        assert_eq!(transcript(&[message]), "Vous\n\nBonjour\nété\n\n");
    }
    #[test]
    fn history_roundtrip_private_mode_and_delete() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let cp = root.join("runs/dialogue-fr/step-004000");
        fs::create_dir_all(&cp).unwrap();
        fs::create_dir_all(root.join("configs")).unwrap();
        fs::write(root.join("configs/mini.json"), "{}").unwrap();
        fs::write(cp.join("model.safetensors"), []).unwrap();
        fs::write(cp.join("state.json"),r#"{"step":4000,"settings":{"seq":32,"batch":1,"lr":0.001,"stage":"instruct","seed":1,"model":{}},"corpus_hash":"test"}"#).unwrap();
        let mut app = Harness::new(&Context::default(), root.to_owned());
        assert_eq!(app.selected.as_ref().unwrap().state.step, 4000);
        app.messages.push(Message {
            label: "Vous".into(),
            text: "salut !".into(),
            detail: "Discussion".into(),
        });
        app.save_chat();
        let id = app.history.active.unwrap();
        app.messages.push(Message {
            label: "Kitten".into(),
            text: "Bonjour".into(),
            detail: String::new(),
        });
        app.save_chat();
        app.new_chat();
        app.prefs.remember = false;
        app.messages.push(Message {
            label: "Vous".into(),
            text: "privé".into(),
            detail: String::new(),
        });
        app.save_chat();
        assert_eq!(fs::read_dir(folder(root)).unwrap().count(), 1);
        let mut restored = Harness::new(&Context::default(), root.to_owned());
        assert_eq!(restored.history.entries.len(), 1);
        restored.open_chat(id).unwrap();
        assert_eq!(restored.messages.len(), 2);
        assert_eq!(restored.messages[1].text, "Bonjour");
        restored.remove_chat(id).unwrap();
        assert!(!path(root, id).exists());
        assert!(restored.messages.is_empty());
        let mut restored = Harness::new(&Context::default(), root.to_owned());
        assert_eq!(restored.history.trash.len(), 1);
        restored.trash_action(id, true).unwrap();
        restored.open_chat(id).unwrap();
        assert_eq!(
            snippets(&restored.messages, "bonjour"),
            vec![(1, "IA · Bonjour".to_string())]
        );
        restored.edit_message(0);
        assert_eq!(restored.prompt, "salut !");
        assert!(restored.history.active.is_none());
        restored.messages.push(Message {
            label: "Vous".into(),
            text: "Autre demande".into(),
            detail: "Discussion".into(),
        });
        restored.save_chat();
        let fork = restored.history.active.unwrap();
        assert_ne!(id, fork);
        restored.swap_variant();
        assert_eq!(restored.messages[1].text, "Bonjour");
        assert_eq!(read(root, id).unwrap().messages[0].text, "salut !");
        restored.remove_chat(id).unwrap();
        restored.trash_action(id, false).unwrap();
        assert!(History::load(root).trash.is_empty());
        assert_eq!(read(root, fork).unwrap().messages[0].text, "Autre demande");
    }
    #[test]
    fn settings_are_local_and_validated() {
        let dir = tempdir().unwrap();
        let p = Preferences {
            limit: 9000,
            start: Page::Training,
            remember: false,
            compact: true,
            ..Default::default()
        };
        p.save(dir.path()).unwrap();
        let q = Preferences::load(dir.path()).unwrap();
        assert!(!q.remember && q.compact && q.start == Page::Training);
        assert_eq!(q.limit, 1024);
    }
}
