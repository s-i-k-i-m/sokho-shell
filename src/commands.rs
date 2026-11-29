use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

use crate::expand;

pub enum CommandResult {
    Continue,
    Exit(i32),
}

pub struct Builtin {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub usage: &'static str,
    pub description: &'static str,
}

pub const BUILTINS: &[Builtin] = &[
    Builtin {
        name: "help",
        aliases: &["?"],
        usage: "help",
        description: "Show available commands",
    },
    Builtin {
        name: "clear",
        aliases: &["cls"],
        usage: "clear",
        description: "Clear the terminal",
    },
    Builtin {
        name: "pwd",
        aliases: &[],
        usage: "pwd",
        description: "Print the current directory",
    },
    Builtin {
        name: "cd",
        aliases: &["chdir"],
        usage: "cd [path]",
        description: "Change directory (supports ~ and cd -)",
    },
    Builtin {
        name: "dir",
        aliases: &["ls"],
        usage: "dir [-a] [path]",
        description: "List directory contents",
    },
    Builtin {
        name: "cat",
        aliases: &["type"],
        usage: "cat <file>...",
        description: "Print file contents",
    },
    Builtin {
        name: "echo",
        aliases: &[],
        usage: "echo [-n] [-e] [text]",
        description: "Print text (-e enables \\n, \\t, \\\\)",
    },
    Builtin {
        name: "whoami",
        aliases: &[],
        usage: "whoami",
        description: "Show the current user",
    },
    Builtin {
        name: "env",
        aliases: &[],
        usage: "env [filter]",
        description: "List environment variables",
    },
    Builtin {
        name: "set",
        aliases: &[],
        usage: "set [NAME=VALUE]",
        description: "Set or list environment variables",
    },
    Builtin {
        name: "unset",
        aliases: &[],
        usage: "unset NAME",
        description: "Remove an environment variable",
    },
    Builtin {
        name: "history",
        aliases: &[],
        usage: "history [count]",
        description: "Show command history",
    },
    Builtin {
        name: "ver",
        aliases: &["version"],
        usage: "ver",
        description: "Show version information",
    },
    Builtin {
        name: "exit",
        aliases: &["quit"],
        usage: "exit [code]",
        description: "Exit SOKHO",
    },
];

static PREVIOUS_DIR: LazyLock<Mutex<Option<PathBuf>>> =
    LazyLock::new(|| Mutex::new(None));

fn canonical(name: &str) -> Option<&'static str> {
    BUILTINS.iter().find_map(|builtin| {
        let matches = builtin.name.eq_ignore_ascii_case(name)
            || builtin
                .aliases
                .iter()
                .any(|alias| alias.eq_ignore_ascii_case(name));

        matches.then_some(builtin.name)
    })
}

pub fn execute(args: &[String]) -> Option<CommandResult> {
    let name = canonical(args.first()?)?;

    match name {
        "help" => {
            print_help();
            Some(CommandResult::Continue)
        }

        "clear" => {
            print!("\x1b[2J\x1b[H");
            Some(CommandResult::Continue)
        }

        "pwd" => {
            match env::current_dir() {
                Ok(path) => println!("{}", path.display()),
                Err(error) => eprintln!("PWD Error: {error}"),
            }

            Some(CommandResult::Continue)
        }

        "cd" => {
            change_directory(args);
            Some(CommandResult::Continue)
        }

        "dir" => {
            let mut show_all = false;
            let mut target: Option<&str> = None;

            for arg in &args[1..] {
                match arg.as_str() {
                    "-a" | "--all" | "/a" => show_all = true,
                    other => target = Some(other),
                }
            }

            list_directory(&expand::path(target.unwrap_or(".")), show_all);
            Some(CommandResult::Continue)
        }

        "cat" => {
            if args.len() < 2 {
                println!("Usage: cat <file>...");
                return Some(CommandResult::Continue);
            }

            for name in &args[1..] {
                let path = expand::path(name);

                match fs::read_to_string(&path) {
                    Ok(text) => {
                        print!("{text}");
                        if !text.ends_with('\n') {
                            println!();
                        }
                    }
                    Err(error) => {
                        eprintln!("CAT Error: '{}': {error}", path.display());
                    }
                }
            }

            let _ = io::stdout().flush();
            Some(CommandResult::Continue)
        }

        "echo" => {
            echo(args);
            Some(CommandResult::Continue)
        }

        "whoami" => {
            println!(
                "{}",
                env::var("USERNAME")
                    .or_else(|_| env::var("USER"))
                    .unwrap_or_else(|_| "Unknown".into())
            );

            Some(CommandResult::Continue)
        }

        "env" => {
            let filter = args.get(1).map(|value| value.to_lowercase());
            let mut variables: Vec<(String, String)> = env::vars().collect();

            variables.sort_by_key(|(key, _)| key.to_lowercase());

            for (key, value) in variables {
                if let Some(filter) = &filter
                    && !key.to_lowercase().contains(filter)
                {
                    continue;
                }

                println!("{key}={value}");
            }

            Some(CommandResult::Continue)
        }

        "set" => {
            set_variable(args);
            Some(CommandResult::Continue)
        }

        "unset" => {
            match args.get(1) {
                Some(variable) if is_variable_name(variable) => {
                    // SAFETY: SOKHO is single-threaded, so no other thread
                    // reads the environment while it is modified.
                    unsafe {
                        env::remove_var(variable);
                    }
                    println!("[ SOKHO ] {variable} removed");
                }
                Some(variable) => {
                    println!("[ ERROR ] Invalid variable name: '{variable}'");
                }
                None => println!("Usage: unset NAME"),
            }

            Some(CommandResult::Continue)
        }

        // `history` is handled by main, because it needs the editor state.
        "history" => Some(CommandResult::Continue),

        "ver" => {
            println!(
                "SOKHO SHELL v{} ({})",
                env!("CARGO_PKG_VERSION"),
                crate::terminal::CODENAME
            );
            println!(
                "  built for {} on {}",
                env::consts::OS,
                env::consts::ARCH
            );

            Some(CommandResult::Continue)
        }

        "exit" => {
            let code = args
                .get(1)
                .and_then(|value| value.parse::<i32>().ok())
                .unwrap_or(0);

            Some(CommandResult::Exit(code))
        }

        _ => None,
    }
}

