//! Timeline: ruler, tracks, clips, trimming, snapping, keyframes.

use crate::app::{App, ClipDrag};
use crate::model::*;
use crate::render::canvas::{Color, Rect};
use crate::ui::theme::{font as fs, size};
use crate::ui::MenuItem;

pub fn draw(app: &mut App, r: Rect) {
    let t = app.ui.theme.clone();
    app.ui.c.fill_rect(r, Color::hex(0x15181D));
    app.ui.c.fill_rect(Rect::new(r.x, r.y, r.w, 1.0), t.border);
    let toolbar = Rect::new(r.x, r.y + 1.0, r.w, size::TIMELINE_TOOLBAR);
    draw_toolbar(app, toolbar);
    let ruler = Rect::new(r.x + size::TRACK_HEADER, toolbar.bottom(), r.w - size::TRACK_HEADER, size::RULER);
    let rest = Rect::new(r.x, ruler.bottom(), r.w, r.bottom() - ruler.bottom());
    let headers = Rect::new(rest.x, rest.y, size::TRACK_HEADER, rest.h);
    let lanes = Rect::new(rest.x + size::TRACK_HEADER, rest.y, rest.w - size::TRACK_HEADER, rest.h);

    // background of header column
    app.ui.c.fill_rect(Rect::new(r.x, ruler.y, size::TRACK_HEADER, r.bottom() - ruler.y), Color::hex(0x181C22));

    draw_ruler(app, ruler);
    scroll_lanes(app, lanes);
    draw_tracks(app, headers, lanes, ruler);
    if app.project.total_clips() == 0 {
        draw_empty_hint(app, lanes, headers);
    }
    draw_playhead(app, ruler, lanes);
    draw_drop_preview(app, lanes);
}

fn draw_toolbar(app: &mut App, r: Rect) {
    let t = app.ui.theme.clone();
    app.ui.c.fill_rect(r, Color::hex(0x1A1E25));
    app.ui.c.fill_rect(Rect::new(r.x, r.bottom() - 1.0, r.w, 1.0), t.border_soft);
    let cy = r.cy();
    let mut x = r.x + 8.0;
    let has_sel = app.selected.is_some();
    let tools: [(&str, &str, &str, bool); 8] = [
        ("split", "Split at playhead (S)", "tl-split", has_sel),
        ("ripple", "Ripple delete (Shift+Del)", "tl-ripple", has_sel),
        ("trash", "Delete clip (Del)", "tl-delete", has_sel),
        ("copy", "Duplicate clip (Ctrl+D)", "tl-dup", has_sel),
        ("freeze", "Freeze frame", "tl-freeze", has_sel),
        ("reverse", "Reverse clip", "tl-reverse", has_sel),
        ("rotate", "Rotate 90°", "tl-rotate", has_sel),
        ("flip_h", "Mirror horizontally", "tl-mirror", has_sel),
    ];
    for (icon, tip, id, enabled) in tools {
        let br = Rect::new(x, cy - 13.0, 26.0, 26.0);
        if app.ui.icon_button_state(id, br, icon, tip, false, enabled) {
            match id {
                "tl-split" => app.split_at_playhead(),
                "tl-ripple" => app.ripple_delete(),
                "tl-delete" => app.delete_selected(),
                "tl-dup" => app.duplicate_selected(),
                "tl-freeze" => app.freeze_frame(),
                "tl-reverse" => app.reverse_clip(),
                "tl-rotate" => app.rotate_clip(),
                _ => app.mirror_clip(),
            }
        }
        x += 28.0;
    }
    app.ui.c.fill_rect(Rect::new(x + 3.0, cy - 12.0, 1.0, 24.0), t.border);
    x += 12.0;
    // markers + keyframe toggles
    if app.ui.icon_button("tl-marker", Rect::new(x, cy - 13.0, 26.0, 26.0), "marker", "Add marker (M)", false) {
        app.add_marker();
    }
    x += 28.0;
    if app.ui.icon_button("tl-kf", Rect::new(x, cy - 13.0, 26.0, 26.0), "diamond", "Toggle keyframe (K)", false) {
        let p = app.insp.keyframe_prop;
        app.toggle_keyframe(p);
    }
    x += 34.0;
    // add track / add text
    let add = Rect::new(x, cy - 13.0, 92.0, 26.0);
    if app.ui.button_icon("tl-addtrack", add, "plus", "Add track", 0, "Add a new track", true) {
        app.ui.open_menu(
            "dd-addtrack",
            add.x,
            add.bottom() + 4.0,
            190.0,
            vec![
                MenuItem::new("Video track").icon("film").act("addtrack:video"),
                MenuItem::new("Audio track").icon("music").act("addtrack:audio"),
                MenuItem::new("Text track").icon("text").act("addtrack:text"),
                MenuItem::new("Caption track").icon("captions").act("addtrack:caption"),
            ],
        );
    }
    x += 98.0;
    let addtext = Rect::new(x, cy - 13.0, 88.0, 26.0);
    if app.ui.button_icon("tl-addtext", addtext, "text", "Add text", 0, "Insert a text layer at the playhead", true) {
        let at = app.playhead;
        app.add_text_clip(0, at);
    }

    // right side: snap + zoom
    let mut rx = r.right() - 8.0;
    let fit = Rect::new(rx - 26.0, cy - 13.0, 26.0, 26.0);
    if app.ui.icon_button("tl-fit", fit, "fit", "Fit timeline to project", false) {
        let lane_w = r.w - size::TRACK_HEADER;
        app.zoom_fit(lane_w);
    }
    rx -= 30.0;
    let zin = Rect::new(rx - 26.0, cy - 13.0, 26.0, 26.0);
    if app.ui.icon_button("tl-zoomin", zin, "zoom_in", "Zoom in (+)", false) {
        let center = app.playhead;
        app.zoom_in();
        app.timeline.scroll_x = ((center * app.timeline.zoom as f64) - (r.w as f64 * 0.5)) as f32;
        app.timeline.scroll_x = app.timeline.scroll_x.max(0.0);
    }
    rx -= 30.0;
    let zout = Rect::new(rx - 26.0, cy - 13.0, 26.0, 26.0);
    if app.ui.icon_button("tl-zoomout", zout, "zoom_out", "Zoom out (-)", false) {
        app.zoom_out();
    }
    rx -= 34.0;
    if app.ui.icon_button("tl-snap", Rect::new(rx - 26.0, cy - 13.0, 26.0, 26.0), "magnet", "Snapping (N)", app.timeline.snap) {
        app.timeline.snap = !app.timeline.snap;
        app.settings.snap = app.timeline.snap;
        app.settings.save();
    }
    rx -= 34.0;
    if app.ui.icon_button("tl-kfshow", Rect::new(rx - 26.0, cy - 13.0, 26.0, 26.0), "diamond", "Show keyframes on clips", app.timeline.show_keyframes) {
        app.timeline.show_keyframes = !app.timeline.show_keyframes;
    }
    rx -= 52.0;
    let sel_count = if app.selected.is_some() { 1 } else { 0 };
    let info = format!("{} clip{} selected · {} total", sel_count, if sel_count == 1 { "" } else { "s" }, app.project.total_clips());
    app.ui.text_right(rx, cy, fs::TINY, t.text_mute, &info);
}

