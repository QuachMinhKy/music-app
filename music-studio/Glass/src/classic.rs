use super::*;

pub(super) const B: u32 = 1 << 24;
pub(super) const HL: u32 = B | 0x4ade80;
pub(super) const TRACK: u32 = 0x585858;
pub(super) const ACC: u32 = 0x4ade80;
pub(super) const NEON: [u32; 12] = [
    0x00f5ff, 0xff2ae6, 0x39ff14, 0xffe600, 0xff3b6b, 0xb84dff, 0x00ffa3, 0xff7a00, 0x00b3ff,
    0xbeff00, 0xff66c4, 0x6effe8,
];
pub(super) fn mix(a: u32, b: u32, t: f64) -> u32 {
    let c = |s: u32| {
        let v = ((a >> s) & 255) as f64;
        ((v + (((b >> s) & 255) as f64 - v) * t.clamp(0., 1.)) as u32) << s
    };
    c(16) | c(8) | c(0)
}
pub(super) fn hsv(h: f64, s: f64, v: f64) -> u32 {
    let h = h.rem_euclid(1.) * 6.;
    let f = h.fract();
    let p = v * (1. - s);
    let q = v * (1. - f * s);
    let t = v * (1. - (1. - f) * s);
    let (r, g, b) = [
        (v, t, p),
        (q, v, p),
        (p, v, t),
        (p, q, v),
        (t, p, v),
        (v, p, q),
    ][h as usize % 6];
    ((r * 255.) as u32) << 16 | ((g * 255.) as u32) << 8 | (b * 255.) as u32
}
fn light(mode: usize, pos: f64, total: f64, t: f64, color_time: f64) -> Option<u32> {
    let fade = |c, k: f64| (k >= 0.08).then(|| mix(0, c, k) | if k > 0.5 { B } else { 0 });
    if mode == 8 {
        let mid = total / 2.;
        let d = ((t * 38.) % mid - pos % mid).rem_euclid(mid);
        let c = if pos < mid { 0x00f0ff } else { 0xff2d73 };
        return if d < 2. {
            Some(B | mix(c, 0xffffff, 0.8))
        } else if d < mid * 0.55 {
            fade(c, (1. - d / (mid * 0.55)).powf(1.5))
        } else {
            None
        };
    }
    let n = if mode == 1 { 2 } else { 4 };
    let step = total / n as f64;
    let beat = (t * 1.4).fract();
    let pulse = ((-((beat - 0.14) * 14.).powi(2)).exp()
        + 0.65 * (-((beat - 0.32) * 14.).powi(2)).exp())
    .min(1.);
    let (speed, duty) = [
        (38., 0.74),
        (44., 0.62),
        (36., 0.74),
        (34., 0.72),
        (32., 0.70),
        (54., 0.68),
        (26., 0.45 + 0.35 * pulse),
        (36., 0.68),
    ][mode];
    for i in 0..n {
        let d = (((t * speed) % total + i as f64 * step) % total - pos).rem_euclid(total);
        let len = step * duty;
        if d >= len {
            continue;
        }
        let c = match mode {
            0 | 1 => [0x00f5ff, 0xff2ae6, 0x39ff14, 0xffc300][i],
            2 => hsv(color_time * 0.25 + i as f64 * 0.25, 0.95, 1.),
            3 => {
                let f = 0.5 + 0.5 * (t * 10. + pos * 0.5).sin();
                mix(
                    [0xff460a, 0xeb230f, 0xff6e0f, 0xd21e0a][i],
                    [0xffdc32, 0xffa51e, 0xfff05a, 0xffbe28][i],
                    if i % 2 == 0 { f } else { 1. - f },
                )
            }
            4 => [0x6ee1ff, 0xd2f8ff, 0x46b9ff, 0xafeeff][i],
            5 => [0xb946ff, 0x00f5ff, 0xf541dc, 0x5f82ff][i],
            6 => {
                if i % 2 == 0 {
                    mix(0xbe235f, 0xff6eb9, pulse)
                } else {
                    mix(0x872ddc, 0xeb8cff, pulse)
                }
            }
            _ => [0x39ff14, 0x00e673, 0x78ff5a, 0x14cd55][i],
        };
        let body = len * 0.42;
        return if d < 2.2 {
            Some(B | mix(c, 0xffffff, 0.78 * (1. - d / 2.2)))
        } else if d < body {
            Some(B | c)
        } else {
            fade(c, (1. - (d - body) / (len - body)).powf(1.55))
        };
    }
    None
}
fn special_border(
    mode: usize,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    a: &App,
    live: bool,
    border_time: f32,
) -> u32 {
    if mode == 16 {
        let has_signal =
            live && (a.reaction.energy > 0.001 || a.pulse() > 0.001 || a.bars[0] > 0.001);
        let vu = if has_signal {
            let avg = (a.bars[0] + a.bars[1] + a.bars[2] + a.bars[4]) * 0.25;
            (0.18 + 0.62 * a.reaction.energy.max(avg) + 0.35 * a.pulse()).clamp(0.16, 1.)
        } else {
            (0.32
                + 0.52 * ((border_time * 3.4).sin() * 0.6 + (border_time * 5.7).cos() * 0.4).abs())
            .clamp(0.18, 1.)
        };
        let height =
            (h.saturating_sub(1).saturating_sub(y)) as f32 / (h.saturating_sub(1)).max(1) as f32;
        let led = if height < 0.55 {
            blend(0x00e896, 0x38ff5e, height / 0.55)
        } else if height < 0.82 {
            blend(0x38ff5e, 0xffbe2e, (height - 0.55) / 0.27)
        } else {
            blend(0xffbe2e, 0xff2a6d, (height - 0.82) / 0.18)
        };
        if y + 1 == h {
            let center = 1. - ((x as f32 - w as f32 * 0.5).abs() / (w as f32 * 0.5)).clamp(0., 1.);
            B | blend(0x0c332b, 0x00f5a0, 0.48 + 0.52 * center)
        } else if x == 0 || x + 1 == w {
            if height <= vu {
                let tip = if (vu - height) < 0.07 { 0.55 } else { 0. };
                B | blend(led, WHITE, tip)
            } else {
                blend(0x0a1218, led, 0.18)
            }
        } else if vu > 0.74 {
            B | blend(0x1f2836, 0xff3b78, ((vu - 0.74) / 0.26).clamp(0., 1.))
        } else {
            0x1c333b
        }
    } else {
        let dx = x.min(w.saturating_sub(1).saturating_sub(x)) as f32;
        let dy = y.min(h.saturating_sub(1).saturating_sub(y)) as f32;
        let corner_dist = (dx + dy * 1.4) / (w as f32 * 0.44).max(1.);
        let auto_beat = (border_time * 2.3).sin().abs().powi(6);
        let flash = if live && a.reaction.hit.is_some() {
            (0.26 + 0.74 * a.pulse()).max(auto_beat * 0.35)
        } else {
            0.26 + 0.74 * auto_beat
        };
        let hue_col = if (x < w / 2) == (y < h / 2) {
            0x36f3ff
        } else {
            0xff479c
        };
        let falloff = (-corner_dist * (2.5 - 1.25 * flash)).exp();
        let col = blend(
            0x1a1f36,
            blend(hue_col, WHITE, (falloff * flash * 0.85).clamp(0., 1.)),
            (0.24 + 0.76 * falloff * (0.45 + 0.55 * flash)).clamp(0., 1.),
        );
        B | col
    }
}
impl Frame {
    pub(super) fn background(&mut self, a: &App, l: &Layout, time: f32, text_border: bool) {
        let t = time as f64;
        let live = a.reactive() && a.playing();
        let border_time = if a.reactive() {
            time + a.reaction.border_advance
        } else {
            time
        };
        let (w, h) = (self.w, self.h);
        let badge = format!(
            " ♪ {} ♪ ",
            clip(a.song().map_or("MUSIC PLAYER", |s| &s.title), w - 12)
        );
        let x = (w.saturating_sub(badge.width())) / 2;
        let right = (x + badge.width()).min(w.saturating_sub(1));
        let mode = a.active_border_idx();
        if mode != 9 && text_border {
            let mut path = vec![(0, 0, '╭')];
            path.extend((1..x).map(|i| (i, 0, '─')));
            path.extend((right..w - 1).map(|i| (i, 0, '─')));
            path.push((w - 1, 0, '╮'));
            path.extend((1..h - 1).map(|y| (w - 1, y, '│')));
            path.push((w - 1, h - 1, '╯'));
            path.extend((1..w - 1).rev().map(|i| (i, h - 1, '─')));
            path.push((0, h - 1, '╰'));
            path.extend((1..h - 1).rev().map(|y| (0, y, '│')));
            for (i, &(px, py, c)) in path.iter().enumerate() {
                let ink = if mode >= 16 {
                    Some(special_border(mode, px, py, w, h, a, live, border_time))
                } else if mode >= 10 {
                    Some(
                        B | super::ambience::ribbon(
                            mode,
                            i as f32 / path.len() as f32,
                            border_time,
                        ),
                    )
                } else {
                    light(mode, i as f64, path.len() as f64, border_time as f64, t)
                };
                if let Some(color) = ink {
                    self.put(px, py, c, color | BORDER_INK);
                }
            }
        }
        let shimmer = 0.5 + 0.5 * (t * 3.2).sin();
        for (i, c) in badge.chars().enumerate() {
            self.put(
                x + i,
                0,
                c,
                B | if c == '♪' {
                    mix(0x00f5ff, 0xff2ae6, shimmer)
                } else {
                    mix(0xffe682, 0xfffff5, shimmer * 0.6)
                },
            )
        }
        if a.on("wave_enabled") && l.wave_rows > 0 {
            let bottom_y = l.wave_top + l.wave_rows - 1;
            let width = w - 6;
            let half = width.div_ceil(2);
            let playing = a.playing();
            let total_steps = (l.wave_rows * 8) as f64;
            for i in 0..half {
                let p = i as f64;
                if !playing {
                    let ch = if i % 2 == 0 { '·' } else { ' ' };
                    self.put(3 + i, bottom_y, ch, 0x4e4e4e);
                    if i != width - 1 - i {
                        self.put(w - 4 - i, bottom_y, ch, 0x4e4e4e);
                    }
                    continue;
                }
                let (v, pk, base_col) = if live {
                    let slot = half - 1 - i;
                    let value = a.spectrum(slot, half) as f64;
                    let peak = (a.spectrum_peak(slot, half) as f64).max(value);
                    let col = hsv(
                        0.56 - p / width as f64 * 0.38 - a.reaction.energy as f64 * 0.32,
                        0.84,
                        1.,
                    );
                    (value, peak, col)
                } else {
                    let sim = |tm: f64| {
                        let raw = ((tm * 7.5 + p * 0.34).sin() * 0.5
                            + (tm * 13. - p * 0.61).sin() * 0.3
                            + (tm * 4.2 + p * 0.19).cos() * 0.2)
                            .abs();
                        (raw * 1.18 * (0.25 + 0.75 * p / 5.).min(1.)).min(1.)
                    };
                    let value = sim(t);
                    let peak = value.max(sim(t - 0.14) * 0.96).max(sim(t - 0.26) * 0.88);
                    let col = mix(
                        hsv(p / width as f64 - t * 0.25, 0.9, 0.95),
                        0xffffff,
                        value * 0.32,
                    );
                    (value, peak, col)
                };
                if l.wave_rows == 1 {
                    let glyph = if v <= 0.01 {
                        ' '
                    } else {
                        ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][((v * 8.) as usize).min(7)]
                    };
                    let ink = B | base_col;
                    self.put(3 + i, bottom_y, glyph, ink);
                    if i != width - 1 - i {
                        self.put(w - 4 - i, bottom_y, glyph, ink);
                    }
                    continue;
                }
                let units = if v <= 0.01 {
                    0
                } else {
                    (v * total_steps).round() as usize
                };
                let peak_units = (pk * total_steps).round() as usize;
                for r in 0..l.wave_rows {
                    let py = bottom_y - r;
                    let fill = units.saturating_sub(r * 8).min(8);
                    let tier_col = match r {
                        0 => mix(base_col, 0x16e0b0, 0.18),
                        1 => mix(base_col, 0xff6ad5, 0.28),
                        _ => mix(base_col, 0xfff0a6, 0.56),
                    };
                    let (ch, ink) = if fill > 0 {
                        let glyph = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][fill - 1];
                        let crest = if units <= (r + 1) * 8 { 0.26 } else { 0. };
                        (glyph, B | mix(tier_col, 0xffffff, crest))
                    } else if peak_units > units + 1
                        && peak_units > r * 8
                        && peak_units <= (r + 1) * 8
                    {
                        let sub = peak_units - r * 8;
                        let cap = if sub <= 3 {
                            '▁'
                        } else if sub <= 6 {
                            '▪'
                        } else {
                            '▔'
                        };
                        (cap, B | mix(tier_col, 0xffffff, 0.72))
                    } else {
                        (' ', 0)
                    };
                    if ch != ' ' {
                        self.put(3 + i, py, ch, ink);
                        if i != width - 1 - i {
                            self.put(w - 4 - i, py, ch, ink);
                        }
                    }
                }
            }
        }
    }
}
