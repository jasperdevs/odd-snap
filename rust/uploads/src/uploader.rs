use crate::destination::Destination;
use crate::hosts::{FailedHosts, Round};
use crate::request::{file_name, upload_seconds, Answer, Client, Failure, Limits, Outcome, Request, Response, Stop};
use crate::settings::Settings;
use crate::text::{blank, english, format, Translate};
use crate::{cloud, public, s3, server};
use std::cell::Cell;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

/// Keep one for as long as the app runs, because it remembers which free hosts are down.
pub struct Uploader {
    client: Box<dyn Client + Send + Sync>,
    translate: Box<Translate>,
    failed_hosts: FailedHosts,
}

/// One upload that is running.
pub(crate) struct Job<'a> {
    client: &'a dyn Client,
    pub limits: Limits,
    last_status: Cell<Option<u16>>,
    pub file: &'a Path,
    pub name: String,
    pub size: u64,
    pub settings: &'a Settings,
    pub now: SystemTime,
}

impl Job<'_> {
    pub fn send(&self, request: &Request) -> Result<Response, Failure> {
        let response = self.client.send(request, &self.limits)?;
        self.last_status.set(Some(response.status));
        Ok(response)
    }

    pub fn ask(&self, request: &Request) -> Result<Answer, Failure> {
        self.send(request)?.answer()
    }

    /// For when it only matters if it worked: nothing then, or else the answer.
    pub fn refused(&self, request: &Request) -> Result<Option<Answer>, Failure> {
        let response = self.send(request)?;
        if response.ok() {
            Ok(None)
        } else {
            response.answer().map(Some)
        }
    }

    pub fn client(&self) -> &dyn Client {
        self.client
    }
}

impl Uploader {
    pub fn new(client: impl Client + Send + Sync + 'static) -> Self {
        Self { client: Box::new(client), translate: Box::new(english), failed_hosts: FailedHosts::default() }
    }

    pub fn with_translation(self, translate: impl Fn(&str) -> String + Send + Sync + 'static) -> Self {
        Self { translate: Box::new(translate), ..self }
    }

    /// Waits until it is done, so it needs its own thread.
    pub fn upload(&self, file: &Path, to: Destination, settings: &Settings, stop: &Stop) -> Outcome {
        self.upload_to(file, to, settings, stop, false)
    }

    /// Puts the image where Google Lens can find it. `google_lens_url` makes the page to open from the link.
    pub fn upload_for_google_lens(&self, file: &Path, settings: &Settings, stop: &Stop) -> Outcome {
        self.try_hosts(&Round::google_lens(settings.ai_chat_destination), file, settings, stop)
    }

    fn try_hosts(&self, round: &Round, file: &Path, settings: &Settings, stop: &Stop) -> Outcome {
        round.run(&self.failed_hosts, &Instant::now, stop, &*self.translate, &mut |host, stop| {
            self.upload_to(file, host, settings, stop, true)
        })
    }

