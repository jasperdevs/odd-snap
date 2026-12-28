//! Only one copy runs. A second start tells the first one what was asked, and ends.

use super::{places, socket, user_name};
use crate::names::Names;
use std::fs::{self, File, TryLockError};
use std::io::{Result, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The lock. Keep it until the program ends. The system takes it back when the program crashes.
pub struct OnlyOne {
    _lock: File,
}

impl OnlyOne {
    /// `None` when another copy has it. Waits a moment, for one that is just ending.
    pub fn take(names: &Names) -> Result<Option<Self>> {
        let name = format!("{}_{}.lock", names.lock, socket::safe(&user_name()));
        let path = places::runtime(&|name| std::env::var_os(name)).join(name);
        let lock = File::options().write(true).create(true).truncate(false).mode(0o600).open(path)?;
        let end = Instant::now() + Duration::from_millis(250);
        loop {
            match lock.try_lock() {
                Ok(()) => break,
                Err(TryLockError::WouldBlock) if Instant::now() >= end => return Ok(None),
                Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(20)),
                Err(TryLockError::Error(error)) => return Err(error),
            }
        }
        // The C# version has another lock, but the same socket.
        Ok(UnixStream::connect(pipe_name(names)).is_err().then_some(Self { _lock: lock }))
    }
}

/// The path of the socket. Each user of the computer has their own.
pub fn pipe_name(names: &Names) -> String {
    let folder = places::temporary(&|name| std::env::var_os(name));
    let name = format!("{}{}", names.pipe, socket::safe(&user_name()));
    socket::path(&folder, &name, socket::LONGEST_PATH).to_string_lossy().into_owned()
}

/// Tells the copy that runs what was asked. `pipe` is from `pipe_name`. It gives up after 800 ms.
pub fn pass_on(pipe: &str, message: &str) -> Result<()> {
    let end = Instant::now() + Duration::from_millis(800);
    loop {
        // The C# version is not there for a moment between two messages.
        match UnixStream::connect(pipe) {
            Ok(mut stream) => return stream.write_all(&socket::line(message)),
            Err(error) if Instant::now() >= end => return Err(error),
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

/// Hears what later starts were asked, on a thread of its own, until it is dropped.
pub struct Listener {
    pipe: String,
    is_over: Arc<AtomicBool>,
}

impl Listener {
    /// Only for the copy that has the lock: it takes the place of what a crash left. `heard` gets the messages of
    /// [`crate::commands::Asked`].
    pub fn start(pipe: String, heard: impl Fn(&str) + Send + 'static) -> Result<Self> {
        let _ = fs::remove_file(&pipe);
        let socket = UnixListener::bind(&pipe)?;
        fs::set_permissions(&pipe, fs::Permissions::from_mode(0o600))?;
        let is_over = Arc::new(AtomicBool::new(false));
        let ends = is_over.clone();
        std::thread::Builder::new().name("Commands".into()).spawn(move || {
            while !is_over.load(Ordering::SeqCst) {
                match socket.accept().and_then(|(stream, _)| next(stream)) {
                    Ok(message) if !message.is_empty() && !is_over.load(Ordering::SeqCst) => heard(&message),
                    Ok(_) => {}
                    Err(_) => std::thread::sleep(Duration::from_millis(250)),
                }
            }
        })?;
        Ok(Self { pipe, is_over: ends })
    }
}

/// Someone who says nothing must not keep the others waiting.
fn next(stream: UnixStream) -> Result<String> {
    // A Mac refuses this when the other side has said everything and is gone already. Then nothing waits either.
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    socket::read(stream)
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.is_over.store(true, Ordering::SeqCst);
        // It waits for someone, so someone comes.
        let _ = UnixStream::connect(&self.pipe);
        let _ = fs::remove_file(&self.pipe);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{Asked, Command};
    use crate::testing::Temp;
    use std::sync::mpsc;

    #[test]
    fn a_second_copy_does_not_get_the_lock_until_the_first_ends() {
        let names = Temp::new().names();
        let first = OnlyOne::take(&names).unwrap().unwrap();
        assert!(OnlyOne::take(&names).unwrap().is_none());
        drop(first);
        assert!(OnlyOne::take(&names).unwrap().is_some());
        // As when the C# version runs: only its socket is there.
        let listener = Listener::start(pipe_name(&names), |_| panic!("nothing was asked")).unwrap();
        assert!(OnlyOne::take(&names).unwrap().is_none());
        drop(listener);
        assert!(OnlyOne::take(&names).unwrap().is_some());
    }

    #[test]
    fn what_was_asked_reaches_the_copy_that_runs() {
        let pipe = pipe_name(&Temp::new().names());
        // What a crash leaves.
        drop(UnixListener::bind(&pipe).unwrap());
        let (tell, heard) = mpsc::channel();
        let listener = Listener::start(pipe.clone(), move |message| tell.send(Asked::from_message(message)).unwrap()).unwrap();
        let asked = Asked { command: Command::PinLast, picture: Some("/home/a/Größe 日本.png".into()) };
        for _ in 0..200 {
            pass_on(&pipe, &asked.message()).unwrap();
            assert_eq!(heard.recv_timeout(Duration::from_secs(5)).unwrap(), Some(asked.clone()));
        }
        drop(listener);
        assert!(heard.recv_timeout(Duration::from_secs(5)).is_err_and(|error| error == mpsc::RecvTimeoutError::Disconnected));
        assert!(pass_on(&pipe, "settings").is_err() && !std::path::Path::new(&pipe).exists());
    }
}
