//! Native X11 window backend, written directly against the X11 wire protocol.
//!
//! No external crates: the connection setup, `Xauthority` cookie handling,
//! window creation, `PutImage` blitting, keyboard mapping and the event loop
//! are all implemented here. It aims at the classic core protocol every X
//! server implements (Xorg, XWayland, XQuartz), so the window works on Linux
//! desktops and on macOS through XQuartz.
//!
//! If no display is reachable the front-end falls back to the browser preview
//! (`--serve`) or offscreen rendering (`--shot`).

use crate::app::App;
use crate::ui::KeyCode;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

pub fn run(mut app: App) -> Result<(), String> {
    let display = std::env::var("DISPLAY").map_err(|_| {
        "DISPLAY is not set – start a desktop session or use --serve 8080".to_string()
    })?;
    let mut conn = Conn::open(&display)?;
    conn.intern_atoms()?;
    let (win, gc) = conn.create_window("FilmNoob Studio", 1600, 950)?;
    conn.set_wm_properties(win)?;
    conn.keymap()?;
    conn.map_window(win)?;
    conn.stream.set_timeout(Duration::from_millis(8));

    let mut last = Instant::now();
    let mut last_draw = Instant::now();
    let mut dirty = true;
    loop {
        let mut events = Vec::new();
        loop {
            match conn.next_event()? {
                Some(ev) => events.push(ev),
                None => break,
            }
        }
        for ev in &events {
            match ev {
                Ev::Expose { .. } => dirty = true,
                Ev::Configure { w, h } => {
                    if *w > 200 && *h > 200 {
                        app.ui.c.resize(*w as i32, *h as i32);
                        app.ui.input.win_w = *w as f32;
                        app.ui.input.win_h = *h as f32;
                        dirty = true;
                    }
                }
                Ev::Motion { x, y } => {
                    app.ui.input.mouse = (*x as f32, *y as f32);
                    dirty = true;
                }
                Ev::Button {
                    button,
                    pressed,
                    x,
                    y,
                } => {
                    app.ui.input.mouse = (*x as f32, *y as f32);
                    match button {
                        1 => {
                            if *pressed {
                                app.ui.input.left_pressed = true;
                                app.ui.input.left_down = true;
                                conn.focus(win);
                            } else {
                                app.ui.input.left_released = true;
                                app.ui.input.left_down = false;
                            }
                        }
                        3 if *pressed => app.ui.input.right_pressed = true,
                        4 if *pressed => app.ui.input.scroll += 1.0,
                        5 if *pressed => app.ui.input.scroll -= 1.0,
                        6 if *pressed => app.ui.input.scroll_x += 1.0,
                        7 if *pressed => app.ui.input.scroll_x -= 1.0,
                        _ => {}
                    }
                    dirty = true;
                }
                Ev::Key { code, mods } => {
                    app.ui.input.mods.ctrl = mods & 4 != 0;
                    app.ui.input.mods.shift = mods & 1 != 0;
                    app.ui.input.mods.alt = mods & 8 != 0;
                    app.ui.input.keys.push(crate::ui::KeyEvent {
                        code: *code,
                        mods: app.ui.input.mods,
                    });
                    dirty = true;
                }
                Ev::Close => {
                    app.exit = true;
                }
                Ev::Gone => {
                    app.exit = true;
                }
            }
        }
        let dt = last.elapsed().as_secs_f32().clamp(0.001, 0.1);
        last = Instant::now();
        app.ui.input.dt = dt;
        app.ui.input.time += dt as f64;
        // animate while playing, exporting, or when a toast is on screen
        let animating = app.playing || app.export.running || !app.ui.st.toasts.is_empty();
        if dirty || animating || last_draw.elapsed() > Duration::from_millis(120) {
            app.frame();
            last_draw = Instant::now();
            conn.blit(win, gc, &app.ui.c)?;
            dirty = false;
        } else {
            std::thread::sleep(Duration::from_millis(4));
        }
        if app.exit {
            break;
        }
    }
    conn.destroy_window(win);
    Ok(())
}

// -------------------------------------------------------------------------- io

