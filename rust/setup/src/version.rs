//! Versions, and the lists of updates that each release has.

use semver::Version;
use serde_json::Value;

/// As shown: "v0.11.4".
pub fn label(version: &Version) -> String {
    format!("v{version}")
}

/// Each system and processor has its own list, `releases.<this>.json`.
pub fn channel() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86") => "win-x86",
        ("windows", "aarch64") => "win-arm64",
        ("windows", _) => "win-x64",
        ("macos", "aarch64") => "osx-arm64",
        ("macos", _) => "osx-x64",
        (_, "aarch64") => "linux-arm64",
        _ => "linux-x64",
    }
}

/// As named in .github/workflows/release.yml and scripts/desktop/pack.sh.
pub fn installer_name(title: &str, channel: &str) -> String {
    match channel.split_once('-') {
        Some(("linux", processor)) => format!("App-{title}-Linux-{processor}.AppImage"),
        Some(("osx", processor)) => format!("App-{title}-Mac-{processor}.dmg"),
        Some((_, processor)) => format!("App-{title}-Setup-{processor}.exe"),
        None => format!("App-{title}-Setup-{channel}.exe"),
    }
}

/// One file of a release that an update can be made with.
#[derive(Clone, Debug, PartialEq)]
pub struct Asset {
    pub package: String,
    pub version: Version,
    /// Only what changed since the version before.
    pub is_delta: bool,
    pub file: String,
    pub sha1: String,
    /// Empty in old lists.
    pub sha256: String,
    pub size: u64,
}

/// Entries that can't be used are left out. `None` when it is no list at all.
pub fn read_feed(text: &str) -> Option<Vec<Asset>> {
    let feed: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let read = |asset: &Value| {
        let text = |name: &str| asset[name].as_str().unwrap_or_default().to_owned();
        let file = text("FileName");
        // It becomes the name of a file here.
        let is_name = file.ends_with(".nupkg") && !file.contains(['/', '\\', ':']);
        is_name.then_some(())?;
        let kind = asset["Type"].as_str()?;
        let is_delta = kind.eq_ignore_ascii_case("Delta");
        if !is_delta && !kind.eq_ignore_ascii_case("Full") {
            return None;
        }
        Some(Asset {
            package: text("PackageId"),
            version: Version::parse(&text("Version")).ok()?,
            is_delta,
            file,
            sha1: text("SHA1"),
            sha256: text("SHA256"),
            size: asset["Size"].as_u64()?,
        })
    };
    Some(feed["Assets"].as_array()?.iter().filter_map(read).collect())
}

/// What to download to get to a version.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub full: Asset,
    /// From the package that is here to the new one, in this order. Empty when only the full one will do.
    pub deltas: Vec<Asset>,
}

const MOST_DELTAS: usize = 10;

/// `here` is the version of the full package that was kept from the last update.
pub fn plan(assets: &[Asset], here: Option<&Version>) -> Option<Plan> {
    let full = assets.iter().filter(|asset| !asset.is_delta).max_by(|a, b| a.version.cmp(&b.version))?.clone();
    let mut deltas: Vec<Asset> = match here {
        Some(here) => assets.iter().filter(|a| a.is_delta && a.version > *here && a.version <= full.version).cloned().collect(),
        None => Vec::new(),
    };
    deltas.sort_by(|a, b| a.version.cmp(&b.version));
    let reaches = deltas.last().is_some_and(|last| last.version == full.version);
    let size = deltas.iter().try_fold(0u64, |total, delta| total.checked_add(delta.size));
    if !reaches || deltas.len() > MOST_DELTAS || size.is_none_or(|size| size > full.size) {
        deltas.clear();
    }
    Some(Plan { full, deltas })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(version: &str, is_delta: bool, size: u64) -> Asset {
        let version = Version::parse(version).unwrap();
        Asset { package: "a".into(), file: format!("{version}-{is_delta}.nupkg"), version, is_delta, sha1: String::new(), sha256: String::new(), size }
    }

    #[test]
    fn the_installer_is_the_one_for_this_computer() {
        for (channel, name) in [
            ("win-x64", "App-OddSnap-Setup-x64.exe"),
            ("win-x86", "App-OddSnap-Setup-x86.exe"),
            ("win-arm64", "App-OddSnap-Setup-arm64.exe"),
            ("linux-x64", "App-OddSnap-Linux-x64.AppImage"),
            ("osx-arm64", "App-OddSnap-Mac-arm64.dmg"),
        ] {
            assert_eq!(installer_name("OddSnap", channel), name);
        }
    }

    #[test]
    fn file_names_can_not_lead_out_of_the_folder() {
        let feed = |file: &str| format!(r#"{{"Assets":[{{"Version":"1.0.0","Type":"Full","Size":1,"FileName":"{file}"}}]}}"#);
        assert_eq!(read_feed(&feed("a.nupkg")).unwrap().len(), 1);
        for bad in ["../a.nupkg", "a\\\\b.nupkg", "C:a.nupkg", "a.exe"] {
            assert!(read_feed(&feed(bad)).unwrap().is_empty(), "{bad}");
        }
    }

    #[test]
    fn small_updates_are_only_used_when_they_get_there() {
        let assets = [asset("1.0.2", true, 10), asset("1.0.2", false, 100), asset("1.0.1", true, 10)];
        let deltas = |assets: &[Asset], here: Option<&str>| {
            let here = here.map(|here| Version::parse(here).unwrap());
            plan(assets, here.as_ref()).unwrap().deltas.iter().map(|d| d.version.to_string()).collect::<Vec<_>>()
        };
        assert_eq!(deltas(&assets, Some("1.0.0")), ["1.0.1", "1.0.2"]);
        assert_eq!(deltas(&assets, Some("1.0.1")), ["1.0.2"]);
        assert!(deltas(&assets, None).is_empty());
        assert!(deltas(&assets, Some("1.0.2")).is_empty());
        assert!(deltas(&[asset("1.0.2", false, 5), asset("1.0.2", true, 10)], Some("1.0.1")).is_empty());
        assert!(plan(&[asset("1.0.2", true, 10)], None).is_none());
        assert!(deltas(&[asset("1.0.2", false, 5), asset("1.0.1", true, u64::MAX), asset("1.0.2", true, 2)], Some("1.0.0")).is_empty());
    }

    #[test]
    fn versions_are_compared_as_numbers() {
        let assets = [asset("0.9.10", false, 1), asset("0.11.4", false, 1), asset("0.12.0", false, 1), asset("0.12.0-beta.1", false, 1)];
        assert_eq!(label(&plan(&assets, None).unwrap().full.version), "v0.12.0");
    }
}
