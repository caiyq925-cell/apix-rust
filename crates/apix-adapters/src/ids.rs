//! UUID-backed stable identifiers and optimistic revisions.

use apix_core::ports::IdGenerator;
use uuid::Uuid;

#[derive(Debug, Default, Clone, Copy)]
pub struct UuidGenerator;

impl IdGenerator for UuidGenerator {
    fn next_id(&self, prefix: &str) -> String {
        format!("{prefix}-{}", Uuid::new_v4().simple())
    }
}
