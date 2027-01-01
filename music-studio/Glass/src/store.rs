//! Kaggle storage v2. The small private index holds legacy references plus
//! dedicated track datasets. A change never invokes a whole-library download.
use crate::{
    kaggle::{self, Config},
    library::{self, Song},
};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

type Report<'a> = dyn FnMut(f32, &str) -> bool + 'a;
fn error(msg: impl Into<String>) -> io::Error {
    io::Error::other(msg.into())
}
fn id() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        .to_string()
}
fn slug(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}
fn index(cfg: &Config) -> io::Result<&str> {
    let name = cfg.song_index.as_deref().unwrap_or_default();
    let owner = cfg
        .dataset
        .split_once('/')
        .ok_or_else(|| error("Thiếu tài khoản Kaggle"))?
        .0;
    if !cfg.private
        || !slug(owner)
        || !name.split_once('/').is_some_and(|(o, s)| {
            o == owner && slug(s) && s.starts_with("glass-") && !s.starts_with("glass-track-")
        })
        || name == cfg.dataset
    {
        return Err(error("Cấu hình danh mục Kaggle riêng tư không hợp lệ"));
    }
    Ok(name)
}
fn safe_key(key: &str) -> bool {
    key.split('/').all(|p| {
        !p.is_empty()
            && !p.starts_with('.')
            && !p.ends_with(['.', ' '])
            && !p.contains(['\\', ':', '\0'])
    })
}

pub fn parse(cfg: &Config, data: &Value) -> io::Result<Vec<Song>> {
    let owner = index(cfg)?.split_once('/').unwrap().0;
    if data["version"] != 2
        || data["legacy"] != cfg.dataset
        || data["revision"].as_str().is_none_or(str::is_empty)
    {
        return Err(error("Danh mục không khớp thư viện Kaggle"));
    }
    let rows = data["songs"]
        .as_array()
        .ok_or_else(|| error("Thiếu danh sách bài"))?;
    let mut songs = kaggle::parse_manifest(&data.to_string())?;
    if songs.len() != rows.len() {
        return Err(error("Thiếu mã bài hát"));
    }
    let mut keys = HashSet::new();
    let mut datasets = HashSet::new();
    for (s, row) in songs.iter_mut().zip(rows) {
        if !safe_key(&s.key)
            || !keys.insert(s.key.clone())
            || s.remote_lyric_keys.iter().any(|k| !safe_key(k))
        {
            return Err(error("Mã bài trùng hoặc đường dẫn không hợp lệ"));
        }
        if row.get("dataset").is_none() {
            if row.get("audio").is_some()
                || !library::AUDIO.contains(&library::ext(Path::new(&s.key)).as_str())
            {
                return Err(error("Dữ liệu bài cũ không hợp lệ"));
            }
            continue;
        }
        let dataset = row["dataset"].as_str().unwrap_or_default();
        let (user, track) = dataset
            .split_once('/')
            .ok_or_else(|| error("Thiếu dataset bài hát"))?;
        let rev = row["revision"].as_str().unwrap_or_default();
        let audio = row["audio"].as_str().unwrap_or_default();
        if user != owner
            || !track.starts_with("glass-track-")
            || !slug(track)
            || !slug(rev)
            || !datasets.insert(dataset)
            || dataset == cfg.dataset
            || !matches!(
                audio,
                "audio.mp3" | "audio.wav" | "audio.ogg" | "audio.flac"
            )
            || s.remote_lyric_keys.len() > 1
            || s.remote_lyric_keys
                .iter()
                .any(|k| !matches!(k.as_str(), "audio.lrc" | "audio.json"))
        {
            return Err(error("Dữ liệu bài độc lập không hợp lệ"));
        }
        let folder = format!("{user}/{track}/{rev}");
        s.dataset = Some(dataset.to_owned());
        s.path = kaggle::cache_dir().join(&folder).join(audio);
        for key in &mut s.remote_lyric_keys {
            *key = format!("{folder}/{key}");
        }
    }
    Ok(songs)
}

