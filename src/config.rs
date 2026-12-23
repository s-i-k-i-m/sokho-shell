//! Persistent user configuration, aliases, history, and `z` frecency database.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::theme::{find_theme, ThemePalette, THEMES};

pub const PROMPT_STYLES: &[&str] = &["powerline", "minimal"];

#[derive(Debug, Clone)]
pub struct FrecencyEntry {
    pub score: f64,
    pub last: u64,
}

#[derive(Debug, Clone)]
pub struct SokhoConfig {
    pub home: PathBuf,
    pub theme: String,
    pub prompt_style: String,
    pub show_banner: bool,
    pub aliases: BTreeMap<String, String>,
    pub frecency: BTreeMap<String, FrecencyEntry>,
    pub history: Vec<String>,
}

impl SokhoConfig {
    pub fn default_home() -> PathBuf {
        if let Ok(override_dir) = std::env::var("SOKHO_HOME") {
            if !override_dir.trim().is_empty() {
                return PathBuf::from(override_dir);
            }
        }
        home_dir().join(".sokho")
    }

    pub fn config_path(&self) -> PathBuf {
        self.home.join("config.json")
    }

    pub fn history_path(&self) -> PathBuf {
        self.home.join("history")
    }

    pub fn frecency_path(&self) -> PathBuf {
        self.home.join("frecency.json")
    }

