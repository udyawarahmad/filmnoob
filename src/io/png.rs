//! Minimal PNG encoder + decoder (RGBA8) and BMP decoder, written from scratch.

use std::fs;
use std::path::Path;

// ---------------------------------------------------------------- checksums

fn crc32(data: &[u8]) -> u32 {
    static mut TABLE: [u32; 256] = [0; 256];
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| unsafe {
        for n in 0..256u32 {
            let mut c = n;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            TABLE[n as usize] = c;
        }
    });
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c = unsafe { TABLE[((c ^ b as u32) & 0xFF) as usize] } ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

fn adler32(data: &[u8]) -> u32 {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}



// ------------------------------------------------------------- deflate
//
// A compact LZ77 + fixed-Huffman deflate encoder. Stored (uncompressed)
// blocks would balloon a 1080p export to gigabytes, so PNG output is really
// compressed: exported frame sequences stay a few hundred kilobytes per frame.

struct BitWriter {
    out: Vec<u8>,
    acc: u32,
    n: u32,
}

impl BitWriter {
    fn new(cap: usize) -> BitWriter {
        BitWriter { out: Vec::with_capacity(cap), acc: 0, n: 0 }
    }
    /// LSB-first raw bits (used for headers and extra bits).
    fn bits(&mut self, v: u32, n: u32) {
        self.acc |= (v & ((1u32 << n) - 1)) << self.n;
        self.n += n;
        while self.n >= 8 {
            self.out.push((self.acc & 0xff) as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }
    /// Huffman codes are stored MSB-first inside an LSB-first stream.
    fn code(&mut self, code: u32, len: u32) {
        let mut r = 0u32;
        for i in 0..len {
            r |= ((code >> (len - 1 - i)) & 1) << i;
        }
        self.bits(r, len);
    }
    fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push((self.acc & 0xff) as u8);
        }
        self.out
    }
}

fn lit_code(sym: u16) -> (u32, u32) {
    match sym {
        0..=143 => (0x30 + sym as u32, 8),
        144..=255 => (0x190 + (sym as u32 - 144), 9),
        256..=279 => (sym as u32 - 256, 7),
        _ => (0xC0 + (sym as u32 - 280), 8),
    }
}

const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
    131, 163, 195, 227, 258,
];
const LEN_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
    13, 13,
];

fn length_code(len: usize) -> (usize, u32, u32) {
    let mut i = 28;
    while i > 0 && len < LEN_BASE[i] as usize {
        i -= 1;
    }
    let extra = len as u32 - LEN_BASE[i] as u32;
    (i, extra, LEN_EXTRA[i] as u32)
}

fn distance_code(dist: usize) -> (usize, u32, u32) {
    let mut i = 29;
    while i > 0 && dist < DIST_BASE[i] as usize {
        i -= 1;
    }
    let extra = dist as u32 - DIST_BASE[i] as u32;
    (i, extra, DIST_EXTRA[i] as u32)
}