struct Temp(PathBuf);
impl Temp {
    fn new() -> io::Result<Self> {
        let parent = kaggle::stage_dir();
        fs::create_dir_all(&parent)?;
        let dir = parent.join(format!("single-{}-{}", std::process::id(), id()));
        fs::create_dir(&dir)?;
        Ok(Self(dir))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cancelled() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "Đã dừng cập nhật Kaggle")
}
fn download(dataset: &str, name: &str, to: &Path, report: &mut Report) -> io::Result<()> {
    if !safe_key(name) {
        return Err(error("Đường dẫn tệp Kaggle không hợp lệ"));
    }
    let work = Temp::new()?;
    let mut cmd = kaggle::silent_cmd("kaggle");
    cmd.args(["datasets", "download", "-d", dataset, "-f", name, "-p"])
        .arg(&work.0)
        .args(["--unzip", "-q"]);
    let metadata = matches!(name, "library.json" | "track.json");
    kaggle::run_transfer(
        &mut cmd,
        if metadata {
            "Đang đọc danh mục"
        } else {
            "Đang tải tệp của bài"
        },
        Duration::from_secs(if metadata { 45 } else { 300 }),
        report,
    )?;
    let src = work.0.join(name);
    let src = if src.is_file() {
        src
    } else {
        work.0.join(Path::new(name).file_name().unwrap())
    };
    if !src.is_file() {
        return Err(error(format!("Không nhận được {name} từ Kaggle")));
    }
    kaggle::maybe_unzip_single(&src)?;
    if fs::metadata(&src)?.len() == 0 {
        return Err(error("Tệp rỗng từ Kaggle"));
    }
    fs::create_dir_all(to.parent().unwrap())?;
    fs::rename(src, to)
}

