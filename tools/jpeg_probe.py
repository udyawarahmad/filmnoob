"""Baseline JPEG decoder (stdlib only), independent of FilmNoob's encoder.

    python3 tools/jpeg_probe.py frame.jpg frame.png

Written from ITU-T T.81 to be a second opinion: if this decoder reads a frame
the encoder wrote, the encoder produced a standard bitstream, not merely one
that happens to round-trip through its own code.
"""
import struct, sys, zlib, math


def parse(data):
    assert data[0:2] == b"\xff\xd8", "not a JPEG (no SOI)"
    qt = {}
    huff = {}
    frame = None
    i = 2
    while i < len(data):
        while i < len(data) and data[i] != 0xFF:
            i += 1
        while i < len(data) and data[i] == 0xFF:
            i += 1
        if i >= len(data):
            break
        marker = data[i]
        i += 1
        if marker in (0xD8, 0xD9):
            continue
        ln = struct.unpack(">H", data[i:i + 2])[0]
        seg = data[i + 2:i + ln]
        i += ln
        if marker == 0xDB:
            j = 0
            while j < len(seg):
                pq_tq = seg[j]
                precision, tid = pq_tq >> 4, pq_tq & 15
                j += 1
                n = 64 * (2 if precision else 1)
                tbl = []
                for k in range(64):
                    if precision:
                        tbl.append(struct.unpack(">H", seg[j + 2 * k:j + 2 * k + 2])[0])
                    else:
                        tbl.append(seg[j + k])
                j += n
                qt[tid] = tbl
        elif marker == 0xC4:
            j = 0
            while j < len(seg):
                tc_th = seg[j]
                tc, th = tc_th >> 4, tc_th & 15
                counts = list(seg[j + 1:j + 17])
                total = sum(counts)
                vals = list(seg[j + 17:j + 17 + total])
                j += 17 + total
                huff[(tc, th)] = (counts, vals)
        elif marker in (0xC0, 0xC1):
            prec = seg[0]
            h, w = struct.unpack(">HH", seg[1:5])
            nc = seg[5]
            comps = []
            for c in range(nc):
                cid, hv, tq = seg[6 + c * 3: 9 + c * 3]
                comps.append({"id": cid, "h": hv >> 4, "v": hv & 15, "tq": tq})
            frame = {"w": w, "h": h, "prec": prec, "comps": comps}
        elif marker == 0xDA:
            ns = seg[0]
            scan = []
            for c in range(ns):
                cs, tdta = seg[1 + c * 2], seg[2 + c * 2]
                scan.append({"id": cs, "td": tdta >> 4, "ta": tdta & 15})
            return qt, huff, frame, scan, data[i:]
    raise ValueError("no SOS")


class Bits:
    def __init__(self, data):
        self.data = data
        self.pos = 0
        self.acc = 0
        self.n = 0

    def bit(self):
        if self.n == 0:
            if self.pos >= len(self.data):
                return 0
            b = self.data[self.pos]
            self.pos += 1
            if b == 0xFF:
                nxt = self.data[self.pos] if self.pos < len(self.data) else 0
                if nxt == 0x00:
                    self.pos += 1
                else:
                    return 0
            self.acc = b
            self.n = 8
        self.n -= 1
        return (self.acc >> self.n) & 1

    def bits(self, k):
        v = 0
        for _ in range(k):
            v = (v << 1) | self.bit()
        return v


def huff_decode(bs, counts, vals):
    code = 0
    k = 0
    for length in range(1, 17):
        code = (code << 1) | bs.bit()
        for _ in range(counts[length - 1]):
            if vals[k] is not None and code == codes_at(counts, vals, k, length):
                return vals[k]
            k += 1
    raise ValueError("bad huffman code")


def codes_at(counts, vals, want_index, want_len):
    code = 0
    k = 0
    for length in range(1, 17):
        for _ in range(counts[length - 1]):
            if length == want_len and k == want_index:
                return code
            code += 1
            k += 1
        code <<= 1
    return -1


def build_lookup(counts, vals):
    table = {}
    code = 0
    k = 0
    for length in range(1, 17):
        for _ in range(counts[length - 1]):
            table[(length, code)] = vals[k]
            code += 1
            k += 1
        code <<= 1
    return table


def decode(bits, table):
    code = 0
    for length in range(1, 17):
        code = (code << 1) | bits.bit()
        if (length, code) in table:
            return table[(length, code)]
    raise ValueError("bad huffman code (table)")


