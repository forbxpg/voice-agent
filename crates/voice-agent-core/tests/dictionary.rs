use std::borrow::Cow;

use voice_agent_core::text::{Entry, Matcher};

fn entry(term: &str, variants: &[&str]) -> Entry {
    Entry {
        term: term.to_string(),
        variants: variants.iter().map(|v| v.to_string()).collect(),
    }
}

fn matcher() -> Matcher {
    Matcher::new(&[
        entry("Kubernetes", &["кубернетис", "кубер"]),
        entry("Docker", &["докер"]),
        entry("Java", &["джава"]),
        entry("Jav", &["джав"]),
        entry("GitHub", &["гит хаб"]),
        entry("pool", &["пул"]),
        entry("pull request", &["пул реквест"]),
        entry("Docker", &["docker"]),
    ])
}

#[test]
fn replaces_exact_variant() {
    assert_eq!(matcher().apply("запусти кубернетис"), "запусти Kubernetes");
}

#[test]
fn unchanged_text_is_borrowed() {
    assert!(matches!(matcher().apply("привет мир"), Cow::Borrowed(_)));
}

#[test]
fn replaces_text_ending() {
    assert_eq!(matcher().apply("в кубернетисе"), "в Kubernetes");
}

#[test]
fn replaced_text_is_owned() {
    let result = matcher().apply("докер");
    assert!(matches!(result, Cow::Owned(_)));
}

#[test]
fn replaces_ignoring_case() {
    assert_eq!(matcher().apply("Кубернетис упал"), "Kubernetes упал");
}

#[test]
fn replaces_stem_on_a() {
    assert_eq!(matcher().apply("на джаве"), "на Java");
}

#[test]
fn keeps_unknown_suffix() {
    assert_eq!(matcher().apply("кубернетисный"), "кубернетисный");
}

#[test]
fn keeps_punctuation() {
    assert_eq!(matcher().apply("докер, кубер!"), "Docker, Kubernetes!");
}

#[test]
fn empty_text_stays_empty() {
    assert_eq!(matcher().apply(""), "");
}

#[test]
fn replaces_phrase() {
    assert_eq!(matcher().apply("открой гит хаб"), "открой GitHub");
}

#[test]
fn phrase_allows_several_spaces() {
    assert_eq!(matcher().apply("открой гит   хаб"), "открой GitHub");
}

#[test]
fn phrase_allows_ending_on_last_word() {
    assert_eq!(matcher().apply("в гит хабе"), "в GitHub");
}

#[test]
fn phrase_rejects_ending_on_inner_word() {
    assert_eq!(matcher().apply("гите хаб"), "гите хаб");
}

#[test]
fn phrase_rejects_punctuation_between_words() {
    assert_eq!(matcher().apply("гит, хаб"), "гит, хаб");
}

#[test]
fn more_words_win() {
    assert_eq!(matcher().apply("сделай пул реквест"), "сделай pull request");
    assert_eq!(matcher().apply("сделай пул"), "сделай pool");
}

#[test]
fn longer_variant_wins_on_equal_words() {
    // «джаве» fits both «джав» + «е» and «джава» without «а» + «е».
    assert_eq!(matcher().apply("на джаве"), "на Java");
}

#[test]
fn latin_spelling_of_term_is_kept() {
    assert_eq!(matcher().apply("docker и DOCKER"), "docker и DOCKER");
}

#[test]
fn replaces_every_occurrence() {
    assert_eq!(matcher().apply("докер, докер"), "Docker, Docker");
}

#[test]
fn replaces_phrase_in_the_middle() {
    assert_eq!(
        matcher().apply("залей в гит хаб и запусти кубер"),
        "залей в GitHub и запусти Kubernetes"
    );
}

#[test]
fn phrase_does_not_eat_next_word() {
    assert_eq!(matcher().apply("пул реквест готов"), "pull request готов");
}
