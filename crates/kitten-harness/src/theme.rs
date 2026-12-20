//! KittenBot Studio components adapted for egui 0.33 and a light variant.
use eframe::egui;
use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin, Painter,
    Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
};

#[derive(Clone, Copy)]
pub struct Palette {
    pub background: Color32,
    pub surface: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_bright: Color32,
    pub orange: Color32,
    pub mint: Color32,
    pub border: Color32,
    pub border_bright: Color32,
    pub canvas: Color32,
    pub card_hover: Color32,
    pub selection: Color32,
    pub dim: Color32,
    pub hover: Color32,
}
const DARK: Palette = Palette {
    background: Color32::from_rgb(0x0b, 0x0c, 0x1a),
    surface: Color32::from_rgb(0x19, 0x19, 0x2b),
    text: Color32::from_rgb(0xfb, 0xfa, 0xff),
    muted: Color32::from_rgb(0xc1, 0xc3, 0xd6),
    accent: Color32::from_rgb(0x91, 0x64, 0xed),
    accent_bright: Color32::from_rgb(0xc6, 0xb0, 0xff),
    orange: Color32::from_rgb(0xff, 0xb5, 0x67),
    mint: Color32::from_rgb(0xa4, 0xff, 0xdc),
    border: Color32::from_rgb(0x2f, 0x2f, 0x41),
    border_bright: Color32::from_rgb(0x4c, 0x4c, 0x5a),
    canvas: Color32::from_rgb(0x0f, 0x10, 0x23),
    card_hover: Color32::from_rgb(0x32, 0x30, 0x44),
    selection: Color32::from_rgb(0x33, 0x2d, 0x4c),
    dim: Color32::from_rgba_premultiplied(114, 115, 126, 150),
    hover: Color32::from_rgba_premultiplied(28, 26, 30, 30),
};
const LIGHT: Palette = Palette {
    background: Color32::from_rgb(0xf1, 0xf0, 0xfb),
    surface: Color32::from_rgb(0xff, 0xff, 0xff),
    text: Color32::from_rgb(0x20, 0x17, 0x33),
    muted: Color32::from_rgb(0x57, 0x55, 0x71),
    accent: Color32::from_rgb(0x74, 0x42, 0xcb),
    accent_bright: Color32::from_rgb(0x63, 0x36, 0xaf),
    orange: Color32::from_rgb(0x98, 0x45, 0x09),
    mint: Color32::from_rgb(0x00, 0x6e, 0x5c),
    border: Color32::from_rgb(0xdc, 0xd9, 0xeb),
    border_bright: Color32::from_rgb(0xaa, 0xa3, 0xc1),
    canvas: Color32::from_rgb(0xfa, 0xfa, 0xff),
    card_hover: Color32::from_rgb(0xef, 0xed, 0xf8),
    selection: Color32::from_rgb(0xe6, 0xde, 0xfb),
    dim: Color32::from_rgb(0x6c, 0x66, 0x80),
    hover: Color32::from_rgb(0xf2, 0xef, 0xfc),
};
pub fn colors(ui: &Ui) -> Palette {
    if ui.visuals().dark_mode { DARK } else { LIGHT }
}

/// `.button-primary` background stops and edge.
pub const PRIMARY_A: Color32 = Color32::from_rgb(0xef, 0xe5, 0xff);
pub const PRIMARY_B: Color32 = Color32::from_rgb(0xc0, 0xa7, 0xf2);
pub const PRIMARY_C: Color32 = Color32::from_rgb(0xa5, 0xe3, 0xd8);
pub const PRIMARY_EDGE: Color32 = Color32::from_rgb(0xe6, 0xd9, 0xfc);
pub const PRIMARY_TEXT: Color32 = Color32::from_rgb(0x20, 0x17, 0x33);

/// `--glass-edge` inset highlights.
pub const GLASS_TOP: Color32 = Color32::from_rgba_premultiplied(60, 59, 61, 61); // rgba(250,246,255,.24)
pub const GLASS_BOTTOM: Color32 = Color32::from_rgba_premultiplied(15, 21, 20, 23); // rgba(163,232,223,.09)

const BACKDROP_FROM: [f32; 3] = [0x16 as f32, 0x11 as f32, 0x29 as f32];
const BACKDROP_TO: [f32; 3] = [0x10 as f32, 0x1c as f32, 0x27 as f32];

