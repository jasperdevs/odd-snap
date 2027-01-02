//! A mistake in OddSnap ends what it was doing, not OddSnap. It is in the log, and the user is told.

use std::panic::{catch_unwind, set_hook, AssertUnwindSafe};
use std::sync::OnceLock;

static TELL: OnceLock<fn(String)> = OnceLock::new();

/// `log` gets every mistake, on any thread. `tell` only those that stop something the user wanted.
pub fn listen(log: impl Fn(&str) + Send + Sync + 'static, tell: fn(String)) {
    set_hook(Box::new(move |mistake| log(&format!("unexpected: {}", mistake.to_string().replace('\n', " ")))));
    let _ = TELL.set(tell);
}

/// What `act` gives, or what went wrong in it. What it was changing must not be used again half done.
pub fn attempt<T>(act: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(act)).map_err(|why| {
        let text = why.downcast_ref::<&str>().map(|text| (*text).to_owned());
        text.or_else(|| why.downcast_ref::<String>().cloned()).unwrap_or_default()
    })
}

/// None after a mistake, and then the user is told.
pub fn run<T>(act: impl FnOnce() -> T) -> Option<T> {
    // A test has to fail.
    if cfg!(feature = "made-up") {
        return Some(act());
    }
    attempt(act).inspect_err(|why| if let Some(tell) = TELL.get() { tell(why.clone()) }).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_went_wrong_is_known_and_the_rest_goes_on() {
        assert_eq!(attempt(|| 5), Ok(5));
        assert_eq!(attempt(|| panic!("plain")), Err::<(), _>("plain".into()));
        assert_eq!(attempt(|| panic!("number {}", 7)), Err::<(), _>("number 7".into()));
        #[cfg(not(feature = "made-up"))]
        assert_eq!(run(|| -> i32 { panic!("nobody listens yet") }), None);
    }
}