    pub fn palette(&self) -> &'static ThemePalette {
        find_theme(&self.theme).unwrap_or(&THEMES[0])
    }

    pub fn load(home_override: Option<PathBuf>) -> Self {
        let home = home_override.unwrap_or_else(Self::default_home);
        let mut aliases = BTreeMap::new();
        aliases.insert("ll".into(), "ls -l".into());
        aliases.insert("la".into(), "ls -la".into());
        aliases.insert("cls".into(), "clear".into());
        aliases.insert("gs".into(), "git status".into());
        aliases.insert("gl".into(), "git log --oneline -n 15".into());

        let mut cfg = Self {
            home,
            theme: "catppuccin-mocha".into(),
            prompt_style: "powerline".into(),
            show_banner: true,
            aliases,
            frecency: BTreeMap::new(),
            history: Vec::new(),
        };
        let _ = fs::create_dir_all(&cfg.home);

        if let Ok(raw) = fs::read_to_string(cfg.config_path()) {
            if let Ok(JsonVal::Obj(map)) = parse_json(&raw) {
                if let Some(JsonVal::Str(t)) = map.get("theme") {
                    if find_theme(t).is_some() {
                        cfg.theme = t.clone();
                    }
                }
                if let Some(JsonVal::Str(ps)) = map.get("prompt_style") {
                    if PROMPT_STYLES.contains(&ps.as_str()) {
                        cfg.prompt_style = ps.clone();
                    }
                }
                if let Some(JsonVal::Bool(b)) = map.get("show_banner") {
                    cfg.show_banner = *b;
                }
                if let Some(JsonVal::Obj(al)) = map.get("aliases") {
                    let mut loaded = BTreeMap::new();
                    for (k, v) in al {
                        if let JsonVal::Str(s) = v {
                            loaded.insert(k.clone(), s.clone());
                        }
                    }
                    cfg.aliases = loaded;
                }
            }
        } else {
            cfg.save();
        }

        if let Ok(raw) = fs::read_to_string(cfg.frecency_path()) {
            if let Ok(JsonVal::Obj(map)) = parse_json(&raw) {
                for (path, val) in map {
                    if let JsonVal::Obj(meta) = val {
                        let score = match meta.get("score") {
                            Some(JsonVal::Num(n)) => *n,
                            _ => 1.0,
                        };
                        let last = match meta.get("last") {
                            Some(JsonVal::Num(n)) => *n as u64,
                            _ => 0,
                        };
                        cfg.frecency.insert(path, FrecencyEntry { score, last });
                    }
                }
            }
        }

        if let Ok(raw) = fs::read_to_string(cfg.history_path()) {
            for line in raw.lines() {
                let cleaned = line.strip_prefix('+').unwrap_or(line).trim_end();
                if line.starts_with('#') || cleaned.is_empty() {
                    continue;
                }
                if cfg.history.last().map(String::as_str) != Some(cleaned) {
                    cfg.history.push(cleaned.to_string());
                }
            }
        }

        cfg
    }

    pub fn save(&self) {
        let _ = fs::create_dir_all(&self.home);
        let mut out = String::from("{\n");
        out.push_str(&format!("  \"theme\": {},\n", json_quote(&self.theme)));
        out.push_str(&format!("  \"prompt_style\": {},\n", json_quote(&self.prompt_style)));
        out.push_str(&format!("  \"show_banner\": {},\n", self.show_banner));
        out.push_str("  \"aliases\": {\n");
        let len = self.aliases.len();
        for (idx, (k, v)) in self.aliases.iter().enumerate() {
            let comma = if idx + 1 < len { "," } else { "" };
            out.push_str(&format!("    {}: {}{}\n", json_quote(k), json_quote(v), comma));
        }
        out.push_str("  }\n}\n");
        let _ = fs::write(self.config_path(), out);
    }

    pub fn save_frecency(&self) {
        let _ = fs::create_dir_all(&self.home);
        let mut out = String::from("{\n");
        let len = self.frecency.len();
        for (idx, (path, entry)) in self.frecency.iter().enumerate() {
            let comma = if idx + 1 < len { "," } else { "" };
            out.push_str(&format!(
                "  {}: {{\"score\": {:.2}, \"last\": {}}}{}\n",
                json_quote(path),
                entry.score,
                entry.last,
                comma
            ));
        }
        out.push_str("}\n");
        let _ = fs::write(self.frecency_path(), out);
    }

    pub fn append_history(&mut self, line: &str) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return;
        }
        if self.history.last().map(String::as_str) == Some(trimmed) {
            return;
        }
        self.history.push(trimmed.to_string());
        let _ = fs::create_dir_all(&self.home);
        if let Ok(mut fh) = OpenOptions::new().create(true).append(true).open(self.history_path()) {
            let _ = writeln!(fh, "{}", trimmed);
        }
    }

    pub fn set_theme(&mut self, id: &str) -> bool {
        if let Some(theme) = find_theme(id) {
            self.theme = theme.id.to_string();
            self.save();
            true
        } else {
            false
        }
    }

    pub fn set_prompt_style(&mut self, style: &str) -> bool {
        let low = style.to_ascii_lowercase();
        if PROMPT_STYLES.contains(&low.as_str()) {
            self.prompt_style = low;
            self.save();
            true
        } else {
            false
        }
    }

    pub fn record_visit(&mut self, path: &Path) {
        let resolved = fs::canonicalize(path)
            .map(clean_verbatim_path)
            .unwrap_or_else(|_| path.to_path_buf());
        let key = resolved.to_string_lossy().to_string();
        let now = now_unix_secs();
        let entry = self.frecency.entry(key).or_insert(FrecencyEntry { score: 0.0, last: now });
        entry.score = (entry.score + 1.0).min(10_000.0);
        entry.last = now;
        self.save_frecency();
    }

    pub fn rank_directories(&self, terms: &[String]) -> Vec<(String, f64)> {
        let now = now_unix_secs();
        let lowered: Vec<String> = terms.iter().filter(|t| !t.is_empty()).map(|t| t.to_ascii_lowercase()).collect();
        let mut out = Vec::new();

        for (dir_str, meta) in &self.frecency {
            let path = Path::new(dir_str);
            if !path.is_dir() {
                continue;
            }
            let low = dir_str.to_ascii_lowercase();
            if !lowered.iter().all(|t| low.contains(t.as_str())) {
                continue;
            }
            let age_hours = now.saturating_sub(meta.last) as f64 / 3600.0;
            let recency = if age_hours < 1.0 {
                4.0
            } else if age_hours < 24.0 {
                2.0
            } else {
                1.0 / (1.0 + age_hours / 168.0)
            };
            let mut rank = meta.score * recency;
            if let (Some(last_term), Some(name)) = (lowered.last(), path.file_name()) {
                if name.to_string_lossy().to_ascii_lowercase().contains(last_term.as_str()) {
                    rank *= 1.5;
                }
            }
            out.push((dir_str.clone(), rank));
        }

        out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        out
    }
}

pub fn home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn clean_verbatim_path(path: PathBuf) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        path
    }
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn json_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[derive(Debug, Clone)]
enum JsonVal {
    Obj(BTreeMap<String, JsonVal>),
    Str(String),
    Num(f64),
    Bool(bool),
    Null,
}

