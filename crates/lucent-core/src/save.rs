//! Atomic, conflict-checked saving. The original file is only replaced after
//! the full new content has been written and flushed to a sibling temp file.
//! Windows replacement uses Win32 ReplaceFileW through a small, isolated FFI
//! declaration (stable kernel32 ABI; no extra crate needed).

use crate::encoding::{self, LineEnding};
use crate::error::LucentError;
use crate::file_engine::file_meta;
use serde::Serialize;
use std::io::Write;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct SaveRequest<'a> {
    pub path: &'a Path,
    /// Editor content, LF-normalised.
    pub text_lf: &'a str,
    pub encoding: &'a str,
    pub bom: bool,
    pub eol: LineEnding,
    /// Metadata observed when the file was opened/last saved.
    pub expected_mtime_ms: Option<u64>,
    pub expected_size: Option<u64>,
    /// User explicitly chose "Keep my version" after a conflict warning.
    pub force: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveReceipt { pub mtime_ms: Option<u64>, pub size: u64, pub bytes_written: u64 }

pub fn save(req: &SaveRequest) -> Result<SaveReceipt, LucentError> {
    let path = req.path;
    if !path.is_absolute() {
        return Err(LucentError::InvalidArgument("save path must be absolute".into()));
    }
    // Encode first: an unrepresentable character must fail before any disk write.
    let bytes = encoding::encode_text(req.text_lf, req.encoding, req.bom, req.eol)?;

    let existing = match std::fs::metadata(path) {
        Ok(md) => {
            if md.is_dir() { return Err(LucentError::IsADirectory(path.display().to_string())); }
            if md.permissions().readonly() { return Err(LucentError::ReadOnly(path.display().to_string())); }
            Some(md)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };

    if let (Some(md), Some(exp_mtime), Some(exp_size)) = (&existing, req.expected_mtime_ms, req.expected_size) {
        let cur = md.modified().ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64);
        let changed = cur != Some(exp_mtime) || md.len() != exp_size;
        if changed && !req.force {
            return Err(LucentError::Conflict { path: path.display().to_string() });
        }
    }

    let parent = path.parent().ok_or_else(|| LucentError::InvalidArgument("path has no parent directory".into()))?;
    if !parent.is_dir() {
        return Err(LucentError::NotFound(format!("destination directory does not exist: {}", parent.display())));
    }

    let tmp = tempfile::Builder::new().prefix(".lucent-tmp-").suffix(".part").tempfile_in(parent)?;
    {
        let mut f = tmp.as_file();
        f.write_all(&bytes)?;
        f.sync_all()?;
    }
    // On any error below, TempPath Drop removes the partial file and the
    // original destination is left untouched.
    let tmp_path = tmp.into_temp_path();
    platform_replace(&tmp_path, path)?;
    let md = file_meta(path)?;
    Ok(SaveReceipt { mtime_ms: md.mtime_ms, size: md.size, bytes_written: bytes.len() as u64 })
}

/// Replace `dest` with `src` atomically on the same volume.
#[cfg(windows)]
fn platform_replace(src: &Path, dest: &Path) -> Result<(), LucentError> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn ReplaceFileW(
            replaced: *const u16, replacement: *const u16, backup: *const u16,
            flags: u32, exclude: *const c_void, reserved: *const c_void,
        ) -> i32;
        fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
    }
    const REPLACEFILE_WRITE_THROUGH: u32 = 0x1;
    const REPLACEFILE_IGNORE_MERGE_ERRORS: u32 = 0x2;
    const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
    const MOVEFILE_WRITE_THROUGH: u32 = 0x8;

    fn wide(p: &Path) -> Vec<u16> {
        p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
    }
    let s = wide(src);
    let d = wide(dest);
    let ok = if dest.exists() {
        unsafe {
            ReplaceFileW(d.as_ptr(), s.as_ptr(), std::ptr::null(),
                REPLACEFILE_WRITE_THROUGH | REPLACEFILE_IGNORE_MERGE_ERRORS,
                std::ptr::null(), std::ptr::null())
        }
    } else {
        unsafe { MoveFileExW(s.as_ptr(), d.as_ptr(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) }
    };
    if ok == 0 {
        let err = std::io::Error::last_os_error();
        return Err(LucentError::Io(format!("replacing {} failed: {err}", dest.display())));
    }
    Ok(())
}

#[cfg(not(windows))]
fn platform_replace(src: &Path, dest: &Path) -> Result<(), LucentError> {
    std::fs::rename(src, dest)
        .map_err(|e| LucentError::Io(format!("replacing {} failed: {e}", dest.display())))
}
