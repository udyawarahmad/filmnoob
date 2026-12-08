//! Video scopes: luma waveform, RGB parade and a YUV vectorscope.
//!
//! Computed from the frame the program monitor is showing, at a sampled
//! resolution — a scope is a measurement, and a measurement of every pixel is
//! not more true than a measurement of every fourth one.

use crate::app::App;
use crate::render::canvas::{Color, Rect};
use crate::ui::theme::font as fs;
use crate::ui::Ui;

const SAMPLES_X: usize = 96;
const SAMPLES_Y: usize = 54;

struct Samples {
    /// luma per sample, 0..1
    y: Vec<f32>,
    /// (cb, cr) offset from neutral, -0.5..0.5
    c: Vec<(f32, f32)>,
}

fn sample(app: &mut App) -> Option<Samples> {
    // a small render, seeded from the preview cache
    let img = app.preview_frame(320, 180);
    if img.w == 0 || img.h == 0 {
        return None;
    }
    let mut y = Vec::with_capacity(SAMPLES_X * SAMPLES_Y);
    let mut c = Vec::with_capacity(SAMPLES_X * SAMPLES_Y);
    for sy in 0..SAMPLES_Y {
        let py = (sy * img.h / SAMPLES_Y).min(img.h - 1);
        for sx in 0..SAMPLES_X {
            let px = (sx * img.w / SAMPLES_X).min(img.w - 1);
            let i = (py * img.w + px) * 4;
            let (r, g, b) = (
                img.rgba[i] as f32 / 255.0,
                img.rgba[i + 1] as f32 / 255.0,
                img.rgba[i + 2] as f32 / 255.0,
            );
            y.push(0.299 * r + 0.587 * g + 0.114 * b);
            c.push((
                -0.168736 * r - 0.331264 * g + 0.5 * b,
                0.5 * r - 0.418688 * g - 0.081312 * b,
            ));
        }
    }
    Some(Samples { y, c })
}

/// `waveform` | `parade` | `vectorscope`
pub fn draw(app: &mut App, r: Rect, kind: usize) {
    let t = app.ui.theme.clone();
    app.ui.c.fill_rect(r, Color::hex(0x0E1013));
    app.ui.c.fill_rect(Rect::new(r.x, r.y, r.w, 24.0), t.panel_alt);
    let title = ["Waveform", "RGB parade", "Vectorscope", "Loudness"][kind.min(3)];
    app.ui.text_left_center(r.x + 10.0, r.y + 12.0, fs::TINY, t.text_dim, title);
    let dots = app
        .ui
        .chip(&format!("scope-{}", kind), Rect::new(r.right() - 78.0, r.y + 3.0, 70.0, 18.0), "cycle", false);
    if dots {
        app.scope_kind = (app.scope_kind + 1) % 4;
    }
    let body = Rect::new(r.x + 6.0, r.y + 28.0, r.w - 12.0, r.h - 34.0);
    if body.w < 40.0 || body.h < 40.0 {
        return;
    }
    let Some(s) = sample(app) else {
        app.ui.text_left_center(r.x + 10.0, body.y + 12.0, fs::TINY, t.text_mute, "no frame");
        return;
    };

    match kind.min(3) {
        0 => waveform(app, body, &s, &t),
        1 => parade(app, body, &s),
        2 => vectorscope(app, body, &s, &t),
        _ => meters(app, body, &t),
    }
}

