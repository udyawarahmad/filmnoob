"""Independent AVI (RIFF) structural check and frame extraction.

    python3 tools/avi_probe.py out.avi [frames_dir]

Walks the RIFF tree, checks the hdrl streams, the movi chunk chain and the
idx1 offsets against the chunks that are really there, then writes the first
few JPEG frames so they can be decoded with tools/jpeg_probe.py.
"""
import struct, sys, os


def walk(data):
    assert data[0:4] == b"RIFF", "no RIFF"
    assert data[8:12] == b"AVI ", "not an AVI"
    riff = struct.unpack("<I", data[4:8])[0]
    assert riff + 8 == len(data), f"RIFF size {riff}+8 != file size {len(data)}"

    def chunks(start, end):
        out = []
        p = start
        while p + 8 <= end:
            tag = data[p:p + 4]
            size = struct.unpack("<I", data[p + 4:p + 8])[0]
            out.append((tag, size, p + 8))
            p += 8 + size + (size & 1)
        return out

    info = {"streams": [], "frames": [], "audio_bytes": 0, "idx": None, "movi": None}
    for tag, size, body in chunks(12, len(data)):
        if tag == b"LIST" and data[body:body + 4] == b"hdrl":
            for t2, s2, b2 in chunks(body + 4, body + size):
                if t2 == b"avih":
                    d = data[b2:b2 + s2]
                    info["frames_total"] = struct.unpack("<I", d[16:20])[0]
                    info["micro"] = struct.unpack("<I", d[0:4])[0]
                    info["width"], info["height"] = struct.unpack("<II", d[32:40])
                    info["streams_total"] = struct.unpack("<I", d[24:28])[0]
                    info["flags"] = struct.unpack("<I", d[12:16])[0]
                elif t2 == b"LIST" and data[b2:b2 + 4] == b"strl":
                    entry = {}
                    for t3, s3, b3 in chunks(b2 + 4, b2 + s2):
                        if t3 == b"strh":
                            d = data[b3:b3 + s3]
                            entry["type"] = d[0:4].decode()
                            entry["handler"] = d[4:8].decode(errors="replace")
                            entry["scale"], entry["rate"] = struct.unpack("<II", d[20:28])
                            entry["length"] = struct.unpack("<I", d[32:36])[0]
                        elif t3 == b"strf":
                            d = data[b3:b3 + s3]
                            if entry.get("type") == "vids":
                                entry["bitcount"] = struct.unpack("<H", d[14:16])[0]
                                entry["compression"] = d[16:20].decode(errors="replace")
                            else:
                                entry["format"] = struct.unpack("<H", d[0:2])[0]
                                entry["channels"] = struct.unpack("<H", d[2:4])[0]
                                entry["rate_hz"] = struct.unpack("<I", d[4:8])[0]
                                entry["bits"] = struct.unpack("<H", d[14:16])[0]
                    info["streams"].append(entry)
        elif tag == b"LIST" and data[body:body + 4] == b"movi":
            info["movi"] = body
            for t2, s2, b2 in chunks(body + 4, body + size):
                if t2 == b"00dc":
                    info["frames"].append((b2, s2))
                elif t2 == b"01wb":
                    info["audio_bytes"] += s2
        elif tag == b"idx1":
            info["idx"] = (body, size)
    return info


def main(path, out_dir=None):
    data = open(path, "rb").read()
    info = walk(data)
    print(f"file            {path}  {len(data)/1e6:.2f} MB")
    print(f"frames (avih)   {info['frames_total']}   chunks {len(info['frames'])}")
    print(f"video           {info['width']}x{info['height']}  {info['micro']} µs/frame")
    for s in info["streams"]:
        print(f"stream          {s}")
    print(f"audio bytes     {info['audio_bytes']}")
    idx_body, idx_size = info["idx"]
    entries = idx_size // 16
    print(f"index entries   {entries}")
    # index must agree with the chunks that are actually in movi
    # info["movi"] is the 'movi' FOURCC position itself
    movi_fourcc = info["movi"]
    ok = True
    for i in range(min(entries, 200)):
        p = idx_body + i * 16
        tag = data[p:p + 4]
        offset, size = struct.unpack("<II", data[p + 8:p + 16])
        actual = movi_fourcc + offset
        if tag == b"00dc":
            if data[actual:actual + 4] != tag or data[actual + 4:actual + 8] != struct.pack("<I", size):
                ok = False
                print("index mismatch at", i)
                break
    print("index           OK" if ok else "index           BROKEN")
    if out_dir:
        os.makedirs(out_dir, exist_ok=True)
        for i, (body, size) in enumerate(info["frames"][:3]):
            open(os.path.join(out_dir, f"frame_{i}.jpg"), "wb").write(data[body:body + size])
            print("wrote", os.path.join(out_dir, f"frame_{i}.jpg"), size, "bytes")
    return info


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else None)
