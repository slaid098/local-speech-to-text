use std::cell::RefCell;
use std::io::Write;

use flate2::Compression;
use flate2::write::GzEncoder;
use local_speech_to_text::models::{
    ModelsError, ensure_models_with, gunzip_bytes, install_with, model_paths, url_for,
};
use tempfile::tempdir;

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data).expect("write gzip data");
    encoder.finish().expect("finish gzip data")
}

#[test]
fn model_paths_and_url() {
    let dir = std::path::Path::new("/tmp/models");
    let paths = model_paths(dir, "en-ru-uk");
    assert_eq!(paths.asr, dir.join("en-ru-uk.tzf"));
    assert_eq!(paths.vad, dir.join("silero_vad.onnx"));
    assert_eq!(
        url_for("silero_vad.onnx.gz"),
        "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/silero_vad.onnx.gz"
    );
}

#[test]
fn gunzip_roundtrip_and_invalid_input() {
    let data = b"model bytes";
    let restored = gunzip_bytes(&gzip(data)).expect("gunzip");
    assert_eq!(restored, data);
    let error = gunzip_bytes(b"not a gzip stream").expect_err("invalid gzip must fail");
    assert!(matches!(error, ModelsError::Decompress(_)));
}

#[test]
fn install_with_downloads_both_missing_files() {
    let dir = tempdir().expect("tempdir");
    let asked = RefCell::new(Vec::new());
    let paths = install_with(dir.path(), "en-ru-uk", |file| {
        asked.borrow_mut().push(file.to_string());
        let payload = match file {
            "en-ru-uk.tzf.gz" => b"asr".to_vec(),
            "silero_vad.onnx.gz" => b"vad".to_vec(),
            other => return Err(ModelsError::Download(other.to_string())),
        };
        Ok(gzip(&payload))
    })
    .expect("install");
    assert_eq!(
        asked.borrow().as_slice(),
        ["en-ru-uk.tzf.gz", "silero_vad.onnx.gz"]
    );
    assert_eq!(std::fs::read(&paths.asr).expect("asr"), b"asr");
    assert_eq!(std::fs::read(&paths.vad).expect("vad"), b"vad");
    assert!(!dir.path().join("en-ru-uk.tzf.part").exists());
    assert!(!dir.path().join("silero_vad.onnx.part").exists());
}

#[test]
fn install_with_skips_existing_files() {
    let dir = tempdir().expect("tempdir");
    let paths = model_paths(dir.path(), "en-ru-uk");
    std::fs::write(&paths.asr, b"existing").expect("seed asr");
    let mut calls = 0;
    install_with(dir.path(), "en-ru-uk", |file| {
        calls += 1;
        assert_eq!(file, "silero_vad.onnx.gz");
        Ok(gzip(b"vad"))
    })
    .expect("install one");
    assert_eq!(calls, 1);
    assert_eq!(std::fs::read(&paths.asr).expect("asr"), b"existing");
    assert_eq!(std::fs::read(&paths.vad).expect("vad"), b"vad");
    let mut second_calls = 0;
    install_with(dir.path(), "en-ru-uk", |_| {
        second_calls += 1;
        Ok(Vec::new())
    })
    .expect("install none");
    assert_eq!(second_calls, 0);
}

#[test]
fn install_with_fetch_error_leaves_no_part_files() {
    let dir = tempdir().expect("tempdir");
    let result = install_with(dir.path(), "en-ru-uk", |_| {
        Err(ModelsError::Download("offline".to_string()))
    });
    assert!(matches!(result, Err(ModelsError::Download(_))));
    assert!(!dir.path().join("en-ru-uk.tzf.part").exists());
    assert!(!dir.path().join("en-ru-uk.tzf").exists());
}

#[test]
fn install_with_invalid_gzip_returns_error() {
    let dir = tempdir().expect("tempdir");
    let result = install_with(dir.path(), "en-ru-uk", |_| Ok(b"garbage".to_vec()));
    assert!(matches!(result, Err(ModelsError::Decompress(_))));
    assert!(!dir.path().join("en-ru-uk.tzf.part").exists());
    assert!(!dir.path().join("en-ru-uk.tzf").exists());
    assert!(!dir.path().join("silero_vad.onnx").exists());
}

#[test]
fn ensure_models_skips_installer_when_both_files_exist() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = model_paths(dir.path(), "en-ru-uk");
    std::fs::write(&paths.asr, b"asr").expect("write asr");
    std::fs::write(&paths.vad, b"vad").expect("write vad");
    let mut called = false;
    let installed = ensure_models_with(&paths, dir.path(), "en-ru-uk", |_, _| {
        called = true;
        Ok(paths.clone())
    })
    .expect("ensure");
    assert!(!installed);
    assert!(!called);
}

#[test]
fn ensure_models_calls_installer_when_one_file_is_missing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = model_paths(dir.path(), "fr-de");
    std::fs::write(&paths.asr, b"asr").expect("write asr");
    let mut calls = 0;
    let installed = ensure_models_with(&paths, dir.path(), "fr-de", |models_dir, pack| {
        calls += 1;
        assert_eq!(models_dir, dir.path());
        assert_eq!(pack, "fr-de");
        install_with(models_dir, pack, |file| {
            assert_eq!(file, "silero_vad.onnx.gz");
            Ok(gzip(b"vad"))
        })
    })
    .expect("ensure");
    assert!(installed);
    assert_eq!(calls, 1);
    assert!(paths.vad.exists());
}

#[test]
fn ensure_models_propagates_installer_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = model_paths(dir.path(), "en-ru-uk");
    let error = ensure_models_with(&paths, dir.path(), "en-ru-uk", |_, _| {
        Err(ModelsError::Download("offline".to_string()))
    })
    .expect_err("install failure");
    assert!(matches!(error, ModelsError::Download(_)));
}
