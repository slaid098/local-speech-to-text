//! TinyASR engine wrapper and text helpers.

use tinyasr::{DEFAULT_BEAM, Models, Transcription, Word};

use crate::models::ModelPaths;

const MAX_PROMPT_PHRASES: usize = 64;
const MAX_PHRASE_CHARS: usize = 64;

/// Request passed to a [`Transcriber`].
#[derive(Debug, Clone, Default)]
pub struct TranscribeRequest {
    pub audio: Vec<f32>,
    pub language: Option<String>,
    pub prompt: Option<String>,
}

/// Synchronous speech transcription.
pub trait Transcriber: Send + Sync {
    fn transcribe(&self, request: TranscribeRequest) -> Result<String, EngineError>;
}

/// Errors returned by the transcription engine.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("failed to load tinyasr models: {0}")]
    ModelLoad(String),
    #[error("unsupported language {requested:?}; available: {available:?}")]
    UnsupportedLanguage {
        requested: String,
        available: Vec<String>,
    },
    #[error("model pack contains no supported languages")]
    NoLanguages,
    #[error("speech recognition failed: {0}")]
    Recognition(String),
}

/// Loaded TinyASR models shared across transcription calls.
pub struct TinyAsrEngine {
    models: Models,
    pack: String,
    default_language: String,
}

impl TinyAsrEngine {
    /// Loads model files and configures the worker thread count.
    pub fn load(
        paths: &ModelPaths,
        pack: &str,
        default_language: Option<&str>,
        threads: usize,
    ) -> Result<Self, EngineError> {
        let mut models = Models::load_file(&paths.asr, &paths.vad)
            .map_err(|error| EngineError::ModelLoad(error.to_string()))?;
        models.set_threads(threads.max(1));
        let available = lowercase_languages(&models);
        let default_language = select_language(default_language, &available)?;
        Ok(Self {
            models,
            pack: pack.to_string(),
            default_language,
        })
    }

    /// Returns the pack languages in lowercase.
    pub fn languages(&self) -> Vec<String> {
        lowercase_languages(&self.models)
    }

    /// Returns the identifier for this model pack.
    pub fn model_id(&self) -> String {
        format!("tinyasr-{}", self.pack)
    }

    /// Returns the normalized default language.
    pub fn default_language(&self) -> &str {
        &self.default_language
    }
}

impl Transcriber for TinyAsrEngine {
    fn transcribe(&self, request: TranscribeRequest) -> Result<String, EngineError> {
        let available = self.languages();
        let language = normalize_language(
            request.language.as_deref(),
            &self.default_language,
            &available,
        )?;
        let mut transcription =
            Transcription::new(&self.models, &[language.as_str()], DEFAULT_BEAM);
        apply_prompt(&mut transcription, request.prompt.as_deref());
        transcription.push(&request.audio);
        transcription.finish();
        let words = collect_words(&mut transcription);
        Ok(join_words(&words))
    }
}

fn lowercase_languages(models: &Models) -> Vec<String> {
    models
        .langs()
        .into_iter()
        .map(|language| language.to_ascii_lowercase())
        .collect()
}

/// Selects the default language for startup.
///
/// An explicitly requested language is validated against the available pack
/// languages. Without one, `ru` is preferred when present, otherwise the first
/// available language is used. An empty pack language list is an error.
pub fn select_language(
    requested: Option<&str>,
    available: &[String],
) -> Result<String, EngineError> {
    if let Some(requested) = requested.map(str::trim).filter(|value| !value.is_empty()) {
        return normalize_language(Some(requested), requested, available);
    }
    if available.is_empty() {
        return Err(EngineError::NoLanguages);
    }
    let normalized: Vec<String> = available
        .iter()
        .map(|language| language.trim().to_ascii_lowercase())
        .collect();
    if let Some(ru) = normalized.iter().find(|language| language.as_str() == "ru") {
        return Ok(ru.clone());
    }
    Ok(normalized[0].clone())
}

/// Normalizes a BCP 47-like language tag against the available pack languages.
pub fn normalize_language(
    requested: Option<&str>,
    default: &str,
    available: &[String],
) -> Result<String, EngineError> {
    let candidate = requested
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| default.trim());
    let primary = candidate
        .split(['-', '_'])
        .next()
        .unwrap_or(candidate)
        .trim()
        .to_ascii_lowercase();
    available
        .iter()
        .find(|language| language.trim().eq_ignore_ascii_case(&primary))
        .map(|language| language.trim().to_ascii_lowercase())
        .ok_or_else(|| EngineError::UnsupportedLanguage {
            requested: candidate.to_string(),
            available: available.to_vec(),
        })
}

/// Extracts unique context phrases from a free-form prompt.
pub fn prompt_phrases(prompt: Option<&str>) -> Vec<String> {
    let mut phrases: Vec<String> = Vec::new();
    let Some(text) = prompt else {
        return phrases;
    };
    for part in text.split([',', ';', '\n', '\r']) {
        let phrase = part.trim();
        if phrase.is_empty() || phrase.chars().count() > MAX_PHRASE_CHARS {
            continue;
        }
        if phrases.iter().any(|existing| existing == phrase) {
            continue;
        }
        phrases.push(phrase.to_string());
        if phrases.len() == MAX_PROMPT_PHRASES {
            break;
        }
    }
    phrases
}

/// Joins recognized words using TinyASR's `join` flag.
pub fn join_words(words: &[Word]) -> String {
    let mut output = String::new();
    for (index, word) in words.iter().enumerate() {
        if index > 0 && !word.join {
            output.push(' ');
        }
        output.push_str(&word.text);
    }
    output.trim_matches(' ').to_string()
}

fn apply_prompt(transcription: &mut Transcription<'_>, prompt: Option<&str>) {
    let phrases = prompt_phrases(prompt);
    if phrases.is_empty() {
        return;
    }
    let refs: Vec<&str> = phrases.iter().map(String::as_str).collect();
    transcription.set_context_phrases(&refs, 0.0);
}

fn collect_words(transcription: &mut Transcription<'_>) -> Vec<Word> {
    let mut words = Vec::new();
    for chunk in transcription.by_ref() {
        words.extend(chunk);
    }
    words
}
