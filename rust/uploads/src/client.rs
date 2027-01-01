//! The real connections: HTTP with the TLS of the system, FTP with TLS, and SFTP.

use crate::request::{Client, Failure, FtpUpload, Limits, Request, Response, SftpUpload, Stop, ASK_FIRST};
use native_tls::TlsConnector;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use suppaftp::types::{FileType, FtpError, Mode};
use suppaftp::{NativeTlsConnector, NativeTlsFtpStream};
use ureq::config::AutoHeaderValue;
use ureq::http::{header, HeaderName, HeaderValue};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::{Agent, SendBody};
use url::Url;

#[cfg(test)]
#[path = "client_tests.rs"]
mod tests;

pub struct Internet;

const USER_AGENT: &str = "OddSnap/1.0";
/// The same as in .NET.
const MOST_REDIRECTS: usize = 50;
const PIECE: usize = 64 * 1024;

fn other(error: impl std::fmt::Display) -> Failure {
    Failure::Other(error.to_string())
}

/// No timeout of the system can be zero, or longer than some weeks.
fn within(limit: Duration, limits: &Limits) -> Result<Duration, Failure> {
    let limit = limit.min(limits.stop.left());
    if limit.is_zero() || limits.stop.is_over() {
        Err(Failure::TimedOut)
    } else {
        Ok(limit.max(Duration::from_millis(1)))
    }
}

impl Client for Internet {
    fn send(&self, request: &Request, limits: &Limits) -> Result<Response, Failure> {
        let mut url = Url::parse(&request.url).map_err(other)?;
        let mut method = request.method;
        let mut has_body = !request.body.is_empty();
        let mut authorized = true;
        for _ in 0..MOST_REDIRECTS {
            let hop = Hop { request, url: &url, method, has_body, authorized };
            let response = hop.send(limits)?;
            if !matches!(response.status, 300..=303 | 307 | 308) {
                return Ok(response);
            }
            let next = response.location.as_deref().and_then(|location| url.join(location).ok());
            // It never goes on without encryption.
            let next = next.filter(|next| next.scheme() == "https" || (next.scheme() == "http" && url.scheme() == "http"));
            let Some(next) = next else { return Ok(response) };
            if response.status == 303 || (response.status < 303 && method == "POST") {
                method = "GET";
                has_body = false;
            }
            // The password is only for the first server.
            authorized = false;
            url = next;
        }
        Err(Failure::Unreachable)
    }

    fn ftp(&self, upload: &FtpUpload, limits: &Limits) -> Result<(), Failure> {
        // Before connecting, so a file that can't be read is not a problem of the server.
        let file = oddsnap_core::patient::open(upload.file).map_err(Failure::File)?;
        send_ftp(upload, file, limits, TlsConnector::new().map_err(other)?)
    }

    fn sftp(&self, upload: &SftpUpload, limits: &Limits) -> Result<(), Failure> {
        let file = oddsnap_core::patient::open(upload.file).map_err(Failure::File)?;
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(other)?;
        runtime.block_on(async {
            let stopped = async {
                while !limits.stop.is_over() {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            };
            tokio::select! {
                done = send_sftp(upload, file, limits) => done,
                () = stopped => Err(Failure::TimedOut),
            }
        })
    }
}

/// One request to one address.
struct Hop<'a> {
    request: &'a Request,
    url: &'a Url,
    method: &'static str,
    has_body: bool,
    authorized: bool,
}

impl Hop<'_> {
    /// A server that can't handle the question gets the request again without it.
    fn send(&self, limits: &Limits) -> Result<Response, Failure> {
        if self.has_body && self.request.ask_first {
            let watch = Watch::default();
            match self.send_once(limits, true, &watch) {
                Ok(response) if watch.started() || !matches!(response.status, 400 | 417) => return Ok(response),
                Ok(_) => {}
                // It hung up on the question.
                Err(Failure::Unreachable) if !watch.started() => {}
                Err(failure) => return Err(failure),
            }
        }
        self.send_once(limits, false, &Watch::default())
    }

    fn send_once(&self, limits: &Limits, ask: bool, watch: &Watch) -> Result<Response, Failure> {
        let mut request = ureq::http::Request::builder().method(self.method).uri(self.url.as_str());
        let content = |name: &str| name.to_ascii_lowercase().starts_with("content-");
        for (name, value) in &self.request.headers {
            if (content(name) && !self.has_body) || (name.eq_ignore_ascii_case("authorization") && !self.authorized) {
                continue;
            }
            let name = HeaderName::from_bytes(name.as_bytes()).map_err(other)?;
            request = request.header(name, HeaderValue::from_bytes(value.as_bytes()).map_err(other)?);
        }
        let body = if self.has_body {
            let (length, body) = self.request.open_body().map_err(Failure::File)?;
            request = request.header(header::CONTENT_LENGTH, length);
            if ask && length > ASK_FIRST {
                request = request.header(header::EXPECT, "100-continue");
            }
            SendBody::from_owned_reader(Watched { body, watch: watch.clone(), stop: limits.stop.clone() })
        } else {
            SendBody::none()
        };
        let request = request.body(body).map_err(other)?;

        let gap = Some(within(limits.gap, limits)?);
        let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
        // A new one for each request. They are rare, and canceling one ends all of its connections.
        let agent: Agent = Agent::config_builder()
            .tls_config(tls)
            .proxy(crate::proxy::of(self.url))
            .user_agent(USER_AGENT)
            .accept(AutoHeaderValue::None)
            .accept_encoding(AutoHeaderValue::None)
            .http_status_as_error(false)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .timeout_global(Some(within(Duration::from_secs(u32::MAX.into()), limits)?))
            .timeout_resolve(gap)
            .timeout_connect(gap)
            .timeout_per_write(gap)
            .timeout_per_read(Some(limits.answer))
            .build()
            .into();
        // Windows doesn't notice this while it waits for an answer. Then it ends when the answer comes or takes too long.
        let canceled = agent.clone();
        limits.stop.when_canceled(move || canceled.shutdown());

        let response = agent.run(request).map_err(|error| match watch.file_error() {
            Some(error) => Failure::File(error),
            None => failure(error),
        })?;
        let header = |name| response.headers().get(name).and_then(|value| value.to_str().ok()).map(str::to_owned);
        Ok(Response {
            status: response.status().as_u16(),
            location: header(header::LOCATION),
            length: header(header::CONTENT_LENGTH).and_then(|length| length.parse().ok()),
            body: Box::new(Answer(response.into_body().into_reader())),
        })
    }
}

