use std::path::PathBuf;

/// Expand `~` and `~/...` (also `~\...` on Windows) into the user's home
/// directory. Environment variables are already expanded by the parser.
pub fn path(input: &str) -> PathBuf {
    if input == "~" {
        if let Some(home) = dirs::home_dir() {
            return home;
        }
        return PathBuf::from(input);
    }

    if let Some(rest) = input
        .strip_prefix("~/")
        .or_else(|| input.strip_prefix("~\\"))
        && let Some(home) = dirs::home_dir()
    {
        return home.join(rest);
    }

    PathBuf::from(input)
}
