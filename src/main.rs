//! FilmNoob Studio — a desktop video editor written in pure Rust.
//!
//! Zero external crates: software rasteriser, TrueType text engine, X11
//! window backend, JPEG encoder, AVI muxer and a browser preview server are
//! all implemented here.
//!
//! Front ends share one engine: the native window, the browser preview, the
//! CLI (`--exec`), the JSON-lines control channel (`--control`) and the self
//! test all dispatch the same command registry (`src/commands.rs`).

// The widget toolkit and the data model intentionally expose a wider surface
// than any single screen uses (presets, serialisation helpers, drawing
// primitives), so unused-item warnings are not useful for this crate.
#![allow(dead_code)]

mod app;
mod cli;
mod commands;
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
    let mut control_port: Option<u16> = None;
    let mut headless_control = false;
    let mut cli = cli::Cli::default();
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
            "--control" => {
                let port = args
                    .get(i + 1)
                    .and_then(|s| s.parse::<u16>().ok())
                    .unwrap_or(9886);
                if args.get(i + 1).and_then(|s| s.parse::<u16>().ok()).is_some() {
                    i += 1;
                }
                control_port = Some(port);
            }
            "--headless" => headless_control = true,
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
            "--commands" => cli.commands = true,
            "--json" => cli.json = true,
            "--exec" => {
                if let Some(v) = args.get(i + 1) {
                    cli.exec.push(v.clone());
                    i += 1;
                }
            }
            "--exec-json" => {
                if let Some(v) = args.get(i + 1) {
                    cli.exec_json.push(v.clone());
                    i += 1;
                }
            }
            "--render" => {
                cli.render = args.get(i + 1).cloned();
                i += 1;
            }
            "--at" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<f64>().ok()) {
                    cli.at = v;
                    i += 1;
                }
            }
            "--size" => {
                if let Some((w, h)) = args.get(i + 1).and_then(|s| parse_size(s)) {
                    cli.size = Some((w as usize, h as usize));
                    i += 1;
                }
            }
            "--export" => {
                cli.export = args.get(i + 1).cloned();
                i += 1;
            }
            "--export-wait" => cli.export_wait = true,
            "--inspect" => cli.inspect = true,
            "--save-project" => {
                cli.save = args.get(i + 1).cloned();
                i += 1;
            }
            "--load-project" => {
                cli.load = args.get(i + 1).cloned();
                i += 1;
            }
            "--empty" => {
                demo = false;
                cli.demo = false;
            }
            other => {
                eprintln!("warning: unknown option `{}` (try --help)", other);
            }
        }
        i += 1;
    }

    if cli.wants_terminal() {
        std::process::exit(cli.run());
    }

    if headless_control {
        run_headless_control(demo, control_port.unwrap_or(9886));
        return;
    }

    match mode {
        Mode::Shot { out, w, h, scene } => platform::headless::screenshot(demo, &out, w, h, &scene),
        Mode::Serve(port) => {
            let mut app = App::new(demo);
            attach_control(&mut app, control_port);
            platform::web::serve(app, port);
        }
        Mode::Native => {
            let mut app = App::new(demo);
            attach_control(&mut app, control_port);
            if let Err(e) = platform::x11::run(app) {
                eprintln!("seam: {}", e);
                eprintln!("Native window could not be opened ({}).", e);
                eprintln!("Run with --serve 8080 to use the browser preview, or --shot out.png for an offscreen render.");
                std::process::exit(1);
            }
        }
    }
}

fn attach_control(app: &mut App, port: Option<u16>) {
    if let Some(port) = port {
        match platform::control::spawn(port) {
            Ok(link) => {
                println!("{}", platform::control::banner(link.port));
                app.control = Some(link);
            }
            Err(e) => eprintln!("control channel unavailable: {}", e),
        }
    }
}

/// Runs the engine with no window: only the control channel is live.
fn run_headless_control(demo: bool, port: u16) {
    let mut app = App::new(demo);
    match platform::control::spawn(port) {
        Ok(link) => {
            println!("{}", platform::control::banner(link.port));
            app.control = Some(link);
        }
        Err(e) => {
            eprintln!("control channel unavailable: {}", e);
            std::process::exit(1);
        }
    }
    let mut last = std::time::Instant::now();
    while !app.exit {
        app.pump_control();
        // keep the engine warm without burning a core
        if last.elapsed().as_millis() > 4 {
            std::thread::sleep(std::time::Duration::from_millis(2));
            last = std::time::Instant::now();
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
    println!("  filmnoob                          open the native editor window (X11)");
    println!("  filmnoob --serve [port]           serve the editor to a browser (default 8080)");
    println!("  filmnoob --control [port]         JSON-lines control channel (default 9886)");
    println!("  filmnoob --headless --control P   engine only, no window");
    println!("  filmnoob --shot out.png [WxH] [scene]");
    println!("                                    render the interface offscreen to PNG");
    println!("  filmnoob --commands [--json]      list every engine command");
    println!("  filmnoob --exec '<cmd> key=value' run commands headlessly (repeatable)");
    println!("  filmnoob --exec-json '{{\"command\":\"…\",\"params\":{{…}}}}'");
    println!("  filmnoob --render out.png --at 3.2 --size 1920x1080");
    println!("                                    render one project frame");
    println!("  filmnoob --export DIR             export the sequence, then exit");
    println!("  filmnoob --inspect                print the project as JSON");
    println!("  filmnoob --selftest               run the regression suite");
    println!("  filmnoob --empty                  start with an empty project");
    println!();
    println!("SCENES: default, export, shortcuts, settings, layout1..layout8, empty");
}