fn time_to_x(app: &App, lane: Rect, t: f64) -> f32 {
    lane.x + (t * app.timeline.zoom as f64) as f32 - app.timeline.scroll_x
}

fn x_to_time(app: &App, lane: Rect, x: f32) -> f64 {
    ((x - lane.x + app.timeline.scroll_x) / app.timeline.zoom).max(0.0) as f64
}

fn draw_ruler(app: &mut App, r: Rect) {
    let t = app.ui.theme.clone();
    app.ui.c.fill_rect(r, Color::hex(0x1B1F26));
    app.ui.c.fill_rect(Rect::new(r.x, r.bottom() - 1.0, r.w, 1.0), t.border);
    // ruler background click / scrub
    let scrub_hit = app.ui.hit("ruler-scrub", r, "Drag to scrub");
    if scrub_hit.pressed {
        app.playing = false;
        let t0 = x_to_time(app, r, app.ui.input.mouse.0);
        app.set_playhead(t0);
    }
    if scrub_hit.down && app.ui.input.left_down {
        let t0 = x_to_time(app, r, app.ui.input.mouse.0);
        app.set_playhead(t0);
    }
    // ticks
    let zoom = app.timeline.zoom as f64;
    let candidates = [0.1f64, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0];
    let mut step = 60.0f64;
    for c in candidates {
        if c * zoom >= 68.0 {
            step = c;
            break;
        }
    }
    let start_t = (app.timeline.scroll_x as f64 / zoom).floor() * step;
    let mut tt = start_t;
    app.ui.c.set_clip(r);
    while tt < start_t + (r.w as f64 / zoom) + step {
        let x = time_to_x(app, r, tt);
        if x >= r.x - 40.0 && x <= r.right() {
            app.ui.c.fill_rect(Rect::new(x, r.bottom() - 8.0, 1.0, 8.0), t.text_mute.fade(0.6));
            let label = crate::util::timecode(tt, app.project.fps);
            app.ui.text(x + 4.0, r.y + 13.0, fs::TINY, t.text_mute, &label);
        }
        tt += step;
    }
    // sub ticks
    let sub = step / 4.0;
    let mut st = start_t;
    while st < start_t + (r.w as f64 / zoom) + step {
        let x = time_to_x(app, r, st);
        if x >= r.x && x <= r.right() {
            app.ui.c.fill_rect(Rect::new(x, r.bottom() - 4.0, 1.0, 4.0), t.text_mute.fade(0.3));
        }
        st += sub;
    }
    // markers
    let markers = app.project.markers.clone();
    for m in markers {
        let x = time_to_x(app, r, m);
        if x < r.x || x > r.right() {
            continue;
        }
        let hit = app.ui.hit(&format!("marker-{}", (m * 100.0) as i32), Rect::new(x - 6.0, r.y, 12.0, r.h), "Marker · click to jump");
        let col = if hit.hovered { t.accent } else { t.warning };
        app.ui.icon("marker", Rect::new(x - 5.0, r.y + 1.0, 11.0, 11.0), col);
        if hit.clicked {
            app.set_playhead(m);
        }
    }
    app.ui.c.reset_clip();
}

