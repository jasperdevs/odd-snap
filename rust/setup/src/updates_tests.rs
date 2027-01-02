use super::*;
use crate::testing::{app_image, bundle, install, package, Temp};
use oddsnap_uploads::{client::Internet, english};
use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

/// Its name, the status and what is in it.
type Served = (String, u16, Vec<u8>);

/// Answers with the files that it has, one after another.
struct Server {
    address: String,
    asked: Arc<Mutex<Vec<String>>>,
    files: Arc<Mutex<Vec<Served>>>,
}

impl Server {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (asked, files) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::<Served>::new())));
        let (to_ask, to_read) = (asked.clone(), files.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let lines: Vec<String> = BufReader::new(&stream).lines().map_while(Result::ok).take_while(|line| !line.is_empty()).collect();
                let path = lines[0].split(' ').nth(1).unwrap().trim_start_matches('/').to_owned();
                let (_, status, body) = to_read.lock().unwrap().iter().find(|file| file.0 == path).cloned().unwrap_or((String::new(), 404, Vec::new()));
                to_ask.lock().unwrap().push(format!("{path} {}", lines.iter().find(|l| l.to_lowercase().starts_with("user-agent")).unwrap()));
                let _ = write!(stream, "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(&body);
            }
        });
        Self { address, asked, files }
    }

    fn put(&self, name: &str, status: u16, body: &[u8]) {
        let mut files = self.files.lock().unwrap();
        files.retain(|file| file.0 != name);
        files.push((name.into(), status, body.into()));
    }

    /// A release with these versions, as the workflow makes it.
    fn release(&self, versions: &[&str]) {
        let entry = |version: &&str| {
            let (file, package) = (format!("Update-{version}-full.nupkg"), package(version));
            self.put(&file, 200, &package);
            format!(
                r#"{{"PackageId":"Test.OddSnapRustTest","Version":"{version}","Type":"Full","FileName":"{file}","SHA1":"{}","SHA256":"{}","Size":{}}}"#,
                hex(&Sha1::digest(&package)).to_uppercase(),
                hex(&Sha256::digest(&package)).to_uppercase(),
                package.len()
            )
        };
        let assets: Vec<String> = versions.iter().map(entry).collect();
        self.put("releases.win-x64.json", 200, format!("\u{feff}{{\"Assets\":[{}]}}", assets.join(",")).as_bytes());
    }

    fn updater(&self, temp: &Temp, current: &str) -> Updater {
        Updater::from(Box::new(Internet), temp.names(), Version::parse(current).unwrap(), "win-x64", self.address.clone())
    }

    fn count(&self) -> usize {
        self.asked.lock().unwrap().len()
    }
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = packages(folder).iter().map(|path| path.file_name().unwrap().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn only_a_newer_release_is_an_update() {
    let feed = r#"{"Assets":[{"PackageId":"JasperDevs.OddSnap","Version":"0.10.2","Type":"Full","FileName":"OddSnap-Update-0.10.2-win-x64-full.nupkg","SHA1":"2C3C4A7FB42E3B76F93548F4F31D93417623C762","Size":86778786}]}"#;
    for (current, expected) in [("0.9.1", true), ("0.10.1", true), ("0.10.2", false), ("0.11.0", false)] {
        let updater = Updater::new(Box::new(Internet), Names::oddsnap(), Version::parse(current).unwrap(), "win-x64");
        assert_eq!(updater.source, "https://github.com/jasperdevs/odd-snap/releases/latest/download");
        let found = updater.read(feed).unwrap();
        assert_eq!((found.is_update, found.label.as_str()), (expected, "v0.10.2"));
        assert_eq!(found.installer, "https://github.com/jasperdevs/odd-snap/releases/download/v0.10.2/App-OddSnap-Setup-x64.exe");
        for bad in ["", "<html></html>", "{}", r#"{"Assets":[]}"#] {
            assert!(updater.read(bad).is_err());
        }
    }
}

#[test]
fn the_update_offered_is_the_full_package_we_can_install() {
    let updater = Updater::new(Box::new(Internet), Names::oddsnap(), Version::new(0, 11, 5), "win-x64");
    let feed = r#"{"Assets":[
        {"PackageId":"JasperDevs.OddSnap","Version":"0.11.7","Type":"Delta","FileName":"partial.nupkg","Size":1},
        {"PackageId":"Another","Version":"0.11.8","Type":"Full","FileName":"another.nupkg","Size":2},
        {"PackageId":"JasperDevs.OddSnap","Version":"0.11.9","Type":"Unknown","FileName":"other.nupkg","Size":2},
        {"PackageId":"JasperDevs.OddSnap","Version":"0.11.6","Type":"Full","FileName":"full.nupkg","Size":2}
    ]}"#;
    let found = updater.read(feed).unwrap();
    assert!(found.is_update);
    assert_eq!(found.label, "v0.11.6");
    assert_eq!(plan(&found.assets, None).unwrap().full.file, "full.nupkg");
    assert!(!updater.read(&feed.replace("0.11.6", "0.11.5")).unwrap().is_update);
    assert!(updater.read(&feed.replace("0.11.6", "invalid")).is_err());
}

