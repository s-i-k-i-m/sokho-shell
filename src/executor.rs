
use std::process::Command;

pub fn execute_external(args: &[String]) {
    if args.is_empty() {
        return;
    }

    let program = &args[0];
    let arguments = &args[1..];

    let result = Command::new(program)
        .args(arguments)
        .status();

    match result {
        Ok(status) => {
            if !status.success() {
                eprintln!(
                    "[ SOKHO ] Process exited with code: {:?}",
                    status.code()
                );
            }
        }

        Err(error) => {
            eprintln!(
                "[ ERROR ] Cannot execute '{}': {}",
                program,
                error
            );
        }
    }
}
