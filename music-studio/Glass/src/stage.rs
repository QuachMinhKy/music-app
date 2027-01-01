use super::*;
use egui::{pos2, vec2, Painter};
use music::app::{MAX_BOUNCE, THEME_EDGES};

pub fn quality(a: &App) -> usize {
    a.cfg["studio_quality"].as_u64().unwrap_or(1).min(3) as usize
}
pub fn count(a: &App) -> usize {
    [50, 200, 500, 1500][quality(a)]
}
pub fn fps(a: &App) -> u64 {
    [30, 60, 90, 120, 144][a.cfg["studio_rate"].as_u64().unwrap_or(1).min(4) as usize]
}

pub fn value(a: &App, key: &str) -> f32 {
    a.cfg[key].as_f64().unwrap_or(1.).clamp(0., 2.) as f32
}
fn tint(a: &App) -> f32 {
    a.cfg["studio_tint"].as_f64().unwrap_or(0.35).clamp(0.,1.) as f32
}

pub fn background(a: &App) -> Color32 {
    let neutral = Color32::from_rgb(10,12,20);
    let base = a.preview_theme().map_or(neutral, |t| mix(neutral,rgb(t.colors[0]),tint(a)));
    Look::read(a).adjust(base, true)
}

fn parse_bounce(input: &str) -> Option<f32> {
    input.trim().replace(',', ".").parse::<f32>().ok()
        .filter(|v| (0.0..=MAX_BOUNCE).contains(v))
}

fn bounce_control(ui: &mut egui::Ui, a: &mut App, draft: &mut Option<String>) -> bool {
    let current = a.bounce_height();
    let mut value = current;
    ui.label("Độ cao nảy chữ & nốt (0–10×)");
    ui.horizontal(|ui| {
        if ui.add(egui::Slider::new(&mut value, 0.0..=MAX_BOUNCE).show_value(false)).changed() {
            *draft = None;
        }
        let input = draft.get_or_insert_with(|| value.to_string());
        let response = ui.add(egui::TextEdit::singleline(input)
            .id(egui::Id::unique("bounce_input"))
            .desired_width(60.));
        ui.label("×");
        if let Some(v) = parse_bounce(input) {
            if response.changed() {
                value = v;
            }
        } else {
            ui.colored_label(Color32::LIGHT_RED, "Nhập từ 0 đến 10");
        }
        if !response.has_focus() {
            *draft = None;
        }
    });
    if value == current {
        return false;
    }
    a.cfg["bounce_height"] = value.into();
    true
}

pub fn lyric_family(a: &App) -> FontFamily {
    LYRIC_FONTS.iter().find(|(name, _)| a.cfg["lyric_font"] == *name)
        .map_or(FontFamily::Proportional, |&(name, _)| FontFamily::Name(name.into()))
}

// Keep the hue of the theme even when sung lyrics have a custom color.
fn tone(a: &App, accent: Color32, index: usize) -> Color32 {
    let amount = a.strength(index) as f32 / 100.;
    let ink = appearance::readable(accent, background(a));
    mix(background(a), ink, amount)
}

#[path = "settings.rs"]
mod settings_ui;
pub use settings_ui::{settings, Tab};
#[cfg(test)]
pub use settings_ui::TABS;

pub fn lyric_color(a: &App, base: Color32, t: f32, seed: f32) -> Color32 {
    match a.lyric_color_id() {
        "white" => Color32::from_rgb(248, 250, 255),
        "green" => Color32::from_rgb(74, 255, 138),
        "cyan" => Color32::from_rgb(82, 232, 255),
        "gold" => Color32::from_rgb(255, 224, 92),
        "pink" => Color32::from_rgb(255, 86, 195),
        "purple" => Color32::from_rgb(192, 118, 255),
        "rainbow" => hsv_rgb((t * 0.25 + seed * 0.11).rem_euclid(1.0), 0.85, 1.0),
        _ => neon(base),
    }
}

pub fn neon(c: Color32) -> Color32 {
    // Increase saturation around the brightest channel, preserving the hue.
    let peak = c.r().max(c.g()).max(c.b()) as f32;
    let channel = |v: u8| (peak - (peak - v as f32) * 1.54).round() as u8;
    Color32::from_rgb(channel(c.r()), channel(c.g()), channel(c.b()))
}

