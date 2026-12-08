//! AVI 1.0 writer (RIFF), from the Microsoft AVI specification.
//!
//! Writes interleaved Motion JPEG video and 16-bit PCM audio, an `idx1` index
//! and a proper `hdrl` header, so the result plays in VLC, QuickTime, mpv,
//! Windows Media Player and browsers that take MJPEG. Streaming: frames are
//! appended as they are encoded and the sizes are patched in at `finish()`.

use std::fs::File;
use std::io::{self, Seek, SeekFrom, Write};
use std::path::Path;

const AVIF_HASINDEX: u32 = 0x0000_0010;
const AVIF_ISINTERLEAVED: u32 = 0x0000_0100;
const AVIIF_KEYFRAME: u32 = 0x0000_0010;

pub struct AudioSpec {
    pub sample_rate: u32,
    pub channels: u16,
    pub bits: u16,
}

pub struct AviWriter {
    file: File,
    w: u32,
    h: u32,
    fps: u32,
    audio: Option<AudioSpec>,
    frames: u32,
    audio_bytes: u64,
    max_frame: u32,
    idx: Vec<(u32, u32, u32, bool)>, // offset (from 'movi'), size, stream id, keyframe
    movi_pos: u64,
    riff_size_pos: u64,
    avih_frames_pos: u64,
    v_len_pos: u64,
    a_len_pos: Option<u64>,
    suggested_pos: u64,
}

