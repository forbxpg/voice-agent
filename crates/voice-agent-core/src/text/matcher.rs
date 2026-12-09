//! Replaces dictionary variants in text with their terms.

use std::borrow::Cow;

use super::dict::Entry;
use super::morph::is_form_of;
use super::token::{TokenKind, normalize, tokenize};

/// Dictionary prepared for search: built once, applied to every phrase.
#[derive(Debug)]
pub struct Matcher {
    patterns: Vec<Pattern>,
}

/// One variant of one entry, ready for comparison.
#[derive(Debug)]
struct Pattern {
    /// Normalized words of the variant; never empty (`Matcher::new` skips empty ones).
    words: Vec<String>,
    /// What to write instead of the variant.
    term: String,
    /// Variant length in chars: breaks ties between patterns with equal word counts.
    len_chars: usize,
}

/// A word of the input text with what matching needs to know about it.
struct Word<'a> {
    text: &'a str,
    /// Byte offset of the word in the input text.
    start: usize,
    norm: String,
    /// Only whitespace separates this word from the previous one.
    after_space: bool,
}

impl Matcher {
    pub fn new(entries: &[Entry]) -> Self {
        let mut patterns = Vec::new();
        for entry in entries {
            for variant in &entry.variants {
                let words: Vec<String> = normalize(variant)
                    .split_whitespace()
                    .map(String::from)
                    .collect();
                if words.is_empty() {
                    continue;
                }
                patterns.push(Pattern {
                    words,
                    term: entry.term.clone(),
                    len_chars: variant.trim().chars().count(),
                });
            }
        }
        Self { patterns }
    }

    /// Returns the text with every variant replaced by its term.
    /// Borrows the input when nothing was replaced.
    pub fn apply<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let words = words(text);
        let mut out: Option<String> = None;
        let mut cursor = 0;
        let mut i = 0;
        while i < words.len() {
            let Some(pattern) = self.best_at(&words[i..]) else {
                i += 1;
                continue;
            };
            let first = &words[i];
            let last = &words[i + pattern.words.len() - 1];
            let end = last.start + last.text.len();
            let matched = &text[first.start..end];

            let buf = out.get_or_insert_with(|| String::with_capacity(text.len()));
            buf.push_str(&text[cursor..first.start]);
            if is_latin_spelling(matched, &pattern.term) {
                buf.push_str(matched);
            } else {
                buf.push_str(&pattern.term);
            }
            cursor = end;
            i += pattern.words.len();
        }
        match out {
            None => Cow::Borrowed(text),
            Some(mut buf) => {
                buf.push_str(&text[cursor..]);
                Cow::Owned(buf)
            }
        }
    }

    /// The pattern that matches at the start of `words`: most words first, then longest.
    fn best_at(&self, words: &[Word<'_>]) -> Option<&Pattern> {
        self.patterns
            .iter()
            .filter(|pattern| pattern.fits(words))
            .max_by_key(|pattern| (pattern.words.len(), pattern.len_chars))
    }
}

impl Pattern {
    /// The pattern matches at the start of `words`: inner words exactly,
    /// the last one with a case ending, only spaces between them.
    fn fits(&self, words: &[Word<'_>]) -> bool {
        let n = self.words.len();
        words.len() >= n
            && self
                .words
                .iter()
                .zip(words)
                .enumerate()
                .all(|(k, (part, word))| {
                    let joined = k == 0 || word.after_space;
                    let is_last = k + 1 == n;
                    let form = if is_last {
                        is_form_of(&word.norm, part)
                    } else {
                        word.norm == *part
                    };
                    joined && form
                })
    }
}

fn words(text: &str) -> Vec<Word<'_>> {
    let mut words = Vec::new();
    let mut after_space = false;
    for token in tokenize(text) {
        match token.kind {
            TokenKind::Gap => {
                after_space = token.text.chars().all(char::is_whitespace);
            }
            TokenKind::Word => {
                words.push(Word {
                    text: token.text,
                    start: token.start,
                    norm: normalize(token.text),
                    after_space,
                });
                after_space = false;
            }
        }
    }
    words
}

/// The user already wrote the term in Latin («docker»): keep their spelling.
fn is_latin_spelling(matched: &str, term: &str) -> bool {
    !matched.chars().any(is_cyrillic) && normalize(matched) == normalize(term)
}

fn is_cyrillic(ch: char) -> bool {
    matches!(ch, '\u{0400}'..='\u{04FF}')
}
