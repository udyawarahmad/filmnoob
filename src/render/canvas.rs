//! Software rasteriser: an RGBA8 canvas with anti-aliased primitives,
//! gradients, image blitting and text drawing.

use crate::font::TextEngine;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Color {
        Color { r, g, b, a }
    }
    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color { r, g, b, a: 255 }
    }
    pub const fn hex(v: u32) -> Color {
        Color {
            r: ((v >> 16) & 0xFF) as u8,
            g: ((v >> 8) & 0xFF) as u8,
            b: (v & 0xFF) as u8,
            a: 255,
        }
    }
    #[allow(dead_code)]
    pub fn with_a(self, a: u8) -> Color {
        Color { a, ..self }
    }
    pub fn fade(self, k: f32) -> Color {
        Color {
            a: ((self.a as f32) * k.clamp(0.0, 1.0)) as u8,
            ..self
        }
    }
    pub fn mix(self, other: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let l = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u8;
        Color {
            r: l(self.r, other.r),
            g: l(self.g, other.g),
            b: l(self.b, other.b),
            a: l(self.a, other.a),
        }
    }
    /// scale brightness (for hover/active states)
    pub fn lighten(self, k: f32) -> Color {
        let f = |v: u8| ((v as f32) + (255.0 - v as f32) * k.clamp(0.0, 1.0)) as u8;
        Color {
            r: f(self.r),
            g: f(self.g),
            b: f(self.b),
            a: self.a,
        }
    }
    pub fn darken(self, k: f32) -> Color {
        let f = |v: u8| ((v as f32) * (1.0 - k.clamp(0.0, 1.0))) as u8;
        Color {
            r: f(self.r),
            g: f(self.g),
            b: f(self.b),
            a: self.a,
        }
    }
    #[allow(dead_code)]
    pub fn to_u32(self) -> u32 {
        ((self.r as u32) << 24) | ((self.g as u32) << 16) | ((self.b as u32) << 8) | self.a as u32
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w * 0.5
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h * 0.5
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && py >= self.y && px < self.x + self.w && py < self.y + self.h
    }
    pub fn inset(&self, d: f32) -> Rect {
        Rect::new(self.x + d, self.y + d, self.w - d * 2.0, self.h - d * 2.0)
    }
    pub fn intersect(&self, o: Rect) -> Rect {
        let x0 = self.x.max(o.x);
        let y0 = self.y.max(o.y);
        let x1 = self.right().min(o.right());
        let y1 = self.bottom().min(o.bottom());
        Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
    }
    pub fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }
    pub fn shrink_side(&self, l: f32, t: f32, r: f32, b: f32) -> Rect {
        Rect::new(self.x + l, self.y + t, (self.w - l - r).max(0.0), (self.h - t - b).max(0.0))
    }
}

pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
    pub clip: Rect,
    /// When true the canvas is treated as a straight-alpha layer (used for
    /// compositing text/overlay layers) instead of an opaque surface.
    pub alpha_layers: bool,
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Canvas {
        Canvas {
            w,
            h,
            px: vec![0; (w * h * 4) as usize],
            clip: Rect::new(0.0, 0.0, w as f32, h as f32),
            alpha_layers: false,
        }
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        if self.w == w && self.h == h {
            return;
        }
        self.w = w;
        self.h = h;
        self.px = vec![0; (w * h * 4) as usize];
        self.clip = Rect::new(0.0, 0.0, w as f32, h as f32);
    }

    pub fn set_clip(&mut self, r: Rect) -> Rect {
        let old = self.clip;
        self.clip = r.intersect(Rect::new(0.0, 0.0, self.w as f32, self.h as f32));
        old
    }

    pub fn reset_clip(&mut self) {
        self.clip = Rect::new(0.0, 0.0, self.w as f32, self.h as f32);
    }

    pub fn clear(&mut self, c: Color) {
        let v = [c.r, c.g, c.b, c.a];
        for p in self.px.chunks_exact_mut(4) {
            p.copy_from_slice(&v);
        }
    }

    #[inline]
    fn blend_px(&mut self, x: i32, y: i32, c: Color, cov: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let a = (c.a as f32 / 255.0) * cov;
        if a <= 0.0 {
            return;
        }
        let i = ((y * self.w + x) * 4) as usize;
        if self.alpha_layers {
            let dst_a = self.px[i + 3] as f32 / 255.0;
            let out_a = a + dst_a * (1.0 - a);
            if out_a <= 0.0001 {
                return;
            }
            for k in 0..3 {
                let src = [c.r, c.g, c.b][k] as f32;
                let d = self.px[i + k] as f32 * dst_a;
                self.px[i + k] = ((src * a + d * (1.0 - a)) / out_a).clamp(0.0, 255.0) as u8;
            }
            self.px[i + 3] = (out_a * 255.0) as u8;
            return;
        }
        let dst = &mut self.px[i..i + 4];
        if a >= 0.999 {
            dst[0] = c.r;
            dst[1] = c.g;
            dst[2] = c.b;
            dst[3] = 255;
            return;
        }
        let inv = 1.0 - a;
        dst[0] = (c.r as f32 * a + dst[0] as f32 * inv) as u8;
        dst[1] = (c.g as f32 * a + dst[1] as f32 * inv) as u8;
        dst[2] = (c.b as f32 * a + dst[2] as f32 * inv) as u8;
        dst[3] = 255;
    }

    pub fn fill_rect(&mut self, r: Rect, c: Color) {
        let r = r.intersect(self.clip);
        if r.is_empty() {
            return;
        }
        let x0 = r.x.floor().max(0.0) as i32;
        let y0 = r.y.floor().max(0.0) as i32;
        let x1 = r.right().ceil().min(self.w as f32) as i32;
        let y1 = r.bottom().ceil().min(self.h as f32) as i32;
        let (cx0, cy0, cx1, cy1) = (
            r.x.ceil() as i32,
            r.y.ceil() as i32,
            r.right().floor() as i32,
            r.bottom().floor() as i32,
        );
        // partially covered edge pixels
        for y in y0..y1 {
            for x in x0..x1 {
                let px0 = (x as f32).max(r.x);
                let px1 = ((x + 1) as f32).min(r.right());
                let py0 = (y as f32).max(r.y);
                let py1 = ((y + 1) as f32).min(r.bottom());
                let cov = ((px1 - px0).max(0.0)) * ((py1 - py0).max(0.0));
                let edge = x < cx0 || y < cy0 || x >= cx1 || y >= cy1;
                if edge {
                    if cov > 0.0 {
                        self.blend_px(x, y, c, cov);
                    }
                } else {
                    self.blend_px(x, y, c, 1.0);
                }
            }
        }
    }

    pub fn fill_rect_i(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        self.fill_rect(Rect::new(x as f32, y as f32, w as f32, h as f32), c);
    }

    pub fn vgradient(&mut self, r: Rect, top: Color, bottom: Color) {
        let r = r.intersect(self.clip);
        if r.is_empty() {
            return;
        }
        let y0 = r.y.floor().max(0.0) as i32;
        let y1 = r.bottom().ceil().min(self.h as f32) as i32;
        for y in y0..y1 {
            let t = ((y as f32 + 0.5) - r.y) / r.h.max(1.0);
            let c = top.mix(bottom, t);
            self.fill_rect(Rect::new(r.x, y as f32, r.w, 1.0), c);
        }
    }

    pub fn hgradient(&mut self, r: Rect, left: Color, right: Color) {
        let r = r.intersect(self.clip);
        if r.is_empty() {
            return;
        }
        let x0 = r.x.floor().max(0.0) as i32;
        let x1 = r.right().ceil().min(self.w as f32) as i32;
        for x in x0..x1 {
            let t = ((x as f32 + 0.5) - r.x) / r.w.max(1.0);
            let c = left.mix(right, t);
            self.fill_rect(Rect::new(x as f32, r.y, 1.0, r.h), c);
        }
    }

    /// Anti-aliased rounded rectangle using a signed distance field.
    pub fn round_rect(&mut self, r: Rect, radius: f32, c: Color) {
        let r = r.intersect(self.clip);
        if r.is_empty() {
            return;
        }
        let rad = radius.min(r.w * 0.5).min(r.h * 0.5).max(0.0);
        let hx = r.w * 0.5;
        let hy = r.h * 0.5;
        let cx = r.x + hx;
        let cy = r.y + hy;
        let inner_x = (hx - rad).max(0.0);
        let inner_y = (hy - rad).max(0.0);
        let x0 = r.x.floor().max(0.0) as i32;
        let y0 = r.y.floor().max(0.0) as i32;
        let x1 = r.right().ceil().min(self.w as f32) as i32;
        let y1 = r.bottom().ceil().min(self.h as f32) as i32;
        for y in y0..y1 {
            let py = y as f32 + 0.5 - cy;
            for x in x0..x1 {
                let px = x as f32 + 0.5 - cx;
                let qx = px.abs() - inner_x;
                let qy = py.abs() - inner_y;
                let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt()
                    + qx.max(qy).min(0.0)
                    - rad;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, c, cov);
                }
            }
        }
    }

    pub fn round_rect_i(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, c: Color) {
        self.round_rect(Rect::new(x, y, w, h), radius, c);
    }

    pub fn round_rect_stroke(&mut self, r: Rect, radius: f32, width: f32, c: Color) {
        let rad = radius.min(r.w * 0.5).min(r.h * 0.5).max(0.0);
        let clip = self.clip.intersect(r.inset(-width - 1.0));
        let x0 = (clip.x).floor().max(0.0) as i32;
        let y0 = (clip.y).floor().max(0.0) as i32;
        let x1 = (clip.right()).ceil().min(self.w as f32) as i32;
        let y1 = (clip.bottom()).ceil().min(self.h as f32) as i32;
        let hx = r.w * 0.5;
        let hy = r.h * 0.5;
        let cx = r.x + hx;
        let cy = r.y + hy;
        let inner_x = (hx - rad).max(0.0);
        let inner_y = (hy - rad).max(0.0);
        for y in y0..y1 {
            let py = y as f32 + 0.5 - cy;
            for x in x0..x1 {
                let px = x as f32 + 0.5 - cx;
                let qx = px.abs() - inner_x;
                let qy = py.abs() - inner_y;
                let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt()
                    + qx.max(qy).min(0.0)
                    - rad;
                // band: |d - w/2| <= w/2
                let dd = (d - width * 0.5).abs() - width * 0.5;
                let cov = (0.5 - dd).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, c, cov);
                }
            }
        }
    }

    pub fn stroke_rect(&mut self, r: Rect, w: f32, c: Color) {
        self.fill_rect(Rect::new(r.x, r.y, r.w, w), c);
        self.fill_rect(Rect::new(r.x, r.bottom() - w, r.w, w), c);
        self.fill_rect(Rect::new(r.x, r.y + w, w, r.h - 2.0 * w), c);
        self.fill_rect(Rect::new(r.right() - w, r.y + w, w, r.h - 2.0 * w), c);
    }

    pub fn circle(&mut self, cx: f32, cy: f32, radius: f32, c: Color) {
        let r = Rect::new(cx - radius - 1.0, cy - radius - 1.0, radius * 2.0 + 2.0, radius * 2.0 + 2.0)
            .intersect(self.clip);
        if r.is_empty() {
            return;
        }
        let x0 = r.x.floor().max(0.0) as i32;
        let y0 = r.y.floor().max(0.0) as i32;
        let x1 = r.right().ceil().min(self.w as f32) as i32;
        let y1 = r.bottom().ceil().min(self.h as f32) as i32;
        for y in y0..y1 {
            for x in x0..x1 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                let cov = (radius - d + 0.5).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, c, cov);
                }
            }
        }
    }

    pub fn circle_stroke(&mut self, cx: f32, cy: f32, radius: f32, width: f32, c: Color) {
        let outer = radius + width * 0.5 + 1.0;
        let r = Rect::new(cx - outer, cy - outer, outer * 2.0, outer * 2.0).intersect(self.clip);
        let x0 = r.x.floor().max(0.0) as i32;
        let y0 = r.y.floor().max(0.0) as i32;
        let x1 = r.right().ceil().min(self.w as f32) as i32;
        let y1 = r.bottom().ceil().min(self.h as f32) as i32;
        for y in y0..y1 {
            for x in x0..x1 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                let dd = (d - radius).abs() - width * 0.5;
                let cov = (0.5 - dd).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, c, cov);
                }
            }
        }
    }

    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, c: Color) {
        let pad = width * 0.5 + 1.0;
        let r = Rect::new(
            x0.min(x1) - pad,
            y0.min(y1) - pad,
            (x1 - x0).abs() + pad * 2.0,
            (y1 - y0).abs() + pad * 2.0,
        )
        .intersect(self.clip);
        if r.is_empty() {
            return;
        }
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len2 = (dx * dx + dy * dy).max(0.0001);
        let hw = width * 0.5;
        let rx0 = r.x.floor().max(0.0) as i32;
        let ry0 = r.y.floor().max(0.0) as i32;
        let rx1 = r.right().ceil().min(self.w as f32) as i32;
        let ry1 = r.bottom().ceil().min(self.h as f32) as i32;
        for y in ry0..ry1 {
            for x in rx0..rx1 {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                let mut t = ((px - x0) * dx + (py - y0) * dy) / len2;
                t = t.clamp(0.0, 1.0);
                let qx = x0 + t * dx - px;
                let qy = y0 + t * dy - py;
                let d = (qx * qx + qy * qy).sqrt();
                let cov = (hw - d + 0.5).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, c, cov);
                }
            }
        }
    }

    pub fn poly(&mut self, pts: &[(f32, f32)], c: Color) {
        if pts.len() < 3 {
            return;
        }
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;
        for p in pts {
            min_x = min_x.min(p.0);
            min_y = min_y.min(p.1);
            max_x = max_x.max(p.0);
            max_y = max_y.max(p.1);
        }
        let r = Rect::new(min_x, min_y, max_x - min_x, max_y - min_y).intersect(self.clip);
        if r.is_empty() {
            return;
        }
        let y0 = r.y.floor().max(0.0) as i32;
        let y1 = r.bottom().ceil().min(self.h as f32) as i32;
        for y in y0..y1 {
            let sy = y as f32 + 0.5;
            let mut xs: Vec<f32> = Vec::new();
            for i in 0..pts.len() {
                let a = pts[i];
                let b = pts[(i + 1) % pts.len()];
                if (a.1 <= sy && b.1 > sy) || (b.1 <= sy && a.1 > sy) {
                    let t = (sy - a.1) / (b.1 - a.1);
                    xs.push(a.0 + t * (b.0 - a.0));
                }
            }
            if xs.len() < 2 {
                continue;
            }
            xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            for pair in xs.chunks(2) {
                if pair.len() == 2 {
                    self.fill_rect(Rect::new(pair[0], y as f32, pair[1] - pair[0], 1.0), c);
                }
            }
        }
    }

    /// Blit an RGBA image (with bilinear filtering) into a destination rect.
    pub fn blit_rgba(&mut self, dst: Rect, src: &[u8], sw: usize, sh: usize) {
        let r = dst.intersect(self.clip);
        if r.is_empty() || sw == 0 || sh == 0 || src.len() < sw * sh * 4 {
            return;
        }
        let x0 = r.x.floor().max(0.0) as i32;
        let y0 = r.y.floor().max(0.0) as i32;
        let x1 = r.right().ceil().min(self.w as f32) as i32;
        let y1 = r.bottom().ceil().min(self.h as f32) as i32;
        for y in y0..y1 {
            let v = ((y as f32 + 0.5 - dst.y) / dst.h.max(1.0)).clamp(0.0, 0.9999);
            let fy = v * sh as f32 - 0.5;
            let iy = fy.floor();
            let ty = fy - iy;
            let iy0 = (iy as isize).clamp(0, sh as isize - 1) as usize;
            let iy1 = (iy as isize + 1).clamp(0, sh as isize - 1) as usize;
            for x in x0..x1 {
                let u = ((x as f32 + 0.5 - dst.x) / dst.w.max(1.0)).clamp(0.0, 0.9999);
                let fx = u * sw as f32 - 0.5;
                let ix = fx.floor();
                let tx = fx - ix;
                let ix0 = (ix as isize).clamp(0, sw as isize - 1) as usize;
                let ix1 = (ix as isize + 1).clamp(0, sw as isize - 1) as usize;
                let p00 = (iy0 * sw + ix0) * 4;
                let p10 = (iy0 * sw + ix1) * 4;
                let p01 = (iy1 * sw + ix0) * 4;
                let p11 = (iy1 * sw + ix1) * 4;
                let mut c = [0u8; 4];
                for k in 0..4 {
                    let a = src[p00 + k] as f32 * (1.0 - tx) + src[p10 + k] as f32 * tx;
                    let b = src[p01 + k] as f32 * (1.0 - tx) + src[p11 + k] as f32 * tx;
                    c[k] = (a * (1.0 - ty) + b * ty) as u8;
                }
                let alpha = c[3] as f32 / 255.0;
                if alpha > 0.001 {
                    self.blend_px(
                        x,
                        y,
                        Color::new(c[0], c[1], c[2], 255),
                        alpha,
                    );
                }
            }
        }
    }

    /// Draw text with the baseline at `y`; returns the advance width.
    pub fn text(
        &mut self,
        te: &mut TextEngine,
        font: u8,
        px: f32,
        x: f32,
        y: f32,
        s: &str,
        c: Color,
    ) -> f32 {
        let mut pen = x;
        let clip = self.clip;
        for ch in s.chars() {
            if ch == '\n' {
                continue;
            }
            let bm = te.glyph(font, px, ch);
            if bm.w > 0 {
                let ox = pen.round() as i32 + bm.left;
                let oy = y.round() as i32 - bm.top;
                let px_w = bm.w as i32;
                let px_h = bm.h as i32;
                for gy in 0..px_h {
                    let cy = oy + gy;
                    if cy < clip.y as i32 || cy >= clip.bottom() as i32 {
                        continue;
                    }
                    for gx in 0..px_w {
                        let cx = ox + gx;
                        if cx < clip.x as i32 || cx >= clip.right() as i32 {
                            continue;
                        }
                        let a = bm.pixels[(gy * px_w + gx) as usize];
                        if a > 0 {
                            self.blend_px(cx, cy, c, a as f32 / 255.0);
                        }
                    }
                }
            }
            pen += bm.advance;
        }
        pen - x
    }

    pub fn text_shadow(
        &mut self,
        te: &mut TextEngine,
        font: u8,
        px: f32,
        x: f32,
        y: f32,
        s: &str,
        c: Color,
        shadow: Color,
    ) -> f32 {
        self.text(te, font, px, x + 1.0, y + 1.0, s, shadow);
        self.text(te, font, px, x, y, s, c)
    }

    /// Snapshot of the canvas as PNG bytes.
    pub fn to_png(&self) -> Vec<u8> {
        crate::io::png::encode_rgba(self.w as usize, self.h as usize, &self.px)
    }
}
