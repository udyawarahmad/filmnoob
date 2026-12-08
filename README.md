# FilmNoob Studio

A desktop video editor written from scratch in **pure Rust** — no crates, no
GUI toolkit, no image or font libraries. The window, the widgets, the TrueType
rasteriser, the PNG codec, the audio mixer and the export pipeline are all
implemented in this repository against `std` alone.

```
cargo run --release                 # open the native window (X11 / XWayland)
cargo run --release -- --serve 8080 # drive the same editor from a browser
cargo run --release -- --shot out.png 1600x950   # offscreen screenshot
cargo run --release -- --selftest   # editing / undo / export regression suite
```

![FilmNoob Studio, default workspace](docs/shot-default.png)

## What it is

The product is a real, immediate-mode desktop application: every panel edits
one shared project, every visible control changes that project, and undo/redo
restores the actual data (not pixels). It is a single 8-region workspace in the
spirit of professional NLEs — media discovery on the left, a program monitor in
the middle, a context-sensitive inspector on the right, and a multi-track
timeline across the bottom — with eight switchable workspaces on top.

### Media browser
* Categories: Media, Audio, Text, Captions, Effects, Transitions, Filters,
  Stickers, Templates — each with real, usable content (title presets, caption
  styles, effect stacks, transition presets, stickers).
* Grid and list views, search, type filters, sorting, thumbnails with duration
  badges and waveforms, selection details strip, "Add to timeline".
* Import PNG/BMP images and WAV audio from disk (a real decoder for both),
  drag-and-drop onto the timeline, context menus, and a `Scan` action that walks
  `~/Videos`, `~/Pictures` and `~/Music`.

### Program monitor
* Playback with transport (play/pause, frame step, jump to end), SMPTE
  timecode, aspect-ratio aware canvas with checkerboard surround.
* Direct on-canvas manipulation: move, scale, rotate, with a bounding box,
  corner/rotate handles and snapping.
* Quality selector (Full / Half / Quarter), safe margins and thirds, snapshot to
  PNG, fullscreen mode, and a dual-preview workspace with SOURCE + PROGRAM.

### Context-sensitive inspector
The panel rewrites itself for the selection:

| Selection | Sections |
| --- | --- |
| Video / image | Basic (timing, blend, opacity), Transform, Crop, Colour adjustment, Speed & time, Animation, Keyframes |
| Text / caption | Text content, Font & style, Stroke/shadow/box, Position & animation |
| Audio | Levels, Fades & timing, Cleanup & voice, Equaliser, Audio keyframes |
| Nothing | Project settings, looks, hints |

Every slider has a numeric field you can type into, a per-property keyframe
diamond, and section-level Reset / Reset-all. Fonts, colours, alignment,
tracking, line height, stroke, shadow and background are all live.

### Timeline
* Ruler with adaptive tick density, playhead scrubbing, markers.
* Video / text / caption / audio tracks with thumbnails, film-strip separators,
  waveforms, fades, keyframe diamonds and per-clip badges.
* Track headers with lock, hide/mute, volume, rename (double-click) and an
  options menu (add/move/delete track).
* Trim handles on both clip edges, drag to move between tracks, snapping with
  guide lines, ripple delete, split, duplicate, freeze frame, reverse, rotate,
  mirror, crop, zoom in/out and fit-to-project.
* Column-independent horizontal zoom/scroll and vertical track scrolling.

### Colour, keyframes and audio
* Exposure, brightness, contrast, saturation, temperature, tint, highlights,
  shadows, sharpening, vignette, plus HSL and curve-style controls, before/after
  toggle and look presets.
* A diamond keyframe system with smooth interpolation on position, scale,
  rotation, opacity, volume and every colour property.
* Audio: volume, pan, fades, pitch, speed, denoise, voice effects, 5-band EQ,
  track mixing and a synthesised demo soundtrack (no external audio files).

### Export
Presets for YouTube 1080p/4K, Shorts, Reels, TikTok, Square and a custom
preset, plus resolution/fps/bitrate/quality controls, estimated size, progress,
cancel and a saved preset list. Because the sandbox this was built in has no
video encoder, the exporter writes a **lossless PNG frame sequence + WAV +
`render.json` manifest** (documented below) — the frames are real renders of the
project, not placeholders.

![Export dialog](docs/shot-export.png)

## Workspaces

Eight layouts, each remembering its own panel proportions (persisted in
`~/.config/filmnoob/settings.json`):

