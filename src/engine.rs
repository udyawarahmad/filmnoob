//! Rendering engine: procedural generators, the frame compositor, image
//! filters, text rendering and the audio mixer/synthesiser.

use crate::font::TextEngine;
use crate::io::png::Image;
use crate::model::*;
use crate::render::canvas::{Canvas, Color, Rect};
use crate::util::{lerp, Rng};
use std::rc::Rc;

// =================================================================== helpers

fn clamp255(v: f32) -> u8 {
    v.clamp(0.0, 255.0) as u8
}

pub fn resize_cover(src: &Image, w: usize, h: usize) -> Image {
    let mut out = Image::new(w, h);
    let scale = (w as f32 / src.w as f32).max(h as f32 / src.h as f32);
    let sw = (w as f32 / scale).min(src.w as f32);
    let sh = (h as f32 / scale).min(src.h as f32);
    let ox = (src.w as f32 - sw) * 0.5;
    let oy = (src.h as f32 - sh) * 0.5;
    for y in 0..h {
        let sy = oy + (y as f32 + 0.5) / h as f32 * sh;
        let sy0 = sy.floor().clamp(0.0, src.h as f32 - 1.0) as usize;
        let sy1 = (sy0 + 1).min(src.h - 1);
        let ty = sy - sy0 as f32;
        for x in 0..w {
            let sx = ox + (x as f32 + 0.5) / w as f32 * sw;
            let sx0 = sx.floor().clamp(0.0, src.w as f32 - 1.0) as usize;
            let sx1 = (sx0 + 1).min(src.w - 1);
            let tx = sx - sx0 as f32;
            let p00 = src.pixel(sx0, sy0);
            let p10 = src.pixel(sx1, sy0);
            let p01 = src.pixel(sx0, sy1);
            let p11 = src.pixel(sx1, sy1);
            let o = (y * w + x) * 4;
            for k in 0..4 {
                let a = p00[k] as f32 * (1.0 - tx) + p10[k] as f32 * tx;
                let b = p01[k] as f32 * (1.0 - tx) + p11[k] as f32 * tx;
                out.rgba[o + k] = (a * (1.0 - ty) + b * ty) as u8;
            }
        }
    }
    out
}

#[allow(dead_code)]
pub fn resize_contain(src: &Image, w: usize, h: usize) -> Image {
    let scale = (w as f32 / src.w as f32).min(h as f32 / src.h as f32);
    let dw = (src.w as f32 * scale).round().max(1.0) as usize;
    let dh = (src.h as f32 * scale).round().max(1.0) as usize;
    let scaled = resize_cover(src, dw, dh);
    let mut out = Image::new(w, h);
    let ox = (w.saturating_sub(dw)) / 2;
    let oy = (h.saturating_sub(dh)) / 2;
    for y in 0..dh {
        for x in 0..dw {
            if x + ox >= w || y + oy >= h {
                continue;
            }
            let s = (y * dw + x) * 4;
            let d = ((y + oy) * w + x + ox) * 4;
            out.rgba[d..d + 4].copy_from_slice(&scaled.rgba[s..s + 4]);
        }
    }
    out
}

// ================================================================ generators

