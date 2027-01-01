//! Data-safety tests: classification, decoding, range reads, saving,
//! recovery, settings. All tests use temporary files only.

use lucent_core::classify::{classify_sample, Classification, Confidence};
use lucent_core::encoding::{self, LineEnding};
use lucent_core::file_engine::{self, OpenPolicy, OpenOutcome};
use lucent_core::{binary, recovery, save, session, settings};
use std::sync::atomic::AtomicBool;
use tempfile::tempdir;

fn write(dir: &std::path::Path, name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, bytes).unwrap();
    p
}

#[test]
fn empty_file_is_text() {
    match classify_sample(b"", true) {
        Classification::Text(t) => {
            assert_eq!(t.encoding, "utf-8");
            assert_eq!(t.confidence, Confidence::Default);
            assert!(t.exact);
            assert!(t.line_ending.is_none());
        }
        _ => panic!("empty file must classify as text"),
    }
}

#[test]
fn plain_utf8_text() {
    match classify_sample("Hello, wörld! 日本語テキスト\n".as_bytes(), true) {
        Classification::Text(t) => {
            assert_eq!(t.encoding, "utf-8");
            assert_eq!(t.confidence, Confidence::Validated);
            assert!(t.exact && !t.bom);
        }
        _ => panic!("valid UTF-8 must be text"),
    }
}

#[test]
fn utf8_bom_detected() {
    let mut b = vec![0xEF, 0xBB, 0xBF];
    b.extend_from_slice("hi\r\n".as_bytes());
    match classify_sample(&b, true) {
        Classification::Text(t) => {
            assert!(t.bom);
            assert_eq!(t.confidence, Confidence::Bom);
            assert_eq!(t.line_ending, Some(LineEnding::Crlf));
        }
        _ => panic!(),
    }
}

#[test]
fn utf16_le_and_be_with_bom() {
    for label in ["utf-16le", "utf-16be"] {
        let bytes = encoding::encode_text("Hello — wörld\nsecond line", label, true, LineEnding::Lf).unwrap();
        match classify_sample(&bytes, true) {
            Classification::Text(t) => {
                assert_eq!(t.encoding, label);
                assert!(t.bom && t.exact);
                assert_eq!(t.confidence, Confidence::Bom);
            }
            _ => panic!("{label} with BOM must be text"),
        }
    }
}

#[test]
fn utf32_le_and_be_with_bom() {
    for label in ["utf-32le", "utf-32be"] {
        let bytes = encoding::encode_text("Hello — wörld\n", label, true, LineEnding::Lf).unwrap();
        match classify_sample(&bytes, true) {
            Classification::Text(t) => {
                assert_eq!(t.encoding, label);
                assert!(t.bom && t.exact);
            }
            _ => panic!("{label} with BOM must be text"),
        }
    }
}

#[test]
fn valid_legacy_windows1252_is_heuristic_text() {
    let text = "Café crème — « garçon » disait-il, naïve mais très élégante. ".repeat(8);
    let (bytes, _, unmapped) = encoding_rs::WINDOWS_1252.encode(&text);
    assert!(!unmapped);
    match classify_sample(&bytes, true) {
        Classification::Text(t) => {
            assert_eq!(t.confidence, Confidence::Heuristic);
            assert_eq!(t.encoding, "windows-1252");
            assert!(t.exact);
        }
        other => panic!("expected heuristic windows-1252 text, got {other:?}"),
    }
}

#[test]
fn invalid_utf8_with_nul_is_binary() {
    let b = [b'a', 0xFF, 0xFD, 0x00, 0x42, 0x80];
    assert!(matches!(classify_sample(&b, true), Classification::Binary { .. }));
}

#[test]
fn binary_signatures_are_binary() {
    let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    let zip = [0x50, 0x4B, 0x03, 0x04, 0x14, 0, 0, 0, 8, 0];
    let pe = *b"MZ\x90\x00\x03\x00\x00\x00\x04\x00\x00\x00";
    for (bytes, want) in [(png.as_slice(), "PNG image"), (zip.as_slice(), "ZIP archive / OOXML / JAR"), (pe.as_slice(), "PE executable (Windows)")] {
        match classify_sample(bytes, true) {
            Classification::Binary { hint } => assert_eq!(hint.as_deref(), Some(want)),
            _ => panic!("signature must be binary"),
        }
    }
}

