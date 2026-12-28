//! A made-up program to try updates with, made into packages with vpk and served on this computer. It writes what
//! happens to `log.txt` next to Update.exe, or in the temporary folder on Linux and macOS. Its name is never the one of the real program.
#![cfg_attr(windows, windows_subsystem = "windows")]

use oddsnap_setup::updates::{apply, Updater};
use oddsnap_setup::here::{pass_on, pipe_name, this_copy, Listener, OnlyOne};
use oddsnap_setup::{start, Names, Start};
use oddsnap_uploads::{client::Internet, english, Stop};
use std::error::Error;
use std::io::Write;

fn main() -> Result<(), Box<dyn Error>> {
    let copy = this_copy(&Names { title: "OddSnapRustTest".into(), ..Names::oddsnap() })?;
    // An AppImage can't be written to, and a bundle must not change.
    let folder = if cfg!(windows) { copy.root.clone() } else { std::env::temp_dir() };
    let log = |text: String| {
        let file = std::fs::File::options().create(true).append(true).open(folder.join("log.txt"));
        file.and_then(|mut file| writeln!(file, "Rust {text}")).unwrap_or_default();
    };
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let started = start(&copy, &arguments);
    let version = copy.package.as_ref().map(|package| package.version.to_string());
    log(format!("start {arguments:?} {:?} {version:?} {started:?}", copy.kind));
    match started {
        Start::Hook(_) | Start::Uninstall => return Ok(()),
        Start::Update(package) => return Ok(apply(&copy, &package, Some(&arguments))?),
        Start::Normal(_) => {}
    }
    match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["update", source] => {
            let own = copy.package.clone().ok_or("not a package")?;
            let names = Names { title: "OddSnapRustTest".into(), package: own.id.clone(), ..Names::oddsnap() };
            let updater = Updater::from(Box::new(Internet), names, own.version, &own.channel, source.to_owned());
            let found = updater.check(false, &english)?;
            log(format!("found {} {}", found.label, found.is_update));
            let package = updater.download(&copy, &found, &Stop::default(), &mut |_| {});
            log(format!("downloaded {package:?}"));
            apply(&copy, &package.map_err(|problem| format!("{problem:?}"))?, Some(&["updated".to_owned()]))?;
        }
        ["hear" | "tell", ..] => {
            let names = Names { lock: "OddSnapRustTrial_SingleInstance".into(), pipe: "OddSnapRustTrial_Activation_".into(), ..Names::oddsnap() };
            let lock = OnlyOne::take(&names)?;
            log(format!("lock {}", lock.is_some()));
            if arguments[0] == "tell" {
                log(format!("told {:?}", pass_on(&pipe_name(&names), &arguments[1])));
            } else {
                let folder = folder.clone();
                let _listener = Listener::start(pipe_name(&names), move |message| {
                    let _ = std::fs::write(folder.join("heard.txt"), message);
                })?;
                std::thread::sleep(std::time::Duration::from_secs(4));
            }
        }
        _ => {}
    }
    Ok(())
}
