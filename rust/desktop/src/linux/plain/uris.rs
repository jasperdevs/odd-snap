//! Files as addresses.

/// Letters, digits and a few signs stay, everything else gets a % as in RFC 3986.
pub fn escape(text: &[u8]) -> String {
    text.iter()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(*byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// The parts of a path, without its slashes.
pub fn escape_path(path: &[u8]) -> String {
    path.split(|byte| *byte == b'/').map(escape).collect::<Vec<_>>().join("/")
}

pub fn of_path(path: &[u8]) -> String {
    format!("file://{}", escape_path(path))
}

/// The bytes of a path from an address, or from a path itself. None for a page or a file of another computer.
pub fn path(uri: &str) -> Option<Vec<u8>> {
    let uri = uri.trim();
    if uri.starts_with('/') {
        return Some(uri.as_bytes().to_vec());
    }
    let rest = uri.strip_prefix("file:")?;
    let path = match rest.strip_prefix("//") {
        Some(rest) => {
            let start = rest.find('/')?;
            if !matches!(&rest[..start], "" | "localhost") {
                return None;
            }
            &rest[start..]
        }
        None => rest,
    };
    // Some portals write four slashes.
    let path = format!("/{}", path.trim_start_matches('/'));
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.as_bytes();
    while let [first, others @ ..] = rest {
        let code = (*first == b'%').then(|| std::str::from_utf8(others.get(..2)?).ok().and_then(|code| u8::from_str_radix(code, 16).ok())).flatten();
        bytes.push(code.unwrap_or(*first));
        rest = &others[if code.is_some() { 2 } else { 0 }..];
    }
    Some(bytes)
}

/// The files in a list that was dropped or copied. It has one on each line, and comments.
pub fn paths(list: &str) -> Vec<Vec<u8>> {
    list.lines().filter(|line| !line.starts_with('#')).filter_map(path).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_come_back() {
        for name in ["/tmp/a b/100%.png", "/home/ü/日本.png", "/a#b?c"] {
            let uri = of_path(name.as_bytes());
            assert!(uri.is_ascii() && !uri[7..].contains([' ', '#', '?']), "{uri}");
            assert_eq!(path(&uri).unwrap(), name.as_bytes());
        }
        assert_eq!(of_path(b"/a b"), "file:///a%20b");
    }

    #[test]
    fn odd_addresses_are_read_too() {
        let text = |uri| path(uri).map(|bytes| String::from_utf8(bytes).unwrap());
        assert_eq!(text("file:////tmp/x.png").as_deref(), Some("/tmp/x.png"));
        assert_eq!(text("file://localhost/x%2").as_deref(), Some("/x%2"));
        assert_eq!(text("file:/x").as_deref(), Some("/x"));
        assert_eq!(text("/usr/x%20y").as_deref(), Some("/usr/x%20y"));
        assert_eq!([text("https://a/b"), text("file://other/b"), text("")], [None, None, None]);
        assert_eq!(paths("# from a program\r\nfile:///a\r\nhttps://b/c\r\nfile:///d\r\n"), [b"/a", b"/d"]);
    }
}
