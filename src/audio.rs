//! WAV decoding to 16 kHz mono f32 samples.

use std::io::Cursor;

use hound::{SampleFormat, WavReader, WavSpec};

/// Sample rate expected by TinyASR.
pub const TARGET_SAMPLE_RATE: u32 = 16_000;

const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 192_000;
const MAX_DURATION_SECS: u64 = 600;
const MAX_OUTPUT_SAMPLES: usize = TARGET_SAMPLE_RATE as usize * MAX_DURATION_SECS as usize;

/// Errors returned while decoding WAV input.
#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("invalid WAV file: {0}")]
    Decode(String),
    #[error("unsupported WAV format: {0}")]
    UnsupportedFormat(String),
}

/// Decodes WAV bytes to 16 kHz mono f32 samples clipped to `[-1, 1]`.
pub fn decode_wav(bytes: &[u8]) -> Result<Vec<f32>, AudioError> {
    let mut reader = WavReader::new(Cursor::new(bytes))
        .map_err(|error| AudioError::Decode(error.to_string()))?;
    let spec = reader.spec();
    validate_spec(&spec)?;
    validate_duration(&spec, reader.duration())?;
    let samples = read_samples(&mut reader, &spec)?;
    let mono = downmix(&samples, spec.channels);
    if mono.is_empty() {
        return Ok(Vec::new());
    }
    let resampled = resample_linear(&mono, spec.sample_rate)?;
    Ok(resampled
        .into_iter()
        .map(|sample| sample.clamp(-1.0, 1.0))
        .collect())
}

fn validate_spec(spec: &WavSpec) -> Result<(), AudioError> {
    if !(1..=2).contains(&spec.channels) {
        return Err(AudioError::UnsupportedFormat(format!(
            "{} channels (expected 1 or 2)",
            spec.channels
        )));
    }
    if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&spec.sample_rate) {
        return Err(AudioError::UnsupportedFormat(format!(
            "sample rate {} Hz (expected {MIN_SAMPLE_RATE}-{MAX_SAMPLE_RATE} Hz)",
            spec.sample_rate
        )));
    }
    match (spec.sample_format, spec.bits_per_sample) {
        (SampleFormat::Int, 16) | (SampleFormat::Float, 32) => Ok(()),
        (format, bits) => Err(AudioError::UnsupportedFormat(format!(
            "{format:?} {bits}-bit (expected PCM 16-bit or float 32-bit)"
        ))),
    }
}

fn validate_duration(spec: &WavSpec, frames: u32) -> Result<(), AudioError> {
    let max_frames = u64::from(spec.sample_rate)
        .checked_mul(MAX_DURATION_SECS)
        .ok_or_else(too_long)?;
    if u64::from(frames) > max_frames {
        return Err(too_long());
    }
    Ok(())
}

fn too_long() -> AudioError {
    AudioError::UnsupportedFormat(format!(
        "audio duration exceeds maximum of {MAX_DURATION_SECS} seconds"
    ))
}

fn read_samples(
    reader: &mut WavReader<Cursor<&[u8]>>,
    spec: &WavSpec,
) -> Result<Vec<f32>, AudioError> {
    match (spec.sample_format, spec.bits_per_sample) {
        (SampleFormat::Int, 16) => reader
            .samples::<i16>()
            .map(|sample| {
                sample
                    .map(|value| f32::from(value) / 32768.0)
                    .map_err(|error| AudioError::Decode(error.to_string()))
            })
            .collect(),
        (SampleFormat::Float, 32) => reader
            .samples::<f32>()
            .map(|sample| sample.map_err(|error| AudioError::Decode(error.to_string())))
            .collect(),
        (format, bits) => Err(AudioError::UnsupportedFormat(format!(
            "{format:?} {bits}-bit (expected PCM 16-bit or float 32-bit)"
        ))),
    }
}

fn downmix(samples: &[f32], channels: u16) -> Vec<f32> {
    if channels == 1 {
        return samples.to_vec();
    }
    samples
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| (pair[0] + pair[1]) / 2.0)
        .collect()
}

fn resample_linear(samples: &[f32], sample_rate: u32) -> Result<Vec<f32>, AudioError> {
    if sample_rate == TARGET_SAMPLE_RATE || samples.is_empty() {
        return Ok(samples.to_vec());
    }
    let out_len = output_len(samples.len(), sample_rate)?;
    let source_rate = f64::from(sample_rate);
    let target_rate = f64::from(TARGET_SAMPLE_RATE);
    let step = source_rate / target_rate;
    let last = samples.len() - 1;
    let mut output = Vec::with_capacity(out_len);
    for index in 0..out_len {
        let position = index as f64 * step;
        let base = (position.floor() as usize).min(last);
        let frac = (position - base as f64) as f32;
        let next = samples.get(base + 1).copied().unwrap_or(samples[base]);
        output.push(samples[base] + (next - samples[base]) * frac);
    }
    Ok(output)
}

fn output_len(input_len: usize, sample_rate: u32) -> Result<usize, AudioError> {
    let rate = sample_rate as usize;
    let numerator = input_len
        .checked_mul(TARGET_SAMPLE_RATE as usize)
        .and_then(|value| value.checked_add(rate / 2))
        .ok_or_else(too_long)?;
    let out_len = numerator / rate;
    if out_len > MAX_OUTPUT_SAMPLES {
        return Err(too_long());
    }
    Ok(out_len)
}