enum Stream {
    Unix(UnixStream),
    Tcp(TcpStream),
}

impl Stream {
    fn read_exact_buf(&mut self, buf: &mut [u8]) -> std::io::Result<()> {
        match self {
            Stream::Unix(s) => s.read_exact(buf),
            Stream::Tcp(s) => s.read_exact(buf),
        }
    }
    fn write_all_buf(&mut self, buf: &[u8]) -> std::io::Result<()> {
        match self {
            Stream::Unix(s) => s.write_all(buf),
            Stream::Tcp(s) => s.write_all(buf),
        }
    }
    fn set_timeout(&self, d: Duration) {
        match self {
            Stream::Unix(s) => {
                let _ = s.set_read_timeout(Some(d));
            }
            Stream::Tcp(s) => {
                let _ = s.set_read_timeout(Some(d));
            }
        }
    }
}

struct Conn {
    stream: Stream,
    seq: u16,
    next_id: u32,
    ids_used: u32,
    id_mask: u32,
    root: u32,
    root_visual: u32,
    depth: u8,
    width: u16,
    height: u16,
    max_request: usize,
    min_key: u8,
    max_key: u8,
    per_key: usize,
    keysyms: Vec<u32>,
    atoms: Atoms,
}

#[derive(Default, Clone)]
struct Atoms {
    protocols: u32,
    delete_window: u32,
    wm_name: u32,
    net_wm_name: u32,
    utf8: u32,
    string: u32,
    size_hints: u32,
    wm_class: u32,
}

enum Ev {
    Expose { w: u16, h: u16 },
    Configure { w: u16, h: u16 },
    Motion { x: i16, y: i16 },
    Button { button: u8, pressed: bool, x: i16, y: i16 },
    Key { code: KeyCode, mods: u8 },
    Close,
    Gone,
}

impl Conn {
    fn open(display: &str) -> Result<Conn, String> {
        let (host, num, screen_req) = parse_display(display)?;
        let stream = if host.is_empty() || host == "unix" {
            let path = format!("/tmp/.X11-unix/X{}", num);
            match UnixStream::connect(&path) {
                Ok(s) => Stream::Unix(s),
                Err(e) => {
                    // fall back to TCP on localhost
                    match TcpStream::connect(("127.0.0.1", 6000 + num as u16)) {
                        Ok(s) => Stream::Tcp(s),
                        Err(_) => {
                            return Err(format!(
                                "cannot open {} ({}) nor TCP port {}",
                                path,
                                e,
                                6000 + num as u16
                            ))
                        }
                    }
                }
            }
        } else {
            match TcpStream::connect((host.as_str(), 6000 + num as u16)) {
                Ok(s) => Stream::Tcp(s),
                Err(e) => {
                    return Err(format!("cannot connect to {}:{}: {}", host, 6000 + num as u16, e))
                }
            }
        };
        stream.set_timeout(Duration::from_millis(2000));
        let mut conn = Conn {
            stream,
            seq: 0,
            next_id: 0,
            ids_used: 0,
            id_mask: 0,
            root: 0,
            root_visual: 0,
            depth: 24,
            width: 1600,
            height: 950,
            max_request: 1 << 16,
            min_key: 8,
            max_key: 255,
            per_key: 0,
            keysyms: Vec::new(),
            atoms: Atoms::default(),
        };
        conn.setup(num, screen_req)?;
        Ok(conn)
    }

    // ------------------------------------------------------------- handshake

