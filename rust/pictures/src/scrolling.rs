//! What a scrolling capture says while it goes on, and when it is over.

use crate::scroll::Added;
use std::time::Duration;

/// How long the page has to stand still while it is scrolled for the user before that counts as its end. Long enough
/// for more of it to load.
const END_OF_PAGE: Duration = Duration::from_millis(1200);
/// Long enough to read that it is as long as it can be.
pub const READ_FIRST: Duration = Duration::from_millis(1500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Says {
    /// What to do, before anything was joined.
    Begin,
    Frames(usize),
    Lost,
    Longest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    GoOn,
    Finish,
    /// After `READ_FIRST`.
    FinishSoon,
}

#[derive(Default)]
pub struct Progress {
    is_lost: bool,
    still_since: Option<Duration>,
}

impl Progress {
    /// `frames` counts the first picture too. `scrolls` is when the page is scrolled for the user right now. `now` is
    /// any clock that never goes back.
    pub fn added(&mut self, what: Added, frames: usize, scrolls: bool, now: Duration) -> (Option<Says>, Next) {
        if what != Added::NoChange || !scrolls || frames < 2 {
            self.still_since = None;
        }
        match what {
            Added::Yes => {
                self.is_lost = false;
                (Some(says(frames)), Next::GoOn)
            }
            Added::NoChange if scrolls && frames > 1 => {
                let since = *self.still_since.get_or_insert(now);
                (None, if now.saturating_sub(since) >= END_OF_PAGE { Next::Finish } else { Next::GoOn })
            }
            Added::NoChange => (None, Next::GoOn),
            Added::NoMatch => ((!std::mem::replace(&mut self.is_lost, true)).then_some(Says::Lost), Next::GoOn),
            Added::Full => (Some(Says::Longest), Next::FinishSoon),
        }
    }
}

pub fn says(frames: usize) -> Says {
    if frames > 1 { Says::Frames(frames) } else { Says::Begin }
}

impl Says {
    /// In English. `{0}` is the number of pictures.
    pub fn text(self, manual: bool, can_scroll: bool) -> &'static str {
        match self {
            Self::Begin if manual => "Scroll, then capture a frame",
            Self::Begin if can_scroll => "Hold \u{2193} to scroll, or scroll slowly",
            Self::Begin => "Scroll slowly",
            Self::Frames(_) => "{0} frames",
            Self::Lost => "Lost track. Scroll back up a little",
            Self::Longest => "Reached the longest picture OddSnap can make",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_page_that_stands_still_is_over_only_when_it_is_scrolled_for_the_user() {
        let mut p = Progress::default();
        assert_eq!(p.added(Added::NoChange, 1, true, ms(0)), (None, Next::GoOn));
        assert_eq!(p.added(Added::Yes, 2, true, ms(5000)), (Some(Says::Frames(2)), Next::GoOn));
        assert_eq!(p.added(Added::NoChange, 2, true, ms(6000)).1, Next::GoOn);
        assert_eq!(p.added(Added::NoChange, 2, true, ms(7199)).1, Next::GoOn);
        // More of it was loaded.
        p.added(Added::Yes, 3, true, ms(7250));
        assert_eq!(p.added(Added::NoChange, 3, true, ms(7300)).1, Next::GoOn);
        // Let go in between.
        p.added(Added::NoChange, 3, false, ms(8000));
        assert_eq!(p.added(Added::NoChange, 3, true, ms(9000)).1, Next::GoOn);
        assert_eq!(p.added(Added::NoChange, 3, true, ms(10_200)).1, Next::Finish);
    }

    #[test]
    fn it_says_once_that_it_is_lost_until_it_fits_again() {
        let mut p = Progress::default();
        assert_eq!(p.added(Added::NoMatch, 2, false, ms(0)).0, Some(Says::Lost));
        assert_eq!(p.added(Added::NoMatch, 2, false, ms(1)).0, None);
        assert_eq!(p.added(Added::Yes, 3, false, ms(2)).0, Some(Says::Frames(3)));
        assert_eq!(p.added(Added::NoMatch, 3, false, ms(3)).0, Some(Says::Lost));
        assert_eq!(p.added(Added::Full, 4, false, ms(4)), (Some(Says::Longest), Next::FinishSoon));
    }
}
