//! Small servers on this PC play the hosts. Nothing goes on the internet.

use super::*;
use crate::testing::TempFile;
use native_tls::{Identity, TlsAcceptor};
use std::io::{BufRead, BufReader};
use std::net::{SocketAddr, TcpListener};
use std::thread::{self, JoinHandle};
use std::time::Instant;

const LARGE: usize = ASK_FIRST as usize + 1;

fn limits() -> Limits {
    let second = Duration::from_secs(1);
    Limits { gap: 20 * second, answer: 20 * second, stop: Stop::default().until(Instant::now() + 60 * second) }
}

fn bytes(size: usize) -> Vec<u8> {
    (0..size).map(|i| (i % 251) as u8 ^ (i / 251) as u8).collect()
}

struct Seen {
    head: String,
    body: Vec<u8>,
}

impl Seen {
    fn asked(&self) -> bool {
        self.head.to_lowercase().contains("expect: 100-continue\r\n")
    }
}

/// Each connection gets the answers that are chosen for it. The first comes before the body is read, and "" is none.
/// When there is a second, the body is read before it. It ends after an answer with "200", or as many connections as given.
fn serve(connections: usize, answers: impl Fn(usize, bool) -> Vec<String> + Send + 'static) -> (SocketAddr, JoinHandle<Vec<Seen>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let mut all = Vec::new();
        for number in 0..connections {
            let mut reader = BufReader::new(listener.accept().unwrap().0);
            let mut seen = Seen { head: String::new(), body: Vec::new() };
            while !seen.head.ends_with("\r\n\r\n") && reader.read_line(&mut seen.head).unwrap() > 0 {}
            let answers = answers(number, seen.asked());
            let answer = |reader: &mut BufReader<TcpStream>, answer: &str| {
                if !answer.is_empty() {
                    let end = if answer.starts_with("100") { "\r\n" } else { "Content-Length: 6\r\nConnection: close\r\n\r\nanswer" };
                    reader.get_mut().write_all(format!("HTTP/1.1 {answer}\r\n{end}").as_bytes()).unwrap();
                }
            };
            if answers[0] != "hang up" {
                answer(&mut reader, &answers[0]);
                let length = seen.head.to_lowercase().split("content-length: ").nth(1).map_or(0, |rest| rest.split("\r\n").next().unwrap().parse().unwrap());
                if answers.len() > 1 {
                    seen.body = vec![0; length];
                    reader.read_exact(&mut seen.body).unwrap();
                    answer(&mut reader, &answers[1]);
                } else {
                    let _ = reader.read_to_end(&mut seen.body);
                }
            }
            all.push(seen);
        }
        all
    });
    (address, server)
}

fn put(address: SocketAddr, file: &TempFile) -> Request {
    Request::new("PUT", format!("http://{address}/file")).bearer("token").file(file.path(), "image/gif").asking_first()
}

/// The status, and what the server saw.
fn send(size: usize, connections: usize, answers: impl Fn(usize, bool) -> Vec<&'static str> + Send + 'static) -> (u16, Vec<Seen>) {
    let (address, server) = serve(connections, move |number, asked| answers(number, asked).into_iter().map(str::to_owned).collect());
    let file = TempFile::new("a.gif", &bytes(size));
    let answer = Internet.send(&put(address, &file), &limits()).unwrap().answer().unwrap();
    assert_eq!(answer.text, "answer");
    (answer.status, server.join().unwrap())
}

#[test]
fn an_expired_token_is_refused_before_the_file_is_sent() {
    let (status, seen) = send(LARGE, 1, |_, _| vec!["401 Unauthorized"]);
    assert_eq!((status, seen[0].body.len(), seen[0].asked()), (401, 0, true));
}

#[test]
fn a_good_upload_arrives_whole_and_once() {
    let (status, seen) = send(LARGE, 1, |_, _| vec!["100 Continue", "200 OK"]);
    assert_eq!(status, 200);
    assert!(seen[0].body == bytes(LARGE));
    let head = seen[0].head.to_lowercase();
    let length = format!("content-length: {LARGE}\r\n");
    for line in ["put /file http/1.1\r\n", "authorization: bearer token\r\n", "content-type: image/gif\r\n", "user-agent: oddsnap/1.0\r\n", &length] {
        assert!(head.contains(line), "{line} {head}");
    }
    assert!(!head.contains("transfer-encoding") && !head.contains("accept"));
}

#[test]
fn a_small_file_is_sent_without_asking() {
    let (_, seen) = send(LARGE - 1, 1, |_, _| vec!["", "200 OK"]);
    assert!(!seen[0].asked() && seen[0].body == bytes(LARGE - 1));
}

