//! Hotkey enums

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyTapMode {
    TapOnly,
    HoldOrTap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyEvent {
    Pressed,
    Released,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyAction {
    StartRecording,
    StopRecording,
    CancelRecording,
}
