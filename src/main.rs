//! FilmNoob Studio — a desktop video editor written in pure Rust.
//!
//! Zero external crates: software rasteriser, TrueType text engine, X11
//! window backend, and a browser preview server are all implemented here.

// The widget toolkit and the data model intentionally expose a wider surface
// than any single screen uses (presets, serialisation helpers, drawing
// primitives), so unused-item warnings are not useful for this crate.
#![allow(dead_code)]

mod app;
mod engine;
mod font;
mod io;
mod model;
mod platform;
mod render;
mod ui;
mod util;

use app::App;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut mode = Mode::Native;
    let mut demo = true;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                print_help();
                return;
            }
            "--serve" => {
                let mut port = 8080u16;
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<u16>().ok()) {
                    port = v;
                    i += 1;
                }
                mode = Mode::Serve(port);
            }
            "--shot" => {
                let out = args.get(i + 1).cloned().unwrap_or_else(|| "shot.png".into());
                let mut w = 1600;
                let mut h = 950;
                let mut scene = String::new();
                if let Some(sz) = args.get(i + 2) {
                    if let Some((sw, sh)) = parse_size(sz) {
                        w = sw;
                        h = sh;
                        i += 1;
                    }
                }
                if let Some(s) = args.get(i + 2) {
                    if !s.starts_with('-') {
                        scene = s.clone();
                        i += 1;
                    }
                }
                mode = Mode::Shot { out, w, h, scene };
                i += 1;
            }
            "--selftest" => {
                let ok = platform::headless::selftest();
                std::process::exit(if ok { 0 } else { 1 });
            }
            "--icons" => {
                let out = args.get(i + 1).cloned().unwrap_or_else(|| "icons.png".into());
                platform::headless::icon_sheet(&out);
                return;
            }
            "--empty" => demo = false,
            _ => {}
        }
        i += 1;
    }

    match mode {
        Mode::Shot { out, w, h, scene } => platform::headless::screenshot(demo, &out, w, h, &scene),
        Mode::Serve(port) => {
            let app = App::new(demo);
            platform::web::serve(app, port);
        }
        Mode::Native => {
            let app = App::new(demo);
            if let Err(e) = platform::x11::run(app) {
                eprintln!("seam: {}", e);
                eprintln!("Native window could not be opened ({}).", e);
                eprintln!("Run with --serve 8080 to use the browser preview, or --shot out.png for an offscreen render.");
                std::process::exit(1);
            }
        }
    }
}

enum Mode {
    Native,
    Serve(u16),
    Shot { out: String, w: i32, h: i32, scene: String },
}

fn parse_size(s: &str) -> Option<(i32, i32)> {
    let (w, h) = s.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

fn print_help() {
    println!("FilmNoob Studio — pure Rust desktop video editor");
    println!();
    println!("USAGE:");
    println!("  filmnoob                  open the native editor window (X11)");
    println!("  filmnoob --serve [port]   serve the editor to a browser (default 8080)");
    println!("  filmnoob --shot out.png [WxH] [scene]");
    println!("                            render the interface offscreen to PNG");
    println!("  filmnoob --empty          start with an empty project");
    println!();
    println!("SCENES: default, export, shortcuts, settings, layout1..layout8");
}
