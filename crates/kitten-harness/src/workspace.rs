//! Window layout shared by the three Harness pages.
use super::*;
use eframe::egui;
use std::path::Path;

pub fn icon_data() -> IconData {
    IconData {
        rgba: include_bytes!(concat!(env!("OUT_DIR"), "/icon-256.rgba")).to_vec(),
        width: 256,
        height: 256,
    }
}

pub(super) struct Studio {
    backdrop: TextureHandle,
    pub(super) icon: TextureHandle,
    pub(super) filter: Option<String>,
    pub(super) light: bool,
    #[cfg(windows)]
    rounded: Option<crate::window_chrome::Corners>,
}

impl Studio {
    pub(super) fn new(ctx: &Context, root: &Path) -> Self {
        let light = std::fs::read_to_string(root.join("runs/harness-theme.txt"))
            .as_deref()
            .is_ok_and(|s| s == "light");
        theme::install_fonts(ctx);
        theme::apply(ctx, light);
        Self {
            backdrop: theme::backdrop_texture(ctx, light),
            icon: ctx.load_texture(
                "kitten",
                ColorImage::from_rgba_unmultiplied([256, 256], &icon_data().rgba),
                TextureOptions::LINEAR,
            ),
            light,
            filter: None,
            #[cfg(windows)]
            rounded: None,
        }
    }

    pub(super) fn set_theme(
        &mut self,
        ctx: &Context,
        root: &Path,
        light: bool,
    ) -> std::io::Result<()> {
        self.light = light;
        theme::apply(ctx, light);
        self.backdrop = theme::backdrop_texture(ctx, light);
        ctx.request_repaint();
        let dir = root.join("runs");
        std::fs::create_dir_all(&dir)?;
        std::fs::write(
            dir.join("harness-theme.txt"),
            if light { "light" } else { "dark" },
        )
    }
    fn title_bar(&self, ctx: &egui::Context) -> bool {
        let mut close = false;
        egui::TopBottomPanel::top("title_bar")
            .exact_height(34.0)
            .show_separator_line(false)
            .frame(Frame::new().fill(Color32::TRANSPARENT))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let handle = ui.interact(rect, ui.id().with("title_drag"), Sense::click_and_drag());
                if handle.double_clicked() {
                    let maximized = ui
                        .ctx()
                        .input(|input| input.viewport().maximized.unwrap_or(false));
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                } else if handle.drag_started() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                ui.horizontal_centered(|ui| {
                    ui.add_space(8.0);
                    ui.image((self.icon.id(), Vec2::splat(16.)));
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Kitten Harness")
                            .font(theme::semibold(11.5))
                            .color(colors(ui).dim),
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close = theme::window_control(ui, theme::WindowGlyph::Close).clicked();
                        let maximized = ui
                            .ctx()
                            .input(|input| input.viewport().maximized.unwrap_or(false));
                        let glyph = if maximized {
                            theme::WindowGlyph::Restore
                        } else {
                            theme::WindowGlyph::Maximize
                        };
                        if theme::window_control(ui, glyph).clicked() {
                            ui.ctx()
                                .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                        }
                        if theme::window_control(ui, theme::WindowGlyph::Minimize).clicked() {
                            ui.ctx()
                                .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                        // Breathing room so the close button does not hug the edge.
                        ui.add_space(16.0);
                    });
                });
            });
        close
    }

    #[cfg(windows)]
    fn enforce_frameless(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GWL_STYLE, GetWindowLongPtrW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
            SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WS_CAPTION, WS_MAXIMIZEBOX,
            WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
        };

        let Ok(handle) = frame.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(win32) = handle.as_raw() else {
            return;
        };
        let hwnd = win32.hwnd.get() as *mut core::ffi::c_void;
        // winit may reapply the caption bits when it updates the window state.
        // Keep the taskbar controls and native resizing on Studio's own HWND.
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            if style & WS_CAPTION != 0 {
                let frameless = (style & !WS_CAPTION)
                    | WS_POPUP
                    | WS_THICKFRAME
                    | WS_SYSMENU
                    | WS_MINIMIZEBOX
                    | WS_MAXIMIZEBOX;
                SetWindowLongPtrW(hwnd, GWL_STYLE, frameless as isize);
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
                self.rounded = None;
                ctx.request_repaint();
            }
        }

        let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
        let size = (ctx.viewport_rect().size() * ctx.pixels_per_point()).round();
        if !self
            .rounded
            .is_some_and(|corners| corners.matches(maximized, size))
        {
            self.rounded = crate::window_chrome::apply_rounded_corners(hwnd, maximized, size);
        }
    }

    /// A frameless window loses the OS resize border, so the outer pixels of the
    /// viewport act as grips.
    fn window_edges(&self, ctx: &egui::Context) {
        use egui::viewport::ResizeDirection;
        if ctx.input(|input| input.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let Some(pos) = ctx.input(|input| input.pointer.hover_pos()) else {
            return;
        };
        let screen = ctx.viewport_rect();
        const GRIP: f32 = 6.0;
        let west = pos.x <= screen.left() + GRIP;
        let east = pos.x >= screen.right() - GRIP;
        let north = pos.y <= screen.top() + GRIP;
        let south = pos.y >= screen.bottom() - GRIP;
        let (direction, cursor) = match (north, south, west, east) {
            (true, _, true, _) => (
                ResizeDirection::NorthWest,
                egui::CursorIcon::ResizeNorthWest,
            ),
            (true, _, _, true) => (
                ResizeDirection::NorthEast,
                egui::CursorIcon::ResizeNorthEast,
            ),
            (_, true, true, _) => (
                ResizeDirection::SouthWest,
                egui::CursorIcon::ResizeSouthWest,
            ),
            (_, true, _, true) => (
                ResizeDirection::SouthEast,
                egui::CursorIcon::ResizeSouthEast,
            ),
            (true, _, _, _) => (ResizeDirection::North, egui::CursorIcon::ResizeNorth),
            (_, true, _, _) => (ResizeDirection::South, egui::CursorIcon::ResizeSouth),
            (_, _, true, _) => (ResizeDirection::West, egui::CursorIcon::ResizeWest),
            (_, _, _, true) => (ResizeDirection::East, egui::CursorIcon::ResizeEast),
            _ => return,
        };
        ctx.set_cursor_icon(cursor);
        if ctx.input(|input| input.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
        }
    }
}

