//! Context-sensitive property inspector.

use crate::app::App;
use crate::model::*;
use crate::render::canvas::{Color, Rect};
use crate::ui::theme::font as fs;
use crate::ui::MenuItem;

pub const PALETTE: [(&str, [u8; 3]); 10] = [
    ("White", [255, 255, 255]),
    ("Ink", [16, 18, 22]),
    ("Slate", [120, 132, 148]),
    ("Cyan", [76, 194, 255]),
    ("Teal", [53, 196, 139]),
    ("Amber", [255, 176, 32]),
    ("Coral", [242, 85, 90]),
    ("Violet", [150, 110, 255]),
    ("Pink", [255, 120, 190]),
    ("Gold", [240, 210, 120]),
];

pub fn draw(app: &mut App, r: Rect) {
    let t = app.ui.theme.clone();
    app.ui.c.fill_rect(r, t.panel);
    app.ui.c.fill_rect(Rect::new(r.x, r.y, 1.0, r.h), t.border);

    // header
    let head = Rect::new(r.x + 1.0, r.y, r.w - 1.0, 12.0);
    let _ = head;
    let clip = app.selected_clip().cloned();
    let title = match &clip {
        Some(c) => c.name.clone(),
        None => "Project".to_string(),
    };
    app.ui.bold_left_center(r.x + 14.0, r.y + 19.0, fs::H2, t.text, &title);
    let kind_label = match &clip {
        Some(c) => match c.kind {
            ClipKind::Video => "VIDEO CLIP",
            ClipKind::Image => "IMAGE / FREEZE",
            ClipKind::Audio => "AUDIO CLIP",
            ClipKind::Text => "TEXT LAYER",
            ClipKind::Caption => "CAPTION",
            ClipKind::Sticker => "STICKER",
            ClipKind::Shape => "SHAPE",
            ClipKind::Adjustment => "ADJUSTMENT LAYER",
        },
        None => "NO SELECTION",
    };
    let badge_col = match &clip {
        Some(c) if c.kind.is_text() => t.clip_text_top,
        Some(c) if c.kind == ClipKind::Audio => t.clip_audio_top,
        Some(_) => t.clip_video_top,
        None => t.text_mute,
    };
    app.ui.c.round_rect(Rect::new(r.x + 14.0, r.y + 30.0, 96.0, 15.0), 3.0, badge_col.fade(0.35));
    app.ui.text(r.x + 20.0, r.y + 41.0, fs::TINY, badge_col.lighten(0.35), kind_label);
    // header actions
    let mut ax = r.right() - 12.0;
    if clip.is_some() {
        if app.ui.icon_button("insp-delete", Rect::new(ax - 26.0, r.y + 14.0, 26.0, 26.0), "trash", "Delete clip (Del)", false) {
            app.delete_selected();
        }
        ax -= 30.0;
        if app.ui.icon_button("insp-dup", Rect::new(ax - 26.0, r.y + 14.0, 26.0, 26.0), "copy", "Duplicate clip (Ctrl+D)", false) {
            app.duplicate_selected();
        }
        ax -= 30.0;
        let mut enabled = clip.as_ref().map(|c| c.enabled).unwrap_or(true);
        if app.ui.icon_button("insp-enabled", Rect::new(ax - 26.0, r.y + 14.0, 26.0, 26.0), if enabled { "eye" } else { "eye_off" }, "Enable/disable clip", !enabled) {
            enabled = !enabled;
            if let Some(id) = app.selected {
                if let Some(c) = app.project.clip_mut(id) {
                    c.enabled = enabled;
                }
            }
        }
    }
    app.ui.c.fill_rect(Rect::new(r.x + 1.0, r.y + 50.0, r.w - 1.0, 1.0), t.border_soft);

    let body = Rect::new(r.x + 1.0, r.y + 51.0, r.w - 1.0, r.h - 51.0);
    let mut y = 0.0f32;
    let scroll = app.insp.scroll;
    let inner_w = body.w - 22.0;
    app.ui.c.set_clip(body);

    match clip {
        Some(c) => {
            if c.kind.is_text() {
                y = text_sections(app, body, y, &c, inner_w);
            } else if c.kind == ClipKind::Audio {
                y = audio_sections(app, body, y, &c, inner_w);
            } else {
                y = visual_sections(app, body, y, &c, inner_w);
            }
        }
        None => {
            y = project_sections(app, body, y, inner_w);
        }
    }
    // scroll
    let content_h = y + 20.0;
    let mut sy = scroll;
    app.ui.scroll("insp-scroll", body, content_h, &mut sy);
    app.insp.scroll = sy;
    // re-draw with scroll offset would require a second pass; instead we rely on
    // the standard immediate-mode trick: content is drawn once with the *new*
    // scroll value next frame (one frame of latency, imperceptible).
    app.ui.c.reset_clip();
}

// --------------------------------------------------------------- sections

