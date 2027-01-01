use crate::library::{self, Song};
use lofty::prelude::*;
use serde_json::{json, Value};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Debug)]
pub struct Config {
    pub enabled: bool,
    pub dataset: String,
    pub song_index: Option<String>,
    pub private: bool,
    pub clean_cache: bool,
}

impl Config {
    pub fn from_json(v: &Value) -> Option<Self> {
        let obj = v.get("kaggle")?.as_object()?;
        let enabled = obj.get("enabled").and_then(Value::as_bool).unwrap_or(false);
        let dataset = obj
            .get("dataset")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_owned();
        if dataset.is_empty() || !dataset.contains('/') {
            return None;
        }
        let private = obj.get("private").and_then(Value::as_bool).unwrap_or(true);
        let clean_cache = obj
            .get("clean_cache")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        Some(Self {
            enabled,
            song_index: obj.get("song_index").filter(|v|!v.is_null()).map(|v|v.as_str().unwrap_or("").trim().to_owned()),
            dataset,
            private,
            clean_cache,
        })
    }
    pub fn slug(&self) -> &str {
        self.dataset
            .split_once('/')
            .map_or(self.dataset.as_str(), |(_, s)| s)
    }
}

#[derive(Clone, Debug)]
pub struct Creds {
    pub username: String,
    pub key: String,
}

impl Creds {
    pub fn load(root: &Path) -> Option<Self> {
        if let (Ok(u), Ok(k)) = (
            std::env::var("KAGGLE_USERNAME"),
            std::env::var("KAGGLE_KEY"),
        ) {
            let (u, k) = (u.trim().to_owned(), k.trim().to_owned());
            if !u.is_empty() && !k.is_empty() {
                return Some(Self {
                    username: u,
                    key: k,
                });
            }
        }
        let mut candidates = vec![root.join("kaggle.json")];
        if let Some(profile) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))
        {
            candidates.insert(
                0,
                PathBuf::from(profile).join(".kaggle").join("kaggle.json"),
            );
        }
        for path in candidates {
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(v) = serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}')) {
                    let u = v["username"].as_str().unwrap_or("").trim();
                    let k = v["key"].as_str().unwrap_or("").trim();
                    if !u.is_empty() && !k.is_empty() {
                        return Some(Self {
                            username: u.to_owned(),
                            key: k.to_owned(),
                        });
                    }
                }
            }
        }
        None
    }
}

pub fn cache_dir() -> PathBuf {
    std::env::temp_dir().join("music-kaggle-cache")
}

pub fn stage_dir() -> PathBuf {
    std::env::temp_dir().join("music-studio-transfers")
}

pub fn clear_cache() {
    let dir = cache_dir();
    if dir.exists() {
        let _ = fs::remove_dir_all(&dir);
    }
}

pub fn download_url(dataset: &str, rel_path: &str) -> String {
    format!(
        "https://www.kaggle.com/api/v1/datasets/download/{dataset}?fileName={}",
        encode_segment(rel_path)
    )
}

fn encode_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub(crate) fn silent_cmd(prog: &str) -> Command {
    let mut cmd = Command::new(prog);
    if prog == "kaggle" { cmd.env("PYTHONUTF8","1").env("PYTHONIOENCODING","utf-8"); }
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

fn curl_download(creds: &Creds, url: &str, dest: &Path) -> io::Result<()> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let out = silent_cmd("curl.exe")
        .args([
            "-fsSL", "--connect-timeout", "15", "--max-time", "300",
            "-u",
            &format!("{}:{}", creds.username, creds.key),
            "-o",
        ])
        .arg(dest)
        .arg(url)
        .output()?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        let _ = fs::remove_file(dest);
        return Err(io::Error::other(if msg.is_empty() {
            "Không tải được tệp từ Kaggle".to_owned()
        } else {
            msg
        }));
    }
    maybe_unzip_single(dest)?;
    Ok(())
}

