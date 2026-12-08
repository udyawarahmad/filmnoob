//! Final Cut Pro 7 XML (xmeml v4) — the interchange format post houses still
//! use for round trips, because it carries clip names, media paths and every
//! track rather than the flattened list an EDL gives you.
//!
//! Written and read without an XML crate: the document we emit is the small,
//! well-behaved corner of the schema (`sequence` / `media` / `track` /
//! `clipitem`), and the reader walks the same corner.

use crate::model::{Clip, ClipKind, Project, TrackKind};
use std::fmt::Write as _;
use std::io::Write;
use std::path::Path;

/// Frames per second as the schema wants it: a timebase plus an NTSC flag.
fn rate(fps: f64) -> (u32, bool) {
    let ntsc = (fps - 29.97).abs() < 0.02 || (fps - 23.976).abs() < 0.02 || (fps - 59.94).abs() < 0.02;
    let base = if ntsc {
        (fps * 1.001).round() as u32
    } else {
        fps.round() as u32
    };
    (base.max(1), ntsc)
}

fn rate_block(fps: f64, indent: &str) -> String {
    let (base, ntsc) = rate(fps);
    format!(
        "{i}<rate><timebase>{b}</timebase><ntsc>{n}</ntsc></rate>\n",
        i = indent,
        b = base,
        n = if ntsc { "TRUE" } else { "FALSE" }
    )
}

fn frames(t: f64, fps: f64) -> i64 {
    (t * fps).round().max(0.0) as i64
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Exports the whole sequence. Returns the clipitem count.
pub fn export(project: &Project, path: &Path) -> std::io::Result<usize> {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let fps = project.fps.max(1.0);
    let (w, h) = (project.width, project.height);
    let mut x = String::new();
    x.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE xmeml>\n<xmeml version=\"4\">\n");
    let _ = write!(x, "  <sequence id=\"sequence-1\">\n    <name>{}</name>\n", escape(&project.name));
    let duration = project.duration();
    let _ = write!(x, "    <duration>{}</duration>\n", frames(duration, fps));
    x.push_str(&rate_block(fps, "    "));
    let _ = write!(
        x,
        "    <timecode>{}</timecode>\n",
        format!(
            "<rate><timebase>{}</timebase><ntsc>{}</ntsc></rate><string>00:00:00:00</string><frame>0</frame><displayformat>NDF</displayformat>",
            rate(fps).0,
            if rate(fps).1 { "TRUE" } else { "FALSE" }
        )
    );
    x.push_str("    <media>\n");

    let mut n = 0usize;
    let mut video_tracks = 0usize;
    let mut video_open = false;
    for track in &project.tracks {
        if track.kind == TrackKind::Audio {
            continue;
        }
        let mut clips: Vec<&Clip> = track.clips.iter().collect();
        clips.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
        if clips.is_empty() {
            continue;
        }
        if !video_open {
            x.push_str(&format!(
                "      <video>\n        <format><samplecharacteristics><width>{}</width><height>{}</height></samplecharacteristics></format>\n",
                w, h
            ));
            video_open = true;
        }
        video_tracks += 1;
        x.push_str("        <track>\n");
        for c in clips {
            n += 1;
            x.push_str(&clipitem(c, n, fps, w, h, false, video_tracks));
        }
        x.push_str("        </track>\n");
    }
    if video_open {
        x.push_str("      </video>\n");
    }

    let mut audio_tracks = 0usize;
    let mut audio_open = false;
    for track in &project.tracks {
        if track.kind != TrackKind::Audio {
            continue;
        }
        let mut clips: Vec<&Clip> = track.clips.iter().collect();
        clips.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
        if clips.is_empty() {
            continue;
        }
        if !audio_open {
            x.push_str("      <audio>\n        <format><samplecharacteristics><depth>16</depth><samplerate>48000</samplerate></samplecharacteristics></format>\n");
            audio_open = true;
        }
        audio_tracks += 1;
        x.push_str("        <track>\n");
        for c in clips {
            n += 1;
            x.push_str(&clipitem(c, n, fps, w, h, true, audio_tracks));
        }
        x.push_str("        </track>\n");
    }
    if audio_open {
        x.push_str("      </audio>\n");
    }

    x.push_str("    </media>\n  </sequence>\n</xmeml>\n");

    let mut f = std::fs::File::create(path)?;
    f.write_all(x.as_bytes())?;
    f.flush()?;
    Ok(n)
}