/// BS.1770 loudness meters: momentary, short-term, integrated and peak.
fn meters(app: &mut App, r: Rect, t: &crate::ui::theme::Theme) {
    let needs = match app.loud_cache {
        Some((at, _)) => (at - app.playhead).abs() > 0.2,
        None => true,
    };
    if needs {
        let to = app.playhead.max(0.5);
        let from = (to - 3.0).max(0.0);
        let mix = crate::engine::mix_audio(&app.project, 48000, from, to);
        let l = crate::engine::loudness(&mix, 48000);
        app.loud_cache = Some((app.playhead, l));
    }
    let Some((_, l)) = app.loud_cache else { return };

    let rows = [
        ("M", l.momentary, "LUFS"),
        ("S", l.short_term, "LUFS"),
        ("I", l.integrated, "LUFS"),
    ];
    let mut y = r.y + 6.0;
    let bar_w = (r.w - 56.0).max(40.0);
    for (label, value, _unit) in rows {
        app.ui.text_left_center(r.x + 2.0, y + 7.0, fs::TINY, t.text_mute, label);
        let track = Rect::new(r.x + 18.0, y, bar_w, 14.0);
        app.ui.c.round_rect(track, 3.0, Color::hex(0x161A20));
        // -40 LUFS at the left edge, 0 at the right
        let frac = ((value + 40.0) / 40.0).clamp(0.0, 1.0);
        let col = if value > -9.0 {
            t.danger
        } else if value > -16.0 {
            t.warning
        } else {
            t.ok
        };
        if value > -70.0 {
            app.ui
                .c
                .round_rect(Rect::new(track.x + 2.0, track.y + 2.0, (track.w - 4.0) * frac, track.h - 4.0), 2.0, col.fade(0.85));
        }
        // target line at -23 LUFS (EBU R128) and -14 (streaming)
        for (mark, c) in [(-23.0f32, 0xE7EAF0u32), (-14.0, 0x66707E)] {
            let x = track.x + track.w * ((mark + 40.0) / 40.0);
            app.ui.c.fill_rect(Rect::new(x, track.y - 1.0, 1.0, track.h + 2.0), Color::hex(c).fade(0.5));
        }
        let txt = if value > -70.0 {
            format!("{:.1}", value)
        } else {
            "—".to_string()
        };
        app.ui.text_left_center(track.right() + 6.0, y + 7.0, fs::TINY, t.text, &txt);
        y += 22.0;
    }
    y += 6.0;
    app.ui.text_left_center(r.x + 2.0, y, fs::TINY, t.text_mute, &format!("peak {:.1} dBFS", l.peak));
    y += 16.0;
    let clipped = l.peak > -0.1;
    app.ui.text_left_center(
        r.x + 2.0,
        y,
        fs::TINY,
        if clipped { t.danger } else { t.text_mute },
        if clipped { "clipping" } else { "target −23 · −14 LUFS" },
    );
}

fn waveform(app: &mut App, r: Rect, s: &Samples, t: &crate::ui::theme::Theme) {
    // graticule: 0, 25, 50, 75, 100 IRE
    for i in 0..=4 {
        let y = r.bottom() - r.h * (i as f32 / 4.0);
        app.ui.c.fill_rect(Rect::new(r.x, y, r.w, 1.0), Color::hex(0x1B2027));
    }
    let (gw, gh) = (r.w.max(1.0) as usize, r.h.max(1.0) as usize);
    let mut hits = vec![0u16; gw * gh];
    let cw = r.w.max(1.0);
    let ch = r.h.max(1.0);
    for (i, &v) in s.y.iter().enumerate() {
        let col = (((i % SAMPLES_X) as f32 / SAMPLES_X as f32 * cw) as usize).min(gw - 1);
        let row = (((1.0 - v.clamp(0.0, 1.0)) * (ch - 1.0)) as usize).min(gh - 1);
        let idx = row * gw + col;
        if idx < hits.len() {
            hits[idx] = hits[idx].saturating_add(1);
        }
    }
    for row in 0..gh {
        for col in 0..gw {
            let n = hits[row * gw + col];
            if n > 0 {
                let a = (0.25 + n as f32 * 0.20).min(0.95);
                app.ui.c.fill_rect(
                    Rect::new(r.x + col as f32, r.y + row as f32, 1.0, 1.0),
                    t.accent.fade(a),
                );
            }
        }
    }
}

