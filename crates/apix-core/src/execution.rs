//! Defines the agreed execution order without exposing a runnable transport.

use crate::domain::ExecutionStage;

pub const PIPELINE_STAGES: [ExecutionStage; 9] = [
    ExecutionStage::Validate,
    ExecutionStage::Resolve,
    ExecutionStage::Policy,
    ExecutionStage::Snapshot,
    ExecutionStage::PreHookDisabled,
    ExecutionStage::Transport,
    ExecutionStage::StreamAndPersist,
    ExecutionStage::PostHookDisabled,
    ExecutionStage::Result,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hooks_are_disabled_and_policy_precedes_transport() {
        let policy = PIPELINE_STAGES
            .iter()
            .position(|stage| *stage == ExecutionStage::Policy)
            .unwrap();
        let transport = PIPELINE_STAGES
            .iter()
            .position(|stage| *stage == ExecutionStage::Transport)
            .unwrap();
        assert!(policy < transport);
        assert!(PIPELINE_STAGES.contains(&ExecutionStage::PreHookDisabled));
        assert!(PIPELINE_STAGES.contains(&ExecutionStage::PostHookDisabled));
    }
}
