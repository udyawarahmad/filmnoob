//! Project data model: media assets, tracks, clips, keyframes and presets.

use crate::io::png::Image;
use std::collections::BTreeMap;
use std::rc::Rc;

pub type Id = u64;

// ------------------------------------------------------------------ assets

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AssetKind {
    Video,
    Image,
    Audio,
    Generator,
    Text,
    Sticker,
}

impl AssetKind {
    pub fn label(&self) -> &'static str {
        match self {
            AssetKind::Video => "Video",
            AssetKind::Image => "Image",
            AssetKind::Audio => "Audio",
            AssetKind::Generator => "Generated",
            AssetKind::Text => "Text",
            AssetKind::Sticker => "Sticker",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scene {
    Aurora,
    NeonGrid,
    Ocean,
    Sunset,
    Particles,
    Countdown,
    TestPattern,
    Solid,
    Gradient,
}

#[derive(Clone, Debug)]
pub struct AudioBuffer {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>, // interleaved
    pub peaks: Option<Rc<Vec<f32>>>,
}

impl AudioBuffer {
    pub fn duration(&self) -> f64 {
        if self.channels == 0 || self.sample_rate == 0 {
            0.0
        } else {
            self.samples.len() as f64 / (self.channels as f64 * self.sample_rate as f64)
        }
    }

    pub fn peak_envelope(&mut self, buckets: usize) -> Rc<Vec<f32>> {
        if let Some(p) = &self.peaks {
            return p.clone();
        }
        let ch = self.channels.max(1) as usize;
        let frames = self.samples.len() / ch;
        let mut peaks = vec![0.0f32; buckets.max(1)];
        if frames > 0 {
            for (i, peak) in peaks.iter_mut().enumerate() {
                let s0 = i * frames / buckets.max(1);
                let s1 = ((i + 1) * frames / buckets.max(1)).max(s0 + 1).min(frames);
                let mut m = 0.0f32;
                for f in s0..s1 {
                    let v = self.samples[f * ch].abs();
                    if v > m {
                        m = v;
                    }
                }
                *peak = m.min(1.0);
            }
        }
        let rc = Rc::new(peaks);
        self.peaks = Some(rc.clone());
        rc
    }
}

/// A video file the project points at, indexed but not loaded: frames are
/// decoded on demand from `offsets`, so a ten-minute import costs a vector of
/// numbers rather than eight gigabytes of pixels.
#[derive(Clone, Debug)]
pub struct VideoRef {
    pub path: String,
    pub fps: f64,
    pub width: u32,
    pub height: u32,
    /// byte offset and length of every frame's JPEG payload in the file
    pub frames: Vec<(u64, u32)>,
}

impl VideoRef {
    pub fn duration(&self) -> f64 {
        if self.fps <= 0.0 {
            0.0
        } else {
            self.frames.len() as f64 / self.fps
        }
    }
}

#[derive(Clone)]
#[allow(dead_code)]
pub struct Asset {
    pub id: Id,
    pub name: String,
    pub kind: AssetKind,
    pub path: Option<String>,
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub folder: String,
    pub scene: Option<Scene>,
    pub tint: [u8; 3],
    pub thumb: Option<Rc<Image>>,
    pub image: Option<Rc<Image>>,
    pub audio: Option<Rc<AudioBuffer>>,
    pub video: Option<Rc<VideoRef>>,
    pub favorite: bool,
    pub tag: String,
    pub added: f64,
}

#[allow(dead_code)]
impl Asset {
    pub fn placeholder(id: Id, name: &str, kind: AssetKind, dur: f64) -> Asset {
        Asset {
            id,
            name: name.to_string(),
            kind,
            path: None,
            duration: dur,
            width: 1920,
            height: 1080,
            folder: "All Media".into(),
            scene: None,
            tint: [80, 120, 200],
            thumb: None,
            image: None,
            audio: None,
            video: None,
            favorite: false,
            tag: String::new(),
            added: 0.0,
        }
    }

    pub fn is_audio(&self) -> bool {
        self.kind == AssetKind::Audio
    }
    pub fn resolution_label(&self) -> String {
        if self.width > 0 && self.height > 0 {
            format!("{}×{}", self.width, self.height)
        } else {
            "—".into()
        }
    }
    pub fn duration_label(&self) -> String {
        crate::util::timecode(self.duration, 30.0)
    }
}

// ------------------------------------------------------------------- props

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prop {
    X,
    Y,
    Scale,
    Rotation,
    Opacity,
    Volume,
    Exposure,
    Brightness,
    Contrast,
    Saturation,
    Temperature,
    Tint,
    Highlights,
    Shadows,
}

impl Prop {
    pub fn label(&self) -> &'static str {
        match self {
            Prop::X => "Position X",
            Prop::Y => "Position Y",
            Prop::Scale => "Scale",
            Prop::Rotation => "Rotation",
            Prop::Opacity => "Opacity",
            Prop::Volume => "Volume",
            Prop::Exposure => "Exposure",
            Prop::Brightness => "Brightness",
            Prop::Contrast => "Contrast",
            Prop::Saturation => "Saturation",
            Prop::Temperature => "Temperature",
            Prop::Tint => "Tint",
            Prop::Highlights => "Highlights",
            Prop::Shadows => "Shadows",
        }
    }
    pub fn key(&self) -> &'static str {
        match self {
            Prop::X => "x",
            Prop::Y => "y",
            Prop::Scale => "scale",
            Prop::Rotation => "rotation",
            Prop::Opacity => "opacity",
            Prop::Volume => "volume",
            Prop::Exposure => "exposure",
            Prop::Brightness => "brightness",
            Prop::Contrast => "contrast",
            Prop::Saturation => "saturation",
            Prop::Temperature => "temperature",
            Prop::Tint => "tint",
            Prop::Highlights => "highlights",
            Prop::Shadows => "shadows",
        }
    }
    pub fn from_key(s: &str) -> Option<Prop> {
        Some(match s {
            "x" => Prop::X,
            "y" => Prop::Y,
            "scale" => Prop::Scale,
            "rotation" => Prop::Rotation,
            "opacity" => Prop::Opacity,
            "volume" => Prop::Volume,
            "exposure" => Prop::Exposure,
            "brightness" => Prop::Brightness,
            "contrast" => Prop::Contrast,
            "saturation" => Prop::Saturation,
            "temperature" => Prop::Temperature,
            "tint" => Prop::Tint,
            "highlights" => Prop::Highlights,
            "shadows" => Prop::Shadows,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Keyframe {
    pub prop: Prop,
    /// seconds relative to the clip start
    pub t: f64,
    pub value: f32,
}

// ------------------------------------------------------------------ styles

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BlendMode {
    Normal,
    Screen,
    Multiply,
    Overlay,
    Add,
    Subtract,
}

impl BlendMode {
    pub fn label(&self) -> &'static str {
        match self {
            BlendMode::Normal => "Normal",
            BlendMode::Screen => "Screen",
            BlendMode::Multiply => "Multiply",
            BlendMode::Overlay => "Overlay",
            BlendMode::Add => "Add",
            BlendMode::Subtract => "Subtract",
        }
    }
    pub fn all() -> [BlendMode; 6] {
        [
            BlendMode::Normal,
            BlendMode::Screen,
            BlendMode::Multiply,
            BlendMode::Overlay,
            BlendMode::Add,
            BlendMode::Subtract,
        ]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Transform {
    /// horizontal offset in percent of frame width
    pub x: f32,
    /// vertical offset in percent of frame height
    pub y: f32,
    /// 100 = fills the frame
    pub scale: f32,
    pub rotation: f32,
    pub opacity: f32,
    pub flip_h: bool,
    pub flip_v: bool,
}

impl Default for Transform {
    fn default() -> Self {
        Transform { x: 0.0, y: 0.0, scale: 100.0, rotation: 0.0, opacity: 100.0, flip_h: false, flip_v: false }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Crop {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Crop {
    pub fn is_identity(&self) -> bool {
        self.left.abs() < 1e-4
            && self.right.abs() < 1e-4
            && self.top.abs() < 1e-4
            && self.bottom.abs() < 1e-4
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Filters {
    pub exposure: f32,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub temperature: f32,
    pub tint: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub vibrance: f32,
    pub sharpen: f32,
    pub vignette: f32,
    pub grain: f32,
    pub blur: f32,
    pub grayscale: f32,
    pub invert: f32,
}

impl Default for Filters {
    fn default() -> Self {
        Filters {
            exposure: 0.0,
            brightness: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            temperature: 0.0,
            tint: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            vibrance: 0.0,
            sharpen: 0.0,
            vignette: 0.0,
            grain: 0.0,
            blur: 0.0,
            grayscale: 0.0,
            invert: 0.0,
        }
    }
}

impl Filters {
    pub fn is_default(&self) -> bool {
        *self == Filters::default()
    }
}

impl PartialEq for Filters {
    fn eq(&self, o: &Filters) -> bool {
        let a = [
            self.exposure, self.brightness, self.contrast, self.saturation, self.temperature,
            self.tint, self.highlights, self.shadows, self.vibrance, self.sharpen, self.vignette,
            self.grain, self.blur, self.grayscale, self.invert,
        ];
        let b = [
            o.exposure, o.brightness, o.contrast, o.saturation, o.temperature, o.tint, o.highlights,
            o.shadows, o.vibrance, o.sharpen, o.vignette, o.grain, o.blur, o.grayscale, o.invert,
        ];
        a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 0.001)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextAnim {
    None,
    FadeIn,
    SlideUp,
    PopIn,
    Typewriter,
    BlurIn,
}

impl TextAnim {
    pub fn label(&self) -> &'static str {
        match self {
            TextAnim::None => "None",
            TextAnim::FadeIn => "Fade In",
            TextAnim::SlideUp => "Slide Up",
            TextAnim::PopIn => "Pop In",
            TextAnim::Typewriter => "Typewriter",
            TextAnim::BlurIn => "Blur In",
        }
    }
    pub fn all() -> [TextAnim; 6] {
        [
            TextAnim::None,
            TextAnim::FadeIn,
            TextAnim::SlideUp,
            TextAnim::PopIn,
            TextAnim::Typewriter,
            TextAnim::BlurIn,
        ]
    }
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct TextStyle {
    pub content: String,
    pub font: u8,
    pub size: f32,
    pub color: [u8; 3],
    pub align: TextAlign,
    pub tracking: f32,
    pub line_height: f32,
    pub bold: bool,
    pub stroke_width: f32,
    pub stroke_color: [u8; 3],
    pub shadow: bool,
    pub shadow_color: [u8; 3],
    pub bg: bool,
    pub bg_color: [u8; 3],
    pub bg_opacity: f32,
    pub anim: TextAnim,
    pub italic_skew: f32,
    pub uppercase: bool,
}

impl Default for TextStyle {
    fn default() -> Self {
        TextStyle {
            content: "Your text here".into(),
            font: 1,
            size: 64.0,
            color: [255, 255, 255],
            align: TextAlign::Center,
            tracking: 0.0,
            line_height: 1.15,
            bold: true,
            stroke_width: 0.0,
            stroke_color: [0, 0, 0],
            shadow: true,
            shadow_color: [0, 0, 0],
            bg: false,
            bg_color: [0, 0, 0],
            bg_opacity: 0.5,
            anim: TextAnim::FadeIn,
            italic_skew: 0.0,
            uppercase: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VoiceFx {
    None,
    Radio,
    Deep,
    Chipmunk,
    Echo,
    Robot,
}

impl VoiceFx {
    pub fn label(&self) -> &'static str {
        match self {
            VoiceFx::None => "None",
            VoiceFx::Radio => "Radio",
            VoiceFx::Deep => "Deep",
            VoiceFx::Chipmunk => "Chipmunk",
            VoiceFx::Echo => "Echo",
            VoiceFx::Robot => "Robot",
        }
    }
    pub fn all() -> [VoiceFx; 6] {
        [VoiceFx::None, VoiceFx::Radio, VoiceFx::Deep, VoiceFx::Chipmunk, VoiceFx::Echo, VoiceFx::Robot]
    }
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct AudioProps {
    pub volume: f32,
    pub pan: f32,
    pub fade_in: f64,
    pub fade_out: f64,
    pub pitch: f32,
    pub denoise: f32,
    pub eq: [f32; 5], // low, low-mid, mid, high-mid, high (dB)
    pub voice: VoiceFx,
    pub ducking: f32,
}

impl Default for AudioProps {
    fn default() -> Self {
        AudioProps {
            volume: 100.0,
            pan: 0.0,
            fade_in: 0.0,
            fade_out: 0.0,
            pitch: 0.0,
            denoise: 0.0,
            eq: [0.0; 5],
            voice: VoiceFx::None,
            ducking: 0.0,
        }
    }
}

// ------------------------------------------------------------------- clips

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClipKind {
    Video,
    Image,
    Audio,
    Text,
    Caption,
    Sticker,
    Shape,
    Adjustment,
}

impl ClipKind {
    pub fn label(&self) -> &'static str {
        match self {
            ClipKind::Video => "video",
            ClipKind::Image => "image",
            ClipKind::Text => "text",
            ClipKind::Caption => "caption",
            ClipKind::Audio => "audio",
            ClipKind::Adjustment => "adjustment",
            ClipKind::Sticker => "sticker",
            ClipKind::Shape => "shape",
        }
    }

    pub fn is_visual(&self) -> bool {
        !matches!(self, ClipKind::Audio)
    }
    pub fn is_text(&self) -> bool {
        matches!(self, ClipKind::Text | ClipKind::Caption)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnimPreset {
    None,
    FadeIn,
    FadeOut,
    SlideLeft,
    SlideRight,
    ZoomIn,
    ZoomOut,
    SpinIn,
    Pulse,
}

impl AnimPreset {
    pub fn label(&self) -> &'static str {
        match self {
            AnimPreset::None => "None",
            AnimPreset::FadeIn => "Fade In",
            AnimPreset::FadeOut => "Fade Out",
            AnimPreset::SlideLeft => "Slide In Left",
            AnimPreset::SlideRight => "Slide In Right",
            AnimPreset::ZoomIn => "Zoom In",
            AnimPreset::ZoomOut => "Zoom Out",
            AnimPreset::SpinIn => "Spin In",
            AnimPreset::Pulse => "Pulse",
        }
    }
    pub fn all() -> [AnimPreset; 9] {
        [
            AnimPreset::None,
            AnimPreset::FadeIn,
            AnimPreset::FadeOut,
            AnimPreset::SlideLeft,
            AnimPreset::SlideRight,
            AnimPreset::ZoomIn,
            AnimPreset::ZoomOut,
            AnimPreset::SpinIn,
            AnimPreset::Pulse,
        ]
    }
}

#[derive(Clone, Debug)]
pub struct Clip {
    pub id: Id,
    pub name: String,
    pub kind: ClipKind,
    pub asset: Option<Id>,
    pub start: f64,
    pub dur: f64,
    pub src_in: f64,
    pub speed: f32,
    pub reversed: bool,
    pub freeze: bool,
    pub transform: Transform,
    pub crop: Crop,
    pub filters: Filters,
    pub blend: BlendMode,
    pub text: TextStyle,
    pub audio: AudioProps,
    pub keyframes: Vec<Keyframe>,
    pub anim: AnimPreset,
    pub anim_dur: f64,
    pub color: [u8; 3],
    pub locked: bool,
    pub enabled: bool,
    pub group: u32,
    pub caption_index: Option<usize>,
}

impl Clip {
    pub fn new(id: Id, kind: ClipKind, name: &str, start: f64, dur: f64) -> Clip {
        let color = match kind {
            ClipKind::Video | ClipKind::Image => [58, 130, 246],
            ClipKind::Audio => [34, 168, 120],
            ClipKind::Text | ClipKind::Caption => [168, 110, 246],
            ClipKind::Sticker | ClipKind::Shape => [240, 150, 60],
            ClipKind::Adjustment => [210, 90, 120],
        };
        Clip {
            id,
            name: name.to_string(),
            kind,
            asset: None,
            start,
            dur,
            src_in: 0.0,
            speed: 1.0,
            reversed: false,
            freeze: false,
            transform: Transform::default(),
            crop: Crop::default(),
            filters: Filters::default(),
            blend: BlendMode::Normal,
            text: TextStyle::default(),
            audio: AudioProps::default(),
            keyframes: Vec::new(),
            anim: AnimPreset::None,
            anim_dur: 0.6,
            color,
            locked: false,
            enabled: true,
            group: 0,
            caption_index: None,
        }
    }

    pub fn end(&self) -> f64 {
        self.start + self.dur
    }

    pub fn contains(&self, t: f64) -> bool {
        t >= self.start && t < self.end()
    }

    /// Source time for the given timeline time (already speed/reverse adjusted).
    pub fn source_time(&self, t: f64) -> f64 {
        let local = (t - self.start).max(0.0);
        let local = if self.freeze { 0.0 } else { local * self.speed as f64 };
        if self.reversed {
            self.src_in + (self.dur * self.speed as f64 - local).max(0.0)
        } else {
            self.src_in + local
        }
    }

    pub fn has_keyframes(&self, prop: Prop) -> bool {
        self.keyframes.iter().any(|k| k.prop == prop)
    }

    pub fn keyframe_count(&self) -> usize {
        self.keyframes.len()
    }

    /// Interpolated value for a property at a timeline time.
    pub fn prop_at(&self, prop: Prop, t: f64) -> f32 {
        let base = self.base_value(prop);
        let local = (t - self.start).clamp(0.0, self.dur);
        let mut prev: Option<&Keyframe> = None;
        let mut next: Option<&Keyframe> = None;
        for k in self.keyframes.iter().filter(|k| k.prop == prop) {
            if k.t <= local {
                if prev.map(|p| p.t <= k.t).unwrap_or(true) {
                    prev = Some(k);
                }
            }
            if k.t >= local && next.map(|n| n.t >= k.t).unwrap_or(true) {
                next = Some(k);
            }
        }
        match (prev, next) {
            (Some(a), Some(b)) if (b.t - a.t).abs() > 0.0001 => {
                let u = ((local - a.t) / (b.t - a.t)).clamp(0.0, 1.0) as f32;
                let e = u * u * (3.0 - 2.0 * u); // smoothstep
                a.value + (b.value - a.value) * e
            }
            (Some(a), _) => a.value,
            (None, Some(b)) => b.value,
            (None, None) => base,
        }
    }

    pub fn base_value(&self, prop: Prop) -> f32 {
        match prop {
            Prop::X => self.transform.x,
            Prop::Y => self.transform.y,
            Prop::Scale => self.transform.scale,
            Prop::Rotation => self.transform.rotation,
            Prop::Opacity => self.transform.opacity,
            Prop::Volume => self.audio.volume,
            Prop::Exposure => self.filters.exposure,
            Prop::Brightness => self.filters.brightness,
            Prop::Contrast => self.filters.contrast,
            Prop::Saturation => self.filters.saturation,
            Prop::Temperature => self.filters.temperature,
            Prop::Tint => self.filters.tint,
            Prop::Highlights => self.filters.highlights,
            Prop::Shadows => self.filters.shadows,
        }
    }

    pub fn set_base_value(&mut self, prop: Prop, v: f32) {
        match prop {
            Prop::X => self.transform.x = v,
            Prop::Y => self.transform.y = v,
            Prop::Scale => self.transform.scale = v,
            Prop::Rotation => self.transform.rotation = v,
            Prop::Opacity => self.transform.opacity = v,
            Prop::Volume => self.audio.volume = v,
            Prop::Exposure => self.filters.exposure = v,
            Prop::Brightness => self.filters.brightness = v,
            Prop::Contrast => self.filters.contrast = v,
            Prop::Saturation => self.filters.saturation = v,
            Prop::Temperature => self.filters.temperature = v,
            Prop::Tint => self.filters.tint = v,
            Prop::Highlights => self.filters.highlights = v,
            Prop::Shadows => self.filters.shadows = v,
        }
    }

    /// Animation-preset contribution at a timeline time:
    /// (dx %, dy %, scale delta %, opacity delta)
    pub fn anim_offset(&self, t: f64) -> (f32, f32, f32, f32) {
        let local = (t - self.start).max(0.0);
        let d = self.anim_dur.max(0.01);
        let k = (local / d).clamp(0.0, 1.0) as f32;
        let k = 1.0 - (1.0 - k).powi(3);
        let tail = ((self.end() - t) / d).clamp(0.0, 1.0) as f32;
        let tail = 1.0 - (1.0 - tail).powi(3);
        match self.anim {
            AnimPreset::None => (0.0, 0.0, 0.0, 0.0),
            AnimPreset::FadeIn => (0.0, 0.0, 0.0, -100.0 * (1.0 - k)),
            AnimPreset::FadeOut => (0.0, 0.0, 0.0, -100.0 * (1.0 - tail)),
            AnimPreset::SlideLeft => (-40.0 * (1.0 - k), 0.0, 0.0, 0.0),
            AnimPreset::SlideRight => (40.0 * (1.0 - k), 0.0, 0.0, 0.0),
            AnimPreset::ZoomIn => (0.0, 0.0, -30.0 * (1.0 - k), 0.0),
            AnimPreset::ZoomOut => (0.0, 0.0, 30.0 * (1.0 - k), 0.0),
            AnimPreset::SpinIn => (0.0, 0.0, -20.0 * (1.0 - k), 0.0),
            AnimPreset::Pulse => {
                let s = (local * 2.2).sin() as f32 * 3.0;
                (0.0, 0.0, s, 0.0)
            }
        }
    }
}

// ------------------------------------------------------------------ tracks

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrackKind {
    Video,
    Audio,
    Text,
    Caption,
}

impl TrackKind {
    pub fn label(&self) -> &'static str {
        match self {
            TrackKind::Video => "Video",
            TrackKind::Audio => "Audio",
            TrackKind::Text => "Text",
            TrackKind::Caption => "Caption",
        }
    }
    pub fn accepts(&self, kind: ClipKind) -> bool {
        match self {
            TrackKind::Video => matches!(
                kind,
                ClipKind::Video | ClipKind::Image | ClipKind::Sticker | ClipKind::Shape | ClipKind::Adjustment
            ),
            TrackKind::Audio => kind == ClipKind::Audio,
            TrackKind::Text => matches!(kind, ClipKind::Text),
            TrackKind::Caption => matches!(kind, ClipKind::Caption),
        }
    }
}

#[derive(Clone)]
pub struct Track {
    pub id: Id,
    pub name: String,
    pub kind: TrackKind,
    pub clips: Vec<Clip>,
    pub muted: bool,
    pub hidden: bool,
    pub locked: bool,
    pub height: f32,
    pub volume: f32,
}

impl Track {
    pub fn new(id: Id, name: &str, kind: TrackKind) -> Track {
        Track {
            id,
            name: name.to_string(),
            kind,
            clips: Vec::new(),
            muted: false,
            hidden: false,
            locked: false,
            height: match kind {
                TrackKind::Caption => 32.0,
                TrackKind::Audio => 44.0,
                _ => 52.0,
            },
            volume: 100.0,
        }
    }
}

// ----------------------------------------------------------------- project

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Aspect {
    Wide16x9,
    Vertical9x16,
    Square1x1,
    Classic4x3,
    Cinematic21x9,
}

impl Aspect {
    pub fn size(&self) -> (u32, u32) {
        match self {
            Aspect::Wide16x9 => (1920, 1080),
            Aspect::Vertical9x16 => (1080, 1920),
            Aspect::Square1x1 => (1080, 1080),
            Aspect::Classic4x3 => (1440, 1080),
            Aspect::Cinematic21x9 => (2560, 1080),
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Aspect::Wide16x9 => "16:9 Landscape",
            Aspect::Vertical9x16 => "9:16 Vertical",
            Aspect::Square1x1 => "1:1 Square",
            Aspect::Classic4x3 => "4:3 Classic",
            Aspect::Cinematic21x9 => "21:9 Cinematic",
        }
    }
    pub fn all() -> [Aspect; 5] {
        [
            Aspect::Wide16x9,
            Aspect::Vertical9x16,
            Aspect::Square1x1,
            Aspect::Classic4x3,
            Aspect::Cinematic21x9,
        ]
    }
}

#[derive(Clone)]
#[allow(dead_code)]
pub struct Project {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub tracks: Vec<Track>,
    pub assets: Vec<Asset>,
    pub markers: Vec<f64>,
    pub next_id: Id,
    pub folders: Vec<String>,
    pub caption_style: TextStyle,
    pub color_presets: Vec<(String, Filters)>,
    pub modified: bool,
}

#[allow(dead_code)]
impl Project {
    pub fn new_empty() -> Project {
        let mut p = Project {
            name: "Untitled Project".into(),
            width: 1920,
            height: 1080,
            fps: 30.0,
            tracks: Vec::new(),
            assets: Vec::new(),
            markers: Vec::new(),
            next_id: 1,
            folders: vec!["All Media".into()],
            caption_style: TextStyle { size: 54.0, ..Default::default() },
            color_presets: default_color_presets(),
            modified: false,
        };
        for (name, kind) in [
            ("Text 1", TrackKind::Text),
            ("Video 2", TrackKind::Video),
            ("Video 1", TrackKind::Video),
            ("Audio 1", TrackKind::Audio),
        ] {
            let id = p.next_id;
            p.next_id += 1;
            p.tracks.push(Track::new(id, name, kind));
        }
        p.next_id += 10;
        p
    }

    pub fn new_id(&mut self) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn duration(&self) -> f64 {
        let mut d = 0.0f64;
        for t in &self.tracks {
            for c in &t.clips {
                d = d.max(c.end());
            }
        }
        for m in &self.markers {
            d = d.max(*m);
        }
        d.max(4.0)
    }

    pub fn track_index(&self, id: Id) -> Option<usize> {
        self.tracks.iter().position(|t| t.id == id)
    }

    pub fn clip(&self, id: Id) -> Option<(&Track, &Clip)> {
        for t in &self.tracks {
            if let Some(c) = t.clips.iter().find(|c| c.id == id) {
                return Some((t, c));
            }
        }
        None
    }

    pub fn clip_mut(&mut self, id: Id) -> Option<&mut Clip> {
        for t in &mut self.tracks {
            if let Some(c) = t.clips.iter_mut().find(|c| c.id == id) {
                return Some(c);
            }
        }
        None
    }

    pub fn asset(&self, id: Id) -> Option<&Asset> {
        self.assets.iter().find(|a| a.id == id)
    }

    pub fn asset_mut(&mut self, id: Id) -> Option<&mut Asset> {
        self.assets.iter_mut().find(|a| a.id == id)
    }

    /// Longest media duration available for a track kind.
    pub fn track_of_clip(&self, clip_id: Id) -> Option<usize> {
        self.tracks.iter().position(|t| t.clips.iter().any(|c| c.id == clip_id))
    }

    /// Topmost visible clip under `t` on a track.
    pub fn clip_at(&self, track_idx: usize, t: f64) -> Option<&Clip> {
        self.tracks
            .get(track_idx)?
            .clips
            .iter()
            .rev()
            .find(|c| c.contains(t))
    }

    pub fn caption_clips(&self) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for (ti, t) in self.tracks.iter().enumerate() {
            if t.kind == TrackKind::Caption {
                for (ci, _) in t.clips.iter().enumerate() {
                    out.push((ti, ci));
                }
            }
        }
        out
    }

    pub fn total_clips(&self) -> usize {
        self.tracks.iter().map(|t| t.clips.len()).sum()
    }

    pub fn sort_clips(&mut self) {
        for t in &mut self.tracks {
            t.clips.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
        }
    }

    pub fn audio_duration(&self) -> f64 {
        self.tracks
            .iter()
            .filter(|t| t.kind == TrackKind::Audio)
            .flat_map(|t| t.clips.iter())
            .map(|c| c.end())
            .fold(0.0, f64::max)
    }
}

pub fn default_color_presets() -> Vec<(String, Filters)> {
    vec![
        (
            "Teal & Orange".into(),
            Filters { contrast: 12.0, saturation: 8.0, temperature: 14.0, shadows: -10.0, highlights: 6.0, ..Default::default() },
        ),
        (
            "Moody Blue".into(),
            Filters { exposure: -6.0, contrast: 16.0, saturation: -12.0, temperature: -22.0, shadows: 14.0, ..Default::default() },
        ),
        (
            "Vintage Film".into(),
            Filters { contrast: -8.0, saturation: -22.0, temperature: 18.0, tint: 6.0, vignette: 22.0, grain: 18.0, ..Default::default() },
        ),
        (
            "Punchy Pop".into(),
            Filters { contrast: 22.0, saturation: 26.0, vibrance: 18.0, exposure: 4.0, ..Default::default() },
        ),
        (
            "Black & White".into(),
            Filters { grayscale: 100.0, contrast: 14.0, ..Default::default() },
        ),
        (
            "Golden Hour".into(),
            Filters { temperature: 28.0, tint: 6.0, highlights: -8.0, saturation: 12.0, exposure: 5.0, ..Default::default() },
        ),
    ]
}

// ---------------------------------------------------------------- keyframe

pub fn sort_keyframes(clip: &mut Clip) {
    clip.keyframes.sort_by(|a, b| {
        a.t.partial_cmp(&b.t)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.prop.key().cmp(b.prop.key()))
    });
}

/// All animated properties present on a clip.
pub fn animated_props(clip: &Clip) -> Vec<Prop> {
    let mut map: BTreeMap<&'static str, Prop> = BTreeMap::new();
    for k in &clip.keyframes {
        map.insert(k.prop.key(), k.prop);
    }
    map.into_values().collect()
}
