use crate::{
    languages::LANGUAGES,
    locale::{Locale, Text},
    payload,
    platform::{Places, VERSION},
};
use eframe::egui::*;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

enum Screen {
    Ready,
    Running {
        updates: Receiver<Update>,
        fraction: f32,
        label: Text,
    },
    Done,
    Failed(String),
}
enum Update {
    Progress(f32, Text),
    Done(anyhow::Result<()>),
}

struct Setup {
    places: Result<Places, String>,
    screen: Screen,
    removing: bool,
    desktop: bool,
    locale: Locale,
    launch_error: Option<String>,
}

const INK: Color32 = Color32::from_rgb(15, 17, 30);
const PANEL: Color32 = Color32::from_rgb(27, 28, 47);
const BORDER: Color32 = Color32::from_rgb(59, 57, 84);
const TEXT: Color32 = Color32::from_rgb(244, 241, 252);
const MUTED: Color32 = Color32::from_rgb(182, 180, 203);
const LILAC: Color32 = Color32::from_rgb(194, 177, 253);
const MINT: Color32 = Color32::from_rgb(149, 243, 211);
const AMBER: Color32 = Color32::from_rgb(255, 190, 133);

pub fn run() -> eframe::Result {
    let removing = std::env::args_os().skip(1).any(|arg| arg == "--uninstall");
    let places = Places::current().map_err(|error| format!("{error:#}"));
    let locale = places.as_ref().map(Places::locale).unwrap_or_default();
    let title = locale.text(window_title(removing));
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([680., 480.])
            .with_min_inner_size([640., 450.])
            .with_icon(IconData {
                rgba: include_bytes!(concat!(env!("OUT_DIR"), "/icon-64.rgba")).to_vec(),
                width: 64,
                height: 64,
            }),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        title,
        options,
        Box::new(move |creation| {
            let ctx = &creation.egui_ctx;
            configure(ctx);
            Ok(Box::new(Setup {
                places,
                screen: Screen::Ready,
                removing,
                desktop: false,
                locale,
                launch_error: None,
            }))
        }),
    )
}

fn window_title(removing: bool) -> Text {
    if removing {
        Text::RemoveTitle
    } else {
        Text::InstallTitle
    }
}

fn configure(ctx: &Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = INK;
    visuals.window_fill = INK;
    visuals.widgets.inactive.bg_fill = PANEL;
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(55, 48, 82);
    visuals.override_text_color = Some(TEXT);
    ctx.set_visuals(visuals);
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "Geist".into(),
        std::sync::Arc::new(FontData::from_static(include_bytes!(
            "../../kitten-harness/assets/fonts/Geist-Regular.ttf"
        ))),
    );
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "Geist".into());
    if let Some(windows) = std::env::var_os("WINDIR") {
        use std::io::Read;
        const LIMIT: u64 = 8 * 1024 * 1024;
        let path = std::path::PathBuf::from(windows).join("Fonts/segoeui.ttf");
        if let Ok(file) = std::fs::File::open(path) {
            let mut bytes = Vec::new();
            if file.take(LIMIT + 1).read_to_end(&mut bytes).is_ok()
                && !bytes.is_empty()
                && bytes.len() as u64 <= LIMIT
            {
                let name = "windows-ui-fallback".to_owned();
                fonts.font_data.insert(
                    name.clone(),
                    std::sync::Arc::new(FontData::from_owned(bytes)),
                );
                fonts
                    .families
                    .entry(FontFamily::Proportional)
                    .or_default()
                    .push(name);
            }
        }
    }
    ctx.set_fonts(fonts);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = vec2(8., 8.);
        style.spacing.button_padding = vec2(15., 7.);
    });
}

impl Setup {
    fn start(&mut self, ctx: &Context) {
        let Ok(places) = self.places.clone() else {
            return;
        };
        let (tx, updates) = mpsc::channel();
        let repaint = ctx.clone();
        let removing = self.removing;
        let desktop = self.desktop;
        let locale = self.locale;
        let worker = std::thread::Builder::new()
            .name("kitten-setup".into())
            .spawn(move || {
                let progress = |done, total, label: Text| {
                    let _ = tx.send(Update::Progress(done as f32 / total as f32, label));
                    repaint.request_repaint();
                };
                let result = if removing {
                    places.uninstall(payload::PAYLOAD, progress)
                } else {
                    std::env::current_exe()
                        .map_err(anyhow::Error::from)
                        .and_then(|source| {
                            places.install(&source, desktop, locale, payload::PAYLOAD, progress)
                        })
                };
                let _ = tx.send(Update::Done(result));
                repaint.request_repaint();
            });
        self.screen = match worker {
            Ok(_) => Screen::Running {
                updates,
                fraction: 0.,
                label: Text::Preparing,
            },
            Err(error) => Screen::Failed(error.to_string()),
        }
    }

