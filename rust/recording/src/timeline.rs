//! What to keep of a recording, and how fast to play it.

use std::time::Duration;

pub const SHORTEST: Duration = Duration::from_millis(100);
/// One and a half is for talking, the fast ones for waiting.
pub const SPEEDS: [f64; 7] = [0.5, 1.0, 1.25, 1.5, 2.0, 4.0, 8.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub from: Duration,
    pub to: Duration,
    pub speed: f64,
    pub removed: bool,
}

impl Part {
    pub fn length(self) -> Duration {
        self.to.saturating_sub(self.from)
    }

    fn played(self) -> Duration {
        self.length().div_f64(self.speed)
    }
}

/// Parts cover the whole recording without gaps, and times always refer to the recording as it was made. Every change
/// gives a new one, so undo can go back to an earlier one.
#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    pub duration: Duration,
    pub start: Duration,
    pub end: Duration,
    pub parts: Vec<Part>,
}

impl Timeline {
    pub fn whole(duration: Duration) -> Self {
        let all = Part { from: Duration::ZERO, to: duration, speed: 1.0, removed: false };
        Self { duration, start: Duration::ZERO, end: duration, parts: vec![all] }
    }

    /// What will be in the result, in order.
    pub fn kept(&self) -> Vec<Part> {
        let mut kept: Vec<Part> = Vec::new();
        for part in self.parts.iter().filter(|part| !part.removed) {
            let cut = Part { from: part.from.max(self.start), to: part.to.min(self.end), ..*part };
            if cut.length().is_zero() {
                continue;
            }
            match kept.last_mut() {
                // Neighbors that are treated the same need no seam.
                Some(last) if last.to == cut.from && last.speed == cut.speed => last.to = cut.to,
                _ => kept.push(cut),
            }
        }
        kept
    }

    pub fn result_length(&self) -> Duration {
        self.kept().into_iter().map(Part::played).sum()
    }

    pub fn is_whole(&self) -> bool {
        self.only_ends_cut() && self.result_length() + Duration::from_millis(20) >= self.duration
    }

    /// Much faster to save than anything else.
    pub fn only_ends_cut(&self) -> bool {
        matches!(self.kept()[..], [Part { speed: 1.0, .. }])
    }

    pub fn index_at(&self, time: Duration) -> usize {
        self.parts.iter().position(|part| time < part.to).unwrap_or(self.parts.len() - 1)
    }

    pub fn can_split_at(&self, time: Duration) -> bool {
        let part = self.parts[self.index_at(time)];
        time.saturating_sub(part.from) >= SHORTEST && part.to.saturating_sub(time) >= SHORTEST
    }

    pub fn split_at(&self, time: Duration) -> Self {
        let mut next = self.clone();
        if self.can_split_at(time) {
            let index = self.index_at(time);
            next.parts.insert(index + 1, Part { from: time, ..self.parts[index] });
            next.parts[index].to = time;
        }
        next
    }

    pub fn with_speed(&self, index: usize, speed: f64) -> Self {
        let mut next = self.clone();
        next.parts[index].speed = speed;
        next
    }

    /// Something always has to be left.
    pub fn with_removed(&self, index: usize, removed: bool) -> Self {
        let mut next = self.clone();
        next.parts[index].removed = removed;
        next.or(self)
    }

    fn or(self, before: &Self) -> Self {
        if self.kept().is_empty() { before.clone() } else { self }
    }

    /// Moves the seam after this part.
    pub fn move_seam(&self, index: usize, time: Duration) -> Self {
        let mut next = self.clone();
        let time = time.min(self.parts[index + 1].to.saturating_sub(SHORTEST)).max(self.parts[index].from + SHORTEST);
        next.parts[index].to = time;
        next.parts[index + 1].from = time;
        next.or(self)
    }

    /// Makes two parts one again. The first one decides what happens to it, unless nothing would be left.
    pub fn remove_seam(&self, index: usize) -> Self {
        let mut next = self.clone();
        next.parts[index].to = next.parts.remove(index + 1).to;
        next.parts[index].removed &= !next.kept().is_empty();
        next
    }

