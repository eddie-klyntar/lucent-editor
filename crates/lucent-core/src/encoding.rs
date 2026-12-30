//! Encoding resolution, BOM handling, exact/lossy decoding,
//! line-ending detection and safe encoding for saves.

use crate::error::LucentError;
use encoding_rs::Encoding;
use serde::{Deserialize, Serialize};

/// Encodings offered in the UI (WHATWG labels resolved through encoding_rs,
/// plus manually implemented UTF-32).
pub const SUPPORTED_ENCODINGS: &[(&str, &str)] = &[
    ("utf-8", "UTF-8"),
    ("utf-16le", "UTF-16 LE"),
    ("utf-16be", "UTF-16 BE"),
    ("utf-32le", "UTF-32 LE"),
    ("utf-32be", "UTF-32 BE"),
    ("windows-1252", "Windows-1252 (Western)"),
    ("windows-1250", "Windows-1250 (Central European)"),
    ("windows-1251", "Windows-1251 (Cyrillic)"),
    ("windows-1253", "Windows-1253 (Greek)"),
    ("windows-1254", "Windows-1254 (Turkish)"),
    ("iso-8859-2", "ISO-8859-2"),
    ("iso-8859-5", "ISO-8859-5"),
    ("iso-8859-7", "ISO-8859-7"),
    ("iso-8859-15", "ISO-8859-15"),
    ("koi8-r", "KOI8-R"),
    ("shift_jis", "Shift_JIS"),
    ("euc-jp", "EUC-JP"),
    ("gbk", "GBK"),
    ("big5", "Big5"),
    ("euc-kr", "EUC-KR"),
];

#[derive(Clone, Copy)]
pub enum Enc {
    Rs(&'static Encoding),
    Utf32Le,
    Utf32Be,
}

pub fn resolve(label: &str) -> Option<Enc> {
    let l = label.trim().to_ascii_lowercase();
    match l.as_str() {
        "utf-32le" | "utf-32 le" => Some(Enc::Utf32Le),
        "utf-32be" | "utf-32 be" => Some(Enc::Utf32Be),
        _ => Encoding::for_label(l.as_bytes()).map(Enc::Rs),
    }
}

/// Canonical label for a resolved encoding.
pub fn canonical_label(enc: Enc) -> String {
    match enc {
        Enc::Rs(e) => e.name().to_ascii_lowercase(),
        Enc::Utf32Le => "utf-32le".into(),
        Enc::Utf32Be => "utf-32be".into(),
    }
}

/// Detect a byte-order mark. UTF-32 marks must be tested before UTF-16.
pub fn detect_bom(bytes: &[u8]) -> Option<(&'static str, usize)> {
    if bytes.starts_with(&[0xFF, 0xFE, 0x00, 0x00]) { return Some(("utf-32le", 4)); }
    if bytes.starts_with(&[0x00, 0x00, 0xFE, 0xFF]) { return Some(("utf-32be", 4)); }
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) { return Some(("utf-8", 3)); }
    if bytes.starts_with(&[0xFF, 0xFE]) { return Some(("utf-16le", 2)); }
    if bytes.starts_with(&[0xFE, 0xFF]) { return Some(("utf-16be", 2)); }
    None
}

pub fn bom_bytes(label: &str) -> &'static [u8] {
    match label {
        "utf-8" => &[0xEF, 0xBB, 0xBF],
        "utf-16le" => &[0xFF, 0xFE],
        "utf-16be" => &[0xFE, 0xFF],
        "utf-32le" => &[0xFF, 0xFE, 0x00, 0x00],
        "utf-32be" => &[0x00, 0x00, 0xFE, 0xFF],
        _ => &[],
    }
}

fn strip_bom<'a>(bytes: &'a [u8], label: &str) -> &'a [u8] {
    let b = bom_bytes(label);
    if !b.is_empty() && bytes.starts_with(b) { &bytes[b.len()..] } else { bytes }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LineEnding { Lf, Crlf, Cr }

impl LineEnding {
    pub fn as_str(self) -> &'static str {
        match self { Self::Lf => "\n", Self::Crlf => "\r\n", Self::Cr => "\r" }
    }
    pub fn label(self) -> &'static str {
        match self { Self::Lf => "LF", Self::Crlf => "CRLF", Self::Cr => "CR" }
    }
}

/// Detect dominant line ending and whether the text mixes styles.
pub fn detect_eol(text: &str) -> (Option<LineEnding>, bool) {
    let bytes = text.as_bytes();
    let (mut crlf, mut lf, mut cr) = (0u64, 0u64, 0u64);
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\r' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'\n' { crlf += 1; i += 2; }
                else { cr += 1; i += 1; }
            }
            b'\n' => { lf += 1; i += 1; }
            _ => i += 1,
        }
    }
    let kinds = [crlf > 0, lf > 0, cr > 0].iter().filter(|b| **b).count();
    if kinds == 0 { return (None, false); }
    let dominant = if crlf >= lf && crlf >= cr { LineEnding::Crlf }
        else if lf >= cr { LineEnding::Lf } else { LineEnding::Cr };
    (Some(dominant), kinds > 1)
}

