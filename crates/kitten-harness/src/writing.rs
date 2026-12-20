use super::*;
use anyhow::{Context as _, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

#[derive(Clone, Deserialize, Serialize)]
struct Template {
    name: String,
    body: String,
}

struct Excerpt {
    name: String,
    lines: Vec<String>,
    first: usize,
    last: usize,
}

struct Quote {
    text: String,
    selection: Option<std::ops::Range<usize>>,
}

#[derive(Default)]
pub struct Writing {
    drafts: BTreeMap<String, String>,
    templates: Vec<Template>,
    library: bool,
    editing: Option<usize>,
    title: String,
    body: String,
    fields: BTreeMap<String, String>,
    quote: Option<Quote>,
    excerpt: Option<Excerpt>,
    error: Option<String>,
}

impl Writing {
    pub fn load(root: &Path) -> Self {
        let read = |file: &str| storage::read_bounded(&root.join(file), 8 * 1024 * 1024).ok();
        Self {
            drafts: read("runs/drafts.json")
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default(),
            templates: read("runs/templates.json")
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default(),
            ..Default::default()
        }
    }

    pub fn remember(&mut self, id: Option<u128>, text: &str) {
        if let Some(id) = id {
            if text.trim().is_empty() {
                self.drafts.remove(&id.to_string());
            } else {
                self.drafts.insert(id.to_string(), text.to_owned());
            }
        }
        self.quote = None;
        self.excerpt = None;
    }

    pub fn draft(&self, id: u128) -> String {
        self.drafts
            .get(&id.to_string())
            .cloned()
            .unwrap_or_default()
    }

    pub fn forget_draft(&mut self, id: u128) {
        self.drafts.remove(&id.to_string());
    }

    pub fn save_drafts(&self, root: &Path, enabled: bool) -> Result<()> {
        let path = root.join("runs/drafts.json");
        if enabled {
            history::store(&path, &self.drafts)
        } else if path.try_exists()? {
            Ok(std::fs::remove_file(path)?)
        } else {
            Ok(())
        }
    }

    pub fn open_library(&mut self) {
        self.library = true;
        self.error = None;
    }

    pub fn quote(&mut self, text: String) {
        self.quote = Some(Quote {
            text,
            selection: None,
        });
    }

    #[cfg(windows)]
    pub fn attach(&mut self, file: &Path) -> Result<()> {
        use std::io::Read;
        const MAX: u64 = 256 * 1024;
        let mut bytes = Vec::new();
        std::fs::File::open(file)?
            .take(MAX + 1)
            .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() <= MAX as usize,
            "Fichier limité à 256 Kio pour l’aperçu."
        );
        let text = std::str::from_utf8(&bytes).context("Choisissez un fichier texte UTF-8.")?;
        ensure!(
            !text.contains('\0'),
            "Le fichier ne semble pas être du texte."
        );
        let lines: Vec<_> = text.lines().map(str::to_owned).collect();
        ensure!(!lines.is_empty(), "Le fichier est vide.");
        self.excerpt = Some(Excerpt {
            name: filename(file),
            first: 1,
            last: lines.len().min(12),
            lines,
        });
        Ok(())
    }

    fn set_template(&mut self, index: Option<usize>) {
        self.editing = index;
        self.title = index.map_or_else(String::new, |i| self.templates[i].name.clone());
        self.body = index.map_or_else(String::new, |i| self.templates[i].body.clone());
        self.fields.clear();
        self.error = None;
    }

    pub fn show(&mut self, ctx: &Context, root: &Path, draft: &mut String) {
        if self.library {
            let mut open = true;
            Window::new(tr("Bibliothèque de consignes"))
                .open(&mut open)
                .default_width(470.)
                .vscroll(true)
                .show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let mut selected = self.editing;
                        ComboBox::from_id_salt("templates")
                            .selected_text(
                                self.editing.map_or("Nouvelle consigne", |i| {
                                    self.templates[i].name.as_str()
                                }),
                            )
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut selected, None, "Nouvelle consigne");
                                for (i, t) in self.templates.iter().enumerate() {
                                    ui.selectable_value(&mut selected, Some(i), &t.name);
                                }
                            });
                        if selected != self.editing {
                            self.set_template(selected);
                        }
                    });
                    ui.add(
                        TextEdit::singleline(&mut self.title)
                            .hint_text("Nom de la consigne")
                            .desired_width(f32::INFINITY),
                    );
                    ui.add(
                        TextEdit::multiline(&mut self.body)
                            .hint_text("Explique {{fonction}} en {{langage}}")
                            .desired_width(f32::INFINITY),
                    );
                    ui.label(muted(
                        "Entourez un champ de doubles accolades, par exemple {{langage}}.",
                    ));
                    let names = placeholders(&self.body);
                    for name in &names {
                        ui.label(bold(name, 13.));
                        ui.add(
                            TextEdit::singleline(self.fields.entry(name.clone()).or_default())
                                .desired_width(f32::INFINITY),
                        );
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(tr("Enregistrer")).clicked() {
                            let result = (|| {
                                ensure!(
                                    !self.title.trim().is_empty() && !self.body.trim().is_empty(),
                                    "Saisissez un nom et une consigne."
                                );
                                let value = Template {
                                    name: self.title.trim().into(),
                                    body: self.body.clone(),
                                };
                                let mut next = self.templates.clone();
                                let index = self.editing.unwrap_or(next.len());
                                if index == next.len() {
                                    next.push(value);
                                } else {
                                    next[index] = value;
                                }
                                history::store(&root.join("runs/templates.json"), &next)?;
                                self.templates = next;
                                self.editing = Some(index);
                                Ok::<_, anyhow::Error>(())
                            })();
                            self.error = result.err().map(|error| error.to_string());
                        }
                        if ui.button(tr("Insérer")).clicked() {
                            if !self.body.trim().is_empty()
                                && names.iter().all(|n| !self.fields[n].trim().is_empty())
                            {
                                let text = expand(&self.body, &self.fields);
                                append(draft, &text);
                                self.library = false;
                            } else {
                                self.error = Some("Complétez la consigne et les champs.".into());
                            }
                        }
                    });
                    if let Some(error) = &self.error {
                        ui.label(muted(error).color(colors(ui).orange));
                    }
                });
            self.library &= open;
        }
        if let Some(quote) = &mut self.quote {
            let mut open = true;
            let mut done = false;
            Window::new(tr("Citer une réponse"))
                .open(&mut open)
                .default_width(520.)
                .show(ctx, |ui| {
                    ui.label(muted("Sélectionnez le passage à citer."));
                    let selection = ScrollArea::vertical()
                        .max_height(280.)
                        .show(ui, |ui| {
                            TextEdit::multiline(&mut quote.text.as_str())
                                .font(TextStyle::Monospace)
                                .desired_width(f32::INFINITY)
                                .show(ui)
                        })
                        .inner;
                    if selection.response.has_focus()
                        && let Some(range) = selection.cursor_range
                    {
                        let range = range.as_sorted_char_range();
                        quote.selection = (!range.is_empty()).then_some(range);
                    }
                    if ui
                        .add_enabled(quote.selection.is_some(), Button::new("Citer la sélection"))
                        .clicked()
                        && let Some(range) = &quote.selection
                    {
                        let passage: String = quote
                            .text
                            .chars()
                            .skip(range.start)
                            .take(range.len())
                            .collect();
                        let formatted = passage
                            .lines()
                            .map(|line| format!("> {line}"))
                            .collect::<Vec<_>>()
                            .join("\n");
                        append(draft, &format!("{formatted}\n\n"));
                        done = true;
                    }
                });
            if done || !open {
                self.quote = None;
            }
        }
        if let Some(excerpt) = &mut self.excerpt {
            let mut open = true;
            let mut done = false;
            Window::new(tr("Extrait de fichier"))
                .open(&mut open)
                .default_width(580.)
                .show(ctx, |ui| {
                    ui.label(bold(&excerpt.name, 14.));
                    ui.horizontal(|ui| {
                        ui.label("De la ligne");
                        ui.add(DragValue::new(&mut excerpt.first).range(1..=excerpt.last));
                        ui.label("à la ligne");
                        ui.add(
                            DragValue::new(&mut excerpt.last)
                                .range(excerpt.first..=excerpt.lines.len()),
                        );
                    });
                    let text = excerpt.lines[excerpt.first - 1..excerpt.last].join("\n");
                    ScrollArea::vertical().max_height(260.).show(ui, |ui| {
                        ui.add(
                            Label::new(RichText::new(&text).monospace())
                                .wrap()
                                .selectable(true),
                        );
                    });
                    if ui.button("Insérer cet extrait").clicked() {
                        append(draft, &text);
                        done = true;
                    }
                });
            if done || !open {
                self.excerpt = None;
            }
        }
    }
}

