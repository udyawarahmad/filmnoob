//! Program monitor: live preview, direct manipulation, transport controls.

use crate::app::App;
use crate::render::canvas::{Color, Rect};
use crate::ui::theme::{font as fs, size};
use crate::ui::MenuItem;
use std::rc::Rc;

pub fn draw(app: &mut App, r: Rect) {
    let t = app.ui.theme.clone();
    app.ui.c.fill_rect(r, Color::hex(0x0C0E11));
    // header
    let head = Rect::new(r.x, r.y, r.w, 30.0);
    app.ui.c.fill_rect(head, Color::hex(0x15181D));
    app.ui.c.fill_rect(Rect::new(head.x, head.bottom() - 1.0, head.w, 1.0), t.border_soft);
    app.ui.icon("film", Rect::new(head.x + 12.0, head.cy() - 7.0, 14.0, 14.0), t.text_dim);
    app.ui.text_left_center(head.x + 32.0, head.cy(), fs::TINY, t.text_dim, "PROGRAM");
    let res = format!("{}×{} · {:.0} fps", app.project.width, app.project.height, app.project.fps);
    app.ui.text_left_center(head.x + 92.0, head.cy(), fs::TINY, t.text_mute, &res);
    // right controls in header
    let mut rx = head.right() - 10.0;
    let full = Rect::new(rx - 24.0, head.cy() - 12.0, 24.0, 24.0);
    if app.ui.icon_button("prev-fullscreen", full, "fullscreen", "Fullscreen preview (F11)", app.preview.fullscreen) {
        app.preview.fullscreen = !app.preview.fullscreen;
    }
    rx -= 28.0;
    let snap = Rect::new(rx - 24.0, head.cy() - 12.0, 24.0, 24.0);
    if app.ui.icon_button("prev-snapshot", snap, "camera", "Save snapshot of the current frame", false) {
        app.dispatch("snapshot");
    }
    rx -= 28.0;
    let safe = Rect::new(rx - 24.0, head.cy() - 12.0, 24.0, 24.0);
    if app.ui.icon_button("prev-safe", safe, "crop", "Show safe margins & thirds", app.preview.safe) {
        app.preview.safe = !app.preview.safe;
    }
    rx -= 30.0;
    let q_labels = ["Full", "Half", "Quarter"];
    let qr = Rect::new(rx - 74.0, head.cy() - 11.0, 74.0, 22.0);
    let qcur = q_labels[app.preview.quality.min(2)];
    if app.ui.dropdown(
        "prev-quality",
        qr,
        &format!("Quality {}", qcur),
        q_labels
            .iter()
            .enumerate()
            .map(|(i, l)| MenuItem::new(l).act(&format!("quality:{}", i)).checked(i == app.preview.quality))
            .collect(),
        120.0,
    ) {}

    // transport bar
    let trans = Rect::new(r.x, r.bottom() - size::TRANSPORT, r.w, size::TRANSPORT);
    app.ui.c.fill_rect(trans, Color::hex(0x14171C));
    app.ui.c.fill_rect(Rect::new(trans.x, trans.y, trans.w, 1.0), t.border);

    // canvas region
    let area = Rect::new(r.x, head.bottom(), r.w, trans.y - head.bottom());
    let dual = app.layout == 7;
    if dual {
        let gap = 10.0;
        let half = (area.w - gap) / 2.0;
        let left = Rect::new(area.x, area.y, half, area.h);
        let right = Rect::new(area.x + half + gap, area.y, half, area.h);
        draw_canvas(app, left, 0);
        draw_canvas(app, right, 1);
    } else {
        draw_canvas(app, area, 1);
    }
    draw_transport(app, trans);
}

fn canvas_rect(app: &App, area: Rect) -> Rect {
    let pad = 18.0;
    let inner = area.inset(pad);
    let (pw, ph) = if app.preview.vertical {
        (app.project.height as f32, app.project.width as f32)
    } else {
        (app.project.width as f32, app.project.height as f32)
    };
    let fit = (inner.w / pw).min(inner.h / ph).max(0.02);
    let zoom = if app.preview.fit { fit } else { app.preview.zoom };
    let w = pw * zoom;
    let h = ph * zoom;
    Rect::new(inner.x + (inner.w - w) * 0.5, inner.y + (inner.h - h) * 0.5, w, h)
}