pub(crate) fn maybe_unzip_single(path: &Path) -> io::Result<()> {
    let bytes = match fs::read(path) {
        Ok(b) if b.len() >= 4 && b[0] == b'P' && b[1] == b'K' && b[2] == 3 && b[3] == 4 => b,
        _ => return Ok(()),
    };
    let _ = bytes;
    let zip_path = path.with_extension("download.zip");
    let extract_dir = path.with_extension("unzipped");
    let _ = fs::remove_dir_all(&extract_dir);
    fs::rename(path, &zip_path)?;
    let status = silent_cmd("powershell.exe")
        .args(["-NoProfile", "-Command"])
        .arg(format!(
            "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
            zip_path.display().to_string().replace('\'', "''"),
            extract_dir.display().to_string().replace('\'', "''")
        ))
        .status()?;
    let _ = fs::remove_file(&zip_path);
    if !status.success() {
        let _ = fs::remove_dir_all(&extract_dir);
        return Err(io::Error::other("Không giải nén được tệp tải từ Kaggle"));
    }
    let first = walkdir::WalkDir::new(&extract_dir)
        .into_iter()
        .flatten()
        .find(|e| e.path().is_file())
        .map(|e| e.into_path());
    if let Some(f) = first {
        fs::rename(f, path)?;
        let _ = fs::remove_dir_all(&extract_dir);
        Ok(())
    } else {
        let _ = fs::remove_dir_all(&extract_dir);
        Err(io::Error::other("Tệp zip từ Kaggle rỗng"))
    }
}

pub fn build_manifest_json(songs: &[Song]) -> Value {
    let items: Vec<Value> = songs
        .iter()
        .map(|s| {
            let mut lyrics = vec![];
            if s.remote_lyric_keys.is_empty() {
                for ext in ["json", "lrc"] {
                    let p = s.path.with_extension(ext);
                    if p.is_file() {
                        if let Some(stem_key) =
                            s.key.rsplit_once('.').map(|(k, _)| format!("{k}.{ext}"))
                        {
                            lyrics.push(stem_key);
                        }
                    }
                }
            } else {
                lyrics = s.remote_lyric_keys.clone();
            }
            json!({
                "key": s.key,
                "title": s.title,
                "label": s.label,
                "subtitle": s.subtitle,
                "length": s.length,
                "has_lyrics": s.has_lyrics || !lyrics.is_empty(),
                "lyrics": lyrics,
            })
        })
        .collect();
    json!({
        "version": 1,
        "songs": items,
    })
}

pub fn parse_manifest(raw: &str) -> io::Result<Vec<Song>> {
    let v: Value = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
        .map_err(|e| io::Error::other(format!("library.json lỗi: {e}")))?;
    let rows = v["songs"]
        .as_array()
        .ok_or_else(|| io::Error::other("library.json thiếu danh sách songs"))?;
    let cache = cache_dir();
    let mut songs = Vec::with_capacity(rows.len());
    for row in rows {
        let key = row["key"].as_str().unwrap_or("").replace('\\', "/");
        if key.is_empty() {
            continue;
        }
        let title = library::clean(row["title"].as_str().unwrap_or(&key));
        let label = library::clean(row["label"].as_str().unwrap_or(&title));
        let subtitle = library::clean(row["subtitle"].as_str().unwrap_or(""));
        let length = row["length"].as_f64().unwrap_or(0.) as f32;
        let remote_lyric_keys: Vec<String> = row["lyrics"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|s| s.replace('\\', "/"))
            .collect();
        let has_lyrics = row["has_lyrics"]
            .as_bool()
            .unwrap_or(!remote_lyric_keys.is_empty());
        let search_text = library::fold_vi(&format!("{title} {subtitle} {key}"));
        songs.push(Song {
            path: cache.join(key.replace('/', std::path::MAIN_SEPARATOR_STR)),
            key,
            label,
            title,
            subtitle,
            search_text,
            has_lyrics,
            length,
            remote_lyric_keys,
            dataset: None,
        });
    }
    Ok(songs)
}

