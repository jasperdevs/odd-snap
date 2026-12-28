/// A window of OddSnap, or of another program where that is said. Only a number, so it can go to other threads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Handle(pub u64);
pub const NO_WINDOW: Handle = Handle(0);

impl Handle {
    pub fn is_null(self) -> bool {
        self == NO_WINDOW
    }
}