fn print_help() {
    let width = BUILTINS
        .iter()
        .map(|builtin| builtin.usage.len())
        .max()
        .unwrap_or(0);

    println!("SOKHO SHELL v{}", env!("CARGO_PKG_VERSION"));
    println!("{}", "-".repeat(width + 42));

    for builtin in BUILTINS {
        println!(
            "  {:<width$}  {}",
            builtin.usage,
            builtin.description
        );
    }

    println!();
    println!("  Anything else is executed as an external program from PATH.");
}

fn change_directory(args: &[String]) {
    let target = args.get(1).map(String::as_str).unwrap_or("~");

    let destination = if target == "-" {
        match PREVIOUS_DIR.lock().unwrap().clone() {
            Some(previous) => previous,
            None => {
                eprintln!("CD Error: no previous directory");
                return;
            }
        }
    } else {
        expand::path(target)
    };

    let before = env::current_dir().ok();

    match env::set_current_dir(&destination) {
        Ok(()) => {
            if let Some(before) = before {
                *PREVIOUS_DIR.lock().unwrap() = Some(before);
            }

            if target == "-"
                && let Ok(current) = env::current_dir()
            {
                println!("{}", current.display());
            }
        }
        Err(error) => {
            eprintln!("CD Error: '{}': {error}", destination.display());
        }
    }
}

fn echo(args: &[String]) {
    let mut newline = true;
    let mut escapes = false;
    let mut start = 1;

    while let Some(flag) = args.get(start) {
        match flag.as_str() {
            "-n" => {
                newline = false;
                start += 1;
            }
            "-e" => {
                escapes = true;
                start += 1;
            }
            _ => break,
        }
    }

    let mut text = args[start.min(args.len())..].join(" ");

    if escapes {
        text = unescape(&text);
    }

    if newline {
        println!("{text}");
    } else {
        print!("{text}");
        let _ = io::stdout().flush();
    }
}

fn unescape(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut chars = text.chars();

    while let Some(ch) = chars.next() {
        if ch != '\\' {
            output.push(ch);
            continue;
        }

        match chars.next() {
            Some('n') => output.push('\n'),
            Some('t') => output.push('\t'),
            Some('r') => output.push('\r'),
            Some('\\') => output.push('\\'),
            Some(other) => {
                output.push('\\');
                output.push(other);
            }
            None => output.push('\\'),
        }
    }

    output
}

fn set_variable(args: &[String]) {
    if args.len() == 1 {
        let mut variables: Vec<(String, String)> = env::vars().collect();
        variables.sort_by_key(|(key, _)| key.to_lowercase());

        for (key, value) in variables {
            println!("{key}={value}");
        }

        return;
    }

    let assignment = args[1..].join(" ");

    let Some((key, value)) = assignment.split_once('=') else {
        println!("Usage: set NAME=VALUE");
        return;
    };

    let key = key.trim();

    if !is_variable_name(key) {
        println!("[ ERROR ] Invalid variable name: '{key}'");
        return;
    }

    // SAFETY: SOKHO is single-threaded, so no other thread reads the
    // environment while it is modified.
    unsafe {
        env::set_var(key, value);
    }

    println!("[ SOKHO ] {key} updated");
}