fn parse_json(src: &str) -> Result<JsonVal, ()> {
    let chars: Vec<char> = src.trim_start_matches('\u{feff}').chars().collect();
    let mut idx = 0;
    parse_val(&chars, &mut idx)
}

fn skip_ws(chars: &[char], idx: &mut usize) {
    while *idx < chars.len() && chars[*idx].is_whitespace() {
        *idx += 1;
    }
}

fn parse_val(chars: &[char], idx: &mut usize) -> Result<JsonVal, ()> {
    skip_ws(chars, idx);
    if *idx >= chars.len() {
        return Err(());
    }
    match chars[*idx] {
        '{' => parse_obj(chars, idx),
        '"' => parse_str(chars, idx).map(JsonVal::Str),
        't' if chars[*idx..].starts_with(&['t', 'r', 'u', 'e']) => {
            *idx += 4;
            Ok(JsonVal::Bool(true))
        }
        'f' if chars[*idx..].starts_with(&['f', 'a', 'l', 's', 'e']) => {
            *idx += 5;
            Ok(JsonVal::Bool(false))
        }
        'n' if chars[*idx..].starts_with(&['n', 'u', 'l', 'l']) => {
            *idx += 4;
            Ok(JsonVal::Null)
        }
        c if c == '-' || c.is_ascii_digit() => {
            let start = *idx;
            while *idx < chars.len()
                && (chars[*idx].is_ascii_digit() || matches!(chars[*idx], '.' | '-' | '+' | 'e' | 'E'))
            {
                *idx += 1;
            }
            let num_str: String = chars[start..*idx].iter().collect();
            num_str.parse::<f64>().map(JsonVal::Num).map_err(|_| ())
        }
        _ => Err(()),
    }
}

fn parse_obj(chars: &[char], idx: &mut usize) -> Result<JsonVal, ()> {
    *idx += 1; // '{'
    let mut map = BTreeMap::new();
    skip_ws(chars, idx);
    if *idx < chars.len() && chars[*idx] == '}' {
        *idx += 1;
        return Ok(JsonVal::Obj(map));
    }
    loop {
        skip_ws(chars, idx);
        let key = parse_str(chars, idx)?;
        skip_ws(chars, idx);
        if *idx >= chars.len() || chars[*idx] != ':' {
            return Err(());
        }
        *idx += 1;
        let val = parse_val(chars, idx)?;
        map.insert(key, val);
        skip_ws(chars, idx);
        if *idx >= chars.len() {
            return Err(());
        }
        match chars[*idx] {
            ',' => *idx += 1,
            '}' => {
                *idx += 1;
                return Ok(JsonVal::Obj(map));
            }
            _ => return Err(()),
        }
    }
}

fn parse_str(chars: &[char], idx: &mut usize) -> Result<String, ()> {
    if *idx >= chars.len() || chars[*idx] != '"' {
        return Err(());
    }
    *idx += 1;
    let mut out = String::new();
    while *idx < chars.len() {
        let ch = chars[*idx];
        *idx += 1;
        if ch == '"' {
            return Ok(out);
        }
        if ch == '\\' {
            if *idx >= chars.len() {
                return Err(());
            }
            let esc = chars[*idx];
            *idx += 1;
            match esc {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'u' if *idx + 4 <= chars.len() => {
                    let hex: String = chars[*idx..*idx + 4].iter().collect();
                    if let Ok(cp) = u32::from_str_radix(&hex, 16) {
                        if let Some(c) = char::from_u32(cp) {
                            out.push(c);
                        }
                    }
                    *idx += 4;
                }
                other => out.push(other),
            }
        } else {
            out.push(ch);
        }
    }
    Err(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_persists_theme_and_aliases() {
        let tmp = std::env::temp_dir().join(format!("sokho_cfg_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let mut cfg = SokhoConfig::load(Some(tmp.clone()));
        assert_eq!(cfg.theme, "catppuccin-mocha");
        assert!(cfg.set_theme("tokyo-night"));
        assert!(cfg.set_prompt_style("minimal"));
        cfg.aliases.insert("hi".into(), "echo sokho".into());
        cfg.save();

        let reloaded = SokhoConfig::load(Some(tmp.clone()));
        assert_eq!(reloaded.theme, "tokyo-night");
        assert_eq!(reloaded.prompt_style, "minimal");
        assert_eq!(reloaded.aliases.get("hi").map(String::as_str), Some("echo sokho"));
        let _ = fs::remove_dir_all(&tmp);
    }
}