/// Compress into a zlib stream (deflate with fixed Huffman codes).
pub fn zlib_deflate(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 2 + 64);
    out.push(0x78);
    out.push(0x9c);
    let mut bw = BitWriter::new(data.len() / 2 + 64);
    bw.bits(1, 1); // final block
    bw.bits(1, 2); // BTYPE = 01, fixed Huffman
    // hash chains over 3 byte prefixes
    const HBITS: usize = 15;
    const HSIZE: usize = 1 << HBITS;
    let mut head = vec![usize::MAX; HSIZE];
    let mut prev = vec![usize::MAX; data.len().max(1)];
    let hash = |i: usize| -> usize {
        let a = data[i] as usize;
        let b = data[i + 1] as usize;
        let c = data[i + 2] as usize;
        ((a << 10) ^ (b << 5) ^ c) & (HSIZE - 1)
    };
    let insert = |i: usize, head: &mut Vec<usize>, prev: &mut Vec<usize>| {
        if i + 2 < data.len() {
            let h = hash(i);
            prev[i] = head[h];
            head[h] = i;
        }
    };
    let mut i = 0usize;
    let mut lit_buf: Vec<u16> = Vec::new();
    while i < data.len() {
        let mut best_len = 0usize;
        let mut best_dist = 0usize;
        if i + 2 < data.len() {
            let mut cand = head[hash(i)];
            let mut probes = 0;
            let max_len = (data.len() - i).min(258);
            while cand != usize::MAX && probes < 24 {
                let dist = i - cand;
                if dist == 0 || dist > 32768 {
                    break;
                }
                if data[cand + best_len.min(max_len - 1)] == data[i + best_len.min(max_len - 1)] {
                    let mut l = 0usize;
                    while l < max_len && data[cand + l] == data[i + l] {
                        l += 1;
                    }
                    if l > best_len {
                        best_len = l;
                        best_dist = dist;
                        if l >= max_len {
                            break;
                        }
                    }
                }
                cand = prev[cand];
                probes += 1;
            }
        }
        if best_len >= 3 {
            let (li, lext, lbits) = length_code(best_len);
            let (di, dext, dbits) = distance_code(best_dist);
            let (c, cl) = lit_code(257 + li as u16);
            bw.code(c, cl);
            if lbits > 0 {
                bw.bits(lext, lbits);
            }
            bw.code(di as u32, 5);
            if dbits > 0 {
                bw.bits(dext, dbits);
            }
            for k in 0..best_len {
                insert(i + k, &mut head, &mut prev);
            }
            i += best_len;
        } else {
            let (c, cl) = lit_code(data[i] as u16);
            bw.code(c, cl);
            insert(i, &mut head, &mut prev);
            i += 1;
        }
        if lit_buf.len() > 1 << 20 {
            lit_buf.clear();
        }
    }
    let (c, cl) = lit_code(256);
    bw.code(c, cl);
    let body = bw.finish();
    out.extend_from_slice(&body);
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

// ---------------------------------------------------------------- encoding

fn write_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut crc_src = Vec::with_capacity(4 + data.len());
    crc_src.extend_from_slice(tag);
    crc_src.extend_from_slice(data);
    out.extend_from_slice(tag);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_src).to_be_bytes());
}

pub fn encode_rgba(w: usize, h: usize, rgba: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(h * (w * 4 + 1));
    for y in 0..h {
        raw.push(0);
        let start = y * w * 4;
        raw.extend_from_slice(&rgba[start..start + w * 4]);
    }
    let mut out = Vec::new();
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    write_chunk(&mut out, b"IHDR", &ihdr);
    write_chunk(&mut out, b"IDAT", &zlib_deflate(&raw));
    write_chunk(&mut out, b"IEND", &[]);
    out
}

pub fn save_png(path: &Path, w: usize, h: usize, rgba: &[u8]) -> std::io::Result<()> {
    fs::write(path, encode_rgba(w, h, rgba))
}

// ---------------------------------------------------------------- inflate

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bit: u32,
    acc: u32,
}

impl<'a> BitReader<'a> {
    fn new(d: &'a [u8]) -> Self {
        BitReader { data: d, pos: 0, bit: 0, acc: 0 }
    }
    fn need(&mut self, n: u32) -> u32 {
        while self.bit < n {
            let b = if self.pos < self.data.len() { self.data[self.pos] } else { 0 };
            self.pos += 1;
            self.acc |= (b as u32) << self.bit;
            self.bit += 8;
        }
        let v = if n == 0 { 0 } else { self.acc & ((1u32 << n) - 1) };
        self.acc >>= n.min(31);
        self.bit -= n;
        v
    }
}

struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Huffman {
        let mut counts = [0u16; 16];
        for &l in lengths {
            counts[l as usize] += 1;
        }
        counts[0] = 0;
        let mut offsets = [0u16; 16];
        for i in 1..16 {
            offsets[i] = offsets[i - 1] + counts[i - 1];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (sym, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbols[offsets[l as usize] as usize] = sym as u16;
                offsets[l as usize] += 1;
            }
        }
        Huffman { counts, symbols }
    }

    fn decode(&self, br: &mut BitReader) -> u16 {
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: i32 = 0;
        for len in 1..16 {
            code |= br.need(1) as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                return self.symbols[(index + (code - first)) as usize];
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        0
    }
}

