//! Multipart parsing and field validation for transcription requests.

use axum::extract::multipart::{Field, Multipart, MultipartError, MultipartRejection};
use axum::http::StatusCode;

use super::error::ApiError;

const MAX_LANGUAGE_CHARS: usize = 64;
const MAX_PROMPT_CHARS: usize = 4096;

/// Requested response serialization format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseFormat {
    Json,
    Text,
}

/// Validated fields of a transcription request.
pub struct TranscribeForm {
    pub audio: Vec<u8>,
    pub language: Option<String>,
    pub prompt: Option<String>,
    pub response_format: ResponseFormat,
}

/// Parses a multipart form into a validated transcription request.
pub async fn parse_form(
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<TranscribeForm, ApiError> {
    let mut multipart = multipart.map_err(rejection_error)?;
    let mut audio = None;
    let mut language = None;
    let mut prompt = None;
    let mut response_format = ResponseFormat::Json;
    while let Some(mut field) = multipart.next_field().await.map_err(multipart_error)? {
        let name = field.name().unwrap_or_default().to_string();
        match name.as_str() {
            "file" => audio = Some(read_bytes(&mut field).await?),
            "language" => language = Some(read_text(&mut field).await?),
            "prompt" => prompt = Some(read_text(&mut field).await?),
            "response_format" => response_format = parse_format(&read_text(&mut field).await?)?,
            _ => drain(&mut field).await?,
        }
    }
    let audio = audio.ok_or_else(|| ApiError::bad_request("missing required field 'file'"))?;
    let language = validate_optional(language, "language", MAX_LANGUAGE_CHARS)?;
    let prompt = validate_optional(prompt, "prompt", MAX_PROMPT_CHARS)?;
    Ok(TranscribeForm {
        audio,
        language,
        prompt,
        response_format,
    })
}

async fn read_bytes(field: &mut Field<'_>) -> Result<Vec<u8>, ApiError> {
    let mut data = Vec::new();
    while let Some(chunk) = field.chunk().await.map_err(multipart_error)? {
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}

async fn read_text(field: &mut Field<'_>) -> Result<String, ApiError> {
    let data = read_bytes(field).await?;
    String::from_utf8(data).map_err(|_| ApiError::bad_request("form field must be valid UTF-8"))
}

async fn drain(field: &mut Field<'_>) -> Result<(), ApiError> {
    while field.chunk().await.map_err(multipart_error)?.is_some() {}
    Ok(())
}

fn parse_format(value: &str) -> Result<ResponseFormat, ApiError> {
    match value.trim() {
        "json" => Ok(ResponseFormat::Json),
        "text" => Ok(ResponseFormat::Text),
        other => Err(ApiError::bad_request(format!(
            "unsupported response_format {other:?}; expected \"json\" or \"text\""
        ))),
    }
}

fn validate_optional(
    value: Option<String>,
    name: &str,
    max_chars: usize,
) -> Result<Option<String>, ApiError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.chars().count() > max_chars {
        return Err(ApiError::bad_request(format!(
            "{name} must be at most {max_chars} characters"
        )));
    }
    Ok((!trimmed.is_empty()).then(|| trimmed.to_string()))
}

fn rejection_error(rejection: MultipartRejection) -> ApiError {
    if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
        return ApiError::payload_too_large("request body exceeds size limit");
    }
    ApiError::bad_request("invalid multipart request")
}

fn multipart_error(error: MultipartError) -> ApiError {
    match error.status() {
        StatusCode::PAYLOAD_TOO_LARGE => {
            ApiError::payload_too_large("request body exceeds size limit")
        }
        StatusCode::BAD_REQUEST => ApiError::bad_request("invalid multipart body"),
        _ => ApiError::internal("failed to read multipart body"),
    }
}