    fn poll(&mut self) {
        if let Screen::Running {
            updates,
            fraction,
            label,
        } = &mut self.screen
        {
            loop {
                match updates.try_recv() {
                    Ok(Update::Progress(value, text)) => {
                        *fraction = value;
                        *label = text;
                    }
                    Ok(Update::Done(Ok(()))) => {
                        self.screen = Screen::Done;
                        break;
                    }
                    Ok(Update::Done(Err(error))) => {
                        self.screen = Screen::Failed(format!("{error:#}"));
                        break;
                    }
                    Err(TryRecvError::Disconnected) => {
                        self.screen = Screen::Failed(String::new());
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                }
            }
        }
    }

    fn title(&self) -> &'static str {
        let title = match (&self.screen, self.removing) {
            (Screen::Ready, false)
                if self
                    .places
                    .as_ref()
                    .is_ok_and(|places| payload::installed(&places.app)) =>
            {
                Text::RepairTitle
            }
            (Screen::Ready, removing) => window_title(removing),
            (Screen::Running { .. }, false) => Text::Installing,
            (Screen::Running { .. }, true) => Text::Removing,
            (Screen::Done, false) => Text::Ready,
            (Screen::Done, true) => Text::Uninstalled,
            (Screen::Failed(_), _) => Text::Failed,
        };
        self.locale.text(title)
    }

    fn language_picker(&mut self, ui: &mut Ui) {
        let old_locale = self.locale;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(self.locale.text(Text::Language)).color(MUTED));
            ComboBox::from_id_salt("setup-language")
                .selected_text(self.locale.name())
                .width(165.)
                .height(270.)
                .show_ui(ui, |ui| {
                    for (code, name) in LANGUAGES {
                        ui.selectable_value(&mut self.locale, Locale::from_code(code), name);
                    }
                });
        });
        if old_locale != self.locale {
            ui.ctx().send_viewport_cmd(ViewportCommand::Title(
                self.locale.text(window_title(self.removing)).into(),
            ));
            ui.ctx().request_repaint();
        }
    }

    fn body(&mut self, ui: &mut Ui) {
        let tr = |key| self.locale.text(key);
        match (&self.screen, &self.places) {
            (_, Err(message)) => {
                ui.label(RichText::new(tr(Text::Failed)).color(AMBER));
                details(ui, self.locale, message);
            }
            (Screen::Ready, Ok(places)) => {
                if self.removing {
                    ui.label(RichText::new(tr(Text::RemoveContents)).size(15.));
                    ui.label(RichText::new(tr(Text::Keep)).color(MUTED));
                } else {
                    ui.label(RichText::new(tr(Text::Contents)).size(15.));
                    ui.label(RichText::new(tr(Text::PerUser)).color(MUTED));
                }
                ui.add_space(6.);
                Frame::new()
                    .fill(PANEL)
                    .stroke(Stroke::new(1_f32, BORDER))
                    .corner_radius(12)
                    .inner_margin(14)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(tr(Text::Folder))
                                .strong()
                                .color(LILAC)
                                .size(12.),
                        );
                        ui.add(
                            Label::new(
                                RichText::new(places.app.display().to_string())
                                    .monospace()
                                    .size(13.),
                            )
                            .wrap()
                            .selectable(true),
                        );
                    });
                if !self.removing {
                    ui.checkbox(&mut self.desktop, tr(Text::Desktop));
                }
            }
            (
                Screen::Running {
                    fraction, label, ..
                },
                _,
            ) => {
                ui.label(RichText::new(tr(*label)).color(MUTED).size(15.));
                ui.add(ProgressBar::new(*fraction).show_percentage().fill(MINT));
            }
            (Screen::Done, _) => {
                if self.removing {
                    ui.label(RichText::new(tr(Text::Keep)).size(15.).color(MUTED));
                }
                if let Some(error) = &self.launch_error {
                    ui.label(RichText::new(tr(Text::OpenFailed)).color(AMBER));
                    details(ui, self.locale, error);
                }
            }
            (Screen::Failed(error), _) => {
                details(ui, self.locale, error);
            }
        }
    }

    fn footer(&mut self, ctx: &Context, ui: &mut Ui) {
        let locale = self.locale;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if matches!(self.screen, Screen::Running { .. }) {
                ui.spinner();
                return;
            }
            if self.places.is_err() {
                if ui.button(locale.text(Text::Close)).clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                return;
            }
            match self.screen {
                Screen::Ready | Screen::Failed(_) => {
                    let label = match self.screen {
                        Screen::Failed(_) => Text::Retry,
                        _ if self.removing => Text::Uninstall,
                        _ if self
                            .places
                            .as_ref()
                            .is_ok_and(|p| payload::installed(&p.app)) =>
                        {
                            Text::Repair
                        }
                        _ => Text::Install,
                    };
                    if primary(ui, locale.text(label)).clicked() {
                        self.start(ctx);
                    }
                    if ui.button(locale.text(Text::Cancel)).clicked() {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
                Screen::Done => {
                    if !self.removing && primary(ui, locale.text(Text::Open)).clicked() {
                        match self.places.as_ref().expect("installation paths").launch() {
                            Ok(()) => ctx.send_viewport_cmd(ViewportCommand::Close),
                            Err(error) => self.launch_error = Some(error.to_string()),
                        }
                    }
                    if ui.button(locale.text(Text::Finish)).clicked() {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
                Screen::Running { .. } => {}
            }
        });
    }
}

fn details(ui: &mut Ui, locale: Locale, error: &str) {
    if !error.is_empty() {
        CollapsingHeader::new(locale.text(Text::Details))
            .id_salt("setup-error-details")
            .show(ui, |ui| {
                ui.add(Label::new(error).wrap().selectable(true));
            });
    }
}

fn primary(ui: &mut Ui, label: &str) -> Response {
    ui.add(
        Button::new(RichText::new(label).strong().color(INK))
            .fill(MINT)
            .corner_radius(10)
            .min_size(vec2(122., 38.)),
    )
}

impl eframe::App for Setup {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.draw(ctx);
    }
}

