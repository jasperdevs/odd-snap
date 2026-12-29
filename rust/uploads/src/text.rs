//! Texts: for addresses, from answers and for errors.

use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde_json::Value;

/// Gives the text of the chosen language for an English one. Only texts with a part to fill in are translated here;
/// the others stay English, and are looked up when they are shown.
pub type Translate = dyn Fn(&str) -> String + Send + Sync;

pub fn english(text: &str) -> String {
    text.to_owned()
}

/// Puts the parts where `{0}`, `{1}` and so on are.
pub fn format(translate: &Translate, key: &str, parts: &[&str]) -> String {
    let text = translate(key);
    let mut out = String::new();
    let mut rest = text.as_str();
    // In one pass, so a part that has "{1}" in it stays as it is.
    while let Some(start) = rest.find('{') {
        let part = rest[start + 1..].split_once('}').and_then(|(number, after)| Some((*parts.get(number.parse::<usize>().ok()?)?, after)));
        out.push_str(&rest[..start]);
        rest = match part {
            Some((part, after)) => {
                out.push_str(part);
                after
            }
            None => {
                out.push('{');
                &rest[start + 1..]
            }
        };
    }
    out + rest
}

pub(crate) fn blank(text: &str) -> bool {
    text.trim().is_empty()
}

pub(crate) fn or<'a>(text: &'a str, usual: &'a str) -> &'a str {
    if blank(text) {
        usual
    } else {
        text
    }
}

pub(crate) fn start(text: &str, letters: usize) -> &str {
    text.char_indices().nth(letters).map_or(text, |(end, _)| &text[..end])
}

const ESCAPED: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'_').remove(b'.').remove(b'~');

/// For one part of an address.
pub(crate) fn escape(text: &str) -> String {
    utf8_percent_encode(text, ESCAPED).to_string()
}

/// File names can have #, % and ?, which mean something else in an address.
pub(crate) fn escape_path(path: &str) -> String {
    path.split('/').map(escape).collect::<Vec<_>>().join("/")
}

/// A text of an answer that is there and not empty.
pub(crate) fn text_at<'a>(json: &'a Value, path: &[&str]) -> Option<&'a str> {
    path.iter().try_fold(json, |json, name| json.get(name))?.as_str().filter(|text| !blank(text))
}

/// What the service says is wrong, in the many ways that they say it.
pub(crate) fn http_error(service: &str, status: u16, body: &str, json: &Value) -> String {
    if status == 429 {
        return format!("{service} rate limit reached");
    }
    let paths: [&[&str]; 7] =
        [&["error", "message"], &["data", "error"], &["data", "error", "message"], &["meta", "msg"], &["message"], &["error_summary"], &["error"]];
    if let Some(message) = paths.iter().find_map(|path| text_at(json, path)) {
        return message.to_owned();
    }
    let body = body.trim();
    if body.starts_with('<') {
        return match status {
            403 => format!("{service} rejected the upload (forbidden or missing approval)"),
            401 => format!("{service} rejected the credentials"),
            400 => format!("{service} rejected the upload request"),
            404 => format!("{service} upload endpoint was not found"),
            _ => format!("{service} returned an HTML error page ({status})"),
        };
    }
    if body.is_empty() {
        format!("{service} error: {}", status_name(status))
    } else {
        start(body, 180).to_owned()
    }
}

/// The names of .NET, as the C# app shows them.
pub(crate) fn status_name(status: u16) -> String {
    let name = match status {
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        203 => "NonAuthoritativeInformation",
        204 => "NoContent",
        205 => "ResetContent",
        206 => "PartialContent",
        300 => "MultipleChoices",
        301 => "MovedPermanently",
        302 => "Found",
        303 => "SeeOther",
        304 => "NotModified",
        307 => "TemporaryRedirect",
        308 => "PermanentRedirect",
        400 => "BadRequest",
        401 => "Unauthorized",
        402 => "PaymentRequired",
        403 => "Forbidden",
        404 => "NotFound",
        405 => "MethodNotAllowed",
        406 => "NotAcceptable",
        407 => "ProxyAuthenticationRequired",
        408 => "RequestTimeout",
        409 => "Conflict",
        410 => "Gone",
        411 => "LengthRequired",
        412 => "PreconditionFailed",
        413 => "RequestEntityTooLarge",
        414 => "RequestUriTooLong",
        415 => "UnsupportedMediaType",
        416 => "RequestedRangeNotSatisfiable",
        417 => "ExpectationFailed",
        421 => "MisdirectedRequest",
        422 => "UnprocessableEntity",
        423 => "Locked",
        424 => "FailedDependency",
        426 => "UpgradeRequired",
        428 => "PreconditionRequired",
        429 => "TooManyRequests",
        431 => "RequestHeaderFieldsTooLarge",
        451 => "UnavailableForLegalReasons",
        500 => "InternalServerError",
        501 => "NotImplemented",
        502 => "BadGateway",
        503 => "ServiceUnavailable",
        504 => "GatewayTimeout",
        505 => "HttpVersionNotSupported",
        507 => "InsufficientStorage",
        508 => "LoopDetected",
        511 => "NetworkAuthenticationRequired",
        _ => return status.to_string(),
    };
    name.to_owned()
}

