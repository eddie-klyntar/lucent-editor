//! Path validation and canonicalisation (Windows-friendly, no \\?\ prefix).

use crate::error::LucentError;
use std::path::{Path, PathBuf};

pub fn validate_absolute(path: &str) -> Result<PathBuf, LucentError> {
    if path.is_empty() || path.len() > 32768 || path.contains('\0') {
        return Err(LucentError::InvalidArgument("invalid path".into()));
    }
    let p = Path::new(path);
    if !p.is_absolute() {
        return Err(LucentError::InvalidArgument(format!("path must be absolute: {path}")));
    }
    Ok(p.to_path_buf())
}

/// Canonical path for tab de-duplication; falls back to the input path when
/// the file does not exist yet (Save As target).
pub fn canonical(path: &Path) -> PathBuf {
    dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}
