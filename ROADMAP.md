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
| Scopes (waveform, parade, vectorscope, histogram) | works |
| Loudness (BS.1770 momentary/short-term/integrated, peak) | works |
| Autosave + launch-time recovery dialog | works |
| Titles and captions (styled text, caption track, auto-caption) | works |
| Audio (gain, pan, fades, EQ, ducking, synthesized demo score) | works, no device output |
| Export (MJPEG AVI + PNG sequence + WAV) | works |
| Codecs (PNG, WAV, JPEG encode+decode, AVI mux+demux) | written here, tested |
| Native window (X11) | works |
| Browser preview (WebSocket) | works |
| Command registry, CLI, control channel | works |
| H.264 / HEVC / ProRes, MP4 / MOV | **absent** |
| GPU compositing | **absent** |
| Audio output device, monitoring | **absent** (mixdown only) |
| Video import (MJPEG AVI, indexed, frame-cached) | works |
| Interchange | CMX 3600 EDL, FCP7 XML, OpenTimelineIO and SubRip in/out work; FCPXML, AAF **absent** |

## What is next, in order

1. **Import other video.** The AVI reader only speaks MJPEG: a real editor
   needs an H.264 decoder before it can open what a phone shoots.
2. **Real delivery codecs.** MJPEG in AVI plays everywhere but is large. The
   next step is a container with H.264 inside it, which means writing an H.264
   encoder from the specification — the largest single piece of work left.
2. **Audio out.** A minimal ALSA/CoreAudio/WASAPI output behind a trait, with
   the sound card as the playback clock, so scrubbing has sound.
3. **More interchange.** AAF next, which is the one remaining format a broadcast
   post house will ask for; `io/otio.rs` shows how a nested document is walked.
4. **More scope choices.** Two scopes fit at once now; a per-scope gain/zoom and
   an RGB-parade-with-levels would finish the colourist's kit.
5. **Meters while playing.** The loudness numbers are correct; they should
   scroll as a history rather than show one window at the playhead.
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