fn section(app: &mut App, x: f32, y: &mut f32, w: f32, idx: usize, title: &str) -> bool {
    let head = Rect::new(x, *y, w, 30.0);
    let mut open = app.insp.open[idx];
    app.ui.section_header(&format!("sec-{}", idx), head, title, &mut open);
    app.insp.open[idx] = open;
    *y += 30.0;
    open
}

fn keyframe_diamond(app: &mut App, x: f32, y: f32, prop: Prop) {
    let t = app.ui.theme.clone();
    let local = app
        .selected_clip()
        .map(|c| (app.playhead - c.start).clamp(0.0, c.dur))
        .unwrap_or(0.0);
    let (has_any, at_here) = match app.selected_clip() {
        Some(c) => (
            c.has_keyframes(prop),
            c.keyframes.iter().any(|k| k.prop == prop && (k.t - local).abs() < 0.06),
        ),
        None => (false, false),
    };
    let r = Rect::new(x, y - 7.0, 14.0, 14.0);
    let hit = app.ui.hit(&format!("kf-{}-{}", prop.key(), (x as i32)), r, "Toggle keyframe at playhead");
    let col = if at_here {
        t.accent
    } else if has_any {
        t.accent.fade(0.55)
    } else {
        t.text_mute.fade(0.7)
    };
    if at_here {
        app.ui.icon("diamond", r.inset(1.0), col);
    } else if has_any {
        app.ui.c.poly(
            &[(r.cx(), r.y + 1.0), (r.right() - 1.0, r.cy()), (r.cx(), r.bottom() - 1.0), (r.x + 1.0, r.cy())],
            col.fade(0.8),
        );
    } else {
        app.ui.icon("diamond", r.inset(2.0), col);
    }
    if hit.clicked {
        app.toggle_keyframe(prop);
    }
}

fn prop_slider(
    app: &mut App,
    x: f32,
    y: &mut f32,
    w: f32,
    label: &str,
    prop: Prop,
    min: f32,
    max: f32,
    step: f32,
    unit: &str,
    decimals: usize,
) {
    let value = app.selected_clip().map(|c| c.prop_at(prop, app.playhead)).unwrap_or(0.0);
    let mut v = value;
    let id = format!("prop-{}-{}", prop.key(), (*y as i32 / 4));
    let changed = app.ui.slider(&id, label, &mut v, min, max, step, unit, decimals, 0.0, w - 22.0, *y, x);
    if changed {
        apply_prop(app, prop, v);
    }
    keyframe_diamond(app, x + w - 14.0, *y + 12.0, prop);
    *y += 24.0;
}

fn apply_prop(app: &mut App, prop: Prop, v: f32) {
    let playhead = app.playhead;
    if let Some(c) = app.selected_clip_mut() {
        let local = (playhead - c.start).clamp(0.0, c.dur);
        if c.has_keyframes(prop) {
            if let Some(k) = c.keyframes.iter_mut().find(|k| k.prop == prop && (k.t - local).abs() < 0.08) {
                k.value = v;
            } else {
                c.keyframes.push(Keyframe { prop, t: local, value: v });
            }
            sort_keyframes(c);
        } else {
            c.set_base_value(prop, v);
        }
    }
    app.dirty = true;
}

fn reset_row(app: &mut App, x: f32, y: f32, w: f32, action: &str, label: &str) {
    let r = Rect::new(x + w - 74.0, y, 74.0, 22.0);
    if app.ui.button(&format!("reset-{}", action), r, label, 0, true) {
        app.dispatch(action);
    }
}

fn info_line(app: &mut App, x: f32, y: &mut f32, w: f32, label: &str, value: &str) {
    let t = app.ui.theme.clone();
    app.ui.text_left_center(x, *y + 10.0, fs::TINY, t.text_mute, label);
    app.ui.text_right(x + w, *y + 10.0, fs::TINY, t.text_dim, value);
    *y += 22.0;
}

fn color_swatch_row(app: &mut App, x: f32, y: &mut f32, w: f32, label: &str, cur: [u8; 3], action_prefix: &str) {
    let t = app.ui.theme.clone();
    app.ui.text_left_center(x, *y + 11.0, fs::SMALL, t.text_dim, label);
    let mut sx = x + 84.0;
    for (i, (_name, col)) in PALETTE.iter().enumerate() {
        let r = Rect::new(sx, *y + 3.0, 17.0, 17.0);
        let active = cur == *col;
        app.ui.c.round_rect(r, 3.0, Color::rgb(col[0], col[1], col[2]));
        if active {
            app.ui.c.round_rect_stroke(r.inset(-1.5), 4.0, 1.6, t.accent);
        }
        let hit = app.ui.hit(&format!("{}-sw-{}", action_prefix, i), r, PALETTE[i].0);
        if hit.clicked {
            app.dispatch(&format!("{}{}", action_prefix, i));
        }
        sx += 19.5;
        if sx + 17.0 > x + w {
            break;
        }
    }
    *y += 24.0;
}

// --------------------------------------------------------------- visual

