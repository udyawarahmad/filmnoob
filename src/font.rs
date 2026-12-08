//! A small TrueType text engine written from scratch (no external crates).
//!
//! Supports: `cmap` formats 4 and 12, simple + composite `glyf` outlines,
//! `hmtx` advances, `kern` format 0, quadratic-bezier flattening and an
//! anti-aliased scanline rasteriser.  Glyph bitmaps are cached per size.

use std::collections::HashMap;
use std::rc::Rc;

const SANS: &[u8] = include_bytes!("../assets/fonts/DejaVuSans.ttf");
const SANS_BOLD: &[u8] = include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf");
const MONO: &[u8] = include_bytes!("../assets/fonts/DejaVuSansMono.ttf");

pub const FONT_SANS: u8 = 0;
pub const FONT_BOLD: u8 = 1;
pub const FONT_MONO: u8 = 2;

#[derive(Clone, Debug)]
pub struct Bitmap {
    pub w: u32,
    pub h: u32,
    /// offset from pen position to the left edge of the bitmap (pixels)
    pub left: i32,
    /// offset from baseline up to the top edge of the bitmap (pixels, positive = up)
    pub top: i32,
    pub advance: f32,
    pub pixels: Rc<Vec<u8>>,
}

impl Bitmap {
    fn empty(advance: f32) -> Bitmap {
        Bitmap { w: 0, h: 0, left: 0, top: 0, advance, pixels: Rc::new(Vec::new()) }
    }
}

#[derive(Clone, Copy)]
struct Table {
    off: usize,
    len: usize,
}

pub struct Face {
    data: &'static [u8],
    upem: f32,
    pub ascender: f32,
    pub descender: f32,
    pub line_gap: f32,
    num_glyphs: u16,
    loc_format: i16,
    num_hmetrics: u16,
    cmap4: Option<usize>,
    cmap12: Option<usize>,
    glyf: Option<Table>,
    loca: Option<Table>,
    hmtx: Option<Table>,
    kern: Option<Table>,
}

fn u8_at(d: &[u8], o: usize) -> u8 {
    *d.get(o).unwrap_or(&0)
}
fn u16_at(d: &[u8], o: usize) -> u16 {
    ((u8_at(d, o) as u16) << 8) | u8_at(d, o + 1) as u16
}
fn i16_at(d: &[u8], o: usize) -> i16 {
    u16_at(d, o) as i16
}
fn u32_at(d: &[u8], o: usize) -> u32 {
    ((u8_at(d, o) as u32) << 24)
        | ((u8_at(d, o + 1) as u32) << 16)
        | ((u8_at(d, o + 2) as u32) << 8)
        | u8_at(d, o + 3) as u32
}

impl Face {
    pub fn new(data: &'static [u8]) -> Face {
        let num_tables = u16_at(data, 4) as usize;
        let find = |tag: &[u8; 4]| -> Option<Table> {
            for i in 0..num_tables {
                let rec = 12 + i * 16;
                if &data[rec..rec + 4] == tag {
                    let off = u32_at(data, rec + 8) as usize;
                    let len = u32_at(data, rec + 12) as usize;
                    return Some(Table { off, len });
                }
            }
            None
        };
        let head = find(b"head");
        let hhea = find(b"hhea");
        let maxp = find(b"maxp");
        let hmtx = find(b"hmtx");
        let loca = find(b"loca");
        let glyf = find(b"glyf");
        let kern = find(b"kern");

        let upem = head.map(|t| u16_at(data, t.off + 18) as f32).unwrap_or(1000.0).max(1.0);
        let loc_format = head.map(|t| i16_at(data, t.off + 50)).unwrap_or(0);
        let ascender = hhea.map(|t| i16_at(data, t.off + 4) as f32).unwrap_or(upem * 0.8);
        let descender = hhea.map(|t| i16_at(data, t.off + 6) as f32).unwrap_or(-upem * 0.2);
        let line_gap = hhea.map(|t| i16_at(data, t.off + 8) as f32).unwrap_or(0.0);
        let num_hmetrics = hhea.map(|t| u16_at(data, t.off + 34)).unwrap_or(0);
        let num_glyphs = maxp.map(|t| u16_at(data, t.off + 4)).unwrap_or(0);

        // cmap
        let mut cmap4 = None;
        let mut cmap12 = None;
        if let Some(cmap) = find(b"cmap") {
            let n = u16_at(data, cmap.off + 2) as usize;
            for i in 0..n {
                let rec = cmap.off + 4 + i * 8;
                let plat = u16_at(data, rec);
                let enc = u16_at(data, rec + 2);
                let sub = cmap.off + u32_at(data, rec + 4) as usize;
                let format = u16_at(data, sub);
                let unicode = plat == 0 || (plat == 3 && (enc == 1 || enc == 10));
                if unicode && format == 4 && cmap4.is_none() {
                    cmap4 = Some(sub);
                }
                if unicode && format == 12 && cmap12.is_none() {
                    cmap12 = Some(sub);
                }
            }
        }

        Face {
            data,
            upem,
            ascender,
            descender,
            line_gap,
            num_glyphs,
            loc_format,
            num_hmetrics,
            cmap4,
            cmap12,
            glyf,
            loca,
            hmtx,
            kern,
        }
    }

