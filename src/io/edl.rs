//! CMX 3600 EDL — the oldest timeline interchange format still in daily use.
//!
//! Written and read here so a cut can leave the app: one event per clip, with
//! source and record timecode, cuts only, and clip names in the comment line
//! every NLE understands.

use crate::model::{Clip, ClipKind, Project, TrackKind};
use crate::util::{parse_timecode, timecode_full};
use std::io::Write;
use std::path::Path;

/// Exports every clip as a CMX 3600 event. Returns the event count.
pub fn export(project: &Project, path: &Path) -> std::io::Result<usize> {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut f = std::fs::File::create(path)?;
    writeln!(f, "TITLE: {}", project.name)?;
    writeln!(f, "FCM: NON-DROP FRAME")?;
    writeln!(f)?;

    let fps = project.fps.max(1.0);
    let mut n = 0usize;
    // picture first, then sound: the order a post house expects
    let mut order: Vec<usize> = (0..project.tracks.len()).collect();
    order.sort_by_key(|&i| match project.tracks[i].kind {
        TrackKind::Audio => 1,
        _ => 0,
    });
    let mut audio_index = 0usize;
    let mut video_index = 0usize;
    for ti in order {
        let track = &project.tracks[ti];
        let channel = match track.kind {
            TrackKind::Audio => {
                audio_index += 1;
                if audio_index == 1 {
                    "A".to_string()
                } else {
                    format!("A{}", audio_index)
                }
            }
            _ => {
                video_index += 1;
                if video_index == 1 {
                    "V".to_string()
                } else {
                    format!("V{}", video_index)
                }
            }
        };
        let mut clips: Vec<&Clip> = track.clips.iter().collect();
        clips.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
        for c in clips {
            n += 1;
            let reel = reel_name(&c.name);
            let src_in = timecode_full(c.src_in, fps);
            let src_out = timecode_full(c.src_in + c.dur, fps);
            let rec_in = timecode_full(c.start, fps);
            let rec_out = timecode_full(c.start + c.dur, fps);
            writeln!(
                f,
                "{:03}  {:<8} {:<5} C        {} {} {} {}",
                n, reel, channel, src_in, src_out, rec_in, rec_out
            )?;
            writeln!(f, "* FROM CLIP NAME: {}", c.name)?;
            if c.speed != 1.0 {
                writeln!(f, "* SPEED: {:.3}", c.speed)?;
            }
        }
    }
    f.flush()?;
    Ok(n)
}

/// A CMX reel name: up to 8 upper-case characters, no spaces.
fn reel_name(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if out.len() >= 8 {
            break;
        }
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_uppercase());
        } else if ch == ' ' && !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    if out.is_empty() {
        "AX".into()
    } else {
        out
    }
}

pub struct Imported {
    pub events: usize,
    pub title: String,
}

/// Imports a CMX 3600 list onto fresh video and audio tracks. The clips carry
/// their edit points and names; their media has to be relinked afterwards,
/// which is what an EDL is: an offline edit list.
pub fn import(path: &Path, project: &mut Project) -> Option<Imported> {
    let text = std::fs::read_to_string(path).ok()?;
    let fps = project.fps.max(1.0);
    let mut title = String::new();
    let mut events = 0usize;
    // one project track per EDL channel (V, V2, A, A2…), created on demand
    let mut channels: Vec<(String, usize)> = Vec::new();
    // names arrive on the comment line *after* their event, so remember the
    // clip we just made and rename it when the comment shows up
    let mut last_clip: Option<(usize, crate::model::Id)> = None;
    // an EDL replaces an empty timeline: drop tracks that hold nothing
    project.tracks.retain(|t| !t.clips.is_empty());

    for line in text.lines() {
        let line = line.trim_end();
        if let Some(t) = line.strip_prefix("TITLE:") {
            title = t.trim().to_string();
            continue;
        }
        if line.starts_with("FCM:") || line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("* FROM CLIP NAME:") {
            if let Some((ti, id)) = last_clip {
                if let Some(c) = project.tracks.get_mut(ti).and_then(|t| t.clips.iter_mut().find(|c| c.id == id)) {
                    c.name = rest.trim().to_string();
                }
            }
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 8 || !fields[0].chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let channel = fields[2];
        // 0 number · 1 reel · 2 channel · 3 transition · 4 src in · 5 src out
        // · 6 rec in · 7 rec out
        let src_in = match parse_timecode(fields[4], fps) {
            Some(v) => v,
            None => continue,
        };
        let src_out = parse_timecode(fields[5], fps).unwrap_or(src_in);
        let rec_in = match parse_timecode(fields[6], fps) {
            Some(v) => v,
            None => continue,
        };
        let rec_out = match parse_timecode(fields[7], fps) {
            Some(v) => v,
            None => continue,
        };
        let dur = if rec_out > rec_in { rec_out - rec_in } else { src_out - src_in };
        if dur <= 0.0 {
            continue;
        }
        let is_audio = channel.starts_with('A');
        let track = match channels.iter().find(|(c, _)| c == channel) {
            Some((_, i)) => *i,
            None => {
                let kind = if is_audio { TrackKind::Audio } else { TrackKind::Video };
                let n = channels.iter().filter(|(c, _)| c.starts_with('A') == is_audio).count() + 1;
                let name = if is_audio {
                    format!("Audio {}", n)
                } else {
                    format!("Video {}", n)
                };
                let id = project.new_id();
                project.tracks.push(crate::model::Track::new(id, &name, kind));
                let idx = project.tracks.len() - 1;
                channels.push((channel.to_string(), idx));
                idx
            }
        };
        let name = format!("{} {}", fields[1], fields[0]);
        // track index may have shifted if a track was pushed; re-resolve
        let track = track.min(project.tracks.len() - 1);
        let mut clip = Clip::new(
            project.new_id(),
            if is_audio { ClipKind::Audio } else { ClipKind::Video },
            &name,
            rec_in,
            dur,
        );
        clip.src_in = src_in;
        last_clip = Some((track, clip.id));
        project.tracks[track].clips.push(clip);
        project.tracks[track]
            .clips
            .sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
        events += 1;
    }
    if events == 0 {
        return None;
    }
    Some(Imported { events, title })
}