pub fn controls(p: &Painter, frame: &Frame, a: &App, origin: Pos2, cell: Vec2, accent: Color32) {
    let Some((bar, play, volume)) = frame.controls else { return };
    let center = |x: usize, y: usize| origin + vec2((x as f32 + 0.5)*cell.x, (y as f32 + 0.5)*cell.y);
    let ink = neon(accent);
    let light = mix(accent, Color32::WHITE, 0.62);
    let dark = background(a);
    let h = cell.y;
    let tools = frame.tools_row;
    let right = frame.w - 4;
    let pulse = if a.playing() && a.reactive() { a.pulse().clamp(0.0, 1.0) } else { 0.0 };

    // When dedicated volume row is absent (e.g. Menu open in 9:16), give breathing room below Spectrum
    let deck_top_row = if volume.is_some() { tools as f32 - 0.04 } else { tools as f32 + 0.14 };
    let deck = Rect::from_min_max(
        origin + vec2(cell.x * 1.45, h * deck_top_row),
        origin + vec2(cell.x * (frame.w as f32 - 1.45), h * (frame.h as f32 - 0.58)),
    );
    glass::panel(p, deck, dark, accent, h * 0.68);

    let family = lyric_family(a);
    let text = |pos, align, value: String| {
        p.text(pos, align, value, FontId::new(h * 0.58, family.clone()), light);
    };
    let button = |at: Pos2, over: bool, paths, active: bool, fill_when_active: bool| {
        let down = over && p.ctx().input(|i| i.pointer.primary_down());
        let k = if down { 0.84 } else if over { 1.08 } else { 0.92 };
        if over {
            p.circle_filled(at, h * 0.60, alpha(ink, 0.16));
        }
        if active && fill_when_active {
            p.circle_filled(at, h * 0.52, alpha(ink, 0.14));
        } else if active {
            p.circle_filled(at + vec2(0., h * 0.49), h * 0.068, ink);
        }
        glass::icon(
            p,
            paths,
            at,
            h * k * 0.83,
            if active { ink } else { light },
            active && fill_when_active,
        );
    };

    let tools_y = if volume.is_some() {
        center(3, tools).y
    } else {
        origin.y + (tools as f32 + 0.72) * h
    };
    let over_share = a.hover.is_some_and(|(cx, cy)| cy == tools && cx.abs_diff(3) <= 1);
    let over_heart = a.hover.is_some_and(|(cx, cy)| cy == tools && cx.abs_diff(right) <= 1);
    button(pos2(center(3, tools).x, tools_y), over_share, icons::SHARE_2, false, false);
    button(pos2(center(right, tools).x, tools_y), over_heart, icons::HEART, a.liked(), true);

    let track = |y_px: f32, row_idx: usize, left: usize, right: usize, fraction: f32, scale: f32| {
        let from = pos2(center(left, row_idx).x, y_px);
        let to = pos2(center(right, row_idx).x, y_px);
        let head = from.lerp(to, fraction.clamp(0., 1.));
        let hover = a.hover.is_some_and(|(x, row)| row == row_idx && (left..=right).contains(&x));
        let th = cell.y * scale;
        let line = |end, width, color| {
            p.line_segment([from, end], Stroke::new(width, color));
        };
        line(to, (th * 0.09).max(1.2), alpha(accent, 0.30));
        if head.x > from.x {
            for (width, opacity) in [(0.48, 0.07), (0.30, 0.18), (0.15, 0.98)] {
                line(head, th * width, alpha(ink, opacity));
            }
            line(head, th * 0.055, mix(light, Color32::WHITE, 0.5));
        }
        let over = p.ctx().animate_bool_with_time(egui::Id::unique(("track", row_idx)), hover, 0.10);
        let r = th * (0.185 + over * 0.06);
        if hover && row_idx == bar {
            if let Some(pos) = p.ctx().pointer_hover_pos() {
                let x = pos.x.clamp(from.x, to.x);
                p.circle_stroke(pos2(x, y_px), r * 1.6, Stroke::new(1., alpha(light, 0.8)));
            }
        }
        p.circle_filled(head, r * 2.05, alpha(ink, 0.18));
        p.circle_filled(head, r * 1.32, ink);
        p.circle_filled(head, r * 0.92, Color32::WHITE);
    };

    // Compact inline volume bar on tools_row whenever dedicated volume row is absent (eliminates dead gap in 9:16 Menu!)
    if volume.is_none() && frame.w >= 24 {
        let v_start = 10usize;
        let v_end = frame.w - 10;
        let vol = a.num("volume").clamp(0., 1.);
        glass::icon(
            p,
            if vol > 0. { icons::VOLUME_2 } else { icons::VOLUME_X },
            pos2(center(7, tools).x, tools_y),
            h * 0.68,
            alpha(light, 0.88),
            false,
        );
        track(tools_y, tools, v_start, v_end, vol, 0.66);
    }

    let duration = a.song().map_or(0., |s| s.length);
    let bar_y = center(3, bar).y;
    text(pos2(center(3, bar).x, bar_y), Align2::LEFT_CENTER, music::view::clock(a.pos));
    text(pos2(center(right, bar).x, bar_y), Align2::RIGHT_CENTER, music::view::clock(duration));
    if let Some((x, y)) = a.hover {
        if y == bar && (9..frame.w - 9).contains(&x) && duration > 0. {
            let t = duration * (x - 9) as f32 / (frame.w - 19).max(1) as f32;
            let at = pos2(center(x, y).x, bar_y - h * 0.92);
            let pill = Rect::from_center_size(at, vec2(h * 2.85, h * 0.96));
            glass::panel(p, pill, dark, accent, h * 0.45);
            p.text(
                at,
                Align2::CENTER_CENTER,
                music::view::clock(t),
                FontId::new(h * 0.56, family.clone()),
                mix(light, Color32::WHITE, 0.65),
            );
        }
    }
    track(bar_y, bar, 9, frame.w - 10, a.pos / duration.max(0.01), 1.);

    if let Some((vy, start, end)) = volume {
        let vol_y = center(4, vy).y;
        glass::icon(
            p,
            if a.num("volume") > 0. { icons::VOLUME_2 } else { icons::VOLUME_X },
            pos2(center(4, vy).x, vol_y),
            h * 0.76,
            light,
            false,
        );
        text(pos2(center(right, vy).x, vol_y), Align2::RIGHT_CENTER, format!("{:.0}%", 100. * a.num("volume")));
        track(vol_y, vy, start, end, a.num("volume"), 0.74);
    }

    // Exact 50.0% symmetric transport row
    let y = frame.h - 2;
    let row_y = center(play, y).y;
    let [shuffle, prev, _, next, repeat] = music::view::slots(frame.w);
    let sym_x = |frac: f32| origin.x + (frame.w as f32 * frac) * cell.x;

    button(
        pos2(sym_x(0.15), row_y),
        a.hover.is_some_and(|(cx, cy)| cy == y && cx.abs_diff(shuffle) <= 3),
        icons::SHUFFLE,
        a.on("shuffle"),
        false,
    );
    button(
        pos2(sym_x(0.325), row_y),
        a.hover.is_some_and(|(cx, cy)| cy == y && cx.abs_diff(prev) <= 3),
        icons::SKIP_BACK,
        false,
        false,
    );
    button(
        pos2(sym_x(0.675), row_y),
        a.hover.is_some_and(|(cx, cy)| cy == y && cx.abs_diff(next) <= 3),
        icons::SKIP_FORWARD,
        false,
        false,
    );
    button(
        pos2(sym_x(0.85), row_y),
        a.hover.is_some_and(|(cx, cy)| cy == y && cx.abs_diff(repeat) <= 3),
        if a.cfg["repeat"] == 2 { icons::REPEAT_1 } else { icons::REPEAT },
        a.cfg["repeat"] != 0,
        false,
    );

    let at = pos2(sym_x(0.50), row_y);
    let hover = a.hover.is_some_and(|(x, row)| row == y && x.abs_diff(play) <= 3);
    let r = h * if hover && p.ctx().input(|i| i.pointer.primary_down()) {
        0.61
    } else if hover {
        0.79
    } else {
        0.71
    };
    let breath = if a.playing() { 1.0 + pulse * 0.18 } else { 1.0 };
    for (scale, opacity) in [(1.52 * breath, 0.08 + pulse * 0.05), (1.26 * breath, 0.17), (1.10, 0.34)] {
        p.circle_filled(at, r * scale, alpha(ink, opacity));
    }
    p.circle_filled(at, r, if hover { mix(ink, Color32::WHITE, 0.45) } else { accent });
    p.circle_stroke(at, r, Stroke::new(1.1, alpha(Color32::WHITE, 0.62)));
    glass::icon(p, if a.playing() { icons::PAUSE } else { icons::PLAY }, at, r * 1.14, dark, true);
}

// Position is measured in turns around the rounded perimeter.
fn edge_light(style: usize, pos: f32, time: f32) -> f32 {
    if style == 0 {
        let phase = (time * 0.44).fract();
        let flash = |center: f32| (1. - (phase - center).abs() / 0.058).max(0.);
        return flash(0.12).max(0.74 * flash(0.27));
    }
    let count = (style + 1) as f32;
    let tail = ((time * 0.105 - pos) * count).rem_euclid(1.);
    (1. - tail / 0.70).max(0.).powf(1.5)
}

fn edge_color(accent: Color32, tone: f32) -> Color32 {
    // Keep the theme hue at both ends of the tone slider.
    if tone < 0. {
        mix(accent, Color32::BLACK, -tone * 0.38)
    } else {
        mix(accent, Color32::WHITE, tone * 0.25)
    }
}

