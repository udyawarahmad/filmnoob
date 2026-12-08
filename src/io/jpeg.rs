//! Baseline JPEG encoder (ITU-T T.81), written from the specification.
//!
//! Enough of the standard to write Motion JPEG frames for the AVI muxer and to
//! export stills: 8-bit YCbCr, 4:2:0 chroma subsampling, the two standard
//! quantisation tables scaled by a quality percentage, the four standard
//! Huffman tables, and a baseline sequential (SOF0) frame.
//!
//! Nothing here reads a JPEG — the decoder lives with the media importers.

// ------------------------------------------------------------- the standard

/// Zig-zag scan order: zigzag index -> natural (row-major) index.
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27,
    20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58,
    59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

const Q_LUMA: [u8; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56,
    14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113,
    92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];

const Q_CHROMA: [u8; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99,
    47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];

/// (code length counts, symbols) — Annex K.3.
const DC_LUMA_BITS: [u8; 16] = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
const DC_LUMA_VALS: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
const DC_CHROMA_BITS: [u8; 16] = [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0];
const DC_CHROMA_VALS: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

const AC_LUMA_BITS: [u8; 16] = [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 125];
const AC_LUMA_VALS: [u8; 162] = [
    0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07,
    0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xA1, 0x08, 0x23, 0x42, 0xB1, 0xC1, 0x15, 0x52, 0xD1, 0xF0,
    0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0A, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x25, 0x26, 0x27, 0x28,
    0x29, 0x2A, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49,
    0x4A, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69,
    0x6A, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89,
    0x8A, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7,
    0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4, 0xC5,
    0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xE1, 0xE2,
    0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF1, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8,
    0xF9, 0xFA,
];

const AC_CHROMA_BITS: [u8; 16] = [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 119];
const AC_CHROMA_VALS: [u8; 162] = [
    0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71,
    0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xA1, 0xB1, 0xC1, 0x09, 0x23, 0x33, 0x52, 0xF0,
    0x15, 0x62, 0x72, 0xD1, 0x0A, 0x16, 0x24, 0x34, 0xE1, 0x25, 0xF1, 0x17, 0x18, 0x19, 0x1A, 0x26,
    0x27, 0x28, 0x29, 0x2A, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48,
    0x49, 0x4A, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68,
    0x69, 0x6A, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87,
    0x88, 0x89, 0x8A, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5,
    0xA6, 0xA7, 0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xC2, 0xC3,
    0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA,
    0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8,
    0xF9, 0xFA,
];

/// Canonical Huffman codes: `[code, length]` per symbol value.
fn build_table(bits: &[u8; 16], vals: &[u8]) -> [(u16, u8); 256] {
    let mut table = [(0u16, 0u8); 256];
    let mut code = 0u16;
    let mut k = 0usize;
    for len in 1..=16u8 {
        for _ in 0..bits[(len - 1) as usize] {
            if k >= vals.len() {
                break;
            }
            table[vals[k] as usize] = (code, len);
            code += 1;
            k += 1;
        }
        code <<= 1;
    }
    table
}

// ------------------------------------------------------------------ DCT

/// The 8×8 DCT-II basis, `c[u][x] = C(u)/2 · cos((2x+1)uπ/16)`.
fn basis() -> [[f32; 8]; 8] {
    let mut m = [[0f32; 8]; 8];
    for u in 0..8 {
        let cu = if u == 0 { 1.0 / 2f32.sqrt() } else { 1.0 };
        for x in 0..8 {
            let ang = ((2 * x + 1) as f32) * (u as f32) * std::f32::consts::PI / 16.0;
            m[u][x] = 0.5 * cu * ang.cos();
        }
    }
    m
}

fn fdct(block: &mut [f32; 64], out: &mut [f32; 64], b: &[[f32; 8]; 8]) {
    // rows then columns: two 8×8 matrix multiplies instead of one 8⁴ transform
    let mut tmp = [0f32; 64];
    for y in 0..8 {
        for u in 0..8 {
            let mut s = 0.0;
            for x in 0..8 {
                s += b[u][x] * block[y * 8 + x];
            }
            tmp[y * 8 + u] = s;
        }
    }
    for u in 0..8 {
        for v in 0..8 {
            let mut s = 0.0;
            for y in 0..8 {
                s += b[v][y] * tmp[y * 8 + u];
            }
            out[v * 8 + u] = s;
        }
    }
}

