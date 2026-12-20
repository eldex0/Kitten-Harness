use crate::{
    engine::Metric,
    theme::{self, colors},
};
use eframe::egui::{self, *};

pub fn bold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(theme::semibold(size))
}
pub fn muted(s: impl Into<String>) -> RichText {
    RichText::new(s).size(12.5).weak()
}

pub fn row_widget(ui: &mut Ui, label: &str, active: bool, accent: Color32) -> Response {
    let p = colors(ui);
    let height = 28.0;
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let radius = CornerRadius::same(10);
    let fill = if active {
        p.selection
    } else if response.hovered() {
        p.hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, radius, fill);
    if active {
        ui.painter().rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(rect.left() + 6.0, rect.center().y - 5.0),
                egui::vec2(2.0, 10.0),
            ),
            CornerRadius::same(1),
            accent,
        );
    }
    let color = if active { p.text } else { p.muted };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), theme::semibold(12.5), color);
    ui.painter()
        .with_clip_rect(ui.clip_rect().intersect(rect.shrink(2.)))
        .galley(
            egui::pos2(rect.left() + 16.0, rect.center().y - galley.size().y / 2.0),
            galley,
            color,
        );
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn counter(
    ui: &mut Ui,
    label: &str,
    value: &mut usize,
    range: std::ops::RangeInclusive<usize>,
) {
    ui.label(bold(label, 13.));
    ui.add_sized(
        [ui.available_width(), 34.],
        DragValue::new(value).range(range).speed(1.),
    );
}
pub fn count(n: usize) -> String {
    let mut s = n.to_string();
    let mut i = s.len();
    while i > 3 {
        i -= 3;
        s.insert(i, ' ');
    }
    s
}
pub fn metric(ui: &mut Ui, label: &str, value: String) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        ui.label(muted(label));
        ui.label(bold(value, 23.));
    });
}
fn legend(ui: &mut Ui, label: &str, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(10., 12.), Sense::hover());
    ui.painter().circle_filled(r.center(), 4., color);
    ui.label(muted(label));
}

/// Draw per-bucket means, with unsmoothed validation markers at their real steps.
pub fn plot(ui: &mut Ui, samples: &[Metric]) {
    let palette = colors(ui);
    ui.horizontal(|ui| {
        ui.label(bold("Perte", 14.));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if samples.iter().any(|m| m.validation_loss.is_some()) {
                legend(ui, "Validation", palette.orange);
            }
            legend(ui, "Entraînement", palette.accent_bright);
        });
    });
    let (r, response) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            (ui.available_height() - 12.).clamp(170., 720.),
        ),
        Sense::hover(),
    );
    let p = ui.painter();
    let plot = Rect::from_min_max(r.min + vec2(24., 12.), r.max - vec2(18., 23.));
    let first = samples.first().map_or(0, |m| m.step.saturating_sub(1));
    let last = samples.last().map_or(1, |m| m.step);
    let max = samples
        .iter()
        .map(|m| m.loss.max(m.validation_loss.unwrap_or(0.)))
        .fold(1., f64::max)
        .ceil() as f32;
    let point = |step: usize, value: f64| {
        pos2(
            plot.left()
                + plot.width() * step.saturating_sub(first) as f32
                    / last.saturating_sub(first).max(1) as f32,
            plot.bottom() - plot.height() * value as f32 / max,
        )
    };
    for i in 0..=3 {
        let y = plot.bottom() - plot.height() * i as f32 / 3.;
        p.line_segment(
            [pos2(plot.left(), y), pos2(plot.right(), y)],
            Stroke::new(1_f32, palette.border),
        );
        p.text(
            pos2(r.left(), y),
            Align2::LEFT_CENTER,
            format!("{:.1}", max * i as f32 / 3.),
            FontId::proportional(11.),
            palette.muted,
        );
    }
    if samples.is_empty() {
        p.text(
            plot.center(),
            Align2::CENTER_CENTER,
            "En attente des premières mesures",
            theme::semibold(14.),
            palette.muted,
        );
        return;
    }
    let ticks = last.saturating_sub(first).clamp(1, 4);
    for i in 0..=ticks {
        let step = first + (last - first) * i / ticks;
        p.text(
            point(step, 0.) + vec2(0., 6.),
            Align2::CENTER_TOP,
            count(step),
            FontId::proportional(11.),
            palette.muted,
        );
    }
    let mut line = Vec::new();
    for window in samples.chunks(samples.len().div_ceil(125)) {
        let m = window.last().unwrap();
        let mean = window.iter().map(|x| x.loss).sum::<f64>() / window.len() as f64;
        line.push(point(m.step, mean));
    }
    let mut mesh = Mesh::default();
    for (i, &pos) in line.iter().enumerate() {
        mesh.colored_vertex(pos, Color32::from_rgba_unmultiplied(110, 80, 254, 45));
        mesh.colored_vertex(pos2(pos.x, plot.bottom()), Color32::TRANSPARENT);
        if i > 0 {
            let j = 2 * i as u32;
            mesh.add_triangle(j - 2, j - 1, j);
            mesh.add_triangle(j, j - 1, j + 1);
        }
    }
    p.add(mesh);
    p.add(Shape::line(line, Stroke::new(2_f32, palette.accent_bright)));
    let vs: Vec<_> = samples
        .iter()
        .filter_map(|m| m.validation_loss.map(|v| point(m.step, v)))
        .collect();
    p.add(Shape::line(
        vs.clone(),
        Stroke::new(1.8_f32, palette.orange),
    ));
    for v in vs {
        p.circle(v, 3.8, palette.orange, Stroke::new(1_f32, palette.canvas));
    }
    if let Some(mouse) = response.hover_pos() {
        let index = (((mouse.x - plot.left()) / plot.width()).clamp(0., 1.)
            * (samples.len() - 1) as f32)
            .round() as usize;
        let m = samples[index];
        let pos = point(m.step, m.loss);
        p.line_segment(
            [pos2(pos.x, plot.top()), pos2(pos.x, plot.bottom())],
            Stroke::new(1_f32, palette.muted),
        );
        p.circle_filled(pos, 3., palette.accent_bright);
        response.on_hover_text(format!(
            "Pas {}  ·  Perte {:.4}\nCourbe moyennée par groupes de {} pas",
            m.step,
            m.loss,
            samples.len().div_ceil(125)
        ));
    }
}
