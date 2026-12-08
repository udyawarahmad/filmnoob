//! Menus, tooltips, toasts and modal dialogs drawn above the workspace.

use crate::app::App;
use crate::render::canvas::{Color, Rect};
use crate::ui::theme::font as fs;

pub fn draw(app: &mut App) {
    app.ui.st.modal_block = None;
    let modal = app.show_shortcuts
        || app.show_settings
        || app.export.open
        || app.browser.import_open
        || app.recover.is_some();
    if modal {
        // block interaction with the workspace behind dialogs
        app.ui.st.modal_block = Some(Rect::new(-1.0, -1.0, 0.0, 0.0));
    }
    draw_menu(app);
    draw_tooltips(app);
    if app.show_shortcuts {
        shortcuts_dialog(app);
    }
    if app.show_settings {
        settings_dialog(app);
    }
    if app.recover.is_some() {
        recovery_dialog(app);
    }
    // status bar hint
    draw_status(app);
}

pub fn process_menu(app: &mut App) {
    if let Some(res) = app.ui.st.menu_result.take() {
        if !res.action.is_empty() {
            app.dispatch(&res.action);
        }
    }
}

fn draw_menu(app: &mut App) {
    let (menu_id, menu_x, menu_y, menu_w, items) = match &app.ui.st.menu {
        Some(m) => (m.id.clone(), m.x, m.y, m.width, m.items.clone()),
        None => return,
    };
    let t = app.ui.theme.clone();
    let menu = crate::ui::Menu { id: menu_id.clone(), x: menu_x, y: menu_y, width: menu_w, items: items.clone(), title: String::new() };
    let menu = &menu;
    let mut height = 8.0;
    for it in &items {
        height += if it.separator { 7.0 } else { 28.0 };
    }
    let w = menu.width;
    let x = menu.x.min(app.ui.c.w as f32 - w - 8.0).max(6.0);
    let y = menu.y.min(app.ui.c.h as f32 - height - 8.0).max(6.0);
    let r = Rect::new(x, y, w, height);
    // shadow
    for i in 0..10 {
        let k = i as f32;
        app.ui.c.round_rect(
            Rect::new(r.x - k * 0.4, r.y - k * 0.2 + 4.0, r.w + k * 0.8, r.h + k * 0.6),
            8.0,
            Color::new(0, 0, 0, 12),
        );
    }
    app.ui.c.round_rect(r, 6.0, Color::hex(0x232831));
    app.ui.c.round_rect_stroke(r, 6.0, 1.0, Color::hex(0x353C47));
    let mut iy = r.y + 4.0;
    let mut clicked: Option<usize> = None;
    for (i, it) in items.iter().enumerate() {
        if it.separator {
            app.ui.c.fill_rect(Rect::new(r.x + 10.0, iy + 3.0, r.w - 20.0, 1.0), t.border);
            iy += 7.0;
            continue;
        }
        let ir = Rect::new(r.x + 4.0, iy, r.w - 8.0, 28.0);
        let hit = app.ui.hit(&format!("mi-{}-{}", menu.id, i), ir, "");
        let enabled = it.enabled;
        if hit.hovered && enabled {
            app.ui.c.round_rect(ir, 4.0, t.accent_deep.fade(0.85));
        }
        let fg = if !enabled {
            t.text_mute
        } else if it.danger {
            t.danger
        } else if hit.hovered {
            Color::hex(0x08131C)
        } else {
            t.text
        };
        let mut tx = ir.x + 10.0;
        if !it.icon.is_empty() {
            app.ui.icon(&it.icon, Rect::new(tx, ir.cy() - 7.0, 14.0, 14.0), fg.fade(0.9));
            tx += 22.0;
        }
        if let Some(sw) = it.swatch {
            app.ui.c.round_rect(Rect::new(tx, ir.cy() - 7.0, 14.0, 14.0), 3.0, sw);
            tx += 22.0;
        }
        app.ui.text_left_center(tx, ir.cy(), fs::SMALL, fg, &it.label);
        if it.checked {
            app.ui.icon("check", Rect::new(ir.right() - 18.0, ir.cy() - 7.0, 14.0, 14.0), fg);
        } else if !it.hint.is_empty() {
            app.ui.text_right(ir.right() - 8.0, ir.cy(), fs::TINY, fg.fade(0.7), &it.hint);
        }
        if hit.clicked && enabled {
            clicked = Some(i);
        }
        iy += 28.0;
    }
    // click outside closes the menu
    let m = app.ui.input.mouse;
    if app.ui.input.left_pressed && !r.contains(m.0, m.1) {
        app.ui.st.menu = None;
        return;
    }
    if app.ui.input.right_pressed || app.ui.input.pressed(crate::ui::KeyCode::Escape) {
        app.ui.st.menu = None;
        return;
    }
    if let Some(i) = clicked {
        let item = items[i].clone();
        app.ui.st.menu_result = Some(crate::ui::MenuResult {
            id: menu.id.clone(),
            index: i,
            action: item.action.clone(),
        });
        app.ui.st.menu = None;
    }
}

