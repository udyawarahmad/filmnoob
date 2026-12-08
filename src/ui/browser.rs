//! Asset & tool browser: media library plus creative categories.

use crate::app::App;
use crate::model::{AssetKind, TrackKind};
use crate::render::canvas::{Color, Rect};
use crate::ui::theme::{font as fs, size};
use crate::ui::MenuItem;

pub const CATEGORIES: [(&str, &str); 9] = [
    ("Media", "film"),
    ("Audio", "music"),
    ("Text", "text"),
    ("Captions", "captions"),
    ("Effects", "effects"),
    ("Transitions", "transitions"),
    ("Filters", "filters"),
    ("Stickers", "stickers"),
    ("Templates", "templates"),
];

pub fn draw(app: &mut App, r: Rect) {
    let t = app.ui.theme.clone();
    app.ui.c.fill_rect(r, t.panel);
    app.ui.c.fill_rect(Rect::new(r.right() - 1.0, r.y, 1.0, r.h), t.border);
    let rail = Rect::new(r.x, r.y, size::RAIL, r.h);
    draw_rail(app, rail);
    let content = Rect::new(rail.right(), r.y, r.w - rail.w, r.h);
    match app.browser.category {
        0 => media_panel(app, content),
        1 => audio_panel(app, content),
        2 => text_panel(app, content),
        3 => captions_panel(app, content),
        4 => effects_panel(app, content),
        5 => transitions_panel(app, content),
        6 => filters_panel(app, content),
        7 => stickers_panel(app, content),
        _ => templates_panel(app, content),
    }
}

fn draw_rail(app: &mut App, r: Rect) {
    let t = app.ui.theme.clone();
    app.ui.c.fill_rect(r, Color::hex(0x15181E));
    app.ui.c.fill_rect(Rect::new(r.right() - 1.0, r.y, 1.0, r.h), t.border_soft);
    let item_h = 52.0;
    let mut y = r.y + 8.0;
    for (i, (label, icon)) in CATEGORIES.iter().enumerate() {
        let ir = Rect::new(r.x + 3.0, y, r.w - 7.0, item_h - 4.0);
        let hit = app.ui.hit(&format!("cat-{}", i), ir, label);
        let active = app.browser.category == i;
        if active {
            app.ui.c.round_rect(ir, 6.0, t.accent_soft);
            app.ui.c.round_rect(Rect::new(ir.x, ir.y + 9.0, 2.5, ir.h - 18.0), 1.2, t.accent);
        } else if hit.hovered {
            app.ui.c.round_rect(ir, 6.0, t.hover.fade(0.7));
        }
        let col = if active { t.accent } else if hit.hovered { t.text } else { t.text_dim };
        app.ui.icon(icon, Rect::new(ir.cx() - 9.0, ir.y + 10.0, 18.0, 18.0), col);
        app.ui.text_center(ir.cx(), ir.bottom() - 10.0, fs::TINY, col, label);
        if hit.clicked {
            app.browser.category = i;
            app.settings.browser_category = i;
            app.browser.scroll = 0.0;
        }
        y += item_h;
    }
}

// ------------------------------------------------------------------ media

