//! Fast, timeout-bounded Git repository inspection for Sokho Shell prompts.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub struct GitStatus {
    pub branch: String,
    pub ahead: usize,
    pub behind: usize,
    pub staged: usize,
    pub modified: usize,
    pub untracked: usize,
    pub conflicts: usize,
}

impl GitStatus {
    pub fn is_dirty(&self) -> bool {
        (self.staged + self.modified + self.untracked + self.conflicts) > 0
    }
}

fn inside_git_tree(cwd: &Path) -> bool {
    let mut cur = Some(cwd);
    while let Some(dir) = cur {
        if dir.join(".git").exists() {
            return true;
        }
        cur = dir.parent();
    }
    false
}

pub fn get_git_status(cwd: &Path) -> Option<GitStatus> {
    if !inside_git_tree(cwd) {
        return None;
    }

    let mut child = Command::new("git")
        .args(["status", "--porcelain=v2", "--branch"])
        .current_dir(cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .ok()?;

    let deadline = Instant::now() + Duration::from_millis(350);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return None;
                }
                break;
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(_) => return None,
        }
    }

    let output = child.wait_with_output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);

    let mut branch = String::from("HEAD");
    let mut ahead = 0usize;
    let mut behind = 0usize;
    let mut staged = 0usize;
    let mut modified = 0usize;
    let mut untracked = 0usize;
    let mut conflicts = 0usize;

    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("# branch.head ") {
            let trimmed = rest.trim();
            branch = if trimmed == "(detached)" {
                "detached".to_string()
            } else {
                trimmed.to_string()
            };
        } else if let Some(rest) = line.strip_prefix("# branch.oid ") {
            if branch == "detached" {
                let oid = rest.trim();
                if oid != "(initial)" && oid.len() >= 7 {
                    branch = format!("@{}", &oid[..7]);
                }
            }
        } else if let Some(rest) = line.strip_prefix("# branch.ab ") {
            for part in rest.split_whitespace() {
                if let Some(n) = part.strip_prefix('+') {
                    ahead = n.parse().unwrap_or(0);
                } else if let Some(n) = part.strip_prefix('-') {
                    behind = n.parse().unwrap_or(0);
                }
            }
        } else if line.starts_with("? ") {
            untracked += 1;
        } else if line.starts_with("u ") {
            conflicts += 1;
        } else if line.starts_with("1 ") || line.starts_with("2 ") {
            if let Some(xy) = line.split(' ').nth(1) {
                let bytes = xy.as_bytes();
                if bytes.len() >= 2 {
                    if bytes[0] != b'.' {
                        staged += 1;
                    }
                    if bytes[1] != b'.' {
                        modified += 1;
                    }
                }
            }
        }
    }

    Some(GitStatus {
        branch,
        ahead,
        behind,
        staged,
        modified,
        untracked,
        conflicts,
    })
}
