//! Prompt rendering, startup banner, and live syntax highlighting.

use std::collections::BTreeMap;
use std::path::Path;

use crate::builtins::{is_builtin, is_cmd_internal, is_powershell_cmdlet, which_executable, APP_NAME, VERSION};
use crate::config::{clean_verbatim_path, home_dir, SokhoConfig};
use crate::git_info::get_git_status;
use crate::parser::{is_env_assignment, lex_spans, SpanKind};
use crate::theme::{visible_width, ThemePalette, RESET};
use crate::win32::{console_size, local_time_hm};

pub fn shorten_path(path: &Path) -> String {
    let clean = clean_verbatim_path(path.to_path_buf());
    let home = clean_verbatim_path(home_dir());
    let display = if let Ok(rel) = clean.strip_prefix(&home) {
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if rel_str.is_empty() {
            "~".to_string()
        } else {
            format!("~/{}", rel_str)
        }
    } else {
        clean.to_string_lossy().replace('\\', "/")
    };

    let parts: Vec<&str> = display.split('/').collect();
    if parts.len() > 5 {
        format!("{}/{}/…/{}/{}", parts[0], parts[1], parts[parts.len() - 2], parts[parts.len() - 1])
    } else {
        display
    }
}

fn active_env_name(env: &BTreeMap<String, String>) -> Option<String> {
    if let Some(venv) = env.get("VIRTUAL_ENV") {
        if !venv.is_empty() {
            return Path::new(venv)
                .file_name()
                .map(|s| s.to_string_lossy().to_string());
        }
    }
    if let Some(conda) = env.get("CONDA_DEFAULT_ENV") {
        if !conda.is_empty() && conda != "base" {
            return Some(conda.clone());
        }
    }
    None
}

fn format_duration(ms: u128) -> String {
    if ms < 1000 {
        format!("{}ms", ms)
    } else if ms < 60_000 {
        format!("{:.1}s", ms as f64 / 1000.0)
    } else {
        let secs = ms / 1000;
        format!("{}m{}s", secs / 60, secs % 60)
    }
}

/// Render the top Powerline bar (left segments + right-aligned status pill) if in `powerline` mode.
pub fn render_top_line(
    cfg: &SokhoConfig,
    env: &BTreeMap<String, String>,
    last_exit: i32,
    duration_ms: u128,
) -> Option<String> {
    if cfg.prompt_style == "minimal" {
        return None;
    }

    let pal = cfg.palette();
    let cwd = std::env::current_dir().unwrap_or_else(|_| Path::new(".").to_path_buf());
    let short_cwd = shorten_path(&cwd);
    let git = get_git_status(&cwd);
    let env_name = active_env_name(env);
    let user = env.get("USERNAME").cloned().unwrap_or_else(|| "user".into());
    let host = env.get("COMPUTERNAME").cloned().unwrap_or_else(|| "win".into());

    let mut segments: Vec<(crate::theme::Rgb, crate::theme::Rgb, String)> = vec![
        (pal.mauve, pal.crust, " 󱆃 sokho ".into()),
        (pal.surface0, pal.text, format!("  {}@{} ", user, host)),
        (pal.blue, pal.crust, format!("  {} ", short_cwd)),
    ];

    if let Some(g) = git {
        let bg = if g.is_dirty() { pal.peach } else { pal.green };
        let mut badges = Vec::new();
        if g.staged > 0 { badges.push(format!("+{}", g.staged)); }
        if g.modified > 0 { badges.push(format!("~{}", g.modified)); }
        if g.untracked > 0 { badges.push(format!("?{}", g.untracked)); }
        if g.ahead > 0 { badges.push(format!("⇡{}", g.ahead)); }
        if g.behind > 0 { badges.push(format!("⇣{}", g.behind)); }
        let suffix = if badges.is_empty() { String::new() } else { format!(" {}", badges.join(" ")) };
        segments.push((bg, pal.crust, format!(" 󰊢 {}{} ", g.branch, suffix)));
    }

    if let Some(env) = env_name {
        segments.push((pal.teal, pal.crust, format!("  {} ", env)));
    }

    let mut left = format!("{}", segments[0].0.fg());
    for (idx, (bg, fg, label)) in segments.iter().enumerate() {
        left.push_str(&format!("\x1b[1m{}{}{}", bg.bg(), fg.fg(), label));
        if idx + 1 < segments.len() {
            let next_bg = segments[idx + 1].0;
            left.push_str(&format!("{}{}", RESET, format!("{}{}", next_bg.bg(), bg.fg())));
        } else {
            left.push_str(&format!("{}{}{}", RESET, bg.fg(), RESET));
        }
    }

    let status_fg = if last_exit == 0 { pal.green } else { pal.red };
    let status_txt = if last_exit == 0 {
        " 󰄬 ".to_string()
    } else {
        format!(" ✘ {} ", last_exit)
    };
    let dur_txt = format!("│ 󱎫 {} │ 󰥔 {} ", format_duration(duration_ms), local_time_hm());
    let right_clean = format!(
        "{}{}{}\x1b[1m{}{}\x1b[22m{}{}{}{}",
        pal.surface0.fg(),
        pal.surface0.bg(),
        status_fg.fg(),
        status_txt,
        pal.subtext.fg(),
        dur_txt,
        RESET,
        pal.surface0.fg(),
        RESET
    );

    let (cols, _) = console_size();
    let lw = visible_width(&left);
    let rw = visible_width(&right_clean);
    if (cols as usize) > lw + rw + 2 {
        let gap = (cols as usize) - lw - rw;
        Some(format!("{}{}{}", left, " ".repeat(gap), right_clean))
    } else {
        Some(left)
    }
}