pub fn generate_scene(scene: Scene, t: f64, w: usize, h: usize, tint: [u8; 3]) -> Image {
    let mut img = Image::new(w, h);
    let wf = w as f32;
    let hf = h as f32;
    let tt = t as f32;
    match scene {
        Scene::Aurora => {
            for y in 0..h {
                let ny = y as f32 / hf;
                for x in 0..w {
                    let nx = x as f32 / wf;
                    let wave = ((nx * 5.0 + tt * 0.45).sin() * 0.5 + 1.0) * 0.5;
                    let wave2 = ((nx * 9.0 - tt * 0.31 + 1.7).sin() * 0.5 + 1.0) * 0.5;
                    let band = (1.0 - (ny - 0.35 - wave * 0.18).abs() * 3.4).max(0.0);
                    let band2 = (1.0 - (ny - 0.62 - wave2 * 0.12).abs() * 4.2).max(0.0);
                    let glow = band.powf(1.7) * 0.9 + band2.powf(2.0) * 0.55;
                    let base = 8.0 + 26.0 * (1.0 - ny);
                    let r = base * 0.7 + glow * (52.0 + tint[0] as f32 * 0.55);
                    let g = base + glow * (190.0 + tint[1] as f32 * 0.3);
                    let b = base * 1.5 + glow * (210.0 + tint[2] as f32 * 0.25);
                    let star = if ((x * 7919 + y * 104729) % 977) == 0 { 90.0 } else { 0.0 };
                    let o = (y * w + x) * 4;
                    img.rgba[o] = clamp255(r + star);
                    img.rgba[o + 1] = clamp255(g + star);
                    img.rgba[o + 2] = clamp255(b + star * 1.2);
                    img.rgba[o + 3] = 255;
                }
            }
        }
        Scene::NeonGrid => {
            let horizon = hf * 0.52;
            for y in 0..h {
                let ny = y as f32 / hf;
                for x in 0..w {
                    let nx = x as f32 / wf;
                    let mut r;
                    let mut g;
                    let mut b;
                    if y as f32 > horizon {
                        let depth = ((y as f32 - horizon) / (hf - horizon)).clamp(0.0, 1.0);
                        let persp = 1.0 / (0.08 + depth * 0.92);
                        let grid_y = ((persp * 1.6 - tt * 1.1).fract() - 0.5).abs();
                        let line_y = (1.0 - grid_y * 22.0).max(0.0);
                        let cx = (nx - 0.5) * 2.0 * persp;
                        let gx = (cx * 2.4).fract();
                        let line_x = (1.0 - (gx - 0.5).abs() * 13.0).max(0.0);
                        let glow = (line_y.powf(2.0) * 0.9 + line_x.powf(2.0) * 0.55) * (1.0 - depth * 0.25);
                        r = 10.0 + glow * 30.0;
                        g = 20.0 + glow * (170.0 + tint[1] as f32 * 0.3);
                        b = 40.0 + glow * 235.0;
                        r *= 0.6 + depth * 0.6;
                    } else {
                        let sky = (1.0 - (y as f32 / horizon)).powf(1.6);
                        r = 24.0 * sky + 8.0;
                        g = 12.0 * sky + 6.0;
                        b = 58.0 * sky + 18.0;
                        let sun_x = 0.5 + (tt * 0.02).sin() * 0.08;
                        let d = ((nx - sun_x).powi(2) * 2.2 + (ny - 0.40).powi(2)).sqrt();
                        let sun = (1.0 - d * 7.0).max(0.0).powf(1.4);
                        r += sun * 255.0;
                        g += sun * 130.0;
                        b += sun * 150.0;
                    }
                    let o = (y * w + x) * 4;
                    img.rgba[o] = clamp255(r);
                    img.rgba[o + 1] = clamp255(g);
                    img.rgba[o + 2] = clamp255(b);
                    img.rgba[o + 3] = 255;
                }
            }
        }
        Scene::Ocean => {
            let horizon = hf * 0.46;
            for y in 0..h {
                for x in 0..w {
                    let nx = x as f32 / wf;
                    let ny = y as f32 / hf;
                    let (mut r, mut g, mut b);
                    if y as f32 <= horizon {
                        let t = (y as f32 / horizon).clamp(0.0, 1.0);
                        r = lerp(18.0, 240.0, t.powf(2.2));
                        g = lerp(30.0, 150.0, t.powf(2.0));
                        b = lerp(70.0, 120.0, t.powf(1.4));
                        let d = ((nx - 0.5).powi(2) * 2.0 + (ny - 0.40).powi(2)).sqrt();
                        let sun = (1.0 - d * 6.5).max(0.0).powf(1.5);
                        r += sun * 60.0;
                        g += sun * 70.0;
                        b += sun * 40.0;
                    } else {
                        let depth = (y as f32 - horizon) / (hf - horizon);
                        let freq = 18.0 / (0.25 + depth);
                        let wave = ((nx * freq + tt * 1.4).sin() * 0.5 + 0.5)
                            * ((nx * freq * 0.6 - tt * 1.1).cos() * 0.5 + 0.5);
                        r = 8.0 + wave * 26.0 + (1.0 - depth) * 40.0;
                        g = 30.0 + wave * 70.0 + (1.0 - depth) * 60.0;
                        b = 60.0 + wave * 110.0 + (1.0 - depth) * 80.0;
                        let refl = (1.0 - (nx - 0.5).abs() * 3.2).max(0.0) * (1.0 - depth).powf(2.0);
                        r += refl * 90.0 * wave;
                        g += refl * 80.0 * wave;
                    }
                    let o = (y * w + x) * 4;
                    img.rgba[o] = clamp255(r);
                    img.rgba[o + 1] = clamp255(g);
                    img.rgba[o + 2] = clamp255(b);
                    img.rgba[o + 3] = 255;
                }
            }
        }
        Scene::Sunset => {
            for y in 0..h {
                let ny = y as f32 / hf;
                for x in 0..w {
                    let nx = x as f32 / wf;
                    let sky = ny;
                    let mut r = lerp(255.0, 42.0, sky.powf(0.75)) + tint[0] as f32 * 0.12;
                    let mut g = lerp(170.0, 22.0, sky.powf(0.6)) + tint[1] as f32 * 0.05;
                    let mut b = lerp(96.0, 60.0, sky.powf(0.4));
                    let sun_y = 0.62 - (tt * 0.01).sin() * 0.02;
                    let d = ((nx - 0.5).powi(2) * 1.6 + (ny - sun_y).powi(2)).sqrt();
                    let sun = (1.0 - d * 8.0).max(0.0).powf(1.3);
                    r += sun * 70.0;
                    g += sun * 90.0;
                    b += sun * 40.0;
                    // hazy mountains
                    let ridge = 0.72 + (nx * 7.0 + 0.6).sin() * 0.02 + (nx * 17.0).sin() * 0.012;
                    if ny > ridge {
                        let k = ((ny - ridge) * 6.0).clamp(0.0, 1.0);
                        r = lerp(r * 0.5, 14.0, k);
                        g = lerp(g * 0.45, 12.0, k);
                        b = lerp(b * 0.6, 22.0, k);
                    }
                    let o = (y * w + x) * 4;
                    img.rgba[o] = clamp255(r);
                    img.rgba[o + 1] = clamp255(g);
                    img.rgba[o + 2] = clamp255(b);
                    img.rgba[o + 3] = 255;
                }
            }
        }
        Scene::Particles => {
            for p in img.rgba.chunks_exact_mut(4) {
                p[0] = 10;
                p[1] = 12;
                p[2] = 20;
                p[3] = 255;
            }
            let mut rng = Rng::new(7);
            for i in 0..140 {
                let seed = rng.f32();
                let speed = 0.02 + rng.f32() * 0.09;
                let radius = 1.0 + rng.f32() * 3.4 * (wf / 960.0);
                let phase = rng.f32() * 6.283;
                let px = (seed * 1.37 + (tt * speed * 0.35 + phase).sin() * 0.06).fract() * wf;
                let py = ((seed * 0.93 + tt * speed * 0.12) % 1.0) * hf;
                let hue = rng.f32();
                let col = Color::rgb(
                    (90.0 + hue * 120.0) as u8,
                    (160.0 + hue * 80.0) as u8,
                    255,
                );
                let _ = i;
                let r = radius;
                let x0 = (px - r).max(0.0) as usize;
                let x1 = ((px + r) as usize).min(w);
                let y0 = (py - r).max(0.0) as usize;
                let y1 = ((py + r) as usize).min(h);
                for y in y0..y1 {
                    for x in x0..x1 {
                        let d = ((x as f32 - px).powi(2) + (y as f32 - py).powi(2)).sqrt() / r;
                        if d <= 1.0 {
                            let a = (1.0 - d).powf(1.6);
                            let o = (y * w + x) * 4;
                            img.rgba[o] = clamp255(img.rgba[o] as f32 * (1.0 - a) + col.r as f32 * a);
                            img.rgba[o + 1] = clamp255(img.rgba[o + 1] as f32 * (1.0 - a) + col.g as f32 * a);
                            img.rgba[o + 2] = clamp255(img.rgba[o + 2] as f32 * (1.0 - a) + col.b as f32 * a);
                        }
                    }
                }
            }
        }
        Scene::Countdown => {
            for (i, p) in img.rgba.chunks_exact_mut(4).enumerate() {
                let x = (i % w) as f32 / wf;
                let y = (i / w) as f32 / hf;
                let v = 12.0 + 10.0 * (x * 0.5 + y * 0.5);
                p[0] = v as u8;
                p[1] = v as u8;
                p[2] = (v + 8.0) as u8;
                p[3] = 255;
            }
        }
        Scene::TestPattern => {
            let bars = [
                [235, 235, 235],
                [235, 235, 16],
                [16, 235, 235],
                [16, 235, 16],
                [235, 16, 235],
                [235, 16, 16],
                [16, 16, 235],
                [16, 16, 16],
            ];
            for y in 0..h {
                for x in 0..w {
                    let band = (x * bars.len() / w).min(bars.len() - 1);
                    let c = bars[band];
                    let o = (y * w + x) * 4;
                    img.rgba[o] = c[0];
                    img.rgba[o + 1] = c[1];
                    img.rgba[o + 2] = c[2];
                    img.rgba[o + 3] = 255;
                }
            }
        }
        Scene::Solid => {
            for p in img.rgba.chunks_exact_mut(4) {
                p[0] = tint[0];
                p[1] = tint[1];
                p[2] = tint[2];
                p[3] = 255;
            }
        }
        Scene::Gradient => {
            for y in 0..h {
                for x in 0..w {
                    let k = (x as f32 / wf * 0.45 + y as f32 / hf * 0.55 + (tt * 0.02).sin() * 0.05).clamp(0.0, 1.0);
                    let o = (y * w + x) * 4;
                    img.rgba[o] = clamp255(lerp(tint[0] as f32, 16.0, k));
                    img.rgba[o + 1] = clamp255(lerp(tint[1] as f32, 18.0, k));
                    img.rgba[o + 2] = clamp255(lerp(tint[2] as f32, 32.0, k));
                    img.rgba[o + 3] = 255;
                }
            }
        }
    }
    img
}

