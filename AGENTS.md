# Rules for agents

This repository is built so a program can drive the editor as precisely as a
person. If you are an agent working here or using the app, these are the rules.

## Driving the running editor

```sh
./target/release/filmnoob --control 9886        # with the window
./target/release/filmnoob --headless --control 9886   # engine only
```

Then talk JSON lines:

```json
{"method":"engine.list"}
{"method":"engine.execute","params":{"command":"playhead.seek","params":{"at":4.0}}}
{"method":"engine.execute","params":{"command":"timeline.selectAt"}}
{"method":"engine.execute","params":{"command":"clip.set","params":{"prop":"scale","value":112}}}
{"method":"ui.screenshot","params":{"path":"check.png","width":1600,"height":950}}
```

Look at the screenshot after every few edits: numbers in a summary are not a
picture. The full reference is in [docs/control-protocol.md](docs/control-protocol.md).

## Driving it without a server

```sh
./target/release/filmnoob --exec 'clip.set prop=contrast value=18' --inspect
./target/release/filmnoob --export /tmp/render   # renders, then exits
```

## Rules

1. **Never invent command ids or parameter names.** `--commands` is the truth;
   an unknown id is an error, not a hint.
2. **Check `ok` in every reply.** A refused command is rolled back; continuing
   as if it worked produces a wrong project, not an error.
3. **Ask before destroying.** `project.new`, `timeline.delete`,
   `timeline.rippleDelete` and `timeline.removeTrack` change the document;
   confirm with a human unless you were told to make that edit.
4. **Prefer commands to pixels.** Clicking at coordinates is a last resort for
   testing the hit-testing; the command registry is the intended surface.
5. **Leave the workspace clean.** Temp renders belong in `/tmp`, not in the
   repository; `docs/images/` is regenerated, never hand-edited.
6. **If something is missing, say so.** A missing command is a feature request
   (see [ROADMAP.md](ROADMAP.md)), not a reason to fake output.