fn is_variable_name(name: &str) -> bool {
    let mut chars = name.chars();

    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {
            chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        }
        _ => false,
    }
}

struct Entry {
    name: String,
    is_dir: bool,
    size: u64,
    modified: Option<SystemTime>,
}

fn list_directory(target: &Path, show_all: bool) {
    let metadata = match fs::metadata(target) {
        Ok(metadata) => metadata,
        Err(error) => {
            eprintln!("DIR Error: '{}': {error}", target.display());
            return;
        }
    };

    println!(
        "  {} {}\n",
        if metadata.is_file() { "File:" } else { "Directory of" },
        absolute(target).display()
    );

    if metadata.is_file() {
        print_entry(&Entry {
            name: target
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default(),
            is_dir: false,
            size: metadata.len(),
            modified: metadata.modified().ok(),
        });

        println!("\n  {:>8} File(s)", 1);
        return;
    }

    let entries = match fs::read_dir(target) {
        Ok(entries) => entries,
        Err(error) => {
            eprintln!("DIR Error: '{}': {error}", target.display());
            return;
        }
    };

    let mut rows: Vec<Entry> = Vec::new();

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();

        if !show_all && is_hidden(&entry, &name) {
            continue;
        }

        let Ok(metadata) = entry.metadata() else {
            continue;
        };

        rows.push(Entry {
            name,
            is_dir: metadata.is_dir(),
            size: metadata.len(),
            modified: metadata.modified().ok(),
        });
    }

    rows.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    for row in &rows {
        print_entry(row);
    }

    let files = rows.iter().filter(|row| !row.is_dir).count();
    let dirs = rows.iter().filter(|row| row.is_dir).count();
    let bytes: u64 = rows
        .iter()
        .filter(|row| !row.is_dir)
        .map(|row| row.size)
        .sum();

    println!();
    println!("  {:>8} File(s) {:>16} bytes", files, thousands(bytes));
    println!("  {:>8} Dir(s)", dirs);
}

fn print_entry(entry: &Entry) {
    let kind = if entry.is_dir {
        "<DIR>".to_string()
    } else {
        human_size(entry.size)
    };

    println!(
        "  {:<14} {:>9}  {}",
        kind,
        age(entry.modified),
        entry.name
    );
}

fn age(modified: Option<SystemTime>) -> String {
    let Some(modified) = modified else {
        return "?".to_string();
    };

    let Ok(elapsed) = SystemTime::now().duration_since(modified) else {
        return "now".to_string();
    };

    let seconds = elapsed.as_secs();

    if seconds < 60 {
        "just now".to_string()
    } else if seconds < 3_600 {
        format!("{}m ago", seconds / 60)
    } else if seconds < 86_400 {
        format!("{}h ago", seconds / 3_600)
    } else if seconds < 2_592_000 {
        format!("{}d ago", seconds / 86_400)
    } else {
        format!("{}mo ago", seconds / 2_592_000)
    }
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

    let mut value = bytes as f64;
    let mut unit = 0;

    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }

    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut output = String::with_capacity(digits.len() + digits.len() / 3);

    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            output.push(',');
        }
        output.push(ch);
    }

    output
}

fn absolute(path: &Path) -> PathBuf {
    let base = if path.is_absolute() {
        path.to_path_buf()
    } else {
        env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };

    let mut cleaned = PathBuf::new();

    for component in base.components() {
        if component == std::path::Component::CurDir {
            continue;
        }
        cleaned.push(component);
    }

    cleaned
}

fn is_hidden(entry: &fs::DirEntry, name: &str) -> bool {
    if name.starts_with('.') {
        return true;
    }

    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;

        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;

        if let Ok(metadata) = entry.metadata() {
            return metadata.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0;
        }
    }

    #[cfg(not(windows))]
    {
        let _ = entry;
    }

    false
}

#[cfg(test)]
mod tests {
    use super::{human_size, is_variable_name, thousands, unescape};

    #[test]
    fn thousands_groups_digits() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_000), "1,000");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn human_size_scales() {
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(1024), "1.0 KB");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(human_size(1024 * 1024), "1.0 MB");
    }

    #[test]
    fn escapes_are_translated() {
        assert_eq!(unescape(r"a\nb\tc\\d"), "a\nb\tc\\d");
        assert_eq!(unescape(r"\q"), r"\q");
    }

    #[test]
    fn variable_names_are_validated() {
        assert!(is_variable_name("PATH"));
        assert!(is_variable_name("_x1"));
        assert!(!is_variable_name("1X"));
        assert!(!is_variable_name("A-B"));
        assert!(!is_variable_name(""));
    }
}