fn songs_from_file_list(names: Vec<String>) -> Vec<Song> {
    let cache = cache_dir();
    let mut lyrics_by_stem: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for name in &names {
        let lower = name.to_lowercase();
        let p = Path::new(name);
        let dir = p
            .parent()
            .map(|d| d.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        if (lower.ends_with(".json") && lower != "library.json" && lower != "dataset-metadata.json")
            || lower.ends_with(".lrc")
        {
            lyrics_by_stem.entry(dir).or_default().push(name.clone());
        }
    }
    let mut songs = vec![];
    for key in names {
        let p = Path::new(&key);
        if !library::AUDIO.contains(&library::ext(p).as_str()) {
            continue;
        }
        let stem = p
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| key.clone());
        let title = library::clean(&stem);
        let dir = p
            .parent()
            .map(|d| d.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        let mut remote_lyric_keys = vec![];
        if let Some(list) = lyrics_by_stem.get(&dir) {
            for kind in ["json", "lrc"] {
                let exact = if dir.is_empty() {
                    format!("{stem}.{kind}")
                } else {
                    format!("{dir}/{stem}.{kind}")
                };
                if list.iter().any(|x| x.eq_ignore_ascii_case(&exact)) {
                    remote_lyric_keys.push(exact);
                }
            }
            if remote_lyric_keys.is_empty() && !dir.is_empty() {
                for l in list {
                    remote_lyric_keys.push(l.clone());
                }
            }
        }
        let has_lyrics = !remote_lyric_keys.is_empty();
        let search_text = library::fold_vi(&format!("{title} {key}"));
        songs.push(Song {
            path: cache.join(key.replace('/', std::path::MAIN_SEPARATOR_STR)),
            key,
            label: title.clone(),
            title,
            subtitle: String::new(),
            search_text,
            has_lyrics,
            length: 0.,
            remote_lyric_keys,
            dataset: None,
        });
    }
    songs
}

pub fn fetch_songs(cfg: &Config, root: &Path) -> io::Result<Vec<Song>> {
    if cfg.song_index.is_some() {return crate::store::fetch(cfg, root);}
    let creds = Creds::load(root)
        .ok_or_else(|| io::Error::other("Chưa có kaggle.json trong %USERPROFILE%\\.kaggle\\"))?;
    let manifest_dest = cache_dir().join("library.json");
    let manifest_url = download_url(&cfg.dataset, "library.json");
    if curl_download(&creds, &manifest_url, &manifest_dest).is_ok() {
        if let Ok(raw) = fs::read_to_string(&manifest_dest) {
            if let Ok(songs) = parse_manifest(&raw) {
                if !songs.is_empty() {
                    return Ok(songs);
                }
            }
        }
    }
    let list_url = format!(
        "https://www.kaggle.com/api/v1/datasets/list/{}",
        cfg.dataset
    );
    let out = silent_cmd("curl.exe")
        .args([
            "-fsSL", "--connect-timeout", "15", "--max-time", "30",
            "-u",
            &format!("{}:{}", creds.username, creds.key),
            &list_url,
        ])
        .output()?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        return Err(io::Error::other(if msg.is_empty() {
            "Không đọc được danh sách Dataset từ Kaggle".to_owned()
        } else {
            msg
        }));
    }
    let v: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| io::Error::other(format!("Phản hồi Kaggle lỗi: {e}")))?;
    let mut names = vec![];
    for item in v["datasetFiles"].as_array().into_iter().flatten() {
        if let Some(n) = item["name"].as_str() {
            names.push(n.replace('\\', "/"));
        }
    }
    names.sort();
    Ok(songs_from_file_list(names))
}