// =================================================================== filters

pub fn apply_filters(img: &mut Image, f: &Filters) {
    if f.blur > 0.5 {
        box_blur(img, (f.blur / 20.0).round().clamp(1.0, 6.0) as usize);
    }
    if f.sharpen > 0.5 {
        unsharp(img, f.sharpen / 100.0);
    }
    let exposure = (2.0f32).powf(f.exposure / 100.0);
    let brightness = f.brightness * 1.2;
    let contrast = 1.0 + f.contrast / 100.0;
    let saturation = 1.0 + f.saturation / 100.0;
    let vibrance = f.vibrance / 100.0;
    let temp = f.temperature / 100.0;
    let tint_v = f.tint / 100.0;
    let highlights = f.highlights / 100.0;
    let shadows = f.shadows / 100.0;
    let gray = f.grayscale / 100.0;
    let invert = f.invert / 100.0;
    let vignette = f.vignette / 100.0;
    let grain = f.grain / 100.0;
    let (w, h) = restitution(img);
    let quick = exposure == 1.0
        && brightness == 0.0
        && contrast == 1.0
        && saturation == 1.0
        && vibrance == 0.0
        && temp == 0.0
        && tint_v == 0.0
        && highlights == 0.0
        && shadows == 0.0
        && gray == 0.0
        && invert == 0.0
        && vignette == 0.0
        && grain == 0.0;
    if quick {
        return;
    }
    let inv_w = 1.0 / w as f32;
    let inv_h = 1.0 / h as f32;
    for y in 0..h {
        let ny = y as f32 * inv_h - 0.5;
        for x in 0..w {
            let nx = x as f32 * inv_w - 0.5;
            let o = (y * w + x) * 4;
            let mut r = img.rgba[o] as f32 / 255.0;
            let mut g = img.rgba[o + 1] as f32 / 255.0;
            let mut b = img.rgba[o + 2] as f32 / 255.0;
            // exposure + brightness
            r = r * exposure + brightness / 255.0;
            g = g * exposure + brightness / 255.0;
            b = b * exposure + brightness / 255.0;
            // temperature / tint
            if temp != 0.0 {
                r += temp * 0.12;
                b -= temp * 0.12;
            }
            if tint_v != 0.0 {
                g += tint_v * 0.10;
                r -= tint_v * 0.03;
                b -= tint_v * 0.03;
            }
            // contrast
            r = (r - 0.5) * contrast + 0.5;
            g = (g - 0.5) * contrast + 0.5;
            b = (b - 0.5) * contrast + 0.5;
            // luma
            let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            // highlights / shadows
            if highlights != 0.0 {
                let mask = ((luma - 0.5) * 2.0).clamp(0.0, 1.0);
                let k = 1.0 + highlights * mask * 0.9;
                r *= k;
                g *= k;
                b *= k;
            }
            if shadows != 0.0 {
                let mask = ((0.5 - luma) * 2.0).clamp(0.0, 1.0);
                let k = shadows * mask * 0.5;
                r += k;
                g += k;
                b += k;
            }
            // saturation & vibrance
            let sat_amount = saturation + vibrance * (1.0 - (luma - 0.5).abs() * 2.0);
            r = luma + (r - luma) * sat_amount;
            g = luma + (g - luma) * sat_amount;
            b = luma + (b - luma) * sat_amount;
            if gray > 0.0 {
                r = lerp(r, luma, gray);
                g = lerp(g, luma, gray);
                b = lerp(b, luma, gray);
            }
            if invert > 0.0 {
                r = lerp(r, 1.0 - r, invert);
                g = lerp(g, 1.0 - g, invert);
                b = lerp(b, 1.0 - b, invert);
            }
            if vignette > 0.0 {
                let d = (nx * nx + ny * ny).sqrt() * 1.42;
                let k = 1.0 - (d.powf(2.2) * vignette * 1.1).clamp(0.0, 0.95);
                r *= k;
                g *= k;
                b *= k;
            }
            if grain > 0.0 {
                let n = hash_noise(x, y) * grain * 0.12;
                r += n;
                g += n;
                b += n;
            }
            img.rgba[o] = clamp255(r * 255.0);
            img.rgba[o + 1] = clamp255(g * 255.0);
            img.rgba[o + 2] = clamp255(b * 255.0);
        }
    }
}

fn restitution(img: &Image) -> (usize, usize) {
    (img.w, img.h)
}

fn hash_noise(x: usize, y: usize) -> f32 {
    let mut v = (x as u32).wrapping_mul(374761393).wrapping_add((y as u32).wrapping_mul(668265263));
    v = (v ^ (v >> 13)).wrapping_mul(1274126177);
    ((v ^ (v >> 16)) & 0xFFFF) as f32 / 65535.0 - 0.5
}

fn box_blur(img: &mut Image, radius: usize) {
    let (w, h) = (img.w, img.h);
    let src = img.rgba.clone();
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0u32; 3];
            let mut n = 0u32;
            for dy in -(radius as isize)..=(radius as isize) {
                let yy = (y as isize + dy).clamp(0, h as isize - 1) as usize;
                for dx in -(radius as isize)..=(radius as isize) {
                    let xx = (x as isize + dx).clamp(0, w as isize - 1) as usize;
                    let o = (yy * w + xx) * 4;
                    for k in 0..3 {
                        acc[k] += src[o + k] as u32;
                    }
                    n += 1;
                }
            }
            let o = (y * w + x) * 4;
            for k in 0..3 {
                img.rgba[o + k] = (acc[k] / n) as u8;
            }
        }
    }
}

fn unsharp(img: &mut Image, amount: f32) {
    let (w, h) = (img.w, img.h);
    let src = img.rgba.clone();
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            for k in 0..3 {
                let o = (y * w + x) * 4 + k;
                let mut acc = 0.0f32;
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let oo = (((y as isize + dy) as usize) * w + (x as isize + dx) as usize) * 4 + k;
                        acc += src[oo] as f32;
                    }
                }
                let blur = acc / 9.0;
                let v = src[o] as f32;
                img.rgba[o] = clamp255(v + (v - blur) * amount * 2.0);
            }
        }
    }
}

// ==================================================================== text