/// `(x, y, rgb, alpha, radius)` with coordinates as fractions of the page.
const GLOWS: [(f32, f32, [f32; 3], f32, f32); 3] = [
    (0.87, 0.14, [78.0, 196.0, 177.0], 0.20, 0.35),
    (0.14, 0.00, [138.0, 82.0, 226.0], 0.31, 0.49),
    (0.11, 0.61, [107.0, 66.0, 192.0], 0.19, 0.58),
];

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Builds the background once, at a resolution far below the window: the field
/// is smooth, so stretching it costs nothing visible and saves per-frame work.
pub fn backdrop_image(light: bool) -> egui::ColorImage {
    let (from, bg, to) = if light {
        ([241., 232., 255.], LIGHT.background, [228., 247., 246.])
    } else {
        (BACKDROP_FROM, DARK.background, BACKDROP_TO)
    };
    const W: usize = 512;
    const H: usize = 320;
    let bg = [bg.r() as f32, bg.g() as f32, bg.b() as f32];
    let mut pixels = Vec::with_capacity(W * H);

    for y in 0..H {
        let v = y as f32 / (H - 1) as f32;
        for x in 0..W {
            let u = x as f32 / (W - 1) as f32;

            // 150deg in CSS points down and to the right: (sin, -cos).
            let axis = u * 0.5 + v * 0.866;
            let t = (axis / 1.366).clamp(0.0, 1.0);
            let mut color = if t <= 0.42 {
                mix(from, bg, t / 0.42)
            } else {
                mix(bg, to, (t - 0.42) / 0.58)
            };

            for (cx, cy, glow, alpha, radius) in GLOWS {
                let dx = u - cx;
                let dy = v - cy;
                let distance = (dx * dx + dy * dy).sqrt() / radius;
                if distance < 1.0 {
                    let weight = alpha * (1.0 - distance) * if light { 0.38 } else { 1.0 };
                    color = mix(color, glow, weight);
                }
            }

            pixels.push(Color32::from_rgb(
                color[0].clamp(0.0, 255.0) as u8,
                color[1].clamp(0.0, 255.0) as u8,
                color[2].clamp(0.0, 255.0) as u8,
            ));
        }
    }

    egui::ColorImage::new([W, H], pixels)
}

pub fn backdrop_texture(ctx: &egui::Context, light: bool) -> egui::TextureHandle {
    ctx.load_texture(
        "kittencode-backdrop",
        backdrop_image(light),
        egui::TextureOptions::LINEAR,
    )
}

/// Paints the background behind every panel. Panels use a transparent fill so
/// this shows through, exactly like the site's `body`.
pub fn paint_backdrop(ctx: &egui::Context, texture: &egui::TextureHandle, rect: Rect) {
    ctx.layer_painter(egui::LayerId::background()).image(
        texture.id(),
        rect,
        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
}

const FAMILY_SEMIBOLD: &str = "geist-semibold";
const FAMILY_BOLD: &str = "geist-bold";

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAMILY_SEMIBOLD.into()))
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAMILY_BOLD.into()))
}

/// Small uppercase label with the site's wide tracking.
pub fn eyebrow(ui: &mut Ui, text: &str, color: Color32) {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &text.to_uppercase(),
        0.0,
        egui::TextFormat {
            font_id: bold(10.0),
            color,
            extra_letter_spacing: 1.7,
            ..Default::default()
        },
    );
    ui.label(job);
}

/// Small outlined pill used for the edition badge.
pub fn badge(ui: &mut Ui, text: &str, color: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), bold(9.5), color);
    let padding = Vec2::new(9.0, 4.0);
    let size = galley.size() + padding * 2.0;
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let radius = CornerRadius::same((size.y / 2.0).round() as u8);
    let tint = |alpha: u8| Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
    ui.painter().rect_filled(rect, radius, tint(24));
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(1.0_f32, tint(96)),
        StrokeKind::Inside,
    );
    ui.painter().galley(rect.min + padding, galley, color);
}

/// `.button-primary` background: `linear-gradient(145deg, #efe5ff, #c0a7f2 65%, #a5e3d8)`.
///
/// `t` runs from the top-left end (0) to the bottom-right end (1).
pub fn primary_gradient(t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let (from, to, span) = if t <= 0.65 {
        (PRIMARY_A, PRIMARY_B, 0.65)
    } else {
        (PRIMARY_B, PRIMARY_C, 0.35)
    };
    let k = if t <= 0.65 {
        t / span
    } else {
        (t - 0.65) / span
    };
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k).round() as u8;
    Color32::from_rgb(
        mix(from.r(), to.r()),
        mix(from.g(), to.g()),
        mix(from.b(), to.b()),
    )
}

