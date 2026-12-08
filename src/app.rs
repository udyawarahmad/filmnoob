//! Application state, demo project, editing commands, undo/redo and the
//! per-frame UI orchestration.

use crate::engine;
use crate::io::png::{self, Image};
use crate::io::settings::Settings;
use crate::io::{json, wav};
use crate::model::*;
use crate::ui::{self, Ui};
use crate::render::canvas::Rect;
use crate::util::timecode;
use std::path::PathBuf;
use std::rc::Rc;

pub const LAYOUT_NAMES: [&str; 8] = [
    "Default",
    "Media",
    "Editing",
    "Vertical",
    "Timeline",
    "Colour",
    "Audio",
    "Dual Preview",
];

#[derive(Default)]
pub struct History {
    pub undo: Vec<Project>,
    pub redo: Vec<Project>,
}

impl History {
    pub fn push(&mut self, p: &Project) {
        self.undo.push(p.clone());
        if self.undo.len() > 120 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
}

pub struct BrowserState {
    pub category: usize,
    pub search: String,
    pub sort: usize,
    pub view: usize,
    pub filter: usize,
    pub scroll: f32,
    pub selected_asset: Option<Id>,
    pub folder: String,
    pub import_open: bool,
    pub import_path: String,
    pub new_folder: String,
    pub renaming: Option<Id>,
}

impl Default for BrowserState {
    fn default() -> Self {
        BrowserState {
            category: 0,
            search: String::new(),
            sort: 0,
            view: 0,
            filter: 0,
            scroll: 0.0,
            selected_asset: None,
            folder: "All Media".into(),
            import_open: false,
            import_path: String::new(),
            new_folder: String::new(),
            renaming: None,
        }
    }
}

pub struct InspectorState {
    pub open: [bool; 14],
    pub scroll: f32,
    pub keyframe_prop: Prop,
    pub tab: usize,
}

impl Default for InspectorState {
    fn default() -> Self {
        InspectorState {
            open: [true, true, false, false, false, false, true, false, true, false, true, false, false, false],
            scroll: 0.0,
            keyframe_prop: Prop::Scale,
            tab: 0,
        }
    }
}

pub struct PreviewState {
    pub zoom: f32,
    pub fit: bool,
    pub safe: bool,
    pub quality: usize,
    pub fullscreen: bool,
    pub show_grid: bool,
    /// Short-form workspace: preview the portrait frame even in a 16:9 project.
    pub vertical: bool,
}

impl Default for PreviewState {
    fn default() -> Self {
        PreviewState { zoom: 1.0, fit: true, safe: false, quality: 1, fullscreen: false, show_grid: false, vertical: false }
    }
}

pub struct TimelineState {
    pub scroll_x: f32,
    pub zoom: f32,
    pub track_scroll: f32,
    pub snap: bool,
    pub drag: Option<ClipDrag>,
    pub dragging_asset: Option<Id>,
    pub hover_time: Option<f64>,
    pub marquee: Option<(f32, f32, f32, f32)>,
    pub renaming_track: Option<usize>,
    pub clip_menu: Option<(f32, f32)>,
    pub show_keyframes: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ClipDrag {
    pub clip: Id,
    pub track: usize,
    pub mode: u8, // 0 move, 1 trim start, 2 trim end
    pub grab_t: f64,
    pub orig_start: f64,
    pub orig_dur: f64,
    pub orig_src: f64,
    pub moved: bool,
}

impl Default for TimelineState {
    fn default() -> Self {
        TimelineState {
            scroll_x: 0.0,
            zoom: 90.0,
            track_scroll: 0.0,
            snap: true,
            drag: None,
            dragging_asset: None,
            hover_time: None,
            marquee: None,
            renaming_track: None,
            clip_menu: None,
            show_keyframes: true,
        }
    }
}

#[derive(Clone)]
pub struct ExportPreset {
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub fps: f64,
    pub bitrate: f32,
}

pub struct ExportState {
    pub open: bool,
    pub preset: usize,
    pub filename: String,
    pub dir: String,
    pub format: usize,
    pub res: usize,
    pub fps: f64,
    pub bitrate: f32,
    pub quality: f32,
    pub range_mode: usize,
    pub range_start: f64,
    pub range_end: f64,
    pub audio: bool,
    pub running: bool,
    pub progress: f32,
    pub frame: u64,
    pub frames_total: u64,
    pub cancel: bool,
    pub done: bool,
    pub out_w: u32,
    pub out_h: u32,
    pub presets: Vec<ExportPreset>,
    pub custom_name: String,
    pub log: String,
}

impl Default for ExportState {
    fn default() -> Self {
        ExportState {
            open: false,
            preset: 0,
            filename: "filmnoob-export".into(),
            dir: default_export_dir(),
            format: 0,
            res: 0,
            fps: 30.0,
            bitrate: 12.0,
            quality: 85.0,
            range_mode: 0,
            range_start: 0.0,
            range_end: 0.0,
            audio: true,
            running: false,
            progress: 0.0,
            frame: 0,
            frames_total: 0,
            cancel: false,
            done: false,
            out_w: 1920,
            out_h: 1080,
            presets: default_export_presets(),
            custom_name: String::new(),
            log: String::new(),
        }
    }
}

pub fn default_export_dir() -> String {
    if let Some(home) = std::env::var_os("HOME") {
        format!("{}/Videos", home.to_string_lossy())
    } else {
        ".".into()
    }
}

pub fn default_export_presets() -> Vec<ExportPreset> {
    vec![
        ExportPreset { name: "YouTube 1080p".into(), w: 1920, h: 1080, fps: 30.0, bitrate: 12.0 },
        ExportPreset { name: "YouTube 4K".into(), w: 3840, h: 2160, fps: 30.0, bitrate: 45.0 },
        ExportPreset { name: "YouTube Shorts".into(), w: 1080, h: 1920, fps: 30.0, bitrate: 10.0 },
        ExportPreset { name: "Instagram Reels".into(), w: 1080, h: 1920, fps: 30.0, bitrate: 9.0 },
        ExportPreset { name: "TikTok".into(), w: 1080, h: 1920, fps: 30.0, bitrate: 9.0 },
        ExportPreset { name: "Square 1080".into(), w: 1080, h: 1080, fps: 30.0, bitrate: 8.0 },
        ExportPreset { name: "Preview 720p".into(), w: 1280, h: 720, fps: 30.0, bitrate: 5.0 },
    ]
}

pub struct App {
    pub project: Project,
    pub ui: Ui,
    pub settings: Settings,
    pub history: History,
    pub browser: BrowserState,
    pub insp: InspectorState,
    pub export: ExportState,
    pub preview: PreviewState,
    pub timeline: TimelineState,
    pub selected: Option<Id>,
    pub selected_track: usize,
    pub playhead: f64,
    pub playing: bool,
    pub clipboard: Option<Clip>,
    pub layout: usize,
    pub time: f64,
    pub exit: bool,
    pub preview_cache: Option<(f64, u32, u32, Rc<Image>)>,
    pub pre_frame_project: Option<Project>,
    pub last_mouse_click_clip: Option<Id>,
    pub status: String,
    pub show_help: bool,
    pub show_shortcuts: bool,
    pub show_settings: bool,
    pub preview_playing_from: f64,
    pub dirty: bool,
    pub fps_meter: f32,
    pub frame_counter: u32,
    pub frame_time_accum: f32,
    pub export_sequence: Option<ActiveExport>,
    pub window_title_dirty: bool,
    pub thumbs: std::collections::HashMap<Id, Rc<Image>>,
    /// JSON-lines control channel, when `--control PORT` was passed.
    pub control: Option<crate::platform::control::Link>,
    /// Scopes beside the monitor: off, waveform, parade, vectorscope.
    pub show_scopes: bool,
    pub scope_kind: usize,
    /// second scope shown under the first, if any
    pub scope_kind2: Option<usize>,
    /// Cached loudness readings, keyed by the playhead they were taken at.
    pub loud_cache: Option<(f64, crate::engine::Loudness)>,
    /// Seconds since the last autosave write.
    pub autosave_clock: f64,
    /// An autosave found on launch that is newer than the saved project.
    pub recover: Option<Recovery>,
}

/// Unsaved work found on launch.
pub struct Recovery {
    pub path: PathBuf,
    pub saved_project: Option<PathBuf>,
    pub label: String,
}

pub struct ActiveExport {
    pub path: PathBuf,
    pub start_t: f64,
    pub next_frame: u64,
    pub total_frames: u64,
    pub w: u32,
    pub h: u32,
    pub fps: f64,
    pub started: f64,
    pub audio_done: bool,
    pub kind: usize,
    pub writer: Option<crate::io::avi::AviWriter>,
    pub quality: f32,
}

impl App {
    pub fn new(demo: bool) -> App {
        let settings = Settings::load();
        let mut project = if demo { demo_project() } else { Project::new_empty() };
        if !demo {
            seed_empty_project(&mut project);
        }
        let accent = settings.accent;
        let mut app = App {
            project,
            ui: Ui::new(1600, 950, accent),
            settings,
            history: History::default(),
            browser: BrowserState::default(),
            insp: InspectorState::default(),
            export: ExportState::default(),
            preview: PreviewState::default(),
            timeline: TimelineState::default(),
            selected: None,
            selected_track: 1,
            playhead: 0.0,
            playing: false,
            clipboard: None,
            layout: 0,
            time: 0.0,
            exit: false,
            preview_cache: None,
            pre_frame_project: None,
            last_mouse_click_clip: None,
            status: String::new(),
            show_help: false,
            show_shortcuts: false,
            show_settings: false,
            preview_playing_from: 0.0,
            dirty: false,
            fps_meter: 60.0,
            frame_counter: 0,
            frame_time_accum: 0.0,
            export_sequence: None,
            window_title_dirty: false,
            thumbs: std::collections::HashMap::new(),
            control: None,
            show_scopes: false,
            scope_kind: 0,
            scope_kind2: None,
            loud_cache: None,
            autosave_clock: 0.0,
            recover: None,
        };
        app.timeline.snap = app.settings.snap;
        app.check_recovery();
        if demo {
            // land on a frame with content in it rather than an empty head
            app.playhead = 3.2;
            app.time = 1.0;
        }
        app.layout = app.settings.layout.min(LAYOUT_NAMES.len() - 1);
        app.browser.category = app.settings.browser_category.min(9);
        app.browser.view = app.settings.browser_view.min(1);
        app.selected = app.project.tracks.iter().find(|t| t.kind == TrackKind::Video).and_then(|t| {
            t.clips.iter().find(|c| c.start < 3.0).map(|c| c.id)
        });
        app
    }

    // -------------------------------------------------------------- history

    pub fn push_undo(&mut self) {
        self.history.push(&self.project);
        self.dirty = true;
    }

    pub fn undo(&mut self) {
        if let Some(p) = self.history.undo.pop() {
            let cur = self.project.clone();
            self.history.redo.push(cur);
            self.project = p;
            self.toast("Undo");
        } else {
            self.toast("Nothing to undo");
        }
    }

    pub fn redo(&mut self) {
        if let Some(p) = self.history.redo.pop() {
            let cur = self.project.clone();
            self.history.undo.push(cur);
            self.project = p;
            self.toast("Redo");
        } else {
            self.toast("Nothing to redo");
        }
    }

    // --------------------------------------------------------------- toasts

    pub fn toast(&mut self, msg: &str) {
        self.ui.st.toasts.push(ui::Toast {
            text: msg.to_string(),
            kind: 0,
            born: self.time,
        });
        if self.ui.st.toasts.len() > 4 {
            self.ui.st.toasts.remove(0);
        }
        self.status = msg.to_string();
    }

    pub fn toast_kind(&mut self, msg: &str, kind: u8) {
        self.toast(msg);
        if let Some(t) = self.ui.st.toasts.last_mut() {
            t.kind = kind;
        }
    }

    // ------------------------------------------------------------ selection

    pub fn select(&mut self, id: Option<Id>) {
        self.selected = id;
        if let Some(id) = id {
            if let Some(ti) = self.project.track_of_clip(id) {
                self.selected_track = ti;
            }
        }
    }

    pub fn selected_clip(&self) -> Option<&Clip> {
        self.selected.and_then(|id| self.project.clip(id).map(|(_, c)| c))
    }

    pub fn selected_clip_mut(&mut self) -> Option<&mut Clip> {
        let id = self.selected?;
        self.project.clip_mut(id)
    }

    // ------------------------------------------------------------- playback

    pub fn toggle_play(&mut self) {
        self.playing = !self.playing;
        self.preview_playing_from = self.playhead;
    }

    pub fn set_playhead(&mut self, t: f64) {
        self.playhead = t.clamp(0.0, self.project.duration().max(1.0));
    }

    pub fn step_frame(&mut self, dir: i32) {
        let step = 1.0 / self.project.fps;
        self.set_playhead(self.playhead + step * dir as f64);
    }

    pub fn tick_time(&mut self, dt: f64) {
        self.autosave_tick(dt);
        if self.playing {
            let dur = self.project.duration();
            self.playhead += dt;
            if self.playhead >= dur {
                self.playhead = 0.0;
            }
        }
        self.time += dt;
        // fade toasts
        let now = self.time;
        self.ui.st.toasts.retain(|t| now - t.born < 3.0);
        if let Some(tt) = &self.ui.st.tooltip {
            if now - tt.since > 6.0 {
                self.ui.st.tooltip = None;
            }
        }
    }

    // ------------------------------------------------------------- commands

    pub fn split_at_playhead(&mut self) {
        let t = self.playhead;
        let mut targets: Vec<(usize, usize)> = Vec::new();
        if let Some(sel) = self.selected {
            if let Some((ti, ci)) = self.find_clip(sel) {
                let c = &self.project.tracks[ti].clips[ci];
                if c.contains(t) && t > c.start + 0.02 && t < c.end() - 0.02 {
                    targets.push((ti, ci));
                }
            }
        }
        if targets.is_empty() {
            for (ti, track) in self.project.tracks.iter().enumerate() {
                for (ci, c) in track.clips.iter().enumerate() {
                    if c.contains(t) && t > c.start + 0.02 && t < c.end() - 0.02 {
                        targets.push((ti, ci));
                    }
                }
            }
        }
        if targets.is_empty() {
            self.toast("Playhead is not over a clip");
            return;
        }
        self.push_undo();
        for (ti, ci) in targets {
            let new_id = self.project.next_id;
            self.project.next_id += 1;
            let track = &mut self.project.tracks[ti];
            let clip = &mut track.clips[ci];
            let mut right = clip.clone();
            let cut = t - clip.start;
            clip.dur = cut;
            right.id = new_id;
            right.start = t;
            right.dur = (right.dur - cut).max(0.05);
            right.src_in = clip.src_in + cut * clip.speed as f64;
            // move keyframes after the cut to the right clip
            let mut left_kfs = Vec::new();
            let mut right_kfs = Vec::new();
            for k in &clip.keyframes {
                if k.t <= cut {
                    left_kfs.push(k.clone());
                } else {
                    let mut k2 = k.clone();
                    k2.t -= cut;
                    right_kfs.push(k2);
                }
            }
            clip.keyframes = left_kfs;
            right.keyframes = right_kfs;
            track.clips.push(right);
        }
        self.project.sort_clips();
        self.toast("Split at playhead");
    }

