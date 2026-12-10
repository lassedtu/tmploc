//! A Pomodoro timer: focus sessions and breaks.
//!
//! The timer lives in the daemon. Times are Unix seconds, so the logic
//! does not depend on a clock and is easy to test.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Focus,
    Break,
}

impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Focus => "Focus",
            Self::Break => "Break",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Timer {
    #[default]
    Idle,
    Running {
        phase: Phase,
        ends_at: i64,
    },
    Paused {
        phase: Phase,
        remaining: i64,
    },
}

impl Timer {
    pub fn start(phase: Phase, minutes: u32, now: i64) -> Self {
        Self::Running {
            phase,
            ends_at: now + i64::from(minutes) * 60,
        }
    }

    pub fn pause(self, now: i64) -> Self {
        match self {
            Self::Running { phase, ends_at } => Self::Paused {
                phase,
                remaining: (ends_at - now).max(0),
            },
            other => other,
        }
    }

    pub fn resume(self, now: i64) -> Self {
        match self {
            Self::Paused { phase, remaining } => Self::Running {
                phase,
                ends_at: now + remaining,
            },
            other => other,
        }
    }

    pub fn phase(self) -> Option<Phase> {
        match self {
            Self::Idle => None,
            Self::Running { phase, .. } | Self::Paused { phase, .. } => Some(phase),
        }
    }

    /// The seconds that are left, or `None` if no timer is set.
    pub fn remaining(self, now: i64) -> Option<i64> {
        match self {
            Self::Idle => None,
            Self::Running { ends_at, .. } => Some((ends_at - now).max(0)),
            Self::Paused { remaining, .. } => Some(remaining),
        }
    }

    /// For example "Focus · 12:05 left" or "Break · paused, 3:00 left".
    pub fn describe(self, now: i64) -> Option<String> {
        let phase = self.phase()?.label();
        let left = format_duration(self.remaining(now)?);
        Some(match self {
            Self::Paused { .. } => format!("{phase} · paused, {left} left"),
            _ => format!("{phase} · {left} left"),
        })
    }
}

/// `m:ss`, or `h:mm:ss` for an hour or more.
pub fn format_duration(seconds: i64) -> String {
    let seconds = seconds.max(0);
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_pause_resume() {
        let t = Timer::start(Phase::Focus, 25, 1000);
        assert_eq!(t.remaining(1000), Some(1500));
        assert_eq!(t.remaining(1600), Some(900));
        let paused = t.pause(1600);
        assert_eq!(paused.remaining(9999), Some(900));
        assert_eq!(paused.describe(0).unwrap(), "Focus · paused, 15:00 left");
        let resumed = paused.resume(5000);
        assert_eq!(resumed.remaining(5000), Some(900));
        assert_eq!(resumed.remaining(9999), Some(0));
        assert_eq!(Timer::Idle.describe(0), None);
        // Pause and resume have no effect in the wrong state.
        assert_eq!(Timer::Idle.pause(5), Timer::Idle);
        assert_eq!(resumed.resume(1), resumed);
    }

    #[test]
    fn durations() {
        assert_eq!(format_duration(65), "1:05");
        assert_eq!(format_duration(3725), "1:02:05");
        assert_eq!(format_duration(-3), "0:00");
    }
}
