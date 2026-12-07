//! Russian case endings: does a word fit a dictionary stem.
//!
//! Arguments come already normalized (`token::normalize`): lowercase, «ё» as «е».

/// Endings that may follow the last word of a variant.
const ENDINGS: &[&str] = &["ами", "ом", "ой", "ов", "ам", "ах", "а", "у", "е", "ы", "и"];

/// The word is a form of the stem: the stem itself, the stem plus an ending,
/// or (for stems ending in «а»/«я») the stem without that letter plus an ending.
pub(crate) fn is_form_of(word: &str, stem: &str) -> bool {
    !stem.is_empty()
        && (word == stem
            || has_one_ending(word, stem)
            || without_a_or_ya(stem).is_some_and(|bare| has_one_ending(word, bare)))
}

/// `word` is `stem` followed by exactly one ending from `ENDINGS`.
fn has_one_ending(word: &str, stem: &str) -> bool {
    word.strip_prefix(stem)
        .is_some_and(|rest| ENDINGS.contains(&rest))
}

/// The stem without a trailing Cyrillic «а» or «я»; `None` if there is none or nothing is left.
fn without_a_or_ya(stem: &str) -> Option<&str> {
    stem.strip_suffix(['а', 'я'])
        .filter(|bare| !bare.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_equal_to_stem_matches() {
        assert!(is_form_of("кубернетис", "кубернетис"));
    }

    #[test]
    fn stem_plus_ending_matches() {
        assert!(is_form_of("кубернетисе", "кубернетис"));
        assert!(is_form_of("докером", "докер"));
    }

    #[test]
    fn three_letter_ending_matches() {
        assert!(is_form_of("кубернетисами", "кубернетис"));
    }

    #[test]
    fn unknown_suffix_does_not_match() {
        assert!(!is_form_of("кубернетисный", "кубернетис"));
    }

    #[test]
    fn two_endings_do_not_match() {
        assert!(!is_form_of("кубернетисее", "кубернетис"));
    }

    #[test]
    fn stem_on_a_drops_it_before_ending() {
        assert!(is_form_of("джавой", "джава"));
        assert!(is_form_of("джаве", "джава"));
        assert!(is_form_of("пицце", "пицца"));
    }

    #[test]
    fn stem_on_ya_drops_it_before_ending() {
        assert!(is_form_of("няни", "няня"));
    }

    #[test]
    fn stem_without_a_alone_does_not_match() {
        assert!(!is_form_of("джав", "джава"));
    }

    #[test]
    fn latin_a_at_the_end_is_not_dropped() {
        // Latin «a» (U+0061) looks like Cyrillic «а», but rule 3 is for Cyrillic only.
        assert!(!is_form_of("javе", "java"));
    }

    #[test]
    fn different_stem_does_not_match() {
        assert!(!is_form_of("докер", "кубер"));
    }

    #[test]
    fn word_shorter_than_stem_does_not_match() {
        assert!(!is_form_of("кубер", "кубернетис"));
    }

    #[test]
    fn one_letter_stem_matches_itself() {
        assert!(is_form_of("а", "а"));
    }

    #[test]
    fn one_letter_stem_on_a_has_no_bare_form() {
        assert!(!is_form_of("у", "а"));
    }

    #[test]
    fn empty_stem_never_matches() {
        assert!(!is_form_of("", ""));
        assert!(!is_form_of("е", ""));
        assert!(!is_form_of("кот", ""));
    }

    #[test]
    fn empty_word_does_not_match_real_stem() {
        assert!(!is_form_of("", "кот"));
    }
}
