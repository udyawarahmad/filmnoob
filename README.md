<h1 align=center>FilmNoob Studio</h1>

<p align=center>
  <b>A non-linear video editor written from scratch in pure Rust.</b><br>
  No crates. No toolkit. No FFmpeg. The window, the widgets, the TrueType
  rasteriser, the PNG/JPEG codecs, the AVI muxer, the audio mixer and the
  WebSocket preview server are all in this repository.
</p>

<p align=center>
  <img alt="Pure Rust" src="https://img.shields.io/badge/pure-Rust-8b5cf6?style=flat-square&logo=rust&logoColor=white">
  <img alt="Zero dependencies" src="https://img.shields.io/badge/dependencies-none-6a3fd6?style=flat-square">
  <img alt="License Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-8b5cf6?style=flat-square">
  <img alt="Self test 23/23" src="https://img.shields.io/badge/selftest-23%2F23-35c48b?style=flat-square">
</p>

<p align=center>
  <a href="#edit">Edit</a> ·
  <a href="#colour">Colour</a> ·
  <a href="#scopes">Scopes</a> ·
  <a href="#audio">Audio</a> ·
  <a href="#titles-and-captions">Titles</a> ·
  <a href="#formats">Formats</a> ·
  <a href="#export">Export</a> ·
  <a href="#built-for-agents">Agents</a> ·
  <a href="#get-started">Get started</a> ·
  <a href="#documentation">Docs</a> ·
  <a href="#status">Status</a>
</p>

<p align=center>
  <img src="docs/images/hero.png" alt="FilmNoob Studio in the Default workspace: media browser on the left, the program monitor showing a Neon Drift title with the transform box, a context-sensitive inspector on the right, and a six-track timeline" width="100%">
</p>

<p align=center><sub><i>Neon Drift</i>, the built-in demo: nineteen clips across six tracks — captions, text, an overlay, video, two audio tracks — with keyframes, waveforms and a live inspector. Every pixel is composited by FilmNoob's own renderer.</sub></p>

FilmNoob is a professional-shaped editor: bins, a program monitor, a
context-sensitive inspector, a multi-track timeline with trim handles, snapping
and keyframes, eight workspaces, and an exporter that writes a real video file.
Underneath there is no framework to lean on: the software rasteriser, the
TrueType parser, the PNG codec, the baseline JPEG encoder *and* decoder, the AVI
muxer and reader, the WAV mixer and the X11 client are ordinary safe Rust
written against their public specifications.

And every action in the app — every menu item, slider and drag — is a **command**
with an id and typed parameters, so the CLI, the JSON control channel and an AI
agent drive the same engine a person does.

<br>

## Edit

<p align=center>
  <img src="docs/images/media.png" alt="The Media workspace: a wide browser with grid and list views, thumbnails with duration badges, and the timeline below" width="100%">
</p>

**The panels you already know.** Media browser on the left with ten categories,
grid and list views, search, filters, sorting, thumbnails with duration badges
and waveforms, import by path and drag-and-drop onto the timeline. Program
monitor in the middle with transport, SMPTE timecode and on-canvas transform
handles. Context-sensitive inspector on the right that rewrites itself for the
selection. Timeline across the bottom.

- **Trim, split, ripple, freeze, reverse, rotate, mirror, duplicate.** Trim
  handles on both clip edges, cross-track dragging, snapping with guide lines,
  ripple delete that closes the gap, and trim-to-playhead.
- **Six track types** — caption, text, overlay, video, two audio — with lock,
  hide/mute, volume, rename and a per-track options menu.
- **Keyframes** on position, scale, rotation, opacity, volume and every colour
  property, drawn as diamonds on the clip and interpolated smoothly.
- **Unlimited undo/redo** over the project model itself: undo restores the data,
  not a screenshot.
- **Autosave and crash recovery**: the working document is written to an
  autosave slot every twenty seconds while it has unsaved changes, and on the
  next launch a dialog offers to keep that work or reload the saved project.