fn media_panel(app: &mut App, r: Rect) {
    let t = app.ui.theme.clone();
    let header_h = 46.0;
    let search = Rect::new(r.x + 10.0, r.y + 10.0, r.w - 20.0, 28.0);
    app.ui.c.round_rect(search, 4.0, Color::hex(0x1B1F25));
    app.ui.icon("search", Rect::new(search.x + 7.0, search.cy() - 7.0, 14.0, 14.0), t.text_mute);
    let mut q = app.browser.search.clone();
    let inner = Rect::new(search.x + 26.0, search.y, search.w - 34.0, search.h);
    if app.ui.is_focused("browser-search") {
        if app.ui.text_input("browser-search", inner, &mut q, "Search media") {
            app.browser.search = q.clone();
        }
    } else {
        if !q.is_empty() {
            app.ui.text_left_center(inner.x + 2.0, inner.cy(), fs::BODY, t.text, &q);
            let clear = Rect::new(search.right() - 24.0, search.cy() - 8.0, 16.0, 16.0);
            if app.ui.icon_button("search-clear", clear, "close", "Clear search", false) {
                app.browser.search.clear();
            }
        } else {
            app.ui.text_left_center(inner.x + 2.0, inner.cy(), fs::BODY, t.text_mute, "Search media");
        }
        if app.ui.hit("browser-search-hit", inner, "").clicked {
            app.ui.st.focus = "browser-search".into();
            app.ui.st.edit_buf = app.browser.search.clone();
            app.ui.st.edit_began = true;
        }
    }
    // toolbar row
    let row_y = r.y + header_h + 4.0;
    let import = Rect::new(r.x + 10.0, row_y, 88.0, 26.0);
    if app.ui.button_icon("browser-import", import, "import", "Import", 1, "Import PNG/BMP images or WAV audio", true) {
        app.browser.import_open = true;
        app.browser.import_path.clear();
    }
    let view_w = 62.0; // grid + list toggles, pinned right
    let space = r.w - 20.0 - 88.0 - view_w;
    let scan_w = if space >= 86.0 { 74.0 } else if space >= 44.0 { 30.0 } else { 0.0 };
    if scan_w > 0.0 {
        let scan = Rect::new(import.right() + 6.0, row_y, scan_w, 26.0);
        let scan_label = if scan_w > 40.0 { "Scan" } else { "" };
        if app.ui.button_icon("browser-scan", scan, "folder", scan_label, 0, "Scan ~/Videos, ~/Pictures, ~/Music", true) {
            app.scan_media_folders();
        }
    }
    let view_x = r.right() - 12.0;
    let list_btn = Rect::new(view_x - 26.0, row_y, 26.0, 26.0);
    let grid_btn = Rect::new(view_x - 54.0, row_y, 26.0, 26.0);
    if app.ui.icon_button("view-grid", grid_btn, "grid", "Grid view", app.browser.view == 0) {
        app.browser.view = 0;
        app.settings.browser_view = 0;
    }
    if app.ui.icon_button("view-list", list_btn, "list", "List view", app.browser.view == 1) {
        app.browser.view = 1;
        app.settings.browser_view = 1;
    }

    // filter chips – drop the least useful chips first when the panel is narrow
    let chip_y = row_y + 32.0;
    let avail = r.w - 20.0;
    let all_labels = ["All", "Video", "Image", "Audio"];
    let chip_w = |app: &mut App, l: &str| app.ui.measure(fs::TINY, l) + 20.0;
    let mut shown = all_labels.len();
    let sort_below;
    loop {
        let mut total = 0.0;
        for l in all_labels.iter().take(shown) {
            total += chip_w(app, l) + 6.0;
        }
        if total + 100.0 <= avail || shown <= 2 {
            sort_below = total + 100.0 > avail;
            break;
        }
        shown -= 1;
    }
    let mut cx = r.x + 10.0;
    for (i, label) in all_labels.iter().take(shown).enumerate() {
        let w = chip_w(app, label);
        let cr = Rect::new(cx, chip_y, w, 20.0);
        if app.ui.chip(&format!("filter-{}", i), cr, label, app.browser.filter == i) {
            app.browser.filter = i;
        }
        cx += w + 6.0;
    }
    // sort dropdown
    let sort_labels = ["Newest", "Name", "Duration", "Type"];
    let sort_r = if sort_below {
        Rect::new(r.x + 10.0, chip_y + 25.0, (avail).min(150.0), 22.0)
    } else {
        Rect::new(r.right() - 100.0, chip_y - 1.0, 90.0, 22.0)
    };
    let cur = sort_labels[app.browser.sort.min(3)];
    if app.ui.dropdown(
        "browser-sort",
        sort_r,
        &format!("Sort: {}", cur),
        sort_labels
            .iter()
            .enumerate()
            .map(|(i, l)| MenuItem::new(l).act(&format!("sort:{}", i)).checked(i == app.browser.sort))
            .collect(),
        120.0,
    ) {}

    // content list
    let list_top = chip_y + if sort_below { 52.0 } else { 28.0 };
    let list_area = Rect::new(r.x + 4.0, list_top, r.w - 8.0, r.h - (list_top - r.y) - 78.0);
    app.ui.c.set_clip(list_area);
    let needle = app.browser.search.to_lowercase();
    let mut items: Vec<usize> = Vec::new();
    for (i, a) in app.project.assets.iter().enumerate() {
        if !needle.is_empty()
            && !a.name.to_lowercase().contains(&needle)
            && !a.tag.to_lowercase().contains(&needle)
        {
            continue;
        }
        let ok = match app.browser.filter {
            0 => a.kind != AssetKind::Audio,
            1 => matches!(a.kind, AssetKind::Video | AssetKind::Generator),
            2 => a.kind == AssetKind::Image,
            3 => a.kind == AssetKind::Audio,
            _ => true,
        };
        if ok {
            items.push(i);
        }
    }
    match app.browser.sort {
        1 => items.sort_by(|a, b| app.project.assets[*a].name.cmp(&app.project.assets[*b].name)),
        2 => items.sort_by(|a, b| {
            app.project.assets[*b]
                .duration
                .partial_cmp(&app.project.assets[*a].duration)
                .unwrap_or(std::cmp::Ordering::Equal)
        }),
        3 => items.sort_by_key(|a| format!("{:?}", app.project.assets[*a].kind)),
        _ => items.sort_by(|a, b| b.cmp(a)),
    }
    if app.browser.view == 0 {
        let cols = ((list_area.w - 8.0) / 98.0).floor().max(1.0) as usize;
        let card_w = (list_area.w - 8.0 - (cols as f32 - 1.0) * 8.0) / cols as f32;
        let card_h = card_w * 0.78;
        let rows = (items.len() + cols - 1) / cols.max(1);
        let content_h = rows as f32 * (card_h + 10.0) + 8.0;
        app.ui.scroll("media-grid", list_area, content_h, &mut app.browser.scroll.clone());
        let mut scroll = app.browser.scroll;
        app.ui.scroll("media-grid2", list_area, content_h, &mut scroll);
        app.browser.scroll = scroll;
        for (idx, ai) in items.iter().enumerate() {
            let col = idx % cols;
            let row = idx / cols;
            let x = list_area.x + 4.0 + col as f32 * (card_w + 8.0);
            let y = list_area.y + 4.0 + row as f32 * (card_h + 10.0) - app.browser.scroll;
            if y + card_h < list_area.y - 20.0 || y > list_area.bottom() + 20.0 {
                continue;
            }
            asset_card(app, Rect::new(x, y, card_w, card_h), *ai);
        }
    } else {
        let row_h = 44.0;
        let content_h = items.len() as f32 * row_h + 8.0;
        let mut scroll = app.browser.scroll;
        app.ui.scroll("media-list", list_area, content_h, &mut scroll);
        app.browser.scroll = scroll;
        for (idx, ai) in items.iter().enumerate() {
            let y = list_area.y + 4.0 + idx as f32 * row_h - app.browser.scroll;
            if y + row_h < list_area.y || y > list_area.bottom() {
                continue;
            }
            asset_row(app, Rect::new(list_area.x + 4.0, y, list_area.w - 12.0, row_h - 4.0), *ai);
        }
    }
    app.ui.c.reset_clip();

    // bottom detail strip
    let strip = Rect::new(r.x, r.bottom() - 68.0, r.w, 68.0);
    app.ui.c.fill_rect(strip, Color::hex(0x15181E));
    app.ui.c.fill_rect(Rect::new(strip.x, strip.y, strip.w, 1.0), t.border_soft);
    if let Some(aid) = app.browser.selected_asset {
        if let Some(a) = app.project.asset(aid) {
            let name = a.name.clone();
            let kind = a.kind;
            let dur = a.duration;
            let res = a.resolution_label();
            let tag = a.tag.clone();
            let x = strip.x + 12.0;
            app.ui.bold_left_center(x, strip.y + 20.0, fs::BODY, t.text, &name);
            let kind_label = format!("{} · {}", kind.label(), crate::util::timecode(dur, 30.0));
            app.ui.text_left_center(x, strip.y + 38.0, fs::TINY, t.text_dim, &kind_label);
            let info = if kind == AssetKind::Audio {
                format!("48 kHz stereo · {}", tag)
            } else {
                format!("{} · {}", res, if tag.is_empty() { "media" } else { &tag })
            };
            app.ui.text_left_center(x, strip.y + 52.0, fs::TINY, t.text_mute, &info);
            let add = Rect::new(strip.right() - 104.0, strip.y + 20.0, 92.0, 28.0);
            if app.ui.button("asset-add", add, "Add to timeline", 1, true) {
                let at = app.playhead;
                let ti = app.selected_track;
                app.insert_asset(aid, ti, at);
            }
            let _ = x;
        }
    } else {
        app.ui.text_left_center(strip.x + 12.0, strip.y + 30.0, fs::SMALL, t.text_mute, "Select media to see its details");
    }

    if app.browser.import_open {
        import_dialog(app, r);
    }
}