fn text_layer(project: &Project, clip: &Clip, te: &mut TextEngine, t: f64, w: usize, h: usize) -> Image {
    let scale = h as f32 / project.height.max(1) as f32;
    let st = &clip.text;
    let mut canvas = Canvas::new(w as i32, h as i32);
    canvas.alpha_layers = true;
    let font = if st.bold { 1 } else { 0 };
    let base_size = (st.size * scale).max(6.0);

    let local = t - clip.start;
    let anim_k = (local / clip.anim_dur.max(0.1)).clamp(0.0, 1.0) as f32;
    let anim_k = crate::util::ease_out(anim_k);
    let mut alpha = 1.0f32;
    let mut offset_y = 0.0f32;
    let mut size_mul = 1.0f32;
    let mut visible_chars = usize::MAX;
    match st.anim {
        TextAnim::None => {}
        TextAnim::FadeIn => alpha = anim_k,
        TextAnim::SlideUp => {
            alpha = anim_k;
            offset_y = (1.0 - anim_k) * base_size * 0.7;
        }
        TextAnim::PopIn => {
            alpha = anim_k.min(1.0);
            size_mul = 0.75 + 0.25 * anim_k;
        }
        TextAnim::Typewriter => {
            let total = st.content.chars().count();
            visible_chars = ((anim_k * total as f32) as usize).max(1);
        }
        TextAnim::BlurIn => {
            alpha = anim_k;
            size_mul = 1.0 + (1.0 - anim_k) * 0.04;
        }
    }
    // fade out in the last 0.3s
    let tail = (clip.end() - t).max(0.0);
    if tail < 0.3 {
        alpha *= (tail / 0.3) as f32;
    }

    let font_size = base_size * size_mul;
    let content: String = if st.uppercase { st.content.to_uppercase() } else { st.content.clone() };
    let mut lines: Vec<String> = Vec::new();
    let mut used = 0usize;
    for line in content.split('\n') {
        if visible_chars == usize::MAX {
            lines.push(line.to_string());
        } else {
            let n = line.chars().count();
            if used >= visible_chars {
                lines.push(String::new());
            } else {
                let take = (visible_chars - used).min(n);
                lines.push(line.chars().take(take).collect());
                used += n;
            }
        }
    }
    let tracking = st.tracking * scale;
    let line_h = font_size * st.line_height.max(0.6);
    let block_h = line_h * lines.len() as f32;
    let max_w = lines
        .iter()
        .map(|l| te.measure(font, font_size, l) + tracking * l.chars().count().max(1) as f32)
        .fold(0.0f32, f32::max);
    let center_x = w as f32 * 0.5;
    let mut baseline_y = h as f32 * 0.5 - block_h * 0.5 + te.ascent(font, font_size) + offset_y;

    if st.bg {
        let pad = font_size * 0.32;
        let rect = Rect::new(
            center_x - max_w * 0.5 - pad,
            baseline_y - te.ascent(font, font_size) - pad * 0.7,
            max_w + pad * 2.0,
            block_h + pad * 1.4,
        );
        canvas.round_rect(
            rect,
            (font_size * 0.14).min(14.0),
            Color::rgb(st.bg_color[0], st.bg_color[1], st.bg_color[2]).fade(st.bg_opacity * alpha),
        );
    }

    for line in &lines {
        let lw = te.measure(font, font_size, line) + tracking * line.chars().count().max(1) as f32;
        let x = match st.align {
            TextAlign::Left => center_x - max_w * 0.5,
            TextAlign::Center => center_x - lw * 0.5,
            TextAlign::Right => center_x + max_w * 0.5 - lw,
        };
        let color = Color::rgb(st.color[0], st.color[1], st.color[2]).fade(alpha);
        if st.shadow {
            let sx = x + font_size * 0.045;
            let sy = baseline_y + font_size * 0.06;
            let shadow_col = Color::rgb(st.shadow_color[0], st.shadow_color[1], st.shadow_color[2])
                .fade(alpha * 0.55);
            draw_tracked(&mut canvas, te, font, font_size, sx, sy, line, shadow_col, tracking);
        }
        if st.stroke_width > 0.1 {
            let sw = st.stroke_width * scale;
            let scol = Color::rgb(st.stroke_color[0], st.stroke_color[1], st.stroke_color[2]).fade(alpha);
            let mut ang = 0.0f32;
            while ang < 6.28318 {
                let ox = ang.cos() * sw;
                let oy = ang.sin() * sw;
                draw_tracked(&mut canvas, te, font, font_size, x + ox, baseline_y + oy, line, scol, tracking);
                ang += 0.55;
            }
        }
        draw_tracked(&mut canvas, te, font, font_size, x, baseline_y, line, color, tracking);
        baseline_y += line_h;
    }

    let mut img = Image::new(w, h);
    img.rgba.copy_from_slice(&canvas.px);
    img
}

fn draw_tracked(
    canvas: &mut Canvas,
    te: &mut TextEngine,
    font: u8,
    size: f32,
    x: f32,
    y: f32,
    text: &str,
    color: Color,
    tracking: f32,
) {
    if tracking.abs() < 0.05 {
        canvas.text(te, font, size, x, y, text, color);
        return;
    }
    let mut pen = x;
    for ch in text.chars() {
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        let adv = canvas.text(te, font, size, pen, y, s, color);
        pen += adv + tracking;
    }
}

// ================================================================ compositor

pub fn clip_layer(
    project: &Project,
    clip: &Clip,
    te: &mut TextEngine,
    t: f64,
    w: usize,
    h: usize,
) -> Option<Image> {
    if clip.kind.is_text() {
        return Some(text_layer(project, clip, te, t, w, h));
    }
    let asset = clip.asset.and_then(|id| project.asset(id));
    let src_time = if clip.freeze { 0.0 } else { clip.source_time(t) };
    let mut img = if let Some(a) = asset {
        if let Some(v) = &a.video {
            match video_frame(v, src_time) {
                Some(im) => resize_cover(&im, w, h),
                None => Image::new(w, h),
            }
        } else if let Some(im) = &a.image {
            resize_cover(im, w, h)
        } else if let Some(scene) = a.scene {
            generate_scene(scene, src_time, w, h, a.tint)
        } else {
            Image::new(w, h)
        }
    } else if clip.kind == ClipKind::Shape || clip.kind == ClipKind::Sticker {
        let mut img = Image::new(w, h);
        let mut canvas = Canvas::new(w as i32, h as i32);
        canvas.alpha_layers = true;
        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.5;
        let r = (w.min(h) as f32) * 0.22;
        let c = Color::rgb(clip.color[0], clip.color[1], clip.color[2]);
        match (clip.group % 4) as u8 {
            0 => canvas.circle(cx, cy, r, c),
            1 => canvas.round_rect(Rect::new(cx - r, cy - r, r * 2.0, r * 2.0), r * 0.24, c),
            2 => {
                canvas.poly(
                    &[
                        (cx, cy - r),
                        (cx + r * 0.95, cy - r * 0.3),
                        (cx + r * 0.6, cy + r),
                        (cx - r * 0.6, cy + r),
                        (cx - r * 0.95, cy - r * 0.3),
                    ],
                    c,
                );
            }
            _ => {
                canvas.poly(&[(cx, cy - r), (cx + r, cy + r * 0.8), (cx - r, cy + r * 0.8)], c);
            }
        }
        img.rgba.copy_from_slice(&canvas.px);
        img
    } else {
        Image::new(w, h)
    };

    // crop: mask outside the visible window
    let (l, r, tp, bt) = (
        clip.crop.left.clamp(0.0, 90.0) / 100.0,
        clip.crop.right.clamp(0.0, 90.0) / 100.0,
        clip.crop.top.clamp(0.0, 90.0) / 100.0,
        clip.crop.bottom.clamp(0.0, 90.0) / 100.0,
    );
    if l + r + tp + bt > 0.001 {
        let x0 = (w as f32 * l) as usize;
        let x1 = (w as f32 * (1.0 - r)) as usize;
        let y0 = (h as f32 * tp) as usize;
        let y1 = (h as f32 * (1.0 - bt)) as usize;
        for y in 0..h {
            for x in 0..w {
                if x < x0 || x >= x1 || y < y0 || y >= y1 {
                    let o = (y * w + x) * 4;
                    img.rgba[o + 3] = 0;
                }
            }
        }
    }
    let mut filters = clip.filters;
    filters.exposure += clip.prop_at(Prop::Exposure, t) - clip.filters.exposure;
    apply_filters(&mut img, &filters);
    Some(img)
}

