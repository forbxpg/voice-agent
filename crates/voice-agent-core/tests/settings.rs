use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use voice_agent_core::hotkey::enums::HotkeyTapMode;
use voice_agent_core::hotkey::settings::MIN_HOLDING_THRESHOLD_MS;
use voice_agent_core::settings::{Settings, SettingsError};
use voice_agent_core::text::Entry;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("voice-agent-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn load_text(name: &str, text: &str) -> Result<Settings, SettingsError> {
    let path = temp_dir(name).join("settings.toml");
    fs::write(&path, text).unwrap();
    Settings::load(&path)
}

#[test]
fn defaults_are_valid() {
    let settings = Settings::default();
    assert_eq!(settings.hotkey.mode, HotkeyTapMode::HoldOrTap);
    assert_eq!(settings.hotkey.holding_threshold_ms, 300);
    assert!(settings.dictionary.is_empty());
}

#[test]
fn missing_file_gives_defaults() {
    let path = temp_dir("missing").join("settings.toml");
    assert_eq!(Settings::load(&path).unwrap(), Settings::default());
}

#[test]
fn empty_file_gives_defaults() {
    assert_eq!(load_text("empty", "").unwrap(), Settings::default());
}

#[test]
fn partial_file_keeps_other_defaults() {
    let settings = load_text("partial", "[hotkey]\nmode = \"tap_only\"\n").unwrap();
    assert_eq!(settings.hotkey.mode, HotkeyTapMode::TapOnly);
    assert_eq!(settings.hotkey.holding_threshold_ms, 300);
    assert_eq!(
        settings.hotkey.combination,
        Settings::default().hotkey.combination
    );
}

#[test]
fn reads_full_file() {
    let text = r#"
[hotkey]
combination = "Ctrl + Shift + Space"
mode = "hold_or_tap"
holding_threshold_ms = 450

[[dictionary]]
term = "Kubernetes"
variants = ["кубернетис", "кубер"]
"#;
    let settings = load_text("full", text).unwrap();
    assert_eq!(settings.hotkey.combination.to_string(), "ctrl+shift+space");
    assert_eq!(settings.hotkey.holding_threshold_ms, 450);
    assert_eq!(
        settings.dictionary,
        [Entry {
            term: "Kubernetes".into(),
            variants: vec!["кубернетис".into(), "кубер".into()],
        }]
    );
}

#[test]
fn save_then_load_gives_the_same_settings() {
    // Папки `nested/dir` нет: save должен создать её сам.
    let path = temp_dir("roundtrip").join("nested/dir/settings.toml");
    let mut settings = Settings::default();
    settings.hotkey.holding_threshold_ms = 500;
    settings.dictionary.push(Entry {
        term: "Docker".into(),
        variants: vec!["докер".into()],
    });

    settings.save(&path).unwrap();

    assert_eq!(Settings::load(&path).unwrap(), settings);
    assert!(!path.with_extension("toml.tmp").exists());
}

#[test]
fn bad_combination_names_the_file_and_the_key() {
    let err = load_text("bad-combo", "[hotkey]\ncombination = \"ctrl+banana\"\n").unwrap_err();
    assert!(matches!(err, SettingsError::Parse { .. }), "{err:?}");
    assert!(err.to_string().contains("settings.toml"), "{err}");
    let cause = err.source().unwrap().to_string();
    assert!(cause.contains("unknown key \"banana\""), "{cause}");
}

#[test]
fn unknown_mode_is_rejected() {
    let err = load_text("bad-mode", "[hotkey]\nmode = \"sometimes\"\n").unwrap_err();
    assert!(matches!(err, SettingsError::Parse { .. }), "{err:?}");
}

#[test]
fn directory_instead_of_file_is_a_read_error() {
    let dir = temp_dir("is-dir");
    let err = Settings::load(&dir).unwrap_err();
    assert!(matches!(err, SettingsError::Read { .. }), "{err:?}");
}

#[test]
fn fsm_config_takes_mode_and_threshold() {
    let mut settings = Settings::default();
    settings.hotkey.mode = HotkeyTapMode::TapOnly;
    settings.hotkey.holding_threshold_ms = 450;
    let config = settings.hotkey.fsm_config(false);
    assert_eq!(config.mode, HotkeyTapMode::TapOnly);
    assert_eq!(config.holding_threshold, Duration::from_millis(450));
    assert!(!config.release_supported);
}

#[test]
fn zero_threshold_is_raised_to_the_minimum() {
    let mut settings = Settings::default();
    settings.hotkey.holding_threshold_ms = 0;
    assert_eq!(
        settings.hotkey.fsm_config(true).holding_threshold,
        Duration::from_millis(MIN_HOLDING_THRESHOLD_MS)
    );
}

#[test]
fn save_leaves_no_temporary_files() {
    let dir = temp_dir("no-tmp-left");
    let path = dir.join("settings.toml");
    Settings::default().save(&path).unwrap();
    Settings::default().save(&path).unwrap();
    let names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["settings.toml"]);
}
