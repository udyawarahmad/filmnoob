//! Small helpers shared across the application.

/// A frame rate that needs drop-frame numbering, as `(nominal, drop)`.
fn drop_frame(fps: f64) -> Option<(u64, u64)> {
    let candidates = [(30000.0 / 1001.0, 30u64, 2u64), (60000.0 / 1001.0, 60, 4)];
    for (rate, nominal, drop) in candidates {
        if (fps - rate).abs() < 0.02 {
            return Some((nominal, drop));
        }
    }
    None
}

/// Frame number for a time, rounded to the nearest frame so that a scrub to
/// 3.1999 s at 30 fps lands on frame 96 and not 95.
pub fn frame_at(t: f64, fps: f64) -> u64 {
    (t.max(0.0) * fps).round().max(0.0) as u64
}

/// SMPTE timecode. Drop-frame rates (29.97, 59.94) are labelled exactly the
/// way a broadcast deck does, skipping frame numbers 00 and 01 each minute
/// (except every tenth).
pub fn timecode(t: f64, fps: f64) -> String {
    let mut n = frame_at(t, fps);
    if let Some((nominal, drop)) = drop_frame(fps) {
        let per_ten = nominal * 600 - drop * 9;
        let per_minute = nominal * 60 - drop;
        let tens = n / per_ten;
        let rest = n % per_ten;
        n += drop * 9 * tens;
        if rest >= drop {
            n += drop * ((rest - drop) / per_minute);
        }
        let f = n % nominal;
        let total_s = n / nominal;
        let (h, m, s) = (total_s / 3600, (total_s % 3600) / 60, total_s % 60);
        return if h > 0 {
            format!("{:02}:{:02}:{:02};{:02}", h, m, s, f)
        } else {
            format!("{:02}:{:02};{:02}", m, s, f)
        };
    }
    let nominal = fps.round().max(1.0) as u64;
    let f = n % nominal;
    let total_s = n / nominal;
    let (h, m, s) = (total_s / 3600, (total_s % 3600) / 60, total_s % 60);
    if h > 0 {
        format!("{:02}:{:02}:{:02}:{:02}", h, m, s, f)
    } else {
        format!("{:02}:{:02}:{:02}", m, s, f)
    }
}

/// Always `HH:MM:SS:FF`, for interchange files where the shape matters.
pub fn timecode_full(t: f64, fps: f64) -> String {
    let tc = timecode(t, fps);
    if drop_frame(fps).is_some() {
        let parts: Vec<&str> = tc.split(&[':', ';'][..]).collect();
        match parts.len() {
            3 => format!("00:{};{};{}", parts[0], parts[1], parts[2]),
            4 => format!("{}:{};{};{}", parts[0], parts[1], parts[2], parts[3]),
            _ => tc,
        }
    } else {
        let parts: Vec<&str> = tc.split(':').collect();
        match parts.len() {
            3 => format!("00:{}:{}:{}", parts[0], parts[1], parts[2]),
            4 => tc,
            _ => tc,
        }
    }
}

/// Parses `HH:MM:SS:FF`, `MM:SS:FF`, `HH:MM:SS;FF` or plain seconds.
pub fn parse_timecode(text: &str, fps: f64) -> Option<f64> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    if !t.contains(':') && !t.contains(';') {
        return t.parse::<f64>().ok();
    }
    let parts: Vec<String> = t
        .split(&[':', ';'][..])
        .map(|p| p.trim().to_string())
        .collect();
    let nums: Option<Vec<f64>> = parts.iter().map(|p| p.parse::<f64>().ok()).collect();
    let n = nums?;
    let nominal = fps.round().max(1.0);
    let (h, m, s, f) = match n.len() {
        4 => (n[0], n[1], n[2], n[3]),
        3 => (0.0, n[0], n[1], n[2]),
        2 => (0.0, 0.0, n[0], n[1]),
        _ => return None,
    };
    Some(h * 3600.0 + m * 60.0 + s + f / nominal)
}

pub fn timecode_short(t: f64) -> String {
    let t = t.max(0.0);
    let m = (t / 60.0).floor() as u64;
    let s = t - m as f64 * 60.0;
    format!("{}:{:04.1}", m, s)
}

pub fn fmt_num(v: f32, decimals: usize) -> String {
    if decimals == 0 {
        format!("{}", v.round() as i64)
    } else {
        format!("{:.*}", decimals, v)
    }
}

pub fn fmt_signed(v: f32, decimals: usize) -> String {
    if v > 0.0 {
        format!("+{:.*}", decimals, v)
    } else {
        format!("{:.*}", decimals, v)
    }
}

pub fn fmt_bytes(b: f64) -> String {
    if b > 1e9 {
        format!("{:.2} GB", b / 1e9)
    } else if b > 1e6 {
        format!("{:.1} MB", b / 1e6)
    } else if b > 1e3 {
        format!("{:.0} KB", b / 1e3)
    } else {
        format!("{:.0} B", b)
    }
}

pub fn hash_id(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

pub fn clamp(v: f32, lo: f32, hi: f32) -> f32 {
    v.max(lo).min(hi)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn relative_to_home(p: &str) -> String {
    if let Some(home) = std::env::var_os("HOME") {
        let home = home.to_string_lossy().to_string();
        if p.starts_with(&home) {
            return p.replacen(&home, "~", 1);
        }
    }
    p.to_string()
}

pub fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(n.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

/// Simple deterministic pseudo random generator (xorshift).
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(2862933555777941757).wrapping_add(3037000493) | 1)
    }
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 32) as u32
    }
    pub fn f32(&mut self) -> f32 {
        (self.next_u32() & 0xFFFFFF) as f32 / 16777215.0
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f32()
    }
}
