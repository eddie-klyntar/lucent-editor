//! File inspection, size-policy decisions, full text loads and bounded
//! range reads. All reads are bounded; nothing here loads unbounded data.

use crate::classify::{self, Classification, TextInfo};
use crate::encoding;
use crate::error::LucentError;
use crate::{SAMPLE_LEN, MAX_RANGE_LEN};
use serde::Serialize;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileMeta {
    pub size: u64,
    pub mtime_ms: Option<u64>,
    pub readonly: bool,
}

pub fn file_meta(path: &Path) -> Result<FileMeta, LucentError> {
    let md = std::fs::metadata(path)?;
    if md.is_dir() { return Err(LucentError::IsADirectory(path.display().to_string())); }
    if !md.is_file() { return Err(LucentError::NotAFile(path.display().to_string())); }
    let mtime_ms = md.modified().ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64);
    Ok(FileMeta { size: md.len(), mtime_ms, readonly: md.permissions().readonly() })
}

fn read_sample(path: &Path, size: u64) -> Result<Vec<u8>, LucentError> {
    let mut f = File::open(path)?;
    let n = (size.min(SAMPLE_LEN as u64)) as usize;
    let mut buf = vec![0u8; n];
    f.read_exact(&mut buf)?;
    Ok(buf)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
    pub meta: FileMeta,
    #[serde(flatten)]
    pub classification: Classification,
}

pub fn inspect(path: &Path) -> Result<Inspection, LucentError> {
    let meta = file_meta(path)?;
    let sample = read_sample(path, meta.size)?;
    let classification = classify::classify_sample(&sample, meta.size <= SAMPLE_LEN as u64);
    Ok(Inspection { meta, classification })
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenPolicy { pub full_edit_max: u64, pub large_edit_max: u64 }

impl Default for OpenPolicy {
    fn default() -> Self {
        Self { full_edit_max: crate::DEFAULT_FULL_EDIT_MAX, large_edit_max: crate::DEFAULT_LARGE_EDIT_MAX }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextDoc {
    /// Content normalised to LF for the editor.
    pub content: String,
    pub encoding: String,
    pub bom: bool,
    pub confidence: classify::Confidence,
    pub exact: bool,
    pub line_ending: Option<encoding::LineEnding>,
    pub mixed_eol: bool,
    pub meta: FileMeta,
    /// Loaded above the normal full-edit threshold (large-file mode).
    pub large: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum OpenOutcome {
    Text(TextDoc),
    /// Between thresholds: the UI must ask before a full editable load.
    NeedsLargeConfirm { meta: FileMeta, info: TextInfo },
    /// Above the large threshold: paged read-only preview only.
    PagedText { meta: FileMeta, info: TextInfo },
    Binary { meta: FileMeta, hint: Option<String> },
}

fn load_full(path: &Path, info: &TextInfo, meta: FileMeta, large: bool) -> Result<TextDoc, LucentError> {
    let bytes = std::fs::read(path)?;
    let d = encoding::decode_bytes(&bytes, &info.encoding)?;
    let (eol, mixed) = encoding::detect_eol(&d.text);
    Ok(TextDoc {
        content: encoding::normalize_to_lf(&d.text),
        encoding: info.encoding.clone(),
        bom: info.bom,
        confidence: info.confidence,
        exact: d.exact && !d.had_errors,
        line_ending: eol,
        mixed_eol: mixed,
        meta,
        large,
    })
}

/// Open any ordinary file: text within policy loads fully, larger text asks
/// or pages, binary is reported for the hex inspector. Never fails merely
/// because a file is not text.
pub fn open_file(path: &Path, policy: OpenPolicy, allow_large: bool) -> Result<OpenOutcome, LucentError> {
    let insp = inspect(path)?;
    match insp.classification {
        Classification::Binary { hint } => Ok(OpenOutcome::Binary { meta: insp.meta, hint }),
        Classification::Text(info) => {
            let size = insp.meta.size;
            if size <= policy.full_edit_max {
                Ok(OpenOutcome::Text(load_full(path, &info, insp.meta, false)?))
            } else if size <= policy.large_edit_max {
                if allow_large { Ok(OpenOutcome::Text(load_full(path, &info, insp.meta, true)?)) }
                else { Ok(OpenOutcome::NeedsLargeConfirm { meta: insp.meta, info }) }
            } else {
                Ok(OpenOutcome::PagedText { meta: insp.meta, info })
            }
        }
    }
}

/// Reopen with an explicit encoding override (works on binary files too;
/// decoding may be lossy and is flagged). Refuses sizes above the large cap.
pub fn open_with_encoding(path: &Path, label: &str, policy: OpenPolicy) -> Result<TextDoc, LucentError> {
    let enc = encoding::resolve(label)
        .ok_or_else(|| LucentError::InvalidArgument(format!("unknown encoding: {label}")))?;
    let meta = file_meta(path)?;
    if meta.size > policy.large_edit_max {
        return Err(LucentError::InvalidArgument(
            "file is too large for the full text editor; use the binary inspector".into()));
    }
    let bytes = std::fs::read(path)?;
    let canon = encoding::canonical_label(enc);
    let bom = encoding::detect_bom(&bytes).map(|(l, _)| l == canon).unwrap_or(false);
    let d = encoding::decode_bytes(&bytes, &canon)?;
    let (eol, mixed) = encoding::detect_eol(&d.text);
    let large = meta.size > policy.full_edit_max;
    Ok(TextDoc {
        content: encoding::normalize_to_lf(&d.text),
        encoding: canon, bom,
        confidence: if bom { classify::Confidence::Bom } else { classify::Confidence::Heuristic },
        exact: d.exact && !d.had_errors,
        line_ending: eol, mixed_eol: mixed,
        meta,
        large,
    })
}

#[derive(Debug, Clone)]
pub struct RangePage { pub bytes: Vec<u8>, pub offset: u64, pub total_size: u64, pub eof: bool }

/// Bounded read. `len` is clamped to MAX_RANGE_LEN; offsets past EOF return
/// an empty page instead of erroring. Never allocates more than the cap.
pub fn read_range(path: &Path, offset: u64, len: usize) -> Result<RangePage, LucentError> {
    let meta = file_meta(path)?;
    let len = len.min(MAX_RANGE_LEN);
    if offset >= meta.size || len == 0 {
        return Ok(RangePage { bytes: Vec::new(), offset, total_size: meta.size, eof: true });
    }
    let want = (meta.size - offset).min(len as u64) as usize;
    let mut f = File::open(path)?;
    f.seek(SeekFrom::Start(offset))?;
    let mut buf = vec![0u8; want];
    f.read_exact(&mut buf)?;
    let eof = offset + want as u64 >= meta.size;
    Ok(RangePage { bytes: buf, offset, total_size: meta.size, eof })
}