    fn find_clip(&self, id: Id) -> Option<(usize, usize)> {
        for (ti, t) in self.project.tracks.iter().enumerate() {
            if let Some(ci) = t.clips.iter().position(|c| c.id == id) {
                return Some((ti, ci));
            }
        }
        None
    }

    pub fn delete_selected(&mut self) {
        if let Some(id) = self.selected {
            self.push_undo();
            for t in &mut self.project.tracks {
                t.clips.retain(|c| c.id != id);
            }
            self.selected = None;
            self.toast("Clip deleted");
        } else if let Some(aid) = self.browser.selected_asset {
            self.push_undo();
            self.project.assets.retain(|a| a.id != aid);
            self.browser.selected_asset = None;
            self.toast("Media removed from project");
        }
    }

    pub fn ripple_delete(&mut self) {
        let id = match self.selected {
            Some(id) => id,
            None => {
                self.toast("Select a clip first");
                return;
            }
        };
        let (ti, ci) = match self.find_clip(id) {
            Some(v) => v,
            None => return,
        };
        self.push_undo();
        let track = &mut self.project.tracks[ti];
        let removed = track.clips.remove(ci);
        for c in track.clips.iter_mut() {
            if c.start >= removed.start {
                c.start = (c.start - removed.dur).max(0.0);
            }
        }
        self.selected = None;
        self.toast("Ripple delete");
    }

    pub fn duplicate_selected(&mut self) {
        let id = match self.selected {
            Some(id) => id,
            None => return,
        };
        if let Some((ti, ci)) = self.find_clip(id) {
            self.push_undo();
            let mut copy = self.project.tracks[ti].clips[ci].clone();
            copy.id = self.project.new_id();
            copy.start = self.project.tracks[ti].clips[ci].end() + 0.1;
            self.project.tracks[ti].clips.push(copy.clone());
            self.project.sort_clips();
            self.selected = Some(copy.id);
            self.toast("Clip duplicated");
        }
    }

    pub fn copy_selected(&mut self) {
        if let Some(c) = self.selected_clip() {
            self.clipboard = Some(c.clone());
            self.toast("Clip copied");
        }
    }

    pub fn paste(&mut self) {
        if let Some(mut c) = self.clipboard.clone() {
            self.push_undo();
            c.id = self.project.new_id();
            c.start = self.playhead;
            let ti = self.selected_track.min(self.project.tracks.len().saturating_sub(1));
            if !self.project.tracks[ti].kind.accepts(c.kind) {
                if let Some(i) = self.project.tracks.iter().position(|t| t.kind.accepts(c.kind)) {
                    self.selected_track = i;
                }
            }
            let ti = self.selected_track;
            self.project.tracks[ti].clips.push(c.clone());
            self.selected = Some(c.id);
            self.toast("Clip pasted");
        }
    }

    pub fn add_marker(&mut self) {
        self.push_undo();
        let t = self.playhead;
        if self.project.markers.iter().any(|m| (m - t).abs() < 0.02) {
            self.project.markers.retain(|m| (m - t).abs() >= 0.02);
            self.toast("Marker removed");
        } else {
            self.project.markers.push(t);
            self.project.markers.sort_by(|a, b| a.partial_cmp(b).unwrap());
            self.toast(&format!("Marker added at {}", timecode(t, self.project.fps)));
        }
    }

    pub fn zoom_in(&mut self) {
        self.timeline.zoom = (self.timeline.zoom * 1.25).clamp(12.0, 900.0);
    }

    pub fn zoom_out(&mut self) {
        self.timeline.zoom = (self.timeline.zoom / 1.25).clamp(12.0, 900.0);
    }

    pub fn zoom_fit(&mut self, lane_w: f32) {
        let dur = self.project.duration().max(1.0);
        self.timeline.zoom = ((lane_w - 40.0) / dur as f32).clamp(12.0, 900.0);
        self.timeline.scroll_x = 0.0;
    }

    pub fn add_track(&mut self, kind: TrackKind) {
        self.push_undo();
        let n = self.project.tracks.iter().filter(|t| t.kind == kind).count() + 1;
        let name = format!("{} {}", kind.label(), n);
        let mut track = Track::new(0, &name, kind);
        track.id = self.project.new_id();
        match kind {
            TrackKind::Text => self.project.tracks.insert(0, track),
            TrackKind::Audio => self.project.tracks.push(track),
            _ => {
                let idx = self
                    .project
                    .tracks
                    .iter()
                    .position(|t| t.kind == TrackKind::Audio)
                    .unwrap_or(self.project.tracks.len());
                self.project.tracks.insert(idx, track);
            }
        }
        self.toast(&format!("{} track added", kind.label()));
    }

    pub fn delete_track(&mut self, idx: usize) {
        if self.project.tracks.len() <= 1 {
            self.toast("At least one track is required");
            return;
        }
        self.push_undo();
        let t = self.project.tracks.remove(idx);
        self.toast(&format!("Track “{}” deleted", t.name));
        self.selected_track = self.selected_track.min(self.project.tracks.len() - 1);
    }

    pub fn move_track(&mut self, idx: usize, dir: i32) {
        let ni = idx as i32 + dir;
        if ni < 0 || ni as usize >= self.project.tracks.len() {
            return;
        }
        self.push_undo();
        self.project.tracks.swap(idx, ni as usize);
        self.selected_track = ni as usize;
    }

    pub fn insert_asset(&mut self, asset_id: Id, track_idx: usize, at: f64) -> Option<Id> {
        let asset = self.project.asset(asset_id)?.clone();
        let kind = match asset.kind {
            AssetKind::Audio => ClipKind::Audio,
            AssetKind::Text => ClipKind::Text,
            AssetKind::Sticker => ClipKind::Sticker,
            AssetKind::Image => ClipKind::Image,
            _ => ClipKind::Video,
        };
        let mut ti = track_idx;
        if !self.project.tracks.get(ti).map(|t| t.kind.accepts(kind)).unwrap_or(false) {
            match self.project.tracks.iter().position(|t| t.kind.accepts(kind)) {
                Some(i) => ti = i,
                None => {
                    self.add_track(match kind {
                        ClipKind::Audio => TrackKind::Audio,
                        ClipKind::Text => TrackKind::Text,
                        _ => TrackKind::Video,
                    });
                    ti = self
                        .project
                        .tracks
                        .iter()
                        .position(|t| t.kind.accepts(kind))
                        .unwrap_or(0);
                }
            }
        }
        self.push_undo();
        let dur = if asset.duration > 0.0 { asset.duration } else { 5.0 };
        let mut clip = Clip::new(0, kind, &asset.name, at.max(0.0), dur);
        clip.id = self.project.new_id();
        clip.asset = Some(asset.id);
        if kind == ClipKind::Audio {
            clip.name = asset.name.clone();
            clip.audio.fade_in = 0.4;
            clip.audio.fade_out = 0.6;
        }
        let cid = clip.id;
        self.project.tracks[ti].clips.push(clip);
        self.project.sort_clips();
        self.selected = Some(cid);
        self.selected_track = ti;
        self.dirty = true;
        // extend duration to fit content roughly
        Some(cid)
    }

    pub fn add_text_clip(&mut self, preset: usize, at: f64) {
        let mut ti = match self.project.tracks.iter().position(|t| t.kind == TrackKind::Text) {
            Some(i) => i,
            None => {
                self.add_track(TrackKind::Text);
                0
            }
        };
        if ti >= self.project.tracks.len() {
            ti = 0;
        }
        self.push_undo();
        let mut clip = Clip::new(0, ClipKind::Text, "Text", at, 4.0);
        clip.id = self.project.new_id();
        let style = &mut clip.text;
        match preset {
            0 => {
                style.content = "YOUR TITLE".into();
                style.size = 96.0;
                style.color = [255, 255, 255];
                style.tracking = 4.0;
            }
            1 => {
                style.content = "A new perspective".into();
                style.size = 54.0;
                clip.transform.y = 18.0;
            }
            2 => {
                style.content = "NAME SURNAME\nCreative Director".into();
                style.size = 40.0;
                style.align = TextAlign::Left;
                style.bg = true;
                style.bg_opacity = 0.35;
                clip.transform.x = -22.0;
                clip.transform.y = 26.0;
            }
            3 => {
                style.content = "01 / INTRO".into();
                style.size = 36.0;
                style.font = 2;
                style.color = [120, 220, 255];
                clip.transform.y = -26.0;
            }
            4 => {
                style.content = "SUBSCRIBE".into();
                style.size = 48.0;
                style.bg = true;
                style.bg_color = [230, 40, 60];
                style.bg_opacity = 0.9;
                clip.transform.y = 32.0;
            }
            _ => {
                style.content = "New text".into();
                style.size = 60.0;
            }
        }
        if preset == 0 {
            clip.anim = AnimPreset::ZoomIn;
        }
        clip.anim_dur = 0.7;
        self.selected = Some(clip.id);
        self.project.tracks[ti].clips.push(clip);
        self.project.sort_clips();
        self.toast("Text layer added");
    }

    pub fn apply_color_preset(&mut self, name: &str) {
        let filters = match self.project.color_presets.iter().find(|(n, _)| n == name) {
            Some((_, f)) => *f,
            None => return,
        };
        self.push_undo();
        if let Some(id) = self.selected {
            if let Some(c) = self.project.clip_mut(id) {
                c.filters = filters;
            }
        } else {
            // add a project-wide adjustment clip
            let mut ti = self.project.tracks.iter().position(|t| t.kind == TrackKind::Video).unwrap_or(0);
            if ti >= self.project.tracks.len() {
                ti = 0;
            }
            let mut clip = Clip::new(0, ClipKind::Adjustment, name, self.playhead, 5.0);
            clip.id = self.project.new_id();
            clip.filters = filters;
            self.selected = Some(clip.id);
            self.project.tracks[ti].clips.push(clip);
        }
        self.toast(&format!("Colour preset “{}” applied", name));
    }

    pub fn save_color_preset(&mut self, name: &str) {
        let f = self
            .selected_clip()
            .map(|c| c.filters)
            .unwrap_or_default();
        self.project.color_presets.retain(|(n, _)| n != name);
        self.project.color_presets.push((name.to_string(), f));
        self.toast("Colour preset saved");
    }

    pub fn add_keyframe(&mut self, prop: Prop) {
        let local = {
            let c = match self.selected_clip() {
                Some(c) => c,
                None => return,
            };
            (self.playhead - c.start).clamp(0.0, c.dur)
        };
        let value = self.selected_clip().map(|c| c.prop_at(prop, self.playhead)).unwrap_or(0.0);
        self.push_undo();
        if let Some(c) = self.selected_clip_mut() {
            if let Some(k) = c.keyframes.iter_mut().find(|k| k.prop == prop && (k.t - local).abs() < 0.02) {
                k.value = value;
            } else {
                c.keyframes.push(Keyframe { prop, t: local, value });
            }
            sort_keyframes(c);
        }
        self.toast(&format!("Keyframe added · {}", prop.label()));
    }

    pub fn remove_keyframe(&mut self, prop: Prop) {
        let local = {
            let c = match self.selected_clip() {
                Some(c) => c,
                None => return,
            };
            (self.playhead - c.start).clamp(0.0, c.dur)
        };
        self.push_undo();
        if let Some(c) = self.selected_clip_mut() {
            c.keyframes.retain(|k| !(k.prop == prop && (k.t - local).abs() < 0.05));
        }
        self.toast("Keyframe removed");
    }

    pub fn toggle_keyframe(&mut self, prop: Prop) {
        let local = {
            let c = match self.selected_clip() {
                Some(c) => c,
                None => return,
            };
            (self.playhead - c.start).clamp(0.0, c.dur)
        };
        let exists = self
            .selected_clip()
            .map(|c| c.keyframes.iter().any(|k| k.prop == prop && (k.t - local).abs() < 0.05))
            .unwrap_or(false);
        if exists {
            self.remove_keyframe(prop);
        } else {
            self.add_keyframe(prop);
        }
    }

    pub fn apply_anim(&mut self, preset: AnimPreset) {
        self.push_undo();
        if let Some(c) = self.selected_clip_mut() {
            c.anim = preset;
            if preset != AnimPreset::None {
                let name = preset.label().to_string();
                let _ = name;
            }
        }
        self.toast(preset.label());
    }

    pub fn freeze_frame(&mut self) {
        let (ti, ci) = match self.selected.and_then(|id| self.find_clip(id)) {
            Some(v) => v,
            None => {
                self.toast("Select a clip first");
                return;
            }
        };
        self.push_undo();
        let src = self.project.tracks[ti].clips[ci].clone();
        let mut frozen = Clip::new(0, ClipKind::Image, &format!("{} (freeze)", src.name), self.playhead, 2.0);
        frozen.id = self.project.new_id();
        frozen.asset = src.asset;
        frozen.freeze = true;
        frozen.src_in = src.source_time(self.playhead);
        frozen.transform = src.transform;
        frozen.filters = src.filters;
        let id = frozen.id;
        self.project.tracks[ti].clips.push(frozen);
        self.selected = Some(id);
        self.toast("Freeze frame inserted");
    }

    pub fn reverse_clip(&mut self) {
        self.push_undo();
        if let Some(c) = self.selected_clip_mut() {
            c.reversed = !c.reversed;
        }
        self.toast("Clip direction reversed");
    }

    pub fn rotate_clip(&mut self) {
        self.push_undo();
        if let Some(c) = self.selected_clip_mut() {
            c.transform.rotation = (c.transform.rotation + 90.0) % 360.0;
        }
        self.toast("Rotated 90°");
    }

    pub fn mirror_clip(&mut self) {
        self.push_undo();
        if let Some(c) = self.selected_clip_mut() {
            c.transform.flip_h = !c.transform.flip_h;
        }
        self.toast("Mirrored horizontally");
    }

