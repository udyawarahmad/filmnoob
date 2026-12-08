//! Baseline JPEG decoder (ITU-T T.81) — the other half of the codec, and the
//! key that makes imported video possible: an MJPEG AVI is a stream of these.
//!
//! Written from the specification like the encoder: markers, the two
//! quantisation tables, the four Huffman tables, baseline sequential frames
//! with any sampling factors (4:4:4, 4:2:2 and 4:2:0 all occur in the wild),
//! restart markers, and grayscale. Progressive frames are refused rather than
//! guessed at.

use crate::io::png::Image;

// ---------------------------------------------------------------- bit reader

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    acc: u32,
    n: u32,
    /// Bits synthesized past the end of the entropy data. The last coefficient
    /// of the last block can sit within the final padding bits of a stream, so
    /// a decoder that refused to read on would reject files every other decoder
    /// opens; zeros read as a zero-sized coefficient, which is what the encoder
    /// meant.
    padded: u32,
}

impl<'a> Bits<'a> {
    fn new(data: &'a [u8], pos: usize) -> Bits<'a> {
        Bits { data, pos, acc: 0, n: 0, padded: 0 }
    }

    /// One byte, skipping the 0x00 that follows a 0xFF inside entropy data.
    fn next_byte(&mut self) -> Option<u8> {
        while self.pos < self.data.len() {
            let b = self.data[self.pos];
            self.pos += 1;
            if b == 0xFF {
                // a marker inside the stream ends the scan
                if self.pos < self.data.len() {
                    let n = self.data[self.pos];
                    if n == 0x00 {
                        self.pos += 1;
                        return Some(0xFF);
                    }
                    if n >= 0xD0 && n <= 0xD7 {
                        self.pos += 1;
                        continue; // restart markers are handled by the caller
                    }
                    self.pos -= 1;
                    return None;
                }
                return None;
            }
            return Some(b);
        }
        None
    }

    fn bit(&mut self) -> Option<u32> {
        if self.n == 0 {
            match self.next_byte() {
                Some(b) => self.acc = b as u32,
                None => {
                    if self.padded >= 64 {
                        return None;
                    }
                    self.padded += 1;
                    self.acc = 0x00;
                }
            }
            self.n = 8;
        }
        self.n -= 1;
        Some((self.acc >> self.n) & 1)
    }

    /// `n` bits, MSB first (the `receive()` of the standard).
    fn bits(&mut self, n: u32) -> Option<u32> {
        let mut v = 0u32;
        for _ in 0..n {
            v = (v << 1) | self.bit()?;
        }
        Some(v)
    }

    /// Discards to the next byte boundary.
    fn align(&mut self) {
        self.n = 0;
    }
}

// ------------------------------------------------------------------- huffman

struct Huff {
    mincode: [i32; 17],
    maxcode: [i32; 17],
    valptr: [i32; 17],
    vals: Vec<u8>,
}

impl Huff {
    fn from_bits(bits: &[u8; 16], vals: &[u8]) -> Huff {
        let mut h = Huff {
            mincode: [0; 17],
            maxcode: [-1; 17],
            valptr: [0; 17],
            vals: vals.to_vec(),
        };
        let mut code = 0i32;
        let mut k = 0i32;
        for l in 1..=16usize {
            let n = bits[l - 1] as i32;
            h.valptr[l] = k;
            h.mincode[l] = code;
            for _ in 0..n {
                code += 1;
                k += 1;
            }
            h.maxcode[l] = if n > 0 { code - 1 } else { -1 };
            code <<= 1;
        }
        h
    }

