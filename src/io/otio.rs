//! OpenTimelineIO — the interchange format that is just JSON, so an editor can
//! hand a cut to a pipeline without a vendor in the middle.
//!
//! Written and read here as `Timeline.1` / `Stack.1` / `Track.1` / `Clip.1` /
//! `Gap.1` / `RationalTime.1`, which is the subset every OTIO reader accepts.
//! Time in OTIO is a count of frames at a rate, so nothing is lost to rounding.

use crate::io::json::{self, Json};
use crate::model::{Clip, ClipKind, Project, TrackKind};
use std::path::Path;

fn rt(frames: f64, rate: f64) -> Json {
    let mut j = Json::obj();
    j.set("OTIO_SCHEMA", Json::s("RationalTime.1"));
    j.set("rate", Json::f(rate));
    j.set("value", Json::f(frames));
    j
}

fn range(start: f64, dur: f64, rate: f64) -> Json {
    let mut j = Json::obj();
    j.set("OTIO_SCHEMA", Json::s("TimeRange.1"));
    j.set("start_time", rt(start, rate));
    j.set("duration", rt(dur, rate));
    j
}

fn frames(t: f64, rate: f64) -> f64 {
    (t * rate).round().max(0.0)
}

fn gap(dur: f64, rate: f64) -> Json {
    let mut j = Json::obj();
    j.set("OTIO_SCHEMA", Json::s("Gap.1"));
    j.set("name", Json::s("gap"));
    j.set("source_range", range(0.0, dur, rate));
    j.set("effects", Json::Arr(Vec::new()));
    j.set("markers", Json::Arr(Vec::new()));
    j.set("metadata", Json::Obj(Vec::new()));
    j
}

fn clip_json(c: &Clip, rate: f64) -> Json {
    let mut j = Json::obj();
    j.set("OTIO_SCHEMA", Json::s("Clip.1"));
    j.set("name", Json::s(&c.name));
    j.set(
        "source_range",
        range(frames(c.src_in, rate), frames(c.dur, rate), rate),
    );
    let mut media = Json::obj();
    media.set("OTIO_SCHEMA", Json::s("ExternalReference.1"));
    media.set("name", Json::s(&c.name));
    let url = c
        .name
        .replace(' ', "_")
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '-' || *ch == '.')
        .collect::<String>();
    media.set("target_url", Json::s(&format!("file://media/{}", url)));
    media.set("available_range", range(0.0, frames(c.src_in + c.dur, rate), rate));
    media.set("metadata", Json::Obj(Vec::new()));
    j.set("media_reference", media);
    j.set("effects", Json::Arr(Vec::new()));
    j.set("markers", Json::Arr(Vec::new()));
    j.set("metadata", Json::Obj(Vec::new()));
    j
}

/// Exports the timeline as an OTIO timeline. Returns the clip count.
pub fn export(project: &Project, path: &Path) -> std::io::Result<usize> {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let rate = project.fps.max(1.0);
    let mut tracks: Vec<Json> = Vec::new();
    let mut clips = 0usize;

    for track in &project.tracks {
        let is_audio = track.kind == TrackKind::Audio;
        let mut items: Vec<Json> = Vec::new();
        let mut cursor = 0.0f64;
        let mut sorted: Vec<&Clip> = track.clips.iter().collect();
        sorted.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
        for c in sorted {
            if c.start > cursor + 1e-9 {
                items.push(gap(frames(c.start - cursor, rate), rate));
            }
            items.push(clip_json(c, rate));
            cursor = c.start + c.dur;
            clips += 1;
        }
        if items.is_empty() {
            continue;
        }
        let kind = if is_audio { "Audio" } else { "Video" };
        // keep the track's own name: a round trip should not rename someone's
        // "Overlay" to "Video 2"
        let mut tj = Json::obj();
        tj.set("OTIO_SCHEMA", Json::s("Track.1"));
        tj.set("name", Json::s(&track.name));
        tj.set("kind", Json::s(kind));
        tj.set("children", Json::Arr(items));
        tj.set("source_range", range(0.0, frames(project.duration(), rate), rate));
        tj.set("effects", Json::Arr(Vec::new()));
        tj.set("markers", Json::Arr(Vec::new()));
        tj.set("metadata", Json::Obj(Vec::new()));
        tracks.push(tj);
    }

    let mut stack = Json::obj();
    stack.set("OTIO_SCHEMA", Json::s("Stack.1"));
    stack.set("name", Json::s("tracks"));
    stack.set("children", Json::Arr(tracks));
    stack.set("source_range", range(0.0, frames(project.duration(), rate), rate));
    stack.set("effects", Json::Arr(Vec::new()));
    stack.set("markers", Json::Arr(Vec::new()));
    stack.set("metadata", Json::Obj(Vec::new()));

    let mut root = Json::obj();
    root.set("OTIO_SCHEMA", Json::s("Timeline.1"));
    root.set("name", Json::s(&project.name));
    root.set("global_start_time", rt(0.0, rate));
    root.set("tracks", stack);
    root.set("metadata", Json::Obj(Vec::new()));

    json::write(path, &root)?;
    Ok(clips)
}