- **Eight workspaces** (Default, Media, Editing, Vertical, Timeline, Colour,
  Audio, Dual Preview) with draggable splitters whose proportions are remembered
  per workspace in `~/.config/filmnoob/settings.json`.

### Importing video

<p align=center>
  <img src="docs/images/import-video.png" alt="An MJPEG AVI imported into the media bin and placed on the timeline, with its frame showing in the program monitor" width="100%">
</p>

An MJPEG AVI — including the ones this editor exports — imports as a clip you
can trim, move and grade like any other: the file is indexed rather than
decoded, so a long import costs a list of offsets, and the frame the monitor
needs is decoded on demand and cached. Sound comes with it as a WAV-grade
`AudioBuffer`. `H.264` and MP4 are not supported, because writing that decoder
is the same project as writing the encoder.

<br>

## Colour

- Exposure, brightness, contrast, saturation, temperature, tint, highlights,
  shadows, vibrance, sharpening, vignette, grain, blur and monochrome.
- The built-in looks are colour transforms written in code, and you can save
  your own grade as a project preset.
- Before/after comparison, per-property keyframing and section resets.
- Grading applies to the composited frame on export, so what the monitor shows
  is what the file contains.

## Scopes

<p align=center>
  <img src="docs/images/scopes.png" alt="The Colour workspace: the program monitor with the waveform scope beside it, and the colour adjustment controls in the inspector" width="100%">
</p>

A luma waveform, an RGB parade, a YUV vectorscope, an RGB histogram and a
loudness meter — all measured from the frame (or mix) the monitor is showing and
drawn beside it (`Alt+S`, or View ▸ Video Scopes; `cycle` walks through them,
`ui.scopes histogram` jumps straight there). Two scopes fit in the column at
once — `ui.scopes waveform second=vectorscope` — so a grade can be judged on
the waveform while the vectorscope keeps an eye on hue. The vectorscope's targets sit at the
real hue angles of the primaries, so a blue title track reads as a trace climbing
toward cyan-blue; the histogram reports how much of the frame is crushed or
clipped.

<p align=center>
  <img src="docs/images/histogram.png" alt="The RGB histogram scope beside the program monitor: three channel curves, a luma outline and a red clipping warning" width="100%">
</p>

## Audio

- Per-clip gain, pan, fades, pitch, denoise, five-band EQ, voice effects and
  ducking; per-track fader, mute and solo.
- The demo score, ambience and sound effects are **synthesised** by the engine —
  there is no sample library in the repository.
- `engine::mix_audio` produces the same mix for the WAV sidecar and the AVI's
  PCM track.
- No output device yet: monitoring is not implemented, mixdown is.

## Titles and captions

- A real TrueType engine: glyph outlines flattened, filled and rasterised per
  frame, with kerning and a cache, so titles stay sharp at any size.
- Title presets, font weight, size, tracking, line height, alignment,
  stroke, shadow and a background box — all live in the inspector.
- A caption track with caption styles and an auto-caption helper, keyed to the
  text layer system.

<br>

## Formats

No FFmpeg inside. Each entry below is implemented here, from its specification.

| | Read | Write | Notes |
|---|:---:|:---:|---|
| **PNG** | ✓ | ✓ | own LZ77 + fixed-Huffman deflate for writing, inflate for reading |
| **BMP** | ✓ | | import |
| **WAV** | ✓ | ✓ | PCM 16-bit, mixdown and demo synthesis |
| **JPEG** | | ✓ | baseline encoder: 4:2:0, standard tables, own FDCT and Huffman coder |
| **AVI** | ✓¹ | ✓ | RIFF muxer, interleaved MJPEG + PCM, idx1 index |
| **JSON** | ✓ | ✓ | project files, settings, control channel |
| TrueType | ✓ | | outlines, kerning, rasterisation |
| X11 | ✓ | | core protocol client, PutImage |
| WebSocket | ✓ | ✓ | SHA-1 + base64 handshake, RLE frames |

