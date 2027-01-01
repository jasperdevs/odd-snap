//! Whether a window still has what was drawn in it last.

const MANY: usize = 32;

/// Known by where its pixels are, and by some of them: what is made later can be at the place of one that is gone.
#[derive(Default)]
pub struct LastWindow(Option<(usize, usize, [u32; MANY])>);

impl LastWindow {
    fn look(pixels: &[u32]) -> (usize, usize, [u32; MANY]) {
        let at = |i: usize| (pixels.len() * i + pixels.len() / 2) / MANY;
        (pixels.as_ptr() as usize, pixels.len(), std::array::from_fn(|i| pixels.get(at(i)).copied().unwrap_or(0)))
    }

    pub fn is(&self, pixels: &[u32]) -> bool {
        self.0 == Some(Self::look(pixels))
    }

    /// After something was drawn in it.
    pub fn keep(&mut self, pixels: &[u32]) {
        self.0 = Some(Self::look(pixels));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_one_at_the_same_place_is_not_the_same() {
        let (mut window, mut last) = (vec![0u32; 500], LastWindow::default());
        assert!(!last.is(&window));
        window.fill(0xFF12_3456);
        last.keep(&window);
        assert!(last.is(&window) && !last.is(&window[..400]) && !last.is(&window.clone()));
        window.fill(0);
        assert!(!last.is(&window));
        last.keep(&[]);
        assert!(last.is(&[]) && !last.is(&window));
    }
}