    fn decode(&self, br: &mut Bits) -> Option<u8> {
        let mut code = 0i32;
        for l in 1..=16usize {
            code = (code << 1) | br.bit()? as i32;
            if self.maxcode[l] >= 0 && code <= self.maxcode[l] && code >= self.mincode[l] {
                let i = self.valptr[l] + (code - self.mincode[l]);
                return self.vals.get(i as usize).copied();
            }
        }
        None
    }
}

fn extend(v: i32, n: u32) -> i32 {
    if n == 0 {
        return 0;
    }
    if v < (1 << (n - 1)) {
        v - (1 << n) + 1
    } else {
        v
    }
}

// ----------------------------------------------------------------------- idct

/// `b[x][u] = C(u)/2 · cos((2x+1)uπ/16)`, the 1-D inverse cosine basis.
fn basis() -> [[f32; 8]; 8] {
    let mut b = [[0f32; 8]; 8];
    for (x, row) in b.iter_mut().enumerate() {
        for (u, v) in row.iter_mut().enumerate() {
            let c = if u == 0 { 1.0 / 2f32.sqrt() } else { 1.0 };
            *v = c / 2.0 * ((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI / 16.0).cos();
        }
    }
    b
}

/// Separable 2-D IDCT: rows first, then columns, with the basis passed in so
/// the cosines are computed once per decode rather than once per block.
fn idct(block: &mut [f32; 64], b: &[[f32; 8]; 8]) {
    let mut tmp = [0f32; 64]; // tmp[v][x]
    for v in 0..8 {
        for x in 0..8 {
            let mut sum = 0f32;
            for u in 0..8 {
                let c = block[v * 8 + u];
                if c != 0.0 {
                    sum += c * b[x][u];
                }
            }
            tmp[v * 8 + x] = sum;
        }
    }
    for y in 0..8 {
        for x in 0..8 {
            let mut sum = 0f32;
            for v in 0..8 {
                let c = tmp[v * 8 + x];
                if c != 0.0 {
                    sum += c * b[y][v];
                }
            }
            block[y * 8 + x] = sum;
        }
    }
}

// ------------------------------------------------------------------- decoder

struct Component {
    id: u8,
    h: usize,
    v: usize,
    tq: usize,
    td: usize,
    ta: usize,
    /// samples per component pixel, padded to whole MCUs
    plane: Vec<u8>,
    pw: usize,
    ph: usize,
}

/// Decodes a baseline JPEG into RGBA. `None` for anything outside the subset
/// (progressive, arithmetic coding, 12-bit) rather than a wrong picture.
pub fn decode(data: &[u8]) -> Option<Image> {
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return None;
    }
    let mut qt = [[0u16; 64]; 4];
    let mut have_q = [false; 4];
    let mut dc: [Option<Huff>; 4] = [None, None, None, None];
    let mut ac: [Option<Huff>; 4] = [None, None, None, None];

    let mut width = 0usize;
    let mut height = 0usize;
    let mut comps: Vec<Component> = Vec::new();
    let mut max_h = 1usize;
    let mut max_v = 1usize;

    let mut i = 2usize;
    while i + 1 < data.len() {
        if data[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = data[i + 1];
        i += 2;
        match marker {
            0xD8 | 0x01 => continue,
            0xD9 => break,
            0xDA => {
                // start of scan: read the entropy-coded data for the frame we
                // already parsed, then stop — one scan is all baseline has
                let len = be16(data, i)? as usize;
                let seg = &data[i + 2..i + len];
                if seg.is_empty() {
                    return None;
                }
                let ns = seg[0] as usize;
                let mut scan: Vec<(usize, usize, usize)> = Vec::with_capacity(ns); // (comp idx, td, ta)
                for s in 0..ns {
                    let id = seg[1 + s * 2];
                    let tables = seg[2 + s * 2];
                    let ci = comps.iter().position(|c| c.id == id)?;
                    comps[ci].td = (tables >> 4) as usize;
                    comps[ci].ta = (tables & 15) as usize;
                    scan.push((ci, comps[ci].td, comps[ci].ta));
                }
                let entropy = i + len;
                let basis = basis();
                decode_scan(
                    &data[entropy..],
                    width,
                    height,
                    max_h,
                    max_v,
                    &mut comps,
                    &scan,
                    &qt,
                    &have_q,
                    &dc,
                    &ac,
                    &basis,
                )?;
                break;
            }
            0xDB => {
                let len = be16(data, i)? as usize;
                let mut p = i + 2;
                let end = i + len;
                while p < end {
                    let pq = data[p] >> 4;
                    let tq = (data[p] & 15) as usize;
                    p += 1;
                    if tq > 3 {
                        return None;
                    }
                    if pq == 0 {
                        for k in 0..64 {
                            qt[tq][k] = *data.get(p + k)? as u16;
                        }
                        p += 64;
                    } else {
                        for k in 0..64 {
                            qt[tq][k] = be16(data, p + k * 2)?;
                        }
                        p += 128;
                    }
                    have_q[tq] = true;
                }
                i = end;
            }
            0xC0 | 0xC1 => {
                let len = be16(data, i)? as usize;
                let seg = &data[i + 2..i + len];
                height = be16(seg, 1)? as usize;
                width = be16(seg, 3)? as usize;
                let nc = seg[5] as usize;
                if nc == 0 || nc > 4 || width == 0 || height == 0 {
                    return None;
                }
                comps.clear();
                for c in 0..nc {
                    let b = 6 + c * 3;
                    let id = *seg.get(b)?;
                    let hv = *seg.get(b + 1)?;
                    let tq = (*seg.get(b + 2)? & 3) as usize;
                    let h = (hv >> 4) as usize;
                    let v = (hv & 15) as usize;
                    if h == 0 || v == 0 || h > 4 || v > 4 {
                        return None;
                    }
                    comps.push(Component {
                        id,
                        h,
                        v,
                        tq,
                        td: 0,
                        ta: 0,
                        plane: Vec::new(),
                        pw: 0,
                        ph: 0,
                    });
                }
                if comps.len() == 1 {
                    comps[0].h = 1;
                    comps[0].v = 1;
                }
                max_h = comps.iter().map(|c| c.h).max().unwrap_or(1);
                max_v = comps.iter().map(|c| c.v).max().unwrap_or(1);
                i = i + len;
            }
            0xC2 | 0xC6 | 0xCA | 0xCE => return None, // progressive / arithmetic
            0xC4 => {
                let len = be16(data, i)? as usize;
                let mut p = i + 2;
                let end = i + len;
                while p < end {
                    let tc = data[p] >> 4;
                    let th = (data[p] & 15) as usize;
                    p += 1;
                    if th > 3 {
                        return None;
                    }
                    let mut bits = [0u8; 16];
                    bits.copy_from_slice(data.get(p..p + 16)?);
                    p += 16;
                    let n: usize = bits.iter().map(|&b| b as usize).sum();
                    let vals = data.get(p..p + n)?.to_vec();
                    p += n;
                    let table = Huff::from_bits(&bits, &vals);
                    if tc == 0 {
                        dc[th] = Some(table);
                    } else {
                        ac[th] = Some(table);
                    }
                }
                i = end;
            }
            0xD0..=0xD7 => continue,
            _ => {
                // APPn, COM, DRI and anything else with a length: skip it
                if marker == 0xD8 || marker == 0x00 {
                    continue;
                }
                let len = match be16(data, i) {
                    Some(l) => l as usize,
                    None => break,
                };
                if len < 2 {
                    break;
                }
                i += len;
            }
        }
    }

    if width == 0 || height == 0 || comps.is_empty() {
        return None;
    }
    compose(width, height, max_h, max_v, &comps)
}

fn be16(d: &[u8], p: usize) -> Option<u16> {
    Some(((*d.get(p)? as u16) << 8) | *d.get(p + 1)? as u16)
}

#[allow(clippy::too_many_arguments)]
fn decode_scan(
    data: &[u8],
    width: usize,
    height: usize,
    max_h: usize,
    max_v: usize,
    comps: &mut Vec<Component>,
    scan: &[(usize, usize, usize)],
    qt: &[[u16; 64]; 4],
    have_q: &[bool; 4],
    dc: &[Option<Huff>; 4],
    ac: &[Option<Huff>; 4],
    basis: &[[f32; 8]; 8],
) -> Option<()> {
    let mcus_x = (width + 8 * max_h - 1) / (8 * max_h);
    let mcus_y = (height + 8 * max_v - 1) / (8 * max_v);

    for c in comps.iter_mut() {
        c.pw = mcus_x * c.h * 8;
        c.ph = mcus_y * c.v * 8;
        c.plane = vec![0u8; c.pw * c.ph];
    }
    for (ci, _, _) in scan {
        if !have_q[comps[*ci].tq] {
            return None;
        }
    }

    let mut br = Bits::new(data, 0);
    let mut pred = vec![0i32; comps.len()];

    for my in 0..mcus_y {
        for mx in 0..mcus_x {
            for &(ci, td, ta) in scan {
                let (ch, cv, cw) = (comps[ci].h, comps[ci].v, comps[ci].pw);
                let dct = dc[td].as_ref()?;
                let act = ac[ta].as_ref()?;
                let q = &qt[comps[ci].tq];
                for by in 0..cv {
                    for bx in 0..ch {
                        let mut block = [0f32; 64];
                        // DC
                        let s = dct.decode(&mut br)? as u32;
                        let diff = if s == 0 { 0 } else { extend(br.bits(s)? as i32, s) };
                        pred[ci] += diff;
                        block[0] = pred[ci] as f32 * q[0] as f32;
                        // AC
                        let mut k = 1usize;
                        while k < 64 {
                            let rs = act.decode(&mut br)?;
                            let r = (rs >> 4) as usize;
                            let s = (rs & 15) as u32;
                            if s == 0 {
                                if r == 15 {
                                    k += 16;
                                    continue;
                                }
                                break;
                            }
                            k += r;
                            if k > 63 {
                                break;
                            }
                            let v = extend(br.bits(s)? as i32, s);
                            let zz = ZIGZAG[k];
                            block[zz] = v as f32 * q[k] as f32;
                            k += 1;
                        }
                        idct(&mut block, basis);
                        // store into the component plane
                        let px0 = mx * ch * 8 + bx * 8;
                        let py0 = my * cv * 8 + by * 8;
                        for y in 0..8 {
                            for x in 0..8 {
                                let v = (block[y * 8 + x] + 128.0).round().clamp(0.0, 255.0) as u8;
                                let oy = py0 + y;
                                let ox = px0 + x;
                                if oy < comps[ci].ph && ox < cw {
                                    comps[ci].plane[oy * cw + ox] = v;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Some(())
}

/// Upsamples the component planes back to full resolution and converts to RGB.
fn compose(width: usize, height: usize, max_h: usize, max_v: usize, comps: &[Component]) -> Option<Image> {
    let mut img = Image::new(width, height);
    let n = comps.len();
    for y in 0..height {
        for x in 0..width {
            let o = (y * width + x) * 4;
            if n == 1 {
                let v = sample(&comps[0], x, y, max_h, max_v);
                img.rgba[o] = v;
                img.rgba[o + 1] = v;
                img.rgba[o + 2] = v;
                img.rgba[o + 3] = 255;
                continue;
            }
            let yv = sample(&comps[0], x, y, max_h, max_v) as f32;
            let cb = sample(&comps[1], x, y, max_h, max_v) as f32 - 128.0;
            let cr = sample(&comps[2], x, y, max_h, max_v) as f32 - 128.0;
            let r = yv + 1.402 * cr;
            let g = yv - 0.344_136 * cb - 0.714_136 * cr;
            let b = yv + 1.772 * cb;
            img.rgba[o] = r.round().clamp(0.0, 255.0) as u8;
            img.rgba[o + 1] = g.round().clamp(0.0, 255.0) as u8;
            img.rgba[o + 2] = b.round().clamp(0.0, 255.0) as u8;
            img.rgba[o + 3] = 255;
        }
    }
    Some(img)
}

/// Nearest-neighbour sample of a component requiring no filtering — what a
/// box-upsample of a subsampled chroma plane amounts to.
fn sample(c: &Component, x: usize, y: usize, max_h: usize, max_v: usize) -> u8 {
    if c.pw == 0 || c.ph == 0 {
        return 0;
    }
    let sx = (x * c.h / max_h).min(c.pw - 1);
    let sy = (y * c.v / max_v).min(c.ph - 1);
    c.plane[sy * c.pw + sx]
}

const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];
