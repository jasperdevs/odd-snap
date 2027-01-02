//! Installs FFmpeg as the button in the settings does, and starts it. Only for GitHub's machines: it downloads about
//! 30 MB, and on Windows it uses winget.
//!
//!   get_ffmpeg <folder>

use oddsnap_extras::{Event, Extras, Parts, System, ThisComputer};
use oddsnap_recording::ffmpeg::Finder;
use oddsnap_uploads::client::Internet;
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

fn main() -> ExitCode {
    if std::env::var_os("CI").is_none() {
        eprintln!("This installs FFmpeg, so it only runs on GitHub's machines.");
        return ExitCode::FAILURE;
    }
    let folder = PathBuf::from(std::env::args().nth(1).expect("a folder"));
    let finder = Finder::new(vec![folder.clone()]);
    println!("before: {:?}", finder.find());
    let (tell, told) = mpsc::channel();
    let extras = Extras::new(Parts {
        data: folder.clone(),
        temporary: std::env::temp_dir(),
        find_ffmpeg: Arc::new(move || finder.find()),
        programs: Arc::new(System),
        computer: Arc::new(ThisComputer),
        client: Arc::new(Internet),
        translate: Arc::new(str::to_owned),
        tell: Arc::new(move |event| drop(tell.send(event))),
    });
    let start = Instant::now();
    extras.install_ffmpeg();
    let found = loop {
        match told.recv_timeout(Duration::from_secs(600)) {
            Ok(Event::Message(message)) => {
                println!("{}: {}", message.title, message.text);
                if message.title == "FFmpeg is ready" {
                    break Finder::new(vec![folder]).find();
                }
                if message.title.contains("not") {
                    break None;
                }
            }
            Ok(Event::Log(log)) => println!("{}: {}", log.about, log.text),
            Ok(_) => {}
            Err(_) => break None,
        }
    };
    extras.close(Duration::from_secs(2));
    let Some(found) = found else {
        println!("FAIL FFmpeg was not installed");
        return ExitCode::FAILURE;
    };
    let said = Command::new(&found).arg("-version").output().map(|ran| String::from_utf8_lossy(&ran.stdout).into_owned()).unwrap_or_default();
    println!("{} after {:.0} s: {}", found.display(), start.elapsed().as_secs_f64(), said.lines().next().unwrap_or("nothing"));
    if said.starts_with("ffmpeg version") { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
