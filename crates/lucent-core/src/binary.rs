//! Chunked byte-pattern search for the binary inspector. Bounded memory,
//! cancellable, works across chunk boundaries, forward/backward with wrap.

use crate::error::LucentError;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

const CHUNK: u64 = 1024 * 1024;

fn find_in(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.len() > hay.len() { return None; }
    hay.windows(needle.len()).position(|w| w == needle)
}

fn rfind_in(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.len() > hay.len() { return None; }
    (0..=hay.len() - needle.len()).rev().find(|&i| &hay[i..i + needle.len()] == needle)
}

fn scan_forward(f: &mut File, from: u64, to: u64, needle: &[u8], cancel: &AtomicBool) -> Result<Option<u64>, LucentError> {
    let m = needle.len() as u64;
    if to <= from || to - from < m { return Ok(None); }
    let mut pos = from;
    while pos < to {
        if cancel.load(Ordering::Relaxed) { return Err(LucentError::Cancelled); }
        let len = (to - pos).min(CHUNK) as usize;
        let mut buf = vec![0u8; len];
        f.seek(SeekFrom::Start(pos))?;
        f.read_exact(&mut buf)?;
        if let Some(i) = find_in(&buf, needle) { return Ok(Some(pos + i as u64)); }
        if (len as u64) < m { break; }
        pos += len as u64 - (m - 1); // overlap so matches spanning chunks are found
    }
    Ok(None)
}

fn scan_backward(f: &mut File, from: u64, to: u64, needle: &[u8], cancel: &AtomicBool) -> Result<Option<u64>, LucentError> {
    let m = needle.len() as u64;
    if to <= from || to - from < m { return Ok(None); }
    let mut end = to;
    while end > from {
        if cancel.load(Ordering::Relaxed) { return Err(LucentError::Cancelled); }
        let start = end.saturating_sub(CHUNK).max(from);
        let len = (end - start) as usize;
        let mut buf = vec![0u8; len];
        f.seek(SeekFrom::Start(start))?;
        f.read_exact(&mut buf)?;
        if let Some(i) = rfind_in(&buf, needle) { return Ok(Some(start + i as u64)); }
        if end - start < m { break; }
        end = start + m - 1; // overlap
        if end <= from { break; }
    }
    Ok(None)
}

/// Forward: first offset >= `from`. Backward: greatest offset < `from`.
/// Wraps around once when asked. Cancellable via the shared flag.
pub fn search_bytes(
    path: &Path, needle: &[u8], from: u64, forward: bool, wrap: bool, cancel: &AtomicBool,
) -> Result<Option<u64>, LucentError> {
    if needle.is_empty() { return Err(LucentError::InvalidArgument("empty search pattern".into())); }
    let mut f = File::open(path)?;
    let size = f.metadata()?.len();
    if size < needle.len() as u64 { return Ok(None); }
    let m = needle.len() as u64;
    if forward {
        let from = from.min(size);
        if let Some(hit) = scan_forward(&mut f, from, size, needle, cancel)? { return Ok(Some(hit)); }
        if wrap && from > 0 { return scan_forward(&mut f, 0, (from + m - 1).min(size), needle, cancel); }
    } else {
        let end = (from.saturating_sub(1) + m).min(size);
        if from > 0 {
            if let Some(hit) = scan_backward(&mut f, 0, end, needle, cancel)? { return Ok(Some(hit)); }
        }
        if wrap { return scan_backward(&mut f, 0, size, needle, cancel); }
    }
    Ok(None)
}
