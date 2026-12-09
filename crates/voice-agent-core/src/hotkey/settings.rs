//! The `[hotkey]` section of the settings file.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::hotkey::combination::Combination;
use crate::hotkey::config::HotkeyFsmConfig;
use crate::hotkey::enums::HotkeyTapMode;

pub const MIN_HOLDING_THRESHOLD_MS: u64 = 50;

/// What the user can change about the dictation hotkey.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct HotkeySettings {
    /// Hold-to-talk plus tap-to-toggle, or tap-to-toggle only.
    pub mode: HotkeyTapMode,

    /// The key combination, e.g. `"ctrl+meta"`.
    pub combination: Combination,

    /// How long a press must last to count as a hold, in milliseconds.
    pub holding_threshold_ms: u64,
}

impl Default for HotkeySettings {
    fn default() -> Self {
        let fsm = HotkeyFsmConfig::default();
        Self {
            mode: fsm.mode,
            combination: default_combination(),
            holding_threshold_ms: fsm.holding_threshold.as_millis() as u64,
        }
    }
}

impl HotkeySettings {
    /// Builds the state machine config; `release_supported` comes from the OS layer.
    ///
    /// A threshold below [`MIN_HOLDING_THRESHOLD_MS`] is raised to it.
    pub fn fsm_config(&self, release_supported: bool) -> HotkeyFsmConfig {
        HotkeyFsmConfig {
            mode: self.mode,
            release_supported,
            holding_threshold: Duration::from_millis(
                self.holding_threshold_ms.max(MIN_HOLDING_THRESHOLD_MS),
            ),
        }
    }
}

fn default_combination() -> Combination {
    let text = if cfg!(target_os = "linux") {
        "ctrl+alt+space"
    } else {
        "ctrl+meta"
    };
    text.parse().expect("the default combination is valid")
}