    pub fn trim_start_to_playhead(&mut self) {
        let t = self.playhead;
        self.push_undo();
        if let Some(c) = self.selected_clip_mut() {
            if t > c.start && t < c.end() {
                let d = t - c.start;
                c.start = t;
                c.dur -= d;
                c.src_in += d * c.speed as f64;
            }
        }
        self.toast("Trimmed start to playhead");
    }

    pub fn trim_end_to_playhead(&mut self) {
        let t = self.playhead;
        self.push_undo();
        if let Some(c) = self.selected_clip_mut() {
            if t > c.start {
                c.dur = (t - c.start).max(0.05);
            }
        }
        self.toast("Trimmed end to playhead");
    }

    // -------------------------------------------------------------- preview

    pub fn preview_frame(&mut self, w: usize, h: usize) -> Rc<Image> {
        let key = (self.playhead, w as u32, h as u32);
        if let Some((t, cw, ch, img)) = &self.preview_cache {
            if (*t - key.0).abs() < 0.0005 && *cw == key.1 && *ch == key.2 {
                return img.clone();
            }
        }
        let img = Rc::new(engine::render_frame(&self.project, &mut self.ui.te, self.playhead, w, h));
        self.preview_cache = Some((key.0, key.1, key.2, img.clone()));
        img
    }

    pub fn invalidate_preview(&mut self) {
        self.preview_cache = None;
    }

    // --------------------------------------------------------------- export

    pub fn open_export(&mut self) {
        self.export.open = true;
        self.export.done = false;
        self.export.progress = 0.0;
        self.export.frames_total = 0;
        self.export.frame = 0;
        self.export.running = false;
        self.export.log.clear();
        let (w, h) = self.export_resolution();
        self.export.out_w = w;
        self.export.out_h = h;
        self.export.fps = self.project.fps;
    }

    fn preset_dims(&self) -> (u32, u32) {
        let p = &self.export.presets[self.export.preset.min(self.export.presets.len() - 1)];
        (p.w, p.h)
    }

    pub fn export_resolution(&self) -> (u32, u32) {
        // out_w/out_h always hold the effective size; the preset and the
        // resolution ladder are shortcuts that write into them.
        if self.export.out_w > 0 && self.export.out_h > 0 {
            (self.export.out_w, self.export.out_h)
        } else {
            self.preset_dims()
        }
    }

    pub fn estimated_size(&self) -> f64 {
        let (w, h) = self.export_resolution();
        let dur = self.project.duration();
        let frames = (dur * self.export.fps).max(1.0);
        let per_frame = (w as f64 * h as f64) * 0.55 * (0.4 + self.export.quality as f64 / 140.0);
        let audio = if self.export.audio { dur * self.export.bitrate as f64 * 128.0 } else { 0.0 };
        frames * per_frame + audio
    }

    /// The time range the exporter will render: `(from, to)`.
    pub fn export_range(&self) -> (f64, f64) {
        let total = self.project.duration();
        let from = self.export.range_start.max(0.0).min(total);
        let to = if self.export.range_end > from {
            self.export.range_end.min(total)
        } else {
            total
        };
        (from, to.max(from + 1.0 / self.export.fps.max(1.0)))
    }

    pub fn export_summary(&self) -> String {
        let (from, to) = self.export_range();
        let (w, h) = self.export_resolution();
        format!(
            "{} · {}×{} @ {:.0}fps · {:.1}s → {:.1}s · q{:.0} · {}",
            ["AVI · MJPEG", "PNG sequence", "WAV audio"][self.export.format.min(2)],
            w,
            h,
            self.export.fps,
            from,
            to,
            self.export.quality,
            if self.export.audio { "with audio" } else { "no audio" }
        )
    }

    pub fn start_export(&mut self) {
        let (w, h) = self.export_resolution();
        if w == 0 || h == 0 {
            return;
        }
        let dir = PathBuf::from(&self.export.dir);
        let _ = std::fs::create_dir_all(&dir);
        let name = if self.export.filename.trim().is_empty() {
            "filmnoob-export".to_string()
        } else {
            self.export.filename.trim().to_string()
        };
        let (from, to) = self.export_range();
        let total = ((to - from) * self.export.fps).ceil().max(1.0) as u64;
        self.export.running = true;
        self.export.done = false;
        self.export.cancel = false;
        self.export.frame = 0;
        self.export.frames_total = total;
        self.export.progress = 0.0;
        self.export.out_w = w;
        self.export.out_h = h;
        let mut writer = None;
        if self.export.format == 0 {
            let file = dir.join(format!("{}.avi", name));
            let audio = if self.export.audio {
                Some(crate::io::avi::AudioSpec { sample_rate: 48000, channels: 2, bits: 16 })
            } else {
                None
            };
            match crate::io::avi::AviWriter::create(&file, w, h, self.export.fps, audio) {
                Ok(w2) => {
                    writer = Some(w2);
                    self.export.log = format!("Encoding {} frames → {}", total, file.display());
                }
                Err(e) => {
                    self.export.log = format!("AVI writer failed ({}), writing PNG frames instead", e);
                    self.export.format = 1;
                }
            }
        }
        self.export_sequence = Some(ActiveExport {
            path: dir.join(name),
            start_t: from,
            next_frame: 0,
            total_frames: total,
            w,
            h,
            fps: self.export.fps,
            started: self.time,
            audio_done: false,
            kind: self.export.format,
            writer,
            quality: self.export.quality,
        });
        if self.export.format != 0 {
            self.export.log = format!("Rendering {} frames at {}×{} · {:.0} fps", total, w, h, self.export.fps);
        }
        self.toast("Export started");
    }

    pub fn cancel_export(&mut self) {
        self.export.cancel = true;
        self.export.running = false;
        self.export_sequence = None;
        self.export.log = "Export cancelled".into();
        self.toast("Export cancelled");
    }

    /// Advances the export by a few frames per tick to keep the UI live.
    pub fn tick_export(&mut self) {
        let mut finished = false;
        if let Some(mut seq) = self.export_sequence.take() {
            if self.export.cancel {
                if let Some(w) = seq.writer.take() {
                    let _ = w.finish();
                }
                self.export.running = false;
                return;
            }
            // keep the UI responsive: a couple of frames per tick, fewer when
            // the frames are large and JPEG encoding is the bottleneck
            let budget = if seq.w >= 3000 { 1 } else { 2 };
            for _ in 0..budget {
                if seq.next_frame >= seq.total_frames {
                    finished = true;
                    break;
                }
                let t = seq.start_t + seq.next_frame as f64 / seq.fps;
                let img = engine::render_frame(&self.project, &mut self.ui.te, t, seq.w as usize, seq.h as usize);
                if let Some(writer) = seq.writer.as_mut() {
                    let jpg = crate::io::jpeg::encode_rgba(
                        seq.w as usize,
                        seq.h as usize,
                        &img.rgba,
                        seq.quality,
                    );
                    let _ = writer.video(&jpg);
                    if self.export.audio {
                        let t1 = t + 1.0 / seq.fps;
                        let mix = engine::mix_audio(&self.project, 48000, t, t1);
                        let pcm = f32_to_pcm16(&mix);
                        let _ = writer.audio(&pcm);
                    }
                } else {
                    let dir = seq.path.clone();
                    let _ = std::fs::create_dir_all(&dir);
                    let file = dir.join(format!("frame_{:05}.png", seq.next_frame));
                    let _ = png::save_png(&file, seq.w as usize, seq.h as usize, &img.rgba);
                }
                seq.next_frame += 1;
            }
            if finished {
                let mut avi_path: Option<PathBuf> = None;
                let mut frames = seq.total_frames;
                if let Some(w) = seq.writer.take() {
                    frames = w.frame_count() as u64;
                    avi_path = Some(seq.path.with_extension("avi"));
                    let _ = w.finish();
                    self.export.log = format!(
                        "Done · {} · {} frames in {}",
                        crate::util::fmt_bytes(std::fs::metadata(avi_path.as_ref().unwrap()).map(|m| m.len() as f64).unwrap_or(0.0)),
                        frames,
                        seq.path.display()
                    );
                }
                if self.export.format != 0 {
                    // PNG sequence and/or audio sidecars
                    if self.export.audio || self.export.format == 2 {
                        let (from, to) = (self.export_range().0, self.export_range().1);
                        let samples = engine::mix_audio(&self.project, 48000, from, to);
                        let _ = wav::write_wav(&seq.path.join("audio.wav"), 48000, 2, &samples);
                    }
                    self.export.log = format!(
                        "Done · {} frames + audio in {}",
                        frames,
                        seq.path.display()
                    );
                }
                // manifest so the render can be inspected or re-assembled
                let mut j = json::Json::obj();
                j.set("project", json::Json::s(&self.project.name));
                j.set("width", json::Json::f(seq.w as f64));
                j.set("height", json::Json::f(seq.h as f64));
                j.set("fps", json::Json::f(seq.fps));
                j.set("frames", json::Json::f(frames as f64));
                j.set("start", json::Json::f(seq.start_t));
                j.set("audio", json::Json::b(self.export.audio));
                j.set(
                    "container",
                    json::Json::s(if avi_path.is_some() { "AVI (MJPEG + PCM)" } else { "PNG sequence" }),
                );
                j.set("encoder", json::Json::s("FilmNoob Studio 0.1 — own JPEG encoder and AVI muxer"));
                j.set("quality", json::Json::f(seq.quality as f64));
                let manifest = if avi_path.is_some() {
                    seq.path.with_extension("json")
                } else {
                    seq.path.join("render.json")
                };
                let _ = json::write(&manifest, &j);
                self.export.running = false;
                self.export.done = true;
                self.export.progress = 1.0;
                self.export.frame = frames;
                self.toast("Export complete");
            } else {
                self.export.frame = seq.next_frame;
                self.export.progress =
                    (seq.next_frame as f32 / seq.total_frames.max(1) as f32).clamp(0.0, 1.0);
                self.export_sequence = Some(seq);
            }
        }
    }

    // ---------------------------------------------------- autosave / recovery

    fn autosave_path() -> PathBuf {
        crate::io::settings::config_dir().join("autosave.json")
    }

    /// Where the autosave slot lives (used by the tests and the docs).
    pub fn autosave_path_public() -> PathBuf {
        Self::autosave_path()
    }

    /// Writes the working document to the autosave slot. Cheap enough to run
    /// every few seconds on a project of any size we support.
    pub fn write_autosave(&mut self) -> bool {
        let j = project_to_json(&self.project);
        crate::io::json::write(&Self::autosave_path(), &j).is_ok()
    }

    /// Called once per tick. Writes at most every 20 seconds, and only when the
    /// document has unsaved changes.
    pub fn autosave_tick(&mut self, dt: f64) {
        if !self.settings.autosave || self.settings.quiet {
            return;
        }
        self.autosave_clock += dt;
        if self.autosave_clock < 20.0 {
            return;
        }
        self.autosave_clock = 0.0;
        if self.dirty {
            self.write_autosave();
        }
    }

    /// Looks for an autosave newer than the project file. Called on launch.
    pub fn check_recovery(&mut self) {
        if self.settings.quiet {
            return;
        }
        let auto = Self::autosave_path();
        let saved = self.project_file();
        let auto_time = std::fs::metadata(&auto).and_then(|m| m.modified()).ok();
        let saved_time = std::fs::metadata(&saved).and_then(|m| m.modified()).ok();
        let fresh = match (auto_time, saved_time) {
            (Some(a), Some(b)) => a > b,
            (Some(_), None) => true,
            _ => false,
        };
        if !fresh {
            return;
        }
        if let Some(recovered) = crate::io::json::read(&auto).and_then(|j| project_from_json(&j)) {
            self.project = recovered;
            self.history = History::default();
            self.selected = None;
            self.invalidate_preview();
            self.recover = Some(Recovery {
                path: auto,
                saved_project: saved_time.map(|_| saved),
                label: format!(
                    "Unsaved changes were found in {}",
                    crate::io::settings::config_dir().display()
                ),
            });
        }
    }

    /// Keeps the recovered document (it is already loaded) and deletes the slot.
    pub fn recover_keep(&mut self) {
        if let Some(r) = self.recover.take() {
            let _ = std::fs::remove_file(&r.path);
            self.dirty = true;
            self.push_undo();
            self.toast("Recovered unsaved work · save it with Ctrl+S");
        }
    }

    /// Throws the recovered document away and reloads the saved project.
    pub fn recover_discard(&mut self) {
        if let Some(r) = self.recover.take() {
            let saved = r.saved_project.clone();
            let _ = std::fs::remove_file(&r.path);
            if let Some(path) = saved {
                self.load_project_from(&path);
                self.toast("Recovered work discarded · loaded the saved project");
            } else {
                self.project = demo_project();
                self.history = History::default();
                self.invalidate_preview();
                self.toast("Recovered work discarded · back to the demo project");
            }
        }
    }

    // ----------------------------------------------------------- project io

    pub fn save_project(&mut self) {
        let path = self.project_file();
        let j = project_to_json(&self.project);
        match json::write(&path, &j) {
            Ok(_) => {
                self.dirty = false;
                self.toast(&format!("Project saved to {}", path.display()));
            }
            Err(e) => self.toast(&format!("Save failed: {}", e)),
        }
    }

    /// Where `Ctrl+S` writes: an explicit path if one was set on the command
    /// line or loaded from a file, otherwise the default config location.
    pub fn project_file(&self) -> PathBuf {
        if !self.settings.last_project.trim().is_empty() {
            return PathBuf::from(&self.settings.last_project);
        }
        crate::io::settings::config_dir().join("project.json")
    }

    pub fn save_project_to(&mut self, path: &std::path::Path) -> bool {
        let j = project_to_json(&self.project);
        match json::write(path, &j) {
            Ok(_) => {
                self.dirty = false;
                self.settings.last_project = path.to_string_lossy().to_string();
                true
            }
            Err(_) => false,
        }
    }

    pub fn load_project_from(&mut self, path: &std::path::Path) -> bool {
        if let Some(j) = json::read(path) {
            if let Some(p) = project_from_json(&j) {
                self.project = p;
                self.history = History::default();
                self.settings.last_project = path.to_string_lossy().to_string();
                self.invalidate_preview();
                return true;
            }
        }
        false
    }

    pub fn load_project(&mut self) -> bool {
        let path = self.project_file();
        if let Some(j) = json::read(&path) {
            if let Some(p) = project_from_json(&j) {
                self.project = p;
                self.history = History::default();
                self.invalidate_preview();
                self.toast("Project loaded");
                return true;
            }
        }
        self.toast("No saved project found");
        false
    }

