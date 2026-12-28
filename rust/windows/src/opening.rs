//! Opens a capture with another program.

use oddsnap_desktop::open_with as system;
use oddsnap_pages::Value;
use oddsnap_pictures::office::open_with_ending;
use std::path::{Path, PathBuf};

pub enum Opened {
    /// With the program the user chose before. Its name, for "Opened {0}."
    With(String),
    /// The user chose one now: "Choose an app from Windows."
    Asked,
    Cancelled,
}

/// Opens a file with the program chosen for its kind, or asks for one. Then it waits for the user, and everything else goes
/// on, so nothing may be borrowed. `apps` is the setting "OpenWithApps".
/// A temporary file has to stay for a while: give it to `delete_later`.
pub fn open_with(path: &Path, apps: &Value) -> Result<Opened, String> {
    if !path.is_file() {
        return Err("The file to open is no longer on disk.".into());
    }
    let path = std::path::absolute(path).map_err(|error| error.to_string())?;
    if let Some(app) = chosen_app(apps, &path) {
        system::with(&path, &app)?;
        return Ok(Opened::With(name_of(&app, &path)));
    }
    system::choose(&path).map(|is_chosen| if is_chosen { Opened::Asked } else { Opened::Cancelled })
}

/// None when nothing was chosen for this kind of file, or the program is gone.
fn chosen_app(apps: &Value, path: &Path) -> Option<PathBuf> {
    let ending = open_with_ending(path.extension()?.to_str()?)?;
    let app = apps.as_object()?.iter().find(|(key, _)| open_with_ending(key) == Some(ending))?.1.as_str()?;
    // A program of macOS is a folder.
    Some(system::whole_path(app.trim().trim_matches('"'))).filter(|app| app.is_file() || cfg!(target_os = "macos") && app.is_dir())
}

fn name_of(app: &Path, path: &Path) -> String {
    let name = app.file_stem().unwrap_or_default().to_string_lossy();
    if name.trim().is_empty() {
        return path.extension().unwrap_or_default().to_string_lossy().to_uppercase();
    }
    name.into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_file_that_is_gone_starts_nothing() {
        let gone = std::env::temp_dir().join("not there").join("a.png");
        assert!(open_with(&gone, &json!({})).is_err_and(|why| why == "The file to open is no longer on disk."));
    }

    #[test]
    fn the_chosen_app_is_found() {
        let folder = std::env::temp_dir().join(format!("oddsnap-rust-opening-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let app = folder.join("My Editor.exe");
        std::fs::write(&app, "").unwrap();
        let apps = json!({ ".png": app, "mp4": format!("\"{}\"", app.display()), ".gif": folder.join("gone.exe"), ".bmp": 5 });
        let found = |name: &str| chosen_app(&apps, Path::new(name));
        assert_eq!((found("a.PNG"), found("a.mp4")), (Some(app.clone()), Some(app.clone())));
        for none in ["a.gif", "a.bmp", "a.jpg", "a.txt", "a"] {
            assert_eq!(found(none), None, "{none}");
        }
        assert_eq!(chosen_app(&Value::Null, Path::new("a.png")), None);
        assert_eq!(name_of(&app, Path::new("a.png")), "My Editor");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
