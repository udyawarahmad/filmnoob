//! Application top bar: brand, menus, workspace switcher, undo/redo, export.

use crate::app::{App, LAYOUT_NAMES};
use crate::render::canvas::{Color, Rect};
use crate::ui::theme::{font as fs, size};
use crate::ui::{icons, MenuItem};

pub fn draw(app: &mut App) {
    let w = app.ui.c.w as f32;
    let r = Rect::new(0.0, 0.0, w, size::TOPBAR);
    let t = app.ui.theme.clone();
    app.ui.c.fill_rect(r, Color::hex(0x14171C));
    app.ui.c.fill_rect(Rect::new(0.0, r.h - 1.0, w, 1.0), t.border);

    // ---- brand
    let logo = Rect::new(14.0, 10.0, 26.0, 26.0);
    app.ui.c.round_rect(logo, 7.0, t.accent_deep);
    icons::icon(
        &mut app.ui.c,
        "play",
        Rect::new(logo.x + 7.5, logo.y + 7.0, 12.0, 12.0),
        Color::hex(0x081018),
    );
    app.ui.bold_left_center(48.0, 23.0, fs::H1, t.text, "FilmNoob");
    let bw = app.ui.measure_bold(fs::H1, "FilmNoob");
    app.ui
        .text_left_center(48.0 + bw + 5.0, 23.0, fs::SMALL, t.text_mute, "STUDIO");
    app.ui
        .text_left_center(48.0 + bw + 62.0, 23.0, fs::SMALL, t.text_dim, "·");
    let name = app.project.name.clone();
    let maxw = (w * 0.28 - 200.0).max(120.0);
    let (shown, _) = app.ui.te.measure_elided(0, fs::SMALL, &name, maxw);
    app.ui.text_left_center(48.0 + bw + 74.0, 23.0, fs::SMALL, t.text_dim, &shown);
    if app.dirty {
        let sw = app.ui.measure(fs::SMALL, &shown);
        app.ui.c.circle(48.0 + bw + 86.0 + sw, 23.0, 2.4, t.warning);
    }

    // ---- menus
    let mut x = (w * 0.34).max(330.0);
    for (label, id) in [("File", "menu-file"), ("Edit", "menu-edit"), ("View", "menu-view"), ("Help", "menu-help")] {
        let wl = app.ui.measure(fs::SMALL, label) + 20.0;
        let br = Rect::new(x, 9.0, wl, 28.0);
        let hit = app.ui.hit(id, br, "");
        if hit.hovered || app.ui.st.menu.as_ref().map(|m| m.id == id).unwrap_or(false) {
            app.ui.c.round_rect(br, 4.0, t.hover);
        }
        app.ui.text_center(br.cx(), br.cy(), fs::SMALL, t.text_dim, label);
        if hit.clicked {
            let items = menu_items(app, id);
            let mx = br.x;
            let my = br.bottom() + 6.0;
            app.ui.open_menu(id, mx, my, 236.0, items);
        }
        x += wl + 2.0;
    }

    // ---- workspace switcher
    let ws = Rect::new(x + 18.0, 9.0, 172.0, 28.0);
    let hit = app.ui.hit("layout-btn", ws, "Switch workspace layout (Alt+1…8)");
    app.ui.c.round_rect(ws, 5.0, if hit.hovered { t.hover } else { Color::hex(0x1C2028) });
    app.ui.c.round_rect_stroke(ws, 5.0, 1.0, t.border);
    app.ui.icon("grid", Rect::new(ws.x + 8.0, ws.y + 8.0, 12.0, 12.0), t.text_dim);
    app.ui
        .text_left_center(ws.x + 26.0, ws.cy(), fs::SMALL, t.text, LAYOUT_NAMES[app.layout]);
    app.ui.icon("chevron_down", Rect::new(ws.right() - 18.0, ws.cy() - 6.0, 12.0, 12.0), t.text_dim);
    if hit.clicked {
        let items: Vec<MenuItem> = LAYOUT_NAMES
            .iter()
            .enumerate()
            .map(|(i, n)| {
                MenuItem::new(n)
                    .act(&format!("layout:{}", i))
                    .checked(i == app.layout)
                    .hint(&format!("Alt+{}", i + 1))
            })
            .collect();
        app.ui.open_menu("dd-layout", ws.x, ws.bottom() + 6.0, 220.0, items);
    }

    // ---- right cluster (laid out from the right edge)
    let mut rx = w - 14.0;
    let export_btn = Rect::new(rx - 104.0, 9.0, 104.0, 28.0);
    if app.ui.button("btn-export", export_btn, "Export", 1, true) {
        app.open_export();
    }
    app.ui.icon("export", Rect::new(export_btn.x + 12.0, export_btn.y + 8.5, 12.0, 12.0), Color::hex(0x08131C));
    rx -= 112.0;
    if app.ui.icon_button("top-settings", Rect::new(rx - 28.0, 9.0, 28.0, 28.0), "settings", "Preferences", app.show_settings) {
        app.show_settings = !app.show_settings;
    }
    rx -= 32.0;
    if app.ui.icon_button("top-help", Rect::new(rx - 28.0, 9.0, 28.0, 28.0), "info", "Keyboard shortcuts (?)", false) {
        app.show_shortcuts = !app.show_shortcuts;
    }
    rx -= 36.0;
    app.ui.c.fill_rect(Rect::new(rx, 13.0, 1.0, 20.0), t.border);
    rx -= 10.0;
    if app.ui.icon_button_state(
        "top-redo",
        Rect::new(rx - 28.0, 9.0, 28.0, 28.0),
        "redo",
        "Redo (Ctrl+Shift+Z)",
        false,
        !app.history.redo.is_empty(),
    ) {
        app.redo();
    }
    rx -= 30.0;
    if app.ui.icon_button_state(
        "top-undo",
        Rect::new(rx - 28.0, 9.0, 28.0, 28.0),
        "undo",
        "Undo (Ctrl+Z)",
        false,
        !app.history.undo.is_empty(),
    ) {
        app.undo();
    }
    rx -= 44.0;
    // aspect ratio chip
    let a = Rect::new(rx - 98.0, 9.0, 98.0, 28.0);
    let aspect_label = match (app.project.width, app.project.height) {
        (w2, h2) if w2 > h2 => "16:9 1080p",
        (w2, h2) if h2 > w2 => "9:16 Vertical",
        _ => "1:1 Square",
    };
    let hit = app.ui.hit("aspect-chip", a, "Project aspect ratio & resolution");
    app.ui.c.round_rect(a, 5.0, if hit.hovered { t.hover } else { Color::hex(0x1C2028) });
    app.ui.c.round_rect_stroke(a, 5.0, 1.0, t.border);
    app.ui.icon("fit", Rect::new(a.x + 7.0, a.y + 8.0, 12.0, 12.0), t.text_dim);
    app.ui.text_left_center(a.x + 24.0, a.cy(), fs::TINY, t.text, aspect_label);
    if hit.clicked {
        let items = crate::model::Aspect::all()
            .iter()
            .enumerate()
            .map(|(i, asp)| {
                let (pw, ph) = asp.size();
                MenuItem::new(asp.label())
                    .hint(&format!("{}×{}", pw, ph))
                    .act(&format!("aspect:{}", i))
                    .checked(pw == app.project.width && ph == app.project.height)
            })
            .collect();
        app.ui.open_menu("dd-aspect", a.x, a.bottom() + 6.0, 236.0, items);
    }
    rx = a.x - 14.0;
    // fps / duration readout
    let dur = crate::util::timecode(app.project.duration(), app.project.fps);
    let fps = format!("{:.0} fps · {}f", app.project.fps, 0);
    let fps = fps.replace(" · 0f", "");
    app.ui.text_right(rx, 18.0, fs::TINY, t.text_mute, &fps);
    app.ui.text_right(rx, 32.0, fs::TINY, t.text_dim, &dur);
    let _ = rx;
}