fn asset_card(app: &mut App, r: Rect, ai: usize) {
    let t = app.ui.theme.clone();
    let asset_id = app.project.assets[ai].id;
    let hit = app.ui.hit(&format!("asset-{}", asset_id), r, "");
    let selected = app.browser.selected_asset == Some(asset_id);
    app.ui.c.round_rect(r, 5.0, if selected { t.accent_soft } else if hit.hovered { t.hover } else { Color::hex(0x1B1F26) });
    let thumb = Rect::new(r.x + 4.0, r.y + 4.0, r.w - 8.0, r.h - 30.0);
    app.ui.c.round_rect(thumb, 3.0, Color::hex(0x101318));
    let img = {
        let asset = &app.project.assets[ai];
        if let Some(tb) = &asset.thumb {
            Some(tb.clone())
        } else if let Some(im) = &asset.image {
            Some(im.clone())
        } else {
            None
        }
    };
    match img {
        Some(im) => {
            app.ui.c.blit_rgba(thumb, &im.rgba, im.w, im.h);
        }
        None => {
            let scene_img = {
                let asset = &app.project.assets[ai];
                if let Some(scene) = asset.scene {
                    Some(crate::engine::generate_scene(scene, 1.2, 96, 54, asset.tint))
                } else {
                    None
                }
            };
            match scene_img {
                Some(si) => {
                    app.ui.c.blit_rgba(thumb, &si.rgba, si.w, si.h);
                }
                None => {
                    // audio waveform placeholder
                    let is_audio = app.project.assets[ai].kind == AssetKind::Audio;
                    if is_audio {
                        let asset = app.project.assets[ai].clone();
                        draw_wave_badge(app, thumb, &asset);
                    } else {
                        app.ui.icon("image", Rect::new(thumb.cx() - 10.0, thumb.cy() - 10.0, 20.0, 20.0), t.text_mute);
                    }
                }
            }
        }
    }
    // duration badge
    let asset = &app.project.assets[ai];
    let label = crate::util::timecode(asset.duration, 30.0);
    let lw = app.ui.measure(fs::TINY, &label) + 8.0;
    app.ui.c.round_rect(Rect::new(thumb.right() - lw - 3.0, thumb.bottom() - 15.0, lw, 12.0), 2.0, Color::new(0, 0, 0, 170));
    app.ui.text(thumb.right() - lw - 0.0, thumb.bottom() - 5.5, fs::TINY, Color::hex(0xE8EDF5), &label);
    let name = asset.name.clone();
    let (shown, _) = app.ui.te.measure_elided(0, fs::TINY, &name, r.w - 10.0);
    app.ui.text(r.x + 5.0, r.bottom() - 8.0, fs::TINY, if selected { t.text } else { t.text_dim }, &shown);

    if hit.pressed {
        app.browser.selected_asset = Some(asset_id);
        app.timeline.dragging_asset = Some(asset_id);
    }
    if hit.double {
        let at = app.playhead;
        let ti = app.selected_track;
        app.insert_asset(asset_id, ti, at);
    }
}