fn visual_sections(app: &mut App, body: Rect, y0: f32, c: &Clip, w: f32) -> f32 {
    let t = app.ui.theme.clone();
    let x = body.x + 12.0;
    let mut y = body.y + 4.0 - app.insp.scroll;

    // --- Basic
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 0, "Basic") {
        let mut yy = y;
        info_line(app, x, &mut yy, w, "Start", &crate::util::timecode(c.start, app.project.fps));
        info_line(app, x, &mut yy, w, "Duration", &crate::util::timecode(c.dur, app.project.fps));
        info_line(app, x, &mut yy, w, "Source in", &crate::util::timecode(c.src_in, app.project.fps));
        let cur = c.blend.label().to_string();
        let dr = Rect::new(x + 84.0, yy + 3.0, w - 84.0, 24.0);
        if app.ui.dropdown(
            "blend",
            dr,
            &cur,
            BlendMode::all()
                .iter()
                .enumerate()
                .map(|(i, b)| MenuItem::new(b.label()).act(&format!("blend:{}", i)).checked(*b == c.blend))
                .collect(),
            140.0,
        ) {}
        app.ui.text_left_center(x, dr.cy(), fs::SMALL, t.text_dim, "Blend");
        yy += 30.0;
        y = yy;
        prop_slider(app, x, &mut y, w, "Opacity", Prop::Opacity, 0.0, 100.0, 1.0, "%", 0);
        // flip buttons
        let fr = Rect::new(x, y + 2.0, 30.0, 24.0);
        if app.ui.icon_button("flip-h", fr, "flip_h", "Mirror horizontally", c.transform.flip_h) {
            app.mirror_clip();
        }
        let rot = Rect::new(fr.right() + 6.0, y + 2.0, 30.0, 24.0);
        if app.ui.icon_button("rot90", rot, "rotate", "Rotate 90°", false) {
            app.rotate_clip();
        }
        let sp = Rect::new(rot.right() + 6.0, y + 2.0, 30.0, 24.0);
        if app.ui.icon_button("speed-btn", sp, "speed", "Open speed controls", false) {
            app.insp.open[5] = true;
        }
        let rs = Rect::new(sp.right() + 6.0, y + 2.0, 84.0, 24.0);
        if app.ui.button("basic-reset", rs, "Reset all", 0, true) {
            app.dispatch("reset-visual");
        }
        y += 32.0;
    }

    // --- Transform
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 1, "Transform") {
        let mut yy = y;
        prop_slider(app, x, &mut yy, w, "Position X", Prop::X, -100.0, 100.0, 0.5, "%", 1);
        prop_slider(app, x, &mut yy, w, "Position Y", Prop::Y, -100.0, 100.0, 0.5, "%", 1);
        prop_slider(app, x, &mut yy, w, "Scale", Prop::Scale, 5.0, 300.0, 1.0, "%", 0);
        prop_slider(app, x, &mut yy, w, "Rotation", Prop::Rotation, -180.0, 180.0, 1.0, "°", 0);
        reset_row(app, x, yy, w, "reset-transform", "Reset");
        yy += 26.0;
        y = yy;
    }

    // --- Crop
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 2, "Crop") {
        let mut crop = c.crop;
        let mut yy = y;
        let mut changed = false;
        for (label, v) in [
            ("Left", &mut crop.left),
            ("Right", &mut crop.right),
            ("Top", &mut crop.top),
            ("Bottom", &mut crop.bottom),
        ] {
            let before = *v;
            let id = format!("crop-{}", label);
            app.ui.slider(&id, label, v, 0.0, 80.0, 1.0, "%", 0, 0.0, w, yy, x);
            if (*v - before).abs() > 0.001 {
                changed = true;
            }
            yy += 24.0;
        }
        if changed {
            if let Some(cl) = app.selected_clip_mut() {
                cl.crop = crop;
            }
            app.dirty = true;
        }
        y = yy;
    }

    // --- Colour
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 3, "Colour adjustment") {
        let mut yy = y;
        prop_slider(app, x, &mut yy, w, "Exposure", Prop::Exposure, -100.0, 100.0, 1.0, "", 0);
        prop_slider(app, x, &mut yy, w, "Brightness", Prop::Brightness, -100.0, 100.0, 1.0, "", 0);
        prop_slider(app, x, &mut yy, w, "Contrast", Prop::Contrast, -100.0, 100.0, 1.0, "", 0);
        prop_slider(app, x, &mut yy, w, "Saturation", Prop::Saturation, -100.0, 100.0, 1.0, "", 0);
        prop_slider(app, x, &mut yy, w, "Temperature", Prop::Temperature, -100.0, 100.0, 1.0, "", 0);
        prop_slider(app, x, &mut yy, w, "Tint", Prop::Tint, -100.0, 100.0, 1.0, "", 0);
        prop_slider(app, x, &mut yy, w, "Highlights", Prop::Highlights, -100.0, 100.0, 1.0, "", 0);
        prop_slider(app, x, &mut yy, w, "Shadows", Prop::Shadows, -100.0, 100.0, 1.0, "", 0);
        // extra non-animated filters
        let mut f = c.filters;
        let mut changed = false;
        let before = f;
        app.ui.slider("f-vig", "Vignette", &mut f.vignette, 0.0, 100.0, 1.0, "", 0, 0.0, w, yy, x);
        changed |= (f.vignette - before.vignette).abs() > 0.001;
        yy += 24.0;
        app.ui.slider("f-grain", "Grain", &mut f.grain, 0.0, 100.0, 1.0, "", 0, 0.0, w, yy, x);
        changed |= (f.grain - before.grain).abs() > 0.001;
        yy += 24.0;
        app.ui.slider("f-blur", "Blur", &mut f.blur, 0.0, 100.0, 1.0, "", 0, 0.0, w, yy, x);
        changed |= (f.blur - before.blur).abs() > 0.001;
        yy += 24.0;
        app.ui.slider("f-gray", "Monochrome", &mut f.grayscale, 0.0, 100.0, 1.0, "", 0, 0.0, w, yy, x);
        changed |= (f.grayscale - before.grayscale).abs() > 0.001;
        yy += 24.0;
        app.ui.slider("f-vib", "Vibrance", &mut f.vibrance, 0.0, 100.0, 1.0, "", 0, 0.0, w, yy, x);
        changed |= (f.vibrance - before.vibrance).abs() > 0.001;
        yy += 26.0;
        if changed {
            if let Some(cl) = app.selected_clip_mut() {
                cl.filters = f;
            }
            app.dirty = true;
        }
        reset_row(app, x, yy, w, "reset-colour", "Reset");
        yy += 26.0;
        // presets
        app.ui.text_left_center(x, yy + 10.0, fs::TINY, t.text_mute, "LOOKS");
        yy += 20.0;
        let mut px = x;
        let names: Vec<String> = app.project.color_presets.iter().map(|(n, _)| n.clone()).collect();
        for (i, name) in names.iter().enumerate() {
            let bw = app.ui.measure(fs::TINY, name) + 16.0;
            if px + bw > x + w {
                px = x;
                yy += 22.0;
            }
            let cr = Rect::new(px, yy, bw, 19.0);
            if app.ui.chip(&format!("lp-{}", i), cr, name, false) {
                app.apply_color_preset(name);
            }
            px += bw + 5.0;
        }
        yy += 24.0;
        let save = Rect::new(x, yy, 132.0, 24.0);
        if app.ui.button("save-look", save, "Save as preset", 0, true) {
            let n = format!("Look {}", app.project.color_presets.len());
            app.save_color_preset(&n);
        }
        yy += 28.0;
        y = yy;
    }

    // --- Speed
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 5, "Speed & time") {
        let mut speed = c.speed;
        let mut yy = y;
        if app.ui.slider("speed", "Speed", &mut speed, 0.1, 4.0, 0.05, "×", 2, 0.0, w, yy, x) {
            if let Some(cl) = app.selected_clip_mut() {
                cl.speed = speed;
            }
        }
        yy += 26.0;
        let mut rev = c.reversed;
        if app.ui.checkbox("speed-rev", Rect::new(x, yy, 130.0, 20.0), &mut rev, "Reverse") {
            app.reverse_clip();
        }
        let mut fr = c.freeze;
        if app.ui.checkbox("speed-freeze", Rect::new(x + 140.0, yy, 130.0, 20.0), &mut fr, "Freeze") {
            if let Some(cl) = app.selected_clip_mut() {
                cl.freeze = !cl.freeze;
            }
        }
        yy += 26.0;
        let preset_y = yy;
        for (i, (label, val)) in [("0.5×", 0.5f32), ("1×", 1.0), ("1.5×", 1.5), ("2×", 2.0)].iter().enumerate() {
            let br = Rect::new(x + i as f32 * 58.0, preset_y, 52.0, 22.0);
            if app.ui.chip(&format!("sp-{}", i), br, label, (c.speed - val).abs() < 0.01) {
                if let Some(cl) = app.selected_clip_mut() {
                    cl.speed = *val;
                }
            }
        }
        yy += 30.0;
        y = yy;
    }

    // --- Animation
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 6, "Animation") {
        let mut yy = y;
        let cur = c.anim.label().to_string();
        let dr = Rect::new(x, yy, w, 26.0);
        if app.ui.dropdown(
            "anim-dd",
            dr,
            &cur,
            AnimPreset::all()
                .iter()
                .map(|a| MenuItem::new(a.label()).act(&format!("anim:{}", a.label())).checked(*a == c.anim))
                .collect(),
            170.0,
        ) {}
        yy += 32.0;
        let mut dur = c.anim_dur as f32;
        if app.ui.slider("anim-dur", "Duration", &mut dur, 0.1, 3.0, 0.05, "s", 2, 0.0, w, yy, x) {
            if let Some(cl) = app.selected_clip_mut() {
                cl.anim_dur = dur as f64;
            }
        }
        yy += 26.0;
        app.ui.text_left_center(x, yy + 8.0, fs::TINY, t.text_mute, "QUICK PRESETS");
        yy += 22.0;
        let mut px = x;
        for (i, a) in AnimPreset::all().iter().enumerate().skip(1) {
            let label = a.label();
            let bw = app.ui.measure(fs::TINY, label) + 16.0;
            if px + bw > x + w {
                px = x;
                yy += 22.0;
            }
            let r = Rect::new(px, yy, bw, 19.0);
            if app.ui.chip(&format!("an-{}", i), r, label, *a == c.anim) {
                app.apply_anim(*a);
            }
            px += bw + 5.0;
        }
        yy += 28.0;
        y = yy;
    }

    // --- Keyframes
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 7, "Keyframes") {
        let mut yy = y;
        let props = animated_props(c);
        app.ui.text_left_center(x, yy + 8.0, fs::TINY, t.text_mute, &format!("{} animated properties", props.len()));
        yy += 24.0;
        for p in props {
            let count = c.keyframes.iter().filter(|k| k.prop == p).count();
            let row = Rect::new(x, yy, w, 22.0);
            app.ui.c.round_rect(row, 3.0, Color::hex(0x1E222A));
            app.ui.text_left_center(x + 6.0, yy + 11.0, fs::TINY, t.text_dim, p.label());
            app.ui.text_right(x + w - 30.0, yy + 11.0, fs::TINY, t.text_mute, &format!("{} keys", count));
            if app.ui.icon_button(&format!("kfx-{}", p.key()), Rect::new(x + w - 24.0, yy + 3.0, 16.0, 16.0), "close", "Delete track keyframes", false) {
                app.push_undo();
                if let Some(cl) = app.selected_clip_mut() {
                    cl.keyframes.retain(|k| k.prop != p);
                }
            }
            yy += 26.0;
        }
        let prop_label = app.insp.keyframe_prop.label();
        let dr = Rect::new(x, yy, w * 0.55, 24.0);
        if app.ui.dropdown(
            "kf-prop",
            dr,
            prop_label,
            [
                Prop::X, Prop::Y, Prop::Scale, Prop::Rotation, Prop::Opacity, Prop::Exposure,
                Prop::Brightness, Prop::Contrast, Prop::Saturation,
            ]
            .iter()
            .map(|p| MenuItem::new(p.label()).act(&format!("kfprop:{}", p.key())).checked(*p == app.insp.keyframe_prop))
            .collect(),
            150.0,
        ) {}
        let add = Rect::new(dr.right() + 6.0, yy, 92.0, 24.0);
        if app.ui.button("kf-add", add, "+ Keyframe", 1, true) {
            let p = app.insp.keyframe_prop;
            app.add_keyframe(p);
        }
        yy += 30.0;
        y = yy;
    }
    let _ = y0;
    (y + app.insp.scroll - body.y).max(0.0) + 20.0
}