pub fn lights(
    p: &Painter,
    r: Rect,
    a: &App,
    t: f32,
    edge_time: f32,
    c: Color32,
    beat: f32,
    top_gaps: &[(f32, f32)],
    shader: bool,
) {
    let mode = a.cfg["studio_bg"].as_u64().unwrap_or(0);
    let p = p.with_clip_rect(r);
    if mode > 0 && value(a, "studio_light") > 0. && (!shader || mode != 1) {
        let mut m = egui::Mesh::default();
        let steps = 16 + quality(a) * 16;
        for i in 0..=steps {
            let u = i as f32 / steps as f32;
            let x = r.left() + u * r.width();
            let w = (u * 6.0 + t * 0.38).sin() * 0.12 + (u * 12.0 - t * 0.52).cos() * 0.06;
            let y = match mode {
                2 => 0.65 + w,
                3 => 0.86,
                _ => 0.37 + w,
            };
            let hue = match mode {
                3 => mix(
                    Color32::from_rgb(255, 109, 68),
                    Color32::from_rgb(143, 53, 212),
                    u,
                ),
                _ => mix(
                    c,
                    Color32::from_rgb(34, 236, 202),
                    0.5 + 0.5 * (u * 5.0 + t * 0.24).cos(),
                ),
            };
            for j in -1..=1 {
                let spread = if mode == 2 { 0.11 } else { 0.53 };
                m.colored_vertex(
                    pos2(x, r.top() + r.height() * (y + j as f32 * spread)),
                    alpha(
                        hue,
                        if j == 0 {
                            (0.05 + beat * 0.03) * value(a, "studio_light")
                        } else {
                            0.0
                        },
                    ),
                );
            }
            if i > 0 {
                for j in 0..2 {
                    let b = ((i - 1) * 3 + j) as u32;
                    m.add_triangle(b, b + 1, b + 3);
                    m.add_triangle(b + 1, b + 4, b + 3);
                }
            }
        }
        p.add(m);
    }
    let bmode = a.active_border_idx();
    if bmode == 9 || (a.lyrics_only && a.menu == Menu::Closed) {
        return;
    }
    let q = glass::chassis(r);
    let mut distance = 0.0;
    let corner = glass::corner_radius(q);
    let focus = p.ctx().animate_bool_with_time(egui::Id::unique("edge_focus"), p.ctx().input(|i| i.focused), 0.18);
    let gain = (0.74 + 0.26 * focus) * (1. + beat * 0.10) * (0.65 + 0.35 * Look::read(a).glow);
    let arc = corner*std::f32::consts::FRAC_PI_2;
    let perimeter = (2.0 * (q.width() + q.height()) + 4.*(arc-2.*corner)).max(1.0);
    let style = a.edge_style();
    let edge = edge_color(c, a.edge_tone());
    if style == 0 && edge_light(style, 0., edge_time) == 0. { return; }
    for (edge_idx, (from, to)) in [
        (q.left_top(), q.right_top()),
        (q.right_top(), q.right_bottom()),
        (q.right_bottom(), q.left_bottom()),
        (q.left_bottom(), q.left_top()),
    ]
    .into_iter()
    .enumerate()
    {
        let dir = (to - from).normalized();
        let inward = vec2(-dir.y,dir.x);
        let straight = from.distance(to) - 2.*corner;
        let length = straight + arc;
        let segs = (straight / 2.5).ceil().max(1.) as usize;
        let mut mesh = egui::Mesh::default();
        let mut previous = None;
        for i in 0..=segs+14 {
            let (point,normal,dist) = if i <= segs {
                let dist = straight*i as f32/segs as f32;
                (from + dir*(corner+dist), inward, dist)
            } else {
                let f = (i-segs) as f32/14.;
                let angle = f*std::f32::consts::FRAC_PI_2;
                let n = inward*angle.cos() - dir*angle.sin();
                (to - dir*corner + (inward-n)*corner, n, straight + arc*f)
            };
            let u = dist/length;
            if edge_idx == 0 && top_gaps.iter().any(|&(l, r)| (l..=r).contains(&point.x)) {
                previous = None;
                continue;
            }
            let pos = (distance + length * u) / perimeter;
            let intensity = edge_light(style, pos, edge_time);
            let col = mix(edge, Color32::WHITE, 0.12 * intensity.powi(6));
            let base = mesh.vertices.len() as u32;
            for (offset, opacity) in [(-1.2,0.),(-0.9,0.40),(-0.65,1.),(0.8,1.),(1.6,0.18),(5.,0.)] {
                mesh.colored_vertex(point + normal*offset, alpha(col, (opacity * intensity * gain).min(1.)));
            }
            if let Some(last) = previous {
                for k in 0..5 {
                    mesh.add_triangle(last+k, base+k, base+k+1);
                    mesh.add_triangle(last+k, base+k+1, last+k+1);
                }
            }
            previous = Some(base);
        }
        p.add(mesh);
        distance += length;
    }
}
// Percentages are saved directly so old configurations use the defaults below.
const MOTION: &[(&str, &str, f32, f32, f32)] = &[
    ("lyric_scale", "Cỡ chữ", 70., 125., 100.),
    ("word_space", "Khoảng cách từ", 50., 180., 100.),
    ("line_space", "Khoảng cách dòng", 80., 135., 100.),
    ("word_zoom", "Phóng chữ đang hát", 100., 110., 106.),
    ("lyric_glow", "Ánh sáng chữ", 0., 150., 85.),
    ("bounce_speed", "Tốc độ rơi", 60., 180., 100.),
    ("rebound", "Độ đàn hồi", 0., 35., 10.),
    ("rail_width", "Độ dày đường kẻ", 50., 220., 100.),
    ("rail_opacity", "Độ hiện đường kẻ", 0., 100., 90.),
];

fn setting(a: &App, key: &str) -> f32 {
    let &(_, _, lo, hi, default) = MOTION.iter().find(|v| v.0 == key).unwrap();
    a.cfg[key].as_f64().map_or(default, |v| (v as f32).clamp(lo, hi))
}

fn ratio(a: &App, key: &str) -> f32 { setting(a, key) / 100. }

fn rail_style(a: &App) -> (f32, f32) {
    (ratio(a, "rail_width"), ratio(a, "rail_opacity"))
}

fn ease(t: f32) -> f32 {
    let u = t.clamp(0., 1.);
    u * u * (3. - 2. * u)
}

fn motion(a: &App, now: f32, at: f32, end: f32) -> f32 {
    let height = a.bounce_height();
    if now <= at || height == 0. || now >= end.max(at + 0.55) + 3. { return 0.; }
    let duration = (end - at).clamp(0.14, 3.2);
    let rise = (duration * 0.16).clamp(0.075, 0.115);
    let fall = (duration - rise).max(0.42);
    let t = now - at;
    let local = t.min(rise) + (t - rise).max(0.) * ratio(a, "bounce_speed");
    let tail = (local - rise - fall) / 0.20;
    if (0.0..1.).contains(&tail) {
        height * ratio(a, "rebound") * (std::f32::consts::PI * tail).sin().powi(2)
    } else {
        word_bounce(local, 0., duration, height)
    }
}

// Clip only the colored copy of the glyphs. No background or shadow is painted.
fn sing_word(p: &Painter, a: &App, family: &FontFamily, center: Pos2, word: &str,
             size: f32, width: f32, ink: Color32, waiting: Color32, phase: f32) {
    if word.is_empty() || width <= 0. { return; }
    let active = (0.0..1.).contains(&phase);
    let zoom = if active {
        1. + (ratio(a, "word_zoom") - 1.) * (phase * std::f32::consts::PI).sin().powi(2)
    } else { 1. };
    let layout = |size| p.layout_no_wrap(word.into(), FontId::new(size, family.clone()), ink);
    let mut g = layout(size * zoom);
    if g.size().x > width {
        g = layout(size * zoom * width / g.size().x);
    }
    let start = center - g.size() * 0.5;
    if !active {
        p.galley(start, g, ink);
        return;
    }
    let mut sung = p.clone();
    if a.cfg["word_sweep"] != false {
        let mut left = p.clip_rect();
        let mut right = left;
        let cut = start.x + g.mesh_bounds.left() + phase * g.mesh_bounds.width();
        left.max.x = left.max.x.min(cut);
        right.min.x = right.min.x.max(cut);
        p.with_clip_rect(right).galley_with_override_text_color(start, g.clone(), waiting);
        sung = p.with_clip_rect(left);
    }
    let intensity = ratio(a, "lyric_glow");
    if intensity > 0. {
        let mut halo = sung.clone();
        halo.multiply_opacity(intensity.min(1.));
        let radius = (g.size().y * 0.075 * intensity).clamp(0.6, 4.);
        if post::halo(&halo).0 == 0 {
            // The global GPU bloom has no per-word gain. Add a local, tinted halo.
            let glow = alpha(ink, 0.12 * intensity * Look::read(a).glow);
            for offset in [vec2(0.,radius),vec2(0.,-radius),vec2(radius,0.),vec2(-radius,0.)] {
                halo.galley_with_override_text_color(start + offset, g.clone(), glow);
            }
        } else {
            glass::bloom(&halo, start, &g, ink, radius);
        }
    }
    sung.galley(start, g, ink);
}

fn label(
    p: &Painter,
    family: &FontFamily,
    at: Pos2,
    s: &str,
    size: f32,
    width: f32,
    c: Color32,
) {
    if s.is_empty() {
        return;
    }
    let layout = |sz: f32| p.layout_no_wrap(s.to_owned(), FontId::new(sz, family.clone()), c);
    let mut g = layout(size);
    if g.size().x > width {
        g = layout(size * width / g.size().x);
    }
    let start = at - g.size() * 0.5;
    p.galley(start, g, c);
}

fn sung_ink(c: Color32) -> Color32 {
    mix(c, Color32::WHITE, 0.18)
}

#[inline]
fn staff_note_lyric_color(now: f32, at: f32, word_col: Color32, waiting: Color32) -> Color32 {
    if now >= at {
        sung_ink(word_col)
    } else {
        waiting
    }
}

fn layout_width(p: &Painter, s: &str, font: FontId) -> f32 {
    p.layout_no_wrap(s.into(), font, Color32::WHITE).size().x
}
fn radius(gap: f32, size: u8) -> f32 {
    gap * [0.32, 0.44, 0.57, 0.71][size as usize]
}
fn dimensions(h: f32, rows: usize, lines: usize) -> (f32, f32) {
    let row = h / rows as f32;
    (row, row / (lines as f32 + 4.5))
}

// Keep the five lines, note stems and Vietnamese diacritics in separate bands.
struct PortraitRow {
    gap: f32,
    middle: f32,
    text: f32,
    size: f32,
}

impl PortraitRow {
    fn new(width: f32, row: f32) -> Self {
        let block = row.min(width * 0.48);
        let offset = (row - block) * 0.5;
        Self {
            gap: block * 0.064,
            middle: offset + block * 0.375,
            text: offset + block * 0.755,
            size: (block * 0.157).min(width * 0.044).min(31.),
        }
    }

}