fn draw_tracks(app: &mut App, headers: Rect, lanes: Rect, ruler: Rect) {
    let t = app.ui.theme.clone();
    app.ui.c.set_clip(Rect::new(lanes.x, lanes.y, lanes.w, lanes.h + ruler.h));
    // lane background
    let y = lanes.y - app.timeline.track_scroll;
    // horizontal grid lines aligned with ruler
    let zoom = app.timeline.zoom as f64;
    let mut step = 60.0f64;
    for c in [0.5f64, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0] {
        if c * zoom >= 68.0 {
            step = c;
            break;
        }
    }
    let start_t = (app.timeline.scroll_x as f64 / zoom).floor() * step;
    let mut tt = start_t;
    while tt < start_t + (lanes.w as f64 / zoom) + step * 2.0 {
        let x = time_to_x(app, lanes, tt);
        if x >= lanes.x && x <= lanes.right() {
            app.ui.c.fill_rect(Rect::new(x, lanes.y, 1.0, lanes.h), Color::hex(0x1B1F26));
        }
        tt += step;
    }

    // track backgrounds
    let mut yy = y;
    for (i, track) in app.project.tracks.iter().enumerate() {
        let h = track.height;
        let lane_r = Rect::new(lanes.x, yy, lanes.w, h);
        if lane_r.bottom() > lanes.y && lane_r.y < lanes.bottom() {
            let bg = if i % 2 == 0 { t.track_lane } else { t.track_lane_alt };
            app.ui.c.fill_rect(lane_r, bg);
            app.ui.c.fill_rect(Rect::new(lane_r.x, lane_r.bottom() - 1.0, lane_r.w, 1.0), Color::hex(0x11141A));
        }
        yy += h + 2.0;
    }
    app.ui.c.reset_clip();

    // clip drawing
    let mut y2 = lanes.y - app.timeline.track_scroll;
    let mut scroll = app.timeline.track_scroll;
    let total_h: f32 = app.project.tracks.iter().map(|t| t.height + 2.0).sum();
    let mut tmp_scroll = scroll;
    let over_headers = app.ui.input.mouse.0 < lanes.x;
    if over_headers {
        tmp_scroll -= app.ui.input.scroll * 40.0;
    }
    let max_scroll = (total_h - lanes.h).max(0.0);
    app.timeline.track_scroll = tmp_scroll.clamp(0.0, max_scroll);
    scroll = app.timeline.track_scroll;
    let _ = scroll;

    for ti in 0..app.project.tracks.len() {
        let h = app.project.tracks[ti].height;
        let lane_r = Rect::new(lanes.x - size::TRACK_HEADER, y2, lanes.w + size::TRACK_HEADER, h);
        let header_r = Rect::new(headers.x, y2, headers.w, h);
        if lane_r.bottom() > lanes.y - 4.0 && lane_r.y < lanes.bottom() + 4.0 {
            draw_track_header(app, header_r, ti);
            draw_lane_clips(app, Rect::new(lanes.x, y2, lanes.w, h), ti);
        }
        y2 += h + 2.0;
    }
    app.timeline.track_scroll = app.timeline.track_scroll.clamp(0.0, max_scroll);
    // vertical scrollbar
    if max_scroll > 1.0 {
        let bar_h = (lanes.h * lanes.h / total_h).max(24.0);
        let by = lanes.y + (lanes.h - bar_h) * (app.timeline.track_scroll / max_scroll);
        app.ui.c.round_rect(Rect::new(lanes.right() - 4.0, by, 3.0, bar_h), 1.5, t.hover.lighten(0.08));
    }
    // drop hint
    if app.timeline.dragging_asset.is_some() && lanes.contains(app.ui.input.mouse.0, app.ui.input.mouse.1) {
        app.ui.c.round_rect_stroke(lanes.inset(2.0), 4.0, 1.5, t.accent.fade(0.5));
    }
}

