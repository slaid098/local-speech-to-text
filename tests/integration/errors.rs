use std::time::{Duration, Instant};

use axum::http::StatusCode;
use tower::ServiceExt;

use crate::support::{
    Stub, app, app_with_limits, assert_error, multipart_request, raw_request, text, wav_part,
    wav_pcm16_mono,
};

const URI: &str = "/v1/audio/transcriptions";

fn small_wav() -> Vec<u8> {
    wav_pcm16_mono(16_000, &[500; 1600])
}

#[tokio::test]
async fn missing_file_returns_400_json_error() {
    let stub = Stub::ok("unused");
    let app = app(&stub);
    let parts = [text("language", "ru"), text("model", "whisper")];
    let response = app.oneshot(multipart_request(URI, &parts)).await.unwrap();
    let body = assert_error(response, StatusCode::BAD_REQUEST).await;
    assert_eq!(body["error"]["type"], "invalid_request_error");
    assert!(body["error"]["message"].as_str().unwrap().contains("file"));
}

#[tokio::test]
async fn malformed_multipart_returns_400() {
    let stub = Stub::ok("unused");
    let app = app(&stub);
    let request = raw_request(
        URI,
        "multipart/form-data; boundary=abc",
        b"not a valid multipart payload",
    );
    let response = app.oneshot(request).await.unwrap();
    assert_error(response, StatusCode::BAD_REQUEST).await;
}

#[tokio::test]
async fn non_wav_file_returns_400() {
    let stub = Stub::ok("unused");
    let app = app(&stub);
    let request = multipart_request(URI, &[wav_part(b"not a wav".to_vec())]);
    let response = app.oneshot(request).await.unwrap();
    assert_error(response, StatusCode::BAD_REQUEST).await;
    assert!(stub.calls().is_empty());
}

#[tokio::test]
async fn unsupported_response_format_returns_400() {
    let stub = Stub::ok("unused");
    let app = app(&stub);
    let parts = [wav_part(small_wav()), text("response_format", "xml")];
    let response = app.oneshot(multipart_request(URI, &parts)).await.unwrap();
    assert_error(response, StatusCode::BAD_REQUEST).await;
    assert!(stub.calls().is_empty());
}

#[tokio::test]
async fn too_long_language_returns_400() {
    let stub = Stub::ok("unused");
    let app = app(&stub);
    let language = "x".repeat(65);
    let parts = [wav_part(small_wav()), text("language", &language)];
    let response = app.oneshot(multipart_request(URI, &parts)).await.unwrap();
    assert_error(response, StatusCode::BAD_REQUEST).await;
    assert!(stub.calls().is_empty());
}

#[tokio::test]
async fn too_long_prompt_returns_400() {
    let stub = Stub::ok("unused");
    let app = app(&stub);
    let prompt = "a".repeat(4097);
    let parts = [wav_part(small_wav()), text("prompt", &prompt)];
    let response = app.oneshot(multipart_request(URI, &parts)).await.unwrap();
    assert_error(response, StatusCode::BAD_REQUEST).await;
    assert!(stub.calls().is_empty());
}

#[tokio::test]
async fn unsupported_language_engine_error_returns_400() {
    let stub = Stub::unsupported();
    let app = app(&stub);
    let parts = [wav_part(small_wav()), text("language", "de")];
    let response = app.oneshot(multipart_request(URI, &parts)).await.unwrap();
    let body = assert_error(response, StatusCode::BAD_REQUEST).await;
    assert_eq!(body["error"]["type"], "invalid_request_error");
    assert_eq!(stub.calls().len(), 1);
}

#[tokio::test]
async fn engine_failure_returns_500() {
    let stub = Stub::failure();
    let app = app(&stub);
    let parts = [wav_part(small_wav()), text("language", "ru")];
    let response = app.oneshot(multipart_request(URI, &parts)).await.unwrap();
    let body = assert_error(response, StatusCode::INTERNAL_SERVER_ERROR).await;
    assert_eq!(body["error"]["type"], "server_error");
}

#[tokio::test]
async fn extreme_sample_rate_returns_400_fast() {
    let stub = Stub::ok("unused");
    let app = app(&stub);
    let wav = wav_pcm16_mono(1, &vec![0; 32_000]);
    let started = Instant::now();
    let request = multipart_request(URI, &[wav_part(wav)]);
    let response = app.oneshot(request).await.unwrap();
    let body = assert_error(response, StatusCode::BAD_REQUEST).await;
    assert_eq!(body["error"]["type"], "invalid_request_error");
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(stub.calls().is_empty());
}

#[tokio::test]
async fn too_long_audio_returns_400_fast() {
    let stub = Stub::ok("unused");
    let app = app(&stub);
    let wav = wav_pcm16_mono(8_000, &vec![0; 8_000 * 601]);
    let started = Instant::now();
    let request = multipart_request(URI, &[wav_part(wav)]);
    let response = app.oneshot(request).await.unwrap();
    let body = assert_error(response, StatusCode::BAD_REQUEST).await;
    assert_eq!(body["error"]["type"], "invalid_request_error");
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(stub.calls().is_empty());
}

#[tokio::test]
async fn body_over_limit_returns_413() {
    let stub = Stub::ok("unused");
    let app = app_with_limits(&stub, 1024, 2);
    let parts = [wav_part(small_wav())];
    let response = app.oneshot(multipart_request(URI, &parts)).await.unwrap();
    let body = assert_error(response, StatusCode::PAYLOAD_TOO_LARGE).await;
    assert_eq!(body["error"]["type"], "invalid_request_error");
    assert!(stub.calls().is_empty());
}