    /// Writes a CMX 3600 EDL next to the project file.
    pub fn export_edl(&mut self) -> Option<String> {
        let path = self.project_file().with_extension("edl");
        match crate::io::edl::export(&self.project, &path) {
            Ok(n) => {
                self.toast(&format!("EDL · {} events → {}", n, path.display()));
                Some(path.to_string_lossy().to_string())
            }
            Err(e) => {
                self.toast(&format!("EDL export failed: {}", e));
                None
            }
        }
    }

    /// Reads an EDL from next to the project file, or the given path.
    pub fn import_edl(&mut self) -> Option<String> {
        let path = self.project_file().with_extension("edl");
        self.import_edl_from(&path)
    }

    pub fn import_edl_from(&mut self, path: &std::path::Path) -> Option<String> {
        self.push_undo();
        match crate::io::edl::import(path, &mut self.project) {
            Some(imp) => {
                self.invalidate_preview();
                let msg = format!("EDL · {} events imported from {}", imp.events, path.display());
                self.toast(&msg);
                Some(msg)
            }
            None => {
                self.toast(&format!("No readable EDL at {}", path.display()));
                None
            }
        }
    }

    /// Writes the sequence as Final Cut Pro 7 XML next to the project file.
    pub fn export_xml(&mut self) -> Option<String> {
        let path = self.project_file().with_extension("xml");
        self.export_xml_to(&path)
    }

    pub fn export_xml_to(&mut self, path: &std::path::Path) -> Option<String> {
        let path = path.to_path_buf();
        match crate::io::fcp7::export(&self.project, &path) {
            Ok(n) => {
                self.toast(&format!("FCP7 XML · {} clips → {}", n, path.display()));
                Some(path.to_string_lossy().to_string())
            }
            Err(e) => {
                self.toast(&format!("XML export failed: {}", e));
                None
            }
        }
    }

    pub fn import_xml(&mut self) -> Option<String> {
        let path = self.project_file().with_extension("xml");
        self.import_xml_from(&path)
    }

    pub fn import_xml_from(&mut self, path: &std::path::Path) -> Option<String> {
        self.push_undo();
        match crate::io::fcp7::import(path, &mut self.project) {
            Some(imp) => {
                if let (Some(w), Some(h)) = (imp.width, imp.height) {
                    if w >= 16 && h >= 16 {
                        self.project.width = w;
                        self.project.height = h;
                    }
                }
                self.project.name = imp.name.clone();
                self.invalidate_preview();
                let msg = format!("XML · {} clips imported from {}", imp.clips, path.display());
                self.toast(&msg);
                Some(msg)
            }
            None => {
                self.toast(&format!("No readable xmeml at {}", path.display()));
                None
            }
        }
    }

    /// Writes the timeline as an OTIO timeline next to the project file.
    pub fn export_otio(&mut self) -> Option<String> {
        let path = self.project_file().with_extension("otio");
        self.export_otio_to(&path)
    }

    pub fn export_otio_to(&mut self, path: &std::path::Path) -> Option<String> {
        match crate::io::otio::export(&self.project, path) {
            Ok(n) => {
                self.toast(&format!("OTIO · {} clips → {}", n, path.display()));
                Some(path.to_string_lossy().to_string())
            }
            Err(e) => {
                self.toast(&format!("OTIO export failed: {}", e));
                None
            }
        }
    }

    pub fn import_otio_from(&mut self, path: &std::path::Path) -> Option<String> {
        self.push_undo();
        match crate::io::otio::import(path, &mut self.project) {
            Some(imp) => {
                self.invalidate_preview();
                let msg = format!("OTIO · {} clips imported from {}", imp.clips, path.display());
                self.toast(&msg);
                Some(msg)
            }
            None => {
                self.toast(&format!("No readable OTIO timeline at {}", path.display()));
                None
            }
        }
    }

    /// Writes the caption track as SubRip next to the project file.
    pub fn export_srt(&mut self) -> Option<String> {
        let path = self.project_file().with_extension("srt");
        self.export_srt_to(&path)
    }

    pub fn export_srt_to(&mut self, path: &std::path::Path) -> Option<String> {
        match crate::io::srt::export(&self.project, path) {
            Ok(n) => {
                self.toast(&format!("Subtitles · {} cues → {}", n, path.display()));
                Some(path.to_string_lossy().to_string())
            }
            Err(e) => {
                self.toast(&format!("Subtitle export failed: {}", e));
                None
            }
        }
    }

    pub fn import_srt_from(&mut self, path: &std::path::Path) -> Option<String> {
        self.push_undo();
        match crate::io::srt::import(path, &mut self.project) {
            Some(imp) => {
                self.invalidate_preview();
                let msg = format!("Subtitles · {} cues imported onto {}", imp.cues, imp.track);
                self.toast(&msg);
                Some(msg)
            }
            None => {
                self.toast(&format!("No readable subtitles at {}", path.display()));
                None
            }
        }
    }

    pub fn import_media(&mut self) {
        let p = self.browser.import_path.trim().to_string();
        if p.is_empty() {
            self.toast("Enter a file or folder path");
            return;
        }
        let path = PathBuf::from(&p);
        let mut added = 0;
        let mut files: Vec<PathBuf> = Vec::new();
        if path.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&path) {
                for e in rd.flatten() {
                    let fp = e.path();
                    if fp.is_file() {
                        files.push(fp);
                    }
                }
            }
            files.sort();
        } else if path.is_file() {
            files.push(path);
        }
        let mut new_assets = Vec::new();
        for f in files {
            if let Some(a) = asset_from_file(&self.project, &f) {
                new_assets.push(a);
                added += 1;
            }
        }
        if added > 0 {
            self.push_undo();
            for a in new_assets {
                self.project.assets.push(a);
            }
            self.browser.import_open = false;
            self.toast(&format!("Imported {} file(s)", added));
        } else {
            self.toast("No supported media found (PNG, BMP, WAV, MJPEG AVI)");
        }
    }

    /// Imports a single file into the bin and returns its asset id.
    pub fn import_file(&mut self, path: &std::path::Path) -> Option<Id> {
        let asset = asset_from_file(&self.project, path)?;
        let id = asset.id;
        self.push_undo();
        self.project.assets.push(asset);
        self.invalidate_preview();
        self.toast(&format!("Imported {}", path.file_name()?.to_string_lossy()));
        Some(id)
    }

    /// Renders the interface offscreen and writes it as a PNG. Used by
    /// `ui.screenshot` so agents and scripts can look at the editor.
    pub fn screenshot_to(&mut self, path: &str, w: usize, h: usize) -> Result<String, String> {
        self.ui.c.resize(w as i32, h as i32);
        self.ui.input.win_w = w as f32;
        self.ui.input.win_h = h as f32;
        for _ in 0..2 {
            self.ui.c.clear(self.ui.theme.bg);
            self.ui.st.modal_hover = false;
            self.draw();
        }
        crate::io::png::save_png(std::path::Path::new(path), self.ui.c.w as usize, self.ui.c.h as usize, &self.ui.c.px)
            .map_err(|e| format!("write failed: {}", e))?;
        Ok(format!("{} ({}×{})", path, w, h))
    }

    pub fn scan_media_folders(&mut self) {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let mut count = 0;
        for sub in ["Videos", "Pictures", "Music", "Downloads"] {
            let dir = PathBuf::from(&home).join(sub);
            if let Ok(rd) = std::fs::read_dir(&dir) {
                let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
                files.sort();
                for f in files.into_iter().take(24) {
                    if let Some(a) = asset_from_file(&self.project, &f) {
                        self.project.assets.push(a);
                        count += 1;
                    }
                }
            }
        }
        self.toast(&format!("Scanned media folders · {} asset(s)", count));
    }

    // ---------------------------------------------------------------- frame

    /// Panel sizes of the active workspace as [browser, inspector, timeline]
    /// fractions of the window.
    pub fn layout_sizes(&self) -> [f32; 3] {
        self.settings.sizes[self.layout.min(7)]
    }

    pub fn set_layout_size(&mut self, which: usize, v: f32) {
        let l = self.layout.min(7);
        self.settings.sizes[l][which] = v.clamp(0.0, 1.0);
        self.settings.save();
    }

    /// Apply the behavioural part of a workspace: aspect of the program monitor,
    /// which inspector group is expanded, what gets selected, mixer emphasis.
    pub fn apply_workspace(&mut self, idx: usize) {
        // portrait program monitor for short-form vertical
        self.preview.vertical = idx == 3;
        match idx {
            5 => {
                // colour grading: colour group open, transform collapsed
                self.insp.open = [true, false, false, true, false, false, false, false, true, false, false, false, false, false];
                self.insp.scroll = 0.0;
                if self.selected.is_none() {
                    self.selected = self.first_visual_clip();
                }
            }
            6 => {
                // audio mixing: select an audio clip if there is one
                let audio = self
                    .project
                    .tracks
                    .iter()
                    .filter(|t| t.kind == TrackKind::Audio)
                    .flat_map(|t| t.clips.iter())
                    .map(|c| c.id)
                    .next();
                if let Some(id) = audio {
                    self.selected = Some(id);
                    self.selected_track = self.project.track_of_clip(id).unwrap_or(0);
                }
                self.insp.open = [true, true, true, true, false, false, false, false, false, false, false, false, false, false];
                self.insp.scroll = 0.0;
            }
            3 => {
                self.insp.open[0] = true;
                self.insp.open[1] = true;
            }
            _ => {}
        }
        self.settings.save();
    }

    fn first_visual_clip(&self) -> Option<Id> {
        self.project
            .tracks
            .iter()
            .filter(|t| t.kind == TrackKind::Video)
            .flat_map(|t| t.clips.iter())
            .map(|c| c.id)
            .next()
    }

    pub fn set_layout(&mut self, idx: usize) {
        self.layout = idx.min(LAYOUT_NAMES.len() - 1);
        self.settings.layout = self.layout;
        self.apply_workspace(self.layout);
        self.settings.save();
        self.toast(&format!("{} workspace", LAYOUT_NAMES[self.layout]));
    }

    /// Draw one frame of the application.
    pub fn draw(&mut self) {
        self.ui.c.reset_clip();
        let wpx = self.ui.c.w as f32;
        let hpx = self.ui.c.h as f32;
        self.ui.c.clear(self.ui.theme.bg);
        // top bar
        ui::topbar::draw(self);
        // main panels
        let body = Rect::new(0.0, ui::theme::size::TOPBAR, wpx, hpx - ui::theme::size::TOPBAR);
        let lm = self.layout_sizes();
        let min_tl = if body.h > 620.0 { 300.0 } else { 210.0 };
        let timeline_h = (body.h * lm[2]).clamp(min_tl, body.h - 190.0);
        let upper = Rect::new(body.x, body.y, body.w, (body.h - timeline_h - 6.0).max(160.0));
        let timeline_rect = Rect::new(body.x, upper.bottom() + 6.0, body.w, hpx - upper.bottom() - 6.0);

        let browser_w = (wpx * lm[0]).clamp(210.0, wpx * 0.46);
        let insp_w = (wpx * lm[1]).clamp(0.0, wpx * 0.40);
        let browser_rect = Rect::new(body.x, upper.y, browser_w, upper.h);
        let insp_rect = Rect::new(body.right() - insp_w, upper.y, insp_w, upper.h);
        let center = Rect::new(browser_rect.right(), upper.y, (insp_rect.x - browser_rect.right()).max(200.0), upper.h);

        ui::browser::draw(self, browser_rect);
        if insp_w > 40.0 {
            ui::inspector::draw(self, insp_rect);
        }
        let (center, scope_rect) = if self.show_scopes && center.w > 420.0 {
            let sw = ui::scopes::WIDTH.min(center.w * 0.42);
            let sc = Rect::new(center.right() - sw, center.y, sw, center.h);
            (Rect::new(center.x, center.y, center.w - sw - 6.0, center.h), Some(sc))
        } else {
            (center, None)
        };
        ui::preview::draw(self, center);
        if let Some(sc) = scope_rect {
            match self.scope_kind2 {
                Some(k2) => {
                    // two scopes share the column: the first keeps the larger
                    // half, because a waveform needs height and a histogram does
                    // not
                    let h1 = (sc.h * 0.58).floor();
                    let top = Rect::new(sc.x, sc.y, sc.w, h1);
                    let bottom = Rect::new(sc.x, sc.y + h1 + 6.0, sc.w, sc.h - h1 - 6.0);
                    ui::scopes::draw(self, top, self.scope_kind);
                    ui::scopes::draw(self, bottom, k2);
                }
                None => ui::scopes::draw(self, sc, self.scope_kind),
            }
        }
        ui::timeline::draw(self, timeline_rect);

        // splitters
        self.splitters(browser_rect, insp_rect, timeline_rect, hpx);

        // overlays (menus, dialogs, tooltips, toasts)
        ui::overlays::draw(self);
        if self.export.open {
            ui::export::draw(self);
        }
        ui::overlays::draw_toasts(self);
    }

    fn splitters(&mut self, browser: Rect, insp: Rect, timeline: Rect, hpx: f32) {
        let t = self.ui.theme.clone();
        let vx = browser.right();
        let split_a = Rect::new(vx - 3.0, browser.y, 6.0, browser.h);
        let hit_a = self.ui.hit("split-browser", split_a, "");
        if hit_a.hovered || self.ui.st.active == "split-browser" {
            self.ui.set_cursor(1);
        }
        if hit_a.down && self.ui.input.left_down {
            let w = (browser.w + self.ui.input.mouse.0 - self.ui.st.drag.start_mouse.0)
                .clamp(210.0, (self.ui.c.w as f32) * 0.46);
            self.set_layout_size(0, w / self.ui.c.w as f32);
        }
        self.ui.c.fill_rect(split_a.inset(2.5), t.border);
        let ix = insp.x;
        let split_b = Rect::new(ix - 3.0, insp.y, 6.0, insp.h);
        let hit_b = self.ui.hit("split-inspector", split_b, "");
        if hit_b.hovered || self.ui.st.active == "split-inspector" {
            self.ui.set_cursor(1);
        }
        if hit_b.down && self.ui.input.left_down {
            let w = (insp.w - (self.ui.input.mouse.0 - self.ui.st.drag.start_mouse.0))
                .clamp(240.0, (self.ui.c.w as f32) * 0.40);
            self.set_layout_size(1, w / self.ui.c.w as f32);
        }
        self.ui.c.fill_rect(split_b.inset(2.5), t.border);
        let ty = timeline.y;
        let split_c = Rect::new(0.0, ty - 4.0, self.ui.c.w as f32, 8.0);
        let hit_c = self.ui.hit("split-timeline", split_c, "");
        if hit_c.hovered || self.ui.st.active == "split-timeline" {
            self.ui.set_cursor(3);
        }
        if hit_c.down && self.ui.input.left_down {
            let dy = self.ui.input.mouse.1 - self.ui.st.mouse_start.1;
            let h = (hpx - ty - dy).clamp(150.0, hpx * 0.62);
            self.set_layout_size(2, h / (hpx - ui::theme::size::TOPBAR));
        }
        let _ = timeline;
    }