#[test]
fn unknown_extension_valid_utf8_opens_as_text() {
    let d = tempdir().unwrap();
    let p = write(d.path(), "mystery.qzx", "totally unknown format 🌙 but valid text\n".as_bytes());
    match file_engine::open_file(&p, OpenPolicy::default(), false).unwrap() {
        OpenOutcome::Text(t) => assert!(t.content.contains("unknown format")),
        _ => panic!("unknown extension with valid UTF-8 must open as text"),
    }
}

#[test]
fn text_extension_with_binary_bytes_is_binary() {
    let d = tempdir().unwrap();
    let p = write(d.path(), "notes.txt", &[b'h', b'i', 0x00, 0x01, 0x02, 0xFF]);
    assert!(matches!(file_engine::open_file(&p, OpenPolicy::default(), false).unwrap(), OpenOutcome::Binary { .. }));
}

#[test]
fn truncated_utf8_at_sample_edge_is_tolerated_midfile() {
    let mut b = "hello ".as_bytes().to_vec();
    b.extend_from_slice(&[0xE6, 0x97]);
    assert!(matches!(classify_sample(&b, false), Classification::Text(_)));
    assert!(matches!(classify_sample(&b, true), Classification::Binary { .. }));
}

#[test]
fn unrepresentable_character_is_an_error_not_silent_loss() {
    let err = encoding::encode_text("arrow → here", "windows-1252", false, LineEnding::Lf).unwrap_err();
    match err {
        lucent_core::LucentError::Unrepresentable { count, line, col, .. } => {
            assert_eq!(count, 1); assert_eq!(line, 1); assert_eq!(col, 7);
        }
        e => panic!("wrong error: {e}"),
    }
    assert!(encoding::encode_text("price €5", "windows-1252", false, LineEnding::Lf).is_ok());
}