    fn setup(&mut self, num: u8, screen_req: u8) -> Result<(), String> {
        let (name, data) = read_xauthority(num);
        let mut req = Vec::with_capacity(64);
        req.push(b'l'); // little endian
        req.push(0);
        req.extend_from_slice(&11u16.to_le_bytes());
        req.extend_from_slice(&0u16.to_le_bytes());
        req.extend_from_slice(&(name.len() as u16).to_le_bytes());
        req.extend_from_slice(&(data.len() as u16).to_le_bytes());
        req.extend_from_slice(&[0, 0]);
        req.extend_from_slice(name.as_bytes());
        pad4(&mut req);
        req.extend_from_slice(&data);
        pad4(&mut req);
        self.stream
            .write_all_buf(&req)
            .map_err(|e| format!("failed to send the X11 setup request: {}", e))?;

        let mut head = [0u8; 8];
        self.stream
            .read_exact_buf(&mut head)
            .map_err(|e| format!("no reply from the X server: {}", e))?;
        let status = head[0];
        let reason_len = head[1] as usize;
        let extra = u16::from_le_bytes([head[6], head[7]]) as usize * 4;
        let mut body = vec![0u8; extra];
        self.stream
            .read_exact_buf(&mut body)
            .map_err(|e| format!("short X11 setup reply: {}", e))?;
        if status != 1 {
            let reason = String::from_utf8_lossy(&body[..reason_len.min(body.len())]).to_string();
            return Err(format!(
                "the X server refused the connection: {} ({})",
                reason,
                if reason.is_empty() {
                    "authorisation failed – check XAUTHORITY or run xhost +SI:localuser:$USER"
                } else {
                    "check your display permissions"
                }
            ));
        }
        if body.len() < 32 {
            return Err("malformed X11 setup reply".into());
        }
        let rd32 = |i: usize| u32::from_le_bytes([body[i], body[i + 1], body[i + 2], body[i + 3]]);
        self.next_id = rd32(4);
        self.id_mask = rd32(8);
        let vendor_len = u16::from_le_bytes([body[16], body[17]]) as usize;
        self.max_request = u16::from_le_bytes([body[18], body[19]]) as usize * 4;
        let num_screens = body[20] as usize;
        let num_formats = body[21] as usize;
        self.min_key = body[26];
        self.max_key = body[27];
        if self.max_request == 0 {
            self.max_request = 1 << 18;
        }
        let mut off = 32 + vendor_len;
        while off % 4 != 0 {
            off += 1;
        }
        off += num_formats * 8;
        if num_screens == 0 {
            return Err("the X display reports no screens".into());
        }
        // pick the requested screen (fall back to the first)
        let mut screen_off = off;
        let mut chosen = None;
        for i in 0..num_screens {
            let root = rd32_screen(&body, screen_off, 0);
            let w = u16::from_le_bytes([body[screen_off + 20], body[screen_off + 21]]);
            let h = u16::from_le_bytes([body[screen_off + 22], body[screen_off + 23]]);
            let root_visual = rd32_screen(&body, screen_off, 32);
            let root_depth = body[screen_off + 38];
            if i == screen_req as usize || chosen.is_none() {
                chosen = Some((root, w, h, root_visual, root_depth));
            }
            let ndepths = body[screen_off + 39] as usize;
            let mut d = screen_off + 40;
            for _ in 0..ndepths {
                let nvisuals = u16::from_le_bytes([body[d + 2], body[d + 3]]) as usize;
                d += 8 + nvisuals * 24;
            }
            screen_off = d;
        }
        let (root, w, h, root_visual, root_depth) = chosen.unwrap();
        self.root = root;
        self.root_visual = root_visual;
        self.depth = root_depth;
        self.width = w;
        self.height = h;
        Ok(())
    }

    // ---------------------------------------------------------------- helpers

    fn id(&mut self) -> u32 {
        let shift = self.id_mask.trailing_zeros();
        let id = self
            .next_id
            .wrapping_add(self.ids_used.wrapping_shl(shift))
            & (self.next_id | self.id_mask);
        self.ids_used = self.ids_used.wrapping_add(1);
        if id == 0 {
            self.next_id
        } else {
            id
        }
    }

    fn send(&mut self, op: u8, data: u8, body: &[u8]) -> Result<(), String> {
        let mut out = Vec::with_capacity(4 + body.len());
        out.push(op);
        out.push(data);
        // the length field counts the whole request including this header
        let len_words = ((body.len() + 3) / 4 + 1) as u16;
        out.extend_from_slice(&len_words.to_le_bytes());
        out.extend_from_slice(body);
        while out.len() % 4 != 0 {
            out.push(0);
        }
        self.seq = self.seq.wrapping_add(1);
        self.stream
            .write_all_buf(&out)
            .map_err(|e| format!("X11 write failed: {}", e))
    }

