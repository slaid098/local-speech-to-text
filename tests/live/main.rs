use local_speech_to_text::config::{ConfigOverrides, default_models_dir, resolve};
use local_speech_to_text::engine::{TinyAsrEngine, TranscribeRequest, Transcriber};
use local_speech_to_text::models::model_paths;

#[test]
#[ignore = "requires downloaded models; run with --ignored"]
fn real_model_transcribes_silence() {
    let env = |key: &str| std::env::var(key).ok();
    let dir = default_models_dir(env);
    let config = resolve(ConfigOverrides::default(), env, dir).expect("config");
    let paths = model_paths(&config.models_dir, &config.pack);
    assert!(
        paths.asr.exists(),
        "missing {}; run `local-speech-to-text`",
        paths.asr.display()
    );
    assert!(
        paths.vad.exists(),
        "missing {}; run `local-speech-to-text`",
        paths.vad.display()
    );
    let engine = TinyAsrEngine::load(
        &paths,
        &config.pack,
        config.language.as_deref(),
        config.threads,
    )
    .expect("load engine");
    let request = TranscribeRequest {
        audio: vec![0.0; 16_000],
        language: None,
        prompt: None,
    };
    let text = engine.transcribe(request).expect("transcribe silence");
    assert!(
        text.trim().is_empty(),
        "expected empty text for silence, got {text:?}"
    );
}
