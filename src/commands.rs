//! Engine command registry.
//!
//! Every project-changing action in FilmNoob is a **command**: a stable id, a
//! human label, documented typed parameters, an `enabled()` predicate that can
//! explain why it is blocked, and a `run()` that mutates the session. The UI,
//! the CLI (`--commands`, `--exec`), the JSON-lines control channel
//! (`--control`) and the self test all dispatch through this one table, so an
//! agent can drive the editor exactly the way a person does.
//!
//! ```text
//! filmnoob --commands                     list every command
//! filmnoob --exec 'timeline.split'
//! filmnoob --exec 'playhead.seek' --args '{"at": 4.5}'
//! filmnoob --control 9886                 control channel (JSON lines on TCP)
//! ```

use crate::app::App;
use crate::io::json::Json;
use crate::model::{BlendMode, Prop, TrackKind};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Int,
    Float,
    Text,
    Bool,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Int => "int",
            Kind::Float => "float",
            Kind::Text => "string",
            Kind::Bool => "bool",
        }
    }
}

pub struct Param {
    pub name: &'static str,
    pub kind: Kind,
    pub required: bool,
    pub doc: &'static str,
}

/// Typed access to a command's arguments, with friendly errors.
pub struct Args {
    obj: Json,
    /// bare words from a command line, in order (`ui.workspace Colour`)
    pos: Vec<String>,
}

impl Args {
    pub fn new(obj: Json) -> Args {
        Args { obj, pos: Vec::new() }
    }

    pub fn empty() -> Args {
        Args { obj: Json::obj(), pos: Vec::new() }
    }

    /// Builds arguments from `name=value` pairs (used by the CLI).
    pub fn pairs(raw: &[String]) -> Args {
        let mut o = Json::obj();
        let mut pos = Vec::new();
        for item in raw {
            if !item.contains('=') {
                pos.push(item.clone());
                continue;
            }
            if let Some((k, v)) = item.split_once('=') {
                let val = if let Ok(n) = v.parse::<f64>() {
                    Json::f(n)
                } else if v == "true" || v == "false" {
                    Json::b(v == "true")
                } else {
                    Json::s(v)
                };
                o.set(k.trim(), val);
            }
        }
        Args { obj: o, pos }
    }

    /// A named parameter, falling back to the n-th bare word.
    /// A text parameter, falling back to the bare words from index `i` on —
    /// so `clip.effect Film Grain` reads as one name, not two.
    pub fn text_or_pos(&self, k: &str, i: usize) -> Option<String> {
        self.opt_text(k).or_else(|| {
            if i >= self.pos.len() {
                None
            } else {
                Some(self.pos[i..].join(" "))
            }
        })
    }

    /// A numeric parameter, falling back to the n-th bare word.
    pub fn float_or_pos(&self, k: &str, i: usize) -> Option<f64> {
        self.opt_float(k)
            .or_else(|| self.pos.get(i).and_then(|v| v.parse::<f64>().ok()))
    }

    /// Any argument as text: strings as-is, numbers without a trailing `.0`,
    /// booleans as `true`/`false`. Lets `track=3` reach a name-based parameter.
    pub fn text_any(&self, k: &str) -> Option<String> {
        match self.obj.get(k) {
            Some(Json::Str(v)) => Some(v.clone()),
            Some(Json::Num(v)) => Some(if v.fract() == 0.0 {
                format!("{}", *v as i64)
            } else {
                format!("{}", v)
            }),
            Some(Json::Bool(v)) => Some(if *v { "true".into() } else { "false".into() }),
            _ => None,
        }
    }

    fn item(&self, k: &str) -> Option<&Json> {
        self.obj.get(k)
    }

    pub fn has(&self, k: &str) -> bool {
        self.item(k).is_some()
    }

    pub fn int(&self, k: &str) -> Result<i64, String> {
        self.item(k)
            .map(|v| v.as_i64())
            .ok_or_else(|| format!("missing parameter `{}` (int)", k))
    }

    pub fn opt_int(&self, k: &str) -> Option<i64> {
        self.item(k).map(|v| v.as_i64())
    }

    pub fn float(&self, k: &str) -> Result<f64, String> {
        self.item(k)
            .map(|v| v.as_f64())
            .ok_or_else(|| format!("missing parameter `{}` (float)", k))
    }

    pub fn opt_float(&self, k: &str) -> Option<f64> {
        self.item(k).map(|v| v.as_f64())
    }

    pub fn f32(&self, k: &str) -> Result<f32, String> {
        self.float(k).map(|v| v as f32)
    }

    pub fn text(&self, k: &str) -> Result<String, String> {
        self.item(k)
            .map(|v| v.as_str().to_string())
            .ok_or_else(|| format!("missing parameter `{}` (string)", k))
    }

    pub fn opt_text(&self, k: &str) -> Option<String> {
        self.item(k).map(|v| v.as_str().to_string())
    }

    pub fn flag(&self, k: &str) -> bool {
        self.item(k).map(|v| v.as_bool()).unwrap_or(false)
    }

    pub fn opt_flag(&self, k: &str) -> Option<bool> {
        self.item(k).map(|v| v.as_bool())
    }

    pub fn raw(&self) -> &Json {
        &self.obj
    }
}

pub struct Command {
    pub id: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub summary: &'static str,
    pub params: &'static [Param],
    pub enabled: Option<fn(&App) -> Result<(), String>>,
    pub run: fn(&mut App, &Args) -> Result<String, String>,
}

// ------------------------------------------------------------------ params

macro_rules! p {
    ($name:literal, $kind:ident, $doc:literal) => {
        Param { name: $name, kind: Kind::$kind, required: true, doc: $doc }
    };
    (opt $name:literal, $kind:ident, $doc:literal) => {
        Param { name: $name, kind: Kind::$kind, required: false, doc: $doc }
    };
}

// ---------------------------------------------------------------- helpers

fn need_selection(app: &App) -> Result<(), String> {
    if app.selected.is_some() {
        Ok(())
    } else {
        Err("no clip is selected".into())
    }
}

/// Resolves the clip a command acts on: explicit `clip` argument, else the
/// selection.
fn target_clip(app: &App, a: &Args) -> Result<crate::model::Id, String> {
    if let Some(id) = a.opt_int("clip") {
        return Ok(id as crate::model::Id);
    }
    app.selected.ok_or_else(|| "no clip is selected".to_string())
}

fn track_of(app: &App, name: &str) -> Result<usize, String> {
    if let Ok(i) = name.trim().parse::<usize>() {
        if i < app.project.tracks.len() {
            return Ok(i);
        }
        return Err(format!("track index {} is out of range", i));
    }
    app.project
        .tracks
        .iter()
        .position(|t| t.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| format!("no track named `{}`", name))
}

fn track_kind(name: &str) -> Result<TrackKind, String> {
    match name.to_ascii_lowercase().as_str() {
        "video" | "v" => Ok(TrackKind::Video),
        "audio" | "a" => Ok(TrackKind::Audio),
        "text" | "t" => Ok(TrackKind::Text),
        "caption" | "captions" | "c" => Ok(TrackKind::Caption),
        other => Err(format!("unknown track kind `{}`", other)),
    }
}

fn clip_name(app: &App, id: crate::model::Id) -> String {
    app.project
        .clip(id)
        .map(|(_, c)| c.name.clone())
        .unwrap_or_else(|| "?".into())
}