    /// Processes global keyboard shortcuts.
    pub fn shortcuts(&mut self) {
        let inp = self.ui.input.clone();
        if self.ui.is_focused("") == false && !self.ui.st.focus.is_empty() {
            return;
        }
        if self.export.open {
            return;
        }
        let ctrl = inp.mods.ctrl;
        use ui::KeyCode::*;
        if ctrl && inp.pressed(Char('z')) {
            if inp.mods.shift {
                self.redo();
            } else {
                self.undo();
            }
        }
        if ctrl && inp.pressed(Char('y')) {
            self.redo();
        }
        if ctrl && inp.pressed(Char('s')) {
            self.save_project();
        }
        if ctrl && inp.pressed(Char('e')) {
            self.open_export();
        }
        if ctrl && inp.pressed(Char('d')) {
            self.duplicate_selected();
        }
        if ctrl && inp.pressed(Char('c')) {
            self.copy_selected();
        }
        if ctrl && inp.pressed(Char('v')) {
            self.paste();
        }
        if ctrl && inp.pressed(Char('k')) {
            self.add_keyframe(self.insp.keyframe_prop);
        }
        if ctrl && inp.pressed(Char('a')) {
            self.dispatch("select-all");
        }
        if ctrl && inp.pressed(Char('i')) {
            self.dispatch("import");
        }
        if inp.pressed(Space) && !ctrl {
            self.toggle_play();
        }
        if inp.pressed(Char('s')) && !ctrl {
            self.split_at_playhead();
        }
        if inp.pressed(Char('m')) && !ctrl {
            self.add_marker();
        }
        if inp.pressed(Char('k')) && !ctrl {
            self.toggle_keyframe(self.insp.keyframe_prop);
        }
        if inp.pressed(Delete) || inp.pressed(Backspace) {
            if !ctrl {
                if inp.mods.shift {
                    self.ripple_delete();
                } else {
                    self.delete_selected();
                }
            }
        }
        if inp.pressed(Char('n')) && !ctrl {
            self.timeline.snap = !self.timeline.snap;
            self.settings.snap = self.timeline.snap;
            self.settings.save();
            self.toast(if self.timeline.snap { "Snapping on" } else { "Snapping off" });
        }
        if inp.pressed(Char('?')) && !ctrl {
            self.show_shortcuts = !self.show_shortcuts;
        }
        if inp.pressed(Char('b')) && !ctrl {
            self.freeze_frame();
        }
        if inp.pressed(Char('r')) && !ctrl {
            self.rotate_clip();
        }
        if inp.pressed(Char('f')) && !ctrl {
            self.preview.fit = true;
        }
        if inp.pressed(Char('=')) || inp.pressed(Char('+')) {
            self.zoom_in();
        }
        if inp.pressed(Char('-')) || inp.pressed(Char('_')) {
            self.zoom_out();
        }
        if inp.pressed(Left) {
            if inp.mods.shift {
                self.set_playhead(self.playhead - 1.0);
            } else {
                self.step_frame(-1);
            }
        }
        if inp.pressed(Right) {
            if inp.mods.shift {
                self.set_playhead(self.playhead + 1.0);
            } else {
                self.step_frame(1);
            }
        }
        if inp.pressed(Home) {
            self.set_playhead(0.0);
        }
        if inp.pressed(End) {
            let d = self.project.duration();
            self.set_playhead(d);
        }
        if inp.pressed(Escape) {
            self.ui.st.menu = None;
            self.ui.st.focus.clear();
            self.show_shortcuts = false;
            self.show_settings = false;
        }
        for (i, key) in ['1', '2', '3', '4', '5', '6', '7', '8'].iter().enumerate() {
            if inp.mods.alt && inp.pressed(Char(*key)) {
                self.set_layout(i);
            }
        }
    }

    /// Cached small thumbnail for an asset (rendered procedurally on demand).
    pub fn thumb(&mut self, asset_id: Id, w: usize, h: usize) -> Option<Rc<Image>> {
        if let Some(t) = self.thumbs.get(&asset_id) {
            if t.w == w && t.h == h {
                return Some(t.clone());
            }
        }
        let asset = self.project.asset(asset_id)?.clone();
        let img = if let Some(tb) = &asset.thumb {
            crate::engine::resize_cover(tb, w, h)
        } else if let Some(im) = &asset.image {
            crate::engine::resize_cover(im, w, h)
        } else if let Some(scene) = asset.scene {
            crate::engine::generate_scene(scene, 1.4, w, h, asset.tint)
        } else {
            return None;
        };
        let rc = Rc::new(img);
        self.thumbs.insert(asset_id, rc.clone());
        Some(rc)
    }

    /// One full application frame.
    pub fn frame(&mut self) {
        self.pump_control();
        self.ui.begin_frame(self.ui.input.clone());
        self.step();
    }

    /// Drains queued control-channel requests and answers them.
    pub fn pump_control(&mut self) {
        let mut pending = Vec::new();
        if let Some(link) = &self.control {
            while let Ok(req) = link.rx.try_recv() {
                pending.push(req);
            }
        }
        for req in pending {
            let reply = self.control_request(&req.line);
            let _ = req.reply.send(reply);
        }
    }

    fn control_request(&mut self, line: &str) -> String {
        use crate::platform::control::{reply_err, reply_ok};
        let req = match crate::io::json::Json::parse(line) {
            Some(j) => j,
            None => return reply_err("invalid JSON"),
        };
        let method = req.get("method").map(|v| v.as_str().to_string()).unwrap_or_default();
        let params = req.get("params").cloned().unwrap_or_else(crate::io::json::Json::obj);
        match method.as_str() {
            "engine.execute" => {
                let id = params
                    .get("command")
                    .or_else(|| params.get("id"))
                    .map(|v| v.as_str().to_string());
                let id = match id {
                    Some(v) => v,
                    None => return reply_err("missing command id"),
                };
                let args = params
                    .get("params")
                    .or_else(|| params.get("args"))
                    .cloned()
                    .unwrap_or_else(crate::io::json::Json::obj);
                match crate::commands::execute(self, &id, args) {
                    Ok(msg) => reply_ok(crate::io::json::Json::s(&msg)),
                    Err(e) => reply_err(&e),
                }
            }
            "engine.executeLine" => {
                let l = params.get("line").map(|v| v.as_str().to_string()).unwrap_or_default();
                match crate::commands::execute_line(self, &l) {
                    Ok(msg) => reply_ok(crate::io::json::Json::s(&msg)),
                    Err(e) => reply_err(&e),
                }
            }
            "engine.list" => reply_ok(crate::commands::catalogue()),
            "engine.summary" | "project.summary" => reply_ok(crate::commands::summary(self)),
            "ui.screenshot" => {
                let path = params.get("path").map(|v| v.as_str().to_string()).unwrap_or_else(|| "frame.png".into());
                let w = params.get("width").map(|v| v.as_i64()).unwrap_or(1600).clamp(320, 4096) as usize;
                let h = params.get("height").map(|v| v.as_i64()).unwrap_or(950).clamp(240, 4096) as usize;
                match self.screenshot_to(&path, w, h) {
                    Ok(msg) => reply_ok(crate::io::json::Json::s(&msg)),
                    Err(e) => reply_err(&e),
                }
            }
            "app.quit" => {
                self.exit = true;
                reply_ok(crate::io::json::Json::s("bye"))
            }
            other => reply_err(&format!("unknown method `{}`", other)),
        }
    }

    /// Everything a frame does *after* input has been latched. Split out so an
    /// alternate platform (the browser preview) can feed input itself.
    pub fn step(&mut self) {
        // snapshot for implicit undo of drag-style edits
        self.pre_frame_project = Some(self.project.clone());
        self.ui.st.edit_began = false;
        self.shortcuts();
        let before = self.playhead;
        self.tick_time(self.ui.input.dt as f64);
        let _ = before;
        self.tick_export();
        self.draw();
        // implicit undo: a slider/drag or text edit started this frame
        if self.ui.st.edit_began {
            if let Some(p) = self.pre_frame_project.take() {
                self.history.push(&p);
            }
        }
        self.ui.input.end_frame();
        // fps meter
        self.frame_time_accum += self.ui.input.dt;
        self.frame_counter += 1;
        if self.frame_time_accum > 0.5 {
            self.fps_meter = self.frame_counter as f32 / self.frame_time_accum;
            self.frame_counter = 0;
            self.frame_time_accum = 0.0;
        }
    }
}


// ============================================================ project setup


fn add_scene_asset(p: &mut Project, name: &str, scene: Scene, dur: f64, tint: [u8; 3], tag: &str) -> Id {
    let id = p.new_id();
    let mut a = Asset::placeholder(id, name, AssetKind::Generator, dur);
    a.scene = Some(scene);
    a.tint = tint;
    a.tag = tag.to_string();
    a.folder = "Footage".into();
    p.assets.push(a);
    id
}

fn add_audio_asset(p: &mut Project, name: &str, mut buf: crate::model::AudioBuffer, tag: &str) -> Id {
    let id = p.new_id();
    // cache a waveform overview once; the timeline and browser reuse it
    buf.peak_envelope(600);
    let mut a = Asset::placeholder(id, name, AssetKind::Audio, buf.duration());
    a.audio = Some(Rc::new(buf));
    a.tag = tag.to_string();
    a.folder = "Audio".into();
    p.assets.push(a);
    id
}

