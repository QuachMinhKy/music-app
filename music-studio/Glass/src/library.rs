use lofty::prelude::*;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};
use unicode_normalization::UnicodeNormalization;

pub const AUDIO: &[&str] = &["mp3", "flac", "ogg", "wav"];
pub fn ext(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}
pub fn clean(s: &str) -> String {
    s.trim()
        .nfc()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}
pub fn fold_vi(s: &str) -> String {
    s.nfd()
        .filter(|&c| !unicode_normalization::char::is_combining_mark(c))
        .flat_map(|c| match c {
            'đ' | 'Đ' => 'd'.to_lowercase(),
            _ => c.to_lowercase(),
        })
        .collect()
}
pub struct Song {
    pub path: PathBuf,
    pub key: String,
    pub label: String,
    pub title: String,
    pub subtitle: String,
    pub search_text: String,
    pub has_lyrics: bool,
    pub length: f32,
    pub remote_lyric_keys: Vec<String>,
}
pub fn scan(root: &Path) -> Vec<Song> {
    let mut songs = vec![];
    for e in walkdir::WalkDir::new(root)
        .sort_by_file_name()
        .into_iter()
        .flatten()
    {
        let path = e.into_path();
        if !AUDIO.contains(&ext(&path).as_str()) || !path.is_file() {
            continue;
        }
        let key = path
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let mut label = path.file_stem().unwrap().to_string_lossy().into_owned();
        let mut artist = String::new();
        let mut album = String::new();
        let mut length = 0.;
        if let Ok(f) = lofty::read_from_path(&path) {
            length = f.properties().duration().as_secs_f32();
            if let Some(tag) = f.primary_tag().or_else(|| f.first_tag()) {
                album = clean(&tag.album().unwrap_or_default());
                if let Some(t) = tag.title().filter(|x| !x.trim().is_empty()) {
                    label = t.into_owned()
                }
                if let Some(a) = tag.artist().filter(|x| !x.trim().is_empty()) {
                    artist = clean(&a);
                }
            }
        }
        let title = clean(&label);
        let subtitle = [artist.as_str(), album.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" • ");
        if !artist.is_empty() {
            label += &format!(" - {artist}")
        }
        let has_lyrics = ["lrc", "json"]
            .iter()
            .any(|ext| path.with_extension(ext).is_file());
        let search_text = fold_vi(&format!("{title} {subtitle} {key}"));
        songs.push(Song {
            title,
            subtitle,
            search_text,
            has_lyrics,
            path,
            key,
            label: clean(&label),
            length,
            remote_lyric_keys: vec![],
        });
    }
    songs
}
#[derive(Debug)]
struct Word {
    at: f32,
    end: Option<f32>,
    text: String,
}
#[derive(Debug)]
pub struct Line {
    pub at: f32,
    pub end: Option<f32>,
    pub text: String,
    words: Vec<Word>,
    sync: bool,
}
impl Line {
    pub fn display_end(&self) -> f32 {
        self.end.unwrap_or_else(|| {
            let last = self.words.last().unwrap();
            if self.sync {
                last.at + 0.8
            } else {
                self.at + (self.text.chars().count() as f32 / 10.).clamp(2., 6.)
            }
        })
    }
    fn new(at: f32, end: Option<f32>, words: Vec<Word>, sync: bool) -> Self {
        let text = words
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        Self {
            at,
            end,
            text,
            words,
            sync,
        }
    }
    pub fn word_times(&self, next: f32, sweep: bool) -> Vec<(usize, usize, f32)> {
        let mut result = vec![];
        let mut pos = 0;
        for (i, w) in self.words.iter().enumerate() {
            let end = w
                .end
                .filter(|v| *v > w.at)
                .or_else(|| self.words.get(i + 1).map(|w| w.at))
                .unwrap_or_else(|| {
                    if self.sync {
                        next.min(w.at + 0.8)
                    } else {
                        w.at + (next - w.at) * 0.9
                    }
                });
            let mut dur = end - w.at;
            if !sweep || !self.sync {
                dur = dur.min(w.text.chars().count() as f32 / 22.)
            }
            let step = dur.max(0.04) / w.text.split(' ').count() as f32;
            for (j, part) in w.text.split(' ').enumerate() {
                let len = part.chars().count();
                if len > 0 {
                    result.push((pos, pos + len, w.at + j as f32 * step))
                }
                pos += len + 1
            }
        }
        result
    }
    pub fn fill(&self, t: f32, next: f32, sweep: bool) -> usize {
        self.progress(t, next, sweep).0
    }
    pub fn progress(&self, t: f32, next: f32, sweep: bool) -> (usize, bool) {
        let (p, b) = self.precise(t, next, sweep);
        (p.round_ties_even() as usize, b)
    }
    pub fn precise(&self, t: f32, next: f32, sweep: bool) -> (f32, bool) {
        let mut pos = 0;
        for (i, w) in self.words.iter().enumerate() {
            if t < w.at {
                break;
            }
            let n = w.text.chars().count();
            let end = w
                .end
                .filter(|v| *v > w.at)
                .or_else(|| self.words.get(i + 1).map(|w| w.at))
                .unwrap_or_else(|| {
                    if self.sync {
                        next.min(w.at + 0.8)
                    } else {
                        w.at + (next - w.at) * 0.9
                    }
                });
            let mut dur = end - w.at;
            if !sweep || !self.sync {
                dur = dur.min(n as f32 / 22.)
            }
            let f = ((t - w.at) / dur.max(0.04)).min(1.);

            if f < 1. {
                return (pos as f32 + n as f32 * f, true);
            }
            pos += n;
            if i + 1 < self.words.len() {
                pos += 1
            }
        }
        (pos as f32, false)
    }
}
fn time(s: &str) -> Option<f32> {
    let (m, s) = s.split_once(':')?;
    let seconds = s.parse::<f32>().ok()?;
    let minutes = m.parse::<u32>().ok()?;
    seconds
        .is_finite()
        .then_some(minutes as f32 * 60. + seconds)
}
fn lrc(src: &str) -> Vec<Line> {
    let mut lines = vec![];
    for raw in src.lines() {
        let mut rest = raw.trim();
        let mut tags = vec![];
        while let Some((stamp, body)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            if let Some(t) = time(stamp) {
                tags.push(t)
            }
            rest = body;
        }
        for at in tags {
            let mut words: Vec<Word> = vec![];
            for pair in rest.split('<').skip(1) {
                let Some((ts, w)) = pair.split_once('>') else {
                    continue;
                };
                let text = clean(w);
                if text.is_empty() {
                    if let (Some(t), Some(last)) = (time(ts), words.last_mut()) {
                        if t > last.at {
                            last.end = Some(t);
                        }
                    }
                    continue;
                }
                if let Some(t) = time(ts) {
                    words.push(Word {
                        at: t,
                        end: None,
                        text,
                    });
                }
            }
            let sync = !words.is_empty();
            if !sync {
                let text = clean(rest);
                if text.is_empty() {
                    continue;
                }
                words.push(Word {
                    at,
                    end: None,
                    text,
                })
            }
            let line_end = words.last().and_then(|w| w.end).filter(|&e| e > at);
            lines.push(Line::new(at, line_end, words, sync))
        }
    }
    lines
}
fn json(src: &str) -> Vec<Line> {
    let Ok(data) = serde_json::from_str::<Value>(src) else {
        return vec![];
    };
    let mut out = vec![];
    for (ms, rows) in [(true, &data["data"]["sentences"]), (false, &data["lines"])] {
        let offset = if ms {
            0.
        } else {
            data["offset_ms"].as_f64().unwrap_or_default() as f32 / 1000.
        };
        let stamp = |v: &Value| {
            v.as_f64()
                .or_else(|| v.as_str()?.parse().ok())
                .map(|v| v as f32 / if ms { 1000. } else { 1. } + offset)
        };
        for row in rows.as_array().into_iter().flatten() {
            let mut words = vec![];
            for w in row["words"].as_array().into_iter().flatten() {
                let text = clean(
                    w["word"]
                        .as_str()
                        .or(w["data"].as_str())
                        .unwrap_or_default(),
                );
                if !text.is_empty() {
                    words.push(Word {
                        at: stamp(&w[if ms { "startTime" } else { "start" }]).unwrap_or(offset),
                        end: stamp(&w[if ms { "endTime" } else { "end" }]),
                        text,
                    })
                }
            }
            let at = stamp(&row["start"])
                .or_else(|| words.first().map(|w| w.at))
                .unwrap_or(offset);
            let end = stamp(&row["end"]).or_else(|| {
                words
                    .last()
                    .map(|w| w.end.filter(|v| *v > w.at).unwrap_or(w.at + 0.8))
            });
            let sync = !words.is_empty();
            if !sync {
                let text = clean(row["text"].as_str().unwrap_or_default());
                if text.is_empty() {
                    continue;
                }
                words.push(Word { at, end, text })
            }
            out.push(Line::new(at, end, words, sync))
        }
        if !out.is_empty() {
            break;
        }
    }
    out
}
pub fn lyrics(path: &Path, root: &Path) -> Vec<Line> {
    let mut candidates = vec![path.with_extension("json"), path.with_extension("lrc")];
    if let Some(dir) = path.parent().filter(|p| *p != root) {
        let mut entries: Vec<_> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .collect();
        entries.sort();
        if entries
            .iter()
            .filter(|p| AUDIO.contains(&ext(p).as_str()))
            .count()
            == 1
        {
            for kind in ["json", "lrc"] {
                candidates.extend(entries.iter().filter(|p| ext(p) == kind).cloned())
            }
        }
    }
    for p in candidates {
        if let Ok(s) = fs::read_to_string(&p) {
            let src = s.trim_start_matches('\u{feff}');
            let mut lines = if ext(&p) == "json" {
                json(src)
            } else {
                lrc(src)
            };
            if !lines.is_empty() {
                lines.sort_by(|a, b| a.at.total_cmp(&b.at));
                return lines;
            }
        }
    }
    vec![]
}
pub fn import(
    root: &Path,
    audio: PathBuf,
    words: Option<PathBuf>,
) -> std::io::Result<Option<PathBuf>> {
    fs::create_dir_all(root)?;
    let name = audio.file_stem().unwrap().to_string_lossy();
    let mut dir = root.join(name.as_ref());
    for n in 2.. {
        match fs::create_dir(&dir) {
            Ok(()) => break,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                dir = root.join(format!("{name}-{n}"))
            }
            Err(e) => return Err(e),
        }
    }
    let dest = dir.join(audio.file_name().unwrap());
    fs::copy(&audio, &dest)?;
    let auto_words = words.or_else(|| {
        ["json", "lrc"]
            .into_iter()
            .map(|e| audio.with_extension(e))
            .find(|p| p.is_file())
    });
    if let Some(w) = auto_words.filter(|p| matches!(ext(p).as_str(), "json" | "lrc")) {
        fs::copy(&w, dest.with_extension(ext(&w)))?;
    }
    Ok(Some(dest))
}
// Finish the copy beside the destination before changing any library files.
fn install_replacement(source: &Path, dest: &Path) -> std::io::Result<()> {
    let mut input = fs::File::open(source)?;
    let temp = dest.with_extension(format!("tmp-{}", std::process::id()));
    let mut output = fs::File::create_new(&temp)?;
    let result = (|| {
        std::io::copy(&mut input, &mut output)?;
        output.sync_all()?;
        drop(output);
        drop(input);
        fs::rename(&temp, dest)
    })();
    if result.is_err() { let _ = fs::remove_file(&temp); }
    result
}
pub fn replace_audio(song_path: &Path, new_audio: &Path) -> std::io::Result<PathBuf> {
    if !new_audio.is_file() || !AUDIO.contains(&ext(new_audio).as_str()) {
        return Err(std::io::Error::other("Tệp nhạc không hợp lệ"));
    }
    let new_ext = ext(new_audio);
    let dest = song_path.with_extension(&new_ext);
    let change_ext = ext(song_path) != new_ext;
    if change_ext && dest.exists() {
        return Err(std::io::Error::other("Đã có bài khác cùng tên và định dạng"));
    }
    install_replacement(new_audio, &dest)?;
    if change_ext && song_path.is_file() {
        fs::remove_file(song_path)?;
    }
    Ok(dest)
}
pub fn replace_lyric(song_path: &Path, new_lyric: &Path) -> std::io::Result<PathBuf> {
    let new_ext = ext(new_lyric);
    if !new_lyric.is_file() || !matches!(new_ext.as_str(), "lrc" | "json") {
        return Err(std::io::Error::other("Tệp lời không hợp lệ"));
    }
    let dest = song_path.with_extension(&new_ext);
    install_replacement(new_lyric, &dest)?;
    let old = song_path.with_extension(if new_ext == "lrc" { "json" } else { "lrc" });
    if old.is_file() { fs::remove_file(old)?; }
    Ok(dest)
}
pub fn delete_song_files(root: &Path, song_path: &Path) -> std::io::Result<()> {
    let stem = song_path.file_stem().map(|s| s.to_os_string());
    if song_path.is_file() {
        let _ = fs::remove_file(song_path);
    }
    for e in ["lrc", "json"] {
        let lp = song_path.with_extension(e);
        if lp.is_file() {
            let _ = fs::remove_file(&lp);
        }
    }
    if let Some(parent) = song_path.parent().filter(|p| *p != root) {
        if let Some(ref _stem) = stem {
            let mut entries = fs::read_dir(parent)?
                .flatten()
                .map(|e| e.path())
                .collect::<Vec<_>>();
            let has_audio = entries
                .iter()
                .any(|p| p.is_file() && AUDIO.contains(&ext(p).as_str()));
            if !has_audio {
                let _ = fs::remove_dir_all(parent);
            } else {
                entries.clear();
            }
        }
    }
    Ok(())
}
#[derive(Clone, Debug)]
pub struct Note {
    pub at: f32,
    pub end: f32,
    pub step: u8,
    pub octave: i8,
    pub alter: i8,
    pub measure: u16,
    pub lyric: String,
}

