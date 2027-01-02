//! The `StickerUploadSettings` of the settings file. Names and usual values are those of the C# app.

use serde_json::{json, Value};

/// The fields that the settings file keeps encrypted. They have to be readable before `Settings::from_json`.
pub const SECRETS: [&str; 2] = ["RemoveBgApiKey", "PhotoroomApiKey"];

/// In the order of the settings file, like the two below.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    None,
    RemoveBg,
    Photoroom,
    Local,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    BriaRmbg,
    U2Netp,
    U2Net,
    BiRefNetLite,
    IsNet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunsOn {
    Cpu,
    Gpu,
}

/// Can't be printed, because it has keys.
#[derive(Clone, PartialEq, Eq)]
pub struct Settings {
    pub provider: Provider,
    pub remove_bg_key: String,
    pub photoroom_key: String,
    /// What older versions had for both. It follows the one in use.
    pub engine: Engine,
    pub cpu_engine: Engine,
    pub gpu_engine: Engine,
    pub runs_on: RunsOn,
    pub shadow: bool,
    pub outline: bool,
}

impl Provider {
    pub const ALL: [Self; 4] = [Self::None, Self::RemoveBg, Self::Photoroom, Self::Local];

    pub fn name(self) -> &'static str {
        match self {
            Self::None => "",
            Self::RemoveBg => "Remove.bg",
            Self::Photoroom => "Photoroom",
            Self::Local => "Local",
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: Provider::Local,
            remove_bg_key: String::new(),
            photoroom_key: String::new(),
            engine: Engine::U2Netp,
            cpu_engine: Engine::U2Netp,
            gpu_engine: Engine::BiRefNetLite,
            runs_on: RunsOn::Cpu,
            shadow: false,
            outline: false,
        }
    }
}

impl Settings {
    /// What is missing or wrong gets its usual value, so one bad field doesn't lose the others.
    pub fn from_json(all: &Value) -> Self {
        fn choice<T: Copy>(value: &Value, choices: &[T]) -> Option<T> {
            choices.get(usize::try_from(value.as_i64()?).ok()?).copied()
        }
        let usual = Self::default();
        let engine = |name: &str| choice(&all[name], &Engine::ALL);
        let text = |name: &str| all[name].as_str().unwrap_or_default().to_owned();
        let mut settings = Self {
            provider: choice(&all["Provider"], &Provider::ALL).unwrap_or(usual.provider),
            remove_bg_key: text("RemoveBgApiKey"),
            photoroom_key: text("PhotoroomApiKey"),
            engine: engine("LocalEngine").unwrap_or(usual.engine),
            cpu_engine: engine("LocalCpuEngine").unwrap_or(usual.cpu_engine),
            gpu_engine: engine("LocalGpuEngine").unwrap_or(usual.gpu_engine),
            runs_on: choice(&all["LocalExecutionProvider"], &[RunsOn::Cpu, RunsOn::Gpu]).unwrap_or(usual.runs_on),
            shadow: all["AddShadow"].as_bool().unwrap_or(false),
            outline: all["AddStroke"].as_bool().unwrap_or(false),
        };
        // Older versions had only one engine, and no way to choose none.
        if let (None, None, Some(only)) = (all.get("LocalCpuEngine"), all.get("LocalGpuEngine"), engine("LocalEngine")) {
            settings.cpu_engine = if only == Engine::BiRefNetLite { Engine::U2Netp } else { only };
            if settings.provider == Provider::None {
                settings.provider = Provider::Local;
            }
        }
        settings
    }

    pub fn to_json(&self) -> Value {
        json!({
            "Provider": self.provider as i32,
            "RemoveBgApiKey": self.remove_bg_key,
            "PhotoroomApiKey": self.photoroom_key,
            "LocalEngine": self.engine as i32,
            "LocalCpuEngine": self.cpu_engine as i32,
            "LocalGpuEngine": self.gpu_engine as i32,
            "LocalExecutionProvider": self.runs_on as i32,
            "AddShadow": self.shadow,
            "AddStroke": self.outline,
        })
    }

    pub fn active_engine(&self) -> Engine {
        match self.runs_on {
            RunsOn::Cpu => self.cpu_engine,
            RunsOn::Gpu => self.gpu_engine,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_and_bad_ones_become_the_usual() {
        let all = json!({
            "Provider": 1, "RemoveBgApiKey": "one", "PhotoroomApiKey": "two", "LocalEngine": 4, "LocalCpuEngine": 4,
            "LocalGpuEngine": 0, "LocalExecutionProvider": 1, "AddShadow": true, "AddStroke": true,
        });
        assert_eq!(Settings::from_json(&all).to_json(), all);
        let bad = json!({ "Provider": 9, "RemoveBgApiKey": null, "LocalCpuEngine": "x", "LocalGpuEngine": -1, "AddShadow": 3 });
        assert!(Settings::from_json(&bad) == Settings::default());
        assert!(Settings::from_json(&Value::Null) == Settings::default());
    }

    #[test]
    fn one_old_engine_becomes_two() {
        let read = |all: Value| {
            let settings = Settings::from_json(&all);
            (settings.provider, settings.engine, settings.cpu_engine, settings.gpu_engine)
        };
        let (bi, is) = (Engine::BiRefNetLite, Engine::IsNet);
        assert_eq!(read(json!({ "Provider": 0, "LocalEngine": 3 })), (Provider::Local, bi, Engine::U2Netp, bi));
        assert_eq!(read(json!({ "Provider": 1, "LocalEngine": 4 })), (Provider::RemoveBg, is, is, bi));
        assert_eq!(read(json!({ "Provider": 0, "LocalEngine": 4, "LocalCpuEngine": 0 })), (Provider::None, is, Engine::BriaRmbg, bi));
    }
}
