//! The way out that the system has for a network, such as that of a company or a school. .NET asked the system for it too.

#[cfg(any(windows, target_os = "macos", test))]
use std::net::Ipv4Addr;
use url::{Host, Url};
use ureq::Proxy;

/// None to connect to the server itself. Can take seconds when the network has to be asked.
pub fn of(url: &Url) -> Option<Proxy> {
    // What is written in the environment counts first, also that there is none for some servers.
    if let Some(proxy) = Proxy::try_from_env() {
        return Some(proxy);
    }
    if is_this_pc(url) {
        return None;
    }
    system::of(url)
}

fn is_this_pc(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(name)) => name.eq_ignore_ascii_case("localhost") || name.to_ascii_lowercase().ends_with(".localhost"),
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        None => true,
    }
}

#[cfg(any(windows, test))]
fn parts(list: &str) -> impl Iterator<Item = &str> {
    list.split(|c: char| c == ';' || c.is_whitespace()).filter(|part| !part.is_empty())
}

/// From "proxy:8080", or "http=one:80;https=two:80", where each is only for that kind of address.
#[cfg(any(windows, test))]
fn choose(list: &str, scheme: &str) -> Option<Proxy> {
    let own = parts(list).find_map(|part| part.split_once('=').filter(|(kind, _)| kind.eq_ignore_ascii_case(scheme)).map(|(_, proxy)| proxy));
    let address = own.or_else(|| parts(list).find(|part| !part.contains('=')))?;
    let whole = if address.contains("://") { address.to_owned() } else { format!("http://{address}") };
    Proxy::new(&whole).ok()
}

/// Whether the list of servers that need none has this one: "*.example.com", "10.*", and "<local>" for names without a dot.
#[cfg(any(windows, target_os = "macos", test))]
fn goes_around<'a>(mut list: impl Iterator<Item = &'a str>, url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default().trim_matches(['[', ']']).to_ascii_lowercase();
    let port = url.port_or_known_default().map(|port| port.to_string());
    list.any(|entry| {
        if entry.eq_ignore_ascii_case("<local>") {
            return !host.contains(['.', ':']);
        }
        if let Some((network, bits)) = entry.split_once('/').filter(|(network, _)| !network.ends_with(':')) {
            return is_in(network, bits, &host);
        }
        let entry = entry.to_ascii_lowercase();
        let entry = match entry.split_once("://") {
            Some((scheme, _)) if scheme != url.scheme() => return false,
            Some((_, rest)) => rest,
            None => &entry,
        };
        let name = match entry.rsplit_once(':') {
            Some((name, end)) if !name.contains(':') => {
                if Some(end) != port.as_deref() {
                    return false;
                }
                name
            }
            _ => entry.trim_matches(['[', ']']),
        };
        fits(name.as_bytes(), host.as_bytes())
    })
}

/// "10.0.0.0/8", or "169.254/16" as macOS writes it.
#[cfg(any(windows, target_os = "macos", test))]
fn is_in(network: &str, bits: &str, host: &str) -> bool {
    let whole = format!("{network}{}", ".0".repeat(3_usize.saturating_sub(network.matches('.').count())));
    let (Ok(network), Ok(host), Ok(bits @ 0..=32)) = (whole.parse::<Ipv4Addr>(), host.parse::<Ipv4Addr>(), bits.parse::<u32>()) else { return false };
    let mask = u32::MAX.checked_shl(32 - bits).unwrap_or(0);
    u32::from(network) & mask == u32::from(host) & mask
}

