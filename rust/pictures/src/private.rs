//! Recognizes private info by its shape: email addresses, phone, card and bank numbers, IP addresses, passwords and
//! keys. Names and street addresses have no shape, so those still need to be typed in.

use fancy_regex::{Error, Regex};
use std::ops::Range;
use std::sync::LazyLock;

macro_rules! pattern {
    ($name:ident, $pattern:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pattern).expect("the pattern is right"));
    };
}

// Recognition reads @ as a similar symbol now and then, and puts spaces around it.
pattern!(EMAIL, r"(?i)[\w.+%-]+\s?(?:@|©|®|\(a\))\s?[\w-]+(?:\s?\.\s?[\w-]+)*\s?\.\s?[a-z]{2,}");
pattern!(KNOWN_KEY, r"(?:(?<![a-z0-9])(?:sk|pk|rk|ghp|gho|ghu|ghs|github_pat|glpat|xox[abeprs]|hf|npm|dop_v1|whsec|shpat)\s?[-_]\s?|\bAKIA|\bASIA|\bAIza|\bya29\.|\beyJ)[A-Za-z0-9_.\-]{8,}");
pattern!(LABELED, r"(?i)\b(?:password|passcode|passwort|contrase\w{1,3}a|mot de passe|pin(?: code)?|secret|api[ _-]?key|access[ _-]?key|token|otp|cvv|cvc|security code|phone|tel|telephone|mobile|cell)\b\s*[:=]\s*(?<value>\S+(?:[ -]\d+)*)");
pattern!(LONG_TOKEN, r"(?<![\w./\\-])[A-Za-z0-9_\-]{24,}(?![\w./\\-])");
pattern!(BANK_ACCOUNT, r"\b[A-Z]{2}\d{2}(?:\s?[A-Z0-9]{4}){3,7}(?:\s?[A-Z0-9]{1,3})?\b");
pattern!(DIGITS, r"(?<![\w.,:/-])\+?\(?\d[\d ().\-–/]{6,26}\d(?![\w:%/]|[.,-]\d)");
pattern!(ADDRESS, r"(?<![\w.])\d{1,3}(?:\.\d{1,3}){3}(?![\w.])");
pattern!(SOCIAL_SECURITY, r"^\d{3}-\d{2}-\d{4}$");
pattern!(DATE, r"^\d{1,4}[-./]\d{1,2}[-./]\d{1,4}(?:[ -]+\d.*)?$");

/// Where private info is in a line of recognized text. An error means that it is not known: too hard to tell.
pub fn find(text: &str) -> Result<Vec<Range<usize>>, Error> {
    let mut found = Vec::new();
    let mut search = |pattern: &Regex, group: usize, is_private: &dyn Fn(&str) -> Result<bool, Error>| {
        for one in pattern.captures_iter(text) {
            if let Some(part) = one?.get(group) {
                if is_private(part.as_str())? {
                    found.push(part.range());
                }
            }
        }
        Ok::<(), Error>(())
    };
    search(&EMAIL, 0, &|_| Ok(true))?;
    search(&KNOWN_KEY, 0, &|_| Ok(true))?;
    search(&LABELED, 1, &|_| Ok(true))?;
    search(&LONG_TOKEN, 0, &|value| Ok(looks_random(value)))?;
    search(&BANK_ACCOUNT, 0, &|value| Ok(digits(value).len() >= 10))?;
    search(&DIGITS, 0, &is_private_number)?;
    search(&ADDRESS, 0, &|value| Ok(is_public_address(value)))?;
    Ok(found)
}

fn digits(value: &str) -> Vec<u32> {
    value.chars().filter_map(|c| c.to_digit(10)).collect()
}

fn is_private_number(value: &str) -> Result<bool, Error> {
    if !value.starts_with('0') && value.split('.').count() == 4 && value.split('.').all(|part| part.parse::<u8>().is_ok()) {
        // The address of a computer has a rule of its own.
        return Ok(false);
    }
    let digits = digits(value);
    if (13..=19).contains(&digits.len()) {
        return Ok(passes_card_check(&digits));
    }
    if SOCIAL_SECURITY.is_match(value)? {
        return Ok(true);
    }
    if !(8..=15).contains(&digits.len()) || DATE.is_match(value)? {
        return Ok(false);
    }
    // A plain number can be anything. A phone number is written in groups, or starts with its country.
    let groups: Vec<usize> =
        value.split([' ', '-', '.', '(', ')', '/', '–']).filter(|g| !g.is_empty()).map(|g| g.chars().count()).collect();
    let in_groups = digits.len() >= 9
        && (3..=6).contains(&groups.len())
        && groups[0] <= 5
        && groups[1..].iter().all(|length| (2..=5).contains(length));
    Ok(value.starts_with('+')
        || in_groups
            && (value.contains(['(', '-', '.'])
                || value.contains(' ') && digits[0] == 0
                || groups.len() == 3 && groups[2] == 4))
}

