//! Dynamic variable provider port and deterministic values for save validation.

/// Dynamic variable generation port. Production hosts inject a system-backed implementation;
/// save validation and deterministic tests use [`DeterministicDynamicValues`]. A resolution call
/// caches one value per dynamic token so repeated `{{$guid}}` occurrences match.
pub trait DynamicValueProvider: Send + Sync {
    fn guid(&self) -> String;
    fn timestamp_seconds(&self) -> String;
    fn iso_timestamp(&self) -> String;
    fn random_int(&self) -> u32;
    fn random_alpha_numeric(&self) -> char;
}

/// Deterministic validation values: save/Example checks never consume real randomness.
#[derive(Debug, Default, Clone, Copy)]
pub struct DeterministicDynamicValues;

impl DynamicValueProvider for DeterministicDynamicValues {
    fn guid(&self) -> String {
        "00000000-0000-4000-8000-000000000000".to_owned()
    }

    fn timestamp_seconds(&self) -> String {
        "0".to_owned()
    }

    fn iso_timestamp(&self) -> String {
        "1970-01-01T00:00:00Z".to_owned()
    }

    fn random_int(&self) -> u32 {
        0
    }

    fn random_alpha_numeric(&self) -> char {
        'A'
    }
}

/// Dynamic variable tokens (`$` prefix is reserved and never a user var key). Only these five
/// names resolve; unknown `{{$foo}}` references fail as unresolved.
pub const DYNAMIC_VARIABLE_NAMES: [&str; 5] = [
    "$guid",
    "$timestamp",
    "$isoTimestamp",
    "$randomInt",
    "$randomAlphaNumeric",
];
