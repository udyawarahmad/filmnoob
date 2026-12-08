# Contributing

## Build and run

```sh
cargo build --release
./target/release/filmnoob                 # native window (X11)
./target/release/filmnoob --serve 8080    # browser preview
./target/release/filmnoob --selftest      # the gate
```

No crates are fetched: if a change needs a dependency, it needs a design
discussion instead.

## House rules

1. **No external crates.** Codecs, containers, the rasteriser, the text engine
   and the platform backends are written here, from public specifications.
2. **No `unsafe`.** The X11 and WebSocket clients are ordinary safe Rust.
3. **Commands are the API.** A new user-facing action is a `Command` in
   `src/commands.rs` with typed parameters and a summary — then a menu item or
   button that dispatches it. Do not add a second way in.
4. **Draw, then read input.** Panels follow `pub fn draw(app: &mut App, r: Rect)`:
   lay out, draw, then hit-test. Return actions as strings, never mutate the
   model directly from a widget.
5. **Every edit is undoable.** Mutating the project means `push_undo()` first,
   except inside a drag already wrapped in one.
6. **Tests grow with the risk.** A change to editing, the model or an encoder
   should add or extend a `--selftest` check.

## Adding a command

```rust
Command {
    id: "timeline.nudge",
    group: "timeline",
    label: "Nudge clip",
    summary: "Moves the selection by whole frames",
    params: &[p!("frames", Int, "signed frame count")],
    enabled: Some(need_selection),
    run: |app, a| {
        let n = a.int("frames")?;
        // … mutate, invalidate the preview, return a sentence
        Ok(format!("moved {} frames", n))
    },
},
```

Then `cargo build --release && ./target/release/filmnoob --commands | grep nudge`
and add a line to the table in `docs/control-protocol.md`.

## Style

* `cargo build --release` must stay warning-free.
* English in the interface, full sentences with `·` separators in status lines.
* Time in the UI is `HH:MM:SS:FF`; never print raw floats to a user.
* Comment *why*, not *what*: the code already says what.

## Sending a change

Describe the behaviour change, paste the `--selftest` result, and if it touches
the interface, attach a `--shot` PNG. Screenshots in `docs/images/` are
regenerated from the build, so the docs cannot lie.
