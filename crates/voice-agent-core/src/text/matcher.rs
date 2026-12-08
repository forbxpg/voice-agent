//! Replaces dictionary variants in text with their terms.

use super::dict::Entry;
use crate::text::morph::is_form_of;
use crate::text::token::{TokenKind, normalize, tokenize};
use std::borrow::Cow;

struct Pattern {
    words: Vec<String>,
    term: String,
}

pub struct Matcher {
    patterns: Vec<Pattern>,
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

                if words.len() != 1 {
                    continue;
                }
                patterns.push(Pattern {
                    words,
                    term: entry.term.clone(),
                });
            }
        }
        Self { patterns }
    }
    pub fn apply<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let mut out: Option<String> = None;
        let mut cursor = 0;
        for token in tokenize(text) {
            if token.kind != TokenKind::Word {
                continue;
            }
            let word = normalize(token.text);
            let Some(pattern) = self
                .patterns
                .iter()
                .find(|pattern| is_form_of(&word, &pattern.words[0]))
            else {
                continue;
            };
            let buf = out.get_or_insert_with(|| String::with_capacity(text.len()));
            buf.push_str(&text[cursor..token.start]); // (12)
            buf.push_str(&pattern.term);
            cursor = token.start + token.text.len();
        }
        match out {
            // (13)
            None => Cow::Borrowed(text),
            Some(mut buf) => {
                buf.push_str(&text[cursor..]);
                Cow::Owned(buf)
            }
        }
    }
}