/// Render the input line prompt prefix (returns `(ansi_string, visible_cell_width)`).
pub fn render_input_prefix(
    cfg: &SokhoConfig,
    env: &BTreeMap<String, String>,
    last_exit: i32,
) -> (String, usize) {
    let pal = cfg.palette();
    let arrow_col = if last_exit == 0 { pal.green } else { pal.red };

    if cfg.prompt_style == "minimal" {
        let cwd = std::env::current_dir().unwrap_or_else(|_| Path::new(".").to_path_buf());
        let short = shorten_path(&cwd);
        let mut s = pal.blue.bold(&format!(" {}", short));
        if let Some(g) = get_git_status(&cwd) {
            let dirty = if g.is_dirty() {
                format!(" *{}", g.staged + g.modified + g.untracked)
            } else {
                String::new()
            };
            let gcol = if g.is_dirty() { pal.peach } else { pal.green };
            s.push_str(&gcol.bold(&format!("  󰊢 {}{}", g.branch, dirty)));
        }
        if let Some(env_name) = active_env_name(env) {
            s.push_str(&pal.teal.paint(&format!("   {}", env_name)));
        }
        s.push_str(&arrow_col.bold(" ❯ "));
        let w = visible_width(&s);
        return (s, w);
    }

    let s = format!("{}{}", pal.overlay0.paint("╰─"), arrow_col.bold("❯ "));
    let w = visible_width(&s);
    (s, w)
}

fn command_exists(cmd: &str, cfg: &SokhoConfig, env: &BTreeMap<String, String>) -> bool {
    if cfg.aliases.contains_key(cmd)
        || is_builtin(cmd)
        || is_powershell_cmdlet(cmd)
        || is_cmd_internal(cmd)
    {
        return true;
    }
    which_executable(cmd, env).is_some() || Path::new(cmd).exists()
}