    fn upload_to(&self, file: &Path, to: Destination, settings: &Settings, stop: &Stop, others_to_try: bool) -> Outcome {
        if stop.is_over() {
            return Outcome::error("Upload canceled.");
        }
        let size = match std::fs::metadata(file) {
            Ok(about) if about.is_file() => about.len(),
            _ => return Outcome::error("The file to upload is missing. Save the capture again or choose an existing file."),
        };
        if size == 0 {
            return Outcome::error("The file to upload is empty. Save the capture again and retry.");
        }
        let most = to.max_size(file);
        if size > most {
            let mb = |bytes: u64| (bytes / (1024 * 1024)).to_string();
            let parts = [&mb(size), to.name(), &format!("{}MB", mb(most))];
            return Outcome::error(format(&*self.translate, "File too large ({0}MB). {1} limit is {2}.", &parts));
        }
        if to == Destination::AiChat {
            return Outcome::error("AI Redirects uses browser redirects instead of host upload.");
        }
        if let Some(error) = to.setup_error(settings, &*self.translate) {
            return Outcome { provider_name: to.name().to_owned(), ..Outcome::error(error) };
        }
        if let Some(error) = to.security_error(settings) {
            return Outcome::error(error);
        }
        if to == Destination::TempHosts {
            return self.try_hosts(&Round::free(size), file, settings, stop);
        }

        let end = Instant::now() + Duration::from_secs(upload_seconds(120, size));
        let job = Job {
            client: &*self.client,
            limits: Limits::new(size, others_to_try, stop.until(end)),
            last_status: Cell::new(None),
            file,
            name: file_name(file),
            size,
            settings,
            now: SystemTime::now(),
        };
        let outcome = match to {
            Destination::Imgur => public::imgur(&job),
            Destination::ImgBb => public::imgbb(&job),
            Destination::Catbox => public::catbox(&job),
            Destination::Litterbox => public::litterbox(&job),
            Destination::Gyazo => public::gyazo(&job),
            Destination::FileIo => public::file_io(&job),
            Destination::Uguu => public::uguu(&job),
            Destination::TmpFiles => public::tmpfiles(&job),
            Destination::Gofile => public::gofile(&job),
            Destination::ImgPile => public::imgpile(&job),
            Destination::Dropbox => cloud::dropbox(&job),
            Destination::GoogleDrive => cloud::google_drive(&job),
            Destination::OneDrive => cloud::onedrive(&job),
            Destination::AzureBlob => cloud::azure_blob(&job),
            Destination::GitHub => cloud::github(&job),
            Destination::Immich => cloud::immich(&job),
            Destination::Ftp => server::ftp(&job),
            Destination::Sftp => server::sftp(&job),
            Destination::WebDav => server::webdav(&job),
            Destination::CustomHttp => server::custom(&job),
            Destination::S3Compatible => s3::upload(&job),
            Destination::None | Destination::TransferSh | Destination::AiChat | Destination::TempHosts => {
                Ok(Outcome::error("No upload destination configured"))
            }
        };
        match outcome {
            Ok(outcome) if outcome.success => outcome,
            // A host that is broken or busy, not one that refuses this file or these credentials.
            Ok(outcome) => Outcome { host_failed: job.last_status.get().is_some_and(|status| status >= 500 || status == 429), ..outcome },
            Err(_) if stop.is_over() => Outcome::error("Upload canceled."),
            Err(failure) => self.explain(failure, to),
        }
    }