fn draw_track_header(app: &mut App, r: Rect, ti: usize) {
    let t = app.ui.theme.clone();
    let track = app.project.tracks[ti].clone();
    let selected = app.selected_track == ti;
    let bg = if selected { Color::hex(0x232830) } else { Color::hex(0x181C22) };
    app.ui.c.fill_rect(r, bg);
    app.ui.c.fill_rect(Rect::new(r.right() - 1.0, r.y, 1.0, r.h), t.border_soft);
    app.ui.c.fill_rect(Rect::new(r.x, r.bottom() - 1.0, r.w, 1.0), Color::hex(0x11141A));
    if selected {
        app.ui.c.fill_rect(Rect::new(r.x, r.y, 2.5, r.h), t.accent);
    }
    // kind chip
    let icon = match track.kind {
        TrackKind::Video => "film",
        TrackKind::Audio => "wave",
        TrackKind::Text => "text",
        TrackKind::Caption => "captions",
    };
    let chip = Rect::new(r.x + 10.0, r.y + 8.0, 18.0, 18.0);
    app.ui.icon(icon, chip, if track.hidden || track.muted { t.text_mute } else { t.text_dim });
    let name = track.name.clone();
    if app.timeline.renaming_track == Some(ti) {
        let mut nm = name.clone();
        let ir = Rect::new(r.x + 32.0, r.y + 6.0, r.w - 80.0, 20.0);
        if app.ui.text_input("track-rename", ir, &mut nm, "") {
            app.project.tracks[ti].name = nm;
        }
        if app.ui.input.pressed(crate::ui::KeyCode::Enter) {
            app.timeline.renaming_track = None;
        }
    } else {
        let (shown, _) = app.ui.te.measure_elided(0, fs::SMALL, &name, r.w - 96.0);
        let hit = app.ui.hit(&format!("track-name-{}", ti), Rect::new(r.x + 32.0, r.y + 6.0, r.w - 80.0, 20.0), "Double-click to rename");
        app.ui.text_left_center(r.x + 32.0, r.y + 16.0, fs::SMALL, if selected { t.text } else { t.text_dim }, &shown);
        if hit.clicked {
            app.selected_track = ti;
        }
        if hit.double {
            app.timeline.renaming_track = Some(ti);
            app.ui.st.focus = "track-rename".into();
            app.ui.st.edit_buf = name.clone();
        }
        if hit.hovered {
            app.ui.set_cursor(0);
        }
    }
    let count = track.clips.len();
    if r.h >= 44.0 {
        app.ui.text_left_center(
            r.x + 32.0,
            r.bottom() - 10.0,
            fs::TINY,
            t.text_mute,
            &format!("{} · {}", track.kind.label(), count),
        );
    }

    // controls
    let mut bx = r.right() - 10.0;
    let lock = Rect::new(bx - 20.0, r.y + 7.0, 20.0, 20.0);
    if app.ui.icon_button(&format!("track-lock-{}", ti), lock, if track.locked { "lock" } else { "unlock" }, "Lock track", track.locked) {
        app.project.tracks[ti].locked = !track.locked;
    }
    bx -= 22.0;
    match track.kind {
        TrackKind::Audio => {
            let mute = Rect::new(bx - 20.0, r.y + 7.0, 20.0, 20.0);
            if app.ui.icon_button(&format!("track-mute-{}", ti), mute, if track.muted { "volume_off" } else { "volume" }, "Mute track", track.muted) {
                app.project.tracks[ti].muted = !track.muted;
            }
            bx -= 22.0;
            let mut vol = track.volume / 100.0;
            let vr = Rect::new(r.x + 10.0, r.y + 42.0, r.w - 60.0, 4.0);
            if r.h > 56.0 {
                let hit = app.ui.hit(&format!("track-vol-{}", ti), vr.inset(-6.0), "Track volume");
                app.ui.c.round_rect(vr, 2.0, Color::hex(0x2A2F38));
                app.ui.c.round_rect(Rect::new(vr.x, vr.y, vr.w * vol, vr.h), 2.0, t.ok.fade(0.8));
                app.ui.c.circle(vr.x + vr.w * vol, vr.cy(), 4.0, t.ok);
                if hit.down && app.ui.input.left_down {
                    let rel = ((app.ui.input.mouse.0 - vr.x) / vr.w).clamp(0.0, 1.5);
                    vol = rel;
                    app.project.tracks[ti].volume = vol * 100.0;
                }
            }
        }
        _ => {
            let hide = Rect::new(bx - 20.0, r.y + 7.0, 20.0, 20.0);
            if app.ui.icon_button(&format!("track-hide-{}", ti), hide, if track.hidden { "eye_off" } else { "eye" }, "Hide track", track.hidden) {
                app.project.tracks[ti].hidden = !track.hidden;
            }
            bx -= 22.0;
        }
    }
    let more = Rect::new(bx - 20.0, r.y + 7.0, 20.0, 20.0);
    if app.ui.icon_button(&format!("track-more-{}", ti), more, "more", "Track options", false) {
        let mut items = vec![
            MenuItem::new("Rename track").act(&format!("trackrename:{}", ti)),
            MenuItem::new("Add video track").act("addtrack:video"),
            MenuItem::new("Add audio track").act("addtrack:audio"),
            MenuItem::sep(),
            MenuItem::new("Move up").act(&format!("trackup:{}", ti)),
            MenuItem::new("Move down").act(&format!("trackdown:{}", ti)),
            MenuItem::sep(),
        ];
        items.push(MenuItem::new("Delete track").act(&format!("trackdel:{}", ti)).danger());
        app.ui.open_menu(&format!("dd-track-{}", ti), more.x - 120.0, more.bottom() + 4.0, 190.0, items);
    }
    let _ = r;
}