// ---------------------------------------------------------------- text

fn wrapped_lines(app: &mut App, text: &str, size: f32, max_w: f32) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{} {}", line, word)
            };
            if app.ui.measure(size, &candidate) > max_w && !line.is_empty() {
                out.push(line.clone());
                line = word.to_string();
            } else {
                line = candidate;
            }
        }
        out.push(line);
    }
    out
}

fn text_sections(app: &mut App, body: Rect, y0: f32, c: &Clip, w: f32) -> f32 {
    let t = app.ui.theme.clone();
    let x = body.x + 12.0;
    let mut y = body.y + 4.0 - app.insp.scroll;

    // --- content
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 0, "Text content") {
        let mut yy = y;
        let area = Rect::new(x, yy, w, 84.0);
        let hit = app.ui.hit("text-area", area, "Click to edit the text");
        let focused = app.ui.is_focused("text-area");
        app.ui.c.round_rect(area, 4.0, Color::hex(0x161A20));
        app.ui.c.round_rect_stroke(area, 4.0, 1.0, if focused { t.accent_deep } else { t.border });
        if hit.clicked {
            app.ui.st.focus = "text-area".into();
            app.ui.st.edit_buf = c.text.content.clone();
            app.ui.st.edit_began = true;
        }
        let size = 12.0;
        let pad = 8.0;
        let lines = wrapped_lines(app, c.text.content.as_str(), size, w - pad * 2.0);
        let mut ly = yy + 7.0 + 10.0;
        app.ui.c.set_clip(area.inset(2.0));
        for line in lines.iter().take(5) {
            app.ui.text(x + pad, ly, size, t.text, line);
            ly += 15.0;
        }
        if focused {
            if let Some(ch) = app.ui.input.typed() {
                if let Some(cl) = app.selected_clip_mut() {
                    cl.text.content.push(ch);
                }
            }
            if app.ui.input.pressed(crate::ui::KeyCode::Backspace) {
                if let Some(cl) = app.selected_clip_mut() {
                    cl.text.content.pop();
                }
            }
            if app.ui.input.pressed(crate::ui::KeyCode::Enter) {
                if let Some(cl) = app.selected_clip_mut() {
                    cl.text.content.push('\n');
                }
            }
            if app.ui.input.pressed(crate::ui::KeyCode::Escape) {
                app.ui.st.focus.clear();
            }
        }
        app.ui.c.reset_clip();
        yy += 90.0;
        // caption timing controls
        let mut start = c.start as f32;
        let mut total = c.dur as f32;
        if app.ui.slider("txt-start", "Start", &mut start, 0.0, 60.0, 0.05, "s", 2, 0.0, w, yy, x) {
            if let Some(cl) = app.selected_clip_mut() {
                cl.start = start as f64;
            }
        }
        yy += 24.0;
        if app.ui.slider("txt-dur", "Duration", &mut total, 0.2, 20.0, 0.05, "s", 2, 0.0, w, yy, x) {
            if let Some(cl) = app.selected_clip_mut() {
                cl.dur = total as f64;
            }
        }
        yy += 28.0;
        y = yy;
    }

    // --- style
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 1, "Font & style") {
        let mut yy = y;
        let fonts = ["DejaVu Sans", "DejaVu Sans Bold", "DejaVu Mono"];
        let dr = Rect::new(x, yy, w - 66.0, 26.0);
        if app.ui.dropdown(
            "font",
            dr,
            fonts[c.text.font.min(2) as usize],
            fonts
                .iter()
                .enumerate()
                .map(|(i, f)| MenuItem::new(f).act(&format!("font:{}", i)).checked(i == c.text.font as usize))
                .collect(),
            170.0,
        ) {}
        let bold = Rect::new(dr.right() + 6.0, yy, 26.0, 26.0);
        if app.ui.icon_button("txt-bold", bold, "text", "Bold weight", c.text.bold) {
            if let Some(cl) = app.selected_clip_mut() {
                cl.text.bold = !cl.text.bold;
            }
        }
        let caps = Rect::new(bold.right() + 6.0, yy, 26.0, 26.0);
        if app.ui.icon_button("txt-caps", caps, "align", "Uppercase", c.text.uppercase) {
            if let Some(cl) = app.selected_clip_mut() {
                cl.text.uppercase = !cl.text.uppercase;
            }
        }
        yy += 32.0;
        let mut size = c.text.size;
        if app.ui.slider("txt-size", "Size", &mut size, 10.0, 220.0, 1.0, "", 0, 0.0, w, yy, x) {
            if let Some(cl) = app.selected_clip_mut() {
                cl.text.size = size;
            }
        }
        yy += 24.0;
        let mut track = c.text.tracking;
        if app.ui.slider("txt-track", "Tracking", &mut track, -5.0, 30.0, 0.5, "", 1, 0.0, w, yy, x) {
            if let Some(cl) = app.selected_clip_mut() {
                cl.text.tracking = track;
            }
        }
        yy += 24.0;
        let mut lh = c.text.line_height;
        if app.ui.slider("txt-lh", "Line height", &mut lh, 0.7, 2.4, 0.05, "×", 2, 0.0, w, yy, x) {
            if let Some(cl) = app.selected_clip_mut() {
                cl.text.line_height = lh;
            }
        }
        yy += 24.0;
        // align
        let ar = Rect::new(x, yy, 132.0, 24.0);
        if let Some(i) = app.ui.segmented("align", ar, &["L", "C", "R"], c.text.align as usize) {
            if let Some(cl) = app.selected_clip_mut() {
                cl.text.align = match i {
                    0 => TextAlign::Left,
                    1 => TextAlign::Center,
                    _ => TextAlign::Right,
                };
            }
        }
        app.ui.text_left_center(ar.right() + 10.0, yy + 12.0, fs::TINY, t.text_mute, "Alignment");
        yy += 32.0;
        color_swatch_row(app, x, &mut yy, w, "Colour", c.text.color, "textcolor:");
        y = yy;
    }

    // --- effects on text
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 2, "Stroke, shadow & box") {
        let mut yy = y;
        let mut stroke = c.text.stroke_width;
        if app.ui.slider("stroke-w", "Stroke", &mut stroke, 0.0, 12.0, 0.5, "px", 1, 0.0, w, yy, x) {
            if let Some(cl) = app.selected_clip_mut() {
                cl.text.stroke_width = stroke;
            }
        }
        yy += 24.0;
        color_swatch_row(app, x, &mut yy, w, "Stroke", c.text.stroke_color, "strokecolor:");
        let mut shadow = c.text.shadow;
        if app.ui.checkbox("txt-shadow", Rect::new(x, yy, 120.0, 20.0), &mut shadow, "Drop shadow") {
            if let Some(cl) = app.selected_clip_mut() {
                cl.text.shadow = shadow;
            }
        }
        yy += 26.0;
        let mut bg = c.text.bg;
        if app.ui.checkbox("txt-bg", Rect::new(x, yy, 120.0, 20.0), &mut bg, "Background box") {
            if let Some(cl) = app.selected_clip_mut() {
                cl.text.bg = bg;
            }
        }
        yy += 26.0;
        if c.text.bg {
            let mut op = c.text.bg_opacity * 100.0;
            if app.ui.slider("bg-op", "Box opacity", &mut op, 0.0, 100.0, 1.0, "%", 0, 0.0, w, yy, x) {
                if let Some(cl) = app.selected_clip_mut() {
                    cl.text.bg_opacity = op / 100.0;
                }
            }
            yy += 24.0;
            color_swatch_row(app, x, &mut yy, w, "Box", c.text.bg_color, "bgcolor:");
        }
        y = yy;
    }

    // --- position
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 3, "Position & animation") {
        let mut yy = y;
        prop_slider(app, x, &mut yy, w, "Position X", Prop::X, -100.0, 100.0, 0.5, "%", 1);
        prop_slider(app, x, &mut yy, w, "Position Y", Prop::Y, -100.0, 100.0, 0.5, "%", 1);
        prop_slider(app, x, &mut yy, w, "Scale", Prop::Scale, 10.0, 300.0, 1.0, "%", 0);
        prop_slider(app, x, &mut yy, w, "Rotation", Prop::Rotation, -180.0, 180.0, 1.0, "°", 0);
        prop_slider(app, x, &mut yy, w, "Opacity", Prop::Opacity, 0.0, 100.0, 1.0, "%", 0);
        let dr = Rect::new(x, yy, w, 26.0);
        let cur = c.text.anim.label().to_string();
        if app.ui.dropdown(
            "txtanim",
            dr,
            &cur,
            TextAnim::all()
                .iter()
                .map(|a| MenuItem::new(a.label()).act(&format!("txtanim:{}", a.label())).checked(*a == c.text.anim))
                .collect(),
            170.0,
        ) {}
        app.ui.text_left_center(x, yy + 40.0, fs::TINY, t.text_mute, "Text animation");
        yy += 48.0;
        y = yy;
    }
    let _ = y0;
    (y + app.insp.scroll - body.y).max(0.0) + 20.0
}

