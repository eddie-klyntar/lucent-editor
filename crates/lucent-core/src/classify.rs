//! Byte-level file classification. Extensions are never the deciding factor.

use crate::encoding::{self, LineEnding};
use serde::Serialize;

/// Magic-byte signatures used only to label binary files, never to allow text.
const SIGNATURES: &[(&[u8], &str)] = &[
    (&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A], "PNG image"),
    (&[0xFF, 0xD8, 0xFF], "JPEG image"),
    (b"GIF87a", "GIF image"),
    (b"GIF89a", "GIF image"),
    (&[0x50, 0x4B, 0x03, 0x04], "ZIP archive / OOXML / JAR"),
    (&[0x50, 0x4B, 0x05, 0x06], "ZIP archive (empty)"),
    (b"MZ", "PE executable (Windows)"),
    (&[0x7F, b'E', b'L', b'F'], "ELF executable"),
    (b"%PDF-", "PDF document"),
    (&[0x1F, 0x8B], "GZIP stream"),
    (b"7z\xBC\xAF\x27\x1C", "7-Zip archive"),
    (b"Rar!\x1A\x07", "RAR archive"),
    (&[0xCA, 0xFE, 0xBA, 0xBE], "Java class / Mach-O fat binary"),
    (b"SQLite format 3\x00", "SQLite database"),
    (&[0x00, b'a', b's', b'm'], "WebAssembly module"),
    (&[0x25, 0x21, 0x50, 0x53], "PostScript"),
    (b"OggS", "Ogg container"),
    (b"fLaC", "FLAC audio"),
    (&[0x49, 0x49, 0x2A, 0x00], "TIFF image"),
    (&[0x1A, 0x45, 0xDF, 0xA3], "Matroska / WebM"),
];

pub fn signature_hint(sample: &[u8]) -> Option<&'static str> {
    SIGNATURES.iter().find(|(sig, _)| sample.starts_with(sig)).map(|(_, name)| *name)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    /// A byte-order mark identified the encoding.
    Bom,
    /// The bytes validated as UTF-8.
    Validated,
    /// A heuristic detector guessed a legacy encoding; shown as a guess in the UI.
    Heuristic,
    /// No evidence either way (empty file); UTF-8 assumed.
    Default,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextInfo {
    pub encoding: String,
    pub bom: bool,
    pub confidence: Confidence,
    /// Decode -> re-encode round-trips the sampled bytes exactly.
    pub exact: bool,
    pub line_ending: Option<LineEnding>,
    pub mixed_eol: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Classification {
    Text(TextInfo),
    Binary { hint: Option<String> },
}

/// Control characters tolerated in text (tab, LF, CR, VT, FF, ESC for ANSI logs).
fn is_ok_control(b: u8) -> bool {
    matches!(b, b'\t' | b'\n' | b'\r' | 0x0B | 0x0C | 0x1B)
}

fn control_ratio(bytes: &[u8]) -> f64 {
    if bytes.is_empty() { return 0.0; }
    let bad = bytes.iter().filter(|b| (**b < 0x20 && !is_ok_control(**b)) || **b == 0x7F).count();
    bad as f64 / bytes.len() as f64
}

fn text_control_ratio(text: &str) -> f64 {
    let mut total = 0u64; let mut bad = 0u64;
    for c in text.chars() {
        total += 1;
        if c == '\u{0}' { return 1.0; }
        if (c as u32) < 0x20 && !is_ok_control(c as u8) { bad += 1; }
    }
    if total == 0 { 0.0 } else { bad as f64 / total as f64 }
}

fn eol_info(text: &str) -> (Option<LineEnding>, bool) {
    encoding::detect_eol(text)
}

/// Classify a bounded sample. `at_eof` must be true when the sample is the
/// whole file (a truncated UTF-8 sequence at the sample edge is then an error,
/// otherwise it is tolerated).
pub fn classify_sample(sample: &[u8], at_eof: bool) -> Classification {
    if sample.is_empty() {
        return Classification::Text(TextInfo {
            encoding: "utf-8".into(), bom: false, confidence: Confidence::Default,
            exact: true, line_ending: None, mixed_eol: false,
        });
    }
    let hint = signature_hint(sample).map(|s| s.to_string());

    // 1) BOM-driven decoding (UTF-16/32 legitimately contain NUL bytes).
    if let Some((label, _len)) = encoding::detect_bom(sample) {
        if let Ok(d) = encoding::decode_bytes(sample, label) {
            if text_control_ratio(&d.text) <= 0.10 {
                let (eol, mixed) = eol_info(&d.text);
                return Classification::Text(TextInfo {
                    encoding: label.into(), bom: true, confidence: Confidence::Bom,
                    exact: d.exact && !d.had_errors, line_ending: eol, mixed_eol: mixed,
                });
            }
        }
        return Classification::Binary { hint };
    }

    // 2) NUL bytes without a UTF-16/32 BOM: binary.
    if sample.contains(&0) {
        return Classification::Binary { hint };
    }

    // 3) UTF-8 validation (tolerate an incomplete trailing sequence mid-file).
    let utf8_result = std::str::from_utf8(sample);
    // An incomplete trailing UTF-8 sequence is acceptable only when the
    // sample ends before the file does. At EOF it is malformed input and
    // must not be reclassified as a legacy single-byte encoding.
    if at_eof && matches!(&utf8_result, Err(e) if e.error_len().is_none()) {
        return Classification::Binary { hint };
    }
    let valid_utf8 = match utf8_result {
        Ok(_) => true,
        Err(e) => !at_eof && e.error_len().is_none() && e.valid_up_to() > 0,
    };
    if valid_utf8 {
        if control_ratio(sample) > 0.10 {
            return Classification::Binary { hint };
        }
        let valid_len = utf8_result.map(|t| t.len()).unwrap_or_else(|e| e.valid_up_to());
        let text = String::from_utf8_lossy(&sample[..valid_len]);
        let (eol, mixed) = eol_info(&text);
        return Classification::Text(TextInfo {
            encoding: "utf-8".into(), bom: false, confidence: Confidence::Validated,
            exact: true, line_ending: eol, mixed_eol: mixed,
        });
    }

    // 4) Known binary signatures are never heuristically decoded.
    if hint.is_some() {
        return Classification::Binary { hint };
    }

    // 5) Heuristic legacy detection, accepted only if it decodes cleanly,
    //    round-trips exactly and looks like text.
    let mut det = chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Deny);
    det.feed(sample, at_eof);
    let guess = det.guess(None, chardetng::Utf8Detection::Deny);
    let label = guess.name().to_ascii_lowercase();
    if let Ok(d) = encoding::decode_bytes(sample, &label) {
        if !d.had_errors && d.exact && text_control_ratio(&d.text) <= 0.10 {
            let (eol, mixed) = eol_info(&d.text);
            return Classification::Text(TextInfo {
                encoding: label, bom: false, confidence: Confidence::Heuristic,
                exact: true, line_ending: eol, mixed_eol: mixed,
            });
        }
    }
    Classification::Binary { hint: None }
}