fn failure(error: ureq::Error) -> Failure {
    match error {
        ureq::Error::Timeout(_) => Failure::TimedOut,
        ureq::Error::Io(error) if error.kind() == io::ErrorKind::TimedOut => Failure::TimedOut,
        ureq::Error::BadUri(_) | ureq::Error::Http(_) => other(error),
        _ => Failure::Unreachable,
    }
}

/// Knows if any of the body was sent, and if reading it was the problem.
#[derive(Clone, Default)]
struct Watch(Arc<(AtomicBool, Mutex<Option<io::Error>>)>);

impl Watch {
    fn started(&self) -> bool {
        self.0 .0.load(Ordering::Relaxed)
    }

    fn file_error(&self) -> Option<io::Error> {
        self.0 .1.lock().unwrap().take()
    }
}

struct Watched {
    body: Box<dyn Read + Send>,
    watch: Watch,
    stop: Stop,
}

impl Read for Watched {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        self.watch.0 .0.store(true, Ordering::Relaxed);
        if self.stop.is_over() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.body.read(out).map_err(|error| {
            let kind = error.kind();
            *self.watch.0 .1.lock().unwrap() = Some(error);
            kind.into()
        })
    }
}

/// Timeouts of ureq are hidden inside of another error.
struct Answer<R>(R);

impl<R: Read> Read for Answer<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        self.0.read(out).map_err(|error| match ureq::Error::from(error) {
            ureq::Error::Timeout(_) => io::ErrorKind::TimedOut.into(),
            error => error.into_io(),
        })
    }
}

fn connect(host: &str, port: u16, limits: &Limits) -> io::Result<TcpStream> {
    let mut last = io::ErrorKind::NotFound.into();
    for address in (host, port).to_socket_addrs()? {
        let left = within(limits.gap.min(Duration::from_secs(15)), limits).map_err(|_| io::ErrorKind::TimedOut)?;
        match TcpStream::connect_timeout(&address, left) {
            Ok(stream) => {
                set_limits(&stream, limits)?;
                return Ok(stream);
            }
            Err(error) => last = error,
        }
    }
    Err(last)
}

fn set_limits(stream: &TcpStream, limits: &Limits) -> io::Result<()> {
    let left = within(limits.gap, limits).map_err(|_| io::ErrorKind::TimedOut)?;
    stream.set_read_timeout(Some(left))?;
    stream.set_write_timeout(Some(left))
}

fn ftp_failure(error: FtpError) -> Failure {
    match error {
        FtpError::ConnectionError(error) if matches!(error.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) => Failure::TimedOut,
        FtpError::ConnectionError(_) => Failure::Unreachable,
        error => other(error),
    }
}

