//! Remove.bg and Photoroom. The user has an own key for them.

use crate::maker::Maker;
use crate::picture::{copied, read};
use crate::settings::{Provider, Settings};
use crate::{Error, Result, Temporary};
use oddsnap_core::image::Image;
use oddsnap_uploads::{Limits, Piece, Request, Stop};
use std::io::Read;
use std::time::{Duration, Instant};

const LONGEST: Duration = Duration::from_secs(120);
const MOST_BYTES: u64 = 64 * 1024 * 1024;
const MOST_OF_AN_ERROR: u64 = 64 * 1024;

impl Maker<'_> {
    pub(crate) fn cut_online(&self, picture: &Image, settings: &Settings, stop: &Stop) -> Result<Image> {
        let (url, header, key, missing) = match settings.provider {
            Provider::Photoroom => ("https://sdk.photoroom.com/v1/segment", "x-api-key", &settings.photoroom_key, "Photoroom API key not configured"),
            _ => ("https://api.remove.bg/v1.0/removebg", "X-Api-Key", &settings.remove_bg_key, "remove.bg API key not configured"),
        };
        if key.trim().is_empty() {
            return Err(Error::new(missing));
        }
        let file = Temporary::picture(picture, "oddsnap_sticker")?;
        let name = file.0.file_name().unwrap_or_default().to_string_lossy();
        // Nothing else can have this in it: the name of the file is new each time.
        let border = format!("--{name}--");
        let mut text = String::new();
        if settings.provider == Provider::RemoveBg {
            text += &format!("--{border}\r\nContent-Disposition: form-data; name=\"size\"\r\n\r\nauto\r\n");
        }
        text += &format!("--{border}\r\nContent-Disposition: form-data; name=\"image_file\"; filename=\"{name}\"\r\nContent-Type: image/png\r\n\r\n");
        let request = Request {
            method: "POST",
            url: url.to_owned(),
            headers: vec![(header.to_owned(), key.clone()), ("Content-Type".to_owned(), format!("multipart/form-data; boundary=\"{border}\""))],
            body: vec![Piece::Text(text), Piece::File(file.0.clone()), Piece::Text(format!("\r\n--{border}--\r\n"))],
            ask_first: false,
        };
        self.ask(settings.provider.name(), &request, stop)
    }

    fn ask(&self, name: &str, request: &Request, stop: &Stop) -> Result<Image> {
        let late = stop.until(Instant::now() + LONGEST);
        let failed = |failure| if stop.is_over() { Error::Stopped } else { Error::no_answer(name, failure) };
        let response = self.client.send(request, &Limits { gap: LONGEST, answer: LONGEST, stop: late }).map_err(failed)?;
        let status = response.status;
        let worked = (200..300).contains(&status);
        let most = if worked { MOST_BYTES } else { MOST_OF_AN_ERROR };
        let too_large = || Error::new(format!("Response exceeded the {} limit.", if worked { "64 MB" } else { "64 KB" }));
        if response.length.is_some_and(|length| length > most) {
            return Err(too_large());
        }
        let mut bytes = Vec::new();
        response.body.take(most + 1).read_to_end(&mut bytes).map_err(|error| if stop.is_over() { Error::Stopped } else { error.into() })?;
        if bytes.len() as u64 > most {
            return Err(too_large());
        }
        if !worked {
            let said = String::from_utf8_lossy(&bytes);
            return Err(Error::new(match status {
                429 => format!("{name} rate limit reached"),
                _ if said.trim().is_empty() => format!("{name} error: {status}"),
                _ => said.chars().take(180).collect(),
            }));
        }
        if bytes.is_empty() {
            return Err(Error::new(format!("{name} returned an empty image")));
        }
        Ok(copied(&read(&bytes)?))
    }
}