#[test]
fn going_back_reads_the_release_of_that_version() {
    let version = Version::parse("0.11.4").unwrap();
    let updater = Updater::to_version(Box::new(Internet), Names::oddsnap(), Version::parse("0.12.0").unwrap(), "win-x64", &version);
    assert_eq!(updater.source, "https://github.com/jasperdevs/odd-snap/releases/download/v0.11.4");
}

#[test]
fn a_check_is_kept_and_says_what_went_wrong() {
    let (temp, server) = (Temp::new(), Server::new());
    let updater = server.updater(&temp, "1.0.0");
    for (status, text) in [
        (403, "GitHub is rate-limiting update checks right now."),
        (429, "GitHub is rate-limiting update checks right now."),
        (404, "GitHub did not return a latest OddSnap release."),
        (500, "GitHub returned HTTP 500."),
        (503, "GitHub Releases is temporarily unavailable."),
        (504, "GitHub Releases timed out."),
    ] {
        server.put("releases.win-x64.json", status, b"");
        assert_eq!(updater.check(false, &english).unwrap_err(), format!("{text} Try again later or open GitHub Releases manually."));
    }
    server.release(&["1.0.1"]);
    assert!(updater.check(false, &english).unwrap().is_update);
    let count = server.count();
    updater.check(false, &english).unwrap();
    assert_eq!(server.count(), count);
    updater.check(true, &english).unwrap();
    assert_eq!(server.count(), count + 1);
    assert_eq!(server.asked.lock().unwrap().last().unwrap().to_lowercase(), "releases.win-x64.json user-agent: oddsnaprusttest/v1.0.0");

    let nobody = Updater::from(Box::new(Internet), temp.names(), Version::new(1, 0, 0), "win-x64", "http://127.0.0.1:9".into());
    assert!(nobody.check(false, &english).unwrap_err().contains("could not reach GitHub"));
}

#[test]
fn an_update_is_downloaded_with_its_updater() {
    let (temp, server) = (Temp::new(), Server::new());
    let copy = install(&temp.path("app"), "1.0.0", false);
    fs::create_dir_all(copy.packages()).unwrap();
    fs::write(copy.packages().join("Update-1.0.0-full.nupkg"), package("1.0.0")).unwrap();
    server.release(&["1.0.1"]);
    let updater = server.updater(&temp, "1.0.0");
    let found = updater.check(false, &english).unwrap();
    let mut seen = Vec::new();
    let ready = updater.download(&copy, &found, &Stop::default(), &mut |percent| seen.push(percent)).unwrap();
    assert_eq!(names(&copy.packages()), ["Update-1.0.1-full.nupkg"]);
    assert_eq!(seen.last(), Some(&100));
    assert_eq!(fs::read_to_string(copy.updater()).unwrap(), "updater of 1.0.1");
    assert_eq!(waiting(&copy), Some(ready));
    // It is here already.
    let count = server.count();
    updater.download(&copy, &found, &Stop::default(), &mut |_| {}).unwrap();
    assert_eq!(server.count(), count);
}

#[test]
fn a_cached_package_from_an_older_install_is_not_a_patch_base() {
    let (temp, server) = (Temp::new(), Server::new());
    let copy = install(&temp.path("app"), "1.0.1", false);
    fs::create_dir_all(copy.packages()).unwrap();
    fs::write(copy.packages().join("Update-1.0.0-full.nupkg"), package("1.0.0")).unwrap();
    server.release(&["1.0.2"]);
    let updater = server.updater(&temp, "1.0.1");
    let mut found = updater.check(false, &english).unwrap();
    found.assets.push(Asset { is_delta: true, file: "patch.nupkg".into(), size: 1, ..found.assets[0].clone() });
    updater.download(&copy, &found, &Stop::default(), &mut |_| {}).unwrap();
    assert_eq!(server.count(), 2); // The feed and the full package.
    assert_eq!(names(&copy.packages()), ["Update-1.0.2-full.nupkg"]);
}

#[test]
fn an_app_image_and_a_bundle_keep_their_updater() {
    let (temp, server) = (Temp::new(), Server::new());
    server.release(&["1.0.1"]);
    for copy in [app_image(&temp, "a.AppImage", "1.0.0"), bundle(&temp, "OddSnapRustTest.app", "1.0.0")] {
        let _ = fs::remove_dir_all(copy.packages());
        let updater = server.updater(&temp, "1.0.0");
        let found = updater.check(false, &english).unwrap();
        let ready = updater.download(&copy, &found, &Stop::default(), &mut |_| {}).unwrap();
        assert_eq!(ready, temp.path("velopack").join("Test.OddSnapRustTest").join("packages").join("Update-1.0.1-full.nupkg"));
        assert_eq!(fs::read_to_string(copy.updater()).unwrap(), "old updater");
        assert_eq!(waiting(&copy), Some(ready));
        assert!(remove(&copy).is_err());
    }
}

