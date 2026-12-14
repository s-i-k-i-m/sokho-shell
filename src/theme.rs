//! Truecolor themes and ANSI formatting helpers for Sokho Shell.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub fn fg(self) -> String {
        format!("\x1b[38;2;{};{};{}m", self.0, self.1, self.2)
    }

    pub fn bg(self) -> String {
        format!("\x1b[48;2;{};{};{}m", self.0, self.1, self.2)
    }

    pub fn paint(self, text: &str) -> String {
        format!("\x1b[38;2;{};{};{}m{}\x1b[0m", self.0, self.1, self.2, text)
    }

    pub fn bold(self, text: &str) -> String {
        format!("\x1b[1;38;2;{};{};{}m{}\x1b[0m", self.0, self.1, self.2, text)
    }
}

pub const RESET: &str = "\x1b[0m";

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct ThemePalette {
    pub id: &'static str,
    pub name: &'static str,
    pub base: Rgb,
    pub mantle: Rgb,
    pub crust: Rgb,
    pub surface0: Rgb,
    pub surface1: Rgb,
    pub overlay0: Rgb,
    pub text: Rgb,
    pub subtext: Rgb,
    pub mauve: Rgb,
    pub lavender: Rgb,
    pub blue: Rgb,
    pub sapphire: Rgb,
    pub teal: Rgb,
    pub green: Rgb,
    pub yellow: Rgb,
    pub peach: Rgb,
    pub red: Rgb,
    pub pink: Rgb,
}

pub const THEMES: &[ThemePalette] = &[
    ThemePalette {
        id: "catppuccin-mocha",
        name: "Catppuccin Mocha",
        base: Rgb(0x1e, 0x1e, 0x2e),
        mantle: Rgb(0x18, 0x18, 0x25),
        crust: Rgb(0x11, 0x11, 0x1b),
        surface0: Rgb(0x31, 0x32, 0x44),
        surface1: Rgb(0x45, 0x47, 0x5a),
        overlay0: Rgb(0x6c, 0x70, 0x86),
        text: Rgb(0xcd, 0xd6, 0xf4),
        subtext: Rgb(0xa6, 0xad, 0xc8),
        mauve: Rgb(0xcb, 0xa6, 0xf7),
        lavender: Rgb(0xb4, 0xbe, 0xfe),
        blue: Rgb(0x89, 0xb4, 0xfa),
        sapphire: Rgb(0x74, 0xc7, 0xec),
        teal: Rgb(0x94, 0xe2, 0xd5),
        green: Rgb(0xa6, 0xe3, 0xa1),
        yellow: Rgb(0xf9, 0xe2, 0xaf),
        peach: Rgb(0xfa, 0xb3, 0x87),
        red: Rgb(0xf3, 0x8b, 0xa8),
        pink: Rgb(0xf5, 0xc2, 0xe7),
    },
    ThemePalette {
        id: "tokyo-night",
        name: "Tokyo Night",
        base: Rgb(0x1a, 0x1b, 0x26),
        mantle: Rgb(0x16, 0x16, 0x1e),
        crust: Rgb(0x10, 0x10, 0x14),
        surface0: Rgb(0x29, 0x2e, 0x42),
        surface1: Rgb(0x3b, 0x42, 0x61),
        overlay0: Rgb(0x56, 0x5f, 0x89),
        text: Rgb(0xc0, 0xca, 0xf5),
        subtext: Rgb(0xa9, 0xb1, 0xd6),
        mauve: Rgb(0xbb, 0x9a, 0xf7),
        lavender: Rgb(0x7a, 0xa2, 0xf7),
        blue: Rgb(0x7a, 0xa2, 0xf7),
        sapphire: Rgb(0x7d, 0xcf, 0xff),
        teal: Rgb(0x73, 0xda, 0xca),
        green: Rgb(0x9e, 0xce, 0x6a),
        yellow: Rgb(0xe0, 0xaf, 0x68),
        peach: Rgb(0xff, 0x9e, 0x64),
        red: Rgb(0xf7, 0x76, 0x8e),
        pink: Rgb(0xf7, 0x76, 0x8e),
    },
    ThemePalette {
        id: "dracula",
        name: "Dracula",
        base: Rgb(0x28, 0x2a, 0x36),
        mantle: Rgb(0x21, 0x22, 0x2c),
        crust: Rgb(0x19, 0x1a, 0x21),
        surface0: Rgb(0x44, 0x47, 0x5a),
        surface1: Rgb(0x62, 0x72, 0xa4),
        overlay0: Rgb(0x62, 0x72, 0xa4),
        text: Rgb(0xf8, 0xf8, 0xf2),
        subtext: Rgb(0xbf, 0xbf, 0xbf),
        mauve: Rgb(0xbd, 0x93, 0xf9),
        lavender: Rgb(0xbd, 0x93, 0xf9),
        blue: Rgb(0x8b, 0xe9, 0xfd),
        sapphire: Rgb(0x8b, 0xe9, 0xfd),
        teal: Rgb(0x50, 0xfa, 0x7b),
        green: Rgb(0x50, 0xfa, 0x7b),
        yellow: Rgb(0xf1, 0xfa, 0x8c),
        peach: Rgb(0xff, 0xb8, 0x6c),
        red: Rgb(0xff, 0x55, 0x55),
        pink: Rgb(0xff, 0x79, 0xc6),
    },
    ThemePalette {
        id: "gruvbox-dark",
        name: "Gruvbox Dark",
        base: Rgb(0x28, 0x28, 0x28),
        mantle: Rgb(0x1d, 0x20, 0x21),
        crust: Rgb(0x14, 0x16, 0x17),
        surface0: Rgb(0x3c, 0x38, 0x36),
        surface1: Rgb(0x50, 0x49, 0x45),
        overlay0: Rgb(0x92, 0x83, 0x74),
        text: Rgb(0xeb, 0xdb, 0xb2),
        subtext: Rgb(0xbd, 0xae, 0x93),
        mauve: Rgb(0xd3, 0x86, 0x9b),
        lavender: Rgb(0x83, 0xa5, 0x98),
        blue: Rgb(0x83, 0xa5, 0x98),
        sapphire: Rgb(0x8e, 0xc0, 0x7c),
        teal: Rgb(0x8e, 0xc0, 0x7c),
        green: Rgb(0xb8, 0xbb, 0x26),
        yellow: Rgb(0xfa, 0xbd, 0x2f),
        peach: Rgb(0xfe, 0x80, 0x19),
        red: Rgb(0xfb, 0x49, 0x34),
        pink: Rgb(0xd3, 0x86, 0x9b),
    },
];

pub fn find_theme(id: &str) -> Option<&'static ThemePalette> {
    THEMES.iter().find(|t| t.id.eq_ignore_ascii_case(id))
}

/// Strip ANSI CSI escapes and count printable terminal cells (approximated per char).
pub fn visible_width(s: &str) -> usize {
    let mut width = 0usize;
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            continue;
        }
        width += 1;
    }
    width
}