#[test]
fn bom_and_eol_round_trip() {
    let bytes = encoding::encode_text("a\nb\nc", "utf-8", true, LineEnding::Crlf).unwrap();
    assert!(bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
    assert_eq!(&bytes[3..], b"a\r\nb\r\nc");
    let d = encoding::decode_bytes(&bytes, "utf-8").unwrap();
    assert!(d.exact);
    let (eol, mixed) = encoding::detect_eol(&d.text);
    assert_eq!(eol, Some(LineEnding::Crlf));
    assert!(!mixed);
}

#[test]
fn mixed_line_endings_detected() {
    let (eol, mixed) = encoding::detect_eol("a\r\nb\nc\rd");
    assert!(mixed);
    assert_eq!(eol, Some(LineEnding::Crlf));
    assert_eq!(encoding::normalize_to_lf("a\r\nb\nc\rd"), "a\nb\nc\nd");
}

#[test]
fn lossy_decode_is_flagged() {
    let d = encoding::decode_bytes(&[b'a', 0x81, b'b'], "windows-1252").unwrap();
    assert!(d.had_errors && !d.exact);
    let d = encoding::decode_bytes(&[0xFF, 0xFE, 0x41], "utf-16le").unwrap();
    assert!(d.had_errors && !d.exact);
}

#[test]
fn range_reads_start_middle_end() {
    let d = tempdir().unwrap();
    let data: Vec<u8> = (0..10_000u32).map(|i| (i % 251) as u8).collect();
    let p = write(d.path(), "data.bin", &data);
    let a = file_engine::read_range(&p, 0, 16).unwrap();
    assert_eq!(a.bytes, data[..16]); assert!(!a.eof); assert_eq!(a.total_size, 10_000);
    let m = file_engine::read_range(&p, 5_000, 32).unwrap();
    assert_eq!(m.bytes, data[5_000..5_032]);
    let e = file_engine::read_range(&p, 9_990, 100).unwrap();
    assert_eq!(e.bytes, data[9_990..]); assert!(e.eof);
}

#[test]
fn out_of_range_and_zero_length_are_safe() {
    let d = tempdir().unwrap();
    let p = write(d.path(), "x.bin", b"abc");
    let r = file_engine::read_range(&p, 999, 16).unwrap();
    assert!(r.bytes.is_empty() && r.eof);
    let r = file_engine::read_range(&p, 0, 0).unwrap();
    assert!(r.bytes.is_empty());
    let r = file_engine::read_range(&p, 1, 2 * 1024 * 1024).unwrap();
    assert_eq!(r.bytes.len(), 2);
}

#[test]
fn empty_and_large_sparse_files() {
    let d = tempdir().unwrap();
    let p = write(d.path(), "empty.bin", b"");
    let insp = file_engine::inspect(&p).unwrap();
    assert_eq!(insp.meta.size, 0);
    assert!(matches!(insp.classification, Classification::Text(_)));

    let big = d.path().join("sparse.bin");
    let f = std::fs::File::create(&big).unwrap();
    f.set_len(80 * 1024 * 1024 + 7).unwrap();
    drop(f);
    let insp = file_engine::inspect(&big).unwrap();
    assert_eq!(insp.meta.size, 80 * 1024 * 1024 + 7);
    assert!(matches!(insp.classification, Classification::Binary { .. }));
    let tail = file_engine::read_range(&big, 80 * 1024 * 1024, 16).unwrap();
    assert_eq!(tail.bytes.len(), 7); assert!(tail.eof);
}

#[test]
fn large_file_policy_gates_full_load() {
    let d = tempdir().unwrap();
    let p = write(d.path(), "big.log", &vec![b'x'; 500]);
    let policy = OpenPolicy { full_edit_max: 100, large_edit_max: 1000 };
    assert!(matches!(file_engine::open_file(&p, policy, false).unwrap(), OpenOutcome::NeedsLargeConfirm { .. }));
    match file_engine::open_file(&p, policy, true).unwrap() {
        OpenOutcome::Text(t) => assert!(t.large),
        _ => panic!(),
    }
    let policy2 = OpenPolicy { full_edit_max: 100, large_edit_max: 400 };
    assert!(matches!(file_engine::open_file(&p, policy2, true).unwrap(), OpenOutcome::PagedText { .. }));
}

#[test]
fn reopen_binary_with_encoding_flags_lossy() {
    let d = tempdir().unwrap();
    let p = write(d.path(), "blob.dat", &[0x81, 0x8D, 0x41, 0x00]);
    let t = file_engine::open_with_encoding(&p, "windows-1252", OpenPolicy::default()).unwrap();
    assert!(!t.exact);
    assert!(t.content.contains('\u{FFFD}'));
}

#[test]
fn save_round_trips_and_reports_metadata() {
    let d = tempdir().unwrap();
    let p = d.path().join("new.txt");
    let req = save::SaveRequest {
        path: &p, text_lf: "line1\nline2", encoding: "utf-16le", bom: true,
        eol: LineEnding::Crlf, expected_mtime_ms: None, expected_size: None, force: false,
    };
    let receipt = save::save(&req).unwrap();
    let bytes = std::fs::read(&p).unwrap();
    assert_eq!(bytes.len() as u64, receipt.bytes_written);
    assert!(bytes.starts_with(&[0xFF, 0xFE]));
    let dec = encoding::decode_bytes(&bytes, "utf-16le").unwrap();
    assert_eq!(dec.text, "line1\r\nline2");
    assert!(dec.exact);
}

#[test]
fn unmodified_content_preserves_original_bytes() {
    let d = tempdir().unwrap();
    let original = encoding::encode_text("a\nb", "utf-8", true, LineEnding::Crlf).unwrap();
    let p = write(d.path(), "rt.txt", &original);
    let t = match file_engine::open_file(&p, OpenPolicy::default(), false).unwrap() {
        OpenOutcome::Text(t) => t, _ => panic!(),
    };
    let req = save::SaveRequest {
        path: &p, text_lf: &t.content, encoding: &t.encoding, bom: t.bom,
        eol: t.line_ending.unwrap(), expected_mtime_ms: t.meta.mtime_ms,
        expected_size: Some(t.meta.size), force: false,
    };
    save::save(&req).unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), original);
}