fn draw_canvas(app: &mut App, area: Rect, which: u8) {
    let t = app.ui.theme.clone();
    // backdrop (clipped so the checker never bleeds into neighbouring panels)
    app.ui.c.set_clip(area);
    for y in 0..(area.h as i32 / 16 + 1) {
        for x in 0..(area.w as i32 / 16 + 1) {
            let dark = (x + y) % 2 == 0;
            app.ui.c.fill_rect(
                Rect::new(area.x + x as f32 * 16.0, area.y + y as f32 * 16.0, 16.0, 16.0),
                if dark { Color::hex(0x0E1014) } else { Color::hex(0x101318) },
            );
        }
    }
    app.ui.c.reset_clip();
    let monitor = canvas_rect(app, area);
    // the program frame keeps the project aspect inside the monitor
    let (pw, ph) = (app.project.width as f32, app.project.height as f32);
    let contain = (monitor.w / pw).min(monitor.h / ph);
    let cr = if app.preview.vertical {
        app.ui.c.fill_rect(monitor, Color::hex(0x08090B));
        app.ui
            .c
            .round_rect_stroke(monitor, 2.0, 1.0, t.accent.fade(0.35));
        let label = "9:16 CANVAS";
        let lw = app.ui.measure(fs::TINY, label) + 12.0;
        app.ui.c.fill_rect(
            Rect::new(monitor.cx() - lw * 0.5, monitor.y + 6.0, lw, 15.0),
            Color::new(0, 0, 0, 150),
        );
        app.ui.text_center(monitor.cx(), monitor.y + 17.0, fs::TINY, t.text_mute, label);
        Rect::new(
            monitor.x + (monitor.w - pw * contain) * 0.5,
            monitor.y + (monitor.h - ph * contain) * 0.5,
            pw * contain,
            ph * contain,
        )
    } else {
        monitor
    };
    // drop shadow
    for i in 0..8 {
        let k = i as f32;
        app.ui.c.round_rect(
            Rect::new(cr.x - k, cr.y - k + 3.0, cr.w + k * 2.0, cr.h + k * 2.0),
            6.0,
            Color::new(0, 0, 0, 10),
        );
    }
    let preview_scale = app.preview.quality_scale();
    let (fw, fh) = (
        ((cr.w * preview_scale) as usize).clamp(64, 1920),
        ((cr.h * preview_scale) as usize).clamp(36, 1080),
    );
    if which == 1 {
        let img = app.preview_frame(fw, fh);
        app.ui.c.blit_rgba(cr, &img.rgba, img.w, img.h);
        if app.layout == 7 {
            let label = "PROGRAM";
            let lw = app.ui.measure(fs::TINY, label) + 12.0;
            app.ui.c.round_rect(Rect::new(cr.x + 6.0, cr.y + 6.0, lw, 16.0), 3.0, Color::new(0, 0, 0, 170));
            app.ui.text(cr.x + 12.0, cr.y + 17.0, fs::TINY, t.text_dim, label);
        }
        draw_selection(app, cr);
        if app.project.total_clips() == 0 {
            app.ui.text_center(
                cr.cx(),
                cr.cy() - 8.0,
                fs::H2,
                Color::new(255, 255, 255, 90),
                "This timeline is empty",
            );
            app.ui.text_center(
                cr.cx(),
                cr.cy() + 12.0,
                fs::SMALL,
                Color::new(255, 255, 255, 55),
                "Get started with Import, or drag media from the browser",
            );
        }
        if app.preview.safe {
            let c = Color::new(255, 255, 255, 46);
            let third_w = cr.w / 3.0;
            let third_h = cr.h / 3.0;
            for i in 1..3 {
                app.ui.c.fill_rect(Rect::new(cr.x + third_w * i as f32, cr.y, 1.0, cr.h), c);
                app.ui.c.fill_rect(Rect::new(cr.x, cr.y + third_h * i as f32, cr.w, 1.0), c);
            }
            let safe_r = cr.inset(cr.w * 0.05);
            app.ui.c.round_rect_stroke(safe_r, 2.0, 1.0, Color::new(255, 255, 255, 60));
        }
    } else {
        // source monitor: raw asset of the selected clip
        let img = source_frame(app, fw, fh);
        match img {
            Some(im) => app.ui.c.blit_rgba(cr, &im.rgba, im.w, im.h),
            None => {
                app.ui.c.fill_rect(cr, Color::hex(0x0A0C0F));
                app.ui.text_center(cr.cx(), cr.cy(), fs::SMALL, t.text_mute, "No clip selected");
            }
        }
        app.ui.c.round_rect_stroke(cr, 2.0, 1.0, t.border);
        let label = "SOURCE";
        let lw = app.ui.measure(fs::TINY, label) + 12.0;
        app.ui.c.round_rect(Rect::new(cr.x + 6.0, cr.y + 6.0, lw, 16.0), 3.0, Color::new(0, 0, 0, 170));
        app.ui.text(cr.x + 12.0, cr.y + 17.0, fs::TINY, t.text_dim, label);
    }
    // border
    app.ui.c.round_rect_stroke(cr, 2.0, 1.0, Color::new(255, 255, 255, 18));
}