fn draw_tooltips(app: &mut App) {
    let hint = app.ui.st.hover_hint.clone();
    let now = app.time;
    match hint {
        Some((text, _)) => {
            let same = app.ui.st.tooltip.as_ref().map(|t| t.text == text).unwrap_or(false);
            if !same {
                app.ui.st.tooltip = Some(crate::ui::Tooltip {
                    text: text.clone(),
                    x: 0.0,
                    y: 0.0,
                    since: now,
                });
            }
        }
        None => {
            app.ui.st.tooltip = None;
        }
    }
    let tt_opt = app.ui.st.tooltip.as_ref().map(|t| (t.text.clone(), t.since));
    if let Some((tt_text, tt_since)) = tt_opt {
        if now - tt_since > 0.45 {
            let m = app.ui.input.mouse;
            let w = app.ui.measure(fs::TINY, &tt_text) + 16.0;
            let x = (m.0 + 14.0).min(app.ui.c.w as f32 - w - 6.0);
            let y = (m.1 + 20.0).min(app.ui.c.h as f32 - 28.0);
            app.ui.c.round_rect(Rect::new(x, y, w, 22.0), 4.0, Color::hex(0x2C323C));
            app.ui.c.round_rect_stroke(Rect::new(x, y, w, 22.0), 4.0, 1.0, Color::hex(0x3C4450));
            app.ui.text_left_center(x + 8.0, y + 11.0, fs::TINY, app.ui.theme.text, &tt_text);
        }
    }
}

pub fn draw_toasts(app: &mut App) {
    let now = app.time;
    let toasts = app.ui.st.toasts.clone();
    let mut y = app.ui.c.h as f32 - 20.0;
    for tst in toasts.iter().rev() {
        let age = (now - tst.born) as f32;
        let fade = if age < 0.2 {
            age / 0.2
        } else if age > 2.4 {
            (1.0 - (age - 2.4) / 0.6).max(0.0)
        } else {
            1.0
        };
        if fade <= 0.0 {
            continue;
        }
        let w = app.ui.measure(fs::SMALL, &tst.text) + 46.0;
        let r = Rect::new(16.0, y - 30.0, w, 28.0);
        app.ui.c.round_rect(r, 6.0, Color::hex(0x242A33).fade(fade * 0.97));
        app.ui.c.round_rect_stroke(r, 6.0, 1.0, Color::hex(0x39414D).fade(fade));
        let col = match tst.kind {
            1 => app.ui.theme.ok,
            2 => app.ui.theme.danger,
            _ => app.ui.theme.accent,
        };
        app.ui.c.circle(r.x + 15.0, r.cy(), 4.0, col.fade(fade));
        app.ui
            .text_left_center(r.x + 26.0, r.cy(), fs::SMALL, app.ui.theme.text.fade(fade), &tst.text);
        y -= 34.0;
    }
}

fn draw_status(app: &mut App) {
    // subtle shortcut hint bar at the very bottom of the window
    let w = app.ui.c.w as f32;
    let h = app.ui.c.h as f32;
    let r = Rect::new(0.0, h - 0.0, w, 0.0);
    let _ = r;
}

fn modal_frame(app: &mut App, w: f32, h: f32) -> Rect {
    let cw = app.ui.c.w as f32;
    let ch = app.ui.c.h as f32;
    app.ui.c.fill_rect(Rect::new(0.0, 0.0, cw, ch), Color::new(0, 0, 0, 150));
    let r = Rect::new((cw - w) * 0.5, (ch - h) * 0.5, w, h);
    app.ui.st.modal_block = Some(r);
    for i in 0..16 {
        let k = i as f32;
        app.ui.c.round_rect(
            Rect::new(r.x - k * 0.5, r.y - k * 0.3 + 6.0, r.w + k, r.h + k * 0.8),
            10.0,
            Color::new(0, 0, 0, 10),
        );
    }
    app.ui.c.round_rect(r, 8.0, Color::hex(0x1C2028));
    app.ui.c.round_rect_stroke(r, 8.0, 1.0, Color::hex(0x343B46));
    r
}

