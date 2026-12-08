//! Offscreen rendering used for screenshots, documentation and CI checks.

use crate::app::{demo_project, App};
use crate::io::png;

pub fn screenshot(demo: bool, out: &str, w: i32, h: i32, scene: &str) {
    let mut app = if demo { App::new(true) } else { App::new(false) };
    app.ui.c.resize(w, h);
    app.ui.input.win_w = w as f32;
    app.ui.input.win_h = h as f32;
    app.settings.quiet = true;
    app.set_layout(0);
    match scene {
        "export" => {
            app.open_export();
            app.export.filename = "neon-drift-trailer".into();
        }
        "shortcuts" => app.show_shortcuts = true,
        "settings" => app.show_settings = true,
        "layout1" => app.set_layout(0),
        "layout2" => app.set_layout(1),
        "layout3" => app.set_layout(2),
        "layout4" => app.set_layout(3),
        "layout5" => app.set_layout(4),
        "layout6" => app.set_layout(5),
        "layout7" => app.set_layout(6),
        "layout8" => app.set_layout(7),
        "empty" => {
            app.project = crate::model::Project::new_empty();
            crate::app::seed_demo_assets(&mut app.project);
            app.selected = None;
            app.selected_track = 0;
            app.playhead = 0.0;
        }
        _ => {}
    }
    // select the second video clip and put the playhead over it for a lively frame
    if app.selected.is_none() {
        app.selected = app.project.tracks.iter().find(|t| t.kind == crate::model::TrackKind::Video).and_then(|t| t.clips.first().map(|c| c.id));
    }
    app.playhead = 3.2;
    app.time = 1.0;
    // two frames so tooltips/menus settle
    for _ in 0..2 {
        app.ui.c.clear(app.ui.theme.bg);
        app.ui.st.modal_hover = false;
        app.draw();
    }
    let _ = demo_project;
    match png::save_png(std::path::Path::new(out), app.ui.c.w as usize, app.ui.c.h as usize, &app.ui.c.px) {
        Ok(_) => println!("wrote {} ({}×{})", out, w, h),
        Err(e) => eprintln!("failed to write {}: {}", out, e),
    }
}

const ICON_NAMES: &[&str] = &[
    "align", "camera", "captions", "check", "chevron_down", "chevron_left", "chevron_right",
    "chevron_up", "close", "color", "copy", "crop", "diamond", "effects", "export", "eye",
    "eye_off", "film", "filters", "fit", "flip_h", "folder", "freeze", "fullscreen", "grid",
    "image", "import", "info", "key", "layers", "list", "lock", "magnet", "marker", "mic",
    "minus", "more", "music", "next_frame", "pause", "play", "plus", "prev_frame", "redo",
    "reverse", "ripple", "rotate", "save", "search", "settings", "sheet", "skip_end",
    "skip_start", "speed", "split", "star", "stickers", "stop", "templates", "text",
    "transitions", "trash", "undo", "unlock", "upload", "volume", "volume_off", "wave",
    "zoom_in", "zoom_out",
];

/// Developer aid: render every icon next to its name so the icon set can be
/// reviewed at a glance (`filmnoob --icons out.png`).
pub fn icon_sheet(out: &str) {
    use crate::render::canvas::{Color, Rect};
    use crate::ui::theme::Theme;
    let (cols, cw, ch) = (6i32, 170.0f32, 44.0f32);
    let rows = (ICON_NAMES.len() as i32 + cols - 1) / cols;
    let mut ui = crate::ui::Ui::new((cw * cols as f32) as i32, (ch * rows as f32) as i32 + 10, [76, 194, 255]);
    let t = Theme::default();
    ui.c.clear(Color::hex(0x181B21));
    for (i, name) in ICON_NAMES.iter().enumerate() {
        let cx = (i as i32 % cols) as f32 * cw;
        let cy = (i as i32 / cols) as f32 * ch;
        ui.icon(name, Rect::new(cx + 8.0, cy + 10.0, 24.0, 24.0), t.text);
        ui.text_left_center(cx + 40.0, cy + 22.0, 11.0, t.text_dim, name);
    }
    match crate::io::png::save_png(std::path::Path::new(out), ui.c.w as usize, ui.c.h as usize, &ui.c.px) {
        Ok(_) => println!("wrote {} ({}×{})", out, ui.c.w, ui.c.h),
        Err(e) => eprintln!("failed to write {}: {}", out, e),
    }
}

fn click_at(app: &mut App, x: f32, y: f32) {
    use crate::ui::Input;
    let mut down = Input::default();
    down.mouse = (x, y);
    down.left_pressed = true;
    down.left_down = true;
    down.dt = 0.016;
    down.time = app.ui.input.time + 0.5;
    app.ui.input = down;
    app.frame();
    let mut up = Input::default();
    up.mouse = (x, y);
    up.left_released = true;
    up.dt = 0.016;
    up.time = app.ui.input.time + 0.5;
    app.ui.input = up;
    app.frame();
}