/// A star is for any letters.
#[cfg(any(windows, target_os = "macos", test))]
fn fits(pattern: &[u8], text: &[u8]) -> bool {
    let (mut p, mut t, mut star) = (0, 0, None);
    while t < text.len() {
        if p < pattern.len() && pattern[p] == b'*' {
            star = Some((p, t));
            p += 1;
        } else if p < pattern.len() && pattern[p] == text[t] {
            (p, t) = (p + 1, t + 1);
        } else if let Some((at, from)) = star {
            star = Some((at, from + 1));
            (p, t) = (at + 1, from + 1);
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|letter| *letter == b'*')
}

#[cfg(windows)]
mod system {
    use super::*;
    use std::ptr::null;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{GetLastError, GlobalFree};
    use windows_sys::Win32::Networking::WinHttp::*;

    /// Most networks have nothing to find, and looking takes a while. The same as in .NET.
    const LOOK_AGAIN: Duration = Duration::from_secs(120);
    static FOUND_NOTHING: Mutex<Option<Instant>> = Mutex::new(None);

    /// A text of Windows that is given back.
    struct Text(*mut u16);

    impl Text {
        fn read(&self) -> Option<String> {
            if self.0.is_null() {
                return None;
            }
            // SAFETY: Windows ends its texts with a zero.
            let text = unsafe {
                let length = (0..).take_while(|i| *self.0.add(*i) != 0).count();
                String::from_utf16_lossy(std::slice::from_raw_parts(self.0, length))
            };
            Some(text).filter(|text| !text.trim().is_empty())
        }
    }

    impl Drop for Text {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: Windows made it for this program, and nobody else has it.
                unsafe { GlobalFree(self.0.cast()) };
            }
        }
    }

    struct Session(*mut core::ffi::c_void);

    impl Drop for Session {
        fn drop(&mut self) {
            // SAFETY: it is open.
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    pub fn of(url: &Url) -> Option<Proxy> {
        let mut chosen = WINHTTP_CURRENT_USER_IE_PROXY_CONFIG::default();
        // SAFETY: Windows fills it, and the texts are given back below.
        if unsafe { WinHttpGetIEProxyConfigForCurrentUser(&mut chosen) } == 0 {
            return None;
        }
        let [script, list, around] = [chosen.lpszAutoConfigUrl, chosen.lpszProxy, chosen.lpszProxyBypass].map(Text);
        let script = script.read();
        if chosen.fAutoDetect != 0 && may_look() {
            match ask(url, None) {
                Ok(answer) => return answer,
                Err(ERROR_WINHTTP_AUTODETECTION_FAILED) => *FOUND_NOTHING.lock().unwrap() = Some(Instant::now()),
                Err(_) => {}
            }
        }
        if let Some(Ok(answer)) = script.map(|script| ask(url, Some(&script))) {
            return answer;
        }
        let list = list.read()?;
        if goes_around(parts(&around.read().unwrap_or_default()), url) { None } else { choose(&list, url.scheme()) }
    }

    fn may_look() -> bool {
        FOUND_NOTHING.lock().unwrap().is_none_or(|when| when.elapsed() > LOOK_AGAIN)
    }

    /// What the script of the network says, which is at this address or has to be found. An error is its number.
    fn ask(url: &Url, script: Option<&str>) -> Result<Option<Proxy>, u32> {
        let script = script.map(wide);
        // Without what only the server may know.
        let mut plain = url.clone();
        let _ = (plain.set_username(""), plain.set_password(None));
        plain.set_fragment(None);
        plain.set_query(None);
        let address = wide(plain.as_str());
        let mut options = WINHTTP_AUTOPROXY_OPTIONS::default();
        match &script {
            Some(script) => (options.dwFlags, options.lpszAutoConfigUrl) = (WINHTTP_AUTOPROXY_CONFIG_URL, script.as_ptr()),
            None => (options.dwFlags, options.dwAutoDetectFlags) = (WINHTTP_AUTOPROXY_AUTO_DETECT, WINHTTP_AUTO_DETECT_TYPE_DHCP | WINHTTP_AUTO_DETECT_TYPE_DNS_A),
        }
        let mut answer = WINHTTP_PROXY_INFO::default();
        // SAFETY: all texts live longer than the calls, and the session is closed at the end.
        unsafe {
            let session = WinHttpOpen(null(), WINHTTP_ACCESS_TYPE_NO_PROXY, null(), null(), 0);
            if session.is_null() {
                return Err(GetLastError());
            }
            let session = Session(session);
            WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 10_000);
            let mut is_known = WinHttpGetProxyForUrl(session.0, address.as_ptr(), &mut options, &mut answer) != 0;
            if !is_known && GetLastError() == ERROR_WINHTTP_LOGIN_FAILURE {
                options.fAutoLogonIfChallenged = 1;
                is_known = WinHttpGetProxyForUrl(session.0, address.as_ptr(), &mut options, &mut answer) != 0;
            }
            if !is_known {
                return Err(GetLastError());
            }
        }
        let [list, _around] = [answer.lpszProxy, answer.lpszProxyBypass].map(Text);
        let list = list.read().filter(|_| answer.dwAccessType == WINHTTP_ACCESS_TYPE_NAMED_PROXY);
        Ok(list.and_then(|list| choose(&list, url.scheme())))
    }
}

#[cfg(target_os = "macos")]
mod system {
    use super::*;

