//! Built-in command suite for Sokho Shell.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::config::{clean_verbatim_path, home_dir, SokhoConfig, PROMPT_STYLES};
use crate::icons::get_path_icon;
use crate::theme::{visible_width, ThemePalette, RESET, THEMES};
use crate::win32::{
    console_size, cpu_load_percent, disk_info, format_system_time, memory_info,
    path_exists_as_file, read_registry_env, uptime_hm, windows_version_string,
};

pub const APP_NAME: &str = "Sokho Shell";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub const BUILTIN_NAMES: &[&str] = &[
    "help", "clear", "cls", "pwd", "cd", "..", "...", "....", "z", "ls", "dir", "tree", "cat",
    "type", "head", "tail", "mkdir", "md", "mkcd", "touch", "rm", "del", "rd", "rmdir", "cp",
    "copy", "mv", "ren", "rename", "grep", "find", "which", "echo", "env", "export", "set",
    "unset", "alias", "unalias", "history", "theme", "sysinfo", "neofetch", "ps", "activate",
    "deactivate", "source", ".", "refresh-env", "refreshenv", "reload", "exit", "quit",
];

pub const POWERSHELL_VERBS: &[&str] = &[
    "get", "set", "new", "remove", "test", "invoke", "start", "stop", "restart", "select", "where",
    "sort", "measure", "format", "out", "export", "import", "convertto", "convertfrom", "enable",
    "disable", "install", "uninstall", "update", "clear", "write", "read", "add", "resolve", "find",
    "show", "split", "join", "copy", "move", "rename",
];

const CMD_INTERNALS: &[&str] = &["assoc", "date", "ftype", "mklink", "pause", "start", "time", "ver", "vol", "title"];

pub struct ExecContext<'a> {
    pub config: &'a mut SokhoConfig,
    pub env: &'a mut BTreeMap<String, String>,
    pub stdin_text: &'a str,
    pub is_piped: bool,
    pub out_buf: String,
    pub err_buf: String,
    pub should_exit: bool,
    pub exit_code: i32,
}

impl<'a> ExecContext<'a> {
    pub fn pal(&self) -> &'static ThemePalette {
        self.config.palette()
    }

    pub fn print_out(&mut self, s: &str) {
        if self.is_piped {
            self.out_buf.push_str(s);
            self.out_buf.push('\n');
        } else {
            let mut out = io::stdout().lock();
            let _ = out.write_all(s.as_bytes());
            let _ = out.write_all(b"\n");
            let _ = out.flush();
        }
    }

    pub fn print_out_raw(&mut self, s: &str) {
        if self.is_piped {
            self.out_buf.push_str(s);
        } else {
            let mut out = io::stdout().lock();
            let _ = out.write_all(s.as_bytes());
            let _ = out.flush();
        }
    }

    pub fn print_err(&mut self, s: &str) {
        if self.is_piped {
            self.err_buf.push_str(s);
            self.err_buf.push('\n');
        } else {
            let mut err = io::stderr().lock();
            let _ = err.write_all(s.as_bytes());
            let _ = err.write_all(b"\n");
            let _ = err.flush();
        }
    }
}

pub fn is_builtin(name: &str) -> bool {
    BUILTIN_NAMES.contains(&name)
}

pub fn is_powershell_cmdlet(name: &str) -> bool {
    let Some((verb, noun)) = name.split_once('-') else {
        return false;
    };
    !verb.is_empty()
        && !noun.is_empty()
        && verb.chars().all(|c| c.is_ascii_alphabetic())
        && noun.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && noun.chars().all(|c| c.is_ascii_alphanumeric())
        && POWERSHELL_VERBS.contains(&verb.to_ascii_lowercase().as_str())
}

pub fn is_cmd_internal(name: &str) -> bool {
    CMD_INTERNALS.contains(&name.to_ascii_lowercase().as_str())
}

pub fn run_builtin(ctx: &mut ExecContext<'_>, name: &str, args: &[String]) -> i32 {
    match name {
        "help" => cmd_help(ctx),
        "clear" | "cls" => cmd_clear(ctx),
        "pwd" => cmd_pwd(ctx),
        "cd" => cmd_cd(ctx, args),
        ".." => change_dir(ctx, Path::new("..")),
        "..." => change_dir(ctx, Path::new("..\\..")),
        "...." => change_dir(ctx, Path::new("..\\..\\..")),
        "z" => cmd_z(ctx, args),
        "ls" | "dir" => cmd_ls(ctx, args),
        "tree" => cmd_tree(ctx, args),
        "cat" => cmd_cat(ctx, args),
        "type" => cmd_type(ctx, args),
        "head" => cmd_slice(ctx, args, false),
        "tail" => cmd_slice(ctx, args, true),
        "mkdir" | "md" => cmd_mkdir(ctx, args),
        "mkcd" => cmd_mkcd(ctx, args),
        "touch" => cmd_touch(ctx, args),
        "rm" | "del" => cmd_rm(ctx, args),
        "rd" | "rmdir" => {
            let mut forwarded = vec!["-r".to_string()];
            forwarded.extend(args.iter().cloned());
            cmd_rm(ctx, &forwarded)
        }
        "cp" | "copy" => cmd_cp(ctx, args),
        "mv" | "ren" | "rename" => cmd_mv(ctx, args),
        "grep" => cmd_grep(ctx, args),
        "find" => cmd_find(ctx, args),
        "which" => cmd_which(ctx, args),
        "echo" => cmd_echo(ctx, args),
        "env" => cmd_env(ctx, args),
        "export" | "set" => cmd_export(ctx, args),
        "unset" => cmd_unset(ctx, args),
        "alias" => cmd_alias(ctx, args),
        "unalias" => cmd_unalias(ctx, args),
        "history" => cmd_history(ctx, args),
        "theme" => cmd_theme(ctx, args),
        "sysinfo" | "neofetch" => cmd_sysinfo(ctx),
        "ps" => cmd_ps(ctx, args),
        "activate" => cmd_activate(ctx, args),
        "deactivate" => cmd_deactivate(ctx),
        "refresh-env" | "refreshenv" => cmd_refresh_env(ctx),
        "reload" => cmd_reload(ctx),
        "exit" | "quit" => cmd_exit(ctx, args),
        _ => {
            let msg = format!("sokho: unknown builtin '{}'", name);
            let painted = ctx.pal().red.paint(&msg);
            ctx.print_err(&painted);
            127
        }
    }
}

pub fn expand_user_path(raw: &str) -> PathBuf {
    if raw == "~" {
        return home_dir();
    }
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
        return home_dir().join(rest);
    }
    PathBuf::from(raw)
}

fn format_size(bytes: u64) -> String {
    let mut v = bytes as f64;
    for unit in ["B", "KB", "MB", "GB", "TB"] {
        if v < 1024.0 || unit == "TB" {
            return if unit == "B" {
                format!("{} B", bytes)
            } else {
                format!("{:.1} {}", v, unit)
            };
        }
        v /= 1024.0;
    }
    format!("{} B", bytes)
}

fn change_dir(ctx: &mut ExecContext<'_>, target: &Path) -> i32 {
    let prev = std::env::current_dir().ok();
    if let Err(err) = std::env::set_current_dir(target) {
        let msg = format!("cd: {}: {}", target.display(), err);
        let painted = ctx.pal().red.paint(&msg);
        ctx.print_err(&painted);
        return 1;
    }
    if let Some(old) = prev {
        ctx.env.insert("OLDPWD".into(), clean_verbatim_path(old).to_string_lossy().to_string());
    }
    if let Ok(now) = std::env::current_dir() {
        let clean = clean_verbatim_path(now);
        ctx.env.insert("PWD".into(), clean.to_string_lossy().to_string());
        ctx.config.record_visit(&clean);
    }
    0
}