// ------------------------------------------------------------- bit writer

struct BitWriter {
    out: Vec<u8>,
    acc: u32,
    bits: u8,
}

impl BitWriter {
    fn new(cap: usize) -> BitWriter {
        BitWriter { out: Vec::with_capacity(cap), acc: 0, bits: 0 }
    }

    fn write(&mut self, code: u16, len: u8) {
        self.acc = (self.acc << len) | code as u32;
        self.bits += len;
        while self.bits >= 8 {
            let byte = (self.acc >> (self.bits - 8)) as u8;
            self.out.push(byte);
            if byte == 0xFF {
                self.out.push(0x00);
            }
            self.bits -= 8;
        }
        if self.bits == 0 {
            self.acc = 0;
        } else {
            self.acc &= (1 << self.bits) - 1;
        }
    }

    fn flush(&mut self) {
        if self.bits > 0 {
            self.write(0x7F, 8 - self.bits);
            self.bits = 0;
        }
    }
}

// ------------------------------------------------------------------ encoder

pub struct Encoder {
    q_luma: [u16; 64],
    q_chroma: [u16; 64],
    dc_luma: [(u16, u8); 256],
    ac_luma: [(u16, u8); 256],
    dc_chroma: [(u16, u8); 256],
    ac_chroma: [(u16, u8); 256],
    basis: [[f32; 8]; 8],
    /// Sampling factors (h, v) and quant table id per component: Y 2×2, C 1×1.
    pub quality: f32,
}

fn scale_table(base: &[u8; 64], quality: f32) -> [u16; 64] {
    let q = quality.clamp(1.0, 100.0);
    let scale = if q < 50.0 { 5000.0 / q } else { 200.0 - 2.0 * q };
    let mut out = [1u16; 64];
    for i in 0..64 {
        // the tables in the spec are stored in zig-zag order already
        let natural = ZIGZAG[i];
        let v = ((base[natural] as f32 * scale) + 50.0) / 100.0;
        out[i] = v.clamp(1.0, 255.0) as u16;
    }
    out
}

impl Encoder {
    pub fn new(quality: f32) -> Encoder {
        // sanity: the standard tables must agree with their symbol counts
        debug_assert_eq!(DC_LUMA_BITS.iter().map(|&b| b as usize).sum::<usize>(), DC_LUMA_VALS.len());
        debug_assert_eq!(AC_LUMA_BITS.iter().map(|&b| b as usize).sum::<usize>(), AC_LUMA_VALS.len());
        debug_assert_eq!(AC_CHROMA_BITS.iter().map(|&b| b as usize).sum::<usize>(), AC_CHROMA_VALS.len());
        Encoder {
            q_luma: scale_table(&Q_LUMA, quality),
            q_chroma: scale_table(&Q_CHROMA, quality),
            dc_luma: build_table(&DC_LUMA_BITS, &DC_LUMA_VALS),
            ac_luma: build_table(&AC_LUMA_BITS, &AC_LUMA_VALS),
            dc_chroma: build_table(&DC_CHROMA_BITS, &DC_CHROMA_VALS),
            ac_chroma: build_table(&AC_CHROMA_BITS, &AC_CHROMA_VALS),
            basis: basis(),
            quality,
        }
    }

    /// Encodes an RGBA8 image as a baseline JPEG.
    pub fn encode(&self, w: usize, h: usize, rgba: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(w * h / 8 + 1024);
        // ---- headers
        out.extend_from_slice(&[0xFF, 0xD8]); // SOI
        self.write_app0(&mut out);
        self.write_dqt(&mut out);
        self.write_sof0(&mut out, w, h);
        self.write_dht(&mut out);
        self.write_sos(&mut out);
        // ---- entropy coded data
        let mut bw = BitWriter::new(w * h / 4 + 1024);
        self.encode_scan(w, h, rgba, &mut bw);
        bw.flush();
        out.extend_from_slice(&bw.out);
        out.extend_from_slice(&[0xFF, 0xD9]); // EOI
        out
    }

