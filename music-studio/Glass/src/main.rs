#![windows_subsystem = "windows"]
mod stage;
mod appearance;
mod benchmark;
mod post;
use appearance::Look;
mod icons;
mod glass;
mod dialogs;
mod search;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Event, FontData, FontDefinitions, FontFamily, FontId,
    Frame as EguiFrame, Key, Pos2, Rect, Stroke, Vec2,
};
use music::{
    app::{Action, App, Menu, SongModal},
    view::{pointer, sync_scroll, wave_band, Frame, BOLD_FLAG},
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    env, fs,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

const TOP_CAM_HEADROOM: f32 = 36.0;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct WinRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct WinPoint {
    x: i32,
    y: i32,
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> isize;
    fn CombineRgn(dest: isize, src1: isize, src2: isize, mode: i32) -> isize;
    fn DeleteObject(ho: isize) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn SetWindowRgn(hwnd: isize, hrgn: isize, redraw: i32) -> i32;
    fn GetClientRect(hwnd: isize, rect: *mut WinRect) -> i32;
    fn GetCursorPos(point: *mut WinPoint) -> i32;
    fn ScreenToClient(hwnd: isize, point: *mut WinPoint) -> i32;
}

fn root() -> PathBuf {
    let exe = env::current_exe().unwrap();
    exe.ancestors()
        .skip(1)
        .find(|p| {
            p.join("studio-glass.json").is_file() || p.join("studio-config.json").is_file()
                || p.join("music").is_dir()
                || p.join("config.json").is_file()
        })
        .map(|p| p.to_owned())
        .unwrap_or_else(|| env::current_dir().unwrap())
}

#[inline]
fn rgb(c: u32) -> Color32 {
    Color32::from_rgb(
        ((c >> 16) & 0xff) as u8,
        ((c >> 8) & 0xff) as u8,
        (c & 0xff) as u8,
    )
}

#[inline]
fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

#[inline]
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
}