fn draw_lane_clips(app: &mut App, lane: Rect, ti: usize) {
    let track = app.project.tracks[ti].clone();
    app.ui.c.set_clip(Rect::new(lane.x, lane.y - 2.0, lane.w, lane.h + 4.0));

    // empty-lane scrubbing
    let lane_id = format!("lane-{}", ti);
    let lane_hit = app.ui.hit(&lane_id, lane, "");
    if lane_hit.pressed && !track.locked {
        // clicking empty space clears selection, clicking again scrubs
        let hit_clip = track.clips.iter().any(|c| {
            let x0 = time_to_x(app, lane, c.start);
            let x1 = time_to_x(app, lane, c.end());
            app.ui.input.mouse.0 >= x0 && app.ui.input.mouse.0 <= x1
        });
        if !hit_clip {
            app.playing = false;
            app.selected_track = ti;
            let t0 = x_to_time(app, lane, app.ui.input.mouse.0);
            if app.selected.is_some() {
                app.select(None);
            } else {
                app.set_playhead(t0);
            }
        }
    }

    for ci in 0..app.project.tracks[ti].clips.len() {
        let clip = app.project.tracks[ti].clips[ci].clone();
        let x0 = time_to_x(app, lane, clip.start);
        let x1 = time_to_x(app, lane, clip.end());
        let w = (x1 - x0).max(6.0);
        if x1 < lane.x - 20.0 || x0 > lane.right() + 20.0 {
            continue;
        }
        let lane_y = lane.y + 3.0;
        let h = track.height - 6.0;
        let clip_r = Rect::new(x0, lane_y, w, h);
        draw_clip(app, clip_r, ti, ci, &clip, lane);
    }
    app.ui.c.reset_clip();
}

fn clip_color(clip: &Clip) -> (Color, Color) {
    match clip.kind {
        ClipKind::Audio => (Color::hex(0x1E5B4A), Color::hex(0x2B8467)),
        ClipKind::Text | ClipKind::Caption => (Color::hex(0x3A2B54), Color::hex(0x5B3F86)),
        ClipKind::Adjustment => (Color::hex(0x5A2C38), Color::hex(0x8A4256)),
        _ => (Color::hex(0x24405F), Color::hex(0x34617F)),
    }
}

