//! Context-aware Tab completion for Sokho Shell.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::builtins::{BUILTIN_NAMES, POWERSHELL_VERBS};
use crate::config::{home_dir, SokhoConfig, PROMPT_STYLES};
use crate::icons::get_path_icon;
use crate::theme::THEMES;
use crate::win32::path_exists_as_file;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const GIT_SUBCOMMANDS: &[&str] = &[
    "status", "add", "commit", "push", "pull", "fetch", "checkout", "switch", "branch", "merge",
    "rebase", "log", "diff", "stash", "clone", "reset", "restore", "init", "remote", "tag",
];

const GIT_BRANCH_VERBS: &[&str] = &["checkout", "switch", "merge", "rebase", "branch"];

#[derive(Debug, Clone)]
pub struct CompletionItem {
    pub insert_text: String,
    pub display: String,
    pub meta: String,
    pub replace_chars: usize,
}

pub struct SokhoCompleter {
    cached_path: String,
    cached_exes: Vec<(String, String)>,
}

impl SokhoCompleter {
    pub fn new() -> Self {
        Self {
            cached_path: String::new(),
            cached_exes: Vec::new(),
        }
    }

    fn path_executables(&mut self, env: &BTreeMap<String, String>) -> &[(String, String)] {
        let current_path = env
            .get("PATH")
            .or_else(|| env.iter().find(|(k, _)| k.eq_ignore_ascii_case("PATH")).map(|(_, v)| v))
            .cloned()
            .unwrap_or_default();
        if current_path == self.cached_path && !self.cached_exes.is_empty() {
            return &self.cached_exes;
        }
        let mut seen = HashSet::new();
        let mut found = Vec::new();
        for dir in std::env::split_paths(&current_path) {
            let Ok(entries) = fs::read_dir(dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if !path_exists_as_file(&p) {
                    continue;
                }
                let ext = p
                    .extension()
                    .map(|s| s.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                if matches!(ext.as_str(), "exe" | "cmd" | "bat" | "ps1" | "com") {
                    if let Some(stem) = p.file_stem().map(|s| s.to_string_lossy().to_string()) {
                        let low = stem.to_ascii_lowercase();
                        if seen.insert(low) {
                            found.push((stem, ext));
                        }
                    }
                }
            }
        }
        found.sort_by(|a, b| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()));
        self.cached_path = current_path;
        self.cached_exes = found;
        &self.cached_exes
    }

