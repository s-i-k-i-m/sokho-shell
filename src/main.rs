mod commands;
mod completion;
mod executor;
mod expand;
mod history;
mod parser;
mod terminal;

use rustyline::error::ReadlineError;
use rustyline::history::{History, SearchDirection};

use commands::CommandResult;
use completion::{SokhoEditor, SokhoHelper};

fn main() {
    terminal::banner();

    let mut editor: SokhoEditor = match SokhoEditor::new() {
        Ok(editor) => editor,
        Err(error) => {
            eprintln!("Editor initialization failed: {error}");
            return;
        }
    };

    editor.set_helper(Some(SokhoHelper));

    history::load(&mut editor);

    let mut exit_code = 0;

    loop {
        terminal::prompt_header();

        let prompt = terminal::prompt();

        let input = match editor.readline(&prompt) {
            Ok(input) => input,

            Err(ReadlineError::Interrupted) => {
                println!("\n[ SOKHO ] Input interrupted");
                continue;
            }

            Err(ReadlineError::Eof) => {
                println!("\n[ SOKHO ] Session terminated");
                break;
            }

            Err(error) => {
                eprintln!("Input Error: {error}");
                break;
            }
        };

        let input = input.trim();

        if input.is_empty() {
            continue;
        }

        let _ = editor.add_history_entry(input);

        let args = match parser::parse(input) {
            Ok(args) => args,
            Err(error) => {
                eprintln!("[ PARSER ERROR ] {error}");
                continue;
            }
        };

        if args.is_empty() {
            continue;
        }

        if args[0].eq_ignore_ascii_case("history") {
            print_history(&editor, &args);
            continue;
        }

        match commands::execute(&args) {
            Some(CommandResult::Continue) => continue,

            Some(CommandResult::Exit(code)) => {
                exit_code = code;
                break;
            }

            None => {
                executor::execute_external(&args);
            }
        }
    }

    history::save(&mut editor);

    if exit_code != 0 {
        std::process::exit(exit_code);
    }
}

fn print_history(editor: &SokhoEditor, args: &[String]) {
    let limit = args.get(1).and_then(|value| value.parse::<usize>().ok());
    let total = editor.history().len();

    let start = match limit {
        Some(count) => total.saturating_sub(count),
        None => 0,
    };

    for index in start..total {
        if let Ok(Some(found)) = editor.history().get(index, SearchDirection::Forward) {
            println!("{:>5}  {}", index + 1, found.entry);
        }
    }
}
