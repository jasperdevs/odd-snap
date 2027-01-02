//! How a picture goes on sheets of paper.

/// Hundredths of an inch per pixel. Paper is measured in those, and a picture is never printed larger than this.
const PIXEL: f32 = 100.0 / 96.0;
const MARGIN: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// What goes on one sheet: the rows of the picture from `from` on, always over its whole width, and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    pub from: f32,
    pub rows: f32,
    pub place: Place,
}

/// What is left of a sheet inside the margins. Those of a small label are smaller, or nothing would be left.
pub fn inside_margins(width: f32, height: f32) -> Place {
    let (x, y) = (MARGIN.min(width / 4.0), MARGIN.min(height / 4.0));
    Place { x, y, w: width - x * 2.0, h: height - y * 2.0 }
}

/// Fits the picture on the paper without enlarging it. Very long ones, like scrolling captures, go on several sheets.
pub fn arrange(width: i32, height: i32, paper: Place) -> Vec<Sheet> {
    let mut sheets = Vec::new();
    if width <= 0 || height <= 0 || paper.w <= 0.0 || paper.h <= 0.0 {
        return sheets;
    }
    let (width, height) = (width as f32, height as f32);
    let wide = PIXEL.min(paper.w / width);
    let whole = wide.min(paper.h / height);
    // Only when one sheet would make it less than half as large as it could be.
    let scale = if whole * 2.0 < wide { wide } else { whole };
    let x = paper.x + (paper.w - width * scale) / 2.0;
    let mut from = 0.0;
    while from < height - 0.5 {
        let rows = (height - from).min(paper.h / scale);
        sheets.push(Sheet { from, rows, place: Place { x, y: paper.y, w: width * scale, h: rows * scale } });
        from += rows;
    }
    sheets
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAPER: Place = Place { x: 40.0, y: 40.0, w: 747.0, h: 1089.0 };

    #[test]
    fn prints_everything_without_enlarging() {
        for (width, height, least, most) in [(200, 100, 1, 1), (4000, 2000, 1, 1), (1200, 12000, 6, 8)] {
            let sheets = arrange(width, height, PAPER);
            assert!((least..=most).contains(&sheets.len()), "{width} {height}: {}", sheets.len());
            assert!((sheets.iter().map(|s| s.rows).sum::<f32>() - height as f32).abs() < 0.5);
            for Sheet { place: p, .. } in sheets {
                assert!(p.x > PAPER.x - 0.1 && p.x + p.w < PAPER.x + PAPER.w + 0.1);
                assert!(p.y > PAPER.y - 0.1 && p.y + p.h < PAPER.y + PAPER.h + 0.1);
                assert!(p.w <= width as f32 * PIXEL + 0.1);
            }
        }
    }

    #[test]
    fn a_long_picture_goes_on_where_the_sheet_before_ended() {
        let sheets = arrange(1200, 12000, PAPER);
        for pair in sheets.windows(2) {
            assert_eq!(pair[0].from + pair[0].rows, pair[1].from);
            assert_eq!((pair[0].place.x, pair[0].place.w), (pair[1].place.x, pair[1].place.w));
        }
        // One sheet as long as it is good enough: this one becomes a little more than half as large.
        assert_eq!(arrange(747, 2100, PAPER).len(), 1);
        assert_eq!(arrange(747, 2200, PAPER).len(), 3);
    }

    #[test]
    fn small_paper_and_empty_pictures_end() {
        assert_eq!(inside_margins(827.0, 1169.0), Place { x: 40.0, y: 40.0, w: 747.0, h: 1089.0 });
        let label = inside_margins(60.0, 100.0);
        assert_eq!(label, Place { x: 15.0, y: 25.0, w: 30.0, h: 50.0 });
        assert_eq!(arrange(300, 400, label).len(), 1);
        assert!(arrange(0, 10, PAPER).is_empty());
        assert!(arrange(10, 10, Place { w: -20.0, ..PAPER }).is_empty());
    }
}