fn draw_wave_badge(app: &mut App, r: Rect, asset: &crate::model::Asset) {
    let t = app.ui.theme.clone();
    let peaks = asset
        .audio
        .as_ref()
        .and_then(|a| a.peaks.clone())
        .unwrap_or_default();
    let mid = r.cy();
    let n = peaks.len().max(1);
    for i in 0..n {
        let x = r.x + 4.0 + (r.w - 8.0) * (i as f32 / n as f32);
        let h = (peaks.get(i).copied().unwrap_or(0.0)).max(0.06) * (r.h * 0.42);
        app.ui.c.fill_rect(Rect::new(x, mid - h, 1.6, h * 2.0), t.ok.fade(0.8));
    }
}

fn asset_row(app: &mut App, r: Rect, ai: usize) {
    let t = app.ui.theme.clone();
    let asset_id = app.project.assets[ai].id;
    let hit = app.ui.hit(&format!("asset-row-{}", asset_id), r, "");
    let selected = app.browser.selected_asset == Some(asset_id);
    app.ui.c.round_rect(r, 4.0, if selected { t.accent_soft } else if hit.hovered { t.hover.fade(0.8) } else { Color::new(0, 0, 0, 0) });
    let thumb = Rect::new(r.x + 4.0, r.y + 4.0, 52.0, r.h - 8.0);
    app.ui.c.round_rect(thumb, 3.0, Color::hex(0x101318));
    let asset = app.project.assets[ai].clone();
    if let Some(scene) = asset.scene {
        let si = crate::engine::generate_scene(scene, 1.0, 48, 28, asset.tint);
        app.ui.c.blit_rgba(thumb, &si.rgba, si.w, si.h);
    } else if let Some(im) = &asset.thumb {
        app.ui.c.blit_rgba(thumb, &im.rgba, im.w, im.h);
    } else if asset.kind == AssetKind::Audio {
        draw_wave_badge(app, thumb, &asset);
    }
    let name = asset.name.clone();
    let kind = asset.kind;
    let dur = crate::util::timecode(asset.duration, 30.0);
    let res = asset.resolution_label();
    let (shown, _) = app.ui.te.measure_elided(0, fs::SMALL, &name, r.w - 190.0);
    app.ui.text_left_center(thumb.right() + 8.0, r.y + 15.0, fs::SMALL, t.text, &shown);
    app.ui.text_left_center(thumb.right() + 8.0, r.y + 29.0, fs::TINY, t.text_mute, &format!("{} · {}", kind.label(), res));
    app.ui.text_right(r.right() - 10.0, r.cy(), fs::TINY, t.text_dim, &dur);
    if hit.pressed {
        app.browser.selected_asset = Some(asset_id);
        app.timeline.dragging_asset = Some(asset_id);
    }
    if hit.double {
        let at = app.playhead;
        let ti = app.selected_track;
        app.insert_asset(asset_id, ti, at);
    }
}

