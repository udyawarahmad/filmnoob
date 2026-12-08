//! WAV file reading/writing (PCM 16/24/32-bit and IEEE float).

use crate::model::AudioBuffer;
use std::fs;
use std::path::Path;

pub fn write_wav(path: &Path, sample_rate: u32, channels: u16, samples: &[f32]) -> std::io::Result<()> {
    let bits = 16u16;
    let data_len = samples.len() * 2;
    let mut out = Vec::with_capacity(44 + data_len);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    let byte_rate = sample_rate * channels as u32 * (bits as u32 / 8);
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&((channels * bits / 8) as u16).to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data_len as u32).to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    fs::write(path, out)
}

pub fn decode_wav(data: &[u8]) -> Option<AudioBuffer> {
    if data.len() < 44 || &data[..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return None;
    }
    let mut pos = 12usize;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits = 16u16;
    let mut format = 1u16;
    let mut samples: Vec<f32> = Vec::new();
    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let len = u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]) as usize;
        let body = pos + 8;
        match id {
            b"fmt " => {
                if body + 16 <= data.len() {
                    format = u16::from_le_bytes([data[body], data[body + 1]]);
                    channels = u16::from_le_bytes([data[body + 2], data[body + 3]]);
                    sample_rate = u32::from_le_bytes([data[body + 4], data[body + 5], data[body + 6], data[body + 7]]);
                    bits = u16::from_le_bytes([data[body + 14], data[body + 15]]);
                }
            }
            b"data" => {
                let end = (body + len).min(data.len());
                let bytes = &data[body..end];
                match (format, bits) {
                    (3, 32) => {
                        for c in bytes.chunks_exact(4) {
                            samples.push(f32::from_le_bytes([c[0], c[1], c[2], c[3]]));
                        }
                    }
                    (_, 16) => {
                        for c in bytes.chunks_exact(2) {
                            samples.push(i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0);
                        }
                    }
                    (_, 24) => {
                        for c in bytes.chunks_exact(3) {
                            let v = ((c[2] as i32) << 24 | (c[1] as i32) << 16 | (c[0] as i32) << 8) >> 8;
                            samples.push(v as f32 / 8388608.0);
                        }
                    }
                    (_, 32) => {
                        for c in bytes.chunks_exact(4) {
                            samples.push(i32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f32 / 2147483648.0);
                        }
                    }
                    _ => return None,
                }
            }
            _ => {}
        }
        pos = body + len + (len & 1);
    }
    if channels == 0 || sample_rate == 0 || samples.is_empty() {
        return None;
    }
    Some(AudioBuffer { sample_rate, channels, samples, peaks: None })
}

pub fn load_wav(path: &Path) -> Option<AudioBuffer> {
    decode_wav(&fs::read(path).ok()?)
}