    fn intern_atoms(&mut self) -> Result<(), String> {
        let names = [
            "WM_PROTOCOLS",
            "WM_DELETE_WINDOW",
            "WM_NAME",
            "_NET_WM_NAME",
            "UTF8_STRING",
            "STRING",
            "WM_NORMAL_HINTS",
            "WM_CLASS",
        ];
        let mut ids = Vec::new();
        for n in names {
            ids.push(self.intern(n)?);
        }
        self.atoms = Atoms {
            protocols: ids[0],
            delete_window: ids[1],
            wm_name: ids[2],
            net_wm_name: ids[3],
            utf8: ids[4],
            string: ids[5],
            size_hints: ids[6],
            wm_class: ids[7],
        };
        Ok(())
    }

    fn intern(&mut self, name: &str) -> Result<u32, String> {
        let mut body = Vec::new();
        body.extend_from_slice(&(name.len() as u16).to_le_bytes());
        body.extend_from_slice(&0u16.to_le_bytes());
        body.extend_from_slice(name.as_bytes());
        self.send(16, 0, &body)?;
        let reply = self.read_reply()?;
        Ok(u32::from_le_bytes([reply[8], reply[9], reply[10], reply[11]]))
    }

    fn read_reply(&mut self) -> Result<Vec<u8>, String> {
        let mut head = [0u8; 32];
        self.stream
            .read_exact_buf(&mut head)
            .map_err(|e| format!("X11 reply timeout: {}", e))?;
        let extra = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize * 4;
        let mut body = vec![0u8; extra];
        if extra > 0 {
            self.stream
                .read_exact_buf(&mut body)
                .map_err(|e| format!("X11 reply body: {}", e))?;
        }
        let mut full = head.to_vec();
        full.extend_from_slice(&body);
        Ok(full)
    }

    // ---------------------------------------------------------------- window

    fn create_window(&mut self, title: &str, w: u32, h: u32) -> Result<(u32, u32), String> {
        let win = self.id();
        let gc = self.id();
        let width = w.min(self.width as u32) as u16;
        let height = h.min(self.height as u32) as u16;
        let mut body = Vec::new();
        body.extend_from_slice(&win.to_le_bytes());
        body.extend_from_slice(&self.root.to_le_bytes());
        body.extend_from_slice(&0i16.to_le_bytes());
        body.extend_from_slice(&0i16.to_le_bytes());
        body.extend_from_slice(&width.to_le_bytes());
        body.extend_from_slice(&height.to_le_bytes());
        body.extend_from_slice(&0u16.to_le_bytes()); // border
        body.extend_from_slice(&1u16.to_le_bytes()); // InputOutput
        body.extend_from_slice(&self.root_visual.to_le_bytes());
        // value mask: background pixel | event mask | bit gravity
        let bg: u32 = 0x101216;
        let event_mask: u32 = 0x1 | 0x2 | 0x4 | 0x8 | 0x10 | 0x20 | 0x40 | 0x8000 | 0x20000
            | 0x200000
            | 0x400000;
        let mask: u32 = 0x2 | 0x10 | 0x800;
        body.extend_from_slice(&mask.to_le_bytes());
        body.extend_from_slice(&bg.to_le_bytes()); // background pixel
        body.extend_from_slice(&1u32.to_le_bytes()); // bit gravity: NorthWest
        body.extend_from_slice(&event_mask.to_le_bytes());
        self.send(1, self.depth, &body)?;
        let _ = title;
        let mut gcbody = Vec::new();
        gcbody.extend_from_slice(&gc.to_le_bytes());
        gcbody.extend_from_slice(&win.to_le_bytes());
        gcbody.extend_from_slice(&0x10000u32.to_le_bytes()); // graphics exposures off
        gcbody.extend_from_slice(&0u32.to_le_bytes());
        self.send(55, 0, &gcbody)?;
        // WM_SIZE_HINTS: 18 values, PMinSize | PWinGravity
        let values: [u32; 18] = [
            0x10 | 0x200, // PMinSize | PWinGravity
            0, 0, 0, 0,   // x y width height (unset)
            1000, 620,    // min width / height
            0, 0, 0, 0,   // max, increments
            0, 1, 0, 1,   // aspect
            0, 0,         // base size
            1,            // NorthWest gravity
        ];
        let mut hints = Vec::new();
        for v in values {
            hints.extend_from_slice(&v.to_le_bytes());
        }
        self.change_property(win, self.atoms.size_hints, 41, 32, &hints)?;
        // window title
        self.change_property(win, self.atoms.net_wm_name, self.atoms.utf8, 8, title.as_bytes())?;
        self.change_property(win, self.atoms.wm_name, self.atoms.string, 8, title.as_bytes())?;
        let mut class = Vec::new();
        class.extend_from_slice(b"filmnoob\0FilmNoob\0");
        self.change_property(win, self.atoms.wm_class, self.atoms.string, 8, &class)?;
        Ok((win, gc))
    }

