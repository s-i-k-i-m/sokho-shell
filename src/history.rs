
use std::fs;
use std::path::PathBuf;

use crate::completion::SokhoEditor;

pub fn history_path() -> Option<PathBuf> {
    let mut path = dirs::data_local_dir()?;

    path.push("SokhoShell");
    path.push("history.txt");

    Some(path)
}

pub fn load(editor: &mut SokhoEditor) {
    if let Some(path) = history_path()
        && path.exists()
    {
        let _ = editor.load_history(&path);
    }
}

pub fn save(editor: &mut SokhoEditor) {
    if let Some(path) = history_path() {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }

        let _ = editor.save_history(&path);
    }
}