fn import_dialog(app: &mut App, r: Rect) {
    let t = app.ui.theme.clone();
    let box_r = Rect::new(r.x + 12.0, r.y + 96.0, r.w - 24.0, 232.0);
    app.ui.c.round_rect(box_r, 8.0, Color::hex(0x1E232B));
    app.ui.c.round_rect_stroke(box_r, 8.0, 1.0, t.border);
    app.ui.bold_left_center(box_r.x + 14.0, box_r.y + 22.0, fs::H2, t.text, "Import media");
    app.ui.text(box_r.x + 14.0, box_r.y + 42.0, fs::TINY, t.text_dim, "Enter a file or folder path (PNG, BMP, WAV)");
    let mut path = app.browser.import_path.clone();
    let fr = Rect::new(box_r.x + 14.0, box_r.y + 52.0, box_r.w - 28.0, 30.0);
    if app.ui.text_input("import-path", fr, &mut path, "/home/user/Videos") {
        app.browser.import_path = path.clone();
    }
    let go = Rect::new(box_r.x + 14.0, box_r.y + 92.0, 104.0, 28.0);
    if app.ui.button("import-go", go, "Import", 1, true) {
        app.import_media();
    }
    let cancel = Rect::new(go.right() + 8.0, go.y, 84.0, 28.0);
    if app.ui.button("import-cancel", cancel, "Cancel", 0, true) {
        app.browser.import_open = false;
    }
    app.ui.text(box_r.x + 14.0, box_r.y + 148.0, fs::TINY, t.text_mute, "Quick locations:");
    let mut y = box_r.y + 158.0;
    for (i, folder) in ["Videos", "Pictures", "Music"].iter().enumerate() {
        let home = std::env::var("HOME").unwrap_or_default();
        let p = format!("{}/{}", home, folder);
        let br = Rect::new(box_r.x + 14.0 + i as f32 * 0.0, y, box_r.w - 28.0, 22.0);
        let hit = app.ui.hit(&format!("q-{}", i), br, "");
        if hit.hovered {
            app.ui.c.round_rect(br, 3.0, t.hover.fade(0.7));
        }
        app.ui.icon("folder", Rect::new(br.x + 2.0, br.cy() - 7.0, 14.0, 14.0), t.text_dim);
        app.ui.text_left_center(br.x + 22.0, br.cy(), fs::TINY, t.text_dim, &p);
        if hit.clicked {
            app.browser.import_path = p;
        }
        y += 24.0;
    }
}

// ------------------------------------------------------------------ audio

fn audio_panel(app: &mut App, r: Rect) {
    let t = app.ui.theme.clone();
    panel_title(app, r, "Audio library", "Music beds, sound effects and voice");

    let rec = Rect::new(r.x + 10.0, r.y + 60.0, r.w - 20.0, 32.0);
    if app.ui.button_icon("record-voice", rec, "mic", "Record voiceover", 1, "Capture a voiceover into the selected audio track", true) {
        app.dispatch("voiceover");
    }
    let y = rec.bottom() + 10.0;
    let list = Rect::new(r.x + 6.0, y, r.w - 12.0, r.h - (y - r.y) - 10.0);
    app.ui.c.set_clip(list);
    let mut sy = 0.0;
    let audios: Vec<usize> = (0..app.project.assets.len())
        .filter(|i| app.project.assets[*i].kind == AssetKind::Audio)
        .collect();
    let content_h = audios.len() as f32 * 54.0 + 8.0;
    let mut scroll = app.browser.scroll;
    app.ui.scroll("audio-list", list, content_h, &mut scroll);
    app.browser.scroll = scroll;
    for ai in audios {
        let row = Rect::new(list.x, list.y + sy - app.browser.scroll, list.w, 50.0);
        sy += 54.0;
        if row.bottom() < list.y || row.y > list.bottom() {
            continue;
        }
        let asset_id = app.project.assets[ai].id;
        let hit = app.ui.hit(&format!("aud-{}", asset_id), row, "");
        let selected = app.browser.selected_asset == Some(asset_id);
        app.ui.c.round_rect(row, 5.0, if selected { t.accent_soft } else if hit.hovered { t.hover } else { Color::hex(0x1B1F26) });
        let badge = Rect::new(row.x + 6.0, row.y + 6.0, 38.0, row.h - 12.0);
        app.ui.c.round_rect(badge, 4.0, Color::hex(0x1D3B33));
        app.ui.icon("music", Rect::new(badge.cx() - 8.0, badge.cy() - 8.0, 16.0, 16.0), t.ok);
        let name = app.project.assets[ai].name.clone();
        let dur = crate::util::timecode(app.project.assets[ai].duration, 30.0);
        let (shown, _) = app.ui.te.measure_elided(0, fs::SMALL, &name, row.w - 130.0);
        app.ui.text_left_center(badge.right() + 8.0, row.y + 18.0, fs::SMALL, t.text, &shown);
        app.ui.text_left_center(badge.right() + 8.0, row.y + 33.0, fs::TINY, t.text_mute, &format!("Music · {}", dur));
        let play = Rect::new(row.right() - 34.0, row.cy() - 12.0, 24.0, 24.0);
        if app.ui.icon_button(&format!("aud-play-{}", asset_id), play, "play", "Preview audio", false) {
            app.dispatch(&format!("audition:{}", asset_id));
        }
        if hit.pressed {
            app.browser.selected_asset = Some(asset_id);
            app.timeline.dragging_asset = Some(asset_id);
        }
        if hit.double {
            let at = app.playhead;
            let ti = app.selected_track;
            app.insert_asset(asset_id, ti, at);
        }
    }
    app.ui.c.reset_clip();
    let _ = y;
}

