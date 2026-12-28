//! Makes a long list shorter while someone types.

/// The numbers of the texts that fit, with those that start like it first.
pub fn filtered(texts: &[String], query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    let lower: Vec<String> = texts.iter().map(|text| text.to_lowercase()).collect();
    let starts = |n: &usize| lower[*n].starts_with(&query);
    let has_all = |n: &usize| query.split_whitespace().all(|word| lower[*n].contains(word));
    let (mut first, rest): (Vec<usize>, Vec<usize>) = (0..texts.len()).filter(has_all).partition(starts);
    first.extend(rest);
    first
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_fits() {
        let all = ["Bahasa Indonesia", "Deutsch", "English (UK)", "Old English", "\u{420}\u{443}\u{441}\u{441}\u{43a}\u{438}\u{439}"].map(String::from);
        assert_eq!(filtered(&all, " "), [0, 1, 2, 3, 4]);
        assert_eq!(filtered(&all, "ENGL"), [2, 3]);
        assert_eq!(filtered(&all, "uk engl"), [2]);
        assert_eq!(filtered(&all, "\u{420}\u{423}"), [4]);
        assert!(filtered(&all, "xyz").is_empty());
    }
}
