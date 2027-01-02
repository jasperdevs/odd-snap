//! The two translators that work on this computer: installing and removing them, and asking them. All of it waits.
//! Folders, packages and marks are those of the C# app, so one that it installed is found.

use crate::python::{users_own, Environment, Installer};
use crate::scripts::{ARGOS, LOCAL, PREPARE_LOCAL};
use crate::worker::{script, Worker, IDLE};
use crate::{failed, lock, other, Computer, Error, Here, Ran, Result};
use oddsnap_uploads::Stop;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const LOCAL_MISSING: &str = "Open-source local translation is not installed. Install it in Settings -> OCR.";
pub const ARGOS_MISSING: &str = "Argos Translate is not installed. Install it in Settings -> OCR.";

/// Changes when what is installed changes.
const LOCAL_VERSION: &str = "m2m100-418m-ct2-v2";
const LOCAL_PACKAGES: [&str; 7] = [
    "ctranslate2==4.7.1", "transformers==5.5.4", "sentencepiece==0.2.1", "langid==1.1.6", "huggingface_hub==1.10.2", "numpy==2.4.4",
    "torch==2.11.0",
];
const SMALLEST_MODEL: u64 = 1024 * 1024;

const ARGOS_PACKAGE: &str = "argostranslate==1.11.0";
const ASK_ARGOS: &str = "import argostranslate, importlib.metadata as m; raise SystemExit(0 if m.version('argostranslate') == '1.11.0' else 1)";
/// How long to believe that Argos is not there.
const LONGEST_KNOWN: Duration = Duration::from_secs(10 * 60);

fn has(text: &str, part: &str) -> bool {
    text.to_lowercase().contains(&part.to_lowercase())
}

/// Python packages are missing or broken.
fn lacks_packages(ran: &Ran) -> bool {
    let text = failed(ran, "");
    has(&text, "No module named") || has(&text, "ImportError")
}

/// The error of a Python program in one sentence.
fn readable(text: &str) -> String {
    let text = text.replace('\r', "\n");
    if has(&text, "output directory") && has(&text, "exists") {
        return "Existing local translation files were incomplete. Retry install and OddSnap will rebuild them.".to_owned();
    }
    if has(&text, "No module named") {
        return "The local translation Python packages are missing or incomplete.".to_owned();
    }
    if has(&text, "Traceback") {
        let is_reason = |line: &&str| !line.is_empty() && ["file ", "traceback", "^"].iter().all(|start| !line.to_lowercase().starts_with(start));
        if let Some(reason) = text.lines().map(str::trim).rfind(is_reason) {
            return reason.to_owned();
        }
    }
    let line = text.split([' ', '\n']).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    if line.chars().count() <= 180 { line } else { line.chars().take(177).collect::<String>() + "..." }
}

pub struct Local {
    here: Arc<Here>,
    installer: Arc<Installer>,
    root: PathBuf,
    worker: Worker,
}

/// The one of the package, or the user's own Python where older versions put the packages.
fn command(computer: &dyn Computer, environment: &Path, packages: &[&str], arguments: &[&str]) -> crate::worker::Command {
    let environment = Environment(environment.to_owned());
    if environment.has(packages) { environment.command(arguments) } else { users_own(computer, arguments) }
}

impl Local {
    pub fn new(here: Arc<Here>, installer: Arc<Installer>, data: &Path) -> Self {
        let root = data.join("translate-local");
        let (folder, computer) = (root.clone(), here.computer.clone());
        let worker = Worker::new(here.programs.clone(), IDLE, move || {
            let (model, words) = (folder.join("m2m100_ct2"), folder.join("tokenizer"));
            command(&*computer, &folder.join("env"), &LOCAL_PACKAGES, &["-c", &script(LOCAL), &model.to_string_lossy(), &words.to_string_lossy()])
        });
        Self { here, installer, root, worker }
    }

    fn model(&self) -> PathBuf {
        self.root.join("m2m100_ct2")
    }

    fn words(&self) -> PathBuf {
        self.root.join("tokenizer")
    }

    fn mark(&self) -> PathBuf {
        self.root.join("runtime.version")
    }

    fn environment(&self) -> Environment {
        Environment(self.root.join("env"))
    }

    fn delete(&self, path: &Path) {
        let removed = if path.is_dir() { fs::remove_dir_all(path) } else if path.exists() { fs::remove_file(path) } else { Ok(()) };
        if let Err(error) = removed {
            self.here.warn("translation.local.cleanup", error.to_string());
        }
    }

