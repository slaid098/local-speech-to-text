use local_speech_to_text::engine::{
    EngineError, TinyAsrEngine, normalize_language, prompt_phrases, select_language,
};
use local_speech_to_text::models::model_paths;

fn langs(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

#[test]
fn normalize_language_handles_variants_and_default() {
    let available = langs(&["en", "ru", "uk"]);
    assert_eq!(
        normalize_language(Some("ru-RU"), "ru", &available).expect("ru-RU"),
        "ru"
    );
    assert_eq!(
        normalize_language(Some(" RU "), "ru", &available).expect("RU"),
        "ru"
    );
    assert_eq!(
        normalize_language(Some("ru_RU"), "ru", &available).expect("ru_RU"),
        "ru"
    );
    assert_eq!(
        normalize_language(None, "ru", &available).expect("default"),
        "ru"
    );
    assert_eq!(
        normalize_language(Some("   "), "en", &available).expect("empty"),
        "en"
    );
}

#[test]
fn normalize_language_rejects_unsupported_and_empty_available() {
    let available = langs(&["en", "ru", "uk"]);
    let error = normalize_language(Some("de"), "ru", &available).expect_err("de must fail");
    match error {
        EngineError::UnsupportedLanguage {
            requested,
            available: list,
        } => {
            assert_eq!(requested, "de");
            assert_eq!(list, available);
        }
        other => panic!("unexpected error: {other:?}"),
    }
    assert!(matches!(
        normalize_language(Some("ru"), "ru", &[]),
        Err(EngineError::UnsupportedLanguage { .. })
    ));
    assert!(matches!(
        normalize_language(Some("de"), "de", &available),
        Err(EngineError::UnsupportedLanguage { .. })
    ));
}

#[test]
fn prompt_phrases_splits_and_deduplicates() {
    let phrases = prompt_phrases(Some("OpenChamber, Kubernetes; app_data\nDeepSeek"));
    assert_eq!(
        phrases,
        langs(&["OpenChamber", "Kubernetes", "app_data", "DeepSeek"])
    );
    assert_eq!(
        prompt_phrases(Some("OpenChamber, OpenChamber;; Kubernetes")),
        langs(&["OpenChamber", "Kubernetes"])
    );
}

#[test]
fn prompt_phrases_handles_empty_whitespace_and_limits() {
    assert!(prompt_phrases(None).is_empty());
    assert!(prompt_phrases(Some("")).is_empty());
    assert!(prompt_phrases(Some("  , ; \n\r ")).is_empty());
    let long = "x".repeat(65);
    assert!(prompt_phrases(Some(&long)).is_empty());
    let boundary = "y".repeat(64);
    assert_eq!(prompt_phrases(Some(&boundary)), vec![boundary]);
}

#[test]
fn prompt_phrases_caps_at_64() {
    let input: Vec<String> = (0..70).map(|index| format!("phrase{index}")).collect();
    let phrases = prompt_phrases(Some(&input.join(",")));
    assert_eq!(phrases.len(), 64);
    assert_eq!(phrases[0], "phrase0");
    assert_eq!(phrases[63], "phrase63");
}

#[test]
fn engine_load_with_missing_files_returns_model_load_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = model_paths(dir.path(), "en-ru-uk");
    let error = TinyAsrEngine::load(&paths, "en-ru-uk", Some("ru"), 0)
        .err()
        .expect("missing files must fail");
    assert!(matches!(error, EngineError::ModelLoad(_)));
}

#[test]
fn select_language_prefers_explicit_valid_language() {
    let available = vec!["en".to_string(), "ru".to_string()];
    assert_eq!(
        select_language(Some(" EN "), &available).expect("valid"),
        "en"
    );
}

#[test]
fn select_language_rejects_explicit_unsupported_language() {
    let available = vec!["en".to_string(), "ru".to_string()];
    let error = select_language(Some("de"), &available).expect_err("unsupported");
    assert!(matches!(error, EngineError::UnsupportedLanguage { .. }));
}

#[test]
fn select_language_uses_ru_when_present_but_not_first() {
    let available = vec!["fr".to_string(), "ru".to_string(), "de".to_string()];
    assert_eq!(select_language(None, &available).expect("default"), "ru");
}

#[test]
fn select_language_uses_first_available_without_ru() {
    let available = vec!["fr".to_string(), "de".to_string()];
    assert_eq!(select_language(None, &available).expect("default"), "fr");
}

#[test]
fn select_language_fails_on_empty_available_list() {
    let error = select_language(None, &[]).expect_err("empty list");
    assert!(matches!(error, EngineError::NoLanguages));
}