pub struct Imported {
    pub clips: usize,
    pub name: String,
}

fn num_of(j: &Json) -> f64 {
    match j {
        Json::Num(v) => *v,
        Json::Str(s) => s.parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn rational(j: Option<&Json>) -> f64 {
    match j {
        Some(v) => num_of(v.get("value").unwrap_or(&Json::Num(0.0))),
        None => 0.0,
    }
}

/// Reads an OTIO timeline, replacing the timeline with its tracks.
pub fn import(path: &Path, project: &mut Project) -> Option<Imported> {
    let root = json::read(path)?;
    let schema = root.get("OTIO_SCHEMA").map(|v| v.as_str().to_string()).unwrap_or_default();
    let timeline = if schema.starts_with("Timeline") {
        root
    } else {
        // a bare Stack or a serialised timeline without the wrapper
        let mut t = Json::obj();
        t.set("name", Json::s("Imported sequence"));
        t.set("tracks", root);
        t
    };
    let name = timeline
        .get("name")
        .map(|v| v.as_str().to_string())
        .unwrap_or_else(|| "Imported sequence".into());
    if !name.is_empty() {
        project.name = name.clone();
    }
    let rate = project.fps.max(1.0);
    let tracks = timeline.get("tracks")?.get("children")?.as_arr().to_vec();
    project.tracks.clear();
    let mut clips = 0usize;
    for (i, t) in tracks.iter().enumerate() {
        let kind_label = t.get("kind").map(|v| v.as_str()).unwrap_or("Video");
        let kind = if kind_label.eq_ignore_ascii_case("audio") {
            TrackKind::Audio
        } else if kind_label.eq_ignore_ascii_case("caption") || kind_label.eq_ignore_ascii_case("text") {
            TrackKind::Caption
        } else {
            TrackKind::Video
        };
        let label = t
            .get("name")
            .map(|v| v.as_str().to_string())
            .unwrap_or_else(|| format!("Track {}", i + 1));
        let id = project.new_id();
        project.tracks.push(crate::model::Track::new(id, &label, kind));
        let idx = project.tracks.len() - 1;
        let mut cursor = 0.0f64;
        for child in t.get("children").map(|v| v.as_arr()).unwrap_or(&[]) {
            let schema = child
                .get("OTIO_SCHEMA")
                .map(|v| v.as_str().to_string())
                .unwrap_or_default();
            let range = child.get("source_range");
            let start = rational(range.and_then(|r| r.get("start_time")));
            let dur = rational(range.and_then(|r| r.get("duration")));
            if schema.starts_with("Gap") {
                cursor += dur / rate;
                continue;
            }
            if !schema.starts_with("Clip") {
                continue;
            }
            let clip_name = child
                .get("name")
                .map(|v| v.as_str().to_string())
                .unwrap_or_else(|| "Clip".into());
            let is_audio = kind == TrackKind::Audio;
            let mut clip = Clip::new(
                project.new_id(),
                if is_audio {
                    ClipKind::Audio
                } else {
                    ClipKind::Video
                },
                &clip_name,
                cursor,
                dur / rate,
            );
            clip.src_in = start / rate;
            project.tracks[idx].clips.push(clip);
            cursor += dur / rate;
            clips += 1;
        }
    }
    Some(Imported { clips, name })
}