pub fn demo_project() -> Project {
    let mut p = Project::new_empty();
    p.name = "Neon Drift — Trailer Cut".into();
    p.tracks.clear();
    p.tracks.push(Track::new(0, "Captions", TrackKind::Caption));
    p.tracks.push(Track::new(0, "Text 1", TrackKind::Text));
    p.tracks.push(Track::new(0, "Overlay", TrackKind::Video));
    p.tracks.push(Track::new(0, "Video 1", TrackKind::Video));
    p.tracks.push(Track::new(0, "Audio 1".to_string().as_str(), TrackKind::Audio));
    p.tracks.push(Track::new(0, "Audio 2", TrackKind::Audio));
    for t in &mut p.tracks {
        t.id = p.next_id;
        p.next_id += 1;
    }

    // ---- media library
    let aurora = add_scene_asset(&mut p, "Aurora Flow 01", Scene::Aurora, 8.0, [120, 90, 200], "abstract");
    let neon = add_scene_asset(&mut p, "Neon Grid 02", Scene::NeonGrid, 7.0, [90, 200, 255], "city");
    let ocean = add_scene_asset(&mut p, "Ocean Pulse 03", Scene::Ocean, 6.0, [50, 140, 220], "nature");
    let sunset = add_scene_asset(&mut p, "Sunset Ridge 04", Scene::Sunset, 6.0, [255, 140, 80], "nature");
    let particles = add_scene_asset(&mut p, "Dust Particles 05", Scene::Particles, 9.0, [200, 220, 255], "overlay");
    let countdown = add_scene_asset(&mut p, "Slate & Countdown", Scene::Countdown, 5.0, [120, 120, 140], "utility");
    let bars = add_scene_asset(&mut p, "Colour Bars", Scene::TestPattern, 5.0, [255, 255, 255], "utility");
    let grad = add_scene_asset(&mut p, "Deep Gradient", Scene::Gradient, 10.0, [40, 60, 120], "abstract");

    let music1 = add_audio_asset(&mut p, "Neon Drive (music)", engine::synth_music(0, 32.0), "music");
    let music2 = add_audio_asset(&mut p, "Ambient Pad (music)", engine::synth_music(1, 30.0), "music");
    let music3 = add_audio_asset(&mut p, "Lo-Fi Loop (music)", engine::synth_music(2, 28.0), "music");
    let sfx_whoosh = add_audio_asset(&mut p, "Whoosh", engine::synth_sfx(0), "sfx");
    let sfx_click = add_audio_asset(&mut p, "UI Click", engine::synth_sfx(1), "sfx");
    let sfx_riser = add_audio_asset(&mut p, "Riser", engine::synth_sfx(2), "sfx");
    let sfx_impact = add_audio_asset(&mut p, "Impact", engine::synth_sfx(3), "sfx");

    // ---- clips
    let v1 = 3usize; // Video 1
    let ov = 2usize; // Overlay
    let txt = 1usize;
    let cap = 0usize;
    let a1 = 4usize;
    let a2 = 5usize;

    let place = |p: &mut Project,
                     ti: usize,
                     asset: Id,
                     start: f64,
                     dur: f64,
                     kind: ClipKind,
                     name: &str,
                     filters: Option<Filters>,
                     anim: AnimPreset|
     -> Id {
        let mut c = Clip::new(0, kind, name, start, dur);
        c.id = p.next_id;
        p.next_id += 1;
        c.asset = Some(asset);
        if let Some(f) = filters {
            c.filters = f;
        }
        c.anim = anim;
        c.anim_dur = 0.8;
        p.tracks[ti].clips.push(c.clone());
        c.id
    };

    let warm = Filters { contrast: 8.0, saturation: 10.0, temperature: 12.0, ..Default::default() };
    place(&mut p, v1, aurora, 0.0, 5.0, ClipKind::Video, "Aurora Flow 01", Some(warm), AnimPreset::FadeIn);
    place(&mut p, v1, neon, 5.0, 6.0, ClipKind::Video, "Neon Grid 02", Some(Filters { contrast: 14.0, saturation: 18.0, shadows: -8.0, ..Default::default() }), AnimPreset::FadeIn);
    place(&mut p, v1, ocean, 11.0, 5.0, ClipKind::Video, "Ocean Pulse 03", None, AnimPreset::FadeIn);
    place(&mut p, v1, sunset, 16.0, 6.0, ClipKind::Video, "Sunset Ridge 04", Some(Filters { temperature: 20.0, contrast: 10.0, ..Default::default() }), AnimPreset::None);
    place(&mut p, v1, countdown, 22.0, 3.0, ClipKind::Video, "Slate & Countdown", None, AnimPreset::None);

    // overlay: particles with screen blend
    let mut pc = Clip::new(0, ClipKind::Video, "Dust Particles 05", 2.0, 8.0);
    pc.id = p.next_id;
    p.next_id += 1;
    pc.asset = Some(particles);
    pc.blend = BlendMode::Screen;
    pc.transform.opacity = 62.0;
    p.tracks[ov].clips.push(pc);

    // text titles
    let mut title = Clip::new(0, ClipKind::Text, "Main Title", 0.6, 4.4);
    title.id = p.next_id;
    p.next_id += 1;
    title.text.content = "NEON DRIFT".into();
    title.text.size = 108.0;
    title.text.tracking = 8.0;
    title.text.anim = TextAnim::PopIn;
    title.anim = AnimPreset::FadeIn;
    p.tracks[txt].clips.push(title);

    let mut sub = Clip::new(0, ClipKind::Text, "Subtitle Line", 5.4, 4.6);
    sub.id = p.next_id;
    p.next_id += 1;
    sub.text.content = "a short film about light".into();
    sub.text.size = 44.0;
    sub.text.tracking = 1.5;
    sub.text.anim = TextAnim::SlideUp;
    sub.transform.y = 30.0;
    p.tracks[txt].clips.push(sub);

    let mut lower = Clip::new(0, ClipKind::Text, "Lower Third", 12.0, 4.0);
    lower.id = p.next_id;
    p.next_id += 1;
    lower.text.content = "MIRA OKONKWO\nDirector of Photography".into();
    lower.text.size = 38.0;
    lower.text.align = TextAlign::Left;
    lower.text.bg = true;
    lower.text.bg_opacity = 0.4;
    lower.text.anim = TextAnim::SlideUp;
    lower.transform.x = -24.0;
    lower.transform.y = 28.0;
    p.tracks[txt].clips.push(lower);

    let mut endtitle = Clip::new(0, ClipKind::Text, "End Card", 18.0, 4.5);
    endtitle.id = p.next_id;
    p.next_id += 1;
    endtitle.text.content = "FILMNOOB STUDIO\nmade in pure rust".into();
    endtitle.text.size = 56.0;
    endtitle.text.tracking = 3.0;
    endtitle.text.anim = TextAnim::FadeIn;
    p.tracks[txt].clips.push(endtitle);

    // captions
    let caps = [
        (1.0, 2.6, "Every frame begins with a decision."),
        (4.2, 2.8, "Colour, motion, and rhythm all matter."),
        (8.0, 2.8, "Trim it tight. Keep the energy."),
        (12.4, 3.0, "Layer the details — text, grain, glow."),
        (17.0, 3.0, "Then export and ship it."),
    ];
    for (i, (start, dur, text)) in caps.iter().enumerate() {
        let mut c = Clip::new(0, ClipKind::Caption, &format!("Caption {}", i + 1), *start, *dur);
        c.id = p.next_id;
        p.next_id += 1;
        c.text.content = text.to_string();
        c.text.size = 40.0;
        c.text.shadow = true;
        c.text.anim = TextAnim::FadeIn;
        c.transform.y = 40.0;
        c.caption_index = Some(i);
        p.tracks[cap].clips.push(c);
    }

    // audio
    let mut m = Clip::new(0, ClipKind::Audio, "Neon Drive (music)", 0.0, 32.0);
    m.id = p.next_id;
    p.next_id += 1;
    m.asset = Some(music1);
    m.audio.volume = 72.0;
    m.audio.fade_in = 1.2;
    m.audio.fade_out = 2.4;
    p.tracks[a1].clips.push(m);

    let mut riser = Clip::new(0, ClipKind::Audio, "Riser", 4.6, 1.6);
    riser.id = p.next_id;
    p.next_id += 1;
    riser.asset = Some(sfx_riser);
    riser.audio.volume = 60.0;
    p.tracks[a2].clips.push(riser);

    let mut impact = Clip::new(0, ClipKind::Audio, "Impact", 16.0, 1.2);
    impact.id = p.next_id;
    p.next_id += 1;
    impact.asset = Some(sfx_impact);
    impact.audio.volume = 85.0;
    p.tracks[a2].clips.push(impact);

    let mut whoosh = Clip::new(0, ClipKind::Audio, "Whoosh", 10.9, 0.9);
    whoosh.id = p.next_id;
    p.next_id += 1;
    whoosh.asset = Some(sfx_whoosh);
    whoosh.audio.volume = 55.0;
    p.tracks[a2].clips.push(whoosh);

    // a couple of keyframed moves on the overlay
    if let Some(c) = p.tracks[ov].clips.first_mut() {
        c.keyframes.push(Keyframe { prop: Prop::Opacity, t: 0.0, value: 0.0 });
        c.keyframes.push(Keyframe { prop: Prop::Opacity, t: 1.5, value: 70.0 });
        c.keyframes.push(Keyframe { prop: Prop::Opacity, t: 6.5, value: 60.0 });
        c.keyframes.push(Keyframe { prop: Prop::Opacity, t: 8.0, value: 0.0 });
        c.keyframes.push(Keyframe { prop: Prop::Scale, t: 0.0, value: 108.0 });
        c.keyframes.push(Keyframe { prop: Prop::Scale, t: 8.0, value: 96.0 });
        sort_keyframes(c);
    }

    p.markers = vec![5.0, 11.0, 16.0, 22.0];
    p.folders = vec!["All Media".into(), "Footage".into(), "Audio".into(), "Titles".into()];
    p.sort_clips();
    // prune unused asset ids warnings
    let _ = (bars, grad, music2, music3, sfx_click);
    p
}

pub fn seed_demo_assets(p: &mut Project) {
    seed_empty_project(p);
}

fn seed_empty_project(p: &mut Project) {
    add_scene_asset(p, "Aurora Flow", Scene::Aurora, 8.0, [120, 90, 200], "abstract");
    add_scene_asset(p, "Neon Grid", Scene::NeonGrid, 7.0, [90, 200, 255], "city");
    add_scene_asset(p, "Ocean Pulse", Scene::Ocean, 6.0, [50, 140, 220], "nature");
    add_scene_asset(p, "Colour Bars", Scene::TestPattern, 5.0, [255, 255, 255], "utility");
    add_audio_asset(p, "Ambient Pad (music)", engine::synth_music(1, 24.0), "music");
    add_audio_asset(p, "Whoosh", engine::synth_sfx(0), "sfx");
    add_audio_asset(p, "Impact", engine::synth_sfx(3), "sfx");
}

// ------------------------------------------------------------- import files

fn asset_from_file(project: &Project, path: &std::path::Path) -> Option<Asset> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    let mut id = project.next_id;
    id = id.wrapping_add(project.assets.len() as u64 + 1);
    let name = path.file_stem()?.to_string_lossy().to_string();
    match ext.as_str() {
        "png" | "bmp" => {
            let img = png::load_image(path)?;
            let mut a = Asset::placeholder(id, &name, AssetKind::Image, 5.0);
            a.width = img.w as u32;
            a.height = img.h as u32;
            a.path = Some(path.to_string_lossy().to_string());
            a.thumb = Some(Rc::new(img.thumbnail(320, 180)));
            a.image = Some(Rc::new(img));
            a.folder = "Media".into();
            Some(a)
        }
        "wav" => {
            let buf = wav::load_wav(path)?;
            let mut a = Asset::placeholder(id, &name, AssetKind::Audio, buf.duration());
            a.path = Some(path.to_string_lossy().to_string());
            a.audio = Some(Rc::new(buf));
            a.width = 0;
            a.height = 0;
            a.folder = "Audio".into();
            Some(a)
        }
        "avi" => {
            let idx = crate::io::avi::index(path)?;
            let mut a = Asset::placeholder(id, &name, AssetKind::Video, idx.frames.len() as f64 / idx.fps.max(1.0));
            a.width = idx.width;
            a.height = idx.height;
            a.path = Some(path.to_string_lossy().to_string());
            let video = crate::model::VideoRef {
                path: a.path.clone().unwrap_or_default(),
                fps: idx.fps,
                width: idx.width,
                height: idx.height,
                frames: idx.frames.clone(),
            };
            a.duration = video.duration();
            a.video = Some(Rc::new(video));
            // a poster frame for the bin, and the sound track if the file has one
            if let Some((off, len)) = idx.frames.first() {
                if let Some(first) = crate::io::avi::frame_at(path, *off, *len) {
                    a.thumb = Some(Rc::new(first.thumbnail(320, 180)));
                }
            }
            if !idx.pcm.is_empty() {
                let mut samples = Vec::with_capacity(idx.pcm.len() / 2);
                for pair in idx.pcm.chunks_exact(2) {
                    samples.push(i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.0);
                }
                let mut buf = crate::model::AudioBuffer {
                    sample_rate: idx.sample_rate.max(1),
                    channels: idx.channels.max(1),
                    samples,
                    peaks: None,
                };
                buf.peak_envelope(600);
                a.audio = Some(Rc::new(buf));
            }
            a.folder = "Media".into();
            Some(a)
        }
        _ => None,
    }
}