fn hsv_rgb(h: f32, s: f32, v: f32) -> Color32 {
    let h = h.rem_euclid(1.0) * 6.0;
    let i = h.floor() as i32;
    let f = h - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    let (r, g, b) = match i.rem_euclid(6) {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}

struct Particle {
    x: f32,
    y: f32,
    depth: f32, // 0.35 (far) .. 1.0 (near)
    vx: f32,
    vy: f32,
    phase: f32,
    hue: f32,
    angle: f32,
}

impl Particle {
    fn seed(i: usize) -> Self {
        let h = |n: usize| {
            let mut x = (i.wrapping_mul(374761393) ^ n.wrapping_mul(668265263)) as u32;
            x = (x ^ (x >> 13)).wrapping_mul(1274126177);
            ((x ^ (x >> 16)) & 0xffff) as f32 / 65535.0
        };
        let depth = 0.28 + (i % 3) as f32 * 0.26 + h(1) * 0.20;
        Self {
            x: h(2),
            y: h(3),
            depth,
            vx: (h(4) - 0.5) * 0.04,
            vy: 0.03 + h(5) * 0.09,
            phase: h(6) * std::f32::consts::TAU,
            hue: h(7),
            angle: h(8) * std::f32::consts::TAU,
        }
    }
}

struct ShootingStar {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max_life: f32,
}

/// Mirror `handle_key` from src/main.rs so every keyboard shortcut behaves identically.
fn handle_egui_key(a: &mut App, key: Key, shift: bool, ctrl: bool, alt: bool) {
    use Action::*;
    if let Some(job) = &a.job {
        if key == Key::Escape {
            let mut status = job.lock().unwrap();
            if status.pct < 0. { status.cancel_requested = true; }
        }
        return;
    }
    if a.song_modal != SongModal::None {
        match key {
            Key::Escape => a.action(Back),
            Key::Enter => a.action(Ok),
            Key::ArrowUp => a.action(Up),
            Key::ArrowDown => a.action(Down),
            _ => {}
        }
        return;
    }
    if a.show_help {
        match key {
            Key::Q => a.action(Quit),
            Key::Escape | Key::Enter | Key::F1 | Key::Questionmark | Key::H | Key::Space => {
                a.action(Help)
            }
            _ => {}
        }
        return;
    }
    if key == Key::F7 {
        a.set_aspect(if a.aspect_label() == "9:16" { "2:1" } else { "9:16" });
        return;
    }
    if a.menu == Menu::Songs {
        if ctrl {
            match key {
                Key::L => a.action(ToggleSongLike(None)),
                Key::Q => a.action(ToggleQueue(None)),
                _ => {}
            }
            return;
        }
        match key {
            Key::Escape => a.action(Back),
            Key::Enter => a.action(Ok),
            Key::Tab => a.action(FilterTab),
            Key::Backspace => a.action(SearchBackspace),
            Key::ArrowUp => a.action(Up),
            Key::ArrowDown => a.action(Down),
            Key::ArrowLeft => {
                if a.song_query.is_empty() {
                    a.action(Back);
                }
            }
            Key::ArrowRight => a.action(Right),
            Key::F1 => a.action(Help),
            Key::F2 => a.action(ToggleSongLike(None)),
            Key::F3 | Key::Insert => a.action(ToggleQueue(None)),
            Key::F4 => a.action(OpenEditSong(None)),
            Key::F5 | Key::Delete => a.action(OpenDeleteSong(None)),
            Key::Space => {
                if !a.song_query.is_empty() {
                    a.action(SearchInput(' '));
                } else if a.audio.sink.is_some() {
                    a.action(Play);
                }
            }
            _ => {}
        }
        let _ = alt;
        return;
    }

    let act = match key {
        Key::Escape => Back,
        Key::Enter => Ok,
        Key::Tab => FilterTab,
        Key::F1 => Help,
        Key::F6 => CycleWindowSize,
        Key::ArrowUp => Up,
        Key::ArrowDown => Down,
        Key::ArrowLeft => Left,
        Key::ArrowRight => Right,
        Key::Space => {
            if a.menu != Menu::Closed && a.audio.sink.is_none() {
                return;
            }
            Play
        }
        Key::Num1 => {
            if shift {
                SavePreset(0)
            } else {
                Preset(0)
            }
        }
        Key::Num2 => {
            if shift {
                SavePreset(1)
            } else {
                Preset(1)
            }
        }
        Key::Num3 => {
            if shift {
                SavePreset(2)
            } else {
                Preset(2)
            }
        }
        Key::Num4 => {
            if shift {
                SavePreset(3)
            } else {
                Preset(3)
            }
        }
        Key::Num5 => {
            if shift {
                SavePreset(4)
            } else {
                Preset(4)
            }
        }
        Key::OpenBracket => Offset(-0.05),
        Key::CloseBracket => Offset(0.05),
        Key::Questionmark => Help,
        Key::M => Reactive,
        Key::A => AutoMix,
        Key::E => NextLine,
        Key::K => Staff,
        Key::J => CycleStaffRows,
        Key::I => CycleStaffSize,
        Key::O => CycleNoteSize,
        Key::Z => CycleWindowSize,
        Key::L => LyricsOnly,
        Key::H => Help,
        Key::Q => Quit,
        Key::N => Next,
        Key::P => Prev,
        Key::S => Shuffle,
        Key::R => Repeat,
        Key::F => Like,
        Key::C => Copy,
        _ => return,
    };
    a.action(act);
}

fn preferred_size(app: &App) -> Vec2 {
    let width = if app.aspect() < 1. {
        [396., 432., 468., 504., 540.][app.window_size_idx()]
    } else if app.aspect() == 1. {
        app.window_dims().0 as f32 * 10.5 + 16.
    } else {
        [960., 1120., 1280., 1440., 1600.][app.window_size_idx()]
    };
    Vec2::new(width, width / app.aspect())
}

fn window_os_size(app: &App) -> Vec2 {
    let base = preferred_size(app);
    Vec2::new(base.x, base.y + TOP_CAM_HEADROOM)
}

type RgnCacheKey = (bool, [i32; 5], [(i32, i32, i32, i32); 3]);

struct Studio {
    hwnd: isize,
    last_rgn_key: Option<RgnCacheKey>,
    backdrop: Option<Arc<glass::Backdrop>>,
    post: Option<Arc<post::Gpu>>,
    app: App,
    start: Instant,
    last_frame: Instant,
    last_grid_rect: Rect,
    last_cell: Vec2,
    options: bool,
    settings_tab: stage::Tab,
    menu_motion: glass::MenuMotion,
    bounce_input: Option<String>,
    scroll_accum: f32,
    particles: Vec<Particle>,
    stars: Vec<ShootingStar>,
    star_timer: f32,
    edge_time: f32,
    smooth_bars: [f32; 32],
    smooth_peaks: [f32; 32],
    tabs: [glass::TabMotion; 3],
    last_top_click: Option<Instant>,
}

impl Studio {
    fn new(ctx: &egui::Context, mut app: App) -> Self {
        setup_console_fonts(ctx);

        app.extended = true;
        if env::args().any(|s| s == "--lyrics") {
            app.lyrics_only = true;
            app.menu = Menu::Closed;
        }
        let now = Instant::now();
        Self {
            hwnd: 0,
            last_rgn_key: None,
            app,
            backdrop: None,
            post: None,
            start: now,
            last_frame: now,
            last_grid_rect: Rect::NOTHING,
            last_cell: Vec2::new(10.0, 20.0),
            options: false,
            settings_tab: stage::Tab::default(),
            menu_motion: glass::MenuMotion::default(),
            bounce_input: None,
            scroll_accum: 0.0,
            particles: (0..96).map(Particle::seed).collect(),
            stars: Vec::new(),
            star_timer: 1.5,
            edge_time: 0.,
            smooth_bars: [0.0; 32],
            smooth_peaks: [0.0; 32],
            tabs: [glass::TabMotion::default(); 3],
            last_top_click: None,
        }
    }

    fn grid_dims(&self) -> (usize, usize) {
        let (w, h) = self.app.window_dims();
        ((w as usize).max(30), (h as usize).max(11))
    }

    fn cell_at(&self, pos: Pos2) -> Option<(usize, usize)> {
        let (cols, rows) = self.grid_dims();
        if self.last_cell.x <= 0.0 || self.last_cell.y <= 0.0 {
            return None;
        }
        let dx = pos.x - self.last_grid_rect.left();
        let dy = pos.y - self.last_grid_rect.top();
        if dx < 0.0 || dy < 0.0 {
            return None;
        }
        let cx = (dx / self.last_cell.x) as usize;
        let cy = (dy / self.last_cell.y) as usize;
        if cx < cols && cy < rows {
            Some((cx, cy))
        } else {
            None
        }
    }

    fn update_fx(&mut self, dt: f32, t: f32) {
        // Smooth FFT bars & peak-hold for buttery 60 FPS GPU neon spectrum
        let attack = (dt * 24.0).clamp(0.0, 1.0);
        let decay = (dt * 7.5).clamp(0.0, 1.0);
        for i in 0..32 {
            let target = self.app.bars[i].clamp(0.0, 1.0);
            let k = if target > self.smooth_bars[i] {
                attack
            } else {
                decay
            };
            self.smooth_bars[i] += (target - self.smooth_bars[i]) * k;

            let p_target = self.app.peaks[i].clamp(0.0, 1.0).max(self.smooth_bars[i]);
            if p_target > self.smooth_peaks[i] {
                self.smooth_peaks[i] = p_target;
            } else {
                self.smooth_peaks[i] = (self.smooth_peaks[i] - dt * 0.55).max(self.smooth_bars[i]);
            }
        }

        let snow_id = music::catalog::SNOW_EFFECTS[self.app.active_snow_idx()].0;
        let reactive = self.app.playing() && self.app.reactive();
        let bass = if reactive {
            self.app.reaction.bass.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let speed_mul = 1.0
            + bass
                * if snow_id == "snow_classic" {
                    0.12
                } else {
                    1.15
                };

        let dt = dt * self.app.particle_speed();
        for pt in &mut self.particles {
            let d = pt.depth;
            let sway = (t * (0.7 + d * 0.7) + pt.phase).sin() * 0.018 * d;
            match snow_id {
                "snow_blizzard" => {
                    pt.x += (0.28 + pt.vx * 1.8) * dt * d * speed_mul;
                    pt.y += (pt.vy * 2.2 + 0.08) * dt * d * speed_mul;
                }
                "snow_rain" => {
                    pt.x += -0.05 * dt * d;
                    pt.y += (0.65 + pt.vy * 3.8) * dt * d * speed_mul;
                }
                "snow_matrix" => {
                    pt.y += (0.22 + pt.vy * 2.4) * dt * d * speed_mul;
                }
                "snow_embers" => {
                    pt.x += (pt.vx + sway * 1.5) * dt * d * speed_mul;
                    pt.y -= (0.10 + pt.vy * 1.4) * dt * d * speed_mul;
                }
                "snow_bubbles" => {
                    pt.x += (sway * 1.2) * dt * d;
                    pt.y -= (0.04 + pt.vy * 0.75) * dt * d * speed_mul;
                }
                "snow_fireflies" => {
                    pt.x += (t * 0.45 + pt.phase).sin() * 0.025 * dt * d;
                    pt.y += (t * 0.35 + pt.phase * 1.7).cos() * 0.020 * dt * d;
                }
                "snow_galaxy" => {
                    pt.x += 0.004 * dt * d;
                }
                "snow_sakura" | "snow_autumn" => {
                    pt.x += (0.03 + sway * 2.2) * dt * d * speed_mul;
                    pt.y += (0.05 + pt.vy * 0.9) * dt * d * speed_mul;
                    pt.angle += (1.1 + d) * dt;
                }
                "snow_telegram" => {
                    pt.x += (pt.vx * 0.7 + sway * 0.8) * dt * d;
                    pt.y += (0.025 + pt.vy * 0.65) * dt * d * speed_mul;
                }
                _ => {
                    // snow_classic, snow_neon
                    pt.x += (pt.vx + sway) * dt * d * speed_mul;
                    pt.y += (0.035 + pt.vy) * dt * d * speed_mul;
                }
            }

            if pt.x > 1.06 {
                pt.x = -0.06;
            } else if pt.x < -0.06 {
                pt.x = 1.06;
            }
            if pt.y > 1.06 {
                pt.y = -0.06;
            } else if pt.y < -0.06 {
                pt.y = 1.06;
            }
        }

        // Occasional shooting stars in galaxy mode
        if snow_id == "snow_galaxy" {
            self.star_timer -= dt;
            if self.star_timer <= 0.0 {
                self.star_timer = 1.6 + (t * 13.7).sin().abs() * 2.8;
                let seed = (t * 100.0) as u32;
                let sx = ((seed.wrapping_mul(1103515245) >> 8) & 0xff) as f32 / 255.0 * 0.75;
                let sy = ((seed.wrapping_mul(214013) >> 8) & 0xff) as f32 / 255.0 * 0.38;
                self.stars.push(ShootingStar {
                    x: sx,
                    y: sy,
                    vx: 0.42,
                    vy: 0.24,
                    life: 0.0,
                    max_life: 0.65,
                });
            }
            for s in &mut self.stars {
                s.x += s.vx * dt;
                s.y += s.vy * dt;
                s.life += dt;
            }
            self.stars.retain(|s| s.life < s.max_life);
        } else {
            self.stars.clear();
        }
    }

    fn draw_gpu_particles(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        t: f32,
        accent: Color32,
        pulse: f32,
    ) {
        let snow_id = music::catalog::SNOW_EFFECTS[self.app.active_snow_idx()].0;
        if snow_id == "snow_off" || (self.app.lyrics_only && self.app.menu == Menu::Closed) {
            return;
        }

        let active_count = match snow_id {
            "snow_blizzard" => 96,
            "snow_rain" | "snow_matrix" => 80,
            "snow_galaxy" => 88,
            "snow_fireflies" => 36,
            "snow_bubbles" => 44,
            "snow_embers" => 64,
            _ => 72,
        };

        for (i, pt) in self
            .particles
            .iter()
            .take((active_count * self.particles.len() / 96).min(self.particles.len()))
            .enumerate()
        {
            let pos = Pos2::new(
                rect.left() + pt.x * rect.width(),
                rect.top() + pt.y * rect.height(),
            );
            let d = pt.depth;
            let twinkle = 0.55 + 0.45 * (t * (1.8 + d * 1.4) + pt.phase).sin();

            match snow_id {
                "snow_classic" | "snow_blizzard" => {
                    let hi_gfx = stage::quality(&self.app) > 0;
                    let r = stage::value(&self.app, "studio_snow")
                        * (1.5 + d * 3.4)
                        * (1.0 + pulse * 0.22);
                    // 3-layer parallax depth: occasional foreground large soft bokeh, crisp midrange, tiny far specks
                    if hi_gfx && i % 16 == 0 && d > 0.80 {
                        let br = r * 3.4;
                        let ba = (0.065 + 0.035 * twinkle).clamp(0.02, 0.14);
                        painter.circle_filled(pos, br, alpha(mix(Color32::from_rgb(205, 228, 255), accent, 0.28), ba));
                        painter.circle_filled(pos, br * 0.55, alpha(Color32::from_rgb(235, 245, 255), ba * 0.85));
                    } else {
                        let a = (0.24 + d * 0.58) * (0.75 + twinkle * 0.25);
                        if hi_gfx {
                            painter.circle_filled(
                                pos,
                                r * 2.2,
                                alpha(Color32::from_rgb(205, 228, 255), a * 0.16),
                            );
                        }
                        painter.circle_filled(
                            pos,
                            r * 1.35,
                            alpha(Color32::from_rgb(230, 242, 255), a * 0.34),
                        );
                        painter.circle_filled(pos, r * 0.72, alpha(Color32::WHITE, a));
                    }
                }
                "snow_telegram" => {
                    let r = 1.1 + d * 2.1;
                    let a = 0.25 + d * 0.55;
                    painter.circle_filled(
                        pos,
                        r * 1.7,
                        alpha(Color32::from_rgb(220, 238, 255), a * 0.22),
                    );
                    painter.circle_filled(pos, r * 0.8, alpha(Color32::WHITE, a));
                }
                "snow_neon" => {
                    let col = hsv_rgb((pt.hue + t * 0.08).rem_euclid(1.0), 0.88, 1.0);
                    let r = (1.8 + d * 3.2) * (1.0 + pulse * 0.38);
                    let a = (0.4 + d * 0.55) * twinkle;
                    painter.circle_filled(pos, r * 3.1, alpha(col, a * 0.13));
                    painter.circle_filled(pos, r * 1.8, alpha(col, a * 0.30));
                    painter.circle_filled(pos, r * 0.8, alpha(mix(col, Color32::WHITE, 0.55), a));
                }
                "snow_rain" => {
                    let len = 10.0 + d * 18.0;
                    let end = Pos2::new(pos.x - len * 0.10, pos.y + len);
                    let col = mix(Color32::from_rgb(130, 185, 255), accent, 0.35);
                    painter.line_segment(
                        [pos, end],
                        Stroke::new(0.8 + d * 0.9, alpha(col, 0.14 + d * 0.34)),
                    );
                }
                "snow_matrix" => {
                    let len = 14.0 + d * 26.0;
                    let head = Pos2::new(pos.x, pos.y + len);
                    let green = Color32::from_rgb(38, 255, 118);
                    painter.line_segment(
                        [pos, head],
                        Stroke::new(1.1 + d * 0.8, alpha(green, 0.12 + d * 0.26)),
                    );
                    painter.circle_filled(
                        head,
                        1.6 + d * 1.0,
                        alpha(Color32::from_rgb(200, 255, 220), 0.55 * d),
                    );
                }
                "snow_sakura" => {
                    let col = if i % 3 == 0 {
                        Color32::from_rgb(255, 198, 224)
                    } else {
                        Color32::from_rgb(255, 138, 190)
                    };
                    let rx = (2.8 + d * 3.6) * (0.55 + 0.45 * pt.angle.cos().abs());
                    let ry = 1.6 + d * 2.2;
                    let a = 0.35 + d * 0.5;
                    painter.circle_filled(pos, rx * 1.6, alpha(col, a * 0.12));
                    let pts: Vec<Pos2> = (0..6)
                        .map(|k| {
                            let th = k as f32 * std::f32::consts::TAU / 6.0;
                            let lx = th.cos() * rx;
                            let ly = th.sin() * ry;
                            let (s, c) = pt.angle.sin_cos();
                            Pos2::new(pos.x + lx * c - ly * s, pos.y + lx * s + ly * c)
                        })
                        .collect();
                    painter.add(egui::Shape::convex_polygon(
                        pts,
                        alpha(col, a * 0.85),
                        Stroke::NONE,
                    ));
                }
                "snow_autumn" => {
                    let col = match i % 3 {
                        0 => Color32::from_rgb(245, 168, 72),
                        1 => Color32::from_rgb(230, 112, 54),
                        _ => Color32::from_rgb(252, 206, 102),
                    };
                    let r = 2.6 + d * 3.2;
                    let a = 0.32 + d * 0.5;
                    let pts: Vec<Pos2> = (0..4)
                        .map(|k| {
                            let th = pt.angle + k as f32 * std::f32::consts::FRAC_PI_2;
                            let rad = if k % 2 == 0 { r * 1.35 } else { r * 0.58 };
                            Pos2::new(pos.x + th.cos() * rad, pos.y + th.sin() * rad)
                        })
                        .collect();
                    painter.add(egui::Shape::convex_polygon(
                        pts,
                        alpha(col, a),
                        Stroke::NONE,
                    ));
                }
                "snow_fireflies" => {
                    let col = Color32::from_rgb(220, 255, 130);
                    let glow = (0.3 + 0.7 * (t * (1.2 + d) + pt.phase).sin().max(0.0))
                        * (0.7 + pulse * 0.3);
                    let r = 2.0 + d * 3.0;
                    painter.circle_filled(pos, r * 4.2, alpha(col, glow * 0.11));
                    painter.circle_filled(pos, r * 2.1, alpha(col, glow * 0.28));
                    painter.circle_filled(
                        pos,
                        r * 0.8,
                        alpha(Color32::from_rgb(255, 255, 215), glow),
                    );
                }
                "snow_bubbles" => {
                    let col = Color32::from_rgb(130, 225, 255);
                    let r = 3.0 + d * 6.5;
                    let a = 0.18 + d * 0.36;
                    painter.circle_filled(pos, r, alpha(col, a * 0.18));
                    painter.circle_stroke(pos, r, Stroke::new(1.0 + d * 0.4, alpha(col, a * 0.9)));
                    painter.circle_filled(
                        Pos2::new(pos.x - r * 0.32, pos.y - r * 0.32),
                        r * 0.22,
                        alpha(Color32::WHITE, a * 0.9),
                    );
                }
                "snow_embers" => {
                    let col = mix(
                        Color32::from_rgb(255, 90, 32),
                        Color32::from_rgb(255, 215, 110),
                        pt.hue,
                    );
                    let r = (1.5 + d * 2.5) * (1.0 + pulse * 0.3);
                    let a = (0.4 + d * 0.5) * twinkle;
                    painter.circle_filled(pos, r * 3.2, alpha(col, a * 0.15));
                    painter.circle_filled(pos, r * 1.6, alpha(col, a * 0.38));
                    painter.circle_filled(
                        pos,
                        r * 0.72,
                        alpha(Color32::from_rgb(255, 245, 200), a),
                    );
                }
                "snow_galaxy" => {
                    let col = match i % 4 {
                        0 => Color32::from_rgb(185, 210, 255),
                        1 => Color32::from_rgb(235, 205, 255),
                        2 => Color32::from_rgb(255, 242, 210),
                        _ => Color32::WHITE,
                    };
                    let r = 0.9 + d * 1.9;
                    let a = (0.25 + d * 0.65) * twinkle;
                    painter.circle_filled(pos, r * 2.4, alpha(col, a * 0.14));
                    painter.circle_filled(pos, r * 0.75, alpha(col, a));
                }
                _ => {}
            }
        }

        // Shooting stars for galaxy mode
        for s in &self.stars {
            let k = 1.0 - (s.life / s.max_life);
            let head = Pos2::new(
                rect.left() + s.x * rect.width(),
                rect.top() + s.y * rect.height(),
            );
            let tail = Pos2::new(
                head.x - s.vx * rect.width() * 0.24,
                head.y - s.vy * rect.height() * 0.24,
            );
            painter.line_segment(
                [tail, head],
                Stroke::new(3.2 * k, alpha(Color32::from_rgb(160, 210, 255), k * 0.28)),
            );
            painter.line_segment(
                [tail, head],
                Stroke::new(1.3 * k, alpha(Color32::WHITE, k * 0.92)),
            );
            painter.circle_filled(head, 2.8 * k, alpha(Color32::WHITE, k * 0.95));
        }
    }

    fn draw_gpu_neon_wave(
        &self,
        painter: &egui::Painter,
        origin: Pos2,
        cell_w: f32,
        cell_h: f32,
        cols: usize,
        wave_top: usize,
        wave_rows: usize,
        t: f32,
        accent: Color32,
    ) {
        if !self.app.on("wave_enabled") || wave_rows == 0 || cols < 12 || (self.app.lyrics_only && self.app.menu == Menu::Closed) {
            return;
        }
        let x0 = origin.x + 3.0 * cell_w;
        let x1 = origin.x + (cols - 3) as f32 * cell_w;
        let y_top = origin.y + wave_top as f32 * cell_h;
        let y_bot = origin.y + (wave_top + wave_rows) as f32 * cell_h;
        let band_w = (x1 - x0).max(1.0);
        let band_h = (y_bot - y_top).max(1.0);
        let base_y = y_bot - 2.0;

        // Subtle glowing baseline
        painter.line_segment(
            [Pos2::new(x0, base_y), Pos2::new(x1, base_y)],
            Stroke::new(1.2, alpha(accent, 0.35)),
        );

        let bar_count = 48usize.min((band_w / 7.0) as usize).max(16);
        let gap = (band_w * 0.008).clamp(2.0, 4.5);
        let bar_w = ((band_w - gap * (bar_count as f32 - 1.0)) / bar_count as f32).max(2.0);
        let half = bar_count / 2;

        // Mirror symmetrically from center like classic CMD spectrum
        let is_theme_custom = self.app.preview_theme().is_none();
        for i in 0..bar_count {
            let dist = if i < half { half - 1 - i } else { i - half };
            let norm_d = dist as f32 / (half.max(1) as f32);
            let bin = ((norm_d * 31.0).round() as usize).min(31);
            let raw = self.smooth_bars[bin];
            let peak = self.smooth_peaks[bin];

            // Gentle idle shimmer when paused or silent so neon feels alive
            let idle = if self.app.playing() {
                0.0
            } else {
                0.04 + 0.03 * (t * 2.2 - norm_d * 4.5).sin().abs()
            };
            let val = (raw + idle).clamp(0.0, 1.0);
            let h = (val * (band_h - 4.0)).max(2.0);
            let bx = x0 + i as f32 * (bar_w + gap);
            let by = base_y - h;

            let hue = (norm_d * 0.52 + t * 0.09).rem_euclid(1.0);
            let bar_col = if is_theme_custom {
                hsv_rgb(0.55 + hue * 0.45, 0.88, 1.0)
            } else {
                let shimmer = 0.5 + 0.5 * (norm_d * 6. - t * 1.6).cos();
                mix(stage::neon(accent), accent, 0.15 + 0.55 * shimmer + 0.3 * val)
            };
            let tip_col = mix(bar_col, Color32::WHITE, 0.52);
            let bar_rect = Rect::from_min_max(Pos2::new(bx, by), Pos2::new(bx + bar_w, base_y));

            // 1. Multi-layer soft neon outer glow (impossible in CMD!)
            if h > 3.0 {
                painter.rect_filled(
                    bar_rect.expand2(Vec2::new(3.5, 2.5)),
                    CornerRadius::same(4),
                    alpha(bar_col, 0.10 + val * 0.10),
                );
                painter.rect_filled(
                    bar_rect.expand2(Vec2::new(1.8, 1.2)),
                    CornerRadius::same(3),
                    alpha(bar_col, 0.22 + val * 0.14),
                );
            }

            // 2. Crisp rounded main neon bar
            if is_theme_custom {
                painter.rect_filled(bar_rect, CornerRadius::same(2), alpha(bar_col, 0.92));
            } else {
                let mut mesh = egui::Mesh::default();
                let foot = mix(stage::neon(accent), Color32::BLACK, 0.25);
                for (fraction, color) in [(0., foot), (0.55, bar_col), (1., mix(bar_col, tip_col, 0.6))] {
                    let y = base_y - h * fraction;
                    mesh.colored_vertex(Pos2::new(bx, y), color);
                    mesh.colored_vertex(Pos2::new(bx + bar_w, y), color);
                }
                for j in [0, 2] {
                    mesh.add_triangle(j, j+1, j+2);
                    mesh.add_triangle(j+2, j+1, j+3);
                }
                painter.add(mesh);
            }

            // 3. Bright top highlight cap inside bar
            let hi_h = (h * 0.28).clamp(1.5, 7.0);
            let hi_rect = Rect::from_min_max(
                Pos2::new(bx, by),
                Pos2::new(bx + bar_w, (by + hi_h).min(base_y)),
            );
            painter.rect_filled(hi_rect, CornerRadius::same(2), alpha(tip_col, 0.95));

            // 4. Smooth vertical gradient mirror reflection fading downward below baseline
            let ref_h = (h * 0.30).clamp(1.5, 11.0);
            let mut ref_mesh = egui::Mesh::default();
            let top_ref = alpha(bar_col, 0.25 + val * 0.08);
            let bot_ref = alpha(bar_col, 0.0);
            let ry0 = base_y + 1.2;
            let ry1 = ry0 + ref_h;
            ref_mesh.colored_vertex(Pos2::new(bx, ry0), top_ref);
            ref_mesh.colored_vertex(Pos2::new(bx + bar_w, ry0), top_ref);
            ref_mesh.colored_vertex(Pos2::new(bx, ry1), bot_ref);
            ref_mesh.colored_vertex(Pos2::new(bx + bar_w, ry1), bot_ref);
            ref_mesh.add_triangle(0, 1, 2);
            ref_mesh.add_triangle(2, 1, 3);
            painter.add(ref_mesh);

            // 5. Floating glowing Peak-Hold cap
            if peak > 0.04 {
                let py = (base_y - peak * (band_h - 4.0)).clamp(y_top, base_y - 2.0);
                let p_rect =
                    Rect::from_min_max(Pos2::new(bx, py - 2.0), Pos2::new(bx + bar_w, py + 0.8));
                painter.rect_filled(
                    p_rect.expand(2.0),
                    CornerRadius::same(2),
                    alpha(if is_theme_custom { rgb(0xffe082) } else { bar_col }, 0.26),
                );
                painter.rect_filled(
                    p_rect,
                    CornerRadius::same(1),
                    if is_theme_custom { rgb(0xffeeaf) } else { tip_col },
                );
            }
        }
    }

    fn process_input(&mut self, ctx: &egui::Context, cols: usize, rows: usize) {
        let editing = self.app.menu == Menu::Songs && rows >= 24 && !self.app.show_help
            && self.app.job.is_none() && self.app.song_modal == SongModal::None;
        let events = ctx.input(|i| i.events.clone());
        let mut moved = false;
        let mut navigating = false;
        for ev in events {
            match &ev {
                Event::PointerMoved(_) => moved = true,
                Event::Key { pressed: true, .. } | Event::MouseWheel { .. } => navigating = true,
                _ => {}
            }
            match ev {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    if editing && matches!(key, Key::Backspace | Key::Delete | Key::ArrowLeft
                        | Key::ArrowRight | Key::Space | Key::Home | Key::End) {
                        continue;
                    }
                    handle_egui_key(
                        &mut self.app,
                        key,
                        modifiers.shift,
                        modifiers.ctrl || modifiers.command,
                        modifiers.alt,
                    );
                }
                Event::Text(text) => {
                    if self.app.job.is_some() || self.app.song_modal != SongModal::None {
                        continue;
                    }
                    if self.app.menu == Menu::Songs {
                        if editing { continue; }
                        for ch in text.chars() {
                            if !ch.is_control() && ch != ' ' {
                                self.app.action(Action::SearchInput(ch));
                            }
                        }
                    } else if self.app.show_help {
                        if text == "?" {
                            self.app.action(Action::Help);
                        }
                    } else {
                        for ch in text.chars() {
                            match ch {
                                '!' => self.app.action(Action::SavePreset(0)),
                                '@' => self.app.action(Action::SavePreset(1)),
                                '#' => self.app.action(Action::SavePreset(2)),
                                '$' => self.app.action(Action::SavePreset(3)),
                                '%' => self.app.action(Action::SavePreset(4)),
                                '?' => self.app.action(Action::Help),
                                '{' => self.app.action(Action::Offset(-0.05)),
                                '}' => self.app.action(Action::Offset(0.05)),
                                _ => {}
                            }
                        }
                    }
                }
                Event::Paste(text) if rows < 24 && self.app.menu == Menu::Songs => {
                    let room = 128usize.saturating_sub(self.app.song_query.chars().count());
                    self.app.song_query.extend(text.chars().filter(|ch| !ch.is_control()).take(room));
                    self.app.reset_song_results();
                }
                Event::MouseWheel { unit, delta, .. } => {
                    let movement = match unit {
                        egui::MouseWheelUnit::Point => delta.y / 24.,
                        egui::MouseWheelUnit::Line => delta.y,
                        egui::MouseWheelUnit::Page => delta.y * 4.,
                    };
                    if self.scroll_accum * movement < 0. {
                        self.scroll_accum = 0.;
                    }
                    self.scroll_accum += movement;
                    let steps = self.scroll_accum.trunc() as i32;
                    if steps != 0 {
                        self.scroll_accum -= steps as f32;
                        let n = steps.abs().min(4);
                        for _ in 0..n {
                            if steps > 0 {
                                self.app.action(Action::Up);
                            } else {
                                self.app.action(Action::Down);
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        let (hover_pos, primary_click, secondary_click, primary_down) = ctx.input(|i| {
            (
                i.pointer.hover_pos().or(i.pointer.interact_pos()),
                i.pointer.primary_clicked(),
                i.pointer.secondary_clicked(),
                i.pointer.primary_down(),
            )
        });
        if navigating {
            self.app.hover = None;
        }
        if !primary_click && !secondary_click && !primary_down && (!moved || navigating) {
            return;
        }
        if let Some(pos) = hover_pos {
            // Do not pass clicks/hovers on the 3 upward pop-up camera window buttons down into the CMD grid
            if self.last_grid_rect.is_positive() {
                let (centers, mod_w, slot_y) = glass::popup_slot_centers(self.last_grid_rect);
                let in_popup = (0..3).any(|i| {
                    (pos.x - centers[i]).abs() <= mod_w * 0.5 + 4.
                        && pos.y >= (slot_y - TOP_CAM_HEADROOM).max(0.0)
                        && pos.y <= slot_y + (self.tabs[i].lift * 30. + 4.).max(14.)
                });
                if in_popup {
                    return;
                }
            }
            if let Some((cx, cy)) = self.cell_at(pos) {
                let drag = primary_down && !primary_click;
                pointer(
                    &mut self.app,
                    cols,
                    rows,
                    cx,
                    cy,
                    primary_click,
                    secondary_click,
                    drag,
                );
            }
        }
    }

    fn sync_window_size(&mut self, ctx: &egui::Context) {
        if self.app.resize_requested.take().is_some() {
            let mut base = preferred_size(&self.app);
            if let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) {
                base *= (monitor.x * 0.96 / base.x)
                    .min((monitor.y * 0.90 - TOP_CAM_HEADROOM) / base.y)
                    .min(1.);
            }
            let size = Vec2::new(base.x, base.y + TOP_CAM_HEADROOM);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        }
    }
}

impl eframe::App for Studio {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        if let (Some(fx), Some(gl)) = (self.post.take(), gl) { fx.release(gl); }
        if let (Some(fx),Some(gl)) = (self.backdrop.take(),gl) { fx.release(gl); }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render(ui);
    }
}
impl Studio {
    fn render(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let dt = self.last_frame.elapsed().as_secs_f32().clamp(0.001, 0.08);
        self.last_frame = Instant::now();

        self.app.tick();
        if self.app.quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        if ctx.input(|i| i.viewport().minimized == Some(true)) {
            ctx.request_repaint_after(Duration::from_millis(150));
            return;
        }
        self.sync_window_size(&ctx);
        let (cols, rows) = self.grid_dims();
        let aspect = self.app.aspect();
        let toggle = ctx.input(|i| i.key_pressed(Key::F10));
        if toggle {
            self.options = !self.options;
        }
        if self.options {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.options = false;
            }
        } else if !toggle {
            self.process_input(&ctx, cols, rows);
        }
        dialogs::handle_requests(&mut self.app);
        sync_scroll(&mut self.app, rows);

        let elapsed = self.start.elapsed().as_secs_f32();
        self.menu_motion.update(&self.app, elapsed);
        self.edge_time += dt * self.app.edge_speed();
        let count = stage::count(&self.app);

        if count != self.particles.len() {
            self.particles = (0..count).map(Particle::seed).collect();
        }
        self.update_fx(dt, elapsed);

        // Draw exact CMD layout WITHOUT coarse ASCII particles (we render GPU particles instead!)
        let frame = Frame::draw_gui(&self.app, cols, rows, elapsed);
        let (wave_top, wave_rows) = wave_band(&self.app, rows);
        let replace_wave_with_gpu =
            self.app.on("wave_enabled") && wave_rows > 0
                && !(self.app.lyrics_only && self.app.menu == Menu::Closed);

        let default_bg = stage::background(&self.app);
        let original_bg = self.app.preview_theme().map(|theme| theme.colors[0]);
        let look = Look::read(&self.app);
        let accent = look.accent(&self.app);
        post::begin(&ctx, &self.app, look, self.post.clone());
        let pulse = if self.app.playing() && self.app.reactive() {
            self.app.pulse().clamp(0.0, 1.0)
        } else {
            0.0
        };
        let bass = if self.app.playing() && self.app.reactive() {
            self.app.reaction.bass.clamp(0.0, 1.0)
        } else {
            0.0
        };

        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

        egui::CentralPanel::default()
            .frame(EguiFrame::new().fill(if maximized { default_bg } else { Color32::TRANSPARENT }))
            .show(ui, |ui| {
                let area = ui.available_rect_before_wrap();
                let painter = ui.painter_at(area);

                // Zero outer padding on Left/Right/Bottom; top headroom is clipped away by Win32 SetWindowRgn
                // except where a pop-up camera button rises UPWARD above the top neon border!
                let cam_headroom = if !maximized && area.height() >= 340.0 {
                    TOP_CAM_HEADROOM
                } else {
                    0.0
                };
                let avail_w = area.width().max(1.0);
                let avail_h = (area.height() - cam_headroom).max(1.0);
                // Fit the stage first, so rounding the text columns never changes its ratio.
                let grid_w = avail_w.min(avail_h * aspect);
                let grid_h = grid_w / aspect;
                let cell_w = grid_w / cols as f32;
                let cell_h = grid_h / rows as f32;
                let origin = Pos2::new(
                    area.left() + (area.width() - grid_w) * 0.5,
                    area.top() + cam_headroom + (avail_h - grid_h) * 0.5,
                );
                let scale = ctx.pixels_per_point();
                let snap = |point: Pos2| {
                    area.min + ((point - area.min) * scale).round() / scale
                };
                let grid_rect = Rect::from_min_max(snap(origin), snap(origin + Vec2::new(grid_w, grid_h)));
                // Pixel snapping belongs to the outer shell. Keep the content and
                // pointer grid at the exact aspect ratio selected by the user.
                self.last_grid_rect = Rect::from_min_size(origin, Vec2::new(grid_w, grid_h));
                self.last_cell = Vec2::new(cell_w, cell_h);

                let chassis = glass::chassis(grid_rect);
                if !maximized {
                    painter.rect_filled(grid_rect, (glass::corner_radius(chassis) + 1.2).round() as u8, default_bg);
                }

                let bg_mode = self.app.cfg["studio_bg"].as_u64().unwrap_or(0);
                let has_shader = {
                    let shader = self.backdrop.as_ref().filter(|_| bg_mode != 0 && stage::value(&self.app, "studio_light") > 0.);
                    if let Some(fx) = shader {
                        fx.paint(&painter, area, grid_rect, accent, elapsed, pulse + bass*0.35, stage::value(&self.app, "studio_light"));
                    }
                    shader.is_some()
                };

                let menu_status_row = if self.app.menu != Menu::Closed && rows >= 30 {
                    wave_top.saturating_sub(2)
                } else {
                    wave_top.saturating_sub(1)
                };
                if self.app.menu != Menu::Closed || self.app.show_help {
                    // Align left/right edges with Control Deck (`1.45 * cell_w`) and give symmetric top/bottom inner padding!
                    let menu_bot = if self.app.show_help {
                        cell_h * (wave_top as f32 - 0.18)
                    } else {
                        cell_h * (menu_status_row as f32 + 1.44)
                    };
                    let menu_rect = Rect::from_min_max(
                        origin + Vec2::new(1.45 * cell_w, 1.56 * cell_h),
                        Pos2::new(origin.x + grid_w - 1.45 * cell_w, origin.y + menu_bot),
                    );
                    let shift = self.menu_motion.offset(cell_h);
                    glass::panel(&painter, menu_rect.translate(shift), default_bg, accent, cell_h * 0.62);
                    self.menu_motion.last_panel = Some(menu_rect);
                }

                // Layer 2: Original CMD Frame Cell backgrounds (restored 100%!) ──
                for y in 0..rows {
                    let row_top = origin.y + y as f32 * cell_h;
                    let mut x = 0;
                    while x < cols {
                        let bg = frame.bg_at(y * cols + x);
                        if bg == 0 || rgb(bg) == default_bg || Some(bg) == original_bg {
                            x += 1;
                            continue;
                        }
                        let mut x_end = x + 1;
                        while x_end < cols && frame.bg_at(y * cols + x_end) == bg {
                            x_end += 1;
                        }
                        let r = Rect::from_min_max(
                            Pos2::new(origin.x + x as f32 * cell_w, row_top),
                            Pos2::new(origin.x + x_end as f32 * cell_w, row_top + cell_h + 0.5),
                        );
                        let mut opacity = 0.87;
                        if frame.selected_row == Some(y) {
                            let id = egui::Id::unique("menu_selection");
                            let y_anim = if self.app.on("reduce_motion") { y as f32 } else { ctx.animate_value_with_time(id, y as f32, 0.105) };
                            let offset = (y_anim - y as f32).clamp(-1., 1.);
                            painter.rect_filled(r.translate(Vec2::new(0., offset * cell_h)).shrink(0.6),
                                (cell_h * 0.24) as u8, alpha(accent, 0.12 * offset.abs()));
                            opacity = 0.52 - 0.24 * offset.abs();
                            painter.rect_stroke(r.shrink(0.5), (cell_h * 0.24) as u8,
                                Stroke::new(1., alpha(stage::neon(accent), 0.75)), egui::StrokeKind::Inside);
                        }
                        painter.rect_filled(r.shrink(0.6), (cell_h*0.24) as u8, alpha(look.adjust(rgb(bg), true), opacity));
                        x = x_end;
                    }
                }

                // ── Layer 3: Centered Song Title + 3 Motorized Pop-Out Camera Window Controls (—  —  —) ──
                let (slot_centers, mod_w, _) = glass::popup_slot_centers(grid_rect);
                let title_right_limit = slot_centers[0] - mod_w * 0.5 - 6.0;
                let title_gap = if !self.app.lyrics_only || self.app.menu != Menu::Closed {
                    Some(glass::title(
                        &painter,
                        grid_rect,
                        &self.app,
                        accent,
                        elapsed,
                        cell_h,
                        title_right_limit,
                    ))
                } else {
                    None
                };

                let mut top_gaps = Vec::with_capacity(4);
                if let Some(tg) = title_gap {
                    top_gaps.push(tg);
                }
                for &cx in &slot_centers {
                    top_gaps.push((cx - mod_w * 0.5 - 1.4, cx + mod_w * 0.5 + 1.4));
                }

                // ── Layer 4: Chasing Neon Border & 3-Layer Bokeh GPU Particles ──
                stage::lights(
                    &painter,
                    grid_rect,
                    &self.app,
                    elapsed,
                    self.edge_time,
                    accent,
                    pulse,
                    &top_gaps,
                    has_shader,
                );
                let mut dust = painter.with_clip_rect(grid_rect.shrink2(Vec2::new(5.,cell_h*1.26)));
                dust.set_opacity(if self.app.menu == Menu::Closed { 0.56 } else { 0.18 });
                self.draw_gpu_particles(
                    &dust,
                    grid_rect,
                    elapsed,
                    accent,
                    pulse,
                );
                let top = if self.app.lyrics_only { 0.0 } else { 2.0 };
                let bottom = if self.app.lyrics_only {
                    rows - 2
                } else {
                    wave_top.saturating_sub(1)
                };
                let inset = if aspect < 1. && self.app.staff_visible() { 1.75 } else { 3. };
                stage::draw(
                    &painter,
                    Rect::from_min_max(
                        origin + Vec2::new(inset * cell_w, cell_h * top),
                        origin + Vec2::new(grid_w - inset * cell_w, cell_h * bottom as f32),
                    ),
                    &self.app,
                    accent,
                    elapsed,
                );

                // ── Layer 5: High-resolution GPU Neon Spectrum Wave (same exact slot!) ──
                if replace_wave_with_gpu {
                    self.draw_gpu_neon_wave(
                        &painter, origin, cell_w, cell_h, cols, wave_top, wave_rows, elapsed,
                        accent,
                    );
                }

                stage::controls(&painter, &frame, &self.app, origin, self.last_cell, accent);

                // ── Layer 6: Original CMD Foreground Glyphs + soft neon halo on bold lyrics (restored 100%!) ──
                let font_size = (cell_h * 0.80).min(cell_w * 1.56).max(3.0);
                let grid_font = FontId::monospace(font_size);
                let menu_font = post::font(&painter, font_size);
                let mut menu_painter = painter.clone();
                let motion = &mut self.menu_motion;
                let shift = motion.offset(cell_h);
                if self.app.menu == Menu::Closed && !self.app.show_help {
                    if motion.progress < 1. {
                        if let Some(rect) = motion.last_panel {
                            menu_painter.set_opacity(1. - motion.progress);
                            let out = Vec2::new(0., -cell_h * motion.progress * 0.5);
                            menu_painter.rect_filled(rect.translate(out), (cell_h*0.62) as u8, default_bg);
                            for line in &motion.last_lines {
                                glass::menu_line(&menu_painter, line, origin+out, self.last_cell, accent, false);
                            }
                        }
                    } else {
                        motion.last_panel = None;
                        motion.last_lines.clear();
                    }
                }
                menu_painter.set_opacity(0.26 + 0.74 * motion.progress);
                motion.scrollbar(&painter, &frame, origin, self.last_cell, elapsed, accent);
                let mut last_ink = None;
                let mut buf = [0u8; 4];

                for y in 0..rows {
                    let cy = origin.y + y as f32 * cell_h + cell_h * 0.5;
                    let row_base = y * cols;
                    let menu_line = frame.menu_text.iter().find(|line| line.row == y);
                    if let Some(line) = menu_line {
                        glass::menu_line(&menu_painter, line, origin + shift, self.last_cell, accent, frame.selected_row == Some(y));
                    }
                    let in_wave_row =
                        replace_wave_with_gpu && y >= wave_top && y < wave_top + wave_rows;

                    for x in 0..cols {
                        // Skip inner ASCII spectrum bars since GPU neon wave fills this exact region
                        if in_wave_row && x >= 3 && x < cols - 3 {
                            continue;
                        }
                        if y == 0 && title_gap.is_some() { continue; }
                        if menu_line.is_some_and(|line| (2..line.end).contains(&x)) { continue; }
                        let (ch, c) = frame.cells[row_base + x];
                        if ch == '\0' || ch == ' ' {
                            continue;
                        }
                        let wide = x + 1 < cols && frame.cells[row_base + x + 1].0 == '\0';
                        // Keep menu scrollbar (`x == cols - 2`) tucked cleanly inside `menu_rect` (`1.45 * cell_w`)
                        let sb_nudge = if self.app.menu != Menu::Closed
                            && !self.app.show_help
                            && x == cols.saturating_sub(2)
                            && matches!(ch, '▲' | '▼' | '█' | '│')
                        {
                            -0.28 * cell_w
                        } else {
                            0.0
                        };
                        let cx = origin.x + (x as f32 + if wide { 1.0 } else { 0.5 }) * cell_w + sb_nudge;
                        let glyph_font = if self.app.menu != Menu::Closed && ch.is_alphanumeric() {
                            &menu_font
                        } else { &grid_font };
                        let col = match last_ink {
                            Some((prev, color)) if prev == c => color,
                            _ => {
                                let color = look.adjust(rgb(c), false);
                                last_ink = Some((c, color));
                                color
                            }
                        };
                        let is_bold = c & BOLD_FLAG != 0;
                        let s = ch.encode_utf8(&mut buf);

                        // Soft neon bloom behind bold characters in stage region
                        if is_bold && y >= 2 && y < wave_top && self.app.menu == Menu::Closed && self.app.job.is_none() {
                            painter.circle_filled(
                                Pos2::new(cx, cy),
                                cell_h * 0.42,
                                alpha(col, 0.08 + pulse * 0.07),
                            );
                        }

                        if is_bold {
                            painter.text(
                                Pos2::new(cx + 0.55, cy),
                                Align2::CENTER_CENTER,
                                &*s,
                                glyph_font.clone(),
                                col,
                            );
                        }
                        painter.text(
                            Pos2::new(cx, cy),
                            Align2::CENTER_CENTER,
                            &*s,
                            glyph_font.clone(),
                            col,
                        );
                    }
                }
                if self.app.menu == Menu::Songs && self.app.job.is_none() && !self.app.show_help
                    && self.app.song_modal == SongModal::None && rows >= 24 {
                    search::draw(ui, &mut self.app, grid_rect, self.last_cell, accent, default_bg, self.options);
                }

                if self.app.menu != Menu::Closed {
                    self.menu_motion.last_lines = frame.menu_text;
                }
                // Verify real OS cursor when a pop-up tab is extended so fast mouse-leave always retracts cleanly,
                // while never false-triggering when another window covers ours!
                let os_cursor = self.verified_os_cursor(&ctx, area);

                // Draw the 3 motorized upward pop-up camera window buttons ON TOP of all stage/menu layers!
                let (win_cmd, tab_rects, cam_hovered) = glass::popup_window_controls(
                    &ctx,
                    &painter,
                    area,
                    grid_rect,
                    default_bg,
                    accent,
                    pulse,
                    dt,
                    maximized,
                    os_cursor,
                    &mut self.tabs,
                );
                if self.app.active_border_idx() != 9 && !(self.app.lyrics_only && self.app.menu == Menu::Closed) {
                    post::rim(&painter, chassis, glass::corner_radius(chassis), accent, Some(&top_gaps));
                }
                post::bloom(&painter, area, pulse);
                self.update_window_region(area, grid_rect, &tab_rects, maximized);

                if let Some(cmd) = win_cmd {
                    match cmd {
                        glass::WindowCmd::Minimize => {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                        glass::WindowCmd::ToggleMaximize => {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                        }
                        glass::WindowCmd::Close => {
                            self.app.quit = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                }
                self.handle_frameless_chrome(&ctx, chassis, cell_h, slot_centers[0] - mod_w, cam_hovered, maximized);
            });

        if self.options {
            stage::settings(ui, &mut self.app, &mut self.options, &mut self.bounce_input, &mut self.settings_tab, self.last_grid_rect);
        }
        if !self.options {
            self.bounce_input = None;
        }
        let mut fps = stage::fps(&self.app);
        if !ctx.input(|i| i.focused || i.pointer.hover_pos().is_some()) {
            fps = fps.min(30);
        }
        if self.app.cfg["idle_saver"] != false && !self.app.playing() && !self.options
            && self.app.menu == Menu::Closed && self.app.job.is_none()
            && self.tabs.iter().all(|tab| tab.lift == 0.)
            && !ctx.input(|i| i.pointer.any_down() || i.pointer.delta() != Vec2::ZERO) {
            fps = fps.min(24);
        }
        let period = Duration::from_secs_f64(1.0 / fps as f64);
        ctx.request_repaint_after(period.saturating_sub(self.last_frame.elapsed()));
    }

    /// Returns verified cursor position in egui logical points: never triggers when covered by another window,
    /// and immediately detects cursor leaving a popped-up camera tab onto the desktop.
    fn verified_os_cursor(&self, ctx: &egui::Context, area: Rect) -> Option<Pos2> {
        let egui_pos = ctx.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
        if self.hwnd == 0 {
            return egui_pos;
        }
        let any_lifted = self.tabs.iter().any(|v| v.lift > 0.01);
        if egui_pos.is_none() && !any_lifted {
            return None;
        }
        unsafe {
            let mut rc = WinRect::default();
            let mut pt = WinPoint::default();
            if GetClientRect(self.hwnd, &mut rc) == 0 || GetCursorPos(&mut pt) == 0 {
                return egui_pos;
            }
            if ScreenToClient(self.hwnd, &mut pt) == 0 {
                return egui_pos;
            }
            let pw = (rc.right - rc.left).max(1) as f32;
            let ph = (rc.bottom - rc.top).max(1) as f32;
            let lx = area.left() + (pt.x as f32 / pw) * area.width();
            let ly = area.top() + (pt.y as f32 / ph) * area.height();
            Some(Pos2::new(lx, ly))
        }
    }

    /// Dynamically clips the OS HWND tightly to the rounded neon border UNION any upward-protruding pop-up camera tabs!
    /// Eliminates 100% of leftover outer borders/margins while allowing the 3 tabs to physically pop UP above the app!
    fn update_window_region(
        &mut self,
        area: Rect,
        grid_rect: Rect,
        tab_rects: &[Option<Rect>; 3],
        maximized: bool,
    ) {
        if self.hwnd == 0 || !area.is_positive() || !grid_rect.is_positive() {
            return;
        }
        unsafe {
            if maximized {
                let key = (true, [0; 5], [(0, 0, 0, 0); 3]);
                if self.last_rgn_key != Some(key) {
                    SetWindowRgn(self.hwnd, 0, 1);
                    self.last_rgn_key = Some(key);
                }
                return;
            }

            let mut rc = WinRect::default();
            if GetClientRect(self.hwnd, &mut rc) == 0 {
                return;
            }
            let pw = (rc.right - rc.left).max(1) as f32;
            let ph = (rc.bottom - rc.top).max(1) as f32;
            let sx = pw / area.width().max(1.0);
            let sy = ph / area.height().max(1.0);

            // Clip right on the outer edge of `grid_rect` (where `q = grid_rect.shrink(1.2)` draws the glowing neon border!)
            let gx0 = ((grid_rect.left() - area.left()) * sx).round() as i32;
            let gy0 = ((grid_rect.top() - area.top()) * sy).round() as i32;
            let gx1 = ((grid_rect.right() - area.left()) * sx).round() as i32;
            let gy1 = ((grid_rect.bottom() - area.top()) * sy).round() as i32;

            let corner_pts = glass::corner_radius(glass::chassis(grid_rect)) + 1.2;
            let corner_d = ((corner_pts * 2.0) * sx.min(sy)).round() as i32;

            let mut phys_tabs = [(0, 0, 0, 0); 3];
            for (i, tr) in tab_rects.iter().enumerate() {
                if let Some(r) = tr {
                    phys_tabs[i] = (
                        ((r.left() - area.left()) * sx).floor() as i32,
                        ((r.top() - area.top()) * sy).floor() as i32,
                        ((r.right() - area.left()) * sx).ceil() as i32,
                        ((r.bottom() - area.top()) * sy).ceil() as i32,
                    );
                }
            }

            let key = (false, [gx0, gy0, gx1, gy1, corner_d], phys_tabs);
            if self.last_rgn_key == Some(key) {
                return;
            }

            let main_rgn = CreateRoundRectRgn(gx0, gy0, gx1 + 1, gy1 + 1, corner_d, corner_d);
            if main_rgn == 0 {
                return;
            }

            let tab_d = (2. * (glass::TAB_RADIUS + glass::TAB_MARGIN) * sx.min(sy)).round().max(6.0) as i32;
            for &(tx0, ty0, tx1, ty1) in &phys_tabs {
                if tx1 > tx0 && ty1 > ty0 {
                    let tab_rgn = CreateRoundRectRgn(tx0, ty0, tx1 + 1, ty1 + 1, tab_d, tab_d);
                    if tab_rgn != 0 {
                        // RGN_OR = 2; temporary tab_rgn must be deleted after combining
                        CombineRgn(main_rgn, main_rgn, tab_rgn, 2);
                        DeleteObject(tab_rgn);
                    }
                }
            }

            // Windows takes ownership of `main_rgn` on success; only delete if SetWindowRgn fails.
            if SetWindowRgn(self.hwnd, main_rgn, 1) == 0 {
                DeleteObject(main_rgn);
            } else {
                self.last_rgn_key = Some(key);
            }
        }
    }

    /// Drag top border to move window, double-click top border to maximize/restore, and drag 8 edges/corners to resize.
    fn handle_frameless_chrome(
        &mut self,
        ctx: &egui::Context,
        chassis: Rect,
        cell_h: f32,
        popup_left: f32,
        cam_hovered: bool,
        maximized: bool,
    ) {
        if cam_hovered || self.options || !chassis.is_positive() {
            return;
        }
        let (pos, pressed, clicked) = ctx.input(|i| {
            (
                i.pointer.hover_pos().or(i.pointer.interact_pos()),
                i.pointer.primary_pressed(),
                i.pointer.primary_clicked(),
            )
        });
        let Some(p) = pos else { return };

        // 1. 8-way perimeter resize (when not maximized)
        if !maximized {
            let grab = 7.;
            let corner = glass::corner_radius(chassis).clamp(12., 18.);
            let outer = chassis.expand(grab);
            if outer.contains(p) {
                let l = (p.x - chassis.left()).abs();
                let r = (p.x - chassis.right()).abs();
                let t = (p.y - chassis.top()).abs();
                let b = (p.y - chassis.bottom()).abs();
                let diagonal = l.min(r) < corner && t.min(b) < corner;
                let near_l = l <= grab || diagonal && l < corner;
                let near_r = r <= grab || diagonal && r < corner;
                let near_b = b <= grab || diagonal && b < corner;
                // Keep the title band draggable and the LEDs clickable.
                let near_t = (t <= grab && (l <= 22. || r <= 22.)) || diagonal && t < corner;

                use egui::{CursorIcon, ResizeDirection};
                let resize = match (near_l, near_r, near_t, near_b) {
                    (true, _, true, _) => Some((ResizeDirection::NorthWest, CursorIcon::ResizeNwSe)),
                    (_, true, true, _) => Some((ResizeDirection::NorthEast, CursorIcon::ResizeNeSw)),
                    (true, _, _, true) => Some((ResizeDirection::SouthWest, CursorIcon::ResizeNeSw)),
                    (_, true, _, true) => Some((ResizeDirection::SouthEast, CursorIcon::ResizeNwSe)),
                    (true, _, _, _) => Some((ResizeDirection::West, CursorIcon::ResizeHorizontal)),
                    (_, true, _, _) => Some((ResizeDirection::East, CursorIcon::ResizeHorizontal)),
                    (_, _, _, true) => Some((ResizeDirection::South, CursorIcon::ResizeVertical)),
                    (_, _, true, _) => Some((ResizeDirection::North, CursorIcon::ResizeVertical)),
                    _ => None,
                };
                if let Some((dir, icon)) = resize {
                    ctx.set_cursor_icon(icon);
                    let point = chassis.shrink(2.).clamp(p);
                    let ink = Look::read(&self.app).accent(&self.app);
                    let overlay = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("resize_hint")));
                    for (radius, strength) in [(13., 0.06), (8., 0.10), (4., 0.16)] {
                        overlay.circle_filled(point, radius, alpha(ink, strength));
                    }
                    if pressed {
                        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
                    }
                    return;
                }
            }
        }

        // 2. Top border / song-title zone: drag to move window, double-click to maximize/restore
        let drag_band = Rect::from_min_max(
            Pos2::new(chassis.left() + 20.0, chassis.top() - 3.0),
            Pos2::new(popup_left.max(chassis.left() + 36.0), chassis.top() + (cell_h * 1.4).max(18.0)),
        );
        if drag_band.contains(p) {
            if clicked {
                let now = Instant::now();
                if self
                    .last_top_click
                    .is_some_and(|prev| now.duration_since(prev) < Duration::from_millis(320))
                {
                    self.last_top_click = None;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                    return;
                }
                self.last_top_click = Some(now);
            }
            if pressed {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
        }
    }
}

const LYRIC_FONTS: &[(&str, &[u8])] = &[
    ("Be Vietnam Pro SemiBold", include_bytes!("../fonts/BeVietnamPro/BeVietnamPro-600.ttf")),
    ("Nunito ExtraBold", include_bytes!("../fonts/Nunito/Nunito-800.ttf")),
    ("Quicksand Bold", include_bytes!("../fonts/Quicksand/Quicksand-700.ttf")),
    ("Baloo 2 SemiBold", include_bytes!("../fonts/Baloo2/Baloo2-600.ttf")),
    ("Montserrat SemiBold", include_bytes!("../fonts/Montserrat/Montserrat-600.ttf")),
    ("Lora Bold", include_bytes!("../fonts/Lora/Lora-700.ttf")),
    ("Dancing Script Bold", include_bytes!("../fonts/DancingScript/DancingScript-700.ttf")),
    ("Roboto Condensed Bold", include_bytes!("../fonts/RobotoCondensed/RobotoCondensed-700.ttf")),
    ("Inter SemiBold", include_bytes!("../fonts/Inter/Inter-600.ttf")),
    ("Manrope Bold", include_bytes!("../fonts/Manrope/Manrope-700.ttf")),
    ("Lexend SemiBold", include_bytes!("../fonts/Lexend/Lexend-600.ttf")),
    ("Nunito Sans Bold", include_bytes!("../fonts/NunitoSans/NunitoSans-700.ttf")),
    ("Cabin SemiBold", include_bytes!("../fonts/Cabin/Cabin-600.ttf")),
    ("Barlow SemiBold", include_bytes!("../fonts/Barlow/Barlow-600.ttf")),
    ("Oswald SemiBold", include_bytes!("../fonts/Oswald/Oswald-600.ttf")),
    ("Saira SemiBold", include_bytes!("../fonts/Saira/Saira-600.ttf")),
    ("Bricolage Grotesque Bold", include_bytes!("../fonts/BricolageGrotesque/BricolageGrotesque-700.ttf")),
    ("Playfair Display Bold", include_bytes!("../fonts/PlayfairDisplay/PlayfairDisplay-700.ttf")),
    ("Merriweather Bold", include_bytes!("../fonts/Merriweather/Merriweather-700.ttf")),
    ("Pacifico", include_bytes!("../fonts/Pacifico/Pacifico-400.ttf")),
    ("Lobster", include_bytes!("../fonts/Lobster/Lobster-400.ttf")),
    ("Patrick Hand", include_bytes!("../fonts/PatrickHand/PatrickHand-400.ttf")),
];

fn setup_console_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let family = fonts.families.entry(FontFamily::Monospace).or_default();

    let primary_candidates = [
        ("cascadia_mono", r"C:\Windows\Fonts\CascadiaMono.ttf"),
        ("consolas", r"C:\Windows\Fonts\consola.ttf"),
        ("lucida_console", r"C:\Windows\Fonts\lucon.ttf"),
        ("courier_new", r"C:\Windows\Fonts\cour.ttf"),
    ];
    for (name, path) in primary_candidates {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
            family.insert(0, name.to_owned());
            break;
        }
    }

    let fallback_candidates = [
        ("segoe_symbol", r"C:\Windows\Fonts\seguisym.ttf"),
        ("segoe_ui", r"C:\Windows\Fonts\segoeui.ttf"),
        ("arial_uni", r"C:\Windows\Fonts\arial.ttf"),
    ];
    for (name, path) in fallback_candidates {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
            family.push(name.to_owned());
        }
    }

    if fonts.font_data.contains_key("segoe_ui") {
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe_ui".into());
    }
    if fonts.font_data.contains_key("segoe_symbol") {
        fonts.families.entry(FontFamily::Proportional).or_default().push("segoe_symbol".into());
    }
    for &(name, bytes) in LYRIC_FONTS {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
        let mut faces = fonts.families[&FontFamily::Proportional].clone();
        faces.insert(0, name.into());
        fonts.families.insert(FontFamily::Name(name.into()), faces);
    }
    fonts.font_data.insert("Bravura".into(), Arc::new(FontData::from_static(include_bytes!("../assets/Bravura.otf"))));
    fonts.families.insert(FontFamily::Name("Bravura".into()), vec!["Bravura".into()]);
    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result<()> {
    if env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--bench-glass")) {
        return benchmark::run();
    }
    let app_probe = App::new(root());
    let initial_size = window_os_size(&app_probe);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Music Studio Glass")
            .with_decorations(false)
            .with_transparent(true)
            .with_inner_size(initial_size)
            .with_min_inner_size([320.0, 260.0]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "Music Studio Glass",
        options,
        Box::new(|cc| {
            let mut studio = Studio::new(&cc.egui_ctx, app_probe);
            if let Ok(wh) = cc.window_handle() {
                if let RawWindowHandle::Win32(h) = wh.as_raw() {
                    studio.hwnd = h.hwnd.get();
                }
            }
            studio.backdrop = cc.gl.as_ref().and_then(|gl| glass::Backdrop::new(gl).ok()).map(Arc::new);
            studio.post = cc.gl.as_ref().and_then(|gl| post::Gpu::new(gl)
                .map_err(|err| eprintln!("Glass GPU: {err}")).ok()).map(Arc::new);
            Ok(Box::new(studio))
        }),
    )
}

#[test]
fn settings_tabs_render_at_portrait_landscape_and_compact_sizes() {
    let ctx = egui::Context::default();
    let mut s = Studio::new(&ctx, App::new(env::temp_dir().join("glass-tabs-render")));
    s.options = true;
    for (width,height,aspect) in [(405.,720.,"9:16"),(800.,400.,"2:1"),(320.,260.,"Gốc")] {
        s.app.cfg["window_aspect"] = aspect.into();
        let screen = Rect::from_min_size(Pos2::ZERO,Vec2::new(width,height));
        for (tab,_) in stage::TABS {
            s.settings_tab = tab;
            for _ in 0..2 {
                let raw = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
                let output = ctx.run_ui(raw, |ui| s.render(ui));
                assert!(s.options);
                for prim in ctx.tessellate(output.shapes, output.pixels_per_point) {
                    if let egui::epaint::Primitive::Mesh(mesh) = prim.primitive {
                        assert!(mesh.is_valid() && mesh.vertices.iter().all(|v| v.pos.is_finite()));
                    }
                }
            }
        }
    }
}

#[test]
fn aspect_switch_round_trip() {
    let dir = std::env::temp_dir().join(format!("studio-aspect-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ctx = egui::Context::default();
    let mut studio = Studio::new(&ctx, App::new(dir.clone()));
    studio.app.menu = Menu::Closed;
    studio.app.cfg["window_aspect"] = serde_json::Value::Null;
    studio.app.cfg["menu_sfx"] = false.into();
    studio.app.cfg["staff_on"] = true.into();
    assert_eq!(studio.app.aspect(), 1.);
    for (label, ratio) in [("9:16", 9./16.), ("2:1", 2.), ("9:16", 9./16.)] {
        handle_egui_key(&mut studio.app, Key::F7, false, false, false);
        assert_eq!(studio.app.aspect_label(), label);
        assert_eq!(studio.app.resize_requested, Some(studio.app.window_dims()));
        assert_eq!(App::new(dir.clone()).aspect_label(), label);
        for _ in 0..music::app::WINDOW_SIZES.len() {
            let size = preferred_size(&studio.app);
            assert!((size.x / size.y - ratio).abs() < 0.0001);
            assert!(size.y <= 960. && size.x >= 320.);
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            };
            let _ = ctx.run_ui(raw, |ui| studio.render(ui));
            let rect = studio.last_grid_rect;
            assert!((rect.width() / rect.height() - ratio).abs() < 0.0001);
            let (w, h) = studio.grid_dims();
            assert_eq!((w as u16, h as u16), studio.app.window_dims());
            let (bar, play, volume) = Frame::draw_gui(&studio.app, w, h, 0.).controls.unwrap();
            if ratio < 1. {
                let (wave, height) = wave_band(&studio.app, h);
                assert!(((wave - 1) as f32 / h as f32 - 0.6).abs() < 0.015);
                let (vy, start, end) = volume.unwrap();
                assert!(wave + height < bar && bar < vy && vy < h - 2);
                pointer(&mut studio.app, w, h, start, vy, true, false, false);
                assert_eq!(studio.app.num("volume"), 0.);
                pointer(&mut studio.app, w, h, end, vy, false, false, true);
                assert_eq!(studio.app.num("volume"), 1.);
            }
            let pos = rect.min + Vec2::new(play as f32 + 0.5, h as f32 - 1.5) * studio.last_cell;
            assert_eq!(studio.cell_at(pos), Some((play, h - 2)));
            handle_egui_key(&mut studio.app, Key::F6, false, false, false);
        }
    }
    studio.app.cfg["window_aspect"] = "16:9".into();
    studio.app.save();
    assert_eq!(App::new(dir).aspect_label(), "9:16");
    studio.app.set_aspect("Gốc");
    assert_eq!(studio.app.aspect(), 1.);
}

#[test]
fn local_song_controls_and_jobs() {
    use music::app::PendingOp;
    let dir = env::temp_dir().join(format!("studio-files-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(&dir).unwrap();
    let mut a = App::new(dir.clone());
    a.cfg["menu_sfx"] = false.into();
    assert!(a.kaggle.is_none());
    let click = |a: &mut App, x, y| pointer(a, 41, 36, x, y, true, false, false);
    let finish = |a: &mut App| {
        let start = Instant::now();
        while a.job.is_some() {
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(10));
            a.poll_job();
        }
    };
    let home = Frame::draw_gui(&a, 41, 36, 0.);
    let add = home.menu_text.iter().find(|line| line.text.contains("Thêm bài hát")).unwrap();
    click(&mut a, 8, add.row);
    assert!(std::mem::take(&mut a.import_requested));
    a.menu = Menu::Songs;
    click(&mut a, 8, 9);
    assert!(std::mem::take(&mut a.import_requested));
    let audio = dir.join("Thử nghiệm.mp3");
    let lyric = dir.join("Thử nghiệm.lrc");
    fs::write(&audio, b"test fixture").unwrap();
    fs::write(&lyric, "[00:00.00]Test").unwrap();
    a.start_add_job(audio, Some(lyric.clone()));
    finish(&mut a);
    assert_eq!(a.songs.len(), 1);
    a.menu = Menu::Songs;
    let frame = Frame::draw_gui(&a, 41, 36, 0.);
    assert!(frame.cells.iter().map(|c| c.0).collect::<String>().contains("[Sửa]"));
    click(&mut a, 30, 10);
    assert!(matches!(a.song_modal, SongModal::EditChoice { song_idx: 0, .. }));
    let modal = Frame::draw_gui(&a, 41, 36, 0.);
    let y = modal.cells.chunks(41).position(|line|
        line.iter().map(|c| c.0).collect::<String>().contains("Đổi lời")).unwrap();
    click(&mut a, 12, y);
    assert!(matches!(a.pending_op.take(), Some(PendingOp::EditLyric(0))));
    fs::write(&lyric, "[00:00.00]Edited").unwrap();
    a.start_edit_job(0, None, Some(lyric));
    finish(&mut a);
    assert_eq!(a.lines[0].text, "Edited");
    let same = a.songs[0].path.with_extension("lrc");
    music::library::replace_lyric(&a.songs[0].path, &same).unwrap();
    assert_eq!(fs::read_to_string(same).unwrap(), "[00:00.00]Edited");
    handle_egui_key(&mut a, Key::F4, false, false, false);
    a.action(Action::Ok);
    assert!(matches!(a.pending_op.take(), Some(PendingOp::EditAudio(0))));
    let new_audio = dir.join("new.wav");
    fs::write(&new_audio, b"replacement").unwrap();
    a.start_edit_job(0, Some(new_audio), None);
    finish(&mut a);
    assert_eq!(fs::read(&a.songs[0].path).unwrap(), b"replacement");
}

#[test]
fn k_restores_classic_lyrics() {
    let dir = std::env::temp_dir().join(format!("studio-key-k-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("sample.lrc"), "[00:00.00]Hello\n[00:03.00]World").unwrap();
    let mut a = App::new(dir.clone());
    a.menu = Menu::Closed;
    a.cfg["menu_sfx"] = false.into();
    a.cfg["staff_on"] = true.into();
    a.lines = music::library::lyrics(&dir.join("sample.mp3"), &dir);
    a.pos = 0.5;
    for only in [false, true] {
        a.lyrics_only = only;
        a.cfg["studio_lyrics"] = true.into();
        handle_egui_key(&mut a, Key::K, false, false, false);
        assert!(!a.staff_visible() && !a.native_stage());
        let frame = Frame::draw_gui(&a, 72, 36, 0.5);
        let text: String = frame.cells.iter().map(|c| c.0).collect();
        assert!(text.to_lowercase().contains("hello"), "{text}");
        handle_egui_key(&mut a, Key::K, false, false, false);
        assert!(a.staff_visible() && a.native_stage());
    }
}

#[test]
fn render_studio() {
    let dir = std::env::temp_dir().join(format!("studio-render-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("sample.lrc"),
        "[00:00.00]Kiểm tra tiếng Việt\n[00:02.00]Dòng kế tiếp",
    )
    .unwrap();
    let ctx = egui::Context::default();
    let mut s = Studio::new(&ctx, App::new(dir.clone()));
    let a = &mut s.app;
    a.lines = music::library::lyrics(&dir.join("sample.mp3"), &dir);
    assert_eq!(a.lines.len(), 2);
    a.score = music::library::Score::from_lyrics(&a.lines);
    assert!(!a.score.notes.is_empty());
    a.cfg["snow_id"] = "snow_classic".into();
    a.cfg["staff_rows"] = 4.into();
    a.cfg["staff_size"] = 0.into();
    a.cfg["note_size"] = 3.into();
    a.menu = Menu::Closed;
    a.pos = 0.15;
    for (w, h) in [(380., 260.), (772., 772.), (1920., 1080.), (360., 640.)] {
        s.app.cfg["window_aspect"] = if w < h { "9:16" } else { "Gốc" }.into();
        for mode in 0..11 {
            s.app.cfg["theme"] = if mode == 1 { serde_json::Value::Null } else { "Sakura".into() };
            s.app.cfg["wave_enabled"] = true.into();
            s.app.cfg["studio_edge"] = 2.into();
            s.app.lyrics_only = mode == 9;
            s.app.job = (mode >= 7).then(|| Arc::new(std::sync::Mutex::new(music::app::JobStatus {
                cancel_requested: false,
                title: "ĐANG TẢI BÀI HÁT".into(),
                step: if mode == 8 { "Đang xử lý".into() } else {
                    format!("Đang tải: {}", "Tên bài hát rất dài ".repeat(8))
                },
                pct: if mode == 10 { -1. } else { 0.82 }, done: false, error: None, result: None,
            })));
            s.app.cfg["staff_on"] = (mode == 0).into();
            s.options = mode == 2;
            s.app.menu = match mode {
                3 => Menu::Home,
                4 => Menu::Borders,
                5 => Menu::Snow,
                6 => Menu::Themes,
                _ => Menu::Closed,
            };
            s.app.cursor = 2;
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h))),
                ..Default::default()
            };
            let out = ctx.run_ui(raw, |ui| s.render(ui));
            assert!(!out.shapes.is_empty());
            let prim = ctx.tessellate(out.shapes, out.pixels_per_point);
            assert!(!prim.is_empty());
            for item in prim {
                if let egui::epaint::Primitive::Mesh(m) = item.primitive {
                    assert!(m.vertices.iter().all(|v| v.pos.is_finite()));
                }
            }
            assert!(s.last_grid_rect.width() <= w && s.last_grid_rect.height() <= h);
        }
    }
}

#[test]
fn private_index_keeps_legacy_and_stable_keys() {
    use serde_json::json;
    let cfg=music::kaggle::Config::from_json(&json!({"kaggle":{
        "enabled":true,"dataset":"owner/old","song_index":"owner/glass-index"
    }})).unwrap();
    let mut data=json!({"version":2,"revision":"1","legacy":"owner/old","songs":[
        {"key":"old/old.mp3","lyrics":["old/old.json"]},
        {"key":"new/new.mp3","title":"Bài mới","dataset":"owner/glass-track-new",
         "audio":"audio.mp3","lyrics":["audio.lrc"],"revision":"r1"}
    ]});
    let songs=music::store::parse(&cfg,&data).unwrap();
    assert!(songs[0].dataset.is_none());
    assert_eq!(songs[1].dataset.as_deref(),Some("owner/glass-track-new"));
    assert_eq!(songs[1].key,"new/new.mp3");
    assert!(songs[1].search_text.contains("bai moi"));
    assert_eq!(songs[1].path.with_extension("lrc"),music::kaggle::cache_dir().join(&songs[1].remote_lyric_keys[0]));
    data["songs"][1]["revision"]="r2".into();
    data["songs"][1]["audio"]="audio.flac".into();
    let updated=music::store::parse(&cfg,&data).unwrap();
    assert_eq!(updated[1].key,songs[1].key);
    assert_ne!(updated[1].path.parent(),songs[1].path.parent());
    for (field,bad) in [("dataset","another/glass-track-new"),("key","../outside.mp3"),("key","old/old.mp3"),("audio","../audio.mp3"),("revision","..")] {
        let mut invalid=data.clone();
        invalid["songs"][1][field]=bad.into();
        assert!(music::store::parse(&cfg,&invalid).is_err());
    }
}

#[test]
#[ignore = "requires the configured Kaggle account; only reads catalog metadata"]
fn configured_kaggle_catalog() {
    let root=root();
    let raw=fs::read_to_string(root.join("studio-glass.json")).unwrap();
    let cfg=music::kaggle::Config::from_json(&serde_json::from_str(&raw).unwrap()).unwrap();
    assert!(cfg.song_index.is_some());
    let songs=music::kaggle::fetch_songs(&cfg,&root).unwrap();
    let offline=music::store::fallback(&cfg).unwrap();
    assert_eq!(songs.len(),offline.len());
    println!("catalog={} independent={}",songs.len(),songs.iter().filter(|s|s.dataset.is_some()).count());
    for song in songs.iter().filter(|s|s.dataset.is_some() && s.path.is_file()) {
        let lines=music::library::lyrics(&song.path,&music::kaggle::cache_dir());
        println!("cached={} lyric_lines={}", song.key, lines.len());
    }
}

#[test]
fn kaggle_child_fixture() {
    use std::io::Write;
    match env::var("STUDIO_TEST_TRANSFER").as_deref() {
        Ok("verbose") => {
            for _ in 0..128 {
                std::io::stderr().write_all(&[b'x';8192]).unwrap();
                std::io::stdout().write_all(&[b'y';8192]).unwrap();
            }
        }
        Ok("error") => println!("Dataset version creation error: rejected"),
        Ok("create_error") => println!("Dataset creation error: rejected"),
        Ok("stalled" | "cancel") => std::thread::sleep(Duration::from_secs(30)),
        _ => {}
    }
}

#[test]
fn kaggle_transfer_drains_output_and_times_out() {
    use std::os::windows::process::CommandExt;
    let run = |case: &str, timeout| {
        let mut cmd = std::process::Command::new(env::current_exe().unwrap());
        cmd.creation_flags(0x08000000).args(["--exact", "kaggle_child_fixture", "--nocapture"])
            .env("STUDIO_TEST_TRANSFER", case);
        music::kaggle::run_transfer(&mut cmd, "Test", timeout, &mut |_, _| case == "cancel")
    };
    run("verbose", Duration::from_secs(8)).unwrap();
    assert!(run("error", Duration::from_secs(8)).unwrap_err().to_string().contains("rejected"));
    assert!(run("create_error", Duration::from_secs(8)).is_err());
    let start = Instant::now();
    assert_eq!(run("stalled", Duration::from_millis(400)).unwrap_err().kind(), std::io::ErrorKind::TimedOut);
    assert!(start.elapsed() < Duration::from_secs(5));
    assert_eq!(run("cancel", Duration::from_secs(5)).unwrap_err().kind(), std::io::ErrorKind::Interrupted);
}

#[test]
fn search_vietnamese_keyboard_and_filters() {
    let ctx = egui::Context::default();
    let mut s = Studio::new(&ctx, App::new(env::temp_dir().join("studio-search-test")));
    s.app.menu = Menu::Songs;
    s.app.cfg["window_aspect"] = "9:16".into();
    s.app.cfg["menu_sfx"] = false.into();
    s.app.songs = music::kaggle::parse_manifest(
        r#"{"songs":[{"key":"a.mp3","title":"Ánh trăng","subtitle":"Hà"},{"key":"b.mp3","title":"Ban mai"}]}"#
    ).unwrap();
    let step = |s: &mut Studio, events| {
        let _ = ctx.run_ui(egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(360.,640.))),
            events, ..Default::default()
        }, |ui| s.render(ui));
    };
    let key = |key| Event::Key {key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default()};
    step(&mut s, vec![]);
    step(&mut s, vec![Event::Text("anh ".into()), Event::Paste("Hà".into())]);
    assert_eq!(s.app.song_query, "anh Hà");
    assert_eq!(s.app.filtered_songs(), vec![0]);
    step(&mut s, vec![key(Key::Backspace)]);
    assert_eq!(s.app.song_query, "anh H");
    step(&mut s, vec![key(Key::Tab)]);
    assert!(s.app.song_filter == music::app::SongFilter::Liked);
    step(&mut s, vec![key(Key::Escape)]);
    assert!(s.app.song_query.is_empty() && s.app.menu == Menu::Songs);
    step(&mut s, vec![Event::Text("trăng".into())]);
    let grid = s.last_grid_rect;
    let cell = s.last_cell;
    let click = |s: &mut Studio, pos| {
        for pressed in [true, false] {
            step(s, vec![Event::PointerMoved(pos), Event::PointerButton {
                pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default()
            }]);
        }
    };
    click(&mut s, Pos2::new(grid.left() + grid.width()*0.2, grid.top() + cell.y*6.55));
    assert!(s.app.song_filter == music::app::SongFilter::All);
    assert_eq!(s.app.song_query, "trăng");
    click(&mut s, Pos2::new(grid.right()-cell.x*2.-cell.y*0.87, grid.top() + cell.y*4.18));
    assert!(s.app.song_query.is_empty());
    assert_eq!(s.app.filtered_songs().len(), 2);
}

#[test]
fn navigation_with_stationary_mouse() {
    let ctx = egui::Context::default();
    let mut s = Studio::new(
        &ctx,
        App::new(std::env::temp_dir().join("studio-nav-empty")),
    );
    s.app.menu = Menu::Home;
    s.app.cfg["menu_sfx"] = false.into();
    s.last_grid_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(720., 720.));
    s.last_cell = Vec2::new(10., 20.);
    let mut step = |events| {
        let _ = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |_| s.process_input(&ctx, 72, 36),
        );
        s.app.cursor
    };
    let key = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    let wheel = |y| Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Trackpad,
        delta: Vec2::new(0., y),
        modifiers: Default::default(),
    };
    let first = step(vec![Event::PointerMoved(Pos2::new(160., 130.))]);
    assert_eq!(first, 2);
    assert_eq!(step(vec![key(Key::ArrowDown)]), 3);
    assert_eq!(step(vec![]), 3);
    assert_eq!(step(vec![key(Key::ArrowUp)]), 2);
    assert_eq!(step(vec![wheel(-1.)]), 3);
    assert_eq!(step(vec![wheel(1.)]), 2);
}


