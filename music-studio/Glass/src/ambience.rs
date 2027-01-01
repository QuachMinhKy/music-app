use super::*;
use std::f32::consts::TAU;
const ICON: [char; 13] = [
    '●', '•', '•', '│', '✿', '◆', '•', '1', '○', '·', ' ', '✦', '.',
];
fn noise(i: usize) -> f32 {
    let mut v = (i as u32).wrapping_mul(2654435761);
    v = (v ^ (v >> 16)).wrapping_mul(2246822519);
    (v ^ (v >> 13)) as f32 / u32::MAX as f32
}
pub fn ribbon(mode: usize, phase: f32, t: f32) -> u32 {
    let pulse =
        |p: f32, spread: f32| (-(((phase - p + 0.5).rem_euclid(1.) - 0.5) / spread).powi(2)).exp();
    match mode {
        10 => {
            let d = (t * 0.24 - phase).rem_euclid(1.);
            blend(
                0x11162e,
                blend(0x33ccff, WHITE, (-d * 170.).exp()),
                (-d * 8.).exp(),
            )
        }
        11 => {
            let p = phase * TAU;
            blend(
                blend(0x40f7ba, 0x33bded, (p * 3. + t * 0.85).sin() * 0.5 + 0.5),
                0xc07aff,
                (p * 2. - t * 0.65).cos() * 0.5 + 0.5,
            )
        }
        12 => {
            let wave = pulse(t * 0.27, 0.09) + pulse(0.5 + t * 0.27, 0.09);
            blend(0, 0xff4885, 0.32 + 0.68 * wave)
        }
        13 => {
            let tick = (t * 3.) as usize;
            let p = noise(tick);
            let power = pulse(p, 0.08)
                * noise((phase * 70.) as usize + tick)
                * (-3. * (t * 3.).fract()).exp();
            blend(0x302b60, 0xc6faff, power * 2.)
        }
        14 => blend(0x183052, 0x67ffe0, 0.5 - 0.5 * (t * 1.65).cos()),
        _ => {
            let l = pulse(t * 0.17, 0.095);
            let r = pulse(0.5 - t * 0.17, 0.095);
            blend(
                blend(blend(0x150e31, 0x00d8ff, l), 0xff4486, r),
                WHITE,
                l * r,
            )
        }
    }
}
impl Frame {
    pub(super) fn ambience(&mut self, a: &App, bottom: usize, time: f32) {
        let mode = a.active_snow_idx();
        if mode == 10 || bottom <= 3 {
            return;
        }
        let icon = ICON[mode];
        let w = (self.w - 2) as f32;
        let h = (bottom - 2) as f32;
        let mid = 2 + (bottom - 2) / 2;
        let t = time + if a.reactive() { a.reaction.drift } else { 0. };
        let intensity = if mode == 12 {
            1.
        } else if a.reactive() && a.playing() {
            0.67 + 0.55 * a.reaction.energy + 1.45 * a.pulse()
        } else {
            1.
        };
        let mut dot = |x: f32, y: f32, c: u32, alpha: f32| {
            if !(0.0..h).contains(&y) {
                return;
            }
            let x = 1 + x.rem_euclid(w) as usize;
            let y = 2 + y as usize;
            let dim = if a.menu != Menu::Closed {
                0.45
            } else {
                match y.abs_diff(mid) {
                    0 | 1 => 0.14,
                    2 => 0.25,
                    3 => 0.55,
                    _ => 1.,
                }
            };
            let power = alpha * dim * intensity;
            if power > 0.045 {
                self.put(x, y, icon, PARTICLE_INK | blend(0, c, power))
            }
        };
        let count = [43, 44, 62, 17, 24, 27, 22, 21, 19, 35, 0, 31, 16][mode];
        for i in 0..count {
            let seed = i * 7 + mode * 331 + 1;
            let x = noise(seed) * w;
            let y = noise(seed + 1) * h;
            let phase = noise(seed + 2) * TAU;
            let speed = 0.8 + noise(seed + 3) * 0.4;
            let depth = (i % 3) as f32;
            let alpha = 0.32 + 0.29 * depth;
            let wind = (time * 0.7 + phase).sin();
            match mode {
                0 | 1 | 2 => {
                    let vx = if mode == 2 { t * 4. } else { 0. };
                    let dy = (1.2 + depth * 1.55) * speed * if mode == 2 { 1.6 } else { 1. };
                    dot(
                        x + vx + wind * (0.55 + depth * 0.28) + (time * 0.36).sin() * 1.7,
                        (y + t * dy) % h,
                        if mode == 1 {
                            hue(phase + time * 0.7)
                        } else {
                            0xe5f5ff
                        },
                        alpha,
                    )
                }
                3 => {
                    let head = (y + t * speed * 10.) % (h + 4.);
                    for j in 0..4 {
                        let py = head - j as f32;
                        dot(
                            x,
                            py,
                            0x82cfff,
                            alpha * (1. - j as f32 * 0.24) * ((h - py) * 0.8).min(1.),
                        )
                    }
                }
                4 | 5 => {
                    let spin = (time * 2.6 + phase).cos();
                    dot(
                        x + wind * 2.5 + (time * 0.5).sin() * 4. + spin * 0.55,
                        (y + t * speed * (1.3 + depth * 0.5)) % h,
                        if mode == 4 { 0xffa4cb } else { 0xff9341 },
                        alpha * (0.6 + spin.abs() * 0.4),
                    )
                }
                6 => dot(
                    x + wind * 3. + (phase + time * 1.3).sin(),
                    (y + (time * 0.85 + phase * 3.).cos() * 1.8).rem_euclid(h),
                    0xdfff62,
                    0.12 + 0.85 * (0.5 + 0.5 * (time * speed * 2. + phase).sin()).powi(2),
                ),
                7 => {
                    let yy = (y + t * speed * 5.) % h;
                    for j in 0..4 {
                        dot(x, yy - j as f32, 0x49ff84, alpha * (1. - j as f32 * 0.23))
                    }
                }
                8 => dot(
                    x + wind,
                    (y - t * speed * 1.8).rem_euclid(h),
                    0x91eaff,
                    alpha,
                ),
                9 => {
                    let age = ((y + t * speed * 2.5) / h).fract();
                    dot(
                        x + wind * age * 2.,
                        (1. - age) * h,
                        blend(0xffda73, 0xde3420, age),
                        alpha * (1. - age * age),
                    )
                }
                11 => dot(
                    x,
                    y,
                    0xbbcbff,
                    0.14 + 0.7 * (0.5 + 0.5 * (time * speed * 2.3 + phase).cos()).powi(3),
                ),
                12 => {
                    let head = (y + time * speed * 3.2) % (h + 4.);
                    for j in 0..4 {
                        let py = head - j as f32;
                        dot(
                            x,
                            py,
                            0xeaf4ff,
                            alpha * (1. - j as f32 * 0.24) * ((h - py) * 0.8).min(1.),
                        )
                    }
                }
                _ => {}
            }
        }
        if mode == 11 {
            let step = time / 4.6;
            let head = step.fract() * w * 3.;
            let start = noise(step as usize + 51) * h * 0.45;
            for i in 0..7 {
                let x = head - i as f32;
                if (0.0..w).contains(&x) {
                    dot(x, start + x * 0.14, 0xd4ecff, 1. - i as f32 / 7.)
                }
            }
        }
    }
}
impl Frame {
    pub(super) fn shimmer_row(&mut self, a: &App, fx: usize, s: &str, n: usize, y: usize, t: f32) {
        let len = s.chars().count();
        let start = (self.w - s.width()) / 2;
        let mut x = start;
        let sweep = a.on("music_show_rest");
        let mut word = 0usize;
        let word_count = s.split_whitespace().count().max(1);
        let shine = (t * 1.8) % word_count as f32;
        for (j, ch) in s.chars().enumerate() {
            let width = ch.width().unwrap_or(1);
            if ch.is_whitespace() {
                word += 1;
                self.put(x, y, ' ', 0);
                x += width;
                continue;
            }
            let p = j as f32;
            let d = n as f32 - p - 1.;
            let front = d >= 0.;
            let halo = (-d.abs() * 0.35).exp();
            let pulse = 0.5 + 0.5 * (t * 2. + p * 0.25).sin();
            if !front && fx != 44 {
                if fx == 45 && d >= -4. {
                    let offset = (d.abs() * 0.5).ceil() as usize;
                    self.put(
                        x,
                        y.saturating_sub(offset),
                        '✦',
                        blend(0x604cbd, WHITE, halo),
                    )
                }
                if sweep {
                    self.put(x, y, ch, 0x5b6882)
                }
                x += width;
                continue;
            }
            let mut bg = 0;
            let ink = match fx {
                40 => {
                    let neon = blend(0x30fcfc, 0xf378ff, pulse);
                    bg = blend(0, neon, 0.10 + halo * 0.23);
                    for yy in [y - 1, y + 1] {
                        if yy < self.h - 2 && self.cells[yy * self.w + x].0 == ' ' {
                            self.panel(yy, x, 1, blend(0, neon, 0.035 + 0.065 * halo))
                        }
                    }
                    blend(neon, WHITE, 0.22 + halo * 0.65)
                }
                41 => {
                    let crest = (t * 9.).rem_euclid(len as f32 + 14.) - 7.;
                    let glow = (-((p - crest) / 4.6).powi(2)).exp();
                    blend(blend(0x9677d9, 0x70e4e8, pulse), 0xfff8ed, glow)
                }
                42 => {
                    if d < 7. && j % 2 == 0 {
                        let drift = (t * 1.6 + noise(j)).fract();
                        let py = y - (1 + (drift * 1.99) as usize);
                        let px = x.saturating_add_signed(
                            ((phase_for(j, t)).sin() * drift * 2.).round() as isize,
                        );
                        if py >= 2 && px < self.w && self.cells[py * self.w + px].0 == ' ' {
                            self.put(px, py, '·', blend(0xffde68, 0x674012, drift))
                        }
                    }
                    blend(0xfa9b28, 0xfff3b7, halo)
                }
                43 => {
                    let ripple = (p * 0.45 - t * 3.6).sin();
                    self.put(
                        x,
                        y + 1,
                        if ripple > 0.7 { '~' } else { ch },
                        blend(0x17416b, 0x5397b7, 0.5 + ripple * 0.48),
                    );
                    blend(0x68d2ff, WHITE, halo)
                }
                44 => {
                    if front {
                        0xfff9e8
                    } else {
                        0xb3bdce
                    }
                }
                45 => blend(0xb5a1ff, 0xfff6ce, halo),
                46 => {
                    let wave = (t * 1.1 + p * 0.18 + (p * 0.08 - t).sin()).sin();
                    blend(0x4affac, blend(0x5adaff, 0xd285ff, pulse), 0.5 + wave * 0.5)
                }
                47 => {
                    bg = blend(0, 0x7752d8, 0.42 * halo);
                    if d < 6. {
                        self.put(x, y + 1, ch, blend(0x111324, 0x935ed9, halo * 0.7))
                    }
                    blend(0x7bacff, WHITE, halo)
                }
                48 => blend(0xa9e897, 0xffef8c, halo),
                _ => {
                    let phase = shine.fract();
                    let word_start = s
                        .chars()
                        .take(j)
                        .collect::<String>()
                        .rsplit(' ')
                        .next()
                        .unwrap_or("")
                        .chars()
                        .count();
                    let span = s
                        .split_whitespace()
                        .nth(word)
                        .map_or(1, |v| v.chars().count());
                    let edge = if word == shine as usize {
                        (-((word_start as f32 - phase * span as f32) / 1.4).powi(2)).exp()
                    } else {
                        0.
                    };
                    blend(blend(0x8d98b2, 0xc2d7ee, pulse), 0xfff8d2, edge)
                }
            };
            if bg != 0 {
                self.panel(y, x, width, bg)
            }
            self.put(x, y, ch, ink | B);
            x += width
        }
        if fx == 48 {
            for i in 0..5 {
                let phase = phase_for(i, t);
                let x = start + ((0.5 + 0.49 * phase.cos()) * s.width() as f32) as usize;
                let yy = if (phase * 1.6).sin() > 0. {
                    y - 1
                } else {
                    y + 1
                };
                if x < self.w && yy < self.h && self.cells[yy * self.w + x].0 == ' ' {
                    self.put(
                        x,
                        yy,
                        '•',
                        blend(0x335227, 0xfffc85, 0.5 + 0.5 * (phase * 3.).sin()),
                    )
                }
            }
        }
    }
}
fn phase_for(j: usize, t: f32) -> f32 {
    noise(j + 8) * TAU + t * (0.8 + noise(j + 2))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn blank() -> Frame {
        Frame {
            tools_row: 0,
            selected_row: None,
            menu_scroll: None,
            menu_text: Vec::new(),
            controls: None,
            w: 52,
            h: 26,
            cells: vec![(' ', 0); 52 * 26],
            pad: 0,
            vpad: 0,
            bg: vec![0; 52 * 26],
        }
    }
    #[test]
    fn one_glyph_per_background() {
        let mut a = App::new(crate::root());
        a.menu = Menu::Closed;
        for (i, (id, _)) in SNOW_EFFECTS.iter().enumerate() {
            a.cfg["snow_id"] = (*id).into();
            let mut seen = std::collections::HashSet::new();
            for j in 0..30 {
                let mut f = blank();
                f.ambience(&a, 15, j as f32 * 0.23);
                seen.extend(f.cells.into_iter().map(|pair| pair.0).filter(|c| *c != ' '));
            }
            if *id == "snow_off" {
                assert!(seen.is_empty())
            } else {
                assert_eq!(seen, std::collections::HashSet::from([ICON[i]]))
            }
        }
    }
}
