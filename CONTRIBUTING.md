# Contributing

## Build and run

```sh
cargo build --release
./target/release/filmnoob                 # native window (X11)
./target/release/filmnoob --serve 8080    # browser preview
./target/release/filmnoob --selftest      # the gate
```

No crates are fetched: if a change needs a dependency, it needs a design
discussion instead. A stable Rust 1.88 or newer is all the build asks for, and
`cargo build --release --offline` therefore works.

### Getting a toolchain where rustup is blocked

If `static.rust-lang.org` and `apt` are unreachable but the npm registry is not,
the official binaries are republished there component by component. Three
packages, unpacked into one root, are a working `rustc`:

```sh
mkdir -p tc && cd tc
cat > package.json <<'JSON'
{ "dependencies": {
  "@rustbin/rustc-1.88.0-x86_64-unknown-linux-gnu": "^1.88.0",
  "@rustbin/cargo-1.88.0-x86_64-unknown-linux-gnu": "^0.89.0",
  "@rustbin/rust-std-1.88.0-x86_64-unknown-linux-gnu": "^1.88.0"
} }
JSON
npm install --no-audit --no-fund

# each package holds one slice of the distribution tree: bin/, lib/, share/
mkdir -p ../rustroot
cp -r node_modules/@rustbin/rustc-*/rustc/*                         ../rustroot/
cp -r node_modules/@rustbin/cargo-*/cargo/*                         ../rustroot/
cp -r node_modules/@rustbin/rust-std-*/rust-std-*/                  ../rustroot/

export PATH=$PWD/../rustroot/bin:$PATH
rustc -vV           # rustc 1.88.0 (6b00bc388 2025-06-23) · LLVM 20.1.5
cargo build --release --offline
```

`rust-std` brings `lib/rustlib/x86_64-unknown-linux-gnu`, which is the part
`rustc` cannot work without, and `cargo` brings `libexec`; copy all three or the
linker stage fails with a missing `std`. The tree is about 550 MB and lives
outside the repository, so keep it out of version control.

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