// ------------------------------------------------------------------- text

fn text_panel(app: &mut App, r: Rect) {
    panel_title(app, r, "Text & titles", "Click a preset to add it at the playhead");
    let names = ["Big Title", "Subtitle", "Lower Third", "Chapter Number", "Call To Action", "Plain Text"];
    let descs = ["Bold opener", "Centered line", "Name + role", "Section marker", "Highlighted CTA", "Empty layer"];
    let list = Rect::new(r.x + 8.0, r.y + 66.0, r.w - 16.0, r.h - 76.0);
    let mut y = list.y;
    for (i, name) in names.iter().enumerate() {
        let card = Rect::new(list.x, y, list.w, 56.0);
        let hit = app.ui.hit(&format!("text-preset-{}", i), card, "");
        let tt = app.ui.theme.clone();
        app.ui.c.round_rect(card, 5.0, if hit.hovered { tt.hover } else { Color::hex(0x1B1F26) });
        let prev = Rect::new(card.x + 6.0, card.y + 6.0, 78.0, 44.0);
        app.ui.c.round_rect(prev, 3.0, Color::hex(0x0F1216));
        app.ui.bold_center(prev.cx(), prev.cy() + 1.0, if i == 0 { 15.0 } else { 11.0 }, tt.text, "Aa");
        app.ui.bold_left_center(prev.right() + 10.0, card.y + 20.0, fs::BODY, tt.text, name);
        app.ui.text_left_center(prev.right() + 10.0, card.y + 36.0, fs::TINY, tt.text_mute, descs[i]);
        if hit.clicked {
            let at = app.playhead;
            app.add_text_clip(i, at);
        }
        y += 62.0;
    }
}

// --------------------------------------------------------------- captions

fn captions_panel(app: &mut App, r: Rect) {
    let t = app.ui.theme.clone();
    panel_title(app, r, "Captions", "Subtitle track · editable cues");
    let gen = Rect::new(r.x + 10.0, r.y + 58.0, r.w - 20.0, 30.0);
    if app.ui.button_icon("caption-gen", gen, "captions", "Auto-caption from script", 1, "Generate timed caption cues from the transcript", true) {
        app.dispatch("autocaption");
    }
    let mut y = gen.bottom() + 8.0;
    app.ui.text_left_center(r.x + 12.0, y + 8.0, fs::TINY, t.text_mute, "CUES ON TIMELINE");
    y += 22.0;
    let mut cues: Vec<(usize, usize, usize)> = Vec::new();
    let mut cue_count = 0usize;
    for (ti, tr) in app.project.tracks.iter().enumerate() {
        if tr.kind == TrackKind::Caption {
            for (ci, _) in tr.clips.iter().enumerate() {
                cues.push((ti, ci, cue_count));
                cue_count += 1;
            }
        }
    }
    let cue_empty = cues.is_empty();
    let list = Rect::new(r.x + 8.0, y, r.w - 16.0, r.h - (y - r.y) - 8.0);
    app.ui.c.set_clip(list);
    let content_h = cues.len() as f32 * 62.0 + 8.0;
    let mut scroll = app.browser.scroll;
    app.ui.scroll("caption-list", list, content_h, &mut scroll);
    app.browser.scroll = scroll;
    let mut cy = 0.0;
    for (ti, ci, idx) in cues {
        let row = Rect::new(list.x, list.y + cy - app.browser.scroll, list.w, 58.0);
        cy += 62.0;
        if row.bottom() < list.y || row.y > list.bottom() {
            continue;
        }
        let clip = &app.project.tracks[ti].clips[ci];
        let clip_id = clip.id;
        let text = clip.text.content.clone();
        let start = clip.start;
        let end = clip.end();
        let selected = app.selected == Some(clip_id);
        let hit = app.ui.hit(&format!("cue-{}", clip_id), row, "");
        app.ui.c.round_rect(row, 5.0, if selected { t.accent_soft } else if hit.hovered { t.hover } else { Color::hex(0x1B1F26) });
        app.ui.text_left_center(row.x + 8.0, row.y + 16.0, fs::TINY, t.accent, &format!("#{} · {}", idx + 1, crate::util::timecode(start, app.project.fps)));
        let end_label = format!("- {}", crate::util::timecode(end, app.project.fps));
        let ew = app.ui.measure(fs::TINY, &end_label);
        app.ui.text_left_center(row.right() - 8.0 - ew, row.y + 16.0, fs::TINY, t.text_mute, &end_label);
        let (shown, _) = app.ui.te.measure_elided(0, fs::SMALL, &text, row.w - 20.0);
        app.ui.text_left_center(row.x + 8.0, row.y + 36.0, fs::SMALL, t.text, &shown);
        if hit.clicked {
            app.select(Some(clip_id));
            app.set_playhead(start + 0.05);
        }
        if hit.double {
            app.select(Some(clip_id));
            app.insp.tab = 0;
        }
    }
    app.ui.c.reset_clip();
    if cue_empty {
        app.ui.text_left_center(r.x + 14.0, r.y + 140.0, fs::SMALL, t.text_mute, "No cues yet");
        app.ui.text_left_center(r.x + 14.0, r.y + 158.0, fs::TINY, t.text_mute, "Generate captions or add a caption clip");
    }
}