    pub fn of(url: &Url) -> Option<Proxy> {
        let said = std::process::Command::new("/usr/sbin/scutil").arg("--proxy").output().ok()?;
        from_settings(&String::from_utf8_lossy(&said.stdout), url)
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod system {
    use super::*;

    /// Programs on Linux only look at the environment.
    pub fn of(_url: &Url) -> Option<Proxy> {
        None
    }
}

/// From what macOS lists: "HTTPSEnable : 1", "HTTPSProxy : proxy.example.com", and the servers that need none.
#[cfg(any(target_os = "macos", test))]
fn from_settings(said: &str, url: &Url) -> Option<Proxy> {
    let value = |name: &str| said.lines().find_map(|line| line.trim().split_once(" : ").filter(|(key, _)| *key == name).map(|(_, value)| value.trim()));
    let kind = url.scheme().to_ascii_uppercase();
    if value(&format!("{kind}Enable")) != Some("1") {
        return None;
    }
    let host = url.host_str().unwrap_or_default();
    if value("ExcludeSimpleHostnames") == Some("1") && !host.contains(['.', ':']) {
        return None;
    }
    let listed = said.lines().skip_while(|line| !line.trim().starts_with("ExceptionsList")).skip(1).take_while(|line| line.trim() != "}");
    if goes_around(listed.filter_map(|line| line.trim().split_once(" : ").map(|(_, name)| name.trim())), url) {
        return None;
    }
    let port = value(&format!("{kind}Port")).unwrap_or("80");
    Proxy::new(&format!("http://{}:{port}", value(&format!("{kind}Proxy"))?)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    fn named(proxy: Option<Proxy>) -> Option<String> {
        proxy.map(|proxy| format!("{}:{}", proxy.host(), proxy.port()))
    }

    #[test]
    fn the_proxy_for_a_kind_of_address() {
        for (list, scheme, expected) in [
            ("proxy:8080", "https", Some("proxy:8080")),
            ("http://proxy:8080", "https", Some("proxy:8080")),
            ("http=one:81;https=two:82", "https", Some("two:82")),
            ("http=one:81;https=two:82", "http", Some("one:81")),
            ("HTTPS=http://two:82 three:83", "https", Some("two:82")),
            ("ftp=one:81;three:83", "https", Some("three:83")),
            ("first:1;second:2", "https", Some("first:1")),
            ("http=one:81", "https", None),
            ("", "https", None),
        ] {
            assert_eq!(named(choose(list, scheme)).as_deref(), expected, "{list} {scheme}");
        }
    }

    #[test]
    fn some_servers_need_none() {
        let list = "*.example.com;10.*;<local>;exact.org;https://safe.net;ported.net:8443";
        for (address, expected) in [
            ("https://a.example.com/x", true),
            ("https://example.com/", false),
            ("https://10.1.2.3/", true),
            ("https://110.1.2.3/", false),
            ("http://intranet/", true),
            ("https://EXACT.org/", true),
            ("https://not-exact.org/", false),
            ("https://safe.net/", true),
            ("http://safe.net/", false),
            ("https://ported.net:8443/", true),
            ("https://ported.net/", false),
        ] {
            assert_eq!(goes_around(parts(list), &url(address)), expected, "{address}");
        }
        assert!(!goes_around(parts(""), &url("https://a.com")));
    }

    #[test]
    fn whole_networks_need_none() {
        for (entry, address, expected) in [
            ("10.0.0.0/8", "https://10.1.2.3/", true),
            ("10.0.0.0/8", "https://11.1.2.3/", false),
            ("169.254/16", "https://169.254.9.9/", true),
            ("192.168.1.0/24", "https://192.168.2.1/", false),
            ("0.0.0.0/0", "https://8.8.8.8/", true),
            ("10.0.0.0/8", "https://example.com/", false),
            ("10.0.0.0/99", "https://10.1.2.3/", false),
        ] {
            assert_eq!(goes_around(parts(entry), &url(address)), expected, "{entry} {address}");
        }
    }

    #[test]
    fn this_pc_needs_none() {
        for address in ["http://localhost:80/", "http://127.0.0.1/", "http://[::1]/", "https://a.localhost/"] {
            assert!(is_this_pc(&url(address)), "{address}");
        }
        assert!(!is_this_pc(&url("https://example.com")));
    }

    #[test]
    fn what_macos_lists() {
        let said = "<dictionary> {\n  ExceptionsList : <array> {\n    0 : *.local\n    1 : 169.254/16\n  }\n  ExcludeSimpleHostnames : 1\n  HTTPEnable : 0\n  HTTPSEnable : 1\n  HTTPSPort : 8080\n  HTTPSProxy : proxy.example.com\n}\n";
        let of = |address| named(from_settings(said, &url(address)));
        assert_eq!(of("https://imgur.com/").as_deref(), Some("proxy.example.com:8080"));
        for address in ["http://imgur.com/", "https://mac.local/", "https://printer/"] {
            assert_eq!(of(address), None, "{address}");
        }
        assert_eq!(named(from_settings("<dictionary> {\n}\n", &url("https://imgur.com/"))), None);
    }
}
