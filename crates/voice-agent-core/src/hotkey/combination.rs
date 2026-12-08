//! A hotkey combination such as `ctrl+alt+space`: parsed once, typed afterwards.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyboardModifier {
    Ctrl,
    Alt,
    Shift,

    /// Cmd on macOS, Win on Windows, Super on Linux.
    Meta,

    /// The Fn / Globe key on Mac keyboards.
    Fn,
}

impl KeyboardModifier {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "ctrl" | "control" => Some(Self::Ctrl),
            "alt" | "option" => Some(Self::Alt),
            "shift" => Some(Self::Shift),
            "meta" | "cmd" | "win" | "super" => Some(Self::Meta),
            "fn" => Some(Self::Fn),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardKey {
    /// A Latin letter or a digit, always stored lowercase.
    Char(char),

    /// F1 to F24.
    F(u8),
    Space,
    Enter,
    Tab,
    Escape,
}

impl KeyboardKey {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "space" => return Some(Self::Space),
            "enter" | "return" => return Some(Self::Enter),
            "tab" => return Some(Self::Tab),
            "esc" | "escape" => return Some(Self::Escape),
            _ => {}
        }
        if let Some(n) = name
            .strip_prefix('f')
            .and_then(|rest| rest.parse::<u8>().ok())
        {
            return (1..=24).contains(&n).then_some(Self::F(n));
        }
        let mut chars = name.chars();
        match (chars.next(), chars.next()) {
            (Some(ch), None) if ch.is_ascii_alphanumeric() => Some(Self::Char(ch)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CombinationError {
    #[error("the combination is empty")]
    Empty,
    #[error("unknown key {0:?}")]
    Unknown(String),
    #[error("{0} is listed twice")]
    Repeated(KeyboardModifier),
    #[error("only one ordinary key is allowed, got {0} and {1}")]
    TwoKeys(KeyboardKey, KeyboardKey),
    #[error("{0} alone would fire while typing: add a modifier")]
    BareKey(KeyboardKey),
}

/// Modifiers plus at most one ordinary key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Combination {
    modifiers: BTreeSet<KeyboardModifier>,
    key: Option<KeyboardKey>,
}

impl Combination {
    pub fn modifiers(&self) -> impl Iterator<Item = KeyboardModifier> + '_ {
        self.modifiers.iter().copied()
    }

    pub fn key(&self) -> Option<KeyboardKey> {
        self.key
    }
}

impl FromStr for Combination {
    type Err = CombinationError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut modifiers = BTreeSet::new();
        let mut key = None;
        for part in s.split('+').map(str::trim).filter(|part| !part.is_empty()) {
            let name = part.to_ascii_lowercase();
            if let Some(modifier) = KeyboardModifier::from_name(&name) {
                if !modifiers.insert(modifier) {
                    return Err(CombinationError::Repeated(modifier));
                }
            } else if let Some(next) = KeyboardKey::from_name(&name) {
                if let Some(first) = key.replace(next) {
                    return Err(CombinationError::TwoKeys(first, next));
                }
            } else {
                return Err(CombinationError::Unknown(part.to_string()));
            }
        }
        match key {
            None if modifiers.is_empty() => Err(CombinationError::Empty),
            Some(key) if modifiers.is_empty() && !matches!(key, KeyboardKey::F(_)) => {
                Err(CombinationError::BareKey(key))
            }
            _ => Ok(Self { modifiers, key }),
        }
    }
}

impl fmt::Display for Combination {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts: Vec<String> = self.modifiers().map(|m| m.to_string()).collect();
        parts.extend(self.key.map(|k| k.to_string()));
        f.write_str(&parts.join("+"))
    }
}

impl TryFrom<String> for Combination {
    type Error = CombinationError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl From<Combination> for String {
    fn from(combo: Combination) -> Self {
        combo.to_string()
    }
}

impl fmt::Display for KeyboardModifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ctrl => "ctrl",
            Self::Alt => "alt",
            Self::Shift => "shift",
            Self::Meta => "meta",
            Self::Fn => "fn",
        })
    }
}

impl fmt::Display for KeyboardKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Char(ch) => write!(f, "{ch}"),
            Self::F(n) => write!(f, "f{n}"),
            Self::Space => f.write_str("space"),
            Self::Enter => f.write_str("enter"),
            Self::Tab => f.write_str("tab"),
            Self::Escape => f.write_str("escape"),
        }
    }
}
