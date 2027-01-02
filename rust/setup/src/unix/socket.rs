//! How a later start speaks to the program that runs. .NET makes its pipes this way, so the C# version is understood too.

use std::io::{BufRead, BufReader, Read, Result};
use std::path::{Path, PathBuf};

/// The longest path that a socket can have, without the zero at its end.
#[cfg(unix)]
pub const LONGEST_PATH: usize = if cfg!(target_os = "macos") { 103 } else { 107 };
const LONGEST: u64 = 64 * 1024;

/// Only what can be in the name of a file.
pub fn safe(user: &str) -> String {
    user.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect()
}

/// `name` is the one of Windows, with the user at its end. The temporary folder of a Mac is so deep that the path can be
/// too long. There the C# version could not listen at all, so nobody knows the other name.
pub fn path(temporary: &Path, name: &str, longest: usize) -> PathBuf {
    let usual = temporary.join(format!("CoreFxPipe_{name}"));
    if usual.as_os_str().len() <= longest {
        return usual;
    }
    let number = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |sum, byte| (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    temporary.join(format!("OddSnap_{number:016x}"))
}

/// One line. Empty when someone only looked whether anybody is there.
pub fn read(from: impl Read) -> Result<String> {
    let mut message = Vec::new();
    BufReader::new(from.take(LONGEST)).read_until(b'\n', &mut message)?;
    Ok(String::from_utf8_lossy(&message).trim_end_matches(['\r', '\n']).to_owned())
}

pub fn line(message: &str) -> Vec<u8> {
    format!("{message}\n").into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{Asked, Command};

    #[test]
    fn the_socket_is_the_one_of_the_c_sharp_version() {
        let name = format!("{}{}", crate::Names::oddsnap().pipe, safe("jörg.b"));
        assert_eq!(path(Path::new("/tmp"), &name, 107), Path::new("/tmp/CoreFxPipe_OddSnapScreenshotTool_Activation_jörg_b"));
    }

    #[test]
    fn a_path_that_is_too_long_gets_a_short_name() {
        let folder = Path::new("/var/folders/zz/zyxvpxvq6csfxvn_n0000000000000/T");
        let short = |user: &str| path(folder, &format!("OddSnapScreenshotTool_Activation_{user}"), 103);
        assert!(short("a").to_string_lossy().contains("CoreFxPipe_"));
        let long = short("somebody-with-a-long-name");
        assert!(long.as_os_str().len() <= 103 && long != short("somebody-with-another-name") && long == short("somebody-with-a-long-name"));
    }

    #[test]
    fn what_was_asked_arrives() {
        let asked = Asked { command: Command::PinLast, picture: Some("/home/a/Größe 日本 .png".into()) };
        let sent = line(&asked.message());
        assert_eq!(Asked::from_message(&read(&sent[..]).unwrap()), Some(asked));
        assert_eq!(read(&b"fullscreen\r\nmore"[..]).unwrap(), "fullscreen");
        assert_eq!(read(&b""[..]).unwrap(), "");
        assert_eq!(read(&vec![b'a'; 100_000][..]).unwrap().len(), 64 * 1024);
    }
}