fn cmd_cd(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    if args.is_empty() {
        return change_dir(ctx, &home_dir());
    }
    match args[0].as_str() {
        "-" => {
            if let Some(old) = ctx.env.get("OLDPWD").cloned() {
                change_dir(ctx, Path::new(&old))
            } else {
                let msg = ctx.pal().yellow.paint("cd: OLDPWD is not set.");
                ctx.print_err(&msg);
                1
            }
        }
        "..." => change_dir(ctx, Path::new("..\\..")),
        "...." => change_dir(ctx, Path::new("..\\..\\..")),
        other => change_dir(ctx, &expand_user_path(other)),
    }
}

fn cmd_pwd(ctx: &mut ExecContext<'_>) -> i32 {
    if let Ok(cwd) = std::env::current_dir() {
        let s = clean_verbatim_path(cwd).to_string_lossy().to_string();
        if ctx.is_piped {
            ctx.print_out(&s);
        } else {
            let painted = ctx.pal().lavender.paint(&s);
            ctx.print_out(&painted);
        }
        0
    } else {
        1
    }
}

fn cmd_z(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    if args.is_empty() {
        return change_dir(ctx, &home_dir());
    }
    if matches!(args[0].as_str(), "-l" | "--list") {
        let ranked = ctx.config.rank_directories(&args[1..]);
        if ranked.is_empty() {
            let msg = ctx.pal().subtext.paint("No tracked directories yet.");
            ctx.print_out(&msg);
            return 0;
        }
        let pal = ctx.pal();
        ctx.print_out(&format!(
            "  {}  {}",
            pal.mauve.bold("Score"),
            pal.mauve.bold("Directory")
        ));
        for (dir, score) in ranked.into_iter().take(20) {
            let line = format!(
                "  {}  {}",
                pal.peach.paint(&format!("{:>5.1}", score)),
                pal.blue.paint(&dir)
            );
            ctx.print_out(&line);
        }
        return 0;
    }

    let ranked = ctx.config.rank_directories(args);
    let Some((best, _)) = ranked.first() else {
        let msg = format!("z: no matching directory for {}", args.join(" "));
        let painted = ctx.pal().red.paint(&msg);
        ctx.print_err(&painted);
        return 1;
    };
    change_dir(ctx, Path::new(best))
}

fn collect_sorted_entries(dir: &Path, show_all: bool, sort_size: bool, reverse: bool) -> io::Result<Vec<PathBuf>> {
    let mut entries = Vec::new();
    for item in fs::read_dir(dir)? {
        let entry = item?;
        let name = entry.file_name().to_string_lossy().to_string();
        if !show_all && name.starts_with('.') {
            continue;
        }
        entries.push(entry.path());
    }
    entries.sort_by(|a, b| {
        let dir_cmp = b.is_dir().cmp(&a.is_dir());
        let ord = if sort_size {
            let sa = a.metadata().map(|m| if a.is_dir() { 0 } else { m.len() }).unwrap_or(0);
            let sb = b.metadata().map(|m| if b.is_dir() { 0 } else { m.len() }).unwrap_or(0);
            dir_cmp.then_with(|| sa.cmp(&sb))
        } else {
            let na = a.file_name().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            let nb = b.file_name().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            dir_cmp.then_with(|| na.cmp(&nb))
        };
        if reverse { ord.reverse() } else { ord }
    });
    Ok(entries)
}

fn cmd_ls(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    let (mut show_all, mut long_fmt, mut one_col, mut sort_size, mut reverse) =
        (false, false, false, false, false);
    let mut targets = Vec::new();

    for arg in args {
        if arg.starts_with('-') && arg.len() > 1 && !arg.starts_with("--") {
            for ch in arg[1..].chars() {
                match ch {
                    'a' | 'A' => show_all = true,
                    'l' => long_fmt = true,
                    '1' => one_col = true,
                    's' => sort_size = true,
                    'r' => reverse = true,
                    _ => {
                        let msg = format!("ls: unknown flag '-{}'", ch);
                        let painted = ctx.pal().red.paint(&msg);
                        ctx.print_err(&painted);
                        return 2;
                    }
                }
            }
        } else {
            match arg.as_str() {
                "--all" => show_all = true,
                "--long" => long_fmt = true,
                "--size" => sort_size = true,
                "--reverse" => reverse = true,
                _ => targets.push(arg.clone()),
            }
        }
    }
    if targets.is_empty() {
        targets.push(".".into());
    }

    let pal = ctx.pal();
    for (idx, raw) in targets.iter().enumerate() {
        let p = expand_user_path(raw);
        if !p.exists() {
            let msg = format!("ls: cannot access '{}': No such path", raw);
            let painted = pal.red.paint(&msg);
            ctx.print_err(&painted);
            return 1;
        }
        if p.is_file() {
            let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| raw.clone());
            if ctx.is_piped {
                ctx.print_out(&name);
            } else {
                let (glyph, role) = get_path_icon(&p);
                let painted = role.resolve(pal).paint(&format!("{} {}", glyph, name));
                ctx.print_out(&painted);
            }
            continue;
        }

        if targets.len() > 1 {
            if idx > 0 {
                ctx.print_out("");
            }
            ctx.print_out(&pal.mauve.bold(&format!("{}:", raw)));
        }

        let entries = match collect_sorted_entries(&p, show_all, sort_size, reverse) {
            Ok(v) => v,
            Err(err) => {
                let msg = format!("ls: {}", err);
                let painted = pal.red.paint(&msg);
                ctx.print_err(&painted);
                return 1;
            }
        };

        if ctx.is_piped || one_col {
            for item in &entries {
                let name = item.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let suffix = if item.is_dir() { "/" } else { "" };
                ctx.print_out(&format!("{}{}", name, suffix));
            }
            continue;
        }

        if long_fmt {
            ctx.print_out(&format!(
                " {}  {}  {}  {}",
                pal.mauve.bold(&format!("{:<4}", "Type")),
                pal.mauve.bold(&format!("{:>9}", "Size")),
                pal.mauve.bold(&format!("{:<16}", "Modified")),
                pal.mauve.bold("Name")
            ));
            ctx.print_out(&pal.surface1.paint(&"─".repeat(58)));
            for item in &entries {
                let is_dir = item.is_dir();
                let kind = if is_dir { "dir " } else { "file" };
                let (size_str, mtime_str) = match item.metadata() {
                    Ok(meta) => {
                        let sz = if is_dir { "-".to_string() } else { format_size(meta.len()) };
                        let mt = meta
                            .modified()
                            .map(format_system_time)
                            .unwrap_or_else(|_| "????-??-?? ??:??".into());
                        (sz, mt)
                    }
                    Err(_) => ("?".into(), "????-??-?? ??:??".into()),
                };
                let name = item.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let (glyph, role) = get_path_icon(item);
                let color = role.resolve(pal);
                let rendered_name = if is_dir {
                    color.bold(&format!("{} {}", glyph, name))
                } else {
                    color.paint(&format!("{} {}", glyph, name))
                };
                ctx.print_out(&format!(
                    " {}  {:>9}  {}  {}",
                    pal.overlay0.paint(kind),
                    pal.peach.paint(&format!("{:>9}", size_str)),
                    pal.subtext.paint(&mtime_str),
                    rendered_name
                ));
            }
        } else if !entries.is_empty() {
            let cells: Vec<(String, usize)> = entries
                .iter()
                .map(|item| {
                    let name = item.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    let suffix = if item.is_dir() { "/" } else { "" };
                    let (glyph, role) = get_path_icon(item);
                    let plain = format!("{} {}{}", glyph, name, suffix);
                    let colored = if item.is_dir() {
                        role.resolve(pal).bold(&plain)
                    } else {
                        role.resolve(pal).paint(&plain)
                    };
                    let width = plain.chars().count();
                    (colored, width)
                })
                .collect();

            let max_w = cells.iter().map(|(_, w)| *w).max().unwrap_or(12) + 3;
            let (term_cols, _) = console_size();
            let cols = (term_cols as usize / max_w.max(1)).clamp(1, 5);
            for chunk in cells.chunks(cols) {
                let mut row = String::new();
                for (idx_c, (colored, w)) in chunk.iter().enumerate() {
                    row.push_str(colored);
                    if idx_c + 1 < chunk.len() && max_w > *w {
                        row.push_str(&" ".repeat(max_w - *w));
                    }
                }
                ctx.print_out(&row);
            }
        }
    }
    0
}