impl AviWriter {
    pub fn create(
        path: &Path,
        w: u32,
        h: u32,
        fps: f64,
        audio: Option<AudioSpec>,
    ) -> io::Result<AviWriter> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let file = File::create(path)?;
        let mut wtr = AviWriter {
            file,
            w,
            h,
            fps: fps.max(1.0).round() as u32,
            audio,
            frames: 0,
            audio_bytes: 0,
            max_frame: 0,
            idx: Vec::new(),
            movi_pos: 0,
            riff_size_pos: 0,
            avih_frames_pos: 0,
            v_len_pos: 0,
            a_len_pos: None,
            suggested_pos: 0,
        };
        wtr.header()?;
        Ok(wtr)
    }

    fn header(&mut self) -> io::Result<()> {
        let streams: u32 = if self.audio.is_some() { 2 } else { 1 };
        let micro = (1_000_000.0 / self.fps as f64) as u32;
        // hdrl = 'hdrl' + avih + video strl LIST + optional audio strl LIST
        const AVIH: u32 = 8 + 56;
        const VIDEO_STRL: u32 = 8 + 4 + (8 + 56) + (8 + 40);
        const AUDIO_STRL: u32 = 8 + 4 + (8 + 56) + (8 + 18);
        let hdrl_size = 4 + AVIH + VIDEO_STRL + if self.audio.is_some() { AUDIO_STRL } else { 0 };

        // RIFF
        self.file.write_all(b"RIFF")?;
        self.riff_size_pos = self.file.stream_position()?;
        self.file.write_all(&0u32.to_le_bytes())?;
        self.file.write_all(b"AVI ")?;

        // ---- LIST hdrl
        self.file.write_all(b"LIST")?;
        self.file.write_all(&hdrl_size.to_le_bytes())?;
        self.file.write_all(b"hdrl")?;

        // avih
        self.file.write_all(b"avih")?;
        self.file.write_all(&56u32.to_le_bytes())?;
        self.file.write_all(&micro.to_le_bytes())?;
        let max_bps = (self.w as u64 * self.h as u64 * 3) * self.fps as u64 / 8;
        self.file.write_all(&(max_bps as u32).to_le_bytes())?;
        self.file.write_all(&0u32.to_le_bytes())?; // padding granularity
        self.file.write_all(&(AVIF_HASINDEX | AVIF_ISINTERLEAVED).to_le_bytes())?;
        self.avih_frames_pos = self.file.stream_position()?;
        self.file.write_all(&0u32.to_le_bytes())?; // total frames (patched)
        self.file.write_all(&0u32.to_le_bytes())?; // initial frames
        self.file.write_all(&streams.to_le_bytes())?;
        self.suggested_pos = self.file.stream_position()?;
        self.file.write_all(&0u32.to_le_bytes())?; // suggested buffer size (patched)
        self.file.write_all(&self.w.to_le_bytes())?;
        self.file.write_all(&self.h.to_le_bytes())?;
        for _ in 0..4 {
            self.file.write_all(&0u32.to_le_bytes())?;
        }

        // ---- video stream list
        self.file.write_all(b"LIST")?;
        self.file.write_all(&(4u32 + 8 + 56 + 8 + 40).to_le_bytes())?;
        self.file.write_all(b"strl")?;
        self.file.write_all(b"strh")?;
        self.file.write_all(&56u32.to_le_bytes())?;
        self.file.write_all(b"vids")?;
        self.file.write_all(b"MJPG")?;
        self.file.write_all(&0u32.to_le_bytes())?; // flags
        self.file.write_all(&0u16.to_le_bytes())?; // priority
        self.file.write_all(&0u16.to_le_bytes())?; // language
        self.file.write_all(&0u32.to_le_bytes())?; // initial frames
        self.file.write_all(&1u32.to_le_bytes())?; // scale
        self.file.write_all(&self.fps.to_le_bytes())?; // rate
        self.file.write_all(&0u32.to_le_bytes())?; // start
        self.v_len_pos = self.file.stream_position()?;
        self.file.write_all(&0u32.to_le_bytes())?; // length (patched)
        self.file.write_all(&0u32.to_le_bytes())?; // suggested buffer size
        self.file.write_all(&0xFFFF_FFFFu32.to_le_bytes())?; // quality: default
        self.file.write_all(&0u32.to_le_bytes())?; // sample size
        self.file.write_all(&0i16.to_le_bytes())?;
        self.file.write_all(&0i16.to_le_bytes())?;
        self.file.write_all(&(self.w as i16).to_le_bytes())?;
        self.file.write_all(&(self.h as i16).to_le_bytes())?;

        self.file.write_all(b"strf")?;
        self.file.write_all(&40u32.to_le_bytes())?;
        self.file.write_all(&40u32.to_le_bytes())?; // biSize
        self.file.write_all(&(self.w as i32).to_le_bytes())?;
        self.file.write_all(&(self.h as i32).to_le_bytes())?;
        self.file.write_all(&1u16.to_le_bytes())?; // planes
        self.file.write_all(&24u16.to_le_bytes())?; // bit count
        self.file.write_all(b"MJPG")?;
        self.file.write_all(&(self.w * self.h * 3).to_le_bytes())?;
        for _ in 0..4 {
            self.file.write_all(&0u32.to_le_bytes())?;
        }

        // ---- audio stream list
        if let Some(a) = &self.audio {
            let block_align = a.channels as u32 * (a.bits as u32 / 8);
            self.file.write_all(b"LIST")?;
            self.file.write_all(&(4u32 + 8 + 56 + 8 + 18).to_le_bytes())?;
            self.file.write_all(b"strl")?;
            self.file.write_all(b"strh")?;
            self.file.write_all(&56u32.to_le_bytes())?;
            self.file.write_all(b"auds")?;
            self.file.write_all(&0u32.to_le_bytes())?; // handler: PCM
            self.file.write_all(&0u32.to_le_bytes())?;
            self.file.write_all(&0u16.to_le_bytes())?;
            self.file.write_all(&0u16.to_le_bytes())?;
            self.file.write_all(&0u32.to_le_bytes())?;
            self.file.write_all(&block_align.to_le_bytes())?; // scale = block align
            self.file.write_all(&(a.sample_rate * block_align).to_le_bytes())?; // rate = bytes/sec
            self.file.write_all(&0u32.to_le_bytes())?;
            self.a_len_pos = Some(self.file.stream_position()?);
            self.file.write_all(&0u32.to_le_bytes())?; // length in samples (patched)
            self.file.write_all(&(a.sample_rate * block_align / 2).to_le_bytes())?;
            self.file.write_all(&0xFFFF_FFFFu32.to_le_bytes())?;
            self.file.write_all(&block_align.to_le_bytes())?;
            self.file.write_all(&[0u8; 8])?;
            self.file.write_all(b"strf")?;
            self.file.write_all(&18u32.to_le_bytes())?;
            self.file.write_all(&1u16.to_le_bytes())?; // WAVE_FORMAT_PCM
            self.file.write_all(&a.channels.to_le_bytes())?;
            self.file.write_all(&a.sample_rate.to_le_bytes())?;
            self.file.write_all(&(a.sample_rate * block_align).to_le_bytes())?;
            self.file.write_all(&(block_align as u16).to_le_bytes())?;
            self.file.write_all(&a.bits.to_le_bytes())?;
            self.file.write_all(&0u16.to_le_bytes())?; // cbSize
        }

        // ---- LIST movi
        self.file.write_all(b"LIST")?;
        self.movi_pos = self.file.stream_position()?; // size field position; movi fourcc is +4
        self.file.write_all(&0u32.to_le_bytes())?;
        self.file.write_all(b"movi")?;
        Ok(())
    }

    /// Appends one frame of already-encoded Motion JPEG data.
    pub fn video(&mut self, jpeg: &[u8]) -> io::Result<()> {
        self.push(b"00dc", jpeg, 1, true)
    }

    /// Appends a block of PCM audio (16-bit little endian, interleaved).
    pub fn audio(&mut self, pcm: &[u8]) -> io::Result<()> {
        if self.audio.is_none() || pcm.is_empty() {
            return Ok(());
        }
        self.audio_bytes += pcm.len() as u64;
        self.push(b"01wb", pcm, 2, false)
    }

    fn push(&mut self, tag: &[u8; 4], data: &[u8], stream: u32, key: bool) -> io::Result<()> {
        // index offsets are relative to the 'movi' FOURCC and point at the
        // chunk header, which is what every demuxer expects
        let movi_fourcc = self.movi_pos + 4;
        let here = self.file.stream_position()?;
        let offset = (here - movi_fourcc) as u32;
        self.file.write_all(tag)?;
        self.file.write_all(&(data.len() as u32).to_le_bytes())?;
        self.file.write_all(data)?;
        if data.len() % 2 == 1 {
            self.file.write_all(&[0u8])?;
        }
        self.idx.push((offset, data.len() as u32, stream, key));
        if stream == 1 {
            self.frames += 1;
            self.max_frame = self.max_frame.max(data.len() as u32);
        }
        Ok(())
    }

    /// Writes the index and patches every size field. Consumes the writer.
    pub fn finish(mut self) -> io::Result<()> {
        let end_movi = self.file.stream_position()?;
        // idx1
        self.file.write_all(b"idx1")?;
        self.file.write_all(&((self.idx.len() * 16) as u32).to_le_bytes())?;
        for (offset, size, stream, key) in &self.idx {
            let tag: &[u8] = if *stream == 1 { b"00dc" } else { b"01wb" };
            self.file.write_all(tag)?;
            self.file.write_all(&(if *key { AVIIF_KEYFRAME } else { 0 }).to_le_bytes())?;
            self.file.write_all(&offset.to_le_bytes())?;
            self.file.write_all(&size.to_le_bytes())?;
        }
        let file_end = self.file.stream_position()?;

        // patch the sizes
        let riff_size = (file_end - 8) as u32;
        self.file.seek(SeekFrom::Start(self.riff_size_pos))?;
        self.file.write_all(&riff_size.to_le_bytes())?;

        let movi_size = (end_movi - self.movi_pos - 4) as u32;
        self.file.seek(SeekFrom::Start(self.movi_pos))?;
        self.file.write_all(&movi_size.to_le_bytes())?;

        self.file.seek(SeekFrom::Start(self.avih_frames_pos))?;
        self.file.write_all(&self.frames.to_le_bytes())?;

        self.file.seek(SeekFrom::Start(self.suggested_pos))?;
        self.file.write_all(&self.max_frame.to_le_bytes())?;

        self.file.seek(SeekFrom::Start(self.v_len_pos))?;
        self.file.write_all(&self.frames.to_le_bytes())?;

        if let (Some(pos), Some(a)) = (self.a_len_pos, &self.audio) {
            let block = a.channels as u64 * (a.bits as u64 / 8);
            let samples = if block > 0 { self.audio_bytes / block } else { 0 };
            self.file.seek(SeekFrom::Start(pos))?;
            self.file.write_all(&(samples.min(u32::MAX as u64) as u32).to_le_bytes())?;
        }
        self.file.seek(SeekFrom::Start(file_end))?;
        self.file.flush()?;
        Ok(())
    }

    pub fn frame_count(&self) -> u32 {
        self.frames
    }
}