/// The check digit every payment card has.
fn passes_card_check(digits: &[u32]) -> bool {
    let sum: u32 = digits.iter().rev().enumerate().map(|(i, digit)| if i % 2 == 0 { *digit } else { digit * 2 - if *digit > 4 { 9 } else { 0 } }).sum();
    sum.is_multiple_of(10) && digits.iter().any(|digit| *digit != digits[0])
}

/// Upper and lower case and digits all mixed up, unlike a word, a file name or a number.
fn looks_random(value: &str) -> bool {
    let kind = |c: u8| (c.is_ascii_digit(), c.is_ascii_uppercase(), c.is_ascii_lowercase());
    let bytes = value.as_bytes();
    let changes = bytes.windows(2).filter(|pair| kind(pair[0]) != kind(pair[1])).count();
    bytes.iter().any(u8::is_ascii_uppercase)
        && bytes.iter().any(u8::is_ascii_lowercase)
        && bytes.iter().filter(|c| c.is_ascii_digit()).count() >= 2
        && changes >= value.len() / 4
}

fn is_public_address(value: &str) -> bool {
    // A number that starts with 0 counts in eights.
    let part = |part: &str| match part.strip_prefix('0') {
        Some(rest) if !rest.is_empty() => u8::from_str_radix(rest, 8).ok(),
        _ => part.parse().ok(),
    };
    let Some(parts) = value.split('.').map(part).collect::<Option<Vec<u8>>>() else { return false };
    // Home networks all use the same addresses, and 1.2.3.4 is usually a version.
    value.len() >= 11 && !matches!(parts[..], [0 | 10 | 127 | 224.., ..] | [192, 168, ..] | [172, 16..=31, ..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<&str> {
        find(text).unwrap().into_iter().map(|range| &text[range]).collect()
    }

    #[test]
    fn finds_private_info() {
        for (text, expected) in [
            ("Mail jane.doe+home@example.co.uk today", "jane.doe+home@example.co.uk"),
            ("jane.doe @ example.com", "jane.doe @ example.com"), // recognition adds spaces
            ("Call +44 20 7946 0958 now", "+44 20 7946 0958"),
            ("(212) 555-0134", "(212) 555-0134"),
            ("212-555-0134 or later", "212-555-0134"),
            ("06 12 34 56 78", "06 12 34 56 78"),
            ("Phone: 555-0134", "555-0134"),
            ("Card 4242 4242 4242 4242 exp", "4242 4242 4242 4242"),
            ("SSN 078-05-1120", "078-05-1120"),
            ("IBAN DE89 3704 0044 0532 0130 00", "DE89 3704 0044 0532 0130 00"),
            ("Password: hunter2!", "hunter2!"),
            ("key sk-demo-9fK2mQx71LpZ", "sk-demo-9fK2mQx71LpZ"),
            ("ghp_16C7e42F292c6912E7710c838347Ae178B4a", "ghp_16C7e42F292c6912E7710c838347Ae178B4a"),
            ("aws AKIAIOSFODNN7EXAMPLE", "AKIAIOSFODNN7EXAMPLE"),
            ("session x7Kp2QmZ91vTb4LrWs8NcY3d ok", "x7Kp2QmZ91vTb4LrWs8NcY3d"),
            ("from 203.0.113.42 today", "203.0.113.42"),
            // Read by a computer that does not know Spanish.
            ("Contrasefia: flores24", "flores24"),
            ("Contrasena: flores24", "flores24"),
            ("021.345.67.89", "021.345.67.89"),
        ] {
            assert!(found(text).contains(&expected), "{text}: {:?}", found(text));
        }
    }

    #[test]
    fn leaves_everything_else() {
        for text in [
            "Updated 2026-12-06 21:13:05",
            "On 06.12.2026 at 9:00",
            "12/6/2026 8:12 PM",
            "Total: 1,299.00 of 12,500.50",
            "1920 x 1080, 60 fps, 48000 Hz",
            "Order 1234567890123456", // fails the card check
            "Windows 10.0.26300.1 build",
            "Router at 192.168.1.1 or 127.0.0.1",
            "Version 4.19.0.2",
            "commit 9175a5d8f3b2c1e0a4d7f6b5c8e9a0d1f2b3c4d5",
            "C:\\Users\\Sam\\Pictures\\Screenshot2026December06Final.png",
            "https://example.com/articles/How-To-Grow-Tomatoes-2026",
            "InternationalizationConfigurationService",
            "the token was lost and the pin fell down",
            "Save 20% on 3 items, 4.5 stars",
            "10 20 30 40 50 60",
        ] {
            assert_eq!(found(text), [""; 0], "{text}");
        }
    }
}