fn cmd_tree(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    let mut max_depth = 3usize;
    let mut show_all = false;
    let mut root_arg = ".".to_string();
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "-a" | "--all" => show_all = true,
            "-L" | "--level" if i + 1 < args.len() => {
                match args[i + 1].parse::<usize>() {
                    Ok(n) if n >= 1 => max_depth = n,
                    _ => {
                        let msg = ctx.pal().red.paint(&format!("tree: invalid depth '{}'", args[i + 1]));
                        ctx.print_err(&msg);
                        return 2;
                    }
                }
                i += 1;
            }
            s if !s.starts_with('-') => root_arg = s.to_string(),
            _ => {}
        }
        i += 1;
    }

    let root = expand_user_path(&root_arg);
    if !root.is_dir() {
        let msg = ctx.pal().red.paint(&format!("tree: '{}' is not a directory", root_arg));
        ctx.print_err(&msg);
        return 1;
    }

    let pal = ctx.pal();
    let (rg, rrole) = get_path_icon(&root);
    let root_name = root
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| root.display().to_string());
    ctx.print_out(&rrole.resolve(pal).bold(&format!("{} {}", rg, root_name)));

    fn walk(
        ctx: &mut ExecContext<'_>,
        dir: &Path,
        prefix: &str,
        depth: usize,
        max_depth: usize,
        show_all: bool,
    ) {
        if depth > max_depth {
            return;
        }
        let Ok(mut entries) = collect_sorted_entries(dir, show_all, false, false) else {
            return;
        };
        if !show_all {
            entries.retain(|p| {
                let n = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                !matches!(n.as_str(), ".git" | "node_modules" | "__pycache__" | "target")
            });
        }
        let pal = ctx.pal();
        let total = entries.len();
        for (idx, item) in entries.into_iter().enumerate() {
            let is_last = idx + 1 == total;
            let branch = if is_last { "└── " } else { "├── " };
            let name = item.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let (glyph, role) = get_path_icon(&item);
            let label = if ctx.is_piped {
                name
            } else if item.is_dir() {
                role.resolve(pal).bold(&format!("{} {}", glyph, name))
            } else {
                role.resolve(pal).paint(&format!("{} {}", glyph, name))
            };
            ctx.print_out(&format!("{}{}{}", pal.surface1.paint(prefix), pal.surface1.paint(branch), label));
            if item.is_dir() {
                let next_prefix = format!("{}{}", prefix, if is_last { "    " } else { "│   " });
                walk(ctx, &item, &next_prefix, depth + 1, max_depth, show_all);
            }
        }
    }

    walk(ctx, &root, "", 1, max_depth, show_all);
    0
}

fn highlight_code_line(line: &str, pal: &ThemePalette) -> String {
    let trimmed = line.trim_start();
    if trimmed.starts_with("//") || trimmed.starts_with('#') || trimmed.starts_with("--") {
        return pal.overlay0.paint(line);
    }
    let keywords = [
        "fn", "let", "mut", "pub", "use", "mod", "struct", "enum", "impl", "match", "if", "else",
        "for", "while", "loop", "return", "def", "class", "import", "from", "function", "const",
        "async", "await", "true", "false",
    ];
    let mut out = String::with_capacity(line.len() + 16);
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '"' || chars[i] == '\'' {
            let q = chars[i];
            let start = i;
            i += 1;
            while i < chars.len() && chars[i] != q {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            if i < chars.len() {
                i += 1;
            }
            let seg: String = chars[start..i].iter().collect();
            out.push_str(&pal.green.paint(&seg));
        } else if chars[i].is_ascii_alphabetic() || chars[i] == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if keywords.contains(&word.as_str()) {
                out.push_str(&pal.mauve.bold(&word));
            } else {
                out.push_str(&pal.text.paint(&word));
            }
        } else if chars[i].is_ascii_digit() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '.' || chars[i] == '_') {
                i += 1;
            }
            let num: String = chars[start..i].iter().collect();
            out.push_str(&pal.peach.paint(&num));
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn cmd_cat(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    let mut line_numbers = false;
    let mut files = Vec::new();
    for arg in args {
        if matches!(arg.as_str(), "-n" | "--number") {
            line_numbers = true;
        } else {
            files.push(arg.clone());
        }
    }
    if files.is_empty() {
        if !ctx.stdin_text.is_empty() {
            ctx.print_out_raw(ctx.stdin_text);
            if !ctx.stdin_text.ends_with('\n') {
                ctx.print_out("");
            }
            return 0;
        }
        let msg = ctx.pal().yellow.paint("cat: missing file operand");
        ctx.print_err(&msg);
        return 1;
    }

    let pal = ctx.pal();
    for raw in &files {
        let path = expand_user_path(raw);
        let Ok(content) = fs::read_to_string(&path) else {
            let msg = pal.red.paint(&format!("cat: '{}': Cannot read file", raw));
            ctx.print_err(&msg);
            return 1;
        };
        if ctx.is_piped {
            ctx.print_out_raw(&content);
            if !content.ends_with('\n') {
                ctx.print_out("");
            }
            continue;
        }
        if files.len() > 1 {
            ctx.print_out(&pal.mauve.bold(&format!("── {} ──", raw)));
        }
        for (idx, line) in content.lines().enumerate() {
            let highlighted = highlight_code_line(line, pal);
            if line_numbers {
                ctx.print_out(&format!("{} {}", pal.overlay0.paint(&format!("{:>4} │", idx + 1)), highlighted));
            } else {
                ctx.print_out(&highlighted);
            }
        }
    }
    0
}

fn cmd_slice(ctx: &mut ExecContext<'_>, args: &[String], tail_mode: bool) -> i32 {
    let mut count = 10usize;
    let mut files = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        if args[i] == "-n" && i + 1 < args.len() {
            let Ok(n) = args[i + 1].parse::<usize>() else {
                let msg = ctx.pal().red.paint(&format!("invalid line count '{}'", args[i + 1]));
                ctx.print_err(&msg);
                return 2;
            };
            count = n;
            i += 2;
        } else if args[i].starts_with('-') && args[i][1..].chars().all(|c| c.is_ascii_digit()) {
            count = args[i][1..].parse().unwrap_or(10);
            i += 1;
        } else {
            files.push(args[i].clone());
            i += 1;
        }
    }

    let emit_lines = |ctx: &mut ExecContext<'_>, text: &str| {
        let lines: Vec<&str> = text.lines().collect();
        let slice = if tail_mode {
            let start = lines.len().saturating_sub(count);
            &lines[start..]
        } else {
            &lines[..lines.len().min(count)]
        };
        for l in slice {
            ctx.print_out(l);
        }
    };

    if files.is_empty() {
        emit_lines(ctx, ctx.stdin_text);
        return 0;
    }

    for raw in &files {
        let path = expand_user_path(raw);
        let Ok(content) = fs::read_to_string(&path) else {
            let msg = ctx.pal().red.paint(&format!("'{}': No such file", raw));
            ctx.print_err(&msg);
            return 1;
        };
        emit_lines(ctx, &content);
    }
    0
}

fn cmd_mkdir(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    let targets: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    if targets.is_empty() {
        let msg = ctx.pal().yellow.paint("mkdir: missing directory name");
        ctx.print_err(&msg);
        return 1;
    }
    for raw in targets {
        if let Err(err) = fs::create_dir_all(expand_user_path(raw)) {
            let msg = ctx.pal().red.paint(&format!("mkdir: '{}': {}", raw, err));
            ctx.print_err(&msg);
            return 1;
        }
    }
    0
}