/// Quick structural summary, used by the tests and `--inspect` style checks.
pub struct Info {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub frames: u32,
    pub frame_count_strh: u32,
    pub audio: bool,
    pub chunks: usize,
}

/// Reads the RIFF/AVI structure back. Used by the self test to prove the file
/// we just wrote is a well-formed AVI.
pub fn inspect(path: &Path) -> Option<Info> {
    let data = std::fs::read(path).ok()?;
    if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"AVI " {
        return None;
    }
    let riff = u32::from_le_bytes(data[4..8].try_into().ok()?) as usize;
    if riff + 8 > data.len() {
        return None;
    }
    let mut info = Info {
        width: 0,
        height: 0,
        fps: 0,
        frames: 0,
        frame_count_strh: 0,
        audio: false,
        chunks: 0,
    };
    let mut p = 12usize;
    while p + 8 <= data.len() {
        let tag = &data[p..p + 4];
        let size = u32::from_le_bytes(data[p + 4..p + 8].try_into().ok()?) as usize;
        match tag {
            b"LIST" => {
                let kind = &data[p + 8..p + 12];
                if kind == b"hdrl" {
                    let mut q = p + 12;
                    let end = (p + 8 + size).min(data.len());
                    while q + 8 <= end {
                        let t2 = &data[q..q + 4];
                        let s2 = u32::from_le_bytes(data[q + 4..q + 8].try_into().ok()?) as usize;
                        if t2 == b"avih" {
                            let d = &data[q + 8..q + 8 + s2];
                            info.frames = u32::from_le_bytes(d[16..20].try_into().ok()?);
                            info.width = u32::from_le_bytes(d[32..36].try_into().ok()?);
                            info.height = u32::from_le_bytes(d[36..40].try_into().ok()?);
                        } else if t2 == b"LIST" {
                            if &data[q + 8..q + 12] == b"strl" {
                                let hdr = &data[q + 12..q + 12 + 8];
                                if &hdr[..4] == b"strh" {
                                    let d = &data[q + 20..q + 20 + 56];
                                    if &d[0..4] == b"auds" {
                                        info.audio = true;
                                    } else if &d[0..4] == b"vids" {
                                        let scale = u32::from_le_bytes(d[20..24].try_into().ok()?).max(1);
                                        let rate = u32::from_le_bytes(d[24..28].try_into().ok()?);
                                        info.fps = rate / scale;
                                        info.frame_count_strh =
                                            u32::from_le_bytes(d[32..36].try_into().ok()?);
                                    }
                                }
                            }
                        }
                        q += 8 + s2 + (s2 & 1);
                    }
                } else if kind == b"movi" {
                    let mut q = p + 12;
                    let end = (p + 8 + size).min(data.len());
                    while q + 8 <= end {
                        let s2 = u32::from_le_bytes(data[q + 4..q + 8].try_into().ok()?) as usize;
                        if &data[q..q + 4] != b"LIST" {
                            info.chunks += 1;
                        }
                        q += 8 + s2 + (s2 & 1);
                    }
                }
                p += 8 + size + (size & 1);
            }
            b"idx1" => {
                p += 8 + size + (size & 1);
            }
            _ => p += 8 + size + (size & 1),
        }
    }
    Some(info)
}