    pub fn units_per_em(&self) -> f32 {
        self.upem
    }

    /// Normalised (per-em) ascent, used for line layout.
    pub fn ascent_ratio(&self) -> f32 {
        self.ascender / self.upem
    }
    pub fn descent_ratio(&self) -> f32 {
        -self.descender / self.upem
    }

    pub fn glyph_index(&self, ch: char) -> u16 {
        let c = ch as u32;
        if let Some(sub) = self.cmap12 {
            let n_groups = u32_at(self.data, sub + 12) as usize;
            let mut lo = 0usize;
            let mut hi = n_groups;
            while lo < hi {
                let mid = (lo + hi) / 2;
                let g = sub + 16 + mid * 12;
                let start = u32_at(self.data, g);
                let end = u32_at(self.data, g + 4);
                if c < start {
                    hi = mid;
                } else if c > end {
                    lo = mid + 1;
                } else {
                    return (u32_at(self.data, g + 8) + (c - start)) as u16;
                }
            }
        }
        if let Some(sub) = self.cmap4 {
            let seg_x2 = u16_at(self.data, sub + 6) as usize;
            let seg_count = seg_x2 / 2;
            let ends = sub + 14;
            let starts = ends + seg_x2 + 2;
            let deltas = starts + seg_x2;
            let ranges = deltas + seg_x2;
            if c <= 0xFFFF {
                for i in 0..seg_count {
                    let end = u16_at(self.data, ends + i * 2);
                    if (c as u16) > end {
                        continue;
                    }
                    let start = u16_at(self.data, starts + i * 2);
                    if (c as u16) < start {
                        break;
                    }
                    let delta = i16_at(self.data, deltas + i * 2) as i32;
                    let range_off = u16_at(self.data, ranges + i * 2) as usize;
                    if range_off == 0 {
                        return (((c as i32) + delta) & 0xFFFF) as u16;
                    }
                    let addr = ranges + i * 2 + range_off + ((c as usize) - start as usize) * 2;
                    let g = u16_at(self.data, addr);
                    if g == 0 {
                        return 0;
                    }
                    return (((g as i32) + delta) & 0xFFFF) as u16;
                }
            }
        }
        0
    }

    /// Advance width in font units.
    pub fn advance_units(&self, gid: u16) -> f32 {
        let hmtx = match self.hmtx {
            Some(h) => h,
            None => return self.upem * 0.5,
        };
        if self.num_hmetrics == 0 {
            return self.upem * 0.5;
        }
        let i = (gid as usize).min(self.num_hmetrics as usize - 1);
        u16_at(self.data, hmtx.off + i * 4) as f32
    }