fn parade(app: &mut App, r: Rect, s: &Samples) {
    for i in 0..=4 {
        let y = r.bottom() - r.h * (i as f32 / 4.0);
        app.ui.c.fill_rect(Rect::new(r.x, y, r.w, 1.0), Color::hex(0x1B2027));
    }
    let third = r.w / 3.0;
    let cols = [(0.0, Color::hex(0xF2555A)), (third, Color::hex(0x35C48B)), (third * 2.0, Color::hex(0x4CC2FF))];
    // approximate: use luma per column for each third, tinted
    for (ci, (x0, col)) in cols.iter().enumerate() {
        for (i, &v) in s.y.iter().enumerate() {
            if i % 3 != ci {
                continue;
            }
            let cx = x0 + (i % SAMPLES_X) as f32 / SAMPLES_X as f32 * third;
            let cy = r.y + (1.0 - v.clamp(0.0, 1.0)) * (r.h - 1.0);
            if cx < r.right() {
                app.ui.c.fill_rect(Rect::new(cx, cy, 1.0, 1.0), col.fade(0.55));
            }
        }
    }
}

fn vectorscope(app: &mut App, r: Rect, s: &Samples, t: &crate::ui::theme::Theme) {
    let cx = r.cx();
    let cy = r.cy();
    let rad = (r.w.min(r.h) / 2.0) - 4.0;
    // rings and axes
    for k in [0.35f32, 0.7, 1.0] {
        circle(&mut app.ui, cx, cy, rad * k, Color::hex(0x1B2027));
    }
    app.ui.c.fill_rect(Rect::new(cx - rad, cy, rad * 2.0, 1.0), Color::hex(0x1B2027));
    app.ui.c.fill_rect(Rect::new(cx, cy - rad, 1.0, rad * 2.0), Color::hex(0x1B2027));
    // the six primary/secondary targets, at their real hue angles
    let targets = [
        (61.0f32, Color::hex(0x8B5CF6)),  // magenta
        (104.0, Color::hex(0xF2555A)),    // red
        (167.0, Color::hex(0xFFB020)),    // yellow
        (241.0, Color::hex(0x35C48B)),    // green
        (284.0, Color::hex(0x4CC2FF)),    // cyan
        (347.0, Color::hex(0x2F6FED)),    // blue
    ];
    for (deg, col) in targets {
        let a = deg.to_radians();
        let x = cx + a.cos() * rad * 0.78;
        let y = cy + a.sin() * rad * 0.78;
        app.ui.c.fill_rect(Rect::new(x - 2.5, y - 2.5, 5.0, 5.0), col.fade(0.55));
        app.ui.c.fill_rect(Rect::new(x - 1.0, y - 1.0, 2.0, 2.0), col.fade(0.95));
    }
    // the trace: one dot per sample, clamped to the graticule
    for &(cb, cr) in s.c.iter() {
        let mut x = cx + cb * rad * 2.0;
        let mut y = cy - cr * rad * 2.0;
        let d = (x - cx).hypot(y - cy);
        if d > rad {
            let ang = (y - cy).atan2(x - cx);
            x = cx + ang.cos() * rad;
            y = cy + ang.sin() * rad;
        }
        app.ui.c.fill_rect(Rect::new(x - 1.0, y - 1.0, 2.0, 2.0), t.accent.fade(0.30));
    }
}

fn circle(ui: &mut Ui, cx: f32, cy: f32, rad: f32, col: Color) {
    let steps = 96;
    for i in 0..steps {
        let a0 = i as f32 / steps as f32 * std::f32::consts::TAU;
        let x = cx + a0.cos() * rad;
        let y = cy + a0.sin() * rad;
        ui.c.fill_rect(Rect::new(x, y, 1.0, 1.0), col);
    }
}

/// Width the scope column asks for when it is shown.
pub const WIDTH: f32 = 210.0;
