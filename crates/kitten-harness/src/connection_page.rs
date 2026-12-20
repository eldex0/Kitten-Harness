use super::*;
use connections::{Editor, OLLAMA_BASE, PRESETS};

enum Action {
    Use(String),
    Edit(usize),
    Remove(usize),
    Mini,
}

impl Harness {
    pub(super) fn can_chat(&self) -> bool {
        if self.connections.active.is_some() {
            self.connections.current().is_some()
        } else {
            self.selected.is_some()
        }
    }

    fn switch_provider(&mut self, route: Option<String>) {
        if self.connections.active != route {
            self.new_chat();
            self.tool = 0;
            self.connections.active = route;
        }
        self.notice = None;
        self.page = Page::Chat;
    }

    pub(super) fn provider_picker(&mut self, ui: &mut Ui) {
        let mut pick = None;
        ui.add_enabled_ui(self.job.is_none(), |ui| {
            let title = self
                .connections
                .current()
                .map(|p| p.model.as_str())
                .unwrap_or(if self.connections.active.is_some() {
                    "Profil absent"
                } else {
                    "Kitten Mini"
                });
            ComboBox::from_id_salt("provider")
                .selected_text(title)
                .width(ui.available_width())
                .truncate()
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(self.connections.active.is_none(), "Kitten Mini")
                        .clicked()
                    {
                        pick = Some(None);
                    }
                    for p in &self.connections.profiles {
                        let route = p.route();
                        if ui
                            .selectable_label(
                                self.connections.active.as_ref() == Some(&route),
                                format!("{} · {}", p.name, p.model),
                            )
                            .clicked()
                        {
                            pick = Some(Some(route));
                        }
                    }
                });
        });
        if let Some(route) = pick {
            self.switch_provider(route);
        }
    }

    pub(super) fn connections_page(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr("Connexions IA")).font(theme::bold(21.)));
        });
        ui.label(muted("Ajoutez un modèle tiers à l’Assistant. Choisissez un moteur sur ce PC ou un fournisseur avec clé API."));
        ui.add_space(8.);
        let mut action = None;
        let mut save = false;
        let busy = self.job.is_some();
        #[cfg(windows)]
        let importing = self.connections.import.running();
        #[cfg(not(windows))]
        let importing = false;
        ui.columns(2,|cols|{
            cols[0].vertical(|ui|{
                card_frame(ui).show(ui,|ui|{
                    ui.set_width(ui.available_width());
                    let editor=&mut self.connections.editor;
                    eyebrow(ui,if editor.editing{"Modifier la connexion"}else{tr("Ajouter un modèle")},p.accent_bright);
                    ui.add_space(4.);
                    let testing=editor.pending.is_some();
                    ui.add_enabled_ui(!testing && !importing,|ui|{
                        ui.set_width(ui.available_width());
                        if !editor.editing{
                            for (label,select) in [(tr("Modèles locaux"),false),(tr("Fournisseurs avec clé API"),true)]{
                                ui.label(bold(label,13.));
                                ui.horizontal_wrapped(|ui|{
                                    ui.spacing_mut().item_spacing.x=3.;
                                    for (i,preset) in PRESETS.iter().enumerate().filter(|(_,p)|p.requires_key==select && !p.base.is_empty()){
                                        if nav_link(ui,preset.name,i==editor.preset).clicked() && i!=editor.preset{
                                            *editor=Editor::new(i);
                                        }
                                    }
                                });
                            }
                            let custom=PRESETS.len()-1;
                            if nav_link(ui,tr(PRESETS[custom].name),editor.preset==custom).clicked() && editor.preset!=custom {
                                *editor=Editor::new(custom);
                            }
                        }
                        field(ui,tr("Nom du profil"),&mut editor.draft.name,"Mon serveur");
                        ui.label(bold(tr("Adresse de base"),13.));
                        if PRESETS[editor.preset].base.is_empty() && !editor.editing{
                            if ui.add(TextEdit::singleline(&mut editor.draft.base).desired_width(f32::INFINITY).hint_text("https://serveur.exemple/v1")).changed(){
                                editor.secret=Default::default();
                                editor.secret_widget=uuid::Uuid::new_v4();
                                editor.available.clear();
                                editor.status=None;
                            }
                        }else{
                            ui.add(Label::new(muted(&editor.draft.base)).wrap());
                        }
                        if editor.draft.local(){
                            ui.label(muted("Démarrez le moteur sur ce PC. Détectez un modèle déjà disponible ou indiquez son nom.").color(p.mint));
                        }else{
                            ui.label(muted("Serveur distant · Vérifiez le domaine avant de transmettre une clé. Les appels peuvent être facturés.").color(p.orange));
                        }
                        ui.label(bold(if editor.draft.auth{"Clé API enregistrée dans Windows"}else{tr("Clé API")},13.));
                        let hint=if editor.draft.auth{"Laisser vide pour conserver la clé"}else if PRESETS[editor.preset].requires_key{"Clé personnelle du fournisseur"}else{"Facultative si le serveur le permet"};
                        if ui.add(TextEdit::singleline(&mut *editor.secret).id_salt(("api-key",editor.secret_widget)).password(true)
                            .desired_width(f32::INFINITY).hint_text(hint)).changed(){
                            editor.status=None;
                            editor.available.clear();
                        }
                        ui.add_space(4.);
                        let list_label=if editor.draft.local(){tr("Détecter les modèles locaux")}else{tr("Tester et lister les modèles")};
                        if pill_button(ui,list_label,false).clicked() && let Err(e)=editor.test(){
                            editor.status=Some((e.to_string(),true));
                        }
                        #[cfg(windows)]
                        if editor.draft.base == OLLAMA_BASE && !editor.editing && editor.secret.is_empty() {
                            if ui.small_button(tr("Importer un fichier GGUF…")).clicked() && self.dialog.is_none() {
                                self.dialog=Some(dialogs::Dialog::Gguf);
                            }
                            ui.label(muted("Fichier GGUF unique. Ollama doit être lancé et disposer d’assez d’espace disque.").size(11.5));
                        }
                        if !editor.draft.local() {
                            ui.label(muted("Le test envoie la clé au serveur indiqué, sans message.").size(11.5));
                        }
                        if let Some((msg,err))=&editor.status{ui.label(muted(msg).color(if *err{p.orange}else{p.mint}));}
                        if !editor.available.is_empty(){
                            if editor.available.len()>5 {
                                ui.add(TextEdit::singleline(&mut editor.filter).desired_width(f32::INFINITY).hint_text(tr("Filtrer les modèles…")));
                            }
                            let filter=editor.filter.trim().to_lowercase();
                            ComboBox::from_id_salt("models-api").width(ui.available_width()).truncate().height(220.)
                            .selected_text("Choisir dans la liste").show_ui(ui,|ui|{
                                for id in editor.available.iter().filter(|id|filter.is_empty() || id.to_lowercase().contains(&filter)){
                                    ui.selectable_value(&mut editor.draft.model,id.clone(),id);
                                }
                            });
                        }
                        field(ui,tr("Identifiant du modèle"),&mut editor.draft.model,"Nom exact fourni par le serveur");
                        ui.checkbox(&mut editor.draft.stream, tr("Afficher les réponses en direct"))
                            .on_hover_text("Décochez si le serveur ne propose pas de flux SSE.");
                        ui.add_space(6.);
                        ui.horizontal_wrapped(|ui|{
                            ui.add_enabled_ui(!busy && editor.pending.is_none(),|ui|{
                                save=pill_button(ui,tr("Enregistrer et utiliser"),true).clicked();
                            });
                            if nav_link(ui,tr("Annuler"),false).clicked(){*editor=Editor::new(0);}
                        });
                    });
                    if testing{ui.horizontal(|ui|{ui.spinner();ui.label(muted(tr("Recherche des modèles…")));});}
                    if importing{ui.horizontal(|ui|{ui.spinner();ui.label(muted("Importation dans Ollama…"));});}
                });
            });
            cols[1].vertical(|ui|{
                card_frame(ui).show(ui,|ui|{
                    ui.set_width(ui.available_width());
                    eyebrow(ui,tr("Mes connexions"),p.mint);
                    ui.add_space(6.);
                    ui.add_enabled_ui(!busy && !importing,|ui|{
                        ui.horizontal_wrapped(|ui|{
                            ui.label(bold("Kitten Mini",16.));
                            if self.connections.active.is_none(){badge(ui,"Actif",p.mint);}
                            else if nav_link(ui,"Revenir à Mini",false).clicked(){action=Some(Action::Mini);}
                        });
                        ui.label(muted("Moteur intégré · Sans clé API"));
                        for (i,profile) in self.connections.profiles.iter().enumerate(){
                            ui.separator();
                            ui.horizontal_wrapped(|ui|{
                                ui.label(bold(&profile.name,15.));
                                if self.connections.active.as_ref()==Some(&profile.route()){badge(ui,"Actif",p.mint);}
                                if profile.local(){badge(ui,"Local",p.mint);}else{badge(ui,"Distant",p.orange);}
                            });
                            ui.add(Label::new(muted(&profile.model)).wrap());
                            ui.add(Label::new(muted(&profile.base).size(12.)).wrap());
                            if self.connections.confirm==Some(i){
                                ui.label(muted("Retirer le profil et sa clé de Windows ? Les discussions resteront consultables.").color(p.orange));
                                ui.horizontal_wrapped(|ui|{
                                    if ui.button("Confirmer").clicked(){action=Some(Action::Remove(i));}
                                    if ui.button(tr("Annuler")).clicked(){self.connections.confirm=None;}
                                });
                            }else{
                                ui.horizontal_wrapped(|ui|{
                                    ui.spacing_mut().item_spacing.x=2.;
                                    if nav_link(ui,tr("Utiliser"),false).clicked(){action=Some(Action::Use(profile.route()));}
                                    if nav_link(ui,tr("Modifier"),false).clicked(){action=Some(Action::Edit(i));}
                                    if nav_link(ui,tr("Retirer"),false).clicked(){self.connections.confirm=Some(i);}
                                });
                            }
                        }
                    });
                });
                ui.add_space(10.);
                card_frame(ui).show(ui,|ui|{
                    ui.set_width(ui.available_width());
                    eyebrow(ui,tr("Confidentialité"),p.accent_bright);
                    ui.label(muted("Les clés sont conservées dans le Gestionnaire d’identifiants Windows. Seuls les paramètres de connexion sont enregistrés dans runs/connections.json."));
                    ui.label(muted("Changer de modèle ouvre une nouvelle discussion. En mode Discussion, chaque envoi inclut jusqu’à six messages précédents de cet échange."));
                    ui.label(muted("Pour changer d’adresse, créez un nouveau profil. Le serveur choisi peut transmettre les requêtes à un autre service."));
                });
            });
        });
        if save {
            match self.connections.save(&self.root) {
                Ok(route) => action = Some(Action::Use(route)),
                Err(e) => self.connections.editor.status = Some((e.to_string(), true)),
            }
        }
        match action {
            Some(Action::Use(route)) => self.switch_provider(Some(route)),
            Some(Action::Mini) => self.switch_provider(None),
            Some(Action::Edit(i)) => {
                self.connections.confirm = None;
                self.connections.editor = Editor::edit(self.connections.profiles[i].clone());
            }
            Some(Action::Remove(i)) => {
                let active =
                    self.connections.active.as_ref() == Some(&self.connections.profiles[i].route());
                match self.connections.remove(&self.root, i) {
                    Ok(()) => {
                        if active {
                            self.connections.active = None;
                            self.new_chat();
                            self.tool = 0;
                        }
                        self.notice = Some(("Connexion retirée.".into(), false));
                    }
                    Err(e) => self.notice = Some((e.to_string(), true)),
                }
            }
            None => {}
        }
    }
}

fn field(ui: &mut Ui, label: &str, value: &mut String, hint: &str) {
    ui.label(bold(label, 13.));
    ui.add(
        TextEdit::singleline(value)
            .desired_width(f32::INFINITY)
            .hint_text(hint),
    );
}
