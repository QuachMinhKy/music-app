use crate::{app::*, catalog::*};
use std::fmt::Write;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};
#[path = "ambience.rs"]
mod ambience;
pub use ambience::ribbon;
#[path = "classic.rs"]
mod classic;
#[path = "effects.rs"]
mod effects;
use classic::*;
const MINT: u32 = ACC;
const DIM: u32 = 0xa8a8a8;
const WHITE: u32 = 0x1ffffff;
const GOLD: u32 = 0xffc174;
// Temporary markers, stripped after the theme palette is applied.
const BORDER_INK: u32 = 1 << 25;
const PARTICLE_INK: u32 = 1 << 26;
pub const BOLD_FLAG: u32 = B;
pub type Cell = (char, u32);
/// Native text overlays keep the terminal grid's hit targets and right-hand controls.
#[derive(Clone)]
pub struct MenuText {
    pub row: usize,
    pub end: usize,
    pub text: String,
    pub kind: MenuTextKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MenuTextKind { Heading, Group, Setting, Item, Navigation, Caption }

pub struct Frame {
    // Seek row, play column and optional volume track (row, start, end).
    pub tools_row: usize,
    pub selected_row: Option<usize>,
    pub menu_text: Vec<MenuText>,
    // First visible row, visible count, scroll offset, total entries.
    pub menu_scroll: Option<(usize, usize, usize, usize)>,
    pub controls: Option<(usize, usize, Option<(usize, usize, usize)>)>,
    pub w: usize,
    pub h: usize,
    pub cells: Vec<Cell>,
    pub pad: usize,
    pub vpad: usize,
    bg: Vec<u32>,
}
impl Frame {
    pub fn bg_at(&self, i: usize) -> u32 {
        self.bg[i]
    }
}
fn blend(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0., 1.);
    let ch = |shift: u32| {
        ((((a >> shift) & 255) as f32 * (1. - t) + ((b >> shift) & 255) as f32 * t) as u32) << shift
    };
    ch(0) | ch(8) | ch(16)
}
fn hue(t: f32) -> u32 {
    let ch = |p: f32| (160. + 95. * (t + p).sin()) as u32;
    ch(0.) << 16 | ch(2.094) << 8 | ch(4.189)
}
pub fn clock(t: f32) -> String {
    format!("{}:{:02}", t as usize / 60, t as usize % 60)
}
fn clip(s: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    if s.width() <= max {
        return s.into();
    }
    let mut width = 0;
    let mut out = String::new();
    for c in s.chars() {
        width += c.width().unwrap_or(0);
        if width >= max {
            break;
        }
        out.push(c)
    }
    out.push('…');
    out
}
pub(super) struct Layout {
    pub(super) status: usize,
    pub(super) wave_top: usize,
    pub(super) wave_rows: usize,
    pub(super) top: usize,
    pub(super) bar: usize,
    pub(super) vol: Option<usize>,
    pub(super) first: usize,
    pub(super) visible: usize,
    pub(super) preview_y: Option<usize>,
}
impl Layout {
    fn for_app(h: usize, a: &App) -> Self {
        #[cfg(test)]
        if a.on("test_static") {
            let status = h - if h >= 20 { 9 } else { 7 };
            let top = status + 2;
            let first = if status >= 9 { 4 } else { 3 };
            let end = if status >= 9 {
                status - 3
            } else if status >= 6 {
                status - 1
            } else {
                status
            };
            return Self {
                status,
                wave_top: status + 1,
                wave_rows: 1,
                top,
                bar: top + if h >= 20 { 3 } else { 2 },
                vol: None,
                first,
                visible: end.saturating_sub(first).max(1),
                preview_y: None,
            };
        }
        let mut l = Self::new(h, a.menu);
        if a.menu == Menu::Songs && h >= 24 {
            l.first += 4;
            l.visible = l.visible.saturating_sub(4).max(1);
        }
        if a.aspect() < 1. && a.menu == Menu::Closed && h >= 36 {
            // The top 60% includes the title. Keep controls clear of the spectrum.
            l.status = (h * 3 + 2) / 5;
            l.wave_top = l.status + 1;
            l.top = h - 9;
            l.wave_rows = l.top - l.wave_top;
            l.bar = h - 6;
            l.vol = Some(h - 4);
            return l;
        }
        // When displaying multiple/tall musical staffs, keep at least 2 wave rows on tall windows so spectrum stays prominent
        if a.menu == Menu::Closed && a.staff_visible() && h >= 24 && a.staff_rows() >= 2 {
            let need_tight = a.staff_rows() >= 3 || a.staff_size() == 0;
            if need_tight {
                l.wave_rows = if h >= 34 { 2 } else { 1 };
                l.top = h - 6;
                l.bar = h - 4;
                l.wave_top = l.top - l.wave_rows;
                l.status = l.wave_top - 1;
            }
        }
        l
    }
    fn new(h: usize, menu: Menu) -> Self {
        if h >= 24 {
            let top = h - 7;
            let bar = h - 4;
            let vol = None;
            let wave_rows = if menu == Menu::Closed {
                if h >= 40 {
                    4
                } else {
                    3
                }
            } else if h >= 44 {
                3
            } else {
                2
            };
            let wave_top = top - wave_rows;
            let status = if menu != Menu::Closed && h >= 30 {
                wave_top - 2
            } else {
                wave_top - 1
            };
            let first = 4;
            let (end, preview_y) = if matches!(menu, Menu::Effects | Menu::Themes) && status >= 15 {
                (status - 6, Some(status - 5))
            } else {
                (status - 3, None)
            };
            Self {
                status,
                wave_top,
                wave_rows,
                top,
                bar,
                vol,
                first,
                visible: end.saturating_sub(first).max(1),
                preview_y,
            }
        } else if h >= 20 {
            let top = h - 7;
            let bar = h - 4;
            let vol = None;
            let wave_rows = if menu == Menu::Closed { 2 } else { 1 };
            let wave_top = top - wave_rows;
            let status = wave_top - 1;
            let first = if status >= 9 { 4 } else { 3 };
            let end = if status >= 9 { status - 2 } else { status - 1 };
            Self {
                status,
                wave_top,
                wave_rows,
                top,
                bar,
                vol,
                first,
                visible: end.saturating_sub(first).max(1),
                preview_y: None,
            }
        } else {
            let status = h - 7;
            let top = status + 2;
            let first = 3;
            let end = if status >= 6 { status - 1 } else { status };
            Self {
                status,
                wave_top: status + 1,
                wave_rows: 1,
                top,
                bar: top + 2,
                vol: None,
                first,
                visible: end.saturating_sub(first).max(1),
                preview_y: None,
            }
        }
    }
    fn range(&self, a: &App) -> (usize, usize) {
        let n = a.items().len();
        if n == 0 {
            return (0, 0);
        }
        let count = n.min(self.visible);
        let cursor = a.cursor.min(n - 1);
        let start = a
            .scroll
            .min(cursor)
            .max((cursor + 1).saturating_sub(count))
            .min(n - count);
        (start, count)
    }
}
fn note_lift(t: f32, i: usize, mid: usize) -> usize {
    // Overlapping wave bounce: the next note starts jumping as the previous one begins falling.
    let phase = (t / 0.65 - i as f32 * 0.55).rem_euclid(1.65);
    if !(0.0..1.0).contains(&phase) {
        return 0;
    }
    let height = if mid >= 6 { 2. } else { 1. };
    ((4. * height * phase * (1. - phase)).round() as usize).min(mid.saturating_sub(2))
}
pub fn slots(w: usize) -> [usize; 5] {
    let mut slots =
        [0.14, 0.32, 0.50, 0.68, 0.86].map(|p| ((w.saturating_sub(1)) as f64 * p).round() as usize);
    for (slot, min) in slots.iter_mut().zip([4, 10, 15, 21, 26]) {
        *slot = (*slot).max(min)
    }
    slots
}
struct VolLayout {
    slider_start: usize,
    slider_end: usize,
    pct_x: usize,
}
impl VolLayout {
    fn for_app(w: usize, _a: &App) -> Self {
        let slider_start = 7usize;
        let slider_end = w.saturating_sub(9).max(slider_start + 5);
        let pct_x = slider_end + 1;
        Self {
            slider_start,
            slider_end,
            pct_x,
        }
    }
}
pub fn wave_band(a: &App, h: usize) -> (usize, usize) {
    if h < 11 {
        return (0, 0);
    }
    let l = Layout::for_app(h, a);
    (l.wave_top, l.wave_rows)
}
pub fn sync_scroll(a: &mut App, h: usize) {
    if h >= 11 && a.menu != Menu::Closed {
        a.scroll = Layout::for_app(h, a).range(a).0
    }
}
pub fn pointer(
    a: &mut App,
    w: usize,
    h: usize,
    x: usize,
    y: usize,
    click: bool,
    right_click: bool,
    drag: bool,
) {
    a.hover = Some((x, y));
    if w < 30 || h < 11 || x >= w || y >= h {
        return;
    }
    if a.job.is_some() { return; }
    if a.show_help {
        if click || right_click {
            a.sfx(crate::audio::Sfx::Back);
            a.show_help = false;
        }
        return;
    }
    let l = Layout::for_app(h, a);
    if let SongModal::EditChoice { song_idx, .. } = a.song_modal {
        let top = (l.status / 2).saturating_sub(3).max(3);
        if right_click {
            a.action(Action::Back);
        } else if !drag && (4..w-4).contains(&x) && (top+2..=top+4).contains(&y) {
            a.song_modal = SongModal::EditChoice { song_idx, cursor: y - top - 2 };
            if click { a.action(Action::Ok); }
        }
        return;
    }
    if a.song_modal != SongModal::None { return; }
    if drag {
        if !a.lyrics_only || a.menu != Menu::Closed {
            if y == l.bar && (9..w - 9).contains(&x) {
                a.action(Action::Seek(
                    a.song().map_or(0., |s| s.length) * (x - 9) as f32 / (w - 19) as f32,
                ));
            } else if Some(y) == l.vol {
                if w >= 46 {
                    let vl = VolLayout::for_app(w, a);
                    if (vl.slider_start..=vl.slider_end).contains(&x) {
                        let span = (vl.slider_end - vl.slider_start).max(1) as f32;
                        a.action(Action::Volume((x - vl.slider_start) as f32 / span));
                    }
                } else if (8..w - 7).contains(&x) {
                    a.action(Action::Volume((x - 8) as f32 / (w - 16).max(1) as f32));
                }
            } else if l.vol.is_none() && y == l.top && w >= 24 && (10..=w - 10).contains(&x) {
                let span = (w - 20).max(1) as f32;
                a.action(Action::Volume((x - 10) as f32 / span));
            }
        }
        return;
    }
    if a.menu != Menu::Closed {
        let (start, n) = l.range(a);
        if (l.first..l.first + n).contains(&y) {
            let item_idx = start + y - l.first;
            if a.cursor != item_idx {
                a.cursor = item_idx;
                if !click && !right_click {
                    a.sfx(crate::audio::Sfx::Move);
                }
            }
            if right_click && a.menu == Menu::Songs && item_idx >= 2 {
                if let Some(&song_idx) = a.filtered_songs().get(item_idx - 2) {
                    a.action(Action::ToggleQueue(Some(song_idx)));
                }
                return;
            }
            if click {
                if a.menu == Menu::Songs && item_idx >= 2 && (w-12..w-7).contains(&x) {
                    a.action(Action::OpenEditSong(None));
                    return;
                }
                if a.menu == Menu::Songs && item_idx >= 2 && x.abs_diff(w - 5) <= 1 {
                    if let Some(&song_idx) = a.filtered_songs().get(item_idx - 2) {
                        a.action(Action::ToggleSongLike(Some(song_idx)));
                    }
                    return;
                }
                a.action(Action::Ok)
            }
            return;
        }
        if click && y == 3 && l.status >= 9 {
            if a.menu == Menu::Songs {
                if h >= 24 { return; }
                if x >= w / 2 {
                    a.action(Action::FilterTab);
                } else if !a.song_query.is_empty() {
                    a.song_query.clear();
                    a.scroll = 0;
                    a.cursor = if a.filtered_songs().is_empty() { 0 } else { 2 };
                } else {
                    a.notice("Gõ phím chữ bất kỳ để lọc bài hát không dấu".into());
                }
                return;
            } else if a.menu == Menu::Effects {
                a.action(if x < w / 2 {
                    Action::Left
                } else {
                    Action::Right
                });
                return;
            }
        }
        if click && y == 2 && a.menu != Menu::Home {
            a.action(Action::Back);
            return;
        }
    } else if a.lyrics_only {
        return;
    }
    if !click {
        return;
    }
    if y == l.status {
        if a.menu == Menu::Home && a.audio.sink.is_none() {
            a.notice("Hãy chọn bài hát để bắt đầu phát".into());
            return;
        }
        a.action(Action::Back)
    } else if y == l.top && x.abs_diff(3) <= 1 {
        a.action(Action::Copy)
    } else if y == l.top && x.abs_diff(w - 4) <= 1 {
        a.action(Action::Like)
    } else if l.vol.is_none() && y == l.top && w >= 24 && (10..=w - 10).contains(&x) {
        let span = (w - 20).max(1) as f32;
        a.action(Action::Volume((x - 10) as f32 / span))
    } else if y == l.bar && (9..w - 9).contains(&x) {
        a.action(Action::Seek(
            a.song().map_or(0., |s| s.length) * (x - 9) as f32 / (w - 19) as f32,
        ))
    } else if Some(y) == l.vol {
        if w >= 46 {
            let vl = VolLayout::for_app(w, a);
            if (vl.slider_start..=vl.slider_end).contains(&x) {
                let span = (vl.slider_end - vl.slider_start).max(1) as f32;
                a.action(Action::Volume((x - vl.slider_start) as f32 / span));
            }
        } else if (8..w - 7).contains(&x) {
            a.action(Action::Volume((x - 8) as f32 / (w - 16).max(1) as f32));
        }
    } else if y == h - 2 {
        if let Some(i) = slots(w).iter().position(|cx| cx.abs_diff(x) <= 3) {
            a.action(match i {
                0 => Action::Shuffle,
                1 => Action::Prev,
                2 => Action::Play,
                3 => Action::Next,
                _ => Action::Repeat,
            })
        }
    }
}
impl Frame {
    fn put(&mut self, x: usize, y: usize, ch: char, c: u32) {
        if x < self.w && y < self.h {
            self.cells[y * self.w + x] = (ch, c)
        }
    }
    fn text(&mut self, mut x: usize, y: usize, s: &str, c: u32) {
        for ch in s.chars() {
            let width = ch.width().unwrap_or(0);
            if width == 0 {
                continue;
            }
            if x + width > self.w - 1 {
                break;
            }
            self.put(x, y, ch, c);
            if width == 2 {
                self.put(x + 1, y, '\0', c)
            }
            x += width
        }
    }
    fn center(&mut self, y: usize, s: &str, c: u32) {
        let s = clip(s, self.w.saturating_sub(2));
        self.text((self.w.saturating_sub(s.width())) / 2, y, &s, c)
    }
    pub fn ansi(&self, old: Option<&Frame>) -> String {
        let prev = old
            .filter(|f| f.w == self.w && f.h == self.h && f.pad == self.pad && f.vpad == self.vpad);
        let mut s = String::new();
        if prev.is_none() {
            s.push_str("\x1b[0m\x1b[2J")
        }
        let mut next = usize::MAX;
        let mut color = u32::MAX;
        let mut bg = 0;
        for (i, &(ch, c)) in self.cells.iter().enumerate() {
            if ch == '\0' || prev.is_some_and(|p| p.cells[i] == (ch, c) && p.bg[i] == self.bg[i]) {
                continue;
            }
            if i != next || i % self.w == 0 {
                write!(
                    s,
                    "\x1b[{};{}H",
                    i / self.w + 1 + self.vpad,
                    i % self.w + 1 + self.pad
                )
                .unwrap()
            }
            if bg != self.bg[i] {
                bg = self.bg[i];
                if bg == 0 {
                    s.push_str("\x1b[49m")
                } else {
                    write!(
                        s,
                        "\x1b[48;2;{};{};{}m",
                        bg >> 16,
                        (bg >> 8) & 255,
                        bg & 255
                    )
                    .unwrap()
                }
            }
            if c != color && ch != ' ' {
                write!(
                    s,
                    "\x1b[{};38;2;{};{};{}m",
                    if c & B != 0 { 1 } else { 22 },
                    (c >> 16) & 255,
                    (c >> 8) & 255,
                    c & 255
                )
                .unwrap();
                color = c
            }
            s.push(ch);
            next = i + ch.width().unwrap_or(1)
        }
        if bg != 0 {
            s.push_str("\x1b[49m")
        }
        s
    }
    fn scenery(&mut self, fx: usize, t: f32, mid: usize, bottom: usize) {
        let w = self.w;
        if w <= 6 || bottom <= 3 {
            return;
        }
        match fx {
            32 | 37 => {
                for i in 0..if fx == 32 { w / 2 } else { w / 3 } {
                    let seed = i as f32 * 27.37;
                    let x = 2 + ((i * 17 + i * i * 11 + i / 2) % (w - 4));
                    let drift = if fx == 32 {
                        t * (4. + (i % 4) as f32)
                    } else {
                        0.
                    };
                    let y = 2 + (seed + drift).rem_euclid((bottom - 2) as f32) as usize;
                    let shade = blend(0x18203e, 0x8cb0d2, 0.35 + 0.33 * (seed + t * 2.).sin());
                    self.put(x, y, if fx == 32 { '╎' } else { '✦' }, shade)
                }
                if fx == 37 {
                    let head = (t * 19.) as usize % (w + 36);
                    for k in 0..6 {
                        if let Some(x) = head.checked_sub(k) {
                            let y = 2 + x / 6;
                            if x > 1 && x < w - 2 && y < bottom {
                                self.put(x, y, '✦', blend(WHITE, 0x282450, k as f32 / 5.))
                            }
                        }
                    }
                }
            }
            38 if mid >= 6 => {
                let cx = w / 2;
                for dy in -1i32..=1 {
                    for dx in -4i32..=4 {
                        let r = dx * dx + dy * dy * 5;
                        if r <= 16 {
                            let light = ((dy as f32 * 2.).atan2(dx as f32) - t * 3.5).cos().max(0.);
                            self.put(
                                (cx as i32 + dx) as usize,
                                (mid as i32 - 3 + dy) as usize,
                                if r == 0 {
                                    '●'
                                } else if r < 4 {
                                    '▓'
                                } else {
                                    '▒'
                                },
                                if r < 4 {
                                    GOLD
                                } else {
                                    blend(0x344058, 0xb6cbee, light.powi(8))
                                },
                            )
                        }
                    }
                }
            }
            _ => {}
        }
    }
    fn choose_sheet_layout(
        avail_rows: usize,
        want_rows: usize,
        desired_lines: usize,
    ) -> (usize, usize, usize, usize, usize) {
        // (lyric_gap, sys_gap, top_headroom) ordered from most spacious to tightest fit.
        // Prioritize lgap = 1 so lyrics get their own dedicated blank bounce row whenever possible.
        const CANDS: &[(usize, usize, usize)] = &[
            (1, 2, 3),
            (1, 2, 2),
            (1, 1, 3),
            (1, 1, 2),
            (1, 1, 1),
            (1, 0, 2),
            (1, 0, 1),
            (0, 1, 2),
            (0, 1, 1),
            (0, 0, 1),
            (0, 0, 0),
        ];
        for rows in (1..=want_rows.clamp(1, 4)).rev() {
            for lc in [5usize, 3, 1] {
                if lc > desired_lines {
                    continue;
                }
                for &(lgap, sgap, head) in CANDS {
                    let sys_h = lc + 1 + lgap;
                    let needed = head + rows * sys_h + rows.saturating_sub(1) * sgap;
                    if needed <= avail_rows {
                        return (rows, lc, lgap, sgap, head);
                    }
                }
            }
        }
        (1, 1, 0, 0, 0)
    }

