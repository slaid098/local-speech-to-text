use std::sync::atomic::Ordering;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use tower::ServiceExt;

use crate::support::{Stub, app_with_limits, multipart_request, wav_part, wav_pcm16_mono};
use local_speech_to_text::api::DEFAULT_MAX_BODY_BYTES;

const URI: &str = "/v1/audio/transcriptions";

#[tokio::test]
async fn limits_concurrent_transcriptions_to_max_concurrent() {
    let stub = Stub::ok("ok");
    stub.set_delay(Duration::from_millis(150));
    let app = app_with_limits(&stub, DEFAULT_MAX_BODY_BYTES, 2);
    let wav = wav_pcm16_mono(16_000, &[100; 1600]);
    let mut handles = Vec::new();
    for _ in 0..4 {
        let app = app.clone();
        let request = multipart_request(URI, &[wav_part(wav.clone())]);
        handles.push(tokio::spawn(send(app, request)));
    }
    for handle in handles {
        assert_eq!(handle.await.unwrap(), StatusCode::OK);
    }
    assert_eq!(stub.calls().len(), 4);
    let max_active = stub.max_active.load(Ordering::SeqCst);
    assert_eq!(max_active, 2);
}

async fn send(app: Router, request: Request<Body>) -> StatusCode {
    app.oneshot(request).await.unwrap().status()
}
