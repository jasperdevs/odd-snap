//! Work on large pictures with several threads. What comes out never depends on how many there are.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// So many pixels are worth another thread: starting one takes about as long as copying them.
const WORTH_ONE: usize = 120_000;
/// More would only wait for the memory.
const MOST: usize = 10;

/// How many threads to use for so many pixels.
pub fn threads_for(pixels: usize) -> usize {
    if pixels < WORTH_ONE * 2 {
        return 1;
    }
    std::thread::available_parallelism().map_or(1, |n| n.get()).min(MOST).min(pixels / WORTH_ONE)
}

/// Does `count` pieces of work with so many threads, and gives what each made, in order. A panic goes on here.
pub fn each<T: Send>(count: usize, threads: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = threads.min(count);
    if threads <= 1 {
        return (0..count).map(work).collect();
    }
    let next = AtomicUsize::new(0);
    let made = Mutex::new(Vec::with_capacity(count));
    let run = || loop {
        let i = next.fetch_add(1, Ordering::Relaxed);
        if i >= count {
            return;
        }
        let one = work(i);
        made.lock().unwrap_or_else(|broken| broken.into_inner()).push((i, one));
    };
    std::thread::scope(|scope| {
        (1..threads).for_each(|_| {
            scope.spawn(run);
        });
        run();
    });
    let mut made = made.into_inner().unwrap_or_else(|broken| broken.into_inner());
    made.sort_unstable_by_key(|(i, _)| *i);
    made.into_iter().map(|(_, one)| one).collect()
}

/// Gives the rows of a picture to several threads, a part to each: the number of its first row, and its pixels. `width`
/// is how many values a row has.
pub fn rows<T: Send>(pixels: &mut [T], width: usize, threads: usize, work: impl Fn(usize, &mut [T]) + Sync) {
    let height = if width == 0 { 0 } else { pixels.len() / width };
    let threads = threads.min(height);
    if threads <= 1 {
        return work(0, pixels);
    }
    let rows = height.div_ceil(threads);
    let work = &work;
    std::thread::scope(|scope| {
        let mut parts = pixels.chunks_mut(rows * width).enumerate();
        let own = parts.next();
        for (i, part) in parts {
            scope.spawn(move || work(i * rows, part));
        }
        if let Some((_, part)) = own {
            work(0, part);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_done_once_and_in_order() {
        for threads in [1, 3, 8] {
            assert_eq!(each(100, threads, |i| i * 2), (0..100).map(|i| i * 2).collect::<Vec<_>>());
            let mut all = vec![0; 7 * 23];
            rows(&mut all, 7, threads, |first, part| part.iter_mut().enumerate().for_each(|(i, v)| *v += first * 7 + i));
            assert_eq!(all, (0..7 * 23).collect::<Vec<_>>());
        }
        assert!(each(0, 4, |i| i).is_empty());
        rows(&mut [0u8; 0], 0, 4, |_, part| assert!(part.is_empty()));
        assert_eq!(threads_for(100), 1);
    }
}