fn shortcuts_dialog(app: &mut App) {
    let w = 640.0;
    let h = 448.0;
    let r = modal_frame(app, w, h);
    let t = app.ui.theme.clone();
    app.ui.bold_left_center(r.x + 22.0, r.y + 26.0, fs::H1, t.text, "Keyboard shortcuts");
    app.ui.text_left_center(r.x + 22.0, r.y + 44.0, fs::TINY, t.text_mute, "Everything in FilmNoob Studio is one keystroke away");
    let close = Rect::new(r.right() - 42.0, r.y + 14.0, 28.0, 28.0);
    if app.ui.icon_button("sc-close", close, "close", "Close", false) {
        app.show_shortcuts = false;
    }
    let groups: [(&str, &[(&str, &str)]); 3] = [
        (
            "Timeline",
            &[
                ("Space", "Play / pause"),
                ("S", "Split at playhead"),
                ("Del", "Delete clip"),
                ("Ctrl+D", "Duplicate clip"),
                ("M", "Add marker"),
                ("K", "Toggle keyframe"),
                ("B", "Freeze frame"),
                ("R", "Rotate 90°"),
                ("← / →", "Step one frame"),
                ("Shift+← / →", "Jump one second"),
            ],
        ),
        (
            "View & project",
            &[
                ("Alt+1…8", "Switch workspace"),
                ("F", "Fit preview"),
                ("+ / -", "Timeline zoom"),
                ("Home / End", "Start / end of project"),
                ("N", "Toggle snapping"),
                ("Ctrl+S", "Save project"),
                ("Ctrl+E", "Export dialog"),
                ("Ctrl+I", "Import media"),
                ("Ctrl+Z", "Undo"),
                ("Ctrl+Shift+Z", "Redo"),
            ],
        ),
        (
            "Editing",
            &[
                ("Ctrl+C / Ctrl+V", "Copy / paste clip"),
                ("Shift+Del", "Ripple delete"),
                ("Ctrl+A", "Select all clips"),
                ("Ctrl+K", "Add keyframe"),
                ("Alt+scroll", "Scroll tracks"),
                ("Scroll", "Scroll timeline"),
                ("Double click clip", "Snap playhead to clip"),
                ("Drag edges", "Trim clip"),
                ("Right click clip", "Clip menu"),
                ("Drag asset", "Drop onto a track"),
            ],
        ),
    ];
    let mut col_x = r.x + 22.0;
    for (gi, (title, rows)) in groups.iter().enumerate() {
        let y0 = r.y + 74.0;
        app.ui.bold_left_center(col_x, y0, fs::SMALL, t.accent, title);
        let mut y = y0 + 22.0;
        for (k, v) in rows.iter() {
            let kw = app.ui.measure(fs::TINY, k) + 12.0;
            app.ui.c.round_rect(Rect::new(col_x, y - 9.0, kw, 18.0), 3.0, Color::hex(0x282E38));
            app.ui.text(col_x + 6.0, y + 4.0, fs::TINY, t.text, k);
            app.ui.text_left_center(col_x + kw + 8.0, y, fs::TINY, t.text_dim, v);
            y += 26.0;
        }
        col_x += (r.w - 44.0) / 3.0;
        let _ = gi;
    }
    app.ui.text_left_center(r.x + 22.0, r.bottom() - 22.0, fs::TINY, t.text_mute, "Press ? to close · Esc dismisses any dialog");
    if app.ui.input.pressed(crate::ui::KeyCode::Escape) || app.ui.input.pressed(crate::ui::KeyCode::Char('?')) {
        app.show_shortcuts = false;
    }
}

/// Shown on launch when an autosave is newer than the saved project.
fn recovery_dialog(app: &mut App) {
    let w = 520.0;
    let h = 220.0;
    let r = modal_frame(app, w, h);
    let t = app.ui.theme.clone();
    let label = app.recover.as_ref().map(|r| r.label.clone()).unwrap_or_default();
    let saved = app
        .recover
        .as_ref()
        .and_then(|r| r.saved_project.as_ref().map(|p| p.to_string_lossy().to_string()));
    app.ui.bold_left_center(r.x + 22.0, r.y + 28.0, fs::H1, t.text, "Recover unsaved work?");
    app.ui.text_left_center(
        r.x + 22.0,
        r.y + 54.0,
        fs::SMALL,
        t.text_dim,
        "The editor found changes that were never saved to a project file.",
    );
    app.ui.text_left_center(r.x + 22.0, r.y + 76.0, fs::TINY, t.text_mute, &label);
    if let Some(path) = &saved {
        app.ui.text_left_center(r.x + 22.0, r.y + 94.0, fs::TINY, t.text_mute, &format!("Saved project: {}", path));
    }
    let keep = Rect::new(r.x + 22.0, r.bottom() - 58.0, 190.0, 36.0);
    let discard = Rect::new(keep.right() + 12.0, keep.y, 190.0, 36.0);
    if app.ui.button("rec-keep", keep, "Keep unsaved work", 1, true) {
        app.recover_keep();
    }
    if app.ui.button("rec-discard", discard, "Discard and reload", 0, true) {
        app.recover_discard();
    }
    app.ui.text_left_center(
        r.x + 22.0,
        r.bottom() - 78.0,
        fs::TINY,
        t.text_mute,
        "Keeping it does not save it — press Ctrl+S when you are happy.",
    );
}