pub fn normalize_to_lf(text: &str) -> String {
    if !text.contains('\r') { return text.to_owned(); }
    text.replace("\r\n", "\n").replace('\r', "\n")
}

pub fn apply_eol(lf_text: &str, eol: LineEnding) -> String {
    match eol {
        LineEnding::Lf => lf_text.to_owned(),
        LineEnding::Crlf => lf_text.replace('\n', "\r\n"),
        LineEnding::Cr => lf_text.replace('\n', "\r"),
    }
}

#[derive(Debug, Clone)]
pub struct Decoded {
    /// Decoded text with original line endings (normalise separately).
    pub text: String,
    /// True when decoding used replacement characters.
    pub had_errors: bool,
    /// True when decode -> re-encode reproduces the input bytes exactly.
    pub exact: bool,
}

fn utf32_decode(bytes: &[u8], le: bool) -> (String, bool) {
    let mut out = String::new();
    let mut bad = bytes.len() % 4 != 0;
    for chunk in bytes.chunks(4) {
        if chunk.len() < 4 { out.push('\u{FFFD}'); continue; }
        let arr = [chunk[0], chunk[1], chunk[2], chunk[3]];
        let cp = if le { u32::from_le_bytes(arr) } else { u32::from_be_bytes(arr) };
        match char::from_u32(cp) {
            Some(c) => out.push(c),
            None => { out.push('\u{FFFD}'); bad = true; }
        }
    }
    (out, bad)
}

fn utf32_encode(text: &str, le: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() * 2);
    for c in text.chars() {
        let b = if le { (c as u32).to_le_bytes() } else { (c as u32).to_be_bytes() };
        out.extend_from_slice(&b);
    }
    out
}

/// Decode bytes with an explicit encoding label. A matching BOM is stripped
/// (callers record BOM presence separately). Never panics on malformed input.
pub fn decode_bytes(bytes: &[u8], label: &str) -> Result<Decoded, LucentError> {
    let enc = resolve(label).ok_or_else(|| LucentError::InvalidArgument(format!("unknown encoding: {label}")))?;
    let canon = canonical_label(enc);
    let body = strip_bom(bytes, &canon);
    match enc {
        Enc::Rs(e) if e == encoding_rs::UTF_8 => match std::str::from_utf8(body) {
            Ok(t) => Ok(Decoded { text: t.to_owned(), had_errors: false, exact: true }),
            Err(_) => Ok(Decoded { text: String::from_utf8_lossy(body).into_owned(), had_errors: true, exact: false }),
        },
        Enc::Utf32Le | Enc::Utf32Be => {
            let (text, bad) = utf32_decode(body, matches!(enc, Enc::Utf32Le));
            Ok(Decoded { text, had_errors: bad, exact: !bad })
        }
        Enc::Rs(e) => {
            let (cow, had_errors) = e.decode_without_bom_handling(body);
            let text = cow.into_owned();
            let exact = if had_errors { false } else {
                let (re, _, unmapped) = e.encode(&text);
                let re = strip_bom(&re, &canon);
                !unmapped && re == body
            };
            Ok(Decoded { text, had_errors, exact })
        }
    }
}

/// Encode LF-normalised text for saving. Refuses (never silently replaces)
/// characters the target encoding cannot represent.
pub fn encode_text(lf_text: &str, label: &str, bom: bool, eol: LineEnding) -> Result<Vec<u8>, LucentError> {
    let enc = resolve(label).ok_or_else(|| LucentError::InvalidArgument(format!("unknown encoding: {label}")))?;
    let canon = canonical_label(enc);
    let text = apply_eol(lf_text, eol);
    let mut out: Vec<u8> = Vec::new();
    if bom { out.extend_from_slice(bom_bytes(&canon)); }
    match enc {
        Enc::Rs(e) if e == encoding_rs::UTF_8 => out.extend_from_slice(text.as_bytes()),
        Enc::Utf32Le => out.extend_from_slice(&utf32_encode(&text, true)),
        Enc::Utf32Be => out.extend_from_slice(&utf32_encode(&text, false)),
        Enc::Rs(e) => {
            let (cow, _, unmapped) = e.encode(&text);
            if unmapped {
                let (count, line, col) = first_unmappable(&text, e);
                return Err(LucentError::Unrepresentable { count, line, col, encoding: canon });
            }
            out.extend_from_slice(strip_bom(&cow, &canon));
        }
    }
    Ok(out)
}

fn first_unmappable(text: &str, e: &'static Encoding) -> (usize, usize, usize) {
    let (mut count, mut found) = (0usize, false);
    let (mut first_line, mut first_col) = (1usize, 1usize);
    let (mut line, mut col) = (1usize, 1usize);
    let mut buf = [0u8; 4];
    for c in text.chars() {
        if c == '\n' { line += 1; col = 1; continue; }
        if !c.is_ascii() {
            let s = c.encode_utf8(&mut buf);
            if e.encode(s).2 {
                count += 1;
                if !found { first_line = line; first_col = col; found = true; }
            }
        }
        col += 1;
    }
    (count, first_line, first_col)
}