// Move the entire pair, including the note stem, within its own row.
// A soft limit keeps the peak rounded even at 10x.
fn pair_positions(note: f32, text: f32, top: f32, gap: f32, rad: f32, dur: f32, bounce: f32) -> (f32, f32) {
    let ink = if dur < 1.35 { gap * 1.85 } else { rad.max(gap * 0.74) };
    let room = (note - top - ink - 1.).max(0.);
    let travel = room * (bounce * gap * 0.78 / room.max(0.01)).tanh();
    (note - travel, text - travel)
}

fn timed_color(now: f32, at: f32, ink: Color32, waiting: Color32, bg: Color32) -> Color32 {
    let color = staff_note_lyric_color(now, at, ink, waiting);
    if now < at { color } else { appearance::readable(color, bg) }
}

struct StaffLayout {
    size: f32,
    ascent: f32,
    starts: Vec<usize>,
    widths: Vec<f32>,
}

impl StaffLayout {
    fn page_start(&self, active: usize, rows: usize) -> usize {
        let line = self.starts.partition_point(|&i| i <= active).saturating_sub(1);
        line / rows * rows
    }
}

// Wrap whole words, keeping every note paired with its original timestamp.
fn staff_layout<'a>(
    p: &Painter,
    family: &FontFamily,
    words: impl Iterator<Item = &'a str> + Clone,
    slots: usize,
    width: f32,
    mut size: f32,
) -> StaffLayout {
    let step = width / slots as f32;
    let mut widths = Vec::new();
    let mut ascent;
    // Only a single word wider than an empty staff can reduce the song's size.
    loop {
        let font = FontId::new(size, family.clone());
        widths.clear();
        ascent = 0_f32;
        widths.extend(words.clone().map(|s| {
            let g = p.layout_no_wrap(s.into(), font.clone(), Color32::WHITE);
            ascent = ascent.max(g.size().y * 0.5 - g.mesh_bounds.top());
            (g.size().x + step * 0.16).max(step * 0.60)
        }));
        let widest = widths.iter().copied().fold(0., f32::max);
        if widest <= width || size <= 1. {
            break;
        }
        size = (size * (width / widest) * 0.98).max(1.);
    }
    let mut starts = vec![0];
    let mut start = 0;
    while start < widths.len() {
        let mut end = start;
        let mut used = 0.;
        while end < widths.len() && end - start < slots {
            if end > start && used + widths[end] > width {
                break;
            }
            used += widths[end];
            end += 1;
        }
        let extra = ((width - used) / (end - start) as f32).min(step * 0.4);
        for w in &mut widths[start..end] {
            *w += extra;
        }
        starts.push(end);
        start = end;
    }
    StaffLayout { size, ascent, starts, widths }
}

fn song_layout(
    p: &Painter, family: &FontFamily, notes: &[music::library::Note],
    slots: usize, width: f32, size: f32,
) -> Arc<StaffLayout> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut key = DefaultHasher::new();
    (family, slots, width.to_bits(), size.to_bits(), p.ctx().pixels_per_point().to_bits()).hash(&mut key);
    let words = notes.iter().map(|n| n.lyric.as_str());
    for word in words.clone() {
        word.hash(&mut key);
    }
    let key = key.finish();
    let id = egui::Id::unique("song_staff_layout");
    let cached = p.ctx().data(|d| d.get_temp::<(u64, Arc<StaffLayout>)>(id));
    if let Some((previous, layout)) = cached {
        if previous == key {
            return layout;
        }
    }
    let layout = Arc::new(staff_layout(p, family, words, slots, width, size));
    p.ctx().data_mut(|d| d.insert_temp(id, (key, layout.clone())));
    layout
}

fn word_bounce(now: f32, at: f32, end: f32, height: f32) -> f32 {
    let elapsed = now - at;
    let duration = (end - at).clamp(0.14, 3.2);
    let rise = (duration * 0.16).clamp(0.075, 0.115);
    let fall = (duration - rise).max(0.42);
    if elapsed <= 0. || elapsed >= rise + fall {
        return 0.;
    }
    // Smoothstep in both directions gives zero velocity at the peak and landing.
    let u = if elapsed < rise { elapsed / rise } else { 1. - (elapsed - rise) / fall };
    (u * u * (3. - 2. * u)) * height
}

// Bravura glyph sizes use visible ink rather than the unusually tall SMuFL line box.
fn symbol(p: &Painter, ch: char, point: Pos2, height: f32, anchor: Vec2, color: Color32) {
    let layout = |size| p.layout_no_wrap(ch.to_string(),FontId::new(size,FontFamily::Name("Bravura".into())),color);
    let sample = layout(48.);
    let glyph = layout((48. * height / sample.mesh_bounds.height().max(1.)).max(2.));
    let start = point - glyph.mesh_bounds.min.to_vec2() - glyph.mesh_bounds.size() * anchor;
    if height >= 5. {
        glass::bloom(p, start, &glyph, neon(color), (height * 0.065).clamp(0.8, 2.6));
    }
    p.galley(start,glyph,color);
}
fn draw_treble_clef(p: &Painter, cx:f32, middle:f32, gap:f32, color:Color32) {
    symbol(p,'\u{e050}',pos2(cx,middle+gap),6.32*gap,vec2(0.5,0.625),color);
}
fn draw_musical_note(p:&Painter, pos:Pos2, rad:f32, gap:f32, dur:f32, color:Color32, alter:i8) {
    let head = if dur >= 1.35 { '\u{e0a2}' } else if dur >= 0.85 { '\u{e0a3}' } else { '\u{e0a4}' };
    symbol(p,head,pos,rad*1.65,Vec2::splat(0.5),color);
    if dur < 1.35 {
        let base = pos + vec2(rad*0.87,0.);
        let tip = base-vec2(0.,1.85*gap);
        p.line_segment([base,tip], Stroke::new((rad * 0.55).max(2.6), alpha(neon(color), 0.16)));
        p.line_segment([base,tip],Stroke::new((rad*0.21).max(1.),color));
        if dur < 0.50 {
            let flag = if dur < 0.28 { '\u{e242}' } else { '\u{e240}' };
            symbol(p,flag,tip,1.55*gap,Vec2::ZERO,color);
        }
    }
    if alter != 0 {
        let sign = if alter > 0 { '\u{e262}' } else { '\u{e260}' };
        symbol(p,sign,pos-vec2(rad+gap*0.65,0.),1.48*gap,Vec2::splat(0.5),color);
    }
}

fn loading(p: &Painter, r: Rect, bg: Color32, accent: Color32, t: f32,
           title: &str, step: &str, pct: f32) {
    if !r.is_positive() { return; }
    let p = p.with_clip_rect(r);
    let s = (r.width() / 490.).min(r.height() / 285.).min(1.3);
    let mid = r.center();
    let card = Rect::from_center_size(mid, vec2(444., 234.) * s);
    let bright = mix(accent, Color32::WHITE, 0.72);
    let ink = neon(accent);
    let corner = (24. * s) as u8;
    for radius in [18., 10., 4.] {
        p.rect_filled(card.expand(radius * s), corner + (radius * s) as u8, alpha(ink, 0.035));
    }
    p.rect_filled(card, corner, mix(bg, accent, 0.055));
    p.rect_stroke(card, corner, Stroke::new(s, alpha(accent, 0.36)), egui::StrokeKind::Inside);

    // Rotating light around a miniature equalizer.
    let hub = mid - vec2(0., 52.) * s;
    p.circle_filled(hub, 38. * s, alpha(accent, 0.08));
    p.circle_stroke(hub, 37. * s, Stroke::new(1.5 * s, alpha(accent, 0.19)));
    let orbit = |u: f32| hub + Vec2::angled(t * 3.4 + u) * (37. * s);
    for i in 0..48 {
        let u = i as f32 / 48.;
        p.line_segment([orbit((u - 1.) * 3.), orbit((u - 1.) * 3. + 3./48.)],
            Stroke::new(2.6 * s, alpha(mix(ink, bright, u), u)));
    }
    p.circle_filled(orbit(0.), 4.8 * s, alpha(accent, 0.24));
    p.circle_filled(orbit(0.), 2.4 * s, bright);
    for i in -2i32..=2 {
        let h = 8. + (26. - i.abs() as f32 * 6.) * (t * 4.5 + i as f32 * 0.85).sin().abs();
        p.rect_filled(Rect::from_center_size(hub + vec2(i as f32 * 7., 0.) * s,
            vec2(4., h) * s), 255, mix(accent, bright, h / 40.));
    }
    let song = step.strip_prefix("Đang tải: ");
    let waiting = song.is_some() || pct < 0.;
    let caption = if pct < 0. { format!("{title}   ·   Esc để dừng") } else if waiting { title.to_owned() } else {
        format!("{title}   ·   {:.0}%", pct.clamp(0., 1.) * 100.)
    };
    let text = |text: &str, size: f32, y: f32, color| {
        let mut job = egui::text::LayoutJob::simple_singleline(
            text.to_owned(), post::font(&p, size * s), color);
        job.wrap.max_width = 396. * s;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let g = p.layout_job(job);
        p.galley(mid + vec2(0., y) * s - g.size() * 0.5, g, color);
    };
    text(&caption, 13., 11., accent);
    text(song.unwrap_or(step), if pct < 0. { 19. } else { 24. }, 42., bright);
    let at = |x: f32| mid + vec2((x - 0.5) * 344., 83.) * s;
    p.line_segment([at(0.), at(1.)], Stroke::new(4. * s, alpha(accent, 0.17)));
    let (start, end) = if waiting {
        let x = 0.36 + 0.36 * (t * 2.8).sin();
        (x, x + 0.28)
    } else { (0., pct.clamp(0., 1.)) };
    for (width, color) in [(11., alpha(ink, 0.1)), (5., ink), (2., bright)] {
        p.line_segment([at(start), at(end)], Stroke::new(width * s, color));
    }
}

