//! What someone types, made into a question for the full text index. The letters that text recognition mixes up and
//! small typos are forgiven.

use crate::search::Sources;

/// A word in the index, and in how many pictures it is.
#[derive(Clone, Debug)]
pub(crate) struct KnownWord {
    pub text: String,
    pub pictures: i64,
    /// What it looks like when lookalike letters are the same.
    look: String,
}

impl KnownWord {
    pub fn new(text: String, pictures: i64) -> Self {
        Self { look: fold_lookalikes(&text), text, pictures }
    }
}

/// Small letters, with a space for everything that is neither a letter nor a number.
///
/// Unlike in C#, vowel signs such as those of Hindi count as letters, as they do in the index.
pub fn normalize(text: &str) -> String {
    let letters: String = text.chars().map(|c| if c.is_alphanumeric() { c.to_lowercase().next().unwrap_or(c) } else { ' ' }).collect();
    letters.split(' ').filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

/// How well a name and a text fit. All three are normalized. 0 is no match.
pub fn score(query: &str, text: &str, name: &str, exact: bool) -> i32 {
    let words = |text: &'_ str| text.split(' ').filter(|word| !word.is_empty()).map(str::to_owned).collect::<Vec<_>>();
    let (query_words, text_words, name_words) = (words(query), words(text), words(name));
    if query_words.is_empty() {
        return 1;
    }
    let count = query_words.len();
    let in_order = |words: &[String]| words.windows(count).any(|part| part == query_words);
    let starts_in_order = |words: &[String]| words.windows(count).any(|part| part.iter().zip(&query_words).all(|(word, start)| word.starts_with(start)));
    let mut score = 0;
    for (fits, points) in [
        (name == query, 1000),
        (text == query, 900),
        (in_order(&name_words), 700),
        (in_order(&text_words), 650),
        (starts_in_order(&name_words), 600),
        (starts_in_order(&text_words), 560),
    ] {
        score += if fits { points } else { 0 };
    }
    if exact {
        if count == 1 {
            score += if name_words.contains(&query_words[0]) { 120 } else { 0 };
            score += if text_words.contains(&query_words[0]) { 100 } else { 0 };
        }
        return score;
    }

    let mut matched = 0;
    for start in &query_words {
        let in_name = name_words.iter().any(|word| word.starts_with(start));
        let in_text = text_words.iter().any(|word| word.starts_with(start));
        score += if in_name { 20 } else { 0 } + if in_text { 12 } else { 0 };
        matched += usize::from(in_name || in_text);
    }
    let least = match count {
        1 => 1,
        2 | 3 => 2,
        _ => count - 1,
    };
    if matched < least {
        return 0;
    }
    score + if matched == count { 50 } else { matched as i32 * 8 }
}

/// Every word has to match, in any order, and the last letters may still be missing. Text that was misread ("rn" as
/// "m", "l" as "1") is found too, and so are the closest words when hardly any picture has the word as typed.
pub(crate) fn index_query(query: &str, sources: Sources, exact: bool, known: &[KnownWord]) -> String {
    let columns = match (sources.name, sources.text) {
        (true, true) => "fileName ocrText",
        (true, false) => "fileName",
        _ => "ocrText",
    };
    if exact {
        return format!("{{{columns}}} : \"{query}\"");
    }
    let words: Vec<_> = query
        .split(' ')
        .filter(|word| !word.is_empty())
        .map(|word| {
            if !has_similar(word) {
                return format!("\"{word}\"*");
            }
            let mut similar = misread(word, known);
            // A typo can be in a screenshot too, so one or two pictures with the word don't prove it was typed right.
            if known.iter().filter(|other| other.text.starts_with(word)).map(|other| other.pictures).sum::<i64>() < 3 {
                for other in with_typo(word, known) {
                    if !similar.contains(&other) {
                        similar.push(other);
                    }
                }
            }
            if similar.is_empty() {
                return format!("\"{word}\"*");
            }
            similar.insert(0, word);
            format!("({})", similar.iter().map(|word| format!("\"{word}\"*")).collect::<Vec<_>>().join(" OR "))
        })
        .collect();
    format!("{{{columns}}} : ({})", words.join(" AND "))
}

/// The words as typed, next to each other in the text of a picture. The last one may still be unfinished.
pub(crate) fn phrase_query(query: &str, exact: bool) -> String {
    format!("{{ocrText}} : \"{query}\"{}", if exact { "" } else { "*" })
}

fn fold_lookalikes(word: &str) -> String {
    word.replace("rn", "m").replace("vv", "w").replace('0', "o").replace(['1', 'i'], "l").replace('5', "s")
}

/// Whether other words are looked for too.
pub(crate) fn has_similar(word: &str) -> bool {
    word.chars().nth(2).is_some()
}

/// Words that look like the typed one, or start like it. They are the same word, read wrong.
fn misread<'a>(word: &str, known: &'a [KnownWord]) -> Vec<&'a str> {
    let length = word.chars().count();
    // A zero with a line through it is often read as an "e". Only for numbers: "feel" is not "fool".
    let number = word.contains(char::is_numeric);
    let fold = |look: &str| if number { look.replace('e', "o") } else { look.to_owned() };
    let look = fold(&fold_lookalikes(word));
    let mut found: Vec<_> = known
        .iter()
        .filter(|other| {
            (if number { fold(&other.look).starts_with(&look) } else { other.look.starts_with(&look) })
                && !other.text.starts_with(word)
                // "100" is not "look", and "look" is not "100".
                && other.text.chars().take(length).any(|c| if number { c.is_numeric() } else { c.is_alphabetic() })
        })
        .collect();
    found.sort_by_key(|other| std::cmp::Reverse(other.pictures));
    found.iter().take(16).map(|other| other.text.as_str()).collect()
}