fn menu_items(app: &mut App, id: &str) -> Vec<MenuItem> {
    match id {
        "menu-file" => vec![
            MenuItem::new("New Project").act("new").hint("Ctrl+N"),
            MenuItem::new("Open Saved Project").act("load").hint("Ctrl+O"),
            MenuItem::new("Save Project").act("save").hint("Ctrl+S"),
            MenuItem::sep(),
            MenuItem::new("Import Media…").act("import").hint("Ctrl+I").icon("import"),
            MenuItem::new("Export Timeline (OTIO)")
                                        .act("otio-save"),
                                    MenuItem::new("Export Subtitles (SRT)")
                                        .act("srt-save"),
                                    MenuItem::new("Export Sequence (FCP7 XML)")
                                        .act("xml-save"),
                                    MenuItem::new("Import Sequence (FCP7 XML)")
                                        .act("xml-load"),
                                    MenuItem::new("Export EDL (CMX 3600)").act("edl-save").icon("sheet"),
            MenuItem::new("Import EDL (CMX 3600)").act("edl-load").icon("sheet"),
            MenuItem::new("Scan Media Folders").act("scan").icon("folder"),
            MenuItem::new("Export…").act("export").hint("Ctrl+E").icon("export"),
            MenuItem::sep(),
            MenuItem::new("Quit").act("quit").hint("Ctrl+Q").danger(),
        ],
        "menu-edit" => vec![
            MenuItem::new("Undo").act("undo").hint("Ctrl+Z"),
            MenuItem::new("Redo").act("redo").hint("Ctrl+Shift+Z"),
            MenuItem::sep(),
            MenuItem::new("Copy Clip").act("copy").hint("Ctrl+C"),
            MenuItem::new("Paste Clip").act("paste").hint("Ctrl+V"),
            MenuItem::new("Duplicate Clip").act("duplicate").hint("Ctrl+D"),
            MenuItem::new("Delete Clip").act("delete").hint("Del"),
            MenuItem::new("Ripple Delete").act("ripple").hint("Shift+Del"),
            MenuItem::sep(),
            MenuItem::new("Select All Clips").act("select-all").hint("Ctrl+A"),
            MenuItem::new("Add Keyframe").act("keyframe").hint("Ctrl+K"),
        ],
        "menu-view" => vec![
            MenuItem::new("Fit Preview").act("fit-preview").hint("F"),
            MenuItem::new("Toggle Safe Margins").act("toggle-safe").checked(app.preview.safe),
            MenuItem::new("Toggle Snapping").act("toggle-snap").checked(app.timeline.snap).hint("N"),
            MenuItem::new("Show Keyframes").act("toggle-keyframes").checked(app.timeline.show_keyframes),
            MenuItem::new("Video Scopes").act("scopes").checked(app.show_scopes).hint("Alt+S"),
            MenuItem::sep(),
            MenuItem::new("Zoom In Timeline").act("zoom-in").hint("+"),
            MenuItem::new("Zoom Out Timeline").act("zoom-out").hint("-"),
            MenuItem::new("Fit Timeline").act("fit-timeline"),
            MenuItem::sep(),
            MenuItem::new("Preferences").act("settings"),
        ],
        _ => vec![
            MenuItem::new("Keyboard Shortcuts").act("shortcuts").hint("?"),
            MenuItem::new("About FilmNoob Studio").act("about"),
        ],
    }
}