fn flip_x_early(clip: &Clip) -> bool {
    clip.transform.flip_h || clip.transform.flip_v
}

pub fn composite(out: &mut Image, layer: &Image, clip: &Clip, t: f64) {
    let (w, h) = (out.w, out.h);
    let (ax, ay, ascale, aalpha) = clip.anim_offset(t);
    let x_pct = clip.prop_at(Prop::X, t) + ax;
    let y_pct = clip.prop_at(Prop::Y, t) + ay;
    let scale = (clip.prop_at(Prop::Scale, t) + ascale).max(1.0) / 100.0;
    let rot = clip.prop_at(Prop::Rotation, t).to_radians();
    let opacity = (clip.prop_at(Prop::Opacity, t) + aalpha).clamp(0.0, 100.0) / 100.0;
    if opacity <= 0.001 {
        return;
    }
    // Fast path: no transform, no blend, full opacity, no crop and a layer that
    // is the size of the frame. This is what a background clip is, and it is
    // most of the pixels in most frames.
    let untouched = x_pct.abs() < 1e-4
        && y_pct.abs() < 1e-4
        && (scale - 1.0).abs() < 1e-4
        && rot.abs() < 1e-6
        && !flip_x_early(clip)
        && opacity >= 0.999
        && clip.blend == crate::model::BlendMode::Normal
        && clip.crop.is_identity()
        && layer.w == w
        && layer.h == h;
    if untouched {
        let src = &layer.rgba;
        let dst = &mut out.rgba;
        let opaque = src.chunks_exact(4).all(|p| p[3] == 255);
        if opaque {
            dst.copy_from_slice(src);
            return;
        }
        // straight copy of the alpha blend, no resampling
        for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
            let a = s[3] as u32;
            if a == 0 {
                continue;
            }
            if a == 255 {
                d[0] = s[0];
                d[1] = s[1];
                d[2] = s[2];
                d[3] = 255;
                continue;
            }
            let inv = 255 - a;
            d[0] = ((s[0] as u32 * a + d[0] as u32 * inv) / 255) as u8;
            d[1] = ((s[1] as u32 * a + d[1] as u32 * inv) / 255) as u8;
            d[2] = ((s[2] as u32 * a + d[2] as u32 * inv) / 255) as u8;
            d[3] = 255;
        }
        return;
    }
    let cx = w as f32 * 0.5 + x_pct / 100.0 * w as f32;
    let cy = h as f32 * 0.5 + y_pct / 100.0 * h as f32;
    // Second fast path: moved but not scaled or turned, and the move is a whole
    // number of pixels, so the resample degenerates to a copy at an offset.
    if rot.abs() < 1e-6
        && (scale - 1.0).abs() < 1e-4
        && !flip_x_early(clip)
        && (cx - w as f32 * 0.5).fract().abs() < 1e-3
        && (cy - h as f32 * 0.5).fract().abs() < 1e-3
        && clip.blend == crate::model::BlendMode::Normal
    {
        let ox = (cx - w as f32 * 0.5).round() as isize;
        let oy = (cy - h as f32 * 0.5).round() as isize;
        for y in 0..h {
            let sy = y as isize - oy;
            if sy < 0 || sy >= h as isize {
                continue;
            }
            for x in 0..w {
                let sx = x as isize - ox;
                if sx < 0 || sx >= w as isize {
                    continue;
                }
                let si = (sy as usize * w + sx as usize) * 4;
                let a = layer.rgba[si + 3] as u32;
                if a == 0 {
                    continue;
                }
                let o = (y * w + x) * 4;
                if a == 255 {
                    out.rgba[o] = layer.rgba[si];
                    out.rgba[o + 1] = layer.rgba[si + 1];
                    out.rgba[o + 2] = layer.rgba[si + 2];
                    out.rgba[o + 3] = 255;
                    continue;
                }
                let a = (a as f32 / 255.0) * opacity;
                if a <= 0.003 {
                    continue;
                }
                for k in 0..3 {
                    let dst = out.rgba[o + k] as f32;
                    out.rgba[o + k] = clamp255(dst * (1.0 - a) + layer.rgba[si + k] as f32 * a);
                }
                out.rgba[o + 3] = 255;
            }
        }
        return;
    }
    let (sin, cos) = rot.sin_cos();
    let flip_x = if clip.transform.flip_h { -1.0 } else { 1.0 };
    let flip_y = if clip.transform.flip_v { -1.0 } else { 1.0 };
    let inv = 1.0 / scale.max(0.01);
    let hw = w as f32 * 0.5;
    let hh = h as f32 * 0.5;
    for y in 0..h {
        for x in 0..w {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            let sx = (dx * cos + dy * sin) * inv * flip_x + hw;
            let sy = (-dx * sin + dy * cos) * inv * flip_y + hh;
            if sx < 0.0 || sy < 0.0 || sx >= w as f32 || sy >= h as f32 {
                continue;
            }
            // bilinear sample
            let x0 = sx.floor() as usize;
            let y0 = sy.floor() as usize;
            let x1 = (x0 + 1).min(w - 1);
            let y1 = (y0 + 1).min(h - 1);
            let tx = sx - x0 as f32;
            let ty = sy - y0 as f32;
            let p00 = (y0 * w + x0) * 4;
            let p10 = (y0 * w + x1) * 4;
            let p01 = (y1 * w + x0) * 4;
            let p11 = (y1 * w + x1) * 4;
            let mut src = [0f32; 4];
            for k in 0..4 {
                let a = layer.rgba[p00 + k] as f32 * (1.0 - tx) + layer.rgba[p10 + k] as f32 * tx;
                let b = layer.rgba[p01 + k] as f32 * (1.0 - tx) + layer.rgba[p11 + k] as f32 * tx;
                src[k] = a * (1.0 - ty) + b * ty;
            }
            let a = (src[3] / 255.0) * opacity;
            if a <= 0.003 {
                continue;
            }
            let o = (y * w + x) * 4;
            let dst = [
                out.rgba[o] as f32,
                out.rgba[o + 1] as f32,
                out.rgba[o + 2] as f32,
            ];
            let blended = blend(dst, [src[0], src[1], src[2]], clip.blend);
            for k in 0..3 {
                out.rgba[o + k] = clamp255(dst[k] * (1.0 - a) + blended[k] * a);
            }
            out.rgba[o + 3] = 255;
        }
    }
}