    pub fn complete(
        &mut self,
        cfg: &SokhoConfig,
        env: &BTreeMap<String, String>,
        before_cursor: &str,
    ) -> Vec<CompletionItem> {
        let trimmed_start = before_cursor.trim_start();
        let tokens: Vec<&str> = trimmed_start.split_whitespace().collect();
        let at_new_arg = before_cursor.ends_with(' ') || tokens.is_empty();
        let replace_chars = if at_new_arg {
            0
        } else {
            tokens.last().map(|t| t.chars().count()).unwrap_or(0)
        };

        if tokens.is_empty() || (tokens.len() == 1 && !before_cursor.ends_with(' ')) {
            let word = tokens.first().copied().unwrap_or("");
            return self.complete_commands(cfg, env, word);
        }

        let cmd = tokens[0];
        let cur_word = if at_new_arg { "" } else { tokens.last().copied().unwrap_or("") };
        let low = cur_word.to_ascii_lowercase();

        match cmd {
            "theme" => {
                if tokens.last().copied() == Some("--prompt") && at_new_arg {
                    return PROMPT_STYLES
                        .iter()
                        .map(|s| CompletionItem {
                            insert_text: (*s).into(),
                            display: (*s).into(),
                            meta: "prompt".into(),
                            replace_chars: 0,
                        })
                        .collect();
                }
                return THEMES
                    .iter()
                    .filter(|t| t.id.starts_with(&low))
                    .map(|t| CompletionItem {
                        insert_text: t.id.into(),
                        display: t.id.into(),
                        meta: "theme".into(),
                        replace_chars,
                    })
                    .collect();
            }
            "help" => {
                let mut names: Vec<&str> = BUILTIN_NAMES.to_vec();
                names.sort();
                return names
                    .into_iter()
                    .filter(|b| b.starts_with(&low))
                    .map(|b| CompletionItem {
                        insert_text: b.into(),
                        display: b.into(),
                        meta: "builtin".into(),
                        replace_chars,
                    })
                    .collect();
            }
            "unalias" => {
                return cfg
                    .aliases
                    .keys()
                    .filter(|k| k.to_ascii_lowercase().starts_with(&low))
                    .map(|k| CompletionItem {
                        insert_text: k.clone(),
                        display: k.clone(),
                        meta: "alias".into(),
                        replace_chars,
                    })
                    .collect();
            }
            "z" => {
                let terms: Vec<String> = if at_new_arg { vec![] } else { vec![cur_word.into()] };
                return cfg
                    .rank_directories(&terms)
                    .into_iter()
                    .take(12)
                    .map(|(dir, score)| {
                        let insert = if dir.contains(' ') { format!("\"{}\"", dir) } else { dir.clone() };
                        CompletionItem {
                            insert_text: insert,
                            display: dir,
                            meta: format!("z ({:.0})", score),
                            replace_chars,
                        }
                    })
                    .collect();
            }
            "cd" => return complete_paths(cur_word, true, replace_chars),
            "git" => {
                if (tokens.len() == 1 && at_new_arg) || (tokens.len() == 2 && !at_new_arg) {
                    return GIT_SUBCOMMANDS
                        .iter()
                        .filter(|s| s.starts_with(&low))
                        .map(|s| CompletionItem {
                            insert_text: (*s).into(),
                            display: (*s).into(),
                            meta: "git".into(),
                            replace_chars,
                        })
                        .collect();
                }
                if tokens.len() >= 2 && GIT_BRANCH_VERBS.contains(&tokens[1]) {
                    let branches = complete_git_branches(cur_word, replace_chars);
                    if !branches.is_empty() {
                        return branches;
                    }
                }
            }
            _ => {}
        }

        complete_paths(cur_word, false, replace_chars)
    }

    fn complete_commands(
        &mut self,
        cfg: &SokhoConfig,
        env: &BTreeMap<String, String>,
        word: &str,
    ) -> Vec<CompletionItem> {
        let replace_chars = word.chars().count();
        if word.contains('/') || word.contains('\\') || word.contains(':') {
            return complete_paths(word, false, replace_chars);
        }

        let low = word.to_ascii_lowercase();
        let mut out = Vec::new();

        for (name, target) in &cfg.aliases {
            if name.to_ascii_lowercase().starts_with(&low) {
                out.push(CompletionItem {
                    insert_text: name.clone(),
                    display: name.clone(),
                    meta: format!("alias → {}", target),
                    replace_chars,
                });
            }
        }

        let mut builtins: Vec<&str> = BUILTIN_NAMES.to_vec();
        builtins.sort();
        for b in builtins {
            if b.starts_with(&low) {
                out.push(CompletionItem {
                    insert_text: b.into(),
                    display: b.into(),
                    meta: "builtin".into(),
                    replace_chars,
                });
            }
        }

        for (stem, ext) in self.path_executables(env) {
            if stem.to_ascii_lowercase().starts_with(&low) {
                out.push(CompletionItem {
                    insert_text: stem.clone(),
                    display: stem.clone(),
                    meta: ext.clone(),
                    replace_chars,
                });
            }
        }

        if let Some((verb, _)) = word.split_once('-') {
            if POWERSHELL_VERBS.contains(&verb.to_ascii_lowercase().as_str()) {
                let cap = format!("{}{}", verb[..1].to_ascii_uppercase(), &verb[1..].to_ascii_lowercase());
                for noun in ["Process", "Service", "Item", "ChildItem", "Location"] {
                    let cand = format!("{}-{}", cap, noun);
                    if cand.to_ascii_lowercase().starts_with(&low) {
                        out.push(CompletionItem {
                            insert_text: cand.clone(),
                            display: cand,
                            meta: "powershell".into(),
                            replace_chars,
                        });
                    }
                }
            }
        }

        out
    }
}