fn cmd_mkcd(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    let Some(first) = args.first() else {
        let msg = ctx.pal().yellow.paint("mkcd: missing directory name");
        ctx.print_err(&msg);
        return 1;
    };
    let target = expand_user_path(first);
    if let Err(err) = fs::create_dir_all(&target) {
        let msg = ctx.pal().red.paint(&format!("mkcd: '{}': {}", first, err));
        ctx.print_err(&msg);
        return 1;
    }
    change_dir(ctx, &target)
}

fn cmd_touch(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    if args.is_empty() {
        let msg = ctx.pal().yellow.paint("touch: missing file operand");
        ctx.print_err(&msg);
        return 1;
    }
    for raw in args {
        let p = expand_user_path(raw);
        if let Some(parent) = p.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        if let Err(err) = OpenOptions::new().create(true).append(true).open(&p) {
            let msg = ctx.pal().red.paint(&format!("touch: '{}': {}", raw, err));
            ctx.print_err(&msg);
            return 1;
        }
    }
    0
}

fn cmd_rm(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    let (mut recursive, mut force) = (false, false);
    let mut targets = Vec::new();
    for arg in args {
        if arg.starts_with('-') && !arg.starts_with("--") {
            for ch in arg[1..].chars() {
                match ch {
                    'r' | 'R' => recursive = true,
                    'f' => force = true,
                    _ => {
                        let msg = ctx.pal().red.paint(&format!("rm: unknown flag '-{}'", ch));
                        ctx.print_err(&msg);
                        return 2;
                    }
                }
            }
        } else {
            targets.push(arg.clone());
        }
    }
    if targets.is_empty() {
        let msg = ctx.pal().yellow.paint("rm: missing operand");
        ctx.print_err(&msg);
        return 1;
    }

    for raw in &targets {
        let p = expand_user_path(raw);
        if !p.exists() {
            if !force {
                let msg = ctx.pal().red.paint(&format!("rm: cannot remove '{}': No such file or directory", raw));
                ctx.print_err(&msg);
                return 1;
            }
            continue;
        }
        let res = if p.is_dir() {
            if !recursive {
                let msg = ctx.pal().red.paint(&format!("rm: '{}' is a directory (use -r)", raw));
                ctx.print_err(&msg);
                return 1;
            }
            fs::remove_dir_all(&p)
        } else {
            fs::remove_file(&p)
        };
        if let Err(err) = res {
            let msg = ctx.pal().red.paint(&format!("rm: '{}': {}", raw, err));
            ctx.print_err(&msg);
            return 1;
        }
    }
    0
}

fn copy_dir_all(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dst.join(entry.file_name()))?;
        } else {
            fs::copy(entry.path(), dst.join(entry.file_name()))?;
        }
    }
    Ok(())
}

fn cmd_cp(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    let mut recursive = false;
    let mut items = Vec::new();
    for arg in args {
        if matches!(arg.as_str(), "-r" | "-R" | "--recursive") {
            recursive = true;
        } else {
            items.push(arg.clone());
        }
    }
    if items.len() < 2 {
        let msg = ctx.pal().yellow.paint("cp: usage: cp [-r] <src...> <dst>");
        ctx.print_err(&msg);
        return 1;
    }
    let dst = expand_user_path(items.last().unwrap());
    for raw in &items[..items.len() - 1] {
        let src = expand_user_path(raw);
        if !src.exists() {
            let msg = ctx.pal().red.paint(&format!("cp: '{}' does not exist", raw));
            ctx.print_err(&msg);
            return 1;
        }
        let target = if dst.is_dir() {
            dst.join(src.file_name().unwrap_or_default())
        } else {
            dst.clone()
        };
        let res = if src.is_dir() {
            if !recursive {
                let msg = ctx.pal().red.paint(&format!("cp: omitting directory '{}' (use -r)", raw));
                ctx.print_err(&msg);
                return 1;
            }
            copy_dir_all(&src, &target)
        } else {
            if let Some(parent) = target.parent() {
                let _ = fs::create_dir_all(parent);
            }
            fs::copy(&src, &target).map(|_| ())
        };
        if let Err(err) = res {
            let msg = ctx.pal().red.paint(&format!("cp: {}", err));
            ctx.print_err(&msg);
            return 1;
        }
    }
    0
}

fn cmd_mv(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    if args.len() < 2 {
        let msg = ctx.pal().yellow.paint("mv: usage: mv <src...> <dst>");
        ctx.print_err(&msg);
        return 1;
    }
    let dst = expand_user_path(args.last().unwrap());
    for raw in &args[..args.len() - 1] {
        let src = expand_user_path(raw);
        if !src.exists() {
            let msg = ctx.pal().red.paint(&format!("mv: '{}' does not exist", raw));
            ctx.print_err(&msg);
            return 1;
        }
        let target = if dst.is_dir() {
            dst.join(src.file_name().unwrap_or_default())
        } else {
            dst.clone()
        };
        if let Err(err) = fs::rename(&src, &target) {
            // Cross-volume fallback: copy then remove.
            let fallback = if src.is_dir() {
                copy_dir_all(&src, &target).and_then(|_| fs::remove_dir_all(&src))
            } else {
                fs::copy(&src, &target).and_then(|_| fs::remove_file(&src))
            };
            if fallback.is_err() {
                let msg = ctx.pal().red.paint(&format!("mv: {}", err));
                ctx.print_err(&msg);
                return 1;
            }
        }
    }
    0
}

