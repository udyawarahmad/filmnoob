# Architecture

> **Last reviewed:** 2026-12-08 · **Scope:** the whole binary · **Status:** accurate for the current tree

FilmNoob is a single dependency-free Rust crate. The engine is headless — every
feature is reachable without a window — and the native window, the browser
preview, the CLI and the control channel are four front ends over it.

## Design principles

1. **Engine first.** Every project-changing action is a command in
   `src/commands.rs`. The UI dispatches into the same registry the CLI and the
   control channel use, so an agent can do anything a person can.
2. **Everything has a name.** Each command has a stable id, a group, a label,
   documented typed parameters, an `enabled()` predicate that can explain a
   refusal, and a `run()` that returns a human sentence.
3. **Immediate mode.** Each frame starts from a cleared canvas. Panels draw and
   read input in one pass and return an action string (`"split"`,
   `"blend:3"`); `App::dispatch` applies it to the one project and pushes an
   undo snapshot.
4. **One document, many views.** The browser, monitor, inspector and timeline
   all edit `App::project`. There is no second copy of the truth.
5. **Written from the specification.** PNG, WAV, JSON, JPEG, AVI, the TrueType
   rasteriser, the X11 protocol and the WebSocket handshake are implemented
   here from their public specifications, with no third-party code.

## Layers

```text
 L4  front ends   src/main.rs · platform/x11.rs · platform/web.rs
                  cli.rs · platform/control.rs · platform/headless.rs
 L3  interface    src/ui/{mod,topbar,browser,preview,inspector,timeline,overlays,export}.rs
 L2  engine       src/app.rs (state, undo, export jobs) · src/commands.rs (registry)
                  src/engine.rs (compositor, filters, text, audio mix)
 L1  model        src/model.rs · src/io/settings.rs
 L0  foundation   src/render/canvas.rs · src/font.rs
                  src/io/{png,wav,json,jpeg,avi}.rs · src/util.rs
```

Dependencies only ever point downwards. `commands.rs` may touch the engine and
the model; the model never touches the UI; the codecs never touch the app.

| Module | Responsibility |
| --- | --- |
| `render/canvas.rs` | software rasteriser: rects, rounded rects, gradients, strokes, blits, scaled blits, alpha |
| `font.rs` | TrueType parser, glyph outline flattening, hint-free rasterisation, kerning, cache |
| `ui/` | the toolkit (buttons, sliders, dropdowns, tabs, chips, scroll areas), the four panels and `scopes.rs` |
| `engine.rs` | scene synthesis, clip filters, text layers, compositing, thumbnails, audio synthesis and mixing |
| `app.rs` | session state, undo/redo, selection, keyboard map, export job, persistence |
| `commands.rs` | the command registry and its JSON argument surface |
| `io/png.rs` | PNG write (own LZ77 + fixed Huffman deflate) and read (inflate) |
| `io/jpeg.rs` | baseline JPEG encoder: 4:2:0, standard tables, own FDCT and Huffman coder |
| `io/avi.rs` | AVI 1.0 muxer: RIFF header, interleaved MJPEG + PCM, idx1 index |
| `io/jpegdec.rs` | baseline JPEG decoder: Huffman, dequantise, IDCT, any sampling factors, grayscale |
| `io/edl.rs` | CMX 3600 edit lists, export and import |
| `io/fcp7.rs` | Final Cut Pro 7 xmeml v4 sequences, export and import |
| `io/otio.rs` | OpenTimelineIO timelines, export and import |
| `io/srt.rs` | SubRip subtitles from the caption track, and back |
| `io/wav.rs` | WAV read/write and PCM conversion |
| `io/json.rs` | JSON parse/print, pretty and compact |
| `platform/x11.rs` | X11 core-protocol client: window, events, PutImage blits |
| `platform/web.rs` | HTTP + hand-rolled WebSocket preview server, RLE frames |
| `platform/control.rs` | JSON-lines TCP control channel |
| `platform/headless.rs` | offscreen screenshots, icon sheet, self test |

## The command system

