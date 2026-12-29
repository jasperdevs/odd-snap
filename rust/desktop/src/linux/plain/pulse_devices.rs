//! The list of what plays and records sound, from `pactl -f json list`.

use oddsnap_pages::Value;

/// The name for the system and the one for the user. What a speaker plays can be listened to at its monitor. The usual one
/// comes first, as the settings show that one when none is chosen.
pub fn read(text: &str, usual: &str, inputs: bool) -> Vec<(String, String)> {
    const MONITOR: &str = ".monitor";
    let all: Value = text.parse().unwrap_or_default();
    let one = |device: &Value| {
        let name = device["name"].as_str()?;
        if inputs && name.ends_with(MONITOR) {
            return None;
        }
        let shown = device["description"].as_str().unwrap_or(name).to_owned();
        Some((if inputs { name.to_owned() } else { format!("{name}{MONITOR}") }, shown))
    };
    let mut all: Vec<&Value> = all.as_array().into_iter().flatten().collect();
    all.sort_by_key(|device| device["name"].as_str() != Some(usual));
    all.into_iter().filter_map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speakers_are_heard_at_their_monitor() {
        let text = r#"[{"name":"alsa.usb","description":"USB microphone"},{"name":"alsa.pci.monitor","description":"Monitor of Speakers"},{"name":"x"}]"#;
        let pair = |id: &str, name: &str| (id.to_owned(), name.to_owned());
        assert_eq!(read(text, "", true), [pair("alsa.usb", "USB microphone"), pair("x", "x")]);
        assert_eq!(read(text, "x", true), [pair("x", "x"), pair("alsa.usb", "USB microphone")]);
        assert_eq!(read(r#"[{"name":"alsa.pci","description":"Speakers"}]"#, "", false), [pair("alsa.pci.monitor", "Speakers")]);
        assert!(read("", "", true).is_empty() && read("{}", "", false).is_empty());
    }
}