fn find_substring_ranges(line: &str, needle: &str, ignore_case: bool) -> Vec<(usize, usize)> {
    if needle.is_empty() {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    if !ignore_case {
        let mut start = 0usize;
        while let Some(pos) = line[start..].find(needle) {
            let abs = start + pos;
            ranges.push((abs, abs + needle.len()));
            start = abs + needle.len();
        }
        return ranges;
    }
    let hay_low = line.to_ascii_lowercase();
    let needle_low = needle.to_ascii_lowercase();
    if hay_low.len() == line.len() {
        let mut start = 0usize;
        while let Some(pos) = hay_low[start..].find(&needle_low) {
            let abs = start + pos;
            ranges.push((abs, abs + needle_low.len()));
            start = abs + needle_low.len();
        }
    } else if line.to_lowercase().contains(&needle.to_lowercase()) {
        ranges.push((0, line.len()));
    }
    ranges
}

fn format_grep_match(
    is_piped: bool,
    pal: &ThemePalette,
    prefix: &str,
    line_nums: bool,
    ln_no: usize,
    line: &str,
    ranges: &[(usize, usize)],
) -> String {
    if is_piped {
        let num = if line_nums { format!("{}:", ln_no) } else { String::new() };
        return format!("{}{}{}", prefix, num, line);
    }
    let mut out = String::new();
    if !prefix.is_empty() {
        out.push_str(&pal.mauve.paint(prefix));
    }
    if line_nums {
        out.push_str(&pal.peach.paint(&format!("{}:", ln_no)));
    }
    let mut last = 0usize;
    for &(s, e) in ranges {
        if s > last {
            out.push_str(&pal.text.paint(&line[last..s]));
        }
        out.push_str(&format!("{}{}{}{}", pal.yellow.bg(), pal.crust.fg(), &line[s..e], RESET));
        last = e;
    }
    if last < line.len() {
        out.push_str(&pal.text.paint(&line[last..]));
    }
    out
}

fn cmd_grep(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    let (mut ignore_case, mut recursive, mut line_nums) = (false, false, false);
    let mut positional = Vec::new();

    for arg in args {
        if arg.starts_with('-') && arg.len() > 1 && !arg.starts_with("--") {
            for ch in arg[1..].chars() {
                match ch {
                    'i' => ignore_case = true,
                    'r' | 'R' => recursive = true,
                    'n' => line_nums = true,
                    _ => {
                        let msg = ctx.pal().red.paint(&format!("grep: unknown flag '-{}'", ch));
                        ctx.print_err(&msg);
                        return 2;
                    }
                }
            }
        } else {
            positional.push(arg.clone());
        }
    }
    if positional.is_empty() {
        let msg = ctx.pal().yellow.paint("grep: usage: grep [-irn] <pattern> [path...]");
        ctx.print_err(&msg);
        return 2;
    }
    let pattern = positional[0].clone();
    let pal = ctx.pal();
    let mut out_lines: Vec<String> = Vec::new();

    if positional.len() == 1 {
        for (idx, line) in ctx.stdin_text.lines().enumerate() {
            let ranges = find_substring_ranges(line, &pattern, ignore_case);
            if !ranges.is_empty() {
                out_lines.push(format_grep_match(ctx.is_piped, pal, "", line_nums, idx + 1, line, &ranges));
            }
        }
        let found = !out_lines.is_empty();
        for l in out_lines {
            ctx.print_out(&l);
        }
        return if found { 0 } else { 1 };
    }

    let mut files = Vec::new();
    for raw in &positional[1..] {
        let p = expand_user_path(raw);
        if p.is_file() {
            files.push(p);
        } else if p.is_dir() {
            if !recursive {
                let msg = pal.yellow.paint(&format!("grep: '{}' is a directory (use -r)", raw));
                ctx.print_err(&msg);
                continue;
            }
            collect_files_recursive(&p, &mut files);
        } else {
            let msg = pal.red.paint(&format!("grep: '{}': No such file or directory", raw));
            ctx.print_err(&msg);
            return 2;
        }
    }

    let multi = files.len() > 1 || recursive;
    for fp in &files {
        let Ok(content) = fs::read_to_string(fp) else {
            continue;
        };
        let prefix = if multi { format!("{}:", fp.display()) } else { String::new() };
        for (idx, line) in content.lines().enumerate() {
            let ranges = find_substring_ranges(line, &pattern, ignore_case);
            if !ranges.is_empty() {
                out_lines.push(format_grep_match(ctx.is_piped, pal, &prefix, line_nums, idx + 1, line, &ranges));
            }
        }
    }

    let found = !out_lines.is_empty();
    for l in out_lines {
        ctx.print_out(&l);
    }
    if found { 0 } else { 1 }
}

fn collect_files_recursive(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if p.is_dir() {
            if !matches!(name.as_str(), ".git" | "node_modules" | "__pycache__" | "target") {
                collect_files_recursive(&p, out);
            }
        } else {
            out.push(p);
        }
    }
}

fn cmd_find(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    // Support Windows-style `cmd | find "text"` when piped with a search pattern.
    if !ctx.stdin_text.is_empty()
        && args.len() == 1
        && !args[0].starts_with('-')
        && !expand_user_path(&args[0]).exists()
    {
        return cmd_grep(ctx, &["-i".to_string(), args[0].clone()]);
    }

    let mut start_dir = ".".to_string();
    let mut name_pat: Option<String> = None;
    let mut only_type: Option<String> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "-name" if i + 1 < args.len() => {
                name_pat = Some(args[i + 1].clone());
                i += 2;
            }
            "-type" if i + 1 < args.len() => {
                only_type = Some(args[i + 1].clone());
                i += 2;
            }
            s if !s.starts_with('-') => {
                start_dir = s.to_string();
                i += 1;
            }
            _ => i += 1,
        }
    }

    let root = expand_user_path(&start_dir);
    if !root.exists() {
        let msg = ctx.pal().red.paint(&format!("find: '{}' does not exist", start_dir));
        ctx.print_err(&msg);
        return 1;
    }

    fn walk_find(
        ctx: &mut ExecContext<'_>,
        dir: &Path,
        name_pat: Option<&str>,
        only_type: Option<&str>,
    ) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let pal = ctx.pal();
        for entry in entries.flatten() {
            let p = entry.path();
            let is_dir = p.is_dir();
            let name = entry.file_name().to_string_lossy().to_string();
            if is_dir && matches!(name.as_str(), ".git" | "node_modules" | "__pycache__" | "target") {
                continue;
            }
            let type_ok = match only_type {
                Some("f") => !is_dir,
                Some("d") => is_dir,
                _ => true,
            };
            let name_ok = name_pat.is_none_or(|pat| crate::parser::glob_match(pat, &name));
            if type_ok && name_ok {
                if ctx.is_piped {
                    ctx.print_out(&p.display().to_string());
                } else {
                    let (glyph, role) = get_path_icon(&p);
                    ctx.print_out(&role.resolve(pal).paint(&format!("{} {}", glyph, p.display())));
                }
            }
            if is_dir {
                walk_find(ctx, &p, name_pat, only_type);
            }
        }
    }

    walk_find(ctx, &root, name_pat.as_deref(), only_type.as_deref());
    0
}

fn candidate_extensions(env: &BTreeMap<String, String>, include_scripts: bool) -> Vec<String> {
    let mut exts: Vec<String> = vec![
        ".exe".into(),
        ".cmd".into(),
        ".bat".into(),
        ".ps1".into(),
        ".com".into(),
    ];
    if let Some(pathext) = env.get("PATHEXT").or_else(|| {
        env.iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("PATHEXT"))
            .map(|(_, v)| v)
    }) {
        for raw in pathext.split(';') {
            let trimmed = raw.trim().to_ascii_lowercase();
            if trimmed.starts_with('.') && !exts.contains(&trimmed) {
                exts.push(trimmed);
            }
        }
    }
    if include_scripts {
        for extra in [".py", ".sh"] {
            if !exts.iter().any(|e| e == extra) {
                exts.push(extra.to_string());
            }
        }
    }
    exts
}

pub fn which_executable(cmd: &str, env: &BTreeMap<String, String>) -> Option<PathBuf> {
    let direct = expand_user_path(cmd);
    let is_path_qualified = cmd.contains('\\') || cmd.contains('/') || cmd.contains(':');
    if is_path_qualified {
        if path_exists_as_file(&direct) {
            return Some(direct);
        }
        if direct.extension().is_none() {
            for ext in candidate_extensions(env, true) {
                let cand = PathBuf::from(format!("{}{}", direct.to_string_lossy(), ext));
                if path_exists_as_file(&cand) {
                    return Some(cand);
                }
            }
        }
        return None;
    }

    let path_env = env
        .get("PATH")
        .or_else(|| env.iter().find(|(k, _)| k.eq_ignore_ascii_case("PATH")).map(|(_, v)| v))
        .map(String::as_str)
        .unwrap_or("");

    let has_ext = Path::new(cmd).extension().is_some();
    let exts = if has_ext {
        vec![String::new()]
    } else {
        candidate_extensions(env, false)
    };

    for folder in std::env::split_paths(path_env) {
        for ext in &exts {
            let cand = folder.join(format!("{}{}", cmd, ext));
            if path_exists_as_file(&cand) {
                return Some(cand);
            }
        }
    }
    None
}

fn cmd_type(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    if args.is_empty() {
        ctx.print_err(&ctx.pal().yellow.paint("type: missing operand"));
        return 1;
    }
    let first = expand_user_path(&args[0]);
    if first.is_file() {
        return cmd_cat(ctx, args);
    }
    cmd_which(ctx, args)
}

fn cmd_which(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    if args.is_empty() {
        let msg = ctx.pal().yellow.paint("which: missing command name");
        ctx.print_err(&msg);
        return 1;
    }
    let pal = ctx.pal();
    let mut exit_code = 0;
    for name in args {
        if let Some(val) = ctx.config.aliases.get(name) {
            ctx.print_out(&format!("{}: aliased to {}", pal.mauve.paint(name), pal.green.paint(&format!("'{}'", val))));
        } else if is_builtin(name) {
            ctx.print_out(&format!("{}: Sokho Shell built-in", pal.blue.paint(name)));
        } else if is_powershell_cmdlet(name) {
            ctx.print_out(&format!("{}: PowerShell cmdlet (delegated)", pal.sapphire.paint(name)));
        } else if let Some(found) = which_executable(name, ctx.env) {
            ctx.print_out(&pal.green.paint(&found.display().to_string()));
        } else {
            ctx.print_err(&pal.red.paint(&format!("{} not found", name)));
            exit_code = 1;
        }
    }
    exit_code
}