    /// Kerning adjustment in font units between two glyph ids.
    pub fn kern_units(&self, a: u16, b: u16) -> f32 {
        let kern = match self.kern {
            Some(k) => k,
            None => return 0.0,
        };
        let d = self.data;
        let n_tables = u16_at(d, kern.off + 2) as usize;
        let mut off = kern.off + 4;
        for _ in 0..n_tables {
            let version = u16_at(d, off);
            let length = u16_at(d, off + 2) as usize;
            let coverage = u16_at(d, off + 4);
            let format = coverage >> 8;
            if version == 0 && format == 0 {
                let n_pairs = u16_at(d, off + 6) as usize;
                let key = ((a as u32) << 16) | b as u32;
                let mut lo = 0usize;
                let mut hi = n_pairs;
                while lo < hi {
                    let mid = (lo + hi) / 2;
                    let p = off + 14 + mid * 6;
                    let k = ((u16_at(d, p) as u32) << 16) | u16_at(d, p + 2) as u32;
                    if key < k {
                        hi = mid;
                    } else if key > k {
                        lo = mid + 1;
                    } else {
                        return i16_at(d, p + 4) as f32;
                    }
                }
            }
            if length == 0 {
                break;
            }
            off += length;
        }
        0.0
    }

    fn glyph_range(&self, gid: u16) -> Option<(usize, usize)> {
        let loca = self.loca?;
        let g = gid as usize;
        let d = self.data;
        let (start, end) = if self.loc_format == 0 {
            if g + 1 >= (loca.len / 2) {
                return None;
            }
            (
                u16_at(d, loca.off + g * 2) as usize * 2,
                u16_at(d, loca.off + (g + 1) * 2) as usize * 2,
            )
        } else {
            if g + 1 >= (loca.len / 4) {
                return None;
            }
            (
                u32_at(d, loca.off + g * 4) as usize,
                u32_at(d, loca.off + (g + 1) * 4) as usize,
            )
        };
        if end <= start {
            None
        } else {
            Some((start, end))
        }
    }

