//! Google Translate. The key is part of the address, so nothing that has the address may be shown or logged.

use crate::{other, Error, Result};
use oddsnap_uploads::{Client, Failure, Limits, Piece, Request, Stop};
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde_json::Value;
use std::io::Read;
use std::time::{Duration, Instant};

pub const TOO_SLOW: &str = "Translation did not finish. Check your connection or try a shorter selection.";
const LONGEST: Duration = Duration::from_secs(30);
const MOST: u64 = 1024 * 1024;
const PLAIN: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'_').remove(b'.').remove(b'~');

fn encode(text: &str) -> String {
    utf8_percent_encode(text, PLAIN).to_string()
}

pub fn translate(client: &dyn Client, text: &str, from: &str, to: &str, key: &str, stop: &Stop) -> Result<String> {
    let done = ask(client, text, from, to, key, stop);
    done.map_err(|error| match error {
        _ if stop.is_over() => Error::Stopped,
        Error::Stopped => other(TOO_SLOW),
        // An answer can repeat what was asked.
        Error::Other(text) => other(text.replace(key, "[redacted]").replace(&encode(key), "[redacted]")),
    })
}

fn ask(client: &dyn Client, text: &str, from: &str, to: &str, key: &str, stop: &Stop) -> Result<String> {
    let mut form = vec![("q", text), ("target", to)];
    if !from.eq_ignore_ascii_case("auto") {
        form.push(("source", from));
    }
    form.push(("format", "text"));
    let form: Vec<String> = form.into_iter().map(|(name, value)| format!("{name}={}", encode(value).replace("%20", "+"))).collect();
    let request = Request {
        method: "POST",
        url: format!("https://translation.googleapis.com/language/translate/v2?key={}", encode(key)),
        headers: vec![("Content-Type".to_owned(), "application/x-www-form-urlencoded".to_owned())],
        body: vec![Piece::Text(form.join("&"))],
        ask_first: false,
    };
    let limits = Limits { gap: LONGEST, answer: LONGEST, stop: stop.until(Instant::now() + LONGEST) };
    let response = client.send(&request, &limits).map_err(|failure| match failure {
        Failure::TimedOut => Error::Stopped,
        Failure::Unreachable => other("Google Translate could not be reached."),
        Failure::File(error) => error.into(),
        Failure::Other(text) => Error::Other(text),
    })?;
    if let Some(length) = response.length.filter(|length| *length > MOST) {
        return Err(other(format!("Response is {:.1} MB, above the 1 MB limit.", length as f64 / MOST as f64)));
    }
    let mut answer = Vec::new();
    response.body.take(MOST + 1).read_to_end(&mut answer).map_err(|_| if limits.stop.is_over() { Error::Stopped } else { other("Google Translate could not be reached.") })?;
    if answer.len() as u64 > MOST {
        return Err(other("Response exceeded the 1 MB limit."));
    }
    let answer = String::from_utf8_lossy(&answer);
    if !(200..300).contains(&response.status) {
        return Err(other(problem(&answer).unwrap_or_else(|| format!("Google Translate request failed ({}).", response.status))));
    }
    let answer: Value = serde_json::from_str(&answer).map_err(|_| other("Google Translate gave an answer that can't be read."))?;
    let text = answer.pointer("/data/translations/0/translatedText").ok_or_else(|| other("Google Translate gave an answer that can't be read."))?;
    Ok(text.as_str().unwrap_or_default().to_owned())
}

fn problem(answer: &str) -> Option<String> {
    let json: Value = serde_json::from_str(answer).unwrap_or_default();
    match (json.get("error"), json.pointer("/error/message").and_then(Value::as_str)) {
        (_, Some(message)) => Some(message.to_owned()),
        (Some(error), None) => Some(error.to_string()),
        (None, None) => Some(answer.trim().to_owned()).filter(|text| !text.is_empty()),
    }
}
