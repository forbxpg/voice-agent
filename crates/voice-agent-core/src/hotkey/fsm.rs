//! FSM module to initialize the hotkeys activation: Push to talk or hands free.

use crate::hotkey::config::HotkeyFsmConfig;
use crate::hotkey::enums::{HotkeyAction, HotkeyEvent, HotkeyTapMode};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HotkeyState {
    Free,
    Holding { since: Instant },
    Locked,
    Stopping,
}

#[derive(Debug)]
pub struct HotkeyFsm {
    config: HotkeyFsmConfig,
    state: HotkeyState,
}

impl HotkeyFsm {
    pub fn new(config: HotkeyFsmConfig) -> Self {
        Self {
            config,
            state: HotkeyState::Free,
        }
    }

    /// Resolve an action type when hotkey event happened
    pub fn on_event(&mut self, e: HotkeyEvent, at: Instant) -> Option<HotkeyAction> {
        let (next, action): (HotkeyState, Option<HotkeyAction>) = match (self.state, e) {
            (HotkeyState::Free, HotkeyEvent::Pressed) => (
                HotkeyState::Holding { since: at },
                Some(HotkeyAction::StartRecording),
            ),
            (HotkeyState::Holding { .. }, HotkeyEvent::Cancelled) => {
                (HotkeyState::Stopping, Some(HotkeyAction::CancelRecording))
            }
            (HotkeyState::Holding { since }, HotkeyEvent::Released) => {
                if self.config.mode == HotkeyTapMode::HoldOrTap
                    && at.saturating_duration_since(since) >= self.config.holding_threshold
                {
                    (HotkeyState::Free, Some(HotkeyAction::StopRecording))
                } else {
                    (HotkeyState::Locked, None)
                }
            }
            (HotkeyState::Locked, HotkeyEvent::Pressed) => {
                (HotkeyState::Stopping, Some(HotkeyAction::StopRecording))
            }
            (HotkeyState::Stopping, HotkeyEvent::Released) => (HotkeyState::Free, None),
            (state @ HotkeyState::Free, HotkeyEvent::Released | HotkeyEvent::Cancelled)
            | (state @ HotkeyState::Holding { .. }, HotkeyEvent::Pressed)
            | (state @ HotkeyState::Locked, HotkeyEvent::Released | HotkeyEvent::Cancelled)
            | (state @ HotkeyState::Stopping, HotkeyEvent::Pressed | HotkeyEvent::Cancelled) => {
                (state, None)
            }
        };
        self.state = if self.config.release_supported {
            next
        } else {
            Self::without_release(next)
        };
        action
    }

    pub fn set_release_supported(&mut self, supported: bool) {
        self.config.release_supported = supported;
        if !supported {
            self.state = Self::without_release(self.state);
        }
    }

    fn without_release(state: HotkeyState) -> HotkeyState {
        match state {
            HotkeyState::Holding { .. } => HotkeyState::Locked,
            HotkeyState::Stopping => HotkeyState::Free,
            HotkeyState::Free | HotkeyState::Locked => state,
        }
    }
}
