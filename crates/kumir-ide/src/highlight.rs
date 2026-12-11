use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId};
use kumir_core::lexer::keyword_kind;
use kumir_core::TokenKind;

pub fn highlight_kumir(text: &str, font_size: f32, dark_mode: bool) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font = FontId::monospace(font_size);

    let (c_default, c_keyword, c_type, c_string, c_comment, c_number, c_bool) = if dark_mode {
        (
            Color32::from_rgb(220, 223, 230),
            Color32::from_rgb(130, 170, 255),
            Color32::from_rgb(78, 201, 176),
            Color32::from_rgb(195, 232, 141),
            Color32::from_rgb(120, 128, 145),
            Color32::from_rgb(247, 140, 108),
            Color32::from_rgb(255, 203, 107),
        )
    } else {
        (
            Color32::from_rgb(35, 38, 45),
            Color32::from_rgb(0, 80, 195),
            Color32::from_rgb(0, 128, 128),
            Color32::from_rgb(40, 130, 40),
            Color32::from_rgb(130, 135, 145),
            Color32::from_rgb(185, 90, 0),
            Color32::from_rgb(145, 70, 170),
        )
    };

    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let rest = &text[i..];
        let ch = rest.chars().next().unwrap();

        // Comment `| ...`
        if ch == '|' {
            let end = rest.find('\n').map(|p| i + p).unwrap_or(bytes.len());
            job.append(
                &text[i..end],
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color: c_comment,
                    italics: true,
                    ..Default::default()
                },
            );
            i = end;
            continue;
        }

        // String literal `'...'` or `"..."`
        if ch == '\'' || ch == '"' {
            let quote = ch;
            let mut end = i + ch.len_utf8();
            while end < bytes.len() {
                let c = text[end..].chars().next().unwrap();
                end += c.len_utf8();
                if c == quote || c == '\n' {
                    break;
                }
            }
            job.append(
                &text[i..end],
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color: c_string,
                    ..Default::default()
                },
            );
            i = end;
            continue;
        }

        // Numbers
        if ch.is_ascii_digit() || ch == '$' {
            let mut end = i + ch.len_utf8();
            while end < bytes.len() {
                let c = text[end..].chars().next().unwrap();
                if c.is_ascii_alphanumeric() || c == '.' {
                    end += c.len_utf8();
                } else {
                    break;
                }
            }
            job.append(
                &text[i..end],
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color: c_number,
                    ..Default::default()
                },
            );
            i = end;
            continue;
        }

        // Words (keywords or identifiers)
        if ch.is_alphabetic() || ch == '_' || ch == '@' {
            let mut end = i + ch.len_utf8();
            while end < bytes.len() {
                let c = text[end..].chars().next().unwrap();
                if c.is_alphanumeric() || c == '_' {
                    end += c.len_utf8();
                } else {
                    break;
                }
            }
            let word = &text[i..end];
            let color = match keyword_kind(word) {
                Some(TokenKind::KwType(_)) | Some(TokenKind::KwArray) => c_type,
                Some(TokenKind::KwTrue) | Some(TokenKind::KwFalse) => c_bool,
                Some(_) => c_keyword,
                None => c_default,
            };
            job.append(
                word,
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color,
                    ..Default::default()
                },
            );
            i = end;
            continue;
        }

        // Whitespace / punctuation
        let end = i + ch.len_utf8();
        job.append(
            &text[i..end],
            0.0,
            TextFormat {
                font_id: font.clone(),
                color: c_default,
                ..Default::default()
            },
        );
        i = end;
    }

    job
}