#[derive(Clone, Debug, Default)]
pub struct Score {
    pub notes: Vec<Note>,
}

impl Note {
    pub fn staff_pos(&self) -> i32 {
        (self.octave as i32 - 4) * 7 + self.step as i32
    }
    pub fn from_midi(midi: u8, at: f32, end: f32) -> Self {
        let pc = (midi % 12) as usize;
        let (step, alter) = [
            (0, 0),
            (0, 1),
            (1, 0),
            (2, -1),
            (2, 0),
            (3, 0),
            (3, 1),
            (4, 0),
            (4, 1),
            (5, 0),
            (6, -1),
            (6, 0),
        ][pc];
        let raw_oct = (midi as i8 / 12) - 1;
        // Map comfortable vocal range into C4..E5 treble staff
        let octave = raw_oct.clamp(3, 5);
        Self {
            at,
            end,
            step,
            octave,
            alter,
            measure: ((at / 2.4) as u16) + 1,
            lyric: String::new(),
        }
    }
}

fn extract_lyric_words(lines: &[Line]) -> Vec<(f32, f32, String)> {
    let mut out = Vec::new();
    for (li, line) in lines.iter().enumerate() {
        let next_line_at = lines
            .get(li + 1)
            .map_or(line.display_end() + 1.0, |nl| nl.at.max(line.at + 0.2));
        let line_end = line.display_end().min(next_line_at).max(line.at + 0.2);
        if line.sync {
            for (wi, w) in line.words.iter().enumerate() {
                let parts: Vec<&str> = w.text.split_whitespace().collect();
                if parts.is_empty() {
                    continue;
                }
                let w_end = w
                    .end
                    .filter(|&e| e > w.at)
                    .or_else(|| line.words.get(wi + 1).map(|nw| nw.at))
                    .unwrap_or_else(|| line_end.max(w.at + 0.24))
                    .max(w.at + 0.08);
                let step = (w_end - w.at) / parts.len() as f32;
                for (pi, part) in parts.into_iter().enumerate() {
                    if !part.chars().any(|c| c.is_alphanumeric()) {
                        continue;
                    }
                    let a = w.at + pi as f32 * step;
                    let b = (a + step).max(a + 0.08);
                    out.push((a, b, part.to_owned()));
                }
            }
        } else {
            let parts: Vec<&str> = line
                .text
                .split_whitespace()
                .filter(|p| p.chars().any(|c| c.is_alphanumeric()))
                .collect();
            if parts.is_empty() {
                continue;
            }
            let span = (line_end - line.at)
                .clamp(0.22 * parts.len() as f32, 4.5)
                .min((next_line_at - line.at).max(0.16));
            let step = span / parts.len() as f32;
            for (pi, part) in parts.into_iter().enumerate() {
                let a = line.at + pi as f32 * step;
                let b = (a + step).max(a + 0.08);
                out.push((a, b, part.to_owned()));
            }
        }
    }
    out
}