    /// Collect contours (already flattened to polylines) in pixel space with the
    /// baseline at y=0 and y pointing down.  `scale` = px_per_font_unit.
    fn outline(&self, gid: u16, scale: f32, out: &mut Vec<Vec<(f32, f32)>>, depth: u32) {
        if depth > 4 || gid == 0 || gid >= self.num_glyphs {
            return;
        }
        let (start, _end) = match self.glyph_range(gid) {
            Some(r) => r,
            None => return,
        };
        let glyf = match self.glyf {
            Some(g) => g,
            None => return,
        };
        let d = self.data;
        let base = glyf.off + start;
        if base + 10 > d.len() {
            return;
        }
        let n_contours = i16_at(d, base);
        if n_contours >= 0 {
            let nc = n_contours as usize;
            let mut p = base + 10;
            let mut end_pts = Vec::with_capacity(nc);
            for _ in 0..nc {
                end_pts.push(u16_at(d, p) as usize);
                p += 2;
            }
            let n_points = end_pts.last().map(|v| v + 1).unwrap_or(0);
            let instr_len = u16_at(d, p) as usize;
            p += 2 + instr_len;
            // flags
            let mut flags: Vec<u8> = Vec::with_capacity(n_points);
            while flags.len() < n_points {
                let f = u8_at(d, p);
                p += 1;
                flags.push(f);
                if f & 8 != 0 {
                    let rep = u8_at(d, p) as usize;
                    p += 1;
                    for _ in 0..rep {
                        if flags.len() < n_points {
                            flags.push(f);
                        }
                    }
                }
            }
            // x coords
            let mut xs: Vec<i32> = Vec::with_capacity(n_points);
            let mut v = 0i32;
            for &f in &flags {
                if f & 2 != 0 {
                    let dx = u8_at(d, p) as i32;
                    p += 1;
                    v += if f & 16 != 0 { dx } else { -dx };
                } else if f & 16 == 0 {
                    v += i16_at(d, p) as i32;
                    p += 2;
                }
                xs.push(v);
            }
            // y coords
            let mut ys: Vec<i32> = Vec::with_capacity(n_points);
            v = 0;
            for &f in &flags {
                if f & 4 != 0 {
                    let dy = u8_at(d, p) as i32;
                    p += 1;
                    v += if f & 32 != 0 { dy } else { -dy };
                } else if f & 32 == 0 {
                    v += i16_at(d, p) as i32;
                    p += 2;
                }
                ys.push(v);
            }
            let mut start_idx = 0usize;
            for &ep in &end_pts {
                if ep >= n_points || start_idx >= n_points {
                    break;
                }
                let mut pts: Vec<(f32, f32, bool)> = Vec::new();
                for i in start_idx..=ep {
                    pts.push((
                        xs[i] as f32 * scale,
                        -(ys[i] as f32) * scale,
                        flags[i] & 1 != 0,
                    ));
                }
                start_idx = ep + 1;
                flatten_contour(&pts, out);
            }
        } else {
            // composite glyph
            let mut p = base + 10;
            loop {
                if p + 4 > d.len() {
                    break;
                }
                let flags = u16_at(d, p);
                let comp_gid = u16_at(d, p + 2);
                p += 4;
                let (dx, dy);
                if flags & 0x0001 != 0 {
                    // ARG_1_AND_2_ARE_WORDS
                    let a1 = if flags & 0x0002 != 0 { i16_at(d, p) } else { u16_at(d, p) as i16 };
                    let a2 = if flags & 0x0002 != 0 {
                        i16_at(d, p + 2)
                    } else {
                        u16_at(d, p + 2) as i16
                    };
                    p += 4;
                    dx = a1 as f32;
                    dy = a2 as f32;
                } else {
                    let a1 = if flags & 0x0002 != 0 {
                        i16_at(d, p) as f32 / 2.0
                    } else {
                        u8_at(d, p) as f32
                    };
                    let a2 = if flags & 0x0002 != 0 {
                        i16_at(d, p + 2) as f32 / 2.0
                    } else {
                        u8_at(d, p + 1) as f32
                    };
                    p += 2;
                    dx = a1;
                    dy = a2;
                }
                let mut scale_x = 1.0f32;
                let mut scale_y = 1.0f32;
                let f2_14 = |v: i16| v as f32 / 16384.0;
                if flags & 0x0008 != 0 {
                    let s = f2_14(i16_at(d, p));
                    p += 2;
                    scale_x = s;
                    scale_y = s;
                } else if flags & 0x0040 != 0 {
                    scale_x = f2_14(i16_at(d, p));
                    p += 2;
                    scale_y = f2_14(i16_at(d, p));
                    p += 2;
                } else if flags & 0x0080 != 0 {
                    scale_x = f2_14(i16_at(d, p));
                    scale_y = f2_14(i16_at(d, p + 2));
                    p += 4;
                }
                let before = out.len();
                self.outline(comp_gid, scale, out, depth + 1);
                let ox = dx * scale;
                let oy = -dy * scale;
                for c in out.iter_mut().skip(before) {
                    for pt in c.iter_mut() {
                        pt.0 = pt.0 * scale_x + ox;
                        pt.1 = pt.1 * scale_y + oy;
                    }
                }
                if flags & 0x0020 == 0 {
                    break;
                }
            }
        }
    }


