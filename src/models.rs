//! Model cache: paths, download URLs, gzip extraction and atomic installation.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use flate2::read::GzDecoder;

const MODELS_BASE_URL: &str =
    "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models";
const VAD_FILE: &str = "silero_vad.onnx";
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_DOWNLOAD_BYTES: u64 = 256 * 1024 * 1024;

/// Paths to the unpacked model files on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelPaths {
    pub asr: PathBuf,
    pub vad: PathBuf,
}

/// Errors returned by model cache operations.
#[derive(Debug, thiserror::Error)]
pub enum ModelsError {
    #[error("failed to download model file: {0}")]
    Download(String),
    #[error("failed to decompress model file: {0}")]
    Decompress(String),
    #[error("failed to write model file: {0}")]
    Io(String),
}

/// Resolves unpacked model file paths for a language pack.
pub fn model_paths(dir: &Path, pack: &str) -> ModelPaths {
    ModelPaths {
        asr: dir.join(format!("{pack}.tzf")),
        vad: dir.join(VAD_FILE),
    }
}

/// Builds the Hugging Face URL for a model archive filename.
pub fn url_for(file: &str) -> String {
    format!("{MODELS_BASE_URL}/{file}")
}

/// Decompresses gzip bytes into a raw model file.
pub fn gunzip_bytes(data: &[u8]) -> Result<Vec<u8>, ModelsError> {
    let mut decoder = GzDecoder::new(data);
    let mut output = Vec::new();
    decoder
        .read_to_end(&mut output)
        .map_err(|error| ModelsError::Decompress(error.to_string()))?;
    Ok(output)
}

/// Installs missing model files into `dir`, skipping files that already exist.
pub fn install_with(
    dir: &Path,
    pack: &str,
    mut fetch: impl FnMut(&str) -> Result<Vec<u8>, ModelsError>,
) -> Result<ModelPaths, ModelsError> {
    fs::create_dir_all(dir)
        .map_err(|error| ModelsError::Io(format!("{}: {error}", dir.display())))?;
    let paths = model_paths(dir, pack);
    let files = [
        (format!("{pack}.tzf.gz"), paths.asr.as_path()),
        (format!("{VAD_FILE}.gz"), paths.vad.as_path()),
    ];
    for (file, dest) in files {
        if dest.exists() {
            continue;
        }
        let compressed = fetch(&file)?;
        let data = gunzip_bytes(&compressed)?;
        write_atomic(dest, &data)?;
    }
    Ok(paths)
}

/// Ensures both model files exist, calling the injected installer when any is missing.
///
/// Returns `true` when the installer was invoked and `false` when all files were
/// already present. Progress is logged at `info` level.
pub fn ensure_models_with(
    paths: &ModelPaths,
    dir: &Path,
    pack: &str,
    installer: impl FnOnce(&Path, &str) -> Result<ModelPaths, ModelsError>,
) -> Result<bool, ModelsError> {
    if paths.asr.exists() && paths.vad.exists() {
        return Ok(false);
    }
    tracing::info!(
        pack,
        models_dir = %dir.display(),
        "model files missing; starting download"
    );
    installer(dir, pack)?;
    tracing::info!(pack, models_dir = %dir.display(), "model files ready");
    Ok(true)
}

/// Downloads and installs missing model files from Hugging Face.
pub fn install(dir: &Path, pack: &str) -> Result<ModelPaths, ModelsError> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(DOWNLOAD_TIMEOUT))
        .build();
    let agent: ureq::Agent = config.into();
    install_with(dir, pack, |file| download(&agent, file))
}

fn download(agent: &ureq::Agent, file: &str) -> Result<Vec<u8>, ModelsError> {
    let url = url_for(file);
    let mut response = agent
        .get(&url)
        .call()
        .map_err(|error| ModelsError::Download(format!("{url}: {error}")))?;
    response
        .body_mut()
        .with_config()
        .limit(MAX_DOWNLOAD_BYTES)
        .read_to_vec()
        .map_err(|error| ModelsError::Download(format!("{url}: {error}")))
}

fn write_atomic(path: &Path, data: &[u8]) -> Result<(), ModelsError> {
    let part = part_path(path);
    if let Err(error) = fs::write(&part, data) {
        let _ = fs::remove_file(&part);
        return Err(ModelsError::Io(format!("{}: {error}", part.display())));
    }
    if let Err(error) = fs::rename(&part, path) {
        let _ = fs::remove_file(&part);
        return Err(ModelsError::Io(format!("{}: {error}", path.display())));
    }
    Ok(())
}

fn part_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".part");
    PathBuf::from(name)
}