/// Converts the engine's interleaved f32 mix to 16-bit PCM, clipping safely.
fn f32_to_pcm16(samples: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(samples.len() * 2);
    for &s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

// ------------------------------------------------------------ serialisation

pub fn project_to_json(p: &Project) -> json::Json {
    let mut j = json::Json::obj();
    j.set("name", json::Json::s(&p.name));
    j.set("width", json::Json::f(p.width as f64));
    j.set("height", json::Json::f(p.height as f64));
    j.set("fps", json::Json::f(p.fps));
    j.set("next_id", json::Json::f(p.next_id as f64));
    j.set(
        "markers",
        json::Json::Arr(p.markers.iter().map(|m| json::Json::f(*m)).collect()),
    );
    let mut assets = Vec::new();
    for a in &p.assets {
        let mut aj = json::Json::obj();
        aj.set("id", json::Json::f(a.id as f64));
        aj.set("name", json::Json::s(&a.name));
        aj.set("kind", json::Json::s(a.kind.label()));
        aj.set("duration", json::Json::f(a.duration));
        aj.set("folder", json::Json::s(&a.folder));
        aj.set("tag", json::Json::s(&a.tag));
        if let Some(path) = &a.path {
            aj.set("path", json::Json::s(path));
        }
        if let Some(scene) = a.scene {
            aj.set(
                "scene",
                json::Json::s(match scene {
                    Scene::Aurora => "aurora",
                    Scene::NeonGrid => "neongrid",
                    Scene::Ocean => "ocean",
                    Scene::Sunset => "sunset",
                    Scene::Particles => "particles",
                    Scene::Countdown => "countdown",
                    Scene::TestPattern => "testpattern",
                    Scene::Solid => "solid",
                    Scene::Gradient => "gradient",
                }),
            );
            aj.set(
                "tint",
                json::Json::Arr(vec![
                    json::Json::f(a.tint[0] as f64),
                    json::Json::f(a.tint[1] as f64),
                    json::Json::f(a.tint[2] as f64),
                ]),
            );
        }
        assets.push(aj);
    }
    j.set("assets", json::Json::Arr(assets));
    let mut tracks = Vec::new();
    for t in &p.tracks {
        let mut tj = json::Json::obj();
        tj.set("id", json::Json::f(t.id as f64));
        tj.set("name", json::Json::s(&t.name));
        tj.set("kind", json::Json::s(t.kind.label()));
        tj.set("muted", json::Json::b(t.muted));
        tj.set("hidden", json::Json::b(t.hidden));
        tj.set("locked", json::Json::b(t.locked));
        tj.set("volume", json::Json::f(t.volume as f64));
        let mut clips = Vec::new();
        for c in &t.clips {
            clips.push(clip_to_json(c));
        }
        tj.set("clips", json::Json::Arr(clips));
        tracks.push(tj);
    }
    j.set("tracks", json::Json::Arr(tracks));
    j
}

fn clip_to_json(c: &Clip) -> json::Json {
    let mut j = json::Json::obj();
    j.set("id", json::Json::f(c.id as f64));
    j.set("name", json::Json::s(&c.name));
    j.set("kind", json::Json::s(match c.kind {
        ClipKind::Video => "video",
        ClipKind::Image => "image",
        ClipKind::Audio => "audio",
        ClipKind::Text => "text",
        ClipKind::Caption => "caption",
        ClipKind::Sticker => "sticker",
        ClipKind::Shape => "shape",
        ClipKind::Adjustment => "adjustment",
    }));
    if let Some(a) = c.asset {
        j.set("asset", json::Json::f(a as f64));
    }
    j.set("start", json::Json::f(c.start));
    j.set("dur", json::Json::f(c.dur));
    j.set("src_in", json::Json::f(c.src_in));
    j.set("speed", json::Json::f(c.speed as f64));
    j.set("reversed", json::Json::b(c.reversed));
    j.set("freeze", json::Json::b(c.freeze));
    j.set("enabled", json::Json::b(c.enabled));
    j.set("blend", json::Json::s(c.blend.label()));
    j.set("anim", json::Json::s(c.anim.label()));
    let mut tr = json::Json::obj();
    tr.set("x", json::Json::f(c.transform.x as f64));
    tr.set("y", json::Json::f(c.transform.y as f64));
    tr.set("scale", json::Json::f(c.transform.scale as f64));
    tr.set("rotation", json::Json::f(c.transform.rotation as f64));
    tr.set("opacity", json::Json::f(c.transform.opacity as f64));
    tr.set("flip_h", json::Json::b(c.transform.flip_h));
    tr.set("flip_v", json::Json::b(c.transform.flip_v));
    j.set("transform", tr);
    let mut f = json::Json::obj();
    f.set("exposure", json::Json::f(c.filters.exposure as f64));
    f.set("brightness", json::Json::f(c.filters.brightness as f64));
    f.set("contrast", json::Json::f(c.filters.contrast as f64));
    f.set("saturation", json::Json::f(c.filters.saturation as f64));
    f.set("temperature", json::Json::f(c.filters.temperature as f64));
    f.set("tint", json::Json::f(c.filters.tint as f64));
    f.set("highlights", json::Json::f(c.filters.highlights as f64));
    f.set("shadows", json::Json::f(c.filters.shadows as f64));
    f.set("vignette", json::Json::f(c.filters.vignette as f64));
    f.set("grain", json::Json::f(c.filters.grain as f64));
    f.set("blur", json::Json::f(c.filters.blur as f64));
    f.set("grayscale", json::Json::f(c.filters.grayscale as f64));
    j.set("filters", f);
    let mut tj = json::Json::obj();
    tj.set("content", json::Json::s(&c.text.content));
    tj.set("size", json::Json::f(c.text.size as f64));
    tj.set("tracking", json::Json::f(c.text.tracking as f64));
    tj.set("font", json::Json::f(c.text.font as f64));
    tj.set("bold", json::Json::b(c.text.bold));
    tj.set("bg", json::Json::b(c.text.bg));
    tj.set("anim", json::Json::s(c.text.anim.label()));
    tj.set(
        "color",
        json::Json::Arr(vec![
            json::Json::f(c.text.color[0] as f64),
            json::Json::f(c.text.color[1] as f64),
            json::Json::f(c.text.color[2] as f64),
        ]),
    );
    j.set("text", tj);
    let mut aj = json::Json::obj();
    aj.set("volume", json::Json::f(c.audio.volume as f64));
    aj.set("fade_in", json::Json::f(c.audio.fade_in));
    aj.set("fade_out", json::Json::f(c.audio.fade_out));
    aj.set("pan", json::Json::f(c.audio.pan as f64));
    aj.set("denoise", json::Json::f(c.audio.denoise as f64));
    j.set("audio", aj);
    let kfs: Vec<json::Json> = c
        .keyframes
        .iter()
        .map(|k| {
            let mut kk = json::Json::obj();
            kk.set("prop", json::Json::s(k.prop.key()));
            kk.set("t", json::Json::f(k.t));
            kk.set("v", json::Json::f(k.value as f64));
            kk
        })
        .collect();
    j.set("keyframes", json::Json::Arr(kfs));
    j
}

pub fn project_from_json(j: &json::Json) -> Option<Project> {
    let mut p = Project::new_empty();
    p.tracks.clear();
    p.name = j.get("name").map(|v| v.as_str().to_string()).unwrap_or_else(|| "Project".into());
    p.width = j.get("width").map(|v| v.as_u64() as u32).unwrap_or(1920);
    p.height = j.get("height").map(|v| v.as_u64() as u32).unwrap_or(1080);
    p.fps = j.get("fps").map(|v| v.as_f64()).unwrap_or(30.0);
    p.next_id = j.get("next_id").map(|v| v.as_u64()).unwrap_or(1000);
    if let Some(ms) = j.get("markers") {
        p.markers = ms.as_arr().iter().map(|m| m.as_f64()).collect();
    }
    for a in j.get("assets").map(|v| v.as_arr()).unwrap_or(&[]) {
        let id = a.get("id").map(|v| v.as_u64()).unwrap_or(0);
        let name = a.get("name").map(|v| v.as_str()).unwrap_or("asset");
        let kind = match a.get("kind").map(|v| v.as_str()).unwrap_or("Video") {
            "Audio" => AssetKind::Audio,
            "Image" => AssetKind::Image,
            "Generator" | "Generated" => AssetKind::Generator,
            "Sticker" => AssetKind::Sticker,
            "Text" => AssetKind::Text,
            _ => AssetKind::Video,
        };
        let mut asset = Asset::placeholder(id, name, kind, a.get("duration").map(|v| v.as_f64()).unwrap_or(5.0));
        asset.folder = a.get("folder").map(|v| v.as_str().to_string()).unwrap_or_else(|| "All Media".into());
        asset.tag = a.get("tag").map(|v| v.as_str().to_string()).unwrap_or_default();
        if let Some(path) = a.get("path") {
            let pb = PathBuf::from(path.as_str());
            asset.path = Some(path.as_str().to_string());
            if kind == AssetKind::Image {
                if let Some(img) = png::load_image(&pb) {
                    asset.width = img.w as u32;
                    asset.height = img.h as u32;
                    asset.thumb = Some(Rc::new(img.thumbnail(320, 180)));
                    asset.image = Some(Rc::new(img));
                }
            } else if kind == AssetKind::Audio {
                if let Some(buf) = wav::load_wav(&pb) {
                    asset.duration = buf.duration();
                    asset.audio = Some(Rc::new(buf));
                }
            } else if kind == AssetKind::Video && pb.extension().map(|e| e.to_string_lossy().to_lowercase() == "avi").unwrap_or(false) {
                if let Some(idx) = crate::io::avi::index(&pb) {
                    let video = crate::model::VideoRef {
                        path: pb.to_string_lossy().to_string(),
                        fps: idx.fps,
                        width: idx.width,
                        height: idx.height,
                        frames: idx.frames.clone(),
                    };
                    asset.duration = video.duration();
                    asset.width = idx.width;
                    asset.height = idx.height;
                    asset.video = Some(Rc::new(video));
                }
            }
        }
        if let Some(scene) = a.get("scene") {
            asset.scene = Some(match scene.as_str() {
                "aurora" => Scene::Aurora,
                "neongrid" => Scene::NeonGrid,
                "ocean" => Scene::Ocean,
                "sunset" => Scene::Sunset,
                "particles" => Scene::Particles,
                "countdown" => Scene::Countdown,
                "testpattern" => Scene::TestPattern,
                "solid" => Scene::Solid,
                _ => Scene::Gradient,
            });
            if let Some(t) = a.get("tint") {
                let arr = t.as_arr();
                if arr.len() == 3 {
                    asset.tint = [arr[0].as_u64() as u8, arr[1].as_u64() as u8, arr[2].as_u64() as u8];
                }
            }
        }
        p.assets.push(asset);
    }
    for t in j.get("tracks").map(|v| v.as_arr()).unwrap_or(&[]) {
        let kind = match t.get("kind").map(|v| v.as_str()).unwrap_or("Video") {
            "Audio" => TrackKind::Audio,
            "Text" => TrackKind::Text,
            "Caption" => TrackKind::Caption,
            _ => TrackKind::Video,
        };
        let mut track = Track::new(
            t.get("id").map(|v| v.as_u64()).unwrap_or(0),
            t.get("name").map(|v| v.as_str()).unwrap_or("Track"),
            kind,
        );
        track.muted = t.get("muted").map(|v| v.as_bool()).unwrap_or(false);
        track.hidden = t.get("hidden").map(|v| v.as_bool()).unwrap_or(false);
        track.locked = t.get("locked").map(|v| v.as_bool()).unwrap_or(false);
        track.volume = t.get("volume").map(|v| v.as_f32()).unwrap_or(100.0);
        for c in t.get("clips").map(|v| v.as_arr()).unwrap_or(&[]) {
            let kind = match c.get("kind").map(|v| v.as_str()).unwrap_or("video") {
                "audio" => ClipKind::Audio,
                "text" => ClipKind::Text,
                "caption" => ClipKind::Caption,
                "image" => ClipKind::Image,
                "sticker" => ClipKind::Sticker,
                "shape" => ClipKind::Shape,
                "adjustment" => ClipKind::Adjustment,
                _ => ClipKind::Video,
            };
            let mut clip = Clip::new(
                c.get("id").map(|v| v.as_u64()).unwrap_or(0),
                kind,
                c.get("name").map(|v| v.as_str()).unwrap_or("clip"),
                c.get("start").map(|v| v.as_f64()).unwrap_or(0.0),
                c.get("dur").map(|v| v.as_f64()).unwrap_or(3.0),
            );
            clip.asset = c.get("asset").map(|v| v.as_u64());
            clip.src_in = c.get("src_in").map(|v| v.as_f64()).unwrap_or(0.0);
            clip.speed = c.get("speed").map(|v| v.as_f32()).unwrap_or(1.0);
            clip.reversed = c.get("reversed").map(|v| v.as_bool()).unwrap_or(false);
            clip.freeze = c.get("freeze").map(|v| v.as_bool()).unwrap_or(false);
            clip.enabled = c.get("enabled").map(|v| v.as_bool()).unwrap_or(true);
            if let Some(t) = c.get("transform") {
                clip.transform.x = t.get("x").map(|v| v.as_f32()).unwrap_or(0.0);
                clip.transform.y = t.get("y").map(|v| v.as_f32()).unwrap_or(0.0);
                clip.transform.scale = t.get("scale").map(|v| v.as_f32()).unwrap_or(100.0);
                clip.transform.rotation = t.get("rotation").map(|v| v.as_f32()).unwrap_or(0.0);
                clip.transform.opacity = t.get("opacity").map(|v| v.as_f32()).unwrap_or(100.0);
                clip.transform.flip_h = t.get("flip_h").map(|v| v.as_bool()).unwrap_or(false);
                clip.transform.flip_v = t.get("flip_v").map(|v| v.as_bool()).unwrap_or(false);
            }
            if let Some(f) = c.get("filters") {
                clip.filters.exposure = f.get("exposure").map(|v| v.as_f32()).unwrap_or(0.0);
                clip.filters.brightness = f.get("brightness").map(|v| v.as_f32()).unwrap_or(0.0);
                clip.filters.contrast = f.get("contrast").map(|v| v.as_f32()).unwrap_or(0.0);
                clip.filters.saturation = f.get("saturation").map(|v| v.as_f32()).unwrap_or(0.0);
                clip.filters.temperature = f.get("temperature").map(|v| v.as_f32()).unwrap_or(0.0);
                clip.filters.tint = f.get("tint").map(|v| v.as_f32()).unwrap_or(0.0);
                clip.filters.highlights = f.get("highlights").map(|v| v.as_f32()).unwrap_or(0.0);
                clip.filters.shadows = f.get("shadows").map(|v| v.as_f32()).unwrap_or(0.0);
                clip.filters.vignette = f.get("vignette").map(|v| v.as_f32()).unwrap_or(0.0);
                clip.filters.grain = f.get("grain").map(|v| v.as_f32()).unwrap_or(0.0);
                clip.filters.blur = f.get("blur").map(|v| v.as_f32()).unwrap_or(0.0);
                clip.filters.grayscale = f.get("grayscale").map(|v| v.as_f32()).unwrap_or(0.0);
            }
            if let Some(t) = c.get("text") {
                clip.text.content = t.get("content").map(|v| v.as_str().to_string()).unwrap_or_default();
                clip.text.size = t.get("size").map(|v| v.as_f32()).unwrap_or(48.0);
                clip.text.tracking = t.get("tracking").map(|v| v.as_f32()).unwrap_or(0.0);
                clip.text.font = t.get("font").map(|v| v.as_u64() as u8).unwrap_or(0);
                clip.text.bold = t.get("bold").map(|v| v.as_bool()).unwrap_or(true);
                clip.text.bg = t.get("bg").map(|v| v.as_bool()).unwrap_or(false);
                if let Some(col) = t.get("color") {
                    let a = col.as_arr();
                    if a.len() == 3 {
                        clip.text.color = [a[0].as_u64() as u8, a[1].as_u64() as u8, a[2].as_u64() as u8];
                    }
                }
            }
            if let Some(a) = c.get("audio") {
                clip.audio.volume = a.get("volume").map(|v| v.as_f32()).unwrap_or(100.0);
                clip.audio.fade_in = a.get("fade_in").map(|v| v.as_f64()).unwrap_or(0.0);
                clip.audio.fade_out = a.get("fade_out").map(|v| v.as_f64()).unwrap_or(0.0);
                clip.audio.pan = a.get("pan").map(|v| v.as_f32()).unwrap_or(0.0);
                clip.audio.denoise = a.get("denoise").map(|v| v.as_f32()).unwrap_or(0.0);
            }
            for k in c.get("keyframes").map(|v| v.as_arr()).unwrap_or(&[]) {
                if let Some(prop) = k.get("prop").and_then(|v| Prop::from_key(v.as_str())) {
                    clip.keyframes.push(Keyframe {
                        prop,
                        t: k.get("t").map(|v| v.as_f64()).unwrap_or(0.0),
                        value: k.get("v").map(|v| v.as_f32()).unwrap_or(0.0),
                    });
                }
            }
            track.clips.push(clip);
        }
        p.tracks.push(track);
    }
    if p.tracks.is_empty() {
        return None;
    }
    Some(p)
}

// ---------------------------------------------------------------- helpers







// ------------------------------------------------------------ clip helpers

impl Project {
    pub fn clips_mut(&mut self, id: Id) -> Option<&mut Clip> {
        for t in &mut self.tracks {
            if let Some(c) = t.clips.iter_mut().find(|c| c.id == id) {
                return Some(c);
            }
        }
        None
    }
}

// -------------------------------------------------------------- dispatch

impl App {
    pub fn dispatch(&mut self, action: &str) {
        if action.is_empty() {
            return;
        }
        let (cmd, arg) = match action.find(':') {
            Some(i) => (&action[..i], &action[i + 1..]),
            None => (action, ""),
        };
        match cmd {
            "layout" => {
                if let Ok(i) = arg.parse::<usize>() {
                    self.set_layout(i);
                }
            }
            "save" => self.save_project(),
            "load" => {
                self.load_project();
            }
            "new" => {
                self.project = Project::new_empty();
                seed_empty_project(&mut self.project);
                self.history = History::default();
                self.selected = None;
                self.playhead = 0.0;
                self.invalidate_preview();
                self.toast("New project");
            }
            "import" => {
                self.browser.import_open = true;
                self.browser.import_path.clear();
            }
            "export" => self.open_export(),
            "quit" => self.exit = true,
            "undo" => self.undo(),
            "redo" => self.redo(),
            "copy" => self.copy_selected(),
            "paste" => self.paste(),
            "duplicate" => self.duplicate_selected(),
            "delete" => self.delete_selected(),
            "ripple" => self.ripple_delete(),
            "select-all" => self.toast("Tip: hold Shift while dragging to marquee-select"),
            "keyframe" => {
                let p = self.insp.keyframe_prop;
                self.add_keyframe(p);
            }
            "split" => self.split_at_playhead(),
            "freeze" => self.freeze_frame(),
            "reverse" => self.reverse_clip(),
            "rotate" => self.rotate_clip(),
            "mirror" => self.mirror_clip(),
            "fit-preview" => self.preview.fit = true,
            "autosave-now" => {
                if self.write_autosave() {
                    self.toast("Autosave written");
                }
            }
            "recover-keep" => self.recover_keep(),
            "recover-discard" => self.recover_discard(),
            "otio-save" => {
                self.export_otio();
            }
            "otio-load" => {
                let path = self.project_file().with_extension("otio");
                self.import_otio_from(&path);
            }
            "srt-save" => {
                self.export_srt();
            }
            "srt-load" => {
                let path = self.project_file().with_extension("srt");
                self.import_srt_from(&path);
            }
            "xml-save" => {
                self.export_xml();
            }
            "xml-load" => {
                self.import_xml();
            }
            "edl-save" => {
                self.export_edl();
            }
            "edl-load" => {
                self.import_edl();
            }
            "scopes" => self.show_scopes = !self.show_scopes,
            "scopekind" => {
                if let Ok(i) = arg.parse::<usize>() {
                    self.scope_kind = i.min(2);
                    self.show_scopes = true;
                }
            }
            "toggle-safe" => {
                self.preview.safe = !self.preview.safe;
                self.settings.show_safe = self.preview.safe;
            }
            "toggle-snap" => {
                self.timeline.snap = !self.timeline.snap;
                self.settings.snap = self.timeline.snap;
            }
            "toggle-keyframes" => self.timeline.show_keyframes = !self.timeline.show_keyframes,
            "zoom-in" => self.zoom_in(),
            "zoom-out" => self.zoom_out(),
            "fit-timeline" => {
                let w = self.ui.c.w as f32 - crate::ui::theme::size::TRACK_HEADER - 20.0;
                self.zoom_fit(w);
            }
            "settings" => self.show_settings = true,
            "shortcuts" => self.show_shortcuts = true,
            "about" => self.show_help = true,
            "aspect" => {
                if let Ok(i) = arg.parse::<usize>() {
                    let a = Aspect::all()[i.min(4)];
                    let (w, h) = a.size();
                    self.push_undo();
                    self.project.width = w;
                    self.project.height = h;
                    self.invalidate_preview();
                    self.toast(&format!("Aspect ratio · {}", a.label()));
                }
            }
            "quality" => {
                if let Ok(i) = arg.parse::<usize>() {
                    self.preview.quality = i.min(2);
                    self.settings.play_quality = self.preview.quality;
                }
            }
            "sort" => {
                if let Ok(i) = arg.parse::<usize>() {
                    self.browser.sort = i.min(3);
                }
            }
            "addtrack" => {
                let kind = match arg {
                    "audio" => TrackKind::Audio,
                    "text" => TrackKind::Text,
                    "caption" => TrackKind::Caption,
                    _ => TrackKind::Video,
                };
                self.add_track(kind);
            }
            "trackdel" => {
                if let Ok(i) = arg.parse::<usize>() {
                    self.delete_track(i);
                }
            }
            "trackup" => {
                if let Ok(i) = arg.parse::<usize>() {
                    self.move_track(i, -1);
                }
            }
            "trackdown" => {
                if let Ok(i) = arg.parse::<usize>() {
                    self.move_track(i, 1);
                }
            }
            "trackrename" => {
                if let Ok(i) = arg.parse::<usize>() {
                    self.timeline.renaming_track = Some(i);
                    self.ui.st.focus = "track-rename".into();
                    self.ui.st.edit_buf = self.project.tracks[i].name.clone();
                }
            }
            "blend" => {
                if let Ok(i) = arg.parse::<usize>() {
                    if let Some(c) = self.selected_clip_mut() {
                        c.blend = BlendMode::all()[i.min(5)];
                    }
                }
            }
            "anim" => {
                let preset = AnimPreset::all()
                    .iter()
                    .find(|a| a.label() == arg)
                    .copied()
                    .unwrap_or(AnimPreset::None);
                self.push_undo();
                if let Some(c) = self.selected_clip_mut() {
                    c.anim = preset;
                }
                self.toast(&format!("Animation · {}", preset.label()));
            }
            "txtanim" => {
                let a = TextAnim::all()
                    .iter()
                    .find(|a| a.label() == arg)
                    .copied()
                    .unwrap_or(TextAnim::None);
                if let Some(c) = self.selected_clip_mut() {
                    c.text.anim = a;
                }
            }
            "font" => {
                if let Ok(i) = arg.parse::<u8>() {
                    if let Some(c) = self.selected_clip_mut() {
                        c.text.font = i.min(2);
                        c.text.bold = i == 1;
                    }
                }
            }
            "voice" => {
                let v = VoiceFx::all()
                    .iter()
                    .find(|v| v.label() == arg)
                    .copied()
                    .unwrap_or(VoiceFx::None);
                if let Some(c) = self.selected_clip_mut() {
                    c.audio.voice = v;
                }
            }
            "kfprop" => {
                if let Some(p) = Prop::from_key(arg) {
                    self.insp.keyframe_prop = p;
                }
            }
            "textcolor" => self.set_text_color(arg, 0),
            "strokecolor" => self.set_text_color(arg, 1),
            "bgcolor" => self.set_text_color(arg, 2),
            "color" => self.apply_color_preset(arg),
            "effect" => self.apply_effect(arg),
            "transition" => self.apply_transition(arg),
            "sticker" => self.add_sticker(arg),
            "template" => self.add_template(arg),
            "textpreset" => {
                if let Ok(i) = arg.parse::<usize>() {
                    let at = self.playhead;
                    self.add_text_clip(i, at);
                }
            }
            "reset-visual" => {
                self.push_undo();
                if let Some(c) = self.selected_clip_mut() {
                    c.transform = Transform::default();
                    c.crop = Crop::default();
                    c.filters = Filters::default();
                    c.keyframes.clear();
                }
                self.toast("Transform & colour reset");
            }
            "reset-transform" => {
                self.push_undo();
                if let Some(c) = self.selected_clip_mut() {
                    c.transform = Transform::default();
                }
            }
            "reset-colour" => {
                self.push_undo();
                if let Some(c) = self.selected_clip_mut() {
                    c.filters = Filters::default();
                }
                self.toast("Colour reset");
            }
            "speed" => {
                if let Ok(v) = arg.parse::<f32>() {
                    self.push_undo();
                    if let Some(c) = self.selected_clip_mut() {
                        c.speed = v;
                    }
                }
            }
            "expfmt" => {
                if let Ok(i) = arg.parse::<usize>() {
                    self.export.format = i.min(2);
                }
            }
            "exprange" => {
                if let Ok(i) = arg.parse::<usize>() {
                    self.export.range_mode = i.min(2);
                    match self.export.range_mode {
                        0 => {
                            self.export.range_start = 0.0;
                            self.export.range_end = 0.0;
                        }
                        1 => {
                            self.export.range_start = self.playhead;
                            self.export.range_end = 0.0;
                        }
                        _ => {
                            if self.export.range_end <= self.export.range_start {
                                self.export.range_end = self.project.duration();
                            }
                        }
                    }
                }
            }
            "expres" => {
                if let Ok(i) = arg.parse::<usize>() {
                    self.export.res = i.min(5);
                    let (w, h) = match self.export.res {
                        0 => self.preset_dims(),
                        1 => (3840, 2160),
                        2 => (2560, 1440),
                        3 => (1920, 1080),
                        4 => (1280, 720),
                        _ => (854, 480),
                    };
                    self.export.out_w = w;
                    self.export.out_h = h;
                }
            }
            "expfps" => {
                if let Ok(v) = arg.parse::<f64>() {
                    self.export.fps = v;
                }
            }
            "snapshot" => self.snapshot(),
            "voiceover" => {
                self.browser.import_open = true;
                self.browser.import_path.clear();
                self.toast("Pick a WAV file to add as voiceover");
            }
            "autocaption" => self.auto_caption(),
            "audition" => {
                self.toast("Audio monitoring needs an output device — use Export to mix down");
            }
            _ => {}
        }
    }

    fn set_text_color(&mut self, arg: &str, slot: u8) {
        if let Ok(i) = arg.parse::<usize>() {
            let col = crate::ui::inspector::PALETTE[i.min(9)].1;
            if let Some(c) = self.selected_clip_mut() {
                match slot {
                    1 => c.text.stroke_color = col,
                    2 => c.text.bg_color = col,
                    _ => c.text.color = col,
                }
                if slot == 2 {
                    c.text.bg = true;
                }
            }
        }
    }

    fn apply_effect(&mut self, name: &str) {
        self.push_undo();
        if let Some(c) = self.selected_clip_mut() {
            match name {
                "Film Grain" => {
                    c.filters.grain = 42.0;
                    c.filters.contrast = 6.0;
                }
                "Light Leak" => {
                    c.filters.temperature = 26.0;
                    c.filters.exposure = 8.0;
                    c.filters.saturation = 14.0;
                }
                "Glitch" => {
                    c.filters.contrast = 26.0;
                    c.filters.saturation = 30.0;
                    c.filters.tint = -18.0;
                }
                "Bloom" => {
                    c.filters.blur = 22.0;
                    c.filters.exposure = 12.0;
                    c.filters.highlights = 18.0;
                }
                "Vignette" => c.filters.vignette = 46.0,
                "Chromatic" => {
                    c.filters.tint = 22.0;
                    c.filters.saturation = 18.0;
                }
                "Blur Focus" => c.filters.blur = 42.0,
                "Sharpen" => c.filters.sharpen = 62.0,
                _ => {}
            }
        }
        self.invalidate_preview();
        self.toast(&format!("Effect · {}", name));
    }

    fn apply_transition(&mut self, name: &str) {
        self.push_undo();
        let start = self.playhead;
        if let Some(c) = self.selected_clip_mut() {
            match name {
                "Dip to Black" => {
                    c.anim = AnimPreset::FadeIn;
                    c.anim_dur = 0.8;
                }
                "Cross Fade" => {
                    c.keyframes.push(Keyframe { prop: Prop::Opacity, t: 0.0, value: 0.0 });
                    c.keyframes.push(Keyframe { prop: Prop::Opacity, t: 0.7, value: 100.0 });
                    sort_keyframes(c);
                }
                "Slide Up" => c.anim = AnimPreset::SlideLeft,
                "Whip Pan" => c.anim = AnimPreset::SlideRight,
                "Zoom Blur" => c.anim = AnimPreset::ZoomIn,
                "Fade Out" => c.anim = AnimPreset::FadeOut,
                "Spin" => c.anim = AnimPreset::SpinIn,
                "Push Left" => c.anim = AnimPreset::SlideLeft,
                _ => {}
            }
            c.start = c.start.max(start - 0.001);
        }
        self.invalidate_preview();
        self.toast(&format!("Transition · {}", name));
    }

    fn add_sticker(&mut self, name: &str) {
        let idx = ["Circle", "Square", "Star", "Triangle", "Ring", "Diamond", "Bar", "Dot Grid"]
            .iter()
            .position(|n| *n == name)
            .unwrap_or(0);
        let mut ti = match self.project.tracks.iter().position(|t| t.kind == TrackKind::Video) {
            Some(i) => i,
            None => 0,
        };
        if self.project.tracks.is_empty() {
            self.add_track(TrackKind::Video);
            ti = 0;
        }
        self.push_undo();
        let mut clip = Clip::new(0, ClipKind::Sticker, name, self.playhead, 4.0);
        clip.id = self.project.new_id();
        clip.group = idx as u32;
        clip.transform.scale = 34.0;
        let col = crate::ui::browser::STICKERS[idx.min(7)].2;
        clip.color = [(col >> 16) as u8, (col >> 8) as u8, col as u8];
        let id = clip.id;
        self.project.tracks[ti].clips.push(clip);
        self.project.sort_clips();
        self.selected = Some(id);
        self.selected_track = ti;
        self.invalidate_preview();
        self.toast(&format!("Sticker · {}", name));
    }

    fn add_template(&mut self, arg: &str) {
        let idx: usize = arg.parse().unwrap_or(0);
        self.push_undo();
        let at = self.playhead;
        match idx {
            0 => {
                self.add_text_clip(0, at);
                let ti = self.project.tracks.iter().position(|t| t.kind == TrackKind::Audio);
                if let Some(ti) = ti {
                    let riser_id = self.project.assets.iter().find(|a| a.name.contains("Riser")).map(|a| a.id);
                    if let Some(riser_id) = riser_id {
                        let mut c = Clip::new(0, ClipKind::Audio, "Riser", at, 1.6);
                        c.id = self.project.new_id();
                        c.asset = Some(riser_id);
                        c.audio.volume = 70.0;
                        self.project.tracks[ti].clips.push(c);
                    }
                }
                self.toast("Template · Neon Intro");
            }
            1 => {
                self.add_text_clip(2, at);
                self.toast("Template · Lower Third");
            }
            2 => {
                self.auto_caption();
                self.toast("Template · Caption style applied");
            }
            _ => {
                self.add_text_clip(4, at + 3.0);
                self.toast("Template · End Card");
            }
        }
        self.invalidate_preview();
    }

    pub fn snapshot(&mut self) {
        let t = self.playhead;
        let img = engine::render_frame(&self.project, &mut self.ui.te, t, 1920, 1080);
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let dir = PathBuf::from(home).join("Pictures");
        let _ = std::fs::create_dir_all(&dir);
        let name = format!("filmnoob-snapshot-{}.png", (self.time * 1000.0) as u64);
        match png::save_png(&dir.join(&name), 1920, 1080, &img.rgba) {
            Ok(_) => self.toast(&format!("Snapshot saved · {}", dir.join(&name).display())),
            Err(e) => self.toast(&format!("Snapshot failed: {}", e)),
        }
    }

    /// Build caption cues from a script (or the selected text layer).
    pub fn auto_caption(&mut self) {
        let script = self
            .selected_clip()
            .map(|c| c.text.content.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                "Every frame begins with a decision. Colour, motion and rhythm carry the story. Trim it tight and keep the energy. Layer the details, then export and ship it.".to_string()
            });
        let mut ti = match self.project.tracks.iter().position(|t| t.kind == TrackKind::Caption) {
            Some(i) => i,
            None => {
                self.add_track(TrackKind::Caption);
                0
            }
        };
        if ti >= self.project.tracks.len() {
            ti = 0;
        }
        self.push_undo();
        // clear existing cues on the caption track
        self.project.tracks[ti].clips.clear();
        let words: Vec<&str> = script.split_whitespace().collect();
        let mut at = self.playhead;
        let mut i = 0;
        let mut idx = 0;
        while i < words.len() {
            let take = 6.min(words.len() - i);
            let line = words[i..i + take].join(" ");
            let dur = (0.9 + take as f64 * 0.34).min(4.5);
            let mut c = Clip::new(0, ClipKind::Caption, &format!("Caption {}", idx + 1), at, dur);
            c.id = self.project.new_id();
            c.text = self.project.caption_style.clone();
            c.text.content = line;
            c.transform.y = 40.0;
            c.caption_index = Some(idx);
            c.anim = AnimPreset::FadeIn;
            self.project.tracks[ti].clips.push(c);
            at += dur + 0.05;
            i += take;
            idx += 1;
        }
        self.project.sort_clips();
        self.selected_track = ti;
        self.toast(&format!("{} caption cues generated", idx));
    }
}