/// End-to-end self test: editing operations, undo/redo, project round-trip and
/// a short real export. Run with `filmnoob --selftest`.
pub fn selftest() -> bool {
    use crate::io::png;
    let mut pass = 0;
    let mut fail = 0;
    let mut check = |name: &str, ok: bool| {
        if ok {
            pass += 1;
            println!("  ok   {}", name);
        } else {
            fail += 1;
            println!("  FAIL {}", name);
        }
    };
    let mut app = App::new(true);
    app.ui.c.resize(1600, 950);
    app.settings.quiet = true;

    let clips_before = app.project.total_clips();
    let track = app
        .project
        .tracks
        .iter()
        .position(|t| t.kind == crate::model::TrackKind::Video && !t.clips.is_empty())
        .unwrap_or(0);
    let clip = &app.project.tracks[track].clips[0];
    app.selected = Some(clip.id);
    app.selected_track = track;
    app.playhead = clip.start + clip.dur * 0.5;
    let start_dur = clip.dur;
    app.split_at_playhead();
    check(
        "split creates a second clip",
        app.project.total_clips() == clips_before + 1,
    );
    let split_ok = app.project.tracks[track].clips.iter().any(|c| (c.dur - start_dur * 0.5).abs() < 0.2);
    check("split halves the clip", split_ok);
    app.undo();
    check(
        "undo restores the clip count",
        app.project.total_clips() == clips_before,
    );
    app.redo();
    check(
        "redo re-applies the split",
        app.project.total_clips() == clips_before + 1,
    );
    app.undo();

    // property edit + keyframe
    app.selected = app.project.tracks[track].clips.first().map(|c| c.id);
    app.playhead = app.project.tracks[track].clips[0].start + 1.0;
    app.dispatch("kfprop:scale");
    app.toggle_keyframe(crate::model::Prop::Scale);
    let has_kf = app
        .selected_clip()
        .map(|c| c.has_keyframes(crate::model::Prop::Scale))
        .unwrap_or(false);
    check("keyframe is stored on the clip", has_kf);
    app.dispatch("zoom:in");
    app.undo();
    check("undo after a keyframe keeps project valid", app.project.total_clips() > 0);

    // hit testing: a click must select the clip under the cursor, and the
    // selected track must never jump upwards while sweeping down the lanes.
    app.selected = None;
    let mut last_track = 0usize;
    let mut sweep_ok = true;
    let mut hits = 0;
    for y in (700..940).step_by(4) {
        click_at(&mut app, 500.0, y as f32);
        if let Some(id) = app.selected {
            if let Some(tr) = app.project.track_of_clip(id) {
                if tr > last_track {
                    last_track = tr;
                    hits += 1;
                } else if tr < last_track {
                    sweep_ok = false;
                }
            }
        }
    }
    check(
        "clicks select the clip under the cursor, track by track",
        sweep_ok && hits >= 3,
    );

    // project round-trip
    let json = super::super::app::project_to_json(&app.project);
    let text = json.dump();
    let back = crate::io::json::Json::parse(&text).and_then(|j| super::super::app::project_from_json(&j));
    let round_ok = back
        .map(|p| p.total_clips() == app.project.total_clips() && p.tracks.len() == app.project.tracks.len())
        .unwrap_or(false);
    check("project serialises and parses back", round_ok);

    // export a few real frames
    let dir = std::env::temp_dir().join("filmnoob-selftest");
    let _ = std::fs::remove_dir_all(&dir);
    app.export.dir = dir.to_string_lossy().to_string();
    app.export.filename = "frames".into();
    app.export.res = 5; // 854x480
    app.export.fps = 4.0;
    app.export.audio = false;
    // keep the render short: only the first two seconds matter for the check
    app.start_export();
    app.export.frames_total = app.export.frames_total.min(4);
    if let Some(seq) = &mut app.export_sequence {
        seq.total_frames = 4;
    }
    for _ in 0..2000 {
        app.tick_export();
        if !app.export.running {
            break;
        }
    }
    println!("  .. export log: {}", app.export.log);
    let frames: usize = std::fs::read_dir(dir.join("frames"))
        .map(|d| {
            d.filter(|e| {
                e.as_ref()
                    .map(|x| x.path().extension().map(|e| e == "png").unwrap_or(false))
                    .unwrap_or(false)
            })
            .count()
        })
        .unwrap_or(0);
    check("export writes PNG frames", frames >= 4);
    let first = dir.join("frames").join("frame_00000.png");
    let sz = std::fs::metadata(&first).map(|m| m.len()).unwrap_or(0);
    let head = std::fs::read(&first).map(|d| d[..8].to_vec()).unwrap_or_default();
    let img_ok = png::load_image(&first).map(|i| (i.w, i.h)) == Some((854, 480));
    let _ = (sz, head);
    check("exported frame decodes as an image", img_ok);
    let _ = std::fs::remove_dir_all(&dir);

    println!("\n{} passed, {} failed", pass, fail);
    fail == 0
}