/// Sets a numeric animation property on a clip. Shared by `clip.set` and the
/// inspector sliders.
pub fn set_prop(app: &mut App, id: crate::model::Id, prop: &str, v: f32) -> Result<(), String> {
    let clip = app
        .project
        .clip_mut(id)
        .ok_or_else(|| format!("no clip {}", id))?;
    match prop {
        "opacity" => clip.transform.opacity = v.clamp(0.0, 100.0),
        "positionx" | "posx" | "x" => clip.transform.x = v.clamp(-100.0, 100.0),
        "positiony" | "posy" | "y" => clip.transform.y = v.clamp(-100.0, 100.0),
        "scale" => clip.transform.scale = v.clamp(1.0, 400.0),
        "rotation" | "rotate" => clip.transform.rotation = v,
        "speed" => clip.speed = v.clamp(0.1, 8.0),
        "cropleft" => clip.crop.left = v.clamp(0.0, 90.0),
        "cropright" => clip.crop.right = v.clamp(0.0, 90.0),
        "croptop" => clip.crop.top = v.clamp(0.0, 90.0),
        "cropbottom" => clip.crop.bottom = v.clamp(0.0, 90.0),
        "volume" => clip.audio.volume = v.clamp(0.0, 200.0),
        "pan" => clip.audio.pan = v.clamp(-100.0, 100.0),
        "fadein" => clip.audio.fade_in = v.max(0.0) as f64,
        "fadeout" => clip.audio.fade_out = v.max(0.0) as f64,
        "pitch" => clip.audio.pitch = v.clamp(-12.0, 12.0),
        "denoise" => clip.audio.denoise = v.clamp(0.0, 100.0),
        "ducking" => clip.audio.ducking = v.clamp(0.0, 100.0),
        "exposure" => clip.filters.exposure = v.clamp(-100.0, 100.0),
        "brightness" => clip.filters.brightness = v.clamp(-100.0, 100.0),
        "contrast" => clip.filters.contrast = v.clamp(-100.0, 100.0),
        "saturation" => clip.filters.saturation = v.clamp(-100.0, 100.0),
        "temperature" => clip.filters.temperature = v.clamp(-100.0, 100.0),
        "tint" => clip.filters.tint = v.clamp(-100.0, 100.0),
        "highlights" => clip.filters.highlights = v.clamp(-100.0, 100.0),
        "shadows" => clip.filters.shadows = v.clamp(-100.0, 100.0),
        "vibrance" => clip.filters.vibrance = v.clamp(-100.0, 100.0),
        "sharpen" => clip.filters.sharpen = v.clamp(0.0, 100.0),
        "vignette" => clip.filters.vignette = v.clamp(0.0, 100.0),
        "grain" => clip.filters.grain = v.clamp(0.0, 100.0),
        "blur" => clip.filters.blur = v.clamp(0.0, 100.0),
        "grayscale" => clip.filters.grayscale = v.clamp(0.0, 100.0),
        "invert" => clip.filters.invert = v.clamp(0.0, 100.0),
        "textsize" => clip.text.size = v.clamp(8.0, 400.0),
        "tracking" => clip.text.tracking = v.clamp(-20.0, 60.0),
        "lineheight" => clip.text.line_height = v.clamp(60.0, 220.0),
        "strokewidth" => clip.text.stroke_width = v.clamp(0.0, 20.0),
        "bgopacity" => clip.text.bg_opacity = v.clamp(0.0, 100.0),
        other => return Err(format!("unknown property `{}`", other)),
    }
    Ok(())
}

fn prop_from_name(name: &str) -> Option<Prop> {
    Prop::from_key(&name.to_ascii_lowercase())
}

// ------------------------------------------------------------- the registry