// ------------------------------------------------------------------ reading

/// What a video file holds, without decoding it: where each frame lives and
/// the audio as 16-bit PCM (null if the file has no sound track).
pub struct Index {
    pub fps: f64,
    pub width: u32,
    pub height: u32,
    /// (absolute byte offset of the JPEG payload, length)
    pub frames: Vec<(u64, u32)>,
    pub pcm: Vec<u8>,
    pub channels: u16,
    pub sample_rate: u32,
}

pub fn index(path: &Path) -> Option<Index> {
    let data = std::fs::read(path).ok()?;
    if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"AVI " {
        return None;
    }
    let mut idx = Index {
        fps: 30.0,
        width: 0,
        height: 0,
        frames: Vec::new(),
        pcm: Vec::new(),
        channels: 2,
        sample_rate: 48000,
    };
    let mut header_rate = 0u32;
    let mut header_scale = 0u32;
    let mut p = 12usize;
    while p + 8 <= data.len() {
        let tag = [data[p], data[p + 1], data[p + 2], data[p + 3]];
        let size = u32::from_le_bytes(data[p + 4..p + 8].try_into().ok()?) as usize;
        if &tag == b"LIST" {
            let kind = data.get(p + 8..p + 12)?;
            if kind == b"hdrl" {
                // walk the stream headers for the frame rate and the audio format
                let mut q = p + 12;
                let end = (p + 8 + size).min(data.len());
                while q + 8 <= end {
                    let t2 = &data[q..q + 4];
                    let s2 = u32::from_le_bytes(data[q + 4..q + 8].try_into().ok()?) as usize;
                    if t2 == b"avih" {
                        let d = &data[q + 8..q + 8 + s2];
                        header_rate = u32::from_le_bytes(d[16..20].try_into().ok()?);
                        header_scale = u32::from_le_bytes(d[20..24].try_into().ok()?);
                        idx.width = u32::from_le_bytes(d[32..36].try_into().ok()?);
                        idx.height = u32::from_le_bytes(d[36..40].try_into().ok()?);
                    } else if t2 == b"LIST" && data.get(q + 8..q + 12)? == b"strl" {
                        let mut r = q + 12;
                        let end2 = (q + 8 + s2).min(data.len());
                        while r + 8 <= end2 {
                            let t3 = &data[r..r + 4];
                            let s3 = u32::from_le_bytes(data[r + 4..r + 8].try_into().ok()?) as usize;
                            if t3 == b"strf" {
                                let d = &data[r + 8..(r + 8 + s3).min(data.len())];
                                if d.len() >= 16 && &d[0..2] == b"\x01\x00" {
                                    idx.channels = u16::from_le_bytes([d[2], d[3]]);
                                    idx.sample_rate = u32::from_le_bytes(d[4..8].try_into().ok()?);
                                }
                            }
                            r += 8 + s3 + (s3 & 1);
                        }
                    }
                    q += 8 + s2 + (s2 & 1);
                }
            } else if kind == b"movi" {
                let mut q = p + 12;
                let end = (p + 8 + size).min(data.len());
                while q + 8 <= end {
                    let id = &data[q..q + 4];
                    let s2 = u32::from_le_bytes(data[q + 4..q + 8].try_into().ok()?) as usize;
                    let body = q + 8;
                    if body + s2 <= data.len() {
                        if &id[..2] == b"00" {
                            idx.frames.push((body as u64, s2 as u32));
                        } else if &id[..2] == b"01" {
                            idx.pcm.extend_from_slice(&data[body..body + s2]);
                        }
                    }
                    q += 8 + s2 + (s2 & 1);
                }
            }
            p += 8 + size + (size & 1);
        } else {
            p += 8 + size + (size & 1);
        }
    }
    if header_rate > 0 && header_scale > 0 {
        idx.fps = header_rate as f64 / header_scale as f64;
    }
    if idx.frames.is_empty() {
        return None;
    }
    Some(idx)
}