pub fn draw(p: &Painter, r: Rect, a: &App, c: Color32, elapsed: f32) {
    if let Some(job) = &a.job {
        let (title, step, pct) = {
            let status = job.lock().unwrap();
            (status.title.clone(), status.step.clone(), status.pct)
        };
        let bg = background(a);
        loading(p, r, bg, c, elapsed, &title, &step, pct);
        return;
    }
    if !a.native_stage() || !r.is_positive() {
        return;
    }
    let p = p.with_clip_rect(r);
    let now = a.pos + a.offset();
    let stage_bg = background(a);
    let scale = ratio(a, "lyric_scale");
    let family = lyric_family(a);
    let idx = a.lines.partition_point(|l| l.at <= now);
    let waiting = tone(a, c, 0);
    if !a.staff_visible() {
        let size = (r.height() / 7.).min(r.width() / 18.) * scale;
        let spacing = size * 1.23 * ratio(a, "line_space");
        let slide = if a.on("reduce_motion") || idx == 0 {
            0.
        } else {
            let at = a.lines[idx - 1].at;
            let duration = a.lines.get(idx).map_or(0.24, |next| (next.at - at).clamp(0.01, 0.24));
            1. - ease((now - at) / duration)
        };
        for delta in -3i32..=3 {
            if delta > 0 && !a.show_next_line() {
                continue;
            }
            let Some(l) = a.lines.get((idx as i32 - 1 + delta) as usize) else {
                continue;
            };
            let current = delta == 0;
            let next = a.lines.get(idx).map_or(f32::INFINITY, |l| l.at);
            if current && now > l.display_end() + 1.5 && next - l.display_end() >= 5. {
                continue;
            }
            if current {
                let wtimes = l.word_times(next, a.on("music_show_rest"));
                let chars: Vec<char> = l.text.chars().collect();
                let font_sz = size * (0.89 - slide * 0.35);
                let font = FontId::new(font_sz, family.clone());
                let gap = layout_width(&p, " ", font.clone()) * ratio(a, "word_space");
                let words: Vec<_> = wtimes.iter().map(|&(ws, we, _)| {
                    let word: String = chars[ws..we].iter().collect();
                    let width = layout_width(&p, &word, font.clone());
                    (word, width)
                }).collect();
                let total = words.iter().map(|w| w.1).sum::<f32>() + gap * words.len().saturating_sub(1) as f32;
                let fit = (r.width() * 0.97 / total.max(1.)).min(1.);
                let scaled_sz = font_sz * fit;
                let mut x = r.center().x - total * fit * 0.5;
                let base_y = r.center().y + spacing * slide;

                for (wi, &(_, _, w_at)) in wtimes.iter().enumerate() {
                    let w_end = wtimes
                        .get(wi + 1)
                        .map_or_else(|| l.display_end().max(w_at + 0.35), |t| t.2.max(w_at + 0.14));
                    let (word, width) = &words[wi];
                    let b = motion(a, now, w_at, w_end);
                    let wy = base_y - (b * scaled_sz * 0.32).min(size * 0.75);
                    let w_col = if now >= w_at {
                        appearance::readable(sung_ink(lyric_color(a, c, now.min(w_end), wi as f32)), stage_bg)
                    } else if a.on("music_show_rest") {
                        waiting
                    } else {
                        alpha(waiting, 0.32)
                    };
                    let center = pos2(x + width * fit * 0.5, wy);
                    sing_word(&p, a, &family, center, word, scaled_sz,
                        (width + gap * 0.86) * fit, w_col, waiting, (now - w_at) / (w_end - w_at).max(0.01));
                    x += (width + gap) * fit;
                }
            } else {
                let at = r.center() + vec2(0., spacing * (delta as f32 + slide));
                label(
                    &p,
                    &family,
                    at,
                    &l.text,
                    size * (0.54 + if delta == -1 { slide * 0.35 } else { 0. }),
                    r.width() * 0.97,
                    if delta < 0 {
                        alpha(sung_ink(lyric_color(a, c, l.display_end(), 0.)), (1. + (delta as f32 + slide) * 0.28).max(0.12))
                    } else {
                        alpha(waiting, 0.86 - 0.19 * delta as f32)
                    },
                );
            }
        }
        return;
    }
    let rows = a.staff_rows().clamp(1, 4);
    let lines = [5, 3, 1][a.staff_size() as usize];
    let (row, gap) = dimensions(r.height(), rows, lines);
    let portrait = (a.aspect() < 1.).then(|| PortraitRow::new(r.width(), row));
    let gap = portrait.as_ref().map_or(gap.min(r.width() / 24.).min(row / 11.), |v| v.gap);
    let notes = a.active_notes();
    let minimal = a.on("staff_minimal");
    let rails = rail_style(a);
    let clef_w = if minimal { 0. } else { gap * 3.2 };
    let note_area_w = (r.width() - clef_w).max(1.0);
    let (target_size, spacing) = match &portrait {
        Some(v) => (v.size, (v.size * 2.15).max(gap * 3.8)),
        None => ((row * 0.21).min(31.), (gap * 5.).max(42.)),
    };
    let target_size = (target_size * scale).min(row * 0.235);
    let slots = ((note_area_w / (spacing * ratio(a, "word_space"))).floor() as usize).clamp(4, 16);
    let step = note_area_w / slots as f32;
    let active = notes.partition_point(|n| n.at <= now).saturating_sub(1);
    let layout = song_layout(&p, &family, notes, slots, note_area_w, target_size);
    let page = layout.page_start(active, rows);
    // A short fade on the new system, without delaying the playback clock.
    let mut p = p.clone();
    let mut slide = 0.;
    if page > 0 && !a.on("reduce_motion") {
        if let Some(first) = notes.get(layout.starts[page]) {
            let phase = ((now-first.at)/0.18).clamp(0.,1.);
            slide = (1. - ease(phase)) * row * 0.10;
            p.set_opacity(0.42 + 0.58 * ease(phase));
        }
    }
    let font_size = layout.size;
    let pulse = if a.playing() && a.reactive() { a.pulse().clamp(0.0, 1.0) } else { 0.0 };
    let hi_gfx = quality(a) > 0;
    let staff_ink = tone(a, c, 1);
    let bass = if a.reactive() && a.playing() { a.reaction.bass.clamp(0., 1.) } else { 0. };
    let clef_color = mix(tone(a, c, 2), Color32::WHITE, 0.18 * bass * a.strength(2) as f32 / 100.);

    for j in 0..rows {
        let top = r.top() + row * j as f32 + slide;
        let middle = top + portrait.as_ref().map_or(row * 0.48, |v| v.middle);
        let half = gap * (lines - 1) as f32 * 0.5;
        let Some(&end) = layout.starts.get(page + j + 1) else {
            if minimal { continue; }
            // Draw empty vignette staff lines if fewer notes than rows
            for k in 0..lines {
                let y = middle - half + gap * k as f32;
                draw_vignette_staff_line(&p, r.left(), r.right(), y, staff_ink, None, &[], rails);
            }
            draw_treble_clef(&p, r.left() + clef_w * 0.48, middle, gap, clef_color);
            continue;
        };
        let start = layout.starts[page + j];

        // Find active note horizontal spotlight position on this staff row (if any)
        let mut scan_x = r.left() + clef_w;
        if portrait.is_some() {
            scan_x += (note_area_w - layout.widths[start..end].iter().sum::<f32>()).max(0.) * 0.5;
        }
        let mut active_spot = None;
        let mut positions = Vec::with_capacity(end - start);
        let mut words = Vec::new();
        for index in start..end {
            let w = layout.widths[index];
            let n = &notes[index];
            if a.cfg["staff_scan"] != false && now >= n.at && now < n.end {
                let phase = ((now - n.at) / (n.end - n.at).max(0.14)).clamp(0., 1.);
                active_spot = Some((scan_x + w * phase, mix(staff_ink, Color32::WHITE, 0.24 + pulse * 0.35)));
            }
            let base_y = middle
                - ((n.staff_pos() - 6) as f32 * 0.5).clamp(-half / gap - 0.5, half / gap + 0.5)
                    * gap;
            let rad = radius(gap, a.note_size()).min(step * 0.28);
            let dur = (n.end - n.at).max(0.14);
            // Live pitch detection extends n.end while the pitch is sustained.
            // Use a fixed envelope there so extending a note cannot restart its fall.
            let motion_end = if a.score.notes.is_empty() { n.at + 0.55 } else { n.end };
            let bounce = motion(a, now, n.at, motion_end);
            let rest_text = (top + portrait.as_ref().map_or(row * 0.83, |v| v.text))
                .max(base_y + rad + layout.ascent + 0.5);
            let (y, text_y) = pair_positions(base_y, rest_text, top, gap, rad, dur, bounce);
            positions.push((y, text_y, rad, dur, bounce));
            if !n.lyric.is_empty() && text_y - font_size <= middle + half {
                let width = layout_width(&p, &n.lyric, FontId::new(font_size, family.clone())).min(w);
                words.push(Rect::from_center_size(pos2(scan_x + w * 0.5, text_y), vec2(width, font_size)));
            }
            scan_x += w;
        }

        if !minimal {
            // Vignette staff lines + active playhead spotlight glow
            for k in 0..lines {
                let y = middle - half + gap * k as f32;
                draw_vignette_staff_line(&p, r.left(), r.right(), y, staff_ink, active_spot, &words, rails);
            }

            // Vẽ khóa Sol vector ở đầu mỗi khuôn nhạc + hào quang nhẹ theo nhịp
            let clef_cx = r.left() + clef_w * 0.48;
            if hi_gfx {
                p.circle_filled(
                    pos2(clef_cx, middle),
                    gap * (1.8 + pulse * 0.35),
                    alpha(clef_color, 0.08 + pulse * 0.05),
                );
            }
            draw_treble_clef(&p, clef_cx, middle, gap, clef_color);
        }

        let mut left = r.left() + clef_w;
        if portrait.is_some() {
            left += (note_area_w - layout.widths[start..end].iter().sum::<f32>()).max(0.) * 0.5;
        }
        for index in start..end {
            let n = &notes[index];
            let width = layout.widths[index];
            let x = left + width * 0.5;
            left += width;
            if !minimal && (index == start || notes[index - 1].measure != n.measure) {
                let bx = x - width * 0.5;
                p.line_segment(
                    [pos2(bx, middle - half), pos2(bx, middle + half)],
                    Stroke::new(rails.0, alpha(staff_ink, 0.45 * rails.1)),
                );
            }
            let (y, text_y, rad, dur, bounce) = positions[index - start];
            let on = now >= n.at && now < n.end;
            let word_col = lyric_color(a, c, now.min(n.end), index as f32);
            // Lyrics sweep into the same ink as the corresponding note.
            let shared_col = timed_color(now, n.at, word_col, waiting, stage_bg);
            let pos = pos2(x, y);
            if hi_gfx && now < n.at && n.at - now < 0.18 {
                let prepare = ease(1. - (n.at - now) / 0.18);
                p.circle_filled(pos, rad * (1.3 + prepare), alpha(waiting, prepare * 0.22));
            }
            if on {
                // Expanding Note Ripple Ring on beat hit + soft ambient note halo
                let ripple_u = ((now - n.at) / 0.42).clamp(0.0, 1.0);
                if hi_gfx && ripple_u < 1.0 {
                    let rip_r = rad * (1.25 + ripple_u * 2.45);
                    let rip_a = (1.0 - ripple_u).powf(1.35) * 0.72;
                    p.circle_stroke(
                        pos,
                        rip_r,
                        Stroke::new((1.45 - ripple_u * 0.6).max(0.8), alpha(neon(word_col), rip_a)),
                    );
                }
                for (q, op) in [(2.65, 0.14), (1.65, 0.26)] {
                    p.circle_filled(pos, rad * q, alpha(word_col, op * bounce.clamp(0.45, 1.2)));
                }
            }
            draw_musical_note(&p, pos, rad, gap, dur, shared_col, n.alter);
            sing_word(&p, a, &family, pos2(x, text_y), &n.lyric, font_size, width,
                      shared_col, waiting, (now - n.at) / (n.end - n.at).max(0.01));
        }
    }
}