pub static COMMANDS: &[Command] = &[
    // ---------------------------------------------------------- project
    Command {
        id: "project.new",
        group: "project",
        label: "New project",
        summary: "Replaces the open document with an empty project",
        params: &[],
        enabled: None,
        run: |app, _| {
            app.dispatch("new");
            Ok("new project".into())
        },
    },
    Command {
        id: "project.save",
        group: "project",
        label: "Save project",
        summary: "Writes the project JSON to the configured path",
        params: &[p!(opt "path", Text, "destination, default the configured project file")],
        enabled: None,
        run: |app, a| {
            if let Some(p) = a.opt_text("path") {
                let path = std::path::PathBuf::from(p);
                if app.save_project_to(&path) {
                    return Ok(format!("saved · {}", path.display()));
                }
                return Err(format!("could not write {}", path.display()));
            }
            app.save_project();
            Ok(format!("saved · {}", app.status))
        },
    },
    Command {
        id: "project.load",
        group: "project",
        label: "Load project",
        summary: "Reads the project JSON back from disk",
        params: &[p!(opt "path", Text, "source, default the configured project file")],
        enabled: None,
        run: |app, a| {
            if let Some(p) = a.opt_text("path") {
                let path = std::path::PathBuf::from(p);
                return if app.load_project_from(&path) {
                    Ok(format!("loaded {} clips", project_stats(app).1))
                } else {
                    Err(format!("no readable project at {}", path.display()))
                };
            }
            if app.load_project() {
                Ok(format!("loaded {} clips", project_stats(app).1))
            } else {
                Err("no readable project file".into())
            }
        },
    },
    Command {
        id: "project.demo",
        group: "project",
        label: "Load demo project",
        summary: "Replaces the document with the built-in Neon Drift demo",
        params: &[],
        enabled: None,
        run: |app, _| {
            app.project = crate::app::demo_project();
            app.history = Default::default();
            app.selected = None;
            app.playhead = 3.2;
            app.invalidate_preview();
            Ok(format!("demo · {} clips", project_stats(app).1))
        },
    },
    Command {
        id: "project.setAspect",
        group: "project",
        label: "Set sequence size",
        summary: "Sets the exported frame size in pixels",
        params: &[
            p!("width", Int, "frame width"),
            p!("height", Int, "frame height"),
        ],
        enabled: None,
        run: |app, a| {
            let w = a.int("width")?.clamp(16, 8192) as u32;
            let h = a.int("height")?.clamp(16, 8192) as u32;
            app.push_undo();
            app.project.width = w;
            app.project.height = h;
            app.invalidate_preview();
            Ok(format!("sequence {}×{}", w, h))
        },
    },
    Command {
        id: "project.setFps",
        group: "project",
        label: "Set frame rate",
        summary: "Sets the sequence frame rate",
        params: &[p!("fps", Float, "frames per second")],
        enabled: None,
        run: |app, a| {
            let fps = a.float("fps")?.clamp(1.0, 240.0);
            app.project.fps = fps;
            Ok(format!("{:.3} fps", fps))
        },
    },
    Command {
        id: "project.autosave",
        group: "project",
        label: "Write autosave",
        summary: "Writes the working document to the autosave slot",
        params: &[],
        enabled: None,
        run: |app, _| {
            if app.write_autosave() {
                Ok(format!("autosave · {} clips", project_stats(app).1))
            } else {
                Err("could not write the autosave slot".into())
            }
        },
    },
    Command {
        id: "project.recover",
        group: "project",
        label: "Resolve recovered work",
        summary: "Keeps or discards unsaved work found on launch",
        params: &[p!("action", Text, "keep | discard")],
        enabled: None,
        run: |app, a| {
            let action = a.text_or_pos("action", 0).unwrap_or_default();
            if app.recover.is_none() {
                return Err("nothing to recover".into());
            }
            match action.as_str() {
                "keep" => {
                    app.recover_keep();
                    Ok("recovered work kept".into())
                }
                "discard" => {
                    app.recover_discard();
                    Ok("recovered work discarded".into())
                }
                other => Err(format!("unknown action `{}` (keep | discard)", other)),
            }
        },
    },
    Command {
        id: "project.summary",
        group: "project",
        label: "Describe project",
        summary: "Returns name, sequence size, duration, tracks and assets",
        params: &[],
        enabled: None,
        run: |app, _| Ok(summary(app).dump()),
    },
    // --------------------------------------------------------- timeline
    Command {
        id: "edit.copy",
        group: "edit",
        label: "Copy clip",
        summary: "Duplicates the selected clip just after itself",
        params: &[],
        enabled: Some(need_selection),
        run: |app, _| {
            app.dispatch("copy");
            Ok("copied".into())
        },
    },
    Command {
        id: "edit.paste",
        group: "edit",
        label: "Paste clip",
        summary: "Pastes the copied clip at the playhead",
        params: &[],
        enabled: None,
        run: |app, _| {
            app.dispatch("paste");
            Ok("pasted".into())
        },
    },
    Command {
        id: "view.snap",
        group: "view",
        label: "Toggle snapping",
        summary: "Turns magnetic snapping on the timeline on or off",
        params: &[],
        enabled: None,
        run: |app, _| {
            app.dispatch("toggle-snap");
            Ok(format!("snap {}", if app.timeline.snap { "on" } else { "off" }))
        },
    },
    Command {
        id: "view.safe",
        group: "view",
        label: "Toggle safe areas",
        summary: "Shows or hides the action and title safe guides in the monitor",
        params: &[],
        enabled: None,
        run: |app, _| {
            app.dispatch("toggle-safe");
            Ok(format!("safe areas {}", if app.preview.safe { "on" } else { "off" }))
        },
    },
    Command {
        id: "view.keyframes",
        group: "view",
        label: "Toggle keyframe lane",
        summary: "Shows or hides keyframe tracks under the timeline clips",
        params: &[],
        enabled: None,
        run: |app, _| {
            app.dispatch("toggle-keyframes");
            Ok(format!("keyframes {}", if app.timeline.show_keyframes { "shown" } else { "hidden" }))
        },
    },
    Command {
        id: "timeline.renameTrack",
        group: "timeline",
        label: "Rename track",
        summary: "Renames a track by index",
        params: &[p!("track", Int, "track index, 0-based"), p!("name", Text, "new name")],
        enabled: None,
        run: |app, a| {
            let i = a.int("track").unwrap_or(0).max(0) as usize;
            let name = a.text_or_pos("name", 1).unwrap_or_default();
            if i >= app.project.tracks.len() {
                return Err(format!("no track {}", i));
            }
            if name.is_empty() {
                return Err("name is required".into());
            }
            app.push_undo();
            app.project.tracks[i].name = name.clone();
            app.dirty = true;
            Ok(format!("track {} renamed to {}", i, name))
        },
    },
    Command {
        id: "clip.effect",
        group: "clip",
        label: "Apply effect",
        summary: "Applies a named visual effect to the selected clip",
        params: &[p!("name", Text, "effect name, see asset.effects")],
        enabled: Some(need_selection),
        run: |app, a| {
            let name = a.text_or_pos("name", 0).unwrap_or_default();
            if !crate::ui::browser::EFFECTS.iter().any(|e| e.0 == name) {
                let known: Vec<&str> = crate::ui::browser::EFFECTS.iter().map(|e| e.0).collect();
                return Err(format!("unknown effect `{}` (one of: {})", name, known.join(", ")));
            }
            app.dispatch(&format!("effect:{}", name));
            Ok(format!("effect {} applied", name))
        },
    },
    Command {
        id: "file.exportOTIO",
        group: "project",
        label: "Export timeline (OTIO)",
        summary: "Writes the timeline as OpenTimelineIO JSON next to the project file",
        params: &[p!(opt "path", Text, "destination, default <project>.otio")],
        enabled: None,
        run: |app, a| {
            let path = a
                .opt_text("path")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| app.project_file().with_extension("otio"));
            app.export_otio_to(&path)
                .ok_or_else(|| format!("could not write {}", path.display()))
        },
    },
    Command {
        id: "file.importOTIO",
        group: "project",
        label: "Import timeline (OTIO)",
        summary: "Replaces the timeline with an OpenTimelineIO sequence",
        params: &[p!(opt "path", Text, "source, default <project>.otio")],
        enabled: None,
        run: |app, a| {
            let path = a
                .opt_text("path")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| app.project_file().with_extension("otio"));
            app.import_otio_from(&path)
                .ok_or_else(|| format!("no readable OTIO timeline at {}", path.display()))
        },
    },
    Command {
        id: "file.exportSRT",
        group: "project",
        label: "Export subtitles (SRT)",
        summary: "Writes the caption track as SubRip next to the project file",
        params: &[p!(opt "path", Text, "destination, default <project>.srt")],
        enabled: None,
        run: |app, a| {
            let path = a
                .opt_text("path")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| app.project_file().with_extension("srt"));
            app.export_srt_to(&path)
                .ok_or_else(|| format!("could not write {}", path.display()))
        },
    },
    Command {
        id: "file.importSRT",
        group: "project",
        label: "Import subtitles (SRT)",
        summary: "Replaces the caption track with the cues of an .srt file",
        params: &[p!(opt "path", Text, "source, default <project>.srt")],
        enabled: None,
        run: |app, a| {
            let path = a
                .opt_text("path")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| app.project_file().with_extension("srt"));
            app.import_srt_from(&path)
                .ok_or_else(|| format!("no readable subtitles at {}", path.display()))
        },
    },
    Command {
        id: "file.exportXML",
        group: "project",
        label: "Export sequence (FCP7 XML)",
        summary: "Writes the timeline as Final Cut Pro 7 xmeml next to the project file",
        params: &[p!(opt "path", Text, "destination, default <project>.xml")],
        enabled: None,
        run: |app, a| {
            let path = a
                .opt_text("path")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| app.project_file().with_extension("xml"));
            app.export_xml_to(&path)
                .ok_or_else(|| format!("could not write {}", path.display()))
        },
    },
    Command {
        id: "file.importXML",
        group: "project",
        label: "Import sequence (FCP7 XML)",
        summary: "Replaces the timeline with the clips of an xmeml sequence",
        params: &[p!(opt "path", Text, "source, default <project>.xml")],
        enabled: None,
        run: |app, a| {
            let path = a
                .opt_text("path")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| app.project_file().with_extension("xml"));
            app.import_xml_from(&path)
                .ok_or_else(|| format!("no readable xmeml at {}", path.display()))
        },
    },
    Command {
        id: "media.probe",
        group: "asset",
        label: "Probe a media file",
        summary: "Reads a PNG, JPEG, WAV or MJPEG AVI back and reports what it holds",
        params: &[
            p!("path", Text, "file to read"),
            p!(opt "out", Text, "write the first decoded frame to this PNG"),
        ],
        enabled: None,
        run: |app, a| {
            let path = std::path::PathBuf::from(a.text_or_pos("path", 0).unwrap_or_default());
            let ext = path
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {}", path.display(), e))?;
            let (what, img) = match ext.as_str() {
                "png" => (
                    "png".to_string(),
                    crate::io::png::decode_png(&bytes),
                ),
                "jpg" | "jpeg" => ("jpeg".to_string(), crate::io::jpegdec::decode(&bytes)),
                "avi" => {
                    let idx = crate::io::avi::index(&path)
                        .ok_or_else(|| format!("{} is not a readable MJPEG AVI", path.display()))?;
                    let first = idx
                        .frames
                        .first()
                        .and_then(|(off, len)| crate::io::avi::frame_at(&path, *off, *len));
                    if let (Some(out), Some(f)) = (a.opt_text("out"), first.as_ref()) {
                        crate::io::png::save_png(std::path::Path::new(&out), f.w, f.h, &f.rgba)
                            .map_err(|e| format!("write: {}", e))?;
                    }
                    let mean = first
                        .as_ref()
                        .map(|f| {
                            let n = (f.w * f.h).max(1);
                            let sum: u64 = f
                                .rgba
                                .chunks_exact(4)
                                .map(|p| p[0] as u64 + p[1] as u64 + p[2] as u64)
                                .sum();
                            sum as f64 / (n as f64 * 3.0)
                        })
                        .unwrap_or(0.0);
                    return Ok(format!(
                        "avi · {}×{} · {:.2} fps · {} frames · {:.2}s · {} audio bytes · first frame mean {:.0}",
                        idx.width,
                        idx.height,
                        idx.fps,
                        idx.frames.len(),
                        idx.frames.len() as f64 / idx.fps.max(0.001),
                        idx.pcm.len(),
                        mean
                    ));
                }
                "wav" => {
                    let buf = crate::io::wav::decode_wav(&bytes)
                        .ok_or_else(|| format!("{} is not a readable WAV", path.display()))?;
                    let secs = buf.samples.len() as f64 / (buf.sample_rate as f64 * buf.channels.max(1) as f64);
                    return Ok(format!(
                        "wav · {} Hz · {} ch · {:.2}s · peak {:.3}",
                        buf.sample_rate,
                        buf.channels,
                        secs,
                        buf.samples.iter().fold(0.0f32, |acc, v| acc.max(v.abs()))
                    ));
                }
                other => return Err(format!("do not know the format `{}`", other)),
            };
            let img = img.ok_or_else(|| format!("could not decode {}", path.display()))?;
            if let Some(out) = a.opt_text("out") {
                crate::io::png::save_png(std::path::Path::new(&out), img.w, img.h, &img.rgba)
                    .map_err(|e| format!("write: {}", e))?;
            }
            let n = (img.w * img.h).max(1);
            let mean: f64 = img
                .rgba
                .chunks_exact(4)
                .map(|p| p[0] as f64 + p[1] as f64 + p[2] as f64)
                .sum::<f64>()
                / (n as f64 * 3.0);
            let _ = app;
            Ok(format!("{} · {}×{} · mean {:.0}", what, img.w, img.h, mean))
        },
    },
    Command {
        id: "timeline.split",
        group: "timeline",
        label: "Split at playhead",
        summary: "Splits every unlocked clip under the playhead",
        params: &[],
        enabled: Some(need_selection),
        run: |app, _| {
            app.split_at_playhead();
            Ok(app.status.clone())
        },
    },
    Command {
        id: "timeline.delete",
        group: "timeline",
        label: "Delete clip",
        summary: "Removes the selected clip, leaving a gap",
        params: &[],
        enabled: Some(need_selection),
        run: |app, _| {
            app.delete_selected();
            Ok(app.status.clone())
        },
    },
    Command {
        id: "timeline.rippleDelete",
        group: "timeline",
        label: "Ripple delete",
        summary: "Removes the selected clip and closes the gap",
        params: &[],
        enabled: Some(need_selection),
        run: |app, _| {
            app.ripple_delete();
            Ok(app.status.clone())
        },
    },
    Command {
        id: "timeline.duplicate",
        group: "timeline",
        label: "Duplicate clip",
        summary: "Copies the selection in place after itself",
        params: &[],
        enabled: Some(need_selection),
        run: |app, _| {
            app.duplicate_selected();
            Ok(app.status.clone())
        },
    },
    Command {
        id: "timeline.freeze",
        group: "timeline",
        label: "Freeze frame",
        summary: "Holds the frame under the playhead for the clip duration",
        params: &[],
        enabled: Some(need_selection),
        run: |app, _| {
            app.freeze_frame();
            Ok(app.status.clone())
        },
    },
    Command {
        id: "timeline.trimStart",
        group: "timeline",
        label: "Trim in to playhead",
        summary: "Moves the clip's in point to the playhead",
        params: &[],
        enabled: Some(need_selection),
        run: |app, _| {
            app.trim_start_to_playhead();
            Ok(app.status.clone())
        },
    },
    Command {
        id: "timeline.trimEnd",
        group: "timeline",
        label: "Trim out to playhead",
        summary: "Moves the clip's out point to the playhead",
        params: &[],
        enabled: Some(need_selection),
        run: |app, _| {
            app.trim_end_to_playhead();
            Ok(app.status.clone())
        },
    },
    Command {
        id: "timeline.place",
        group: "timeline",
        label: "Place asset on a track",
        summary: "Inserts a media asset at a time on a track and selects it",
        params: &[
            p!("asset", Int, "asset id"),
            p!("track", Text, "track name or index"),
            p!(opt "at", Float, "start time in seconds, default playhead"),
        ],
        enabled: None,
        run: |app, a| {
            let asset = a.int("asset")? as crate::model::Id;
            let track = track_of(app, &a.text_any("track").or_else(|| a.text_or_pos("track", 0)).unwrap_or_default())?;
            if app.project.asset(asset).is_none() {
                return Err(format!("no asset {}", asset));
            }
            let at = a.opt_float("at").unwrap_or(app.playhead);
            match app.insert_asset(asset, track, at) {
                Some(id) => Ok(format!("placed clip {} ({})", id, clip_name(app, id))),
                None => Err("the asset could not be placed".into()),
            }
        },
    },
    Command {
        id: "timeline.move",
        group: "timeline",
        label: "Move clip",
        summary: "Moves a clip to another track and/or start time",
        params: &[
            p!(opt "clip", Int, "clip id, default selection"),
            p!(opt "track", Text, "destination track"),
            p!(opt "at", Float, "new start time in seconds"),
        ],
        enabled: None,
        run: |app, a| {
            let id = target_clip(app, a)?;
            let from = app.project.track_of_clip(id).ok_or("clip is not on a track")?;
            let to = match a.opt_text("track") {
                Some(t) => track_of(app, &t)?,
                None => from,
            };
            let at = a.opt_float("at");
            app.push_undo();
            let pos = app.project.tracks[from]
                .clips
                .iter()
                .position(|c| c.id == id)
                .ok_or("clip vanished")?;
            let mut clip = app.project.tracks[from].clips.remove(pos);
            if let Some(t) = at {
                clip.start = t.max(0.0);
            }
            clip.start = clip.start.max(0.0);
            app.project.tracks[to].clips.push(clip);
            app.project.tracks[to].clips.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap());
            app.select(Some(id));
            app.invalidate_preview();
            Ok(format!("clip {} on track {} at {:.3}s", id, to, app.project.clip(id).unwrap().1.start))
        },
    },
    Command {
        id: "timeline.select",
        group: "timeline",
        label: "Select clip",
        summary: "Selects a clip by id",
        params: &[p!("clip", Int, "clip id")],
        enabled: None,
        run: |app, a| {
            let id = a.int("clip")? as crate::model::Id;
            if app.project.clip(id).is_none() {
                return Err(format!("no clip {}", id));
            }
            app.select(Some(id));
            Ok(format!("selected {} ({})", id, clip_name(app, id)))
        },
    },
    Command {
        id: "timeline.selectAt",
        group: "timeline",
        label: "Select clip under playhead",
        summary: "Selects the topmost clip under the playhead",
        params: &[],
        enabled: None,
        run: |app, _| {
            let t = app.playhead;
            let mut found = None;
            // topmost visual clip wins; audio only if nothing else is under it
            for want_audio in [false, true] {
                for track in app.project.tracks.iter().rev() {
                    let is_audio = track.kind == TrackKind::Audio;
                    if is_audio != want_audio {
                        continue;
                    }
                    if let Some(c) = track
                        .clips
                        .iter()
                        .find(|c| t >= c.start && t < c.start + c.dur)
                    {
                        found = Some((c.id, c.name.clone()));
                        break;
                    }
                }
                if found.is_some() {
                    break;
                }
            }
            match found {
                Some((id, name)) => {
                    app.select(Some(id));
                    Ok(format!("selected {} ({})", id, name))
                }
                None => Err("nothing under the playhead".into()),
            }
        },
    },
    Command {
        id: "timeline.addTrack",
        group: "timeline",
        label: "Add track",
        summary: "Adds a video, audio, text or caption track",
        params: &[p!("kind", Text, "video | audio | text | caption")],
        enabled: None,
        run: |app, a| {
            let kind = track_kind(&a.text("kind")?)?;
            app.add_track(kind);
            Ok(format!("{} tracks", app.project.tracks.len()))
        },
    },
    Command {
        id: "timeline.removeTrack",
        group: "timeline",
        label: "Delete track",
        summary: "Removes a track and its clips",
        params: &[p!("track", Text, "track name or index")],
        enabled: None,
        run: |app, a| {
            let idx = track_of(app, &a.text_any("track").or_else(|| a.text_or_pos("track", 0)).unwrap_or_default())?;
            app.delete_track(idx);
            Ok(format!("{} tracks left", app.project.tracks.len()))
        },
    },
    Command {
        id: "timeline.moveTrack",
        group: "timeline",
        label: "Reorder track",
        summary: "Moves a track up or down",
        params: &[
            p!("track", Text, "track name or index"),
            p!(opt "dir", Int, "-1 up, 1 down"),
        ],
        enabled: None,
        run: |app, a| {
            let idx = track_of(app, &a.text_any("track").or_else(|| a.text_or_pos("track", 0)).unwrap_or_default())?;
            let dir = a.opt_int("dir").unwrap_or(-1) as i32;
            app.move_track(idx, if dir < 0 { -1 } else { 1 });
            Ok(format!("track {} moved {}", idx, if dir < 0 { "up" } else { "down" }))
        },
    },
    Command {
        id: "timeline.setTrackFlag",
        group: "timeline",
        label: "Mute, hide or lock a track",
        summary: "Sets a boolean flag on a track",
        params: &[
            p!("track", Text, "track name or index"),
            p!("flag", Text, "muted | hidden | locked"),
            p!("value", Bool, "true or false"),
        ],
        enabled: None,
        run: |app, a| {
            let idx = track_of(app, &a.text_any("track").or_else(|| a.text_or_pos("track", 0)).unwrap_or_default())?;
            let flag = a.text("flag")?;
            let v = a.flag("value");
            app.push_undo();
            let tr = &mut app.project.tracks[idx];
            match flag.as_str() {
                "muted" => tr.muted = v,
                "hidden" => tr.hidden = v,
                "locked" => tr.locked = v,
                other => return Err(format!("unknown flag `{}`", other)),
            }
            app.invalidate_preview();
            Ok(format!("{} {} = {}", app.project.tracks[idx].name, flag, v))
        },
    },
    Command {
        id: "timeline.setTrackVolume",
        group: "timeline",
        label: "Track volume",
        summary: "Sets an audio track's fader in percent",
        params: &[
            p!("track", Text, "track name or index"),
            p!("value", Float, "0-200"),
        ],
        enabled: None,
        run: |app, a| {
            let idx = track_of(app, &a.text_any("track").or_else(|| a.text_or_pos("track", 0)).unwrap_or_default())?;
            let v = a.float("value")?.clamp(0.0, 200.0) as f32;
            app.push_undo();
            app.project.tracks[idx].volume = v;
            Ok(format!("{} · {:.0}%", app.project.tracks[idx].name, v))
        },
    },
    Command {
        id: "timeline.clearGap",
        group: "timeline",
        label: "Close gap under playhead",
        summary: "Slides every following clip on the track back to the playhead",
        params: &[p!("track", Text, "track name or index")],
        enabled: None,
        run: |app, a| {
            let idx = track_of(app, &a.text_any("track").or_else(|| a.text_or_pos("track", 0)).unwrap_or_default())?;
            app.push_undo();
            let t = app.playhead;
            let mut moved = 0;
            for c in app.project.tracks[idx].clips.iter_mut() {
                if c.start > t {
                    let shift = c.start - t;
                    c.start -= shift;
                    moved += 1;
                }
            }
            app.invalidate_preview();
            Ok(format!("{} clips pulled back", moved))
        },
    },
    // --------------------------------------------------------- playback
    Command {
        id: "playback.play",
        group: "playback",
        label: "Play",
        summary: "Starts playback from the playhead",
        params: &[],
        enabled: None,
        run: |app, _| {
            app.playing = true;
            Ok(format!("playing from {:.3}s", app.playhead))
        },
    },
    Command {
        id: "playback.pause",
        group: "playback",
        label: "Pause",
        summary: "Stops playback",
        params: &[],
        enabled: None,
        run: |app, _| {
            app.playing = false;
            Ok(format!("paused at {:.3}s", app.playhead))
        },
    },
    Command {
        id: "playback.toggle",
        group: "playback",
        label: "Toggle playback",
        summary: "Plays or pauses",
        params: &[],
        enabled: None,
        run: |app, _| {
            app.toggle_play();
            Ok(if app.playing { "playing".into() } else { "paused".into() })
        },
    },
    Command {
        id: "playhead.seek",
        group: "playback",
        label: "Seek",
        summary: "Sets the playhead to a time in seconds",
        params: &[p!("at", Float, "time in seconds")],
        enabled: None,
        run: |app, a| {
            let at = a
                .float_or_pos("at", 0)
                .ok_or_else(|| "missing parameter `at` (seconds)".to_string())?
                .max(0.0);
            app.set_playhead(at);
            Ok(format!("{:.3}s", app.playhead))
        },
    },
    Command {
        id: "playhead.step",
        group: "playback",
        label: "Step frames",
        summary: "Moves the playhead by whole frames",
        params: &[p!("frames", Int, "signed frame count")],
        enabled: None,
        run: |app, a| {
            let n = a.int("frames")? as i64;
            app.step_frame(n.signum() as i32);
            for _ in 1..n.abs() {
                app.step_frame(n.signum() as i32);
            }
            Ok(format!("{:.3}s", app.playhead))
        },
    },
    Command {
        id: "marker.add",
        group: "playback",
        label: "Add marker",
        summary: "Drops a marker at the playhead",
        params: &[],
        enabled: None,
        run: |app, _| {
            app.add_marker();
            Ok(format!("{} markers", app.project.markers.len()))
        },
    },
    // ------------------------------------------------------------ clip
    Command {
        id: "clip.set",
        group: "clip",
        label: "Set a clip property",
        summary: "Sets any animatable property (opacity, scale, exposure, volume…)",
        params: &[
            p!(opt "clip", Int, "clip id, default selection"),
            p!("prop", Text, "property name"),
            p!("value", Float, "new value"),
        ],
        enabled: None,
        run: |app, a| {
            let id = target_clip(app, a)?;
            let prop = a.text("prop")?;
            let v = a.f32("value")?;
            app.push_undo();
            set_prop(app, id, &prop, v)?;
            app.invalidate_preview();
            Ok(format!("{} · {} = {:.3}", clip_name(app, id), prop, v))
        },
    },
    Command {
        id: "clip.get",
        group: "clip",
        label: "Read a clip",
        summary: "Returns every property of a clip as JSON",
        params: &[p!(opt "clip", Int, "clip id, default selection")],
        enabled: None,
        run: |app, a| {
            let id = target_clip(app, a)?;
            clip_json(app, id).map(|j| j.dump()).ok_or_else(|| format!("no clip {}", id))
        },
    },
    Command {
        id: "clip.setBlend",
        group: "clip",
        label: "Blend mode",
        summary: "Sets the compositing blend mode",
        params: &[
            p!(opt "clip", Int, "clip id, default selection"),
            p!("mode", Text, "normal | screen | multiply | overlay | add | lighten"),
        ],
        enabled: None,
        run: |app, a| {
            let id = target_clip(app, a)?;
            let name = a.text("mode")?;
            let mode = BlendMode::all()
                .into_iter()
                .find(|m| format!("{:?}", m).eq_ignore_ascii_case(&name) || m.label().eq_ignore_ascii_case(&name))
                .ok_or_else(|| format!("unknown blend mode `{}`", name))?;
            app.push_undo();
            if let Some(c) = app.project.clip_mut(id) {
                c.blend = mode;
            }
            app.invalidate_preview();
            Ok(format!("{} · {}", clip_name(app, id), mode.label()))
        },
    },
    Command {
        id: "clip.rotate",
        group: "clip",
        label: "Rotate 90°",
        summary: "Rotates the selected clip a quarter turn",
        params: &[],
        enabled: Some(need_selection),
        run: |app, _| {
            app.rotate_clip();
            Ok(app.status.clone())
        },
    },
    Command {
        id: "clip.mirror",
        group: "clip",
        label: "Mirror",
        summary: "Flips the selected clip horizontally",
        params: &[],
        enabled: Some(need_selection),
        run: |app, _| {
            app.mirror_clip();
            Ok(app.status.clone())
        },
    },
    Command {
        id: "clip.reverse",
        group: "clip",
        label: "Reverse",
        summary: "Plays the selected clip backwards",
        params: &[],
        enabled: Some(need_selection),
        run: |app, _| {
            app.reverse_clip();
            Ok(app.status.clone())
        },
    },
    Command {
        id: "clip.reset",
        group: "clip",
        label: "Reset transform and colour",
        summary: "Clears transform, crop, filters and keyframes on the selection",
        params: &[],
        enabled: Some(need_selection),
        run: |app, _| {
            app.dispatch("reset-visual");
            Ok(app.status.clone())
        },
    },
    Command {
        id: "keyframe.add",
        group: "clip",
        label: "Add keyframe",
        summary: "Keys a property at the playhead",
        params: &[p!("prop", Text, "positionx, scale, opacity, volume…")],
        enabled: None,
        run: |app, a| {
            let name = a.text("prop")?;
            let prop = prop_from_name(&name).ok_or_else(|| format!("no keyframable property `{}`", name))?;
            app.add_keyframe(prop);
            Ok(format!("{} keyframes", app.selected_clip().map(|c| c.keyframes.len()).unwrap_or(0)))
        },
    },
    Command {
        id: "keyframe.remove",
        group: "clip",
        label: "Remove keyframe",
        summary: "Removes the keyframe at the playhead",
        params: &[p!("prop", Text, "property name")],
        enabled: Some(need_selection),
        run: |app, a| {
            let name = a.text("prop")?;
            let prop = prop_from_name(&name).ok_or_else(|| format!("no keyframable property `{}`", name))?;
            app.remove_keyframe(prop);
            Ok("keyframe removed".into())
        },
    },
    // ---------------------------------------------------------- colour
    Command {
        id: "colour.preset",
        group: "colour",
        label: "Apply a look",
        summary: "Applies one of the built-in colour looks to the selection",
        params: &[p!("name", Text, "look name, see `colour.looks`")],
        enabled: Some(need_selection),
        run: |app, a| {
            let name = a.text("name")?;
            app.apply_color_preset(&name);
            Ok(app.status.clone())
        },
    },
    Command {
        id: "colour.looks",
        group: "colour",
        label: "List looks",
        summary: "Lists the built-in looks and saved presets",
        params: &[],
        enabled: None,
        run: |app, _| {
            let mut s = String::new();
            for (n, _) in app.project.color_presets.iter() {
                s.push_str(n);
                s.push('\n');
            }
            Ok(s.trim_end().to_string())
        },
    },
    // ------------------------------------------------------------ text
    Command {
        id: "text.add",
        group: "text",
        label: "Add a title",
        summary: "Adds a title preset at the playhead",
        params: &[p!(opt "preset", Int, "preset index, default 0")],
        enabled: None,
        run: |app, a| {
            let i = a.opt_int("preset").unwrap_or(0).max(0) as usize;
            let at = app.playhead;
            app.add_text_clip(i, at);
            Ok(app.status.clone())
        },
    },
    Command {
        id: "text.set",
        group: "text",
        label: "Edit title text",
        summary: "Replaces the text content of the selected title",
        params: &[p!("content", Text, "the new text")],
        enabled: Some(need_selection),
        run: |app, a| {
            let content = a.text("content")?;
            app.push_undo();
            if let Some(c) = app.selected_clip_mut() {
                c.text.content = content.clone();
            }
            app.invalidate_preview();
            Ok(format!("text = \"{}\"", content))
        },
    },
    Command {
        id: "text.style",
        group: "text",
        label: "Style title",
        summary: "Sets size, alignment, tracking or a colour",
        params: &[
            p!(opt "size", Float, "point size"),
            p!(opt "tracking", Float, "-20 to 60"),
            p!(opt "align", Text, "left | center | right"),
            p!(opt "colour", Text, "#rrggbb"),
        ],
        enabled: Some(need_selection),
        run: |app, a| {
            app.push_undo();
            if let Some(c) = app.selected_clip_mut() {
                if let Some(v) = a.opt_float("size") {
                    c.text.size = v.clamp(8.0, 400.0) as f32;
                }
                if let Some(v) = a.opt_float("tracking") {
                    c.text.tracking = v as f32;
                }
                if let Some(v) = a.opt_text("align") {
                    c.text.align = match v.as_str() {
                        "left" => crate::model::TextAlign::Left,
                        "right" => crate::model::TextAlign::Right,
                        _ => crate::model::TextAlign::Center,
                    };
                }
                if let Some(v) = a.opt_text("colour") {
                    if let Some(rgb) = parse_hex(&v) {
                        c.text.color = rgb;
                    }
                }
            }
            app.invalidate_preview();
            Ok("title styled".into())
        },
    },
    // ------------------------------------------------------------ audio
    Command {
        id: "audio.mute",
        group: "audio",
        label: "Mute or unmute",
        summary: "Toggles mute on a track",
        params: &[
            p!("track", Text, "track name or index"),
            p!(opt "value", Bool, "explicit state"),
        ],
        enabled: None,
        run: |app, a| {
            let idx = track_of(app, &a.text_any("track").or_else(|| a.text_or_pos("track", 0)).unwrap_or_default())?;
            let v = a.opt_flag("value").unwrap_or(!app.project.tracks[idx].muted);
            app.push_undo();
            app.project.tracks[idx].muted = v;
            Ok(format!("{} muted = {}", app.project.tracks[idx].name, v))
        },
    },
    Command {
        id: "audio.loudness",
        group: "audio",
        label: "Measure loudness",
        summary: "BS.1770 momentary, short-term and integrated loudness at the playhead",
        params: &[p!(opt "window", Float, "seconds of audio to measure, default 3")],
        enabled: None,
        run: |app, a| {
            let win = a.opt_float("window").unwrap_or(3.0).clamp(0.1, 30.0);
            let from = (app.playhead - win).max(0.0);
            let to = app.playhead.max(from + 0.1);
            let mix = crate::engine::mix_audio(&app.project, 48000, from, to);
            let l = crate::engine::loudness(&mix, 48000);
            Ok(format!(
                "M {:.1} · S {:.1} · I {:.1} LUFS · peak {:.1} dBFS",
                l.momentary, l.short_term, l.integrated, l.peak
            ))
        },
    },
    Command {
        id: "audio.mixdown",
        group: "audio",
        label: "Mix audio",
        summary: "Mixes a time range to a WAV file",
        params: &[
            p!("path", Text, "output .wav path"),
            p!(opt "from", Float, "start seconds"),
            p!(opt "to", Float, "end seconds"),
        ],
        enabled: None,
        run: |app, a| {
            let path = a.text("path")?;
            let from = a.opt_float("from").unwrap_or(0.0);
            let to = a.opt_float("to").unwrap_or_else(|| app.project.duration());
            let samples = crate::engine::mix_audio(&app.project, 48000, from, to);
            crate::io::wav::write_wav(std::path::Path::new(&path), 48000, 2, &samples)
                .map_err(|e| format!("write failed: {}", e))?;
            Ok(format!("{} · {:.1}s", path, to - from))
        },
    },
    // ----------------------------------------------------------- assets
    Command {
        id: "asset.list",
        group: "asset",
        label: "List media",
        summary: "Every asset in the project: id, name, kind, duration",
        params: &[],
        enabled: None,
        run: |app, _| {
            let mut out = String::new();
            for a in &app.project.assets {
                out.push_str(&format!(
                    "{}  {:<28} {:<10} {:.2}s\n",
                    a.id,
                    a.name,
                    a.kind.label(),
                    a.duration
                ));
            }
            Ok(out.trim_end().to_string())
        },
    },
    Command {
        id: "asset.import",
        group: "asset",
        label: "Import media",
        summary: "Imports a PNG, BMP, JPG or WAV file into the bin",
        params: &[p!("path", Text, "file path")],
        enabled: None,
        run: |app, a| {
            let path = std::path::PathBuf::from(a.text("path")?);
            if !path.exists() {
                return Err(format!("no such file: {}", path.display()));
            }
            match app.import_file(&path) {
                Some(id) => Ok(format!("imported asset {} ({})", id, path.display())),
                None => Err(format!("unsupported or unreadable: {}", path.display())),
            }
        },
    },
    Command {
        id: "asset.scan",
        group: "asset",
        label: "Scan media folders",
        summary: "Walks ~/Videos, ~/Pictures and ~/Music for media",
        params: &[],
        enabled: None,
        run: |app, _| {
            app.scan_media_folders();
            Ok(app.status.clone())
        },
    },
    Command {
        id: "asset.applyEffect",
        group: "asset",
        label: "Apply an effect",
        summary: "Applies a named effect to the selection",
        params: &[p!("name", Text, "effect name")],
        enabled: Some(need_selection),
        run: |app, a| {
            let name = a.text("name")?;
            app.dispatch(&format!("effect:{}", name));
            Ok(app.status.clone())
        },
    },
    // ----------------------------------------------------------- export
    Command {
        id: "export.settings",
        group: "export",
        label: "Configure export",
        summary: "Sets preset, format, resolution, fps, quality and range",
        params: &[
            p!(opt "preset", Int, "preset index"),
            p!(opt "format", Text, "avi | png | wav"),
            p!(opt "width", Int, "override width"),
            p!(opt "height", Int, "override height"),
            p!(opt "fps", Float, "frame rate"),
            p!(opt "quality", Float, "10-100"),
            p!(opt "audio", Bool, "include the audio mix"),
            p!(opt "from", Float, "range start seconds"),
            p!(opt "to", Float, "range end seconds"),
        ],
        enabled: None,
        run: |app, a| {
            if let Some(p) = a.opt_int("preset") {
                let i = p.max(0) as usize;
                if i >= app.export.presets.len() {
                    return Err("preset index out of range".into());
                }
                app.export.preset = i;
                let d = app.export.presets[i].clone();
                app.export.out_w = d.w;
                app.export.out_h = d.h;
                app.export.fps = d.fps;
                app.export.bitrate = d.bitrate;
            }
            let fmt = a
                .opt_text("format")
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    a.opt_int("format").map(|v| {
                        match v {
                            0 => "avi",
                            1 => "png",
                            2 => "wav",
                            _ => "",
                        }
                        .to_string()
                    })
                });
            if let Some(f) = fmt {
                app.export.format = match f.to_ascii_lowercase().as_str() {
                    "avi" | "mjpeg" | "video" => 0,
                    "png" | "sequence" => 1,
                    "wav" | "audio" => 2,
                    other => return Err(format!("unknown format `{}`", other)),
                };
            }
            if let Some(w) = a.opt_int("width") {
                app.export.out_w = w.clamp(16, 8192) as u32;
            }
            if let Some(h) = a.opt_int("height") {
                app.export.out_h = h.clamp(16, 8192) as u32;
            }
            if let Some(f) = a.opt_float("fps") {
                app.export.fps = f.clamp(1.0, 240.0);
            }
            if let Some(q) = a.opt_float("quality") {
                app.export.quality = q.clamp(10.0, 100.0) as f32;
            }
            if let Some(b) = a.opt_flag("audio") {
                app.export.audio = b;
            }
            if let Some(f) = a.opt_float("from") {
                app.export.range_start = f.max(0.0);
            }
            if let Some(t) = a.opt_float("to") {
                app.export.range_end = t.max(0.0);
            }
            Ok(app.export_summary())
        },
    },
    Command {
        id: "export.start",
        group: "export",
        label: "Export the sequence",
        summary: "Starts a render, honouring the configured settings",
        params: &[p!(opt "path", Text, "output folder")],
        enabled: None,
        run: |app, a| {
            if let Some(dir) = a.opt_text("path") {
                app.export.dir = dir;
            }
            app.start_export();
            if app.export_sequence.is_none() {
                return Err("nothing to export".into());
            }
            Ok(app.export.log.clone())
        },
    },
    Command {
        id: "export.cancel",
        group: "export",
        label: "Cancel export",
        summary: "Stops a running render",
        params: &[],
        enabled: None,
        run: |app, _| {
            app.cancel_export();
            Ok("cancelled".into())
        },
    },
    Command {
        id: "export.wait",
        group: "export",
        label: "Finish the running export",
        summary: "Runs the render to completion (headless / scripting)",
        params: &[],
        enabled: None,
        run: |app, _| {
            let mut guard = 0;
            while app.export_sequence.is_some() && guard < 2_000_000 {
                app.tick_export();
                guard += 1;
            }
            Ok(app.export.log.clone())
        },
    },
    // --------------------------------------------------------------- ui
    Command {
        id: "ui.workspace",
        group: "ui",
        label: "Switch workspace",
        summary: "Selects one of the eight workspaces by index or name",
        params: &[p!("target", Text, "index 1-8 or a workspace name")],
        enabled: None,
        run: |app, a| {
            let raw = a
                .text_or_pos("target", 0)
                .ok_or_else(|| "missing parameter `target` (workspace index or name)".to_string())?;
            let idx = if let Ok(i) = raw.parse::<usize>() {
                i.saturating_sub(1)
            } else {
                crate::app::LAYOUT_NAMES
                    .iter()
                    .position(|w| w.eq_ignore_ascii_case(&raw))
                    .ok_or_else(|| format!("no workspace `{}`", raw))?
            };
            app.set_layout(idx);
            Ok(format!("workspace · {}", crate::app::LAYOUT_NAMES[app.layout.min(7)]))
        },
    },
    Command {
        id: "ui.scopes",
        group: "ui",
        label: "Show scopes",
        summary: "Toggles the scope column: waveform, parade, vectorscope or loudness",
        params: &[
            p!(opt "kind", Text, "waveform | parade | vectorscope | loudness | histogram | off"),
            p!(opt "second", Text, "a second scope shown under the first, or off"),
        ],
        enabled: None,
        run: |app, a| {
            match a.text_or_pos("kind", 0).as_deref() {
                Some("waveform") => {
                    app.scope_kind = 0;
                    app.show_scopes = true;
                }
                Some("parade") => {
                    app.scope_kind = 1;
                    app.show_scopes = true;
                }
                Some("vectorscope") => {
                    app.scope_kind = 2;
                    app.show_scopes = true;
                }
                Some("loudness") => {
                    app.scope_kind = 3;
                    app.show_scopes = true;
                }
                Some("histogram") => {
                    app.scope_kind = 4;
                    app.show_scopes = true;
                }
                Some("off") => app.show_scopes = false,
                None => app.show_scopes = !app.show_scopes,
                Some(other) => return Err(format!("unknown scope `{}`", other)),
            }
            if let Some(second) = a.opt_text("second") {
                let k = match second.as_str() {
                    "off" | "none" => None,
                    "waveform" => Some(0),
                    "parade" => Some(1),
                    "vectorscope" => Some(2),
                    "loudness" => Some(3),
                    "histogram" => Some(4),
                    other => return Err(format!("unknown second scope `{}`", other)),
                };
                app.scope_kind2 = k;
                if k.is_some() {
                    app.show_scopes = true;
                }
            }
            Ok(format!(
                "scopes {} · {}",
                if app.show_scopes { "on" } else { "off" },
                ["waveform", "parade", "vectorscope", "loudness", "histogram"][app.scope_kind.min(4)]
            ))
        },
    },
    Command {
        id: "ui.zoom",
        group: "ui",
        label: "Timeline zoom",
        summary: "Zooms the timeline in, out, or to fit",
        params: &[p!("mode", Text, "in | out | fit")],
        enabled: None,
        run: |app, a| {
            match a.text("mode")?.as_str() {
                "in" => app.zoom_in(),
                "out" => app.zoom_out(),
                "fit" => app.dispatch("fit-timeline"),
                other => return Err(format!("unknown zoom mode `{}`", other)),
            }
            Ok(format!("zoom {:.1} px/s", app.timeline.zoom))
        },
    },
    Command {
        id: "ui.dialog",
        group: "ui",
        label: "Open or close a dialog",
        summary: "Shows preferences, shortcuts, export or help",
        params: &[
            p!("name", Text, "settings | shortcuts | export | help"),
            p!(opt "open", Bool, "default true"),
        ],
        enabled: None,
        run: |app, a| {
            let open = a.opt_flag("open").unwrap_or(true);
            match a.text("name")?.as_str() {
                "settings" => app.show_settings = open,
                "shortcuts" => app.show_shortcuts = open,
                "export" => {
                    if open {
                        app.open_export();
                    } else {
                        app.export.open = false;
                    }
                }
                "help" => app.show_help = open,
                other => return Err(format!("unknown dialog `{}`", other)),
            }
            Ok(format!("{} {}", a.opt_text("name").unwrap_or_default(), open))
        },
    },
    Command {
        id: "ui.screenshot",
        group: "ui",
        label: "Screenshot",
        summary: "Writes the current frame to a PNG at a given size",
        params: &[
            p!("path", Text, "output .png"),
            p!(opt "width", Int, "default 1600"),
            p!(opt "height", Int, "default 950"),
        ],
        enabled: None,
        run: |app, a| {
            let path = a.text("path")?;
            let w = a.opt_int("width").unwrap_or(1600).clamp(320, 4096) as usize;
            let h = a.opt_int("height").unwrap_or(950).clamp(240, 4096) as usize;
            app.screenshot_to(&path, w, h)
        },
    },
    Command {
        id: "file.exportEDL",
        group: "project",
        label: "Export EDL",
        summary: "Writes a CMX 3600 edit list for the whole sequence",
        params: &[p!(opt "path", Text, "output .edl path")],
        enabled: None,
        run: |app, a| {
            let path = a
                .opt_text("path")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| app.project_file().with_extension("edl"));
            match crate::io::edl::export(&app.project, &path) {
                Ok(n) => Ok(format!("{} events → {}", n, path.display())),
                Err(e) => Err(format!("write failed: {}", e)),
            }
        },
    },
    Command {
        id: "file.importEDL",
        group: "project",
        label: "Import EDL",
        summary: "Adds the events of a CMX 3600 edit list to the sequence",
        params: &[p!(opt "path", Text, "input .edl path")],
        enabled: None,
        run: |app, a| {
            let path = a
                .opt_text("path")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| app.project_file().with_extension("edl"));
            app.push_undo();
            match crate::io::edl::import(&path, &mut app.project) {
                Some(imp) => {
                    app.invalidate_preview();
                    Ok(format!("{} events from {}", imp.events, path.display()))
                }
                None => Err(format!("no readable EDL at {}", path.display())),
            }
        },
    },
    Command {
        id: "undo",
        group: "edit",
        label: "Undo",
        summary: "Steps back through the history",
        params: &[],
        enabled: None,
        run: |app, _| {
            app.undo();
            Ok(app.status.clone())
        },
    },
    Command {
        id: "redo",
        group: "edit",
        label: "Redo",
        summary: "Steps forward again",
        params: &[],
        enabled: None,
        run: |app, _| {
            app.redo();
            Ok(app.status.clone())
        },
    },
    Command {
        id: "app.quit",
        group: "app",
        label: "Quit",
        summary: "Closes the application on the next frame",
        params: &[],
        enabled: None,
        run: |app, _| {
            app.exit = true;
            Ok("bye".into())
        },
    },
];

fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let t = s.trim().trim_start_matches('#');
    if t.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&t[0..2], 16).ok()?;
    let g = u8::from_str_radix(&t[2..4], 16).ok()?;
    let b = u8::from_str_radix(&t[4..6], 16).ok()?;
    Some([r, g, b])
}

/// `(duration, clip count)` for the whole project.
pub fn project_stats(app: &App) -> (f64, usize) {
    let mut n = 0;
    for t in &app.project.tracks {
        n += t.clips.len();
    }
    (app.project.duration(), n)
}

pub fn find(id: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.id.eq_ignore_ascii_case(id))
}

/// Runs a command with JSON arguments.
pub fn execute(app: &mut App, id: &str, args: Json) -> Result<String, String> {
    execute_with(app, id, Args::new(args))
}

/// Runs a command with already-parsed arguments (JSON or CLI words).
pub fn execute_with(app: &mut App, id: &str, args: Args) -> Result<String, String> {
    let cmd = find(id).ok_or_else(|| format!("unknown command `{}`", id))?;
    if let Some(check) = cmd.enabled {
        check(app)?;
    }
    let before = app.project.clone();
    let out = (cmd.run)(app, &args);
    if out.is_err() {
        // a failed command must never leave a half-applied edit behind
        app.project = before;
    }
    out
}