    pub fn with_start(&self, time: Duration) -> Self {
        // Not past the last part that is kept.
        let last = self.kept().last().map_or(self.end, |part| part.to);
        Self { start: time.min(last.saturating_sub(SHORTEST)), ..self.clone() }
    }

    pub fn with_end(&self, time: Duration) -> Self {
        let first = self.kept().first().map_or(self.start, |part| part.from);
        Self { end: time.max(first + SHORTEST).min(self.duration), ..self.clone() }
    }

    /// When a moment of the recording comes in the result. What was removed is at the seam.
    pub fn to_result(&self, time: Duration) -> Duration {
        self.kept().into_iter().take_while(|part| part.from < time).map(|part| Part { to: part.to.min(time), ..part }.played()).sum()
    }

    /// The next moment that is kept, from this one on, and its speed.
    pub fn next_kept(&self, time: Duration) -> Option<(Duration, f64)> {
        self.kept().into_iter().find(|part| time < part.to).map(|part| (time.max(part.from), part.speed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(seconds: f64) -> Duration {
        Duration::from_secs_f64(seconds)
    }

    fn three() -> Timeline {
        Timeline::whole(s(20.0)).split_at(s(5.0)).split_at(s(15.0))
    }

    #[test]
    fn splitting_alone_changes_nothing() {
        assert_eq!((three().parts.len(), three().kept().len(), three().result_length()), (3, 1, s(20.0)));
        assert!(three().is_whole());
    }

    #[test]
    fn removing_the_middle_moves_the_rest_forward() {
        let cut = three().with_removed(1, true);
        assert_eq!(cut.result_length(), s(10.0));
        assert_eq!([3.0, 9.0, 17.0].map(|time| cut.to_result(s(time))), [s(3.0), s(5.0), s(7.0)]);
        assert_eq!(cut.next_kept(s(8.0)), Some((s(15.0), 1.0)));
        assert_eq!(cut.next_kept(s(20.0)), None);
        assert!(!cut.only_ends_cut());
    }

    #[test]
    fn speed_and_ends_work_together() {
        let edited = three().with_speed(1, 4.0).with_start(s(1.0)).with_end(s(17.0));
        assert_eq!(edited.result_length(), s(4.0 + 2.5 + 2.0));
        assert_eq!(edited.to_result(s(10.0)), s(4.0 + 1.25));
        let ends = Timeline::whole(s(20.0)).with_start(s(2.0));
        assert!(ends.only_ends_cut() && !ends.is_whole());
        assert!(!Timeline::whole(s(20.0)).with_speed(0, 2.0).is_whole());
    }

    #[test]
    fn something_is_always_left() {
        let one = three().with_removed(0, true).with_removed(2, true);
        assert_eq!(one.with_removed(1, true), one);
        let late = one.with_start(s(50.0));
        assert!(late.start < late.end);
        assert_eq!(Timeline::whole(s(0.05)).with_start(s(1.0)).start, Duration::ZERO);
    }

    #[test]
    fn handles_and_seams_leave_something_beside_removed_parts() {
        let first = Timeline::whole(s(20.0)).split_at(s(5.0)).with_removed(1, true);
        assert_eq!(first.with_start(s(10.0)).start, s(4.9));
        assert_eq!(first.with_start(s(2.0)).start, s(2.0));
        let last = Timeline::whole(s(20.0)).split_at(s(5.0)).with_removed(0, true);
        assert_eq!(last.with_end(s(1.0)).end, s(5.1));
        assert_eq!(last.with_end(s(9.0)).end, s(9.0));
        let late = first.with_start(s(4.0));
        assert_eq!(late.move_seam(0, s(2.0)), late);
        let joined = last.with_end(s(8.0)).remove_seam(0);
        assert_eq!((joined.parts.len(), joined.result_length()), (1, s(8.0)));
        let gone = three().with_removed(0, true).remove_seam(0);
        assert_eq!(gone.result_length(), s(5.0));
    }

    #[test]
    fn seams_stay_between_their_neighbors() {
        let moved = three().move_seam(0, s(19.0));
        assert_eq!((moved.parts[0].to, moved.parts[1].from), (s(14.9), s(14.9)));
        assert_eq!(three().remove_seam(0).parts.len(), 2);
        assert!(!three().can_split_at(s(5.01)));
    }
}