    fn set_wm_properties(&mut self, win: u32) -> Result<(), String> {
        let atoms = [self.atoms.delete_window];
        let mut data = Vec::new();
        for a in atoms {
            data.extend_from_slice(&a.to_le_bytes());
        }
        self.change_property(win, self.atoms.protocols, 4, 32, &data)
    }

    fn change_property(
        &mut self,
        win: u32,
        prop: u32,
        kind: u32,
        format: u8,
        data: &[u8],
    ) -> Result<(), String> {
        let mut body = Vec::new();
        body.extend_from_slice(&win.to_le_bytes());
        body.extend_from_slice(&prop.to_le_bytes());
        body.extend_from_slice(&kind.to_le_bytes());
        body.push(format);
        body.extend_from_slice(&[0, 0, 0]);
        body.extend_from_slice(&(data.len() as u32).to_le_bytes());
        body.extend_from_slice(data);
        self.send(18, 0, &body)
    }

    fn map_window(&mut self, win: u32) -> Result<(), String> {
        let mut body = Vec::new();
        body.extend_from_slice(&win.to_le_bytes());
        self.send(8, 0, &body)
    }

    fn focus(&mut self, win: u32) {
        let mut body = Vec::new();
        body.extend_from_slice(&win.to_le_bytes());
        body.extend_from_slice(&2u32.to_le_bytes()); // RevertToParent
        body.extend_from_slice(&0u32.to_le_bytes()); // CurrentTime
        let _ = self.send(42, 0, &body);
    }

    fn destroy_window(&mut self, win: u32) {
        let mut body = Vec::new();
        body.extend_from_slice(&win.to_le_bytes());
        let _ = self.send(4, 0, &body);
    }

    fn keymap(&mut self) -> Result<(), String> {
        let count = self.max_key.saturating_sub(self.min_key).saturating_add(1);
        let mut body = Vec::new();
        body.push(self.min_key);
        body.push(count);
        self.send(101, 0, &body)?;
        let reply = self.read_reply()?;
        self.per_key = reply[1] as usize;
        if self.per_key == 0 {
            self.per_key = 1;
        }
        let n = reply.len().saturating_sub(32) / 2;
        self.keysyms = (0..n)
            .map(|i| {
                let o = 32 + i * 2;
                u16::from_le_bytes([reply[o], reply[o + 1]]) as u32
            })
            .collect();
        Ok(())
    }

    // -------------------------------------------------------------- rendering