def extend(v, t):
    return v - (1 << t) + 1 if t and v < (1 << (t - 1)) else v


# zigzag index -> natural index
ZIG = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27,
    20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58,
    59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
]

COS = [[math.cos((2 * x + 1) * u * math.pi / 16) for x in range(8)] for u in range(8)]


def idct(block):
    out = [0.0] * 64
    tmp = [0.0] * 64
    for v in range(8):
        for x in range(8):
            s = 0.0
            for u in range(8):
                cu = 1 / math.sqrt(2) if u == 0 else 1.0
                s += cu * block[v * 8 + u] * COS[u][x]
            tmp[v * 8 + x] = s * 0.5
    for x in range(8):
        for y in range(8):
            s = 0.0
            for v in range(8):
                cv = 1 / math.sqrt(2) if v == 0 else 1.0
                s += cv * tmp[v * 8 + x] * COS[v][y]
            out[y * 8 + x] = s * 0.5
    return out


def decode_image(data):
    qt, huff, frame, scan, entropy = parse(data)
    w, h = frame["w"], frame["h"]
    comps = frame["comps"]
    hmax = max(c["h"] for c in comps)
    vmax = max(c["v"] for c in comps)
    mcux = (w + 8 * hmax - 1) // (8 * hmax)
    mcuy = (h + 8 * vmax - 1) // (8 * vmax)
    for c in comps:
        c["pw"] = mcux * c["h"] * 8
        c["ph"] = mcuy * c["v"] * 8
        c["px"] = [0] * (c["pw"] * c["ph"])
    bits = Bits(entropy)
    tables = {(tc, th): build_lookup(*huff[(tc, th)]) for (tc, th) in huff}
    scan_tables = {s["id"]: (s["td"], s["ta"]) for s in scan}
    preds = {c["id"]: 0 for c in comps}
    for my in range(mcuy):
        for mx in range(mcux):
            for c in comps:
                td, ta = scan_tables[c["id"]]
                for by in range(c["v"]):
                    for bx in range(c["h"]):
                        block = [0] * 64
                        t = decode(bits, tables[(0, td)])
                        diff = extend(bits.bits(t), t)
                        preds[c["id"]] += diff
                        block[0] = preds[c["id"]] * qt[c["tq"]][0]
                        k = 1
                        while k < 64:
                            rs = decode(bits, tables[(1, ta)])
                            r, s = rs >> 4, rs & 15
                            if s == 0:
                                if r == 15:
                                    k += 16
                                    continue
                                break
                            k += r
                            if k > 63:
                                break
                            val = extend(bits.bits(s), s) * qt[c["tq"]][k]
                            block[ZIG[k]] = val
                            k += 1
                        pix = idct(block)
                        ox = (mx * c["h"] + bx) * 8
                        oy = (my * c["v"] + by) * 8
                        for yy in range(8):
                            row = (oy + yy) * c["pw"] + ox
                            for xx in range(8):
                                c["px"][row + xx] = pix[yy * 8 + xx] + 128
    rgb = bytearray(w * h * 3)
    for y in range(h):
        for x in range(w):
            vals = []
            for c in comps:
                sx = x * c["h"] // hmax
                sy = y * c["v"] // vmax
                vals.append(c["px"][sy * c["pw"] + sx])
            if len(vals) == 1:
                r = g = b = vals[0]
            else:
                Y, Cb, Cr = vals[0], vals[1] - 128, vals[2] - 128
                r = Y + 1.402 * Cr
                g = Y - 0.344136 * Cb - 0.714136 * Cr
                b = Y + 1.772 * Cb
            i = (y * w + x) * 3
            rgb[i] = max(0, min(255, int(r + 0.5)))
            rgb[i + 1] = max(0, min(255, int(g + 0.5)))
            rgb[i + 2] = max(0, min(255, int(b + 0.5)))
    return w, h, bytes(rgb)


def write_png(path, w, h, rgb):
    raw = bytearray()
    for y in range(h):
        raw.append(0)
        raw += rgb[y * w * 3:(y + 1) * w * 3]

    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)

    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n")
        f.write(chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)))
        f.write(chunk(b"IDAT", zlib.compress(bytes(raw), 6)))
        f.write(chunk(b"IEND", b""))


if __name__ == "__main__":
    src, dst = sys.argv[1], sys.argv[2]
    w, h, rgb = decode_image(open(src, "rb").read())
    write_png(dst, w, h, rgb)
    print("decoded", w, "x", h, "->", dst)
