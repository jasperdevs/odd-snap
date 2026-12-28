//! The graphics card option. It still needs the rembg program, which gets a Python environment of its own. On
//! processors that ONNX Runtime does not come for, the processor option needs that too.

use crate::maker::Maker;
use crate::models::{is_whole, Places};
use crate::picture::{copied, png, read};
use crate::python::{self, python_in};
use crate::settings::{Engine, RunsOn};
use crate::{Error, Result, Temporary};
use oddsnap_core::image::Image;
use oddsnap_uploads::Stop;
use std::fs;
use std::path::PathBuf;

/// Changes when what is installed changes.
const LAYOUT: u32 = 4;
const TOOLS: [&str; 3] = ["pip==26.1", "setuptools==82.0.1", "wheel==0.47.0"];
const PACKAGES: [&str; 3] = ["rembg==2.0.75", "numpy==2.4.4", "pillow==12.2.0"];

const GET_MODEL: &str = r#"import sys
from rembg import new_session

model_name = sys.argv[1]
new_session(model_name)
print("ok")"#;

const CUT: &str = r#"import sys
from rembg import remove, new_session

input_path = sys.argv[1]
output_path = sys.argv[2]
model_name = sys.argv[3]

with open(input_path, "rb") as f:
    input_data = f.read()

session = new_session(model_name)
output_data = remove(input_data, session=session)

with open(output_path, "wb") as f:
    f.write(output_data)"#;

impl RunsOn {
    /// Whether OddSnap runs the model itself. Then there is nothing to install.
    pub fn is_inside(self) -> bool {
        self == Self::Cpu && cfg!(any(target_arch = "x86_64", target_arch = "aarch64"))
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::Gpu => "GPU uses rembg's CUDA backend when available and falls back to CPU otherwise.",
            Self::Cpu if self.is_inside() => "OddSnap runs the model itself. Nothing else has to be installed.",
            Self::Cpu => "CPU uses the local rembg package and downloads models automatically.",
        }
    }

    pub fn setup_name(self) -> &'static str {
        match self {
            Self::Gpu => "rembg runtime",
            Self::Cpu => "rembg",
        }
    }
}

impl Places {
    fn runtimes(&self) -> PathBuf {
        self.rembg().join("runtime")
    }

    fn runtime(&self, runs_on: RunsOn) -> PathBuf {
        self.runtimes().join(if runs_on == RunsOn::Gpu { "gpu" } else { "cpu" })
    }

    fn runtime_mark(&self, runs_on: RunsOn) -> PathBuf {
        self.runtime(runs_on).join(".oddsnap-runtime-version")
    }

    /// Whether the Python part is there, also from before OddSnap ran models itself.
    pub fn has_runtime(&self, runs_on: RunsOn) -> bool {
        python_in(&self.runtime(runs_on)).is_file()
    }

    /// Whether a model can run now. The model itself is another matter.
    pub fn is_ready(&self, runs_on: RunsOn) -> bool {
        let is_current = || fs::read_to_string(self.runtime_mark(runs_on)).is_ok_and(|mark| mark.trim().parse() == Ok(LAYOUT));
        runs_on.is_inside() || self.has_runtime(runs_on) && is_current()
    }

    /// False if something is left.
    pub fn remove_runtime(&self, runs_on: RunsOn) -> bool {
        let folder = self.runtime(runs_on);
        let removed = !folder.exists() || fs::remove_dir_all(&folder).is_ok();
        // Only works for an empty one, which is right.
        let _ = fs::remove_dir(self.runtimes());
        removed
    }
}

