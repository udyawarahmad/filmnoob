//! Hand-drawn vector icon set (stroke based, 24x24 design grid).

use crate::render::canvas::{Canvas, Color, Rect};

pub fn icon(c: &mut Canvas, name: &str, r: Rect, color: Color) {
    let s = r.w.min(r.h);
    let cx = r.cx();
    let cy = r.cy();
    let k = s / 24.0;
    let p = |x: f32, y: f32| (cx + (x - 12.0) * k, cy + (y - 12.0) * k);
    let line = |c: &mut Canvas, a: (f32, f32), b: (f32, f32), w: f32, col: Color| {
        c.line(a.0, a.1, b.0, b.1, w, col)
    };
    let lw = (1.9 * k).max(1.0);
    let polyline = |c: &mut Canvas, pts: &[(f32, f32)], w: f32, col: Color| {
        for i in 0..pts.len().saturating_sub(1) {
            line(c, pts[i], pts[i + 1], w, col);
        }
    };
    match name {
        "play" => {
            c.poly(&[p(8.0, 5.0), p(19.0, 12.0), p(8.0, 19.0)], color);
        }
        "pause" => {
            c.round_rect(Rect::new(p(8.0, 5.0).0, p(8.0, 5.0).1, 2.6 * k, 14.0 * k), 0.6 * k, color);
            c.round_rect(Rect::new(p(14.0, 5.0).0, p(14.0, 5.0).1, 2.6 * k, 14.0 * k), 0.6 * k, color);
        }
        "stop" => {
            c.round_rect(Rect::new(p(6.0, 6.0).0, p(6.0, 6.0).1, 12.0 * k, 12.0 * k), 1.5 * k, color);
        }
        "skip_start" => {
            c.poly(&[p(18.0, 5.0), p(8.0, 12.0), p(18.0, 19.0)], color);
            line(c, p(6.0, 5.0), p(6.0, 19.0), lw, color);
        }
        "skip_end" => {
            c.poly(&[p(6.0, 5.0), p(16.0, 12.0), p(6.0, 19.0)], color);
            line(c, p(18.0, 5.0), p(18.0, 19.0), lw, color);
        }
        "prev_frame" => {
            c.poly(&[p(15.0, 6.0), p(9.0, 12.0), p(15.0, 18.0)], color);
            line(c, p(17.0, 6.0), p(17.0, 18.0), lw, color);
        }
        "next_frame" => {
            c.poly(&[p(9.0, 6.0), p(15.0, 12.0), p(9.0, 18.0)], color);
            line(c, p(7.0, 6.0), p(7.0, 18.0), lw, color);
        }
        "split" | "scissors" => {
            c.circle_stroke(p(7.0, 18.0).0, p(7.0, 18.0).1, 2.6 * k, lw, color);
            c.circle_stroke(p(17.0, 18.0).0, p(17.0, 18.0).1, 2.6 * k, lw, color);
            line(c, p(8.6, 15.8), p(16.0, 4.0), lw, color);
            line(c, p(15.4, 15.8), p(8.0, 4.0), lw, color);
        }
        "trash" => {
            line(c, p(5.0, 7.0), p(19.0, 7.0), lw, color);
            polyline(c, &[p(7.0, 7.0), p(8.2, 20.0), p(15.8, 20.0), p(17.0, 7.0)], lw, color);
            line(c, p(10.0, 4.0), p(14.0, 4.0), lw, color);
            line(c, p(10.5, 10.5), p(10.5, 17.0), lw, color);
            line(c, p(13.5, 10.5), p(13.5, 17.0), lw, color);
        }
        "copy" | "duplicate" => {
            c.round_rect_stroke(Rect::new(p(4.0, 4.0).0, p(4.0, 4.0).1, 12.0 * k, 12.0 * k), 2.0 * k, lw, color);
            c.round_rect_stroke(Rect::new(p(9.0, 9.0).0, p(9.0, 9.0).1, 11.0 * k, 11.0 * k), 2.0 * k, lw, color);
        }
        "eye" => {
            let pts: Vec<(f32, f32)> = (0..=14)
                .map(|i| {
                    let t = i as f32 / 14.0;
                    let x = 4.0 + t * 16.0;
                    let y = 12.0 - (t * std::f32::consts::PI).sin() * 5.0;
                    p(x, y)
                })
                .collect();
            polyline(c, &pts, lw, color);
            let pts2: Vec<(f32, f32)> = (0..=14)
                .map(|i| {
                    let t = i as f32 / 14.0;
                    let x = 4.0 + t * 16.0;
                    let y = 12.0 + (t * std::f32::consts::PI).sin() * 5.0;
                    p(x, y)
                })
                .collect();
            polyline(c, &pts2, lw, color);
            c.circle(p(12.0, 12.0).0, p(12.0, 12.0).1, 2.4 * k, color);
        }
        "eye_off" => {
            line(c, p(4.0, 12.0), p(20.0, 12.0), lw, color);
            line(c, p(5.0, 19.0), p(19.0, 5.0), lw, color);
        }
        "lock" => {
            c.round_rect_stroke(Rect::new(p(6.0, 11.0).0, p(6.0, 11.0).1, 12.0 * k, 9.0 * k), 2.0 * k, lw, color);
            polyline(c, &[p(9.0, 11.0), p(9.0, 8.0)], lw, color);
            line(c, p(9.0, 8.0), p(15.0, 8.0), lw, color);
            line(c, p(15.0, 8.0), p(15.0, 11.0), lw, color);
        }
        "unlock" => {
            c.round_rect_stroke(Rect::new(p(6.0, 11.0).0, p(6.0, 11.0).1, 12.0 * k, 9.0 * k), 2.0 * k, lw, color);
            polyline(c, &[p(9.0, 11.0), p(9.0, 7.0)], lw, color);
            line(c, p(9.0, 7.0), p(15.0, 7.0), lw, color);
        }
        "volume" => {
            c.poly(&[p(4.0, 9.0), p(8.0, 9.0), p(12.0, 5.0), p(12.0, 19.0), p(8.0, 15.0), p(4.0, 15.0)], color);
            let cx2 = p(15.0, 12.0).0;
            let cy2 = p(15.0, 12.0).1;
            for i in 0..2 {
                let rr = (3.0 + i as f32 * 2.6) * k;
                c.circle_stroke(cx2, cy2, rr, lw * 0.9, color);
            }
        }
        "volume_off" => {
            c.poly(&[p(4.0, 9.0), p(8.0, 9.0), p(12.0, 5.0), p(12.0, 19.0), p(8.0, 15.0), p(4.0, 15.0)], color);
            line(c, p(15.0, 9.0), p(21.0, 15.0), lw, color);
            line(c, p(21.0, 9.0), p(15.0, 15.0), lw, color);
        }
        "plus" => {
            line(c, p(12.0, 5.0), p(12.0, 19.0), lw, color);
            line(c, p(5.0, 12.0), p(19.0, 12.0), lw, color);
        }
        "minus" => line(c, p(5.0, 12.0), p(19.0, 12.0), lw, color),
        "search" => {
            c.circle_stroke(p(11.0, 11.0).0, p(11.0, 11.0).1, 5.6 * k, lw, color);
            line(c, p(15.2, 15.2), p(20.0, 20.0), lw, color);
        }
        "settings" => {
            c.circle_stroke(cx, cy, 3.2 * k, lw, color);
            for i in 0..8 {
                let a = i as f32 / 8.0 * std::f32::consts::TAU;
                line(
                    c,
                    (cx + a.cos() * 5.4 * k, cy + a.sin() * 5.4 * k),
                    (cx + a.cos() * 8.4 * k, cy + a.sin() * 8.4 * k),
                    lw,
                    color,
                );
            }
        }
        "export" => {
            polyline(c, &[p(12.0, 4.0), p(12.0, 14.0)], lw, color);
            polyline(c, &[p(8.0, 8.0), p(12.0, 4.0), p(16.0, 8.0)], lw, color);
            polyline(c, &[p(5.0, 14.0), p(5.0, 20.0), p(19.0, 20.0), p(19.0, 14.0)], lw, color);
        }
        "import" => {
            polyline(c, &[p(12.0, 14.0), p(12.0, 4.0)], lw, color);
            polyline(c, &[p(8.0, 10.0), p(12.0, 14.0), p(16.0, 10.0)], lw, color);
            polyline(c, &[p(5.0, 14.0), p(5.0, 20.0), p(19.0, 20.0), p(19.0, 14.0)], lw, color);
        }
        "grid" => {
            for i in 0..2 {
                for j in 0..2 {
                    c.round_rect(
                        Rect::new(p(4.0 + i as f32 * 8.5, 4.0 + j as f32 * 8.5).0,
                                  p(4.0 + i as f32 * 8.5, 4.0 + j as f32 * 8.5).1,
                                  7.0 * k, 7.0 * k),
                        1.2 * k,
                        color,
                    );
                }
            }
        }
        "list" => {
            for i in 0..3 {
                let y = 7.0 + i as f32 * 5.0;
                c.circle(p(5.0, y).0, p(5.0, y).1, 1.3 * k, color);
                line(c, p(9.0, y), p(20.0, y), lw, color);
            }
        }
        "magnet" => {
            polyline(c, &[p(6.0, 19.0), p(6.0, 11.0)], 3.0 * k, color);
            polyline(c, &[p(18.0, 19.0), p(18.0, 11.0)], 3.0 * k, color);
            c.circle_stroke(p(12.0, 11.0).0, p(12.0, 11.0).1, 6.0 * k, 3.0 * k, color);
            line(c, p(3.5, 16.0), p(8.5, 16.0), 3.0 * k, color);
            line(c, p(15.5, 16.0), p(20.5, 16.0), 3.0 * k, color);
        }
        "marker" => {
            line(c, p(6.0, 20.0), p(6.0, 4.0), lw, color);
            polyline(c, &[p(6.0, 5.0), p(18.0, 8.0), p(6.0, 12.0)], lw, color);
        }
        "diamond" => {
            c.poly(&[p(12.0, 4.0), p(20.0, 12.0), p(12.0, 20.0), p(4.0, 12.0)], color);
        }
        "sheet" => {
            c.round_rect(Rect::new(p(4.0, 6.0).0, p(4.0, 6.0).1, 16.0 * k, 12.0 * k), 2.0 * k, color);
        }
        "chevron_down" => polyline(c, &[p(7.0, 10.0), p(12.0, 15.0), p(17.0, 10.0)], lw, color),
        "chevron_up" => polyline(c, &[p(7.0, 14.0), p(12.0, 9.0), p(17.0, 14.0)], lw, color),
        "chevron_left" => polyline(c, &[p(14.0, 6.0), p(9.0, 12.0), p(14.0, 18.0)], lw, color),
        "chevron_right" => polyline(c, &[p(10.0, 6.0), p(15.0, 12.0), p(10.0, 18.0)], lw, color),
        "close" => {
            line(c, p(6.0, 6.0), p(18.0, 18.0), lw, color);
            line(c, p(18.0, 6.0), p(6.0, 18.0), lw, color);
        }
        "check" => polyline(c, &[p(5.0, 12.5), p(10.0, 17.5), p(19.0, 6.5)], lw, color),
        "undo" => {
            polyline(c, &[p(8.0, 8.0), p(4.0, 12.0), p(8.0, 16.0)], lw, color);
            polyline(c, &[p(4.0, 12.0), p(15.0, 12.0)], lw, color);
            polyline(c, &[p(15.0, 12.0), p(19.0, 16.0)], lw, color);
            polyline(c, &[p(15.0, 12.0), p(19.0, 8.0)], lw, color);
        }
        "redo" => {
            polyline(c, &[p(16.0, 8.0), p(20.0, 12.0), p(16.0, 16.0)], lw, color);
            polyline(c, &[p(20.0, 12.0), p(9.0, 12.0)], lw, color);
            polyline(c, &[p(9.0, 12.0), p(5.0, 16.0)], lw, color);
            polyline(c, &[p(9.0, 12.0), p(5.0, 8.0)], lw, color);
        }
        "folder" => {
            polyline(c, &[p(4.0, 7.0), p(10.0, 7.0), p(12.0, 9.5), p(20.0, 9.5)], lw, color);
            polyline(c, &[p(4.0, 7.0), p(4.0, 19.0), p(20.0, 19.0), p(20.0, 9.5)], lw, color);
        }
        "film" => {
            c.round_rect_stroke(Rect::new(p(3.0, 5.0).0, p(3.0, 5.0).1, 18.0 * k, 14.0 * k), 1.6 * k, lw, color);
            line(c, p(8.0, 5.0), p(8.0, 19.0), lw, color);
            line(c, p(16.0, 5.0), p(16.0, 19.0), lw, color);
            line(c, p(3.0, 12.0), p(8.0, 12.0), lw * 0.8, color);
            line(c, p(16.0, 12.0), p(21.0, 12.0), lw * 0.8, color);
        }
        "image" => {
            c.round_rect_stroke(Rect::new(p(3.0, 5.0).0, p(3.0, 5.0).1, 18.0 * k, 14.0 * k), 2.0 * k, lw, color);
            c.circle(p(9.0, 10.0).0, p(9.0, 10.0).1, 1.7 * k, color);
            polyline(c, &[p(4.5, 18.0), p(10.0, 13.0), p(14.0, 16.0), p(17.0, 13.0), p(20.0, 16.0)], lw, color);
        }
        "music" => {
            line(c, p(9.0, 17.0), p(9.0, 6.0), lw, color);
            line(c, p(9.0, 6.0), p(18.0, 4.0), lw, color);
            line(c, p(18.0, 4.0), p(18.0, 15.0), lw, color);
            c.circle(p(6.5, 17.5).0, p(6.5, 17.5).1, 2.6 * k, color);
            c.circle(p(15.5, 15.5).0, p(15.5, 15.5).1, 2.6 * k, color);
        }
        "text" => {
            line(c, p(5.0, 6.0), p(19.0, 6.0), lw, color);
            line(c, p(12.0, 6.0), p(12.0, 19.0), lw, color);
            line(c, p(9.0, 19.0), p(15.0, 19.0), lw, color);
        }
        "captions" => {
            c.round_rect_stroke(Rect::new(p(3.0, 5.0).0, p(3.0, 5.0).1, 18.0 * k, 14.0 * k), 2.0 * k, lw, color);
            line(c, p(7.0, 10.0), p(11.0, 10.0), lw, color);
            line(c, p(7.0, 14.0), p(15.0, 14.0), lw, color);
            line(c, p(13.0, 10.0), p(17.0, 10.0), lw, color);
        }
        "effects" => {
            for i in 0..4 {
                let a = i as f32 / 4.0 * std::f32::consts::TAU + 0.4;
                let x = 12.0 + a.cos() * 6.0;
                let y = 12.0 + a.sin() * 6.0;
                c.circle(p(x, y).0, p(x, y).1, 2.2 * k, color);
            }
        }
        "transitions" => {
            c.round_rect(Rect::new(p(3.0, 7.0).0, p(3.0, 7.0).1, 7.0 * k, 10.0 * k), 1.4 * k, color);
            c.round_rect(Rect::new(p(14.0, 7.0).0, p(14.0, 7.0).1, 7.0 * k, 10.0 * k), 1.4 * k, color);
            line(c, p(11.0, 12.0), p(13.0, 12.0), lw * 1.4, color);
            line(c, p(10.5, 9.0), p(13.5, 12.0), lw, color);
            line(c, p(10.5, 15.0), p(13.5, 12.0), lw, color);
        }
        "filters" => {
            c.circle_stroke(p(10.0, 10.0).0, p(10.0, 10.0).1, 6.0 * k, lw, color);
            c.circle_stroke(p(15.0, 14.0).0, p(15.0, 14.0).1, 5.0 * k, lw, color);
        }
        "stickers" => {
            c.circle_stroke(cx, cy, 7.0 * k, lw, color);
            c.circle(p(9.5, 9.5).0, p(9.5, 9.5).1, 1.2 * k, color);
            c.circle(p(14.5, 9.5).0, p(14.5, 9.5).1, 1.2 * k, color);
            let pts: Vec<(f32, f32)> = (0..=8)
                .map(|i| {
                    let t = i as f32 / 8.0;
                    p(8.0 + t * 8.0, 14.0 + (t * std::f32::consts::PI).sin() * 1.8)
                })
                .collect();
            polyline(c, &pts, lw, color);
        }
        "templates" => {
            c.round_rect_stroke(Rect::new(p(3.0, 4.0).0, p(3.0, 4.0).1, 18.0 * k, 16.0 * k), 1.8 * k, lw, color);
            line(c, p(9.0, 4.0), p(9.0, 20.0), lw, color);
            line(c, p(9.0, 11.0), p(21.0, 11.0), lw, color);
        }
        "speed" => {
            c.circle_stroke(cx, cy + 1.0 * k, 7.5 * k, lw, color);
            line(c, (cx, cy + 1.0 * k), (cx + 4.2 * k, cy - 4.0 * k), lw * 1.3, color);
        }
        "crop" => {
            polyline(c, &[p(7.0, 3.0), p(7.0, 17.0), p(21.0, 17.0)], lw, color);
            polyline(c, &[p(3.0, 7.0), p(17.0, 7.0), p(17.0, 21.0)], lw, color);
        }
        "rotate" => {
            c.circle_stroke(cx, cy, 7.0 * k, lw, color);
            c.poly(&[p(17.0, 3.5), p(21.0, 7.0), p(17.0, 10.0)], color);
        }
        "flip_h" => {
            line(c, p(12.0, 4.0), p(12.0, 20.0), lw * 0.8, color);
            polyline(c, &[p(9.0, 7.0), p(4.0, 12.0), p(9.0, 17.0)], lw, color);
            polyline(c, &[p(15.0, 7.0), p(20.0, 12.0), p(15.0, 17.0)], lw, color);
        }
        "layers" => {
            for i in 0..3 {
                let y = 6.0 + i as f32 * 5.5;
                polyline(c, &[p(12.0, y - 3.0), p(20.0, y), p(12.0, y + 3.0), p(4.0, y), p(12.0, y - 3.0)], lw * 0.9, color);
            }
        }
        "color" => {
            c.circle_stroke(cx, cy, 7.5 * k, lw, color);
            c.circle(p(9.0, 9.0).0, p(9.0, 9.0).1, 1.6 * k, color);
            c.circle(p(15.0, 9.0).0, p(15.0, 9.0).1, 1.6 * k, color);
            c.circle(p(9.0, 15.0).0, p(9.0, 15.0).1, 1.6 * k, color);
        }
        "wave" => {
            let pts: Vec<(f32, f32)> = (0..=20)
                .map(|i| {
                    let t = i as f32 / 20.0;
                    p(3.0 + t * 18.0, 12.0 - (t * 12.0).sin() * 4.0)
                })
                .collect();
            polyline(c, &pts, lw, color);
        }
        "mic" => {
            c.round_rect_stroke(Rect::new(p(9.0, 3.0).0, p(9.0, 3.0).1, 6.0 * k, 11.0 * k), 3.0 * k, lw, color);
            polyline(c, &[p(5.0, 11.0), p(5.0, 13.0)], lw, color);
            c.circle_stroke(p(12.0, 13.0).0, p(12.0, 13.0).1, 7.0 * k, lw, color);
            line(c, p(12.0, 20.0), p(12.0, 22.0), lw, color);
        }
        "zoom_in" => {
            c.circle_stroke(p(11.0, 11.0).0, p(11.0, 11.0).1, 5.6 * k, lw, color);
            line(c, p(15.2, 15.2), p(20.0, 20.0), lw, color);
            line(c, p(8.4, 11.0), p(13.6, 11.0), lw * 0.9, color);
            line(c, p(11.0, 8.4), p(11.0, 13.6), lw * 0.9, color);
        }
        "zoom_out" => {
            c.circle_stroke(p(11.0, 11.0).0, p(11.0, 11.0).1, 5.6 * k, lw, color);
            line(c, p(15.2, 15.2), p(20.0, 20.0), lw, color);
            line(c, p(8.4, 11.0), p(13.6, 11.0), lw * 0.9, color);
        }
        "fit" => {
            c.round_rect_stroke(Rect::new(p(3.0, 5.0).0, p(3.0, 5.0).1, 18.0 * k, 14.0 * k), 1.6 * k, lw, color);
            line(c, p(8.0, 9.0), p(16.0, 9.0), lw * 0.8, color);
            line(c, p(8.0, 12.0), p(16.0, 12.0), lw * 0.8, color);
            line(c, p(8.0, 15.0), p(13.0, 15.0), lw * 0.8, color);
        }
        "fullscreen" => {
            polyline(c, &[p(4.0, 9.0), p(4.0, 4.0), p(9.0, 4.0)], lw, color);
            polyline(c, &[p(15.0, 4.0), p(20.0, 4.0), p(20.0, 9.0)], lw, color);
            polyline(c, &[p(20.0, 15.0), p(20.0, 20.0), p(15.0, 20.0)], lw, color);
            polyline(c, &[p(9.0, 20.0), p(4.0, 20.0), p(4.0, 15.0)], lw, color);
        }
        "camera" => {
            c.round_rect_stroke(Rect::new(p(3.0, 7.0).0, p(3.0, 7.0).1, 18.0 * k, 12.0 * k), 2.0 * k, lw, color);
            c.circle_stroke(cx, cy + 1.0 * k, 3.6 * k, lw, color);
            line(c, p(8.0, 7.0), p(9.5, 4.5), lw, color);
            line(c, p(9.5, 4.5), p(14.5, 4.5), lw, color);
            line(c, p(14.5, 4.5), p(16.0, 7.0), lw, color);
        }
        "save" => {
            polyline(c, &[p(4.0, 4.0), p(16.0, 4.0), p(20.0, 8.0), p(20.0, 20.0), p(4.0, 20.0), p(4.0, 4.0)], lw, color);
            c.round_rect_stroke(Rect::new(p(8.0, 4.0).0, p(8.0, 4.0).1, 8.0 * k, 6.0 * k), 0.8 * k, lw * 0.9, color);
            line(c, p(8.0, 20.0), p(8.0, 14.0), lw * 0.9, color);
            line(c, p(8.0, 14.0), p(16.0, 14.0), lw * 0.9, color);
            line(c, p(16.0, 14.0), p(16.0, 20.0), lw * 0.9, color);
        }
        "upload" => {
            polyline(c, &[p(12.0, 16.0), p(12.0, 5.0)], lw, color);
            polyline(c, &[p(7.0, 10.0), p(12.0, 5.0), p(17.0, 10.0)], lw, color);
            line(c, p(4.0, 19.0), p(20.0, 19.0), lw, color);
        }
        "more" => {
            for i in 0..3 {
                c.circle(p(6.0 + i as f32 * 6.0, 12.0).0, p(6.0 + i as f32 * 6.0, 12.0).1, 1.5 * k, color);
            }
        }
        "key" => {
            c.circle_stroke(p(8.0, 12.0).0, p(8.0, 12.0).1, 3.6 * k, lw, color);
            line(c, p(11.6, 12.0), p(20.0, 12.0), lw, color);
            line(c, p(17.0, 12.0), p(17.0, 16.0), lw, color);
        }
        "star" => {
            let mut pts = Vec::new();
            for i in 0..10 {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { 7.6 } else { 3.4 };
                pts.push(p(12.0 + a.cos() * r, 12.0 + a.sin() * r));
            }
            c.poly(&pts, color);
        }
        "info" => {
            c.circle_stroke(cx, cy, 7.5 * k, lw, color);
            line(c, p(12.0, 10.5), p(12.0, 16.5), lw, color);
            c.circle(p(12.0, 7.6).0, p(12.0, 7.6).1, 1.0 * k, color);
        }
        "reverse" => {
            polyline(c, &[p(6.0, 8.0), p(2.0, 12.0), p(6.0, 16.0)], lw, color);
            polyline(c, &[p(2.0, 12.0), p(18.0, 12.0)], lw, color);
            c.poly(&[p(22.0, 7.0), p(22.0, 17.0), p(17.0, 12.0)], color);
        }
        "freeze" => {
            for i in 0..3 {
                let a = i as f32 * std::f32::consts::PI / 3.0;
                let dx = a.cos() * 8.0;
                let dy = a.sin() * 8.0;
                line(c, (cx - dx * k, cy - dy * k), (cx + dx * k, cy + dy * k), lw, color);
            }
        }
        "align" => {
            line(c, p(4.0, 5.0), p(20.0, 5.0), lw, color);
            line(c, p(7.0, 10.0), p(17.0, 10.0), lw, color);
            line(c, p(4.0, 15.0), p(20.0, 15.0), lw, color);
            line(c, p(9.0, 20.0), p(15.0, 20.0), lw, color);
        }
        "ripple" => {
            line(c, p(4.0, 6.0), p(20.0, 6.0), lw, color);
            line(c, p(4.0, 10.0), p(20.0, 10.0), lw, color);
            line(c, p(4.0, 14.0), p(14.0, 14.0), lw, color);
            line(c, p(4.0, 18.0), p(14.0, 18.0), lw, color);
            line(c, p(17.0, 14.0), p(17.0, 20.0), lw, color);
            line(c, p(20.0, 14.0), p(20.0, 20.0), lw, color);
        }
        _ => {
            c.circle_stroke(cx, cy, 6.0 * k, lw, color);
        }
    }
}
