//! Last-session persistence (paths only; unsaved buffers live in recovery).

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Session {
    pub paths: Vec<String>,
    pub active: Option<String>,
    pub workspace: Option<String>,
}

pub fn load(path: &Path) -> Session {
    std::fs::read(path).ok()
        .and_then(|b| serde_json::from_slice::<Session>(&b).ok())
        .unwrap_or_default()
}

pub fn store(path: &Path, session: &Session) -> Result<(), crate::error::LucentError> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    let json = serde_json::to_vec(session).map_err(|e| crate::error::LucentError::Io(e.to_string()))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}