pub fn ensure_cached(cfg: &Config, root: &Path, song: &Song) -> io::Result<PathBuf> {
    if song.dataset.is_some() {return crate::store::cache(song);}
    let creds = Creds::load(root)
        .ok_or_else(|| io::Error::other("Chưa có kaggle.json trong %USERPROFILE%\\.kaggle\\"))?;
    let dir = cache_dir();
    if cfg.song_index.is_none() && cfg.clean_cache && dir.exists() && !song.path.is_file() {
        clear_cache();
    }
    fs::create_dir_all(&dir)?;
    let local_audio = dir.join(song.key.replace('/', std::path::MAIN_SEPARATOR_STR));
    if !local_audio.is_file() {
        let url = download_url(&cfg.dataset, &song.key);
        curl_download(&creds, &url, &local_audio)?;
    }
    for lkey in &song.remote_lyric_keys {
        let local_aux = dir.join(lkey.replace('/', std::path::MAIN_SEPARATOR_STR));
        if !local_aux.is_file() {
            let url = download_url(&cfg.dataset, lkey);
            let _ = curl_download(&creds, &url, &local_aux);
        }
    }
    Ok(local_audio)
}

// The Windows kaggle launcher spawns Python. A job owns both processes and
// closes the whole tree on timeout or when Studio exits.
fn transfer_job() -> io::Result<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::JobObjects::*;
    unsafe {
        let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if handle.is_null() { return Err(io::Error::last_os_error()); }
        let job = OwnedHandle::from_raw_handle(handle);
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(job.as_raw_handle(), JobObjectExtendedLimitInformation,
            (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of_val(&info) as u32) == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }
}

fn drain_tail(mut pipe: impl io::Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut tail = Vec::new();
        let mut buf = [0; 4096];
        while let Ok(n) = pipe.read(&mut buf) {
            if n == 0 { break; }
            tail.extend_from_slice(&buf[..n]);
            if tail.len() > 8192 { tail.drain(..tail.len()-8192); }
        }
        tail
    })
}

pub fn run_transfer(
    cmd: &mut Command, label: &str, timeout: std::time::Duration,
    on_progress: &mut dyn FnMut(f32, &str) -> bool,
) -> io::Result<()> {
    use std::{os::windows::io::AsRawHandle, process::Stdio, time::{Duration, Instant}};
    use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;
    let job = transfer_job()?;
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    if unsafe { AssignProcessToJobObject(job.as_raw_handle(), child.as_raw_handle()) } == 0 {
        let err = io::Error::last_os_error();
        let _ = child.kill();
        let _ = child.wait();
        return Err(err);
    }
    // Drain progress output immediately. Keep only a bounded diagnostic tail.
    let reader = drain_tail(child.stderr.take().unwrap());
    let output = drain_tail(child.stdout.take().unwrap());
    let start = Instant::now();
    let mut last = None;
    let status = loop {
        if let Some(status) = child.try_wait()? { break status; }
        let elapsed = start.elapsed();
        if elapsed >= timeout {
            drop(job);
            let _ = child.wait();
            return Err(io::Error::new(io::ErrorKind::TimedOut, "Quá hạn. Kiểm tra Kaggle trước khi thử lại."));
        }
        let secs = elapsed.as_secs();
        if last != Some(secs) {
            if on_progress(-1., &format!("{label} · {:02}:{:02}", secs / 60, secs % 60)) {
                drop(job);
                let _ = child.wait();
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Đã dừng. Kiểm tra lại Kaggle."));
            }
            last = Some(secs);
        }
        std::thread::sleep(Duration::from_millis(120));
    };
    drop(job);
    let tail = reader.join().unwrap_or_default();
    let out = output.join().unwrap_or_default();
    let out = String::from_utf8_lossy(&out);
    if let Some(line) = out.lines().find(|s| s.contains("Dataset version creation error:") || s.contains("Dataset creation error:")) {
        return Err(io::Error::other(format!("Kaggle: {}", line.split_once("error:").unwrap().1.trim())));
    }
    if !status.success() {
        let err = String::from_utf8_lossy(&tail);
        let msg = if err.trim().is_empty() { out.trim() } else { err.trim() };
        let msg = msg.rsplit(['\r','\n']).next().unwrap_or("");
        return Err(io::Error::other(format!("Kaggle ({status}): {msg}")));
    }
    Ok(())
}