#[test]
fn conflict_detected_and_force_overrides() {
    let d = tempdir().unwrap();
    let p = write(d.path(), "c.txt", b"original");
    let req = save::SaveRequest {
        path: &p, text_lf: "mine", encoding: "utf-8", bom: false, eol: LineEnding::Lf,
        expected_mtime_ms: Some(1), expected_size: Some(8), force: false,
    };
    assert!(matches!(save::save(&req), Err(lucent_core::LucentError::Conflict { .. })));
    assert_eq!(std::fs::read(&p).unwrap(), b"original");
    let forced = save::SaveRequest { force: true, ..req.clone() };
    save::save(&forced).unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), b"mine");
}

#[test]
fn save_failure_leaves_original_and_no_temp_litter() {
    let d = tempdir().unwrap();
    let dest = d.path().join("target");
    std::fs::create_dir(&dest).unwrap();
    std::fs::write(dest.join("keep.txt"), b"safe").unwrap();
    let req = save::SaveRequest {
        path: &dest, text_lf: "data", encoding: "utf-8", bom: false, eol: LineEnding::Lf,
        expected_mtime_ms: None, expected_size: None, force: false,
    };
    assert!(save::save(&req).is_err());
    assert_eq!(std::fs::read(dest.join("keep.txt")).unwrap(), b"safe");
    let litter: Vec<_> = std::fs::read_dir(d.path()).unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with(".lucent-tmp-")).collect();
    assert!(litter.is_empty(), "temp files must be cleaned up");
}

#[test]
fn readonly_file_refused() {
    let d = tempdir().unwrap();
    let p = write(d.path(), "ro.txt", b"locked");
    let mut perm = std::fs::metadata(&p).unwrap().permissions();
    perm.set_readonly(true);
    std::fs::set_permissions(&p, perm).unwrap();
    let req = save::SaveRequest {
        path: &p, text_lf: "new", encoding: "utf-8", bom: false, eol: LineEnding::Lf,
        expected_mtime_ms: None, expected_size: None, force: true,
    };
    assert!(matches!(save::save(&req), Err(lucent_core::LucentError::ReadOnly(_))));
    assert_eq!(std::fs::read(&p).unwrap(), b"locked");
}

#[test]
fn missing_destination_directory_fails_cleanly() {
    let d = tempdir().unwrap();
    let p = d.path().join("nope").join("file.txt");
    let req = save::SaveRequest {
        path: &p, text_lf: "x", encoding: "utf-8", bom: false, eol: LineEnding::Lf,
        expected_mtime_ms: None, expected_size: None, force: false,
    };
    assert!(save::save(&req).is_err());
    assert!(!p.exists());
}

#[test]
fn search_forward_backward_wrap_and_chunk_boundary() {
    let d = tempdir().unwrap();
    let mut data = vec![b'a'; 1024 * 1024 - 2];
    data.extend_from_slice(b"NEEDLE");
    data.extend_from_slice(&vec![b'b'; 4096]);
    data.extend_from_slice(b"NEEDLE");
    let p = write(d.path(), "s.bin", &data);
    let cancel = AtomicBool::new(false);
    let first = binary::search_bytes(&p, b"NEEDLE", 0, true, false, &cancel).unwrap();
    assert_eq!(first, Some(1024 * 1024 - 2));
    let second = binary::search_bytes(&p, b"NEEDLE", first.unwrap() + 1, true, false, &cancel).unwrap();
    assert_eq!(second, Some(data.len() as u64 - 6));
    let prev = binary::search_bytes(&p, b"NEEDLE", second.unwrap(), false, false, &cancel).unwrap();
    assert_eq!(prev, first);
    let wrapped = binary::search_bytes(&p, b"NEEDLE", 0, true, true, &cancel).unwrap();
    assert_eq!(wrapped, first);
    let back_wrap = binary::search_bytes(&p, b"NEEDLE", 0, false, true, &cancel).unwrap();
    assert_eq!(back_wrap, second);
    assert_eq!(binary::search_bytes(&p, b"ABSENT!", 0, true, true, &cancel).unwrap(), None);
}

