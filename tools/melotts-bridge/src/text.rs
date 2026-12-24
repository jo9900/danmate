//! Rewrites chat text into something MeloTTS reads the way people say it.

use std::collections::{HashMap, HashSet};

/// A run of at least this many sixes is chat praise, not a number.
const MIN_PRAISE_SIXES: usize = 3;
/// Praise longer than this adds nothing but waiting time.
const MAX_PRAISE_SIXES: usize = 6;
const SIX: char = '\u{516d}';
/// An unknown Latin word is spelled out only up to this length.
const MAX_SPELLED_LETTERS: usize = 12;
/// Without a final stop the model swallows the last words of a line.
const FULL_STOP: char = '\u{3002}';
const SENTENCE_ENDS: [char; 6] = [FULL_STOP, '\u{ff01}', '\u{ff1f}', '.', '!', '?'];

pub struct Rewriter {
    readings: HashMap<String, String>,
    /// Latin words the model can pronounce; it silently drops all others.
    known_words: HashSet<String>,
}

impl Rewriter {
    pub fn new(readings: &str, lexicon: &str) -> Self {
        Self { readings: parse_readings(readings), known_words: latin_words(lexicon) }
    }

    pub fn rewrite(&self, text: &str) -> String {
        let mut parts: Vec<String> = Vec::new();
        for token in tokens(text) {
            parts.push(self.reading_of(&token));
        }
        let mut line = join(&parts);
        if !line.ends_with(SENTENCE_ENDS) {
            line.push(FULL_STOP);
        }
        line
    }

    fn reading_of(&self, token: &str) -> String {
        let lower = token.to_ascii_lowercase();
        if let Some(reading) = self.readings.get(&lower) {
            return reading.clone();
        }
        let length = token.len();
        if length >= MIN_PRAISE_SIXES && token.bytes().all(|byte| byte == b'6') {
            return SIX.to_string().repeat(length.min(MAX_PRAISE_SIXES));
        }
        let is_latin = token.bytes().all(|byte| byte.is_ascii_alphabetic());
        if !is_latin || self.known_words.contains(&lower) {
            return token.to_owned();
        }
        let letters: Vec<String> =
            token.chars().take(MAX_SPELLED_LETTERS).map(|letter| letter.to_ascii_uppercase().to_string()).collect();
        letters.join(" ")
    }
}

fn parse_readings(source: &str) -> HashMap<String, String> {
    source
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .map(|(word, reading)| (word.trim().to_ascii_lowercase(), reading.trim().to_owned()))
        .filter(|(word, _)| !word.is_empty())
        .collect()
}

fn latin_words(lexicon: &str) -> HashSet<String> {
    lexicon
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|word| word.bytes().all(|byte| byte.is_ascii_alphabetic()))
        .map(str::to_ascii_lowercase)
        .collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Latin,
    Digits,
    Space,
    Other,
}

fn kind_of(character: char) -> Kind {
    match character {
        'a'..='z' | 'A'..='Z' => Kind::Latin,
        '0'..='9' => Kind::Digits,
        _ if character.is_whitespace() || character.is_control() || character == '_' => Kind::Space,
        _ => Kind::Other,
    }
}

/// Runs of letters, runs of digits, and everything else; spaces only separate.
fn tokens(text: &str) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    let mut previous = Kind::Space;
    for character in text.chars() {
        let kind = kind_of(character);
        if kind != Kind::Space {
            match result.last_mut() {
                Some(last) if kind == previous => last.push(character),
                _ => result.push(character.to_string()),
            }
        }
        previous = kind;
    }
    result
}

/// Latin words need spaces between them; Chinese must not have any, or the
/// model pauses inside a sentence.
fn join(parts: &[String]) -> String {
    let mut result = String::new();
    for part in parts {
        let needs_space = result.chars().last().is_some_and(|last| last.is_ascii_alphanumeric())
            && part.starts_with(|first: char| first.is_ascii_alphanumeric());
        if needs_space {
            result.push(' ');
        }
        result.push_str(part);
    }
    result
}

/// Whether any character can be spoken at all; emoji and punctuation cannot.
pub fn is_speakable(text: &str) -> bool {
    text.chars().any(|character| character.is_ascii_alphanumeric() || ('\u{4e00}'..='\u{9fff}').contains(&character))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rewriter() -> Rewriter {
        Rewriter::new("\u{feff}# note\nyyds=\u{6c38}\u{8fdc}\u{7684}\u{795e}\n", "boss b aa s 7 9 7\nkevin k eh 7 9\n\u{4e3b} zh u 3 3\n")
    }

    #[test]
    fn reads_sixes_one_by_one() {
        assert_eq!(rewriter().rewrite("666"), "\u{516d}\u{516d}\u{516d}\u{3002}");
        assert_eq!(rewriter().rewrite("66666666666").chars().count(), MAX_PRAISE_SIXES + 1);
        assert_eq!(rewriter().rewrite("66"), "66\u{3002}");
        assert_eq!(rewriter().rewrite("1666"), "1666\u{3002}");
    }

    #[test]
    fn uses_the_reading_table_whatever_the_case() {
        assert_eq!(rewriter().rewrite("YYDS\u{ff01}"), "\u{6c38}\u{8fdc}\u{7684}\u{795e}\u{ff01}");
    }

    #[test]
    fn spells_unknown_words_and_keeps_known_ones() {
        assert_eq!(rewriter().rewrite("boss xqzv"), "boss X Q Z V\u{3002}");
        assert_eq!(rewriter().rewrite("Kevin_2077"), "Kevin 2077\u{3002}");
    }

    #[test]
    fn removes_spaces_between_chinese_and_control_characters() {
        assert_eq!(rewriter().rewrite("\u{4e3b} \u{64ad}\0\n\u{597d}"), "\u{4e3b}\u{64ad}\u{597d}\u{3002}");
    }

    #[test]
    fn knows_what_cannot_be_spoken() {
        assert!(!is_speakable("\u{1f602}\u{ff01}"));
        assert!(is_speakable("\u{1f602}\u{597d}"));
    }
}
