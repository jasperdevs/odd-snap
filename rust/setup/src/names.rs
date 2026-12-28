//! Every name and place that is not the same for each program. Tests use a program that does not exist.

use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Names {
    /// Also the folder with the settings, the shortcut and the entry for starting with Windows.
    pub title: String,
    /// The name of the update package. The installed copy is in a folder with this name in local app data.
    pub package: String,
    /// Update.exe, the shortcuts and the startup entry all start this file, so it never gets another name.
    pub program: String,
    pub publisher: String,
    /// Names it had before. Their settings count as its own.
    pub older: Vec<String>,
    pub description: String,
    pub website: String,
    /// Only one copy runs. Installed, portable and Store copies share this, also with the C# version.
    pub lock: String,
    /// The user is added to it.
    pub pipe: String,
    /// In the manifest of the Store copy.
    pub startup_task: String,
}

impl Names {
    /// The same as in every version since 0.10. An update from there relies on them.
    pub fn oddsnap() -> Self {
        let text = str::to_owned;
        Self {
            title: text("OddSnap"),
            package: text("JasperDevs.OddSnap"),
            program: text("OddSnap.exe"),
            publisher: text("jasperdevs"),
            older: vec![text("Yoink")],
            description: text("OddSnap screenshot tool"),
            website: text("https://github.com/jasperdevs/odd-snap"),
            lock: text("OddSnapScreenshotTool_SingleInstance"),
            pipe: text("OddSnapScreenshotTool_Activation_"),
            startup_task: text("OddSnapStartup"),
        }
    }

    pub fn releases(&self) -> String {
        format!("{}/releases", self.website)
    }
}

/// The folders of the user, which Windows can have anywhere.
#[derive(Clone, Debug)]
pub struct Folders {
    /// `%APPDATA%`
    pub app_data: PathBuf,
    /// `%LOCALAPPDATA%`
    pub local_app_data: PathBuf,
    pub pictures: PathBuf,
}