    fn draw_note_glyph(
        &mut self,
        note_size: u8,
        cx: usize,
        y_note: usize,
        dur: f32,
        note_col: u32,
        staff_left: usize,
        staff_right: usize,
        _min_y: usize,
    ) {
        let single_glyph = |d: f32| -> char {
            if d >= 0.65 {
                '♩'
            } else if d >= 0.36 {
                '♪'
            } else if d >= 0.22 {
                '♫'
            } else {
                '♬'
            }
        };
        let is_bold = (note_col & B) != 0;
        let rgb = note_col & 0x00ff_ffff;
        match note_size {
            0 => {
                // Nhỏ: luôn dùng đúng ♩ ♪ ♫ ♬ nhưng nét mảnh/dịu hơn
                let ch = single_glyph(dur);
                let col = if is_bold {
                    rgb
                } else {
                    blend(0x1f2d3b, rgb, 0.72)
                };
                self.put(cx, y_note, ch, col);
            }
            2 => {
                // Lớn: đúng ♩ ♪ ♫ ♬ nhưng luôn in đậm (bold) nổi bật
                let ch = single_glyph(dur);
                let col = B | blend(rgb, 0xffffff, if is_bold { 0.25 } else { 0.14 });
                self.put(cx, y_note, ch, col);
            }
            3 => {
                // Rất lớn / Kép 2 ô: ghép cặp 2 nốt ♩ ♪ ♫ ♬ đậm ngang
                let (c0, c1) = if dur >= 0.60 {
                    ('♩', '♪')
                } else if dur >= 0.32 {
                    ('♪', '♫')
                } else {
                    ('♫', '♬')
                };
                let col = B | blend(rgb, 0xffffff, if is_bold { 0.25 } else { 0.14 });
                let nx = cx
                    .saturating_sub(1)
                    .clamp(staff_left + 1, staff_right.saturating_sub(2));
                self.put(nx, y_note, c0, col);
                if nx + 1 < staff_right {
                    self.put(nx + 1, y_note, c1, col);
                }
            }
            _ => {
                // Vừa: đúng ♩ ♪ ♫ ♬ nét chuẩn
                let ch = single_glyph(dur);
                self.put(cx, y_note, ch, note_col);
            }
        }
    }

