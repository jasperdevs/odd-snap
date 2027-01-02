//! The files that tell Linux and macOS about the program, letter for letter as the C# version writes them.

use crate::names::Names;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Menu,
    Startup,
}

/// For the menu of a Linux desktop, or for starting with it.
pub fn desktop(names: &Names, program: &str, entry: Entry) -> String {
    // As the desktop entry specification wants it: in quotes, and those characters escaped for the text and once more.
    let program = program.replace('\\', r"\\\\").replace('"', r#"\\""#).replace('`', r"\\`").replace('$', r"\\$").replace('%', "%%");
    let (title, id) = (&names.title, names.id());
    let last = match entry {
        Entry::Menu => "Keywords=screenshot;capture;record;gif;ocr;",
        Entry::Startup => "X-GNOME-Autostart-enabled=true",
    };
    format!(
        "[Desktop Entry]\nType=Application\nName={title}\nComment=Screenshots, recordings and text from the screen\nExec=\"{program}\"\n\
         Icon={id}\nTerminal=false\nCategories=Utility;Graphics;\nStartupWMClass={title}\n{last}\n"
    )
}

/// For starting with macOS.
pub fn agent(names: &Names, program: &str) -> String {
    let mut escaped = program.to_owned();
    LETTERS.iter().for_each(|(letter, name)| escaped = escaped.replace(*letter, name));
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{escaped}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>ProcessType</key>
    <string>Interactive</string>
</dict>
</plist>
"#,
        names.id()
    )
}

/// `&` comes first, because the others are written with it.
const LETTERS: [(char, &str); 5] = [('&', "&amp;"), ('<', "&lt;"), ('>', "&gt;"), ('"', "&quot;"), ('\'', "&apos;")];

/// The program that a desktop entry starts, without what is behind it.
pub fn program_of_desktop(text: &str) -> Option<String> {
    let line = text.lines().find_map(|line| line.trim_start().strip_prefix("Exec")?.trim_start().strip_prefix('='))?.trim();
    // First what every text of an entry has, and then the quotes.
    let mut letters = Vec::new();
    let mut rest = line.chars().peekable();
    while let Some(letter) = rest.next() {
        if letter == '\\' && rest.peek() == Some(&'\\') {
            rest.next();
        }
        letters.push(letter);
    }
    let is_quoted = letters.first() == Some(&'"');
    let mut program = String::new();
    let mut letters = letters.into_iter().skip(usize::from(is_quoted));
    while let Some(letter) = letters.next() {
        match letter {
            '"' if is_quoted => break,
            ' ' if !is_quoted => break,
            '\\' if is_quoted => program.extend(letters.next()),
            letter => program.push(letter),
        }
    }
    Some(program.replace("%%", "%"))
}

pub fn program_of_agent(text: &str) -> Option<String> {
    let (_, rest) = text.split_once("<key>ProgramArguments</key>")?;
    let mut program = rest.split_once("<string>")?.1.split_once("</string>")?.0.to_owned();
    LETTERS.iter().rev().for_each(|(letter, name)| program = program.replace(name, &letter.to_string()));
    Some(program)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ODD: [&str; 4] = ["/home/a b/100% $x`\"\\.AppImage", r"/a\\b\", "/a&b/<c>'\"&amp;.app/Contents/MacOS/OddSnap", "/Größe/日本%%s"];

    /// Copied from what the C# version writes.
    #[test]
    fn a_desktop_entry_is_the_one_of_the_c_sharp_version() {
        let names = Names::oddsnap();
        let menu = desktop(&names, "/home/a/OddSnap.AppImage", Entry::Menu);
        assert_eq!(
            menu,
            "[Desktop Entry]\nType=Application\nName=OddSnap\nComment=Screenshots, recordings and text from the screen\n\
             Exec=\"/home/a/OddSnap.AppImage\"\nIcon=com.jasperdevs.oddsnap\nTerminal=false\nCategories=Utility;Graphics;\n\
             StartupWMClass=OddSnap\nKeywords=screenshot;capture;record;gif;ocr;\n"
        );
        let startup = desktop(&names, "/home/a/OddSnap.AppImage", Entry::Startup);
        assert_eq!(startup, menu.replace("Keywords=screenshot;capture;record;gif;ocr;", "X-GNOME-Autostart-enabled=true"));
        assert!(desktop(&names, ODD[0], Entry::Menu).contains("\nExec=\"/home/a b/100%% \\\\$x\\\\`\\\\\"\\\\\\\\.AppImage\"\n"));
    }

    /// The lines of the C# source, so that a change there is noticed.
    #[test]
    fn the_source_of_the_c_sharp_version_has_the_same_lines() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/OddSnap.Desktop/Services/UninstallService.cs");
        let source = std::fs::read_to_string(path).unwrap();
        let names = Names::oddsnap();
        let lines = |text: &str| text.lines().map(|line| line.trim().to_owned()).collect::<Vec<_>>();
        let theirs = |start: &str, end: &str| {
            let from = source.find(start).unwrap();
            let to = from + source[from..].find(end).unwrap() + end.len();
            lines(&source[from..to])
        };
        let id = names.id();
        let entry: Vec<_> = theirs("[Desktop Entry]", "StartupWMClass=OddSnap").iter().map(|line| line.replace("{quoted}", "\"/a\"").replace("{Id}", &id)).collect();
        assert_eq!(lines(&desktop(&names, "/a", Entry::Menu))[..entry.len()], entry);
        let agent_there: Vec<_> =
            theirs("<?xml", "</plist>").iter().map(|line| line.replace("{SecurityElement.Escape(program)}", "/a").replace("{Id}", &id)).collect();
        assert_eq!(lines(&agent(&names, "/a")), agent_there);
    }

    #[test]
    fn the_program_is_read_back() {
        let names = Names::oddsnap();
        for program in ODD {
            assert_eq!(program_of_desktop(&desktop(&names, program, Entry::Startup)).as_deref(), Some(program));
            assert_eq!(program_of_agent(&agent(&names, program)).as_deref(), Some(program));
        }
        assert_eq!(program_of_desktop("[Desktop Entry]\nExec = /usr/bin/oddsnap --quiet\n").as_deref(), Some("/usr/bin/oddsnap"));
        assert_eq!(program_of_desktop("[Desktop Entry]\nName=x"), None);
        assert_eq!(program_of_agent("<plist/>"), None);
    }
}
