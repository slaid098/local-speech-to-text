use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use axum::response::Response;
use http_body_util::BodyExt;
use local_speech_to_text::api::{ApiState, DEFAULT_MAX_BODY_BYTES, router};
use local_speech_to_text::engine::{EngineError, TranscribeRequest, Transcriber};
use serde_json::{Value, json};
use tokio::sync::Semaphore;

const BOUNDARY: &str = "----tinyasr-test-boundary";

pub enum Outcome {
    Text(String),
    Unsupported,
    Failure,
}

pub struct Stub {
    pub calls: Mutex<Vec<TranscribeRequest>>,
    outcome: Mutex<Outcome>,
    delay: Mutex<Duration>,
    active: AtomicUsize,
    pub max_active: AtomicUsize,
}

impl Stub {
    fn new(outcome: Outcome) -> Arc<Self> {
        Arc::new(Self {
            calls: Mutex::new(Vec::new()),
            outcome: Mutex::new(outcome),
            delay: Mutex::new(Duration::ZERO),
            active: AtomicUsize::new(0),
            max_active: AtomicUsize::new(0),
        })
    }

    pub fn ok(text: &str) -> Arc<Self> {
        Self::new(Outcome::Text(text.to_string()))
    }

    pub fn unsupported() -> Arc<Self> {
        Self::new(Outcome::Unsupported)
    }

    pub fn failure() -> Arc<Self> {
        Self::new(Outcome::Failure)
    }

    pub fn set_delay(&self, delay: Duration) {
        *self.delay.lock().unwrap() = delay;
    }

    pub fn calls(&self) -> Vec<TranscribeRequest> {
        self.calls.lock().unwrap().clone()
    }
}

impl Transcriber for Stub {
    fn transcribe(&self, request: TranscribeRequest) -> Result<String, EngineError> {
        let active = self.active.fetch_add(1, Ordering::SeqCst) + 1;
        self.max_active.fetch_max(active, Ordering::SeqCst);
        self.calls.lock().unwrap().push(request.clone());
        let delay = *self.delay.lock().unwrap();
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
        self.active.fetch_sub(1, Ordering::SeqCst);
        let outcome = self.outcome.lock().unwrap();
        match &*outcome {
            Outcome::Text(text) => Ok(text.clone()),
            Outcome::Unsupported => Err(EngineError::UnsupportedLanguage {
                requested: request.language.unwrap_or_default(),
                available: vec!["en".to_string(), "ru".to_string(), "uk".to_string()],
            }),
            Outcome::Failure => Err(EngineError::Recognition("synthetic failure".to_string())),
        }
    }
}

pub fn app(stub: &Arc<Stub>) -> Router {
    app_with_limits(stub, DEFAULT_MAX_BODY_BYTES, 2)
}

pub fn app_with_limits(stub: &Arc<Stub>, max_body_bytes: usize, max_concurrent: usize) -> Router {
    let state = ApiState {
        transcriber: stub.clone(),
        semaphore: Arc::new(Semaphore::new(max_concurrent)),
        model_id: "tinyasr-en-ru-uk".to_string(),
        languages: vec!["en".to_string(), "ru".to_string(), "uk".to_string()],
        default_language: "ru".to_string(),
        max_body_bytes,
    };
    router(state)
}

pub enum Part {
    Text {
        name: String,
        value: String,
    },
    File {
        name: String,
        filename: String,
        content_type: String,
        bytes: Vec<u8>,
    },
}

pub fn text(name: &str, value: &str) -> Part {
    Part::Text {
        name: name.to_string(),
        value: value.to_string(),
    }
}

pub fn wav_part(bytes: Vec<u8>) -> Part {
    Part::File {
        name: "file".to_string(),
        filename: "audio.wav".to_string(),
        content_type: "audio/wav".to_string(),
        bytes,
    }
}

pub fn openchamber_parts(wav: Vec<u8>) -> Vec<Part> {
    vec![
        wav_part(wav),
        text("model", "whisper"),
        text("response_format", "json"),
        text("language", "ru"),
        text("prompt", "OpenChamber, Kubernetes"),
    ]
}

pub fn multipart_request(uri: &str, parts: &[Part]) -> Request<Body> {
    build_request(uri, parts, Some("Bearer not-required"))
}

pub fn multipart_request_no_auth(uri: &str, parts: &[Part]) -> Request<Body> {
    build_request(uri, parts, None)
}

pub fn raw_request(uri: &str, content_type: &str, body: &[u8]) -> Request<Body> {
    Request::builder()
        .method(Method::POST)
        .uri(uri)
        .header(header::CONTENT_TYPE, content_type)
        .body(Body::from(body.to_vec()))
        .unwrap()
}

fn build_request(uri: &str, parts: &[Part], auth: Option<&str>) -> Request<Body> {
    let body = encode_multipart(parts);
    let mut builder = Request::builder().method(Method::POST).uri(uri).header(
        header::CONTENT_TYPE,
        format!("multipart/form-data; boundary={BOUNDARY}"),
    );
    if let Some(value) = auth {
        builder = builder.header(header::AUTHORIZATION, value);
    }
    builder.body(Body::from(body)).unwrap()
}

fn encode_multipart(parts: &[Part]) -> Vec<u8> {
    let mut body = Vec::new();
    for part in parts {
        body.extend_from_slice(format!("--{BOUNDARY}\r\n").as_bytes());
        push_part(&mut body, part);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{BOUNDARY}--\r\n").as_bytes());
    body
}

fn push_part(body: &mut Vec<u8>, part: &Part) {
    match part {
        Part::Text { name, value } => {
            let disposition = format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n");
            body.extend_from_slice(disposition.as_bytes());
            body.extend_from_slice(value.as_bytes());
        }
        Part::File {
            name,
            filename,
            content_type,
            bytes,
        } => {
            let disposition = format!(
                "Content-Disposition: form-data; name=\"{name}\"; filename=\"{filename}\"\r\n"
            );
            body.extend_from_slice(disposition.as_bytes());
            body.extend_from_slice(format!("Content-Type: {content_type}\r\n\r\n").as_bytes());
            body.extend_from_slice(bytes);
        }
    }
}

pub fn wav_pcm16_mono(sample_rate: u32, samples: &[i16]) -> Vec<u8> {
    let data: Vec<u8> = samples
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect();
    let data_len = data.len() as u32;
    let mut bytes = Vec::with_capacity(44 + data.len());
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    bytes.extend_from_slice(&data);
    bytes
}

pub async fn body_bytes(response: Response) -> Vec<u8> {
    response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec()
}

pub async fn body_json(response: Response) -> Value {
    serde_json::from_slice(&body_bytes(response).await).unwrap()
}

pub async fn assert_error(response: Response, expected: StatusCode) -> Value {
    assert_eq!(response.status(), expected);
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    let body = body_json(response).await;
    assert_eq!(body["error"]["param"], json!(null));
    assert_eq!(body["error"]["code"], json!(null));
    assert!(body["error"]["message"].is_string());
    assert!(body["error"]["type"].is_string());
    body
}