fn source_frame(app: &mut App, w: usize, h: usize) -> Option<Rc<crate::io::png::Image>> {
    let clip = app.selected_clip()?.clone();
    let asset = clip.asset.and_then(|id| app.project.asset(id))?.clone();
    let t = app.playhead;
    let st = if clip.freeze { 0.0 } else { clip.source_time(t) };
    let img = if let Some(im) = &asset.image {
        crate::engine::resize_cover(im, w, h)
    } else if let Some(scene) = asset.scene {
        crate::engine::generate_scene(scene, st, w, h, asset.tint)
    } else {
        return None;
    };
    let mut img = img;
    crate::engine::apply_filters(&mut img, &clip.filters);
    Some(Rc::new(img))
}

/// Bounding box + handles for the selected clip on the canvas.
pub fn selection_box(app: &App, cr: Rect) -> Option<(Rect, f32)> {
    let clip = app.selected_clip()?;
    if !clip.kind.is_visual() || !clip.contains(app.playhead) {
        return None;
    }
    let scale = clip.prop_at(crate::model::Prop::Scale, app.playhead) / 100.0;
    let dx = clip.prop_at(crate::model::Prop::X, app.playhead) / 100.0 * cr.w;
    let dy = clip.prop_at(crate::model::Prop::Y, app.playhead) / 100.0 * cr.h;
    let rot = clip.prop_at(crate::model::Prop::Rotation, app.playhead);
    let w = cr.w * scale;
    let h = cr.h * scale;
    Some((Rect::new(cr.cx() + dx - w * 0.5, cr.cy() + dy - h * 0.5, w, h), rot))
}