// ---------------------------------------------------------------- presets

pub const EFFECTS: [(&str, &str, u32); 8] = [
    ("Film Grain", "grain", 0xF0A24C),
    ("Light Leak", "effects", 0xFFB45A),
    ("Glitch", "effects", 0x7BE0FF),
    ("Bloom", "effects", 0xFF8AC0),
    ("Vignette", "effects", 0x8A93A0),
    ("Chromatic", "effects", 0x6CD2FF),
    ("Blur Focus", "effects", 0x9B8CFF),
    ("Sharpen", "effects", 0x6BE2A8),
];

pub const TRANSITIONS: [(&str, &str, u32); 8] = [
    ("Cross Fade", "transitions", 0x4CC2FF),
    ("Dip to Black", "transitions", 0x8A93A0),
    ("Slide Up", "transitions", 0x8CD46A),
    ("Whip Pan", "transitions", 0xFFC24C),
    ("Zoom Blur", "transitions", 0x9B8CFF),
    ("Fade Out", "transitions", 0xFF8AC0),
    ("Spin", "transitions", 0x6CD2FF),
    ("Push Left", "transitions", 0x6BE2A8),
];

pub const STICKERS: [(&str, &str, u32); 8] = [
    ("Circle", "stickers", 0xFF6B6B),
    ("Square", "stickers", 0x4CC2FF),
    ("Star", "stickers", 0xFFD166),
    ("Triangle", "stickers", 0x6BE2A8),
    ("Ring", "stickers", 0xC59BFF),
    ("Diamond", "stickers", 0x7BE0FF),
    ("Bar", "stickers", 0xFF9F6B),
    ("Dot Grid", "stickers", 0x9AA4B2),
];

pub const TEMPLATES: [(&str, &str, &str); 4] = [
    ("Neon Intro", "Bold title + riser", "tpl-intro"),
    ("Lower Third Pack", "Name plate + accent", "tpl-lower"),
    ("Caption Style A", "Clean white subtitles", "tpl-captions"),
    ("End Card", "Logo + subscribe", "tpl-end"),
];

fn grid_of_presets(app: &mut App, r: Rect, items: &[(&str, &str, u32)], action_prefix: &str, cols: usize) {
    let t = app.ui.theme.clone();
    let card_w = (r.w - 12.0 - (cols as f32 - 1.0) * 8.0) / cols as f32;
    let card_h = card_w * 0.82;
    let list = Rect::new(r.x + 6.0, r.y + 62.0, r.w - 12.0, r.h - 72.0);
    app.ui.c.set_clip(list);
    let rows = (items.len() + cols - 1) / cols;
    let content_h = rows as f32 * (card_h + 10.0) + 8.0;
    let mut scroll = app.browser.scroll;
    app.ui.scroll("preset-grid", list, content_h, &mut scroll);
    app.browser.scroll = scroll;
    for (i, (name, icon, col)) in items.iter().enumerate() {
        let cx = i % cols;
        let cy = i / cols;
        let x = list.x + cx as f32 * (card_w + 8.0);
        let y = list.y + cy as f32 * (card_h + 10.0) - app.browser.scroll;
        let card = Rect::new(x, y, card_w, card_h);
        if card.bottom() < list.y || card.y > list.bottom() {
            continue;
        }
        let hit = app.ui.hit(&format!("{}-{}", action_prefix, i), card, name);
        let c = Color::hex(*col);
        app.ui.c.round_rect(card, 5.0, if hit.hovered { t.hover } else { Color::hex(0x1B1F26) });
        let art = Rect::new(card.x + 5.0, card.y + 5.0, card.w - 10.0, card.h - 30.0);
        app.ui.c.round_rect(art, 3.0, c.fade(0.16));
        app.ui.icon(icon, Rect::new(art.cx() - 11.0, art.cy() - 11.0, 22.0, 22.0), c);
        let (shown, _) = app.ui.te.measure_elided(0, fs::TINY, name, card.w - 8.0);
        app.ui.text_center(card.cx(), card.bottom() - 9.0, fs::TINY, t.text_dim, &shown);
        if hit.clicked {
            app.dispatch(&format!("{}:{}", action_prefix, name));
        }
    }
    app.ui.c.reset_clip();
}

