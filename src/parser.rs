//! Windows-friendly shell lexer, variable/glob expander, and pipeline parser.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

use crate::config::home_dir;

pub const OPERATORS: &[&str] = &["&&", "||", ";", "|", "2>&1", "2>>", "2>", ">>", ">", "<"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartKind {
    Unquoted,
    Single,
    Double,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordPart {
    pub kind: PartKind,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpanKind {
    Word(Vec<WordPart>),
    Op,
}

#[derive(Debug, Clone)]
pub struct TokenSpan {
    pub kind: SpanKind,
    pub raw: String,
    pub start: usize, // byte offset in source line
    pub end: usize,   // byte offset in source line
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redirect {
    pub mode: String,
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandCall {
    pub env_overrides: Vec<(String, String)>,
    pub argv: Vec<String>,
    pub redirects: Vec<Redirect>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pipeline {
    pub commands: Vec<CommandCall>,
}

#[derive(Debug, Clone)]
pub struct ChainStage {
    pub op: Option<String>,
    pub spans: Vec<TokenSpan>,
}

fn scan_cmd_subst(line: &str, bytes: &[u8], start_after_dollar_paren: usize, strict: bool) -> Result<usize, String> {
    let n = bytes.len();
    let mut i = start_after_dollar_paren;
    let mut depth = 1usize;

    while i < n && depth > 0 {
        match bytes[i] {
            b'\'' => {
                i += 1;
                while i < n && bytes[i] != b'\'' {
                    i += 1;
                }
                if i >= n {
                    if strict {
                        return Err("Unclosed single quote (') inside $(...).".to_string());
                    }
                    return Ok(n);
                }
                i += 1;
            }
            b'"' => {
                i += 1;
                while i < n {
                    if bytes[i] == b'\\' && i + 1 < n && bytes[i + 1] == b'"' {
                        i += 2;
                    } else if bytes[i] == b'"' {
                        i += 1;
                        break;
                    } else if bytes[i] == b'$' && i + 1 < n && bytes[i + 1] == b'(' {
                        i = scan_cmd_subst(line, bytes, i + 2, strict)?;
                    } else {
                        let c = line[i..].chars().next().unwrap();
                        i += c.len_utf8();
                    }
                }
            }
            b'$' if i + 1 < n && bytes[i + 1] == b'(' => {
                depth += 1;
                i += 2;
            }
            b'(' => {
                depth += 1;
                i += 1;
            }
            b')' => {
                depth -= 1;
                i += 1;
            }
            _ => {
                let c = line[i..].chars().next().unwrap();
                i += c.len_utf8();
            }
        }
    }

    if depth > 0 && strict {
        return Err("Unclosed command substitution '$(...)'.".to_string());
    }
    Ok(i)
}
///
/// Windows backslashes stay literal everywhere except `\"` inside double quotes.
pub fn lex_spans(line: &str, strict: bool) -> Result<Vec<TokenSpan>, String> {
    let bytes = line.as_bytes();
    let n = bytes.len();
    let mut i = 0usize;
    let mut spans = Vec::new();

    while i < n {
        let rest = &line[i..];
        if let Some(ch) = rest.chars().next() {
            if ch.is_whitespace() {
                i += ch.len_utf8();
                continue;
            }
            if ch == '#' {
                break;
            }
        }

        if let Some(op) = OPERATORS.iter().find(|op| rest.starts_with(*op)) {
            spans.push(TokenSpan {
                kind: SpanKind::Op,
                raw: (*op).to_string(),
                start: i,
                end: i + op.len(),
            });
            i += op.len();
            continue;
        }

        let start = i;
        let mut parts = Vec::new();
        let mut unquoted_buf = String::new();

        while i < n {
            let sub = &line[i..];
            let Some(ch) = sub.chars().next() else {
                break;
            };
            if ch.is_whitespace() || OPERATORS.iter().any(|op| sub.starts_with(*op)) {
                break;
            }

            if ch == '\'' {
                if !unquoted_buf.is_empty() {
                    parts.push(WordPart {
                        kind: PartKind::Unquoted,
                        text: std::mem::take(&mut unquoted_buf),
                    });
                }
                i += 1;
                let q_start = i;
                while i < n && bytes[i] != b'\'' {
                    i += 1;
                }
                if i >= n && strict {
                    return Err("Unclosed single quote (').".to_string());
                }
                parts.push(WordPart {
                    kind: PartKind::Single,
                    text: line[q_start..i].to_string(),
                });
                if i < n && bytes[i] == b'\'' {
                    i += 1;
                }
            } else if ch == '"' {
                if !unquoted_buf.is_empty() {
                    parts.push(WordPart {
                        kind: PartKind::Unquoted,
                        text: std::mem::take(&mut unquoted_buf),
                    });
                }
                i += 1;
                let mut dq = String::new();
                let mut closed = false;
                while i < n {
                    if bytes[i] == b'\\' && i + 1 < n && bytes[i + 1] == b'"' {
                        dq.push('"');
                        i += 2;
                    } else if bytes[i] == b'$' && i + 1 < n && bytes[i + 1] == b'(' {
                        let end = scan_cmd_subst(line, bytes, i + 2, strict)?;
                        dq.push_str(&line[i..end]);
                        i = end;
                    } else if bytes[i] == b'"' {
                        closed = true;
                        i += 1;
                        break;
                    } else {
                        let c = line[i..].chars().next().unwrap();
                        dq.push(c);
                        i += c.len_utf8();
                    }
                }
                if !closed && strict {
                    return Err("Unclosed double quote (\").".to_string());
                }
                parts.push(WordPart {
                    kind: PartKind::Double,
                    text: dq,
                });
            } else if ch == '$' && i + 1 < n && bytes[i + 1] == b'(' {
                let end = scan_cmd_subst(line, bytes, i + 2, strict)?;
                unquoted_buf.push_str(&line[i..end]);
                i = end;
            } else {
                unquoted_buf.push(ch);
                i += ch.len_utf8();
            }
        }

        if !unquoted_buf.is_empty() {
            parts.push(WordPart {
                kind: PartKind::Unquoted,
                text: unquoted_buf,
            });
        }

        spans.push(TokenSpan {
            kind: SpanKind::Word(parts),
            raw: line[start..i].to_string(),
            start,
            end: i,
        });
    }

    Ok(spans)
}

fn lookup_env(name: &str, env: &BTreeMap<String, String>, last_exit: i32) -> Option<String> {
    if name == "?" {
        return Some(last_exit.to_string());
    }
    if name.eq_ignore_ascii_case("PWD") {
        if let Ok(cwd) = std::env::current_dir() {
            return Some(cwd.to_string_lossy().to_string());
        }
    }
    if let Some(val) = env.get(name) {
        return Some(val.clone());
    }
    env.iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.clone())
}

fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

/// Check if `token` has the shape `KEY=VALUE` where `KEY` is a valid env identifier.
pub fn is_env_assignment(token: &str) -> Option<(&str, &str)> {
    let (key, val) = token.split_once('=')?;
    let mut chars = key.chars();
    let first = chars.next()?;
    if !is_ident_start(first) || !chars.all(is_ident_char) {
        return None;
    }
    Some((key, val))
}

pub type CmdSubstFn<'a> = &'a dyn Fn(&str) -> String;

/// Expand `$(...)`, `$VAR`, `${VAR}`, `$env:VAR`, `%VAR%`, `$?`, and `$PWD`.
pub fn expand_vars(text: &str, env: &BTreeMap<String, String>, last_exit: i32) -> String {
    expand_vars_with(text, env, last_exit, None)
}

pub fn expand_vars_with(
    text: &str,
    env: &BTreeMap<String, String>,
    last_exit: i32,
    cmd_subst: Option<CmdSubstFn<'_>>,
) -> String {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut i = 0usize;
    let mut out = String::with_capacity(text.len());

    while i < n {
        if chars[i] == '$' && i + 1 < n {
            if chars[i + 1] == '(' {
                let byte_start: usize = chars[..i + 2].iter().map(|c| c.len_utf8()).sum();
                if let Ok(byte_end) = scan_cmd_subst(text, text.as_bytes(), byte_start, false) {
                    let inner = &text[byte_start..byte_end.saturating_sub(1)];
                    if let Some(cb) = cmd_subst {
                        out.push_str(&cb(inner));
                    } else {
                        out.push_str(&text[byte_start - 2..byte_end]);
                    }
                    i = text[..byte_end].chars().count();
                    continue;
                }
            }
            if chars[i + 1] == '?' {
                out.push_str(&last_exit.to_string());
                i += 2;
                continue;
            }
            if chars[i + 1] == '{' {
                if let Some(close) = chars[i + 2..].iter().position(|&c| c == '}') {
                    let name: String = chars[i + 2..i + 2 + close].iter().collect();
                    if !name.is_empty() && name.chars().all(is_ident_char) {
                        if let Some(val) = lookup_env(&name, env, last_exit) {
                            out.push_str(&val);
                        } else {
                            out.push_str(&format!("${{{}}}", name));
                        }
                        i += 3 + close;
                        continue;
                    }
                }
            }
            // $env:VAR
            let rest: String = chars[i + 1..].iter().collect();
            if rest.len() > 4 && rest[..4].eq_ignore_ascii_case("env:") {
                let mut j = i + 5;
                while j < n && is_ident_char(chars[j]) {
                    j += 1;
                }
                if j > i + 5 {
                    let name: String = chars[i + 5..j].iter().collect();
                    if let Some(val) = lookup_env(&name, env, last_exit) {
                        out.push_str(&val);
                    } else {
                        out.push_str(&format!("$env:{}", name));
                    }
                    i = j;
                    continue;
                }
            }
            if is_ident_start(chars[i + 1]) {
                let mut j = i + 2;
                while j < n && is_ident_char(chars[j]) {
                    j += 1;
                }
                let name: String = chars[i + 1..j].iter().collect();
                if let Some(val) = lookup_env(&name, env, last_exit) {
                    out.push_str(&val);
                } else {
                    out.push('$');
                    out.push_str(&name);
                }
                i = j;
                continue;
            }
        } else if chars[i] == '%' && i + 2 < n {
            if let Some(close) = chars[i + 1..].iter().position(|&c| c == '%') {
                if close > 0 {
                    let name: String = chars[i + 1..i + 1 + close].iter().collect();
                    if is_ident_start(name.chars().next().unwrap()) && name.chars().all(is_ident_char) {
                        if let Some(val) = lookup_env(&name, env, last_exit) {
                            out.push_str(&val);
                        } else {
                            out.push_str(&format!("%{}%", name));
                        }
                        i += close + 2;
                        continue;
                    }
                }
            }
        }

        out.push(chars[i]);
        i += 1;
    }

    out
}

pub fn expand_tilde(token: &str) -> String {
    if token == "~" {
        return home_dir().to_string_lossy().to_string();
    }
    if let Some(rest) = token.strip_prefix("~/").or_else(|| token.strip_prefix("~\\")) {
        return home_dir().join(rest).to_string_lossy().to_string();
    }
    token.to_string()
}

pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_ascii_lowercase().chars().collect();
    let t: Vec<char> = text.to_ascii_lowercase().chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_pi, mut star_ti) = (None::<usize>, 0usize);

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_pi = Some(pi);
            star_ti = ti;
            pi += 1;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn expand_simple_glob(pattern: &str) -> Vec<String> {
    let p = Path::new(pattern);
    let (dir, prefix, file_pat): (&Path, String, &str) = match (p.parent(), p.file_name()) {
        (Some(parent), Some(fname)) if !parent.as_os_str().is_empty() => {
            let sep = if pattern.contains('\\') { '\\' } else { '/' };
            (parent, format!("{}{}", parent.to_string_lossy(), sep), fname.to_str().unwrap_or(""))
        }
        _ => (Path::new("."), String::new(), pattern),
    };

    if !dir.is_dir() || (!file_pat.contains('*') && !file_pat.contains('?')) {
        return vec![pattern.to_string()];
    }

    let mut matches = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') && !file_pat.starts_with('.') {
                continue;
            }
            if glob_match(file_pat, &name) {
                matches.push(format!("{}{}", prefix, name));
            }
        }
    }
    matches.sort();
    if matches.is_empty() {
        vec![pattern.to_string()]
    } else {
        matches
    }
}

pub fn expand_word(parts: &[WordPart], env: &BTreeMap<String, String>, last_exit: i32) -> Vec<String> {
    expand_word_with(parts, env, last_exit, None)
}

pub fn expand_word_with(
    parts: &[WordPart],
    env: &BTreeMap<String, String>,
    last_exit: i32,
    cmd_subst: Option<CmdSubstFn<'_>>,
) -> Vec<String> {
    let mut joined = String::new();
    let mut has_unquoted_glob = false;

    for (idx, part) in parts.iter().enumerate() {
        match part.kind {
            PartKind::Single => joined.push_str(&part.text),
            PartKind::Double => {
                joined.push_str(&expand_vars_with(&part.text, env, last_exit, cmd_subst));
            }
            PartKind::Unquoted => {
                let mut exp = expand_vars_with(&part.text, env, last_exit, cmd_subst);
                if idx == 0 {
                    exp = expand_tilde(&exp);
                }
                if exp.contains('*') || exp.contains('?') {
                    has_unquoted_glob = true;
                }
                joined.push_str(&exp);
            }
        }
    }

    if has_unquoted_glob {
        expand_simple_glob(&joined)
    } else {
        vec![joined]
    }
}

fn resolve_aliases(
    raw_argv: Vec<String>,
    aliases: &BTreeMap<String, String>,
    env: &BTreeMap<String, String>,
    last_exit: i32,
) -> Result<Vec<String>, String> {
    let mut seen = HashSet::new();
    let mut argv = raw_argv;

    while let Some(head) = argv.first().cloned() {
        if seen.contains(&head) {
            break;
        }
        let Some(alias_def) = aliases.get(&head) else {
            break;
        };
        seen.insert(head.clone());

        let spans = lex_spans(alias_def, true)?;
        let mut alias_words = Vec::new();
        for sp in spans {
            match sp.kind {
                SpanKind::Word(parts) => alias_words.extend(expand_word(&parts, env, last_exit)),
                SpanKind::Op => return Err(format!("Alias '{}' contains unsupported operator '{}'.", head, sp.raw)),
            }
        }
        if alias_words.is_empty() {
            break;
        }
        alias_words.extend(argv.into_iter().skip(1));
        argv = alias_words;
    }

    Ok(argv)
}

pub fn parse_chain_stages(line: &str) -> Result<Vec<ChainStage>, String> {
    let spans = lex_spans(line, true)?;
    if spans.is_empty() {
        return Ok(Vec::new());
    }

    let mut stages: Vec<ChainStage> = Vec::new();
    let mut chain_op: Option<String> = None;
    let mut buf: Vec<TokenSpan> = Vec::new();

    for (idx, sp) in spans.iter().enumerate() {
        if sp.kind == SpanKind::Op && matches!(sp.raw.as_str(), "&&" | "||" | ";") {
            if !buf.is_empty() {
                stages.push(ChainStage {
                    op: chain_op.take(),
                    spans: std::mem::take(&mut buf),
                });
                chain_op = Some(sp.raw.clone());
            } else if sp.raw == ";" && !stages.is_empty() {
                chain_op = Some(";".to_string());
            } else {
                return Err(format!("Unexpected operator '{}'.", sp.raw));
            }
            if idx + 1 >= spans.len() {
                if sp.raw == ";" {
                    return Ok(stages);
                }
                return Err(format!("Dangling operator '{}' at end of command.", sp.raw));
            }
        } else {
            buf.push(sp.clone());
        }
    }

    if !buf.is_empty() {
        stages.push(ChainStage {
            op: chain_op,
            spans: buf,
        });
    }

    Ok(stages)
}

#[cfg(test)]
pub fn build_pipeline(
    spans: &[TokenSpan],
    env: &BTreeMap<String, String>,
    aliases: &BTreeMap<String, String>,
    last_exit: i32,
) -> Result<Pipeline, String> {
    build_pipeline_with(spans, env, aliases, last_exit, None)
}

pub fn build_pipeline_with(
    spans: &[TokenSpan],
    env: &BTreeMap<String, String>,
    aliases: &BTreeMap<String, String>,
    last_exit: i32,
    cmd_subst: Option<CmdSubstFn<'_>>,
) -> Result<Pipeline, String> {
    let mut cmds: Vec<CommandCall> = Vec::new();
    let mut env_overrides: Vec<(String, String)> = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut redirects: Vec<Redirect> = Vec::new();
    let mut idx = 0usize;

    let finalize = |env_ov: &mut Vec<(String, String)>,
                    words: &mut Vec<String>,
                    redirects: &mut Vec<Redirect>,
                    cmds: &mut Vec<CommandCall>|
     -> Result<(), String> {
        if words.is_empty() && env_ov.is_empty() && redirects.is_empty() {
            return Err("Empty command before operator.".to_string());
        }
        if words.is_empty() && !redirects.is_empty() {
            return Err("Missing command before redirection.".to_string());
        }
        let resolved = if words.is_empty() {
            Vec::new()
        } else {
            resolve_aliases(std::mem::take(words), aliases, env, last_exit)?
        };
        cmds.push(CommandCall {
            env_overrides: std::mem::take(env_ov),
            argv: resolved,
            redirects: std::mem::take(redirects),
        });
        Ok(())
    };

    while idx < spans.len() {
        let sp = &spans[idx];
        match &sp.kind {
            SpanKind::Word(parts) => {
                let starts_unquoted_assign = words.is_empty()
                    && parts.first().is_some_and(|p| p.kind == PartKind::Unquoted && p.text.contains('='));
                let expanded = expand_word_with(parts, env, last_exit, cmd_subst);
                if starts_unquoted_assign && expanded.len() == 1 {
                    if let Some((k, v)) = is_env_assignment(&expanded[0]) {
                        env_overrides.push((k.to_string(), v.to_string()));
                        idx += 1;
                        continue;
                    }
                }
                words.extend(expanded);
                idx += 1;
            }
            SpanKind::Op => match sp.raw.as_str() {
                "2>&1" => {
                    redirects.push(Redirect {
                        mode: "2>&1".into(),
                        target: String::new(),
                    });
                    idx += 1;
                }
                ">" | ">>" | "<" | "2>" | "2>>" => {
                    if idx + 1 >= spans.len() {
                        return Err(format!("Expected file path after '{}'.", sp.raw));
                    }
                    let SpanKind::Word(parts) = &spans[idx + 1].kind else {
                        return Err(format!("Expected file path after '{}'.", sp.raw));
                    };
                    let targets = expand_word_with(parts, env, last_exit, cmd_subst);
                    if targets.len() != 1 {
                        return Err(format!("Ambiguous redirection target after '{}'.", sp.raw));
                    }
                    redirects.push(Redirect {
                        mode: sp.raw.clone(),
                        target: targets[0].clone(),
                    });
                    idx += 2;
                }
                "|" => {
                    finalize(&mut env_overrides, &mut words, &mut redirects, &mut cmds)?;
                    idx += 1;
                    if idx >= spans.len() {
                        return Err("Dangling pipe '|' at end of command.".to_string());
                    }
                }
                other => return Err(format!("Unexpected operator '{}'.", other)),
            },
        }
    }

    if !words.is_empty() || !env_overrides.is_empty() || !redirects.is_empty() {
        finalize(&mut env_overrides, &mut words, &mut redirects, &mut cmds)?;
    }

    Ok(Pipeline { commands: cmds })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_windows_backslashes_and_quotes() {
        let env = BTreeMap::from([("FOO".into(), "Sokho".into()), ("BAR".into(), "Shell".into())]);
        let aliases = BTreeMap::new();
        let stages = parse_chain_stages(r#"cd C:\Users\farbod\Desktop && echo "$FOO ${BAR}" '$FOO' %BAR%"#).unwrap();
        assert_eq!(stages.len(), 2);
        let p0 = build_pipeline(&stages[0].spans, &env, &aliases, 0).unwrap();
        assert_eq!(p0.commands[0].argv, vec!["cd", r"C:\Users\farbod\Desktop"]);
        let p1 = build_pipeline(&stages[1].spans, &env, &aliases, 0).unwrap();
        assert_eq!(p1.commands[0].argv, vec!["echo", "Sokho Shell", "$FOO", "Shell"]);
    }

    #[test]
    fn resolves_aliases_with_cycle_guard() {
        let env = BTreeMap::new();
        let aliases = BTreeMap::from([("ll".into(), "ls -l".into()), ("ls".into(), "ls -a".into())]);
        let stages = parse_chain_stages("ll src").unwrap();
        let p = build_pipeline(&stages[0].spans, &env, &aliases, 0).unwrap();
        assert_eq!(p.commands[0].argv, vec!["ls", "-a", "-l", "src"]);
    }

    #[test]
    fn expands_last_exit_and_detects_errors() {
        let env = BTreeMap::new();
        let aliases = BTreeMap::new();
        let stages = parse_chain_stages("echo $?").unwrap();
        let p = build_pipeline(&stages[0].spans, &env, &aliases, 42).unwrap();
        assert_eq!(p.commands[0].argv, vec!["echo", "42"]);

        assert!(parse_chain_stages("echo \"unclosed").is_err());
        let pipe_stages = parse_chain_stages("ls |").unwrap();
        assert!(build_pipeline(&pipe_stages[0].spans, &env, &aliases, 0).is_err());
        let redir_stages = parse_chain_stages("echo hi >").unwrap();
        assert!(build_pipeline(&redir_stages[0].spans, &env, &aliases, 0).is_err());
    }

    #[test]
    fn parses_inline_env_and_cmd_substitution_spans() {
        let env = BTreeMap::new();
        let aliases = BTreeMap::new();
        let stages = parse_chain_stages(r#"RUST_BACKTRACE=1 CC="gcc" cargo build && echo "$(echo hi)""#).unwrap();
        assert_eq!(stages.len(), 2);
        let p0 = build_pipeline(&stages[0].spans, &env, &aliases, 0).unwrap();
        assert_eq!(
            p0.commands[0].env_overrides,
            vec![("RUST_BACKTRACE".into(), "1".into()), ("CC".into(), "gcc".into())]
        );
        assert_eq!(p0.commands[0].argv, vec!["cargo", "build"]);

        let p1 = build_pipeline(&stages[1].spans, &env, &aliases, 0).unwrap();
        assert_eq!(p1.commands[0].argv, vec!["echo", "$(echo hi)"]);
    }
}
