//! Hotkeys FSM configuration classes.

use std::time::Duration;

use crate::hotkey::enums::HotkeyTapMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotkeyFsmConfig {
    pub holding_threshold: Duration,
    pub mode: HotkeyTapMode,
    pub release_supported: bool,
}

impl Default for HotkeyFsmConfig {
    fn default() -> Self {
        Self {
            holding_threshold: Duration::from_millis(300),
            mode: HotkeyTapMode::HoldOrTap,
            release_supported: true,
        }
    }
}