/// Decodes one indexed frame.
pub fn frame_at(path: &Path, offset: u64, len: u32) -> Option<crate::io::png::Image> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    f.seek(SeekFrom::Start(offset)).ok()?;
    let mut buf = vec![0u8; len as usize];
    f.read_exact(&mut buf).ok()?;
    crate::io::jpegdec::decode(&buf)
}

/// Decoded frames from an AVI, in stream order.
pub struct Movie {
    pub fps: f64,
    pub width: u32,
    pub height: u32,
    pub frames: Vec<crate::io::png::Image>,
}

/// Reads an MJPEG AVI back: parses the `movi` list, decodes every `00dc`
/// chunk with the JPEG decoder, and keeps the audio as raw PCM.
pub fn read(path: &Path) -> Option<Movie> {
    let data = std::fs::read(path).ok()?;
    if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"AVI " {
        return None;
    }
    let info = inspect(path)?;
    let mut frames: Vec<crate::io::png::Image> = Vec::new();
    let mut p = 12usize;
    while p + 8 <= data.len() {
        let tag = &data[p..p + 4];
        let size = u32::from_le_bytes(data[p + 4..p + 8].try_into().ok()?) as usize;
        if tag == b"LIST" {
            let kind = &data.get(p + 8..p + 12)?;
            let end = (p + 8 + size).min(data.len());
            if kind == b"movi" {
                let mut q = p + 12;
                while q + 8 <= end {
                    let id = &data[q..q + 4];
                    let s2 = u32::from_le_bytes(data[q + 4..q + 8].try_into().ok()?) as usize;
                    let body = q + 8;
                    if body + s2 <= data.len() && &id[..2] == b"00" {
                        if let Some(img) = crate::io::jpegdec::decode(&data[body..body + s2]) {
                            frames.push(img);
                        }
                    }
                    q += 8 + s2 + (s2 & 1);
                }
            }
            p += 8 + size + (size & 1);
        } else {
            p += 8 + size + (size & 1);
        }
    }
    if frames.is_empty() {
        return None;
    }
    let width = frames[0].w as u32;
    let height = frames[0].h as u32;
    Some(Movie {
        fps: if info.fps > 0 { info.fps as f64 } else { 30.0 },
        width,
        height,
        frames,
    })
}
