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
