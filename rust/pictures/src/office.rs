//! What sending a picture to Word, PowerPoint or Excel needs. No file is made for them: a running or new program is
//! asked to put the picture in, which only the Windows part can do.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Word,
    PowerPoint,
    Excel,
}

impl Target {
    pub const ALL: [Self; 3] = [Self::Word, Self::PowerPoint, Self::Excel];

    pub fn name(self) -> &'static str {
        match self {
            Self::Word => "Word",
            Self::PowerPoint => "PowerPoint",
            Self::Excel => "Excel",
        }
    }

    /// What Windows knows the program by.
    pub fn program(self) -> String {
        format!("{}.Application", self.name())
    }
}

/// Left, top, width and height of a picture on a slide: as large as fits, half an inch from the edges.
pub fn on_slide(width: i32, height: i32, slide_width: f32, slide_height: f32) -> (f32, f32, f32, f32) {
    const EDGE: f32 = 36.0;
    let (width, height) = (width as f32, height as f32);
    let scale = ((slide_width - EDGE * 2.0) / width).min((slide_height - EDGE * 2.0) / height);
    (EDGE, EDGE, width * scale, height * scale)
}

/// The kinds of files another program can be chosen for.
pub const OPEN_WITH: [&str; 8] = [".png", ".jpg", ".jpeg", ".bmp", ".gif", ".mp4", ".webm", ".mkv"];

/// "PNG " and ".png" are both ".png". None for a kind that has no program.
pub fn open_with_ending(ending: &str) -> Option<&'static str> {
    let ending = ending.trim().to_ascii_lowercase();
    OPEN_WITH.into_iter().find(|known| *known == ending || known[1..] == ending)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_fills_the_slide_but_for_the_edges() {
        assert_eq!(on_slide(888, 100, 960.0, 540.0), (36.0, 36.0, 888.0, 100.0));
        let (_, _, w, h) = on_slide(1000, 4000, 960.0, 540.0);
        assert_eq!((w, h), (117.0, 468.0));
        assert_eq!(Target::PowerPoint.program(), "PowerPoint.Application");
    }

    #[test]
    fn endings_are_found_however_they_are_written() {
        assert_eq!(open_with_ending(" PNG"), Some(".png"));
        assert_eq!(open_with_ending(".mkv"), Some(".mkv"));
        assert_eq!(open_with_ending(".webp"), None);
        assert_eq!(open_with_ending(""), None);
    }
}
