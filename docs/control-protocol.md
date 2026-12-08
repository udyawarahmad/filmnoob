# Control protocol

FilmNoob can be driven from outside: a line-oriented JSON channel over TCP, the
same registry the UI uses. This is how an agent cuts, grades and exports
without a mouse.

```sh
filmnoob --control 9886                  # next to the native window
filmnoob --serve 8080 --control 9886     # next to the browser preview
filmnoob --headless --control 9886       # engine only, no window at all
```

```text
$ nc localhost 9886
{"method":"engine.execute","params":{"command":"playhead.seek","params":{"at":5.5}}}
{"ok":true,"result":"5.500s"}
```

## Framing

One request per line, one reply per line, UTF-8, `\n` terminated. Requests and
replies are always single-line JSON. Several clients may connect at once; each
request is queued to the application thread and answered from there, so the
project is never touched while a frame is being drawn.

## Reply shape

```json
{"ok": true,  "result": <string | object | array>}
{"ok": false, "error": "no clip is selected"}
```

## Methods

### `engine.execute`

```json
{"method":"engine.execute",
 "params":{"command":"timeline.place",
           "params":{"asset":12,"track":"Video 1","at":4.5}}}
```

`command` is any id from `--commands` (`engine.list` returns the same table with
its parameter documentation).

### `engine.executeLine`

The CLI's one-line form, for quick scripts:

```json
{"method":"engine.executeLine","params":{"line":"clip.set prop=opacity value=60"}}
```

### `engine.list`

Returns the full catalogue: id, group, label, summary and typed parameters.

### `engine.summary` (alias `project.summary`)

```json
{"name":"Neon Drift — Trailer Cut","width":1920,"height":1080,"fps":30,
 "duration":32,"playhead":5.5,"playing":false,"selected":37,"clips":19,
 "assets":15,"markers":4,"undo_depth":2,"workspace":"Default",
 "tracks":[{"index":0,"name":"Captions","kind":"Caption","clips":5,"muted":false}],
 "selection":{"id":37,"name":"Neon Grid 02","start":8,"duration":8.0,
              "transform":{"x":0,"y":0,"scale":100,"rotation":0,"opacity":60},
              "filters":{...},"audio":{...},"keyframes":2}}
```

### `ui.screenshot`

```json
{"method":"ui.screenshot","params":{"path":"frame.png","width":1600,"height":950}}
```

Renders two offscreen frames of the real interface and writes a PNG, so an agent
can look at what it did. Width/height are clamped to 320–4096 × 240–4096.

### `app.quit`

Closes the application after the reply is sent.

## Command ids by group

| Group | ids |
| --- | --- |
| project | `project.autosave`, `project.recover` (`keep`/`discard`), `project.new`, `project.save`, `project.load`, `project.demo`, `project.setAspect`, `project.setFps`, `project.summary`, `file.exportEDL`, `file.importEDL`, `file.exportXML`, `file.importXML`, `file.exportSRT`, `file.importSRT`, `file.exportOTIO`, `file.importOTIO` |
| edit | `edit.copy`, `edit.paste` |
| view | `view.snap`, `view.safe`, `view.keyframes` |
| timeline | `timeline.renameTrack`, `timeline.split`, `.delete`, `.rippleDelete`, `.duplicate`, `.freeze`, `.trimStart`, `.trimEnd`, `.place`, `.move`, `.select`, `.selectAt`, `.addTrack`, `.removeTrack`, `.moveTrack`, `.setTrackFlag`, `.setTrackVolume`, `.clearGap` |
| playback | `playback.play`, `.pause`, `.toggle`, `playhead.seek`, `playhead.step`, `marker.add` |
| clip | `clip.effect` (visual effect by name, see `asset.effects`), `clip.set`, `clip.get`, `clip.setBlend`, `clip.rotate`, `clip.mirror`, `clip.reverse`, `clip.reset`, `keyframe.add`, `keyframe.remove` |
| colour | `colour.preset`, `colour.looks` |
| text | `text.add`, `text.set`, `text.style` |
| audio | `audio.mute`, `audio.mixdown`, `audio.loudness` |
| asset | `asset.list`, `asset.import`, `asset.scan`, `asset.applyEffect`, `media.probe` |
| export | `export.settings`, `export.start`, `export.cancel`, `export.wait` |
| ui | `ui.workspace`, `ui.scopes` (`waveform|parade|vectorscope|loudness|histogram|off`, plus `second=` for a stacked pair), `ui.zoom`, `ui.dialog`, `ui.screenshot` |
| history | `undo`, `redo` |
| app | `app.quit` |

`filmnoob --commands` prints them with their parameters; `--commands --json`
prints the machine-readable form. On the command line a bare word fills the
first parameter, so `filmnoob --exec 'ui.workspace Colour'` and
`--exec 'ui.workspace target=Colour'` are the same call.

## A worked session

```sh
filmnoob --headless --control 9886 &
sleep 0.5
cat <<'EOF' | nc localhost 9886
{"method":"engine.execute","params":{"command":"project.new"}}
{"method":"engine.execute","params":{"command":"timeline.addTrack","params":{"kind":"video"}}}
{"method":"engine.execute","params":{"command":"asset.list"}}
{"method":"engine.execute","params":{"command":"timeline.place","params":{"asset":9,"track":"Video 1","at":0}}}
{"method":"engine.execute","params":{"command":"clip.set","params":{"prop":"opacity","value":70}}}
{"method":"engine.execute","params":{"command":"keyframe.add","params":{"prop":"opacity"}}}
{"method":"ui.screenshot","params":{"path":"check.png"}}
EOF
```

## Testing a client quickly

```sh
python3 - <<'PY'
import socket, json
s = socket.create_connection(("127.0.0.1", 9886)); f = s.makefile("rw")
def call(o):
    f.write(json.dumps(o) + "\n"); f.flush(); return json.loads(f.readline())
print(call({"method": "engine.execute",
            "params": {"command": "playhead.seek", "params": {"at": 3.2}}}))
PY
```