fn run_kaggle_version(
    stage: &Path, message: &str, on_progress: &mut dyn FnMut(f32, &str) -> bool,
) -> io::Result<Vec<Song>> {
    let songs = parse_manifest(&fs::read_to_string(stage.join("library.json"))?)?;
    let mut cmd = silent_cmd("kaggle");
    cmd.args(["datasets", "version", "-p"]).arg(stage).args(["-m", message, "--dir-mode", "zip"]);
    run_transfer(&mut cmd, "Đang gửi lên Kaggle", std::time::Duration::from_secs(900), on_progress)?;
    Ok(songs)
}

fn prepare_stage(cfg: &Config, on_progress: &mut dyn FnMut(f32, &str) -> bool) -> io::Result<PathBuf> {
    let stage = stage_dir().join(format!("{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
    fs::create_dir_all(&stage)?;
    let mut cmd = silent_cmd("kaggle");
    cmd.args(["datasets", "download", "-d", &cfg.dataset, "-p"]).arg(&stage).arg("--unzip");
    if let Err(e) = run_transfer(&mut cmd, "Đang tải từ Kaggle", std::time::Duration::from_secs(900), on_progress) {
        let _ = fs::remove_dir_all(&stage);
        return Err(e);
    }
    on_progress(0.42, "Đang xử lý tệp...");
    Ok(stage)
}

fn write_stage_metadata(cfg: &Config, stage: &Path) -> io::Result<()> {
    let songs = library::scan(stage);
    let manifest = build_manifest_json(&songs);
    fs::write(
        stage.join("library.json"),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )?;
    let meta_path = stage.join("dataset-metadata.json");
    if !meta_path.is_file() {
        let meta = json!({
            "title": cfg.slug(),
            "id": cfg.dataset,
            "isPrivate": cfg.private,
            "licenses": [{"name": "other"}]
        });
        fs::write(&meta_path, serde_json::to_string_pretty(&meta).unwrap())?;
    }
    Ok(())
}

pub fn upload_song_progress(
    cfg: &Config,
    audio: PathBuf,
    words: Option<PathBuf>,
    on_progress: &mut dyn FnMut(f32, &str) -> bool,
) -> io::Result<Option<(String, Vec<Song>)>> {
    if cfg.song_index.is_some() {
        return crate::store::put(cfg, None, Some(audio), words, on_progress).map(Some);
    }
    let stage = prepare_stage(cfg, on_progress)?;
    on_progress(0.46, "Đang chép tệp nhạc & lời...");
    let imported = library::import(&stage, audio, words)?;
    let Some(dest_audio) = imported else {
        let _ = fs::remove_dir_all(&stage);
        return Ok(None);
    };
    let rel_key = dest_audio
        .strip_prefix(&stage)
        .unwrap_or(&dest_audio)
        .to_string_lossy()
        .replace('\\', "/");
    on_progress(0.52, "Đang cập nhật library.json...");
    write_stage_metadata(cfg, &stage)?;
    let msg_title = lofty::read_from_path(&dest_audio)
        .ok()
        .and_then(|f| {
            f.primary_tag()
                .or_else(|| f.first_tag())
                .and_then(|t| t.title().map(|s| s.into_owned()))
        })
        .unwrap_or_else(|| {
            dest_audio
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "song".to_owned())
        });
    let res = run_kaggle_version(&stage, &format!("Add {msg_title}"), on_progress);
    let _ = fs::remove_dir_all(&stage);
    let songs = res?;
    on_progress(1.0, "Hoàn tất!");
    Ok(Some((rel_key, songs)))
}

pub fn edit_song_progress(
    cfg: &Config,
    song_key: &str,
    new_audio: Option<PathBuf>,
    new_lyric: Option<PathBuf>,
    on_progress: &mut dyn FnMut(f32, &str) -> bool,
) -> io::Result<(String, Vec<Song>)> {
    if cfg.song_index.is_some() {
        return crate::store::put(cfg, Some(song_key), new_audio, new_lyric, on_progress);
    }
    let stage = prepare_stage(cfg, on_progress)?;
    let target = stage.join(song_key.replace('/', std::path::MAIN_SEPARATOR_STR));
    if !target.is_file() {
        let _ = fs::remove_dir_all(&stage);
        return Err(io::Error::other("Không tìm thấy bài hát trên Dataset"));
    }
    let mut final_audio = target.clone();
    if let Some(ref audio_path) = new_audio {
        on_progress(0.46, "Đang thay tệp nhạc mới...");
        final_audio = library::replace_audio(&target, audio_path)?;
    }
    if let Some(ref lyric_path) = new_lyric {
        on_progress(0.50, "Đang cập nhật tệp lời mới...");
        let _ = library::replace_lyric(&final_audio, lyric_path)?;
    }
    let new_key = final_audio
        .strip_prefix(&stage)
        .unwrap_or(&final_audio)
        .to_string_lossy()
        .replace('\\', "/");
    on_progress(0.54, "Đang cập nhật library.json...");
    write_stage_metadata(cfg, &stage)?;
    let title = final_audio
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "song".to_owned());
    let res = run_kaggle_version(&stage, &format!("Update {title}"), on_progress);
    let _ = fs::remove_dir_all(&stage);
    let songs = res?;
    clear_cache();
    on_progress(1.0, "Hoàn tất!");
    Ok((new_key, songs))
}