```rust
pub struct Command {
    pub id: &'static str,          // "timeline.split"
    pub group: &'static str,       // "timeline"
    pub label: &'static str,       // "Split at playhead"
    pub summary: &'static str,     // one line for the catalogue
    pub params: &'static [Param],  // name, kind, required, doc
    pub enabled: Option<fn(&App) -> Result<(), String>>,
    pub run: fn(&mut App, &Args) -> Result<String, String>,
}
```

`commands::execute(app, id, json)` checks `enabled()`, snapshots the project,
runs the command, and **rolls the project back if it failed** — a rejected
command can never leave a half-applied edit behind.

The same registry powers:

| Surface | How it reaches the registry |
| --- | --- |
| Native window / browser preview | panel action strings → `App::dispatch` → engine methods |
| CLI | `--exec 'id key=value'`, `--exec-json '{"command":…}'`, `--commands` |
| Control channel | `{"method":"engine.execute", …}` over TCP |
| Self test | direct `commands::execute_line` calls |

## Time

The model stores seconds as `f64` for editing convenience, and the exporter
converts to frames with a single `fps` value for the whole sequence. Timecode
formatting (`src/util.rs`) is SMPTE `HH:MM:SS:FF` at the sequence frame rate and
is the only place rounding is allowed to happen; edits never accumulate error
because they are recomputed from the clip start each frame rather than stepped.

## Rendering

```text
Project ──▶ for each visible track (bottom to top)
              for each clip under time t
                source pixels (generator / image / text layer)
                ─▶ crop ─▶ transform (scale, rotate, offset)
                ─▶ colour filters (exposure … vignette, grain)
                ─▶ blend mode over the accumulator
            ─▶ sequence size, premultiplied composite
```

`engine::render_frame` is pure: it takes the project, a time and a size and
returns an `Image`. The preview, the exporter, `--render` and the self test all
call it, so what you see is what you export.

Audio is synthesised the same way: `engine::mix_audio(project, rate, from, to)`
walks the audio tracks, applies gain, pan, fades, EQ and ducking, and returns
interleaved stereo `f32`.

## Export

```text
for each frame in [from, to)      ── engine::render_frame  → RGBA
                                  ── io::jpeg::encode      → JPEG bytes
                                  ── engine::mix_audio     → PCM block
                                  ── io::avi::video/audio  → chunks
finish() ── idx1 index + patched RIFF/avih/strh sizes
```

The job runs a couple of frames per UI tick (`App::tick_export`) so the window
stays live and Cancel works immediately. Two targets are supported:

| Format | Files | Notes |
| --- | --- | --- |
| AVI | `name.avi` + `name.json` | MJPEG video with PCM audio, indexed, seekable |
| PNG sequence | `name/frame_00000.png …` + `audio.wav` | lossless, for other tools |

Quality maps onto the JPEG quantisation tables; the manifest records the
project, size, rate, frame count, range, container and encoder.

## Platform money shots

* **X11** — the client speaks the core protocol directly: setup handshake,
  `CreateWindow`, `PutImage` with `ZPixmap`, `Expose`/`KeyPress`/`ButtonPress`
  decoding, and a keymap built from `GetKeyboardMapping`. No toolkit, no
  Xlib.
* **Browser** — `GET /` serves an HTML canvas; `GET /ws` upgrades with a
  hand-written SHA-1 + base64 `Sec-WebSocket-Accept`. Frames travel as
  `F | u16 width | u16 height | RLE runs`; input travels as JSON and is fed
  straight into the same `ui::Input` the native backend produces.
* **Control channel** — TCP, one JSON request per line, one reply per line.
  Requests are queued to the application thread, so a client can never mutate
  the project mid-frame.

## Deliberate limits

* No H.264/H.265 decoder: the media bin imports PNG, BMP and WAV; everything
  else in the demo is generated procedurally.
* No GPU path: the compositor is the CPU reference implementation and there is
  no second implementation to disagree with it.
* One document at a time; no project tabs.
* The exporter is not multi-threaded — it is a per-frame pipeline that yields to
  the UI between frames.
