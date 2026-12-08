use crate::app::App;
use crate::io::json::Json;
use crate::render::canvas::Canvas;
use crate::ui::{Input, KeyCode, KeyEvent, Mods};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// Serve the editor to a browser. Runs entirely on one thread so the `App`
/// (which owns `Rc` handles internally) never has to cross threads.
pub fn serve(mut app: App, port: u16) {
    let addr = format!("0.0.0.0:{}", port);
    let listener = match TcpListener::bind(&addr) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("cannot listen on {}: {}", addr, e);
            eprintln!("try another port, e.g. filmnoob --serve 8081");
            return;
        }
    };
    if listener.set_nonblocking(true).is_err() {
        eprintln!("cannot configure the listening socket");
        return;
    }
    println!("FilmNoob Studio is live at http://localhost:{}", port);
    println!("Open that address in a browser. Ctrl+C stops the server.");
    let mut clients: Vec<Conn> = Vec::new();
    let mut size = (1600i32, 950i32);
    let mut encoded: Vec<u8> = Vec::new();
    let mut last_tick = Instant::now();
    let mut last_size = (0i32, 0i32);
    let mut last_render = Instant::now();
    loop {
        // ---- accept new connections
        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    stream.set_nodelay(true).ok();
                    stream.set_nonblocking(true).ok();
                    clients.push(Conn::new(stream));
                }
                Err(_) => break,
            }
        }
        // ---- read whatever the browsers sent
        let mut dirty = false;
        for c in clients.iter_mut() {
            let before = c.client.events;
            c.poll();
            if c.client.events != before {
                dirty = true;
            }
        }
        // ---- apply input, render one frame for everybody
        let dt = last_tick.elapsed().as_secs_f32().min(0.1);
        let active: Vec<usize> = (0..clients.len()).filter(|i| clients[*i].stage == Stage::Ws).collect();
        // Render on input, and otherwise at ~15 fps so playback stays smooth
        // without saturating the network with identical frames.
        let due = dirty || last_render.elapsed() > Duration::from_millis(66);
        if !active.is_empty() && due {
            for i in &active {
                if let Some(s) = clients[*i].want_size.take() {
                    size = (s.0.clamp(900, 2400), s.1.clamp(560, 1500));
                }
            }
            last_render = Instant::now();
            if size != last_size {
                app.ui.c.resize(size.0, size.1);
                last_size = size;
                encoded.clear();
            }
            let mut input = Input::default();
            input.dt = dt.max(0.001);
            input.time = app.time;
            input.win_w = size.0 as f32;
            input.win_h = size.1 as f32;
            let mut keys: Vec<KeyEvent> = Vec::new();
            for i in &active {
                let c = &mut clients[*i];
                keys.append(&mut c.client.keys);
                c.client.mods_used();
            }
            let primary = active[active.len() - 1];
            {
                let c = &clients[primary];
                input.mouse = c.client.mouse;
                input.left_down = c.client.left_down;
                input.left_pressed = c.client.pressed;
                input.left_released = c.client.released;
                input.right_pressed = c.client.right;
                input.double_click = c.client.double;
                input.scroll = c.client.scroll_y;
                input.scroll_x = c.client.scroll_x;
                input.mods = c.client.mods;
            }
            input.keys = keys;
            app.ui.begin_frame(input);
            app.step();
            for i in &active {
                clients[*i].client.end_frame();
            }
            encode_frame(&app.ui.c, &mut encoded);
            for i in &active {
                let c = &mut clients[*i];
                if c.last != encoded {
                    if c.send_ws(0x2, &encoded).is_err() {
                        c.alive = false;
                    } else {
                        c.last = encoded.clone();
                    }
                }
            }
            last_tick = Instant::now();
        } else {
            last_tick = Instant::now();
        }
        clients.retain(|c| c.alive);
        std::thread::sleep(Duration::from_millis(if dirty { 2 } else { 10 }));
    }
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Stage {
    Http,
    Ws,
}

struct Conn {
    stream: TcpStream,
    buf: Vec<u8>,
    stage: Stage,
    client: ClientState,
    last: Vec<u8>,
    want_size: Option<(i32, i32)>,
    alive: bool,
}

