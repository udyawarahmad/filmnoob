//! Persistent application settings (workspace layout, panel sizes, prefs).

use crate::io::json::{self, Json};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Settings {
    pub layout: usize,
    pub browser_width: f32,
    pub inspector_width: f32,
    pub timeline_height: f32,
    pub browser_view: usize,
    pub browser_category: usize,
    pub snap: bool,
    pub show_safe: bool,
    pub autosave: bool,
    pub last_project: String,
    pub accent: [u8; 3],
    pub play_quality: usize,
    pub show_waveforms: bool,
    /// Per-workspace panel sizes: [browser, inspector, timeline] as fractions
    /// of the window width/height. Each workspace remembers its own proportions.
    pub sizes: [[f32; 3]; 8],
    /// Screenshots / demo renders must never overwrite the user's preferences.
    pub quiet: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            layout: 0,
            browser_width: 292.0,
            inspector_width: 318.0,
            timeline_height: 352.0,
            browser_view: 0,
            browser_category: 0,
            snap: true,
            show_safe: false,
            autosave: true,
            last_project: String::new(),
            accent: [76, 194, 255],
            play_quality: 1,
            show_waveforms: true,
            sizes: [
                [0.186, 0.200, 0.395], // Default
                [0.420, 0.200, 0.270], // Media
                [0.160, 0.190, 0.440], // Editing
                [0.160, 0.190, 0.330], // Vertical
                [0.150, 0.170, 0.520], // Timeline
                [0.150, 0.215, 0.330], // Colour
                [0.150, 0.215, 0.470], // Audio
                [0.175, 0.190, 0.365], // Dual preview
            ],
            quiet: false,
        }
    }
}

fn s28(sizes: &[[f32; 3]; 8]) -> Vec<Json> {
    let mut v = Vec::with_capacity(24);
    for l in sizes {
        for k in l {
            v.push(Json::f(*k as f64));
        }
    }
    v
}

pub fn config_dir() -> PathBuf {
    if let Ok(x) = std::env::var("XDG_CONFIG_HOME") {
        PathBuf::from(x).join("filmnoob")
    } else if let Some(home) = std::env::var_os("HOME") {
        PathBuf::from(home).join(".config").join("filmnoob")
    } else {
        PathBuf::from(".filmnoob")
    }
}

impl Settings {
    pub fn load() -> Settings {
        let mut s = Settings::default();
        let path = config_dir().join("settings.json");
        if let Some(j) = json::read(&path) {
            s.layout = j.get("layout").map(|v| v.as_u64() as usize).unwrap_or(0);
            s.browser_width = j.get("browser_width").map(|v| v.as_f32()).unwrap_or(292.0);
            s.inspector_width = j.get("inspector_width").map(|v| v.as_f32()).unwrap_or(318.0);
            s.timeline_height = j.get("timeline_height").map(|v| v.as_f32()).unwrap_or(352.0);
            s.browser_view = j.get("browser_view").map(|v| v.as_u64() as usize).unwrap_or(0);
            s.browser_category = j.get("browser_category").map(|v| v.as_u64() as usize).unwrap_or(0);
            s.snap = j.get("snap").map(|v| v.as_bool()).unwrap_or(true);
            s.show_safe = j.get("show_safe").map(|v| v.as_bool()).unwrap_or(false);
            s.autosave = j.get("autosave").map(|v| v.as_bool()).unwrap_or(true);
            s.last_project = j.get("last_project").map(|v| v.as_str().to_string()).unwrap_or_default();
            s.play_quality = j.get("play_quality").map(|v| v.as_u64() as usize).unwrap_or(1);
            s.show_waveforms = j.get("show_waveforms").map(|v| v.as_bool()).unwrap_or(true);
            if let Some(a) = j.get("sizes").map(|v| v.as_arr().to_vec()) {
                if a.len() == 24 {
                    for l in 0..8 {
                        for k in 0..3 {
                            s.sizes[l][k] = a[l * 3 + k].as_f32();
                        }
                    }
                }
            }
            if let Some(a) = j.get("accent").and_then(|v| Some(v.as_arr())) {
                if a.len() == 3 {
                    s.accent = [a[0].as_u64() as u8, a[1].as_u64() as u8, a[2].as_u64() as u8];
                }
            }
        }
        s
    }

    pub fn save(&self) {
        if self.quiet {
            return;
        }
        let mut j = Json::obj();
        j.set("layout", Json::f(self.layout as f64));
        j.set("browser_width", Json::f(self.browser_width as f64));
        j.set("inspector_width", Json::f(self.inspector_width as f64));
        j.set("timeline_height", Json::f(self.timeline_height as f64));
        j.set("browser_view", Json::f(self.browser_view as f64));
        j.set("browser_category", Json::f(self.browser_category as f64));
        j.set("snap", Json::b(self.snap));
        j.set("show_safe", Json::b(self.show_safe));
        j.set("autosave", Json::b(self.autosave));
        j.set("last_project", Json::s(&self.last_project));
        j.set("play_quality", Json::f(self.play_quality as f64));
        j.set("show_waveforms", Json::b(self.show_waveforms));
        j.set(
            "accent",
            Json::Arr(vec![
                Json::f(self.accent[0] as f64),
                Json::f(self.accent[1] as f64),
                Json::f(self.accent[2] as f64),
            ]),
        );
        let flat: Vec<Json> = s28(&self.sizes);
        j.set("sizes", Json::Arr(flat));
        let _ = json::write(&config_dir().join("settings.json"), &j);
    }
}