fn append(draft: &mut String, text: &str) {
    if !draft.is_empty() && !draft.ends_with("\n\n") {
        draft.push_str("\n\n");
    }
    draft.push_str(text);
}

fn pieces(body: &str) -> impl Iterator<Item = (&str, Option<&str>)> {
    body.split_inclusive("}}").map(|chunk| {
        if let Some((before, name)) = chunk.strip_suffix("}}").and_then(|s| s.rsplit_once("{{"))
            && !name.is_empty()
            && name.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
        {
            (before, Some(name))
        } else {
            (chunk, None)
        }
    })
}

fn placeholders(body: &str) -> Vec<String> {
    let mut names = Vec::new();
    for (_, name) in pieces(body) {
        if let Some(name) = name
            && !names.iter().any(|existing| existing == name)
        {
            names.push(name.to_owned());
        }
    }
    names
}

fn expand(body: &str, values: &BTreeMap<String, String>) -> String {
    let mut result = String::new();
    for (before, name) in pieces(body) {
        result.push_str(before);
        if let Some(name) = name {
            if let Some(value) = values.get(name) {
                result.push_str(value);
            } else {
                result.push_str(&format!("{{{{{name}}}}}"));
            }
        }
    }
    result
}

#[test]
fn draft_storage_is_optional_and_template_values_expand_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut writing = Writing::default();
    writing.remember(Some(31), "À compléter");
    writing.save_drafts(dir.path(), true).unwrap();
    assert_eq!(Writing::load(dir.path()).draft(31), "À compléter");
    writing.save_drafts(dir.path(), false).unwrap();
    assert!(Writing::load(dir.path()).draft(31).is_empty());
    let body = "{{langage}} · {{langage}} · {{fonction}}";
    assert_eq!(placeholders(body), ["langage", "fonction"]);
    assert_eq!(
        expand(
            body,
            &BTreeMap::from([
                ("langage".into(), "{{fonction}}".into()),
                ("fonction".into(), "main".into()),
            ])
        ),
        "{{fonction}} · {{fonction}} · main"
    );
}
