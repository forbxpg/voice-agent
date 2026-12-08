use std::time::{Duration, Instant};

use voice_agent_core::supervisor::restart::{AfterCrash, CrashHistory, RestartPolicy};

fn decide(policy: RestartPolicy, seconds: &[u64]) -> Vec<AfterCrash> {
    let t0 = Instant::now();
    let mut history = CrashHistory::new(policy);
    seconds
        .iter()
        .map(|&s| history.record(t0 + Duration::from_secs(s)))
        .collect()
}

#[test]
fn restarts_up_to_the_limit_then_gives_up() {
    use AfterCrash::*;
    assert_eq!(
        decide(RestartPolicy::default(), &[0, 1, 2, 3]),
        [Restart, Restart, Restart, GiveUp]
    );
}

#[test]
fn crashes_older_than_the_window_are_forgotten() {
    use AfterCrash::*;
    assert_eq!(
        decide(RestartPolicy::default(), &[0, 1, 2, 61]),
        [Restart, Restart, Restart, Restart]
    );
}

#[test]
fn crash_exactly_one_window_ago_does_not_count() {
    use AfterCrash::*;
    assert_eq!(
        decide(RestartPolicy::default(), &[0, 0, 0, 60]),
        [Restart, Restart, Restart, Restart]
    );
}

#[test]
fn rare_crashes_never_give_up() {
    let every_30_seconds: Vec<u64> = (0..20).map(|i| i * 30).collect();
    let decisions = decide(RestartPolicy::default(), &every_30_seconds);
    assert!(decisions.iter().all(|&d| d == AfterCrash::Restart));
}

#[test]
fn zero_restarts_gives_up_at_once() {
    let policy = RestartPolicy {
        max_restarts: 0,
        window: Duration::from_secs(60),
    };
    assert_eq!(decide(policy, &[0]), [AfterCrash::GiveUp]);
}

#[test]
fn gives_up_only_while_crashes_are_recent() {
    use AfterCrash::*;
    assert_eq!(
        decide(RestartPolicy::default(), &[0, 1, 2, 3, 100]),
        [Restart, Restart, Restart, GiveUp, Restart]
    );
}