1. **Default** — balanced editing
2. **Media** — wide browser, compact inspector
3. **Editing** — narrow browser, tall timeline
4. **Vertical** — 9:16 short-form canvas
5. **Timeline** — half the window is timeline
6. **Colour** — colour tools expanded
7. **Audio** — audio inspector, tall timeline
8. **Dual preview** — source monitor next to the program monitor

Switch with the workspace menu in the top bar or `Alt+1` … `Alt+8`. Splitters
between panels are draggable and remembered per workspace.

## Keyboard

| Key | Action | Key | Action |
| --- | --- | --- | --- |
| `Space` | Play / pause | `F` | Fit preview |
| `S` | Split at playhead | `+` / `-` | Timeline zoom |
| `Del` | Delete clip | `Shift+Del` | Ripple delete |
| `Ctrl+D` | Duplicate | `Ctrl+C/V` | Copy / paste |
| `Ctrl+Z` | Undo | `Ctrl+Shift+Z` | Redo |
| `Ctrl+K` | Add keyframe | `K` | Toggle keyframe |
| `M` | Add marker | `B` | Freeze frame |
| `R` | Rotate 90° | `N` | Toggle snapping |
| `Ctrl+A` | Select all | `Ctrl+I` | Import media |
| `Ctrl+S` | Save project | `Ctrl+E` | Export |
| `Home` / `End` | Start / end | `Shift+←/→` | Jump one second |
| `Alt+1…8` | Workspace | `?` | Shortcut sheet |

![Keyboard shortcuts](docs/shot-shortcuts.png)

## Building

Only a Rust toolchain is required (1.70+):

```sh
cargo build --release
./target/release/filmnoob
```

The native window talks the X11 core protocol directly, so it runs on any Xorg
desktop and on macOS through XQuartz. If no display is available the binary
tells you and offers the two headless options:

```sh
./target/release/filmnoob --serve 8080
# open http://localhost:8080 — the exact same editor, streamed over
# a hand-written WebSocket (SHA-1 + base64 handshake, RLE frames)
./target/release/filmnoob --shot shot.png 1920x1080 export
```

`--shot` scenes: `default`, `export`, `shortcuts`, `settings`, `layout1`…
`layout8`, `empty`. `--icons out.png` renders the icon sheet for review.

### Tests

`--selftest` exercises the parts that are easy to get quietly wrong:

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
10 passed, 0 failed
```

## Architecture

```
src/
  main.rs            entry point: native / --serve / --shot / --selftest
  platform/
    x11.rs           X11 core-protocol client (setup, PutImage, events, keymap)
    web.rs           single-threaded HTTP + WebSocket preview server
    headless.rs      offscreen screenshots, icon sheet, self test
  render/canvas.rs   software rasteriser: rects, gradients, strokes, text, blits
  font.rs            TrueType parser, glyph cache, quadratic flattening, kerning
  io/
    png.rs           PNG encode (LZ77 + fixed-Huffman deflate) and decode
    wav.rs           WAV reader/writer, PCM mixing
    json.rs          minimal JSON parser/writer (projects, settings)
    settings.rs      persisted preferences and per-workspace sizes
  model.rs           Project / Track / Clip / keyframes / filters / text / audio
  engine.rs          scene synthesis, filters, text layers, compositing,
                     thumbnails, audio synthesis and mixing
  ui/                theme, icons, widget set, top bar, browser, preview,
                     inspector, timeline, overlays, export dialog
  app.rs             application state, commands, undo/redo, persistence
```

Rendering is immediate mode: each frame starts from a fresh canvas, panels
return string commands (`"split"`, `"blend:3"`, …) to `App::dispatch`, which
mutates the single project and pushes undo snapshots. Text is drawn by an
embedded DejaVu TrueType engine, so labels stay crisp at every size without a
font cache on disk.

### Export format

```
<name>/frame_00000.png …   lossless RGBA frames at the chosen resolution
<name>/audio.wav           48 kHz stereo mix (optional)
<name>/render.json         width, height, fps, frame count, encoder
```

## Third-party assets

The three embedded fonts (`assets/fonts/DejaVuSans.ttf`,
`DejaVuSans-Bold.ttf`, `DejaVuSansMono.ttf`) are DejaVu fonts, whose
redistribution is permitted under the Bitstream Vera Fonts Copyright and the
DejaVu public-domain additions. See <https://dejavu-fonts.github.io/License.html>;
the fonts are used unmodified. All artwork in the demo project is generated
procedurally by `engine.rs`, so no stock footage or sample audio is bundled.

Application code is Apache-2.0 (see `LICENSE`).
