//! The list of what plays and records sound, from `pactl -f json list`.

use oddsnap_pages::Value;

/// The name for the system and the one for the user. What a speaker plays can be listened to at its monitor.
pub fn read(text: &str, inputs: bool) -> Vec<(String, String)> {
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
    all.as_array().into_iter().flatten().filter_map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speakers_are_heard_at_their_monitor() {
        let text = r#"[{"name":"alsa.usb","description":"USB microphone"},{"name":"alsa.pci.monitor","description":"Monitor of Speakers"},{"name":"x"}]"#;
        let pair = |id: &str, name: &str| (id.to_owned(), name.to_owned());
        assert_eq!(read(text, true), [pair("alsa.usb", "USB microphone"), pair("x", "x")]);
        assert_eq!(read(r#"[{"name":"alsa.pci","description":"Speakers"}]"#, false), [pair("alsa.pci.monitor", "Speakers")]);
        assert!(read("", true).is_empty() && read("{}", false).is_empty());
    }
}
