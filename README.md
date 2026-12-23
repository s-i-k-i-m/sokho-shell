[English](README.md) · [فارسی](README.fa.md)

# Sokho Shell (v1.1.0)

A personal custom Windows terminal shell written in **Rust** with zero external crate dependencies (`std` + direct Win32 Console/System FFI), compiling to a single native binary (`sokho.exe`).

## Launch

- **Windows Terminal:** Open Windows Terminal — **Sokho Shell** is registered as the default profile running `target\release\sokho.exe` with the **Catppuccin Mocha** color scheme, `MesloLGS Nerd Font`, and acrylic transparency.
- **Standalone Launcher:** Run `SokhoTerminal.cmd` to open Windows Terminal directly into **Sokho Shell**, or run `target\release\sokho.exe` / `sokho.cmd` in any console.
- **From Windows PowerShell:** Type `sokho` (configured in your PowerShell profile).
- **Non-interactive CLI:** `target\release\sokho.exe -c "<command>"`

## Key Features

- **Prompts & Themes:** Switch live between `catppuccin-mocha`, `tokyo-night`, `dracula`, and `gruvbox-dark`, plus `powerline` (two-line Nerd Font pills + right status/timer/clock) or `minimal` prompt via `theme`.
- **Interactive Win32 Line Editor (`src/line_editor.rs`):** Live command/argument syntax highlighting (`highlight_line`), Fish-style ghost history autosuggestions (`→` / `End` to accept), `Ctrl+R` incremental reverse history search, `Tab` / `Shift+Tab` completion menu, `Ctrl+L` clear, `Alt+Up` parent directory, `Ctrl+Left`/`Ctrl+Right` word jump, and `Ctrl+W`/`Ctrl+U`/`Ctrl+K`.
- **Built-in Suite (`src/builtins.rs`):** `ls` / `ll` / `la`, `tree`, `cat` / `type` (code highlighting + `-n`), `head`, `tail`, `grep`, `find` (filesystem search or Windows-style piped filtering), `cd` / `..` / `...` / `z` (frecency jumping), `mkcd`, `mkdir`, `touch`, `cp`, `mv`, `rm` (plus `copy`/`del`/`ren`/`md`/`rd`), `which`, `env` / `export` / `unset`, `alias` / `unalias`, `activate` / `deactivate` (Python venv & `conda activate`), `source` / `.` (`.env` and `.sokho` scripts), `refresh-env`, `history`, `theme`, `sysinfo` (`neofetch`), `ps`, `reload`, `clear`, `help`, `exit`.
- **Execution Engine (`src/executor.rs`):** Native pipelines (`|`), redirections (`>`, `>>`, `<`, `2>`, `2>>`, `2>&1`), logical chaining (`&&`, `||`, `;`), inline env prefixes (`RUST_BACKTRACE=1 cargo test`, `GOOS=linux go build`), command substitution (`$(...)`), variable expansion (`$VAR`, `${VAR}`, `$env:VAR`, `%VAR%`, `$?`, `$PWD`), globs, `PATHEXT` & extensionless relative binary resolution (`./app`), direct `.py`/`.sh`/`.ps1` execution, auto-`cd`, and automatic PowerShell cmdlet (`Verb-Noun`) delegation.

## Build & Test

```powershell
cargo test
cargo build --release
```