/// "1.5 MB"
pub(crate) fn size(bytes: u64) -> String {
    for (unit, name) in [(1 << 30, "GB"), (1 << 20, "MB"), (1 << 10, "KB")] {
        if bytes >= unit {
            let number = format!("{:.1}", bytes as f64 / unit as f64);
            return format!("{} {name}", number.trim_end_matches(".0"));
        }
    }
    format!("{bytes} bytes")
}

/// Makes an error short enough to show. Some hosts answer with a whole web page.
pub fn clean_error(error: &str) -> String {
    if blank(error) {
        return "Unknown error".to_owned();
    }
    if !(error.contains('<') && error.contains('>')) {
        // As much as what a service answers is cut to.
        return shorten(error, 180);
    }
    let title = error.split("<title>").skip(1).find_map(|rest| rest.split_once("</title>").map(|(title, _)| title));
    if let Some(title) = title.filter(|title| !title.is_empty() && !title.contains('<')) {
        return title.trim().to_owned();
    }
    let mut text = String::new();
    let mut rest = error;
    while let Some((before, tag)) = rest.split_once('<') {
        text.push_str(before);
        match tag.split_once('>') {
            Some((inside, after)) if !inside.is_empty() => {
                text.push(' ');
                rest = after;
            }
            _ => {
                text.push('<');
                rest = tag;
            }
        }
    }
    text.push_str(rest);
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        "Server returned an error".to_owned()
    } else {
        shorten(&text, 120)
    }
}

fn shorten(text: &str, letters: usize) -> String {
    let short = start(text, letters);
    if short.len() < text.len() {
        format!("{short}...")
    } else {
        text.to_owned()
    }
}

/// The C# file that this has to stay the same as, until it is gone.
#[cfg(test)]
pub(crate) fn app_source(name: &str) -> Option<String> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/OddSnap/Services/");
    std::fs::read_to_string(format!("{folder}{name}")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_of_any_shape_is_shown() {
        for (body, expected) in [
            (r#"{"error":{"message":"Bad key"}}"#, "Bad key"),
            (r#"{"error":"invalid_grant"}"#, "invalid_grant"),
            (r#"{"error_summary":"path/conflict","error":{".tag":"path"}}"#, "path/conflict"),
            (r#"{"data":{"error":{"message":"Too large","code":1}}}"#, "Too large"),
            (r#"{"message":"Sha wasn't supplied"}"#, "Sha wasn't supplied"),
            (r#"{"message":5}"#, r#"{"message":5}"#),
            (r#"["no"]"#, r#"["no"]"#),
        ] {
            assert_eq!(http_error("Host", 400, body, &serde_json::from_str(body).unwrap()), expected);
        }
        let error = |status, body: &str| http_error("Host", status, body, &Value::Null);
        assert_eq!(error(429, "slow down"), "Host rate limit reached");
        assert_eq!(error(401, " <html>"), "Host rejected the credentials");
        assert_eq!(error(502, "<html>"), "Host returned an HTML error page (502)");
        assert_eq!(error(503, ""), "Host error: ServiceUnavailable");
        assert_eq!(error(400, &"é".repeat(300)), "é".repeat(180));
    }

    #[test]
    fn file_names_fit_in_addresses() {
        assert_eq!(escape_path("Shots/50% #1?"), "Shots/50%25%20%231%3F");
        assert_eq!(escape_path("/plain/name.png"), "/plain/name.png");
        assert_eq!(escape("a+b=é~"), "a%2Bb%3D%C3%A9~");
    }

    #[test]
    fn parts_are_filled_in_once() {
        assert_eq!(format(&english, "{0} of {1}, {2} {x}", &["{1}", "b"]), "{1} of b, {2} {x}");
        assert_eq!(format(&|_: &str| "{1} {0}!".to_owned(), "", &["a", "b"]), "b a!");
    }

    #[test]
    fn long_errors_and_web_pages_get_short() {
        assert_eq!(clean_error(" "), "Unknown error");
        assert_eq!(clean_error("<html><title> Too big </title><p>x</p>"), "Too big");
        assert_eq!(clean_error("<p>Not</p>\n <b>now</b>"), "Not now");
        assert_eq!(clean_error("<p></p>"), "Server returned an error");
        assert_eq!(clean_error(&"a".repeat(181)), "a".repeat(180) + "...");
        assert_eq!(size(1 << 20), "1 MB");
        assert_eq!((size(1536), size(5)), ("1.5 KB".to_owned(), "5 bytes".to_owned()));
    }
}