#[test]
fn search_cancellation() {
    let d = tempdir().unwrap();
    let p = write(d.path(), "c.bin", &vec![b'x'; 3 * 1024 * 1024]);
    let cancel = AtomicBool::new(true);
    assert!(matches!(binary::search_bytes(&p, b"zz", 0, true, false, &cancel), Err(lucent_core::LucentError::Cancelled)));
}

#[test]
fn recovery_snapshot_lifecycle() {
    let d = tempdir().unwrap();
    let root = d.path().join("recovery");
    let meta = recovery::RecoveryMeta {
        id: "doc-1".into(), name: "untitled.txt".into(), original_path: None,
        encoding: "utf-8".into(), bom: false, line_ending: "lf".into(), saved_at_ms: 0,
    };
    recovery::write_snapshot(&root, meta.clone(), "unsaved work ✨").unwrap();
    let list = recovery::list(&root).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].meta.name, "untitled.txt");
    let (m, content) = recovery::read_snapshot(&root, "doc-1").unwrap();
    assert_eq!(content, "unsaved work ✨");
    assert!(m.saved_at_ms > 0);
    recovery::discard(&root, "doc-1").unwrap();
    assert!(recovery::list(&root).unwrap().is_empty());
}

#[test]
fn recovery_retention_purge_and_bad_ids() {
    let d = tempdir().unwrap();
    let root = d.path().join("recovery");
    let old = recovery::RecoveryMeta {
        id: "old".into(), name: "old".into(), original_path: None,
        encoding: "utf-8".into(), bom: false, line_ending: "lf".into(),
        saved_at_ms: 1000,
    };
    std::fs::create_dir_all(root.join("old")).unwrap();
    std::fs::write(root.join("old").join("meta.json"), serde_json::to_vec(&old).unwrap()).unwrap();
    std::fs::write(root.join("old").join("content.txt"), b"stale").unwrap();
    let n = recovery::purge_older_than(&root, 7).unwrap();
    assert_eq!(n, 1);
    assert!(recovery::list(&root).unwrap().is_empty());
    assert!(recovery::read_snapshot(&root, "../escape").is_err());
}

#[test]
fn malformed_settings_fall_back_to_defaults() {
    let d = tempdir().unwrap();
    let p = write(d.path(), "settings.json", b"{ not valid json !!!");
    let loaded = settings::load(&p);
    assert!(loaded.was_malformed);
    assert_eq!(loaded.settings.theme, "obsidian-glass");
    let missing = settings::load(&d.path().join("absent.json"));
    assert!(missing.was_missing);
}

#[test]
fn settings_validation_clamps_and_repairs() {
    let s = settings::Settings {
        theme: "nope".into(), style: "giant".into(), font_size: 999,
        glass_opacity: 5.0, tab_width: 0, default_encoding: "klingon".into(),
        full_edit_max_mb: 0, large_edit_max_mb: 0, ..Default::default()
    }.validated();
    assert_eq!(s.theme, "obsidian-glass");
    assert_eq!(s.style, "balanced");
    assert_eq!(s.font_size, 32);
    assert!(s.glass_opacity <= 1.0);
    assert_eq!(s.tab_width, 1);
    assert_eq!(s.default_encoding, "utf-8");
    assert!(s.large_edit_max_mb >= s.full_edit_max_mb);
}

#[test]
fn settings_and_session_round_trip() {
    let d = tempdir().unwrap();
    let p = d.path().join("settings.json");
    let s = settings::Settings {
        theme: "nord".into(),
        style: "compact".into(),
        ..settings::Settings::default()
    };
    settings::store(&p, &s).unwrap();
    let loaded = settings::load(&p);
    assert!(!loaded.was_malformed);
    assert_eq!(loaded.settings.theme, "nord");

    let sp = d.path().join("session.json");
    let sess = session::Session { paths: vec!["/a.txt".into()], active: Some("/a.txt".into()), workspace: None };
    session::store(&sp, &sess).unwrap();
    let back = session::load(&sp);
    assert_eq!(back.paths, vec!["/a.txt"]);
    assert!(session::load(&d.path().join("none.json")).paths.is_empty());
}
