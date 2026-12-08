//! Export dialog: presets, format, resolution, progress and cancellation.

use crate::app::App;
use crate::render::canvas::{Color, Rect};
use crate::ui::theme::font as fs;
use crate::ui::MenuItem;

pub fn draw(app: &mut App) {
    let cw = app.ui.c.w as f32;
    let ch = app.ui.c.h as f32;
    app.ui.c.fill_rect(Rect::new(0.0, 0.0, cw, ch), Color::new(0, 0, 0, 160));
    let w = 760.0f32.min(cw - 40.0);
    let h = 560.0f32.min(ch - 40.0);
    let r = Rect::new((cw - w) * 0.5, (ch - h) * 0.5, w, h);
    app.ui.st.modal_block = Some(r);
    let t = app.ui.theme.clone();
    for i in 0..18 {
        let k = i as f32;
        app.ui.c.round_rect(
            Rect::new(r.x - k * 0.5, r.y - k * 0.3 + 6.0, r.w + k, r.h + k * 0.8),
            10.0,
            Color::new(0, 0, 0, 10),
        );
    }
    app.ui.c.round_rect(r, 8.0, Color::hex(0x1B1F26));
    app.ui.c.round_rect_stroke(r, 8.0, 1.0, Color::hex(0x353C47));

    // header
    app.ui.bold_left_center(r.x + 24.0, r.y + 28.0, fs::H1, t.text, "Export project");
    app.ui.text_left_center(
        r.x + 24.0,
        r.y + 48.0,
        fs::TINY,
        t.text_mute,
        &format!(
            "{} · {} clips · {}",
            app.project.name,
            app.project.total_clips(),
            crate::util::timecode(app.project.duration(), app.project.fps)
        ),
    );
    let close = Rect::new(r.right() - 44.0, r.y + 14.0, 30.0, 30.0);
    if app.ui.icon_button("exp-close", close, "close", "Close (Esc)", false) {
        if app.export.running {
            app.cancel_export();
        }
        app.export.open = false;
    }
    app.ui.c.fill_rect(Rect::new(r.x + 1.0, r.y + 66.0, r.w - 2.0, 1.0), t.border_soft);

    let left = Rect::new(r.x + 24.0, r.y + 84.0, r.w * 0.42 - 30.0, r.h - 150.0);
    let right = Rect::new(left.right() + 24.0, left.y, r.w - (left.w + 72.0), left.h);

    // ---- presets column
    app.ui.bold_left_center(left.x, left.y + 8.0, fs::SMALL, t.text, "PRESETS");
    let mut y = left.y + 26.0;
    let presets = app.export.presets.clone();
    for (i, p) in presets.iter().enumerate() {
        let pr = Rect::new(left.x, y, left.w, 34.0);
        let hit = app.ui.hit(&format!("exp-preset-{}", i), pr, "");
        let active = app.export.preset == i;
        app.ui.c.round_rect(pr, 4.0, if active { t.accent_soft } else if hit.hovered { t.hover } else { Color::hex(0x20242C) });
        if active {
            app.ui.c.round_rect_stroke(pr, 4.0, 1.0, t.accent.fade(0.6));
        }
        app.ui.text_left_center(pr.x + 10.0, pr.y + 13.0, fs::SMALL, if active { t.text } else { t.text_dim }, &p.name);
        app.ui.text_left_center(pr.x + 10.0, pr.y + 26.0, fs::TINY, t.text_mute, &format!("{}×{} · {:.0} fps", p.w, p.h, p.fps));
        if hit.clicked {
            app.export.preset = i;
            app.export.out_w = p.w;
            app.export.out_h = p.h;
            app.export.fps = p.fps;
            app.export.bitrate = p.bitrate;
            app.export.res = 0;
        }
        y += 38.0;
    }

    // ---- settings column
    let mut ry = right.y;
    app.ui.bold_left_center(right.x, ry + 8.0, fs::SMALL, t.text, "OUTPUT");
    ry += 28.0;
    let label_w = 92.0;
    let field_x = right.x + label_w;
    let field_w = right.w - label_w;

    // filename
    app.ui.text_left_center(right.x, ry + 15.0, fs::SMALL, t.text_dim, "File name");
    let mut fname = app.export.filename.clone();
    if app.ui.text_input("exp-name", Rect::new(field_x, ry, field_w, 30.0), &mut fname, "filmnoob-export") {
        app.export.filename = fname;
    }
    ry += 38.0;
    // directory
    app.ui.text_left_center(right.x, ry + 15.0, fs::SMALL, t.text_dim, "Folder");
    let mut dir = app.export.dir.clone();
    if app.ui.text_input("exp-dir", Rect::new(field_x, ry, field_w, 30.0), &mut dir, "~/Videos") {
        app.export.dir = dir;
    }
    ry += 38.0;
    // format
    app.ui.text_left_center(right.x, ry + 15.0, fs::SMALL, t.text_dim, "Format");
    let formats = ["AVI · MJPEG + PCM", "PNG sequence", "WAV audio only"];
    let fr = Rect::new(field_x, ry, field_w, 30.0);
    if app.ui.dropdown(
        "exp-format",
        fr,
        formats[app.export.format.min(2)],
        formats
            .iter()
            .enumerate()
            .map(|(i, f)| MenuItem::new(f).act(&format!("expfmt:{}", i)).checked(i == app.export.format))
            .collect(),
        220.0,
    ) {}
    ry += 38.0;
    // range
    app.ui.text_left_center(right.x, ry + 15.0, fs::SMALL, t.text_dim, "Range");
    let range_labels = ["Entire sequence", "Playhead → end", "Custom"];
    let rrng = Rect::new(field_x, ry, field_w * 0.56, 30.0);
    if app.ui.dropdown(
        "exp-range",
        rrng,
        range_labels[app.export.range_mode.min(2)],
        range_labels
            .iter()
            .enumerate()
            .map(|(i, l)| MenuItem::new(l).act(&format!("exprange:{}", i)).checked(i == app.export.range_mode))
            .collect(),
        180.0,
    ) {}
    let dur = app.project.duration();
    let (rfrom, rto) = app.export_range();
    let range_note = format!("{} → {}", crate::util::timecode(rfrom, app.project.fps), crate::util::timecode(rto, app.project.fps));
    app.ui.text_left_center(rrng.right() + 12.0, ry + 15.0, fs::TINY, t.text_mute, &range_note);
    let _ = dur;
    ry += 38.0;
    // resolution
    app.ui.text_left_center(right.x, ry + 15.0, fs::SMALL, t.text_dim, "Resolution");
    let (ow, oh) = app.export_resolution();
    let res_labels = ["Preset", "4K 2160p", "1440p", "1080p", "720p", "480p"];
    let rr = Rect::new(field_x, ry, field_w * 0.56, 30.0);
    let cur = if app.export.res == 0 {
        format!("Preset · {}×{}", ow, oh)
    } else {
        format!("{} · {}×{}", res_labels[app.export.res.min(5)], ow, oh)
    };
    if app.ui.dropdown(
        "exp-res",
        rr,
        &cur,
        res_labels
            .iter()
            .enumerate()
            .map(|(i, l)| MenuItem::new(l).act(&format!("expres:{}", i)).checked(i == app.export.res))
            .collect(),
        200.0,
    ) {}
    let fps_r = Rect::new(rr.right() + 8.0, ry, field_w - rr.w - 8.0, 30.0);
    let fps_labels = ["24 fps", "25 fps", "30 fps", "50 fps", "60 fps"];
    if app.ui.dropdown(
        "exp-fps",
        fps_r,
        &format!("{:.0} fps", app.export.fps),
        fps_labels
            .iter()
            .map(|l| {
                let v: f64 = l[..2].trim().parse().unwrap_or(30.0);
                MenuItem::new(l).act(&format!("expfps:{}", v as i32)).checked((app.export.fps - v).abs() < 0.5)
            })
            .collect(),
        140.0,
    ) {}
    ry += 38.0;
    // bitrate + quality
    app.ui.text_left_center(right.x, ry + 15.0, fs::SMALL, t.text_dim, "Bitrate");
    let mut bitrate = app.export.bitrate;
    if app.ui.slider("exp-bitrate", "", &mut bitrate, 1.0, 80.0, 0.5, " Mbps", 1, 0.0, field_w, ry, field_x) {
        app.export.bitrate = bitrate;
    }
    ry += 30.0;
    app.ui.text_left_center(right.x, ry + 15.0, fs::SMALL, t.text_dim, "Quality");
    let mut quality = app.export.quality;
    if app.ui.slider("exp-quality", "", &mut quality, 10.0, 100.0, 1.0, "%", 0, 0.0, field_w, ry, field_x) {
        app.export.quality = quality;
    }
    ry += 34.0;
    let mut audio = app.export.audio;
    if app.ui.checkbox("exp-audio", Rect::new(right.x, ry, 220.0, 20.0), &mut audio, "Include mixed audio (48 kHz)") {
        app.export.audio = audio;
    }
    ry += 30.0;
    // estimate
    let est = app.estimated_size();
    let (rf, rt) = app.export_range();
    let frames = ((rt - rf) * app.export.fps).ceil().max(1.0);
    let info = format!(
        "{} frames · {} · est. {}",
        frames as u64,
        format!("{}×{} @ {:.0}fps", ow, oh, app.export.fps),
        crate::util::fmt_bytes(est)
    );
    app.ui.text_left_center(right.x, ry, fs::TINY, t.text_mute, &info);
    ry += 18.0;
    let note = match app.export.format {
        0 => "MJPEG video + 16-bit PCM audio in one .avi file — frame output is real video",
        1 => "Lossless PNG image sequence + 16-bit WAV sidecar",
        _ => "16-bit WAV audio mixdown only",
    };
    app.ui.text_left_center(right.x, ry, fs::TINY, t.text_mute, note);

    // ---- footer / progress
    let footer = Rect::new(r.x + 24.0, r.bottom() - 62.0, r.w - 48.0, 42.0);
    if app.export.running || app.export.done {
        let pbar = Rect::new(footer.x, footer.y + 4.0, footer.w - 220.0, 10.0);
        app.ui.progress(pbar, app.export.progress, if app.export.done { t.ok } else { t.accent });
        app.ui.text_left_center(
            footer.x,
            pbar.bottom() + 14.0,
            fs::TINY,
            t.text_dim,
            &format!(
                "{} · {:.0}% · frame {}/{}",
                app.export.log,
                app.export.progress * 100.0,
                app.export.frame,
                app.export.frames_total
            ),
        );
        if app.export.running {
            if app.ui.button("exp-cancel", Rect::new(footer.right() - 120.0, footer.y + 2.0, 120.0, 32.0), "Cancel export", 3, true) {
                app.cancel_export();
            }
        } else {
            if app.ui.button("exp-again", Rect::new(footer.right() - 240.0, footer.y + 2.0, 110.0, 32.0), "Export again", 0, true) {
                app.start_export();
            }
            if app.ui.button("exp-done", Rect::new(footer.right() - 120.0, footer.y + 2.0, 120.0, 32.0), "Done", 1, true) {
                app.export.open = false;
            }
        }
    } else {
        if app.ui.button("exp-start", Rect::new(footer.right() - 150.0, footer.y + 2.0, 150.0, 34.0), "Start export", 1, true) {
            app.start_export();
        }
        if app.ui.button("exp-cancel0", Rect::new(footer.right() - 262.0, footer.y + 2.0, 104.0, 34.0), "Cancel", 0, true) {
            app.export.open = false;
        }
        app.ui.text_left_center(footer.x, footer.y + 19.0, fs::TINY, t.text_mute, "Files are written to the folder above");
    }
    if app.ui.input.pressed(crate::ui::KeyCode::Escape) && !app.export.running {
        app.export.open = false;
    }
}