fn read_json(dataset: &str, name: &str, report: &mut Report) -> io::Result<Value> {
    let tmp = Temp::new()?;
    let path = tmp.0.join(name);
    download(dataset, name, &path, report)?;
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

fn snapshot(cfg: &Config) -> io::Result<PathBuf> {
    Ok(kaggle::stage_dir().join(format!("{}.json", index(cfg)?.replace('/', "-"))))
}
fn remember(cfg: &Config, data: &Value) -> io::Result<()> {
    let path = snapshot(cfg)?;
    let tmp = Temp::new()?;
    let file = tmp.0.join("catalog.json");
    fs::write(&file, serde_json::to_vec(data)?)?;
    fs::rename(file, path)
}
pub fn fetch(cfg: &Config, _root: &Path) -> io::Result<Vec<Song>> {
    let data = read_json(index(cfg)?, "library.json", &mut |_, _| false)?;
    let songs = parse(cfg, &data)?;
    let _ = remember(cfg, &data);
    Ok(songs)
}
pub fn fallback(cfg: &Config) -> io::Result<Vec<Song>> {
    parse(cfg, &serde_json::from_slice(&fs::read(snapshot(cfg)?)?)?)
}
pub fn cache(song: &Song) -> io::Result<PathBuf> {
    let dataset = song
        .dataset
        .as_deref()
        .ok_or_else(|| error("Thiếu nguồn bài"))?;
    let dir = kaggle::cache_dir();
    for dest in song
        .remote_lyric_keys
        .iter()
        .map(|key| dir.join(key))
        .chain(std::iter::once(song.path.clone()))
    {
        if !dest.is_file() {
            let name = dest.file_name().unwrap().to_string_lossy();
            download(dataset, &name, &dest, &mut |_, _| false)?;
        }
    }
    Ok(song.path.clone())
}

fn publish(
    dataset: &str,
    name: &str,
    data: &Value,
    folder: &Path,
    create: bool,
    report: &mut Report,
) -> io::Result<()> {
    let title = dataset.split_once('/').unwrap().1.replace('-', " ");
    let meta = json!({"id":dataset,"title":title,"isPrivate":true,"licenses":[{"name":"other"}]});
    fs::write(
        folder.join("dataset-metadata.json"),
        serde_json::to_vec(&meta)?,
    )?;
    let bytes = serde_json::to_vec(data)?;
    let expected: Value = serde_json::from_slice(&bytes)?;
    fs::write(folder.join(name), bytes)?;
    let mut cmd = kaggle::silent_cmd("kaggle");
    cmd.args(["datasets", if create { "create" } else { "version" }, "-p"])
        .arg(folder)
        .args(["-q", "-t"]);
    if !create {
        cmd.args(["-m", "Glass library update"]);
    }
    let label = if name == "library.json" {
        "Đang gửi danh mục"
    } else {
        "Đang gửi một bài"
    };
    if report(-1., label) {
        return Err(cancelled());
    }
    kaggle::run_transfer(&mut cmd, label, Duration::from_secs(900), report)?;
    // A successful CLI exit only means that processing started.
    let start = std::time::Instant::now();
    while start.elapsed() < Duration::from_secs(120) {
        if report(-1., "Đang xác nhận phiên bản trên Kaggle") {
            return Err(cancelled());
        }
        match read_json(dataset, name, report) {
            Ok(found) if found == expected => return Ok(()),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => return Err(e),
            _ => std::thread::sleep(Duration::from_secs(2)),
        }
    }
    Err(error(format!(
        "Chưa xác nhận được {dataset}. Kiểm tra Kaggle trước khi thử lại."
    )))
}

fn writer(cfg: &Config) -> io::Result<fs::File> {
    fs::create_dir_all(kaggle::stage_dir())?;
    let file = fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(snapshot(cfg)?.with_extension("lock"))?;
    file.try_lock()
        .map_err(|_| error("Cửa sổ Glass khác đang cập nhật danh mục"))?;
    Ok(file)
}
fn commit(cfg: &Config, mut data: Value, report: &mut Report) -> io::Result<Vec<Song>> {
    let name = index(cfg)?;
    let current = read_json(name, "library.json", report)?;
    if current["revision"] != data["revision"] {
        return Err(error("Danh mục đã đổi trên máy khác. Hãy mở lại Glass."));
    }
    data["revision"] = id().into();
    let songs = parse(cfg, &data)?;
    let folder = Temp::new()?;
    publish(name, "library.json", &data, &folder.0, false, report)?;
    let _ = remember(cfg, &data);
    Ok(songs)
}

pub fn remove(cfg: &Config, key: &str, report: &mut Report) -> io::Result<Vec<Song>> {
    let _guard = writer(cfg)?;
    let mut data = read_json(index(cfg)?, "library.json", report)?;
    let songs = parse(cfg, &data)?;
    let pos = songs
        .iter()
        .position(|s| s.key == key)
        .ok_or_else(|| error("Không còn bài này trong danh mục"))?;
    data["songs"].as_array_mut().unwrap().remove(pos);
    commit(cfg, data, report)
}

pub fn put(
    cfg: &Config,
    key: Option<&str>,
    audio: Option<PathBuf>,
    words: Option<PathBuf>,
    report: &mut Report,
) -> io::Result<(String, Vec<Song>)> {
    let _guard = writer(cfg)?;
    let index_name = index(cfg)?;
    let mut data = read_json(index_name, "library.json", report)?;
    let songs = parse(cfg, &data)?;
    let pos = key
        .map(|k| {
            songs
                .iter()
                .position(|s| s.key == k)
                .ok_or_else(|| error("Không tìm thấy bài cần sửa"))
        })
        .transpose()?;
    let old = pos.map(|i| &songs[i]);
    let owner = index_name.split_once('/').unwrap().0;
    let revision = id();
    let existing = old.and_then(|s| s.dataset.clone());
    let dataset = existing
        .clone()
        .unwrap_or_else(|| format!("{owner}/glass-track-{revision}"));
    if let (Some(i), Some(ref ds)) = (pos, &existing) {
        let marker = read_json(ds, "track.json", report)?;
        if marker["key"] != data["songs"][i]["key"]
            || marker["revision"] != data["songs"][i]["revision"]
        {
            return Err(error(
                "Phiên bản bài không khớp danh mục. Kiểm tra trước khi sửa.",
            ));
        }
    }
    let folder = Temp::new()?;
    let key = key.map(str::to_owned).unwrap_or_else(|| {
        format!(
            "glass-track-{revision}/audio.{}",
            audio.as_deref().map(library::ext).unwrap_or_default()
        )
    });
    let source = old
        .and_then(|s| s.dataset.as_deref())
        .unwrap_or(&cfg.dataset);
    let mut row = if let Some(ref file) = audio {
        if !file.is_file() || !library::AUDIO.contains(&library::ext(file).as_str()) {
            return Err(error("Tệp nhạc không hợp lệ"));
        }
        let s = library::describe(file.parent().unwrap(), file.clone());
        if s.length <= 0. {
            return Err(error("Không đọc được thời lượng nhạc"));
        }
        let name = format!("audio.{}", library::ext(file));
        fs::copy(file, folder.0.join(&name))?;
        json!({"title":s.title,"label":s.label,"subtitle":s.subtitle,"length":s.length,"audio":name})
    } else {
        let s = old.ok_or_else(|| error("Thiếu tệp nhạc"))?;
        let mut row = data["songs"][pos.unwrap()].clone();
        let name = format!("audio.{}", library::ext(&s.path));
        let remote = row["audio"].as_str().unwrap_or(&s.key);
        let dest = folder.0.join(&name);
        if s.path.is_file() {
            fs::copy(&s.path, &dest)?;
        } else {
            download(source, remote, &dest, report)?;
        }
        row["audio"] = name.into();
        row
    };
    let words = words.or_else(|| {
        if old.is_none() {
            ["json", "lrc"]
                .iter()
                .map(|e| audio.as_ref().unwrap().with_extension(e))
                .find(|p| p.is_file())
        } else {
            None
        }
    });
    let mut lyrics = Vec::<String>::new();
    if let Some(w) = words {
        let ext = library::ext(&w);
        if !matches!(ext.as_str(), "lrc" | "json") {
            return Err(error("Tệp lời không hợp lệ"));
        }
        let name = format!("audio.{ext}");
        fs::copy(&w, folder.0.join(&name))?;
        if library::lyrics(&folder.0.join(row["audio"].as_str().unwrap()), &folder.0).is_empty() {
            return Err(error("Không đọc được mốc thời gian của lời"));
        }
        lyrics.push(name);
    } else if let Some(i) = pos {
        if let Some(remote) = data["songs"][i]["lyrics"][0].as_str() {
            let ext = library::ext(Path::new(remote));
            if !matches!(ext.as_str(), "lrc" | "json") {
                return Err(error("Định dạng lời không hợp lệ"));
            }
            let name = format!("audio.{ext}");
            download(source, remote, &folder.0.join(&name), report)?;
            lyrics.push(name);
        }
    }
    row["key"] = key.clone().into();
    row["dataset"] = dataset.clone().into();
    row["revision"] = revision.into();
    row["has_lyrics"] = (!lyrics.is_empty()).into();
    row["lyrics"] = lyrics.into();
    let entries = data["songs"].as_array_mut().unwrap();
    if let Some(i) = pos {
        entries[i] = row.clone();
    } else {
        entries.push(row.clone());
    }
    parse(cfg, &data)?;
    publish(
        &dataset,
        "track.json",
        &row,
        &folder.0,
        existing.is_none(),
        report,
    )?;
    // Preserve the small descriptor if the second publish is interrupted.
    let pending = kaggle::stage_dir().join(format!(
        "pending-{}.json",
        dataset.split_once('/').unwrap().1
    ));
    fs::write(&pending, serde_json::to_vec(&row)?)?;
    let songs = commit(cfg, data, report)
        .map_err(|e| error(format!("Bài đã gửi, chưa xác nhận danh mục: {e}")))?;
    let _ = fs::remove_file(pending);
    Ok((key, songs))
}
