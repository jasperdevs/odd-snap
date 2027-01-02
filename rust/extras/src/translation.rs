//! The languages and engines to translate with, and what is said while it is busy.

/// In the order of the settings file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Argos,
    Google,
    Local,
}

impl Engine {
    /// What is not known is the local one, as in the C# app.
    pub fn from_setting(number: i64) -> Self {
        match number {
            0 => Self::Argos,
            1 => Self::Google,
            _ => Self::Local,
        }
    }
}

/// Codes and English names, in the order of the lists.
pub const LANGUAGES: [(&str, &str); 46] = [
    ("auto", "Auto-detect"),
    ("ar", "Arabic"),
    ("az", "Azerbaijani"),
    ("bg", "Bulgarian"),
    ("bn", "Bengali"),
    ("ca", "Catalan"),
    ("cs", "Czech"),
    ("da", "Danish"),
    ("de", "German"),
    ("el", "Greek"),
    ("en", "English"),
    ("eo", "Esperanto"),
    ("es", "Spanish"),
    ("et", "Estonian"),
    ("fa", "Persian"),
    ("fi", "Finnish"),
    ("fr", "French"),
    ("ga", "Irish"),
    ("he", "Hebrew"),
    ("hi", "Hindi"),
    ("hu", "Hungarian"),
    ("id", "Indonesian"),
    ("it", "Italian"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("lt", "Lithuanian"),
    ("lv", "Latvian"),
    ("ms", "Malay"),
    ("nb", "Norwegian"),
    ("nl", "Dutch"),
    ("pl", "Polish"),
    ("pt", "Portuguese"),
    ("ro", "Romanian"),
    ("ru", "Russian"),
    ("sk", "Slovak"),
    ("sl", "Slovenian"),
    ("sq", "Albanian"),
    ("sr", "Serbian"),
    ("sv", "Swedish"),
    ("th", "Thai"),
    ("tl", "Tagalog"),
    ("tr", "Turkish"),
    ("uk", "Ukrainian"),
    ("ur", "Urdu"),
    ("vi", "Vietnamese"),
    ("zh", "Chinese"),
];

pub fn language_name(code: &str) -> &str {
    LANGUAGES.iter().find(|(known, _)| known.eq_ignore_ascii_case(code)).map_or(code, |(_, name)| name)
}

fn find(code: &str) -> Option<&'static str> {
    let code = code.trim().replace('_', "-");
    let known = |code: &str| LANGUAGES.iter().map(|(known, _)| *known).find(|known| known.eq_ignore_ascii_case(code));
    known(&code).or_else(|| known(code.split('-').next()?).filter(|code| *code != "auto"))
}

/// The language to translate from, or "auto".
pub fn source_language(code: &str) -> &'static str {
    find(code).unwrap_or("auto")
}

/// The language to translate to. `reads` is the language of the user, `oddsnap_languages::content_code`, for when none
/// was chosen.
pub fn target_language(code: &str, reads: &str) -> &'static str {
    let code = code.trim();
    let wanted = if code.is_empty() || code.eq_ignore_ascii_case("auto") { reads } else { code };
    find(wanted).filter(|code| *code != "auto").unwrap_or("en")
}

/// What the window with the text says after so many seconds, in English. " (5s)" comes after it.
pub fn busy_text(engine: Engine, seconds: u64) -> &'static str {
    let is_local = engine == Engine::Local;
    match seconds {
        0..=1 if is_local => "Warming local model...",
        0..=1 => "Starting translation...",
        2..=3 if is_local => "Detecting language...",
        2..=3 => "Sending text...",
        4..=6 if is_local => "Generating translation...",
        4..=6 => "Translating...",
        _ if is_local => "Still working locally...",
        _ => "Finishing translation...",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_are_found_by_what_they_are_called() {
        assert_eq!(["", " ", "auto", "AUTO", "de-AT", "pt_BR", "ZH", "xx"].map(source_language), ["auto", "auto", "auto", "auto", "de", "pt", "zh", "auto"]);
        assert_eq!(["", "auto", "fr", "xx"].map(|code| target_language(code, "zh-Hant-TW")), ["zh", "zh", "fr", "en"]);
        assert_eq!(["", "sw-KE", "nb-NO"].map(|reads| target_language("auto", reads)), ["en", "en", "nb"]);
        assert_eq!([language_name("NB"), language_name("xx")], ["Norwegian", "xx"]);
    }
}