#[test]
fn going_back_leaves_nothing_that_would_update_again() {
    let (temp, server) = (Temp::new(), Server::new());
    let copy = install(&temp.path("app"), "2.0.0", false);
    fs::create_dir_all(copy.packages()).unwrap();
    fs::write(copy.packages().join("Update-2.0.0-full.nupkg"), package("2.0.0")).unwrap();
    server.release(&["1.0.0"]);
    let updater = server.updater(&temp, "2.0.0");
    let found = updater.check(false, &english).unwrap();
    assert!(!found.is_update);
    updater.download(&copy, &found, &Stop::default(), &mut |_| {}).unwrap();
    assert_eq!(names(&copy.packages()), ["Update-1.0.0-full.nupkg"]);
    assert_eq!(waiting(&install(&temp.path("app"), "1.0.0", false)), None);
}

#[test]
fn canceling_a_download_removes_the_partial_file() {
    let (temp, server) = (Temp::new(), Server::new());
    let copy = install(&temp.path("app"), "1.0.0", false);
    server.release(&["1.0.1"]);
    let updater = server.updater(&temp, "1.0.0");
    let found = updater.check(false, &english).unwrap();
    let stop = Stop::default();
    assert_eq!(updater.download(&copy, &found, &stop, &mut |_| stop.cancel()), Err(Problem::Canceled));
    assert!(names(&copy.packages()).is_empty());
    assert_eq!(fs::read_to_string(copy.updater()).unwrap(), "old updater");
}

#[test]
fn a_damaged_or_foreign_package_is_refused_and_what_is_here_stays() {
    let (temp, server) = (Temp::new(), Server::new());
    let copy = install(&temp.path("app"), "1.0.0", false);
    fs::create_dir_all(copy.packages()).unwrap();
    fs::write(copy.packages().join("Update-1.0.0-full.nupkg"), package("1.0.0")).unwrap();
    server.release(&["1.0.1"]);
    let updater = server.updater(&temp, "1.0.0");
    let found = updater.check(false, &english).unwrap();
    let download = |copy: &Copy, stop: &Stop| updater.download(copy, &found, stop, &mut |_| {});

    let mut damaged = package("1.0.1");
    let middle = damaged.len() / 2;
    damaged[middle] ^= 1;
    for body in [&damaged[..], &damaged[..middle], &[package("1.0.1"), vec![0]].concat()] {
        server.put("Update-1.0.1-full.nupkg", 200, body);
        assert_eq!(download(&copy, &Stop::default()), Err(Problem::Failed("The download is damaged.".into())));
    }
    server.put("Update-1.0.1-full.nupkg", 404, b"");
    assert_eq!(download(&copy, &Stop::default()), Err(Problem::Failed("GitHub returned HTTP 404.".into())));
    let stop = Stop::default();
    stop.cancel();
    assert_eq!(download(&copy, &stop), Err(Problem::Canceled));

    let other = Package { id: "Another".into(), ..copy.package.clone().unwrap() };
    assert!(download(&Copy { package: Some(other), ..copy.clone() }, &Stop::default()).is_err());
    assert_eq!(names(&copy.packages()), ["Update-1.0.0-full.nupkg"]);
    assert_eq!(fs::read_to_string(copy.updater()).unwrap(), "old updater");
}

#[cfg(windows)]
#[test]
fn two_copies_never_download_at_once() {
    let (temp, server) = (Temp::new(), Server::new());
    let copy = install(&temp.path("app"), "1.0.0", false);
    fs::create_dir_all(copy.packages()).unwrap();
    server.release(&["1.0.1"]);
    let updater = server.updater(&temp, "1.0.0");
    let found = updater.check(false, &english).unwrap();
    let held = lock(&copy.packages()).unwrap();
    assert_eq!(updater.download(&copy, &found, &Stop::default(), &mut |_| {}), Err(Problem::Busy));
    drop(held);
    assert!(updater.download(&copy, &found, &Stop::default(), &mut |_| {}).is_ok());
}

#[test]
fn the_updater_is_told_what_to_do() {
    let told = |restart: Option<&[String]>| {
        let all = apply_arguments(Path::new("a b.nupkg"), 7, restart);
        all.iter().map(|part| part.to_string_lossy().into_owned()).collect::<Vec<_>>().join("|")
    };
    assert_eq!(told(Some(&[])), "apply|--waitPid|7|--package|a b.nupkg");
    assert_eq!(told(None), "apply|--waitPid|7|--package|a b.nupkg|--norestart");
    assert_eq!(told(Some(&["open".into(), "c.png".into()])), "apply|--waitPid|7|--package|a b.nupkg|--|open|c.png");
}
