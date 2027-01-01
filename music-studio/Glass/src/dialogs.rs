use music::{app::{App, PendingOp}, library::{ext, AUDIO}};
use std::{ffi::OsString, os::windows::ffi::{OsStrExt, OsStringExt}, path::{Path, PathBuf}};
use windows_sys::Win32::UI::{
    Controls::Dialogs::*, Input::KeyboardAndMouse::GetActiveWindow, WindowsAndMessaging::*,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn pick(audio: bool, dir: Option<&Path>) -> Result<Option<PathBuf>, String> {
    let (title, filter) = if audio {
        ("Chọn tệp nhạc", "Nhạc (MP3, FLAC, WAV, OGG)\0*.mp3;*.flac;*.wav;*.ogg\0")
    } else {
        ("Chọn lời bài hát", "Lời bài hát (LRC, JSON)\0*.lrc;*.json\0")
    };
    let title = wide(title);
    let filter = wide(filter);
    let folder = dir.map(|d| d.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>());
    let mut file = vec![0u16; 32768];
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: unsafe { GetActiveWindow() },
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrTitle: title.as_ptr(),
        lpstrInitialDir: folder.as_ref().map_or(std::ptr::null(), |d| d.as_ptr()),
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as u32,
        Flags: OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | OFN_FILEMUSTEXIST,
        ..Default::default()
    };
    // All pointers are backed by local buffers until the modal call returns.
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        let code = unsafe { CommDlgExtendedError() };
        return if code == 0 { Ok(None) } else { Err(format!("Lỗi chọn tệp: {code:#x}")) };
    }
    let len = file.iter().position(|&v| v == 0).unwrap_or(file.len());
    let path = PathBuf::from(OsString::from_wide(&file[..len]));
    let suffix = ext(&path);
    let valid = if audio { AUDIO.contains(&suffix.as_str()) } else { matches!(suffix.as_str(), "lrc" | "json") };
    if !path.is_file() || !valid { return Err("Tệp không hợp lệ".into()); }
    Ok(Some(path))
}

fn select_files(a: &mut App) -> Result<(), String> {
    if let Some(op) = a.pending_op.take() {
        match op {
            PendingOp::EditAudio(i) => {
                if let Some(path) = pick(true, None)? { a.start_edit_job(i, Some(path), None); }
            }
            PendingOp::EditLyric(i) => {
                if let Some(path) = pick(false, None)? { a.start_edit_job(i, None, Some(path)); }
            }
        }
    } else if std::mem::take(&mut a.import_requested) {
        let Some(path) = pick(true, None)? else { return Ok(()) };
        let question = wide("Bạn muốn chọn tệp lời LRC hoặc JSON?\n\nCó: Chọn tệp lời.\nKhông: Tự tìm lời cùng tên hoặc chỉ thêm nhạc.\nHủy: Không thêm bài.");
        let title = wide("Thêm bài hát");
        let choice = unsafe { MessageBoxW(GetActiveWindow(), question.as_ptr(), title.as_ptr(), MB_YESNOCANCEL | MB_ICONQUESTION) };
        let words = match choice {
            IDYES => match pick(false, path.parent())? {
                Some(file) => Some(file),
                None => return Ok(()),
            },
            IDNO => None,
            _ => return Ok(()),
        };
        a.start_add_job(path, words);
    }
    Ok(())
}

pub fn handle_requests(a: &mut App) {
    if a.job.is_none() {
        if let Err(message) = select_files(a) { a.notice(message); }
    }
}
