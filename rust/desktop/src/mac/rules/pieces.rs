//! Which buffers of a queue are free, and how much of the sound came through it.

/// The numbers are those of the buffers.
pub struct Pieces {
    /// How many bytes are in one, and since which reset. Nothing for one that is free.
    used: Vec<Option<(usize, u64)>>,
    round: u64,
    /// Handed on completely.
    done: u64,
    given: u64,
    /// A queue only says when it is done with a whole buffer, and starts with a delay. This much is added for that, as if
    /// it had taken some before.
    ahead: u64,
}

impl Pieces {
    pub fn new(count: usize, ahead: usize) -> Self {
        Self { used: vec![None; count], round: 0, done: 0, given: 0, ahead: ahead as u64 }
    }

    pub fn free(&self) -> Option<usize> {
        self.used.iter().position(Option::is_none)
    }

    pub fn give(&mut self, number: usize, bytes: usize) {
        self.used[number] = Some((bytes, self.round));
        self.given += bytes as u64;
    }

    /// The queue is done with it. After a reset that says nothing about the sound any more.
    pub fn came_back(&mut self, number: usize) {
        if let Some((bytes, round)) = self.used.get_mut(number).and_then(Option::take) {
            if round == self.round {
                self.done += bytes as u64;
            }
        }
    }

    /// Those that the queue still has come back one by one.
    pub fn reset(&mut self) {
        self.round += 1;
        (self.done, self.given) = (0, 0);
    }

    pub fn played(&self) -> u64 {
        (self.done + self.ahead).min(self.given)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_what_came_through() {
        let mut pieces = Pieces::new(3, 150);
        assert_eq!((pieces.free(), pieces.played()), (Some(0), 0));
        for number in 0..3 {
            assert_eq!(pieces.free(), Some(number));
            pieces.give(number, 100);
        }
        assert_eq!((pieces.free(), pieces.played()), (None, 150));
        pieces.came_back(0);
        assert_eq!((pieces.free(), pieces.played()), (Some(0), 250));
        pieces.came_back(1);
        // Never more than there was.
        assert_eq!(pieces.played(), 300);
        // One that is free already, and one that there is not.
        pieces.came_back(1);
        pieces.came_back(7);
        assert_eq!(pieces.played(), 300);
    }

    #[test]
    fn what_comes_back_late_does_not_count() {
        let mut pieces = Pieces::new(2, 0);
        pieces.give(0, 100);
        pieces.reset();
        assert_eq!(pieces.free(), Some(1));
        pieces.give(1, 40);
        pieces.came_back(0);
        assert_eq!((pieces.free(), pieces.played()), (Some(0), 0));
        pieces.came_back(1);
        assert_eq!(pieces.played(), 40);
    }
}
