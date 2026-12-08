//! JSON-lines control channel.
//!
//! `filmnoob --control 9886` listens on TCP. One request per line, one reply
//! per line, same command registry the UI uses:
//!
//! ```json
//! {"method":"engine.execute","params":{"command":"timeline.split"}}
//! {"method":"engine.execute","params":{"command":"clip.set","params":{"prop":"opacity","value":60}}}
//! {"method":"engine.list"}
//! {"method":"engine.summary"}
//! {"method":"ui.screenshot","params":{"path":"frame.png"}}
//! {"method":"app.quit"}
//! ```
//!
//! Requests are queued to the application thread, so the control channel can
//! never touch the project while it is being drawn.

use crate::io::json::Json;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver, Sender};

pub struct Request {
    pub line: String,
    pub reply: Sender<String>,
}

pub struct Link {
    pub rx: Receiver<Request>,
    pub port: u16,
}

pub fn spawn(port: u16) -> std::io::Result<Link> {
    let listener = TcpListener::bind(("0.0.0.0", port))?;
    let port = listener.local_addr()?.port();
    let (tx, rx) = channel::<Request>();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || client(stream, tx));
        }
    });
    Ok(Link { rx, port })
}

fn client(stream: TcpStream, tx: Sender<Request>) {
    let mut out = match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    };
    let reader = BufReader::new(stream);
    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        if line.trim().is_empty() {
            continue;
        }
        let (rtx, rrx) = channel::<String>();
        if tx.send(Request { line, reply: rtx }).is_err() {
            break;
        }
        match rrx.recv() {
            Ok(resp) => {
                if writeln!(out, "{}", resp).is_err() {
                    break;
                }
                let _ = out.flush();
            }
            Err(_) => break,
        }
    }
}

/// Human-readable banner for the console.
pub fn banner(port: u16) -> String {
    format!("control channel on tcp://127.0.0.1:{} (JSON lines)", port)
}

/// A `{"ok":…}` reply.
pub fn reply_ok(result: Json) -> String {
    let mut o = Json::obj();
    o.set("ok", Json::b(true));
    o.set("result", result);
    o.compact()
}

pub fn reply_err(msg: &str) -> String {
    let mut o = Json::obj();
    o.set("ok", Json::b(false));
    o.set("error", Json::s(msg));
    o.compact()
}
