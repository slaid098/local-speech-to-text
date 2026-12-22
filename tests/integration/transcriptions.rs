use std::time::Duration;

use axum::http::{StatusCode, header};
use local_speech_to_text::api::DEFAULT_MAX_BODY_BYTES;
use serde_json::json;
use tokio::time::timeout;
use tower::ServiceExt;

use crate::support::{
    Stub, app, app_with_limits, body_bytes, body_json, multipart_request,
    multipart_request_no_auth, openchamber_parts, text, wav_part, wav_pcm16_mono,
};

const URI: &str = "/v1/audio/transcriptions";

#[tokio::test]
async fn openchamber_request_returns_json_and_passes_fields() {
    let stub = Stub::ok("hello world");
    let app = app(&stub);
    let wav = wav_pcm16_mono(16_000, &[1000; 1600]);
    let request = multipart_request(URI, &openchamber_parts(wav));
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert_eq!(body_json(response).await, json!({"text": "hello world"}));
    let calls = stub.calls();
    assert_eq!(calls.len(), 1);
    assert!(!calls[0].audio.is_empty());
    assert_eq!(calls[0].language.as_deref(), Some("ru"));
    assert_eq!(calls[0].prompt.as_deref(), Some("OpenChamber, Kubernetes"));
}

#[tokio::test]
async fn response_format_text_returns_raw_text() {
    let stub = Stub::ok("привет, мир");
    let app = app(&stub);
    let wav = wav_pcm16_mono(16_000, &[500; 1600]);
    let parts = vec![
        wav_part(wav),
        text("model", "whisper"),
        text("response_format", "text"),
    ];
    let response = app.oneshot(multipart_request(URI, &parts)).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE).unwrap(),
        "text/plain; charset=utf-8"
    );
    let bytes = body_bytes(response).await;
    assert_eq!(String::from_utf8(bytes).unwrap(), "привет, мир");
}

#[tokio::test]
async fn request_without_authorization_succeeds() {
    let stub = Stub::ok("ok");
    let app = app(&stub);
    let wav = wav_pcm16_mono(16_000, &[500; 1600]);
    let request = multipart_request_no_auth(URI, &[wav_part(wav)]);
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await, json!({"text": "ok"}));
}

#[tokio::test]
async fn empty_wav_returns_empty_text_without_engine() {
    let stub = Stub::ok("should not be called");
    let app = app(&stub);
    let wav = wav_pcm16_mono(16_000, &[]);
    let request = multipart_request(URI, &[wav_part(wav)]);
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await, json!({"text": ""}));
    assert!(stub.calls().is_empty());
}

#[tokio::test]
async fn accepts_120_second_wav_with_default_limit() {
    let stub = Stub::ok("");
    let app = app(&stub);
    let wav = wav_pcm16_mono(16_000, &vec![0; 16_000 * 120]);
    assert!(wav.len() > 3_800_000);
    let request = multipart_request(URI, &[wav_part(wav)]);
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let calls = stub.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].audio.len(), 16_000 * 120);
}

#[tokio::test]
async fn empty_and_broken_wav_do_not_wait_for_semaphore() {
    let stub = Stub::ok("unused");
    let app = app_with_limits(&stub, DEFAULT_MAX_BODY_BYTES, 0);
    let empty_wav = wav_pcm16_mono(16_000, &[]);
    let request = multipart_request(URI, &[wav_part(empty_wav)]);
    let response = timeout(Duration::from_secs(1), app.clone().oneshot(request))
        .await
        .expect("empty WAV must not wait for a permit")
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await, json!({"text": ""}));
    let broken = multipart_request(URI, &[wav_part(b"not a wav".to_vec())]);
    let response = timeout(Duration::from_secs(1), app.oneshot(broken))
        .await
        .expect("broken WAV must not wait for a permit")
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert!(stub.calls().is_empty());
}

#[tokio::test]
async fn empty_language_and_blank_prompt_are_omitted() {
    let stub = Stub::ok("ok");
    let app = app(&stub);
    let wav = wav_pcm16_mono(16_000, &[500; 1600]);
    let parts = vec![
        wav_part(wav),
        text("language", "  "),
        text("prompt", "   "),
        text("model", "anything"),
        text("unknown_field", "ignored"),
    ];
    let response = app.oneshot(multipart_request(URI, &parts)).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let calls = stub.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].language, None);
    assert_eq!(calls[0].prompt, None);
}