fn clipitem(c: &Clip, n: usize, fps: f64, w: u32, h: u32, audio: bool, track_index: usize) -> String {
    let mut s = String::new();
    let start = frames(c.start, fps);
    let end = frames(c.start + c.dur, fps).max(start + 1);
    let src_in = frames(c.src_in, fps);
    let src_out = frames(c.src_in + c.dur, fps).max(src_in + 1);
    let kind = if audio { "audio" } else { "video" };
    let _ = write!(
        s,
        "          <clipitem id=\"clipitem-{n}\">\n            <name>{name}</name>\n            <duration>{dur}</duration>\n",
        n = n,
        name = escape(&c.name),
        dur = end - start
    );
    s.push_str(&rate_block(fps, "            "));
    let _ = write!(
        s,
        "            <start>{}</start>\n            <end>{}</end>\n            <in>{}</in>\n            <out>{}</out>\n",
        start, end, src_in, src_out
    );
    let _ = write!(s, "            <file id=\"file-{n}\">\n              <name>{name}</name>\n", n = n, name = escape(&c.name));
    let url = c
        .asset
        .and_then(|_| Some(format!("file://localhost/{}", c.name.replace(' ', "_"))))
        .unwrap_or_else(|| format!("file://localhost/{}", c.name.replace(' ', "_")));
    let _ = write!(s, "              <pathurl>{}</pathurl>\n", escape(&url));
    s.push_str(&rate_block(fps, "              "));
    let _ = write!(
        s,
        "              <duration>{}</duration>\n",
        src_out.max(end)
    );
    let _ = write!(
        s,
        "              <media>\n                <{kind}>\n                  <samplecharacteristics>\n                    <width>{w}</width><height>{h}</height>\n                  </samplecharacteristics>\n                </{kind}>\n              </media>\n            </file>\n",
        kind = kind,
        w = w,
        h = h
    );
    if audio {
        let _ = write!(
            s,
            "            <sourcetrack><mediatype>audio</mediatype><trackindex>{}</trackindex></sourcetrack>\n",
            track_index
        );
    }
    let _ = write!(s, "            <enabled>{}</enabled>\n", if c.enabled { "TRUE" } else { "FALSE" });
    s.push_str("          </clipitem>\n");
    s
}

pub struct Imported {
    pub clips: usize,
    pub name: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// Removes every `<file …>…</file>` block.
fn strip_files(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0usize;
    while let Some(open) = text[at..].find("<file") {
        let start = at + open;
        let end = match text[start..].find("</file>") {
            Some(e) => start + e + "</file>".len(),
            None => break,
        };
        out.push_str(&text[at..start]);
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

fn tag_text(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{}", tag);
    let start = block.find(&open)?;
    let after = block[start..].find('>')? + start + 1;
    let close = format!("</{}>", tag);
    let end = block[after..].find(&close)? + after;
    Some(decode(block[after..end].trim()))
}

fn decode(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn number(block: &str, tag: &str) -> Option<f64> {
    tag_text(block, tag).and_then(|v| v.parse::<f64>().ok())
}

/// Reads a sequence, replacing the timeline with its tracks. Time positions
/// come from `start`/`end`, so a round trip keeps the cut points exactly.
pub fn import(path: &Path, project: &mut Project) -> Option<Imported> {
    let raw = std::fs::read_to_string(path).ok()?;
    if !raw.contains("<xmeml") {
        return None;
    }
    // A clipitem can carry its own <media><video>…</video></media> describing
    // the source file. Drop those blocks first so the section scan below only
    // sees the sequence's own <video>/<audio> elements.
    let text = strip_files(&raw);
    let fps = project.fps.max(1.0);
    let name = tag_text(&text, "name").unwrap_or_else(|| "Imported sequence".into());
    let width = number(&text, "width").map(|v| v as u32);
    let height = number(&text, "height").map(|v| v as u32);

    if !name.is_empty() {
        project.name = name.clone();
    }
    // a sequence import replaces the cut, like opening a sequence in another
    // editor; the caller keeps an undo snapshot either way
    project.tracks.clear();

    let mut clips = 0usize;
    // Walk the media sections: each <track> element becomes one project track,
    // and each clipitem inside it becomes a clip on that track.
    for (audio, open, close) in [
        (false, "<video>", "</video>"),
        (true, "<audio>", "</audio>"),
    ] {
        let Some(vstart) = text.find(open) else { continue };
        let Some(vend) = text[vstart..].find(close).map(|p| p + vstart) else {
            continue;
        };
        let section = &text[vstart + open.len()..vend];
        let mut at = 0usize;
        let mut count = 0usize;
        while let Some(rel) = section[at..].find("<track>") {
            let tstart = at + rel + "<track>".len();
            let Some(tclose) = section[tstart..].find("</track>") else {
                break;
            };
            let block = &section[tstart..tstart + tclose];
            at = tstart + tclose + "</track>".len();
            count += 1;
            let label = if audio {
                format!("Audio {}", count)
            } else {
                format!("Video {}", count)
            };
            let kind = if audio {
                TrackKind::Audio
            } else {
                TrackKind::Video
            };
            let id = project.new_id();
            project.tracks.push(crate::model::Track::new(id, &label, kind));
            let track_index = project.tracks.len() - 1;

            let mut cat = 0usize;
            while let Some(o) = block[cat..].find("<clipitem") {
                let cstart = cat + o;
                let Some(cc) = block[cstart..].find("</clipitem>") else {
                    break;
                };
                let item = &block[cstart..cstart + cc];
                cat = cstart + cc + "</clipitem>".len();

                let (Some(s), Some(e)) = (number(item, "start"), number(item, "end")) else {
                    continue;
                };
                if e <= s {
                    continue;
                }
                let clip_start = s / fps;
                let dur = (e - s) / fps;
                let src_in = number(item, "in").map(|v| v / fps).unwrap_or(0.0);
                let clip_name = tag_text(item, "name").unwrap_or_else(|| "Clip".into());
                let enabled = tag_text(item, "enabled")
                    .map(|v| v.eq_ignore_ascii_case("TRUE"))
                    .unwrap_or(true);

                let mut clip = Clip::new(
                    project.new_id(),
                    if audio { ClipKind::Audio } else { ClipKind::Video },
                    &clip_name,
                    clip_start,
                    dur,
                );
                clip.src_in = src_in;
                clip.enabled = enabled;
                project.tracks[track_index].clips.push(clip);
                clips += 1;
            }
        }
    }

    for t in &mut project.tracks {
        t.clips.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
    }
    Some(Imported {
        clips,
        name,
        width,
        height,
    })
}