fn blend(dst: [f32; 3], src: [f32; 3], mode: BlendMode) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    for k in 0..3 {
        let d = dst[k] / 255.0;
        let s = src[k] / 255.0;
        let v = match mode {
            BlendMode::Normal => s,
            BlendMode::Screen => 1.0 - (1.0 - d) * (1.0 - s),
            BlendMode::Multiply => d * s,
            BlendMode::Overlay => {
                if d < 0.5 {
                    2.0 * d * s
                } else {
                    1.0 - 2.0 * (1.0 - d) * (1.0 - s)
                }
            }
            BlendMode::Add => (d + s).min(1.0),
            BlendMode::Subtract => (d - s).max(0.0),
        };
        out[k] = v * 255.0;
    }
    out
}

// --------------------------------------------------------- video frame cache

// Decoded video frames, kept per thread and keyed by (path, frame). A render
// asks for the same frame from several places (monitor, scopes, thumbnails);
// the cache means the JPEG decoder runs once for each.
thread_local! {
    static FRAME_CACHE: std::cell::RefCell<Vec<(String, usize, Rc<Image>)>> =
        std::cell::RefCell::new(Vec::new());
}

const FRAME_CACHE_LIMIT: usize = 12;

/// The frame of an indexed video at `src_time`, or `None` if it cannot be read.
pub fn video_frame(video: &crate::model::VideoRef, src_time: f64) -> Option<Rc<Image>> {
    if video.frames.is_empty() {
        return None;
    }
    let fps = if video.fps > 0.0 { video.fps } else { 30.0 };
    let i = ((src_time.max(0.0) * fps).floor() as usize).min(video.frames.len() - 1);
    if let Some(hit) = FRAME_CACHE.with(|c| {
        c.borrow()
            .iter()
            .find(|(p, k, _)| *k == i && *p == video.path)
            .map(|(_, _, img)| img.clone())
    }) {
        return Some(hit);
    }
    let (off, len) = video.frames[i];
    let img = crate::io::avi::frame_at(std::path::Path::new(&video.path), off, len)?;
    let rc = Rc::new(img);
    FRAME_CACHE.with(|c| {
        let mut cache = c.borrow_mut();
        if cache.len() >= FRAME_CACHE_LIMIT {
            cache.remove(0);
        }
        cache.push((video.path.clone(), i, rc.clone()));
    });
    Some(rc)
}

pub fn render_frame(project: &Project, te: &mut TextEngine, t: f64, w: usize, h: usize) -> Image {
    let prof = std::env::var("FILMNOOB_PROFILE").is_ok();
    let t0 = std::time::Instant::now();
    let mut out = Image::new(w, h);
    for p in out.rgba.chunks_exact_mut(4) {
        p[0] = 0;
        p[1] = 0;
        p[2] = 0;
        p[3] = 255;
    }
    for ti in (0..project.tracks.len()).rev() {
        let track = &project.tracks[ti];
        if track.hidden || track.kind == TrackKind::Audio {
            continue;
        }
        for clip in &track.clips {
            if !clip.enabled || !clip.contains(t) {
                continue;
            }
            if clip.kind == ClipKind::Adjustment {
                apply_filters(&mut out, &clip.filters);
                continue;
            }
            let t1 = std::time::Instant::now();
            let layer = clip_layer(project, clip, te, t, w, h);
            let t2 = std::time::Instant::now();
            if let Some(layer) = layer {
                composite(&mut out, &layer, clip, t);
            }
            if prof {
                eprintln!(
                    "  clip {} {:>28} layer {:>6.1}ms comp {:>6.1}ms",
                    clip.id,
                    clip.name.chars().take(28).collect::<String>(),
                    (t2 - t1).as_secs_f64() * 1000.0,
                    t2.elapsed().as_secs_f64() * 1000.0
                );
            }
        }
    }
    if prof {
        eprintln!("  frame total {:.1}ms", t0.elapsed().as_secs_f64() * 1000.0);
    }
    out
}

/// Small preview render used by thumbnails in the media browser.
#[allow(dead_code)]
pub fn thumbnail_asset(_project: &Project, asset: &Asset, w: usize, h: usize) -> Image {
    if let Some(t) = &asset.thumb {
        return resize_cover(t, w, h);
    }
    if let Some(v) = &asset.video {
        if let Some(frame) = video_frame(v, 0.0) {
            return resize_cover(&frame, w, h);
        }
    }
    if let Some(im) = &asset.image {
        return resize_cover(im, w, h);
    }
    if let Some(scene) = asset.scene {
        return generate_scene(scene, 0.8, w, h, asset.tint);
    }
    Image::new(w, h)
}

// ==================================================================== audio

pub struct SynthNote {
    pub freq: f32,
    pub start: f64,
    pub dur: f64,
    pub gain: f32,
    pub wave: u8,
}

pub fn synth_tone(buf: &mut [f32], sr: u32, note: &SynthNote, pan: f32) {
    let start = (note.start * sr as f64) as usize;
    let len = (note.dur * sr as f64) as usize;
    let ch = 2usize;
    for i in 0..len {
        let idx = start + i;
        if idx * ch + 1 >= buf.len() {
            break;
        }
        let t = i as f32 / sr as f32;
        let env = if t < 0.01 {
            t / 0.01
        } else {
            (-(t / (note.dur.max(0.05) as f32) * 3.2)).exp()
        };
        let phase = 2.0 * std::f32::consts::PI * note.freq * t;
        let v = match note.wave {
            0 => phase.sin(),
            1 => phase.sin() * 0.7 + (phase * 2.0).sin() * 0.2 + (phase * 3.0).sin() * 0.1,
            2 => {
                let p = phase % (2.0 * std::f32::consts::PI);
                if p < std::f32::consts::PI {
                    1.0
                } else {
                    -1.0
                }
            }
            _ => phase.sin() * 0.5 + (phase * 1.005).sin() * 0.5,
        } * env
            * note.gain;
        let l = v * (1.0 - pan.clamp(0.0, 1.0) * 0.5);
        let r = v * (0.5 + pan.clamp(0.0, 1.0) * 0.5);
        buf[idx * ch] += l;
        buf[idx * ch + 1] += r;
    }
}