    fn explain(&self, failure: Failure, to: Destination) -> Outcome {
        let with_name = |key: &str| format(&*self.translate, key, &[to.name()]);
        let host_failed = matches!(failure, Failure::TimedOut | Failure::Unreachable);
        let error = match failure {
            Failure::TimedOut => with_name("{0} upload timed out. Check your connection and try again."),
            Failure::Unreachable => with_name("{0} could not be reached. Check your connection and try again."),
            Failure::File(error) => match error.kind() {
                // Windows has another number for a folder that is gone.
                io::ErrorKind::NotFound if cfg!(windows) && error.raw_os_error() == Some(3) => {
                    "The upload file folder no longer exists. Save the capture again or choose another folder.".to_owned()
                }
                io::ErrorKind::NotFound => "The file to upload is missing. Save the capture again or choose an existing file.".to_owned(),
                io::ErrorKind::PermissionDenied => "OddSnap does not have permission to read the file for upload.".to_owned(),
                _ => "OddSnap could not read the file for upload. Make sure it is not locked by another app and retry.".to_owned(),
            },
            Failure::Other(error) if blank(&error) => with_name("{0} upload failed."),
            Failure::Other(error) => error,
        };
        Outcome { host_failed, ..Outcome::error(error) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Script, TempFile};
    use Destination as To;

    fn upload(script: &Script, file: &Path, to: To, settings: &Settings) -> Outcome {
        Uploader::new(script.clone()).upload(file, to, settings, &Stop::default())
    }

    #[test]
    fn nothing_is_sent_that_can_not_work() {
        let script = Script::new([]);
        let file = TempFile::new("a.png", b"1");
        let settings = Settings { webdav_url: "http://a.example".into(), webdav_username: "me".into(), ..Settings::default() };
        let error = |file: &Path, to| upload(&script, file, to, &settings).error;
        assert_eq!(error(Path::new("no such file"), To::Catbox), "The file to upload is missing. Save the capture again or choose an existing file.");
        assert_eq!(error(TempFile::new("a.png", b"").path(), To::Catbox), "The file to upload is empty. Save the capture again and retry.");
        assert_eq!(error(file.path(), To::AiChat), "AI Redirects uses browser redirects instead of host upload.");
        assert_eq!(error(file.path(), To::WebDav), "WebDAV uploads require an HTTPS URL.");
        let outcome = upload(&script, file.path(), To::ImgBb, &settings);
        assert_eq!((outcome.provider_name.as_str(), outcome.host_failed), ("ImgBB", false));

        let large = TempFile::new("a.png", b"");
        std::fs::File::options().write(true).open(large.path()).unwrap().set_len(21 << 20).unwrap();
        let uploader = Uploader::new(script.clone()).with_translation(|text| text.replace("limit is", "neemt"));
        assert_eq!(uploader.upload(large.path(), To::Imgur, &settings, &Stop::default()).error, "File too large (21MB). Imgur neemt 20MB.");

        let stop = Stop::default();
        stop.cancel();
        assert_eq!(uploader.upload(file.path(), To::Catbox, &settings, &stop).error, "Upload canceled.");
        assert_eq!(script.asked().len(), 0);
    }

    #[test]
    fn says_what_went_wrong_and_who_failed() {
        let file = TempFile::new("a.png", b"1");
        let error = |failure: Failure| {
            let outcome = upload(&Script::new([Err(failure)]), file.path(), To::Catbox, &Settings::default());
            (outcome.error, outcome.host_failed)
        };
        assert_eq!(error(Failure::TimedOut), ("Catbox upload timed out. Check your connection and try again.".into(), true));
        assert_eq!(error(Failure::Unreachable), ("Catbox could not be reached. Check your connection and try again.".into(), true));
        assert_eq!(error(Failure::Other(String::new())), ("Catbox upload failed.".into(), false));
        let (text, host) = error(Failure::File(io::ErrorKind::PermissionDenied.into()));
        assert!(text.contains("permission") && !host);

        for (status, host_failed) in [(503, true), (429, true), (200, false), (401, false), (415, false)] {
            let outcome = upload(&Script::answers([(status, "no")]), file.path(), To::Catbox, &Settings::default());
            assert_eq!((outcome.success, outcome.host_failed, outcome.is_rate_limit), (false, host_failed, status == 429));
        }
    }

    #[test]
    fn the_next_free_host_gets_the_file() {
        let file = TempFile::new("a.png", b"1");
        let script = Script::answers([
            (503, "busy"),
            (200, r#"{"data":{"url":"https://tmpfiles.org/1/a.png"}}"#),
            (200, r#"{"data":{"url":"https://tmpfiles.org/2/a.png"}}"#),
        ]);
        let uploader = Uploader::new(script.clone());
        let upload = || uploader.upload(file.path(), To::TempHosts, &Settings::default(), &Stop::default());
        let outcome = upload();
        assert_eq!((outcome.url.as_str(), outcome.provider_name.as_str()), ("https://tmpfiles.org/dl/1/a.png", "tmpfiles.org"));
        assert_eq!(upload().url, "https://tmpfiles.org/dl/2/a.png");
        let asked: Vec<_> = script.asked().iter().map(|request| request.url.split('/').nth(2).unwrap().to_owned()).collect();
        assert_eq!(asked, ["litterbox.catbox.moe", "tmpfiles.org", "tmpfiles.org"]);
    }

    #[test]
    fn google_lens_skips_hosts_without_setup() {
        let file = TempFile::new("a.png", b"1");
        let script = Script::answers([(200, "https://litter.catbox.moe/a.png")]);
        let settings = Settings { ai_chat_destination: To::Dropbox, ..Settings::default() };
        let outcome = Uploader::new(script.clone()).upload_for_google_lens(file.path(), &settings, &Stop::default());
        assert_eq!((outcome.provider_name.as_str(), script.asked().len()), ("Litterbox", 1));
    }
}
