//! Sokho Shell — Personal custom terminal shell written in Rust.

mod builtins;
mod completer;
mod config;
mod executor;
mod git_info;
mod icons;
mod line_editor;
mod parser;
mod prompt;
mod theme;
mod win32;

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use builtins::{APP_NAME, VERSION};
use config::SokhoConfig;
use executor::ShellExecutor;
use line_editor::{LineEditor, ReadResult};
use prompt::{print_banner, shorten_path};
use win32::{configure_console, install_ctrl_c_guard};

fn set_terminal_title(cwd: &std::path::Path) {
    let title = format!("\x1b]0;{} — {}\x07", APP_NAME, shorten_path(cwd));
    let mut out = io::stdout().lock();
    let _ = out.write_all(title.as_bytes());
    let _ = out.flush();
}

fn print_usage() {
    println!(
        "{} v{}\n\nUsage:\n  sokho [OPTIONS]\n\nOptions:\n  -c, --command <CMD>   Execute a command string and exit\n      --no-banner       Hide startup banner in interactive mode\n  -v, --version         Print version information\n  -h, --help            Print help",
        APP_NAME, VERSION
    );
}

fn main() -> ExitCode {
    configure_console();
    install_ctrl_c_guard();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut command_arg: Option<String> = None;
    let mut show_banner = true;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "-v" | "--version" => {
                println!("{} {}", APP_NAME, VERSION);
                return ExitCode::SUCCESS;
            }
            "-h" | "--help" => {
                print_usage();
                return ExitCode::SUCCESS;
            }
            "--no-banner" => {
                show_banner = false;
                i += 1;
            }
            "-c" | "--command" => {
                if i + 1 >= args.len() {
                    eprintln!("sokho: option '{}' requires a command argument", args[i]);
                    return ExitCode::from(2);
                }
                command_arg = Some(args[i + 1].clone());
                i += 2;
            }
            other => {
                eprintln!("sokho: unknown option '{}'", other);
                return ExitCode::from(2);
            }
        }
    }

    let mut config = SokhoConfig::load(None);
    if let Some(cmd) = command_arg {
        let mut executor = ShellExecutor::new(config);
        let code = executor.execute_line(&cmd);
        return ExitCode::from((code & 0xFF) as u8);
    }

    if let Ok(cwd) = std::env::current_dir() {
        config.record_visit(&cwd);
    }
    if show_banner {
        print_banner(&config);
    }

    let mut executor = ShellExecutor::new(config);
    let mut editor = LineEditor::new();

    while !executor.should_exit {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        set_terminal_title(&cwd);

        match editor.read_line(
            &executor.config,
            &executor.env,
            executor.last_exit,
            executor.last_duration_ms,
        ) {
            Ok(ReadResult::Line(line)) => {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    executor.config.append_history(trimmed);
                    executor.execute_line(trimmed);
                }
            }
            Ok(ReadResult::GoParent) => {
                executor.execute_line("cd ..");
            }
            Ok(ReadResult::Eof) => break,
            Err(err) => {
                eprintln!("sokho: console input error: {}", err);
                break;
            }
        }
    }

    ExitCode::from((executor.exit_code & 0xFF) as u8)
}
