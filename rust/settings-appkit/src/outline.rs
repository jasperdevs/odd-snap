//! Reads outlines like "M1,2h3v4z", for the pictures that Apple has none of.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Move(f64, f64),
    Line(f64, f64),
    Close,
}

/// Straight lines only. Nothing for an outline with something else in it, so no wrong picture is drawn.
pub fn steps(outline: &str) -> Option<Vec<Step>> {
    let mut steps = Vec::new();
    let (mut x, mut y, mut start) = (0.0, 0.0, (0.0, 0.0));
    let mut rest = outline;
    while let Some(at) = rest.find(|c: char| c.is_ascii_alphabetic()) {
        let command = rest[at..].chars().next()?;
        let after = &rest[at + 1..];
        let end = after.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(after.len());
        let numbers: Vec<f64> = after[..end].split([' ', ',']).filter(|n| !n.is_empty()).map(str::parse).collect::<Result<_, _>>().ok()?;
        rest = &after[end..];
        match (command, &numbers[..]) {
            ('M', [to_x, to_y]) => {
                (x, y) = (*to_x, *to_y);
                start = (x, y);
                steps.push(Step::Move(x, y));
                continue;
            }
            ('L', [to_x, to_y]) => (x, y) = (*to_x, *to_y),
            ('h', [by]) => x += by,
            ('v', [by]) => y += by,
            ('H', [to]) => x = *to,
            ('V', [to]) => y = *to,
            ('z' | 'Z', []) => {
                (x, y) = start;
                steps.push(Step::Close);
                continue;
            }
            _ => return None,
        }
        steps.push(Step::Line(x, y));
    }
    Some(steps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_pages::{pages, Icon, LOGO};

    #[test]
    fn reads_a_square() {
        use Step::*;
        assert_eq!(steps("M1,2h3v4h-3z"), Some(vec![Move(1.0, 2.0), Line(4.0, 2.0), Line(4.0, 6.0), Line(1.0, 6.0), Close]));
        assert_eq!(steps("M1,2 C1,2,3,4,5,6"), None);
        assert_eq!(steps("M1,x"), None);
    }

    #[test]
    fn reads_every_picture() {
        let letters = LOGO.chars().filter(char::is_ascii_alphabetic).count();
        assert_eq!(steps(LOGO).map(|steps| steps.len()), Some(letters));
        for row in pages().iter().flat_map(|page| &page.groups).flat_map(|group| &group.rows) {
            if let Some(Icon::Drawing(parts)) = row.icon {
                for (_, outline) in parts {
                    assert!(steps(outline).is_some_and(|steps| !steps.is_empty()), "{}", row.title);
                }
            }
        }
    }
}
