//! Use cases. In M0-001 only the safe local health check is wired to IPC.

use crate::ports::Clock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Health {
    pub timestamp: String,
}

pub fn health(clock: &impl Clock) -> Health {
    Health {
        timestamp: clock.now_utc_rfc3339(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FixedClock;

    impl Clock for FixedClock {
        fn now_utc_rfc3339(&self) -> String {
            "2026-12-21T00:00:00Z".to_owned()
        }
    }

    #[test]
    fn health_uses_injected_clock_not_desktop_host() {
        assert_eq!(health(&FixedClock).timestamp, "2026-12-21T00:00:00Z");
    }
}
