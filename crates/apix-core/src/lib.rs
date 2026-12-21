//! Tauri-independent kernel boundary: pure domain, explicit IPC contract,
//! application use cases, execution pipeline and ports.

pub mod adapters;
pub mod application;
pub mod contract;
pub mod domain;
pub mod execution;
pub mod ports;