fn draw_clip(app: &mut App, r: Rect, ti: usize, ci: usize, clip: &Clip, lane: Rect) {
    let t = app.ui.theme.clone();
    let id = clip.id;
    let selected = app.selected == Some(id);
    let hovered = app.ui.input.mouse.0 >= r.x && app.ui.input.mouse.0 <= r.right()
        && app.ui.input.mouse.1 >= r.y && app.ui.input.mouse.1 <= r.bottom()
        && !app.ui.st.modal_hover;
    let (c0, c1) = clip_color(clip);
    let radius = 4.0;
    // body
    app.ui.c.round_rect(r, radius, c0);
    app.ui.c.vgradient(
        Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, (r.h * 0.5 - 1.0).max(0.0)),
        c1.fade(0.55),
        Color::new(0, 0, 0, 0),
    );
    // label strip
    let label_h = 16.0f32.min(r.h * 0.42);
    app.ui.c.round_rect(Rect::new(r.x, r.y, r.w, label_h), 3.0, c1.fade(0.85));
    app.ui.c.set_clip(r);
    let name = clip.name.clone();
    let (shown, _) = app.ui.te.measure_elided(1, fs::TINY, &name, r.w - 14.0);
    app.ui.bold(r.x + 6.0, r.y + label_h - 4.0, fs::TINY, Color::hex(0xEDF2F8), &shown);
    if clip.keyframe_count() > 0 {
        app.ui.icon("diamond", Rect::new(r.right() - 15.0, r.y + 2.0, 11.0, 11.0), Color::hex(0xFFE08A));
    }
    if clip.anim != AnimPreset::None || clip.kind == ClipKind::Adjustment {
        app.ui.icon("effects", Rect::new(r.right() - 30.0, r.y + 2.0, 11.0, 11.0), Color::hex(0xCFE8FF).fade(0.8));
    }
    // thumbnails / waveform
    let content = Rect::new(r.x + 1.0, r.y + label_h, r.w - 2.0, r.h - label_h - 1.0);
    if content.h > 8.0 {
        if clip.kind == ClipKind::Audio {
            draw_clip_waveform(app, content, clip);
        } else if clip.kind.is_text() {
            app.ui.c.set_clip(content);
            let txt = clip.text.content.replace('\n', " ");
            let (s, _) = app.ui.te.measure_elided(0, fs::TINY, &txt, content.w - 10.0);
            app.ui.text(content.x + 6.0, content.y + content.h * 0.5 + 4.0, fs::TINY, Color::hex(0xE4D9FF).fade(0.9), &s);
            app.ui.c.reset_clip();
        } else if let Some(aid) = clip.asset {
            let tile_w = 58.0;
            let n = (content.w / tile_w).ceil().max(1.0) as i32;
            let thumb_h = content.h;
            let thumb = app.thumb(aid, 64, (thumb_h.max(20.0) as usize).min(60));
            app.ui.c.set_clip(content);
            for i in 0..n.min(12) {
                let tr = Rect::new(content.x + i as f32 * tile_w, content.y, tile_w - 1.0, content.h);
                if tr.x > content.right() {
                    break;
                }
                match &thumb {
                    Some(im) => app.ui.c.blit_rgba(tr, &im.rgba, im.w, im.h),
                    None => app.ui.c.fill_rect(tr, Color::hex(0x1B2430)),
                }
            }
            app.ui.c.reset_clip();
            // subtle film strip separators
            let mut sx = content.x + tile_w;
            while sx < content.right() {
                app.ui.c.fill_rect(Rect::new(sx, content.y, 1.0, content.h), Color::new(0, 0, 0, 60));
                sx += tile_w;
            }
        }
    }
    // keyframes
    if app.timeline.show_keyframes && clip.keyframe_count() > 0 && r.w > 40.0 {
        let base_y = r.bottom() - 5.0;
        let props = animated_props(clip);
        for p in props.iter().take(4) {
            for k in clip.keyframes.iter().filter(|k| k.prop == *p) {
                let kx = r.x + (k.t / clip.dur.max(0.001)) as f32 * r.w;
                if kx > r.x - 2.0 && kx < r.right() + 2.0 {
                    app.ui.c.poly(
                        &[(kx, base_y - 3.5), (kx + 3.5, base_y), (kx, base_y + 3.5), (kx - 3.5, base_y)],
                        Color::hex(0xFFD479),
                    );
                }
            }
        }
    }
    // selection / hover outline
    if selected {
        app.ui.c.round_rect_stroke(r, radius, 1.6, t.accent);
        // trim handles
        app.ui.c.round_rect(Rect::new(r.x - 1.0, r.y + r.h * 0.25, 3.0, r.h * 0.5), 1.5, t.accent);
        app.ui.c.round_rect(Rect::new(r.right() - 2.0, r.y + r.h * 0.25, 3.0, r.h * 0.5), 1.5, t.accent);
    } else if hovered {
        app.ui.c.round_rect_stroke(r, radius, 1.0, Color::new(255, 255, 255, 40));
    }
    if closure_locked(app, ti) {
        app.ui.c.round_rect(r, radius, Color::new(0, 0, 0, 70));
    }

    // ---------------- interactions
    if !closure_locked(app, ti) {
        let trim_zone = 6.0f32.min(r.w * 0.25);
        let m = app.ui.input.mouse;
        let near_left = (m.0 - r.x).abs() < trim_zone && m.1 > r.y && m.1 < r.bottom();
        let near_right = (m.0 - r.right()).abs() < trim_zone && m.1 > r.y && m.1 < r.bottom();
        if near_left || near_right {
            app.ui.set_cursor(1);
        }
        let body_hit = app.ui.hit(&format!("clip-{}", id), r, "");
        if body_hit.hovered && !near_left && !near_right {
            app.ui.set_cursor(0);
        }
        // start drag
        if app.ui.input.left_pressed && body_hit.hovered {
            app.select(Some(id));
            app.selected_track = ti;
            let mouse_t = x_to_time(app, lane, m.0);
            let mode = if near_left {
                1
            } else if near_right {
                2
            } else {
                0
            };
            app.timeline.drag = Some(ClipDrag {
                clip: id,
                track: ti,
                mode,
                grab_t: mouse_t - clip.start,
                orig_start: clip.start,
                orig_dur: clip.dur,
                orig_src: clip.src_in,
                moved: false,
            });
            app.push_undo();
        }
        // handle drag
        if let Some(drag) = app.timeline.drag {
            if drag.clip == id && app.ui.input.left_down {
                let mouse_t = x_to_time(app, lane, m.0);
                let mut new_start = (mouse_t - drag.grab_t).max(0.0);
                let mut snap_target: Option<f64> = None;
                if app.timeline.snap {
                    for cand in snap_candidates(app, ti, id) {
                        if (new_start - cand).abs() < 0.12 {
                            new_start = cand;
                            snap_target = Some(cand);
                        }
                        let end = new_start + drag.orig_dur;
                        if (end - cand).abs() < 0.12 {
                            new_start = cand - drag.orig_dur;
                            snap_target = Some(cand);
                        }
                    }
                }
                match drag.mode {
                    0 => {
                        // move (possibly to another track)
                        let mut target_track = ti;
                        let mut y = lane.y;
                        for (k, tr) in app.project.tracks.iter().enumerate() {
                            let h = tr.height + 2.0;
                            if m.1 >= y && m.1 < y + h {
                                target_track = k;
                            }
                            y += h;
                        }
                        if target_track != ti {
                            let target_kind = app.project.tracks[target_track].kind;
                            if target_kind.accepts(clip.kind) && !app.project.tracks[target_track].locked {
                                let mut c = app.project.tracks[ti].clips.remove(ci);
                                c.start = new_start.max(0.0);
                                app.project.tracks[target_track].clips.push(c);
                                app.select(Some(id));
                                app.selected_track = target_track;
                                app.timeline.drag = Some(ClipDrag { track: target_track, ..drag });
                                return;
                            }
                        }
                        if let Some(c) = app.project.clips_mut(id) {
                            c.start = new_start.max(0.0);
                        }
                    }
                    1 => {
                        // trim left
                        let max_start = drag.orig_start + drag.orig_dur - 0.1;
                        let ns = new_start.clamp(0.0, max_start);
                        let delta = ns - drag.orig_start;
                        if let Some(c) = app.project.clips_mut(id) {
                            c.start = ns;
                            c.dur = (drag.orig_dur - delta).max(0.1);
                            c.src_in = (drag.orig_src + delta * c.speed as f64).max(0.0);
                        }
                    }
                    _ => {
                        // trim right
                        let ns = new_start + drag.orig_dur;
                        if let Some(c) = app.project.clips_mut(id) {
                            c.dur = (ns - c.start).max(0.1);
                        }
                    }
                }
                if let Some(cand) = snap_target {
                    let x = time_to_x(app, lane, cand);
                    app.ui.c.fill_rect(Rect::new(x, lane.y - 12.0, 1.0, lane.h + 12.0), t.warning.fade(0.75));
                }
                app.timeline.drag = app.timeline.drag.map(|mut d| {
                    d.moved = true;
                    d
                });
                app.dirty = true;
            }
            if app.ui.input.left_released {
                app.timeline.drag = None;
                app.project.sort_clips();
                app.invalidate_preview();
            }
        }
        // right click context menu
        if body_hit.hovered && app.ui.input.right_pressed {
            app.select(Some(id));
            let m = app.ui.input.mouse;
            let items = vec![
                MenuItem::new("Split at playhead").act("split").hint("S"),
                MenuItem::new("Duplicate").act("duplicate").hint("Ctrl+D"),
                MenuItem::new("Copy").act("copy").hint("Ctrl+C"),
                MenuItem::sep(),
                MenuItem::new("Freeze frame").act("freeze"),
                MenuItem::new("Reverse").act("reverse"),
                MenuItem::new("Rotate 90°").act("rotate"),
                MenuItem::new("Mirror").act("mirror"),
                MenuItem::sep(),
                MenuItem::new("Speed 2×").act("speed:2"),
                MenuItem::new("Speed 0.5×").act("speed:0.5"),
                MenuItem::sep(),
                MenuItem::new("Ripple delete").act("ripple").hint("Shift+Del"),
                MenuItem::new("Delete").act("delete").hint("Del").danger(),
            ];
            app.ui.open_menu("clip-ctx", m.0, m.1, 210.0, items);
        }
        if body_hit.double {
            let at = clip.start;
            app.set_playhead(at);
            app.select(Some(id));
        }
    }
}

