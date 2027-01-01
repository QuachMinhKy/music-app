use crate::{
    audio::{Audio, Sfx},
    catalog::*,
    library::*,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum SongModal {
    None,
    EditChoice { song_idx: usize, cursor: usize },
    DeleteConfirm { song_idx: usize },
}
#[derive(Copy, Clone, PartialEq, Eq)]
pub enum PendingOp {
    EditAudio(usize),
    EditLyric(usize),
}
pub enum JobResult {
    Added {
        remote: Option<Vec<Song>>,
        key: String,
        local_path: Option<PathBuf>,
    },
    Edited {
        remote: Option<Vec<Song>>,
        key: String,
        old_key: String,
        local_path: Option<PathBuf>,
    },
    Deleted {
        remote: Option<Vec<Song>>,
        key: String,
    },
    Loaded {
        idx: usize,
        local_path: PathBuf,
    },
}
pub struct JobStatus {
    pub cancel_requested: bool,
    pub title: String,
    pub step: String,
    pub pct: f32,
    pub done: bool,
    pub error: Option<String>,
    pub result: Option<JobResult>,
}

#[derive(Copy, Clone, PartialEq)]
pub enum Menu {
    Closed,
    Home,
    Songs,
    Effects,
    Borders,
    Snow,
    Themes,
}
#[derive(Copy, Clone, PartialEq, Eq)]
pub enum SongFilter {
    All,
    Liked,
    Queue,
}
pub const WINDOW_SIZES: &[(u16, u16, &str)] = &[
    (52, 26, "Gọn"),
    (64, 32, "Vừa"),
    (72, 36, "Rộng"),
    (80, 40, "Lớn"),
    (92, 46, "Rất lớn"),
];

pub const MAX_BOUNCE: f32 = 10.;
pub const THEME_EDGES: &[(&str, &str)] = &[
    ("stage_strobe", "Chớp giật"),
    ("dual_energy", "2 ánh sáng đuổi"),
    ("border_neon_3", "3 ánh sáng đuổi"),
    ("border_neon_4", "4 ánh sáng đuổi"),
];

pub fn theme_edge(id: &str) -> usize {
    match id {
        "electric_storm" => 0,
        "border_dual_comet" | "border_dual_laser" | "neon_comet" | "breathing_glow" | "aurora" | "border_heartbeat" | "bass_pulse" | "vu_meter" => 1,
        _ => THEME_EDGES.iter().position(|item| item.0 == id).unwrap_or(3),
    }
}
pub const LYRIC_COLORS: &[(&str, &str)] = &[
    ("effect", "Theo giao diện"),
    ("white", "Trắng"),
    ("green", "Xanh lá neon"),
    ("cyan", "Xanh băng"),
    ("gold", "Vàng"),
    ("pink", "Hồng neon"),
    ("purple", "Tím"),
    ("rainbow", "Cầu vồng"),
];

pub enum Action {
    Reactive,
    AutoMix,
    NextLine,
    Staff,
    CycleStaffRows,
    CycleStaffSize,
    CycleNoteSize,
    CycleWindowSize,
    LyricsOnly,
    Help,
    Preset(usize),
    SavePreset(usize),
    FilterTab,
    SearchInput(char),
    SearchBackspace,
    ToggleSongLike(Option<usize>),
    ToggleQueue(Option<usize>),
    OpenEditSong(Option<usize>),
    OpenDeleteSong(Option<usize>),
    Volume(f32),
    Back,
    Ok,
    Up,
    Down,
    Left,
    Right,
    Play,
    Next,
    Prev,
    Like,
    Copy,
    Repeat,
    Shuffle,
    Seek(f32),
    Offset(f32),
    Quit,
}
pub struct App {
    pub songs: Vec<Song>,
    pub idx: usize,
    pub lines: Vec<Line>,
    pub score: Score,
    pub live_notes: Vec<Note>,
    pub menu: Menu,
    pub cursor: usize,
    pub scroll: usize,
    pub extended: bool,
    pub hover: Option<(usize, usize)>,
    home_cursor: usize,
    expanded: [bool; 5],
    pub cfg: Value,
    pub audio: Audio,
    pub pos: f32,
    pub bars: [f32; 32],
    pub peaks: [f32; 32],
    peak_hold: [f32; 32],
    last_tick: Instant,
    pub reaction: crate::audio::Reaction,
    pub quit: bool,
    pub import_requested: bool,
    pub resize_requested: Option<(u16, u16)>,
    pub pending_op: Option<PendingOp>,
    pub song_modal: SongModal,
    pub job: Option<Arc<Mutex<JobStatus>>>,
    pub lyrics_only: bool,
    pub show_help: bool,
    pub song_query: String,
    pub song_filter: SongFilter,
    pub queue: Vec<usize>,
    pub fx_cat: usize,
    pub kaggle: Option<crate::kaggle::Config>,
    pub notice: Option<(String, Instant)>,
    root: PathBuf,
    liked: BTreeSet<String>,
    history: Vec<usize>,
    offsets: Value,
    can_save: bool,
}
pub fn lookup(table: &[(&str, &str)], v: &Value) -> usize {
    table
        .iter()
        .position(|t| Some(t.0) == v.as_str())
        .unwrap_or(0)
}
fn flag(v: bool) -> &'static str {
    if v {
        "Bật"
    } else {
        "Tắt"
    }
}
// Stable actions, independent of visible positions after folding.
const GROUPS: [(&str, &[usize]); 5] = [
    ("THƯ VIỆN NHẠC", &[0, 1]),
    ("LYRIC", &[2, 7, 18, 23, 10, 6]),
    ("KHUÔNG NHẠC", &[11, 12, 13, 14, 19, 24, 25]),
    ("GIAO DIỆN & HIỆU ỨNG", &[8, 3, 4, 20, 5, 9]),
    ("CÀI ĐẶT & HƯỚNG DẪN", &[15, 16, 17]),
];
pub const TONES: [(&str, &str, i32); 3] = [
    ("waiting_strength", "Chữ lyric chờ", 60),
    ("staff_strength", "Khuông nhạc", 40),
    ("clef_strength", "Khóa Sol", 70),
];
pub const FIRST_GROUP: usize = 26;

