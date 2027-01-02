//! Names and lists.

use std::path::Path;

/// The cameras in what FFmpeg says when it is asked for the devices of a Mac. It knows them by their names.
pub fn cameras(said: &str) -> Vec<String> {
    let names = said.lines().take_while(|line| !line.contains("audio devices")).filter_map(|line| {
        let (_, rest) = line.split_once("] [")?;
        let (number, name) = rest.split_once("] ")?;
        (!number.is_empty() && number.bytes().all(|digit| digit.is_ascii_digit())).then(|| name.trim_end())
    });
    names.filter(|name| !name.is_empty() && !name.starts_with("Capture screen")).map(str::to_owned).collect()
}

/// Whether macOS lets everyone read this picture. For one of the user it would ask.
pub fn comes_with_the_system(path: &Path) -> bool {
    path.starts_with("/System") || path.starts_with("/Library")
}

/// Pictures that only macOS can read.
pub fn needs_the_system(path: &Path) -> bool {
    let ending = path.extension().map(|ending| ending.to_string_lossy().to_lowercase());
    matches!(ending.as_deref(), Some("heic" | "madesktop" | "tiff" | "tif"))
}

/// The one of the languages that can be read: the chosen one, that of the user, English, or the first there is.
pub fn language<'a>(known: &'a [String], chosen: &str, own: &str) -> Option<&'a String> {
    let start = |tag: &str| tag.split('-').next().unwrap_or("").to_ascii_lowercase();
    let find = |wanted: &str| {
        let same = known.iter().find(|tag| tag.eq_ignore_ascii_case(wanted));
        same.or_else(|| known.iter().find(|tag| start(tag) == start(wanted))).filter(|_| !wanted.is_empty() && wanted != "auto")
    };
    find(chosen.trim()).or_else(|| find(own)).or_else(|| find("en")).or(known.first())
}

pub fn is_right_to_left(language: &str) -> bool {
    matches!(language.split('-').next(), Some("ar" | "ars" | "he" | "fa" | "ur"))
}

/// Where each word starts and how long it is, in halves of letters as macOS counts them.
pub fn words(text: &str) -> Vec<(usize, usize, &str)> {
    let mut words = Vec::new();
    let (mut at, mut seen) = (0, 0);
    for word in text.split_whitespace() {
        let start = seen + text[seen..].find(word).unwrap_or(0);
        at += text[seen..start].encode_utf16().count();
        let length = word.encode_utf16().count();
        words.push((at, length, word));
        at += length;
        seen = start + word.len();
    }
    words
}

/// Left and right as macOS gives them, to the samples of a recording.
pub fn samples(left: &[f32], right: &[f32], channels: u16) -> Vec<u8> {
    let sample = |value: f32| ((value * 32767.0).clamp(-32768.0, 32767.0) as i16).to_le_bytes();
    let frame = |(left, right): (&f32, &f32)| if channels == 1 { vec![(left + right) / 2.0] } else { vec![*left, *right] };
    left.iter().zip(right).flat_map(frame).flat_map(sample).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_cameras_and_no_screens_or_microphones() {
        let said = "[AVFoundation indev @ 0x1] AVFoundation video devices:\n[AVFoundation indev @ 0x1] [0] FaceTime HD Camera \n\
            [AVFoundation indev @ 0x1] [1] Capture screen 0\n[AVFoundation indev @ 0x1] AVFoundation audio devices:\n[AVFoundation indev @ 0x1] [0] Microphone\n: Input/output error";
        assert_eq!(cameras(said), ["FaceTime HD Camera"]);
        assert!(cameras("").is_empty());
    }

    #[test]
    fn pictures_of_the_user_are_not_read() {
        assert!(comes_with_the_system(Path::new("/System/Library/Desktop Pictures/Sonoma.heic")));
        assert!(!comes_with_the_system(Path::new("/Users/me/Library/a.png")) && !comes_with_the_system(Path::new("/SystemOther/a.png")));
        assert_eq!(["a.HEIC", "a.png", "a.madesktop", "a"].map(|name| needs_the_system(Path::new(name))), [true, false, true, false]);
    }

    #[test]
    fn picks_a_language() {
        let known = ["en-US", "fr-FR", "pt-BR", "zh-Hans"].map(str::to_owned);
        let pick = |chosen, own| language(&known, chosen, own).map(String::as_str);
        assert_eq!([pick("fr-FR", "en-US"), pick("auto", "pt-PT"), pick("xx", "yy"), pick("ZH-HANS", "")], ["fr-FR", "pt-BR", "en-US", "zh-Hans"].map(Some));
        assert_eq!(language(&known[1..], "", ""), Some(&known[1]));
        assert_eq!(language(&[], "en", "en"), None);
        assert!(is_right_to_left("ar-SA") && !is_right_to_left("en-US"));
    }

    #[test]
    fn words_are_counted_in_halves_of_letters() {
        assert_eq!(words("a  😀b a"), [(0, 1, "a"), (3, 3, "😀b"), (7, 1, "a")]);
        assert!(words("  ").is_empty());
    }

    #[test]
    fn sound_becomes_whole_numbers() {
        let two = |bytes: Vec<u8>| bytes.chunks_exact(2).map(|two| i16::from_le_bytes([two[0], two[1]])).collect::<Vec<_>>();
        assert_eq!(two(samples(&[0.0, 2.0], &[-1.0, 0.5], 2)), [0, -32767, 32767, 16383]);
        assert_eq!(two(samples(&[0.5], &[-0.5], 1)), [0]);
    }
}