impl Maker<'_> {
    /// Installs what running a model needs. `progress` gets English texts, and some with parts filled in are translated.
    pub fn install_runtime(&self, runs_on: RunsOn, progress: &mut dyn FnMut(&str), stop: &Stop) -> Result<()> {
        if self.places.is_ready(runs_on) {
            return Ok(());
        }
        let mut found = python::find(self.programs, stop)?;
        if found.is_err() {
            progress("Installing Python...");
            python::install(self.programs, self.translate, progress, stop)?;
            found = python::find(self.programs, stop)?;
        }
        let python = found.map_err(Error::Other)?;

        progress("Creating isolated rembg runtime...");
        fs::create_dir_all(self.places.runtimes())?;
        self.places.remove_runtime(runs_on);
        progress("Creating isolated Python environment...");
        let folder = self.places.runtime(runs_on);
        python.run(self.programs, &["-m", "venv", &folder.to_string_lossy()], stop)?.or("Couldn't create the isolated Python environment.")?;

        progress("Installing rembg packages...");
        let install = |options: &[&str], packages: &[&str]| {
            self.python(runs_on, &[&["-m", "pip", "install", "--disable-pip-version-check"], options, packages].concat(), stop)
        };
        install(&[], &TOOLS)?.or("Couldn't prepare pip inside the isolated runtime.")?;
        let install = |runner: &str| install(&["--prefer-binary"], &[&PACKAGES[..], &[runner]].concat());
        let mut has_card = false;
        if runs_on == RunsOn::Gpu {
            progress("Installing rembg packages with CUDA support...");
            has_card = install("onnxruntime-gpu==1.25.1")?.code == 0;
            if !has_card {
                progress("CUDA package unavailable. Falling back to CPU runtime...");
            }
        }
        if !has_card {
            install("onnxruntime==1.25.1")?.or("Couldn't install the rembg runtime.")?;
        }
        fs::write(self.places.runtime_mark(runs_on), LAYOUT.to_string())?;
        if self.places.is_ready(runs_on) {
            Ok(())
        } else {
            Err(Error::new("The rembg runtime did not become ready after installation."))
        }
    }

    /// Downloads a model, and what running it needs. Returns its file.
    pub fn install_model(&self, engine: Engine, runs_on: RunsOn, progress: &mut dyn FnMut(&str), stop: &Stop) -> Result<PathBuf> {
        self.install_runtime(runs_on, progress, stop)?;
        if runs_on.is_inside() {
            self.runner(stop)?;
        }
        if let Some(model) = self.places.model(engine) {
            return Ok(model);
        }
        let path = self.places.new_model(engine);
        if path.exists() {
            // Only the start of one.
            let _ = fs::remove_file(&path);
        }
        progress(&(self.translate)("Preparing {0}...").replace("{0}", engine.label()));
        if runs_on.is_inside() {
            self.download_model(engine, progress, stop)?;
            return Ok(path);
        }
        self.python(runs_on, &["-c", GET_MODEL, engine.id()], stop)?.or("Couldn't prepare the sticker model.")?;
        if !is_whole(&path) {
            return Err(Error::new("The sticker model did not finish downloading."));
        }
        Ok(path)
    }

    /// Cuts the subject out with the rembg program.
    pub(crate) fn cut_outside(&self, picture: &Image, engine: Engine, runs_on: RunsOn, stop: &Stop) -> Result<Image> {
        self.install_runtime(runs_on, &mut |_| (), stop)?;
        let from = Temporary::picture(picture, "oddsnap_rembg")?;
        let mut name = from.0.clone().into_os_string();
        name.push(".out.png");
        let to = Temporary(name.into());
        let arguments = ["-c", CUT, &from.0.to_string_lossy(), &to.0.to_string_lossy(), engine.id()];
        self.python(runs_on, &arguments, stop)?.or("rembg failed to process the image.")?;
        if !to.0.exists() {
            return Err(Error::new("rembg did not produce an output image."));
        }
        Ok(copied(&read(&fs::read(&to.0)?)?))
    }

    fn python(&self, runs_on: RunsOn, arguments: &[&str], stop: &Stop) -> Result<crate::Ran> {
        let models = self.places.models();
        let variables = [("U2NET_HOME", &*models.to_string_lossy()), ("PYTHONUTF8", "1")];
        self.programs.run(&python_in(&self.places.runtime(runs_on)), arguments, &variables, stop)
    }
}

impl Temporary {
    /// A PNG file that nothing else has.
    pub(crate) fn picture(picture: &Image, name: &str) -> Result<Self> {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        let name = format!("{name}_{time:x}_{}_{}.png", std::process::id(), NUMBER.fetch_add(1, Ordering::Relaxed));
        let file = Self(std::env::temp_dir().join(name));
        fs::write(&file.0, png(picture)?)?;
        Ok(file)
    }
}