/// Draw a single staff line with soft vignette ends and an optional neon playhead spotlight under the active note.
fn draw_vignette_staff_line(
    p: &Painter,
    left: f32,
    right: f32,
    y: f32,
    base: Color32,
    spotlight: Option<(f32, Color32)>,
    words: &[Rect],
    (thickness, opacity): (f32, f32),
) {
    if opacity <= 0. { return; }
    let w = (right - left).max(1.0);
    if w < 12.0 {
        p.line_segment([pos2(left, y), pos2(right, y)], Stroke::new(thickness, alpha(base, 0.38 * opacity)));
        return;
    }
    let mut stops: Vec<(f32, Color32)> = Vec::with_capacity(8);
    let edge_fade = (w * 0.09).clamp(8.0, 32.0).min(w * 0.45);
    let line_col = alpha(base, 0.96);
    let end_col = alpha(base, 0.04);

    stops.push((left, end_col));
    stops.push((left + edge_fade, line_col));

    let inner_l = left + edge_fade;
    let inner_r = right - edge_fade;
    if inner_r > inner_l + 6.0 {
        if let Some((sx, scol)) = spotlight {
            let half_spot = (w * 0.085).clamp(18.0, 46.0);
            let s0 = (sx - half_spot).max(inner_l + 0.5);
            let s2 = (sx + half_spot).min(inner_r - 0.5);
            if s2 > s0 + 2.0 {
                let s1 = sx.max(s0 + 0.5).min(s2 - 0.5);
                stops.push((s0, line_col));
                stops.push((s1, mix(scol, Color32::WHITE, 0.58)));
                stops.push((s2, line_col));
            }
        }
    }

    stops.push((right - edge_fade, line_col));
    stops.push((right, end_col));

    // Fade only the rail behind a crossing word, leaving the stage visible.
    for word in words.iter().filter(|r| y >= r.top() && y <= r.bottom()) {
        for x in [word.left() - 3., word.left(), word.right(), word.right() + 3.] {
            let i = stops.partition_point(|s| s.0 < x);
            if i == 0 || i == stops.len() || stops[i].0 == x { continue; }
            let (x0, c0) = stops[i - 1];
            let (x1, c1) = stops[i];
            let t = (x - x0) / (x1 - x0);
            let color = c0.lerp_to_gamma(c1, t);
            stops.insert(i, (x, color));
        }
        for (x, color) in &mut stops {
            if *x >= word.left() && *x <= word.right() {
                *color = color.gamma_multiply(0.16);
            }
        }
    }

    let mut mesh = egui::Mesh::default();
    // The core and both translucent glow bands share the same horizontal fade.
    let profile = [(-3.6, 0.), (-1.2, 0.17), (-0.5, 1.), (0.5, 1.), (1.2, 0.17), (3.6, 0.)];
    let stride = profile.len() as u32;
    for (i, &(x, col)) in stops.iter().enumerate() {
        for (dy, strength) in profile {
            mesh.colored_vertex(pos2(x, y + dy * thickness), col.gamma_multiply(strength * opacity));
        }
        if i > 0 {
            let start = (i - 1) as u32 * stride;
            for b in start..start + stride - 1 {
                mesh.add_triangle(b, b + 1, b + stride);
                mesh.add_triangle(b + 1, b + stride + 1, b + stride);
            }
        }
    }
    p.add(mesh);
}
#[test]
fn motion_settings_keep_onset_and_land_cleanly() {
    let mut a = App::new(env::temp_dir().join("glass-bounce-curve"));
    a.cfg["bounce_height"] = 1.0.into();
    for speed in [60, 100, 180] {
        a.cfg["bounce_speed"] = speed.into();
        for rebound in [0, 35] {
            a.cfg["rebound"] = rebound.into();
            assert_eq!(motion(&a, 0.999, 1., 1.5), 0.);
            assert_eq!(motion(&a, 1., 1., 1.5), 0.);
            assert!(motion(&a, 1.08, 1., 1.5) > 0.99);
            assert_eq!(motion(&a, 2.5, 1., 1.5), 0.);
        }
    }
    a.cfg["rail_opacity"] = (-20).into();
    a.cfg["rail_width"] = 400.into();
    assert_eq!(rail_style(&a), (2.2, 0.));
}