fn closure_locked(app: &App, ti: usize) -> bool {
    app.project.tracks.get(ti).map(|t| t.locked).unwrap_or(false)
}

fn snap_candidates(app: &App, ti: usize, except: Id) -> Vec<f64> {
    let mut v = vec![0.0, app.playhead];
    v.extend(app.project.markers.iter().copied());
    for (k, tr) in app.project.tracks.iter().enumerate() {
        for c in &tr.clips {
            if c.id == except && k == ti {
                continue;
            }
            v.push(c.start);
            v.push(c.end());
        }
    }
    v
}

fn draw_clip_waveform(app: &mut App, r: Rect, clip: &Clip) {
    let t = app.ui.theme.clone();
    let peaks = clip
        .asset
        .and_then(|id| app.project.asset(id))
        .and_then(|a| a.audio.as_ref())
        .and_then(|a| a.peaks.clone())
        .unwrap_or_default();
    app.ui.c.fill_rect(r, Color::hex(0x1A4A3C).fade(0.5));
    if peaks.is_empty() {
        return;
    }
    let wa = Rect::new(r.x, r.y + 18.0, r.w, (r.h - 21.0).max(6.0));
    let mid = wa.cy();
    let n = peaks.len();
    let step = (r.w / n as f32).max(1.2);
    // window of the source actually used by this clip
    let total = clip
        .asset
        .and_then(|id| app.project.asset(id))
        .map(|a| a.duration.max(0.001))
        .unwrap_or(1.0);
    let f0 = (clip.src_in / total).clamp(0.0, 1.0);
    let f1 = ((clip.src_in + clip.dur) / total).clamp(0.0, 1.0);
    let a = (f0 * n as f64) as usize;
    let b = ((f1 * n as f64) as usize).max(a + 1).min(n);
    let span = (b - a).max(1);
    let amp = (wa.h * 0.5 - 1.0).max(3.0);
    app.ui.c.fill_rect(Rect::new(r.x + 1.0, mid, r.w - 2.0, 1.0), Color::hex(0x2E8F72).fade(0.7));
    let mut x = r.x + 1.0;
    let mut i = 0usize;
    while x < r.right() - 1.0 {
        let idx = (a + i * span / (((r.w / step) as usize).max(1))).min(n - 1);
        let pk = (peaks[idx] / 0.42).clamp(0.0, 1.0);
        let h = (pk * amp).max(0.7);
        app.ui.c.fill_rect(
            Rect::new(x, mid - h, step * 0.8 + 0.6, h * 2.0),
            Color::hex(0x7BEBBF).fade(0.9),
        );
        x += step;
        i += 1;
    }
    // fades
    if clip.audio.fade_in > 0.01 {
        let fw = (clip.audio.fade_in / clip.dur.max(0.01)) as f32 * r.w;
        app.ui.c.poly(
            &[(wa.x, wa.bottom()), (wa.x + fw, wa.y), (wa.x, wa.y)],
            Color::new(0, 0, 0, 60),
        );
    }
    if clip.audio.fade_out > 0.01 {
        let fw = (clip.audio.fade_out / clip.dur.max(0.01)) as f32 * r.w;
        app.ui.c.poly(
            &[(wa.right(), wa.bottom()), (wa.right() - fw, wa.y), (wa.right(), wa.y)],
            Color::new(0, 0, 0, 60),
        );
    }
    let _ = t;
}

