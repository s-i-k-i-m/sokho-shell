use std::borrow::Cow;
use std::fs;
use std::path::PathBuf;

use rustyline::completion::{Completer, Pair};
use rustyline::highlight::Highlighter;
use rustyline::hint::Hinter;
use rustyline::history::DefaultHistory;
use rustyline::validate::Validator;
use rustyline::{Context, Editor, Helper};

use crate::commands::BUILTINS;

pub struct SokhoHelper;

pub type SokhoEditor = Editor<SokhoHelper, DefaultHistory>;

/// Built-ins that take a path argument, so file completion should kick in.
const PATH_COMMANDS: &[&str] = &["cd", "chdir", "dir", "ls", "cat", "type"];

/// External programs that are common enough to be worth completing.
const EXTERNAL_COMMANDS: &[&str] = &[
    "notepad", "ipconfig", "ping", "where", "cargo", "rustc", "git", "code",
];

impl Completer for SokhoHelper {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        _ctx: &Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Pair>)> {
        let input = match line.get(..pos) {
            Some(value) => value,
            None => return Ok((pos, Vec::new())),
        };

        let leading = input.len() - input.trim_start().len();
        let trimmed = &input[leading..];

        // Command completion: only while typing the first word.
        if !trimmed.chars().any(char::is_whitespace) {
            return Ok((leading, command_candidates(trimmed)));
        }

        let command = trimmed.split_whitespace().next().unwrap_or("");

        if !PATH_COMMANDS
            .iter()
            .any(|known| known.eq_ignore_ascii_case(command))
        {
            return Ok((pos, Vec::new()));
        }

        Ok(path_completion(input))
    }
}

fn command_candidates(prefix: &str) -> Vec<Pair> {
    let prefix = prefix.to_lowercase();

    let mut names: Vec<String> = BUILTINS
        .iter()
        .flat_map(|builtin| {
            std::iter::once(builtin.name)
                .chain(builtin.aliases.iter().copied())
        })
        .chain(EXTERNAL_COMMANDS.iter().copied())
        .map(str::to_string)
        .collect();

    names.sort();
    names.dedup();

    names
        .into_iter()
        .filter(|name| {
            let lower = name.to_lowercase();
            lower.starts_with(&prefix) && lower != prefix
        })
        .map(|name| Pair {
            display: name.clone(),
            replacement: name,
        })
        .collect()
}

fn path_completion(input: &str) -> (usize, Vec<Pair>) {
    let token_start = token_start(input);

    let typed = &input[token_start..];

    // If the path is already inside quotes, complete the part after the quote
    // and do not add quotes ourselves.
    let (quote, typed) = match typed.chars().next() {
        Some(quote @ ('"' | '\'')) => (Some(quote), &typed[1..]),
        _ => (None, typed),
    };

    let offset = token_start + usize::from(quote.is_some());

    let separator = typed.rfind(['\\', '/']);

    let (directory_part, name_prefix) = match separator {
        Some(index) => (&typed[..=index], &typed[index + 1..]),
        None => ("", typed),
    };

    let search_directory = if directory_part.is_empty() {
        PathBuf::from(".")
    } else {
        PathBuf::from(directory_part)
    };

    let entries = match fs::read_dir(&search_directory) {
        Ok(entries) => entries,
        Err(_) => return (offset, Vec::new()),
    };

    let prefix = name_prefix.to_lowercase();
    let mut candidates = Vec::new();

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();

        if !name.to_lowercase().starts_with(&prefix) {
            continue;
        }

        let is_directory = entry
            .file_type()
            .map(|kind| kind.is_dir())
            .unwrap_or(false);

        let mut replacement = format!("{directory_part}{name}");

        if is_directory {
            replacement.push('\\');
        }

        let needs_quotes = quote.is_none() && replacement.contains(' ');

        if needs_quotes {
            replacement = format!("\"{replacement}\"");
        }

        candidates.push(Pair {
            display: if is_directory {
                format!("{name}\\")
            } else {
                name
            },
            replacement,
        });
    }

    candidates.sort_by_key(|pair| pair.display.to_lowercase());

    (offset, candidates)
}

/// Byte offset of the start of the last token, ignoring whitespace inside
/// quotes.
fn token_start(input: &str) -> usize {
    let mut quote: Option<char> = None;
    let mut start = 0;

    for (index, ch) in input.char_indices() {
        match ch {
            '"' | '\'' => {
                if quote == Some(ch) {
                    quote = None;
                } else if quote.is_none() {
                    quote = Some(ch);
                }
            }
            c if c.is_whitespace() && quote.is_none() => {
                start = index + c.len_utf8();
            }
            _ => {}
        }
    }

    start
}

impl Hinter for SokhoHelper {
    type Hint = String;
}

impl Highlighter for SokhoHelper {
    /// Colorize the prompt at render time. Keeping the ANSI codes out of the
    /// prompt string is required on Windows: rustyline's Windows renderer
    /// counts escape bytes as visible columns when measuring the prompt,
    /// which shifts the cursor and misaligns typed text.
    fn highlight_prompt<'b, 's: 'b, 'p: 'b>(
        &'s self,
        prompt: &'p str,
        _default: bool,
    ) -> Cow<'b, str> {
        if std::env::var_os("NO_COLOR").is_some() {
            return Cow::Borrowed(prompt);
        }

        Cow::Owned(format!("\x1b[96m{prompt}\x1b[0m"))
    }
}

impl Validator for SokhoHelper {}

impl Helper for SokhoHelper {}

#[cfg(test)]
mod tests {
    use rustyline::highlight::Highlighter;

    use super::SokhoHelper;

    #[test]
    fn highlighted_prompt_keeps_visible_text() {
        let colored = SokhoHelper.highlight_prompt("❯ ", true);

        assert!(colored.contains("❯ "));

        if std::env::var_os("NO_COLOR").is_none() {
            assert!(colored.starts_with("\x1b["));
            assert!(colored.ends_with("\x1b[0m"));
        }
    }
}
