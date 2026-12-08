# Roadmap

FilmNoob is a young editor. This file is the honest version: what works, what
is rough, and what is deliberately missing.

_Last reviewed 2026-12-08._

## Where it stands

| Area | State |
| --- | --- |
| Editing (trim, split, ripple, move, snapping, markers, undo/redo) | works |
| Timeline UI (six track types, waveforms, thumbnails, track options) | works |
| Inspector (video / text / audio variants, keyframes, typed fields) | works |
| Program monitor (transform handles, quality, safe margins, dual preview) | works |
| Colour (looks, HSL-ish controls, before/after) | works |
| Titles and captions (styled text, caption track, auto-caption) | works |
| Audio (gain, pan, fades, EQ, ducking, synthesized demo score) | works, no device output |
| Export (MJPEG AVI + PNG sequence + WAV) | works |
| Codecs (PNG, WAV, JPEG, AVI) | written here, tested |
| Native window (X11) | works |
| Browser preview (WebSocket) | works |
| Command registry, CLI, control channel | works |
| H.264 / HEVC / ProRes, MP4 / MOV | **absent** |
| GPU compositing | **absent** |
| Audio output device, monitoring | **absent** (mixdown only) |
| Interchange (EDL, FCPXML, OTIO) | **absent** |

## What is next, in order

1. **Real delivery codecs.** MJPEG in AVI plays everywhere but is large. The
   next step is a container with H.264 inside it, which means writing an H.264
   encoder from the specification — the largest single piece of work left.
2. **Audio out.** A minimal ALSA/CoreAudio/WASAPI output behind a trait, with
   the sound card as the playback clock, so scrubbing has sound.
3. **Interchange.** CMX 3600 EDL first (text, small, useful), then FCP7 XML.
4. **Scopes.** Waveform, vectorscope and histogram computed from the rendered
   frame, in the Colour workspace next to the monitor.
5. **Loudness.** ITU-R BS.1770 momentary/short-term/integrated readings from the
   mix, shown as meters during playback.
6. **Render cache.** Cache rendered segments by content hash so an edit only
   invalidates what it touches.
7. **Interoperability of the project file.** Schema version plus migrations, so
   projects written today open in a year.

## What will not change

* No dependencies in the shipped binary. Codecs and containers are written from
  their specifications.
* Every feature reachable without a window, through the command registry.
* The compositor stays the reference implementation; any GPU path would be a
  second implementation tested against it, never the only one.
