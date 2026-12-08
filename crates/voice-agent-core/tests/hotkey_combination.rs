use serde::{Deserialize, Serialize};
use voice_agent_core::hotkey::combination::{
    Combination, CombinationError, KeyboardKey, KeyboardModifier,
};

fn parse(text: &str) -> Result<Combination, CombinationError> {
    text.parse()
}

#[test]
fn parses_keyboard_modifiers_and_keyboard_key() {
    let combination = parse("ctrl+alt+space").unwrap();
    // collect::<Vec<_>> — собрать итератор в Vec; `_` — тип элемента выведи сам.
    assert_eq!(
        combination.modifiers().collect::<Vec<_>>(),
        [KeyboardModifier::Ctrl, KeyboardModifier::Alt]
    );
    assert_eq!(combination.key(), Some(KeyboardKey::Space));
}

#[test]
fn ignores_case_spaces_and_order() {
    assert_eq!(
        parse(" Alt + CTRL+Space ").unwrap(),
        parse("ctrl+alt+space").unwrap()
    );
}

#[test]
fn understands_aliases() {
    assert_eq!(
        parse("cmd+option+return").unwrap(),
        parse("meta+alt+enter").unwrap()
    );
    assert_eq!(parse("win+esc").unwrap(), parse("super+escape").unwrap());
}

#[test]
fn keyboard_modifiers_alone_are_a_combination() {
    let combination = parse("ctrl+meta").unwrap();
    assert_eq!(combination.key(), None);
}

#[test]
fn function_keyboard_key_alone_is_a_combination() {
    assert_eq!(parse("F5").unwrap().key(), Some(KeyboardKey::F(5)));
}

#[test]
fn letters_are_stored_lowercase() {
    assert_eq!(parse("ctrl+K").unwrap().key(), Some(KeyboardKey::Char('k')));
}

#[test]
fn prints_in_canonical_form() {
    assert_eq!(
        parse("Space + Shift + Ctrl").unwrap().to_string(),
        "ctrl+shift+space"
    );
}

// Свойство «печать → разбор = то же значение» на наборе разных сочетаний.
// Третий аргумент assert_eq! — сообщение: при падении увидишь, на каком тексте.
#[test]
fn print_then_parse_gives_the_same_combination() {
    for text in [
        "ctrl+alt+space",
        "meta",
        "fn",
        "f24",
        "ctrl+shift+9",
        "alt+tab",
    ] {
        let combination = parse(text).unwrap();
        assert_eq!(
            parse(&combination.to_string()).unwrap(),
            combination,
            "{text}"
        );
    }
}

#[test]
fn rejects_empty() {
    assert_eq!(parse(""), Err(CombinationError::Empty));
    assert_eq!(parse(" + "), Err(CombinationError::Empty));
}

#[test]
fn rejects_unknown_part() {
    assert_eq!(
        parse("ctrl+banana"),
        Err(CombinationError::Unknown("banana".into()))
    );
    assert_eq!(parse("ctrl+ж"), Err(CombinationError::Unknown("ж".into())));
}

#[test]
fn rejects_repeated_keyboard_modifier() {
    assert_eq!(
        parse("ctrl+control"),
        Err(CombinationError::Repeated(KeyboardModifier::Ctrl))
    );
}

#[test]
fn rejects_two_keyboard_keys() {
    assert_eq!(
        parse("ctrl+a+b"),
        Err(CombinationError::TwoKeys(
            KeyboardKey::Char('a'),
            KeyboardKey::Char('b')
        ))
    );
}

#[test]
fn rejects_bare_typing_keyboard_key() {
    assert_eq!(
        parse("space"),
        Err(CombinationError::BareKey(KeyboardKey::Space))
    );
    assert_eq!(
        parse("a"),
        Err(CombinationError::BareKey(KeyboardKey::Char('a')))
    );
}

#[test]
fn rejects_function_keyboard_key_out_of_range() {
    assert_eq!(parse("f0"), Err(CombinationError::Unknown("f0".into())));
    assert_eq!(parse("f25"), Err(CombinationError::Unknown("f25".into())));
}

// Маленькая структура-обёртка: в TOML верхний уровень — всегда таблица,
// голую строку туда не положить. В 4б её место займёт настоящий `Settings`.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Section {
    combination: Combination,
}

// r#"..."# — «сырая» строка: кавычки внутри не надо экранировать.
#[test]
fn reads_from_toml_as_a_string() {
    let section: Section = toml::from_str(r#"combination = "Ctrl + Alt + Space""#).unwrap();
    assert_eq!(section.combination, parse("ctrl+alt+space").unwrap());
}

#[test]
fn writes_to_toml_in_canonical_form() {
    let section = Section {
        combination: parse("Space+Alt+Ctrl").unwrap(),
    };
    assert_eq!(
        toml::to_string(&section).unwrap(),
        "combination = \"ctrl+alt+space\"\n"
    );
}

// Наша ошибка разбора доходит до пользователя внутри ошибки TOML —
// это и есть «бесплатно» из комментария про `try_from`.
#[test]
fn bad_combination_in_toml_names_the_problem() {
    let err = toml::from_str::<Section>(r#"combination = "ctrl+banana""#).unwrap_err();
    assert!(err.to_string().contains("unknown key \"banana\""), "{err}");
}