    pub fn rasterize(&self, gid: u16, px: f32) -> Bitmap {
        let scale = px / self.upem;
        let advance = self.advance_units(gid) * scale;
        if gid == 0 {
            return Bitmap::empty(advance);
        }
        let mut contours: Vec<Vec<(f32, f32)>> = Vec::new();
        self.outline(gid, scale, &mut contours, 0);
        if std::env::var("FN_DEBUG_GLYPH").is_ok() {
            eprintln!("gid {} contours {} ", gid, contours.len());
            for c in &contours {
                let mut mn = (f32::MAX, f32::MAX);
                let mut mx = (f32::MIN, f32::MIN);
                for p in c { mn.0 = mn.0.min(p.0); mn.1 = mn.1.min(p.1); mx.0 = mx.0.max(p.0); mx.1 = mx.1.max(p.1); }
                eprintln!("   n={} bbox=({:.1},{:.1})-({:.1},{:.1})", c.len(), mn.0, mn.1, mx.0, mx.1);
            }
        }
        if contours.is_empty() {
            return Bitmap::empty(advance);
        }
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;
        for c in &contours {
            for p in c {
                min_x = min_x.min(p.0);
                min_y = min_y.min(p.1);
                max_x = max_x.max(p.0);
                max_y = max_y.max(p.1);
            }
        }
        if !min_x.is_finite() || !max_x.is_finite() {
            return Bitmap::empty(advance);
        }
        let pad = 1.0;
        let x0 = (min_x - pad).floor() as i32;
        let y0 = (min_y - pad).floor() as i32;
        let x1 = (max_x + pad).ceil() as i32;
        let y1 = (max_y + pad).ceil() as i32;
        let w = (x1 - x0).max(1) as u32;
        let h = (y1 - y0).max(1) as u32;
        if w > 512 || h > 512 || w * h > 200_000 {
            return Bitmap::empty(advance);
        }
        // Sample with 4 vertical sub-scanlines, analytic horizontal coverage.
        const SUB: usize = 4;
        let mut coverage = vec![0.0f32; (w * h) as usize];
        for row in 0..h {
            for s in 0..SUB {
                let sy = y0 as f32 + row as f32 + (s as f32 + 0.5) / SUB as f32;
                let mut crossings: Vec<(f32, i32)> = Vec::new();
                for c in &contours {
                    let n = c.len();
                    if n < 2 {
                        continue;
                    }
                    for i in 0..n {
                        let a = c[i];
                        let b = c[(i + 1) % n];
                        let (ya, yb) = (a.1, b.1);
                        if (ya <= sy && yb > sy) || (yb <= sy && ya > sy) {
                            let t = (sy - ya) / (yb - ya);
                            let x = a.0 + t * (b.0 - a.0);
                            crossings.push((x, if yb > ya { 1 } else { -1 }));
                        }
                    }
                }
                if crossings.len() < 2 {
                    continue;
                }
                crossings.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                let mut wind = 0i32;
                let mut span_start = 0f32;
                let mut spans: Vec<(f32, f32)> = Vec::new();
                for &(x, dir) in &crossings {
                    let prev = wind;
                    wind += dir;
                    if prev == 0 && wind != 0 {
                        span_start = x;
                    } else if prev != 0 && wind == 0 {
                        spans.push((span_start, x));
                    }
                }
                if std::env::var("FN_DEBUG_ROW").is_ok() && (sy - y0 as f32) > 28.0 && (sy - y0 as f32) < 30.0 {
                    eprintln!("sy={:.2} crossings={:?} spans={:?}", sy, crossings.iter().map(|c| (c.0.round(), c.1)).collect::<Vec<_>>(), spans);
                }
                for (sx, ex) in spans {
                    let mut sx = sx - x0 as f32;
                    let mut ex = ex - x0 as f32;
                    if ex < sx {
                        std::mem::swap(&mut sx, &mut ex);
                    }
                    let row_base = row * w;
                    let i0 = sx.floor().max(0.0) as u32;
                    let i1 = ex.ceil().min(w as f32) as u32;
                    for i in i0..i1 {
                        let l = (i as f32).max(sx);
                        let r = ((i + 1) as f32).min(ex);
                        if r > l {
                            coverage[(row_base + i) as usize] += (r - l) / SUB as f32;
                        }
                    }
                }
            }
        }
        let mut pixels = vec![0u8; (w * h) as usize];
        for (i, c) in coverage.iter().enumerate() {
            pixels[i] = (c.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
        Bitmap {
            w,
            h,
            left: x0,
            top: -y0,
            advance,
            pixels: Rc::new(pixels),
        }
    }
}

/// Flatten one TrueType contour (on/off curve points) into line segments.
fn flatten_contour(pts: &[(f32, f32, bool)], out: &mut Vec<Vec<(f32, f32)>>) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    // Start at an on-curve point (TrueType always has one, but be safe).
    let start_i = pts.iter().position(|p| p.2).unwrap_or(0);
    let mut poly: Vec<(f32, f32)> = Vec::new();
    let mut cur = (pts[start_i].0, pts[start_i].1);
    poly.push(cur);
    let mut k = 1usize;
    while k <= n {
        let idx = (start_i + k) % n;
        let p = pts[idx];
        if p.2 {
            cur = (p.0, p.1);
            poly.push(cur);
            k += 1;
        } else {
            let idx2 = (start_i + k + 1) % n;
            let q = pts[idx2];
            if q.2 {
                flatten_quad(cur, (p.0, p.1), (q.0, q.1), &mut poly);
                cur = (q.0, q.1);
                k += 2;
            } else {
                let mid = ((p.0 + q.0) * 0.5, (p.1 + q.1) * 0.5);
                flatten_quad(cur, (p.0, p.1), mid, &mut poly);
                cur = mid;
                k += 1;
            }
        }
    }
    if poly.len() >= 3 {
        out.push(poly);
    }
}

fn flatten_quad(p0: (f32, f32), c: (f32, f32), p1: (f32, f32), poly: &mut Vec<(f32, f32)>) {
    let d = (p0.0 - 2.0 * c.0 + p1.0).abs() + (p0.1 - 2.0 * c.1 + p1.1).abs();
    let steps = ((d * 1.2).sqrt() * 2.0).clamp(2.0, 18.0) as usize;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let mt = 1.0 - t;
        let x = mt * mt * p0.0 + 2.0 * mt * t * c.0 + t * t * p1.0;
        let y = mt * mt * p0.1 + 2.0 * mt * t * c.1 + t * t * p1.1;
        poly.push((x, y));
    }
}