fn draw_selection(app: &mut App, cr: Rect) {
    let t = app.ui.theme.clone();
    let (box_r, rot) = match selection_box(app, cr) {
        Some(v) => v,
        None => {
            app.ui.c.round_rect_stroke(cr, 2.0, 1.0, t.border);
            return;
        }
    };
    let rad = rot.to_radians();
    let (sin, cos) = rad.sin_cos();
    let cx = box_r.cx();
    let cy = box_r.cy();
    let corners = |r: Rect| -> [(f32, f32); 4] {
        let pts = [
            (r.x - r.cx(), r.y - r.cy()),
            (r.right() - r.cx(), r.y - r.cy()),
            (r.right() - r.cx(), r.bottom() - r.cy()),
            (r.x - r.cx(), r.bottom() - r.cy()),
        ];
        let mut out = [(0.0, 0.0); 4];
        for (i, p) in pts.iter().enumerate() {
            out[i] = (cx + p.0 * cos - p.1 * sin, cy + p.0 * sin + p.1 * cos);
        }
        out
    };
    let pts = corners(box_r);
    let accent = t.accent;
    for i in 0..4 {
        let a = pts[i];
        let b = pts[(i + 1) % 4];
        app.ui.c.line(a.0, a.1, b.0, b.1, 1.4, accent);
    }
    // handles
    for p in pts.iter() {
        app.ui.c.round_rect(Rect::new(p.0 - 4.0, p.1 - 4.0, 8.0, 8.0), 1.5, Color::hex(0x0B0E12));
        app.ui.c.round_rect_stroke(Rect::new(p.0 - 4.0, p.1 - 4.0, 8.0, 8.0), 1.5, 1.4, accent);
    }
    // rotate handle
    let top_mid = ((pts[0].0 + pts[1].0) * 0.5, (pts[0].1 + pts[1].1) * 0.5);
    let knob = (top_mid.0, top_mid.1 - 26.0);
    app.ui.c.line(top_mid.0, top_mid.1, knob.0, knob.1, 1.2, accent.fade(0.8));
    app.ui.c.circle(knob.0, knob.1, 5.0, Color::hex(0x0B0E12));
    app.ui.c.circle_stroke(knob.0, knob.1, 5.0, 1.4, accent);
    app.ui.c.circle(knob.0, knob.1, 1.6, accent);

    // interactive manipulation (only when the mouse is over the canvas)
    let m = app.ui.input.mouse;
    let inside_canvas = cr.contains(m.0, m.1);
    // hit test handles first
    let mut hit_handle: Option<(u8, (f32, f32))> = None;
    for (i, p) in pts.iter().enumerate() {
        if (m.0 - p.0).abs() < 10.0 && (m.1 - p.1).abs() < 10.0 {
            hit_handle = Some((i as u8, *p));
        }
    }
    if (m.0 - knob.0).abs() < 10.0 && (m.1 - knob.1).abs() < 10.0 {
        hit_handle = Some((9, knob));
    }
    let move_id = "canvas-move";
    let hit_body = app.ui.hit(move_id, box_r.inset(-2.0), "");
    if hit_handle.is_none() && hit_body.hovered && inside_canvas {
        app.ui.set_cursor(0);
    }
    for i in 0..4 {
        if (m.0 - pts[i].0).abs() < 10.0 && (m.1 - pts[i].1).abs() < 10.0 && inside_canvas {
            app.ui.set_cursor(1);
        }
    }
    if hit_handle.map(|(k, _)| k == 9).unwrap_or(false) && inside_canvas {
        app.ui.set_cursor(2);
    }

    let playhead = app.playhead;
    if app.ui.input.left_pressed && inside_canvas && (hit_body.hovered || hit_handle.is_some()) {
        // remember start state on the drag struct
        app.ui.st.drag = crate::ui::Drag {
            active: true,
            id: format!("canvas-{:?}", hit_handle.map(|h| h.0)),
            start_mouse: m,
            mouse: m,
            start_value: 0.0,
            extra: rot,
            mode: hit_handle.map(|h| h.0).unwrap_or(8),
        };
        app.ui.st.active = app.ui.st.drag.id.clone();
        app.ui.st.edit_began = true;
    }
    let dragging = app.ui.input.left_down && app.ui.st.active.starts_with("canvas-");
    if dragging {
        let mode = app.ui.st.drag.mode;
        let start = app.ui.st.drag.start_mouse;
        let dx = (m.0 - start.0) / cr.w * 100.0;
        let dy = (m.1 - start.1) / cr.h * 100.0;
        let snap_on = app.timeline.snap;
        if let Some(clip) = app.selected_clip_mut() {
            match mode {
                8 => {
                    let orig_x = clip.transform.x;
                    let orig_y = clip.transform.y;
                    let mut nx = orig_x + dx;
                    let mut ny = orig_y + dy;
                    // snap to centre guides
                    if nx.abs() < 1.6 {
                        nx = 0.0;
                    }
                    if ny.abs() < 1.6 {
                        ny = 0.0;
                    }
                    clip.transform.x = nx;
                    clip.transform.y = ny;
                }
                9 => {
                    let cx2 = box_r.cx();
                    let cy2 = box_r.cy();
                    let a0 = (start.1 - cy2).atan2(start.0 - cx2);
                    let a1 = (m.1 - cy2).atan2(m.0 - cx2);
                    let mut deg = clip.transform.rotation + (a1 - a0).to_degrees();
                    if snap_on {
                        deg = (deg / 15.0).round() * 15.0;
                    }
                    clip.transform.rotation = deg;
                }
                corner => {
                    let cx2 = box_r.cx();
                    let cy2 = box_r.cy();
                    let d0 = ((start.0 - cx2).powi(2) + (start.1 - cy2).powi(2)).sqrt().max(1.0);
                    let d1 = ((m.0 - cx2).powi(2) + (m.1 - cy2).powi(2)).sqrt().max(1.0);
                    let mut s = clip.transform.scale * (d1 / d0);
                    let _ = corner;
                    if snap_on {
                        s = (s / 5.0).round() * 5.0;
                    }
                    clip.transform.scale = s.clamp(5.0, 400.0);
                }
            }
        }
        app.dirty = true;
    }
    // alignment guides while dragging near centre
    if dragging {
        if let Some((b, _)) = selection_box(app, cr) {
            let gx = b.cx() - cr.cx();
            let gy = b.cy() - cr.cy();
            if gx.abs() < 2.0 {
                app.ui.c.fill_rect(Rect::new(cr.cx(), cr.y, 1.0, cr.h), t.warning.fade(0.6));
            }
            if gy.abs() < 2.0 {
                app.ui.c.fill_rect(Rect::new(cr.x, cr.cy(), cr.w, 1.0), t.warning.fade(0.6));
            }
        }
    }
    let _ = playhead;
}

