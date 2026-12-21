//! Minimal ports keep the application layer independent of the desktop host.

/// UTC RFC 3339 with an explicit Z suffix; implementations must not expose local time.
pub trait Clock {
    fn now_utc_rfc3339(&self) -> String;
}
