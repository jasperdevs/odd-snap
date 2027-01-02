//! The pages someone was on, for the buttons to go back and forward.

#[derive(Default)]
pub struct Visits {
    pages: Vec<usize>,
    at: usize,
}

impl Visits {
    /// Nothing changes for the page that is open already, so going back does not add one.
    pub fn open(&mut self, page: usize) {
        if self.pages.get(self.at) == Some(&page) {
            return;
        }
        self.pages.truncate(self.at + 1);
        self.pages.push(page);
        self.at = self.pages.len() - 1;
    }

    pub fn can_go(&self, back: bool) -> bool {
        if back { self.at > 0 } else { self.at + 1 < self.pages.len() }
    }

    pub fn go(&mut self, back: bool) -> Option<usize> {
        if !self.can_go(back) {
            return None;
        }
        self.at = if back { self.at - 1 } else { self.at + 1 };
        self.pages.get(self.at).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goes_back_and_forward() {
        let mut visits = Visits::default();
        assert!(!visits.can_go(true) && !visits.can_go(false) && visits.go(true).is_none());
        for page in [0, 3, 3, 5] {
            visits.open(page);
        }
        assert_eq!((visits.go(true), visits.can_go(false)), (Some(3), true));
        visits.open(3);
        assert_eq!((visits.go(false), visits.go(false)), (Some(5), None));
        visits.go(true);
        visits.open(7);
        assert_eq!((visits.can_go(false), visits.go(true), visits.go(true), visits.go(true)), (false, Some(3), Some(0), None));
    }
}