#[test]
fn a_server_that_ignores_the_question_gets_the_file() {
    let (status, seen) = send(LARGE, 1, |_, _| vec!["", "200 OK"]);
    assert!(status == 200 && seen[0].asked() && seen[0].body == bytes(LARGE));
}

#[test]
fn a_server_that_can_not_handle_the_question_gets_the_file_without_it() {
    for answer in ["417 Expectation Failed", "400 Bad Request", "hang up"] {
        let (status, seen) = send(LARGE, 2, move |_, asked| if asked { vec![answer] } else { vec!["", "200 OK"] });
        assert_eq!((status, seen[0].body.len(), seen[1].asked()), (200, 0, false), "{answer}");
        assert!(seen[1].body == bytes(LARGE));
    }
}

#[test]
fn a_file_that_was_sent_is_not_sent_again() {
    for answer in ["400 Bad Request", "417 Expectation Failed"] {
        let (status, seen) = send(LARGE, 1, move |_, _| vec!["100 Continue", answer]);
        assert_eq!((status, seen[0].body.len()), (answer[..3].parse().unwrap(), LARGE));
    }
}

#[test]
fn follows_redirects_without_the_password() {
    for (redirect, method, size) in [("307 Temporary Redirect", "PUT", 9), ("303 See Other", "GET", 0)] {
        let (address, server) = serve(2, move |number, _| {
            vec![String::new(), if number == 0 { format!("{redirect}\r\nLocation: /next?a=1") } else { "200 OK".to_owned() }]
        });
        let file = TempFile::new("a.gif", &bytes(9));
        assert_eq!(Internet.send(&put(address, &file), &limits()).unwrap().status, 200);
        let seen = server.join().unwrap();
        assert!(seen[0].head.contains("Bearer token") && !seen[1].head.contains("Bearer token"));
        assert!(seen[1].head.starts_with(&format!("{method} /next?a=1 ")), "{}", seen[1].head);
        assert_eq!(seen[1].body.len(), size);
    }
}

#[test]
fn a_silent_server_is_given_up() {
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let file = TempFile::new("a.gif", b"1");
    let request = put(silent.local_addr().unwrap(), &file);
    let started = Instant::now();
    let short = Limits { answer: Duration::from_millis(300), ..limits() };
    assert!(matches!(Internet.send(&request, &short), Err(Failure::TimedOut)));

    let whole = Limits { stop: Stop::default().until(Instant::now() + Duration::from_millis(300)), ..limits() };
    assert!(matches!(Internet.send(&request, &whole), Err(Failure::TimedOut)));

    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn canceling_ends_it_in_the_middle_of_the_file() {
    let limits = limits();
    let stop = limits.stop.clone();
    let (address, server) = serve(1, move |_, _| {
        stop.cancel();
        vec![String::new()]
    });
    let file = TempFile::new("a.gif", &bytes(LARGE));
    assert!(Internet.send(&put(address, &file), &limits).is_err());
    assert!(server.join().unwrap()[0].body.len() < LARGE);
}

#[test]
fn nobody_there_and_no_file() {
    let address = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let file = TempFile::new("a.gif", b"1");
    assert!(matches!(Internet.send(&put(address, &file), &limits()), Err(Failure::Unreachable)));
    std::fs::remove_file(file.path()).unwrap();
    assert!(matches!(Internet.send(&put(address, &file), &limits()), Err(Failure::File(_))));
}

/// The key is made by hand, see `test-data/README.md`, because no key belongs in a public place. None without it.
fn acceptor() -> Option<TlsAcceptor> {
    let read = |name: &str| std::fs::read(format!("{}/test-data/{name}", env!("CARGO_MANIFEST_DIR")));
    let (Ok(certificate), Ok(key)) = (read("localhost.pem"), read("localhost-key.pem")) else {
        assert!(std::env::var_os("CI").is_none(), "the build has to make the key for this test first");
        eprintln!("NOT TESTED: there is no key, see uploads/test-data/README.md");
        return None;
    };
    Some(TlsAcceptor::new(Identity::from_pkcs8(&certificate, &key).unwrap()).unwrap())
}

#[test]
fn a_certificate_that_nobody_signed_is_refused() {
    let Some(acceptor) = acceptor() else { return };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let Ok(mut stream) = acceptor.accept(listener.accept().unwrap().0) else { return 0 };
        stream.read(&mut [0; 100]).unwrap_or(0)
    });
    let file = TempFile::new("a.gif", b"1");
    let mut request = put(address, &file);
    request.url = format!("https://localhost:{}/", address.port());
    assert!(matches!(Internet.send(&request, &limits()), Err(Failure::Unreachable)));
    assert_eq!(server.join().unwrap(), 0);
}