impl Harness {
    fn navigation(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.), Sense::hover());
        let show_title = bar.width() >= 1110.;
        let title_rect = Rect::from_center_size(
            pos2(
                if show_title {
                    bar.center().x.max(bar.left() + 590.)
                } else {
                    bar.right() - 177.
                },
                bar.center().y,
            ),
            vec2(if show_title { 152. } else { 0. }, bar.height()),
        );
        let mut left = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    bar.min,
                    pos2(title_rect.left() - 8., bar.bottom()),
                ))
                .layout(Layout::left_to_right(Align::Center)),
        );
        let wide = bar.width() >= 1240.;
        if bar.width() >= 1380. {
            left.label(RichText::new("KittenCode").font(theme::bold(16.)));
        } else {
            left.spacing_mut().item_spacing.x = 3.;
        }
        for (page, label) in [
            (Page::Chat, tr("Assistant")),
            (Page::Training, tr("Entraîner l’IA")),
            (Page::Models, tr("Modèles")),
            (Page::Connections, tr("Connexions")),
            (Page::Preferences, tr("Paramètres")),
        ] {
            if nav_link(&mut left, label, self.page == page).clicked() && self.page != page {
                self.page = page;
                self.notice = None;
            }
        }
        if show_title {
            let mut title = ui.new_child(
                UiBuilder::new()
                    .max_rect(title_rect)
                    .layout(Layout::top_down(Align::Center)),
            );
            title.add_space(1.);
            eyebrow(&mut title, "Kitten Harness", p.text);
            badge(&mut title, env!("CARGO_PKG_VERSION"), p.mint);
        }

        let mut right = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    pos2(title_rect.right() + 8., bar.top()),
                    bar.max,
                ))
                .layout(Layout::right_to_left(Align::Center)),
        );
        if wide
            && pill_button(
                &mut right,
                if self.studio.light {
                    tr("Mode sombre")
                } else {
                    tr("Mode clair")
                },
                false,
            )
            .clicked()
            && let Err(e) = self
                .studio
                .set_theme(ui.ctx(), &self.root, !self.studio.light)
        {
            self.notice = Some((format!("Thème appliqué mais non enregistré. {e}"), true));
        }
        if self.page == Page::Chat && self.connections.active.is_some() {
            let (label, color) = match self.connections.current() {
                Some(c) if c.local() => (tr("Serveur local"), p.mint),
                Some(_) => (tr("API distante"), p.orange),
                None => ("Lecture seule", p.muted),
            };
            badge(&mut right, label, color);
            return;
        }
        right.add_enabled_ui(self.job.is_none(), |ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            for (cuda, label) in [(true, "CUDA"), (false, "CPU")] {
                if nav_link(ui, label, self.prefs.cuda == cuda)
                    .on_hover_text(if cuda {
                        "Calcul sur GPU NVIDIA"
                    } else {
                        "Calcul sur processeur"
                    })
                    .clicked()
                {
                    self.prefs.cuda = cuda;
                }
            }
        });
        if bar.width() > 1030. {
            right.label(muted(tr("Calcul")));
        }
    }

    fn status_bar(&mut self, ctx: &Context) {
        TopBottomPanel::bottom("status")
            .exact_height(47.)
            .frame(Frame::new().inner_margin(Margin::symmetric(20, 7)))
            .show(ctx, |ui| {
                let p = colors(ui);
                ui.horizontal(|ui| {
                    ui.menu_button(tr("Panneaux"), |ui| {
                        ui.checkbox(&mut self.prefs.compact, tr("Mode compact"))
                            .on_hover_text("Regrouper les réglages à gauche");
                    });
                    let linked = self.page == Page::Chat && self.connections.active.is_some();
                    let engine = if linked {
                        self.connections.current().is_some()
                    } else {
                        cli(&self.root).is_file()
                    };
                    let (dot, _) = ui.allocate_exact_size(vec2(8., 12.), Sense::hover());
                    ui.painter().circle_filled(
                        dot.center(),
                        3.,
                        if engine { p.mint } else { p.orange },
                    );
                    let status = match &self.job {
                        Some(Job {
                            task: Task::Train { .. },
                            ..
                        }) => tr(&self.run_status),
                        Some(Job {
                            task: Task::Check { .. },
                            ..
                        }) => "Vérification du poste…",
                        Some(Job {
                            task: Task::Compare { .. },
                            ..
                        }) => "Comparaison en cours…",
                        Some(_) => "Génération en cours…",
                        None if linked && engine => "IA sélectionnée",
                        None if linked => "Profil absent",
                        None if engine => tr("Moteur local prêt"),
                        None => "Moteur absent",
                    };
                    ui.label(bold(status, 11.5).color(p.muted));
                    ui.separator();
                    if linked {
                        if let Some(c) = self.connections.current() {
                            ui.add(Label::new(muted(&c.base)).truncate());
                        }
                        return;
                    }
                    ui.label(muted(if self.prefs.cuda { "CUDA" } else { "CPU" }));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(muted("Kitten AI 1.0   /   Rust   /   Burn 0.20.1").size(11.5));
                    });
                });
            });
    }

    pub(super) fn workspace(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        theme::paint_backdrop(ctx, &self.studio.backdrop, ctx.content_rect());
        #[cfg(windows)]
        self.studio.enforce_frameless(ctx, _frame);
        self.studio.window_edges(ctx);
        if self.studio.title_bar(ctx) {
            self.request_close(ctx);
        }
        self.content(ctx);
    }

    fn content(&mut self, ctx: &Context) {
        TopBottomPanel::top("navigation")
            .exact_height(86.)
            .show_separator_line(false)
            .frame(Frame::new().inner_margin(Margin::symmetric(16, 10)))
            .show(ctx, |ui| {
                theme::pill_nav_frame(ui).show(ui, |ui| self.navigation(ui));
            });
        self.status_bar(ctx);
        if let Some((text, error)) = &self.notice {
            let close = TopBottomPanel::top("notice")
                .show_separator_line(false)
                .frame(Frame::new().inner_margin(Margin::symmetric(20, 4)))
                .show(ctx, |ui| {
                    let p = colors(ui);
                    ui.horizontal(|ui| {
                        let clear = ui.small_button(tr("Fermer")).clicked();
                        ScrollArea::vertical().max_height(66.).show(ui, |ui| {
                            ui.add(
                                Label::new(muted(text).color(if *error {
                                    p.orange
                                } else {
                                    p.mint
                                }))
                                .wrap(),
                            );
                        });
                        clear
                    })
                    .inner
                })
                .inner;
            if close {
                self.notice = None;
            }
        }
        if matches!(self.page, Page::Preferences | Page::Connections) {
            CentralPanel::default()
                .frame(Frame::new().inner_margin(Margin::symmetric(16, 8)))
                .show(ctx, |ui| {
                    ScrollArea::vertical()
                        .id_salt(("settings-page", self.page as usize))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if self.page == Page::Connections {
                                self.connections_page(ui)
                            } else {
                                self.preferences(ui)
                            }
                        });
                });
            return;
        }
        let width = ctx.content_rect().width();
        let page = self.page;
        let training = page == Page::Training;
        let compact = self.prefs.compact || width < if training { 1150. } else { 1080. };
        let left = if training {
            336.
        } else if compact {
            235.
        } else {
            296.
        };
        let min = if training { 304. } else { 216. };
        let max = (width * 0.32).clamp(min, 420.);
        let slot = page as usize + if compact { 3 } else { 0 };
        let left_panel = SidePanel::left(Id::new(("tools", page as usize, compact)))
            .default_width(self.layout.left[slot].unwrap_or(left).clamp(min, max))
            .width_range(min..=max)
            .frame(Frame::new().inner_margin(Margin::symmetric(14, 8)))
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        match page {
                            Page::Chat => self.tools(ui),
                            Page::Training => {
                                card_frame(ui).show(ui, |ui| self.form(ui));
                            }
                            Page::Models => self.sessions(ui),
                            Page::Preferences | Page::Connections => unreachable!(),
                        }
                        if compact {
                            ui.add_space(10.);
                            self.inspector(ui, page);
                        }
                    });
            });
        self.layout.left[slot] = Some(left_panel.response.rect.width());
        if !compact {
            let max = (ctx.available_rect().width()
                - if page == Page::Models { 510. } else { 430. })
            .clamp(265., 440.);
            let right_panel = SidePanel::right(Id::new(("settings", page as usize)))
                .default_width(self.layout.right[slot].unwrap_or(340.).clamp(265., max))
                .width_range(265. ..=max)
                .frame(Frame::new().inner_margin(Margin::symmetric(10, 8)))
                .show(ctx, |ui| {
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            self.inspector(ui, page);
                        });
                });
            self.layout.right[slot] = Some(right_panel.response.rect.width());
        }
        CentralPanel::default()
            .frame(Frame::new().inner_margin(6))
            .show(ctx, |ui| {
                let p = colors(ui);
                card_frame(ui).fill(p.canvas).show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    ui.push_id(page as usize, |ui| {
                        ui.set_width(ui.available_width());
                        match page {
                            Page::Chat => self.chat(ui),
                            Page::Training => {
                                ScrollArea::vertical()
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| self.monitor(ui));
                            }
                            Page::Models => self.library(ui),
                            Page::Preferences | Page::Connections => unreachable!(),
                        }
                    });
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn both_themes_keep_navigation_and_chat_controls_visible() {
        let dir = tempdir().unwrap();
        let ctx = Context::default();
        let mut app = Harness::new(&ctx, dir.path().to_owned());
        app.notice = None;
        assert!(!app.studio.light);
        for light in [true, false] {
            app.studio.set_theme(&ctx, dir.path(), light).unwrap();
            assert_eq!(Studio::new(&Context::default(), dir.path()).light, light);
            for size in [vec2(840., 540.), vec2(1080., 640.), vec2(1350., 780.)] {
                let viewport = Rect::from_min_size(Pos2::ZERO, size);
                for (page, expected) in [
                    (Page::Chat, "Envoyer"),
                    (Page::Models, "Actualiser"),
                    (Page::Training, "Suivi de la session"),
                    (Page::Preferences, "Mode compact"),
                    (Page::Connections, "Ollama"),
                ] {
                    app.page = page;
                    let output = ctx.run(
                        RawInput {
                            screen_rect: Some(viewport),
                            ..Default::default()
                        },
                        |ctx| {
                            app.studio.title_bar(ctx);
                            app.content(ctx);
                        },
                    );
                    for label in [
                        "Assistant",
                        "Entraîner l’IA",
                        "Modèles",
                        "Connexions",
                        "Paramètres",
                        "CPU",
                        "CUDA",
                        expected,
                    ] {
                        assert!(
                            output.shapes.iter().any(|item| {
                                let Shape::Text(t) = &item.shape else {
                                    return false;
                                };
                                let rect = Rect::from_min_size(t.pos, t.galley.size());
                                t.galley.text() == label
                                    && viewport.contains_rect(rect)
                                    && item.clip_rect.expand(1.).contains_rect(rect)
                            }),
                            "Invisible control {label} at {size:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn navigation_fits_the_minimum_width_in_all_languages() {
        let dir = tempdir().unwrap();
        let ctx = Context::default();
        let mut app = Harness::new(&ctx, dir.path().to_owned());
        app.notice = None;
        app.page = Page::Preferences;
        let viewport = Rect::from_min_size(Pos2::ZERO, vec2(840., 540.));
        for (locale, _) in i18n::LANGUAGES {
            i18n::select(locale);
            let output = ctx.run(
                RawInput {
                    screen_rect: Some(viewport),
                    ..Default::default()
                },
                |ctx| app.content(ctx),
            );
            for label in [
                "Assistant",
                "Entraîner l’IA",
                "Modèles",
                "Connexions",
                "Paramètres",
                "Langue de l’interface",
            ] {
                let expected = tr(label);
                assert!(
                    output.shapes.iter().any(|item| {
                        if let Shape::Text(text) = &item.shape {
                            let rect = Rect::from_min_size(text.pos, text.galley.size());
                            text.galley.text() == expected
                                && viewport.contains_rect(rect)
                                && item.clip_rect.expand(1.).contains_rect(rect)
                        } else {
                            false
                        }
                    }),
                    "{locale}: {expected}"
                );
            }
        }
        i18n::select("fr");
    }

    #[test]
    fn close_waits_for_training_to_save() {
        let dir = tempdir().unwrap();
        let ctx = Context::default();
        let mut app = Harness::new(&ctx, dir.path().to_owned());
        app.trace = Trace::open(dir.path().to_owned());
        let (_tx, rx) = std::sync::mpsc::channel();
        app.job = Some(Job {
            task: Task::Train {
                target: 100,
                stopping: false,
            },
            rx,
        });
        app.request_close(&ctx);
        assert!(app.closing);
        assert!(dir.path().join("STOP").is_file());
        assert!(matches!(
            app.job,
            Some(Job {
                task: Task::Train { stopping: true, .. },
                ..
            })
        ));
    }
}
