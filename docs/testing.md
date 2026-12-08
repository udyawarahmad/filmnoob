# Testing

Everything that can be checked without a display is checked without a display.
`filmnoob --selftest` is the gate; the Python probes in `tools/` are the second
opinion for the codecs.

## The self test

```sh
cargo build --release
./target/release/filmnoob --selftest
```

```
  ok   split creates a second clip
  ok   split halves the clip
  ok   undo restores the clip count
  ok   redo re-applies the split
  ok   keyframe is stored on the clip
  ok   undo after a keyframe keeps project valid
  ok   clicks select the clip under the cursor, track by track
  ok   project serialises and parses back
  ok   export writes PNG frames
  ok   exported frame decodes as an image
  ok   timecode labels frames (00:03:06 · 01:00;02 · Some(5.5))
  ok   EDL round-trips (19 events)
  ok   K-weighted loudness (-20.7 LUFS for a −20 dBFS sine)
  ok   command registry runs and rejects (81 commands)
  ok   JPEG encoder writes SOI/SOF0/DHT/EOI
  .. avi 64x48 @30 fps, 8 frames, audio true, 16 chunks
  ok   AVI muxer writes a well-formed file (61342 bytes)

23 passed, 0 failed
```

What each one is actually guarding:

| Check | Proves |
| --- | --- |
| split / halves / counts | the edit splits one clip into two with the durations adding up |
| undo / redo | history restores the *data*, not just the pixels |
| keyframe | keying a property does not corrupt the clip and survives undo |
| track-by-track sweep | synthetic mouse events at 60 pixel steps select the clip under the cursor, never jumping backwards to the wrong track |
| serialise / parse | the project JSON round-trips (the file a user saves is the file they load) |
| export frames | the exporter writes real PNGs at the chosen size |
| frame decodes | the written PNG is readable by our own decoder |
| timecode | frame-accurate SMPTE labels, including 29.97 drop-frame and parsing back |
| EDL | export → import → export produces the same edit list |
| loudness | a −20 dBFS 1 kHz stereo sine reads −20.0 LUFS, i.e. the K-weighting is right |
| FCP7 XML | export → import → export compares equal, so track order and edit points survive |
| JPEG decode | an image encoded at quality 92 decodes back to the source colours (±6/255) |
| AVI decode | the eight MJPEG frames the muxer just wrote read back through the JPEG decoder |
| video render | a clip pointed at an AVI renders different pixels at two times |
| OTIO | the timeline exports, imports and re-exports to the same JSON |
| SRT subtitles | the caption track exports, imports and re-exports to the same document |
| autosave | the autosave slot round-trips the document (clip count and name survive) |
| command registry | a good command runs, an unknown one and a disabled one are refused |
| JPEG | SOI, SOF0, four DHT segments, EOI present and the stream is non-trivial |
| AVI | header, streams, frame count and chunk chain read back through `io::avi::inspect` |

## Second opinions for the codecs

The Rust self test only proves the encoders agree with the decoders in the same
crate. Two stdlib-only Python programs exist to disagree:

```sh
# decode our Motion JPEG with an independent baseline JPEG decoder
python3 tools/jpeg_probe.py frame.jpg frame.png

# walk the AVI: RIFF sizes, hdrl streams, movi chunks, idx1 offsets
python3 tools/avi_probe.py out.avi /tmp/frames
```

`jpeg_probe.py` is a full baseline decoder (DQT/DHT/SOF0/SOS, canonical Huffman,
IDCT, 4:2:0 upsampling) written from ITU-T T.81, so a frame it can read is a
standard JPEG, not merely something our own code happens to like.
`avi_probe.py` checks every index entry against the chunk that is really at the
offset it claims, which is what a demuxer does when you seek.

## Visual checks

```sh
./target/release/filmnoob --shot default.png 1600x950
./target/release/filmnoob --shot export.png 1600x950 export
./target/release/filmnoob --render frame.png --at 3.2 --size 1920x1080
```

The `docs/images/*.png` screenshots in this repository are produced this way, so
the documentation cannot drift from the build.

## Driving the app in a test

```sh
./target/release/filmnoob --exec 'playhead.seek at=4' --exec 'timeline.selectAt' \
    --exec 'clip.set prop=opacity value=55' --exec 'clip.get' --inspect
```

`--exec` runs against a headless engine built from the demo project, applies
each command in order, prints what happened and exits non-zero if any command
failed — usable directly as a smoke test in CI.

## Not covered yet

* Colour accuracy (no reference images are checked in).
* AVI playback in a real demuxer in CI (no ffmpeg is available in this
  environment; the probe stands in for it).
* Rendering performance on very large sequences.