**Interchange.** Two formats, both written and parsed by hand:

- **CMX 3600 EDL** (`file.exportEDL` / `file.importEDL`) — source and record
  timecode, clip names, per-channel tracks, `* SPEED:` on retimed clips.
- **Final Cut Pro 7 XML** (`file.exportXML` / `file.importXML`) — an xmeml v4
  sequence with one `<track>` per timeline track, clip names, media URLs, in/out
  points and sequence resolution. A sequence imported replaces the timeline, so
  a round trip through another editor keeps the cut points exactly.
- **OpenTimelineIO** (`file.exportOTIO` / `file.importOTIO`) — `Timeline.1`
  with a `Stack` of `Track`s, gaps for the holes, `RationalTime` in frames, and
  track names kept as written.
- **SubRip subtitles** (`file.exportSRT` / `file.importSRT`) — the caption
  track as an `.srt` any player reads, and back again.

The EDL, XML, OTIO and SRT round trips are self-test checks: export, import into an
empty project, export again, and the two documents are compared line by line.

¹ the media bin imports still images and WAV; the AVI reader is used by the
self test (`io::avi::inspect`) and the `tools/avi_probe.py` oracle.

## Export

<p align=center>
  <img src="docs/images/export.png" alt="The export dialog: presets for YouTube, Shorts, Reels, TikTok and Square, AVI format, range, resolution, frame rate, bitrate and quality" width="90%">
</p>

- Presets for YouTube 1080p/4K, Shorts, Reels, TikTok, Square and Preview,
  plus any custom resolution and 24/25/30/50/60 fps.
- **Range**: the whole sequence, playhead to end, or custom.
- **AVI (Motion JPEG + PCM)** by default: one file, indexed and seekable, with
  the mixed audio interleaved. Quality maps onto the JPEG tables.
- **PNG sequence + WAV**, and **WAV only**, when another tool needs them.
- Runs in the background with progress, a frame counter and cancel; the window
  stays live while it renders.

```sh
./target/release/filmnoob --exec 'export.settings width=1280 height=720 from=3 to=6' \
    --exec 'export.start path=/tmp/render' --exec 'export.wait'
```

## Built for agents

Every user-facing action is a command with an id, typed parameters and an
enabled state. The UI, the CLI and the control channel all dispatch the same
table (81 commands today).

```console
$ filmnoob --commands
TIMELINE
  timeline.split           Split at playhead
  timeline.place           Place asset on a track — asset:int track:string [at=float]
  clip.set                 Set a clip property — [clip=int] prop:string value:float
$ filmnoob --exec 'playhead.seek at=4' --exec 'timeline.selectAt' --exec 'clip.set prop=opacity value=55'
```

```json
{"method":"engine.execute","params":{"command":"timeline.place",
  "params":{"asset":12,"track":"Video 1","at":4.5}}}
{"method":"ui.screenshot","params":{"path":"check.png","width":1600,"height":950}}
```

`--control 9886` serves that JSON channel next to the running editor, or on its
own with `--headless`. Rules for agents live in [AGENTS.md](AGENTS.md); the
protocol reference is [docs/control-protocol.md](docs/control-protocol.md).

<br>

## Get started

```sh
cargo build --release
./target/release/filmnoob                      # native window (X11 / XWayland / XQuartz)
./target/release/filmnoob --serve 8080         # the same editor in a browser
./target/release/filmnoob --shot out.png 1600x950 export
./target/release/filmnoob --selftest           # 23 checks, no display needed
```

There are no build dependencies beyond a stable Rust toolchain. If no display
is available the binary says so and points at `--serve` and `--shot`.