/// One typo is forgiven from four letters, two from eight, also while the end is still missing. Numbers have to be right.
fn with_typo<'a>(word: &str, known: &'a [KnownWord]) -> Vec<&'a str> {
    let letters: Vec<_> = word.chars().collect();
    if letters.len() < 4 || word.contains(char::is_numeric) {
        return vec![];
    }
    let allowed = if letters.len() >= 8 { 2 } else { 1 };
    let (mut text, mut rows) = (Vec::new(), Default::default());
    let mut found: Vec<_> = known
        .iter()
        .filter(|other| !other.text.starts_with(word))
        .filter_map(|other| {
            // There are at least as many bytes as letters.
            if other.text.len() + allowed < letters.len() {
                return None;
            }
            text.clear();
            text.extend(other.text.chars());
            let distance = if text.len() + allowed < letters.len() { return None } else { typos(&letters, &text, allowed, true, &mut rows) };
            (distance <= allowed).then(|| ((distance, text.len().abs_diff(letters.len()), std::cmp::Reverse(other.pictures)), other))
        })
        .collect();
    found.sort_by_key(|(order, _)| *order);
    found.iter().take(8).map(|(_, other)| other.text.as_str()).collect()
}

/// Letters added, left out, replaced or swapped with their neighbor. Stops counting past the limit. With `unfinished`
/// it compares with the start of the second word, wherever it fits best.
fn typos(a: &[char], b: &[char], limit: usize, unfinished: bool, rows: &mut [Vec<usize>; 3]) -> usize {
    // Nothing after this can be part of the best start.
    let b = if unfinished { &b[..b.len().min(a.len() + limit)] } else { b };
    let [before_previous, previous, current] = rows;
    for row in [&mut *before_previous, &mut *previous, &mut *current] {
        row.clear();
        row.extend(0..=b.len());
    }
    for i in 1..=a.len() {
        current[0] = i;
        for j in 1..=b.len() {
            let mut value = (current[j - 1] + 1).min(previous[j] + 1).min(previous[j - 1] + usize::from(a[i - 1] != b[j - 1]));
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                value = value.min(before_previous[j - 2] + 1);
            }
            current[j] = value;
        }
        if current.iter().all(|value| *value > limit) {
            return limit + 1;
        }
        std::mem::swap(before_previous, previous);
        std::mem::swap(previous, current);
    }
    if unfinished { previous.iter().copied().min().unwrap_or(0) } else { previous[b.len()] }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Sources = Sources { name: true, text: true };

    fn query(typed: &str, exact: bool, known: &[(&str, i64)]) -> String {
        index_query(typed, ALL, exact, &known.iter().map(|(text, pictures)| KnownWord::new((*text).into(), *pictures)).collect::<Vec<_>>())
    }

    const WORDS: [(&str, i64); 7] = [("receipt", 5), ("recipe", 5), ("password", 5), ("error", 5), ("invoice", 5), ("2026", 5), ("look", 5)];

    #[test]
    fn counts_typos() {
        let count = |a: &str, b: &str| typos(&a.chars().collect::<Vec<_>>(), &b.chars().collect::<Vec<_>>(), 2, false, &mut Default::default());
        // Swapped letters are one typo.
        for (typed, meant, expected) in [("recipt", "receipt", 1), ("pasword", "password", 1), ("reciept", "receipt", 1), ("invoice", "invoice", 0), ("cat", "horse", 3)] {
            assert_eq!(count(typed, meant), expected, "{typed}");
        }
        let long = "x".repeat(126);
        assert_eq!(count(&format!("{long}ab"), &format!("{long}ba")), 1);
    }

    #[test]
    fn a_misspelled_word_also_searches_the_closest_known_words() {
        assert_eq!(query("pasword invoice", false, &WORDS), r#"{fileName ocrText} : (("pasword"* OR "password"*) AND "invoice"*)"#);
        // The start of a known word, a number, and one that has to match exactly.
        for (typed, exact) in [("invo", false), ("2025", false), ("eror", true)] {
            assert!(!query(typed, exact, &WORDS).contains(" OR "), "{typed}");
        }
        assert!(index_query("invoice", Sources { name: true, text: false }, false, &[]).starts_with("{fileName} :"));
    }

    #[test]
    fn finds_words_that_were_misread_and_no_others() {
        for (typed, read) in [("learn", "leam"), ("email", "emai1"), ("network", "netvvork"), ("2026", "2e26"), ("video37", "vide037")] {
            assert!(query(typed, false, &[(typed, 9), (read, 1)]).contains(&format!("\"{read}\"*")), "{typed}");
        }
        for (typed, other) in [("100", "look"), ("look", "1001"), ("2026", "2025"), ("feel", "fool"), ("form", "from")] {
            assert!(!query(typed, false, &[(typed, 9), (other, 9)]).contains(other), "{typed}");
        }
    }

    #[test]
    fn a_typo_is_forgiven_while_typing_and_when_a_picture_has_it_too() {
        assert!(query("recie", false, &[("receipt", 9)]).contains("\"receipt\"*"));
        assert!(query("reciept", false, &[("receipt", 9), ("reciept", 1)]).contains("\"receipt\"*"));
    }

    #[test]
    fn words_next_to_each_other_are_looked_up_in_the_index() {
        assert_eq!(phrase_query("unpaid invo", false), "{ocrText} : \"unpaid invo\"*");
        assert_eq!(phrase_query("unpaid invoice", true), "{ocrText} : \"unpaid invoice\"");
    }

    #[test]
    fn scores_like_csharp() {
        assert_eq!(normalize("  Total: 12,50 €\n(ÜBER) "), "total 12 50 über");
        assert_eq!(score("", "a", "b", false), 1);
        // Worked out by hand from ImageSearchQueryMatcher.
        assert_eq!(score("invoice", "", "invoice", false), 1000 + 700 + 600 + 20 + 50);
        assert_eq!(score("invoice", "", "invoice", true), 1000 + 700 + 600 + 120);
        assert_eq!(score("amount due", "the amount due now", "", false), 650 + 560 + 2 * 12 + 50);
        assert_eq!(score("a b c", "a b", "", false), 2 * 12 + 2 * 8);
        assert_eq!(score("a b", "a", "", false), 0);
    }
}