/// One continuous surface shaped like the pill, coloured by a horizontal ramp.
///
/// Every column spans the silhouette at that x (full height in the middle,
/// shrunk to nothing at the rounded ends), so the outline is a single polygon
/// with shared vertices: no separate end caps, hence no seam or lighter patch
/// where a cap would meet the body.
pub(crate) fn pill_mesh(
    rect: Rect,
    radius_px: f32,
    color_at: impl Fn(f32) -> Color32,
) -> egui::Mesh {
    let radius = radius_px.min(rect.width() / 2.0).max(0.0);
    let steps = (rect.width().round() as usize).clamp(64, 256);

    let mut mesh = egui::Mesh::default();
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let x = rect.left() + rect.width() * t;
        // How far inside a rounded end this column sits.
        let dx = if x < rect.left() + radius {
            (rect.left() + radius) - x
        } else if x > rect.right() - radius {
            x - (rect.right() - radius)
        } else {
            0.0
        };
        let half = if radius <= 0.0 || dx >= radius {
            0.0
        } else {
            (radius * radius - dx * dx).sqrt()
        };
        let color = color_at(t);
        mesh.vertices.push(egui::epaint::Vertex {
            pos: Pos2::new(x, rect.center().y - half),
            uv: egui::epaint::WHITE_UV,
            color,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: Pos2::new(x, rect.center().y + half),
            uv: egui::epaint::WHITE_UV,
            color,
        });
        if step > 0 {
            let base = (step as u32 - 1) * 2;
            mesh.add_triangle(base, base + 1, base + 2);
            mesh.add_triangle(base + 1, base + 3, base + 2);
        }
    }
    mesh
}

fn pill_fill(painter: &Painter, rect: Rect, radius_px: f32, color_at: impl Fn(f32) -> Color32) {
    painter.add(egui::Shape::mesh(pill_mesh(rect, radius_px, color_at)));
}

/// A soft shadow under a pill: a few translucent layers, since egui cannot blur.
/// It stays close to the button: a tall blossom reached the label right below
/// and tinted it purple.
fn pill_shadow(painter: &Painter, rect: Rect, radius_px: f32, color: Color32, drop: f32) {
    for (index, scale) in [1.0_f32, 0.7, 0.45].iter().enumerate() {
        let spread = 14.0 * scale;
        let alpha = (color.a() as f32 * (0.30 - index as f32 * 0.05)).round() as u8;
        let shadow = Rect::from_min_max(
            Pos2::new(rect.left() - spread * 0.25, rect.top() + drop * scale),
            Pos2::new(
                rect.right() + spread * 0.25,
                rect.bottom() + drop * scale + spread * 0.35,
            ),
        );
        painter.rect_filled(
            shadow,
            CornerRadius::same((radius_px + spread * 0.30) as u8),
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha),
        );
    }
}

/// `.button-primary` / `.button-secondary` as a pill.
pub fn pill_button(ui: &mut Ui, label: &str, primary: bool) -> Response {
    let p = colors(ui);
    let font = semibold(13.0);
    let text_color = if primary { PRIMARY_TEXT } else { p.text };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, text_color);
    let height = 36.0;
    let size = Vec2::new(galley.size().x + 40.0, height);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    let hovered = response.hovered();
    // `.button:hover { transform: translateY(-2px) }`
    let body = rect.translate(Vec2::new(0.0, if hovered { -2.0 } else { 0.0 }));
    let radius_px = size.y / 2.0;
    let radius = CornerRadius::same(radius_px.round() as u8);

    if primary {
        // `box-shadow: var(--glass-edge), 0 10px 24px rgba(126,91,214,.28)`
        let glow = if hovered {
            Color32::from_rgba_unmultiplied(157, 125, 232, 100) // rgba(157,125,232,.45)
        } else {
            Color32::from_rgba_unmultiplied(126, 91, 214, 62) // rgba(126,91,214,.28)
        };
        pill_shadow(painter, body, radius_px, glow, 6.0);
        pill_fill(painter, body, radius_px, primary_gradient);
        glass_edge(painter, body, radius_px);
        painter.rect_stroke(
            body,
            radius,
            Stroke::new(1.0_f32, PRIMARY_EDGE),
            StrokeKind::Inside,
        );
    } else {
        // `background: linear-gradient(160deg, rgba(235,220,255,.12), rgba(227,246,255,.04))`
        // The site's button is a `160deg` wash, almost vertical: a wide
        // left-to-right ramp read as a bright patch on the left half instead.
        let (from, to) = if !ui.visuals().dark_mode {
            (p.card_hover, p.selection)
        } else if hovered {
            (
                Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                Color32::from_rgba_unmultiplied(255, 255, 255, 12),
            )
        } else {
            (
                Color32::from_rgba_unmultiplied(235, 220, 255, 24),
                Color32::from_rgba_unmultiplied(227, 246, 255, 14),
            )
        };
        pill_fill(painter, body, radius_px, |t| {
            let blend = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
            Color32::from_rgba_unmultiplied(
                blend(from.r(), to.r()),
                blend(from.g(), to.g()),
                blend(from.b(), to.b()),
                blend(from.a(), to.a()),
            )
        });
        glass_edge(painter, body, radius_px);
        painter.rect_stroke(
            body,
            radius,
            Stroke::new(1.0_f32, if hovered { p.border_bright } else { p.border }),
            StrokeKind::Inside,
        );
    }
    let text_pos = body.center() - galley.size() / 2.0;
    painter.galley(text_pos, galley, text_color);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Pill-shaped nav entry, muted until hovered.