// ---------------------------------------------------------------- audio

fn audio_sections(app: &mut App, body: Rect, y0: f32, c: &Clip, w: f32) -> f32 {
    let t = app.ui.theme.clone();
    let x = body.x + 12.0;
    let mut y = body.y + 4.0 - app.insp.scroll;
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 0, "Levels") {
        let mut yy = y;
        prop_slider(app, x, &mut yy, w, "Volume", Prop::Volume, 0.0, 200.0, 1.0, "%", 0);
        let mut pan = c.audio.pan;
        if app.ui.slider("pan", "Pan", &mut pan, -100.0, 100.0, 1.0, "", 0, 0.0, w, yy, x) {
            if let Some(cl) = app.selected_clip_mut() {
                cl.audio.pan = pan;
            }
        }
        yy += 26.0;
        // level meter preview
        let meter = Rect::new(x, yy, w, 10.0);
        let peaks = c
            .asset
            .and_then(|id| app.project.asset(id))
            .and_then(|a| a.audio.as_ref())
            .and_then(|a| a.peaks.clone())
            .unwrap_or_default();
        app.ui.c.round_rect(meter, 2.0, Color::hex(0x1B1F25));
        let n = peaks.len().max(1);
        for i in 0..n {
            let px = meter.x + meter.w * i as f32 / n as f32;
            let h = peaks.get(i).copied().unwrap_or(0.0).max(0.05) * meter.h;
            app.ui.c.fill_rect(Rect::new(px, meter.bottom() - h, 1.6, h), t.ok.fade(0.85));
        }
        yy += 18.0;
        y = yy;
    }
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 1, "Fades & timing") {
        let mut yy = y;
        let mut fi = c.audio.fade_in as f32;
        if app.ui.slider("fade-in", "Fade in", &mut fi, 0.0, 5.0, 0.05, "s", 2, 0.0, w, yy, x) {
            if let Some(cl) = app.selected_clip_mut() {
                cl.audio.fade_in = fi as f64;
            }
        }
        yy += 24.0;
        let mut fo = c.audio.fade_out as f32;
        if app.ui.slider("fade-out", "Fade out", &mut fo, 0.0, 5.0, 0.05, "s", 2, 0.0, w, yy, x) {
            if let Some(cl) = app.selected_clip_mut() {
                cl.audio.fade_out = fo as f64;
            }
        }
        yy += 24.0;
        let mut speed = c.speed;
        if app.ui.slider("a-speed", "Speed", &mut speed, 0.25, 4.0, 0.05, "×", 2, 0.0, w, yy, x) {
            if let Some(cl) = app.selected_clip_mut() {
                cl.speed = speed;
            }
        }
        yy += 24.0;
        let mut pitch = c.audio.pitch;
        if app.ui.slider("pitch", "Pitch", &mut pitch, -12.0, 12.0, 1.0, "st", 0, 0.0, w, yy, x) {
            if let Some(cl) = app.selected_clip_mut() {
                cl.audio.pitch = pitch;
            }
        }
        yy += 28.0;
        y = yy;
    }
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 2, "Cleanup & voice") {
        let mut yy = y;
        let mut dn = c.audio.denoise;
        if app.ui.slider("denoise", "Noise reduction", &mut dn, 0.0, 100.0, 1.0, "%", 0, 0.0, w, yy, x) {
            if let Some(cl) = app.selected_clip_mut() {
                cl.audio.denoise = dn;
            }
        }
        yy += 24.0;
        let cur = c.audio.voice.label().to_string();
        let dr = Rect::new(x, yy, w, 26.0);
        if app.ui.dropdown(
            "voice",
            dr,
            &format!("Voice: {}", cur),
            VoiceFx::all()
                .iter()
                .map(|v| MenuItem::new(v.label()).act(&format!("voice:{}", v.label())).checked(*v == c.audio.voice))
                .collect(),
            160.0,
        ) {}
        yy += 34.0;
        y = yy;
    }
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 3, "Equaliser") {
        let mut yy = y;
        let labels = ["Low", "Low-mid", "Mid", "High-mid", "High"];
        let mut eq = c.audio.eq;
        let mut changed = false;
        for i in 0..5 {
            let before = eq[i];
            app.ui.slider(&format!("eq-{}", i), labels[i], &mut eq[i], -12.0, 12.0, 0.5, "dB", 1, 0.0, w, yy, x);
            changed |= (eq[i] - before).abs() > 0.001;
            yy += 24.0;
        }
        if changed {
            if let Some(cl) = app.selected_clip_mut() {
                cl.audio.eq = eq;
            }
        }
        yy += 4.0;
        y = yy;
    }
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 4, "Audio keyframes") {
        let mut yy = y;
        let props = animated_props(c);
        for p in props {
            app.ui.text_left_center(x, yy + 8.0, fs::TINY, t.text_dim, p.label());
            yy += 22.0;
        }
        if app.ui.button("vol-kf", Rect::new(x, yy, 132.0, 24.0), "+ Volume keyframe", 0, true) {
            app.add_keyframe(Prop::Volume);
        }
        yy += 30.0;
        y = yy;
    }
    let _ = y0;
    (y + app.insp.scroll - body.y).max(0.0) + 20.0
}

