use super::*;
use eframe::egui::text::LayoutJob;

pub fn message(ui: &mut Ui, mut text: &str) -> Rect {
    let mut bounds = Rect::NOTHING;
    while let Some(open) = text.find("\x60\x60\x60") {
        let after = &text[open + 3..];
        let Some((language, body)) = after.split_once('\n') else {
            break;
        };
        let Some(close) = body.find("\x60\x60\x60") else {
            break;
        };
        if !text[..open].trim().is_empty() {
            bounds = bounds.union(plain(ui, &text[..open]));
        }
        let code = body[..close].trim_end_matches(['\n', '\r']);
        let language = language.trim();
        let p = colors(ui);
        let card = Frame::new()
            .fill(p.surface)
            .corner_radius(8.)
            .inner_margin(8.)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold(
                        if language.is_empty() {
                            "Code"
                        } else {
                            language
                        },
                        12.,
                    ));
                    if ui.small_button(tr("Copier le bloc")).clicked() {
                        ui.ctx().copy_text(code.to_owned());
                    }
                });
                ui.add(
                    Label::new(highlight(
                        code,
                        language,
                        p.text,
                        p.mint,
                        p.accent_bright,
                        p.muted,
                    ))
                    .wrap()
                    .selectable(true),
                );
            });
        bounds = bounds.union(card.response.rect);
        text = &body[close + 3..];
    }
    if !text.trim().is_empty() || bounds == Rect::NOTHING {
        bounds = bounds.union(plain(ui, text));
    }
    bounds
}

fn plain(ui: &mut Ui, text: &str) -> Rect {
    ui.add(
        Label::new(RichText::new(text).monospace().size(14.))
            .wrap()
            .selectable(true),
    )
    .rect
}

fn highlight(
    code: &str,
    language: &str,
    normal: Color32,
    string: Color32,
    keyword: Color32,
    comment: Color32,
) -> LayoutJob {
    let keywords = match language {
        "rust" | "rs" => {
            "fn let mut pub impl enum struct use mod self Self crate match if else for while return true false const as in ref move async await unsafe dyn where"
        }
        "python" | "py" => {
            "def class return import from for in while break continue if else elif True False None try except async await with as lambda yield"
        }
        "javascript" | "js" | "typescript" | "ts" => {
            "const let var function class return import from export if else for while new true false null async await interface type switch case"
        }
        "json" => "true false null",
        "bash" | "sh" | "powershell" | "ps1" => {
            "if then fi else for in do done function param return foreach"
        }
        _ => "",
    };
    let hash_comments = matches!(
        language,
        "python" | "py" | "bash" | "sh" | "powershell" | "ps1"
    );
    let mut job = LayoutJob::default();
    let mut rest = code;
    while let Some(c) = rest.chars().next() {
        let (bytes, color) = if keywords.is_empty() {
            (rest.len(), normal)
        } else if (hash_comments && rest.starts_with('#'))
            || (!hash_comments && rest.starts_with("//"))
        {
            (rest.find('\n').unwrap_or(rest.len()), comment)
        } else if matches!(c, '"' | '\'' | '\x60') {
            let mut end = c.len_utf8();
            let mut escaped = false;
            for ch in rest[c.len_utf8()..].chars() {
                end += ch.len_utf8();
                if ch == c && !escaped {
                    break;
                }
                escaped = ch == '\\' && !escaped;
            }
            (end, string)
        } else if c.is_alphanumeric() || c == '_' {
            let end = rest
                .find(|ch: char| !ch.is_alphanumeric() && ch != '_')
                .unwrap_or(rest.len());
            let color = if keywords.split_ascii_whitespace().any(|k| k == &rest[..end]) {
                keyword
            } else {
                normal
            };
            (end, color)
        } else {
            (c.len_utf8(), normal)
        };
        job.append(
            &rest[..bytes],
            0.,
            TextFormat {
                font_id: FontId::monospace(14.),
                color,
                ..Default::default()
            },
        );
        rest = &rest[bytes..];
    }
    job
}
