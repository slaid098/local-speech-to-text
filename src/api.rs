//! OpenAI-compatible HTTP API for transcription and health checks.

mod error;
mod parse;

use std::sync::Arc;
use std::time::Instant;

use axum::extract::multipart::MultipartRejection;
use axum::extract::{DefaultBodyLimit, Multipart, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Serialize;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::task;

use crate::audio;
use crate::engine::{EngineError, TranscribeRequest, Transcriber};
use error::ApiError;
use parse::{ResponseFormat, TranscribeForm};

/// Default maximum request body size (64 MiB).
pub const DEFAULT_MAX_BODY_BYTES: usize = 64 * 1024 * 1024;

/// Shared state of the HTTP API.
#[derive(Clone)]
pub struct ApiState {
    pub transcriber: Arc<dyn Transcriber>,
    pub semaphore: Arc<Semaphore>,
    pub model_id: String,
    pub languages: Vec<String>,
    pub default_language: String,
    pub max_body_bytes: usize,
}

/// Builds the router with all API routes and the configured body limit.
pub fn router(state: ApiState) -> Router {
    let limit = state.max_body_bytes;
    Router::new()
        .route("/v1/audio/transcriptions", post(transcriptions))
        .route("/v1/models", get(list_models))
        .route("/health", get(health))
        .layer(DefaultBodyLimit::max(limit))
        .with_state(state)
}

#[derive(Debug, Clone, Default)]
struct Meta {
    language: Option<String>,
    audio_secs: f64,
}

struct Failure {
    error: ApiError,
    meta: Meta,
}

struct Success {
    text: String,
    format: ResponseFormat,
    meta: Meta,
}

#[derive(Serialize)]
struct TextResponse {
    text: String,
}

impl IntoResponse for Success {
    fn into_response(self) -> Response {
        match self.format {
            ResponseFormat::Json => Json(TextResponse { text: self.text }).into_response(),
            ResponseFormat::Text => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
                self.text,
            )
                .into_response(),
        }
    }
}

async fn transcriptions(
    State(state): State<ApiState>,
    multipart: Result<Multipart, MultipartRejection>,
) -> Response {
    let started = Instant::now();
    match run_transcription(&state, multipart).await {
        Ok(success) => {
            log_request(&success.meta, started, StatusCode::OK);
            success.into_response()
        }
        Err(failure) => {
            log_request(&failure.meta, started, failure.error.status());
            failure.error.into_response()
        }
    }
}

async fn run_transcription(
    state: &ApiState,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<Success, Failure> {
    let form = parse::parse_form(multipart)
        .await
        .map_err(|error| Failure {
            error,
            meta: Meta::default(),
        })?;
    let TranscribeForm {
        audio: audio_bytes,
        language,
        prompt,
        response_format: format,
    } = form;
    let meta = Meta {
        language: language.clone(),
        audio_secs: 0.0,
    };
    let permit = acquire_permit(state, &meta).await?;
    let (samples, permit) = decode_audio(audio_bytes, permit, &meta).await?;
    let meta = Meta {
        language: language.clone(),
        audio_secs: samples.len() as f64 / f64::from(audio::TARGET_SAMPLE_RATE),
    };
    if samples.is_empty() {
        drop(permit);
        return Ok(Success {
            text: String::new(),
            format,
            meta,
        });
    }
    let text = transcribe(state, language, prompt, samples, permit, &meta).await?;
    Ok(Success { text, format, meta })
}

async fn acquire_permit(state: &ApiState, meta: &Meta) -> Result<OwnedSemaphorePermit, Failure> {
    state
        .semaphore
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| Failure {
            error: ApiError::internal("transcription queue unavailable"),
            meta: meta.clone(),
        })
}

async fn decode_audio(
    audio: Vec<u8>,
    permit: OwnedSemaphorePermit,
    meta: &Meta,
) -> Result<(Vec<f32>, OwnedSemaphorePermit), Failure> {
    let joined = task::spawn_blocking(move || {
        let result = audio::decode_wav(&audio);
        (result, permit)
    })
    .await;
    let (result, permit) = joined.map_err(|error| {
        tracing::error!(error = %error, "audio decoding task failed");
        task_failure("audio decoding failed".to_string(), meta)
    })?;
    let samples = result.map_err(|error| Failure {
        error: ApiError::bad_request(format!("invalid WAV file: {error}")),
        meta: meta.clone(),
    })?;
    Ok((samples, permit))
}

async fn transcribe(
    state: &ApiState,
    language: Option<String>,
    prompt: Option<String>,
    samples: Vec<f32>,
    permit: OwnedSemaphorePermit,
    meta: &Meta,
) -> Result<String, Failure> {
    let transcriber = state.transcriber.clone();
    let request = TranscribeRequest {
        audio: samples,
        language,
        prompt,
    };
    let joined = task::spawn_blocking(move || {
        let _permit = permit;
        transcriber.transcribe(request)
    })
    .await;
    match joined {
        Ok(Ok(text)) => Ok(text),
        Ok(Err(error)) => Err(engine_failure(error, meta)),
        Err(error) => Err(task_failure(error.to_string(), meta)),
    }
}

fn engine_failure(error: EngineError, meta: &Meta) -> Failure {
    if matches!(error, EngineError::UnsupportedLanguage { .. }) {
        return Failure {
            error: ApiError::bad_request(error.to_string()),
            meta: meta.clone(),
        };
    }
    tracing::error!(error = %error, "transcription failed");
    task_failure("transcription failed".to_string(), meta)
}

fn task_failure(message: String, meta: &Meta) -> Failure {
    Failure {
        error: ApiError::internal(message),
        meta: meta.clone(),
    }
}

fn log_request(meta: &Meta, started: Instant, status: StatusCode) {
    tracing::info!(
        language = meta.language.as_deref().unwrap_or("default"),
        audio_secs = meta.audio_secs,
        elapsed_ms = started.elapsed().as_millis() as u64,
        status = status.as_u16(),
        "transcription request"
    );
}

#[derive(Serialize)]
struct ModelList {
    object: &'static str,
    data: Vec<ModelInfo>,
}

#[derive(Serialize)]
struct ModelInfo {
    id: String,
    object: &'static str,
    owned_by: &'static str,
}

async fn list_models(State(state): State<ApiState>) -> Json<ModelList> {
    Json(ModelList {
        object: "list",
        data: vec![ModelInfo {
            id: state.model_id,
            object: "model",
            owned_by: "tinyasr",
        }],
    })
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    model: String,
    languages: Vec<String>,
}

async fn health(State(state): State<ApiState>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        model: state.model_id,
        languages: state.languages,
    })
}
