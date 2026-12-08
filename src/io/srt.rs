//! SubRip (.srt) subtitles — the format every player and every upload form
//! accepts. Written from the caption track, and read back onto it.

use crate::model::{Clip, ClipKind, Project, TextStyle, TrackKind};
use std::io::Write;
use std::path::Path;

/// `00:00:01,240` — SubRip uses a comma before the milliseconds.
fn stamp(t: f64) -> String {
    let t = t.max(0.0);
    let total_ms = (t * 1000.0).round() as u64;
    let ms = total_ms % 1000;
    let s = (total_ms / 1000) % 60;
    let m = (total_ms / 60_000) % 60;
    let h = total_ms / 3_600_000;
    format!("{:02}:{:02}:{:02},{:03}", h, m, s, ms)
}

fn parse_stamp(s: &str) -> Option<f64> {
    let s = s.trim().replace(',', ".");
    let mut parts = s.split(':');
    let h: f64 = parts.next()?.trim().parse().ok()?;
    let m: f64 = parts.next()?.trim().parse().ok()?;
    let sec: f64 = parts.next()?.trim().parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + sec)
}

/// Every caption clip in the project, in time order, as (start, end, text).
fn captions(project: &Project) -> Vec<(f64, f64, String)> {
    let mut out: Vec<(f64, f64, String)> = Vec::new();
    for track in &project.tracks {
        if track.kind != TrackKind::Caption {
            continue;
        }
        for c in &track.clips {
            let text = c.text.content.trim().replace("\r\n", "\n");
            if !text.is_empty() {
                out.push((c.start, c.start + c.dur, text));
            }
        }
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// Writes the caption track as SubRip. Returns the cue count.
pub fn export(project: &Project, path: &Path) -> std::io::Result<usize> {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut f = std::fs::File::create(path)?;
    let cues = captions(project);
    for (i, (start, end, text)) in cues.iter().enumerate() {
        writeln!(f, "{}", i + 1)?;
        writeln!(f, "{} --> {}", stamp(*start), stamp(*end))?;
        writeln!(f, "{}", text)?;
        writeln!(f)?;
    }
    f.flush()?;
    Ok(cues.len())
}

pub struct Imported {
    pub cues: usize,
    /// captions replaced on the existing caption track (or a new one)
    pub track: String,
}

/// Reads SubRip onto the caption track, replacing what is there.
pub fn import(path: &Path, project: &mut Project) -> Option<Imported> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut cues: Vec<(f64, f64, String)> = Vec::new();
    for block in text.split("\n\n") {
        let mut lines = block.lines().filter(|l| !l.trim().is_empty());
        let mut timing: Option<(f64, f64)> = None;
        let mut body = String::new();
        for line in lines.by_ref() {
            if line.contains("-->") && timing.is_none() {
                let mut halves = line.split("-->");
                let a = halves.next().and_then(parse_stamp);
                let b = halves.next().and_then(parse_stamp);
                if let (Some(a), Some(b)) = (a, b) {
                    timing = Some((a, b));
                }
            } else if timing.is_some() {
                if !body.is_empty() {
                    body.push('\n');
                }
                body.push_str(line.trim());
            }
        }
        if let Some((a, b)) = timing {
            if b > a && !body.is_empty() {
                cues.push((a, b, body));
            }
        }
    }
    if cues.is_empty() {
        return None;
    }
    let idx = match project
        .tracks
        .iter()
        .position(|t| t.kind == TrackKind::Caption)
    {
        Some(i) => {
            project.tracks[i].clips.clear();
            i
        }
        None => {
            let id = project.new_id();
            project
                .tracks
                .push(crate::model::Track::new(id, "Captions", TrackKind::Caption));
            project.tracks.len() - 1
        }
    };
    let style: TextStyle = project.caption_style.clone();
    let count = cues.len();
    for (i, (a, b, body)) in cues.into_iter().enumerate() {
        let id = project.new_id();
        let mut clip = Clip::new(id, ClipKind::Caption, &truncate(&body, 28), a, b - a);
        clip.text = style.clone();
        clip.text.content = body;
        clip.caption_index = Some(i);
        project.tracks[idx].clips.push(clip);
    }
    let name = project.tracks[idx].name.clone();
    Some(Imported {
        cues: count,
        track: name,
    })
}

fn truncate(s: &str, n: usize) -> String {
    let line = s.lines().next().unwrap_or("");
    let mut out: String = line.chars().take(n).collect();
    if line.chars().count() > n {
        out.push('…');
    }
    out
}