fn settings_dialog(app: &mut App) {
    let w = 480.0;
    let h = 344.0;
    let r = modal_frame(app, w, h);
    let t = app.ui.theme.clone();
    app.ui.bold_left_center(r.x + 22.0, r.y + 26.0, fs::H1, t.text, "Preferences");
    let close = Rect::new(r.right() - 42.0, r.y + 14.0, 28.0, 28.0);
    if app.ui.icon_button("set-close", close, "close", "Close", false) {
        app.show_settings = false;
    }
    let mut y = r.y + 62.0;
    let x = r.x + 22.0;
    let ww = r.w - 44.0;

    app.ui.text_left_center(x, y + 10.0, fs::SMALL, t.text_dim, "Accent colour");
    let mut ax = x + 120.0;
    for (i, col) in [[76u8, 194, 255], [255, 138, 92], [120, 220, 160], [190, 140, 255], [255, 196, 84]].iter().enumerate() {
        let sw = Rect::new(ax, y, 26.0, 20.0);
        let active = app.settings.accent == *col;
        app.ui.c.round_rect(sw, 4.0, Color::rgb(col[0], col[1], col[2]));
        if active {
            app.ui.c.round_rect_stroke(sw.inset(-2.0), 5.0, 1.6, t.text);
        }
        if app.ui.hit(&format!("accent-{}", i), sw, "").clicked {
            app.settings.accent = *col;
            app.ui.theme = crate::ui::theme::Theme::with_accent(*col);
            app.settings.save();
        }
        ax += 32.0;
    }
    y += 34.0;
    let mut snap = app.timeline.snap;
    if app.ui.toggle("set-snap", Rect::new(x, y, ww, 22.0), &mut snap, "Snap clips to edges and markers") {
        app.timeline.snap = snap;
        app.settings.snap = snap;
        app.settings.save();
    }
    y += 30.0;
    let mut waves = app.settings.show_waveforms;
    if app.ui.toggle("set-waves", Rect::new(x, y, ww, 22.0), &mut waves, "Draw audio waveforms on clips") {
        app.settings.show_waveforms = waves;
        app.settings.save();
    }
    y += 30.0;
    let mut autosave = app.settings.autosave;
    if app.ui.toggle("set-autosave", Rect::new(x, y, ww, 22.0), &mut autosave, "Remember workspace between sessions") {
        app.settings.autosave = autosave;
        app.settings.save();
    }
    y += 30.0;
    let mut safe = app.preview.safe;
    if app.ui.toggle("set-safe", Rect::new(x, y, ww, 22.0), &mut safe, "Show safe margins by default") {
        app.preview.safe = safe;
    }
    y += 38.0;
    app.ui.bold_left_center(x, y, fs::SMALL, t.text, "Project file");
    y += 16.0;
    if app.ui.button("set-save", Rect::new(x, y, 130.0, 28.0), "Save project", 0, true) {
        app.save_project();
    }
    if app.ui.button("set-load", Rect::new(x + 138.0, y, 150.0, 28.0), "Load saved project", 0, true) {
        app.load_project();
    }
    if app.ui.button("set-demo", Rect::new(x + 296.0, y, 120.0, 28.0), "Reload demo", 0, true) {
        app.project = crate::app::demo_project();
        app.history = crate::app::History::default();
        app.invalidate_preview();
        app.toast("Demo project reloaded");
    }
    y += 40.0;
    app.ui.text_left_center(x, y, fs::TINY, t.text_mute, "FilmNoob Studio 0.1 · pure Rust, zero crates · DejaVu fonts (Bitstream Vera licence)");
    y += 20.0;
    app.ui.text_left_center(x, y, fs::TINY, t.text_mute, &format!("Config: {}", crate::io::settings::config_dir().display()));
    if app.ui.input.pressed(crate::ui::KeyCode::Escape) {
        app.show_settings = false;
    }
}
