use std::env;

pub const CODENAME: &str = "CYBER CORE";

const RESET: &str = "\x1b[0m";
const CYAN: &str = "\x1b[96m";
const PURPLE: &str = "\x1b[95m";
const WHITE: &str = "\x1b[97m";
const GRAY: &str = "\x1b[90m";
const GREEN: &str = "\x1b[92m";

pub fn banner() {
    print!("\x1b[2J\x1b[H");

    println!("\x1b[96m");
    println!("  ███████╗ ██████╗ ██╗  ██╗ ██████╗");
    println!("  ██╔════╝██╔═══██╗██║ ██╔╝██╔═══██╗");
    println!("  ███████╗██║   ██║█████╔╝ ██║   ██║");
    println!("  ╚════██║██║   ██║██╔═██╗ ██║   ██║");
    println!("  ███████║╚██████╔╝██║  ██╗╚██████╔╝");
    println!("  ╚══════╝ ╚═════╝ ╚═╝  ╚═╝ ╚═════╝");
    println!("\x1b[0m");

    println!("  {PURPLE}S O K H O   S H E L L{RESET}");
    println!("  {WHITE}CUSTOM WINDOWS ENVIRONMENT{RESET}");
    println!(
        "  {GRAY}VERSION {}  |  CODENAME: {CODENAME}{RESET}",
        env!("CARGO_PKG_VERSION")
    );
    println!();
    println!("  {GREEN}[ ONLINE ]{RESET} SOKHO Core initialized");
    println!("  {GREEN}[ READY  ]{RESET} Command engine operational");
    println!("  {CYAN}[ SYSTEM ]{RESET} Windows environment detected");
    println!();
}

pub fn prompt_header() {
    let username = env::var("USERNAME")
        .unwrap_or_else(|_| "user".to_string());

    let current_dir = env::current_dir()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "?".to_string());

    println!(
        "{PURPLE}{username}{RESET}@{CYAN}SOKHO{RESET} {GRAY}{current_dir}{RESET}"
    );
}

/// Plain prompt. Colors are added by `SokhoHelper::highlight_prompt`:
/// rustyline on Windows measures the prompt width *including* ANSI escape
/// codes, so color must not live in the prompt string itself.
pub fn prompt() -> String {
    "❯ ".to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn prompt_is_plain_text() {
        let prompt = super::prompt();
        assert!(!prompt.contains('\x1b'));
        assert!(!prompt.contains('\x01'));
        assert!(!prompt.contains('\x02'));
    }
}