| Flag | What it does |
| --- | --- |
| `--serve [port]` | HTTP + WebSocket preview server (default 8080) |
| `--control [port]` | JSON-lines control channel (default 9886) |
| `--headless` | engine without a window, for control-channel use |
| `--commands [--json]` | list the command registry |
| `--exec '<cmd> k=v'` | run commands headlessly, repeatable |
| `--render out.png --at 3.2 --size 1920x1080` | render one project frame |
| `--export DIR` | export the sequence, then exit |
| `--inspect` | print the project as JSON |
| `--shot out.png [WxH] [scene]` | offscreen interface screenshot |
| `--selftest` | the regression suite |
| `--icons out.png` | the icon sheet |

Shortcuts: `Space` play, `S` split, `Del` delete, `Shift+Del` ripple delete,
`Ctrl+D` duplicate, `K` keyframe, `M` marker, `B` freeze, `R` rotate,
`F` fit, `N` snap, `Alt+S` scopes, `Alt+1…8` workspaces, `?` the sheet. The full
map is [docs/keyboard.md](docs/keyboard.md).

Screenshot scenes: `default`, `export`, `shortcuts`, `settings`, `layout1`…
`layout8`, `empty`.

<p align=center>
  <img src="docs/images/dual-preview.png" alt="Dual preview workspace: a source monitor next to the program monitor" width="100%">
</p>

<br>

## Documentation

| | |
| --- | --- |
| [docs/architecture.md](docs/architecture.md) | layers, design principles, the command system, render and export pipelines |
| [docs/control-protocol.md](docs/control-protocol.md) | the JSON-lines control channel, method by method |
| [docs/testing.md](docs/testing.md) | what `--selftest` proves, and the independent codec probes |
| [CONTRIBUTING.md](CONTRIBUTING.md) | build, house rules, adding a command |
| [AGENTS.md](AGENTS.md) | how an agent should drive the editor |
| [ROADMAP.md](ROADMAP.md) | what works, what is next, what is deliberately missing |
| [docs/keyboard.md](docs/keyboard.md) | the full shortcut map |

## Status

FilmNoob is young and honest about it.

- **Editing, colour, scopes, titles, audio mixing, loudness, EDL and FCP7
  interchange, video import, export and the command surface work today** and are
  covered by the self test.
- **The delivery format is Motion JPEG in AVI.** It plays everywhere and is
  written here from the specification, but it is not small. H.264 export is the
  next big piece of work, not a configuration change.
- **Import is MJPEG AVI only.** Your phone's H.264 does not open yet; that is
  an encoder-sized project of its own.
- **No audio output device** — mixdown and metering yes, monitoring no.
- **No GPU path, no AAF/OTIO, one document at a time.**
- **Speed is honest but modest:** a 1080p demo frame renders in roughly 0.15 s
  on one core — most of it the procedural generator, not the compositor, which
  has fast paths for untransformed and whole-pixel-offset layers. An export is
  therefore slower than real time.

The full list, with the reasoning, is in [ROADMAP.md](ROADMAP.md).

## Architecture

```text
 L4  front ends   main.rs · cli.rs · platform/{x11,web,control,headless}.rs
 L3  interface    ui/{topbar,browser,preview,inspector,timeline,overlays,export}.rs
 L2  engine       app.rs · commands.rs · engine.rs
 L1  model        model.rs · io/settings.rs
 L0  foundation   render/canvas.rs · font.rs · io/{png,jpeg,avi,wav,json}.rs · util.rs
```

Dependencies point downwards only, and nothing below the front ends knows that
a window exists. Rendering is immediate mode: draw, read input, dispatch an
action, mutate one project, push one undo snapshot.

<br>

## Credits and licence

Application code is Apache-2.0 (see [LICENSE](LICENSE)). The three embedded
fonts (`assets/fonts/DejaVuSans*.ttf`) are DejaVu fonts, used unmodified under
the Bitstream Vera Fonts Copyright and the DejaVu public-domain additions — see
<https://dejavu-fonts.github.io/License.html>. All demo artwork and audio is
generated procedurally by `src/engine.rs`, so no stock media is bundled.