fn cmd_echo(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    let (no_nl, slice) = if args.first().map(String::as_str) == Some("-n") {
        (true, &args[1..])
    } else {
        (false, args)
    };
    let text = slice.join(" ");
    if no_nl {
        ctx.print_out_raw(&text);
    } else {
        ctx.print_out(&text);
    }
    0
}

fn cmd_env(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    if let Some(key) = args.first() {
        let found = ctx
            .env
            .get(key)
            .or_else(|| ctx.env.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v))
            .cloned();
        if let Some(val) = found {
            ctx.print_out(&val);
            return 0;
        }
        return 1;
    }
    let pal = ctx.pal();
    let pairs: Vec<(String, String)> = ctx.env.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    for (k, v) in pairs {
        if ctx.is_piped {
            ctx.print_out(&format!("{}={}", k, v));
        } else {
            ctx.print_out(&format!("{} = {}", pal.lavender.paint(&k), pal.text.paint(&v)));
        }
    }
    0
}

fn cmd_export(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    if args.is_empty() {
        return cmd_env(ctx, args);
    }
    let pal = ctx.pal();
    for item in args {
        let Some((k, v)) = item.split_once('=') else {
            ctx.print_err(&pal.yellow.paint(&format!("export: expected KEY=VALUE, got '{}'", item)));
            return 1;
        };
        let key = k.trim();
        if key.is_empty() {
            ctx.print_err(&pal.red.paint("export: empty variable name"));
            return 1;
        }
        ctx.env.insert(key.to_string(), v.to_string());
    }
    0
}

fn cmd_unset(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    for key in args {
        ctx.env.remove(key);
    }
    0
}

fn cmd_alias(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    let pal = ctx.pal();
    if args.is_empty() {
        let pairs: Vec<(String, String)> = ctx.config.aliases.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        for (name, cmd) in pairs {
            ctx.print_out(&format!("  {} = {}", pal.lavender.paint(&name), pal.green.paint(&cmd)));
        }
        return 0;
    }
    let joined = args.join(" ");
    if let Some((k, v)) = joined.split_once('=') {
        let name = k.trim();
        let cmd = v.trim().trim_matches('\'').trim_matches('"');
        if name.is_empty() || cmd.is_empty() {
            ctx.print_err(&pal.red.paint("alias: invalid format. Use: alias name='command'"));
            return 1;
        }
        ctx.config.aliases.insert(name.into(), cmd.into());
        ctx.config.save();
        ctx.print_out(&format!("{} {} = '{}'", pal.green.paint("Saved alias:"), name, cmd));
        return 0;
    }
    if args.len() >= 2 {
        let name = args[0].trim().to_string();
        let cmd = args[1..].join(" ");
        ctx.config.aliases.insert(name.clone(), cmd.clone());
        ctx.config.save();
        ctx.print_out(&format!("{} {} = '{}'", pal.green.paint("Saved alias:"), name, cmd));
        return 0;
    }
    if let Some(val) = ctx.config.aliases.get(&args[0]) {
        ctx.print_out(&format!("{}='{}'", args[0], val));
        0
    } else {
        ctx.print_err(&pal.red.paint(&format!("alias: '{}' not found", args[0])));
        1
    }
}

fn cmd_unalias(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    if args.is_empty() {
        ctx.print_err(&ctx.pal().yellow.paint("unalias: missing alias name"));
        return 1;
    }
    for name in args {
        if ctx.config.aliases.remove(name).is_none() {
            ctx.print_err(&ctx.pal().red.paint(&format!("unalias: '{}' not found", name)));
            return 1;
        }
    }
    ctx.config.save();
    0
}

fn cmd_history(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    let mut limit = 30usize;
    let mut query = String::new();
    let mut i = 0usize;
    while i < args.len() {
        if args[i] == "-n" && i + 1 < args.len() {
            if let Ok(n) = args[i + 1].parse::<usize>() {
                limit = n;
            }
            i += 2;
        } else {
            query = args[i].to_ascii_lowercase();
            i += 1;
        }
    }

    let pal = ctx.pal();
    if ctx.config.history.is_empty() {
        ctx.print_out(&pal.subtext.paint("History is empty."));
        return 0;
    }
    let filtered: Vec<String> = ctx
        .config
        .history
        .iter()
        .filter(|h| query.is_empty() || h.to_ascii_lowercase().contains(&query))
        .cloned()
        .collect();
    let start = filtered.len().saturating_sub(limit);
    for (idx, cmd) in filtered[start..].iter().enumerate() {
        let num = start + idx + 1;
        if ctx.is_piped {
            ctx.print_out(&format!("{:>4}  {}", num, cmd));
        } else {
            ctx.print_out(&format!("{}  {}", pal.overlay0.paint(&format!("{:>4}", num)), pal.text.paint(cmd)));
        }
    }
    0
}

fn cmd_theme(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    let pal = ctx.pal();
    if args.is_empty() {
        ctx.print_out(&pal.mauve.bold("Sokho Shell Themes"));
        for t in THEMES {
            let swatches = [t.mauve, t.blue, t.sapphire, t.teal, t.green, t.yellow, t.peach, t.red]
                .into_iter()
                .map(|c| c.paint("●"))
                .collect::<Vec<_>>()
                .join(" ");
            let mark = if t.id == ctx.config.theme {
                pal.green.paint(" (active)")
            } else {
                String::new()
            };
            ctx.print_out(&format!(
                "  {:<18} {:<18} {}{}",
                pal.lavender.paint(t.id),
                pal.text.paint(t.name),
                swatches,
                mark
            ));
        }
        ctx.print_out(&format!(
            "{} {} {}",
            pal.subtext.paint("Prompt style:"),
            pal.peach.paint(&ctx.config.prompt_style),
            pal.overlay0.paint("(theme <id> or theme --prompt powerline|minimal)")
        ));
        return 0;
    }

    let mut i = 0usize;
    while i < args.len() {
        if args[i] == "--prompt" && i + 1 < args.len() {
            if !ctx.config.set_prompt_style(&args[i + 1]) {
                ctx.print_err(&pal.red.paint(&format!(
                    "Unknown prompt style '{}'. Choose: {}",
                    args[i + 1],
                    PROMPT_STYLES.join(", ")
                )));
                return 1;
            }
            ctx.print_out(&ctx.pal().green.paint(&format!("Prompt style switched to '{}'.", args[i + 1])));
            i += 2;
        } else {
            if !ctx.config.set_theme(&args[i]) {
                let ids: Vec<&str> = THEMES.iter().map(|t| t.id).collect();
                ctx.print_err(&pal.red.paint(&format!("Unknown theme '{}'. Available: {}", args[i], ids.join(", "))));
                return 1;
            }
            let name = ctx.pal().name;
            ctx.print_out(&ctx.pal().green.paint(&format!("Theme switched to {}.", name)));
            i += 1;
        }
    }
    0
}

