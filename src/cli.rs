//! Headless command-line front end.
//!
//! The same command registry that the UI dispatches into is available from the
//! terminal, so the editor can be scripted, tested and driven by agents:
//!
//! ```text
//! filmnoob --commands
//! filmnoob --exec 'playhead.seek at=2.5' --exec 'timeline.split'
//! filmnoob --exec 'export.start' --export-wait
//! filmnoob --render out.png --at 3.2 --size 1920x1080
//! ```

use crate::app::App;
use crate::commands;
use crate::engine;
use crate::io::json::Json;
use crate::io::png;
use std::io::Write;
use std::path::Path;

pub struct Cli {
    pub commands: bool,
    pub json: bool,
    pub exec: Vec<String>,
    pub exec_json: Vec<String>,
    pub render: Option<String>,
    pub at: f64,
    pub size: Option<(usize, usize)>,
    pub export: Option<String>,
    pub export_wait: bool,
    pub inspect: bool,
    pub save: Option<String>,
    pub load: Option<String>,
    pub demo: bool,
}

impl Default for Cli {
    fn default() -> Self {
        Cli {
            commands: false,
            json: false,
            exec: Vec::new(),
            exec_json: Vec::new(),
            render: None,
            at: 3.2,
            size: None,
            export: None,
            export_wait: false,
            inspect: false,
            save: None,
            load: None,
            demo: true,
        }
    }
}

impl Cli {
    pub fn wants_terminal(&self) -> bool {
        self.commands || !self.exec.is_empty() || !self.exec_json.is_empty()
            || self.render.is_some() || self.export.is_some() || self.inspect
            || self.save.is_some()
    }

    pub fn run(&self) -> i32 {
        let mut app = App::new(self.demo);
        app.settings.quiet = true;
        let mut failed = false;
        if let Some(path) = &self.load {
            if !app.load_project_from(std::path::Path::new(path)) {
                eprintln!("error: could not read {}", path);
                return 2;
            }
        }

        if self.commands {
            if self.json {
                println!("{}", commands::catalogue().dump());
            } else {
                print_catalogue();
            }
            return 0;
        }

        // scripted commands
        for line in &self.exec {
            match commands::execute_line(&mut app, line) {
                Ok(msg) => println!("ok   {} · {}", line, one_line(&msg)),
                Err(e) => {
                    eprintln!("fail {} · {}", line, e);
                    failed = true;
                }
            }
        }
        for raw in &self.exec_json {
            let req = match Json::parse(raw) {
                Some(j) => j,
                None => {
                    eprintln!("fail {} · invalid JSON", raw);
                    failed = true;
                    continue;
                }
            };
            let id = req.get("command").or_else(|| req.get("id")).map(|v| v.as_str().to_string());
            let id = match id {
                Some(v) => v,
                None => {
                    eprintln!("fail {} · missing \"command\"", raw);
                    failed = true;
                    continue;
                }
            };
            let args = req.get("params").or_else(|| req.get("args")).cloned().unwrap_or_else(Json::obj);
            match commands::execute(&mut app, &id, args) {
                Ok(msg) => println!("ok   {} · {}", id, one_line(&msg)),
                Err(e) => {
                    eprintln!("fail {} · {}", id, e);
                    failed = true;
                }
            }
        }

        if let Some(dir) = &self.export {
            app.export.dir = dir.clone();
            app.start_export();
            if self.export_wait || true {
                let mut guard = 0u64;
                while app.export_sequence.is_some() && guard < 5_000_000 {
                    app.tick_export();
                    guard += 1;
                }
            }
            println!("{}", app.export.log);
        }

        if let Some(path) = &self.save {
            if app.save_project_to(std::path::Path::new(path)) {
                println!("saved {}", path);
            } else {
                eprintln!("error: could not write {}", path);
                failed = true;
            }
        }

        // report on the state the script left behind
        if self.inspect {
            out(&commands::summary(&app).dump());
            out("\n");
        }

        if let Some(target) = &self.render {
            let (w, h) = self.size.unwrap_or((1920, 1080));
            let img = engine::render_frame(&app.project, &mut app.ui.te, self.at, w, h);
            match png::save_png(Path::new(target), w, h, &img.rgba) {
                Ok(_) => println!("{}  {}×{}  @ {:.3}s", target, w, h, self.at),
                Err(e) => {
                    eprintln!("error: {}", e);
                    failed = true;
                }
            }
        }

        if failed {
            1
        } else {
            0
        }
    }
}

fn one_line(s: &str) -> String {
    let lines = s.lines().count();
    if lines > 1 && s.len() < 1400 {
        return format!("\n{}", s);
    }
    s.lines().next().unwrap_or("").chars().take(120).collect()
}

fn out(s: &str) {
    // a closed pipe (`| head`) must not panic the editor
    let _ = std::io::stdout().write_all(s.as_bytes());
}

fn print_catalogue() {
    let mut buf = String::new();
    let mut group = "";
    for c in commands::COMMANDS {
        if c.group != group {
            group = c.group;
            buf.push_str(&format!("\n{}\n", group.to_uppercase()));
        }
        let params: Vec<String> = c
            .params
            .iter()
            .map(|p| {
                if p.required {
                    format!("{}:{}", p.name, p.kind.label())
                } else {
                    format!("[{}={}]", p.name, p.kind.label())
                }
            })
            .collect();
        if params.is_empty() {
            buf.push_str(&format!("  {:<24} {}\n", c.id, c.label));
        } else {
            buf.push_str(&format!("  {:<24} {} — {}\n", c.id, c.label, params.join(" ")));
        }
    }
    buf.push_str(&format!("\n{} commands\n", commands::COMMANDS.len()));
    out(&buf);
}