fn send_ftp(upload: &FtpUpload, mut file: File, limits: &Limits, tls: TlsConnector) -> Result<(), Failure> {
    let stream = connect(&upload.host, upload.port, limits).map_err(|error| ftp_failure(FtpError::ConnectionError(error)))?;
    let to_close = stream.try_clone().map_err(other)?;
    limits.stop.when_canceled(move || {
        let _ = to_close.shutdown(std::net::Shutdown::Both);
    });
    let (gap, stop) = (limits.gap, limits.stop.clone());
    // The login never goes over a connection that isn't encrypted: without TLS on the server this fails.
    let mut ftp = NativeTlsFtpStream::connect_with_stream(stream)
        .and_then(|ftp| ftp.into_secure(NativeTlsConnector::from(tls), &upload.host))
        .map_err(ftp_failure)?
        .passive_stream_builder(move |address| {
            let limits = Limits { gap, answer: gap, stop: stop.clone() };
            connect(&address.ip().to_string(), address.port(), &limits).map_err(FtpError::ConnectionError)
        });
    ftp.login(upload.username, upload.password).map_err(ftp_failure)?;
    ftp.transfer_type(FileType::Binary).map_err(ftp_failure)?;

    let folder = upload.remote_path.rsplit_once('/').map_or("", |(folder, _)| folder);
    if !folder.is_empty() && ftp.cwd(folder).is_err() {
        // One after another. Those that are there already refuse, and if one can't be made the upload says so.
        for (end, _) in folder.match_indices('/').skip(1).chain([(folder.len(), "")]) {
            let _ = ftp.mkdir(&folder[..end]);
        }
    }

    // Servers behind a router often tell an address that only works inside.
    ftp.set_passive_nat_workaround(true);
    ftp.set_mode(Mode::ExtendedPassive);
    let mut data = match ftp.put_with_stream(&upload.remote_path) {
        Err(FtpError::UnexpectedResponse(_)) => {
            ftp.set_mode(Mode::Passive);
            ftp.put_with_stream(&upload.remote_path)
        }
        data => data,
    }
    .map_err(ftp_failure)?;
    let mut piece = vec![0; PIECE];
    loop {
        within(limits.gap, limits)?;
        let read = file.read(&mut piece).map_err(Failure::File)?;
        if read == 0 {
            break;
        }
        data.write_all(&piece[..read]).map_err(|error| ftp_failure(FtpError::ConnectionError(error)))?;
    }
    data.finish().map_err(ftp_failure)?;
    let _ = ftp.quit();
    Ok(())
}

/// Only talks to the server with the key that the user wrote down.
struct KnownServer {
    fingerprint: String,
    refused: Arc<AtomicBool>,
}

impl russh::client::Handler for KnownServer {
    type Error = russh::Error;

    async fn check_server_key(&mut self, key: &russh::keys::PublicKeyOrCertificate) -> Result<bool, russh::Error> {
        let key = key.public_key().to_bytes()?;
        let same = crate::request::hex(&Sha256::digest(key)) == self.fingerprint;
        self.refused.store(!same, Ordering::Relaxed);
        Ok(same)
    }
}

async fn send_sftp(upload: &SftpUpload<'_>, mut file: File, limits: &Limits) -> Result<(), Failure> {
    use russh_sftp::client::{error::Error as SftpError, Config, SftpSession};
    use russh_sftp::protocol::OpenFlags;
    use tokio::io::AsyncWriteExt;

    // Kept as long as SSH.NET waited.
    let setup = Duration::from_secs(30);
    let refused = Arc::new(AtomicBool::new(false));
    let known = KnownServer { fingerprint: upload.fingerprint.clone(), refused: refused.clone() };
    // The usual order of keys is the same as in SSH.NET, so the fingerprint is of the same key.
    let mut config = russh::client::Config::default();
    config.nodelay = true;
    let connecting = russh::client::connect(Arc::new(config), (upload.host, upload.port), known);
    let mut session = tokio::time::timeout(setup, connecting).await.map_err(|_| Failure::TimedOut)?.map_err(|error| match error {
        _ if refused.load(Ordering::Relaxed) => other("The host key of the SFTP server doesn't match the fingerprint in Settings -> Uploads."),
        russh::Error::IO(_) => Failure::Unreachable,
        error => other(error),
    })?;

    let starting = async {
        if !session.authenticate_password(upload.username, upload.password).await.map_err(other)?.success() {
            return Err(other("Permission denied (password)."));
        }
        let channel = session.channel_open_session().await.map_err(other)?;
        channel.request_subsystem(true, "sftp").await.map_err(other)?;
        let config = Config { request_timeout_secs: limits.gap.as_secs().max(1), ..Config::default() };
        SftpSession::new_with_config(channel.into_stream(), config).await.map_err(other)
    };
    let sftp = tokio::time::timeout(setup, starting).await.map_err(|_| Failure::TimedOut)??;
    let flags = OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE;
    let mut remote = sftp.open_with_flags(upload.remote_path.as_str(), flags).await.map_err(|error| match error {
        SftpError::Timeout => Failure::TimedOut,
        error => other(error),
    })?;

    let mut piece = vec![0; PIECE];
    loop {
        let read = file.read(&mut piece).map_err(Failure::File)?;
        // The last pieces are only confirmed at the end, and the end is what says that the file is whole.
        let sending = async {
            if read == 0 {
                remote.shutdown().await
            } else {
                remote.write_all(&piece[..read]).await
            }
        };
        tokio::time::timeout(if read == 0 { limits.answer } else { limits.gap }, sending)
            .await
            .map_err(|_| Failure::TimedOut)?
            .map_err(other)?;
        if read == 0 {
            break;
        }
    }
    let _ = sftp.close().await;
    let _ = session.disconnect(russh::Disconnect::ByApplication, "", "").await;
    Ok(())
}