fn cmd_sysinfo(ctx: &mut ExecContext<'_>) -> i32 {
    let pal = ctx.pal();
    let (up_h, up_m) = uptime_hm();
    let (mem_used, mem_total, mem_pct) = memory_info();
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("C:\\"));
    let (disk_used, disk_total, disk_pct) = disk_info(&cwd);
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let cpu_pct = cpu_load_percent();
    let user = ctx.env.get("USERNAME").cloned().unwrap_or_else(|| "user".into());
    let host = ctx.env.get("COMPUTERNAME").cloned().unwrap_or_else(|| "win".into());
    let os_str = windows_version_string();

    let swatches = [
        pal.mauve, pal.lavender, pal.blue, pal.sapphire, pal.teal, pal.green, pal.yellow, pal.peach, pal.red,
    ]
    .into_iter()
    .map(|c| c.paint("██"))
    .collect::<Vec<_>>()
    .join(" ");

    let logo: [(&str, crate::theme::Rgb); 5] = [
        (" ▄████ ▄███▄ █  ▄▀ █   █ ▄███▄", pal.mauve),
        (" ██▄▄  █   █ █▄▀   █████ █   █", pal.lavender),
        (" ▄▄▄██ █   █ █ ▀▄  █   █ █   █", pal.blue),
        (" ▀▀▀▀   ▀▀▀  ▀  ▀  ▀   ▀  ▀▀▀ ", pal.teal),
        ("       ── SOKHO SHELL ──      ", pal.green),
    ];

    let rows: Vec<(&str, String)> = vec![
        ("Session", pal.lavender.bold(&format!("{}@{}", user, host))),
        ("Shell", pal.text.paint(&format!("{} v{} ({})", APP_NAME, VERSION, pal.name))),
        ("Engine", pal.teal.paint("Rust native binary (zero runtime deps)")),
        ("OS", pal.text.paint(&os_str)),
        ("Uptime", pal.text.paint(&format!("{}h {}m", up_h, up_m))),
        ("CPU", pal.text.paint(&format!("{} cores ({}% load)", cores, cpu_pct))),
        ("Memory", pal.text.paint(&format!("{:.1} / {:.1} GB ({}%)", mem_used, mem_total, mem_pct))),
        ("Disk", pal.text.paint(&format!("{:.1} / {:.1} GB ({}%)", disk_used, disk_total, disk_pct))),
        ("Palette", swatches),
    ];

    let box_width = 80usize;
    let title = format!(" 󱆃 {} ", APP_NAME);
    let left_bars = (box_width - title.chars().count()) / 2;
    let right_bars = box_width - title.chars().count() - left_bars;
    ctx.print_out(&format!(
        "{}{}{}",
        pal.mauve.paint(&format!("┌{}", "─".repeat(left_bars))),
        pal.lavender.bold(&title),
        pal.mauve.paint(&format!("{}┐", "─".repeat(right_bars)))
    ));

    for idx in 0..rows.len() {
        let left_part = if let Some((art, col)) = logo.get(idx) {
            col.bold(art)
        } else {
            " ".repeat(30)
        };
        let (k, v) = &rows[idx];
        let key_col = pal.mauve.bold(&format!("{:<8}", k));
        let content = format!(" {}  {} {}", left_part, key_col, v);
        let pad = box_width.saturating_sub(visible_width(&content));
        ctx.print_out(&format!(
            "{}{}{}{}",
            pal.mauve.paint("│"),
            content,
            " ".repeat(pad),
            pal.mauve.paint("│")
        ));
    }

    ctx.print_out(&pal.mauve.paint(&format!("└{}┘", "─".repeat(box_width))));
    0
}

fn cmd_ps(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    if args.is_empty() {
        ctx.print_err(&ctx.pal().yellow.paint("ps: usage: ps <PowerShell command>"));
        return 1;
    }
    let cmd_str = args.join(" ");
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoLogo", "-NoProfile", "-Command", &cmd_str])
        .envs(ctx.env.iter());
    if ctx.is_piped {
        match command.output() {
            Ok(out) => {
                ctx.out_buf.push_str(&String::from_utf8_lossy(&out.stdout));
                ctx.err_buf.push_str(&String::from_utf8_lossy(&out.stderr));
                out.status.code().unwrap_or(1)
            }
            Err(err) => {
                ctx.print_err(&ctx.pal().red.paint(&format!("ps: {}", err)));
                1
            }
        }
    } else {
        match command.stdin(Stdio::inherit()).stdout(Stdio::inherit()).stderr(Stdio::inherit()).status() {
            Ok(st) => st.code().unwrap_or(1),
            Err(err) => {
                ctx.print_err(&ctx.pal().red.paint(&format!("ps: {}", err)));
                1
            }
        }
    }
}

fn cmd_clear(ctx: &mut ExecContext<'_>) -> i32 {
    if !ctx.is_piped {
        ctx.print_out_raw("\x1b[2J\x1b[H");
    }
    0
}

pub fn activate_venv_in_env(target: Option<&str>, env: &mut BTreeMap<String, String>) -> Result<String, String> {
    let raw_dir = match target {
        Some(t) => {
            let p = expand_user_path(t);
            let low = p.file_name().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            if matches!(low.as_str(), "activate" | "activate.bat" | "activate.ps1") {
                p.parent()
                    .and_then(|par| par.parent())
                    .map(Path::to_path_buf)
                    .unwrap_or(p)
            } else {
                p
            }
        }
        None => [".venv", "venv", "env"]
            .iter()
            .map(PathBuf::from)
            .find(|p| p.join("Scripts").is_dir() || p.join("bin").is_dir())
            .ok_or_else(|| "No .venv/venv/env directory found here. Pass path: activate <dir>".to_string())?,
    };

    let venv_root = fs::canonicalize(&raw_dir)
        .map(clean_verbatim_path)
        .unwrap_or(raw_dir);
    let scripts_dir = if venv_root.join("Scripts").is_dir() {
        venv_root.join("Scripts")
    } else if venv_root.join("bin").is_dir() {
        venv_root.join("bin")
    } else {
        return Err(format!("'{}' is not a Python virtual environment", venv_root.display()));
    };

    if !env.contains_key("_SOKHO_OLD_PATH") {
        let cur = env.get("PATH").cloned().unwrap_or_default();
        env.insert("_SOKHO_OLD_PATH".into(), cur);
    }
    let base_path = env.get("_SOKHO_OLD_PATH").cloned().unwrap_or_default();
    env.insert("PATH".into(), format!("{};{}", scripts_dir.display(), base_path));
    env.insert("VIRTUAL_ENV".into(), venv_root.display().to_string());
    env.remove("CONDA_DEFAULT_ENV");
    env.remove("CONDA_PREFIX");
    env.remove("PYTHONHOME");

    let name = venv_root
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "venv".into());
    Ok(name)
}

pub fn deactivate_in_env(env: &mut BTreeMap<String, String>) -> bool {
    let had_env = env.contains_key("VIRTUAL_ENV")
        || env.contains_key("CONDA_DEFAULT_ENV")
        || env.contains_key("_SOKHO_OLD_PATH");
    if let Some(old_path) = env.remove("_SOKHO_OLD_PATH") {
        env.insert("PATH".into(), old_path);
    }
    env.remove("VIRTUAL_ENV");
    env.remove("CONDA_DEFAULT_ENV");
    env.remove("CONDA_PREFIX");
    had_env
}

pub fn activate_conda_in_env(target: Option<&str>, env: &mut BTreeMap<String, String>) -> Result<String, String> {
    let conda_root = env
        .get("CONDA_EXE")
        .map(PathBuf::from)
        .or_else(|| which_executable("conda", env))
        .and_then(|exe| exe.parent().and_then(|p| p.parent()).map(Path::to_path_buf))
        .or_else(|| {
            ["anaconda3", "miniconda3", "miniforge3", "mambaforge"]
                .iter()
                .map(|d| home_dir().join(d))
                .find(|p| p.is_dir())
        })
        .ok_or_else(|| "Could not locate Conda installation".to_string())?;

    let (env_name, prefix): (String, PathBuf) = match target {
        None | Some("base") => ("base".into(), conda_root.clone()),
        Some(spec) => {
            let as_path = expand_user_path(spec);
            if as_path.is_dir() {
                let n = as_path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| spec.to_string());
                (n, as_path)
            } else {
                let candidate = conda_root.join("envs").join(spec);
                if !candidate.is_dir() {
                    return Err(format!("Conda environment '{}' not found under {}", spec, conda_root.display()));
                }
                (spec.to_string(), candidate)
            }
        }
    };

    if !env.contains_key("_SOKHO_OLD_PATH") {
        let cur = env.get("PATH").cloned().unwrap_or_default();
        env.insert("_SOKHO_OLD_PATH".into(), cur);
    }
    let base_path = env.get("_SOKHO_OLD_PATH").cloned().unwrap_or_default();
    let additions = [
        prefix.clone(),
        prefix.join("Library").join("mingw-w64").join("bin"),
        prefix.join("Library").join("usr").join("bin"),
        prefix.join("Library").join("bin"),
        prefix.join("Scripts"),
    ];
    let prefix_str = additions
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(";");
    env.insert("PATH".into(), format!("{};{}", prefix_str, base_path));
    env.insert("CONDA_DEFAULT_ENV".into(), env_name.clone());
    env.insert("CONDA_PREFIX".into(), prefix.display().to_string());
    env.remove("VIRTUAL_ENV");
    Ok(env_name)
}

