//! The sticker models: what they are called, and where their files are. The places are those of the C# app, so a model
//! that someone already has is used.

use crate::cut::Recipe;
use crate::settings::Engine;
use std::path::{Path, PathBuf};

/// A smaller file is only the start of one.
const SMALLEST: u64 = 1024 * 1024;

const PHOTO_MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const PHOTO_SPREAD: [f32; 3] = [0.229, 0.224, 0.225];

impl Engine {
    pub const ALL: [Self; 5] = [Self::BriaRmbg, Self::U2Netp, Self::U2Net, Self::BiRefNetLite, Self::IsNet];

    pub fn label(self) -> &'static str {
        match self {
            Self::BriaRmbg => "BRIA RMBG (Recommended, Best quality)",
            Self::U2Netp => "U2Netp (Fastest, Lowest quality)",
            Self::U2Net => "U2Net (Older, Middle quality)",
            Self::BiRefNetLite => "BiRefNet Lite (High quality)",
            Self::IsNet => "ISNet General Use (Balanced)",
        }
    }

    pub fn project_url(self) -> &'static str {
        match self {
            Self::BriaRmbg => "https://huggingface.co/briaai/RMBG-2.0",
            Self::U2Netp | Self::U2Net => "https://github.com/xuebinqin/U-2-Net",
            Self::BiRefNetLite => "https://github.com/ZhengPeng7/BiRefNet",
            Self::IsNet => "https://github.com/xuebinqin/DIS",
        }
    }

    /// What rembg calls it. Its file has the same name.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::BriaRmbg => "bria-rmbg",
            Self::U2Netp => "u2netp",
            Self::U2Net => "u2net",
            Self::BiRefNetLite => "birefnet-general-lite",
            Self::IsNet => "isnet-general-use",
        }
    }

    pub(crate) fn url(self) -> String {
        let file = match self {
            Self::BriaRmbg => "bria-rmbg-2.0",
            Self::BiRefNetLite => "BiRefNet-general-bb_swin_v1_tiny-epoch_232",
            other => other.id(),
        };
        format!("https://github.com/danielgatis/rembg/releases/download/v0.0.0/{file}.onnx")
    }

    /// Not known for BRIA.
    pub(crate) fn md5(self) -> Option<&'static str> {
        match self {
            Self::BriaRmbg => None,
            Self::U2Netp => Some("8e83ca70e441ab06c318d82300c84806"),
            Self::U2Net => Some("60024c5c889badc19c04ad937298a77b"),
            Self::BiRefNetLite => Some("4fab47adc4ff364be1713e97b7e66334"),
            Self::IsNet => Some("fc16ebd8b0c10d971d3513d564d01e29"),
        }
    }

    pub(crate) fn recipe(self) -> Recipe {
        let photo = |size, squash| Recipe { size, mean: PHOTO_MEAN, spread: PHOTO_SPREAD, squash };
        match self {
            Self::U2Netp | Self::U2Net => photo(320, false),
            Self::BriaRmbg => photo(1024, false),
            Self::BiRefNetLite => photo(1024, true),
            Self::IsNet => Recipe { size: 1024, mean: [0.5; 3], spread: [1.0; 3], squash: false },
        }
    }
}

/// Where files are.
#[derive(Clone, Debug)]
pub struct Places {
    /// The folder of OddSnap with the settings.
    pub data: PathBuf,
    /// The folder of the user. The rembg program keeps its models there.
    pub home: PathBuf,
    /// The folder OddSnap runs from.
    pub app: PathBuf,
}

impl Places {
    pub(crate) fn rembg(&self) -> PathBuf {
        self.data.join("rembg")
    }

    /// OddSnap's own folder for models.
    pub(crate) fn models(&self) -> PathBuf {
        self.rembg().join("models")
    }

    /// Where a model goes when it is downloaded.
    pub(crate) fn new_model(&self, engine: Engine) -> PathBuf {
        self.models().join(format!("{}.onnx", engine.id()))
    }

    fn model_folders(&self) -> [PathBuf; 2] {
        [self.models(), self.home.join(".u2net")]
    }

    fn model_files(&self, engine: Engine) -> [PathBuf; 2] {
        self.model_folders().map(|folder| folder.join(format!("{}.onnx", engine.id())))
    }

    /// The file of a model, if it was downloaded.
    pub fn model(&self, engine: Engine) -> Option<PathBuf> {
        self.model_files(engine).into_iter().find(|path| is_whole(path))
    }

    pub fn has_any_model(&self) -> bool {
        Engine::ALL.iter().any(|engine| self.model(*engine).is_some())
    }

    /// False if a file could not be deleted.
    pub fn remove_model(&self, engine: Engine) -> bool {
        self.model_files(engine).iter().all(|path| !path.exists() || std::fs::remove_file(path).is_ok())
    }

    pub fn remove_all_models(&self) -> bool {
        // Each is tried, also after one that could not be deleted.
        let left = Engine::ALL.iter().filter(|engine| !self.remove_model(**engine)).count();
        for folder in self.model_folders() {
            // Only works for an empty one, which is right.
            let _ = std::fs::remove_dir(folder);
        }
        left == 0
    }
}

pub(crate) fn is_whole(model: &Path) -> bool {
    std::fs::metadata(model).is_ok_and(|file| file.is_file() && file.len() >= SMALLEST)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;
    use std::fs;

    #[test]
    fn finds_and_removes_models_in_both_places() {
        let folder = Folder::new();
        let places = folder.places();
        let (own, old) = (places.data.join("rembg/models"), places.home.join(".u2net"));
        fs::create_dir_all(&own).unwrap();
        fs::create_dir_all(&old).unwrap();
        assert!(!places.has_any_model());
        fs::write(own.join("u2net.onnx"), b"only the start").unwrap();
        assert_eq!(places.model(Engine::U2Net), None);
        fs::write(old.join("u2net.onnx"), vec![0; 1 << 20]).unwrap();
        assert_eq!(places.model(Engine::U2Net), Some(old.join("u2net.onnx")));
        fs::write(own.join("birefnet-general-lite.onnx"), vec![0; 1 << 20]).unwrap();
        fs::write(old.join("other.txt"), b"").unwrap();
        assert!(places.has_any_model() && places.remove_all_models() && !places.has_any_model());
        assert!(!own.exists() && old.join("other.txt").exists());
    }
}