#[test]
fn waiting_tone_switches_at_timestamp() {
    let mut a = App::new(std::env::temp_dir().join("studio-waiting-tone"));
    let accent = Color32::LIGHT_BLUE;
    let bg = background(&a);
    let ink = Color32::GOLD;
    let staff = tone(&a, accent, 1);
    let clef = tone(&a, accent, 2);
    for strength in [0, 60, 100] {
        a.cfg["waiting_strength"] = strength.into();
        let waiting = tone(&a, accent, 0);
        assert_eq!(waiting, mix(bg, appearance::readable(accent, bg), strength as f32 / 100.));
        assert_eq!(timed_color(0.999, 1., ink, waiting, bg), waiting);
        assert_eq!(timed_color(1., 1., ink, waiting, bg), appearance::readable(sung_ink(ink), bg));
        assert_eq!(tone(&a, accent, 1), staff);
        assert_eq!(tone(&a, accent, 2), clef);
    }
}

#[test]
fn typed_bounce_survives_restart() {
    let dir = std::env::temp_dir().join(format!("studio-bounce-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut a = App::new(dir.clone());
    a.cfg["bounce_height"] = 1.0.into();
    let mut draft = Some(String::new());
    let ctx = egui::Context::default();
    let input = egui::RawInput {
        events: vec![egui::Event::Text("3,25".into())],
        ..Default::default()
    };
    let _ = ctx.run_ui(input, |ui| {
        ui.memory_mut(|m| m.request_focus(egui::Id::unique("bounce_input")));
        if bounce_control(ui, &mut a, &mut draft) {
            a.save();
        }
    });
    assert_eq!(a.bounce_height(), 3.25);
    assert_eq!(App::new(dir).bounce_height(), 3.25);
}

#[test]
fn numeric_bounce_input() {
    assert_eq!(parse_bounce(" 1,25 "), Some(1.25));
    assert_eq!(parse_bounce("1.75"), Some(1.75));
    assert_eq!(parse_bounce("0"), Some(0.));
    assert_eq!(parse_bounce("2"), Some(2.));
    assert_eq!(parse_bounce("4"), Some(4.));
    assert_eq!(parse_bounce("10"), Some(10.));
    for invalid in ["", "NaN", "10.1", "-1", "abc"] {
        assert_eq!(parse_bounce(invalid), None);
    }
}

#[test]
fn note_color_matches_lyric_before_during_and_after_bounce() {
    let mut a = App::new(std::env::temp_dir().join("studio-note-lyric-col"));
    a.cfg["theme"] = "Sakura".into();
    a.cfg["lyric_color"] = "effect".into();
    let accent = rgb(a.theme().unwrap().colors[1]);
    let waiting = mix(accent, Color32::WHITE, 0.55);
    let at = 2.0;
    let end = 2.8;
    // Before bounce
    let w_before = lyric_color(&a, accent, 1.5_f32.min(end), 0.0);
    assert_eq!(staff_note_lyric_color(1.5, at, w_before, waiting), waiting);
    // During bounce
    let w_during = lyric_color(&a, accent, 2.3_f32.min(end), 0.0);
    assert_eq!(staff_note_lyric_color(2.3, at, w_during, waiting), sung_ink(w_during));
    // After bounce (stays sung_ink, matching the lyric below instead of dimming to muted!)
    let w_after = lyric_color(&a, accent, 5.0_f32.min(end), 0.0);
    assert_eq!(staff_note_lyric_color(5.0, at, w_after, waiting), sung_ink(w_after));
    assert_eq!(staff_note_lyric_color(2.3, at, w_during, waiting), staff_note_lyric_color(5.0, at, w_after, waiting));
}

#[test]
fn themed_edge_settings_and_chases() {
    let dir = std::env::temp_dir().join(format!("studio-edge-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut a = App::new(dir.clone());
    a.cfg["theme"] = "Sakura".into();
    a.cfg["border_id"] = "dual_energy".into();
    a.cfg["edge_speed"] = 1.0.into();
    a.cfg["edge_tone"] = 0.0.into();
    a.menu = Menu::Borders;
    assert_eq!(a.items().len(), 4);
    a.cfg["studio_tint"] = 0.into();
    assert_eq!(background(&a), rgb(0x0a0c14));
    a.cfg["studio_tint"] = 1.into();
    assert_eq!(background(&a), rgb(a.theme().unwrap().colors[0]));
    let pink = rgb(a.theme().unwrap().colors[1]);
    assert_eq!(edge_color(pink, 0.), pink);
    assert!(edge_color(pink, -1.).g() < pink.g());
    assert!(edge_color(pink, 1.).g() > pink.g());
    assert_eq!(THEME_EDGES.len(), 4);
    for (style, &(id, _)) in THEME_EDGES.iter().enumerate() {
        a.cfg["border_id"] = id.into();
        assert_eq!(a.edge_style(), style);
    }
    a.cfg["border_id"] = "dual_energy".into();
    for style in 1..=3 {
        let sample = |i: usize| edge_light(style, i as f32 / 1200., 1.5);
        assert_eq!((0..1200).filter(|&i| sample(i)>0. && sample(i+1)==0.).count(),style+1);
        assert!((350..=370).contains(&(0..1200).filter(|&i| sample(i)==0.).count()));
        assert!(edge_light(style,0.,0.) > edge_light(style,0.,0.5));
        assert!(edge_light(style,0.105,1.) > 0.99);
    }
    for pos in [0.,0.25,0.5,0.75] {
        assert_eq!(edge_light(0,pos,0.),0.);
        assert!(edge_light(0,pos,0.12/0.44)>0.99);
    }
    for i in 1..=3 {
        a.cursor = i;
        a.action(Action::Right);
    }
    let saved = App::new(dir);
    assert_eq!(saved.edge_style(), 2);
    assert_eq!(saved.edge_speed(), 1.25);
    assert_eq!(saved.edge_tone(), 0.1);
    a.cfg["theme"] = serde_json::Value::Null;
    assert_eq!(a.items().len(), 4);
}

#[test]
fn sakura_colors_and_continuous_controls() {
    let mut a = App::new(std::env::temp_dir().join("studio-sakura-render"));
    a.cfg["theme"] = "Sakura".into();
    a.cfg["lyric_color"] = "effect".into();
    a.menu = Menu::Closed;
    let accent = rgb(a.theme().unwrap().colors[1]);
    assert_eq!(lyric_color(&a, accent, 1., 0.), rgb(0xff4393));
    for (w, h) in [(36, 18), (72, 36), (100, 50)] {
        let frame = Frame::draw_gui(&a, w, h, 0.);
        let (bar, play, volume) = frame.controls.unwrap();
        let blank = |y: usize, x: usize| frame.cells[y * w + x].0 == ' ';
        assert!((9..w - 9).all(|x| blank(bar, x)));
        assert!(blank(h - 2, play));
        if let Some((y, start, end)) = volume {
            assert!((start..=end).all(|x| blank(y, x)));
        }
    }
    a.lyrics_only = true;
    assert!(Frame::draw_gui(&a, 72, 36, 0.).controls.is_none());
}

#[test]
fn sizes_fit() {
    for h in [110., 325., 900.] {
        for rows in 1..=4 {
            for lines in [1, 3, 5] {
                let (row, g) = dimensions(h, rows, lines);
                assert!(g * (lines as f32 + 2.) <= row);
                assert!((row * rows as f32 - h).abs() < 0.01);
                for s in 1..=3 {
                    assert!(radius(g, s) > radius(g, s - 1));
                }
            }
        }
    }
}
#[test]
fn changing_staff_never_resizes() {
    let dir = std::env::temp_dir().join(format!("studio-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut a = App::new(dir.clone());
    a.cfg["menu_sfx"] = false.into();
    a.cfg["window_size"] = 0.into();
    a.menu = Menu::Closed;
    let dims = a.window_dims();
    for _ in 0..4 {
        a.action(Action::CycleStaffRows);
        for _ in 0..3 {
            a.action(Action::CycleStaffSize);
            for _ in 0..4 {
                a.action(Action::CycleNoteSize);
                assert_eq!(a.window_dims(), dims);
                assert!(a.resize_requested.is_none());
                assert!(a.native_stage());
            }
        }
    }
    assert!(dir.join("studio-glass.json").exists());
    assert!(!dir.join("config.json").exists());
}

#[test]
fn theme_catalog_and_selection() {
    use music::catalog::{THEMES, EFFECTS, BORDER_EFFECTS, SNOW_EFFECTS};
    let dir = std::env::temp_dir().join(format!("studio-themes-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut a = App::new(dir.clone());
    a.cfg["lyric_font"] = "Manrope Bold".into();
    a.menu = Menu::Themes;
    for (i, th) in THEMES.iter().enumerate() {
        assert!(!THEMES[..i].iter().any(|old| old.name == th.name));
        a.cursor = i + 2;
        assert_eq!(a.preview_theme().unwrap().name, th.name);
        a.set_theme(i + 1);
        assert_eq!(a.theme_index(), i + 1);
        assert_eq!(EFFECTS[a.fx()].0, th.styles[0]);
        assert_eq!(BORDER_EFFECTS[a.active_border_idx()].0, th.styles[1]);
        assert_eq!(SNOW_EFFECTS[a.active_snow_idx()].0, th.styles[2]);
        assert!(a.items().len() > a.cursor);
    }
    let saved = App::new(dir);
    assert_eq!(saved.theme_index(), THEMES.len());
    assert_eq!(lyric_family(&saved), FontFamily::Name("Manrope Bold".into()));
}

#[test]
fn portrait_notes_clear_vietnamese_accents() {
    let ctx = egui::Context::default();
    setup_console_fonts(&ctx);
    let _ = ctx.run_ui(Default::default(), |ui| {
        let words = ["Ấm", "giấc", "mơ", "Tình", "đầu", "gặp", "gỡ", "người", "nặng", "Ễ"];
        for &(name, _) in LYRIC_FONTS {
            let family = FontFamily::Name(name.into());
            for (width, height) in [(310., 450.), (470., 670.), (486., 738.)] {
                for rows in 1..=4 {
                    let row = height / rows as f32;
                    let v = PortraitRow::new(width, row);
                    let area = width - v.gap * 3.2;
                    let layout = staff_layout(ui.painter(), &family, words.iter().copied(), 7, area, v.size);
                    for line in layout.starts.windows(2) {
                        assert!(layout.widths[line[0]..line[1]].iter().sum::<f32>() <= area + 0.01);
                    }
                    assert!(v.middle - 4.35 * v.gap > 0.);
                    for lines in [1, 3, 5] {
                        let bottom = v.middle + v.gap * (lines - 1) as f32 * 0.5;
                        let low = bottom + 0.5 * v.gap + radius(v.gap, 3);
                        for bounce in [0., 1., 4., 10.] {
                            let rad = radius(v.gap, 3);
                            let (note, center) = pair_positions(low - rad, v.text, 0., v.gap, rad, 0.4, bounce);
                            assert!((low - rad - note - (v.text - center)).abs() < 0.001);
                            assert!(center - layout.ascent > note + rad, "{name} {row} {lines}");
                            assert!(center <= v.text && center + layout.size < row);
                        }
                    }
                }
            }
        }
    });
}

#[test]
fn uniform_vietnamese_staff_text() {
    let ctx = egui::Context::default();
    setup_console_fonts(&ctx);
    let _ = ctx.run_ui(Default::default(), |ui| {
        let words = [
            "ai", "thương", "ở", "nghiêng", "đi", "chiếc", "quên", "người",
        ];
        for family in std::iter::once(FontFamily::Proportional)
            .chain(LYRIC_FONTS.iter().map(|f| FontFamily::Name(f.0.into()))) {
            for width in [180., 292., 460.] {
                let layout = staff_layout(ui.painter(), &family, words.iter().copied(), 4, width, 26.);
                assert_eq!(layout.size, 26.);
                assert_eq!(layout.starts.last(), Some(&words.len()));
                for (row, pair) in layout.starts.windows(2).enumerate() {
                    let line = &layout.widths[pair[0]..pair[1]];
                    assert!(line.iter().sum::<f32>() <= width + 0.01);
                    for index in pair[0]..pair[1] {
                        assert_eq!(layout.page_start(index, 2), row / 2 * 2);
                    }
                }
                for (s, w) in words.iter().zip(layout.widths) {
                    assert!(layout_width(ui.painter(), s, FontId::new(layout.size, family.clone())) < w);
                }
            }
        }
    });
}

#[test]
fn pair_travel_is_shared_and_bounded() {
    for (note, text, gap) in [(48., 83., 9.), (37.5, 75.5, 6.4), (25., 83., 9.)] {
        let mut prev = -1.;
        for height in [0., 0.5, 1., 2., 5., 10.] {
            let (y, ty) = pair_positions(note, text, 0., gap, gap * 0.71, 0.4, height);
            assert!(((note - y) - (text - ty)).abs() < 0.0001);
            assert!(y >= gap * 1.85 && note - y >= prev);
            if height == 0. { assert_eq!((y, ty), (note, text)); }
            else { assert!(y < note && ty < text); }
            prev = note - y;
        }
    }
}

#[test]
fn height_changes_amplitude_not_timing() {
    for now in [0.99, 1., 1.04, 1.1, 1.4, 2.] {
        let b = word_bounce(now, 1., 1.5, 1.);
        assert_eq!(word_bounce(now, 1., 1.5, 0.), 0.);
        assert_eq!(word_bounce(now, 1., 1.5, 2.), b*2.);
        assert_eq!(word_bounce(now, 1., 1.5, MAX_BOUNCE), b*MAX_BOUNCE);
    }
    assert_eq!(word_bounce(0.99, 1., 1.5, 1.), 0.);
    assert!(word_bounce(1.08, 1., 1.5, 1.) > 0.99);
}

#[test]
fn timestamp_motion_has_one_peak_and_a_smooth_landing() {
    for (duration, peak, landing) in [(0.09, 0.075, 0.495), (0.5, 0.08, 0.5), (1.8, 0.115, 1.8)] {
        let y = |t: f32| word_bounce(t, 0., duration, MAX_BOUNCE);
        assert_eq!(y(0.), 0.);
        assert!((y(peak)-MAX_BOUNCE).abs() < 0.0001);
        assert!(y(landing+0.001) == 0.);
        for i in 0..100 {
            let t = i as f32 / 100.;
            assert!(y(t*peak) <= y((t+0.01)*peak));
            let down = |f| y(peak + f*(landing-peak));
            assert!(down(t) >= down(t+0.01));
        }
        assert!(y(landing-0.001) < 0.000025 * MAX_BOUNCE);
    }
}

#[test]
fn border_keeps_theme_color_at_maximum_tint() {
    for theme in music::catalog::THEMES {
        let accent = rgb(theme.colors[1]);
        assert_eq!(edge_color(accent,0.),accent);
        let light = mix(edge_color(accent,1.),Color32::WHITE,0.12);
        let spread = |c:Color32| c.r().max(c.g()).max(c.b()) - c.r().min(c.g()).min(c.b());
        assert!(spread(light) as f32 >= spread(accent) as f32 * 0.60);
    }
}