fn draw_transport(app: &mut App, r: Rect) {
    let t = app.ui.theme.clone();
    let cur = app.playhead;
    let total = app.project.duration();
    let fps = app.project.fps;
    let tc = crate::util::timecode(cur, fps);
    let tc_total = crate::util::timecode(total, fps);
    // timecode block
    app.ui.c.set_clip(r);
    app.ui.mono(r.x + 16.0, r.cy() + 4.5, fs::MONO + 1.0, t.text, &tc);
    let wcur = app.ui.measure_font(2, fs::MONO + 1.0, &tc);
    app.ui.mono(r.x + 16.0 + wcur + 4.0, r.cy() + 4.5, fs::SMALL, t.text_mute, &format!("/ {}", tc_total));
    app.ui.c.reset_clip();

    // centre transport
    let cx = r.cx();
    let cy = r.cy();
    let btn = |i: i32| cx + i as f32 * 34.0;
    if app.ui.icon_button("tp-start", Rect::new(btn(-3) - 14.0, cy - 14.0, 28.0, 28.0), "skip_start", "Go to start (Home)", false) {
        app.set_playhead(0.0);
    }
    if app.ui.icon_button("tp-prev", Rect::new(btn(-2) - 14.0, cy - 14.0, 28.0, 28.0), "prev_frame", "Previous frame (←)", false) {
        app.playing = false;
        app.step_frame(-1);
    }
    // play button
    let pr = Rect::new(btn(-1) - 17.0, cy - 17.0, 34.0, 34.0);
    let hit = app.ui.hit("tp-play", pr, if app.playing { "Pause (Space)" } else { "Play (Space)" });
    app.ui.c.circle(pr.cx(), pr.cy(), 16.0, if hit.hovered { t.accent } else { t.accent_deep });
    app.ui.icon(
        if app.playing { "pause" } else { "play" },
        Rect::new(pr.cx() - 7.0, pr.cy() - 7.0, 14.0, 14.0),
        Color::hex(0x08131C),
    );
    if hit.clicked {
        app.toggle_play();
    }
    if app.ui.icon_button("tp-next", Rect::new(btn(0) + 6.0, cy - 14.0, 28.0, 28.0), "next_frame", "Next frame (→)", false) {
        app.playing = false;
        app.step_frame(1);
    }
    if app.ui.icon_button("tp-end", Rect::new(btn(1) + 6.0, cy - 14.0, 28.0, 28.0), "skip_end", "Go to end (End)", false) {
        app.set_playhead(total);
    }

    // right side: zoom controls
    let mut rx = r.right() - 14.0;
    let fitr = Rect::new(rx - 28.0, cy - 14.0, 28.0, 28.0);
    if app.ui.icon_button("pv-fit", fitr, "fit", "Fit to window (F)", app.preview.fit) {
        app.preview.fit = true;
    }
    rx -= 30.0;
    let zoomin = Rect::new(rx - 26.0, cy - 14.0, 26.0, 28.0);
    if app.ui.icon_button("pv-zoomin", zoomin, "zoom_in", "Zoom in", false) {
        app.preview.fit = false;
        app.preview.zoom = (app.preview.zoom * 1.25).min(4.0);
    }
    let pct = format!("{:.0}%", app.preview.zoom * 100.0);
    app.ui.text_right(zoomin.x - 6.0, cy, fs::TINY, t.text_dim, &pct);
    let pw = app.ui.measure(fs::TINY, &pct);
    rx = zoomin.x - 10.0 - pw;
    let zoomout = Rect::new(rx - 26.0, cy - 14.0, 26.0, 28.0);
    if app.ui.icon_button("pv-zoomout", zoomout, "zoom_out", "Zoom out", false) {
        app.preview.fit = false;
        app.preview.zoom = (app.preview.zoom / 1.25).max(0.1);
    }

    // progress line across the very bottom
    let frac = (cur / total.max(0.001)) as f32;
    app.ui.c.fill_rect(Rect::new(r.x, r.bottom() - 2.0, r.w, 2.0), Color::hex(0x1E222A));
    app.ui.c.fill_rect(Rect::new(r.x, r.bottom() - 2.0, r.w * frac.clamp(0.0, 1.0), 2.0), t.accent_deep);
}

impl crate::app::PreviewState {
    pub fn quality_scale(&self) -> f32 {
        match self.quality {
            0 => 1.0,
            1 => 0.62,
            _ => 0.38,
        }
    }
}
