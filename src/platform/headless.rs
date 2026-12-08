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
    // Keep the test hermetic: its own config dir, so no user settings, saved
    // layout or autosave slot can change the outcome.
    let cfg = std::env::temp_dir().join("filmnoob-selftest-config");
    let _ = std::fs::create_dir_all(&cfg);
    std::env::set_var("XDG_CONFIG_HOME", &cfg);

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
    app.export.out_w = 854;
    app.export.out_h = 480;
    app.export.format = 1; // PNG sequence (the AVI path is checked separately)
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

    // ---- timecode
    let tc_ndf = crate::util::timecode(3.2, 30.0);
    // frame 1800 at 29.97 drop-frame is labelled 00:01:00;02, because 00 and 01
    // are skipped at the top of each minute (except every tenth)
    let tc_df = crate::util::timecode(1800.0 / (30000.0 / 1001.0), 30000.0 / 1001.0);
    let parsed = crate::util::parse_timecode("00:00:05:15", 30.0);
    check(
        &format!("timecode labels frames ({} · {} · {:?})", tc_ndf, tc_df, parsed),
        tc_ndf == "00:03:06" && tc_df == "01:00;02" && (parsed.unwrap_or(0.0) - 5.5).abs() < 1e-9,
    );

    // ---- EDL round trip
    let edl_a = std::env::temp_dir().join("filmnoob-selftest-a.edl");
    let edl_b = std::env::temp_dir().join("filmnoob-selftest-b.edl");
    let wrote = crate::io::edl::export(&app.project, &edl_a).unwrap_or(0);
    let mut copy = crate::model::Project::new_empty();
    copy.fps = app.project.fps;
    let imported = crate::io::edl::import(&edl_a, &mut copy).map(|i| i.events).unwrap_or(0);
    let _ = crate::io::edl::export(&copy, &edl_b);
    let text_a = std::fs::read_to_string(&edl_a).unwrap_or_default();
    let text_b = std::fs::read_to_string(&edl_b).unwrap_or_default();
    let events = |t: &str| -> Vec<String> {
        t.lines()
            .filter(|l| l.starts_with(|c: char| c.is_ascii_digit()) || l.starts_with("* FROM"))
            .map(|l| l.to_string())
            .collect()
    };
    check(
        &format!("EDL round-trips ({} events)", wrote),
        wrote > 0 && imported == wrote && events(&text_a) == events(&text_b),
    );
    let _ = std::fs::remove_file(&edl_a);
    let _ = std::fs::remove_file(&edl_b);

    // ---- loudness (BS.1770)
    let sr = 48000u32;
    let mut tone = Vec::with_capacity(sr as usize * 4);
    for i in 0..sr as usize * 2 {
        let v = (i as f32 * 1000.0 / sr as f32 * std::f32::consts::TAU).sin() * 0.1;
        tone.push(v);
        tone.push(v);
    }
    let loud = crate::engine::loudness(&tone, sr);
    check(
        &format!("K-weighted loudness ({:.1} LUFS for a −20 dBFS sine)", loud.integrated),
        (loud.integrated + 20.0).abs() < 0.4 && (loud.peak + 20.0).abs() < 0.2,
    );

    // ---- JPEG decode round trip (encode a known image, read it back)
    let mut probe = png::Image::new(32, 32);
    for y in 0..32 {
        for x in 0..32 {
            let o = (y * 32 + x) * 4;
            let c: [u8; 3] = if y < 16 { [200, 50, 50] } else { [40, 40, 40] };
            probe.rgba[o] = c[0];
            probe.rgba[o + 1] = c[1];
            probe.rgba[o + 2] = c[2];
            probe.rgba[o + 3] = 255;
        }
    }
    let jpg_probe = crate::io::jpeg::encode_rgba(32, 32, &probe.rgba, 92.0);
    match crate::io::jpegdec::decode(&jpg_probe) {
        Some(back) if back.w == 32 && back.h == 32 => {
            let mean = |img: &png::Image, y0: usize, y1: usize| -> [f64; 3] {
                let mut acc = [0f64; 3];
                let mut n = 0f64;
                for y in y0..y1 {
                    for x in 0..32 {
                        let o = (y * 32 + x) * 4;
                        for k in 0..3 {
                            acc[k] += img.rgba[o + k] as f64;
                        }
                        n += 1.0;
                    }
                }
                [acc[0] / n, acc[1] / n, acc[2] / n]
            };
            let (top, bot) = (mean(&back, 0, 14), mean(&back, 18, 32));
            let ok = (top[0] - 200.0).abs() < 6.0
                && (top[1] - 50.0).abs() < 6.0
                && (bot[0] - 40.0).abs() < 6.0
                && (bot[1] - 40.0).abs() < 6.0;
            check(
                &format!(
                    "JPEG decodes back to the source (top {:.0},{:.0},{:.0} · bottom {:.0},{:.0},{:.0})",
                    top[0], top[1], top[2], bot[0], bot[1], bot[2]
                ),
                ok,
            );
        }
        other => {
            let what = match other {
                Some(i) => format!("{}×{}", i.w, i.h),
                None => "None".to_string(),
            };
            check(&format!("JPEG decodes back to the source (got {})", what), false)
        }
    }

    // ---- FCP7 XML round trip
    let xml_a = std::env::temp_dir().join("filmnoob-selftest-a.xml");
    let xml_b = std::env::temp_dir().join("filmnoob-selftest-b.xml");
    let wrote_xml = crate::io::fcp7::export(&app.project, &xml_a).unwrap_or(0);
    let mut seq = crate::model::Project::new_empty();
    seq.fps = app.project.fps;
    let imported_xml = crate::io::fcp7::import(&xml_a, &mut seq).map(|i| i.clips).unwrap_or(0);
    let _ = crate::io::fcp7::export(&seq, &xml_b);
    let text_a = std::fs::read_to_string(&xml_a).unwrap_or_default();
    let text_b = std::fs::read_to_string(&xml_b).unwrap_or_default();
    let items = |t: &str| -> Vec<String> {
        t.lines()
            .filter(|l| {
                let l = l.trim();
                l.starts_with("<name>")
                    || l.starts_with("<start>")
                    || l.starts_with("<end>")
                    || l.starts_with("<in>")
                    || l.starts_with("<out>")
            })
            .map(|l| l.trim().to_string())
            .collect()
    };
    check(
        &format!("FCP7 XML round-trips ({} clips)", wrote_xml),
        wrote_xml > 0 && imported_xml == wrote_xml && items(&text_a) == items(&text_b),
    );
    let _ = std::fs::remove_file(&xml_a);
    let _ = std::fs::remove_file(&xml_b);

    // ---- OTIO round trip
    let ot_a = std::env::temp_dir().join("filmnoob-selftest-a.otio");
    let ot_b = std::env::temp_dir().join("filmnoob-selftest-b.otio");
    let ot_clips = crate::io::otio::export(&app.project, &ot_a).unwrap_or(0);
    let mut seq2 = crate::model::Project::new_empty();
    seq2.fps = app.project.fps;
    let ot_imported = crate::io::otio::import(&ot_a, &mut seq2).map(|i| i.clips).unwrap_or(0);
    let _ = crate::io::otio::export(&seq2, &ot_b);
    let oa = std::fs::read_to_string(&ot_a).unwrap_or_default();
    let ob = std::fs::read_to_string(&ot_b).unwrap_or_default();
    check(
        &format!("OTIO round-trips ({} clips)", ot_clips),
        ot_clips > 0 && ot_imported == ot_clips && oa == ob && oa.contains("Timeline.1"),
    );
    let _ = std::fs::remove_file(&ot_a);
    let _ = std::fs::remove_file(&ot_b);

    // ---- SRT round trip
    let srt_a = std::env::temp_dir().join("filmnoob-selftest-a.srt");
    let srt_b = std::env::temp_dir().join("filmnoob-selftest-b.srt");
    let cues = crate::io::srt::export(&app.project, &srt_a).unwrap_or(0);
    let mut sub = crate::model::Project::new_empty();
    let read_cues = crate::io::srt::import(&srt_a, &mut sub).map(|i| i.cues).unwrap_or(0);
    let _ = crate::io::srt::export(&sub, &srt_b);
    let ta = std::fs::read_to_string(&srt_a).unwrap_or_default();
    let tb = std::fs::read_to_string(&srt_b).unwrap_or_default();
    check(
        &format!("SRT subtitles round-trip ({} cues)", cues),
        cues >= 5 && read_cues == cues && ta == tb,
    );
    let _ = std::fs::remove_file(&srt_a);
    let _ = std::fs::remove_file(&srt_b);

    // ---- autosave slot
    let wrote = app.write_autosave();
    let slot = crate::app::App::autosave_path_public();
    let back = crate::io::json::read(&slot).and_then(|j| crate::app::project_from_json(&j));
    let autosave_ok = wrote
        && back
            .map(|p| p.total_clips() == app.project.total_clips() && p.name == app.project.name)
            .unwrap_or(false);
    check("autosave slot round-trips the document", autosave_ok);
    let _ = std::fs::remove_file(&slot);

    // ---- command registry
    let cmds = crate::commands::COMMANDS.len();
    let cmd_ok = crate::commands::execute_line(&mut app, "playhead.seek at=2.0").is_ok()
        && (app.playhead - 2.0).abs() < 1e-6
        && crate::commands::execute_line(&mut app, "no.such.command").is_err()
        && crate::commands::execute_line(&mut app, "project.setFps fps=30").is_ok();
    app.selected = None;
    let cmd_ok = cmd_ok && crate::commands::execute_line(&mut app, "timeline.split").is_err();
    check(&format!("command registry runs and rejects ({} commands)", cmds), cmd_ok);

    // ---- JPEG encoder
    let mut probe = vec![0u8; 64 * 48 * 4];
    for y in 0..48 {
        for x in 0..64 {
            let i = (y * 64 + x) * 4;
            probe[i] = (x * 4) as u8;
            probe[i + 1] = (y * 5) as u8;
            probe[i + 2] = if (x / 8 + y / 8) % 2 == 0 { 220 } else { 30 };
            probe[i + 3] = 255;
        }
    }
    let jpg = crate::io::jpeg::encode_rgba(64, 48, &probe, 85.0);
    let starts_ok = jpg.starts_with(&[0xFF, 0xD8]) && jpg.ends_with(&[0xFF, 0xD9]);
    let has_sof = jpg.windows(2).any(|w| w == [0xFF, 0xC0]);
    let has_dht = jpg.windows(2).filter(|w| *w == [0xFF, 0xC4]).count() == 4;
    check(
        "JPEG encoder writes SOI/SOF0/DHT/EOI",
        starts_ok && has_sof && has_dht && jpg.len() > 400,
    );

    // ---- AVI muxer
    let avi_dir = std::path::Path::new("/tmp/filmnoob-selftest-avi");
    let _ = std::fs::create_dir_all(avi_dir);
    let avi_path = avi_dir.join("clip.avi");
    let mut wtr = crate::io::avi::AviWriter::create(
        &avi_path,
        64,
        48,
        30.0,
        Some(crate::io::avi::AudioSpec { sample_rate: 48000, channels: 2, bits: 16 }),
    )
    .expect("avi writer");
    for f in 0..8 {
        let mut frame = probe.clone();
        // a bar that moves across the frame, so a later render can tell the
        // frames apart
        for y in 12..36 {
            for x in 0..6 {
                let px = (f * 7 + x).min(63);
                let i = (y * 64 + px) * 4;
                frame[i] = 255;
                frame[i + 1] = 255;
                frame[i + 2] = 255;
            }
        }
        let j = crate::io::jpeg::encode_rgba(64, 48, &frame, 80.0);
        wtr.video(&j).expect("video chunk");
        wtr.audio(&vec![0u8; 48000 * 4 / 30]).expect("audio chunk");
    }
    wtr.finish().expect("avi finish");
    let avi_info = crate::io::avi::inspect(&avi_path);
    let avi_ok = avi_info
        .map(|i| {
            println!(
                "  .. avi {}x{} @{} fps, {} frames, audio {}, {} chunks",
                i.width, i.height, i.fps, i.frames, i.audio, i.chunks
            );
            i.frames == 8 && i.width == 64 && i.height == 48 && i.fps == 30 && i.audio && i.chunks == 16
        })
        .unwrap_or(false);
    let avi_size = std::fs::metadata(&avi_path).map(|m| m.len()).unwrap_or(0);
    check(&format!("AVI muxer writes a well-formed file ({} bytes)", avi_size), avi_ok);
    // and the frames come back out through the JPEG decoder
    let movie = crate::io::avi::read(&avi_path);
    let read_ok = movie
        .as_ref()
        .map(|m| {
            m.frames.len() == 8
                && m.width == 64
                && m.height == 48
                && m.frames.iter().all(|f| f.w == 64 && f.h == 48)
                && m.frames[0].rgba.chunks_exact(4).any(|p| p[0] > 10)
        })
        .unwrap_or(false);
    check(
        &format!(
            "AVI frames decode back ({} frames)",
            movie.map(|m| m.frames.len()).unwrap_or(0)
        ),
        read_ok,
    );

    // ---- a video asset renders moving frames
    {
        let idx = crate::io::avi::index(&avi_path);
        if let Some(idx) = idx {
            let mut p = crate::model::Project::new_empty();
            p.tracks.clear();
            let tid = p.new_id();
            p.tracks
                .push(crate::model::Track::new(tid, "Video 1", crate::model::TrackKind::Video));
            let aid = p.new_id();
            let mut asset = crate::model::Asset::placeholder(
                aid,
                "clip",
                crate::model::AssetKind::Video,
                8.0 / 30.0,
            );
            asset.video = Some(std::rc::Rc::new(crate::model::VideoRef {
                path: avi_path.to_string_lossy().to_string(),
                fps: idx.fps,
                width: idx.width,
                height: idx.height,
                frames: idx.frames.clone(),
            }));
            p.assets.push(asset);
            let mut clip = crate::model::Clip::new(
                p.new_id(),
                crate::model::ClipKind::Video,
                "clip",
                0.0,
                8.0 / 30.0,
            );
            clip.asset = Some(aid);
            p.tracks[0].clips.push(clip);
            let mut te2 = crate::font::TextEngine::new();
            let a = crate::engine::render_frame(&p, &mut te2, 0.02, 64, 48);
            let b = crate::engine::render_frame(&p, &mut te2, 0.18, 64, 48);
            let diff = a.rgba.iter().zip(b.rgba.iter()).filter(|(x, y)| x != y).count();
            check(
                &format!("a video clip renders moving frames ({} bytes differ)", diff),
                diff > 500,
            );
        } else {
            check("a video clip renders moving frames", false);
        }
    }

    let _ = std::fs::remove_dir_all(avi_dir);

    println!("\n{} passed, {} failed", pass, fail);
    fail == 0
}