fn inflate(data: &[u8], expected: usize) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(expected);
    // strip the two byte zlib wrapper when present (CMF/FLG where the header
    // checksum is a multiple of 31)
    let mut start = 0usize;
    if data.len() > 2 {
        let cmf = data[0] as u16;
        let flg = data[1] as u16;
        if (cmf & 0x0f) == 8 && ((cmf << 8) | flg) % 31 == 0 {
            start = 2;
        }
    }
    let data = &data[start..];
    let mut br = BitReader::new(data);
    loop {
        let last = br.need(1);
        let btype = br.need(2);
        match btype {
            0 => {
                br.bit = 0;
                br.acc = 0;
                // align to byte
                let p = br.pos;
                let len = (data.get(p).copied().unwrap_or(0) as usize)
                    | ((data.get(p + 1).copied().unwrap_or(0) as usize) << 8);
                let start = p + 4;
                let end = (start + len).min(data.len());
                out.extend_from_slice(&data[start..end]);
                br.pos = end - 1; // compensate for the byte read in need()
                br.pos += 1;
                br.acc = 0;
                br.bit = 0;
            }
            1 | 2 => {
                let (lit, dist) = if btype == 1 {
                    let mut ll = [0u8; 288];
                    for (i, v) in ll.iter_mut().enumerate() {
                        *v = if i < 144 {
                            8
                        } else if i < 256 {
                            9
                        } else if i < 280 {
                            7
                        } else {
                            8
                        };
                    }
                    (Huffman::new(&ll), {
                        let mut dl = [0u8; 30];
                        for v in dl.iter_mut() {
                            *v = 5;
                        }
                        Huffman::new(&dl)
                    })
                } else {
                    let hlit = br.need(5) as usize + 257;
                    let hdist = br.need(5) as usize + 1;
                    let hclen = br.need(4) as usize + 4;
                    const ORDER: [usize; 19] = [
                        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
                    ];
                    let mut cl = [0u8; 19];
                    for i in 0..hclen {
                        cl[ORDER[i]] = br.need(3) as u8;
                    }
                    let clh = Huffman::new(&cl);
                    let mut lengths = vec![0u8; hlit + hdist];
                    let mut i = 0;
                    while i < hlit + hdist {
                        let sym = clh.decode(&mut br);
                        match sym {
                            0..=15 => {
                                lengths[i] = sym as u8;
                                i += 1;
                            }
                            16 => {
                                let prev = if i > 0 { lengths[i - 1] } else { 0 };
                                let rep = 3 + br.need(2) as usize;
                                for _ in 0..rep {
                                    if i < lengths.len() {
                                        lengths[i] = prev;
                                        i += 1;
                                    }
                                }
                            }
                            17 => {
                                let rep = 3 + br.need(3) as usize;
                                i += rep;
                            }
                            _ => {
                                let rep = 11 + br.need(7) as usize;
                                i += rep;
                            }
                        }
                    }
                    (
                        Huffman::new(&lengths[..hlit]),
                        Huffman::new(&lengths[hlit..]),
                    )
                };
                const LEN_BASE: [u16; 29] = [
                    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67,
                    83, 99, 115, 131, 163, 195, 227, 258,
                ];
                const LEN_EXTRA: [u8; 29] = [
                    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5,
                    5, 5, 0,
                ];
                const DIST_BASE: [u16; 30] = [
                    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769,
                    1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
                ];
                const DIST_EXTRA: [u8; 30] = [
                    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11,
                    11, 12, 12, 13, 13,
                ];
                loop {
                    let sym = lit.decode(&mut br);
                    if sym < 256 {
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let li = (sym - 257) as usize;
                        if li >= 29 {
                            break;
                        }
                        let len = LEN_BASE[li] as usize + br.need(LEN_EXTRA[li] as u32) as usize;
                        let dsym = dist.decode(&mut br) as usize;
                        if dsym >= 30 {
                            break;
                        }
                        let d = DIST_BASE[dsym] as usize + br.need(DIST_EXTRA[dsym] as u32) as usize;
                        if d == 0 || d > out.len() {
                            break;
                        }
                        for _ in 0..len {
                            let b = out[out.len() - d];
                            out.push(b);
                        }
                    }
                    if out.len() > expected * 4 + 1_000_000 {
                        break;
                    }
                }
            }
            _ => break,
        }
        if last == 1 {
            break;
        }
        if br.pos > data.len() {
            break;
        }
    }
    out
}

// ---------------------------------------------------------------- decoding

#[derive(Clone, Debug)]
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

impl Image {
    pub fn new(w: usize, h: usize) -> Image {
        Image { w, h, rgba: vec![0; w * h * 4] }
    }

