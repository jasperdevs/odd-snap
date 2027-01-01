//! What an upload needs of FTP, always with encryption: RFC 959, 2228 and 4217, and EPSV of RFC 2428.

use native_tls::{TlsConnector, TlsStream};
use std::fmt;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::time::Duration;

/// No server says more at once.
const LONGEST_REPLY: usize = 256 * 1024;

#[derive(Debug)]
pub enum Problem {
    Connection(io::Error),
    Encryption(String),
    /// The server said something else than what has to come next.
    Refused(String),
    Unclear,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Connection(error) => write!(f, "Connection error: {error}"),
            Self::Encryption(error) => write!(f, "Secure error: {error}"),
            Self::Refused(reply) => write!(f, "Invalid response: [{}] {reply}", reply.get(..3).unwrap_or_default()),
            Self::Unclear => f.write_str("Response contains an invalid syntax"),
        }
    }
}

impl From<io::Error> for Problem {
    fn from(error: io::Error) -> Self {
        Self::Connection(error)
    }
}

type Done<T> = Result<T, Problem>;

/// The connection for commands.
struct Control<S>(BufReader<S>);

/// The last line of a reply starts with its number and a space. Some servers start others with another number.
fn is_last(line: &[u8]) -> bool {
    line.len() >= 4 && line[..3].iter().all(u8::is_ascii_digit) && line[3] == b' '
}

impl<S: Read + Write> Control<S> {
    fn say(&mut self, command: &str) -> Done<()> {
        // A name with a new line in it would be one more command.
        if command.contains(['\r', '\n']) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "FTP command must not contain CR or LF").into());
        }
        // In one piece, so that it is one packet. No text in UTF-8 has the byte that this connection would need twice.
        Ok(self.0.get_mut().write_all(format!("{command}\r\n").as_bytes())?)
    }

    fn line(&mut self, reply: &mut Vec<u8>) -> Done<usize> {
        let room = LONGEST_REPLY + 1 - reply.len();
        let read = (&mut self.0).take(room as u64).read_until(b'\n', reply)?;
        match read {
            0 => Err(io::Error::from(io::ErrorKind::UnexpectedEof).into()),
            _ if reply.len() > LONGEST_REPLY => Err(io::Error::other("the reply of the server is too long").into()),
            _ => Ok(read),
        }
    }

    /// The number and all of the reply, if it is one of these.
    fn hear(&mut self, wanted: &[u16]) -> Done<(u16, String)> {
        let mut reply = Vec::new();
        let mut last = self.line(&mut reply)?;
        if last < 5 || !reply[..3].iter().all(u8::is_ascii_digit) {
            return Err(Problem::Unclear);
        }
        while !is_last(&reply[reply.len() - last..]) {
            last = self.line(&mut reply)?;
        }
        let code = String::from_utf8_lossy(&reply[reply.len() - last..][..3]).parse().map_err(|_| Problem::Unclear)?;
        let reply = String::from_utf8_lossy(&reply).into_owned();
        if wanted.contains(&code) { Ok((code, reply)) } else { Err(Problem::Refused(reply)) }
    }

    fn ask(&mut self, command: &str, wanted: &[u16]) -> Done<(u16, String)> {
        self.say(command)?;
        self.hear(wanted)
    }
}

pub struct Ftp {
    control: Control<TlsStream<TcpStream>>,
    server: SocketAddr,
    tls: TlsConnector,
    host: String,
}

fn encrypted(tls: &TlsConnector, host: &str, stream: TcpStream) -> Done<TlsStream<TcpStream>> {
    tls.connect(host, stream).map_err(|error| Problem::Encryption(error.to_string()))
}

impl Ftp {
    /// Without TLS on the server this fails, before anything secret is said.
    pub fn start(stream: TcpStream, tls: TlsConnector, host: &str) -> Done<Self> {
        let server = stream.peer_addr()?;
        let mut open = Control(BufReader::new(stream));
        open.hear(&[220])?;
        open.ask("AUTH TLS", &[234])?;
        let mut control = Control(BufReader::new(encrypted(&tls, host, open.0.into_inner())?));
        control.ask("PBSZ 0", &[200])?;
        control.ask("PROT P", &[200])?;
        Ok(Self { control, server, tls, host: host.to_owned() })
    }

    pub fn login(&mut self, user: &str, password: &str) -> Done<()> {
        if self.control.ask(&format!("USER {user}"), &[230, 331])?.0 == 331 {
            self.control.ask(&format!("PASS {password}"), &[230])?;
        }
        Ok(())
    }

    pub fn files_stay_as_they_are(&mut self) -> Done<()> {
        self.control.ask("TYPE I", &[200]).map(drop)
    }

    pub fn goes_to(&mut self, folder: &str) -> Done<()> {
        self.control.ask(&format!("CWD {folder}"), &[200, 250]).map(drop)
    }

    pub fn makes_folder(&mut self, folder: &str) -> Done<()> {
        self.control.ask(&format!("MKD {folder}"), &[200, 257]).map(drop)
    }