    fn blit(
        &mut self,
        win: u32,
        gc: u32,
        canvas: &crate::render::canvas::Canvas,
    ) -> Result<(), String> {
        let w = canvas.w.max(1) as usize;
        let h = canvas.h.max(1) as usize;
        let bpp = 4usize;
        let row_bytes = w * bpp;
        let overhead = 24usize;
        let mut rows = ((self.max_request.saturating_sub(overhead)) / row_bytes).max(1);
        if rows > h {
            rows = h;
        }
        let mut y = 0usize;
        while y < h {
            let r = rows.min(h - y);
            let mut body = Vec::with_capacity(overhead + r * row_bytes);
            body.extend_from_slice(&win.to_le_bytes());
            body.extend_from_slice(&gc.to_le_bytes());
            body.extend_from_slice(&(w as u16).to_le_bytes());
            body.extend_from_slice(&(r as u16).to_le_bytes());
            body.extend_from_slice(&0i16.to_le_bytes());
            body.extend_from_slice(&(y as i16).to_le_bytes());
            body.push(0); // left pad
            body.push(self.depth);
            body.extend_from_slice(&[0, 0]);
            for row in y..y + r {
                let start = row * w * 4;
                let line = &canvas.px[start..start + row_bytes];
                let mut i = 0;
                while i < line.len() {
                    body.push(line[i + 2]); // B
                    body.push(line[i + 1]); // G
                    body.push(line[i]); // R
                    body.push(0); // X
                    i += 4;
                }
            }
            self.send(72, 2, &body)?; // 2 = ZPixmap
            y += r;
        }
        // make sure everything is on screen before the next event batch
        self.flush()
    }

    fn flush(&mut self) -> Result<(), String> {
        self.seq = self.seq.wrapping_add(1);
        self.stream
            .write_all_buf(&[43u8, 0, 1, 0])
            .map_err(|e| format!("X11 flush failed: {}", e))
    }

    // ----------------------------------------------------------------- events

    fn next_event(&mut self) -> Result<Option<Ev>, String> {
        let mut head = [0u8; 32];
        match self.stream.read_exact_buf(&mut head) {
            Ok(_) => {}
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                return Ok(None)
            }
            Err(e) => return Err(format!("X11 connection lost: {}", e)),
        }
        let kind = head[0] & 0x7f;
        let rd16 = |i: usize| i16::from_le_bytes([head[i], head[i + 1]]);
        let ev = match kind {
            12 => Ev::Expose {
                w: self.width,
                h: self.height,
            },
            22 => Ev::Configure {
                w: u16::from_le_bytes([head[12], head[13]]),
                h: u16::from_le_bytes([head[14], head[15]]),
            },
            6 => Ev::Motion {
                x: rd16(24),
                y: rd16(26),
            },
            4 | 5 => Ev::Button {
                button: head[1],
                pressed: kind == 4,
                x: rd16(24),
                y: rd16(26),
            },
            2 => {
                let code = head[1];
                let state = u16::from_le_bytes([head[28], head[29]]);
                if let Some(kc) = self.translate(code, state) {
                    Ev::Key { code: kc, mods: (state & 0xff) as u8 }
                } else {
                    return Ok(Some(Ev::Expose { w: 0, h: 0 }));
                }
            }
            17 => Ev::Gone,
            33 => {
                let ty = u32::from_le_bytes([head[8], head[9], head[10], head[11]]);
                let a0 = u32::from_le_bytes([head[12], head[13], head[14], head[15]]);
                if ty == self.atoms.protocols && a0 == self.atoms.delete_window {
                    Ev::Close
                } else {
                    return Ok(Some(Ev::Expose { w: 0, h: 0 }));
                }
            }
            _ => return Ok(Some(Ev::Expose { w: 0, h: 0 })),
        };
        Ok(Some(ev))
    }

    fn translate(&self, keycode: u8, state: u16) -> Option<KeyCode> {
        let idx = (keycode.saturating_sub(self.min_key)) as usize * self.per_key;
        let shift = state & 1 != 0;
        let sym = if shift {
            *self.keysyms.get(idx + 1).unwrap_or(&0)
        } else {
            *self.keysyms.get(idx).unwrap_or(&0)
        };
        let sym = if sym == 0 {
            *self.keysyms.get(idx).unwrap_or(&0)
        } else {
            sym
        };
        let kc = match sym {
            0xff0d => KeyCode::Enter,
            0xff1b => KeyCode::Escape,
            0xff09 => KeyCode::Tab,
            0xff08 => KeyCode::Backspace,
            0xffff => KeyCode::Delete,
            0xff51 => KeyCode::Left,
            0xff52 => KeyCode::Up,
            0xff53 => KeyCode::Right,
            0xff54 => KeyCode::Down,
            0xff50 => KeyCode::Home,
            0xff57 => KeyCode::End,
            0xff55 => KeyCode::PageUp,
            0xff56 => KeyCode::PageDown,
            0xffbe => KeyCode::F1,
            0xffbf => KeyCode::F2,
            0x20 => KeyCode::Space,
            0x2b => KeyCode::Char('+'),
            0x2d => KeyCode::Char('-'),
            0x7c => KeyCode::Char('|'),
            0x3a => KeyCode::Char(':'),
            0x3b => KeyCode::Char(';'),
            s if (0x21..0x7f).contains(&s) => {
                KeyCode::Char(char::from_u32(s).unwrap_or('?'))
            }
            _ => return None,
        };
        Some(kc)
    }
}