    pub fn is_ready(&self) -> bool {
        let size = |path: PathBuf| fs::metadata(path).ok().filter(|file| file.is_file()).map_or(0, |file| file.len());
        size(self.model().join("model.bin")) >= SMALLEST_MODEL
            && size(self.words().join("tokenizer_config.json")) > 0
            && fs::read_to_string(self.mark()).is_ok_and(|mark| mark.trim() == LOCAL_VERSION)
    }

    pub fn install(&self, progress: &mut dyn FnMut(&str), stop: &Stop) -> Result<()> {
        if self.is_ready() {
            return Ok(());
        }
        self.worker.while_stopped(stop, || {
            progress("Installing local translation dependencies...");
            self.environment().install(&self.here, &self.installer, &LOCAL_PACKAGES, stop)?;
            progress("Preparing local translation model...");
            self.prepare(progress, stop)
        })
    }

    fn prepare(&self, progress: &mut dyn FnMut(&str), stop: &Stop) -> Result<()> {
        let (model, words, mark) = (self.model(), self.words(), self.mark());
        let paths = [&model, &words, &mark].map(|path| path.to_string_lossy());
        let arguments = ["-c", PREPARE_LOCAL, &paths[0], &paths[1], &paths[2], LOCAL_VERSION];
        let run = || command(&*self.here.computer, &self.environment().0, &LOCAL_PACKAGES, &arguments).run(&*self.here.programs, stop);
        let problem = |ran: &Ran| {
            let text = readable(&failed(ran, "Couldn't prepare the local translation model."));
            self.here.warn("translation.local.prepare", &text);
            other(text)
        };
        let ran = run()?;
        if ran.code == 0 {
            return Ok(());
        }
        if lacks_packages(&ran) {
            // The model is fine.
            progress("Repairing local translation files...");
            self.environment().forget(&self.here);
            self.environment().install(&self.here, &self.installer, &LOCAL_PACKAGES, stop)?;
        } else {
            let text = readable(&failed(&ran, ""));
            if !has(&text, "incomplete") && !has(&text, "output directory") {
                return Err(problem(&ran));
            }
            progress("Repairing local translation files...");
            for path in [&model, &words, &mark] {
                self.delete(path);
            }
        }
        let ran = run()?;
        if ran.code == 0 { Ok(()) } else { Err(problem(&ran)) }
    }

    pub fn remove(&self, progress: &mut dyn FnMut(&str), stop: &Stop) -> Result<()> {
        progress("Removing local translation runtime...");
        self.worker.while_stopped(stop, || {
            let removed = if self.root.exists() { fs::remove_dir_all(&self.root) } else { Ok(()) };
            removed.map_err(|error| other(format!("Couldn't remove the local translation runtime: {error}")))
        })
    }

    pub fn translate(&self, text: &str, from: &str, to: &str, stop: &Stop) -> Result<String> {
        if !self.is_ready() {
            return Err(other(LOCAL_MISSING));
        }
        let ran = self.worker.translate(text, from, to, stop)?;
        if ran.code == 0 {
            return Ok(ran.output.trim_end().to_owned());
        }
        if lacks_packages(&ran) {
            // The settings offer to install it again.
            self.delete(&self.mark());
            self.environment().forget(&self.here);
        }
        let text = readable(&failed(&ran, "Local translation failed."));
        self.here.warn("translation.local.translate", &text);
        Err(other(text))
    }

    pub fn close(&self) {
        self.worker.stop();
    }
}

pub struct Argos {
    here: Arc<Here>,
    installer: Arc<Installer>,
    root: PathBuf,
    worker: Worker,
    /// What was found by asking Python, and when.
    known: Mutex<Option<(bool, Instant)>>,
}

impl Argos {
    pub fn new(here: Arc<Here>, installer: Arc<Installer>, data: &Path) -> Self {
        let root = data.join("argos");
        let (folder, computer) = (root.join("env"), here.computer.clone());
        let worker = Worker::new(here.programs.clone(), IDLE, move || command(&*computer, &folder, &[ARGOS_PACKAGE], &["-c", &script(ARGOS)]));
        Self { here, installer, root, worker, known: Mutex::default() }
    }

    fn environment(&self) -> Environment {
        Environment(self.root.join("env"))
    }

    fn mark(&self) -> PathBuf {
        self.root.join("runtime.marker")
    }

    fn has_mark(&self) -> bool {
        fs::read_to_string(self.mark()).is_ok_and(|mark| mark.trim() == ARGOS_PACKAGE)
    }

    fn write_mark(&self) {
        if let Err(error) = fs::create_dir_all(&self.root).and_then(|()| fs::write(self.mark(), ARGOS_PACKAGE)) {
            self.here.warn("translation.argos.marker-write", error.to_string());
        }
    }

