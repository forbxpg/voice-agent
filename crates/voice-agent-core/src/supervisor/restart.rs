//! When to restart a crashed worker and when to give up.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestartPolicy {
    pub window: Duration,
    pub max_restarts: u32,
}

impl Default for RestartPolicy {
    fn default() -> Self {
        Self {
            max_restarts: 3,
            window: Duration::from_secs(60),
        }
    }
}
#[derive(Debug, Eq, PartialEq, Copy, Clone)]
/// What the supervisor should do after a crash.
pub enum AfterCrash {
    Restart,
    GiveUp,
}

/// Recent crashes, judged against a [`RestartPolicy`].
#[derive(Debug)]
pub struct CrashHistory {
    policy: RestartPolicy,
    crashes: VecDeque<Instant>,
}

impl CrashHistory {
    pub fn new(policy: RestartPolicy) -> Self {
        Self {
            policy,
            crashes: VecDeque::new(),
        }
    }

    /// Notes a crash at `now` and says whether to restart.
    pub fn record(&mut self, now: Instant) -> AfterCrash {
        while let Some(&oldest) = self.crashes.front() {
            if now.saturating_duration_since(oldest) < self.policy.window {
                break;
            }
            self.crashes.pop_front();
        }
        self.crashes.push_back(now);
        if self.crashes.len() > self.policy.max_restarts as usize {
            AfterCrash::GiveUp
        } else {
            AfterCrash::Restart
        }
    }
}