fn ftp_upload<'a>(file: &'a TempFile, port: u16) -> FtpUpload<'a> {
    FtpUpload { file: file.path(), host: "localhost".into(), port, username: "me", password: "secret", remote_path: "/a/b c/shot.png".into() }
}

/// The commands and the file.
type FtpSeen = (Vec<String>, Vec<u8>);

/// Knows just enough FTP.
fn ftp_server(tls: Option<TlsAcceptor>) -> (u16, JoinHandle<FtpSeen>) {
    trait Both: Read + Write {}
    impl<T: Read + Write> Both for T {}
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || {
        let (mut commands, mut received) = (Vec::new(), Vec::new());
        let socket = listener.accept().unwrap().0;
        let mut control: BufReader<Box<dyn Both>> = BufReader::new(Box::new(socket.try_clone().unwrap()));
        let mut data = None;
        control.get_mut().write_all(b"220 hello\r\n").unwrap();
        loop {
            let mut line = String::new();
            if control.read_line(&mut line).unwrap_or(0) == 0 {
                return (commands, received);
            }
            let line = line.trim_end().to_owned();
            let reply = match line.split(' ').next().unwrap() {
                "AUTH" if tls.is_none() => "502 no".to_owned(),
                "AUTH" => "234 go".to_owned(),
                "USER" => "331 password".to_owned(),
                "PASS" => "230 in".to_owned(),
                "CWD" => "550 no such folder".to_owned(),
                "MKD" => "257 made".to_owned(),
                "EPSV" => "500 what".to_owned(),
                "PASV" => {
                    let passive = TcpListener::bind("127.0.0.1:0").unwrap();
                    let port = passive.local_addr().unwrap().port();
                    data = Some(passive);
                    // An address that only works inside.
                    format!("227 Entering Passive Mode (10,9,8,7,{},{})", port / 256, port % 256)
                }
                "STOR" => {
                    control.get_mut().write_all(b"150 send\r\n").unwrap();
                    let stream = data.take().unwrap().accept().unwrap().0;
                    tls.as_ref().unwrap().accept(stream).unwrap().read_to_end(&mut received).unwrap();
                    "226 got it".to_owned()
                }
                "QUIT" => "221 bye".to_owned(),
                _ => "200 ok".to_owned(),
            };
            control.get_mut().write_all(format!("{reply}\r\n").as_bytes()).unwrap();
            if line.starts_with("AUTH") {
                if let Some(tls) = &tls {
                    control = BufReader::new(Box::new(tls.accept(socket.try_clone().unwrap()).unwrap()));
                }
            }
            commands.push(line);
        }
    });
    (port, server)
}

#[test]
fn ftp_makes_the_folder_and_sends_the_file() {
    let Some(acceptor) = acceptor() else { return };
    let (port, server) = ftp_server(Some(acceptor));
    let file = TempFile::new("shot.png", &bytes(300_000));
    let trusting = TlsConnector::builder().danger_accept_invalid_certs(true).build().unwrap();
    send_ftp(&ftp_upload(&file, port), File::open(file.path()).unwrap(), &limits(), trusting).unwrap();
    let (commands, received) = server.join().unwrap();
    assert!(received == bytes(300_000));
    let expected = ["USER me", "PASS secret", "TYPE I", "CWD /a/b c", "MKD /a", "MKD /a/b c", "EPSV", "PASV", "STOR /a/b c/shot.png", "QUIT"];
    let kept: Vec<_> = commands.iter().filter(|command| !["AUTH", "PBSZ", "PROT"].contains(&command.split(' ').next().unwrap())).collect();
    assert_eq!(kept, expected.iter().collect::<Vec<_>>());
    assert!(commands.contains(&"PROT P".to_owned()));
}

#[test]
fn ftp_never_sends_the_password_without_encryption() {
    let file = TempFile::new("shot.png", b"1");
    let (port, server) = ftp_server(None);
    assert!(Internet.ftp(&ftp_upload(&file, port), &limits()).is_err());
    assert!(!server.join().unwrap().0.iter().any(|command| command.starts_with("USER") || command.starts_with("PASS")));
}

mod sftp {
    use super::*;
    use russh::keys::{Algorithm, PrivateKey};
    use russh::server::{Auth, ChannelOpenHandle, Msg, Session};
    use russh::{Channel, ChannelId};
    use russh_sftp::protocol::{Attrs, FileAttributes, Handle, OpenFlags, SftpHandle, SftpString, Status, StatusCode, Version};
    use std::collections::HashMap;

    /// The name, the content, and if it was closed.
    type Stored = Arc<Mutex<(String, Vec<u8>, bool)>>;