// -------------------------------------------------------------- project

fn project_sections(app: &mut App, body: Rect, y0: f32, w: f32) -> f32 {
    let t = app.ui.theme.clone();
    let x = body.x + 12.0;
    let mut y = body.y + 4.0 - app.insp.scroll;
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 0, "Project") {
        let mut yy = y;
        let name = app.project.name.clone();
        let mut new_name = name.clone();
        let r = Rect::new(x, yy, w, 26.0);
        if app.ui.text_input("proj-name", r, &mut new_name, "Project name") {
            app.project.name = new_name;
            app.dirty = true;
        }
        yy += 32.0;
        info_line(app, x, &mut yy, w, "Resolution", &format!("{}×{}", app.project.width, app.project.height));
        info_line(app, x, &mut yy, w, "Frame rate", &format!("{:.0} fps", app.project.fps));
        info_line(app, x, &mut yy, w, "Duration", &crate::util::timecode(app.project.duration(), app.project.fps));
        info_line(app, x, &mut yy, w, "Clips", &format!("{}", app.project.total_clips()));
        info_line(app, x, &mut yy, w, "Tracks", &format!("{}", app.project.tracks.len()));
        y = yy;
    }
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 4, "Looks") {
        let mut yy = y;
        let names: Vec<String> = app.project.color_presets.iter().map(|(n, _)| n.clone()).collect();
        let mut px = x;
        for (i, name) in names.iter().enumerate() {
            let bw = app.ui.measure(fs::TINY, name) + 16.0;
            if px + bw > x + w {
                px = x;
                yy += 22.0;
            }
            let cr = Rect::new(px, yy, bw, 19.0);
            if app.ui.chip(&format!("plook-{}", i), cr, name, false) {
                app.apply_color_preset(name);
            }
            px += bw + 5.0;
        }
        yy += 28.0;
        y = yy;
    }
    if section(app, body.x + 1.0, &mut y, body.w - 2.0, 6, "Hints") {
        let mut yy = y;
        app.ui.text(x, yy + 10.0, fs::TINY, t.text_mute, "Select a clip to edit its properties.");
        app.ui.text(x, yy + 26.0, fs::TINY, t.text_mute, "Drag media from the browser onto the timeline.");
        app.ui.text(x, yy + 42.0, fs::TINY, t.text_mute, "Press S to split, Del to delete, Space to play.");
        yy += 60.0;
        y = yy;
    }
    let _ = y0;
    (y + app.insp.scroll - body.y).max(0.0) + 20.0
}