    fn write_app0(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&[0xFF, 0xE0]);
        push_u16(out, 16);
        out.extend_from_slice(b"JFIF\0");
        out.extend_from_slice(&[1, 1, 0]); // version 1.1, no density units
        push_u16(out, 1); // x density
        push_u16(out, 1); // y density
        out.extend_from_slice(&[0, 0]); // no thumbnail
    }

    fn write_dqt(&self, out: &mut Vec<u8>) {
        for (id, table) in [(0u8, &self.q_luma), (1u8, &self.q_chroma)] {
            out.extend_from_slice(&[0xFF, 0xDB]);
            push_u16(out, 67);
            out.push(id); // 8-bit precision, table id
            for i in 0..64 {
                out.push(table[i].clamp(1, 255) as u8);
            }
        }
    }

    fn write_sof0(&self, out: &mut Vec<u8>, w: usize, h: usize) {
        out.extend_from_slice(&[0xFF, 0xC0]);
        push_u16(out, 8 + 3 * 3);
        out.push(8); // precision
        push_u16(out, h as u16);
        push_u16(out, w as u16);
        out.push(3); // components
        // Y: id 1, 2×2 sampling, quant table 0
        out.extend_from_slice(&[1, 0x22, 0]);
        // Cb: id 2, 1×1, table 1
        out.extend_from_slice(&[2, 0x11, 1]);
        // Cr: id 3, 1×1, table 1
        out.extend_from_slice(&[3, 0x11, 1]);
    }

    fn write_dht(&self, out: &mut Vec<u8>) {
        for (class, id, bits, vals) in [
            (0u8, 0u8, &DC_LUMA_BITS, &DC_LUMA_VALS[..]),
            (1u8, 0u8, &AC_LUMA_BITS, &AC_LUMA_VALS[..]),
            (0u8, 1u8, &DC_CHROMA_BITS, &DC_CHROMA_VALS[..]),
            (1u8, 1u8, &AC_CHROMA_BITS, &AC_CHROMA_VALS[..]),
        ] {
            out.extend_from_slice(&[0xFF, 0xC4]);
            push_u16(out, 19 + vals.len() as u16);
            out.push((class << 4) | id);
            out.extend_from_slice(bits);
            out.extend_from_slice(vals);
        }
    }

    fn write_sos(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&[0xFF, 0xDA]);
        push_u16(out, 6 + 2 * 3);
        out.push(3);
        out.extend_from_slice(&[1, 0x00]); // Y, DC/AC table 0
        out.extend_from_slice(&[2, 0x11]); // Cb
        out.extend_from_slice(&[3, 0x11]); // Cr
        out.extend_from_slice(&[0, 63, 0]); // full spectral selection, no approximation
    }

    fn encode_scan(&self, w: usize, h: usize, rgba: &[u8], bw: &mut BitWriter) {
        let mcu_w = 16usize;
        let mcu_h = 16usize;
        let mcus_x = (w + mcu_w - 1) / mcu_w;
        let mcus_y = (h + mcu_h - 1) / mcu_h;
        let mut pred = [0i32; 3];
        let mut block = [0f32; 64];
        let mut freq = [0f32; 64];
        let mut quant = [0i32; 64];

        let mut ybuf = [0f32; 64];
        let mut cbbuf = [0f32; 64];
        let mut crbuf = [0f32; 64];

        for my in 0..mcus_y {
            for mx in 0..mcus_x {
                // gather the 16×16 macroblock, sampling chroma 2:1
                for by in 0..2 {
                    for bx in 0..2 {
                        for y in 0..8 {
                            for x in 0..8 {
                                let px = (mx * 16 + bx * 8 + x).min(w - 1);
                                let py = (my * 16 + by * 8 + y).min(h - 1);
                                let i = (py * w + px) * 4;
                                let (r, g, b) = (rgba[i] as f32, rgba[i + 1] as f32, rgba[i + 2] as f32);
                                // JPEG YCbCr, JFIF range
                                let yy = 0.299 * r + 0.587 * g + 0.114 * b;
                                ybuf[y * 8 + x] = yy - 128.0;
                            }
                        }
                        self.block(&ybuf, &mut block, &mut freq, &mut quant, &self.q_luma, 0, &mut pred[0], &self.dc_luma, &self.ac_luma, bw);
                    }
                }
                // one 8×8 chroma block per MCU (2×2 average)
                for c in 0..2 {
                    for y in 0..8 {
                        for x in 0..8 {
                            let mut acc = [0f32; 3];
                            for sy in 0..2 {
                                for sx in 0..2 {
                                    let px = (mx * 16 + x * 2 + sx).min(w - 1);
                                    let py = (my * 16 + y * 2 + sy).min(h - 1);
                                    let i = (py * w + px) * 4;
                                    let (r, g, b) = (rgba[i] as f32, rgba[i + 1] as f32, rgba[i + 2] as f32);
                                    let (cb, cr) = (
                                        -0.168736 * r - 0.331264 * g + 0.5 * b,
                                        0.5 * r - 0.418688 * g - 0.081312 * b,
                                    );
                                    acc[0] += cb;
                                    acc[1] += cr;
                                    let _ = acc[2];
                                }
                            }
                            let v = if c == 0 { acc[0] / 4.0 } else { acc[1] / 4.0 };
                            if c == 0 {
                                cbbuf[y * 8 + x] = v;
                            } else {
                                crbuf[y * 8 + x] = v;
                            }
                        }
                    }
                    let (buf, dc_t, ac_t, slot) = if c == 0 {
                        (&cbbuf, &self.dc_chroma, &self.ac_chroma, 1)
                    } else {
                        (&crbuf, &self.dc_chroma, &self.ac_chroma, 2)
                    };
                    self.block(buf, &mut block, &mut freq, &mut quant, &self.q_chroma, slot, &mut pred[slot], dc_t, ac_t, bw);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn block(
        &self,
        samples: &[f32; 64],
        block: &mut [f32; 64],
        freq: &mut [f32; 64],
        quant: &mut [i32; 64],
        table: &[u16; 64],
        slot: usize,
        pred: &mut i32,
        dc_table: &[(u16, u8); 256],
        ac_table: &[(u16, u8); 256],
        bw: &mut BitWriter,
    ) {
        *block = *samples;
        fdct(block, freq, &self.basis);
        for i in 0..64 {
            let q = table[i] as f32;
            quant[i] = (freq[ZIGZAG[i]] / q).round() as i32;
        }
        // DC: difference against the previous block of the same component
        let diff = quant[0] - *pred;
        *pred = quant[0];
        let cat = magnitude(diff);
        let (code, len) = dc_table[cat as usize];
        bw.write(code, len);
        if cat > 0 {
            write_value(bw, diff, cat);
        }
        // AC: run-length of zeros, ZRL, EOB
        let mut run = 0usize;
        for i in 1..64 {
            let v = quant[i];
            if v == 0 {
                run += 1;
                continue;
            }
            while run > 15 {
                let (c, l) = ac_table[0xF0];
                bw.write(c, l);
                run -= 16;
            }
            let size = magnitude(v);
            let sym = ((run as u8) << 4) | size as u8;
            let (c, l) = ac_table[sym as usize];
            bw.write(c, l);
            write_value(bw, v, size);
            run = 0;
        }
        if run > 0 {
            let (c, l) = ac_table[0x00];
            bw.write(c, l);
        }
        let _ = slot;
    }
}

fn magnitude(v: i32) -> u32 {
    let a = v.unsigned_abs();
    (32 - a.leading_zeros()).min(11)
}

fn write_value(bw: &mut BitWriter, v: i32, size: u32) {
    let mut val = v;
    if val < 0 {
        val += (1 << size) - 1;
    }
    bw.write((val & ((1 << size) - 1)) as u16, size as u8);
}

fn push_u16(out: &mut Vec<u8>, v: u16) {
    out.push((v >> 8) as u8);
    out.push((v & 0xFF) as u8);
}

/// Convenience: encode RGBA to JPEG bytes.
pub fn encode_rgba(w: usize, h: usize, rgba: &[u8], quality: f32) -> Vec<u8> {
    Encoder::new(quality).encode(w, h, rgba)
}