    #[derive(Default)]
    struct Server {
        stored: Stored,
        channel: Option<Channel<Msg>>,
    }

    impl russh::server::Handler for Server {
        type Error = russh::Error;

        async fn auth_password(&mut self, user: &str, password: &str) -> Result<Auth, Self::Error> {
            Ok(if (user, password) == ("me", "secret") { Auth::Accept } else { Auth::reject() })
        }

        async fn channel_open_session(&mut self, channel: Channel<Msg>, reply: ChannelOpenHandle, _: &mut Session) -> Result<(), Self::Error> {
            self.channel = Some(channel);
            reply.accept().await;
            Ok(())
        }

        async fn subsystem_request(&mut self, id: ChannelId, _: &str, session: &mut Session) -> Result<(), Self::Error> {
            session.channel_success(id)?;
            russh_sftp::server::run(self.channel.take().unwrap().into_stream(), Files(self.stored.clone())).await;
            Ok(())
        }
    }

    struct Files(Stored);

    fn fine(id: u32) -> Status {
        Status { id, status_code: StatusCode::Ok, error_message: String::new(), language_tag: String::new() }
    }

    impl russh_sftp::server::Handler for Files {
        type Error = StatusCode;

        fn unimplemented(&self) -> StatusCode {
            StatusCode::OpUnsupported
        }

        async fn init(&mut self, _: u32, _: HashMap<String, String>) -> Result<Version, StatusCode> {
            Ok(Version::new())
        }

        async fn open(&mut self, id: u32, name: SftpString, flags: OpenFlags, _: FileAttributes) -> Result<Handle, StatusCode> {
            assert!(flags.contains(OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE));
            self.0.lock().unwrap().0 = name.to_string();
            Ok(Handle { id, handle: "1".into() })
        }

        async fn write(&mut self, id: u32, _: SftpHandle, offset: u64, data: Vec<u8>) -> Result<Status, StatusCode> {
            let file = &mut self.0.lock().unwrap().1;
            let start = offset as usize;
            file.resize(file.len().max(start + data.len()), 0);
            file[start..start + data.len()].copy_from_slice(&data);
            Ok(fine(id))
        }

        async fn close(&mut self, id: u32, _: SftpHandle) -> Result<Status, StatusCode> {
            self.0.lock().unwrap().2 = true;
            Ok(fine(id))
        }

        async fn fstat(&mut self, id: u32, _: SftpHandle) -> Result<Attrs, StatusCode> {
            Ok(Attrs { id, attrs: FileAttributes::default() })
        }
    }

    /// The port and the fingerprint. It ends with the test.
    fn server(stored: Stored) -> (u16, String) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let key = PrivateKey::random(&mut russh::keys::key::safe_rng(), Algorithm::Ed25519).unwrap();
        let fingerprint = crate::request::hex(&Sha256::digest(key.public_key().to_bytes().unwrap()));
        thread::spawn(move || {
            let mut config = russh::server::Config::default();
            config.keys = vec![key];
            let config = Arc::new(config);
            tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
                listener.set_nonblocking(true).unwrap();
                let stream = tokio::net::TcpListener::from_std(listener).unwrap().accept().await.unwrap().0;
                if let Ok(session) = russh::server::run_stream(config, stream, Server { stored, channel: None }).await {
                    let _ = session.await;
                }
            });
        });
        (port, fingerprint)
    }

    fn upload(password: &str, size: usize, fingerprint: Option<&str>) -> (Result<(), Failure>, Stored) {
        let stored = Stored::default();
        let (port, right) = server(stored.clone());
        let file = TempFile::new("shot.png", &bytes(size));
        let fingerprint = fingerprint.unwrap_or(&right).to_owned();
        let remote_path = "/up/é shot.png".to_owned();
        let upload = SftpUpload { file: file.path(), host: "127.0.0.1", port, username: "me", password, remote_path, fingerprint };
        (Internet.sftp(&upload, &limits()), stored)
    }

    #[test]
    fn sends_the_file() {
        let (result, stored) = upload("secret", 3_000_001, None);
        result.unwrap();
        let stored = stored.lock().unwrap();
        assert_eq!((stored.0.as_str(), stored.2), ("/up/é shot.png", true));
        assert!(stored.1 == bytes(3_000_001));
    }

    #[test]
    fn a_wrong_password_and_a_wrong_server() {
        let error = |result| match result {
            Err(Failure::Other(error)) => error,
            _ => panic!(),
        };
        assert_eq!(error(upload("wrong", 1, None).0), "Permission denied (password).");
        assert!(error(upload("secret", 1, Some(&"ab".repeat(32))).0).contains("doesn't match the fingerprint"));
    }
}