impl Setup {
    fn draw(&mut self, ctx: &Context) {
        self.poll();
        if matches!(self.screen, Screen::Running { .. }) {
            ctx.request_repaint_after(Duration::from_millis(100));
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
        }
        TopBottomPanel::bottom("setup-actions")
            .frame(
                Frame::new()
                    .fill(INK)
                    .inner_margin(Margin::symmetric(26, 16)),
            )
            .show(ctx, |ui| self.footer(ctx, ui));
        CentralPanel::default()
            .frame(Frame::new().fill(INK).inner_margin(Margin::same(26)))
            .show(ctx, |ui| {
                let texture: TextureHandle = ctx
                    .data_mut(|data| data.get_temp(Id::new("setup-icon")))
                    .unwrap_or_else(|| {
                        let pixels = include_bytes!(concat!(env!("OUT_DIR"), "/icon-64.rgba"));
                        let texture = ctx.load_texture(
                            "kitten-setup",
                            ColorImage::from_rgba_unmultiplied([64, 64], pixels),
                            TextureOptions::LINEAR,
                        );
                        ctx.data_mut(|data| {
                            data.insert_temp(Id::new("setup-icon"), texture.clone())
                        });
                        texture
                    });
                ui.horizontal(|ui| {
                    ui.image((texture.id(), vec2(50., 50.)));
                    ui.add_space(8.);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("KittenCode").strong().color(LILAC).size(13.));
                        ui.label(
                            RichText::new(format!("Kitten Harness {VERSION}"))
                                .strong()
                                .size(17.),
                        );
                    });
                });
                ui.add_space(10.);
                self.language_picker(ui);
                ui.add_space(7.);
                ui.label(RichText::new(self.title()).strong().size(27.));
                ui.add_space(5.);
                ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .show(ui, |ui| self.body(ui));
            });
    }
}

#[test]
fn language_picker_and_actions_are_visible_at_minimum_size() {
    let ctx = Context::default();
    configure(&ctx);
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(640., 450.));
    for removing in [false, true] {
        for (code, _) in LANGUAGES {
            let locale = Locale::from_code(code);
            let mut setup = Setup {
                places: Places::current().map_err(|error| error.to_string()),
                screen: Screen::Ready,
                removing,
                desktop: false,
                locale,
                launch_error: None,
            };
            assert!(setup.places.is_ok());
            let output = ctx.run(
                RawInput {
                    screen_rect: Some(rect),
                    ..Default::default()
                },
                |ctx| setup.draw(ctx),
            );
            let action = if removing {
                Text::Uninstall
            } else if setup
                .places
                .as_ref()
                .is_ok_and(|places| payload::installed(&places.app))
            {
                Text::Repair
            } else {
                Text::Install
            };
            for label in [
                locale.name(),
                locale.text(action),
                locale.text(Text::Cancel),
            ] {
                assert!(
                    output.shapes.iter().any(|item| {
                        if let Shape::Text(text) = &item.shape {
                            let bounds = Rect::from_min_size(text.pos, text.galley.size());
                            text.galley.text() == label
                                && rect.contains_rect(bounds)
                                && item.clip_rect.expand(1.).contains_rect(bounds)
                        } else {
                            false
                        }
                    }),
                    "{code}: {label}"
                );
            }
        }
    }
}