    /// Where the server waits for the file. Servers behind a router often tell an address that only works inside, so this is
    /// always the one that answers already.
    fn passive(&mut self, extended: bool) -> Done<SocketAddr> {
        let (command, code, read): (_, _, fn(&str) -> Option<u16>) = if extended { ("EPSV", 229, port_of_epsv) } else { ("PASV", 227, port_of_pasv) };
        let (_, reply) = self.control.ask(command, &[code])?;
        let port = read(&reply).ok_or(Problem::Refused(reply))?;
        Ok(SocketAddr::new(self.server.ip(), port))
    }

    /// Starts to send a file. `connect` makes the connection for it.
    pub fn puts(&mut self, file: &str, connect: impl Fn(SocketAddr) -> io::Result<TcpStream>) -> Done<Upload<'_>> {
        let mut begin = |extended| {
            let stream = connect(self.passive(extended)?)?;
            self.control.ask(&format!("STOR {file}"), &[125, 150])?;
            Ok(stream)
        };
        let stream = match begin(true) {
            Err(Problem::Refused(_)) => begin(false),
            other => other,
        }?;
        let data = encrypted(&self.tls, &self.host, stream)?;
        Ok(Upload { data, ftp: self })
    }

    pub fn quits(mut self) {
        let _ = self.control.ask("QUIT", &[221]);
    }
}

/// `229 Entering Extended Passive Mode (|||6446|)`
fn port_of_epsv(reply: &str) -> Option<u16> {
    reply.split("(|||").skip(1).find_map(|rest| rest.split_once("|)")?.0.parse().ok())
}

/// `227 Entering Passive Mode (192,168,1,2,25,46)`
fn port_of_pasv(reply: &str) -> Option<u16> {
    reply.split('(').skip(1).find_map(|rest| {
        let numbers: Option<Vec<u8>> = rest.split_once(')')?.0.split(',').map(|number| number.parse().ok()).collect();
        let [_, _, _, _, high, low] = numbers?[..] else { return None };
        Some(u16::from_be_bytes([high, low]))
    })
}

/// A file on its way.
pub struct Upload<'a> {
    data: TlsStream<TcpStream>,
    ftp: &'a mut Ftp,
}

impl Write for Upload<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.data.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.data.flush()
    }
}

impl Upload<'_> {
    /// The server says whether it has the whole file.
    pub fn finishes(self) -> Done<()> {
        let mut socket = self.data.get_ref().try_clone()?;
        let mut data = self.data;
        let _ = data.shutdown();
        drop(data);
        // A connection that closes while something of the server is unread is reset, and then the end of the file is lost.
        if socket.shutdown(Shutdown::Write).is_ok() && socket.set_read_timeout(Some(Duration::from_secs(1))).is_ok() {
            while matches!(socket.read(&mut [0; 1024]), Ok(1..)) {}
        }
        drop(socket);
        self.ftp.control.hear(&[226, 250]).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a server says, and what is said to it.
    struct Said(io::Cursor<Vec<u8>>, Vec<u8>);

    impl Read for Said {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            self.0.read(out)
        }
    }

    impl Write for Said {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.1.write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn control(server: &str) -> Control<Said> {
        Control(BufReader::new(Said(io::Cursor::new(server.into()), Vec::new())))
    }

    #[test]
    fn replies_can_have_many_lines() {
        let mut server = control("220-Welcome\r\n 220 is not the end\r\n220\r\n220 now\r\n230-a\r\n331 other number\r\n550 no\r\n12\r\n");
        assert_eq!(server.hear(&[220]).unwrap().1, "220-Welcome\r\n 220 is not the end\r\n220\r\n220 now\r\n");
        assert_eq!(server.hear(&[230, 331]).unwrap().0, 331);
        assert_eq!(server.hear(&[200]).unwrap_err().to_string(), "Invalid response: [550] 550 no\r\n");
        assert!(matches!(server.hear(&[200]), Err(Problem::Unclear)));
        assert!(matches!(server.hear(&[200]), Err(Problem::Connection(_))));
        assert!(matches!(control("220-never ends\r\n").hear(&[220]), Err(Problem::Connection(_))));
        assert!(matches!(control(&"220-long\r\n".repeat(40_000)).hear(&[220]), Err(Problem::Connection(_))));
    }

    #[test]
    fn a_name_can_not_be_a_command() {
        let mut server = control("200 ok\r\n");
        assert!(server.ask("STOR a\r\nDELE b", &[200]).is_err());
        assert!(server.0.get_ref().1.is_empty());
        server.ask("STOR ä", &[200]).unwrap();
        assert_eq!(server.0.get_ref().1, "STOR ä\r\n".as_bytes());
    }

    #[test]
    fn finds_the_port() {
        assert_eq!(port_of_epsv("229 Entering Extended Passive Mode (|||6446|)\r\n"), Some(6446));
        assert_eq!(port_of_epsv("229 (new) mode (|||70000|)"), None);
        assert_eq!(port_of_pasv("227 Entering Passive Mode (192,168,1,2,25,46).\r\n"), Some(25 * 256 + 46));
        assert_eq!(port_of_pasv("227-(hello)\r\n227 Passive (1,2,3,4,0,21)\r\n"), Some(21));
        assert!(["227 (1,2,3,4,5)", "227 (1,2,3,4,256,1)", "227 1,2,3,4,5,6", ""].into_iter().all(|reply| port_of_pasv(reply).is_none()));
    }
}
