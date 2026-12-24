//! System-backed dynamic variable values for execution (`{{$guid}}`, timestamps, random values).

use apix_core::adapters::SystemClock;
use apix_core::domain::DynamicValueProvider;
use apix_core::ports::Clock;
use uuid::Uuid;

/// Production dynamic value source. Values are generated per execution token (cached by the
/// resolver per resolution call); UUIDs use lowercase v4 formatting.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemDynamicValues;

impl DynamicValueProvider for SystemDynamicValues {
    fn guid(&self) -> String {
        Uuid::new_v4().to_string()
    }

    fn timestamp_seconds(&self) -> String {
        SystemClock.now().unix_timestamp_seconds()
    }

    fn iso_timestamp(&self) -> String {
        SystemClock.now().to_rfc3339_seconds()
    }

    fn random_int(&self) -> u32 {
        (Uuid::new_v4().as_u128() % 1001) as u32
    }

    fn random_alpha_numeric(&self) -> char {
        const CHARS: &[u8; 62] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
        let bytes = Uuid::new_v4();
        CHARS[usize::from(bytes.as_bytes()[0]) % CHARS.len()] as char
    }
}
