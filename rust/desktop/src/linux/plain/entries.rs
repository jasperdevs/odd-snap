//! Desktop entries: how the menus and the start of a Linux desktop know a program.

pub const ID: &str = "com.jasperdevs.oddsnap";

/// A program that was just built must not take over what belongs to the installed one.
pub fn is_from_a_build(program: &str) -> bool {
    ["/target/", "/bin/Debug/", "/bin/Release/", "/obj/"].iter().any(|part| program.contains(part))
}

fn text(program: &str) -> String {
    // As the desktop entry specification wants it: in quotes, and those characters escaped for the text and once more.
    let program = program.replace('\\', "\\\\\\\\").replace('"', "\\\\\"").replace('`', "\\\\`").replace('$', "\\\\$").replace('%', "%%");
    format!(
        "[Desktop Entry]\nType=Application\nName=OddSnap\nComment=Screenshots, recordings and text from the screen\nExec=\"{program}\"\n\
         Icon={ID}\nTerminal=false\nCategories=Utility;Graphics;\nStartupWMClass=OddSnap\nKeywords=screenshot;capture;record;gif;ocr;\n"
    )
}

/// KDE gives pictures of the screen to programs that say in an entry that they take them. It is not the one in the menu,
/// because the user can turn that off, and because the program inside of an AppImage is somewhere else every time.
pub fn for_kde_pictures(program: &str, interface: &str) -> String {
    text(program) + &format!("NoDisplay=true\nX-KDE-DBUS-Restricted-Interfaces={interface}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_escaped_twice() {
        let entry = text("/home/a b/100% $x`\"\\.AppImage");
        assert!(entry.contains("\nExec=\"/home/a b/100%% \\\\$x\\\\`\\\\\"\\\\\\\\.AppImage\"\n"), "{entry}");
        assert!(entry.ends_with("\nKeywords=screenshot;capture;record;gif;ocr;\n"));
        assert!(for_kde_pictures("/a", "x.y").ends_with(";\nNoDisplay=true\nX-KDE-DBUS-Restricted-Interfaces=x.y\n"));
    }

    #[test]
    fn builds_are_known_by_their_folder() {
        assert!(is_from_a_build("/home/a/odd-snap/rust/target/release/oddsnap"));
        assert!(!is_from_a_build("/home/a/Apps/OddSnap-Linux-x64.AppImage"));
        assert!(!is_from_a_build("/tmp/.mount_OddSnapX/usr/bin/oddsnap"));
    }
}
