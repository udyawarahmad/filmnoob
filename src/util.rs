//! Small helpers shared across the application.

pub fn timecode(t: f64, fps: f64) -> String {
    let t = t.max(0.0);
    let total = t.floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    let f = ((t - t.floor()) * fps).floor() as u64;
    if h > 0 {
        format!("{:02}:{:02}:{:02}:{:02}", h, m, s, f.min(99))
    } else {
        format!("{:02}:{:02}:{:02}", m, s, f.min(99))
    }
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
