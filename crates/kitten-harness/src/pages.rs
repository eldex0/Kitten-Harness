use super::*;

impl Harness {
    fn model_hint(&self) -> &'static str {
        if self.connections.active.is_some() {
            return "Connexion absente. Discussion en lecture seule.";
        }
        match self.selected.as_ref().map(Snapshot::name).as_deref() {
            Some("dialogue-fr") => {
                "Dialogue court en français. Essaie « salut » ou « ça va ? ». Ce modèle ne sait pas écrire un poème de manière fiable."
            }
            Some("documents") => {
                "Complétion de petites fonctions Rust. Dans Générer, essaie add ou double. Ce modèle ne maîtrise pas la conversation libre."
            }
            Some(_) => {
                "Modèle Mini expérimental. Essaie « salut » ou une addition en Rust selon le corpus. Les résultats dépendent de l’entraînement."
            }
            None => "Choisissez une sauvegarde dans Modèles ou ajoutez une connexion.",
        }
    }
    pub(super) fn form(&mut self, ui: &mut Ui) {
        ui.set_width(ui.available_width());
        eyebrow(ui, tr("Configuration"), colors(ui).mint);
        ui.add_space(6.);
        ui.add_enabled_ui(self.job.is_none(), |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 7.;
            ui.label(bold(tr("Point de départ"), 13.));
            let old = self.plan.mode;
            let mut mode = old;
            ComboBox::from_id_salt("start")
                .width(ui.available_width())
                .truncate()
                .height(200.)
                .selected_text(match old {
                    Mode::New => "Kitten Mini  ·  Depuis zéro",
                    Mode::Resume => "Reprendre une sauvegarde",
                    Mode::Adapt => "Nouvelle phase",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut mode, Mode::New, "Kitten Mini  ·  Depuis zéro");
                    ui.selectable_value(&mut mode, Mode::Resume, "Reprendre une sauvegarde");
                    ui.selectable_value(&mut mode, Mode::Adapt, "Nouvelle phase");
                });
            if old != mode {
                if mode == Mode::New {
                    self.plan = Plan::new(&self.root);
                } else if let Some(s) = self
                    .selected
                    .clone()
                    .filter(|s| s.resumable)
                    .or_else(|| self.models.iter().find(|s| s.resumable).cloned())
                {
                    self.plan.use_snapshot(&self.root, s, mode);
                } else {
                    self.notice =
                        Some(("Aucune sauvegarde d’entraînement disponible.".into(), true));
                }
            }
            if self.plan.mode != Mode::New {
                let mut next = None;
                ComboBox::from_id_salt("source")
                    .width(ui.available_width())
                    .truncate()
                    .selected_text(
                        self.plan
                            .source
                            .as_ref()
                            .map_or_else(String::new, Snapshot::title),
                    )
                    .show_ui(ui, |ui| {
                        for s in self.models.iter().filter(|s| s.resumable) {
                            if ui
                                .selectable_label(
                                    self.plan.source.as_ref().is_some_and(|x| x.dir == s.dir),
                                    s.title(),
                                )
                                .clicked()
                            {
                                next = Some(s.clone());
                            }
                        }
                    });
                if let Some(s) = next {
                    self.plan.use_snapshot(&self.root, s, mode);
                }
                ui.label(muted(if mode == Mode::Resume {
                    "Même corpus et état AdamW conservé."
                } else {
                    "Poids conservés, nouvel optimiseur."
                }));
            }
            ui.label(bold(tr("Données d’entraînement"), 13.));
            ui.horizontal(|ui| {
                let width = ui.available_width() - 50.;
                ComboBox::from_id_salt("corpus")
                    .width(width)
                    .truncate()
                    .selected_text(filename(&self.plan.data))
                    .show_ui(ui, |ui| {
                        for file in &self.files {
                            ui.selectable_value(&mut self.plan.data, file.clone(), filename(file));
                        }
                    })
                    .response
                    .on_hover_text(self.plan.data.display().to_string());
                #[cfg(windows)]
                if ui
                    .add_sized([40., 32.], Button::new("…"))
                    .on_hover_text("Choisir un fichier JSONL autorisé")
                    .clicked()
                    && self.dialog.is_none()
                {
                    self.dialog = Some(dialogs::Dialog::Dataset);
                }
            });
            if nav_link(ui, tr("Aperçu du corpus"), false).clicked() {
                self.training.preview(self.plan.data.clone());
            }
            ui.add_enabled_ui(mode != Mode::Resume, |ui| {
                ui.set_width(ui.available_width());
                ui.label(bold(tr("Objectif"), 13.));
                ComboBox::from_id_salt("stage")
                    .width(ui.available_width())
                    .truncate()
                    .selected_text(STAGES[self.plan.stage].1)
                    .show_ui(ui, |ui| {
                        for (i, (_, name)) in STAGES.iter().enumerate() {
                            ui.selectable_value(&mut self.plan.stage, i, *name);
                        }
                    });
            });
            ui.columns(2, |cols| {
                counter(
                    &mut cols[0],
                    if mode == Mode::Resume {
                        "Pas à ajouter"
                    } else {
                        tr("Nombre de pas")
                    },
                    &mut self.plan.steps,
                    1..=1_000_000,
                );
                counter(
                    &mut cols[1],
                    "Sauver tous les",
                    &mut self.plan.every,
                    1..=1_000_000,
                );
            });
            ui.add_enabled_ui(mode != Mode::Resume, |ui| {
                ui.set_width(ui.available_width());
                ui.columns(2, |cols| {
                    cols[0].add_enabled_ui(!self.plan.documents, |ui| {
                        counter(ui, tr("Taille du lot"), &mut self.plan.batch, 1..=64)
                    });
                    counter(&mut cols[1], tr("Séquence"), &mut self.plan.seq, 2..=2048);
                });
                ui.label(bold(tr("Taux d’apprentissage"), 13.));
                ui.add_sized(
                    [ui.available_width(), 34.],
                    DragValue::new(&mut self.plan.lr)
                        .speed(0.0001)
                        .range(0.000001..=1.)
                        .min_decimals(4)
                        .max_decimals(6),
                );
                if ui
                    .checkbox(&mut self.plan.documents, "Un document par fenêtre")
                    .changed()
                    && self.plan.documents
                {
                    self.plan.batch = 1;
                }
            });
        });
        ui.add_space(7.);
        ui.vertical_centered(|ui| {
            if let Some(Job {
                task: Task::Train { stopping, .. },
                ..
            }) = &self.job
            {
                if !stopping && pill_button(ui, tr("Arrêter et sauvegarder"), false).clicked() {
                    self.stop();
                }
            } else {
                ui.add_enabled_ui(self.job.is_none(), |ui| {
                    if nav_link(ui, tr("Vérifier le poste"), false).clicked() {
                        self.check_training(false);
                    }
                    if pill_button(ui, tr("Lancer l’entraînement"), true).clicked() {
                        self.check_training(true);
                    }
                });
            }
        });
        ui.add_space(3.);
        ui.vertical_centered(|ui| {
            ui.label(muted("Kitten Mini   ·   106 816 paramètres"));
        });
    }
    pub(super) fn monitor(&self, ui: &mut Ui) {
        let p = colors(ui);
        let data = &self.trace.points;
        let last = data.last();
        let current = last.map_or(self.plan.start(), |m| m.step);
        let target = match &self.job {
            Some(Job {
                task: Task::Train { target, .. },
                ..
            }) => Some(*target),
            _ => None,
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Suivi de la session")).font(theme::bold(17.)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                badge(
                    ui,
                    tr(&self.run_status),
                    if target.is_some() {
                        p.accent_bright
                    } else {
                        p.mint
                    },
                );
            });
        });
        ui.add_space(3.);
        let name = filename(&self.trace.session);
        let name = if name.is_empty() {
            "Aucune session".into()
        } else {
            session_label(&name)
        };
        let secs = last.map_or(0., |m| m.elapsed_s);
        ui.label(muted(format!("{name}    /    {secs:.1} s")));
        if let Some(target) = target {
            training_tools::guidance(ui, data, self.plan.start(), target);
            let done = current.saturating_sub(self.plan.start());
            let total = target.saturating_sub(self.plan.start()).max(1);
            let progress = done.min(total) as f32 / total as f32;
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 145.).max(40.);
                let (r, _) = ui.allocate_exact_size(vec2(width, 8.), Sense::hover());
                ui.painter().rect_filled(r, 4, p.selection);
                ui.painter().rect_filled(
                    Rect::from_min_size(r.min, vec2(width * progress, 8.)),
                    4,
                    p.accent_bright,
                );
                ui.label(
                    bold(format!("{} / {} pas", count(current), count(target)), 13.)
                        .color(p.accent_bright),
                );
            });
        }
        ui.add_space(3.);
        ui.columns(3, |cols| {
            metric(
                &mut cols[0],
                tr("Pas effectués"),
                last.map_or("—".into(), |m| count(m.step)),
            );
            metric(
                &mut cols[1],
                tr("Dernière perte"),
                last.map_or("—".into(), |m| format!("{:.3}", m.loss)),
            );
            metric(
                &mut cols[2],
                "Tokens / s",
                last.map_or("—".into(), |m| count(m.tokens_per_s.round() as usize)),
            );
        });
        ui.add_space(4.);
        ui.separator();
        plot(ui, data);
    }

    pub(super) fn preferences(&mut self, ui: &mut Ui) {
        ui.heading(RichText::new(tr("Paramètres")).font(theme::bold(21.)));
        ui.add_space(5.);
        ui.columns(2, |cols| {
            cols[0].vertical(|ui| self.display_settings(ui));
            cols[1].vertical(|ui| self.privacy_settings(ui));
        });
    }

    fn display_settings(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        card_frame(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            eyebrow(ui, tr("Apparence"), p.mint);
            ui.label(bold(tr("Langue de l’interface"), 14.));
            ComboBox::from_id_salt("interface-language")
                .selected_text(i18n::name(&self.prefs.locale))
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for (code, name) in i18n::LANGUAGES {
                        if ui
                            .selectable_label(self.prefs.locale == code, name)
                            .clicked()
                        {
                            self.prefs.locale = code.to_owned();
                            ui.ctx().request_repaint();
                        }
                    }
                });
            ui.horizontal(|ui| {
                for (light, name) in [(false, tr("Sombre")), (true, tr("Clair"))] {
                    if nav_link(ui, name, self.studio.light == light).clicked()
                        && let Err(e) = self.studio.set_theme(ui.ctx(), &self.root, light)
                    {
                        self.notice = Some((format!("Thème non enregistré. {e}"), true));
                    }
                }
            });
            ui.checkbox(&mut self.prefs.compact, tr("Mode compact"));
            ui.label(muted("Regrouper les réglages dans le panneau gauche."));
            ui.separator();
            ui.label(bold(tr("Onglet au démarrage"), 14.));
            ui.horizontal_wrapped(|ui| {
                for (page, name) in [
                    (Page::Chat, tr("Assistant")),
                    (Page::Training, tr("Entraîner l’IA")),
                    (Page::Models, tr("Modèles")),
                    (Page::Connections, tr("Connexions")),
                ] {
                    if nav_link(ui, name, self.prefs.start == page).clicked() {
                        self.prefs.start = page;
                    }
                }
            });
        });
        ui.add_space(8.);
        card_frame(ui).show(ui,|ui|{
                ui.set_width(ui.available_width());
                eyebrow(ui,tr("Moteur local"),p.accent_bright);
                ui.add_enabled_ui(self.job.is_none(),|ui|{
                    ui.horizontal(|ui|{
                        for (cuda,name) in [(false,"CPU"),(true,"CUDA")]{
                            if nav_link(ui,name,self.prefs.cuda==cuda).clicked(){self.prefs.cuda=cuda;}
                        }
                    });
                });
                ui.label(muted("CUDA nécessite une carte NVIDIA, ses pilotes et le toolkit CUDA avec NVRTC. Pour une première utilisation, choisissez CPU."));
                counter(ui,tr("Tokens maximum"),&mut self.prefs.limit,1..=1024);
                ui.checkbox(&mut self.prefs.grammar,tr("Expression Rust guidée"));
                ui.label(muted("Pour générer, corriger ou évaluer de petites expressions entières."));
            });
    }

    fn privacy_settings(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        card_frame(ui).show(ui,|ui|{
                ui.set_width(ui.available_width());
                eyebrow(ui,tr("Confidentialité"),p.mint);
                ui.add_enabled_ui(self.job.is_none(),|ui|{
                    if ui.checkbox(&mut self.prefs.remember,tr("Enregistrer les discussions sur ce PC")).changed(){
                        self.new_chat();
                    }
                });
                ui.label(muted("Les messages sont enregistrés en clair dans runs/history. N’y collez aucun secret. Changer cette option ouvre une nouvelle discussion et conserve les fichiers existants."));
                ui.add_enabled_ui(self.prefs.remember, |ui| {
                    ui.checkbox(&mut self.prefs.keep_drafts, tr("Conserver les brouillons sur ce PC"));
                });
                ui.label(muted("Pour supprimer une discussion, ouvrez-la depuis l’historique puis cliquez sur Supprimer."));
                ui.separator();
                ui.label(bold(tr("Dossier des données locales"),14.));
                let path=self.root.join("runs").display().to_string();
                ui.add(Label::new(muted(&path)).truncate()).on_hover_text(&path);
                if ui.small_button(tr("Copier le chemin")).clicked(){ui.ctx().copy_text(path);}
            });
        ui.add_space(8.);
        card_frame(ui).show(ui,|ui|{
                ui.set_width(ui.available_width());
                eyebrow(ui,tr("À propos"),p.orange);
                ui.label(RichText::new("Kitten Harness").font(theme::bold(18.)));
                badge(ui,env!("CARGO_PKG_VERSION"),p.mint);
                ui.label(muted("Kitten Mini est un prototype pédagogique. Dialogue-fr reconnaît quelques salutations. Documents complète de courts exemples Rust. Vérifiez ses réponses."));
                ui.label(muted("L’outil Évaluer nécessite rustc. Kitten Mini fonctionne hors ligne. Les profils externes transmettent vos demandes au serveur choisi."));
            });
    }

    pub(super) fn tools(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        card_frame(ui).show(ui, |ui| {
            eyebrow(ui, tr("Outils"), p.mint);
            ui.add_space(4.);
            ui.add_enabled_ui(self.job.is_none(), |ui| {
                for (index, (_, name)) in TOOLS.iter().enumerate() {
                    if index == 4 && self.connections.active.is_some() {
                        continue;
                    }
                    if row_widget(ui, tr(name), index == self.tool, p.mint).clicked() {
                        self.tool = index;
                    }
                }
            });
        });
        ui.add_space(10.);
        card_frame(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            eyebrow(ui, tr("Exemples"), p.accent_bright);
            ui.add_space(4.);
            if self.tool == 4 {
                ui.label(muted(
                    "Trois fonctions Rust et deux corrections, vérifiées avec rustc.",
                ));
            } else {
                let examples = match self.tool {
                    1 => [
                        "fn add(a: i32, b: i32) -> i32 {",
                        "fn double(x: i32) -> i32 {",
                    ],
                    2 => [
                        "fn add(a: i32, b: i32) -> i32 { a - b }",
                        "fn sub(a: i32, b: i32) -> i32 { a + b }",
                    ],
                    3 => [
                        "fn double(x: i32) -> i32 { x + x }",
                        "fn square(x: i32) -> i32 { x * x }",
                    ],
                    _ if self.connections.active.is_some() => [
                        "Présente-toi en une phrase.",
                        "Explique la récursivité avec un exemple.",
                    ],
                    _ => ["Bonjour", "Ça va ?"],
                };
                for example in examples {
                    if ui
                        .add(Button::new(RichText::new(example).monospace().size(13.)).wrap())
                        .on_hover_text("Insérer dans la zone de saisie")
                        .clicked()
                    {
                        self.prompt = example.to_owned();
                    }
                }
            }
        });
        ui.add_space(10.);
        self.history_panel(ui);
    }

    pub(super) fn sessions(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        card_frame(ui).show(ui, |ui| {
            eyebrow(ui, tr("Sessions"), p.mint);
            ui.add_space(4.);
            if row_widget(
                ui,
                "Toutes les sessions",
                self.studio.filter.is_none(),
                p.mint,
            )
            .clicked()
            {
                self.studio.filter = None;
            }
            let mut shown = std::collections::HashSet::new();
            for s in &self.models {
                let name = s.name();
                if shown.insert(name.clone())
                    && row_widget(
                        ui,
                        &session_label(&name),
                        self.studio.filter.as_ref() == Some(&name),
                        p.mint,
                    )
                    .on_hover_text(s.session().display().to_string())
                    .clicked()
                {
                    self.studio.filter = Some(name);
                }
            }
        });
    }

    pub(super) fn inspector(&mut self, ui: &mut Ui, page: Page) {
        let p = colors(ui);
        if page == Page::Training {
            card_frame(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                eyebrow(ui, tr("Sauvegardes"), p.accent_bright);
                ui.add_space(6.);
                let mut list = self
                    .models
                    .iter()
                    .filter(|s| s.session() == self.trace.session)
                    .collect::<Vec<_>>();
                list.sort_by_key(|s| std::cmp::Reverse(s.state.step));
                if list.is_empty() {
                    ui.label(muted("Les sauvegardes de la session apparaîtront ici."));
                }
                for s in list.into_iter().take(3) {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(bold(format!("Pas {}", count(s.state.step)), 14.));
                        if let Some(v) = self
                            .trace
                            .points
                            .iter()
                            .rev()
                            .find(|m| m.step == s.state.step)
                            .and_then(|m| m.validation_loss)
                        {
                            ui.label(muted(format!("Validation  {v:.3}")));
                        }
                    });
                    ui.add_enabled_ui(self.job.is_none() && s.resumable, |ui| {
                        if pill_button(ui, tr("Reprendre"), false).clicked() {
                            self.plan.use_snapshot(&self.root, s.clone(), Mode::Resume);
                            self.notice = None;
                        }
                    });
                    ui.separator();
                }
                if nav_link(ui, "Tout voir", false).clicked() {
                    self.studio.filter = None;
                    self.page = Page::Models;
                }
            });
            return;
        }
        card_frame(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            eyebrow(ui, tr("Modèle actif"), p.accent_bright);
            ui.add_space(6.);
            if page == Page::Chat {
                self.provider_picker(ui);
            }
            if page == Page::Chat && self.connections.active.is_some() {
                if let Some(c) = self.connections.current() {
                    ui.add(Label::new(bold(&c.model, 15.)).wrap());
                    ui.add(Label::new(muted(&c.base)).wrap());
                    if !c.local() {
                        ui.label(
                            muted("Envoi à un service distant. Des frais peuvent s’appliquer.")
                                .color(p.orange),
                        );
                    }
                } else {
                    ui.label(muted("Connexion absente · Lecture seule"));
                }
            } else if let Some(s) = &self.selected {
                ui.label(RichText::new("Kitten Mini").font(theme::bold(17.)));
                ui.label(muted(s.title()))
                    .on_hover_text(s.dir.display().to_string());
                ui.label(muted("106 816 paramètres   /   FP32"));
                ui.add_space(4.);
                if page == Page::Models && pill_button(ui, "Ouvrir l’assistant", true).clicked() {
                    self.page = Page::Chat;
                }
            } else {
                ui.label(muted("Aucun modèle chargé"));
            }
            if page == Page::Chat {
                ui.horizontal_wrapped(|ui| {
                    if nav_link(ui, tr("Ajouter un modèle"), false).clicked() {
                        self.page = Page::Connections;
                    }
                    if nav_link(ui, tr("Modèles"), false).clicked() {
                        self.page = Page::Models;
                    }
                });
            }
        });
        if page == Page::Chat {
            ui.add_space(10.);
            card_frame(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                eyebrow(ui, tr("Génération"), p.orange);
                ui.add_space(6.);
                if self.connections.active.is_some() {
                    counter(
                        ui,
                        tr("Tokens maximum"),
                        &mut self.connections.limit,
                        1..=32768,
                    );
                    return;
                }
                counter(ui, tr("Tokens maximum"), &mut self.prefs.limit, 1..=1024);
                if matches!(self.tool, 1 | 2 | 4) {
                    ui.checkbox(&mut self.prefs.grammar, tr("Expression Rust guidée"));
                }
            });
        }
    }

    pub(super) fn library(&mut self, ui: &mut Ui) {
        if self.comparison.open {
            self.compare_page(ui);
            return;
        }
        let p = colors(ui);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr("Sauvegardes locales")).font(theme::bold(17.)));
            if nav_link(ui, "Ajouter un modèle tiers", false).clicked() {
                self.page = Page::Connections;
            }
            if nav_link(ui, tr("Comparer"), false).clicked() {
                self.comparison.open = true;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if pill_button(ui, tr("Actualiser"), false).clicked() {
                    self.refresh();
                }
            });
        });
        ui.separator();
        let mut pick = None;
        ScrollArea::vertical()
            .id_salt(("snapshots", &self.studio.filter))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut visible = 0;
                for s in &self.models {
                    if self
                        .studio
                        .filter
                        .as_ref()
                        .is_some_and(|name| s.name() != *name)
                    {
                        continue;
                    }
                    visible += 1;
                    ui.horizontal(|ui| {
                        let width = ui.available_width();
                        let active = self.connections.active.is_none()
                            && self.selected.as_ref().is_some_and(|sel| sel.dir == s.dir);
                        ui.vertical(|ui| {
                            ui.set_width((width - 227.).max(96.));
                            ui.add(
                                Label::new(bold(s.title(), 14.).color(if active {
                                    p.mint
                                } else {
                                    p.text
                                }))
                                .truncate(),
                            )
                            .on_hover_text(s.dir.display().to_string());
                            let label = if s.resumable {
                                "Mini  /  FP32  /  AdamW"
                            } else {
                                "Mini  /  Inférence uniquement"
                            };
                            ui.label(muted(if active {
                                format!("Actif   ·   {label}")
                            } else {
                                label.to_owned()
                            }));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_enabled_ui(self.job.is_none(), |ui| {
                                if pill_button(ui, tr("Utiliser"), active).clicked() {
                                    pick = Some((s.clone(), false));
                                }
                                ui.add_enabled_ui(s.resumable, |ui| {
                                    if nav_link(ui, tr("Reprendre"), false).clicked() {
                                        pick = Some((s.clone(), true));
                                    }
                                });
                            });
                        });
                    });
                    ui.separator();
                }
                if visible == 0 {
                    ui.label(muted("Aucune sauvegarde disponible pour cette sélection."));
                }
            });
        if let Some((s, resume)) = pick {
            self.notice = None;
            if resume {
                self.trace = Trace::open(s.session().to_owned());
                self.run_status = "Historique".into();
                self.plan.use_snapshot(&self.root, s, Mode::Resume);
                self.page = Page::Training;
            } else {
                self.selected = Some(s);
                self.connections.active = None;
                self.new_chat();
                self.page = Page::Chat;
            }
        }
    }

    pub(super) fn chat(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr(TOOLS[self.tool].1)).font(theme::bold(17.)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(self.job.is_none(), |ui| {
                    if pill_button(ui, tr("Nouvelle discussion"), false).clicked() {
                        self.new_chat();
                        self.notice = None;
                    }
                });
            });
        });
        self.variant_controls(ui);
        let context_start = self.context_start();
        if self.tool == 0 && context_start > 0 {
            ui.label(
                muted(format!(
                    "{} message(s) hors du contexte du prochain envoi",
                    context_start
                ))
                .color(p.orange),
            );
        }
        ui.separator();
        let evaluate = self.tool == 4;
        let mut edit = None;
        let jump = self.history.jump.take();
        let height = (ui.available_height() - if evaluate { 65. } else { 192. }).max(60.);
        let mut quote = None;
        let mut retry = None;
        ScrollArea::vertical()
            .id_salt("conversation")
            .max_height(height)
            .auto_shrink([false, false])
            .stick_to_bottom(jump.is_none())
            .show(ui, |ui| {
                if self.messages.is_empty() {
                    ui.add_space(((height - 154.) / 2.).max(0.));
                    ui.vertical_centered(|ui| {
                        ui.image((self.studio.icon.id(), Vec2::splat(56.)));
                        ui.label(
                            RichText::new(
                                self.connections
                                    .current()
                                    .map_or("Kitten Mini", |p| p.name.as_str()),
                            )
                            .font(theme::bold(19.)),
                        );
                        ui.label(muted(
                            [
                                "Envoyez un message pour commencer.",
                                "Saisissez le début du code à compléter.",
                                "Collez le code à corriger.",
                                "Collez le code à expliquer.",
                                "Évaluez le modèle sur cinq exercices Rust.",
                            ][self.tool],
                        ));
                        ui.label(
                            muted(if let Some(c) = self.connections.current() {
                                format!("{} · {}", c.model, c.base)
                            } else {
                                self.model_hint().to_owned()
                            })
                            .size(11.5),
                        );
                    });
                }
                for (i, m) in self.messages.iter().enumerate() {
                    let excluded = self.tool == 0 && i < context_start;
                    ui.horizontal_wrapped(|ui| {
                        let label = if m.label == "Vous" {
                            tr("Vous")
                        } else {
                            &m.label
                        };
                        ui.label(bold(label, 14.).color(if m.label == "Vous" {
                            p.mint
                        } else {
                            p.accent_bright
                        }));
                        ui.label(muted(&m.detail));
                        if excluded {
                            ui.label(muted("Hors contexte").color(p.orange));
                        }
                        if ui.small_button(tr("Copier")).clicked() {
                            ui.ctx().copy_text(m.text.clone());
                        }
                        if m.label != "Vous"
                            && self.job.is_none()
                            && ui.small_button(tr("Citer")).clicked()
                        {
                            quote = Some(m.text.clone());
                        }
                        if (m.detail.contains("fin=limite")
                            || m.detail == "Réponse limitée en tokens")
                            && let Some(previous) = self.messages[..i]
                                .iter()
                                .rposition(|msg| msg.label == "Vous")
                        {
                            ui.label(muted("Limite de tokens atteinte").color(p.orange));
                            if self.job.is_none()
                                && self.can_chat()
                                && ui.small_button("Préparer un nouvel essai").clicked()
                            {
                                retry = Some(previous);
                            }
                        }
                        if m.label == "Vous"
                            && self.job.is_none()
                            && self.can_chat()
                            && ui
                                .small_button(tr("Modifier"))
                                .on_hover_text("Créer une variante sans modifier l’original")
                                .clicked()
                        {
                            edit = Some(i);
                        }
                    });
                    let body = code_blocks::message(ui, &m.text);
                    if jump == Some(i) {
                        ui.scroll_to_rect(
                            Rect::from_min_size(body.min, vec2(1., 18.)),
                            Some(Align::Center),
                        );
                    }
                    ui.add_space(7.);
                }
                if matches!(
                    self.job,
                    Some(Job {
                        task: Task::Answer { .. },
                        ..
                    })
                ) {
                    ui.spinner();
                    if let Some(live) = &self.generation {
                        let text = live.text();
                        if text.is_empty() {
                            ui.label(muted("Génération en cours…"));
                        } else {
                            code_blocks::message(ui, &text);
                        }
                    }
                }
            });
        ui.separator();
        let editor = Id::new("harness-prompt");
        if let Some(text) = quote {
            self.writing.quote(text);
        }
        if let Some(i) = edit.or(retry) {
            self.edit_message(i);
            if retry.is_some() {
                if self.connections.active.is_some() {
                    self.connections.limit = (self.connections.limit * 2).min(32768);
                } else if let Some(s) = &self.selected {
                    let used = s.state.tokenizer.encode(&self.prompt).len();
                    let available = s.context().saturating_sub(used + 2).clamp(1, 1024);
                    self.prefs.limit = self.prefs.limit.max((self.prefs.limit * 2).min(available));
                }
                self.notice = Some((
                    "Relisez la demande et ajustez les tokens maximum avant d’envoyer.".into(),
                    false,
                ));
            }
            ui.memory_mut(|m| m.request_focus(editor));
            ui.ctx().request_repaint();
        }
        let ready = self.job.is_none() && self.can_chat();
        let shortcut = !evaluate
            && ready
            && ui.memory(|m| m.has_focus(editor))
            && ui.input_mut(|input| input.consume_key(Modifiers::CTRL, Key::Enter));
        if !evaluate {
            let mut fork = None;
            ui.add_enabled_ui(self.job.is_none(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button(tr("Consignes")).clicked() {
                        self.writing.open_library();
                    }
                    #[cfg(windows)]
                    if ui.small_button(tr("Joindre un extrait")).clicked() && self.dialog.is_none()
                    {
                        self.dialog = Some(dialogs::Dialog::Excerpt);
                    }
                    if !self.messages.is_empty() {
                        ui.menu_button("Copier vers un modèle", |ui| {
                            for model in &self.models {
                                if self.connections.active.is_none()
                                    && self.selected.as_ref().is_some_and(|s| s.dir == model.dir)
                                {
                                    continue;
                                }
                                if ui.button(model.title()).clicked() {
                                    fork = Some(model.clone());
                                    ui.close();
                                }
                            }
                        });
                    }
                });
            });
            if let Some(model) = fork {
                self.copy_with_model(model);
            }
            Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1_f32, p.border))
                .inner_margin(10)
                .corner_radius(14)
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("prompt")
                        .max_height(60.)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add(
                                TextEdit::multiline(&mut self.prompt)
                                    .id(editor)
                                    .font(TextStyle::Monospace)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(3)
                                    .frame(false)
                                    .hint_text(if self.tool == 0 {
                                        tr("Votre message…  (Ctrl + Entrée pour envoyer)")
                                    } else {
                                        tr("Votre extrait de code…")
                                    }),
                            );
                        });
                });
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if matches!(
                self.job,
                Some(Job {
                    task: Task::Answer { .. },
                    ..
                })
            ) && self.generation.is_some()
            {
                if pill_button(ui, tr("Interrompre"), false).clicked() {
                    self.stop_answer();
                }
                return;
            }
            ui.add_enabled_ui(ready, |ui| {
                let caption = if evaluate {
                    tr("Évaluer")
                } else if self.connections.current().is_some_and(|p| !p.local()) {
                    tr("Envoyer à l’API")
                } else {
                    tr("Envoyer")
                };
                if (pill_button(ui, caption, true).clicked() || shortcut)
                    && let Err(e) = self.send()
                {
                    self.notice = Some((e.to_string(), true));
                }
            });
            #[cfg(windows)]
            if self.job.is_none()
                && !self.messages.is_empty()
                && nav_link(ui, tr("Exporter (.txt)"), false).clicked()
                && self.dialog.is_none()
            {
                self.dialog = Some(dialogs::Dialog::Export(history::transcript(&self.messages)));
            }
        });
    }
}
