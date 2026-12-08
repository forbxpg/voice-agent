//! Splitting text into words and the gaps between them.

/// What a token is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TokenKind {
    /// Letters and digits.
    Word,
    /// Spaces, punctuation, emoji and everything else.
    Gap,
}

impl From<char> for TokenKind {
    fn from(ch: char) -> Self {
        if ch.is_alphanumeric() {
            TokenKind::Word
        } else {
            TokenKind::Gap
        }
    }
}

/// A piece of the input text: a run of chars of one kind.
#[derive(Debug)]
pub(crate) struct Token<'a> {
    /// Byte offset of the token in the input text.
    pub(crate) start: usize,
    pub(crate) text: &'a str,
    pub(crate) kind: TokenKind,
}

/// Lowercase and «ё» → «е», so spellings compare equal.
pub(crate) fn normalize(text: &str) -> String {
    text.to_lowercase().replace('ё', "е")
}

/// Splits the text into alternating word and gap tokens.
///
/// Joining all token texts gives back the input exactly.
pub(crate) fn tokenize(text: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((start, ch)) = chars.next() {
        let kind = TokenKind::from(ch);
        while chars
            .next_if(|&(_, next)| TokenKind::from(next) == kind)
            .is_some()
        {}
        // The piece ends where the next char starts, or at the end of the text.
        let end = chars.peek().map_or(text.len(), |&(at, _)| at);
        tokens.push(Token {
            start,
            text: &text[start..end],
            kind,
        });
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(text: &str) -> Vec<(usize, &str, TokenKind)> {
        tokenize(text)
            .iter()
            .map(|token| (token.start, token.text, token.kind))
            .collect()
    }

    fn assert_invariants(text: &str) {
        let tokens = tokenize(text);
        assert_eq!(
            tokens.iter().map(|token| token.text).collect::<String>(),
            text,
            "addup does not equal to initial text: {text:?}"
        );
        for token in &tokens {
            assert!(!token.text.is_empty(), "empty token in {text:?}");
            assert_eq!(
                &text[token.start..token.start + token.text.len()],
                token.text,
                "start is not head of its own token in {text:?}"
            );
        }
        for pair in tokens.windows(2) {
            assert_ne!(
                pair[0].kind, pair[1].kind,
                "neighbours of one kind {text:?}"
            );
            assert_eq!(
                pair[0].start + pair[0].text.len(),
                pair[1].start,
                "hole between parts {text:?}"
            );
        }
    }

    #[test]
    fn splits_words_and_gaps() {
        assert_eq!(
            parts("Hello, мир! 42"),
            vec![
                (0, "Hello", TokenKind::Word),
                (5, ", ", TokenKind::Gap),
                (7, "мир", TokenKind::Word),
                (13, "! ", TokenKind::Gap),
                (15, "42", TokenKind::Word),
            ]
        );
    }

    #[test]
    fn start_is_byte_offset_not_char_index() {
        assert_eq!(
            parts("в докере"),
            vec![
                (0, "в", TokenKind::Word),
                (2, " ", TokenKind::Gap),
                (3, "докере", TokenKind::Word),
            ]
        );
    }

    #[test]
    fn neighbouring_gap_chars_merge_into_one_gap() {
        assert_eq!(
            parts("да  ,  нет"),
            vec![
                (0, "да", TokenKind::Word),
                (4, "  ,  ", TokenKind::Gap),
                (9, "нет", TokenKind::Word),
            ]
        );
    }

    #[test]
    fn text_may_start_and_end_with_gap() {
        assert_eq!(
            parts("  привет!"),
            vec![
                (0, "  ", TokenKind::Gap),
                (2, "привет", TokenKind::Word),
                (14, "!", TokenKind::Gap),
            ]
        );
    }

    #[test]
    fn only_gap_chars_give_one_gap() {
        assert_eq!(parts("...!?"), vec![(0, "...!?", TokenKind::Gap)]);
    }

    #[test]
    fn letters_and_digits_form_one_word() {
        assert_eq!(
            parts("mp3 42кг"),
            vec![
                (0, "mp3", TokenKind::Word),
                (3, " ", TokenKind::Gap),
                (4, "42кг", TokenKind::Word),
            ]
        );
    }

    #[test]
    fn hyphen_splits_words() {
        assert_eq!(
            parts("кто-то"),
            vec![
                (0, "кто", TokenKind::Word),
                (6, "-", TokenKind::Gap),
                (7, "то", TokenKind::Word),
            ]
        );
    }

    #[test]
    fn emoji_is_a_gap() {
        // 👋 is 4 bytes and not a letter.
        assert_eq!(
            parts("hi👋ok"),
            vec![
                (0, "hi", TokenKind::Word),
                (2, "👋", TokenKind::Gap),
                (6, "ok", TokenKind::Word),
            ]
        );
    }

    #[test]
    fn single_char_text() {
        assert_eq!(parts("я"), vec![(0, "я", TokenKind::Word)]);
        assert_eq!(parts(" "), vec![(0, " ", TokenKind::Gap)]);
    }

    #[test]
    fn empty_text_has_no_tokens() {
        assert!(tokenize("").is_empty());
    }

    #[test]
    fn invariants_hold_on_mixed_text() {
        for text in [
            "",
            "Привет, 世界! 42",
            "  в  докере,да…  ",
            "hi👋ok👍🏽!",
            "line1\nline2\ttab",
            "ёЁ ЕЕ",
            "a",
            "—",
        ] {
            assert_invariants(text);
        }
    }

    #[test]
    fn normalize_lowercases_and_replaces_yo() {
        assert_eq!(normalize("ЁЖИК"), "ежик");
        assert_eq!(normalize("ёлка Ёлка"), "елка елка");
    }

    #[test]
    fn normalize_keeps_latin_digits_and_punctuation() {
        assert_eq!(normalize("Hello, World 42!"), "hello, world 42!");
    }

    #[test]
    fn normalize_may_change_byte_length() {
        let input = "İ";
        assert_ne!(normalize(input).len(), input.len());
    }
}
