//! Exercise the production store against an isolated file-based Kaggle CLI double.
//! No command in this test can contact the network.
use music::library;
#[path = "../src/store.rs"]
mod store;

mod kaggle {
    pub use music::kaggle::{parse_manifest, Config};
    use serde_json::Value;
    use std::{fs, io, path::PathBuf, process::Command, time::Duration};
    pub fn stage_dir() -> PathBuf {
        std::env::temp_dir().join(format!("glass-offline-{}", std::process::id()))
    }
    pub fn cache_dir() -> PathBuf {
        stage_dir().join("cache")
    }
    pub fn silent_cmd(_: &str) -> Command {
        Command::new("unused")
    }
    pub fn maybe_unzip_single(_: &std::path::Path) -> io::Result<()> {
        Ok(())
    }
    pub fn run_transfer(
        cmd: &mut Command,
        _: &str,
        _: Duration,
        _: &mut dyn FnMut(f32, &str) -> bool,
    ) -> io::Result<()> {
        let args: Vec<_> = cmd
            .get_args()
            .map(|v| v.to_string_lossy().into_owned())
            .collect();
        let flag = |s: &str| &args[args.iter().position(|a| a == s).unwrap() + 1];
        let dir = PathBuf::from(flag("-p"));
        assert_eq!(args[0], "datasets");
        assert!(!args.iter().any(|s| s == "-u" || s == "--public"));
        let op = args[1].as_str();
        if op == "download" {
            let name = flag("-f"); // Refuse any whole-dataset transfer.
            let ds = flag("-d");
            assert_ne!(ds, "demo/legacy");
            fs::copy(stage_dir().join(ds).join(name), dir.join(name))?;
        } else {
            let meta: Value =
                serde_json::from_slice(&fs::read(dir.join("dataset-metadata.json"))?)?;
            assert_eq!(meta["isPrivate"], true);
            let ds = meta["id"].as_str().unwrap();
            assert_ne!(ds, "demo/legacy");
            let target = stage_dir().join(ds);
            assert_eq!(op, if target.exists() { "version" } else { "create" });
            fs::create_dir_all(&target)?;
            for entry in fs::read_dir(dir)? {
                let file = entry?.path();
                let name = file.file_name().unwrap().to_str().unwrap();
                if name == "dataset-metadata.json" {
                    continue;
                }
                if ds == "demo/glass-index" {
                    assert_eq!(name, "library.json");
                } else {
                    assert!(matches!(name, "track.json" | "audio.wav" | "audio.lrc"));
                }
                fs::copy(&file, target.join(name))?;
            }
        }
        Ok(())
    }
}

#[test]
fn one_track_round_trip() {
    use serde_json::json;
    use std::fs;
    let cfg = kaggle::Config::from_json(
        &json!({"kaggle":{"enabled":true,"dataset":"demo/legacy","song_index":"demo/glass-index"}}),
    )
    .unwrap();
    let root = kaggle::stage_dir();
    let idx = root.join("demo/glass-index");
    fs::create_dir_all(&idx).unwrap();
    let old = json!({"key":"old/old.mp3","title":"Cũ","lyrics":["old/old.lrc"]});
    fs::write(
        idx.join("library.json"),
        json!({"version":2,"legacy":"demo/legacy","revision":"v1","songs":[old]}).to_string(),
    )
    .unwrap();
    let audio = root.join("Nhạc thử.wav");
    let words = root.join("tung-chu.lrc");
    // One second of silence.
    let mut wave = b"RIFF".to_vec();
    wave.extend(16036u32.to_le_bytes());
    wave.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data");
    wave.extend(16000u32.to_le_bytes());
    wave.resize(16044, 0);
    fs::write(&audio, wave).unwrap();
    fs::write(&words, "[00:00.00]Test").unwrap();
    let mut progress = |_: f32, _: &str| false;
    let (key, songs) =
        store::put(&cfg, None, Some(audio), Some(words.clone()), &mut progress).unwrap();
    assert_eq!(songs.len(), 2);
    let dest = store::cache(&songs[1]).unwrap();
    assert!(dest.is_file());
    assert_eq!(library::lyrics(&dest, &root)[0].text, "Test");
    fs::write(&words, "[00:00.00]Đã sửa").unwrap();
    let (same, edited) = store::put(&cfg, Some(&key), None, Some(words), &mut progress).unwrap();
    assert_eq!(key, same);
    assert_eq!(songs[1].dataset, edited[1].dataset);
    let edited_path = store::cache(&edited[1]).unwrap();
    assert_ne!(dest, edited_path);
    assert_eq!(library::lyrics(&edited_path, &root)[0].text, "Đã sửa");
    assert_eq!(store::fetch(&cfg, &root).unwrap().len(), 2);
    assert_eq!(store::remove(&cfg, &key, &mut progress).unwrap().len(), 1);
    assert_eq!(store::fallback(&cfg).unwrap().len(), 1);
    let data: serde_json::Value =
        serde_json::from_slice(&fs::read(idx.join("library.json")).unwrap()).unwrap();
    assert_eq!(data["songs"], json!([old]));
    fs::remove_dir_all(root).unwrap();
}