/// Apply live syntax highlighting to an unsubmitted command line.
pub fn highlight_line(cfg: &SokhoConfig, env: &BTreeMap<String, String>, line: &str) -> String {
    let pal: &ThemePalette = cfg.palette();
    let Ok(spans) = lex_spans(line, false) else {
        return pal.text.paint(line);
    };

    let mut out = String::with_capacity(line.len() + 32);
    let mut cursor = 0usize;
    let mut expect_cmd = true;

    for sp in spans {
        if sp.start > cursor {
            out.push_str(&line[cursor..sp.start]);
        }
        match sp.kind {
            SpanKind::Op => {
                out.push_str(&pal.mauve.bold(&sp.raw));
                expect_cmd = matches!(sp.raw.as_str(), "|" | "&&" | "||" | ";");
            }
            SpanKind::Word(_) => {
                let raw = &sp.raw;
                if expect_cmd {
                    if let Some((k, v)) = is_env_assignment(raw) {
                        out.push_str(&pal.yellow.paint(k));
                        out.push_str(&pal.mauve.paint("="));
                        out.push_str(&pal.green.paint(v));
                    } else {
                        let col = if command_exists(raw, cfg, env) { pal.lavender } else { pal.red };
                        out.push_str(&col.bold(raw));
                        expect_cmd = false;
                    }
                } else if raw.starts_with('\'') || raw.starts_with('"') {
                    out.push_str(&pal.green.paint(raw));
                } else if raw.starts_with('-') && raw.len() > 1 {
                    out.push_str(&pal.peach.paint(raw));
                } else if (raw.starts_with('$') || raw.starts_with('%')) && raw.len() > 1 {
                    out.push_str(&pal.yellow.paint(raw));
                } else if Path::new(raw).exists() {
                    out.push_str(&format!("\x1b[4m{}{}{}", pal.sapphire.fg(), raw, RESET));
                } else {
                    out.push_str(&pal.text.paint(raw));
                }
            }
        }
        cursor = sp.end;
    }

    if cursor < line.len() {
        out.push_str(&pal.overlay0.paint(&line[cursor..]));
    }
    out
}

pub fn print_banner(cfg: &SokhoConfig) {
    if !cfg.show_banner {
        return;
    }
    let pal = cfg.palette();
    let line1 = format!(
        "{} {}  {}  {} {}  {}  {}",
        pal.mauve.bold(&format!("󱆃 {}", APP_NAME)),
        pal.lavender.bold(&format!("v{}", VERSION)),
        pal.overlay0.paint("•"),
        pal.blue.paint("Theme:"),
        pal.text.paint(pal.name),
        pal.overlay0.paint("•"),
        pal.teal.paint("Rust Native")
    );
    let line2 = format!(
        "{} {}, {}, {}, {}, {}  {}  {} {} complete  {} accept  {} history",
        pal.subtext.paint("Commands:"),
        pal.green.paint("help"),
        pal.green.paint("sysinfo"),
        pal.green.paint("theme"),
        pal.green.paint("z"),
        pal.green.paint("ls"),
        pal.overlay0.paint("│"),
        pal.subtext.paint("Keys:"),
        pal.peach.paint("Tab"),
        pal.peach.paint("→"),
        pal.peach.paint("Ctrl+R")
    );
    let w = visible_width(&line1).max(visible_width(&line2)) + 4;
    println!("{}", pal.surface1.paint(&format!("╭{}╮", "─".repeat(w))));
    for l in [&line1, &line2] {
        let pad = w.saturating_sub(visible_width(l) + 2);
        println!("{}  {}{}  {}", pal.surface1.paint("│"), l, " ".repeat(pad), pal.surface1.paint("│"));
    }
    println!("{}", pal.surface1.paint(&format!("╰{}╯", "─".repeat(w))));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_prompts_and_highlights_safely() {
        let tmp = std::env::temp_dir().join(format!("sokho_prompt_test_{}", std::process::id()));
        let mut cfg = SokhoConfig::load(Some(tmp.clone()));
        let env = BTreeMap::new();
        let top = render_top_line(&cfg, &env, 0, 42).unwrap();
        assert!(top.contains("sokho"));
        let (pref, pw) = render_input_prefix(&cfg, &env, 0);
        assert!(pw >= 3 && !pref.is_empty());

        cfg.set_prompt_style("minimal");
        assert!(render_top_line(&cfg, &env, 0, 10).is_none());
        let (_, mpw) = render_input_prefix(&cfg, &env, 1);
        assert!(mpw >= 3);

        let hl = highlight_line(&cfg, &env, "RUST_BACKTRACE=1 ls -la | grep \"unclosed");
        assert!(hl.contains("ls"));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