pub fn nav_link(ui: &mut Ui, label: &str, active: bool) -> Response {
    let p = colors(ui);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), semibold(13.0), p.muted);
    let padding = Vec2::new(12.0, 7.0);
    let size = galley.size() + padding * 2.0;
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let radius = CornerRadius::same((size.y / 2.0).round() as u8);
    if active || response.hovered() {
        ui.painter()
            .rect_filled(rect, radius, if active { p.selection } else { p.hover });
    }
    let color = if active {
        p.accent_bright
    } else if response.hovered() {
        p.text
    } else {
        p.muted
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), semibold(13.0), color);
    ui.painter().galley(rect.min + padding, galley, color);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Glyph of a window control, drawn with lines so it never depends on the
/// font's coverage of typographic symbols.
#[derive(Clone, Copy)]
pub enum WindowGlyph {
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// One button of the application's own title bar.
pub fn window_control(ui: &mut Ui, glyph: WindowGlyph) -> Response {
    let p = colors(ui);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(34.0, 24.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    if response.hovered() {
        let fill = match glyph {
            WindowGlyph::Close => Color32::from_rgba_unmultiplied(255, 181, 103, 46),
            _ => p.hover,
        };
        painter.rect_filled(rect, CornerRadius::same(7), fill);
    }
    let color = match glyph {
        WindowGlyph::Close if response.hovered() => p.orange,
        _ if response.hovered() => p.text,
        _ => p.muted,
    };
    let stroke = Stroke::new(1.25_f32, color);
    let c = rect.center();
    let half = 4.5_f32;
    match glyph {
        WindowGlyph::Minimize => {
            painter.line_segment(
                [
                    Pos2::new(c.x - half, c.y + 0.5),
                    Pos2::new(c.x + half, c.y + 0.5),
                ],
                stroke,
            );
        }
        WindowGlyph::Maximize => {
            let box_rect = Rect::from_center_size(c, Vec2::splat(half * 2.0 - 1.0));
            painter.rect_stroke(box_rect, CornerRadius::ZERO, stroke, StrokeKind::Inside);
        }
        WindowGlyph::Restore => {
            let back = Rect::from_center_size(c + Vec2::new(1.5, -1.5), Vec2::splat(7.0));
            let front = Rect::from_center_size(c + Vec2::new(-1.5, 1.5), Vec2::splat(7.0));
            painter.rect_stroke(back, CornerRadius::ZERO, stroke, StrokeKind::Inside);
            painter.rect_stroke(front, CornerRadius::ZERO, stroke, StrokeKind::Inside);
        }
        WindowGlyph::Close => {
            painter.line_segment(
                [
                    Pos2::new(c.x - half, c.y - half),
                    Pos2::new(c.x + half, c.y + half),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + half, c.y - half),
                    Pos2::new(c.x - half, c.y + half),
                ],
                stroke,
            );
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// `--glass-edge`: hairline highlight on top, mint hairline at the bottom.
pub fn glass_edge(painter: &Painter, rect: Rect, radius: f32) {
    let inset = radius.max(2.0);
    painter.line_segment(
        [
            Pos2::new(rect.left() + inset, rect.top() + 0.5),
            Pos2::new(rect.right() - inset, rect.top() + 0.5),
        ],
        Stroke::new(1.0_f32, GLASS_TOP),
    );
    painter.line_segment(
        [
            Pos2::new(rect.left() + inset, rect.bottom() - 0.5),
            Pos2::new(rect.right() - inset, rect.bottom() - 0.5),
        ],
        Stroke::new(1.0_f32, GLASS_BOTTOM),
    );
}

pub fn card_frame(ui: &Ui) -> Frame {
    let p = colors(ui);
    Frame::new()
        .fill(p.surface)
        .corner_radius(CornerRadius::same(24))
        .stroke(Stroke::new(1.0_f32, p.border))
        .inner_margin(Margin::same(16))
}

pub fn pill_nav_frame(ui: &Ui) -> Frame {
    let p = colors(ui);
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(
            p.surface.r(),
            p.surface.g(),
            p.surface.b(),
            205,
        ))
        .corner_radius(CornerRadius::same(30))
        .stroke(Stroke::new(1.0_f32, p.border))
        .inner_margin(Margin::symmetric(18, 9))
}

pub fn install_fonts(context: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "geist".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Geist-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        FAMILY_SEMIBOLD.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Geist-SemiBold.ttf"
        ))),
    );
    fonts.font_data.insert(
        FAMILY_BOLD.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Geist-Bold.ttf"
        ))),
    );
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "geist".to_owned());
    fonts.families.insert(
        FontFamily::Name(FAMILY_SEMIBOLD.into()),
        vec![FAMILY_SEMIBOLD.to_owned(), "geist".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name(FAMILY_BOLD.into()),
        vec![FAMILY_BOLD.to_owned(), "geist".to_owned()],
    );
    #[cfg(windows)]
    if let Some(windows) = std::env::var_os("WINDIR") {
        let path = std::path::PathBuf::from(windows).join("Fonts/segoeui.ttf");
        if let Ok(bytes) = crate::storage::read_bounded(&path, 8 * 1024 * 1024) {
            let name = "windows-ui-fallback".to_owned();
            fonts
                .font_data
                .insert(name.clone(), Arc::new(FontData::from_owned(bytes)));
            for family in fonts.families.values_mut() {
                family.push(name.clone());
            }
        }
    }
    context.set_fonts(fonts);
}

