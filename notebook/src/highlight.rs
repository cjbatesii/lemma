//! Light syntax colouring for input cells: comments, strings, pattern
//! names and slots, and symbols that are not built in (shown in blue, as
//! Mathematica does, which makes a misspelt function name stand out).

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{Color32, FontId};
use std::collections::HashSet;
use std::sync::OnceLock;

pub struct Palette {
    pub text: Color32,
    pub comment: Color32,
    pub string: Color32,
    pub pattern: Color32,
    pub user: Color32,
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            text: Color32::from_rgb(222, 224, 228),
            comment: Color32::from_rgb(128, 136, 150),
            string: Color32::from_rgb(226, 170, 112),
            pattern: Color32::from_rgb(120, 200, 140),
            user: Color32::from_rgb(130, 175, 245),
        }
    } else {
        Palette {
            text: Color32::from_rgb(20, 20, 24),
            comment: Color32::from_rgb(120, 125, 135),
            string: Color32::from_rgb(150, 80, 30),
            pattern: Color32::from_rgb(30, 130, 60),
            user: Color32::from_rgb(30, 80, 190),
        }
    }
}

fn builtins() -> &'static HashSet<&'static str> {
    static S: OnceLock<HashSet<&'static str>> = OnceLock::new();
    S.get_or_init(|| {
        let mut s: HashSet<&'static str> = lemma_kernel::builtins::NAMES.iter().chain(lemma_kernel::builtins::program::NAMES).chain(lemma_kernel::stats::dates::NAMES).chain(lemma_kernel::stats::sql::NAMES).chain(lemma_kernel::stats::rank::NAMES).chain(lemma_kernel::stats::learn::NAMES).chain(lemma_kernel::stats::ts::NAMES).chain(lemma_kernel::builtins::strpat::NAMES).chain(lemma_kernel::stats::NAMES).chain(lemma_kernel::stats::dist::NAMES).chain(lemma_kernel::stats::tests::NAMES).copied().collect();
        for (n, _) in lemma_kernel::builtins::ATTRIBUTES {
            s.insert(n);
        }
        for n in ["Automatic", "None", "$Aborted", "$Failed"] {
            s.insert(n);
        }
        s
    })
}

pub fn layout(text: &str, font: FontId, p: &Palette) -> LayoutJob {
    let mut job = LayoutJob::default();
    let fmt = |c: Color32| TextFormat { font_id: font.clone(), color: c, ..Default::default() };
    let b = text.as_bytes();
    let n = b.len();
    let mut i = 0;
    while i < n {
        let ch = b[i];
        let start = i;
        let color = if ch == b'(' && i + 1 < n && b[i + 1] == b'*' {
            let mut depth = 0;
            while i < n {
                if i + 1 < n && b[i] == b'(' && b[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if i + 1 < n && b[i] == b'*' && b[i + 1] == b')' {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            p.comment
        } else if ch == b'"' {
            i += 1;
            while i < n && b[i] != b'"' {
                if b[i] == b'\\' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(n);
            p.string
        } else if ch.is_ascii_digit() {
            while i < n && (b[i].is_ascii_digit() || b[i] == b'.') {
                i += 1;
            }
            p.text
        } else if ch.is_ascii_alphabetic() || ch == b'$' {
            while i < n && (b[i].is_ascii_alphanumeric() || b[i] == b'$') {
                i += 1;
            }
            let word = &text[start..i];
            if i < n && b[i] == b'_' {
                // pattern name with its blanks and head: x_, x__Integer
                while i < n && b[i] == b'_' {
                    i += 1;
                }
                while i < n && (b[i].is_ascii_alphanumeric() || b[i] == b'$') {
                    i += 1;
                }
                p.pattern
            } else if builtins().contains(word) {
                p.text
            } else {
                p.user
            }
        } else if ch == b'_' || ch == b'#' {
            i += 1;
            while i < n && (b[i] == b'_' || b[i] == b'#' || b[i].is_ascii_alphanumeric()) {
                i += 1;
            }
            p.pattern
        } else {
            i += text[i..].chars().next().unwrap().len_utf8();
            p.text
        };
        // a backslash escape at the end of a string can overrun by one byte
        let end = i.min(n);
        if !text.is_char_boundary(end) {
            i = (end..=n).find(|&j| text.is_char_boundary(j)).unwrap_or(n);
        }
        job.append(&text[start..i.min(n)], 0.0, fmt(color));
    }
    job
}
