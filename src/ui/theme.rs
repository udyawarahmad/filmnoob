//! Visual language: dark, dense, professional editing environment.

use crate::render::canvas::Color;

#[derive(Clone)]
pub struct Theme {
    pub bg: Color,
    pub panel: Color,
    pub panel_alt: Color,
    pub panel_deep: Color,
    pub elevated: Color,
    pub hover: Color,
    pub active: Color,
    pub border: Color,
    pub border_soft: Color,
    pub text: Color,
    pub text_dim: Color,
    pub text_mute: Color,
    pub accent: Color,
    pub accent_soft: Color,
    pub accent_deep: Color,
    pub selection: Color,
    pub warning: Color,
    pub danger: Color,
    pub ok: Color,
    pub clip_video: Color,
    pub clip_video_top: Color,
    pub clip_audio: Color,
    pub clip_audio_top: Color,
    pub clip_text: Color,
    pub clip_text_top: Color,
    pub track_lane: Color,
    pub track_lane_alt: Color,
    pub ruler: Color,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            bg: Color::hex(0x101216),
            panel: Color::hex(0x181B21),
            panel_alt: Color::hex(0x1E222A),
            panel_deep: Color::hex(0x14171C),
            elevated: Color::hex(0x252A33),
            hover: Color::hex(0x2C323C),
            active: Color::hex(0x333A46),
            border: Color::hex(0x2A2F38),
            border_soft: Color::hex(0x22262D),
            text: Color::hex(0xE7EAF0),
            text_dim: Color::hex(0x98A2B2),
            text_mute: Color::hex(0x66707E),
            accent: Color::hex(0x4CC2FF),
            accent_soft: Color::hex(0x1E3A4C),
            accent_deep: Color::hex(0x2A8FD6),
            selection: Color::hex(0x2F6FED),
            warning: Color::hex(0xFFB020),
            danger: Color::hex(0xF2555A),
            ok: Color::hex(0x35C48B),
            clip_video: Color::hex(0x27406B),
            clip_video_top: Color::hex(0x35578F),
            clip_audio: Color::hex(0x1C4C40),
            clip_audio_top: Color::hex(0x266A57),
            clip_text: Color::hex(0x3B2B55),
            clip_text_top: Color::hex(0x543A7A),
            track_lane: Color::hex(0x15181D),
            track_lane_alt: Color::hex(0x181C22),
            ruler: Color::hex(0x1B1F26),
        }
    }
}

impl Theme {
    pub fn with_accent(accent: [u8; 3]) -> Theme {
        let mut t = Theme::default();
        t.accent = Color::rgb(accent[0], accent[1], accent[2]);
        t.accent_soft = Color::rgb(accent[0] / 5, accent[1] / 5, accent[2] / 5).lighten(0.05);
        t.accent_deep = t.accent.darken(0.25);
        t
    }
}

pub mod size {
    pub const TOPBAR: f32 = 46.0;
    pub const RAIL: f32 = 62.0;
    pub const TIMELINE_TOOLBAR: f32 = 38.0;
    pub const TRACK_HEADER: f32 = 168.0;
    pub const RULER: f32 = 26.0;
    pub const TRANSPORT: f32 = 46.0;
    pub const ROW: f32 = 30.0;
    pub const PAD: f32 = 10.0;
    pub const RADIUS: f32 = 5.0;
}

pub mod font {
    pub const H1: f32 = 15.0;
    pub const H2: f32 = 13.0;
    pub const BODY: f32 = 12.0;
    pub const SMALL: f32 = 11.0;
    pub const TINY: f32 = 10.0;
    pub const MONO: f32 = 12.0;
}