pub struct TextEngine {
    faces: Vec<Face>,
    cache: HashMap<(u8, u16, u32), Rc<Bitmap>>,
}

impl TextEngine {
    pub fn new() -> TextEngine {
        TextEngine {
            faces: vec![Face::new(SANS), Face::new(SANS_BOLD), Face::new(MONO)],
            cache: HashMap::new(),
        }
    }

    pub fn face(&self, font: u8) -> &Face {
        &self.faces[(font as usize).min(self.faces.len() - 1)]
    }

    /// Total line height for a given pixel size.
    pub fn line_height(&self, font: u8, px: f32) -> f32 {
        let f = self.face(font);
        (f.ascender - f.descender + f.line_gap) / f.units_per_em() * px
    }

    pub fn ascent(&self, font: u8, px: f32) -> f32 {
        self.face(font).ascent_ratio() * px
    }

    pub fn glyph(&mut self, font: u8, px: f32, ch: char) -> Rc<Bitmap> {
        let size = px.round().max(4.0) as u16;
        let key = (font, size, ch as u32);
        if let Some(b) = self.cache.get(&key) {
            return b.clone();
        }
        let face = &self.faces[(font as usize).min(self.faces.len() - 1)];
        let gid = face.glyph_index(ch);
        let bmp = Rc::new(face.rasterize(gid, px));
        // keep the cache bounded
        if self.cache.len() > 4096 {
            self.cache.clear();
        }
        self.cache.insert(key, bmp.clone());
        bmp
    }

    pub fn measure(&mut self, font: u8, px: f32, text: &str) -> f32 {
        let mut w = 0.0;
        let mut prev: Option<u16> = None;
        for ch in text.chars() {
            let gid = self.face(font).glyph_index(ch);
            let g = self.glyph(font, px, ch);
            if let Some(p) = prev {
                w += self.face(font).kern_units(p, gid) * px / self.face(font).units_per_em();
            }
            w += g.advance;
            prev = Some(gid);
        }
        w
    }

    /// Width that fits `text` into `max_w`, appending an ellipsis when needed.
    pub fn measure_elided(&mut self, font: u8, px: f32, text: &str, max_w: f32) -> (String, f32) {
        if self.measure(font, px, text) <= max_w {
            return (text.to_string(), self.measure(font, px, text));
        }
        let mut out = String::new();
        let dots = "…";
        let dw = self.measure(font, px, dots);
        let mut w = 0.0;
        for ch in text.chars() {
            let cw = self.glyph(font, px, ch).advance;
            if w + cw + dw > max_w {
                break;
            }
            out.push(ch);
            w += cw;
        }
        out.push_str(dots);
        w += dw;
        (out, w)
    }
}