    fn draw_sheet_page(&mut self, a: &App, now: f32, bottom: usize) {
        let w = self.w;
        let staff_left = if w >= 70 { 5 } else { 4 };
        let staff_right = w.saturating_sub(3);
        if staff_right <= staff_left + 10 || bottom < 10 {
            return;
        }
        let inner_left = staff_left + 2;
        let inner_right = staff_right.saturating_sub(1);
        let usable_w = inner_right.saturating_sub(inner_left);

        let avail_rows = bottom.saturating_sub(1);
        let want_rows = a.staff_rows().clamp(1, 4);
        let desired_lines = match a.staff_size() {
            0 => 5usize,
            1 => 3usize,
            _ => 1usize,
        };
        let (per_page, line_count, lgap, sys_gap, head) =
            Self::choose_sheet_layout(avail_rows, want_rows, desired_lines);
        let sys_h = line_count + 1 + lgap;
        let total_needed = head + per_page * sys_h + per_page.saturating_sub(1) * sys_gap;
        let y0 = 1 + head + avail_rows.saturating_sub(total_needed) / 2;
        let sys_stride = sys_h + sys_gap;

        let notes = a.active_notes();
        if notes.is_empty() {
            for local_row in 0..per_page {
                let sy = y0 + local_row * sys_stride;
                if sy + line_count >= bottom {
                    break;
                }
                self.put(staff_left - 2, sy + line_count / 2, '♫', B | GOLD);
                for r in 0..line_count {
                    let y = sy + r;
                    self.put(staff_left, y, '╟', 0x5b7694);
                    self.put(staff_right, y, '╢', 0x5b7694);
                    for x in (staff_left + 1)..staff_right {
                        self.put(x, y, '─', 0x34465a);
                    }
                }
                let ly = sy + line_count + lgap;
                if local_row == per_page / 2 && ly < bottom {
                    self.center(ly, "♪ Khuôn nhạc chờ giai điệu...", 0x627890);
                }
            }
            return;
        }

        let slot_width = |n: &crate::library::Note| -> usize {
            let lw = n.lyric.width();
            // Always reserve at least 2 columns of spacing (1+ blank cell between words at any window size)
            let pad = if w >= 80 { 3 } else { 2 };
            if lw == 0 {
                if w >= 70 {
                    3
                } else {
                    2
                }
            } else {
                (lw + pad).clamp(4, usable_w.max(4))
            }
        };

        // Pack all song notes deterministically into stationary horizontal staff systems
        type SysLayout = (usize, usize, Vec<(usize, usize)>, Vec<usize>, u16);
        let mut systems: Vec<SysLayout> = Vec::new();
        let mut start = 0usize;
        let bar_w = if w >= 70 { 3 } else { 2 };
        while start < notes.len() {
            let mut end = start;
            let mut used = 0usize;
            let mut last_measure_break: Option<(usize, usize)> = None;
            while end < notes.len() {
                let is_new_bar = end > start && notes[end].measure != notes[end - 1].measure;
                if is_new_bar {
                    last_measure_break = Some((end, used));
                }
                let add_bar = if is_new_bar { bar_w } else { 0 };
                let sw = slot_width(&notes[end]);
                if end > start && used + add_bar + sw > usable_w {
                    break;
                }
                used += add_bar + sw.min(usable_w);
                end += 1;
            }
            let (final_end, final_used) = match last_measure_break {
                Some((mb_end, mb_used))
                    if end < notes.len() && mb_end > start && mb_used * 100 >= usable_w * 52 =>
                {
                    (mb_end, mb_used)
                }
                _ => (end, used),
            };
            let count = final_end - start;
            let is_last_sys = final_end == notes.len();
            let raw_slack = usable_w.saturating_sub(final_used);
            let slack = if is_last_sys && final_used * 2 < usable_w {
                raw_slack.min(final_used / 2)
            } else {
                raw_slack
            };
            let mut cursor_x = inner_left;
            let mut n_pos = Vec::with_capacity(count);
            let mut bars = Vec::new();
            let mut rem_slack = slack;
            for k in 0..count {
                let ni = start + k;
                if k > 0 && notes[ni].measure != notes[ni - 1].measure {
                    let bx = cursor_x + bar_w / 2;
                    bars.push(bx.min(staff_right - 1));
                    cursor_x += bar_w;
                }
                let base_sw = slot_width(&notes[ni]).min(usable_w);
                let give = rem_slack / (count - k);
                rem_slack -= give;
                let sw = base_sw + give;
                let cx = (cursor_x + sw / 2).clamp(inner_left, inner_right.saturating_sub(1));
                n_pos.push((ni, cx));
                cursor_x += sw;
            }
            systems.push((start, final_end, n_pos, bars, notes[start].measure));
            start = final_end;
        }

        let passed = notes.partition_point(|n| n.at <= now + 0.02);
        let focus_note = if passed == 0 {
            0
        } else if passed >= notes.len() {
            notes.len() - 1
        } else {
            let prev = passed - 1;
            let flip_at = (notes[prev].end + 0.45)
                .min(notes[passed].at - 0.05)
                .max(notes[prev].end);
            if now >= flip_at {
                passed
            } else {
                prev
            }
        };
        let active_sys = systems
            .iter()
            .position(|(s, e, _, _, _)| focus_note >= *s && focus_note < *e)
            .unwrap_or(0);
        let page_idx = active_sys / per_page;
        let page_start = page_idx * per_page;
        let note_size = a.note_size();

        for local_row in 0..per_page {
            let sy = y0 + local_row * sys_stride;
            let lyric_row = sy + line_count + lgap;
            if lyric_row >= bottom {
                break;
            }
            let Some(sys) = systems.get(page_start + local_row) else {
                // Draw remaining blank staff frame(s) on partial last page so all `per_page` frames stay visible
                self.put(staff_left - 2, sy + line_count / 2, '♫', 0x4b637c);
                for r in 0..line_count {
                    let y = sy + r;
                    self.put(staff_left, y, '╟', 0x41566d);
                    self.put(staff_right, y, '╢', 0x41566d);
                    for x in (staff_left + 1)..staff_right {
                        self.put(x, y, '─', 0x263545);
                    }
                }
                continue;
            };
            let (_s_start, _s_end, ref n_pos, ref bars, _first_measure) = *sys;
            let min_y = if local_row == 0 {
                1usize
            } else {
                let prev_lyric = y0 + (local_row - 1) * sys_stride + line_count + lgap;
                prev_lyric + 1
            };

            // Staff lines & vertical measure barlines
            self.put(staff_left - 2, sy + line_count / 2, '♫', B | GOLD);
            for r in 0..line_count {
                let y = sy + r;
                self.put(staff_left, y, '╟', 0x5b7694);
                self.put(staff_right, y, '╢', 0x5b7694);
                for x in (staff_left + 1)..staff_right {
                    self.put(x, y, '─', 0x34465a);
                }
                for &bx in bars {
                    self.put(bx, y, '│', 0x567391);
                }
            }

            // Pre-compute non-overlapping left-to-right lyric X positions so adjacent words NEVER touch
            let mut lyric_xs: Vec<usize> = Vec::with_capacity(n_pos.len());
            let mut prev_end = staff_left;
            for &(ni, cx) in n_pos {
                let lw = notes[ni].lyric.width();
                if lw == 0 {
                    lyric_xs.push(cx);
                    continue;
                }
                let ideal = cx.saturating_sub(lw / 2);
                let lx = ideal.max(prev_end + 1).min(staff_right.saturating_sub(lw));
                lyric_xs.push(lx);
                prev_end = lx + lw;
            }
            for k in (0..n_pos.len()).rev() {
                let lw = notes[n_pos[k].0].lyric.width();
                if lw == 0 {
                    continue;
                }
                let right_limit = if k + 1 < n_pos.len() && notes[n_pos[k + 1].0].lyric.width() > 0
                {
                    lyric_xs[k + 1].saturating_sub(1)
                } else {
                    staff_right
                };
                if lyric_xs[k] + lw > right_limit {
                    lyric_xs[k] = right_limit.saturating_sub(lw).max(staff_left + 1);
                }
            }

            // Two passes: stationary notes/lyrics first, then active & still-falling notes on top
            for draw_fg in [false, true] {
                for (slot_i, &(ni, _raw_cx)) in n_pos.iter().enumerate() {
                    let n = &notes[ni];
                    let lw = n.lyric.width();
                    let lx = lyric_xs[slot_i];
                    let cx = if lw > 0 {
                        (lx + lw / 2).clamp(inner_left, inner_right.saturating_sub(1))
                    } else {
                        _raw_cx
                    };
                    let next_at = notes.get(ni + 1).map_or(f32::INFINITY, |nn| nn.at);
                    let active_end = n.end.max(n.at + 0.18).min(next_at.max(n.at + 0.12));
                    let active = now >= n.at - 0.015 && now < active_end;

                    // Instant jump to peak at onset, then IMMEDIATELY step down slowly across the full vocal sustain
                    let elapsed = now - n.at;
                    let sustain = (n.end - n.at).max(0.28);
                    let fall_dur = (sustain * 1.45).clamp(0.85, 2.05);
                    let started = elapsed >= -0.015;
                    let progress = if !started {
                        1.0
                    } else {
                        (elapsed.max(0.0) / fall_dur).clamp(0.0, 1.0)
                    };
                    let falling = started && progress < 1.0;

                    let pos = n.staff_pos();
                    let base_y = match line_count {
                        1 => sy,
                        3 => match pos {
                            8.. => sy,
                            4..=7 => sy + 1,
                            _ => sy + 2,
                        },
                        _ => match pos.clamp(0, 10) {
                            9..=10 => sy,
                            7..=8 => sy + 1,
                            5..=6 => sy + 2,
                            3..=4 => sy + 3,
                            _ => sy + 4,
                        },
                    };
                    let head_min_y = min_y.min(base_y);
                    let desired_peak = if line_count >= 5 { 3usize } else { 2usize };
                    let max_lift = desired_peak.min(base_y.saturating_sub(head_min_y));
                    let note_lift = if !falling || max_lift == 0 {
                        0
                    } else if max_lift >= 3 {
                        if progress < 0.14 {
                            3
                        } else if progress < 0.46 {
                            2
                        } else if progress < 0.88 {
                            1
                        } else {
                            0
                        }
                    } else if max_lift == 2 {
                        if progress < 0.18 {
                            2
                        } else if progress < 0.84 {
                            1
                        } else {
                            0
                        }
                    } else if progress < 0.68 {
                        1
                    } else {
                        0
                    };
                    let lyric_lift = usize::from(falling && progress < 0.50);
                    let in_motion = active || note_lift > 0 || lyric_lift > 0;
                    if in_motion != draw_fg {
                        continue;
                    }
                    let sung = !active && now >= active_end;
                    let y_note = base_y.saturating_sub(note_lift).max(1);
                    let dur = (n.end - n.at).max(0.08);

                    let note_col = if active {
                        B | blend(0xfff078, 0xffc857, (progress * 1.4).clamp(0.0, 1.0))
                    } else if in_motion {
                        B | blend(0xffbe55, 0x647f9b, progress)
                    } else if sung {
                        0x5c7691
                    } else {
                        0x7ad0f6
                    };
                    self.draw_note_glyph(
                        note_size,
                        cx,
                        y_note,
                        dur,
                        note_col,
                        staff_left,
                        staff_right,
                        min_y,
                    );

                    if !n.lyric.is_empty() {
                        let ly = lyric_row.saturating_sub(lyric_lift);
                        if ly < bottom {
                            let lcol = if active {
                                B | blend(0xfff078, 0xffcf65, (progress * 1.4).clamp(0.0, 1.0))
                            } else if in_motion {
                                B | blend(0xffc15e, 0x73899e, progress)
                            } else if sung {
                                0x73899e
                            } else {
                                0xc2d3e3
                            };
                            self.text(lx, ly, &n.lyric, lcol);
                        }
                    }
                }
            }
        }
    }
    fn live_lyrics(&mut self, a: &App, t: f32, bottom: usize, gui: bool) {
        self.lyrics(a, t, bottom);
        // Classic terminal effects paint individual cells. Glass keeps only their ink.
        if gui {
            self.bg[..self.w * bottom.min(self.h)].fill(0);
        }
    }
    fn lyrics(&mut self, a: &App, t: f32, bottom: usize) {
        let (i, fill) = a.current();
        let now = a.pos + a.offset();
        let fx = a.fx();
        let show_next = a.show_next_line();
        let staff_on = a.staff_visible() && bottom >= 10 && self.w >= 34;
        if staff_on {
            self.draw_sheet_page(a, now, bottom);
            return;
        }
        let mid = if fx == 39 {
            bottom.saturating_sub(5).max(3)
        } else {
            (bottom + 2) / 2
        };
        let next = a.lines.get(i);
        let current = i.checked_sub(1).and_then(|j| a.lines.get(j)).filter(|l| {
            let end = l.display_end();
            let gap = next.map_or(f32::INFINITY, |n| n.at - end);
            if a.extended {
                gap < 5. || now <= end + 1.5
            } else {
                !l.end
                    .is_some_and(|e| now > e + 1.5 && next.is_none_or(|n| n.at - now > 1.))
            }
        });
        if !matches!(fx, 32 | 37) || a.cfg["snow_id"] == "snow_off" {
            self.scenery(fx, a.pos, mid, bottom);
        }
        if current.is_none() && !a.lines.is_empty() {
            for row in mid.saturating_sub(2).max(2)..=mid {
                self.text((self.w.saturating_sub(13)) / 2, row, "             ", 0);
            }
        }
        if bottom >= 7 && !matches!(fx, 38 | 39) {
            for k in 1..=3 {
                if mid < 2 * k + 2 {
                    break;
                }
                if current.is_none() && k == 1 {
                    continue;
                }
                if let Some(l) = i
                    .checked_sub(
                        k + usize::from(current.is_some()) - usize::from(current.is_none()),
                    )
                    .and_then(|j| a.lines.get(j))
                {
                    self.center(
                        mid - 2 * k,
                        &clip(&l.text, self.w.saturating_sub(6)),
                        if fx == 44 {
                            blend(0x151621, 0x8d90a1, (-((now - l.at).max(0.) * 0.38)).exp())
                        } else {
                            [0, 0xa8a8a8, 0x808080, 0x626262][k]
                        },
                    )
                }
            }
        }
        if let Some(l) = current {
            let end = next.map_or(l.display_end() + 1.5, |n| {
                if n.at - l.display_end() >= 5. {
                    l.display_end() + 1.5
                } else {
                    n.at
                }
            });
            let duration = (end - l.at).max(0.01);
            let fade = ((now - l.at) / (duration * 0.25).min(0.65))
                .min((end - now) / (duration * 0.25).min(0.65))
                .clamp(0., 1.);
            let dust = 1. - ((end - now) / (duration * 0.33).min(1.)).clamp(0., 1.);
            let typing = l
                .progress(
                    now,
                    next.map_or(f32::INFINITY, |n| n.at),
                    a.on("music_show_rest"),
                )
                .1;
            if !a.extended && fx < 30 {
                self.original(a, i - 1, fill, typing, mid, bottom, t as f64);
                if show_next {
                    self.draw_upcoming(next, now, fx, mid, bottom);
                }
                return;
            }
            let mut row = String::new();
            let mut start = 0;
            let mut rows = vec![];
            for word in l.text.split_inclusive(' ') {
                if !row.is_empty() && row.width() + word.width() > self.w - 6 {
                    rows.push((start, row.trim_end().to_owned()));
                    start += row.chars().count();
                    row.clear()
                }
                for ch in word.chars() {
                    if row.width() + ch.width().unwrap_or(1) > self.w - 6 {
                        rows.push((start, row.clone()));
                        start += row.chars().count();
                        row.clear()
                    }
                    row.push(ch)
                }
            }
            rows.push((start, row));
            let capacity = if mid + 3 < bottom { 2 } else { 1 };
            let page =
                rows.partition_point(|(s, _)| *s <= fill).saturating_sub(1) / capacity * capacity;
            for (j, (start, s)) in rows.iter().skip(page).take(capacity).enumerate() {
                let y = mid + j * if a.extended || fx >= 40 { 2 } else { 1 };
                if y + 1 < bottom {
                    if fx >= 40 {
                        self.shimmer_row(
                            a,
                            fx,
                            s,
                            fill.saturating_sub(*start).min(s.chars().count()),
                            y,
                            t,
                        );
                        continue;
                    }
                    self.styled(
                        a,
                        fx,
                        s,
                        fill.saturating_sub(*start).min(s.chars().count()),
                        y,
                        t,
                        fade,
                        dust,
                        typing,
                    );
                    if fx == 9 {
                        let x = (t * 28. + j as f32 * 17.) as usize % (self.w - 6);
                        for (k, c) in "*━─·".chars().enumerate() {
                            if k <= x {
                                self.put(
                                    3 + x - k,
                                    mid - 1,
                                    c,
                                    B | mix(0xfff5a0, 0x3c8cdc, k as f64 / 3.),
                                )
                            }
                        }
                    }
                    if fx == 14 && j == 0 {
                        for (k, c) in "~,*·".chars().enumerate() {
                            let x = (k as f32 * 12. + t * 6. + (t + k as f32).sin() * 2.)
                                .rem_euclid((self.w - 6) as f32)
                                as usize;
                            self.put(
                                3 + x,
                                if k % 2 == 0 {
                                    mid - 1
                                } else {
                                    mid + rows.len().min(2)
                                },
                                c,
                                [0xffd750, 0xff9b2d, 0xeb5f2d, 0xd23737][k],
                            )
                        }
                    }
                }
            }
        } else {
            for k in [0, 2, 4] {
                let ink = match fx {
                    1 => hsv(t as f64 * 0.25 + k as f64 * 0.16, 0.9, 1.),
                    2 => 0x32ff6e,
                    3 => mix(
                        0xff500a,
                        0xffe646,
                        0.5 + 0.5 * (t as f64 * 7. + k as f64).sin(),
                    ),
                    4 => mix(
                        0x5ad2ff,
                        0xf0fcff,
                        0.5 + 0.5 * (t as f64 * 5. + k as f64).sin(),
                    ),
                    10 => 0xffbe3c,
                    18 => {
                        if k == 2 {
                            0xe13741
                        } else {
                            0xebe1d2
                        }
                    }
                    _ => NEON[(i.saturating_sub(1) + k) % 12],
                };
                let lift = note_lift(t, k / 2, mid);
                self.put(
                    (self.w - 9) / 2 + 2 * k,
                    mid - lift,
                    '♪',
                    B | if lift > 0 {
                        blend(ink, WHITE, 0.55)
                    } else {
                        ink
                    },
                )
            }
        }
        if show_next {
            self.draw_upcoming(next, now, fx, mid, bottom);
        }
    }
    fn draw_upcoming(
        &mut self,
        next: Option<&crate::library::Line>,
        now: f32,
        fx: usize,
        mid: usize,
        bottom: usize,
    ) {
        if fx == 39 || bottom <= mid + 2 {
            return;
        }
        let Some(n) = next else {
            return;
        };
        let y = (bottom - 2).max(mid + 2).min(bottom - 1);
        if (2..self.w.saturating_sub(2)).any(|x| {
            let (ch, fg) = self.cells[y * self.w + x];
            ch != ' ' && (fg & PARTICLE_INK) == 0
        }) {
            return;
        }
        let wait = (n.at - now).max(0.);
        let ready = (1. - (wait / 3.8).clamp(0., 1.)).powi(2);
        let ink = blend(0x526478, 0xbcd8f5, ready);
        let text = format!("» {}", clip(&n.text, self.w.saturating_sub(8)));
        self.center(y, &text, ink);
    }
    #[allow(clippy::too_many_arguments)]
    fn styled(
        &mut self,
        a: &App,
        fx: usize,
        s: &str,
        fill: usize,
        y: usize,
        t: f32,
        fade: f32,
        dust: f32,
        typing: bool,
    ) {
        let n = s.chars().count();
        let mut x = (self.w.saturating_sub(s.width())) / 2;
        let sweep = a.on("music_show_rest");
        for (j, ch) in s.chars().enumerate() {
            let width = ch.width().unwrap_or(1);
            let p = j as f32;
            let center = (2. * p + 1. - n as f32).abs();
            let d = (p + 1. - fill as f32).abs();
            let wave = (p * 0.6 - t * 4.).sin();
            let flash = (p * 19. + (t * 8.).floor() * 7.).sin();
            let visible = if matches!(fx, 31 | 36 | 39) {
                true
            } else if fx == 12 {
                center < fill as f32
            } else {
                j < fill
            };
            if !visible && !sweep && fx < 30 && fx != 0 {
                break;
            }
            let mut ch = ch;
            let mut row = y;
            let mut color = match fx {
                0 => [0xff67be, MINT, 0x30dbff, GOLD][j % 4],
                1 => hue(p * 0.28 - t * 3.),
                2 | 27 => {
                    if d < 3. && flash > 0. && ch != ' ' {
                        ch = if fx == 27 {
                            if flash > 0.5 {
                                '0'
                            } else {
                                '1'
                            }
                        } else {
                            (65 + (flash * 25.) as u8) as char
                        }
                    }
                    if fx == 2 {
                        0x44ff80
                    } else {
                        0x53ccff
                    }
                }
                3 => {
                    if visible && flash > 0.85 {
                        self.put(x, y - 1, '·', GOLD)
                    }
                    blend(0xff4326, GOLD, wave * 0.5 + 0.5)
                }
                4 => {
                    if visible && flash > 0.94 {
                        self.put(x, y - 1, '*', WHITE)
                    }
                    blend(0x77ccff, WHITE, wave)
                }
                5 => {
                    if d < 3. && wave > 0. {
                        WHITE
                    } else {
                        blend(0xaa64ff, 0x54faff, flash)
                    }
                }
                6 => hue(a.bars[j % 32] * 5.),
                7 => blend(0xb976ff, 0xff728e, (t * 4. - d * 0.2).sin().abs().powi(6)),
                8 => {
                    if flash > 0.94 && visible {
                        self.put(x, y + 1, ch, 0xcd3051)
                    }
                    if flash > 0.7 {
                        0xff4261
                    } else {
                        0x43faff
                    }
                }
                9 => {
                    if d == 0. && typing {
                        self.panel(y, x, 1, 0x46370a);
                        B | 0xffffeb
                    } else if d <= 6. {
                        B | mix(0xffeb5a, 0x46d2ff, d as f64 / 6.)
                    } else {
                        B | 0x6ed7ff
                    }
                }
                10 => {
                    if d == 0. {
                        WHITE
                    } else {
                        0xffb538
                    }
                }
                11 => blend(0x64638a, WHITE, 1. - d / 5.),
                12 => blend(GOLD, WHITE, 1. - (center - fill as f32).abs() / 3.),
                13 => {
                    if visible && wave > 0.9 {
                        self.put(x, y - 1, 'o', 0x6dbbc1)
                    }
                    blend(MINT, 0xff9fcb, flash)
                }
                14 => {
                    let palette = [0xffd750, 0xff9b2d, 0xeb5f2d, 0xd23737];
                    let v = 1.5 + 1.5 * (t as f64 * 2.5 + j as f64 * 0.22).sin();
                    let idx = v as usize;
                    B | mix(palette[idx], palette[3.min(idx + 1)], v.fract())
                }
                15 => {
                    if visible {
                        self.put(x + 1, y + 1, ch, 0x354684)
                    }
                    blend(0x5de3ff, WHITE, wave)
                }
                16 => hue(t + p),
                17 => {
                    if wave > 0.4 {
                        row -= 1
                    }
                    hue(t - p * 0.6)
                }
                18 => {
                    if d == 0. {
                        0xff514d
                    } else {
                        blend(0x808892, WHITE, p / n.max(1) as f32)
                    }
                }
                19 => {
                    if d < 2. {
                        WHITE
                    } else if wave > 0. {
                        0xff4068
                    } else {
                        0x4d97ff
                    }
                }
                20 => blend(0x936aff, 0xff9ace, (center * 0.4 + t * 2.).cos()),
                21 => blend(0x3571ff, 0xff6821, 1. - d / 9.),
                22 => {
                    if flash > 0.6 {
                        hue(p + t)
                    } else {
                        WHITE
                    }
                }
                23 => hue(center * 0.3 - t * 2.),
                24 => {
                    if visible && wave > 0.7 {
                        self.put(x, y + 1, '~', 0x4982d8)
                    }
                    blend(0x327bea, MINT, wave)
                }
                25 => blend(0x9877fe, 0xffaf60, p / n.max(1) as f32),
                26 => blend(0xff4698, WHITE, a.bars[1]),
                28 => blend(0x35e29a, GOLD, wave),
                30 => {
                    if d < 2. {
                        0xaeffb7
                    } else {
                        0x37fa72
                    }
                }
                31 => blend(0x10101a, WHITE, fade),
                32 => blend(0x98bfde, 0xd0e7ff, wave * 0.5 + 0.5),
                33 => {
                    if d == 0. {
                        0xffebbe
                    } else {
                        0xe0a859
                    }
                }
                34 => {
                    let beat = (a.pos * 1.2 + t * 0.8).fract();
                    let pulse = (-((beat - 0.16) * 16.).powi(2)).exp()
                        + 0.7 * (-((beat - 0.37) * 18.).powi(2)).exp();
                    blend(0xbd4568, 0xffecf6, pulse)
                }
                35 => {
                    let ripple = (p * 0.36 - (a.pos + t) * 2.6).sin();
                    row = (y as i32 + (ripple * 0.85).round() as i32) as usize;
                    blend(0x449ede, 0x9fffea, ripple * 0.5 + 0.5)
                }
                36 => {
                    let onset = (p * 13.73).sin() * 0.3 + 0.31;
                    if visible && dust > onset && ch != ' ' {
                        let drift = (dust - onset) / (1. - onset);
                        row = y.saturating_sub((drift * 2.) as usize).max(2);
                        ch = if drift > 0.87 {
                            ' '
                        } else if drift > 0.4 {
                            '·'
                        } else {
                            '∙'
                        };
                        blend(GOLD, 0x272333, drift)
                    } else {
                        0xffdfa5
                    }
                }
                37 => blend(0xbaa6ff, WHITE, wave * 0.5 + 0.5),
                38 => blend(0xff9c68, 0xffde9a, wave),
                39 => WHITE,
                _ => {
                    if visible {
                        self.put(x, y + 1, ch, blend(0x162444, 0x5377ad, wave))
                    }
                    WHITE
                }
            };
            if matches!(fx, 30 | 33) && j == fill && (t * 3.) as usize % 2 == 0 {
                ch = if fx == 30 { '█' } else { '_' };
            } else if !visible {
                color = match fx {
                    9 => 0x2d415f,
                    14 => 0x694632,
                    _ => 0x516079,
                };
                if !sweep {
                    ch = if j == fill && fx != 12 && (t * 3.) as i32 % 2 == 0 {
                        '▌'
                    } else {
                        ' '
                    };
                    color = MINT
                }
            }
            self.put(x, row, ch, color);
            if width == 2 {
                self.put(x + 1, row, if ch == ' ' { ' ' } else { '\0' }, color)
            }
            x += width;
        }
    }
    fn panel(&mut self, y: usize, start: usize, len: usize, bg: u32) {
        if y < self.h {
            for x in start..(start + len).min(self.w) {
                self.bg[y * self.w + x] = bg;
            }
        }
    }
    fn stage_box(&mut self, a: &App, py: usize, t: f32) {
        let w = self.w;
        let preview_fx = a.preview_fx();
        self.text(2, py - 1, &"─".repeat(w - 4), TRACK);
        self.center(
            py - 1,
            &format!(
                " Xem trước: {} ",
                clip(EFFECTS[preview_fx].1, w.saturating_sub(18))
            ),
            MINT,
        );
        let sample = a
            .lines
            .get(a.current().0.saturating_sub(1))
            .filter(|_| a.playing())
            .map(|l| clip(&l.text, w.saturating_sub(10)))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| clip("Ánh đèn sân khấu rực sáng đêm nay", w.saturating_sub(10)));
        let total = sample.chars().count().max(1);
        let cycle = (t * 0.45).fract();
        let fill = ((cycle * (total + 5) as f32) as usize).clamp(1, total);
        let fade = (cycle * 4.).min((1. - cycle) * 4.).clamp(0.25, 1.);
        let dust = ((cycle - 0.68) / 0.32).clamp(0., 1.);
        if preview_fx >= 40 {
            self.shimmer_row(a, preview_fx, &sample, fill, py + 1, t);
        } else {
            self.styled(
                a,
                preview_fx,
                &sample,
                fill,
                py + 1,
                t,
                fade,
                dust,
                fill < total,
            );
        }
    }
    fn help_overlay(&mut self, l: &Layout) {
        let w = self.w;
        let end_y = l.status.saturating_sub(1).min(self.h - 2);
        let box_h = 12usize;
        let box_top = if end_y > box_h + 2 {
            2 + (end_y - 2 - box_h) / 2
        } else {
            2
        };
        let box_bot = (box_top + box_h).min(end_y);
        for y in box_top..=box_bot {
            self.panel(y, 2, w - 4, if y == box_top { 0x1e3d5c } else { 0x09131d });
            self.text(2, y, &" ".repeat(w - 4), WHITE);
        }
        self.center(box_top, "BẢNG PHÍM TẮT & ĐIỀU KHIỂN NHANH", HL);
        let rows = [
            ("Space / ← →", "Phát, tạm dừng / Tua ±5 giây"),
            ("↑ ↓ / Lăn chuột", "Chỉnh âm lượng · Di chuyển menu"),
            ("P / N / S / R", "Bài trước, sau / Trộn / Lặp"),
            ("1..5 / Shift+1..5", "Gọi nhanh / Lưu Preset sân khấu"),
            ("K / J / I / O", "Bật nhạc / 1-4 khung / Dòng / Nốt"),
            ("E / L / Z (F6)", "Câu kế / Chỉ lời / Đổi cỡ"),
            ("F7", "Tỉ lệ khung 2:1 ↔ 9:16"),
            ("M / A / [ ]", "Theo nhạc / AutoMix / Lệch ±50ms"),
            ("Gõ chữ (Menu Bài)", "Tìm · F2 ♥ · F3 +Chờ"),
            ("F4 / Del (Menu Bài)", "Sửa nhạc/lời · Xóa bài"),
        ];
        for (idx, (k, desc)) in rows.iter().enumerate() {
            let y = box_top + 2 + idx;
            if y >= box_bot {
                break;
            }
            let line = clip(&format!("{k:<17} {desc}"), w.saturating_sub(6));
            self.text(3, y, &line, if idx % 2 == 0 { WHITE } else { 0xb8d4e8 });
            let key_part = clip(k, 17);
            self.text(3, y, &key_part, B | GOLD);
        }
        if box_bot >= box_top + 3 {
            self.center(box_bot, "Nhấn Esc, Enter, ? hoặc Click chuột để đóng", MINT);
        }
    }
    fn menu(&mut self, a: &App, l: &Layout, t: f32, gui: bool) {
        let w = self.w;
        let items = a.items();
        let (start, count) = l.range(a);
        let filtered_songs = if a.menu == Menu::Songs {
            a.filtered_songs()
        } else {
            vec![]
        };
        let filtered_fx = if a.menu == Menu::Effects {
            a.filtered_effects()
        } else {
            vec![]
        };
        let (title, bg, active) = match a.menu {
            Menu::Home => (
                if a.audio.sink.is_none() && w >= 44 {
                    "MENU · CHỌN BÀI TRƯỚC KHI PHÁT"
                } else {
                    "MENU CHÍNH"
                }
                .to_owned(),
                0x1c4060,
                usize::MAX,
            ),
            Menu::Songs => {
                let tag = match a.song_filter {
                    SongFilter::All => "TẤT CẢ",
                    SongFilter::Liked => "♥ YÊU THÍCH",
                    SongFilter::Queue => "HÀNG ĐỢI",
                };
                let active_row = filtered_songs
                    .iter()
                    .position(|&idx| idx == a.idx)
                    .map_or(usize::MAX, |p| p + 2);
                (
                    format!("CHỌN BÀI · {tag} ({})", filtered_songs.len()),
                    0x463712,
                    active_row,
                )
            }
            Menu::Effects => {
                let cat_name = EFFECT_CATS[a.fx_cat].0.to_uppercase();
                let active_row = filtered_fx
                    .iter()
                    .position(|&idx| idx == a.fx())
                    .map_or(usize::MAX, |p| p + 1);
                (
                    format!("HIỆU ỨNG LYRIC · {cat_name} ({})", filtered_fx.len()),
                    0x16483e,
                    active_row,
                )
            }
            Menu::Themes => ("GIAO DIỆN".into(), 0x34325e, a.theme_index() + 1),
            Menu::Borders => (
                "VIỀN THEO GIAO DIỆN".into(), 0x411955, usize::MAX,
            ),
            _ => (
                format!("HIỆU ỨNG NỀN ({})", SNOW_EFFECTS.len()),
                0x143a5c,
                lookup(SNOW_EFFECTS, &a.cfg["snow_id"]) + 1,
            ),
        };
        let native_text = gui && a.song_modal == SongModal::None;
        let native_search = gui && a.menu == Menu::Songs && self.h >= 24
            && a.song_modal == SongModal::None;
        if !native_search {
            self.panel(2, 2, w - 4, bg);
            self.text(2, 2, &" ".repeat(w - 4), HL);
            self.center(2, &clip(&title, w - 4), HL);
            if native_text {
                self.menu_text.push(MenuText {
                    row: 2, end: w - 2, kind: MenuTextKind::Heading,
                    text: if a.menu == Menu::Home { "MENU CHÍNH".into() } else { title },
                });
            }
        }
        if l.status >= 9 {
            if gui && a.menu == Menu::Songs && self.h >= 24 {
                // Native search and filter controls occupy rows 3 through 7.
            } else if a.menu == Menu::Songs {
                self.panel(3, 2, w - 4, 0x10211b);
                self.text(2, 3, &" ".repeat(w - 4), DIM);
                let tab_label = match a.song_filter {
                    SongFilter::All => "[Tab: Tất cả]",
                    SongFilter::Liked => "[Tab: ♥Thích]",
                    SongFilter::Queue => "[Tab: +Chờ ]",
                };
                let max_q = w.saturating_sub(tab_label.width() + 7);
                if a.song_query.is_empty() {
                    self.text(3, 3, &clip("Tìm: Gõ tên/ca sĩ...", max_q), 0x80a496);
                } else {
                    let q_str = format!("Tìm: {}▌", a.song_query);
                    self.text(3, 3, &clip(&q_str, max_q), B | WHITE);
                }
                if w > tab_label.width() + 6 {
                    self.text(w - 2 - tab_label.width(), 3, tab_label, B | GOLD);
                }
            } else if a.menu == Menu::Effects {
                self.panel(3, 2, w - 4, 0x0f2428);
                self.text(2, 3, &" ".repeat(w - 4), DIM);
                let cat = EFFECT_CATS[a.fx_cat].0;
                let bar = format!(
                    "◄ Nhóm {}/{}: {cat} (←/→ đổi nhóm) ►",
                    a.fx_cat + 1,
                    EFFECT_CATS.len()
                );
                self.center(3, &clip(&bar, w - 6), B | GOLD);
            } else if a.menu == Menu::Home && (11..=14).contains(&a.action_id(a.cursor)) {
                self.panel(3, 2, w - 4, 0x0f2428);
                self.text(2, 3, &" ".repeat(w - 4), DIM);
                let summary = format!(
                    "♫ {} · {} khung · {} · {}",
                    a.staff_label(),
                    a.staff_rows(),
                    a.staff_size_short(),
                    a.note_size_short()
                );
                self.center(3, &clip(&summary, w - 6), B | GOLD);
            } else {
                self.text(2, 3, &"─".repeat(w - 4), TRACK);
            }
            if l.preview_y.is_none() && !(a.menu == Menu::Home && (11..=14).contains(&a.action_id(a.cursor))) {
                self.text(2, l.status - 3, &"─".repeat(w - 4), TRACK);
            }
        }
        for (r, item) in items.iter().skip(start).take(count).enumerate() {
            let row = start + r;
            let i = a.action_id(row);
            let y = l.first + r;
            let cur = row == a.cursor;
            let enabled = if a.menu == Menu::Home {
                match i {
                    5 => a.on("wave_enabled"),
                    6 => a.plain(),
                    7 => true,
                    9 => a.auto_mix(),
                    10 => a.show_next_line(),
                    11 => a.staff_on(),
                    12..=14 => a.staff_on(),
                    15 => a.menu_sfx(),
                    16 => true,
                    _ => false,
                }
            } else {
                i == active
            };
            let label = match a.menu {
                Menu::Home => item.clone(),
                _ if i == 0 => "← Quay lại Menu chính".into(),
                Menu::Songs if i == 1 => item.clone(),
                Menu::Songs => {
                    let song_idx = filtered_songs[i - 2];
                    if let Some(qpos) = a.queue_pos(song_idx) {
                        format!("+{}. {item}", qpos + 1)
                    } else {
                        format!("♪ {:02}. {item}", song_idx + 1)
                    }
                }
                Menu::Effects => {
                    let fx_idx = filtered_fx[i - 1];
                    format!("{:02}. {item}", fx_idx + 1)
                }
                _ => format!("{i:02}. {item}"),
            };
            let add = (a.menu == Menu::Home || a.menu == Menu::Songs) && i == 1;
            let is_song = a.menu == Menu::Songs && i >= 2;
            let song_liked = is_song && a.is_song_liked(filtered_songs[i - 2]);
            let mark = if is_song {
                let s_idx = filtered_songs[i - 2];
                format!(
                    "{}{}{}",
                    if enabled {
                        '★'
                    } else if a.queue_pos(s_idx).is_some() {
                        '+'
                    } else if cur {
                        '◄'
                    } else {
                        ' '
                    },
                    if song_liked { '♥' } else { ' ' },
                    if a.songs[s_idx].has_lyrics {
                        '♪'
                    } else {
                        ' '
                    }
                )
            } else {
                (if a.menu == Menu::Home && matches!(i, 5 | 6 | 9..=11 | 15) {
                    if enabled {
                        " ●"
                    } else {
                        " ○"
                    }
                } else if (a.menu == Menu::Home && matches!(i, 7 | 12..=14 | 16 | 18..=20 | 23..=25))
                    || (a.menu == Menu::Borders && i > 0) {
                    if cur {
                        "◄►"
                    } else {
                        " ≡"
                    }
                } else if enabled && a.menu != Menu::Home {
                    " ★"
                } else if cur {
                    " ◄"
                } else if add {
                    " +"
                } else if a.menu == Menu::Home {
                    match i {
                        17 => " ?",
                        21 => " ►",
                        22 => " ×",
                        _ => " >",
                    }
                } else {
                    "  "
                })
                .to_owned()
            };
            let color = if cur {
                B | 0xb4ffcd
            } else if enabled
                || add
                || if a.menu == Menu::Home {
                    i == 21
                } else {
                    i == 0
                }
            {
                HL
            } else {
                0x2e9154
            };
            let has_scroll = items.len() > count;
            let pad_r = usize::from(has_scroll);
            if cur {
                self.selected_row = Some(y);
                self.panel(y, 2, w - 4 - pad_r, 0x0a2a18);
            }
            let mark_w = mark.width();
            if native_text {
                self.menu_text.push(MenuText {
                    row: y,
                    end: if is_song { w - 12 } else { w - 2 - pad_r - mark_w },
                    text: label.clone(),
                    kind: match a.menu {
                        Menu::Home if i >= crate::app::FIRST_GROUP => MenuTextKind::Group,
                        Menu::Home | Menu::Borders => MenuTextKind::Setting,
                        _ => MenuTextKind::Item,
                    },
                });
            }
            let mut label = clip(
                &format!("{} {label}", if cur { '►' } else { ' ' }),
                w.saturating_sub(5 + pad_r + mark_w + if is_song { 6 } else { 0 }),
            );
            label.push_str(
                &" ".repeat((w.saturating_sub(4 + pad_r + mark_w)).saturating_sub(label.width())),
            );
            self.text(2, y, &(label + &mark), color);
            if is_song {
                self.text(w - 12, y, "[Sửa]", if cur { HL } else { MINT });
            }
            if song_liked && w >= 10 {
                self.put(w - 5, y, '♥', B | 0xff506e);
            }
            if has_scroll && native_text {
                self.menu_scroll = Some((l.first, count, start, items.len()));
            } else if has_scroll {
                let last = items.len() - count;
                let thumb = (((count - 1) * start) as f32 / last as f32).round_ties_even() as usize;
                self.put(
                    w - 2,
                    y,
                    if r == 0 && start > 0 {
                        '▲'
                    } else if r + 1 == count && start < last {
                        '▼'
                    } else if thumb == r {
                        '█'
                    } else {
                        '│'
                    },
                    if thumb == r { ACC } else { TRACK },
                )
            }
        }
        if let Some(py) = l.preview_y {
            self.stage_box(a, py, t);
        }
        let i = a.action_id(a.cursor.min(items.len().saturating_sub(1)));
        let desc = match a.menu {
            Menu::Home => match i {
                0 => format!(
                    "Đang chọn: {}",
                    a.song().map_or("Chưa có bài", |s| &s.title)
                ),
                1 if a.kaggle.as_ref().is_some_and(|k| k.song_index.is_some()) => "Mỗi bài mới được lưu trong một dataset Kaggle riêng tư".into(),
                1 => "Chọn tệp nhạc và lời để thêm vào thư viện".into(),
                2 => format!(
                    "Xem thử trực tiếp & lọc {} hiệu ứng lyric",
                    a.effects().len()
                ),
                3 => "Chỉnh kiểu viền, tốc độ và độ đậm nhạt".into(),
                4 => format!("Xem thử trực tiếp {} hiệu ứng hạt nền", SNOW_EFFECTS.len()),
                5 => "Bật hoặc tắt dải sóng nhạc đa tầng có đỉnh rơi".into(),
                6 => "Tắt viền, hạt nền & sóng nhạc; chỉ giữ hiệu ứng chữ".into(),
                7 => "Chuyển giữa quét màu cả câu hoặc gõ từng chữ theo nhịp".into(),
                8 => "Chọn bộ màu, lời, viền, nền và âm sắc EQ".into(),
                9 => "Tự động phối bộ hiệu ứng mới mỗi khi chuyển bài hát".into(),
                10 => "Hiển thị dòng câu sắp hát bên dưới câu hiện tại".into(),
                11 => "Bật/tắt khuôn nhạc giả lập (Phím K · Đổi trực tiếp khi phát)".into(),
                12 => "Enter hoặc ←/→ đổi 1-4 khung (Phím J đổi trực tiếp khi phát)".into(),
                13 => "Enter hoặc ←/→ đổi 5 / 3 / 1 dòng (Phím I đổi trực tiếp khi phát)".into(),
                14 => "Enter hoặc ←/→ chỉnh cỡ ♩ ♪ ♫ ♬: Mảnh / Vừa / Đậm / Kép (Phím O)".into(),
                15 => "Bật hoặc tắt tiếng lách tách êm khi di chuyển & chọn menu".into(),
                16 => "Z hoặc F6 đổi cỡ · F7 đổi tỉ lệ 2:1 ↔ 9:16".into(),
                17 => "Xem bảng phím tắt nhanh và 5 Preset sân khấu (1-5)".into(),
                18 => "Enter hoặc F10 để đổi màu chữ lyric (tự lưu)".into(),
                19 => "← → Độ cao nảy · 0–10× · Giữ nguyên timestamp".into(),
                20 => "← → Tốc độ hạt nền · 0–2× · 0 để dừng".into(),
                21 => if a.audio.sink.is_some() {
                    "Quay về màn hình phát nhạc & lời bài hát"
                } else {
                    "Phát bài đang chọn với các cài đặt đã lưu"
                }
                .into(),
                22 => "Thoát Glass".into(),
                23..=25 => "← → điều chỉnh 5% · F10 để xem trước và chỉnh từng 1%".into(),
                _ => "Enter thu/mở nhóm · ← Thu gọn · → Mở rộng".into(),
            },
            _ if i == 0 => "Trở về menu cài đặt tổng hợp".into(),
            Menu::Themes if i == 1 => "Khôi phục kiểu riêng và âm thanh gốc".into(),
            Menu::Themes => {
                let th = &THEMES[i - 2];
                format!(
                    "{} · {}",
                    th.tone,
                    EFFECTS.iter().find(|e| e.0 == th.styles[0]).unwrap().1
                )
            }
            Menu::Songs if i == 1 => {
                "Mở hộp thoại Windows chọn file MP3/FLAC/WAV và LRC/JSON".into()
            }
            Menu::Songs => {
                if let Some(&s_idx) = filtered_songs.get(i - 2) {
                    let s = &a.songs[s_idx];
                    let artist = s
                        .label
                        .strip_prefix(&s.title)
                        .and_then(|s| s.strip_prefix(" - "))
                        .unwrap_or("Không rõ ca sĩ");
                    let lyr = if s.has_lyrics {
                        "Có lyric ♪"
                    } else {
                        "Chưa có lyric"
                    };
                    if let Some(qpos) = a.queue_pos(s_idx) {
                        format!("{artist} · {lyr} · Chờ #{}", qpos + 1)
                    } else {
                        format!("{artist} · {lyr}")
                    }
                } else {
                    "Không tìm thấy bài hát phù hợp".into()
                }
            }
            Menu::Effects => EFFECT_DESC[a.preview_fx()].to_owned(),
            Menu::Borders => match i {
                1 => "← → Đổi kiểu chuyển động, giữ màu giao diện",
                2 => "← → Tốc độ ánh sáng từ 0.25× đến 3×",
                _ => "← Đậm hơn · 0% Màu giao diện · Nhạt hơn →",
            }.into(),
            Menu::Snow => SNOW_DESC[(i - 1).min(SNOW_DESC.len() - 1)].to_owned(),
            _ => String::new(),
        };
        if a.menu == Menu::Home && (11..=14).contains(&i) && l.status >= 15 {
            // Live animated mini-staff preview right inside Menu::Home
            let py_top = l.status - 3;
            let py_mid = l.status - 2;
            let py_bot = l.status - 1;
            let left = 5usize;
            let right = w.saturating_sub(4);
            if right > left + 12 {
                self.put(3, py_mid, '♫', B | GOLD);
                let draw_top_rail = a.staff_size() == 0;
                if draw_top_rail {
                    self.put(left, py_top, '╟', 0x48627d);
                    self.put(right, py_top, '╢', 0x48627d);
                    for x in (left + 1)..right {
                        self.put(x, py_top, '─', 0x2a3c4f);
                    }
                }
                let rail_ch = if a.staff_size() == 1 { '═' } else { '─' };
                self.put(left, py_mid, '╟', 0x5b7694);
                self.put(right, py_mid, '╢', 0x5b7694);
                for x in (left + 1)..right {
                    self.put(x, py_mid, rail_ch, 0x34465a);
                }
                let words = ["Màn", "mưa", "trắng", "xóa"];
                let durs = [0.70f32, 0.42, 0.28, 0.18];
                let span = right.saturating_sub(left + 4);
                let beat = t * 1.35;
                let active_k = (beat as usize) % 4;
                let sub_p = beat.fract();
                for k in 0..4 {
                    let cx = left + 3 + (k * span) / 4;
                    let is_act = k == active_k;
                    let lifted = is_act && sub_p < 0.55;
                    let y_n = if lifted { py_top } else { py_mid };
                    let ncol = if is_act {
                        B | blend(0xfff078, 0x7ad0f6, sub_p)
                    } else {
                        0x7ad0f6
                    };
                    self.draw_note_glyph(
                        a.note_size(),
                        cx,
                        y_n,
                        durs[k],
                        ncol,
                        left,
                        right,
                        py_top.saturating_sub(1),
                    );
                    let w_str = words[k];
                    let lx = cx.saturating_sub(w_str.width() / 2).max(left + 1);
                    if lx + w_str.width() < right {
                        self.text(
                            lx,
                            py_bot,
                            w_str,
                            if is_act { B | 0xffe96b } else { 0xb5c9dc },
                        );
                    }
                }
                let badge = format!("[{}x{} · Esc Xem]", a.staff_rows(), a.staff_size_short());
                if right > left + badge.width() + 24 {
                    self.text(right.saturating_sub(badge.width()), py_bot, &badge, MINT);
                }
            }
        } else {
            if l.status >= 6 {
                let row = l.status - if l.status >= 9 { 2 } else { 1 };
                if native_text && !desc.is_empty() {
                    self.menu_text.push(MenuText {
                        row, end: w - 2, text: desc.clone(), kind: MenuTextKind::Caption,
                    });
                }
                self.center(
                    row,
                    &clip(&desc, w.saturating_sub(6)),
                    HL,
                );
            }
            if l.status >= 9 {
                if native_text {
                    let hint = match a.menu {
                        Menu::Home => "↑ ↓ Di chuyển    Enter Chọn    Esc Đóng",
                        Menu::Songs => "Tab Lọc    F4 Sửa    F5 Xóa    F3 Chờ",
                        Menu::Effects => "← → Đổi nhóm    Enter Chọn    Esc Hủy",
                        _ => "↑ ↓ Xem thử    Enter Áp dụng    Esc Quay lại",
                    };
                    self.menu_text.push(MenuText {
                        row: l.status - 1, end: w - 2,
                        text: hint.into(), kind: MenuTextKind::Navigation,
                    });
                }
                self.center(
                    l.status - 1,
                    &clip(
                        match a.menu {
                            Menu::Home => {
                                "↑/↓ Chuột · Enter/←→ Đổi ngay · Esc Đóng Menu · ? Trợ giúp"
                            }
                            Menu::Songs => "Tab lọc · F4 sửa · F5 xóa · F3 chờ",
                            Menu::Effects => "↑/↓ Xem thử · ←/→ Đổi nhóm · Enter Chọn · Esc Hủy",
                            _ => "↑/↓ Xem thử trực tiếp · Enter Áp dụng · Esc Quay lại",
                        },
                        w.saturating_sub(6),
                    ),
                    MINT,
                )
            }
        }
    }
    fn footer(&mut self, a: &App, l: &Layout, gui: bool) {
        let w = self.w;
        let hover = |x: usize, y: usize, r: usize| {
            a.hover
                .is_some_and(|(px, py)| px.abs_diff(x) <= r && py == y)
        };
        if a.menu != Menu::Closed {
            let state = if a.playing() {
                "►"
            } else if a.audio.sink.is_some() {
                "‖"
            } else {
                "■"
            };
            let menu = match a.menu {
                Menu::Home if a.audio.sink.is_some() => "Đóng Menu",
                Menu::Home => "Menu chính",
                _ => "← Menu chính",
            };
            self.center(
                l.status,
                &format!(
                    "{state} Bài {}/{} · {menu}",
                    if a.songs.is_empty() { 0 } else { a.idx + 1 },
                    a.songs.len(),
                ),
                0x8a8a8a,
            );
        }
        if a.hover
            .is_some_and(|(px, py)| px >= 2 && px < w - 2 && py == l.status)
        {
            self.text(2, l.status, &" ".repeat(w.saturating_sub(4)), HL);
            self.center(
                l.status,
                &clip(
                    match a.menu {
                        Menu::Closed => "► Click để mở Menu cài đặt & chọn bài ◄",
                        Menu::Home if a.audio.sink.is_some() => "► Đóng Menu ◄",
                        Menu::Home => "► Chọn bài hát bên dưới để phát ◄",
                        _ => "► Quay lại Menu chính ◄",
                    },
                    w.saturating_sub(4),
                ),
                HL,
            )
        }
        if gui && a.menu != Menu::Closed && !a.show_help && a.job.is_none() && a.song_modal == SongModal::None {
            let text: String = self.cells[l.status*w+2..(l.status+1)*w-2].iter()
                .map(|cell| cell.0).filter(|&ch| ch != '\0').collect();
            self.menu_text.push(MenuText {
                row: l.status, end: w - 2, text: text.trim().into(), kind: MenuTextKind::Caption,
            });
        }
        self.put(3, l.top, '↑', if hover(3, l.top, 1) { HL } else { DIM });
        self.put(
            w - 4,
            l.top,
            '♥',
            if hover(w - 4, l.top, 1) {
                HL
            } else if a.liked() {
                B | 0xff506e
            } else {
                DIM
            },
        );
        if let Some((msg, _)) = a
            .notice
            .as_ref()
            .filter(|(_, at)| at.elapsed().as_secs() < 3)
        {
            self.center(l.top + 1, &clip(msg, w - 6), MINT)
        }
        let dur = a.song().map_or(0., |s| s.length);
        let head = 9 + ((w - 19) as f32 * (a.pos / dur.max(0.01)).clamp(0., 1.)) as usize;
        self.text(3, l.bar, &clock(a.pos), 0x8a8a8a);
        self.text(w - 3 - clock(dur).len(), l.bar, &clock(dur), 0x8a8a8a);
        for x in (9..w - 9).filter(|_| !gui) {
            self.put(
                x,
                l.bar,
                if x < head {
                    '━'
                } else if x == head {
                    '●'
                } else {
                    '─'
                },
                if x < head {
                    0xffffff
                } else if x == head {
                    if a.hover
                        .is_some_and(|(hx, hy)| hy == l.bar && (9..w - 9).contains(&hx))
                    {
                        HL
                    } else {
                        WHITE
                    }
                } else {
                    TRACK
                },
            )
        }
        let mut volume_track = None;
        if let Some(vy) = l.vol {
            let vol = a.num("volume").clamp(0., 1.);
            if w >= 46 {
                let vl = VolLayout::for_app(w, a);
                self.text(3, vy, "Âm:", 0x9ab0a8);
                let span = (vl.slider_end - vl.slider_start).max(1) as f32;
                let knob = vl.slider_start + (span * vol).round() as usize;
                let warn_at = vl.slider_start + ((span * 0.72).round() as usize);
                let v_hover = a.hover.is_some_and(|(hx, hy)| {
                    hy == vy && (vl.slider_start..=vl.slider_end).contains(&hx)
                });
                volume_track = Some((vy, vl.slider_start, vl.slider_end));
                for x in (vl.slider_start..=vl.slider_end).filter(|_| !gui) {
                    let level_col = if x <= warn_at { MINT } else { GOLD };
                    self.put(
                        x,
                        vy,
                        if x < knob {
                            '━'
                        } else if x == knob {
                            '●'
                        } else {
                            '─'
                        },
                        if x < knob {
                            level_col
                        } else if x == knob {
                            if v_hover {
                                HL
                            } else {
                                WHITE
                            }
                        } else {
                            TRACK
                        },
                    );
                }
                self.text(vl.pct_x, vy, &format!("{:>3.0}%", vol * 100.), WHITE);
            } else {
                self.text(3, vy, "Âm", 0x9ab0a8);
                let span = (w - 15).max(2);
                let knob = 8 + ((span - 1) as f32 * vol).round() as usize;
                volume_track = Some((vy, 8, 7 + span));
                for x in (8..8 + span).filter(|_| !gui) {
                    self.put(
                        x,
                        vy,
                        if x < knob {
                            '━'
                        } else if x == knob {
                            '●'
                        } else {
                            '─'
                        },
                        if x < knob {
                            MINT
                        } else if x == knob {
                            WHITE
                        } else {
                            TRACK
                        },
                    );
                }
                self.text(w - 6, vy, &format!("{:>3.0}%", vol * 100.), WHITE);
            }
        }
        let y = self.h - 2;
        let [shuffle, prev, play, next, repeat] = slots(w);
        if gui {
            self.controls = Some((l.bar, play, volume_track));
            self.tools_row = l.top;
            for x in 1..w-1 {
                self.put(x, l.top, ' ', 0);
                self.put(x, l.bar, ' ', 0);
                if let Some(vy) = l.vol { self.put(x, vy, ' ', 0); }
            }
            return;
        }
        self.put(
            shuffle,
            y,
            '⇄',
            if hover(shuffle, y, 3) {
                HL
            } else if a.on("shuffle") {
                MINT
            } else {
                DIM
            },
        );
        self.text(
            prev - 1,
            y,
            "|◄◄",
            if hover(prev, y, 3) { HL } else { WHITE },
        );
        self.panel(y, play - 2, 5, if hover(play, y, 3) { ACC } else { 0xf0f0f0 });
        self.text(play - 2, y, if a.playing() { "  ‖  " } else { "  ►  " }, B);
        self.text(
            next - 1,
            y,
            "►►|",
            if hover(next, y, 3) { HL } else { WHITE },
        );
        self.text(
            repeat,
            y,
            if a.cfg["repeat"] == 2 { "↻1" } else { "↻" },
            if hover(repeat, y, 3) {
                HL
            } else if a.cfg["repeat"] == 0 {
                DIM
            } else {
                MINT
            },
        );
    }
    fn palette(&mut self, a: &App) {
        let theme = a.preview_theme();
        let live = a.reactive() && a.playing();
        let bass = if live {
            a.reaction.bass.clamp(0., 1.)
        } else {
            0.
        };
        let gain = if live { 0.53 + 0.47 * bass } else { 1. };
        let target = theme.map_or(0xff527f, |t| t.colors[2]);
        for ((_, fg), bg) in self.cells.iter_mut().zip(&mut self.bg) {
            let kind = *fg & (BORDER_INK | PARTICLE_INK);
            *fg &= !(BORDER_INK | PARTICLE_INK);
            if let Some(theme) = theme {
                let [base, accent, bright] = theme.colors;
                let c = *fg;
                let (r, g, b) = ((c >> 16) & 255, (c >> 8) & 255, c & 255);
                let level = if c == 0x2e9154 {
                    0.77
                } else {
                    r.max(g).max(b) as f32 / 255.
                };
                let tint = blend(accent, bright, (r as f32 + g as f32 + b as f32) / 765.);
                *fg = (c & B) | blend(base, tint, level);
                *bg = if *bg == 0 {
                    base
                } else {
                    blend(base, accent, 0.24)
                };
            }
            if kind == BORDER_INK {
                *fg = (*fg & B) | blend(0, *fg, gain);
            } else if kind == PARTICLE_INK && bass > 0. {
                let peak = (*fg & 255).max((*fg >> 8) & 255).max((*fg >> 16) & 255);
                *fg = blend(*fg, blend(0, target, peak as f32 / 255.), bass.powi(2));
            }
        }
    }

    fn song_modal_overlay(&mut self, a: &App, l: &Layout) {
        let w = self.w;
        let top = (l.status / 2).saturating_sub(3).max(3);
        let box_w = w.saturating_sub(8).max(24);
        let left = (w - box_w) / 2;
        match a.song_modal {
            SongModal::EditChoice { song_idx, cursor } => {
                let title = a
                    .songs
                    .get(song_idx)
                    .map_or("Bài hát", |s| s.title.as_str());
                for y in top..=(top + 6).min(self.h - 2) {
                    self.panel(y, left, box_w, if y == top { 0x1c4a46 } else { 0x0b161d });
                    self.text(left, y, &" ".repeat(box_w), WHITE);
                }
                self.center(top, &clip("SỬA BÀI HÁT", box_w - 2), HL);
                self.center(top + 1, &clip(title, box_w - 4), GOLD);
                let opts = [
                    "1. Đổi tệp nhạc",
                    "2. Đổi lời (LRC / JSON)",
                    "3. Hủy",
                ];
                for (idx, opt) in opts.iter().enumerate() {
                    let y = top + 2 + idx;
                    let is_cur = idx == cursor;
                    if is_cur {
                        self.panel(y, left + 1, box_w - 2, 0x0f3823);
                    }
                    let line = format!("{} {}", if is_cur { '►' } else { ' ' }, opt);
                    self.text(
                        left + 2,
                        y,
                        &clip(&line, box_w - 4),
                        if is_cur { B | 0xb4ffcd } else { 0xb8d4e8 },
                    );
                }
                self.center(
                    (top + 6).min(self.h - 2),
                    &clip("Bấm chọn · Enter mở · Esc hủy", box_w - 2),
                    MINT,
                );
            }
            SongModal::DeleteConfirm { song_idx } => {
                let title = a
                    .songs
                    .get(song_idx)
                    .map_or("Bài hát", |s| s.title.as_str());
                for y in top..=(top + 5).min(self.h - 2) {
                    self.panel(y, left, box_w, if y == top { 0x5c1a28 } else { 0x1a0c12 });
                    self.text(left, y, &" ".repeat(box_w), WHITE);
                }
                self.center(top, &clip("XÁC NHẬN XÓA BÀI HÁT", box_w - 2), B | 0xff7088);
                self.center(top + 2, &clip(&format!("\"{title}\""), box_w - 4), WHITE);
                let dest = if a.kaggle.as_ref().is_some_and(|k| k.song_index.is_some()) {
                    "Gỡ khỏi danh mục, giữ tệp Kaggle"
                } else if a.kaggle.as_ref().is_some_and(|k| k.enabled) {
                    "Sẽ xóa khỏi Kaggle Dataset"
                } else {
                    "Sẽ xóa tệp khỏi ổ cứng"
                };
                self.center(top + 3, &clip(dest, box_w - 4), GOLD);
                self.center(
                    top + 5,
                    &clip("Enter: Xóa · Esc: Hủy", box_w - 2),
                    B | 0xffa6b6,
                );
            }
            SongModal::None => {}
        }
    }
    fn job_overlay(
        &mut self,
        job_arc: &std::sync::Arc<std::sync::Mutex<JobStatus>>,
        l: &Layout,
        t: f32,
    ) {
        let (title, step, pct) = {
            let g = job_arc.lock().unwrap();
            (g.title.clone(), g.step.clone(), g.pct.clamp(0., 1.))
        };
        let w = self.w;
        let top = (l.status / 2).saturating_sub(2).max(3);
        let box_w = w.saturating_sub(8).max(24);
        let spin = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'][(t * 10.) as usize % 10];
        self.center(top, &clip(&format!("{spin} {title}"), box_w - 2), HL);
        self.center(top + 2, &clip(&step, box_w - 4), WHITE);
        let bar_w = box_w.saturating_sub(10).max(8);
        let filled = (bar_w as f32 * pct).round() as usize;
        let bar = format!(
            "[{}{}] {:>3.0}%",
            "█".repeat(filled.min(bar_w)),
            "░".repeat(bar_w.saturating_sub(filled)),
            pct * 100.
        );
        self.center(top + 3, &bar, B | MINT);
        self.center(top + 5, &clip("Vui lòng đợi giây lát...", box_w - 2), DIM);
    }
    pub fn draw(a: &App, w: usize, h: usize, t: f32) -> Self {
        Self::draw_inner(a, w, h, t, true)
    }
    pub fn draw_gui(a: &App, w: usize, h: usize, t: f32) -> Self {
        Self::draw_inner(a, w, h, t, false)
    }
    fn draw_inner(a: &App, w: usize, h: usize, t: f32, with_ambience: bool) -> Self {
        let mut f = Frame {
            tools_row: 0,
            selected_row: None,
            menu_scroll: None,
            menu_text: Vec::new(),
            controls: None,
            w,
            h,
            pad: 0,
            vpad: 0,
            cells: vec![(' ', 0); w * h],
            bg: vec![0; w * h],
        };
        if w < 30 || h < 11 {
            if w > 3 && h > 0 {
                f.center(0, "Cần cửa sổ 30 x 11", GOLD)
            }
            return f;
        }
        let l = Layout::for_app(h, a);
        if a.lyrics_only && a.menu == Menu::Closed && !a.show_help {
            if a.job.is_none() && (with_ambience || !a.native_stage()) {
                f.live_lyrics(a, t, h - 1, !with_ambience);
            }
            if let Some((msg, at)) = &a.notice {
                if at.elapsed().as_secs() < 3 {
                    f.center(h - 2, msg, GOLD)
                }
            }
            f.palette(a);
            return f;
        }
        f.background(a, &l, t, with_ambience);
        if let Some(ref job) = a.job {
            if with_ambience {
                #[cfg(not(test))]
                f.ambience(a, l.status, t);
                f.job_overlay(job, &l, t);
            }
        } else if a.show_help {
            f.help_overlay(&l);
        } else if a.menu != Menu::Closed {
            if with_ambience && (!cfg!(test) || !a.on("test_static")) {
                f.ambience(a, l.status, t);
            }
            f.menu(a, &l, t, !with_ambience);
        } else {
            let stage_bottom = if a.staff_visible() {
                l.wave_top
            } else {
                l.status
            };
            // Render background snow/particles BELOW staff & lyrics
            if with_ambience && (!cfg!(test) || !a.on("test_static")) {
                f.ambience(a, stage_bottom, t);
            }
            if with_ambience || !a.native_stage() {
                f.live_lyrics(a, t, stage_bottom, !with_ambience);
            }
        }
        if a.job.is_none() && a.song_modal != SongModal::None {
            f.song_modal_overlay(a, &l);
        }
        f.footer(a, &l, !with_ambience);
        f.palette(a);
        f
    }
}
#[cfg(test)]
#[path = "parity.rs"]
mod parity;