pub fn delete_song_progress(
    cfg: &Config,
    song_key: &str,
    on_progress: &mut dyn FnMut(f32, &str) -> bool,
) -> io::Result<Vec<Song>> {
    if cfg.song_index.is_some() {return crate::store::remove(cfg, song_key, on_progress);}
    let stage = prepare_stage(cfg, on_progress)?;
    let target = stage.join(song_key.replace('/', std::path::MAIN_SEPARATOR_STR));
    if !target.exists() {
        let _ = fs::remove_dir_all(&stage);
        return Err(io::Error::other("Không tìm thấy bài hát trên Dataset"));
    }
    on_progress(0.48, "Đang xóa tệp nhạc & lời...");
    library::delete_song_files(&stage, &target)?;
    on_progress(0.54, "Đang cập nhật library.json...");
    write_stage_metadata(cfg, &stage)?;
    let title = Path::new(song_key)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "song".to_owned());
    let res = run_kaggle_version(&stage, &format!("Delete {title}"), on_progress);
    let _ = fs::remove_dir_all(&stage);
    let songs = res?;
    clear_cache();
    on_progress(1.0, "Hoàn tất!");
    Ok(songs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_kaggle_config_and_manifest() {
        let cfg = Config::from_json(&json!({
            "kaggle": {
                "enabled": true,
                "dataset": "alice/karaoke-music",
                "private": true,
                "clean_cache": true
            }
        }))
        .unwrap();
        assert!(cfg.enabled);
        assert!(cfg.private);
        assert!(cfg.clean_cache);
        assert_eq!(cfg.slug(), "karaoke-music");

        let manifest = json!({
            "version": 1,
            "songs": [{
                "key": "may/may.mp3",
                "title": "Mây",
                "label": "Mây - Ca sĩ",
                "subtitle": "Ca sĩ",
                "length": 200.5,
                "has_lyrics": true,
                "lyrics": ["may/may.lrc"]
            }]
        })
        .to_string();
        let songs = parse_manifest(&manifest).unwrap();
        assert_eq!(songs.len(), 1);
        assert_eq!(songs[0].key, "may/may.mp3");
        assert_eq!(songs[0].remote_lyric_keys, vec!["may/may.lrc"]);
        assert!(songs[0].search_text.contains("may"));
    }

    #[test]
    fn encode_url_paths_and_fallback_list() {
        assert_eq!(
            download_url("alice/karaoke-music", "a/b.mp3"),
            "https://www.kaggle.com/api/v1/datasets/download/alice/karaoke-music?fileName=a%2Fb.mp3"
        );
        let songs = songs_from_file_list(vec![
            "a/song.mp3".into(),
            "a/song.lrc".into(),
            "library.json".into(),
        ]);
        assert_eq!(songs.len(), 1);
        assert!(songs[0].has_lyrics);
        assert_eq!(songs[0].remote_lyric_keys, vec!["a/song.lrc"]);
    }
}
