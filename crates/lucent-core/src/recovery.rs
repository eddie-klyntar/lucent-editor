//! Unsaved-work recovery snapshots stored in the app's own data directory
//! (never beside user documents). Plain files: meta.json + content per id.

use crate::error::LucentError;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryMeta {
    pub id: String,
    pub name: String,
    pub original_path: Option<String>,
    pub encoding: String,
    pub bom: bool,
    pub line_ending: String,
    pub saved_at_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryEntry { pub meta: RecoveryMeta, pub size: u64 }

fn valid_id(id: &str) -> Result<(), LucentError> {
    if id.is_empty() || id.len() > 64 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(LucentError::InvalidArgument("invalid recovery id".into()));
    }
    Ok(())
}

fn entry_dir(root: &Path, id: &str) -> Result<std::path::PathBuf, LucentError> {
    valid_id(id)?;
    Ok(root.join(id))
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub fn write_snapshot(root: &Path, mut meta: RecoveryMeta, content: &str) -> Result<(), LucentError> {
    let dir = entry_dir(root, &meta.id)?;
    std::fs::create_dir_all(&dir)?;
    meta.saved_at_ms = now_ms();
    let tmp = dir.join("content.tmp");
    std::fs::write(&tmp, content.as_bytes())?;
    std::fs::rename(&tmp, dir.join("content.txt"))?;
    std::fs::write(dir.join("meta.json"), serde_json::to_vec(&meta).map_err(|e| LucentError::Io(e.to_string()))?)?;
    Ok(())
}

pub fn list(root: &Path) -> Result<Vec<RecoveryEntry>, LucentError> {
    let mut out = Vec::new();
    if !root.exists() { return Ok(out); }
    for e in std::fs::read_dir(root)? {
        let e = e?;
        let dir = e.path();
        if !dir.is_dir() { continue; }
        let meta_p = dir.join("meta.json");
        let content_p = dir.join("content.txt");
        if let (Ok(mb), Ok(md)) = (std::fs::read(&meta_p), std::fs::metadata(&content_p)) {
            if let Ok(meta) = serde_json::from_slice::<RecoveryMeta>(&mb) {
                out.push(RecoveryEntry { meta, size: md.len() });
            }
        }
    }
    out.sort_by_key(|entry| std::cmp::Reverse(entry.meta.saved_at_ms));
    Ok(out)
}

pub fn read_snapshot(root: &Path, id: &str) -> Result<(RecoveryMeta, String), LucentError> {
    let dir = entry_dir(root, id)?;
    let meta: RecoveryMeta = serde_json::from_slice(&std::fs::read(dir.join("meta.json"))?)
        .map_err(|e| LucentError::InvalidArgument(format!("corrupt recovery meta: {e}")))?;
    let content = std::fs::read(dir.join("content.txt"))?;
    let text = String::from_utf8_lossy(&content).into_owned();
    Ok((meta, text))
}

pub fn discard(root: &Path, id: &str) -> Result<(), LucentError> {
    let dir = entry_dir(root, id)?;
    if dir.exists() { std::fs::remove_dir_all(dir)?; }
    Ok(())
}

pub fn discard_all(root: &Path) -> Result<(), LucentError> {
    for e in list(root)? { discard(root, &e.meta.id)?; }
    Ok(())
}

/// Remove snapshots older than the retention window. Returns removed count.
pub fn purge_older_than(root: &Path, days: u64) -> Result<usize, LucentError> {
    let cutoff = now_ms().saturating_sub(days * 24 * 3600 * 1000);
    let mut n = 0;
    for e in list(root)? {
        if e.meta.saved_at_ms < cutoff { discard(root, &e.meta.id)?; n += 1; }
    }
    Ok(n)
}
