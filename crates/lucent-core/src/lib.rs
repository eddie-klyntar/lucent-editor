//! lucent-core — pure, UI-independent file engine for LUCENT.
//! Classification, encoding, bounded range reads, atomic saving,
//! binary search, recovery, settings and session persistence.
//! This crate has no Tauri dependency so it can be unit-tested anywhere.

pub mod binary;
pub mod classify;
pub mod encoding;
pub mod document_intelligence;
pub mod error;
pub mod file_engine;
pub mod paths;
pub mod predictor;
pub mod recovery;
pub mod save;
pub mod session;
pub mod settings;

/// Bytes sampled from the start of a file for classification.
pub const SAMPLE_LEN: usize = 64 * 1024;
/// Hard cap for a single bounded range read (1 MiB).
pub const MAX_RANGE_LEN: usize = 1024 * 1024;
/// Bytes per page in the binary inspector.
pub const BINARY_PAGE_LEN: usize = 4096;
/// Bytes per page in the paged large-text preview.
pub const TEXT_PREVIEW_PAGE_LEN: usize = 128 * 1024;
/// Default: files up to this size open fully editable without asking.
pub const DEFAULT_FULL_EDIT_MAX: u64 = 8 * 1024 * 1024;
/// Default: files up to this size may be fully loaded after explicit confirmation.
pub const DEFAULT_LARGE_EDIT_MAX: u64 = 64 * 1024 * 1024;

pub use error::LucentError;