fn draw_empty_hint(app: &mut App, lanes: Rect, headers: Rect) {
    let _ = headers;
    let t = app.ui.theme.clone();
    let msg = "Drag media here, or press Import in the media browser";
    let w = app.ui.measure(fs::SMALL, msg) + 28.0;
    let r = Rect::new(lanes.x + 24.0, lanes.y + 16.0, w, 28.0);
    app.ui.c.round_rect(r, 6.0, Color::hex(0x1B2028));
    app.ui.c.round_rect_stroke(r, 6.0, 1.0, t.border_soft);
    app.ui.c.set_clip(r);
    app.ui.text_left_center(r.x + 14.0, r.cy(), fs::SMALL, t.text_mute, msg);
    app.ui.c.reset_clip();
}

fn draw_playhead(app: &mut App, ruler: Rect, lanes: Rect) {
    let t = app.ui.theme.clone();
    let x = time_to_x(app, lanes, app.playhead);
    if x < lanes.x - 1.0 || x > lanes.right() {
        return;
    }
    let top = ruler.y;
    let bottom = lanes.bottom();
    app.ui.c.fill_rect(Rect::new(x - 0.5, top, 1.4, bottom - top), t.danger.fade(0.9));
    // head
    let head = Rect::new(x - 6.0, top + 1.0, 12.0, 11.0);
    app.ui.c.round_rect(head, 2.5, t.danger);
    app.ui.c.poly(
        &[(x - 5.0, head.bottom()), (x + 5.0, head.bottom()), (x, head.bottom() + 6.0)],
        t.danger,
    );
    // time bubble while scrubbing
    if app.ui.st.active == "ruler-scrub" || app.timeline.drag.is_some() {
        let label = crate::util::timecode(app.playhead, app.project.fps);
        let w = app.ui.measure(fs::TINY, &label) + 12.0;
        let bx = (x - w * 0.5).clamp(lanes.x, lanes.right() - w);
        app.ui.c.round_rect(Rect::new(bx, top + 16.0, w, 16.0), 3.0, Color::hex(0x2A2F3A));
        app.ui.text(bx + 6.0, top + 27.0, fs::TINY, t.text, &label);
    }
}

pub fn scroll_lanes(app: &mut App, lanes: Rect) {
    if lanes.contains(app.ui.input.mouse.0, app.ui.input.mouse.1) {
        let dur = app.project.duration().max(1.0) as f32;
        let max = (dur * app.timeline.zoom - lanes.w + 80.0).max(0.0);
        app.timeline.scroll_x = (app.timeline.scroll_x - app.ui.input.scroll * 60.0
            + app.ui.input.scroll_x * 60.0)
            .clamp(0.0, max);
    }
}

fn draw_drop_preview(app: &mut App, lanes: Rect) {
    if app.timeline.dragging_asset.is_none() {
        return;
    }
    let m = app.ui.input.mouse;
    if !lanes.contains(m.0, m.1) {
        return;
    }
    if !app.ui.input.left_down {
        // released inside the timeline -> insert
        let asset_id = app.timeline.dragging_asset.take().unwrap();
        let t0 = x_to_time(app, lanes, m.0);
        let mut ti = 0usize;
        let mut y = lanes.y - app.timeline.track_scroll;
        for (k, tr) in app.project.tracks.iter().enumerate() {
            if m.1 >= y && m.1 < y + tr.height + 2.0 {
                ti = k;
            }
            y += tr.height + 2.0;
        }
        let mut at = t0;
        if app.timeline.snap {
            for cand in [0.0, app.playhead].iter().chain(app.project.markers.iter()) {
                if (at - cand).abs() < 0.12 {
                    at = *cand;
                }
            }
        }
        app.insert_asset(asset_id, ti, at.max(0.0));
        app.invalidate_preview();
        return;
    }
    let t = app.ui.theme.clone();
    let asset_name = app
        .timeline
        .dragging_asset
        .and_then(|id| app.project.asset(id))
        .map(|a| a.name.clone())
        .unwrap_or_default();
    let x = m.0;
    let w = app.ui.measure(fs::TINY, &asset_name) + 20.0;
    app.ui.c.round_rect(Rect::new(x + 8.0, m.1 - 11.0, w, 22.0), 4.0, t.accent_deep.fade(0.95));
    app.ui.text(x + 16.0, m.1 + 4.0, fs::TINY, Color::hex(0x08131C), &asset_name);
    app.ui.c.fill_rect(Rect::new(x, lanes.y, 1.5, lanes.h), t.accent.fade(0.8));
}
