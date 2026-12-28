//! What can be asked with "OddSnap.exe fullscreen" and the like, and how it reaches the OddSnap that runs already.
//! The C# version speaks the same way, so either can pass something on to the other.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    OpenSettings,
    Capture,
    Fullscreen,
    ActiveWindow,
    LastRegion,
    CopyOnly,
    Text,
    Color,
    Scan,
    Sticker,
    Scroll,
    Record,
    RecordGif,
    /// The last capture, or the picture that is given.
    PinLast,
    Toolbar,
    History,
    RecentCaptures,
    OpenPicture,
    EditCopied,
    PinCopied,
}

/// The first word is what the running OddSnap is told.
const WORDS: [(Command, &[&str]); 20] = [
    (Command::OpenSettings, &["open-settings", "settings"]),
    (Command::Capture, &["capture", "area"]),
    (Command::Fullscreen, &["fullscreen", "screen"]),
    (Command::ActiveWindow, &["window"]),
    (Command::LastRegion, &["last"]),
    (Command::CopyOnly, &["copy"]),
    (Command::Text, &["text", "ocr"]),
    (Command::Color, &["color", "colour"]),
    (Command::Scan, &["scan", "qr"]),
    (Command::Sticker, &["sticker"]),
    (Command::Scroll, &["scroll"]),
    (Command::Record, &["record"]),
    (Command::RecordGif, &["gif"]),
    (Command::PinLast, &["pin"]),
    (Command::Toolbar, &["toolbar"]),
    (Command::History, &["history"]),
    (Command::RecentCaptures, &["recent"]),
    (Command::OpenPicture, &["open", "edit"]),
    (Command::EditCopied, &["paste"]),
    (Command::PinCopied, &["pin-copied"]),
];

const PICTURES: [&str; 6] = ["png", "jpg", "jpeg", "bmp", "webp", "gif"];

#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub command: Command,
    /// The file to do it with.
    pub picture: Option<PathBuf>,
}

impl Asked {
    /// The first word that is a command, written plain, or as --word or /word, and the first picture. A picture
    /// alone, as from "Open with", is opened.
    pub fn from_arguments(arguments: &[String]) -> Option<Self> {
        let command = arguments.iter().find_map(|argument| command(argument.trim_start_matches(['-', '/'])));
        // As a full path: the OddSnap that runs has another current folder.
        let picture = arguments.iter().map(Path::new).find(|path| is_picture(path)).and_then(|path| std::path::absolute(path).ok());
        let command = command.or(picture.as_ref().map(|_| Command::OpenPicture))?;
        Some(Self { command, picture })
    }

    /// `|` can't be in the name of a file.
    pub fn message(&self) -> String {
        let word = WORDS.iter().find(|(command, _)| *command == self.command).map_or("", |(_, words)| words[0]);
        match &self.picture {
            Some(picture) => format!("{word}|{}", picture.display()),
            None => word.to_owned(),
        }
    }

    pub fn from_message(message: &str) -> Option<Self> {
        let (word, picture) = match message.split_once('|') {
            Some((word, picture)) => (word, Some(PathBuf::from(picture))),
            None => (message, None),
        };
        Some(Self { command: command(word)?, picture })
    }
}

fn command(word: &str) -> Option<Command> {
    WORDS.iter().find(|(_, words)| words.iter().any(|other| other.eq_ignore_ascii_case(word))).map(|(command, _)| *command)
}

fn is_picture(path: &Path) -> bool {
    path.extension().is_some_and(|ending| PICTURES.iter().any(|picture| ending.eq_ignore_ascii_case(picture)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(arguments: &[&str]) -> Option<Asked> {
        Asked::from_arguments(&arguments.iter().map(|&a| a.to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn a_word_after_the_program_is_a_command() {
        for (word, command) in [
            ("fullscreen", Command::Fullscreen),
            ("--window", Command::ActiveWindow),
            ("/settings", Command::OpenSettings),
            ("--settings", Command::OpenSettings),
            ("OCR", Command::Text),
            ("gif", Command::RecordGif),
        ] {
            assert_eq!(asked(&[word]), Some(Asked { command, picture: None }));
        }
        assert_eq!(asked(&["--quiet", "scroll"]).unwrap().command, Command::Scroll);
        for nothing in [&[][..], &["--post-install"], &["--uninstall"], &["notes.txt"]] {
            assert_eq!(asked(nothing), None);
        }
    }

    #[test]
    fn a_picture_is_passed_on_with_its_full_path() {
        let pin = asked(&["pin", "my shot.PNG"]).unwrap();
        assert_eq!(pin, Asked { command: Command::PinLast, picture: Some(std::path::absolute("my shot.PNG").unwrap()) });
        assert_eq!(Asked::from_message(&pin.message()), Some(pin));
        assert_eq!(asked(&["a.png"]).unwrap().command, Command::OpenPicture);
    }

    #[test]
    fn every_command_arrives_as_itself() {
        for (command, _) in WORDS {
            let asked = Asked { command, picture: None };
            assert_eq!(Asked::from_message(&asked.message()), Some(asked));
        }
        assert_eq!(Asked::from_message(""), None);
        assert_eq!(Asked::from_message("nothing|a.png"), None);
    }
}