fn complete_git_branches(word: &str, replace_chars: usize) -> Vec<CompletionItem> {
    let Ok(output) = Command::new("git")
        .args(["branch", "--format=%(refname:short)"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let low = word.to_ascii_lowercase();
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|b| !b.is_empty() && b.to_ascii_lowercase().starts_with(&low))
        .map(|b| CompletionItem {
            insert_text: b.into(),
            display: b.into(),
            meta: "branch".into(),
            replace_chars,
        })
        .collect()
}

fn complete_paths(prefix: &str, dirs_only: bool, replace_chars: usize) -> Vec<CompletionItem> {
    let clean = prefix.trim_matches('"').trim_matches('\'');
    let expanded = if clean == "~" {
        home_dir().to_string_lossy().to_string()
    } else if let Some(rest) = clean.strip_prefix("~/").or_else(|| clean.strip_prefix("~\\")) {
        home_dir().join(rest).to_string_lossy().to_string()
    } else {
        clean.to_string()
    };

    let (base_dir, typed_parent, name_prefix): (std::path::PathBuf, String, String) =
        if clean.is_empty() || clean == "." {
            (std::env::current_dir().unwrap_or_else(|_| ".".into()), String::new(), String::new())
        } else if clean.ends_with('/') || clean.ends_with('\\') {
            (expanded.into(), clean.to_string(), String::new())
        } else {
            let p = Path::new(&expanded);
            let parent = match p.parent() {
                Some(par) if !par.as_os_str().is_empty() => par.to_path_buf(),
                _ => std::env::current_dir().unwrap_or_else(|_| ".".into()),
            };
            let sep = if clean.contains('\\') { '\\' } else { '/' };
            let typed_par = clean
                .rsplit_once(sep)
                .map(|(head, _)| format!("{}{}", head, sep))
                .unwrap_or_default();
            let fname = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            (parent, typed_par, fname)
        };

    let Ok(rd) = fs::read_dir(&base_dir) else {
        return Vec::new();
    };
    let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    entries.sort_by(|a, b| {
        b.is_dir().cmp(&a.is_dir()).then_with(|| {
            a.file_name()
                .map(|s| s.to_string_lossy().to_ascii_lowercase())
                .cmp(&b.file_name().map(|s| s.to_string_lossy().to_ascii_lowercase()))
        })
    });

    let low_pref = name_prefix.to_ascii_lowercase();
    let mut items = Vec::new();
    for entry in entries {
        let is_dir = entry.is_dir();
        if dirs_only && !is_dir {
            continue;
        }
        let name = entry.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        if !low_pref.is_empty() && !name.to_ascii_lowercase().starts_with(&low_pref) {
            continue;
        }
        let suffix = if is_dir { "\\" } else { "" };
        let mut candidate = format!("{}{}{}", typed_parent, name, suffix);
        if candidate.contains(' ') {
            candidate = format!("\"{}\"", candidate);
        }
        let (glyph, _) = get_path_icon(&entry);
        items.push(CompletionItem {
            insert_text: candidate,
            display: format!("{} {}{}", glyph, name, suffix),
            meta: if is_dir { "dir".into() } else { "file".into() },
            replace_chars,
        });
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completes_builtins_themes_and_git() {
        let tmp = std::env::temp_dir().join(format!("sokho_comp_test_{}", std::process::id()));
        let cfg = SokhoConfig::load(Some(tmp.clone()));
        let env = BTreeMap::new();
        let mut comp = SokhoCompleter::new();

        let cmds: Vec<String> = comp.complete(&cfg, &env, "sys").into_iter().map(|c| c.insert_text).collect();
        assert!(cmds.contains(&"sysinfo".to_string()));

        let themes: Vec<String> = comp.complete(&cfg, &env, "theme cat").into_iter().map(|c| c.insert_text).collect();
        assert!(themes.contains(&"catppuccin-mocha".to_string()));

        let git_subs: Vec<String> = comp.complete(&cfg, &env, "git sta").into_iter().map(|c| c.insert_text).collect();
        assert!(git_subs.contains(&"status".to_string()));

        let _ = fs::remove_dir_all(&tmp);
    }
}