fn rd32_screen(body: &[u8], off: usize, rel: usize) -> u32 {
    let i = off + rel;
    u32::from_le_bytes([body[i], body[i + 1], body[i + 2], body[i + 3]])
}

fn pad4(v: &mut Vec<u8>) {
    while v.len() % 4 != 0 {
        v.push(0);
    }
}

/// Split `:0.0`, `host:10.0`, `unix:0` into (host, display number, screen).
fn parse_display(d: &str) -> Result<(String, u8, u8), String> {
    let s = d.trim();
    let (host, rest) = match s.rfind(':') {
        Some(i) => (&s[..i], &s[i + 1..]),
        None => return Err(format!("cannot parse DISPLAY '{}'", d)),
    };
    let (num, screen) = match rest.split_once('.') {
        Some((a, b)) => (a, b),
        None => (rest, "0"),
    };
    let num: u8 = num
        .parse()
        .map_err(|_| format!("cannot parse DISPLAY '{}'", d))?;
    let screen: u8 = screen.parse().unwrap_or(0);
    Ok((host.to_string(), num, screen))
}

/// Read the MIT-MAGIC-COOKIE-1 entry for this display from ~/.Xauthority.
fn read_xauthority(num: u8) -> (String, Vec<u8>) {
    let path = std::env::var("XAUTHORITY").ok().map(std::path::PathBuf::from).or_else(|| {
        std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".Xauthority"))
    });
    let path = match path {
        Some(p) => p,
        None => return (String::new(), Vec::new()),
    };
    let data = match std::fs::read(&path) {
        Ok(d) => d,
        Err(_) => return (String::new(), Vec::new()),
    };
    let local = std::env::var("HOSTNAME").unwrap_or_default();
    let hostname = std::env::var("HOST").unwrap_or(local);
    let mut pos = 0usize;
    let read_u16 = |d: &[u8], p: usize| -> usize {
        if p + 2 <= d.len() {
            u16::from_be_bytes([d[p], d[p + 1]]) as usize
        } else {
            0
        }
    };
    while pos + 2 <= data.len() {
        let family = read_u16(&data, pos);
        pos += 2;
        let mut fields = Vec::new();
        for _ in 0..4 {
            if pos + 2 > data.len() {
                return (String::new(), Vec::new());
            }
            let len = read_u16(&data, pos);
            pos += 2;
            if pos + len > data.len() {
                return (String::new(), Vec::new());
            }
            fields.push(data[pos..pos + len].to_vec());
            pos += len;
        }
        let (addr, number, name, cookie) = (&fields[0], &fields[1], &fields[2], &fields[3]);
        let number_ok = number.is_empty()
            || String::from_utf8_lossy(number).trim() == num.to_string();
        let addr_ok = addr.is_empty()
            || String::from_utf8_lossy(addr).contains(&hostname)
            || String::from_utf8_lossy(addr).contains("localhost");
        if number_ok && addr_ok && String::from_utf8_lossy(name) == "MIT-MAGIC-COOKIE-1" {
            return ("MIT-MAGIC-COOKIE-1".to_string(), cookie.clone());
        }
        // FamilyWild cookies apply everywhere
        if family == 0xffff && String::from_utf8_lossy(name) == "MIT-MAGIC-COOKIE-1" {
            return ("MIT-MAGIC-COOKIE-1".to_string(), cookie.clone());
        }
    }
    (String::new(), Vec::new())
}