fn effects_panel(app: &mut App, r: Rect) {
    panel_title(app, r, "Effects", "Applied to the selected clip");
    grid_of_presets(app, r, &EFFECTS, "effect", 2);
}

fn transitions_panel(app: &mut App, r: Rect) {
    panel_title(app, r, "Transitions", "Drop on a clip to animate its entrance");
    grid_of_presets(app, r, &TRANSITIONS, "transition", 2);
}

fn filters_panel(app: &mut App, r: Rect) {
    panel_title(app, r, "Filters", "Colour looks");
    let t = app.ui.theme.clone();
    let list = Rect::new(r.x + 8.0, r.y + 62.0, r.w - 16.0, r.h - 72.0);
    app.ui.c.set_clip(list);
    let presets = app.project.color_presets.clone();
    let mut y = 0.0;
    for (i, (name, f)) in presets.iter().enumerate() {
        let card = Rect::new(list.x, list.y + y, list.w, 54.0);
        y += 60.0;
        if card.bottom() < list.y || card.y > list.bottom() {
            continue;
        }
        let hit = app.ui.hit(&format!("filter-preset-{}", i), card, "");
        app.ui.c.round_rect(card, 5.0, if hit.hovered { t.hover } else { Color::hex(0x1B1F26) });
        let prev = Rect::new(card.x + 6.0, card.y + 6.0, 72.0, 42.0);
        let g = crate::engine::generate_scene(crate::model::Scene::Gradient, 0.0, 60, 34, [120, 90, 60]);
        let mut im = g;
        crate::engine::apply_filters(&mut im, f);
        app.ui.c.blit_rgba(prev, &im.rgba, im.w, im.h);
        app.ui.bold_left_center(prev.right() + 10.0, card.y + 20.0, fs::BODY, t.text, name);
        app.ui.text_left_center(prev.right() + 10.0, card.y + 36.0, fs::TINY, t.text_mute, "Click to apply");
        if hit.clicked {
            app.dispatch(&format!("color:{}", name));
        }
    }
    app.ui.c.reset_clip();
}

fn stickers_panel(app: &mut App, r: Rect) {
    panel_title(app, r, "Stickers & shapes", "Vector overlays with blend control");
    grid_of_presets(app, r, &STICKERS, "sticker", 2);
}

fn templates_panel(app: &mut App, r: Rect) {
    let t = app.ui.theme.clone();
    panel_title(app, r, "Templates", "Ready-made edit blocks");
    let mut y = r.y + 62.0;
    for (i, (name, desc, _action)) in TEMPLATES.iter().enumerate() {
        let card = Rect::new(r.x + 8.0, y, r.w - 16.0, 64.0);
        let hit = app.ui.hit(&format!("tpl-{}", i), card, "");
        app.ui.c.round_rect(card, 5.0, if hit.hovered { t.hover } else { Color::hex(0x1B1F26) });
        let art = Rect::new(card.x + 6.0, card.y + 6.0, 86.0, 52.0);
        let grad = crate::engine::generate_scene(crate::model::Scene::NeonGrid, 2.0, 60, 36, [90, 200, 255]);
        app.ui.c.blit_rgba(art, &grad.rgba, grad.w, grad.h);
        app.ui.bold_left_center(art.right() + 10.0, card.y + 24.0, fs::BODY, t.text, name);
        app.ui.text_left_center(art.right() + 10.0, card.y + 42.0, fs::TINY, t.text_mute, desc);
        if hit.clicked {
            app.dispatch(&format!("template:{}", i));
        }
        y += 70.0;
    }
}

fn panel_title(app: &mut App, r: Rect, title: &str, sub: &str) {
    let t = app.ui.theme.clone();
    app.ui.bold_left_center(r.x + 12.0, r.y + 20.0, fs::H2, t.text, title);
    app.ui.text_left_center(r.x + 12.0, r.y + 38.0, fs::TINY, t.text_mute, sub);
    app.ui.c.fill_rect(Rect::new(r.x + 10.0, r.y + 50.0, r.w - 20.0, 1.0), t.border_soft);
}