/// Runs a command from a single line: `id` or `id key=value key2=value2`.
pub fn execute_line(app: &mut App, line: &str) -> Result<String, String> {
    let mut parts = line.split_whitespace();
    let id = parts.next().ok_or_else(|| "empty command line".to_string())?;
    let rest: Vec<String> = parts.map(|s| s.to_string()).collect();
    if let Some(cmd) = find(id) {
        if cmd.params.is_empty() && !rest.is_empty() {
            return Err(format!("`{}` takes no parameters", id));
        }
    }
    execute_with(app, id, Args::pairs(&rest))
}

/// Machine-readable description of the registry, for `--commands --json`
/// and the control channel's `engine.list`.
pub fn catalogue() -> Json {
    let mut arr = Vec::new();
    for c in COMMANDS {
        let mut o = Json::obj();
        o.set("id", Json::s(c.id));
        o.set("group", Json::s(c.group));
        o.set("label", Json::s(c.label));
        o.set("summary", Json::s(c.summary));
        let mut ps = Vec::new();
        for p in c.params {
            let mut po = Json::obj();
            po.set("name", Json::s(p.name));
            po.set("type", Json::s(p.kind.label()));
            po.set("required", Json::b(p.required));
            po.set("doc", Json::s(p.doc));
            ps.push(po);
        }
        o.set("params", Json::Arr(ps));
        arr.push(o);
    }
    Json::Arr(arr)
}