fn cmd_activate(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    let target = args.first().map(String::as_str);
    match activate_venv_in_env(target, ctx.env) {
        Ok(name) => {
            ctx.print_out(&ctx.pal().green.paint(&format!("Activated Python venv '{}'.", name)));
            0
        }
        Err(err) => {
            ctx.print_err(&ctx.pal().red.paint(&format!("activate: {}", err)));
            1
        }
    }
}

fn cmd_deactivate(ctx: &mut ExecContext<'_>) -> i32 {
    if deactivate_in_env(ctx.env) {
        ctx.print_out(&ctx.pal().subtext.paint("Deactivated virtual environment."));
    }
    0
}

fn cmd_refresh_env(ctx: &mut ExecContext<'_>) -> i32 {
    let (vars, reg_path) = read_registry_env();
    for (k, v) in vars {
        let expanded = crate::parser::expand_vars(&v, ctx.env, 0);
        ctx.env.insert(k, expanded);
    }
    if let Some(new_path) = reg_path {
        let expanded = crate::parser::expand_vars(&new_path, ctx.env, 0);
        let final_path = if let Some(venv) = ctx.env.get("VIRTUAL_ENV") {
            let scripts = Path::new(venv).join("Scripts");
            ctx.env.insert("_SOKHO_OLD_PATH".into(), expanded.clone());
            format!("{};{}", scripts.display(), expanded)
        } else {
            expanded
        };
        ctx.env.insert("PATH".into(), final_path);
    }
    ctx.print_out(&ctx.pal().green.paint("Refreshed PATH and environment variables from Windows Registry."));
    0
}

fn cmd_reload(ctx: &mut ExecContext<'_>) -> i32 {
    let fresh = SokhoConfig::load(Some(ctx.config.home.clone()));
    ctx.config.theme = fresh.theme;
    ctx.config.prompt_style = fresh.prompt_style;
    ctx.config.show_banner = fresh.show_banner;
    ctx.config.aliases = fresh.aliases;
    ctx.config.frecency = fresh.frecency;
    let _ = cmd_refresh_env(ctx);
    let msg = format!("Reloaded config from {}", ctx.config.config_path().display());
    ctx.print_out(&ctx.pal().green.paint(&msg));
    0
}

fn cmd_exit(ctx: &mut ExecContext<'_>, args: &[String]) -> i32 {
    let code = args.first().and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
    ctx.should_exit = true;
    ctx.exit_code = code;
    code
}

fn cmd_help(ctx: &mut ExecContext<'_>) -> i32 {
    let pal = ctx.pal();
    ctx.print_out(&pal.mauve.bold(&format!("󱆃 {} v{} — Command Reference", APP_NAME, VERSION)));
    let rows = [
        ("ls / ll / la", "Iconized directory listing (-l long, -a hidden, -s size, -r reverse)"),
        ("tree [-L N] [-a]", "Colored directory tree with Nerd Font icons"),
        ("cd / .. / ... / z", "Navigate folders; `cd -` goes back; `z <term>` jumps via frecency"),
        ("cat / type / head", "Highlighted file viewer (`type` views file or identifies command)"),
        ("grep [-irn] pat [p]", "Search text across files or piped stdin"),
        ("find [dir] [-name]", "Search files/dirs, or filter piped stdin (`ipconfig | find IPv4`)"),
        ("mkcd / mkdir / touch", "Create directories or empty files"),
        ("cp / mv / rm [-r]", "Copy, move, or remove files and folders (plus copy/del/ren/md/rd)"),
        ("activate / deactivate", "Activate Python venv or Conda (`conda activate`) inside Sokho Shell"),
        ("source / . <file>", "Load `.env` variables, activate venv, or run `.sokho` scripts"),
        ("refresh-env / reload", "Reload ~/.sokho/config.json and refresh PATH from Windows Registry"),
        ("which <cmd>", "Identify builtin, alias, PowerShell cmdlet, or PATH executable"),
        ("env / export / unset", "Inspect or update environment variables"),
        ("alias / unalias", "Create or remove persistent shortcuts"),
        ("theme [id|--prompt]", "Switch theme (catppuccin-mocha, tokyo-night, dracula, gruvbox-dark)"),
        ("sysinfo / neofetch", "Display Sokho Shell & live Windows hardware summary"),
        ("ps <command>", "Run PowerShell command (`Get-*` cmdlets also auto-delegate)"),
        ("history / reload", "View command history or reload ~/.sokho/config.json"),
        ("clear / cls / exit", "Clear screen or exit Sokho Shell"),
    ];
    for (cmd, desc) in rows {
        ctx.print_out(&format!("  {:<22} {}", pal.blue.bold(cmd), pal.text.paint(desc)));
    }
    ctx.print_out(&format!(
        "\n{} {} complete  {} accept ghost  {} history search  {} clear  {} cd ..",
        pal.subtext.paint("Keys:"),
        pal.peach.paint("Tab"),
        pal.peach.paint("→"),
        pal.peach.paint("Ctrl+R"),
        pal.peach.paint("Ctrl+L"),
        pal.peach.paint("Alt+Up")
    ));
    0
}

#[cfg(test)]
pub(crate) static CWD_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mkcd_cd_back_z_and_sysinfo_work() {
        let _guard = CWD_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = std::env::temp_dir().join(format!("sokho_builtins_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let old_cwd = std::env::current_dir().unwrap();
        fs::create_dir_all(&tmp).unwrap();
        std::env::set_current_dir(&tmp).unwrap();

        let mut cfg = SokhoConfig::load(Some(tmp.join(".sokho")));
        let mut env = BTreeMap::new();
        let proj = tmp.join("alpha-proj");

        let mut ctx = ExecContext {
            config: &mut cfg,
            env: &mut env,
            stdin_text: "",
            is_piped: true,
            out_buf: String::new(),
            err_buf: String::new(),
            should_exit: false,
            exit_code: 0,
        };
        assert_eq!(run_builtin(&mut ctx, "mkcd", &[proj.display().to_string()]), 0);
        assert_eq!(
            clean_verbatim_path(fs::canonicalize(std::env::current_dir().unwrap()).unwrap()),
            clean_verbatim_path(fs::canonicalize(&proj).unwrap())
        );
        assert_eq!(run_builtin(&mut ctx, "cd", &["..".into()]), 0);
        assert_eq!(run_builtin(&mut ctx, "z", &["alpha".into()]), 0);
        assert_eq!(
            clean_verbatim_path(fs::canonicalize(std::env::current_dir().unwrap()).unwrap()),
            clean_verbatim_path(fs::canonicalize(&proj).unwrap())
        );
        assert_eq!(run_builtin(&mut ctx, "sysinfo", &[]), 0);
        assert!(ctx.out_buf.contains("SOKHO SHELL"));

        std::env::set_current_dir(old_cwd).unwrap();
        let _ = fs::remove_dir_all(&tmp);
    }
}
