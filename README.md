<div align="center">

# 🐚 Sokho Shell

**A tiny, fast, from-scratch shell written in Rust.**

[![Rust](https://img.shields.io/badge/Rust-2024-ed6b3a?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-4c8eda)](#-build--run)
[![Version](https://img.shields.io/badge/version-0.3.0-2ea043)](#)
[![Lines](https://img.shields.io/badge/dependencies-2-8957e5)](#)

[English](README.md) · [فارسی](README.fa.md)

</div>

---

**Sokho Shell** is a hand-written interactive shell — no `bash`, no `sh`, no runtime magic.
It parses input itself, ships its own builtins, keeps persistent history, does tab completion,
and falls back to the system for external programs. Small enough to read in one sitting,
solid enough to use every day.

## ✨ Features

| | Feature | Description |
|---|---|---|
| 🧠 | **Own parser** | Quotes, escapes and whitespace handling — no `sh -c` shortcuts |
| ⚡ | **14 builtins** | `cd`, `dir`, `cat`, `echo`, `env`, `set`, `history`, … |
| 🎨 | **Colored UI** | ASCII banner, styled prompt, clean error messages |
| 📜 | **Persistent history** | Saved to disk, browsable with `history [n]` |
| ⇥ | **Tab completion** | Command + path completion powered by `rustyline` |
| 🏠 | **Tilde expansion** | `~`, `cd -`, quoted paths, `-a` flags |
| 🔌 | **External commands** | Anything not built in is handed to the OS |
| 📦 | **2 dependencies** | Only `rustyline` and `dirs` |

## 🚀 Build & Run

```bash
git clone https://github.com/<you>/sokho-shell.git
cd sokho-shell

cargo run --release        # or: cargo build --release
```

The binary lands in `target/release/sokho-shell` (`sokho-shell.exe` on Windows).

## 🧰 Builtins

| Command | Aliases | Usage |
|---|---|---|
| `help` | `?` | `help` — list every command |
| `clear` | `cls` | `clear` — clear the screen |
| `pwd` | | `pwd` — print working directory |
| `cd` | `chdir` | `cd [path]` — supports `~` and `cd -` |
| `dir` | `ls` | `dir [-a] [path]` — list directory contents |
| `cat` | `type` | `cat <file>...` — print files |
| `echo` | | `echo [-n] [-e] [text]` — `-e` enables `\n`, `\t`, `\\` |
| `whoami` | | `whoami` — current user |
| `env` | | `env [filter]` — list environment variables |
| `set` | | `set [NAME=VALUE]` — set variables |
| `unset` | | `unset <NAME>` — remove variables |
| `history` | | `history [n]` — show last *n* entries |
| `ver` | | `ver` — version info |
| `exit` | | `exit [code]` — leave the shell |

## 🗂 Project layout

```
sokho-shell/
├── src/
│   ├── main.rs        # REPL loop
│   ├── parser.rs      # tokenizer: quotes, escapes, splitting
│   ├── commands.rs    # builtins + help table
│   ├── completion.rs  # rustyline editor & completer
│   ├── history.rs     # load/save history
│   ├── expand.rs      # ~ and variable expansion
│   ├── executor.rs    # external process execution
│   └── terminal.rs    # banner, prompt, colors
└── Cargo.toml
```

## 🗺 Roadmap

- [ ] Pipes (`|`) and redirection (`>`, `>>`)
- [ ] Aliases and startup config file
- [ ] Glob expansion (`*.rs`)
- [ ] Command substitution (`$(...)`)
- [ ] Tab-completion for builtin flags

## 📄 License

No license file yet — add one (MIT/Apache-2.0 are good defaults) before publishing.