/// Everything a caller needs to know about the open document.
pub fn summary(app: &App) -> Json {
    let mut o = Json::obj();
    o.set("name", Json::s(&app.project.name));
    o.set("width", Json::f(app.project.width as f64));
    o.set("height", Json::f(app.project.height as f64));
    o.set("fps", Json::f(app.project.fps));
    o.set("duration", Json::f(app.project.duration()));
    o.set("playhead", Json::f(app.playhead));
    o.set("playing", Json::b(app.playing));
    o.set("selected", Json::f(app.selected.unwrap_or(0) as f64));
    o.set("workspace", Json::s(crate::app::LAYOUT_NAMES[app.layout.min(7)]));
    let (_, clips) = project_stats(app);
    o.set("clips", Json::f(clips as f64));
    o.set("assets", Json::f(app.project.assets.len() as f64));
    o.set("markers", Json::f(app.project.markers.len() as f64));
    o.set("undo_depth", Json::f(app.history.undo.len() as f64));
    let mut tracks = Vec::new();
    for (i, t) in app.project.tracks.iter().enumerate() {
        let mut to = Json::obj();
        to.set("index", Json::f(i as f64));
        to.set("name", Json::s(&t.name));
        to.set("kind", Json::s(t.kind.label()));
        to.set("clips", Json::f(t.clips.len() as f64));
        to.set("muted", Json::b(t.muted));
        to.set("hidden", Json::b(t.hidden));
        to.set("locked", Json::b(t.locked));
        tracks.push(to);
    }
    o.set("tracks", Json::Arr(tracks));
    if let Some(id) = app.selected {
        if let Some(cj) = clip_json(app, id) {
            o.set("selection", cj);
        }
    }
    o
}

