use super::*;
#[path = "particles.rs"]
mod particles;
use particles::Particles;
const PAPER: u32 = 0xffffff;
const AUTUMN: [u32; 4] = [0xffd750, 0xff9b2d, 0xeb5f2d, 0xd23737];
const PASTEL: [u32; 5] = [0x91f5eb, 0xaaebff, 0xd7c3ff, 0xffc3e6, 0xb9ffc8];
const REST: [u32; 30] = [
    0x6c6c6c, 0, 0x00af41, 0x5f2314, 0x375f78, 0x462d69, TRACK, 0x503c73, 0x46555f, 0x2d415f,
    0x5f4119, 0x373c4b, 0x46323c, 0x556978, 0x694632, 0x195564, TRACK, 0x5f5f6e, 0x46484e,
    0xff416e, 0x413769, 0x2d3773, 0x5a6273, 0x4b465f, 0x1e4b78, 0x5f3755, 0x5f3237, 0x28a0e1,
    0x23553c, 0x415569,
];
fn ramp(colors: &[u32], level: f64) -> u32 {
    let v = level * (colors.len() - 1) as f64;
    let i = (v as usize).min(colors.len() - 2);
    mix(colors[i], colors[i + 1], v - i as f64)
}
fn sym(s: &str, n: usize) -> char {
    s.chars().nth(n % s.chars().count()).unwrap()
}
impl Frame {
    pub(super) fn original(
        &mut self,
        a: &App,
        index: usize,
        fill: usize,
        typing: bool,
        mid: usize,
        bottom: usize,
        t: f64,
    ) {
        let line = &a.lines[index];
        let fx = a.fx();
        let sweep = a.on("music_show_rest");
        let now = a.pos + a.offset();
        let times = line.word_times(
            a.lines.get(index + 1).map_or(f32::INFINITY, |l| l.at),
            sweep,
        );
        let chars: Vec<_> = line.text.chars().collect();
        let mut words = vec![None; chars.len()];
        for (i, &(start, end, _)) in times.iter().enumerate() {
            words[start..end].fill(Some(i))
        }
        let active = if typing {
            words
                .get(fill.saturating_sub(1))
                .copied()
                .flatten()
                .or_else(|| words.get(fill).copied().flatten())
        } else {
            None
        };
        let width = self.w - 6;
        let mut rows = vec![];
        let mut start = 0;
        while chars.len() - start > width && rows.is_empty() && bottom >= 5 {
            let cut = chars[start..=start + width]
                .iter()
                .rposition(|c| *c == ' ')
                .filter(|i| *i > 0);
            let end = start + cut.unwrap_or(width);
            rows.push((start, chars[start..end].to_vec()));
            start = end + usize::from(cut.is_some())
        }
        let mut tail = chars[start..].to_vec();
        if tail.len() > width {
            tail.truncate(width);
            tail[width - 1] = '…'
        }
        rows.push((start, tail));
        let below = mid + rows.len();
        let (scale, rate) = match fx {
            2 => (997, 16.),
            5 => (313, 20.),
            8 => (131, 18.),
            22 => (71, 10.),
            _ => (0, 0.),
        };
        let tick = (t * rate) as usize;
        let mut random = (scale > 0).then(|| Particles::new(index * scale + tick));
        let mut emit = |x: usize, y: usize, c: char, fg: u32, bg: u32| {
            if (3..width + 3).contains(&x) && (2..bottom).contains(&y) {
                self.put(x, y, c, fg);
                if bg != 0 {
                    self.panel(y, x, 1, bg)
                }
            }
        };
        if fx == 2 {
            let rng = random.as_mut().unwrap();
            for k in 0..8.min(width / 5) {
                emit(
                    3 + rng.index(width),
                    if k % 2 == 0 { mid - 1 } else { below },
                    sym("01|:·", rng.index(5)),
                    ((90 + rng.index(101)) as u32) << 8 | 40,
                    0,
                )
            }
        }
        for (k, (start, text)) in rows.iter().enumerate() {
            let len = text.len();
            if len == 0 {
                continue;
            }
            let n = fill.saturating_sub(*start).min(len);
            let size = len as f64;
            let row = k as f64;
            let y = mid + k;
            let mut sx = 3 + (width - len) / 2;
            let burst = fx == 8 && tick % 9 <= 1;
            if burst {
                sx = (sx + random.as_mut().unwrap().index(3) - 1).clamp(3, width + 3 - len)
            }
            let center = len / 2;
            let half = n.div_ceil(2);
            let left = center.saturating_sub(half);
            let right = len.min(center + half + len % 2);
            let spot = n.saturating_sub(1);
            let beat = if a.reactive() {
                if a.playing() {
                    a.reaction.bass as f64
                } else {
                    0.
                }
            } else {
                (t * 5.2).sin().abs().powi(3)
            };
            for (j, &ch) in text.iter().enumerate() {
                let x = sx + j;
                let p = j as f64;
                let d = j.abs_diff(spot);
                let word = words[start + j];
                let wi = word.unwrap_or(0);
                let age = word.map_or(1., |w| (now - times[w].2).max(0.) as f64);
                let beam = (-(d as f64 / 5.5).powi(2)).exp();
                if matches!(fx, 2 | 17 | 27) && ch == ' ' {
                    continue;
                }
                let sung = match fx {
                    12 => (left..right).contains(&j),
                    19 => j + 1 < n || j + 1 == n && typing,
                    _ => j < n,
                };
                if !sung {
                    if !sweep && !(fx == 2 && j < n + 4 || fx == 27 && j < n + 3) {
                        continue;
                    }
                    let glyph = match fx {
                        2 => sym("0123456789ABCDEF#$%&*@+~", j * 7 + tick + k * 3),
                        27 => sym("01", j + (t * 14.) as usize + k),
                        _ => ch,
                    };
                    let ink = match fx {
                        1 => mix(0, hsv(p * 0.045 - t * 0.2, 0.6, 0.45), 0.7),
                        11 => mix(0x373c4b, 0xc8c3a5, beam * 0.7),
                        _ => REST[fx],
                    };
                    emit(x, y, glyph, ink, 0);
                    continue;
                }
                let mut mark = ch;
                let mut bg = 0;
                let mut yy = y;
                let ink = match fx {
                    0 => {
                        let c = NEON[(index * 5 + wi) % 12];
                        let phase = index as f64 * 1.7 + wi as f64 * 0.9;
                        if word.is_some() && word == active {
                            bg = mix(0, c, 0.17);
                            mix(c, PAPER, 0.35 + 0.25 * (0.5 + 0.5 * (t * 8. + phase).sin()))
                        } else {
                            mix(0, c, 0.78 + 0.22 * (0.5 + 0.5 * (t * 3.5 + phase).sin()))
                        }
                    }
                    1 => {
                        let dist = (p - ((t * 18.) % (size + 12.) - 6.)).abs();
                        mix(
                            hsv(p * 0.045 - t * 0.35 + row * 0.18, 0.92, 1.),
                            PAPER,
                            0.65 * (1. - dist / 4.),
                        )
                    }
                    2 => {
                        if d < 2 {
                            bg = 0x003012;
                            0xd2ffdc
                        } else {
                            mix(0, 0x3cf56e, 0.8 + 0.2 * (t * 4. + p * 0.3).sin())
                        }
                    }
                    3 => {
                        let f = 0.5 + 0.5 * (t * 11. + p * 0.8 + row * 2.1).sin();
                        if d <= 2 && typing {
                            bg = 0x4b1400;
                            mix(0xffd228, 0xffffdc, f * 0.8)
                        } else {
                            mix(0xff410a, 0xffdc32, p / size * 0.65 + f * 0.35)
                        }
                    }
                    4 => {
                        let f = 0.5 + 0.5 * (t * 6. + p * 1.1).sin();
                        if d < 3 && typing {
                            bg = 0x0a2d41;
                            mix(0x78e1ff, PAPER, f * 0.85)
                        } else {
                            mix(0x50c3ff, 0xe1f8ff, f)
                        }
                    }
                    5 => {
                        let rng = random.as_mut().unwrap();
                        if rng.sample() < 0.14 || word == active {
                            bg = 0x2a0a48;
                            if rng.sample() < 0.5 {
                                0xf0faff
                            } else {
                                0xc35fff
                            }
                        } else {
                            mix(0x963cff, 0x00ebff, 0.5 + 0.5 * (t * 9. + p * 0.7).sin())
                        }
                    }
                    6 => {
                        let level = if a.reactive() {
                            a.bars[j % 32] as f64
                        } else {
                            0.5 + 0.5 * (p - t * 5.).sin()
                        };
                        mix(0x00f5d2, 0xff32be, level)
                    }
                    7 => {
                        let b = (t * 1.35).fract();
                        let pulse = (-((b - 0.12) * 14.).powi(2)).exp()
                            + 0.7 * (-((b - 0.30) * 14.).powi(2)).exp();
                        let dist = (p - size / 2.).abs() / (size / 2.).max(1.);
                        mix(
                            mix(0xff50aa, 0x7d6eff, dist),
                            0xfff0ff,
                            0.2 * pulse + 0.7 * (1. - (dist - b * 1.6).abs() * 2.5).max(0.) * pulse,
                        )
                    }
                    8 => {
                        let rng = random.as_mut().unwrap();
                        if burst && ch != ' ' && rng.sample() < 0.18 {
                            mark = sym("▓▒░#%@$&=", rng.index(9));
                            bg = 0x2a0026;
                            [0xff146e, 0x00f5ff, PAPER][rng.index(3)]
                        } else {
                            match (j + tick) % 7 {
                                0 if typing => {
                                    bg = 0x200016;
                                    0xff2382
                                }
                                1 if typing => {
                                    bg = 0x001c24;
                                    0x00f5ff
                                }
                                _ => {
                                    if (j + k) % 2 == 0 {
                                        0x00f5ff
                                    } else {
                                        0xff55af
                                    }
                                }
                            }
                        }
                    }
                    9 => {
                        if d == 0 && typing {
                            bg = 0x46370a;
                            0xffffeb
                        } else if d <= 6 {
                            mix(0xffeb5a, 0x46d2ff, d as f64 / 6.)
                        } else {
                            0x6ed7ff
                        }
                    }
                    10 => {
                        if d == 0 && typing {
                            bg = 0x5f3700;
                            0xffffdc
                        } else {
                            mix(0, 0xffb937, if k % 2 == 1 { 0.85 } else { 1. })
                        }
                    }
                    11 => {
                        if beam > 0.35 {
                            bg = mix(0, 0xffe182, beam * 0.2)
                        }
                        mix(0x737d96, 0xfff5b9, beam)
                    }
                    12 => mix(
                        0xffeb78,
                        0xff4b7d,
                        j.abs_diff(center) as f64 / (size / 2.).max(1.),
                    ),
                    13 => mix(
                        PASTEL[wi % 5],
                        PAPER,
                        if word == active { 0.45 } else { 0. },
                    ),
                    14 => ramp(&AUTUMN, 0.5 + 0.5 * (t * 2.5 + p * 0.22).sin()),
                    15 => {
                        if y + 1 == below && ch != ' ' {
                            emit((x + 1).min(width + 2), y + 1, ch, 0x005573, 0)
                        }
                        if (t * 5.) as usize % (rows.len() + 2) == k + 1 {
                            bg = 0x00374b;
                            0xd7ffff
                        } else {
                            0x00e1ff
                        }
                    }
                    16 => {
                        if word.is_some() {
                            mix(NEON[(index * 3 + wi) % 12], PAPER, 0.65 * (-age * 5.).exp())
                        } else {
                            TRACK
                        }
                    }
                    17 => {
                        let f = (t * 7.5 - p * 0.45 + row * 1.2).sin();
                        let threshold = if rows.len() == 2 { 0.25 } else { 0.5 };
                        if k == 0 && f > threshold {
                            yy -= 1
                        } else if y + 1 == below && f < -threshold {
                            yy += 1
                        }
                        hsv(p * 0.05 + t * 0.25, 0.88, 1.)
                    }
                    18 => {
                        if word.is_some() && word == active {
                            bg = 0x911620;
                            0xfff0eb
                        } else {
                            mix(0x737882, 0xf2eee1, age * 2.5)
                        }
                    }
                    19 => {
                        if d == 0 {
                            bg = 0x820f5f;
                            PAPER
                        } else {
                            0x00ebff
                        }
                    }
                    20 => {
                        let angle = p * 0.35 - t * 3. + row * 1.5;
                        mix(
                            mix(0x7355ff, 0x00ebff, 0.5 + 0.5 * angle.sin()),
                            0xffebff,
                            if (angle * 2.).cos() > 0.85 { 0.65 } else { 0. },
                        )
                    }
                    21 => {
                        if d <= 1 && typing {
                            bg = 0x4b1605
                        }
                        let heat = 1. - d as f64 / 14.;
                        ramp(
                            &[0x2850ff, 0xaf28dc, 0xff372d, 0xffaf19, 0xffffc8],
                            if heat < 0.01 {
                                0.15 + 0.1 * (t * 3. + p * 0.4).sin()
                            } else {
                                heat
                            },
                        )
                    }
                    22 => {
                        if random.as_mut().unwrap().sample() < 0.14 || d == 0 && typing {
                            mix(hsv(p * 0.13 + t * 0.9, 0.75, 1.), PAPER, 0.35)
                        } else {
                            let v = (240. * (0.85 + 0.15 * (t * 5. + p * 0.6).sin())) as u32;
                            v << 16 | (v + 10) << 8 | 255
                        }
                    }
                    23 => {
                        let dist = (p - size / 2.).abs();
                        mix(
                            hsv(dist * 0.08 - t * 0.4 + row * 0.25, 0.9, 1.),
                            PAPER,
                            if dist as usize == ((t * 8.) % (size / 2.).max(1.)) as usize {
                                0.55
                            } else {
                                0.
                            },
                        )
                    }
                    24 => mix(
                        mix(
                            0x1982ff,
                            0x8cfaff,
                            0.5 + 0.5 * (t * 4.5 - p * 0.35 + row).sin(),
                        ),
                        PAPER,
                        if d < 2 && typing { 0.7 } else { 0. },
                    ),
                    25 => ramp(
                        &[0x8737e1, 0xf54b9b, 0xff8755, 0xffdc5f],
                        (p / (size - 1.).max(1.) + 0.15 * (t * 2.5 + row).sin()).rem_euclid(1.),
                    ),
                    26 => {
                        if word == active && beat > 0.5 {
                            bg = 0x500f19
                        }
                        mix(
                            if word == active { 0xff415f } else { 0xffb93c },
                            0xffffeb,
                            0.55 * beat,
                        )
                    }
                    27 => {
                        if d == 0 {
                            bg = 0x0f416e;
                            PAPER
                        } else {
                            0x5fd7ff
                        }
                    }
                    28 => {
                        if word == active {
                            bg = 0x0a3e24;
                            0xfff08c
                        } else {
                            mix(0x19d27d, 0xa5ffb9, 0.5 + 0.5 * (t * 4. + p * 0.25).sin())
                        }
                    }
                    _ => {
                        if y + 1 == below && ch != ' ' {
                            emit(
                                x,
                                y + 1,
                                if (t * 6. + p) as usize % 9 == 0 {
                                    '~'
                                } else {
                                    ch
                                },
                                mix(0, 0x5ab9eb, 0.45 + 0.25 * (t * 5. + p * 0.7).sin()),
                                0,
                            )
                        }
                        mix(0xafebff, PAPER, if d < 2 { 0.35 } else { 0. })
                    }
                };
                emit(x, yy, mark, B | ink, bg)
            }

            match fx {
                0 if !sweep && n < len && (typing || (t * 3.) as usize % 2 == 0) => {
                    let c = NEON[(index * 5 + active.unwrap_or(0)) % 12];
                    emit(sx + n, y, '▌', B | mix(c, PAPER, 0.5), mix(0, c, 0.18))
                }
                3 if n > 0 => {
                    let tick = (t * 12.) as usize;
                    for e in 0..4 {
                        emit(
                            sx + (e * 11 + tick + k * 5) % n,
                            mid - 1,
                            sym("*·^~", tick + e),
                            mix(0xff500a, 0xffe650, ((tick + e) % 3) as f64 / 2.),
                            0,
                        )
                    }
                }
                4 => {
                    for e in 0..4 {
                        let phase = (t * 5.) as usize + e * 3;
                        emit(
                            sx + (phase * 7 + e * 9) % len,
                            if e % 2 == 0 { mid - 1 } else { below },
                            sym("*+°·", phase + e),
                            B | 0xd2f5ff,
                            0,
                        )
                    }
                }
                5 if typing && n > 0 => {
                    let rng = random.as_mut().unwrap();
                    emit(
                        (sx + n - 3 + rng.index(5)).clamp(3, width + 2),
                        if tick % 2 == 0 { mid - 1 } else { below },
                        sym("/\\*~", rng.index(4)),
                        B | 0x00f5ff,
                        0,
                    )
                }
                8 if burst && n > 3 => {
                    let x = (sx + random.as_mut().unwrap().index(n)).min(width - 1);
                    for (j, ch) in "▒░=".chars().enumerate() {
                        emit(
                            x + j,
                            if k == 0 { mid - 1 } else { below },
                            ch,
                            if j == 1 { 0xff146e } else { 0x00f5ff },
                            0,
                        )
                    }
                }
                9 => {
                    let x = (t * 28. + row * 17.) as usize % width;
                    for (j, ch) in "*━─·".chars().enumerate() {
                        emit(
                            3 + x - j,
                            mid - 1,
                            ch,
                            B | mix(0xfff5a0, 0x3c8cdc, j as f64 / 3.),
                            0,
                        )
                    }
                }
                10 if !sweep && n < len && (t * 4.) as usize % 2 == 0 => {
                    emit(sx + n, y, '█', B | 0xffd25a, 0)
                }
                11 if n > 0 => emit(sx + spot, mid - 1, '▼', B | 0xfff096, 0),
                12 if half > 0 => {
                    emit(sx + left - 1, y, '«', B | 0xffd75a, 0);
                    emit(sx + right, y, '»', B | 0xffd75a, 0)
                }
                15 if n > 0 => {
                    emit(sx - 2, y, '[', B | 0x00f5ff, 0);
                    emit(sx + len + 1, y, ']', B | 0x00f5ff, 0)
                }
                19 => {
                    for j in 0..len {
                        emit(
                            sx + j,
                            mid - 1,
                            if j == spot { '*' } else { '━' },
                            if j == spot {
                                WHITE
                            } else if j < spot {
                                0x00d7ff
                            } else {
                                0xff3773
                            },
                            0,
                        )
                    }
                }
                24 if y + 1 == below => {
                    for j in (0..len).step_by(2) {
                        emit(sx + j, below, sym("~·", (t * 5.) as usize + j), 0x41c3ff, 0)
                    }
                }
                26 if n > 0 => {
                    let amp = 1 + (beat * 2.) as usize;
                    emit(
                        sx - amp,
                        y,
                        if amp == 1 { '[' } else { '(' },
                        B | 0xff5a6e,
                        0,
                    );
                    emit(
                        sx + len - 1 + amp,
                        y,
                        if amp == 1 { ']' } else { ')' },
                        B | 0xff5a6e,
                        0,
                    )
                }
                _ => {}
            }
        }
        let edge = |e: usize| if e % 2 == 0 { mid - 1 } else { below };
        match fx {
            7 => {
                for e in 0..5 {
                    emit(
                        3 + (e * 11 + (t * 4.) as usize) % width,
                        edge(e),
                        sym("*+·", e),
                        0xd2aaff,
                        0,
                    )
                }
            }
            13 => {
                for e in 0..5 {
                    emit(
                        3 + ((e * 9) as f64 + (t * 2. + e as f64).sin() * 3.)
                            .rem_euclid(width as f64) as usize,
                        edge((t * 3.) as usize + e),
                        sym("oO°·", (t * 4.) as usize + e),
                        PASTEL[e],
                        0,
                    )
                }
            }
            14 => {
                for e in 0..4 {
                    emit(
                        3 + ((e * 12) as f64 + t * 6. + (t + e as f64).sin() * 2.)
                            .rem_euclid(width as f64) as usize,
                        edge(e),
                        sym("~,*·", e),
                        AUTUMN[e],
                        0,
                    )
                }
            }
            20 => {
                for e in 0..6 {
                    emit(
                        3 + (e * 8 + (t * 5.) as usize) % width,
                        edge(e),
                        sym(".*+·", e),
                        B | 0xcdc3ff,
                        0,
                    )
                }
            }
            22 => {
                for e in 0..4 {
                    emit(
                        3 + random.as_mut().unwrap().index(width),
                        edge(e),
                        sym("*+", e),
                        B | 0xf0faff,
                        0,
                    )
                }
            }
            _ => {}
        }
    }
}