    pub fn pixel(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y.min(self.h.saturating_sub(1)) * self.w + x.min(self.w.saturating_sub(1))) * 4;
        if i + 3 < self.rgba.len() {
            [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
        } else {
            [0, 0, 0, 255]
        }
    }

    /// Downscale with box filtering (used for thumbnails).
    pub fn thumbnail(&self, max_w: usize, max_h: usize) -> Image {
        if self.w <= max_w && self.h <= max_h {
            return self.clone();
        }
        let scale = (self.w as f32 / max_w as f32).max(self.h as f32 / max_h as f32);
        let tw = ((self.w as f32 / scale).round() as usize).max(1);
        let th = ((self.h as f32 / scale).round() as usize).max(1);
        let mut out = Image::new(tw, th);
        for y in 0..th {
            for x in 0..tw {
                let sx0 = x * self.w / tw;
                let sx1 = (((x + 1) * self.w + tw - 1) / tw).max(sx0 + 1).min(self.w);
                let sy0 = y * self.h / th;
                let sy1 = (((y + 1) * self.h + th - 1) / th).max(sy0 + 1).min(self.h);
                let mut acc = [0u32; 4];
                let mut n = 0u32;
                for sy in sy0..sy1 {
                    for sx in sx0..sx1 {
                        let p = self.pixel(sx, sy);
                        for k in 0..4 {
                            acc[k] += p[k] as u32;
                        }
                        n += 1;
                    }
                }
                let n = n.max(1);
                let o = (y * tw + x) * 4;
                for k in 0..4 {
                    out.rgba[o + k] = (acc[k] / n) as u8;
                }
            }
        }
        out
    }

    /// Solid average colour, used for placeholders.
    pub fn average(&self) -> [u8; 4] {
        let mut acc = [0u64; 4];
        let n = (self.rgba.len() / 4).max(1);
        for p in self.rgba.chunks_exact(4) {
            for k in 0..4 {
                acc[k] += p[k] as u64;
            }
        }
        [
            (acc[0] / n as u64) as u8,
            (acc[1] / n as u64) as u8,
            (acc[2] / n as u64) as u8,
            (acc[3] / n as u64) as u8,
        ]
    }
}

