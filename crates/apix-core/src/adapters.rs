//! Pure kernel adapters that only need the standard clock.

use time::OffsetDateTime;

use crate::domain::Timestamp;
use crate::ports::Clock;

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_utc(OffsetDateTime::now_utc())
    }
}
