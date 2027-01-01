//! The logos of services, in lists and before the parts of the Uploads page.

use crate::{uploads, Group, Rule, Setting};
use oddsnap_uploads::Destination;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    /// The name of a file for `logo`.
    Logo(&'static str),
    /// One of the icons of OddSnap, in the color of text.
    Icon(&'static str),
}

/// What is before this choice in the list for the setting. Most lists have no pictures.
pub fn picture_of(setting: Setting, value: &Value) -> Option<Picture> {
    let Setting::Key(key) = setting else { return None };
    let number = value.as_i64()?;
    let logo_or = |logo: Option<&'static str>, icon| Some(logo.map_or(Picture::Icon(icon), Picture::Logo));
    match key {
        uploads::SERVICE | uploads::LENS_SERVICE => {
            let to = Destination::from_setting(number)?;
            let icon = match to {
                Destination::None => "close",
                Destination::TempHosts => "filter",
                Destination::AiChat => "ai_redirect",
                _ => "gear",
            };
            logo_or(to.logo(), icon)
        }
        uploads::TOOL => {
            let logo = match number {
                0 => Some("chatgpt_sq.png"),
                1 => Some("claude_sq.png"),
                3 => Some("gemini_sq.png"),
                4 => Some("googlelens_sq.png"),
                _ => None,
            };
            logo_or(logo, "close")
        }
        "TranslationModel" => {
            let logo = match number {
                0 => Some("argos_sq.png"),
                1 => Some("googletranslate_sq.png"),
                _ => None,
            };
            logo_or(logo, "cpu")
        }
        "StickerUploadSettings.Provider" => {
            let logo = match number {
                1 => Some("removebg_sq.png"),
                2 => Some("photoroom_sq.png"),
                _ => None,
            };
            logo_or(logo, if number == 0 { "close" } else { "cpu" })
        }
        "StickerUploadSettings.LocalExecutionProvider" => logo_or((number == 1).then_some("nvidia_sq.png"), "cpu"),
        "StickerUploadSettings.LocalCpuEngine" | "StickerUploadSettings.LocalGpuEngine" => logo_or((number == 0).then_some("bria_sq.png"), "sticker"),
        _ => None,
    }
}

impl Group {
    /// Before the title of a part that is about one service.
    pub fn logo(&self) -> Option<&'static str> {
        let Rule::Is(uploads::SERVICE, [number]) = self.shown else { return None };
        Destination::from_setting(*number)?.logo()
    }
}

// Those of `src/OddSnap/Assets`, with at most 64 pixels on a side: as large as any page shows them on a sharp screen.
macro_rules! assets {
    ($($name:literal)*) => {
        /// A PNG. Logos with only one color follow the theme.
        pub fn logo(name: &str, dark: bool) -> Option<&'static [u8]> {
            let of_theme = if dark { "_on_dark" } else { "_on_light" };
            let name = if matches!(name, "github_sq.png" | "chatgpt_sq.png") { name.replace("_sq", of_theme) } else { name.to_owned() };
            match &*name {
                $($name => Some(include_bytes!(concat!("../logos/", $name))),)*
                _ => None,
            }
        }
        #[cfg(test)]
        const LOGOS: &[&str] = &[$($name),*];
    };
}

assets! {
    "argos_sq.png" "aws_sq.png" "azure_sq.png" "bria_sq.png" "catbox_sq.png" "chatgpt_on_dark.png" "chatgpt_on_light.png" "claude_sq.png"
    "dropbox_sq.png" "fileio_sq.png" "gdrive_sq.png" "gemini_sq.png" "github_on_dark.png" "github_on_light.png" "gofile_sq.png"
    "googlelens_sq.png" "googletranslate_sq.png" "gyazo_sq.png" "imgbb_sq.png" "imgpile_sq.png" "imgur_sq.png" "immich_sq.png"
    "litterbox_sq.png" "nvidia_sq.png" "onedrive_sq.png" "photoroom_sq.png" "removebg_sq.png" "tmpfiles_sq.png" "transfer_sq.png" "uguu_sq.png"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pages, Kind};
    use oddsnap_uploads::history_logo;

    fn check(picture: Picture) {
        match picture {
            Picture::Logo(name) => assert!([true, false].into_iter().all(|dark| logo(name, dark).is_some()), "{name}"),
            Picture::Icon(id) => assert!(oddsnap_core::icons::outline(id, false).is_some(), "{id}"),
        }
    }

    #[test]
    fn lists_of_services_have_a_picture_for_every_choice() {
        let mut lists = 0;
        for control in pages().iter().flat_map(|p| &p.groups).flat_map(|g| &g.rows).flat_map(|r| &r.controls) {
            let Kind::Choice { choices, .. } = &control.kind else { continue };
            let found: Vec<_> = choices.iter().filter_map(|choice| picture_of(control.setting, &choice.value)).collect();
            assert!(found.is_empty() || found.len() == choices.len(), "{}", control.name);
            lists += usize::from(!found.is_empty());
            found.into_iter().for_each(check);
        }
        assert_eq!(lists, 8);
        assert_eq!(picture_of(Setting::Key(uploads::SERVICE), &14.into()), Some(Picture::Logo("immich_sq.png")));
        assert_eq!(picture_of(Setting::Key("UiScale"), &1.into()), None);
    }

    #[test]
    fn logos_follow_the_theme_and_name_hosts_in_history() {
        assert_ne!(logo("github_sq.png", true), logo("github_sq.png", false));
        assert_eq!(logo("other.png", true), None);
        assert!(logo(history_logo("transfer.sh").unwrap(), true).is_some());
        assert!(LOGOS.iter().all(|name| logo(name, true).is_some_and(|bytes| bytes.starts_with(b"\x89PNG"))));
        let parts = pages().iter().flat_map(|p| &p.groups).filter_map(Group::logo).inspect(|name| check(Picture::Logo(name))).count();
        assert_eq!(parts, 17);
    }

    #[test]
    fn logos_are_the_small_ones_of_the_pictures() {
        for name in LOGOS {
            let large = oddsnap_pictures::open::read(&std::fs::read(format!("../../src/OddSnap/Assets/{name}")).unwrap()).unwrap();
            let wanted = oddsnap_pictures::smaller::with_longest_side(&large, 64).unwrap_or(large);
            let path = format!("logos/{name}");
            if std::env::var_os("MAKE_LOGOS").is_some() {
                std::fs::write(&path, wanted.tight_png().unwrap()).unwrap();
            }
            let small = oddsnap_pictures::open::read(&std::fs::read(path).unwrap()).unwrap();
            assert_eq!((small.width, small.height), (wanted.width, wanted.height), "{name}");
            let far = small.pixels.iter().zip(&wanted.pixels).flat_map(|(a, b)| [0, 8, 16, 24].map(|shift| (a >> shift & 255).abs_diff(b >> shift & 255))).max();
            assert!(far.unwrap() <= 2, "{name} is {far:?} off: make it again with MAKE_LOGOS=1");
        }
    }
}
