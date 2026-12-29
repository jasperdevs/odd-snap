//! Only one copy runs. A second start tells the first one what was asked, and ends. The C# version uses the same lock
//! and speaks the same way.

use super::Handle;
use crate::names::Names;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::{Result, HSTRING, PWSTR};
use windows::Win32::Foundation::{LocalFree, ERROR_NO_DATA, ERROR_PIPE_CONNECTED, HLOCAL, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
use windows::Win32::Storage::FileSystem::PIPE_ACCESS_INBOUND;
use windows::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeServerProcessId, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, OpenProcessToken, ReleaseMutex, WaitForSingleObject};

/// The lock. Keep it until the program ends, on the thread that took it.
pub struct OnlyOne {
    lock: Handle,
    /// Windows wants it back from the same thread.
    _same_thread: std::marker::PhantomData<*const ()>,
}

impl OnlyOne {
    /// `None` when another copy has it. Waits a moment, for one that is just ending.
    pub fn take(names: &Names) -> Result<Option<Self>> {
        // SAFETY: only takes a text, and the handle is kept.
        let lock = Handle(unsafe { CreateMutexW(None, false, &HSTRING::from(&names.lock))? });
        // SAFETY: the handle is open.
        let state = unsafe { WaitForSingleObject(lock.0, 250) };
        // Abandoned: the other one crashed.
        let is_ours = state == WAIT_OBJECT_0 || state == WAIT_ABANDONED;
        Ok(is_ours.then_some(Self { lock, _same_thread: std::marker::PhantomData }))
    }
}

impl Drop for OnlyOne {
    fn drop(&mut self) {
        // SAFETY: this thread has the lock.
        let _ = unsafe { ReleaseMutex(self.lock.0) };
    }
}

/// Each user of the computer has a channel of their own.
pub fn pipe_name(names: &Names) -> String {
    let user = user_id().or_else(|_| std::env::var("USERNAME")).unwrap_or_default();
    let user: String = user.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
    format!(r"\\.\pipe\{}{user}", names.pipe)
}

fn user_id() -> Result<String> {
    // SAFETY: Windows says how long the answer is, and the buffer has room for it and is aligned like the struct in
    // it. The text is freed after it was copied.
    unsafe {
        let mut token = Default::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        let token = Handle(token);
        let mut length = 0;
        let _ = GetTokenInformation(token.0, TokenUser, None, 0, &mut length);
        let mut buffer = vec![0_u64; (length as usize).div_ceil(8)];
        GetTokenInformation(token.0, TokenUser, Some(buffer.as_mut_ptr().cast()), length, &mut length)?;
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut text)?;
        let id = text.to_hstring().to_string();
        LocalFree(Some(HLOCAL(text.0.cast())));
        Ok(id)
    }
}

/// Tells the copy that runs what was asked. `pipe` is from `pipe_name`. It gives up after 800 ms.
pub fn pass_on(pipe: &str, message: &str) -> io::Result<()> {
    let end = Instant::now() + Duration::from_millis(800);
    loop {
        // Between two messages the pipe is busy or not there for a moment.
        match std::fs::OpenOptions::new().write(true).open(pipe) {
            Ok(mut pipe) => {
                give_way(&pipe);
                return pipe.write_all(format!("{message}\r\n").as_bytes());
            }
            Err(error) if Instant::now() >= end => return Err(error),
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

/// This start was just asked for by the user, so it may put a window in front. The copy that runs may not, until it is told.
fn give_way(pipe: &std::fs::File) {
    let mut process = 0;
    // SAFETY: the pipe is open, and the number is there until the call is done.
    if unsafe { GetNamedPipeServerProcessId(windows::Win32::Foundation::HANDLE(pipe.as_raw_handle()), &mut process) }.is_ok() {
        super::allow_in_front(process);
    }
}

/// Hears what later starts were asked, on a thread of its own, until it is dropped.
pub struct Listener {
    pipe: String,
    is_over: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<()>,
}

const LONGEST: u64 = 64 * 1024;

impl Listener {
    /// `heard` gets the messages of [`crate::commands::Asked`].
    pub fn start(pipe: String, heard: impl Fn(&str) + Send + 'static) -> io::Result<Self> {
        let is_over = Arc::new(AtomicBool::new(false));
        let (name, ends) = (pipe.clone(), is_over.clone());
        let thread = std::thread::Builder::new().name("Commands".into()).spawn(move || {
            while !is_over.load(Ordering::SeqCst) {
                match next(&pipe) {
                    Ok(message) if !is_over.load(Ordering::SeqCst) => heard(message.trim_end()),
                    Ok(_) => {}
                    // Such as when another copy is still ending.
                    Err(_) => std::thread::sleep(Duration::from_millis(250)),
                }
            }
        })?;
        Ok(Self { pipe: name, is_over: ends, thread })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.is_over.store(true, Ordering::SeqCst);
        // It waits for someone, so someone comes. Just before it waits, nobody can.
        for _ in 0..50 {
            if self.thread.is_finished() || std::fs::OpenOptions::new().write(true).open(&self.pipe).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn next(pipe: &str) -> io::Result<String> {
    let mode = PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
    // SAFETY: only takes a text and numbers.
    let handle = unsafe { CreateNamedPipeW(&HSTRING::from(pipe), PIPE_ACCESS_INBOUND, mode, 1, 0, 4096, 0, None) };
    if handle.is_invalid() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle is new, and only the file has it and closes it.
    let file = unsafe { std::fs::File::from_raw_handle(handle.0) };
    // SAFETY: the pipe is open.
    match unsafe { ConnectNamedPipe(handle, None) } {
        Ok(()) => {}
        // Someone can be there before it waits, or already be gone again. What they said is still in it.
        Err(error) if [ERROR_PIPE_CONNECTED, ERROR_NO_DATA].map(|code| code.to_hresult()).contains(&error.code()) => {}
        Err(error) => return Err(error.into()),
    }
    let mut message = String::new();
    BufReader::new(file.take(LONGEST)).read_line(&mut message)?;
    Ok(message)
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
        let other = names.clone();
        let second = std::thread::spawn(move || OnlyOne::take(&other).unwrap().is_some());
        assert!(!second.join().unwrap());
        drop(first);
        let other = names.clone();
        // It ends without giving the lock back, like a crash.
        std::thread::spawn(move || std::mem::forget(OnlyOne::take(&other).unwrap().unwrap())).join().unwrap();
        assert!(OnlyOne::take(&names).unwrap().is_some());
    }

    #[test]
    fn what_was_asked_reaches_the_copy_that_runs() {
        let pipe = pipe_name(&Temp::new().names());
        assert!(pipe.contains("-pipe-S-1-"), "{pipe}");
        let (tell, heard) = mpsc::channel();
        let listener = Listener::start(pipe.clone(), move |message| tell.send(Asked::from_message(message)).unwrap()).unwrap();
        let asked = Asked { command: Command::PinLast, picture: Some(r"C:\Bilder\Größe 日本.png".into()) };
        for _ in 0..200 {
            pass_on(&pipe, &asked.message()).unwrap();
            assert_eq!(heard.recv_timeout(Duration::from_secs(5)).unwrap(), Some(asked.clone()));
        }
        drop(listener);
        assert!(heard.recv_timeout(Duration::from_secs(5)).is_err_and(|error| error == mpsc::RecvTimeoutError::Disconnected));
        let before = Instant::now();
        assert!(pass_on(&pipe, "settings").is_err());
        assert!(before.elapsed() < Duration::from_secs(3));
    }
}