impl Conn {
    fn new(stream: TcpStream) -> Conn {
        Conn {
            stream,
            buf: Vec::new(),
            stage: Stage::Http,
            client: ClientState::default(),
            last: Vec::new(),
            want_size: None,
            alive: true,
        }
    }

    fn poll(&mut self) {
        let mut tmp = [0u8; 8192];
        loop {
            match self.stream.read(&mut tmp) {
                Ok(0) => {
                    self.alive = false;
                    return;
                }
                Ok(n) => {
                    self.buf.extend_from_slice(&tmp[..n]);
                    if self.buf.len() > 16 * 1024 * 1024 {
                        self.alive = false;
                        return;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(_) => {
                    self.alive = false;
                    return;
                }
            }
        }
        if self.stage == Stage::Http {
            self.handle_http();
        }
        if self.stage == Stage::Ws {
            self.handle_ws();
        }
    }

    fn handle_http(&mut self) {
        let head_end = match find(&self.buf, b"\r\n\r\n") {
            Some(i) => i,
            None => return,
        };
        let head = String::from_utf8_lossy(&self.buf[..head_end]).to_string();
        let mut lines = head.lines();
        let request = lines.next().unwrap_or("").to_string();
        let path = request.split_whitespace().nth(1).unwrap_or("/").to_string();
        let mut key = String::new();
        for l in lines {
            if l.to_ascii_lowercase().starts_with("sec-websocket-key:") {
                key = l[18..].trim().to_string();
            }
        }
        self.buf.drain(..head_end + 4);
        if path.starts_with("/ws") && !key.is_empty() {
            let accept = base64(&sha1(format!("{}{}", key, WS_GUID).as_bytes()));
            let resp = format!(
                "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
                accept
            );
            if self.write_all(resp.as_bytes()).is_err() {
                self.alive = false;
                return;
            }
            self.stage = Stage::Ws;
            return;
        }
        let body = CLIENT_HTML.as_bytes();
        let mut resp = Vec::new();
        resp.extend_from_slice(b"HTTP/1.1 200 OK\r\n");
        resp.extend_from_slice(b"Content-Type: text/html; charset=utf-8\r\n");
        resp.extend_from_slice(format!("Content-Length: {}\r\n", body.len()).as_bytes());
        resp.extend_from_slice(b"Cache-Control: no-store\r\nConnection: close\r\n\r\n");
        resp.extend_from_slice(body);
        if self.write_all(&resp).is_err() {
            self.alive = false;
            return;
        }
        // one-shot response: the page opens its own websocket
        self.alive = false;
    }

    fn handle_ws(&mut self) {
        loop {
            if self.buf.len() < 2 {
                return;
            }
            let opcode = self.buf[0] & 0x0f;
            let masked = self.buf[1] & 0x80 != 0;
            let mut len = (self.buf[1] & 0x7f) as usize;
            let mut off = 2usize;
            if len == 126 {
                if self.buf.len() < 4 {
                    return;
                }
                len = u16::from_be_bytes([self.buf[2], self.buf[3]]) as usize;
                off = 4;
            } else if len == 127 {
                if self.buf.len() < 10 {
                    return;
                }
                let mut b = [0u8; 8];
                b.copy_from_slice(&self.buf[2..10]);
                len = u64::from_be_bytes(b) as usize;
                off = 10;
            }
            let mask_off = off;
            if masked {
                off += 4;
            }
            if len > 4 * 1024 * 1024 {
                self.alive = false;
                return;
            }
            if self.buf.len() < off + len {
                return;
            }
            let mut data = self.buf[off..off + len].to_vec();
            if masked {
                for i in 0..data.len() {
                    data[i] ^= self.buf[mask_off + i % 4];
                }
            }
            self.buf.drain(..off + len);
            match opcode {
                0x1 => apply_events(&mut self.client, &mut self.want_size, &String::from_utf8_lossy(&data)),
                0x8 => {
                    self.alive = false;
                    return;
                }
                0x9 => {
                    let _ = self.send_ws(0xA, &data);
                }
                _ => {}
            }
        }
    }

    fn send_ws(&mut self, opcode: u8, payload: &[u8]) -> std::io::Result<()> {
        let mut head = Vec::with_capacity(10);
        head.push(0x80 | opcode);
        if payload.len() < 126 {
            head.push(payload.len() as u8);
        } else if payload.len() <= 65535 {
            head.push(126);
            head.extend_from_slice(&(payload.len() as u16).to_be_bytes());
        } else {
            head.push(127);
            head.extend_from_slice(&(payload.len() as u64).to_be_bytes());
        }
        head.extend_from_slice(payload);
        self.write_all(&head)
    }

    fn write_all(&mut self, mut data: &[u8]) -> std::io::Result<()> {
        let mut guard = 0;
        while !data.is_empty() {
            match self.stream.write(data) {
                Ok(0) => return Err(std::io::Error::new(std::io::ErrorKind::WriteZero, "closed")),
                Ok(n) => data = &data[n..],
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    guard += 1;
                    if guard > 4000 {
                        return Err(e);
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

#[derive(Default)]
struct ClientState {
    mouse: (f32, f32),
    left_down: bool,
    pressed: bool,
    released: bool,
    right: bool,
    double: bool,
    scroll_y: f32,
    scroll_x: f32,
    keys: Vec<KeyEvent>,
    mods: Mods,
    events: u32,
}

impl ClientState {
    fn end_frame(&mut self) {
        self.pressed = false;
        self.released = false;
        self.right = false;
        self.double = false;
        self.scroll_x = 0.0;
        self.scroll_y = 0.0;
    }
    fn mods_used(&mut self) {}
}

/// Translate the browser's JSON event burst into editor input.
fn apply_events(c: &mut ClientState, size: &mut Option<(i32, i32)>, text: &str) {
    for ev in split_events(text) {
        let obj = match Json::parse(&ev) {
            Some(o) => o,
            None => continue,
        };
        let kind = obj.get("e").map(|v| v.as_str().to_string()).unwrap_or_default();
        let num = |k: &str| obj.get(k).map(|v| v.as_f32()).unwrap_or(0.0);
        c.events = c.events.wrapping_add(1);
        match kind.as_str() {
            "move" => c.mouse = (num("x"), num("y")),
            "down" => {
                c.mouse = (num("x"), num("y"));
                c.left_down = true;
                c.pressed = true;
                if num("dbl") > 0.5 {
                    c.double = true;
                }
            }
            "up" => {
                c.mouse = (num("x"), num("y"));
                c.left_down = false;
                c.released = true;
            }
            "right" => {
                c.mouse = (num("x"), num("y"));
                c.right = true;
            }
            "wheel" => {
                c.scroll_y += num("dy");
                c.scroll_x += num("dx");
            }
            "size" => *size = Some((num("w") as i32, num("h") as i32)),
            "key" => {
                let name = obj.get("c").map(|v| v.as_str().to_string()).unwrap_or_default();
                let mods = Mods {
                    ctrl: num("ctrl") > 0.5,
                    shift: num("shift") > 0.5,
                    alt: num("alt") > 0.5,
                };
                c.mods = mods;
                if let Some(code) = key_code(&name) {
                    c.keys.push(KeyEvent { code, mods });
                }
            }
            _ => {}
        }
    }
}

fn key_code(name: &str) -> Option<KeyCode> {
    let code = match name {
        "Space" | " " => KeyCode::Space,
        "Enter" => KeyCode::Enter,
        "Escape" => KeyCode::Escape,
        "Tab" => KeyCode::Tab,
        "Backspace" => KeyCode::Backspace,
        "Delete" => KeyCode::Delete,
        "ArrowLeft" => KeyCode::Left,
        "ArrowRight" => KeyCode::Right,
        "ArrowUp" => KeyCode::Up,
        "ArrowDown" => KeyCode::Down,
        "Home" => KeyCode::Home,
        "End" => KeyCode::End,
        "PageUp" => KeyCode::PageUp,
        "PageDown" => KeyCode::PageDown,
        "F1" => KeyCode::F1,
        "F2" => KeyCode::F2,
        other => {
            let mut it = other.chars();
            let c = it.next()?;
            if it.next().is_some() {
                return None;
            }
            KeyCode::Char(c.to_ascii_lowercase())
        }
    };
    Some(code)
}

/// Split a concatenated JSON stream into top level objects.
fn split_events(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    let mut in_str = false;
    let mut esc = false;
    for (i, ch) in text.char_indices() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' => {
                if depth == 0 {
                    start = i;
                }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    out.push(text[start..i + 1].to_string());
                }
            }
            _ => {}
        }
    }
    out
}

// ------------------------------------------------------------ frame encoding
//
// Binary frame: 'F' | u16 width | u16 height | RLE pixels
// RLE pixel: [u8 count][r][g][b] – the UI is flat colour so screens compress
// to a few tens of kilobytes, which keeps the preview responsive.

fn encode_frame(c: &Canvas, out: &mut Vec<u8>) {
    out.clear();
    out.push(b'F');
    out.extend_from_slice(&(c.w as u16).to_le_bytes());
    out.extend_from_slice(&(c.h as u16).to_le_bytes());
    let px = &c.px;
    let mut i = 0usize;
    let n = (c.w as usize) * (c.h as usize);
    while i < n {
        let o = i * 4;
        let (r, g, b) = (px[o], px[o + 1], px[o + 2]);
        let mut run = 1usize;
        while i + run < n && run < 255 {
            let p = (i + run) * 4;
            if px[p] != r || px[p + 1] != g || px[p + 2] != b {
                break;
            }
            run += 1;
        }
        out.push(run as u8);
        out.push(r);
        out.push(g);
        out.push(b);
        i += run;
    }
}

// ------------------------------------------------------------ websocket wire




// -------------------------------------------------------------- sha1 + base64

fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let ml = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&ml.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5a827999u32),
                20..=39 => (b ^ c ^ d, 0x6ed9eba1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdc),
                _ => (b ^ c ^ d, 0xca62c1d6),
            };
            let tmp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = tmp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    let mut out = [0u8; 20];
    for i in 0..5 {
        out[i * 4..i * 4 + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for c in data.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

const CLIENT_HTML: &str = r#"<!doctype html>
<html><head><meta charset="utf-8"><title>FilmNoob Studio</title>
<style>
  html,body{margin:0;height:100%;background:#0b0d10;overflow:hidden;
    font:12px/1.4 -apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,sans-serif;color:#9aa7b4}
  #wrap{position:fixed;inset:0;display:flex;align-items:center;justify-content:center}
  canvas{outline:none;box-shadow:0 24px 80px rgba(0,0,0,.75);image-rendering:auto;cursor:default}
  #hud{position:fixed;left:12px;bottom:10px;padding:5px 10px;border-radius:20px;
    background:rgba(14,17,21,.82);border:1px solid #232a33;letter-spacing:.02em;backdrop-filter:blur(6px)}
  #hud b{color:#8fd2ff;font-weight:600}
  #hud .dot{display:inline-block;width:7px;height:7px;border-radius:50%;background:#4cc2ff;margin-right:6px;
    box-shadow:0 0 8px #4cc2ff;animation:p 2s infinite}
  @keyframes p{0%,100%{opacity:.4}50%{opacity:1}}
  #err{position:fixed;top:14px;left:50%;transform:translateX(-50%);padding:8px 14px;border-radius:8px;
    background:#3a1f22;color:#ffb4b4;display:none}
</style></head><body>
<div id="wrap"><canvas id="c" tabindex="0"></canvas></div>
<div id="hud"><span class="dot"></span><b>FilmNoob Studio</b> &middot; live desktop session &middot; click to edit</div>
<div id="err"></div>
<script>
const cv = document.getElementById('c'), ctx = cv.getContext('2d', {alpha:false});
const hud = document.getElementById('hud'), err = document.getElementById('err');
let ws = null, img = null, w = 0, h = 0, scale = 1, lastMove = 0;

function fail(m){ err.textContent = m; err.style.display='block'; }

function connect(){
  const proto = location.protocol === 'https:' ? 'wss' : 'ws';
  ws = new WebSocket(proto + '://' + location.host + '/ws');
  ws.binaryType = 'arraybuffer';
  ws.onopen = () => { err.style.display='none'; sendSize(); };
  ws.onclose = () => { fail('Preview disconnected — reconnecting…'); setTimeout(connect, 900); };
  ws.onerror = () => fail('Preview connection error');
  ws.onmessage = (ev) => draw(new Uint8Array(ev.data));
}

function send(obj){ if(ws && ws.readyState === 1) ws.send(JSON.stringify(obj)); }

function sendSize(){
  const wpx = Math.max(900, Math.floor(window.innerWidth));
  const hpx = Math.max(560, Math.floor(window.innerHeight));
  cv.style.width = Math.min(wpx, window.innerWidth) + 'px';
  cv.style.height = Math.min(hpx, window.innerHeight) + 'px';
  send({e:'size', w:wpx, h:hpx});
}

function draw(d){
  if(d[0] !== 70) return;
  const dv = new DataView(d.buffer, d.byteOffset, d.byteLength);
  const fw = dv.getUint16(1, true), fh = dv.getUint16(3, true);
  if(fw !== w || fh !== h){
    w = fw; h = fh; cv.width = w; cv.height = h; img = ctx.createImageData(w, h);
    const ratio = w / Math.max(1, h);
    const maxW = window.innerWidth, maxH = window.innerHeight;
    let cw = maxW, ch = maxW / ratio;
    if(ch > maxH){ ch = maxH; cw = maxH * ratio; }
    cv.style.width = Math.floor(cw) + 'px';
    cv.style.height = Math.floor(ch) + 'px';
    scale = w / Math.max(1, Math.floor(cw));
  }
  const px = img.data;
  let p = 5, i = 0, n = w * h;
  while(i < n){
    const run = d[p]; const r = d[p+1], g = d[p+2], b = d[p+3]; p += 4;
    for(let k = 0; k < run && i < n; k++, i++){
      const o = i * 4;
      px[o] = r; px[o+1] = g; px[o+2] = b; px[o+3] = 255;
    }
  }
  ctx.putImageData(img, 0, 0);
}

function pos(ev){
  const r = cv.getBoundingClientRect();
  return { x: (ev.clientX - r.left) * (w / r.width), y: (ev.clientY - r.top) * (h / r.height) };
}
cv.addEventListener('pointermove', ev => { if(ev.buttons || performance.now()-lastMove>16){ lastMove=performance.now(); const p=pos(ev); send({e:'move', x:p.x, y:p.y}); }});
cv.addEventListener('pointerdown', ev => { cv.focus(); cv.setPointerCapture(ev.pointerId); const p=pos(ev);
  if(ev.button === 2){ send({e:'right', x:p.x, y:p.y}); } else { send({e:'down', x:p.x, y:p.y, dbl:ev.detail>1?1:0}); } ev.preventDefault(); });
cv.addEventListener('pointerup', ev => { const p=pos(ev); send({e:'up', x:p.x, y:p.y}); });
cv.addEventListener('contextmenu', ev => ev.preventDefault());
cv.addEventListener('wheel', ev => { send({e:'wheel', dy: ev.deltaY/100, dx: ev.deltaX/100}); ev.preventDefault(); }, {passive:false});

const NAMED = new Set(['Space','Enter','Escape','Tab','Backspace','Delete','ArrowLeft','ArrowRight','ArrowUp','ArrowDown',
  'Home','End','PageUp','PageDown','F1','F2']);
window.addEventListener('keydown', ev => {
  if(['Space','ArrowLeft','ArrowRight','ArrowUp','ArrowDown','Backspace','Delete','Tab'].includes(ev.code) ||
     (ev.ctrlKey && ['s','z','y','a','c','v','d','x','e','n','o','+','-'].includes(ev.key.toLowerCase()))){
    ev.preventDefault();
  }
  const key = NAMED.has(ev.code) || NAMED.has(ev.key) ? (NAMED.has(ev.code) ? ev.code : ev.key) :
              (ev.key.length === 1 ? ev.key : '');
  if(!key) return;
  send({e:'key', c:key, ctrl:ev.ctrlKey?1:0, shift:ev.shiftKey?1:0, alt:ev.altKey?1:0});
});
window.addEventListener('resize', () => { if(ws && ws.readyState===1) sendSize(); });
window.addEventListener('beforeunload', () => { if(ws) ws.close(); });
connect();
</script></body></html>
"#;
