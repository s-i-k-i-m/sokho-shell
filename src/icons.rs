//! Nerd Font file and directory icons mapped to semantic theme colors.

use std::path::Path;

use crate::theme::{Rgb, ThemePalette};

#[derive(Clone, Copy)]
pub enum ColorRole {
    Mauve,
    Lavender,
    Blue,
    Sapphire,
    Teal,
    Green,
    Yellow,
    Peach,
    Red,
    Pink,
    Overlay0,
    Subtext,
    Text,
}

impl ColorRole {
    pub fn resolve(self, pal: &ThemePalette) -> Rgb {
        match self {
            ColorRole::Mauve => pal.mauve,
            ColorRole::Lavender => pal.lavender,
            ColorRole::Blue => pal.blue,
            ColorRole::Sapphire => pal.sapphire,
            ColorRole::Teal => pal.teal,
            ColorRole::Green => pal.green,
            ColorRole::Yellow => pal.yellow,
            ColorRole::Peach => pal.peach,
            ColorRole::Red => pal.red,
            ColorRole::Pink => pal.pink,
            ColorRole::Overlay0 => pal.overlay0,
            ColorRole::Subtext => pal.subtext,
            ColorRole::Text => pal.text,
        }
    }
}

pub fn get_path_icon(path: &Path) -> (&'static str, ColorRole) {
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    match name.as_str() {
        ".git" => return ("󰊢", ColorRole::Peach),
        ".gitignore" => return ("󰊢", ColorRole::Overlay0),
        ".github" => return ("", ColorRole::Lavender),
        ".vscode" => return ("", ColorRole::Blue),
        "node_modules" => return ("", ColorRole::Green),
        "target" => return ("", ColorRole::Overlay0),
        "cargo.toml" => return ("", ColorRole::Peach),
        "cargo.lock" => return ("󰌾", ColorRole::Overlay0),
        "package.json" => return ("", ColorRole::Green),
        "readme.md" => return ("󰂺", ColorRole::Teal),
        "dockerfile" => return ("󰡨", ColorRole::Sapphire),
        _ => {}
    }

    if path.is_dir() {
        return ("", ColorRole::Blue);
    }

    let ext = path
        .extension()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        "rs" => ("", ColorRole::Peach),
        "py" => ("", ColorRole::Yellow),
        "ps1" | "psm1" => ("󰨊", ColorRole::Blue),
        "psd1" => ("󰨊", ColorRole::Sapphire),
        "js" | "mjs" => ("", ColorRole::Yellow),
        "ts" => ("", ColorRole::Blue),
        "tsx" | "jsx" => ("", ColorRole::Sapphire),
        "go" => ("", ColorRole::Sapphire),
        "c" | "cpp" => ("", ColorRole::Blue),
        "h" | "hpp" => ("", ColorRole::Mauve),
        "cs" => ("󰌛", ColorRole::Mauve),
        "html" => ("", ColorRole::Peach),
        "css" => ("", ColorRole::Blue),
        "json" => ("", ColorRole::Yellow),
        "toml" => ("", ColorRole::Peach),
        "yaml" | "yml" => ("", ColorRole::Pink),
        "md" => ("", ColorRole::Teal),
        "txt" => ("󰈙", ColorRole::Text),
        "log" => ("󰌱", ColorRole::Subtext),
        "csv" => ("󰈛", ColorRole::Green),
        "exe" => ("", ColorRole::Green),
        "bat" | "cmd" => ("", ColorRole::Green),
        "sh" => ("", ColorRole::Green),
        "zip" | "tar" | "gz" | "7z" => ("", ColorRole::Red),
        "png" | "jpg" | "jpeg" => ("󰋩", ColorRole::Pink),
        "svg" => ("󰜡", ColorRole::Yellow),
        "ico" => ("󰋩", ColorRole::Mauve),
        "pdf" => ("", ColorRole::Red),
        "lock" => ("󰌾", ColorRole::Overlay0),
        _ => ("󰈔", ColorRole::Text),
    }
}