pub fn decode_png(data: &[u8]) -> Option<Image> {
    if data.len() < 8 || &data[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let mut pos = 8;
    let mut w = 0usize;
    let mut h = 0usize;
    let mut depth = 8u8;
    let mut color_type = 6u8;
    let mut interlace = 0u8;
    let mut idat: Vec<u8> = Vec::new();
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut trns: Option<Vec<u8>> = None;
    while pos + 8 <= data.len() {
        let len = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        let tag = &data[pos + 4..pos + 8];
        let body_start = pos + 8;
        let body_end = (body_start + len).min(data.len());
        let body = &data[body_start..body_end];
        match tag {
            b"IHDR" => {
                if body.len() >= 13 {
                    w = u32::from_be_bytes([body[0], body[1], body[2], body[3]]) as usize;
                    h = u32::from_be_bytes([body[4], body[5], body[6], body[7]]) as usize;
                    depth = body[8];
                    color_type = body[9];
                    interlace = body[12];
                }
            }
            b"PLTE" => {
                palette = body.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
            }
            b"tRNS" => trns = Some(body.to_vec()),
            b"IDAT" => idat.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        pos = body_end + 4;
    }
    if w == 0 || h == 0 || w * h > 40_000_000 {
        return None;
    }
    let channels = match color_type {
        0 => 1,
        2 => 3,
        3 => 1,
        4 => 2,
        6 => 4,
        _ => return None,
    };
    let bpp = channels * (depth as usize / 8).max(1);
    let stride = (w * channels * depth as usize + 7) / 8;
    let raw = inflate(&idat, stride * h + h);
    if raw.len() < stride * h {
        return None;
    }
    let mut prev = vec![0u8; stride];
    let mut cur = vec![0u8; stride];
    let mut img = Image::new(w, h);
    let rows: Vec<usize> = if interlace == 1 {
        (0..h).collect()
    } else {
        (0..h).collect()
    };
    let mut src_row = 0usize;
    for &y in &rows {
        let start = src_row * (stride + 1);
        if start >= raw.len() {
            break;
        }
        let filter = raw[start];
        cur.copy_from_slice(&raw[start + 1..start + 1 + stride]);
        for i in 0..stride {
            let a = if i >= bpp { cur[i - bpp] as i32 } else { 0 };
            let b = prev[i] as i32;
            let c = if i >= bpp { prev[i - bpp] as i32 } else { 0 };
            let x = cur[i] as i32;
            let v = match filter {
                0 => x,
                1 => x + a,
                2 => x + b,
                3 => x + (a + b) / 2,
                4 => {
                    let p = a + b - c;
                    let pa = (p - a).abs();
                    let pb = (p - b).abs();
                    let pc = (p - c).abs();
                    let pr = if pa <= pb && pa <= pc {
                        a
                    } else if pb <= pc {
                        b
                    } else {
                        c
                    };
                    x + pr
                }
                _ => x,
            };
            cur[i] = v.clamp(0, 255) as u8;
        }
        // convert row
        for x in 0..w {
            let base = x * channels;
            let o = (y * w + x) * 4;
            match color_type {
                0 => {
                    let g = cur[base];
                    img.rgba[o] = g;
                    img.rgba[o + 1] = g;
                    img.rgba[o + 2] = g;
                    img.rgba[o + 3] = if let Some(t) = &trns {
                        if t.len() >= 2 && g == t[1] {
                            0
                        } else {
                            255
                        }
                    } else {
                        255
                    };
                }
                2 => {
                    img.rgba[o] = cur[base];
                    img.rgba[o + 1] = cur[base + 1];
                    img.rgba[o + 2] = cur[base + 2];
                    img.rgba[o + 3] = 255;
                }
                3 => {
                    let idx = cur[base] as usize;
                    if idx < palette.len() {
                        img.rgba[o] = palette[idx][0];
                        img.rgba[o + 1] = palette[idx][1];
                        img.rgba[o + 2] = palette[idx][2];
                    }
                    img.rgba[o + 3] = match &trns {
                        Some(t) if idx < t.len() => t[idx],
                        _ => 255,
                    };
                }
                4 => {
                    let g = cur[base];
                    img.rgba[o] = g;
                    img.rgba[o + 1] = g;
                    img.rgba[o + 2] = g;
                    img.rgba[o + 3] = cur[base + 1];
                }
                _ => {
                    img.rgba[o] = cur[base];
                    img.rgba[o + 1] = cur[base + 1];
                    img.rgba[o + 2] = cur[base + 2];
                    img.rgba[o + 3] = cur[base + 3];
                }
            }
        }
        std::mem::swap(&mut prev, &mut cur);
        src_row += 1;
    }
    Some(img)
}

pub fn decode_bmp(data: &[u8]) -> Option<Image> {
    if data.len() < 54 || &data[..2] != b"BM" {
        return None;
    }
    let data_off = u32::from_le_bytes([data[10], data[11], data[12], data[13]]) as usize;
    let w = i32::from_le_bytes([data[18], data[19], data[20], data[21]]);
    let h = i32::from_le_bytes([data[22], data[23], data[24], data[25]]);
    let bpp = u16::from_le_bytes([data[28], data[29]]);
    if w <= 0 || h == 0 || (bpp != 24 && bpp != 32) {
        return None;
    }
    let (w, h) = (w as usize, h.unsigned_abs() as usize);
    let bottom_up = h > 0;
    let row_size = ((bpp as usize * w + 31) / 32) * 4;
    let mut img = Image::new(w, h);
    for y in 0..h {
        let src_y = if bottom_up { h - 1 - y } else { y };
        let row = data_off + src_y * row_size;
        for x in 0..w {
            let p = row + x * (bpp as usize / 8);
            if p + 2 >= data.len() {
                continue;
            }
            let o = (y * w + x) * 4;
            img.rgba[o] = data[p + 2];
            img.rgba[o + 1] = data[p + 1];
            img.rgba[o + 2] = data[p];
            img.rgba[o + 3] = if bpp == 32 { data[p + 3] } else { 255 };
        }
    }
    Some(img)
}

pub fn load_image(path: &Path) -> Option<Image> {
    let data = fs::read(path).ok()?;
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" => decode_png(&data),
        "bmp" => decode_bmp(&data),
        _ => decode_png(&data).or_else(|| decode_bmp(&data)),
    }
}