pub fn apply(context: &egui::Context, light: bool) {
    let p = if light { LIGHT } else { DARK };

    let mut visuals = if light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    // Panels are transparent: the page background does the painting, as on the
    // site, where `body` holds the gradient and the sections float above it.
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = p.surface;
    visuals.extreme_bg_color = p.canvas;
    visuals.faint_bg_color = p.surface;
    visuals.override_text_color = Some(p.text);
    visuals.weak_text_color = Some(p.muted);

    visuals.widgets.noninteractive.bg_fill = p.surface;
    visuals.widgets.noninteractive.weak_bg_fill = p.surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(12);

    visuals.widgets.inactive.bg_fill = p.surface;
    visuals.widgets.inactive.weak_bg_fill = p.surface;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.muted);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(12);

    visuals.widgets.hovered.bg_fill = p.card_hover;
    visuals.widgets.hovered.weak_bg_fill = p.card_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_bright);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(12);

    visuals.widgets.active.bg_fill = p.selection;
    visuals.widgets.active.weak_bg_fill = p.selection;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.active.corner_radius = CornerRadius::same(12);

    // The remaining defaults are egui's blues and greys: every one of them is
    // replaced with a site colour, so nothing off-palette can appear.
    visuals.selection.bg_fill = p.selection;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent_bright);
    visuals.hyperlink_color = p.accent_bright;
    visuals.warn_fg_color = p.orange;
    visuals.error_fg_color = p.orange;
    visuals.code_bg_color = p.canvas;
    visuals.text_cursor.stroke = Stroke::new(1.5_f32, p.accent_bright);
    visuals.slider_trailing_fill = true;
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);
    visuals.window_corner_radius = CornerRadius::same(24);
    visuals.menu_corner_radius = CornerRadius::same(14);
    // `--shadow: 0 24px 70px rgba(3,5,16,.32)`
    let shadow = egui::epaint::Shadow {
        offset: [0, 24],
        blur: 70,
        spread: 0,
        color: Color32::from_rgba_premultiplied(1, 2, 5, 82),
    };
    visuals.window_shadow = shadow;
    visuals.popup_shadow = shadow;
    visuals.widgets.open = visuals.widgets.active;
    context.set_visuals(visuals);

    let mut style = (*context.style()).clone();
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    style.spacing.menu_margin = Margin::same(10);
    context.set_style(style);
}
