//! Immediate-mode UI toolkit: input handling, widgets, menus and overlays.

pub mod browser;
pub mod export;
pub mod icons;
pub mod inspector;
pub mod overlays;
pub mod preview;
pub mod scopes;
pub mod theme;
pub mod timeline;
pub mod topbar;

use crate::font::TextEngine;
use crate::render::canvas::{Canvas, Color, Rect};
use theme::{font as fsize, Theme};

use self::icons::icon as draw_icon;

// ------------------------------------------------------------------ input

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyCode {
    Char(char),
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Backspace,
    Delete,
    Enter,
    Escape,
    Tab,
    Space,
    F1,
    F2,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Mods {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

#[derive(Clone, Debug)]
pub struct KeyEvent {
    pub code: KeyCode,
    pub mods: Mods,
}

#[derive(Clone, Debug)]
pub struct Input {
    pub mouse: (f32, f32),
    pub left_down: bool,
    pub left_pressed: bool,
    pub left_released: bool,
    pub right_pressed: bool,
    pub middle_pressed: bool,
    pub scroll: f32,
    pub scroll_x: f32,
    pub keys: Vec<KeyEvent>,
    pub mods: Mods,
    pub dt: f32,
    pub time: f64,
    pub double_click: bool,
    pub win_w: f32,
    pub win_h: f32,
}

impl Default for Input {
    fn default() -> Self {
        Input {
            mouse: (-100.0, -100.0),
            left_down: false,
            left_pressed: false,
            left_released: false,
            right_pressed: false,
            middle_pressed: false,
            scroll: 0.0,
            scroll_x: 0.0,
            keys: Vec::new(),
            mods: Mods::default(),
            dt: 0.016,
            time: 0.0,
            double_click: false,
            win_w: 1600.0,
            win_h: 950.0,
        }
    }
}

impl Input {
    pub fn end_frame(&mut self) {
        self.left_pressed = false;
        self.left_released = false;
        self.right_pressed = false;
        self.middle_pressed = false;
        self.scroll = 0.0;
        self.scroll_x = 0.0;
        self.keys.clear();
        self.double_click = false;
    }

    pub fn key(&self, code: KeyCode) -> Option<Mods> {
        self.keys.iter().find(|k| k.code == code).map(|k| k.mods)
    }

    pub fn pressed(&self, code: KeyCode) -> bool {
        self.keys.iter().any(|k| k.code == code)
    }

    pub fn ctrl(&self, code: KeyCode) -> bool {
        self.keys.iter().any(|k| k.code == code && k.mods.ctrl)
    }

    pub fn typed(&self) -> Option<char> {
        for k in &self.keys {
            if let KeyCode::Char(c) = k.code {
                if !k.mods.ctrl && !k.mods.alt {
                    return Some(c);
                }
            }
        }
        None
    }
}

// ----------------------------------------------------------------- popups

#[derive(Clone)]
pub struct MenuItem {
    pub label: String,
    pub action: String,
    pub hint: String,
    pub icon: String,
    pub enabled: bool,
    pub checked: bool,
    pub danger: bool,
    pub separator: bool,
    pub swatch: Option<Color>,
}

impl MenuItem {
    pub fn new(label: &str) -> MenuItem {
        MenuItem {
            label: label.to_string(),
            action: String::new(),
            hint: String::new(),
            icon: String::new(),
            enabled: true,
            checked: false,
            danger: false,
            separator: false,
            swatch: None,
        }
    }
    pub fn hint(mut self, h: &str) -> MenuItem {
        self.hint = h.to_string();
        self
    }
    pub fn icon(mut self, i: &str) -> MenuItem {
        self.icon = i.to_string();
        self
    }
    pub fn checked(mut self, v: bool) -> MenuItem {
        self.checked = v;
        self
    }
    pub fn disabled(mut self, v: bool) -> MenuItem {
        self.enabled = !v;
        self
    }
    pub fn danger(mut self) -> MenuItem {
        self.danger = true;
        self
    }
    pub fn act(mut self, a: &str) -> MenuItem {
        self.action = a.to_string();
        self
    }
    pub fn sep() -> MenuItem {
        let mut m = MenuItem::new("");
        m.separator = true;
        m.enabled = false;
        m
    }
}

pub struct Menu {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub items: Vec<MenuItem>,
    pub title: String,
}

pub struct MenuResult {
    pub id: String,
    pub index: usize,
    pub action: String,
}

pub struct Tooltip {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub since: f64,
}

#[derive(Clone)]
pub struct Toast {
    pub text: String,
    pub kind: u8,
    pub born: f64,
}

// -------------------------------------------------------------- ui state

#[derive(Default)]
pub struct Drag {
    pub active: bool,
    pub id: String,
    pub start_mouse: (f32, f32),
    pub mouse: (f32, f32),
    pub start_value: f32,
    pub extra: f32,
    pub mode: u8,
}

pub struct UiState {
    pub hot: String,
    pub active: String,
    pub drag: Drag,
    pub mouse_start: (f32, f32),
    pub mouse_down_pos: (f32, f32),
    pub menu: Option<Menu>,
    pub menu_result: Option<MenuResult>,
    pub tooltip: Option<Tooltip>,
    pub toasts: Vec<Toast>,
    pub focus: String,
    pub edit_buf: String,
    pub edit_caret: usize,
    pub edit_commit: bool,
    pub scroll_capture: bool,
    pub frame: u64,
    pub last_click: f64,
    pub last_click_pos: (f32, f32),
    pub double_click: bool,
    pub dialog: Option<String>,
    pub hover_hint: Option<(String, Color)>,
    pub modal_hover: bool,
    pub modal_block: Option<Rect>,
    pub edit_began: bool,
    pub cursor: u8,
}

impl Default for UiState {
    fn default() -> Self {
        UiState {
            hot: String::new(),
            active: String::new(),
            drag: Drag::default(),
            mouse_start: (0.0, 0.0),
            mouse_down_pos: (0.0, 0.0),
            menu: None,
            menu_result: None,
            tooltip: None,
            toasts: Vec::new(),
            focus: String::new(),
            edit_buf: String::new(),
            edit_caret: 0,
            edit_commit: false,
            scroll_capture: false,
            frame: 0,
            last_click: -10.0,
            last_click_pos: (0.0, 0.0),
            double_click: false,
            dialog: None,
            hover_hint: None,
            modal_hover: false,
            modal_block: None,
            edit_began: false,
            cursor: 0,
        }
    }
}

// --------------------------------------------------------------------- Ui

pub struct Ui {
    pub c: Canvas,
    pub te: TextEngine,
    pub input: Input,
    pub st: UiState,
    pub theme: Theme,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Hit {
    pub hovered: bool,
    pub pressed: bool,
    pub down: bool,
    pub released: bool,
    pub clicked: bool,
    pub double: bool,
    pub dragging: bool,
}

impl Ui {
    pub fn new(w: i32, h: i32, accent: [u8; 3]) -> Ui {
        Ui {
            c: Canvas::new(w, h),
            te: TextEngine::new(),
            input: Input::default(),
            st: UiState::default(),
            theme: Theme::with_accent(accent),
        }
    }

    // ------------------------------------------------------------ drawing

    pub fn text(&mut self, x: f32, y: f32, size: f32, color: Color, s: &str) -> f32 {
        let font = if size >= 12.5 { 0 } else { 0 };
        self.c.text(&mut self.te, font, size, x, y, s, color)
    }

    pub fn text_font(&mut self, font: u8, x: f32, y: f32, size: f32, color: Color, s: &str) -> f32 {
        self.c.text(&mut self.te, font, size, x, y, s, color)
    }

    pub fn bold(&mut self, x: f32, y: f32, size: f32, color: Color, s: &str) -> f32 {
        self.c.text(&mut self.te, 1, size, x, y, s, color)
    }

    pub fn mono(&mut self, x: f32, y: f32, size: f32, color: Color, s: &str) -> f32 {
        self.c.text(&mut self.te, 2, size, x, y, s, color)
    }

    pub fn measure(&mut self, size: f32, s: &str) -> f32 {
        self.te.measure(0, size, s)
    }

    pub fn measure_bold(&mut self, size: f32, s: &str) -> f32 {
        self.te.measure(1, size, s)
    }

    pub fn measure_font(&mut self, font: u8, size: f32, s: &str) -> f32 {
        self.te.measure(font, size, s)
    }

    pub fn text_left_center(&mut self, x: f32, cy: f32, size: f32, color: Color, s: &str) {
        let asc = self.te.ascent(0, size);
        let desc = self.te.face(0).descent_ratio() * size;
        let y = cy + (asc - desc) * 0.5 - desc * 0.15;
        self.text(x, y, size, color, s);
    }

    pub fn bold_left_center(&mut self, x: f32, cy: f32, size: f32, color: Color, s: &str) {
        let asc = self.te.ascent(1, size);
        let desc = self.te.face(1).descent_ratio() * size;
        let y = cy + (asc - desc) * 0.5 - desc * 0.15;
        self.bold(x, y, size, color, s);
    }

    pub fn text_center(&mut self, cx: f32, cy: f32, size: f32, color: Color, s: &str) {
        let w = self.measure(size, s);
        self.text_left_center(cx - w * 0.5, cy, size, color, s);
    }

    pub fn bold_center(&mut self, cx: f32, cy: f32, size: f32, color: Color, s: &str) {
        let w = self.measure_bold(size, s);
        self.bold_left_center(cx - w * 0.5, cy, size, color, s);
    }

    pub fn text_right(&mut self, rx: f32, cy: f32, size: f32, color: Color, s: &str) {
        let w = self.measure(size, s);
        self.text_left_center(rx - w, cy, size, color, s);
    }

    pub fn icon(&mut self, name: &str, rect: Rect, color: Color) {
        draw_icon(&mut self.c, name, rect, color);
    }

    pub fn icon_c(&mut self, name: &str, cx: f32, cy: f32, size: f32, color: Color) {
        draw_icon(&mut self.c, name, Rect::new(cx - size * 0.5, cy - size * 0.5, size, size), color);
    }

    // ------------------------------------------------------- interactions

    pub fn begin_frame(&mut self, input: Input) {
        self.st.frame += 1;
        self.st.hot.clear();
        self.st.hover_hint = None;
        self.st.cursor = 0;
        self.input = input;
        // double click detection
        let dbl = self.input.left_pressed && self.input.time - self.st.last_click < 0.32
            && (self.input.mouse.0 - self.st.last_click_pos.0).abs() < 6.0
            && (self.input.mouse.1 - self.st.last_click_pos.1).abs() < 6.0;
        self.st.double_click = dbl;
        if self.input.left_pressed {
            if !dbl {
                self.st.last_click = self.input.time;
                self.st.last_click_pos = self.input.mouse;
            } else {
                self.st.last_click = -10.0;
            }
        }
        if !self.input.left_down {
            if !self.st.active.is_empty() {
                self.st.active.clear();
                self.st.drag.active = false;
            }
        }
        self.c.reset_clip();
    }

    /// Register a widget's hit area.
    pub fn hit(&mut self, id: &str, rect: Rect, tooltip: &str) -> Hit {
        let m = self.input.mouse;
        let mut inside = rect.contains(m.0, m.1) && !self.st.modal_hover;
        if let Some(block) = self.st.modal_block {
            if !block.contains(m.0, m.1) {
                inside = false;
            }
        }
        if inside {
            self.st.hot = id.to_string();
            if !tooltip.is_empty() {
                self.st.hover_hint = Some((tooltip.to_string(), self.theme.text));
            }
        }
        let is_active = self.st.active == id;
        let pressed = inside && self.input.left_pressed;
        if pressed {
            self.st.active = id.to_string();
            self.st.mouse_start = m;
            self.st.drag = Drag {
                active: true,
                id: id.to_string(),
                start_mouse: m,
                mouse: m,
                start_value: 0.0,
                extra: 0.0,
                mode: 0,
            };
        }
        let down = (is_active || pressed) && self.input.left_down;
        let released = is_active && self.input.left_released;
        let dragging = is_active && self.input.left_down && (m.0 - self.st.mouse_start.0).abs()
            + (m.1 - self.st.mouse_start.1).abs()
            > 2.0;
        Hit {
            hovered: inside,
            pressed,
            down,
            released,
            clicked: inside && self.input.left_released && self.st.active == id,
            dragging,
            double: inside && self.st.double_click,
        }
    }

    pub fn set_cursor(&mut self, kind: u8) {
        if kind > self.st.cursor {
            self.st.cursor = kind;
        }
    }

    // ------------------------------------------------------------ widgets

    pub fn button_rect(&self, r: Rect) -> Rect {
        r
    }

    /// Generic text button. `kind`: 0 = secondary, 1 = primary, 2 = ghost, 3 = danger
    pub fn button(&mut self, id: &str, r: Rect, label: &str, kind: u8, enabled: bool) -> bool {
        let hit = self.hit(id, r, "");
        let t = self.theme.clone();
        let (mut bg, mut fg, border) = match kind {
            1 => (t.accent_deep, Color::rgb(6, 20, 30), t.accent),
            2 => (Color::new(0, 0, 0, 0), t.text_dim, Color::new(0, 0, 0, 0)),
            3 => (Color::hex(0x3A2226), t.danger, Color::hex(0x5A2E33)),
            _ => (t.elevated, t.text, t.border),
        };
        if !enabled {
            bg = bg.fade(0.5);
            fg = fg.fade(0.4);
        } else if hit.pressed {
            bg = bg.darken(0.18);
        } else if hit.hovered {
            bg = bg.lighten(0.08);
        }
        if bg.a > 0 {
            self.c.round_rect(r, 4.0, bg);
        }
        if border.a > 0 && kind == 0 {
            self.c.round_rect_stroke(r, 4.0, 1.0, border);
        }
        if kind == 1 && hit.hovered {
            self.c.round_rect(r, 4.0, t.accent_deep.lighten(0.06));
        }
        let tw = self.measure_bold(fsize::BODY, label);
        self.bold_left_center(r.cx() - tw * 0.5, r.cy(), fsize::BODY, fg, label);
        hit.clicked && enabled
    }

    pub fn button_icon(
        &mut self,
        id: &str,
        r: Rect,
        name: &str,
        label: &str,
        kind: u8,
        tooltip: &str,
        enabled: bool,
    ) -> bool {
        let hit = self.hit(id, r, tooltip);
        let t = self.theme.clone();
        let (mut bg, fg) = match kind {
            1 => (t.accent_deep, Color::rgb(8, 24, 34)),
            3 => (Color::hex(0x3A2226), t.danger),
            _ => (t.elevated, t.text),
        };
        if !enabled {
            bg = bg.fade(0.45);
        } else if hit.pressed {
            bg = bg.darken(0.2);
        } else if hit.hovered {
            bg = bg.lighten(0.09);
        }
        self.c.round_rect(r, 4.0, bg);
        let icon_size = 15.0;
        let label_w = if label.is_empty() { 0.0 } else { self.measure_bold(fsize::BODY, label) };
        let total = icon_size + if label.is_empty() { 0.0 } else { 6.0 + label_w };
        let x0 = r.cx() - total * 0.5;
        self.icon(name, Rect::new(x0, r.cy() - icon_size * 0.5, icon_size, icon_size), fg);
        if !label.is_empty() {
            self.bold_left_center(x0 + icon_size + 6.0, r.cy(), fsize::BODY, fg, label);
        }
        hit.clicked && enabled
    }

    /// Square icon-only button.
    pub fn icon_button(&mut self, id: &str, r: Rect, name: &str, tooltip: &str, active: bool) -> bool {
        self.icon_button_state(id, r, name, tooltip, active, true)
    }

    pub fn icon_button_state(
        &mut self,
        id: &str,
        r: Rect,
        name: &str,
        tooltip: &str,
        active: bool,
        enabled: bool,
    ) -> bool {
        let hit = self.hit(id, r, tooltip);
        let t = self.theme.clone();
        let mut fg = if active { t.accent } else { t.text_dim };
        if !enabled {
            fg = fg.fade(0.35);
        } else if hit.hovered {
            fg = t.text;
        }
        if active {
            self.c.round_rect(r, 4.0, t.accent_soft);
        } else if hit.hovered {
            self.c.round_rect(r, 4.0, t.hover.fade(0.7));
        }
        let s = (r.w.min(r.h) * 0.62).min(18.0);
        self.icon(name, Rect::new(r.cx() - s * 0.5, r.cy() - s * 0.5, s, s), fg);
        hit.clicked && enabled
    }

    /// Horizontal slider with label + numeric field. Returns true while changed.
    pub fn slider(
        &mut self,
        id: &str,
        label: &str,
        v: &mut f32,
        min: f32,
        max: f32,
        step: f32,
        unit: &str,
        decimals: usize,
        indent: f32,
        width: f32,
        y: f32,
        x: f32,
    ) -> bool {
        let row_h = 24.0;
        let label_w = 86.0;
        self.text_left_center(x + indent, y + row_h * 0.5, fsize::SMALL, self.theme.text_dim, label);
        let track_x = x + indent + label_w;
        let field_w = 54.0;
        let track_w = (width - indent - label_w - field_w - 8.0).max(24.0);
        let track = Rect::new(track_x, y + row_h * 0.5 - 2.0, track_w, 4.0);
        let hit = self.hit(&format!("{}-track", id), track.inset(-7.0), "");
        if hit.hovered {
            self.set_cursor(2);
        }
        let t = self.theme.clone();
        self.c.round_rect(track, 2.0, Color::hex(0x30363F));
        let frac = ((*v - min) / (max - min)).clamp(0.0, 1.0);
        if frac > 0.001 {
            self.c.round_rect(
                Rect::new(track.x, track.y, track.w * frac, track.h),
                2.0,
                t.accent_deep,
            );
        }
        let knob_x = track.x + track.w * frac;
        let knob_col = if hit.hovered || self.st.active == format!("{}-track", id) {
            t.accent
        } else {
            Color::hex(0xBFD4E6)
        };
        self.c.circle(knob_x, track.cy(), if hit.hovered { 5.0 } else { 4.0 }, knob_col);
        let mut changed = false;
        if (hit.down || hit.pressed) && self.input.left_down {
            let rel = ((self.input.mouse.0 - track.x) / track.w).clamp(0.0, 1.0);
            let nv = min + (max - min) * rel;
            let nv = if step > 0.0 { (nv / step).round() * step } else { nv };
            if (nv - *v).abs() > 1e-6 {
                *v = nv;
                changed = true;
                if !self.st.edit_began {
                    self.st.edit_began = true;
                }
            }
        }
        // numeric field
        let fx = track.right() + 8.0;
        let fr = Rect::new(fx, y + 2.0, field_w, row_h - 4.0);
        let fhit = self.hit(&format!("{}-field", id), fr, "Click to type a value");
        let focused = self.st.focus == format!("{}-field", id);
        let bg = if focused { Color::hex(0x1B2A38) } else if fhit.hovered { t.hover } else { Color::hex(0x22262D) };
        self.c.round_rect(fr, 3.0, bg);
        if focused {
            self.c.round_rect_stroke(fr, 3.0, 1.0, t.accent_deep);
            let txt = self.st.edit_buf.clone();
            let w = self.measure(fsize::SMALL, &txt);
            self.text(fr.x + 6.0, fr.cy() + 4.0, fsize::SMALL, t.text, &txt);
            if ((self.input.time * 2.0) as i64) % 2 == 0 {
                self.c.fill_rect(Rect::new(fr.x + 7.0 + w, fr.y + 5.0, 1.0, fr.h - 10.0), t.accent);
            }
            if self.input.pressed(KeyCode::Escape) {
                self.st.focus.clear();
            }
            if self.input.pressed(KeyCode::Enter) || self.input.pressed(KeyCode::Tab) {
                if let Ok(nv) = self.st.edit_buf.trim().parse::<f32>() {
                    *v = nv.clamp(min - (max - min) * 0.5, max + (max - min) * 0.5);
                    changed = true;
                }
                self.st.focus.clear();
            }
            if self.input.pressed(KeyCode::Backspace) {
                self.st.edit_buf.pop();
            }
            if let Some(ch) = self.input.typed() {
                if ch.is_ascii_digit() || ch == '.' || ch == '-' {
                    if self.st.edit_buf.len() < 9 {
                        self.st.edit_buf.push(ch);
                    }
                }
            }
        } else if fhit.clicked {
            self.st.focus = format!("{}-field", id);
            self.st.edit_buf = if decimals == 0 {
                format!("{}", v.round() as i64)
            } else {
                format!("{:.*}", decimals, v)
            };
            self.st.edit_began = true;
        } else {
            let txt = if decimals == 0 {
                format!("{}{}", v.round() as i64, unit)
            } else {
                format!("{:.*}{}", decimals, v, unit)
            };
            let w = self.measure(fsize::SMALL, &txt);
            self.text(fr.cx() - w * 0.5, fr.cy() + 4.0, fsize::SMALL, t.text_dim, &txt);
        }
        changed
    }

    /// Compact numeric entry used in dense property grids.
    pub fn num_field(
        &mut self,
        id: &str,
        r: Rect,
        v: &mut f32,
        min: f32,
        max: f32,
        step: f32,
        decimals: usize,
        suffix: &str,
    ) -> bool {
        let t = self.theme.clone();
        let hit = self.hit(id, r, "");
        let focused = self.st.focus == id;
        let bg = if focused { Color::hex(0x1B2A38) } else if hit.hovered { t.hover } else { Color::hex(0x1F232A) };
        self.c.round_rect(r, 3.0, bg);
        self.c.round_rect_stroke(r, 3.0, 1.0, if focused { t.accent_deep } else { t.border_soft });
        let mut changed = false;
        if focused {
            let txt = self.st.edit_buf.clone();
            self.text(r.x + 6.0, r.cy() + 4.0, fsize::SMALL, t.text, &txt);
            if ((self.input.time * 2.0) as i64) % 2 == 0 {
                let w = self.measure(fsize::SMALL, &txt);
                self.c.fill_rect(Rect::new(r.x + 7.0 + w, r.y + 4.0, 1.0, r.h - 8.0), t.accent);
            }
            if self.input.pressed(KeyCode::Enter) || self.input.pressed(KeyCode::Tab) {
                if let Ok(nv) = self.st.edit_buf.trim().trim_end_matches(suffix).parse::<f32>() {
                    *v = nv.clamp(min, max);
                    changed = true;
                }
                self.st.focus.clear();
            }
            if self.input.pressed(KeyCode::Escape) {
                self.st.focus.clear();
            }
            if self.input.pressed(KeyCode::Backspace) {
                self.st.edit_buf.pop();
            }
            if let Some(ch) = self.input.typed() {
                if ch.is_ascii_digit() || ch == '.' || ch == '-' {
                    if self.st.edit_buf.len() < 9 {
                        self.st.edit_buf.push(ch);
                    }
                }
            }
        } else {
            let txt = if decimals == 0 {
                format!("{}{}", v.round() as i64, suffix)
            } else {
                format!("{:.*}{}", decimals, v, suffix)
            };
            self.text(r.x + 6.0, r.cy() + 4.0, fsize::SMALL, t.text, &txt);
            if hit.clicked {
                self.st.focus = id.to_string();
                self.st.edit_buf = format!("{:.*}", decimals, v);
                self.st.edit_began = true;
            }
        }
        // drag to scrub
        let drag_id = format!("{}-drag", id);
        let dhit = self.hit(&drag_id, r, "");
        if dhit.hovered {
            self.set_cursor(2);
        }
        if (dhit.down || dhit.pressed) && !focused && self.input.left_down {
            let dx = self.input.mouse.0 - self.st.mouse_start.0;
            let nv = (*v + dx * step).clamp(min, max);
            if (nv - *v).abs() > 1e-6 {
                *v = nv;
                changed = true;
            }
        }
        changed
    }

    pub fn toggle(&mut self, id: &str, r: Rect, on: &mut bool, label: &str) -> bool {
        let hit = self.hit(id, r, label);
        let t = self.theme.clone();
        let w = 30.0;
        let h = 16.0;
        let sw = Rect::new(r.right() - w, r.cy() - h * 0.5, w, h);
        if !label.is_empty() {
            self.text_left_center(r.x, r.cy(), fsize::SMALL, t.text_dim, label);
        }
        self.c.round_rect(sw, h * 0.5, if *on { t.accent_deep } else { Color::hex(0x353B45) });
        let knob_x = if *on { sw.right() - h * 0.5 - 1.5 } else { sw.x + h * 0.5 + 1.5 };
        self.c.circle(knob_x, sw.cy(), h * 0.5 - 2.0, if *on { t.accent } else { Color::hex(0x8A93A0) });
        if hit.clicked {
            *on = !*on;
            return true;
        }
        false
    }

    pub fn checkbox(&mut self, id: &str, r: Rect, on: &mut bool, label: &str) -> bool {
        let hit = self.hit(id, r, "");
        let t = self.theme.clone();
        let box_r = Rect::new(r.x, r.cy() - 7.0, 14.0, 14.0);
        self.c.round_rect(box_r, 3.0, if *on { t.accent_deep } else { Color::hex(0x24282F) });
        self.c.round_rect_stroke(box_r, 3.0, 1.0, if *on { t.accent } else { t.border });
        if *on {
            self.icon("check", box_r.inset(2.0), Color::rgb(10, 24, 34));
        }
        self.text_left_center(r.x + 20.0, r.cy(), fsize::SMALL, t.text, label);
        if hit.clicked {
            *on = !*on;
            return true;
        }
        false
    }

    pub fn text_input(&mut self, id: &str, r: Rect, text: &mut String, placeholder: &str) -> bool {
        let hit = self.hit(id, r, "");
        let t = self.theme.clone();
        let focused = self.st.focus == id;
        let bg = if focused { Color::hex(0x141A21) } else if hit.hovered { t.hover } else { Color::hex(0x1B1F25) };
        self.c.round_rect(r, 4.0, bg);
        self.c.round_rect_stroke(r, 4.0, 1.0, if focused { t.accent_deep } else { t.border });
        let mut changed = false;
        if hit.clicked {
            self.st.focus = id.to_string();
            self.st.edit_buf = text.clone();
            self.st.edit_caret = self.st.edit_buf.chars().count();
            self.st.edit_began = true;
        }
        if focused {
            if self.input.pressed(KeyCode::Escape) {
                self.st.focus.clear();
            }
            if self.input.pressed(KeyCode::Backspace) {
                self.st.edit_buf.pop();
                changed = true;
            }
            if self.input.pressed(KeyCode::Enter) {
                self.st.focus.clear();
            }
            if let Some(ch) = self.input.typed() {
                if self.st.edit_buf.len() < 120 {
                    self.st.edit_buf.push(ch);
                }
                changed = true;
            }
            *text = self.st.edit_buf.clone();
        }
        if focused {
            let display = self.st.edit_buf.clone();
            let w = self.measure(fsize::BODY, &display);
            // horizontal scroll inside the field
            let overflow = (w + 16.0 - r.w).max(0.0);
            let tx = r.x + 8.0 - overflow;
            self.c.set_clip(r.inset(2.0));
            self.text(tx, r.cy() + 4.5, fsize::BODY, t.text, &display);
            if ((self.input.time * 2.0) as i64) % 2 == 0 {
                self.c.fill_rect(Rect::new(tx + w + 1.0, r.y + 5.0, 1.2, r.h - 10.0), t.accent);
            }
            self.c.set_clip(Rect::new(0.0, 0.0, self.c.w as f32, self.c.h as f32));
        } else if text.is_empty() {
            self.text_left_center(r.x + 8.0, r.cy(), fsize::BODY, t.text_mute, placeholder);
        } else {
            self.c.set_clip(r.inset(2.0));
            self.text_left_center(r.x + 8.0, r.cy(), fsize::BODY, t.text, text);
            self.c.set_clip(Rect::new(0.0, 0.0, self.c.w as f32, self.c.h as f32));
        }
        changed
    }

    pub fn is_focused(&self, id: &str) -> bool {
        self.st.focus == id
    }

    pub fn clear_focus(&mut self) {
        self.st.focus.clear();
    }

    /// Opens a popup menu; selection arrives via `menu_result` next frame.
    pub fn open_menu(&mut self, id: &str, x: f32, y: f32, width: f32, items: Vec<MenuItem>) {
        self.st.menu = Some(Menu {
            id: id.to_string(),
            x,
            y,
            width,
            items,
            title: String::new(),
        });
    }

    /// A dropdown button that opens a menu. Returns the currently selected label.
    pub fn dropdown(
        &mut self,
        id: &str,
        r: Rect,
        current: &str,
        items: Vec<MenuItem>,
        width: f32,
    ) -> bool {
        let hit = self.hit(id, r, "");
        let t = self.theme.clone();
        let bg = if hit.hovered { t.hover } else { Color::hex(0x1F232A) };
        self.c.round_rect(r, 4.0, bg);
        self.c.round_rect_stroke(r, 4.0, 1.0, t.border);
        self.c.set_clip(r.inset(2.0));
        self.text_left_center(r.x + 8.0, r.cy(), fsize::SMALL, t.text, current);
        self.c.set_clip(Rect::new(0.0, 0.0, self.c.w as f32, self.c.h as f32));
        self.icon(
            "chevron_down",
            Rect::new(r.right() - 18.0, r.cy() - 6.0, 12.0, 12.0),
            t.text_dim,
        );
        if hit.clicked {
            let menu_id = format!("dd-{}", id);
            self.open_menu(&menu_id, r.x, r.bottom() + 4.0, width.max(r.w), items);
            return true;
        }
        false
    }

    pub fn color_chip(&mut self, id: &str, r: Rect, color: Color, tooltip: &str) -> bool {
        let hit = self.hit(id, r, tooltip);
        let t = self.theme.clone();
        self.c.round_rect(r, 3.0, color);
        self.c.round_rect_stroke(r, 3.0, 1.0, if hit.hovered { t.accent } else { t.border });
        hit.clicked
    }

    /// Collapsible inspector section header. Returns true when toggled.
    pub fn section_header(&mut self, id: &str, r: Rect, title: &str, open: &mut bool) -> bool {
        let hit = self.hit(id, r, "");
        let t = self.theme.clone();
        self.c.set_clip(r);
        if hit.hovered {
            self.c.fill_rect(r, t.panel_alt.fade(0.9));
        }
        self.c.fill_rect(
            Rect::new(r.x, r.bottom() - 1.0, r.w, 1.0),
            t.border.fade(0.75),
        );
        self.icon(
            if *open { "chevron_down" } else { "chevron_right" },
            Rect::new(r.x + 2.0, r.cy() - 7.0, 14.0, 14.0),
            if *open { t.text } else { t.text_mute },
        );
        self.bold_left_center(r.x + 22.0, r.cy(), fsize::SMALL, t.text, title);
        self.c.reset_clip();
        if hit.clicked {
            *open = !*open;
            return true;
        }
        false
    }

    pub fn progress(&mut self, r: Rect, frac: f32, color: Color) {
        self.c.round_rect(r, r.h * 0.5, Color::hex(0x262B33));
        if frac > 0.0 {
            self.c.round_rect(
                Rect::new(r.x, r.y, (r.w * frac.clamp(0.0, 1.0)).max(2.0), r.h),
                r.h * 0.5,
                color,
            );
        }
    }

    pub fn chip(&mut self, id: &str, r: Rect, label: &str, active: bool) -> bool {
        let hit = self.hit(id, r, "");
        let t = self.theme.clone();
        let bg = if active {
            t.accent_soft
        } else if hit.hovered {
            t.hover
        } else {
            Color::hex(0x1E222A)
        };
        self.c.round_rect(r, r.h * 0.5, bg);
        if active {
            self.c.round_rect_stroke(r, r.h * 0.5, 1.0, t.accent.fade(0.6));
        }
        let w = self.measure(fsize::SMALL, label);
        self.text(r.cx() - w * 0.5, r.cy() + 4.0, fsize::SMALL, if active { t.accent } else { t.text_dim }, label);
        hit.clicked
    }

    /// Segmented control; returns index of a clicked segment.
    pub fn segmented(&mut self, id: &str, r: Rect, labels: &[&str], selected: usize) -> Option<usize> {
        let n = labels.len().max(1);
        let w = r.w / n as f32;
        self.c.round_rect(r, 4.0, Color::hex(0x1B1F25));
        self.c.round_rect_stroke(r, 4.0, 1.0, self.theme.border);
        let mut out = None;
        for (i, label) in labels.iter().enumerate() {
            let sr = Rect::new(r.x + w * i as f32 + 2.0, r.y + 2.0, w - 4.0, r.h - 4.0);
            let hit = self.hit(&format!("{}-{}", id, i), sr, "");
            let t = self.theme.clone();
            if i == selected {
                self.c.round_rect(sr, 3.0, t.active);
            } else if hit.hovered {
                self.c.round_rect(sr, 3.0, t.hover.fade(0.6));
            }
            let tw = self.measure_bold(fsize::SMALL, label);
            self.bold(sr.cx() - tw * 0.5, sr.cy() + 4.0, fsize::SMALL, if i == selected { t.text } else { t.text_dim }, label);
            if hit.clicked {
                out = Some(i);
            }
        }
        out
    }

    pub fn tooltip(&mut self, text: &str) {
        if !text.is_empty() {
            self.st.hover_hint = Some((text.to_string(), self.theme.text));
        }
    }

    pub fn scroll(&mut self, id: &str, rect: Rect, content_h: f32, scroll: &mut f32) -> Rect {
        let max = (content_h - rect.h).max(0.0);
        if self.hit(&format!("{}-area", id), rect, "").hovered {
            *scroll = (*scroll - self.input.scroll * 34.0).clamp(0.0, max);
        }
        *scroll = scroll.clamp(0.0, max);
        if max > 1.0 {
            let bar_h = (rect.h * rect.h / content_h).max(28.0);
            let y = rect.y + (rect.h - bar_h) * (*scroll / max);
            let track = Rect::new(rect.right() - 9.0, rect.y, 9.0, rect.h);
            let hit = self.hit(&format!("{}-bar", id), track, "");
            if hit.down && self.input.left_down {
                let rel = ((self.input.mouse.1 - rect.y - bar_h * 0.5) / (rect.h - bar_h))
                    .clamp(0.0, 1.0);
                *scroll = (rel * max).clamp(0.0, max);
            }
            let thumb = Rect::new(rect.right() - 6.0, y, 4.0, bar_h);
            let th = self.hit(&format!("{}-thumb", id), thumb, "");
            let col = if th.hovered || (hit.down && self.input.left_down) {
                self.theme.text_dim
            } else {
                self.theme.border.lighten(0.18)
            };
            self.c.round_rect(thumb, 2.0, col);
        }
        rect
    }
}

// small formatting helpers re-exported for ui modules
mod util_fmt {
    
}

pub fn panel_bg(ui: &mut Ui, r: Rect) {
    ui.c.fill_rect(r, ui.theme.panel);
}

pub fn divider(ui: &mut Ui, x: f32, y: f32, w: f32, h: f32) {
    ui.c.fill_rect(Rect::new(x, y, w, h), ui.theme.border_soft);
}

pub fn vdivider(ui: &mut Ui, x: f32, y0: f32, y1: f32) {
    ui.c.fill_rect(Rect::new(x, y0, 1.0, y1 - y0), ui.theme.border);
}


