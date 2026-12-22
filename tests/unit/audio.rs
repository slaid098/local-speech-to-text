use local_speech_to_text::audio::{AudioError, TARGET_SAMPLE_RATE, decode_wav};

fn wav_bytes(
    format_tag: u16,
    channels: u16,
    sample_rate: u32,
    bits_per_sample: u16,
    data: &[u8],
) -> Vec<u8> {
    let block_align = channels * (bits_per_sample / 8);
    let byte_rate = sample_rate * u32::from(block_align);
    let data_len = data.len() as u32;
    let mut bytes = Vec::with_capacity(44 + data.len());
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&format_tag.to_le_bytes());
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&byte_rate.to_le_bytes());
    bytes.extend_from_slice(&block_align.to_le_bytes());
    bytes.extend_from_slice(&bits_per_sample.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    bytes.extend_from_slice(data);
    bytes
}

fn pcm16_bytes(samples: &[i16]) -> Vec<u8> {
    samples
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect()
}

fn f32_bytes(samples: &[f32]) -> Vec<u8> {
    samples
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect()
}

#[test]
fn decodes_16k_mono_pcm16_unchanged_length() {
    let data = pcm16_bytes(&[0, 16_384, -32_768, 32_767]);
    let wav = wav_bytes(1, 1, TARGET_SAMPLE_RATE, 16, &data);
    let samples = decode_wav(&wav).expect("decode");
    assert_eq!(samples.len(), 4);
    assert!((samples[0] - 0.0).abs() < 1e-6);
    assert!((samples[1] - 0.5).abs() < 1e-6);
    assert!((samples[2] + 1.0).abs() < 1e-6);
    assert!(samples[3] > 0.999 && samples[3] <= 1.0);
}

#[test]
fn resamples_8k_up_to_16k() {
    let data = pcm16_bytes(&[8_192, 8_192, 8_192, 8_192]);
    let wav = wav_bytes(1, 1, 8_000, 16, &data);
    let samples = decode_wav(&wav).expect("decode");
    assert_eq!(samples.len(), 8);
    assert!(samples.iter().all(|sample| (sample - 0.25).abs() < 1e-6));
}

#[test]
fn resamples_48k_down_to_16k() {
    let source: Vec<i16> = vec![16_384; 30];
    let wav = wav_bytes(1, 1, 48_000, 16, &pcm16_bytes(&source));
    let samples = decode_wav(&wav).expect("decode");
    assert_eq!(samples.len(), 10);
    assert!(samples.iter().all(|sample| (sample - 0.5).abs() < 1e-6));
}

#[test]
fn downmixes_stereo_to_mono() {
    let interleaved = [16_384i16, 32_767, -32_768, 0];
    let wav = wav_bytes(1, 2, TARGET_SAMPLE_RATE, 16, &pcm16_bytes(&interleaved));
    let samples = decode_wav(&wav).expect("decode");
    assert_eq!(samples.len(), 2);
    assert!((samples[0] - 0.75).abs() < 1e-4);
    assert!((samples[1] + 0.5).abs() < 1e-6);
}

#[test]
fn decodes_float32_and_clips_range() {
    let wav = wav_bytes(3, 1, TARGET_SAMPLE_RATE, 32, &f32_bytes(&[1.5, -1.5, 0.25]));
    let samples = decode_wav(&wav).expect("decode");
    assert_eq!(samples, vec![1.0, -1.0, 0.25]);
}

#[test]
fn empty_wav_returns_empty_samples() {
    let wav = wav_bytes(1, 1, TARGET_SAMPLE_RATE, 16, &[]);
    let samples = decode_wav(&wav).expect("decode");
    assert!(samples.is_empty());
}

#[test]
fn rejects_garbage_and_unsupported_formats() {
    let garbage = b"not a wav file";
    assert!(matches!(decode_wav(garbage), Err(AudioError::Decode(_))));
    let wav8 = wav_bytes(1, 1, TARGET_SAMPLE_RATE, 8, &[128, 128]);
    assert!(matches!(
        decode_wav(&wav8),
        Err(AudioError::UnsupportedFormat(_))
    ));
    let wav24 = wav_bytes(1, 1, TARGET_SAMPLE_RATE, 24, &[0, 0, 0]);
    assert!(matches!(
        decode_wav(&wav24),
        Err(AudioError::UnsupportedFormat(_))
    ));
    let adpcm = wav_bytes(2, 1, TARGET_SAMPLE_RATE, 4, &[0, 0, 0, 0]);
    assert!(decode_wav(&adpcm).is_err());
}