    fn remove_mark(&self) -> bool {
        let removed = if self.mark().exists() { fs::remove_file(self.mark()) } else { Ok(()) };
        if let Err(error) = &removed {
            self.here.warn("translation.argos.marker-delete", error.to_string());
        }
        removed.is_ok()
    }

    fn remember(&self, is_ready: bool) -> bool {
        *lock(&self.known) = Some((is_ready, Instant::now()));
        is_ready
    }

    fn run(&self, arguments: &[&str], stop: &Stop) -> Result<Ran> {
        command(&*self.here.computer, &self.environment().0, &[ARGOS_PACKAGE], arguments).run(&*self.here.programs, stop)
    }

    pub fn is_ready(&self, stop: &Stop) -> Result<bool> {
        if self.has_mark() {
            return Ok(self.remember(true));
        }
        let known = lock(&self.known).filter(|(_, when)| when.elapsed() <= LONGEST_KNOWN);
        if let Some((is_ready, _)) = known {
            return Ok(is_ready);
        }
        let is_ready = self.run(&["--version"], stop)?.code == 0 && self.run(&["-c", ASK_ARGOS], stop)?.code == 0;
        if is_ready {
            self.write_mark();
        }
        Ok(self.remember(is_ready))
    }

    pub fn install(&self, progress: &mut dyn FnMut(&str), stop: &Stop) -> Result<()> {
        if self.is_ready(stop)? {
            return Ok(());
        }
        // It was just asked, so what is there does not work.
        self.environment().forget(&self.here);
        progress("Installing Argos Translate...");
        self.worker.while_stopped(stop, || self.environment().install(&self.here, &self.installer, &[ARGOS_PACKAGE], stop))?;
        self.write_mark();
        self.remember(true);
        Ok(())
    }

    pub fn remove(&self, progress: &mut dyn FnMut(&str), stop: &Stop) -> Result<()> {
        progress("Uninstalling Argos Translate...");
        self.worker.while_stopped(stop, || {
            if self.environment().has(&[ARGOS_PACKAGE]) {
                fs::remove_dir_all(&self.root).map_err(|error| other(format!("Couldn't uninstall Argos Translate. {error}")))?;
            } else {
                let ran = self.run(&["-m", "pip", "uninstall", "-y", "argostranslate"], stop)?;
                if ran.code != 0 {
                    return Err(other(failed(&ran, "Couldn't uninstall Argos Translate.")));
                }
                if !self.remove_mark() {
                    return Err(other("Argos Translate was uninstalled, but OddSnap couldn't clear its local install marker."));
                }
            }
            self.remember(false);
            Ok(())
        })
    }

    pub fn translate(&self, text: &str, from: &str, to: &str, stop: &Stop) -> Result<String> {
        let ran = self.worker.translate(text, from, to, stop)?;
        if ran.code == 0 {
            return Ok(ran.output.trim_end().to_owned());
        }
        let text = failed(&ran, "Translation failed.");
        if lacks_packages(&ran) {
            self.remove_mark();
            self.remember(false);
        }
        self.here.warn("translation.argos.translate", &text);
        Err(Error::Other(text))
    }

    pub fn close(&self) {
        self.worker.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::readable;

    #[test]
    fn errors_of_python_become_one_sentence() {
        let trace = "Traceback (most recent call last):\r\n  File \"<string>\", line 5, in <module>\r\n    go()\r\n    ^^^^\r\nValueError: too bad\r\n";
        for (text, expected) in [
            (trace, "ValueError: too bad"),
            ("RuntimeError: output directory C:\\x already exists", "Existing local translation files were incomplete. Retry install and OddSnap will rebuild them."),
            ("Traceback\nModuleNotFoundError: No module named 'torch'", "The local translation Python packages are missing or incomplete."),
            ("two\r\n  lines ", "two lines"),
        ] {
            assert_eq!(readable(text), expected);
        }
        assert_eq!(readable(&"x".repeat(200)).len(), 180);
    }

    #[test]
    fn a_mac_without_python_starts_nothing_else() {
        use crate::testing::MadeUpComputer;
        use crate::Kind;
        let of = |has: &[&str]| {
            let has = has.iter().map(std::path::PathBuf::from).collect::<Vec<_>>();
            super::users_own(&MadeUpComputer { kind: Kind::Mac, has: has.into(), ..Default::default() }, &["--version"])
        };
        let found = of(&["/opt/homebrew/bin/python3"]);
        assert_eq!((found.program.to_str(), &found.arguments[..]), (Some("/opt/homebrew/bin/python3"), &["--version".to_owned()][..]));
        // Not just a name, which would find the one that opens a window.
        assert_eq!(of(&[]).program.to_str(), Some("/usr/local/bin/python3"));
    }
}