#[test]
fn grouped_menu_actions_and_saved_tones() {
    let dir = env::temp_dir().join(format!("glass-groups-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let mut a = App::new(dir.clone());
    a.cfg["menu_sfx"] = false.into();
    assert_eq!(a.action_id(a.cursor), 0);
    assert_eq!([0, 1, 2].map(|i| a.strength(i)), [60, 40, 70]);
    let focus = |a: &mut App, id| {
        a.cursor = (0..a.items().len()).find(|&row| a.action_id(row) == id).unwrap();
    };
    for group in 26..31 {
        focus(&mut a, group);
        a.action(Action::Left);
        assert_eq!(a.action_id(a.cursor), group);
    }
    assert_eq!(a.items().len(), 7);
    for group in 26..31 {
        focus(&mut a, group);
        a.action(Action::Ok);
    }
    let mut ids: Vec<_> = (0..a.items().len()).map(|i| a.action_id(i)).collect();
    ids.sort();
    assert_eq!(ids, (0..31).collect::<Vec<_>>());
    focus(&mut a, 26);
    a.action(Action::Ok);
    focus(&mut a, 8);
    a.action(Action::Ok);
    assert!(a.menu == Menu::Themes);
    a.action(Action::Back);
    assert_eq!(a.action_id(a.cursor), 8);
    for id in 23..=25 {
        focus(&mut a, id);
        a.action(Action::Right);
    }
    let saved = App::new(dir);
    assert_eq!([0, 1, 2].map(|i| saved.strength(i)), [65, 45, 75]);
}

#[test]
fn glass_music_symbols() {
    let ctx=egui::Context::default();
    setup_console_fonts(&ctx);
    let _=ctx.run_ui(Default::default(), |ui|{
        let font=FontId::new(48.,FontFamily::Name("Bravura".into()));
        for ch in ['\u{e050}','\u{e0a2}','\u{e0a3}','\u{e0a4}','\u{e240}','\u{e242}','\u{e262}','\u{e260}'] {
            assert!(ui.ctx().fonts_mut(|f|f.has_glyph(&font,ch)));
            let g=ui.painter().layout_no_wrap(ch.to_string(),font.clone(),Color32::WHITE);
            assert!(g.mesh_bounds.is_positive());
        }
    });
}
#[test]
fn glass_config_is_separate() {
    let dir=env::temp_dir().join(format!("glass-settings-{}-{:?}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&dir).unwrap();
    let old=dir.join("studio-config.json");
    let data=r#"{"volume":0.37}"#;
    std::fs::write(&old,data).unwrap();
    let mut app=App::new(dir.clone());
    assert!((app.num("volume")-0.37).abs()<0.001);
    app.cfg["volume"]=0.62.into();
    app.save();
    assert!((App::new(dir).num("volume")-0.62).abs()<0.001);
    assert_eq!(std::fs::read_to_string(old).unwrap(),data);
}

#[test]
fn popup_camera_window_buttons_slide_individually() {
    let ctx = egui::Context::default();
    let mut s = Studio::new(&ctx, App::new(env::temp_dir().join("studio-popup-cam-test")));
    s.app.cfg["window_aspect"] = "9:16".into();
    s.app.cfg["menu_sfx"] = false.into();
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(405., 720.));

    // Initial pass to establish grid_rect and verify all 3 camera modules start fully retracted
    let _ = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| s.render(ui));
    assert_eq!(s.tabs.map(|tab| tab.lift), [0.; 3]);

    let (centers, _, slot_y) = glass::popup_slot_centers(s.last_grid_rect);
    let hover_close = Pos2::new(centers[2], slot_y);

    // Hover ONLY the 3rd LED dash (Close) -> only module #2 slides up out of the top border!
    s.last_frame = Instant::now() - Duration::from_millis(75);
    let _ = ctx.run_ui(egui::RawInput {
        screen_rect: Some(screen),
        events: vec![Event::PointerMoved(hover_close)],
        ..Default::default()
    }, |ui| s.render(ui));
    assert_eq!(s.tabs[0].lift, 0.0);
    assert_eq!(s.tabs[1].lift, 0.0);
    assert!(s.tabs[2].lift > 0.0);

    // Moving pointer down into the stage retracts module #2 back into the slot
    for _ in 0..9 {
        s.last_frame = Instant::now() - Duration::from_millis(75);
        let _ = ctx.run_ui(egui::RawInput {
            screen_rect: Some(screen),
            events: vec![Event::PointerMoved(s.last_grid_rect.center())],
            ..Default::default()
        }, |ui| s.render(ui));
    }
    assert_eq!(s.tabs[2].lift, 0.);
}

#[test]
fn glass_classic_effects_leave_lyrics_transparent() {
    let dir = env::temp_dir().join(format!("glass-ink-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("song.lrc"), "[00:00.00]Kiểm tra chữ có dấu\n[00:04.00]Câu tiếp").unwrap();
    let mut a = App::new(dir.clone());
    a.lines = music::library::lyrics(&dir.join("song.mp3"), &dir);
    a.menu = Menu::Closed;
    a.lyrics_only = true;
    a.cfg["studio_lyrics"] = false.into();
    a.cfg["theme"] = serde_json::Value::Null;
    a.pos = 1.25;
    for &(id, _) in a.effects() {
        a.cfg["effect_id"] = id.into();
        let frame = Frame::draw_gui(&a, 72, 36, 1.25);
        assert!((0..72 * 36).all(|i| frame.bg_at(i) == 0), "{id}");
    }
}

#[test]
fn playback_across_full_song_timeline_never_panics() {
    let dir = env::temp_dir().join(format!("studio-playback-sweep-{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    fs::write(
        dir.join("song.lrc"),
        "[00:00.00]Một hai ba bốn năm sáu bảy tám chín mười\n[00:04.00]Câu tiếp theo dài hơn để chạm sát mép phải khuông nhạc",
    )
    .unwrap();
    let ctx = egui::Context::default();
    let mut s = Studio::new(&ctx, App::new(dir.clone()));
    s.app.lines = music::library::lyrics(&dir.join("song.mp3"), &dir);
    s.app.score = music::library::Score::from_lyrics(&s.app.lines);
    s.app.cfg["staff_on"] = true.into();
    s.app.cfg["staff_rows"] = 4.into();
    s.app.cfg["window_aspect"] = "9:16".into();
    s.app.menu = Menu::Closed;
    for step in 0..=160 {
        s.app.pos = step as f32 * 0.05;
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(405., 720.))),
            ..Default::default()
        };
        let out = ctx.run_ui(raw, |ui| s.render(ui));
        assert!(!out.shapes.is_empty());
    }
}