fn clip_json(app: &App, id: crate::model::Id) -> Option<Json> {
    let (_, c) = app.project.clip(id)?;
    let mut o = Json::obj();
    o.set("id", Json::f(c.id as f64));
    o.set("name", Json::s(&c.name));
    o.set("kind", Json::s(c.kind.label()));
    o.set("start", Json::f(c.start));
    o.set("duration", Json::f(c.dur));
    o.set("source_in", Json::f(c.src_in));
    o.set("speed", Json::f(c.speed as f64));
    o.set("blend", Json::s(c.blend.label()));
    let mut tr = Json::obj();
    tr.set("x", Json::f(c.transform.x as f64));
    tr.set("y", Json::f(c.transform.y as f64));
    tr.set("scale", Json::f(c.transform.scale as f64));
    tr.set("rotation", Json::f(c.transform.rotation as f64));
    tr.set("opacity", Json::f(c.transform.opacity as f64));
    o.set("transform", tr);
    let mut f = Json::obj();
    f.set("exposure", Json::f(c.filters.exposure as f64));
    f.set("contrast", Json::f(c.filters.contrast as f64));
    f.set("saturation", Json::f(c.filters.saturation as f64));
    f.set("temperature", Json::f(c.filters.temperature as f64));
    f.set("vignette", Json::f(c.filters.vignette as f64));
    f.set("grain", Json::f(c.filters.grain as f64));
    f.set("blur", Json::f(c.filters.blur as f64));
    o.set("filters", f);
    let mut au = Json::obj();
    au.set("volume", Json::f(c.audio.volume as f64));
    au.set("pan", Json::f(c.audio.pan as f64));
    au.set("fade_in", Json::f(c.audio.fade_in));
    au.set("fade_out", Json::f(c.audio.fade_out));
    o.set("audio", au);
    o.set("text", Json::s(&c.text.content));
    o.set("keyframes", Json::f(c.keyframes.len() as f64));
    Some(o)
}