impl App {
    pub fn strength(&self, index: usize) -> i32 {
        let (key, _, default) = TONES[index];
        self.cfg[key].as_i64().unwrap_or(default as i64).clamp(0, 100) as i32
    }
    fn home_rows(&self) -> impl Iterator<Item = usize> + '_ {
        GROUPS.iter().enumerate().flat_map(|(g, &(_, ids))| {
            std::iter::once(FIRST_GROUP + g)
                .chain(ids.iter().copied().take(if self.expanded[g] { ids.len() } else { 0 }))
        }).chain([21, 22])
    }
    pub fn action_id(&self, row: usize) -> usize {
        if self.menu == Menu::Home {
            self.home_rows().nth(row).unwrap_or(FIRST_GROUP)
        } else {
            row
        }
    }

    pub fn new(root: PathBuf) -> Self {
        let file = root.join("studio-glass.json");
        let config = fs::read_to_string(if file.exists() {
            file.clone()
        } else {
            if root.join("studio-config.json").exists() { root.join("studio-config.json") } else { root.join("config.json") }
        })
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')).ok())
        .filter(Value::is_object);
        let can_save = !file.exists() || config.is_some();
        let mut cfg = config.unwrap_or(json!({}));
        if cfg["window_aspect"] == "16:9" {
            cfg["window_aspect"] = "9:16".into();
        }
        for (k, v) in json!({
            "volume": 0.7,
            "offset": 0,
            "repeat": 1,
            "wave_enabled": true,
            "next_line": true,
            "staff_on": false,
            "staff_rows": 1,
            "staff_size": 0,
            "note_size": 1,
            "window_size": 2,
            "lyric_color": "effect",
            "bounce_height": 1.0,
            "studio_speed": 1.0,
            "auto_mix": false,
            "menu_sfx": true,
            "snow_id": "snow_off",
            "border_id": "border_neon_4",
            "effect_id": "neon_cyberpunk"
        })
        .as_object()
        .unwrap()
        {
            if cfg[k].is_null() {
                cfg[k] = v.clone()
            }
        }
        let offsets = fs::read_to_string(root.join("lyric-offsets.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .filter(Value::is_object)
            .unwrap_or(json!({}));
        let dir = root.join("music");
        let kaggle = crate::kaggle::Config::from_json(&cfg).filter(|k| k.enabled);
        let mut init_notice = None;
        let songs = if let Some(ref kcfg) = kaggle {
            match crate::kaggle::fetch_songs(kcfg, &root) {
                Ok(remote) if !remote.is_empty() => {
                    init_notice = Some((
                        format!("Kaggle: {} bài ({})", remote.len(), kcfg.dataset),
                        Instant::now(),
                    ));
                    remote
                }
                Ok(_) => {
                    init_notice = Some(("Kaggle Dataset đang trống".into(), Instant::now()));
                    vec![]
                }
                Err(e) => {
                    init_notice = Some((format!("Kaggle lỗi, dùng local: {e}"), Instant::now()));
                    scan(&dir)
                }
            }
        } else {
            scan(&dir)
        };
        let idx = songs
            .iter()
            .position(|s| {
                s.key.eq_ignore_ascii_case(
                    &cfg["last_song"].as_str().unwrap_or("").replace('\\', "/"),
                )
            })
            .unwrap_or(0);
        let lines = songs
            .get(idx)
            .filter(|s| s.path.is_file())
            .map(|s| lyrics(&s.path, &dir))
            .unwrap_or_default();
        let score = Score::from_lyrics(&lines);
        let liked = fs::read_to_string(root.join("favorites.txt"))
            .unwrap_or_default()
            .lines()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .collect();
        let app = Self {
            songs,
            idx,
            lines,
            score,
            live_notes: vec![],
            menu: Menu::Home,
            cursor: 1,
            scroll: 0,
            extended: false,
            hover: None,
            home_cursor: 1,
            expanded: [true, true, true, false, false],
            root,
            cfg,
            audio: Audio::new(),
            pos: 0.,
            bars: [0.; 32],
            peaks: [0.; 32],
            peak_hold: [0.; 32],
            last_tick: Instant::now(),
            reaction: Default::default(),
            liked,
            history: vec![],
            offsets,
            quit: false,
            import_requested: false,
            resize_requested: None,
            pending_op: None,
            song_modal: SongModal::None,
            job: None,
            lyrics_only: false,
            show_help: false,
            song_query: String::new(),
            song_filter: SongFilter::All,
            queue: vec![],
            fx_cat: 0,
            kaggle,
            notice: init_notice,
            can_save,
        };
        app.audio.set_theme(app.theme_index());
        app
    }
    pub fn song(&self) -> Option<&Song> {
        self.songs.get(self.idx)
    }
    pub fn num(&self, k: &str) -> f32 {
        self.cfg[k].as_f64().unwrap_or_default() as f32
    }
    pub fn on(&self, k: &str) -> bool {
        self.cfg[k] == true
    }
    pub fn reactive(&self) -> bool {
        self.cfg["reactive"] != false
    }
    pub fn show_next_line(&self) -> bool {
        #[cfg(test)]
        if self.on("test_static") {
            return self.extended;
        }
        self.extended || self.cfg["next_line"] != false
    }
    pub fn auto_mix(&self) -> bool {
        self.on("auto_mix")
    }
    pub fn staff_on(&self) -> bool {
        self.cfg["staff_on"] == true
    }
    pub fn staff_rows(&self) -> usize {
        self.cfg["staff_rows"]
            .as_u64()
            .map_or(1, |v| (v as usize).clamp(1, 4))
    }
    pub fn staff_size(&self) -> u8 {
        if let Some(v) = self.cfg["staff_size"].as_u64() {
            (v as u8).min(2)
        } else if self.cfg["staff_compact"] == true {
            1
        } else {
            0
        }
    }
    pub fn staff_size_label(&self) -> &'static str {
        match self.staff_size() {
            0 => "Lớn (5 dòng)",
            1 => "Nhỏ (3 dòng)",
            _ => "Siêu gọn (1 dòng)",
        }
    }
    pub fn staff_size_short(&self) -> &'static str {
        match self.staff_size() {
            0 => "5 dòng",
            1 => "3 dòng",
            _ => "1 dòng",
        }
    }
    pub fn note_size(&self) -> u8 {
        (self.cfg["note_size"].as_u64().unwrap_or(1) as u8).min(3)
    }
    pub fn note_size_label(&self) -> &'static str {
        match self.note_size() {
            0 => "Nhỏ (♩ ♪ ♫ ♬ mảnh)",
            1 => "Vừa (♩ ♪ ♫ ♬)",
            2 => "Lớn (♩ ♪ ♫ ♬ đậm)",
            _ => "Rất lớn",
        }
    }
    pub fn note_size_short(&self) -> &'static str {
        match self.note_size() {
            0 => "Nhỏ",
            1 => "Vừa (♩♪♫♬)",
            2 => "Lớn",
            _ => "Rất lớn",
        }
    }
    pub fn window_size_idx(&self) -> usize {
        self.cfg["window_size"]
            .as_u64()
            .map_or(2, |v| (v as usize).min(WINDOW_SIZES.len() - 1))
    }
    pub fn lyric_color_idx(&self) -> usize {
        lookup(LYRIC_COLORS, &self.cfg["lyric_color"])
    }
    pub fn lyric_color_id(&self) -> &'static str {
        LYRIC_COLORS[self.lyric_color_idx()].0
    }
    pub fn lyric_color_label(&self) -> &'static str {
        LYRIC_COLORS[self.lyric_color_idx()].1
    }
    pub fn bounce_height(&self) -> f32 {
        self.cfg["bounce_height"]
            .as_f64()
            .unwrap_or(1.0)
            .clamp(0.0, MAX_BOUNCE as f64) as f32
    }
    pub fn bounce_height_label(&self) -> &'static str {
        let v = self.bounce_height();
        if v <= 0.05 {
            "Tắt"
        } else if v <= 0.75 {
            "Nhẹ"
        } else if v <= 1.75 {
            "Vừa"
        } else if v <= 3.5 {
            "Cao"
        } else if v <= 6.5 {
            "Rất cao"
        } else {
            "Cực đại"
        }
    }
    pub fn particle_speed(&self) -> f32 {
        self.cfg["studio_speed"]
            .as_f64()
            .unwrap_or(1.0)
            .clamp(0.0, 2.0) as f32
    }
    pub fn particle_speed_label(&self) -> &'static str {
        let v = self.particle_speed();
        if v == 0.0 { "Dừng" } else if v <= 0.5 {
            "Chậm"
        } else if v <= 0.85 {
            "Dịu"
        } else if v <= 1.2 {
            "Vừa"
        } else if v <= 1.7 {
            "Nhanh"
        } else {
            "Rất nhanh"
        }
    }
    pub fn aspect_label(&self) -> &'static str {
        match self.cfg["window_aspect"].as_str() {
            Some("9:16") => "9:16",
            Some("2:1") => "2:1",
            _ => "Gốc",
        }
    }
    pub fn aspect(&self) -> f32 {
        match self.aspect_label() {
            "9:16" => 9. / 16.,
            "2:1" => 2.,
            _ => 1.,
        }
    }
    pub fn set_aspect(&mut self, label: &str) {
        self.cfg["window_aspect"] = label.into();
        self.request_window_size();
        self.save();
    }
    fn request_window_size(&mut self) {
        self.resize_requested = Some(self.window_dims());
        self.notice(format!("Khung {} · {}", self.aspect_label(), self.window_label()));
    }
    pub fn window_dims(&self) -> (u16, u16) {
        let (_, h, _) = WINDOW_SIZES[self.window_size_idx()];
        // Portrait uses a balanced finer grid so all 23 menu rows and Vietnamese labels fit cleanly without truncation.
        if self.aspect() < 1. {
            let rows = [41, 43, 45, 47, 49][self.window_size_idx()];
            let cols = (rows as f32 * 2.17 * self.aspect()).round() as u16;
            return (cols, rows);
        }
        ((h as f32 * 2. * self.aspect()).round() as u16, h)
    }
    pub fn window_label(&self) -> String {
        let (w, h) = self.window_dims();
        let name = WINDOW_SIZES[self.window_size_idx()].2;
        format!("{w}×{h} ({name})")
    }
    pub fn staff_label(&self) -> &'static str {
        if self.staff_on() {
            "BẬT"
        } else {
            "TẮT"
        }
    }
    pub fn staff_visible(&self) -> bool {
        #[cfg(test)]
        if self.on("test_static") {
            return false;
        }
        self.staff_on()
    }
    pub fn active_notes(&self) -> &[Note] {
        if !self.score.notes.is_empty() {
            &self.score.notes
        } else {
            &self.live_notes
        }
    }
    pub fn menu_sfx(&self) -> bool {
        self.cfg["menu_sfx"] != false
    }
    pub fn sfx(&mut self, kind: Sfx) {
        if !self.menu_sfx() {
            return;
        }
        let vol = self.num("volume").clamp(0., 1.);
        if vol <= 0.001 {
            return;
        }
        self.audio.sfx(kind, (0.28 + 0.72 * vol).clamp(0., 1.));
    }
    pub fn reset_visuals(&mut self) {
        self.reaction = Default::default();
        self.bars = [0.; 32];
        self.peaks = [0.; 32];
        self.peak_hold = [0.; 32];
        self.live_notes.clear();
    }
    pub fn playing(&self) -> bool {
        #[cfg(test)]
        if self.on("test_playing") {
            return true;
        }
        self.audio
            .sink
            .as_ref()
            .is_some_and(|s| !s.is_paused() && !s.empty())
    }
    pub fn is_song_liked(&self, idx: usize) -> bool {
        self.songs.get(idx).is_some_and(|s| {
            self.liked.contains(&s.key)
                || self
                    .liked
                    .contains(&s.path.file_name().unwrap().to_string_lossy().into_owned())
        })
    }
    pub fn liked(&self) -> bool {
        self.is_song_liked(self.idx)
    }
    pub fn queue_pos(&self, idx: usize) -> Option<usize> {
        self.queue.iter().position(|&x| x == idx)
    }
    pub fn filtered_songs(&self) -> Vec<usize> {
        let base: Vec<usize> = match self.song_filter {
            SongFilter::All => (0..self.songs.len()).collect(),
            SongFilter::Liked => (0..self.songs.len())
                .filter(|&i| self.is_song_liked(i))
                .collect(),
            SongFilter::Queue => self
                .queue
                .iter()
                .copied()
                .filter(|&i| i < self.songs.len())
                .collect(),
        };
        let q = fold_vi(self.song_query.trim());
        if q.is_empty() {
            return base;
        }
        let tokens: Vec<&str> = q.split_whitespace().collect();
        base.into_iter()
            .filter(|&i| {
                tokens
                    .iter()
                    .all(|tok| self.songs[i].search_text.contains(tok))
            })
            .collect()
    }
    pub fn filtered_effects(&self) -> Vec<usize> {
        let (_, list) = EFFECT_CATS[self.fx_cat.min(EFFECT_CATS.len() - 1)];
        if list.is_empty() {
            (0..EFFECTS.len()).collect()
        } else {
            list.to_vec()
        }
    }
    pub fn fx(&self) -> usize {
        lookup(self.effects(), &self.cfg["effect_id"])
    }
    pub fn preview_fx(&self) -> usize {
        if self.menu == Menu::Effects && self.cursor >= 1 {
            self.filtered_effects()
                .get(self.cursor - 1)
                .copied()
                .unwrap_or_else(|| self.fx())
        } else if self.menu == Menu::Themes && self.cursor >= 2 {
            THEMES
                .get(self.cursor - 2)
                .map(|t| lookup(EFFECTS, &json!(t.styles[0])))
                .unwrap_or_else(|| self.fx())
        } else {
            self.fx()
        }
    }
    pub fn active_border_idx(&self) -> usize {
        if self.menu == Menu::Themes && self.cursor >= 2 {
            THEMES
                .get(self.cursor - 2)
                .map(|t| lookup(BORDER_EFFECTS, &json!(t.styles[1])))
                .unwrap_or_else(|| lookup(BORDER_EFFECTS, &self.cfg["border_id"]))
        } else {
            lookup(BORDER_EFFECTS, &self.cfg["border_id"])
        }
    }
    pub fn active_snow_idx(&self) -> usize {
        if self.menu == Menu::Snow && self.cursor >= 1 {
            (self.cursor - 1).min(SNOW_EFFECTS.len() - 1)
        } else if self.menu == Menu::Themes && self.cursor >= 2 {
            THEMES
                .get(self.cursor - 2)
                .map(|t| lookup(SNOW_EFFECTS, &json!(t.styles[2])))
                .unwrap_or_else(|| lookup(SNOW_EFFECTS, &self.cfg["snow_id"]))
        } else {
            lookup(SNOW_EFFECTS, &self.cfg["snow_id"])
        }
    }
    pub fn plain(&self) -> bool {
        self.cfg["snow_id"] == "snow_off"
            && self.cfg["border_id"] == "border_off"
            && !self.on("wave_enabled")
    }
    pub fn notice(&mut self, s: String) {
        self.notice = Some((s, Instant::now()))
    }
    pub fn save(&mut self) {
        let path = self.root.join("studio-glass.json");
        if !self.can_save
            || write_file(path, &serde_json::to_string_pretty(&self.cfg).unwrap()).is_err()
        {
            self.notice("Không lưu được studio-glass.json".into())
        }
    }
    fn save_likes(&mut self) {
        if write_file(
            self.root.join("favorites.txt"),
            &self.liked.iter().cloned().collect::<Vec<_>>().join("\n"),
        )
        .is_err()
        {
            self.notice("Không lưu được yêu thích".into())
        }
    }
    fn remix_effects(&mut self) {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos() as usize
            ^ self.idx.wrapping_mul(2654435761);
        let fx_idx = (self.fx() + 1 + seed % (EFFECTS.len() - 1)) % EFFECTS.len();
        self.cfg["effect_id"] = json!(EFFECTS[fx_idx].0);
        if !self.plain() {
            let snows: Vec<&str> = SNOW_EFFECTS
                .iter()
                .map(|s| s.0)
                .filter(|&id| id != "snow_off")
                .collect();
            self.cfg["border_id"] = json!(THEME_EDGES[(seed / 7) % THEME_EDGES.len()].0);
            self.cfg["snow_id"] = json!(snows[(seed / 19) % snows.len()]);
        }
    }
    fn finish_load_path(&mut self, i: usize, play_path: PathBuf, lyrics_root: PathBuf) {
        let s = &mut self.songs[i];
        match self.audio.play(
            &play_path,
            self.cfg["volume"].as_f64().unwrap_or(0.7).clamp(0., 1.) as f32,
        ) {
            Ok(dur) => {
                if let Some(d) = dur {
                    s.length = d
                }
                s.path = play_path.clone();
                self.idx = i;
                self.lines = lyrics(&play_path, &lyrics_root);
                self.score = Score::from_lyrics(&self.lines);
                self.pos = 0.;
                self.cfg["last_song"] = json!(s.key);
                self.reset_visuals();
                self.save();
                self.menu = Menu::Closed;
                self.notice(format!("Phát: {}", self.songs[i].title));
            }
            Err(e) => {
                if self.audio.sink.as_ref().is_some_and(|s| s.empty()) {
                    self.audio.sink = None
                }
                self.notice(format!("Lỗi phát nhạc: {e}"))
            }
        }
    }
    pub fn select_song(&mut self, i: usize) {
        self.load(i);
    }
    pub fn set_theme(&mut self, i: usize) {
        self.apply_theme(i);
        self.save();
    }
    pub fn set_effect(&mut self, id: &str) {
        self.cfg["effect_id"] = json!(id);
        self.save();
    }
    pub fn set_border(&mut self, id: &str) {
        self.cfg["border_id"] = json!(id);
        self.save();
    }
    pub fn set_snow(&mut self, id: &str) {
        self.cfg["snow_id"] = json!(id);
        self.save();
    }
    pub fn toggle_wave(&mut self) {
        let on = !self.on("wave_enabled");
        self.cfg["wave_enabled"] = json!(on);
        self.save();
    }
    pub fn set_song_filter(&mut self, f: SongFilter) {
        self.song_filter = f;
        self.reset_song_results();
    }
    pub fn reset_song_results(&mut self) {
        self.scroll = 0;
        self.cursor = if self.filtered_songs().is_empty() { 0 } else { 2 };
    }
    pub fn clear_notice(&mut self) {
        self.notice = None;
    }
    fn load(&mut self, i: usize) {
        if self.songs.is_empty() || i >= self.songs.len() {
            self.notice("Thư viện trống".into());
            return;
        }
        if let Some(kcfg) = self.kaggle.clone().filter(|k| k.enabled) {
            let cache = crate::kaggle::cache_dir();
            let audio_ok = self.songs[i].path.is_file();
            let lyrics_ok = self.songs[i].remote_lyric_keys.iter().all(|lk| {
                cache
                    .join(lk.replace('/', std::path::MAIN_SEPARATOR_STR))
                    .is_file()
            });
            if audio_ok && lyrics_ok {
                let path = self.songs[i].path.clone();
                self.finish_load_path(i, path, cache);
                return;
            }
            if self.job.is_some() {
                return;
            }
            let title = self.songs[i].title.clone();
            let song_clone = Song {
                path: self.songs[i].path.clone(),
                key: self.songs[i].key.clone(),
                label: self.songs[i].label.clone(),
                title: self.songs[i].title.clone(),
                subtitle: self.songs[i].subtitle.clone(),
                search_text: self.songs[i].search_text.clone(),
                has_lyrics: self.songs[i].has_lyrics,
                length: self.songs[i].length,
                remote_lyric_keys: self.songs[i].remote_lyric_keys.clone(),
            };
            let root = self.root.clone();
            let status = Arc::new(Mutex::new(JobStatus {
                cancel_requested: false,
                title: "ĐANG TẢI BÀI HÁT".into(),
                step: format!("Đang tải: {title}"),
                pct: 0.,
                done: false,
                error: None,
                result: None,
            }));
            self.job = Some(status.clone());
            // Stop old track immediately so user knows loading started cleanly
            if let Some(s) = &self.audio.sink {
                s.pause();
            }
            std::thread::spawn(move || {
                let res = crate::kaggle::ensure_cached(&kcfg, &root, &song_clone);
                let mut g = status.lock().unwrap();
                match res {
                    Ok(local_path) => {
                        g.pct = 1.0;
                        g.step = "Đã tải xong!".into();
                        g.result = Some(JobResult::Loaded { idx: i, local_path });
                        g.done = true;
                    }
                    Err(e) => {
                        g.error = Some(format!("Lỗi tải Kaggle: {e}"));
                        g.done = true;
                    }
                }
            });
            return;
        }
        let path = self.songs[i].path.clone();
        let lyrics_root = self.root.join("music");
        self.finish_load_path(i, path, lyrics_root);
    }
    fn next(&mut self, auto: bool) {
        let n = self.songs.len();
        if n == 0 {
            return;
        }
        if auto && self.cfg["repeat"] == 2 {
            self.load(self.idx);
            return;
        }
        if !self.queue.is_empty() {
            let next_idx = self.queue.remove(0);
            if next_idx < n {
                self.history.push(self.idx);
                if self.auto_mix() {
                    self.remix_effects();
                }
                self.load(next_idx);
                return;
            }
        }
        let pool: Vec<usize> = if self.song_filter == SongFilter::Liked {
            let liked: Vec<usize> = (0..n).filter(|&k| self.is_song_liked(k)).collect();
            if liked.is_empty() {
                (0..n).collect()
            } else {
                liked
            }
        } else {
            (0..n).collect()
        };
        let pos_in_pool = pool.iter().position(|&k| k == self.idx).unwrap_or(0);
        let mut target = pool[(pos_in_pool + 1) % pool.len()];
        if self.on("shuffle") && pool.len() > 1 {
            self.history.push(self.idx);
            let rand = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .subsec_nanos() as usize;
            target = pool[(pos_in_pool + 1 + rand % (pool.len() - 1)) % pool.len()];
        } else if auto && pos_in_pool + 1 == pool.len() && self.cfg["repeat"] == 0 {
            self.audio.sink = None;
            self.pos = 0.;
            self.reset_visuals();
            return;
        } else {
            self.history.push(self.idx);
        }
        if self.auto_mix() {
            self.remix_effects();
        }
        self.load(target)
    }
    pub fn offset(&self) -> f32 {
        self.song()
            .and_then(|s| self.offsets[&s.key].as_i64())
            .map(|ms| ms as f32 / 1000.)
            .unwrap_or_else(|| self.num("offset"))
    }
    pub fn current(&self) -> (usize, usize) {
        let t = self.pos + self.offset();
        let i = self.lines.partition_point(|l| l.at <= t);
        let fill = if i > 0 {
            self.lines[i - 1].fill(
                t,
                self.lines.get(i).map_or(f32::INFINITY, |l| l.at),
                self.on("music_show_rest"),
            )
        } else {
            0
        };
        (i, fill)
    }
    pub fn tick(&mut self) {
        self.poll_job();
        let dt = self.last_tick.elapsed().as_secs_f32().clamp(0.001, 0.2);
        self.last_tick = Instant::now();
        if let Some(s) = &self.audio.sink {
            if s.empty() {
                self.next(true);
                return;
            }
            self.pos = s.get_pos().as_secs_f32();
        }
        if self.playing() && (self.reactive() || self.extended || self.staff_on()) {
            if let Some(frame) = self.audio.analyze(self.reaction.seq) {
                self.reaction.update(self.pos, &frame);
                self.bars = frame.bars;
                if self.score.notes.is_empty() && self.staff_on() {
                    if let Some(midi) = frame.midi_pitch {
                        let now = self.pos + self.offset();
                        let cand = Note::from_midi(midi, now, now + 0.22);
                        if let Some(last) = self.live_notes.last_mut() {
                            if last.step == cand.step
                                && last.octave == cand.octave
                                && last.alter == cand.alter
                                && now - last.end < 0.16
                            {
                                last.end = now + 0.18;
                            } else if now - last.at >= 0.14 {
                                self.live_notes.push(cand);
                            }
                        } else {
                            self.live_notes.push(cand);
                        }
                        if self.live_notes.len() > 48 {
                            self.live_notes.drain(0..self.live_notes.len() - 48);
                        }
                    }
                }
            }
        } else {
            self.bars = [0.; 32];
        }
        for k in 0..32 {
            if self.bars[k] >= self.peaks[k] {
                self.peaks[k] = self.bars[k];
                self.peak_hold[k] = 0.28;
            } else if self.peak_hold[k] > 0. {
                self.peak_hold[k] = (self.peak_hold[k] - dt).max(0.);
            } else {
                self.peaks[k] = (self.peaks[k] - dt * 0.92).max(self.bars[k]);
            }
        }
    }
    pub fn theme_index(&self) -> usize {
        THEMES
            .iter()
            .position(|t| self.cfg["theme"] == t.name)
            .map_or(0, |i| i + 1)
    }
    pub fn theme(&self) -> Option<&'static Theme> {
        self.theme_index().checked_sub(1).map(|i| &THEMES[i])
    }
    pub fn preview_theme(&self) -> Option<&'static Theme> {
        match (self.menu, self.cursor) {
            (Menu::Themes, 1) => None,
            (Menu::Themes, i) if i >= 2 => THEMES.get(i - 2),
            _ => self.theme(),
        }
    }
    pub fn edge_style(&self) -> usize {
        theme_edge(BORDER_EFFECTS[self.active_border_idx()].0)
    }
    pub fn edge_speed(&self) -> f32 {
        (self.cfg["edge_speed"].as_f64().unwrap_or(1.) as f32).clamp(0.25, 3.)
    }
    pub fn edge_tone(&self) -> f32 {
        (self.cfg["edge_tone"].as_f64().unwrap_or(0.) as f32).clamp(-1., 1.)
    }
    fn adjust_edge(&mut self, dir: i32) {
        match self.cursor {
            1 => {
                let i = (self.edge_style() as i32 + dir).rem_euclid(THEME_EDGES.len() as i32);
                self.cfg["border_id"] = THEME_EDGES[i as usize].0.into();
            }
            2 => self.cfg["edge_speed"] = (self.edge_speed() + dir as f32 * 0.25).clamp(0.25, 3.).into(),
            3 => self.cfg["edge_tone"] = (self.edge_tone() + dir as f32 * 0.1).clamp(-1., 1.).into(),
            _ => return,
        }
        self.save();
    }
    fn apply_theme(&mut self, i: usize) {
        let keys = ["effect_id", "border_id", "snow_id", "wave_enabled"];
        if i == 0 {
            if self.theme().is_some() {
                for key in keys {
                    if !self.cfg["custom_style"][key].is_null() {
                        self.cfg[key] = self.cfg["custom_style"][key].clone();
                    }
                }
            }
            self.cfg["theme"] = Value::Null;
        } else {
            if self.theme().is_none() {
                self.cfg["custom_style"] = json!({});
                for key in keys {
                    self.cfg["custom_style"][key] = self.cfg[key].clone();
                }
            }
            let theme = &THEMES[i - 1];
            self.cfg["theme"] = theme.name.into();
            for (key, value) in keys.iter().zip(theme.styles) {
                self.cfg[*key] = value.into();
            }
            self.cfg["wave_enabled"] = true.into();
        }
        self.audio.set_theme(i);
    }
    pub fn apply_preset(&mut self, slot: usize) {
        if slot >= PRESETS.len() {
            return;
        }
        let key = slot.to_string();
        if let Some(custom) = self.cfg["user_presets"][&key].as_object().cloned() {
            if let Some(t_name) = custom.get("theme").and_then(Value::as_str) {
                if let Some(idx) = THEMES.iter().position(|t| t.name == t_name) {
                    self.apply_theme(idx + 1);
                }
            } else {
                self.apply_theme(0);
            }
            for k in ["effect_id", "border_id", "snow_id", "wave_enabled"] {
                if let Some(v) = custom.get(k) {
                    self.cfg[k] = v.clone();
                }
            }
            let fx_name = EFFECTS[self.fx()].1;
            self.notice(format!("Preset {} (Đã lưu): {fx_name}", slot + 1));
        } else {
            let p = &PRESETS[slot];
            if let Some(t_name) = p.theme {
                if let Some(idx) = THEMES.iter().position(|t| t.name == t_name) {
                    self.apply_theme(idx + 1);
                }
            } else {
                self.apply_theme(0);
            }
            self.cfg["effect_id"] = json!(p.effect);
            self.cfg["border_id"] = json!(p.border);
            self.cfg["snow_id"] = json!(p.snow);
            self.cfg["wave_enabled"] = json!(p.wave);
            self.notice(format!("Preset {}: {}", slot + 1, p.name));
        }
        self.save();
    }
    pub fn save_preset(&mut self, slot: usize) {
        if slot >= PRESETS.len() {
            return;
        }
        if !self.cfg["user_presets"].is_object() {
            self.cfg["user_presets"] = json!({});
        }
        self.cfg["user_presets"][slot.to_string()] = json!({
            "effect_id": self.cfg["effect_id"],
            "border_id": self.cfg["border_id"],
            "snow_id": self.cfg["snow_id"],
            "wave_enabled": self.cfg["wave_enabled"],
            "theme": self.cfg["theme"],
        });
        self.save();
        self.notice(format!("Đã lưu cài đặt vào Preset {}", slot + 1));
    }
    pub fn pulse(&self) -> f32 {
        self.reaction.hit.map_or(0., |t| {
            (1. - (self.pos - t).abs() / 0.32).clamp(0., 1.).powi(2)
        })
    }
    pub fn spectrum(&self, d: usize, slots: usize) -> f32 {
        let start = d * 32 / slots;
        let end = ((d + 1) * 32 / slots).max(start + 1);
        let level = self.bars[start..end].iter().copied().fold(0., f32::max);
        (level * 1.13 + self.pulse() * 0.26 * (1. - d as f32 / slots as f32)).min(1.)
    }
    pub fn spectrum_peak(&self, d: usize, slots: usize) -> f32 {
        let start = d * 32 / slots;
        let end = ((d + 1) * 32 / slots).max(start + 1);
        let peak_src = if self.peaks.iter().any(|&v| v > 0.) {
            &self.peaks
        } else {
            &self.bars
        };
        let level = peak_src[start..end].iter().copied().fold(0., f32::max);
        (level * 1.16 + self.pulse() * 0.28 * (1. - d as f32 / slots as f32)).min(1.)
    }
    pub fn effects(&self) -> &'static [(&'static str, &'static str)] {
        EFFECTS
    }
    pub fn items(&self) -> Vec<String> {
        let tab = match self.menu {
            Menu::Closed => return vec![],
            Menu::Themes => {
                return ["Quay lại", "Tùy chỉnh"]
                    .into_iter()
                    .chain(THEMES.iter().map(|t| t.name))
                    .map(String::from)
                    .collect()
            }
            Menu::Home => {
                let state = |b| flag(b).to_uppercase();
                let q_tag = if self.queue.is_empty() {
                    String::new()
                } else {
                    format!(" · {} chờ", self.queue.len())
                };
                let mut labels = vec![
                    format!("♪ Chọn bài hát: {} bài{q_tag}", self.songs.len()),
                    "+ Thêm bài hát (MP3 + Lyric)".into(),
                    format!("✦ Hiệu ứng Lyric: {}", EFFECTS[self.fx()].1),
                    format!(
                        "□ Hiệu ứng Viền: {}",
                        if self.cfg["border_id"] == "border_off" { "Tắt" } else { THEME_EDGES[self.edge_style()].1 }
                    ),
                    format!(
                        "* Hiệu ứng nền: {}",
                        SNOW_EFFECTS[lookup(SNOW_EFFECTS, &self.cfg["snow_id"])].1
                    ),
                    format!("≈ Sóng nhạc đa tầng: {}", state(self.on("wave_enabled"))),
                    format!("◆ Chỉ giữ hiệu ứng Lyric: {}", state(self.plain())),
                    format!(
                        "≡ Kiểu hiển thị: {}",
                        if self.on("music_show_rest") {
                            "Quét music"
                        } else {
                            "Gõ từng chữ"
                        }
                    ),
                    format!(
                        "✦ Giao diện: {}",
                        self.theme().map_or("Tùy chỉnh", |t| t.name)
                    ),
                    format!("↻ Tự đổi hiệu ứng qua bài: {}", state(self.auto_mix())),
                    format!("» Hiện câu sắp hát: {}", state(self.show_next_line())),
                    format!("♫ Hiện khuông nhạc: {}", self.staff_label()),
                    format!("♫ Số khuông: {}", self.staff_rows()),
                    format!("♫ Số dòng kẻ: {}", self.staff_size_label()),
                    format!("♪ Cỡ nốt nhạc: {}", self.note_size_label()),
                    format!("♪ Âm thanh Menu: {}", state(self.menu_sfx())),
                    format!("□ Kích thước khung ({}): {}", self.aspect_label(), self.window_label()),
                    "? Hướng dẫn phím tắt & Preset (1-5)".into(),
                    format!("✦ Màu chữ Lyric: {}", self.lyric_color_label()),
                    format!("♪ Độ cao nảy: {} ({:.2}×)", self.bounce_height_label(), self.bounce_height()),
                    format!("* Tốc độ nền rơi: {} ({:.2}×)", self.particle_speed_label(), self.particle_speed()),
                    if self.audio.sink.is_some() {
                        "► Đóng Menu (Xem Player)".into()
                    } else {
                        format!(
                            "► Bắt đầu phát: {}",
                            self.song().map_or("Chưa có bài", |s| &s.title)
                        )
                    },
                    "× Thoát chương trình".into(),
                ];
                for (i, &(_, label, _)) in TONES.iter().enumerate() {
                    labels.push(format!("◐ Độ đậm {}: {}%", label.to_lowercase(), self.strength(i)));
                }
                for (g, (title, _)) in GROUPS.iter().enumerate() {
                    labels.push(format!("{} {title}", if self.expanded[g] { "▼" } else { "▶" }));
                }
                return self.home_rows().map(|id| std::mem::take(&mut labels[id])).collect();
            }
            Menu::Songs => {
                let indices = self.filtered_songs();
                return std::iter::once("< Quay lại".into())
                    .chain(std::iter::once("+ Thêm bài hát (MP3 + Lyric)".into()))
                    .chain(indices.into_iter().map(|idx| self.songs[idx].title.clone()))
                    .collect();
            }
            Menu::Effects => {
                let indices = self.filtered_effects();
                return std::iter::once("< Quay lại".into())
                    .chain(indices.into_iter().map(|idx| EFFECTS[idx].1.into()))
                    .collect();
            }
            Menu::Borders => return vec![
                "< Quay lại".into(),
                format!("Kiểu: {}", THEME_EDGES[self.edge_style()].1),
                format!("Tốc độ: {:.2}×", self.edge_speed()),
                format!("Đậm / nhạt: {:+.0}%", self.edge_tone() * 100.),
            ],
            Menu::Snow => SNOW_EFFECTS,
        };
        std::iter::once("< Quay lại".into())
            .chain(tab.iter().map(|s| s.1.into()))
            .collect()
    }
    pub fn music_dir(&self) -> PathBuf {
        self.root.join("music")
    }
    pub fn finish_import(&mut self, result: std::io::Result<Option<PathBuf>>) {
        match result {
            Ok(Some(path)) => {
                let previous = self.song().map(|s| s.path.clone());
                self.songs = scan(&self.music_dir());
                self.idx = self
                    .songs
                    .iter()
                    .position(|s| Some(&s.path) == previous.as_ref())
                    .unwrap_or(0);
                self.history.clear();
                self.queue.clear();
                self.song_query.clear();
                self.song_filter = SongFilter::All;
                if let Some(i) = self.songs.iter().position(|s| s.path == path) {
                    self.load(i);
                    self.menu = Menu::Closed;
                    self.notice(format!("Đã thêm & phát: {}", self.songs[i].title));
                }
            }
            Err(e) => self.notice(e.to_string()),
            _ => {}
        }
    }
    pub fn finish_import_kaggle(&mut self, result: std::io::Result<Option<String>>) {
        match result {
            Ok(Some(key)) => {
                self.history.clear();
                self.queue.clear();
                self.song_query.clear();
                self.song_filter = SongFilter::All;
                if let Some(i) = self.songs.iter().position(|s| s.key == key) {
                    self.idx = i;
                    self.notice(format!(
                        "Đã tải lên Kaggle: {} (chờ vài giây để phát)",
                        self.songs[i].title
                    ));
                } else {
                    self.notice("Đã tải bài lên Kaggle Dataset!".into());
                }
            }
            Err(e) => self.notice(e.to_string()),
            _ => {}
        }
    }
    pub fn poll_job(&mut self) {
        let finished = if let Some(ref job_arc) = self.job {
            let mut g = job_arc.lock().unwrap();
            if g.done {
                Some((g.error.take(), g.result.take(), g.title.clone()))
            } else {
                None
            }
        } else {
            None
        };
        let Some((err, res, _title)) = finished else {
            return;
        };
        self.job = None;
        if let Some(e) = err {
            self.notice(format!("Lỗi: {e}"));
            return;
        }
        match res {
            Some(JobResult::Loaded { idx, local_path }) => {
                if idx < self.songs.len() {
                    let cache = crate::kaggle::cache_dir();
                    self.finish_load_path(idx, local_path, cache);
                }
            }
            Some(JobResult::Added { key, local_path, remote }) => {
                if let Some(path) = local_path {
                    self.finish_import(Ok(Some(path)));
                } else {
                    if let Some(songs) = remote { self.songs = songs; }
                    self.finish_import_kaggle(Ok(Some(key)));
                }
                self.sfx(Sfx::Select);
            }
            Some(JobResult::Edited {
                remote,
                key,
                old_key,
                local_path,
            }) => {
                let playing_key = self.song().map(|song| song.key.clone());
                let current = playing_key.as_ref() == Some(&old_key);
                if current {
                    self.audio.sink = None;
                    self.pos = 0.;
                    self.lines.clear();
                    self.score = Score::default();
                    self.reset_visuals();
                }
                if local_path.is_some() {
                    self.songs = scan(&self.music_dir());
                } else if let Some(songs) = remote {
                    self.songs = songs;
                }
                if !current {
                    self.idx = self.songs.iter().position(|s| Some(&s.key) == playing_key.as_ref()).unwrap_or(0);
                }
                if let Some(i) = self.songs.iter().position(|s| s.key == key) {
                    if current { self.idx = i; }
                    if current && local_path.is_some() {
                        self.lines = lyrics(&self.songs[i].path, &self.music_dir());
                        self.score = Score::from_lyrics(&self.lines);
                    }
                    self.notice(format!("Đã cập nhật bài: {}", self.songs[i].title));
                } else {
                    self.notice("Đã cập nhật bài hát!".into());
                }
                self.sfx(Sfx::Select);
            }
            Some(JobResult::Deleted { key, remote }) => {
                if self.songs.get(self.idx).is_some_and(|s| s.key == key) {
                    self.audio.sink = None;
                    self.pos = 0.;
                    self.lines.clear();
                    self.score = Score::default();
                    self.reset_visuals();
                }
                let deleted_title = self
                    .songs
                    .iter()
                    .find(|s| s.key == key)
                    .map(|s| s.title.clone())
                    .unwrap_or_else(|| key.clone());
                self.liked.remove(&key);
                self.save_likes();
                self.queue.clear();
                self.history.clear();
                if let Some(songs) = remote {
                    self.songs = songs;
                } else {
                    self.songs = scan(&self.music_dir());
                }
                if self.idx >= self.songs.len() {
                    self.idx = self.songs.len().saturating_sub(1);
                }
                let max_len = self.items().len();
                if self.cursor >= max_len {
                    self.cursor = max_len.saturating_sub(1);
                }
                self.notice(format!("Đã xóa bài: {deleted_title}"));
                self.sfx(Sfx::Back);
            }
            None => {}
        }
    }
    pub fn start_add_job(&mut self, audio: PathBuf, words: Option<PathBuf>) {
        if self.job.is_some() {
            return;
        }
        let status = Arc::new(Mutex::new(JobStatus {
            cancel_requested: false,
            title: "ĐANG THÊM BÀI HÁT".into(),
            step: "Đang khởi tạo...".into(),
            pct: 0.05,
            done: false,
            error: None,
            result: None,
        }));
        self.job = Some(status.clone());
        let kaggle_cfg = self.kaggle.clone().filter(|k| k.enabled);
        let music_dir = self.music_dir();
        std::thread::spawn(move || {
            let mut report = |pct: f32, step: &str| {
                let mut g = status.lock().unwrap();
                g.pct = pct;
                g.step = step.to_owned();
                g.cancel_requested
            };
            if let Some(kcfg) = kaggle_cfg {
                match crate::kaggle::upload_song_progress(&kcfg, audio, words, &mut report) {
                    Ok(Some((key, songs))) => {
                        let mut g = status.lock().unwrap();
                        g.pct = 1.0;
                        g.step = "Hoàn tất!".into();
                        g.result = Some(JobResult::Added {
                            remote: Some(songs),
                            key,
                            local_path: None,
                        });
                        g.done = true;
                    }
                    Ok(None) => {
                        let mut g = status.lock().unwrap();
                        g.done = true;
                    }
                    Err(e) => {
                        let mut g = status.lock().unwrap();
                        g.error = Some(e.to_string());
                        g.done = true;
                    }
                }
            } else {
                report(0.45, "Đang chép tệp nhạc & lời...");
                match import(&music_dir, audio, words) {
                    Ok(Some(dest)) => {
                        report(1.0, "Hoàn tất!");
                        let key = dest
                            .strip_prefix(&music_dir)
                            .unwrap_or(&dest)
                            .to_string_lossy()
                            .replace('\\', "/");
                        let mut g = status.lock().unwrap();
                        g.result = Some(JobResult::Added {
                            remote: None,
                            key,
                            local_path: Some(dest),
                        });
                        g.done = true;
                    }
                    Ok(None) => {
                        let mut g = status.lock().unwrap();
                        g.done = true;
                    }
                    Err(e) => {
                        let mut g = status.lock().unwrap();
                        g.error = Some(e.to_string());
                        g.done = true;
                    }
                }
            }
        });
    }
    pub fn start_edit_job(
        &mut self,
        song_idx: usize,
        new_audio: Option<PathBuf>,
        new_lyric: Option<PathBuf>,
    ) {
        if self.job.is_some() {
            return;
        }
        let Some(song) = self.songs.get(song_idx) else {
            return;
        };
        let old_key = song.key.clone();
        let local_song_path = song.path.clone();
        let status = Arc::new(Mutex::new(JobStatus {
            cancel_requested: false,
            title: "ĐANG CẬP NHẬT BÀI HÁT".into(),
            step: "Đang chuẩn bị...".into(),
            pct: 0.05,
            done: false,
            error: None,
            result: None,
        }));
        self.job = Some(status.clone());
        let kaggle_cfg = self.kaggle.clone().filter(|k| k.enabled);
        let music_dir = self.music_dir();
        std::thread::spawn(move || {
            let mut report = |pct: f32, step: &str| {
                let mut g = status.lock().unwrap();
                g.pct = pct;
                g.step = step.to_owned();
                g.cancel_requested
            };
            if let Some(kcfg) = kaggle_cfg {
                match crate::kaggle::edit_song_progress(
                    &kcfg,
                    &old_key,
                    new_audio,
                    new_lyric,
                    &mut report,
                ) {
                    Ok((new_key, songs)) => {
                        let mut g = status.lock().unwrap();
                        g.pct = 1.0;
                        g.step = "Hoàn tất!".into();
                        g.result = Some(JobResult::Edited {
                            remote: Some(songs),
                            key: new_key,
                            old_key,
                            local_path: None,
                        });
                        g.done = true;
                    }
                    Err(e) => {
                        let mut g = status.lock().unwrap();
                        g.error = Some(e.to_string());
                        g.done = true;
                    }
                }
            } else {
                let res = (|| -> std::io::Result<PathBuf> {
                    let mut final_path = local_song_path.clone();
                    if let Some(ref a) = new_audio {
                        report(0.45, "Đang thay tệp nhạc...");
                        final_path = replace_audio(&local_song_path, a)?;
                    }
                    if let Some(ref l) = new_lyric {
                        report(0.70, "Đang cập nhật tệp lời...");
                        let _ = replace_lyric(&final_path, l)?;
                    }
                    Ok(final_path)
                })();
                match res {
                    Ok(final_path) => {
                        report(1.0, "Hoàn tất!");
                        let new_key = final_path
                            .strip_prefix(&music_dir)
                            .unwrap_or(&final_path)
                            .to_string_lossy()
                            .replace('\\', "/");
                        let mut g = status.lock().unwrap();
                        g.result = Some(JobResult::Edited {
                            remote: None,
                            key: new_key,
                            old_key,
                            local_path: Some(final_path),
                        });
                        g.done = true;
                    }
                    Err(e) => {
                        let mut g = status.lock().unwrap();
                        g.error = Some(e.to_string());
                        g.done = true;
                    }
                }
            }
        });
    }
    pub fn start_delete_job(&mut self, song_idx: usize) {
        if self.job.is_some() {
            return;
        }
        let Some(song) = self.songs.get(song_idx) else {
            return;
        };
        let key = song.key.clone();
        let local_song_path = song.path.clone();
        let status = Arc::new(Mutex::new(JobStatus {
            cancel_requested: false,
            title: "ĐANG XÓA BÀI HÁT".into(),
            step: "Đang chuẩn bị xóa...".into(),
            pct: 0.05,
            done: false,
            error: None,
            result: None,
        }));
        self.job = Some(status.clone());
        let kaggle_cfg = self.kaggle.clone().filter(|k| k.enabled);
        let music_dir = self.music_dir();
        std::thread::spawn(move || {
            let mut report = |pct: f32, step: &str| {
                let mut g = status.lock().unwrap();
                g.pct = pct;
                g.step = step.to_owned();
                g.cancel_requested
            };
            if let Some(kcfg) = kaggle_cfg {
                match crate::kaggle::delete_song_progress(&kcfg, &key, &mut report) {
                    Ok(songs) => {
                        let mut g = status.lock().unwrap();
                        g.pct = 1.0;
                        g.step = "Đã xóa!".into();
                        g.result = Some(JobResult::Deleted { key, remote: Some(songs) });
                        g.done = true;
                    }
                    Err(e) => {
                        let mut g = status.lock().unwrap();
                        g.error = Some(e.to_string());
                        g.done = true;
                    }
                }
            } else {
                report(0.50, "Đang xóa tệp nhạc & lời...");
                match delete_song_files(&music_dir, &local_song_path) {
                    Ok(()) => {
                        report(1.0, "Đã xóa!");
                        let mut g = status.lock().unwrap();
                        g.result = Some(JobResult::Deleted { key, remote: None });
                        g.done = true;
                    }
                    Err(e) => {
                        let mut g = status.lock().unwrap();
                        g.error = Some(e.to_string());
                        g.done = true;
                    }
                }
            }
        });
    }
    pub fn highlighted_song(&self) -> Option<usize> {
        if self.menu == Menu::Songs && self.cursor >= 2 {
            self.filtered_songs().get(self.cursor - 2).copied()
        } else {
            None
        }
    }
    fn toggle_like_at(&mut self, song_idx: usize) {
        let Some(s) = self.songs.get(song_idx) else {
            return;
        };
        let key = s.key.clone();
        let title = s.title.clone();
        let base = s.path.file_name().unwrap().to_string_lossy().into_owned();
        let was_liked = self.is_song_liked(song_idx);
        if was_liked {
            self.liked.remove(&key);
            self.liked.remove(&base);
            self.notice(format!("Đã bỏ thích: {title}"));
        } else {
            self.liked.insert(key);
            self.notice(format!("♥ Đã thích: {title}"));
        }
        self.save_likes();
        let max_len = self.items().len();
        if self.cursor >= max_len {
            self.cursor = max_len.saturating_sub(1);
        }
    }
    fn toggle_queue_at(&mut self, song_idx: usize) {
        let Some(s) = self.songs.get(song_idx) else {
            return;
        };
        let title = s.title.clone();
        if let Some(pos) = self.queue_pos(song_idx) {
            self.queue.remove(pos);
            self.notice(format!("Đã xóa khỏi hàng đợi: {title}"));
        } else {
            self.queue.push(song_idx);
            self.notice(format!("Hàng đợi #{}: {title}", self.queue.len()));
        }
        let max_len = self.items().len();
        if self.cursor >= max_len {
            self.cursor = max_len.saturating_sub(1);
        }
    }
    fn select(&mut self) {
        let i = self.action_id(self.cursor);
        if self.menu == Menu::Home {
            self.home_cursor = self.cursor;
            if i >= FIRST_GROUP {
                let g = i - FIRST_GROUP;
                self.expanded[g] = !self.expanded[g];
                self.sfx(Sfx::Select);
                return;
            }
        }
        if self.menu != Menu::Home && i == 0 {
            self.sfx(Sfx::Back);
            self.menu = Menu::Home;
            self.cursor = self.home_cursor;
            self.scroll = 0;
            return;
        }
        let (k, v) = match self.menu {
            Menu::Home => {
                match i {
                    8 => {
                        self.sfx(Sfx::Select);
                        self.menu = Menu::Themes;
                        self.cursor = self.theme_index() + 1;
                        self.scroll = 0;
                        return;
                    }
                    11 => {
                        self.sfx(Sfx::Select);
                        let next_on = !self.staff_on();
                        self.cfg["staff_on"] = json!(next_on);
                        self.notice(format!("Khuôn nhạc giả lập: {}", self.staff_label()));
                    }
                    12 => {
                        self.sfx(Sfx::Select);
                        let next_rows = (self.staff_rows() % 4) + 1;
                        self.cfg["staff_on"] = json!(true);
                        self.cfg["staff_rows"] = json!(next_rows);

                        self.notice(format!(
                            "Đã áp dụng: {next_rows} khung nhạc · {}",
                            self.staff_size_label()
                        ));
                    }
                    13 => {
                        self.sfx(Sfx::Select);
                        let next_size = (self.staff_size() + 1) % 3;
                        self.cfg["staff_on"] = json!(true);
                        self.cfg["staff_size"] = json!(next_size);

                        self.notice(format!(
                            "Đã áp dụng cỡ khung: {} ({} khung)",
                            self.staff_size_label(),
                            self.staff_rows()
                        ));
                    }
                    14 => {
                        self.sfx(Sfx::Select);
                        let next_note = (self.note_size() + 1) % 4;
                        self.cfg["staff_on"] = json!(true);
                        self.cfg["note_size"] = json!(next_note);
                        self.notice(format!(
                            "Đã áp dụng cỡ icon nốt: {}",
                            self.note_size_label()
                        ));
                    }
                    15 => {
                        let next_state = !self.menu_sfx();
                        self.cfg["menu_sfx"] = json!(next_state);
                        if next_state {
                            self.sfx(Sfx::Select);
                        }
                    }
                    16 => {
                        self.sfx(Sfx::Select);
                        let next_idx = (self.window_size_idx() + 1) % WINDOW_SIZES.len();
                        self.cfg["window_size"] = json!(next_idx);
                        self.request_window_size();
                    }
                    17 => {
                        self.sfx(Sfx::Select);
                        self.show_help = true;
                        return;
                    }
                    18 => {
                        self.sfx(Sfx::Select);
                        let next_idx = (self.lyric_color_idx() + 1) % LYRIC_COLORS.len();
                        let (id, name) = LYRIC_COLORS[next_idx];
                        self.cfg["lyric_color"] = json!(id);
                        self.notice(format!("Màu chữ Lyric: {name}"));
                    }
                    19 | 20 | 23..=25 => { self.step_home_option(1); return; }
                    21 => {
                        self.sfx(Sfx::Select);
                        self.menu = Menu::Closed;
                        if self.audio.sink.is_none() {
                            self.action(Action::Play);
                        }
                        return;
                    }
                    0 | 2..=4 => {
                        self.sfx(Sfx::Select);
                        self.scroll = 0;
                        self.menu = match i {
                            0 => Menu::Songs,
                            2 => Menu::Effects,
                            3 => Menu::Borders,
                            _ => Menu::Snow,
                        };
                        self.cursor = match i {
                            0 => self
                                .filtered_songs()
                                .iter()
                                .position(|&idx| idx == self.idx)
                                .map_or(
                                    if self.filtered_songs().is_empty() {
                                        0
                                    } else {
                                        2
                                    },
                                    |p| p + 2,
                                ),
                            2 => self
                                .filtered_effects()
                                .iter()
                                .position(|&idx| idx == self.fx())
                                .map_or(1, |p| p + 1),
                            3 => 1,
                            _ => lookup(SNOW_EFFECTS, &self.cfg["snow_id"]) + 1,
                        };
                        return;
                    }
                    1 => {
                        self.sfx(Sfx::Select);
                        self.import_requested = true;
                        return;
                    }
                    5 | 7 | 9 => {
                        self.sfx(Sfx::Select);
                        let k = match i {
                            5 => "wave_enabled",
                            7 => "music_show_rest",
                            _ => "auto_mix",
                        };
                        self.cfg[k] = json!(!self.on(k))
                    }
                    10 => {
                        self.sfx(Sfx::Select);
                        let next_state = !self.show_next_line();
                        self.extended = false;
                        self.cfg["next_line"] = json!(next_state);
                    }
                    6 => {
                        self.sfx(Sfx::Select);
                        let restore = self.plain();
                        for (k, off, default) in [
                            ("border_id", json!("border_off"), json!("border_neon_4")),
                            ("snow_id", json!("snow_off"), json!("snow_classic")),
                            ("wave_enabled", json!(false), json!(true)),
                        ] {
                            let last = format!("last_{k}");
                            if restore {
                                self.cfg[k] = if self.cfg[&last].is_null() {
                                    default
                                } else {
                                    self.cfg[&last].clone()
                                }
                            } else {
                                self.cfg[&last] = self.cfg[k].clone();
                                self.cfg[k] = off
                            }
                        }
                    }
                    _ => {
                        self.quit = true;
                        return;
                    }
                }
                self.save();
                return;
            }
            Menu::Songs => {
                if i == 1 {
                    self.sfx(Sfx::Select);
                    self.import_requested = true;
                    return;
                }
                let list = self.filtered_songs();
                let Some(&song_idx) = list.get(i - 2) else {
                    return;
                };
                self.sfx(Sfx::Select);
                if self.song_filter == SongFilter::Queue {
                    if let Some(pos) = self.queue_pos(song_idx) {
                        self.queue.remove(pos);
                    }
                }
                self.load(song_idx);
                if self.playing() {
                    self.notice(format!("Phát: {}", self.songs[self.idx].title))
                }
                self.menu = Menu::Closed;
                return;
            }
            Menu::Themes => {
                self.sfx(Sfx::Select);
                self.apply_theme(i - 1);
                self.menu = if self.audio.sink.is_some() {
                    Menu::Closed
                } else {
                    Menu::Home
                };
                self.cursor = self.home_cursor;
                self.scroll = 0;
                self.save();
                return;
            }
            Menu::Effects => {
                let list = self.filtered_effects();
                let Some(&fx_idx) = list.get(i - 1) else {
                    return;
                };
                self.sfx(Sfx::Select);
                ("effect_id", EFFECTS[fx_idx].0)
            }
            Menu::Borders => {
                self.adjust_edge(1);
                return;
            }
            Menu::Snow => {
                self.sfx(Sfx::Select);
                ("snow_id", SNOW_EFFECTS[i - 1].0)
            }
            _ => return,
        };
        self.cfg[k] = json!(v);
        self.menu = if self.audio.sink.is_some() {
            Menu::Closed
        } else {
            Menu::Home
        };
        self.scroll = 0;
        self.cursor = self.home_cursor;
        self.save()
    }
    pub fn action(&mut self, a: Action) {
        use Action::*;
        if self.job.is_some() {
            return;
        }
        match self.song_modal {
            SongModal::EditChoice { song_idx, cursor } => {
                match a {
                    Back => {
                        self.sfx(Sfx::Back);
                        self.song_modal = SongModal::None;
                    }
                    Up | Down => {
                        let next = (cursor + if matches!(a, Up) { 2 } else { 1 }) % 3;
                        self.song_modal = SongModal::EditChoice {
                            song_idx,
                            cursor: next,
                        };
                        self.sfx(Sfx::Move);
                    }
                    Ok => {
                        self.song_modal = SongModal::None;
                        match cursor {
                            0 => {
                                self.sfx(Sfx::Select);
                                self.pending_op = Some(PendingOp::EditAudio(song_idx));
                            }
                            1 => {
                                self.sfx(Sfx::Select);
                                self.pending_op = Some(PendingOp::EditLyric(song_idx));
                            }
                            _ => self.sfx(Sfx::Back),
                        }
                    }
                    _ => {}
                }
                return;
            }
            SongModal::DeleteConfirm { song_idx } => {
                match a {
                    Back => {
                        self.sfx(Sfx::Back);
                        self.song_modal = SongModal::None;
                    }
                    Ok => {
                        self.song_modal = SongModal::None;
                        self.start_delete_job(song_idx);
                    }
                    _ => {}
                }
                return;
            }
            SongModal::None => {}
        }
        if self.show_help {
            if matches!(a, Back | Ok | Help | Quit) {
                if matches!(a, Quit) {
                    self.quit = true;
                } else {
                    self.sfx(Sfx::Back);
                    self.show_help = false;
                }
            }
            return;
        }
        let menu = self.menu != Menu::Closed;
        if self.menu == Menu::Home {
            self.home_cursor = self.cursor;
        }
        match a {
            Quit => self.quit = true,
            Help => {
                self.show_help = !self.show_help;
                self.sfx(if self.show_help {
                    Sfx::Select
                } else {
                    Sfx::Back
                });
            }
            Reactive => {
                let enabled = !self.reactive();
                self.cfg["reactive"] = json!(enabled);
                self.reset_visuals();
                self.notice(format!("Hiệu ứng theo nhạc: {}", flag(enabled)));
                self.save()
            }
            AutoMix => {
                let enabled = !self.auto_mix();
                self.cfg["auto_mix"] = json!(enabled);
                if enabled {
                    self.remix_effects();
                }
                self.notice(format!("Tự đổi hiệu ứng: {}", flag(enabled)));
                self.save()
            }
            NextLine => {
                let enabled = !self.show_next_line();
                self.extended = false;
                self.cfg["next_line"] = json!(enabled);
                self.notice(format!("Hiện câu sắp hát: {}", flag(enabled)));
                self.save()
            }
            Staff => {
                self.cfg["staff_on"] = json!(!self.staff_on());
                if !self.staff_on() {
                    self.cfg["studio_lyrics"] = json!(false);
                }
                self.sfx(Sfx::Select);
                self.notice(format!("Khuôn nhạc: {}", self.staff_label()));
                self.save()
            }
            CycleStaffRows => {
                let next_rows = (self.staff_rows() % 4) + 1;
                self.cfg["staff_on"] = json!(true);
                self.cfg["staff_rows"] = json!(next_rows);

                self.sfx(Sfx::Select);
                self.notice(format!(
                    "Số khung nhạc: {next_rows} khung · {}",
                    self.staff_size_label()
                ));
                self.save()
            }
            CycleStaffSize => {
                let next_size = (self.staff_size() + 1) % 3;
                self.cfg["staff_on"] = json!(true);
                self.cfg["staff_size"] = json!(next_size);

                self.sfx(Sfx::Select);
                self.notice(format!(
                    "Cỡ khung nhạc: {} ({} khung)",
                    self.staff_size_label(),
                    self.staff_rows()
                ));
                self.save()
            }
            CycleNoteSize => {
                let next_note = (self.note_size() + 1) % 4;
                self.cfg["staff_on"] = json!(true);
                self.cfg["note_size"] = json!(next_note);
                self.sfx(Sfx::Select);
                self.notice(format!("Cỡ icon nốt nhạc: {}", self.note_size_label()));
                self.save()
            }
            CycleWindowSize => {
                let next_idx = (self.window_size_idx() + 1) % WINDOW_SIZES.len();
                self.cfg["window_size"] = json!(next_idx);
                self.request_window_size();
                self.sfx(Sfx::Select);
                self.save()
            }
            LyricsOnly => {
                self.lyrics_only = !self.lyrics_only;
                if self.lyrics_only {
                    self.menu = Menu::Closed;
                }
                self.notice(format!("Chế độ chỉ lời: {}", flag(self.lyrics_only)));
            }
            Preset(slot) => {
                self.sfx(Sfx::Select);
                self.apply_preset(slot);
            }
            SavePreset(slot) => {
                self.sfx(Sfx::Select);
                self.save_preset(slot);
            }
            FilterTab if self.menu == Menu::Songs => {
                self.sfx(Sfx::Move);
                self.song_filter = match self.song_filter {
                    SongFilter::All => SongFilter::Liked,
                    SongFilter::Liked => SongFilter::Queue,
                    SongFilter::Queue => SongFilter::All,
                };
                self.scroll = 0;
                self.cursor = if self.filtered_songs().is_empty() {
                    0
                } else {
                    2
                };
            }
            FilterTab if self.menu == Menu::Effects => {
                self.sfx(Sfx::Move);
                self.fx_cat = (self.fx_cat + 1) % EFFECT_CATS.len();
                self.scroll = 0;
                self.cursor = 1;
            }
            SearchInput(c) if self.menu == Menu::Songs => {
                if self.song_query.chars().count() < 128 {
                    self.song_query.push(c);
                    self.scroll = 0;
                    self.cursor = if self.filtered_songs().is_empty() {
                        0
                    } else {
                        2
                    };
                    self.sfx(Sfx::Move);
                }
            }
            SearchBackspace if self.menu == Menu::Songs => {
                if self.song_query.pop().is_some() {
                    self.scroll = 0;
                    self.cursor = if self.filtered_songs().is_empty() {
                        0
                    } else {
                        2
                    };
                    self.sfx(Sfx::Back);
                }
            }
            ToggleSongLike(target) => {
                if let Some(idx) = target.or_else(|| self.highlighted_song()) {
                    if self.menu != Menu::Closed {
                        self.sfx(Sfx::Select);
                    }
                    self.toggle_like_at(idx);
                } else if !self.songs.is_empty() {
                    self.toggle_like_at(self.idx);
                }
            }
            ToggleQueue(target) => {
                if let Some(idx) = target.or_else(|| self.highlighted_song()) {
                    if self.menu != Menu::Closed {
                        self.sfx(Sfx::Select);
                    }
                    self.toggle_queue_at(idx);
                } else if !self.songs.is_empty() {
                    self.toggle_queue_at(self.idx);
                }
            }
            OpenEditSong(target) => {
                if let Some(idx) = target.or_else(|| self.highlighted_song()) {
                    self.sfx(Sfx::Select);
                    self.song_modal = SongModal::EditChoice {
                        song_idx: idx,
                        cursor: 0,
                    };
                }
            }
            OpenDeleteSong(target) => {
                if let Some(idx) = target.or_else(|| self.highlighted_song()) {
                    self.sfx(Sfx::Select);
                    self.song_modal = SongModal::DeleteConfirm { song_idx: idx };
                }
            }
            Volume(v) => {
                let v = (v.clamp(0., 1.) * 100.).round() / 100.;
                self.cfg["volume"] = json!(v);
                if let Some(s) = &self.audio.sink {
                    s.set_volume(v);
                }
                self.notice(format!("Âm lượng {:.0}%", v * 100.));
                self.save();
            }
            Left if self.menu == Menu::Effects => {
                self.sfx(Sfx::Move);
                self.fx_cat = (self.fx_cat + EFFECT_CATS.len() - 1) % EFFECT_CATS.len();
                self.scroll = 0;
                self.cursor = 1;
            }
            Right if self.menu == Menu::Effects => {
                self.sfx(Sfx::Move);
                self.fx_cat = (self.fx_cat + 1) % EFFECT_CATS.len();
                self.scroll = 0;
                self.cursor = 1;
            }
            Left | Right if self.menu == Menu::Borders && self.cursor > 0 => {
                self.adjust_edge(if matches!(a, Left) { -1 } else { 1 });
            }
            Left if self.menu == Menu::Home => {
                if !self.step_home_option(-1) {
                    let n = self.items().len();
                    let next = (self.cursor + n - 5) % n;
                    if next != self.cursor {
                        self.cursor = next;
                        self.sfx(Sfx::Move);
                    }
                }
            }
            Right if self.menu == Menu::Home => {
                if !self.step_home_option(1) {
                    let n = self.items().len();
                    if n > 0 {
                        let next = (self.cursor + 5) % n;
                        if next != self.cursor {
                            self.cursor = next;
                            self.sfx(Sfx::Move);
                        }
                    }
                }
            }
            Right if menu => {
                let n = self.items().len();
                if n > 0 {
                    let next = (self.cursor + 5) % n;
                    if next != self.cursor {
                        self.cursor = next;
                        self.sfx(Sfx::Move);
                    }
                }
            }
            Back if self.menu == Menu::Songs && !self.song_query.is_empty() => {
                self.sfx(Sfx::Back);
                self.song_query.clear();
                self.scroll = 0;
                self.cursor = if self.filtered_songs().is_empty() {
                    0
                } else {
                    2
                };
            }
            Back if self.menu == Menu::Home && self.audio.sink.is_none() => self.quit = true,
            Back | Left if menu => {
                self.sfx(Sfx::Back);
                self.menu = if self.menu == Menu::Home {
                    Menu::Closed
                } else {
                    Menu::Home
                };
                self.scroll = 0;
                self.cursor = self.home_cursor
            }
            Back | Ok if !menu => {
                self.sfx(Sfx::Select);
                self.menu = Menu::Home;
                self.scroll = 0;
                self.cursor = self.home_cursor
            }
            Ok if menu => self.select(),
            Up | Down if menu => {
                let n = self.items().len();
                if n > 0 {
                    let next = (self.cursor + if matches!(a, Up) { n - 1 } else { 1 }) % n;
                    if next != self.cursor {
                        self.cursor = next;
                        self.sfx(Sfx::Move);
                    }
                }
            }
            Up | Down => {
                let v =
                    (self.num("volume") + if matches!(a, Up) { 0.05 } else { -0.05 }).clamp(0., 1.);
                self.action(Volume(v));
            }
            Play => {
                self.menu = Menu::Closed;
                if let Some(s) = &self.audio.sink {
                    if s.is_paused() {
                        s.play()
                    } else {
                        s.pause()
                    }
                } else {
                    self.load(self.idx)
                }
            }
            Next => self.next(false),
            Prev if !self.songs.is_empty() => {
                let i = self
                    .history
                    .pop()
                    .unwrap_or((self.idx + self.songs.len() - 1) % self.songs.len());
                if self.auto_mix() {
                    self.remix_effects();
                }
                self.load(i)
            }
            Left | Right => self.action(Seek(self.pos + if matches!(a, Left) { -5. } else { 5. })),
            Seek(t) => {
                if self.audio.sink.is_none() {
                    self.load(self.idx)
                }
                if let Some(s) = &self.audio.sink {
                    let end = self.song().map_or(0., |s| s.length);
                    let pos = t.clamp(0., if end > 0. { end } else { 86400. });
                    if s.try_seek(Duration::from_secs_f32(pos)).is_ok() {
                        self.reset_visuals();
                    } else {
                        self.notice("Định dạng này không hỗ trợ tua".into())
                    }
                }
            }
            Shuffle => {
                self.history.clear();
                self.cfg["shuffle"] = json!(!self.on("shuffle"));
                self.notice(format!(
                    "Trộn bài: {}",
                    if self.on("shuffle") { "BẬT" } else { "TẮT" }
                ));
                self.save()
            }
            Repeat => {
                self.cfg["repeat"] = json!((self.num("repeat") as u32 + 1) % 3);
                self.notice(
                    ["Tắt lặp lại", "Lặp lại tất cả", "Lặp lại một bài"]
                        [self.num("repeat") as usize]
                        .into(),
                );
                self.save()
            }
            Offset(v) => {
                let Some(song) = self.song() else { return };
                let key = song.key.clone();
                let ms = ((self.offset() + v) * 1000.).round() as i64;
                self.offsets[&key] = json!(ms);
                if write_file(
                    self.root.join("lyric-offsets.json"),
                    &serde_json::to_string_pretty(&self.offsets).unwrap(),
                )
                .is_err()
                {
                    self.notice("Không lưu được độ lệch lời".into())
                } else {
                    self.notice(format!("Độ lệch lời bài này {ms:+} ms"))
                }
            }
            Like => {
                if !self.songs.is_empty() {
                    self.toggle_like_at(self.idx);
                }
            }
            Copy => {
                if let Some(s) = self.song() {
                    let ok = arboard::Clipboard::new()
                        .and_then(|mut c| c.set_text(s.label.clone()))
                        .is_ok();
                    self.notice(
                        if ok {
                            "Đã chép tên bài"
                        } else {
                            "Không thể sao chép"
                        }
                        .into(),
                    )
                }
            }
            _ => {}
        }
    }
    fn step_home_option(&mut self, dir: i32) -> bool {
        let id = self.action_id(self.cursor);
        match id {
            FIRST_GROUP.. => {
                self.expanded[id - FIRST_GROUP] = dir > 0;
                true
            }
            23..=25 => {
                let idx = id - 23;
                let value = self.strength(idx) + dir * 5;
                self.cfg[TONES[idx].0] = json!(if value > 100 { 0 } else if value < 0 { 100 } else { value });
                self.sfx(Sfx::Select);
                self.save();
                true
            }
            19 | 20 => {
                let (key, current) = if id == 19 {
                    ("bounce_height", self.bounce_height())
                } else {
                    ("studio_speed", self.particle_speed())
                };
                let steps = if id == 19 { (MAX_BOUNCE * 4.) as i32 + 1 } else { 9 };
                let next = ((current * 4.).round() as i32 + dir).rem_euclid(steps);
                self.cfg[key] = json!(next as f32 / 4.);
                self.sfx(Sfx::Select);
                self.save();
                true
            }
            5..=7 | 9..=11 | 15 => {
                self.select();
                true
            }
            12 => {
                self.sfx(Sfx::Select);
                let cur = self.staff_rows() as i32 - 1;
                let next_rows = ((cur + dir).rem_euclid(4) + 1) as usize;
                self.cfg["staff_on"] = json!(true);
                self.cfg["staff_rows"] = json!(next_rows);

                self.notice(format!(
                    "Đã áp dụng: {next_rows} khung nhạc · {}",
                    self.staff_size_label()
                ));
                self.save();
                true
            }
            13 => {
                self.sfx(Sfx::Select);
                let next_size = ((self.staff_size() as i32 + dir).rem_euclid(3)) as u8;
                self.cfg["staff_on"] = json!(true);
                self.cfg["staff_size"] = json!(next_size);

                self.notice(format!(
                    "Đã áp dụng cỡ khung: {} ({} khung)",
                    self.staff_size_label(),
                    self.staff_rows()
                ));
                self.save();
                true
            }
            14 => {
                self.sfx(Sfx::Select);
                let next_note = ((self.note_size() as i32 + dir).rem_euclid(4)) as u8;
                self.cfg["staff_on"] = json!(true);
                self.cfg["note_size"] = json!(next_note);
                self.notice(format!(
                    "Đã áp dụng cỡ icon nốt: {}",
                    self.note_size_label()
                ));
                self.save();
                true
            }
            16 => {
                self.sfx(Sfx::Select);
                let len = WINDOW_SIZES.len() as i32;
                let next_idx = ((self.window_size_idx() as i32 + dir).rem_euclid(len)) as usize;
                self.cfg["window_size"] = json!(next_idx);
                self.request_window_size();
                self.save();
                true
            }
            _ => false,
        }
    }
}
fn write_file(path: PathBuf, s: &str) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, s)?;
    fs::rename(tmp, path)
}

impl App {
    pub fn native_stage(&self) -> bool {
        self.menu == Menu::Closed
            && self.job.is_none()
            && !self.show_help
            && self.song_modal == SongModal::None
            && (self.staff_visible() || self.cfg["studio_lyrics"] != false)
    }
}