pub fn synth_music(kind: usize, dur: f64) -> AudioBuffer {
    let sr = 48000u32;
    let frames = (dur * sr as f64) as usize;
    let mut buf = vec![0.0f32; frames * 2];
    let bpm = match kind {
        1 => 72.0,
        2 => 88.0,
        3 => 100.0,
        _ => 118.0,
    };
    let beat = 60.0 / bpm;
    // chord progression (semitones from A2)
    let prog: [[i32; 3]; 4] = match kind {
        1 => [[0, 7, 12], [5, 12, 17], [3, 10, 15], [7, 14, 19]],
        2 => [[0, 3, 7], [-2, 5, 10], [-4, 3, 8], [-5, 2, 7]],
        3 => [[-12, 0, 7], [-10, 2, 9], [-8, 4, 11], [-7, 5, 12]],
        _ => [[0, 7, 12], [-3, 4, 9], [-5, 2, 7], [-1, 6, 11]],
    };
    let root = 110.0f32;
    let bars = (dur / (beat * 4.0)).ceil() as usize;
    for bar in 0..bars {
        let chord = prog[bar % prog.len()];
        let bar_start = bar as f64 * beat * 4.0;
        for (i, semi) in chord.iter().enumerate() {
            let freq = root * (2.0f32).powf(*semi as f32 / 12.0);
            synth_tone(
                &mut buf,
                sr,
                &SynthNote {
                    freq,
                    start: bar_start,
                    dur: beat * 3.6,
                    gain: 0.10 - i as f32 * 0.01,
                    wave: if kind == 3 { 3 } else { 1 },
                },
                0.5,
            );
        }
        // arpeggio
        let steps = 8;
        for s in 0..steps {
            let t0 = bar_start + s as f64 * beat * 0.5;
            if t0 > dur {
                break;
            }
            let semi = chord[s % chord.len()] + if s % 2 == 0 { 12 } else { 24 };
            let freq = root * (2.0f32).powf(semi as f32 / 12.0);
            synth_tone(
                &mut buf,
                sr,
                &SynthNote {
                    freq,
                    start: t0,
                    dur: beat * 0.45,
                    gain: 0.055,
                    wave: 2,
                },
                if s % 2 == 0 { 0.3 } else { 0.7 },
            );
        }
        // kick + hat
        if kind != 1 {
            for s in 0..4 {
                let t0 = bar_start + s as f64 * beat;
                if t0 > dur {
                    break;
                }
                synth_tone(
                    &mut buf,
                    sr,
                    &SynthNote { freq: 52.0, start: t0, dur: 0.16, gain: 0.22, wave: 0 },
                    0.5,
                );
                if s % 2 == 1 {
                    synth_tone(
                        &mut buf,
                        sr,
                        &SynthNote { freq: 8000.0, start: t0, dur: 0.05, gain: 0.03, wave: 2 },
                        0.55,
                    );
                }
            }
        }
    }
    // soft limiter
    for v in buf.iter_mut() {
        *v = ((*v) * 1.4).tanh() * 0.85;
    }
    AudioBuffer { sample_rate: sr, channels: 2, samples: buf, peaks: None }
}

pub fn synth_sfx(kind: usize) -> AudioBuffer {
    let sr = 48000u32;
    let dur = match kind {
        0 => 0.9,
        1 => 0.35,
        2 => 1.6,
        3 => 1.2,
        _ => 0.8,
    };
    let frames = (dur * sr as f64) as usize;
    let mut buf = vec![0.0f32; frames * 2];
    let mut rng = Rng::new(11 + kind as u64);
    for i in 0..frames {
        let t = i as f32 / sr as f32;
        let k = t / dur as f32;
        let v = match kind {
            0 => {
                // whoosh: filtered noise sweeping
                let n = rng.f32() * 2.0 - 1.0;
                let env = (k * std::f32::consts::PI).sin().powf(1.5);
                n * env * 0.5 * (1.0 - k * 0.4)
            }
            1 => {
                // click/pop
                let env = (-t * 90.0).exp();
                (2.0 * std::f32::consts::PI * 900.0 * t).sin() * env * 0.5
            }
            2 => {
                // riser
                let f = 180.0 * (1.0 + k * 7.0);
                let env = k.powf(1.6);
                ((2.0 * std::f32::consts::PI * f * t).sin() * 0.35
                    + (rng.f32() * 2.0 - 1.0) * 0.08)
                    * env
            }
            _ => {
                // impact boom
                let env = (-t * 4.5).exp();
                let f = 70.0 - k * 30.0;
                ((2.0 * std::f32::consts::PI * f * t).sin() * 0.6
                    + (rng.f32() * 2.0 - 1.0) * 0.15 * (-t * 12.0).exp())
                    * env
            }
        };
        buf[i * 2] = v;
        buf[i * 2 + 1] = v * 0.96;
    }
    AudioBuffer { sample_rate: sr, channels: 2, samples: buf, peaks: None }
}

/// Mix all audio tracks into a stereo buffer for `[from, to)`.
pub fn mix_audio(project: &Project, sr: u32, from: f64, to: f64) -> Vec<f32> {
    let frames = (((to - from) * sr as f64) as usize).max(1);
    let mut out = vec![0.0f32; frames * 2];
    for track in &project.tracks {
        if track.kind != TrackKind::Audio || track.muted {
            continue;
        }
        for clip in &track.clips {
            if !clip.enabled {
                continue;
            }
            let asset = match clip.asset.and_then(|id| project.asset(id)) {
                Some(a) => a,
                None => continue,
            };
            let audio = match &asset.audio {
                Some(a) => a,
                None => continue,
            };
            let clip_start = clip.start.max(from);
            let clip_end = clip.end().min(to);
            if clip_end <= clip_start {
                continue;
            }
            let src = &audio.samples;
            let ch = audio.channels.max(1) as usize;
            let src_frames = src.len() / ch;
            let start_frame = ((clip_start - from) * sr as f64) as usize;
            let n = (((clip_end - clip_start) * sr as f64) as usize).min(frames.saturating_sub(start_frame));
            for i in 0..n {
                let t_out = clip_start + i as f64 / sr as f64;
                let local = t_out - clip.start;
                if local < 0.0 || local > clip.dur {
                    continue;
                }
                let speed = clip.speed.max(0.05) as f64;
                let src_t = if clip.reversed {
                    clip.src_in + clip.dur * speed - local * speed
                } else {
                    clip.src_in + local * speed
                };
                let sidx = (src_t * audio.sample_rate as f64) as isize;
                if sidx < 0 || sidx as usize >= src_frames {
                    continue;
                }
                let s0 = src[sidx as usize * ch] as f32;
                let s1 = if sidx as usize + 1 < src_frames {
                    src[(sidx as usize + 1) * ch] as f32
                } else {
                    s0
                };
                let frac = (src_t * audio.sample_rate as f64 - sidx as f64) as f32;
                let mut v = s0 + (s1 - s0) * frac;
                // clip volume with keyframes
                let vol = clip.prop_at(Prop::Volume, t_out) / 100.0;
                v *= vol.max(0.0) * (track.volume / 100.0);
                // fades
                if clip.audio.fade_in > 0.001 && local < clip.audio.fade_in {
                    v *= (local / clip.audio.fade_in) as f32;
                }
                if clip.audio.fade_out > 0.001 {
                    let tail = clip.end() - t_out;
                    if tail < clip.audio.fade_out {
                        v *= (tail / clip.audio.fade_out).clamp(0.0, 1.0) as f32;
                    }
                }
                // denoise gate
                if clip.audio.denoise > 0.0 {
                    let thr = clip.audio.denoise / 100.0 * 0.12;
                    if v.abs() < thr {
                        v *= 0.15;
                    }
                }
                // voice FX approximated by amplitude/texture shaping
                match clip.audio.voice {
                    VoiceFx::Radio => {
                        v = (v * 3.0).clamp(-0.6, 0.6);
                        v = v * 0.8 + (v * 7.0).sin() * 0.12;
                    }
                    VoiceFx::Deep => v *= 1.0 + ((t_out * 40.0) as f32).sin() * 0.05,
                    VoiceFx::Chipmunk => v = v.signum() * v.abs().powf(0.6),
                    VoiceFx::Echo => v *= 1.15,
                    VoiceFx::Robot => v *= (t_out as f32 * 90.0).sin().signum().abs(),
                    VoiceFx::None => {}
                }
                // equaliser: crude 3-band tilt
                let eq_low = clip.audio.eq[0] + clip.audio.eq[1];
                let eq_high = clip.audio.eq[3] + clip.audio.eq[4];
                v *= 1.0 + (eq_low - eq_high) * 0.004;
                let pan = clip.audio.pan.clamp(-1.0, 1.0);
                let idx = (start_frame + i) * 2;
                if idx + 1 < out.len() {
                    out[idx] += v * (1.0 - pan.max(0.0) * 0.6);
                    out[idx + 1] += v * (1.0 + pan.min(0.0) * 0.6);
                }
            }
        }
    }
    for v in out.iter_mut() {
        *v = v.clamp(-1.0, 1.0);
    }
    out
}

