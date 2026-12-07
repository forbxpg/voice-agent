//! Hotkey FSM tests module.

use std::time::{Duration, Instant};

use voice_agent_core::hotkey::config::HotkeyFsmConfig;
use voice_agent_core::hotkey::enums::HotkeyAction::{
    CancelRecording, StartRecording, StopRecording,
};
use voice_agent_core::hotkey::enums::HotkeyEvent::{Cancelled, Pressed, Released};
use voice_agent_core::hotkey::enums::{HotkeyAction, HotkeyEvent, HotkeyTapMode};
use voice_agent_core::hotkey::fsm::HotkeyFsm;

fn run(cfg: HotkeyFsmConfig, events: &[(HotkeyEvent, u64)]) -> Vec<Option<HotkeyAction>> {
    let t0 = Instant::now();
    let mut fsm = HotkeyFsm::new(cfg);
    events
        .iter()
        .map(|&(e, ms)| fsm.on_event(e, t0 + Duration::from_millis(ms)))
        .collect()
}

#[test]
fn hold_is_push_to_talk() {
    assert_eq!(
        run(HotkeyFsmConfig::default(), &[(Pressed, 0), (Released, 600)]),
        [Some(StartRecording), Some(StopRecording)]
    )
}

#[test]
fn tap_locks_and_second_tap_stops() {
    assert_eq!(
        run(
            HotkeyFsmConfig::default(),
            &[
                (Pressed, 0),
                (Released, 100),
                (Pressed, 2000),
                (Released, 2100)
            ]
        ),
        [Some(StartRecording), None, Some(StopRecording), None]
    );
}

#[test]
fn threshold_500_press_400_is_tap() {
    let config = HotkeyFsmConfig {
        holding_threshold: Duration::from_millis(500),
        ..HotkeyFsmConfig::default()
    };
    assert_eq!(
        run(
            config,
            &[
                (Pressed, 0),
                (Released, 400),
                (Pressed, 3000),
                (Released, 3050)
            ]
        ),
        [Some(StartRecording), None, Some(StopRecording), None]
    );
}

#[test]
fn toggle_only_hold_acts_as_tap() {
    let cfg = HotkeyFsmConfig {
        mode: HotkeyTapMode::TapOnly,
        ..HotkeyFsmConfig::default()
    };
    assert_eq!(
        run(
            cfg,
            &[
                (Pressed, 0),
                (Released, 600),
                (Pressed, 3000),
                (Released, 3600)
            ]
        ),
        [Some(StartRecording), None, Some(StopRecording), None]
    );
}

#[test]
fn no_release_means_toggle() {
    let cfg = HotkeyFsmConfig {
        release_supported: false,
        ..HotkeyFsmConfig::default()
    };
    assert_eq!(
        run(cfg, &[(Pressed, 0), (Pressed, 2000), (Pressed, 4000)]),
        [
            Some(StartRecording),
            Some(StopRecording),
            Some(StartRecording)
        ]
    );
}

#[test]
fn hold_exactly_threshold_is_ptt() {
    assert_eq!(
        run(HotkeyFsmConfig::default(), &[(Pressed, 0), (Released, 300)]),
        [Some(StartRecording), Some(StopRecording)]
    );
}

#[test]
fn key_repeat_ignored() {
    assert_eq!(
        run(
            HotkeyFsmConfig::default(),
            &[(Pressed, 0), (Pressed, 30), (Pressed, 60), (Released, 600)]
        ),
        [Some(StartRecording), None, None, Some(StopRecording)]
    );
    assert_eq!(
        run(
            HotkeyFsmConfig::default(),
            &[
                (Pressed, 0),
                (Released, 100),
                (Pressed, 2000),
                (Pressed, 2030),
                (Released, 2100),
                (Pressed, 4000)
            ]
        ),
        [
            Some(StartRecording),
            None,
            Some(StopRecording),
            None,
            None,
            Some(StartRecording)
        ]
    );
    let toggle_only = HotkeyFsmConfig {
        mode: HotkeyTapMode::TapOnly,
        ..HotkeyFsmConfig::default()
    };
    assert_eq!(
        run(
            toggle_only,
            &[
                (Pressed, 0),
                (Pressed, 30),
                (Released, 600),
                (Pressed, 3000)
            ]
        ),
        [Some(StartRecording), None, None, Some(StopRecording)]
    );
}

#[test]
fn stray_release_in_idle_ignored() {
    assert_eq!(
        run(
            HotkeyFsmConfig::default(),
            &[
                (Released, 0),
                (Pressed, 100),
                (Released, 800),
                (Released, 900),
                (Pressed, 2000)
            ]
        ),
        [
            None,
            Some(StartRecording),
            Some(StopRecording),
            None,
            Some(StartRecording)
        ]
    );
}

#[test]
fn other_key_during_hold_cancels() {
    assert_eq!(
        run(
            HotkeyFsmConfig::default(),
            &[
                (Pressed, 0),
                (Cancelled, 100),
                (Released, 200),
                (Pressed, 2000),
                (Released, 2600)
            ]
        ),
        [
            Some(StartRecording),
            Some(CancelRecording),
            None,
            Some(StartRecording),
            Some(StopRecording)
        ]
    );

    assert_eq!(
        run(
            HotkeyFsmConfig::default(),
            &[
                (Pressed, 0),
                (Cancelled, 50),
                (Cancelled, 60),
                (Pressed, 70),
                (Released, 100)
            ]
        ),
        [
            Some(StartRecording),
            Some(CancelRecording),
            None,
            None,
            None
        ]
    );
}

#[test]
fn cancel_in_idle_ignored() {
    assert_eq!(
        run(
            HotkeyFsmConfig::default(),
            &[(Cancelled, 0), (Pressed, 100), (Released, 800)]
        ),
        [None, Some(StartRecording), Some(StopRecording)]
    );

    assert_eq!(
        run(
            HotkeyFsmConfig::default(),
            &[
                (Pressed, 0),
                (Released, 100),
                (Cancelled, 200),
                (Pressed, 2000)
            ]
        ),
        [Some(StartRecording), None, None, Some(StopRecording)]
    );
}

#[test]
fn downgrade_to_toggle_latches_held() {
    let t0 = Instant::now();
    let mut fsm = HotkeyFsm::new(HotkeyFsmConfig::default());

    assert_eq!(fsm.on_event(Pressed, t0), Some(StartRecording));

    fsm.set_release_supported(false);
    assert_eq!(
        fsm.on_event(Pressed, t0 + Duration::from_secs(5)),
        Some(StopRecording)
    );

    assert_eq!(
        fsm.on_event(Pressed, t0 + Duration::from_secs(9)),
        Some(StartRecording)
    );
}
