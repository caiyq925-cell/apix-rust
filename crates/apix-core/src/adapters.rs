//! Infrastructure implementations of kernel ports.

use time::OffsetDateTime;

use crate::ports::Clock;

pub struct SystemClock;

impl Clock for SystemClock {
    fn now_utc_rfc3339(&self) -> String {
        OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .expect("system UTC time should format as RFC 3339")
    }
}