impl Score {
    pub fn from_lyrics(lines: &[Line]) -> Self {
        let words = extract_lyric_words(lines);
        if words.is_empty() {
            return Self::default();
        }
        let mut notes = Vec::with_capacity(words.len());
        for (wi, (at, end, text)) in words.into_iter().enumerate() {
            let mut tone_pos = 5i32; // A4 default (thanh ngang)
            for ch in text.nfd() {
                match ch {
                    '\u{0301}' => {
                        tone_pos = 8; // sắc -> D5
                        break;
                    }
                    '\u{0303}' => {
                        tone_pos = 7; // ngã -> C5
                        break;
                    }
                    '\u{0309}' => {
                        tone_pos = 3; // hỏi -> F4
                        break;
                    }
                    '\u{0300}' => {
                        tone_pos = 2; // huyền -> E4
                        break;
                    }
                    '\u{0323}' => {
                        tone_pos = 1; // nặng -> D4
                        break;
                    }
                    _ => {}
                }
            }
            let wave = [0, 1, 0, -1][wi % 4];
            let pos = (tone_pos + wave).clamp(0, 9);
            let octave = 4 + (pos / 7) as i8;
            let step = (pos % 7) as u8;
            notes.push(Note {
                at,
                end: end.max(at + 0.14),
                step,
                octave,
                alter: 0,
                measure: ((at / 2.4) as u16) + 1,
                lyric: text,
            });
        }
        Self { notes }
    }
}

#[test]
fn formats() {
    let a = lrc("[00:01.50]<00:01.50>Xin <00:02.50>chào");
    assert_eq!(a[0].text, "Xin chào");
    assert_eq!(a[0].fill(2., 4., true), 2);
    assert_eq!(
        json(r#"{"offset_ms":200,"lines":[{"start":1,"text":"a"}]}"#)[0].at,
        1.2
    );
    let b = json(r#"{"data":{"sentences":[{"words":[{"startTime":2100,"data":"b"}]}]}}"#);
    assert_eq!(b[0].at, 2.1);

    let score = Score::from_lyrics(&a);
    assert_eq!(score.notes.len(), 2);
    assert_eq!(score.notes[0].lyric, "Xin");
    assert_eq!(score.notes[1].lyric, "chào");
    assert!((score.notes[0].at - 1.5).abs() < 0.01);
}