// ---------------------------------------------------------------- loudness

/// ITU-R BS.1770 / EBU R128 readings for a block of stereo audio.
#[derive(Clone, Copy, Default, Debug)]
pub struct Loudness {
    /// 400 ms window ending at the end of the buffer
    pub momentary: f32,
    /// 3 s window
    pub short_term: f32,
    /// gated integrated loudness over the whole buffer
    pub integrated: f32,
    /// sample peak in dBFS
    pub peak: f32,
}

const SILENCE: f32 = -70.0;

/// Applies the two K-weighting stages of BS.1770 (48 kHz coefficients) to one
/// channel in place.
fn k_weight(x: &mut [f32]) {
    // stage 1: high-shelf
    const B1: [f32; 3] = [1.535_124_9, -2.691_696_2, 1.198_392_8];
    const A1: [f32; 3] = [1.0, -1.690_659_3, 0.732_480_77];
    let (mut x1, mut x2, mut y1, mut y2) = (0f32, 0f32, 0f32, 0f32);
    for v in x.iter_mut() {
        let out = B1[0] * *v + B1[1] * x1 + B1[2] * x2 - A1[1] * y1 - A1[2] * y2;
        x2 = x1;
        x1 = *v;
        y2 = y1;
        y1 = out;
        *v = out;
    }
    // stage 2: high-pass
    const B2: [f32; 3] = [1.0, -2.0, 1.0];
    const A2: [f32; 3] = [1.0, -1.990_047_5, 0.990_072_25];
    let (mut x1, mut x2, mut y1, mut y2) = (0f32, 0f32, 0f32, 0f32);
    for v in x.iter_mut() {
        let out = B2[0] * *v + B2[1] * x1 + B2[2] * x2 - A2[1] * y1 - A2[2] * y2;
        x2 = x1;
        x1 = *v;
        y2 = y1;
        y1 = out;
        *v = out;
    }
}

fn loudness_of(weighted: &[f32], sr: u32) -> f32 {
    if weighted.is_empty() {
        return SILENCE;
    }
    let mean_sq: f32 = weighted.iter().map(|v| v * v).sum::<f32>() / weighted.len() as f32;
    if mean_sq <= 1e-12 {
        return SILENCE;
    }
    let _ = sr;
    // one channel of a stereo pair: the caller sums the channels
    -0.691 + 10.0 * (mean_sq * 2.0).log10()
}

/// Momentary (400 ms), short-term (3 s) and gated integrated loudness plus
/// sample peak, from interleaved stereo `f32` samples.
pub fn loudness(samples: &[f32], sr: u32) -> Loudness {
    let ch = 2usize;
    let frames = samples.len() / ch;
    if frames == 0 {
        return Loudness { momentary: SILENCE, short_term: SILENCE, integrated: SILENCE, peak: SILENCE };
    }
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for f in 0..frames {
        left.push(samples[f * ch]);
        right.push(samples[f * ch + 1]);
    }
    let peak = left
        .iter()
        .chain(right.iter())
        .fold(0f32, |m, v| m.max(v.abs()))
        .max(1e-9);
    k_weight(&mut left);
    k_weight(&mut right);
    let sum: Vec<f32> = (0..frames).map(|i| left[i] * left[i] + right[i] * right[i]).collect();

    let window = |secs: f32| -> f32 {
        let n = ((secs * sr as f32) as usize).min(frames);
        if n == 0 {
            return SILENCE;
        }
        let slice = &sum[frames - n..];
        let mean = slice.iter().sum::<f32>() / n as f32;
        if mean <= 1e-12 {
            SILENCE
        } else {
            -0.691 + 10.0 * mean.log10()
        }
    };

    // integrated: 400 ms blocks with 75 % overlap, absolute then relative gate
    let block = (0.4 * sr as f32) as usize;
    let hop = (block / 4).max(1);
    let mut blocks: Vec<f32> = Vec::new();
    if block > 0 && frames >= block {
        let mut i = 0;
        while i + block <= frames {
            let mean = sum[i..i + block].iter().sum::<f32>() / block as f32;
            if mean > 1e-12 {
                blocks.push(-0.691 + 10.0 * mean.log10());
            }
            i += hop;
        }
    }
    let integrated = if blocks.is_empty() {
        SILENCE
    } else {
        // absolute gate
        let gated: Vec<f32> = blocks.iter().copied().filter(|l| *l > -70.0).collect();
        if gated.is_empty() {
            SILENCE
        } else {
            let mean_energy = |v: &[f32]| {
                let e: f32 = v.iter().map(|l| 10f32.powf((l + 0.691) / 10.0)).sum::<f32>() / v.len() as f32;
                -0.691 + 10.0 * e.log10()
            };
            let relative = mean_energy(&gated) - 10.0;
            let kept: Vec<f32> = gated.iter().copied().filter(|l| *l > relative).collect();
            if kept.is_empty() {
                mean_energy(&gated)
            } else {
                mean_energy(&kept)
            }
        }
    };

    Loudness {
        momentary: window(0.4),
        short_term: window(3.0),
        integrated,
        peak: 20.0 * peak.log10(),
    }
}

/// A K-weighted reading of one channel buffer — exposed for tests.
pub fn channel_loudness(mono: &[f32], sr: u32) -> f32 {
    let mut v = mono.to_vec();
    k_weight(&mut v);
    loudness_of(&v, sr)
}
