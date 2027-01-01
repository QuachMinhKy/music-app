use app::{Action, App, Menu};
use crossterm::{cursor, event::*, execute, style::ResetColor, terminal::*};
use music::{app, audio, catalog, kaggle, library, view};
use std::{
    env,
    io::{self, Write},
    path::PathBuf,
    time::{Duration, Instant},
};
use view::Frame;

#[cfg(test)]
const CONSOLE_W: u16 = 72;
#[cfg(test)]
const CONSOLE_H: u16 = 36;

fn root() -> PathBuf {
    let exe = env::current_exe().unwrap();
    exe.ancestors()
        .skip(1)
        .find(|p| p.join("music").is_dir() || p.join("config.json").is_file())
        .map(|p| p.to_owned())
        .unwrap_or_else(|| env::current_dir().unwrap())
}

fn handle_key(a: &mut App, k: KeyEvent) {
    use Action::*;
    if a.job.is_some() {
        return;
    }
    if a.song_modal != app::SongModal::None {
        match k.code {
            KeyCode::Esc => a.action(Back),
            KeyCode::Enter => a.action(Ok),
            KeyCode::Up => a.action(Up),
            KeyCode::Down => a.action(Down),
            _ => {}
        }
        return;
    }
    if a.show_help {
        match k.code {
            KeyCode::Char('q' | 'Q') => a.action(Quit),
            KeyCode::Esc
            | KeyCode::Enter
            | KeyCode::F(1)
            | KeyCode::Char('?' | 'h' | 'H' | ' ') => a.action(Help),
            _ => {}
        }
        return;
    }
    if a.menu == Menu::Songs {
        if k.modifiers.contains(KeyModifiers::CONTROL) {
            match k.code {
                KeyCode::Char('l' | 'L') => a.action(ToggleSongLike(None)),
                KeyCode::Char('q' | 'Q') => a.action(ToggleQueue(None)),
                _ => {}
            }
            return;
        }
        match k.code {
            KeyCode::Esc => a.action(Back),
            KeyCode::Enter => a.action(Ok),
            KeyCode::Tab => a.action(FilterTab),
            KeyCode::Backspace => a.action(SearchBackspace),
            KeyCode::Up => a.action(Up),
            KeyCode::Down => a.action(Down),
            KeyCode::Left => {
                if a.song_query.is_empty() {
                    a.action(Back);
                }
            }
            KeyCode::Right => a.action(Right),
            KeyCode::F(1) => a.action(Help),
            KeyCode::F(2) => a.action(ToggleSongLike(None)),
            KeyCode::F(3) | KeyCode::Insert => a.action(ToggleQueue(None)),
            KeyCode::F(4) => a.action(OpenEditSong(None)),
            KeyCode::F(5) | KeyCode::Delete => a.action(OpenDeleteSong(None)),
            KeyCode::Char(' ') => {
                if !a.song_query.is_empty() {
                    a.action(SearchInput(' '));
                } else if a.audio.sink.is_some() {
                    a.action(Play);
                }
            }
            KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::ALT) && !c.is_control() => {
                a.action(SearchInput(c));
            }
            _ => {}
        }
        return;
    }
    let act = match k.code {
        KeyCode::Esc => Back,
        KeyCode::Enter => Ok,
        KeyCode::Tab => FilterTab,
        KeyCode::F(1) => Help,
        KeyCode::F(6) => CycleWindowSize,
        KeyCode::Up => Up,
        KeyCode::Down => Down,
        KeyCode::Left => Left,
        KeyCode::Right => Right,
        KeyCode::Char(' ') => {
            if a.menu != Menu::Closed && a.audio.sink.is_none() {
                return;
            }
            Play
        }
        KeyCode::Char(c @ '1'..='5') => Preset((c as u8 - b'1') as usize),
        KeyCode::Char('!') => SavePreset(0),
        KeyCode::Char('@') => SavePreset(1),
        KeyCode::Char('#') => SavePreset(2),
        KeyCode::Char('$') => SavePreset(3),
        KeyCode::Char('%') => SavePreset(4),
        KeyCode::Char('[' | '{') => Offset(-0.05),
        KeyCode::Char(']' | '}') => Offset(0.05),
        KeyCode::Char('?') => Help,
        KeyCode::Char(c) => match c.to_ascii_lowercase() {
            'm' => Reactive,
            'a' => AutoMix,
            'e' => NextLine,
            'k' => Staff,
            'j' => CycleStaffRows,
            'i' => CycleStaffSize,
            'o' => CycleNoteSize,
            'z' => CycleWindowSize,
            'l' => LyricsOnly,
            'h' => Help,
            'q' => Quit,
            'n' => Next,
            'p' => Prev,
            's' => Shuffle,
            'r' => Repeat,
            'f' => Like,
            'c' => Copy,
            _ => return,
        },
        _ => return,
    };
    a.action(act);
}

#[cfg(windows)]
mod console {
    use crossterm_winapi::{Console, ScreenBuffer, Size, WindowPositions};
    use std::{
        ffi::c_void,
        io::{self, Write},
        os::windows::ffi::{OsStrExt, OsStringExt},
        path::{Path, PathBuf},
        ptr,
    };

    type Hmodule = *mut c_void;
    type Hwnd = *mut c_void;
    type Farproc = *mut c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(name: *const u16) -> Hmodule;
        fn GetProcAddress(module: Hmodule, name: *const u8) -> Farproc;
        fn GetConsoleWindow() -> Hwnd;
    }

    fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    const GWL_STYLE: i32 = -16;
    const WS_MAXIMIZEBOX: isize = 0x0001_0000;
    const WS_SIZEBOX: isize = 0x0004_0000;
    const SWP_FRAME_FLAGS: u32 = 0x0001 | 0x0002 | 0x0004 | 0x0010 | 0x0020;

    struct WinLock {
        hwnd: Hwnd,
        old_style: isize,
        set_long: Option<unsafe extern "system" fn(Hwnd, i32, isize) -> isize>,
        set_pos: Option<unsafe extern "system" fn(Hwnd, Hwnd, i32, i32, i32, i32, u32) -> i32>,
    }

    impl WinLock {
        fn acquire() -> Option<Self> {
            unsafe {
                let hwnd = GetConsoleWindow();
                if hwnd.is_null() {
                    return None;
                }
                let user32 = LoadLibraryW(wide("user32.dll").as_ptr());
                if user32.is_null() {
                    return None;
                }
                let get_p = GetProcAddress(user32, b"GetWindowLongPtrW\0".as_ptr());
                let set_p = GetProcAddress(user32, b"SetWindowLongPtrW\0".as_ptr());
                let pos_p = GetProcAddress(user32, b"SetWindowPos\0".as_ptr());
                if get_p.is_null() || set_p.is_null() || pos_p.is_null() {
                    return None;
                }
                let get_long: unsafe extern "system" fn(Hwnd, i32) -> isize =
                    std::mem::transmute(get_p);
                let set_long: unsafe extern "system" fn(Hwnd, i32, isize) -> isize =
                    std::mem::transmute(set_p);
                let set_pos: unsafe extern "system" fn(Hwnd, Hwnd, i32, i32, i32, i32, u32) -> i32 =
                    std::mem::transmute(pos_p);
                let old_style = get_long(hwnd, GWL_STYLE);
                if old_style == 0 {
                    return None;
                }
                let locked = old_style & !(WS_MAXIMIZEBOX | WS_SIZEBOX);
                set_long(hwnd, GWL_STYLE, locked);
                set_pos(hwnd, ptr::null_mut(), 0, 0, 0, 0, SWP_FRAME_FLAGS);
                Some(Self {
                    hwnd,
                    old_style,
                    set_long: Some(set_long),
                    set_pos: Some(set_pos),
                })
            }
        }

        fn unlock(&self) {
            unsafe {
                if let (Some(set_long), Some(set_pos)) = (self.set_long, self.set_pos) {
                    set_long(self.hwnd, GWL_STYLE, self.old_style);
                    set_pos(self.hwnd, ptr::null_mut(), 0, 0, 0, 0, SWP_FRAME_FLAGS);
                }
            }
        }

        fn relock(&self) {
            unsafe {
                if let (Some(set_long), Some(set_pos)) = (self.set_long, self.set_pos) {
                    let locked = self.old_style & !(WS_MAXIMIZEBOX | WS_SIZEBOX);
                    set_long(self.hwnd, GWL_STYLE, locked);
                    set_pos(self.hwnd, ptr::null_mut(), 0, 0, 0, 0, SWP_FRAME_FLAGS);
                }
            }
        }
    }

    impl Drop for WinLock {
        fn drop(&mut self) {
            unsafe {
                if let (Some(set_long), Some(set_pos)) = (self.set_long, self.set_pos) {
                    set_long(self.hwnd, GWL_STYLE, self.old_style);
                    set_pos(self.hwnd, ptr::null_mut(), 0, 0, 0, 0, SWP_FRAME_FLAGS);
                }
            }
        }
    }

    pub struct Fit {
        screen: ScreenBuffer,
        old_size: Size,
        old_window: WindowPositions,
        _lock: Option<WinLock>,
    }

    impl Fit {
        pub fn new(target_w: u16, target_h: u16) -> io::Result<Self> {
            let screen = ScreenBuffer::current()?;
            let info = screen.info()?;
            let old_size = info.buffer_size();
            let old_window = info.terminal_window();
            let _ = resize_buffer(
                &screen,
                Size::new(
                    (target_w as i16).max(old_size.width),
                    (target_h as i16).max(old_size.height),
                ),
                WindowPositions {
                    left: 0,
                    top: 0,
                    right: target_w as i16 - 1,
                    bottom: target_h as i16 - 1,
                },
            );
            let _ = write!(io::stdout(), "\x1b[8;{target_h};{target_w}t");
            let _ = io::stdout().flush();
            let _lock = WinLock::acquire();
            Ok(Self {
                screen,
                old_size,
                old_window,
                _lock,
            })
        }

        pub fn resize(&self, target_w: u16, target_h: u16) {
            if let Some(ref lock) = self._lock {
                lock.unlock();
            }
            tighten_alternate(target_w, target_h);
            if let Some(ref lock) = self._lock {
                lock.relock();
            }
        }
    }

    impl Drop for Fit {
        fn drop(&mut self) {
            let _ = resize_buffer(&self.screen, self.old_size, self.old_window);
        }
    }

    fn resize_buffer(
        screen: &ScreenBuffer,
        target: Size,
        window: WindowPositions,
    ) -> io::Result<()> {
        let current = screen.info()?.buffer_size();
        let bounds = Size::new(
            current.width.max(target.width),
            current.height.max(target.height),
        );
        if current != bounds {
            screen.set_size(bounds.width, bounds.height)?;
        }
        Console::from(screen.handle().clone()).set_console_info(true, window)?;
        if bounds != target {
            screen.set_size(target.width, target.height)?;
        }
        Ok(())
    }

    pub fn tighten_alternate(target_w: u16, target_h: u16) {
        if let Ok(alt) = ScreenBuffer::current() {
            let _ = resize_buffer(
                &alt,
                Size::new(target_w as i16, target_h as i16),
                WindowPositions {
                    left: 0,
                    top: 0,
                    right: target_w as i16 - 1,
                    bottom: target_h as i16 - 1,
                },
            );
        }
        // Always emit XTWINOPS resize AFTER console buffer resize so Windows Terminal honors target_w x target_h
        let _ = write!(io::stdout(), "\x1b[8;{target_h};{target_w}t");
        let _ = io::stdout().flush();
    }

    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: Hwnd,
        h_instance: Hmodule,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_cust_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: usize,
        lpfn_hook: *mut c_void,
        lp_template_name: *const u16,
        pv_reserved: *mut c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }

    fn open_dialog(
        title: &str,
        filter_parts: &[(&str, &str)],
        init_dir: Option<&Path>,
    ) -> Result<Option<PathBuf>, ()> {
        unsafe {
            let comdlg = LoadLibraryW(wide("comdlg32.dll").as_ptr());
            if comdlg.is_null() {
                return Err(());
            }
            let proc_p = GetProcAddress(comdlg, b"GetOpenFileNameW\0".as_ptr());
            if proc_p.is_null() {
                return Err(());
            }
            let get_open: unsafe extern "system" fn(*mut OpenFileNameW) -> i32 =
                std::mem::transmute(proc_p);

            let mut filter_u16 = Vec::new();
            for (label, spec) in filter_parts {
                filter_u16.extend(std::ffi::OsStr::new(label).encode_wide());
                filter_u16.push(0);
                filter_u16.extend(std::ffi::OsStr::new(spec).encode_wide());
                filter_u16.push(0);
            }
            filter_u16.push(0);

            let title_u16 = wide(title);
            let dir_u16 = init_dir.map(|p| {
                p.as_os_str()
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect::<Vec<u16>>()
            });
            let mut buf = vec![0u16; 1024];

            let mut ofn = OpenFileNameW {
                l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
                hwnd_owner: GetConsoleWindow(),
                h_instance: ptr::null_mut(),
                lpstr_filter: filter_u16.as_ptr(),
                lpstr_custom_filter: ptr::null_mut(),
                n_max_cust_filter: 0,
                n_filter_index: 1,
                lpstr_file: buf.as_mut_ptr(),
                n_max_file: buf.len() as u32,
                lpstr_file_title: ptr::null_mut(),
                n_max_file_title: 0,
                lpstr_initial_dir: dir_u16.as_ref().map_or(ptr::null(), |v| v.as_ptr()),
                lpstr_title: title_u16.as_ptr(),
                // OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | OFN_FILEMUSTEXIST | OFN_EXPLORER
                flags: 0x0000_0008 | 0x0000_0800 | 0x0000_1000 | 0x0008_0000,
                n_file_offset: 0,
                n_file_extension: 0,
                lpstr_def_ext: ptr::null(),
                l_cust_data: 0,
                lpfn_hook: ptr::null_mut(),
                lp_template_name: ptr::null(),
                pv_reserved: ptr::null_mut(),
                dw_reserved: 0,
                flags_ex: 0,
            };

            if get_open(&mut ofn) != 0 {
                let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                let path = PathBuf::from(std::ffi::OsString::from_wide(&buf[..len]));
                Ok(Some(path))
            } else {
                Ok(None)
            }
        }
    }

    pub fn dialog_import_files() -> Result<Option<(PathBuf, Option<PathBuf>)>, ()> {
        let Some(audio) = open_dialog(
            "Chọn tệp nhạc Music (MP3, FLAC, WAV, OGG)",
            &[
                (
                    "Tệp nhạc (*.mp3;*.flac;*.ogg;*.wav)",
                    "*.mp3;*.flac;*.ogg;*.wav",
                ),
                ("Tất cả tệp (*.*)", "*.*"),
            ],
            None,
        )?
        else {
            return Ok(None);
        };
        if !audio.is_file()
            || !crate::library::AUDIO.contains(&crate::library::ext(&audio).as_str())
        {
            return Ok(None);
        }
        let words = open_dialog(
            "Tùy chọn: Chọn tệp lời .LRC/.JSON (nhấn Cancel để bỏ qua)",
            &[("Lời bài hát (*.lrc;*.json)", "*.lrc;*.json")],
            audio.parent(),
        )?;
        Ok(Some((audio, words)))
    }
    pub fn dialog_pick_audio() -> Result<Option<PathBuf>, ()> {
        let Some(audio) = open_dialog(
            "Chọn tệp nhạc mới (MP3, FLAC, WAV, OGG)",
            &[
                (
                    "Tệp nhạc (*.mp3;*.flac;*.ogg;*.wav)",
                    "*.mp3;*.flac;*.ogg;*.wav",
                ),
                ("Tất cả tệp (*.*)", "*.*"),
            ],
            None,
        )?
        else {
            return Ok(None);
        };
        if !audio.is_file()
            || !crate::library::AUDIO.contains(&crate::library::ext(&audio).as_str())
        {
            return Ok(None);
        }
        Ok(Some(audio))
    }
    pub fn dialog_pick_lyric() -> Result<Option<PathBuf>, ()> {
        let Some(lyric) = open_dialog(
            "Chọn tệp lời mới (.LRC hoặc .JSON)",
            &[("Lời bài hát (*.lrc;*.json)", "*.lrc;*.json")],
            None,
        )?
        else {
            return Ok(None);
        };
        if !lyric.is_file() || !matches!(crate::library::ext(&lyric).as_str(), "lrc" | "json") {
            return Ok(None);
        }
        Ok(Some(lyric))
    }
}

struct Terminal;
impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = execute!(
            io::stdout(),
            ResetColor,
            DisableMouseCapture,
            cursor::Show,
            EnableLineWrap,
            LeaveAlternateScreen
        );
        let _ = disable_raw_mode();
    }
}
fn terminal(mut a: App) -> io::Result<()> {
    let (init_w, init_h) = a.window_dims();
    #[cfg(windows)]
    let _fit = console::Fit::new(init_w, init_h).ok();
    enable_raw_mode()?;
    let _guard = Terminal;
    let mut out = io::stdout();
    execute!(
        out,
        EnterAlternateScreen,
        DisableLineWrap,
        cursor::Hide,
        EnableMouseCapture
    )?;
    #[cfg(windows)]
    if let Some(ref fit) = _fit {
        fit.resize(init_w, init_h);
    } else {
        console::tighten_alternate(init_w, init_h);
    }
    let mut prev = None;
    let start = Instant::now();
    while !a.quit {
        if std::mem::take(&mut a.import_requested) {
            #[cfg(windows)]
            let native_picked = console::dialog_import_files().ok();
            #[cfg(not(windows))]
            let native_picked: Option<Option<(PathBuf, Option<PathBuf>)>> = None;

            if let Some(Some((audio, words))) = native_picked {
                a.start_add_job(audio, words);
            } else if native_picked.is_none() {
                execute!(
                    out,
                    DisableMouseCapture,
                    cursor::Show,
                    EnableLineWrap,
                    ResetColor,
                    Clear(ClearType::All),
                    cursor::MoveTo(0, 0)
                )?;
                disable_raw_mode()?;
                println!("THÊM BÀI HÁT");
                let ask = |msg: &str| -> io::Result<Option<PathBuf>> {
                    print!("{msg} ");
                    io::stdout().flush()?;
                    let mut line = String::new();
                    io::stdin().read_line(&mut line)?;
                    let path = line.trim().trim_matches(char::from(34));
                    Ok((!path.is_empty()).then(|| PathBuf::from(path)))
                };
                let audio = ask("Đường dẫn MP3, WAV, OGG hoặc FLAC (Enter để hủy)")?;
                let words = if audio.is_some() {
                    ask("Đường dẫn LRC hoặc JSON (Enter để bỏ qua)")?
                } else {
                    None
                };
                enable_raw_mode()?;
                execute!(out, DisableLineWrap, cursor::Hide, EnableMouseCapture)?;
                #[cfg(windows)]
                {
                    let (rw, rh) = a.window_dims();
                    if let Some(ref fit) = _fit {
                        fit.resize(rw, rh);
                    } else {
                        console::tighten_alternate(rw, rh);
                    }
                }
                if let Some(audio_path) = audio {
                    a.start_add_job(audio_path, words);
                }
            }
            prev = None;
        }
        if let Some(op) = a.pending_op.take() {
            match op {
                app::PendingOp::EditAudio(song_idx) => {
                    #[cfg(windows)]
                    let picked = console::dialog_pick_audio().ok().flatten();
                    #[cfg(not(windows))]
                    let picked: Option<PathBuf> = None;
                    if let Some(audio_path) = picked {
                        a.start_edit_job(song_idx, Some(audio_path), None);
                    }
                }
                app::PendingOp::EditLyric(song_idx) => {
                    #[cfg(windows)]
                    let picked = console::dialog_pick_lyric().ok().flatten();
                    #[cfg(not(windows))]
                    let picked: Option<PathBuf> = None;
                    if let Some(lyric_path) = picked {
                        a.start_edit_job(song_idx, None, Some(lyric_path));
                    }
                }
            }
            prev = None;
        }
        if let Some((nw, nh)) = a.resize_requested.take() {
            #[cfg(windows)]
            if let Some(ref fit) = _fit {
                fit.resize(nw, nh);
            } else {
                console::tighten_alternate(nw, nh);
            }
            #[cfg(not(windows))]
            let _ = (nw, nh);
            prev = None;
        }
        let (target_w, target_h) = a.window_dims();
        let (tw, th) = size()?;
        let pad = tw.saturating_sub(target_w) as usize / 2;
        let vpad = th.saturating_sub(target_h) as usize / 2;
        let (w, h) = (tw.min(target_w) as usize, th.min(target_h) as usize);
        a.tick();
        view::sync_scroll(&mut a, h);
        let mut frame = Frame::draw(&a, w, h, start.elapsed().as_secs_f32());
        frame.pad = pad;
        frame.vpad = vpad;
        out.write_all(frame.ansi(prev.as_ref()).as_bytes())?;
        out.flush()?;
        prev = Some(frame);
        if poll(Duration::from_millis(8))? {
            match read()? {
                Event::Key(k) if k.kind != KeyEventKind::Release => {
                    if k.modifiers.contains(KeyModifiers::CONTROL)
                        && matches!(k.code, KeyCode::Char('c' | 'C'))
                    {
                        break;
                    }
                    handle_key(&mut a, k);
                }
                Event::Mouse(m) => match m.kind {
                    MouseEventKind::ScrollUp => a.action(Action::Up),
                    MouseEventKind::ScrollDown => a.action(Action::Down),
                    MouseEventKind::Moved
                    | MouseEventKind::Down(MouseButton::Left)
                    | MouseEventKind::Down(MouseButton::Right)
                    | MouseEventKind::Drag(MouseButton::Left) => view::pointer(
                        &mut a,
                        w,
                        h,
                        (m.column as usize).wrapping_sub(pad),
                        (m.row as usize).wrapping_sub(vpad),
                        m.kind == MouseEventKind::Down(MouseButton::Left),
                        m.kind == MouseEventKind::Down(MouseButton::Right),
                        m.kind == MouseEventKind::Drag(MouseButton::Left),
                    ),
                    _ => {}
                },
                Event::Resize(nw, nh) => {
                    #[cfg(windows)]
                    if (nw, nh) != (target_w, target_h) {
                        if let Some(ref fit) = _fit {
                            fit.resize(target_w, target_h);
                        } else {
                            console::tighten_alternate(target_w, target_h);
                        }
                    }
                    prev = None;
                }
                _ => {}
            }
        }
    }
    drop(a.audio.sink.take());
    if a.kaggle
        .as_ref()
        .is_some_and(|k| k.enabled && k.clean_cache)
    {
        kaggle::clear_cache();
    }
    Ok(())
}
fn bench(mut a: App) {
    a.idx = a
        .songs
        .iter()
        .position(|s| s.key.ends_with("may-gio-2.mp3"))
        .expect("benchmark song");
    a.lines = library::lyrics(&a.songs[a.idx].path, &root().join("music"));
    a.menu = Menu::Closed;
    a.cfg["effect_id"] = "autumn_gold".into();
    a.cfg["border_id"] = "border_heartbeat".into();
    a.cfg["snow_id"] = "snow_off".into();
    a.cfg["wave_enabled"] = false.into();
    let mut prev = None;
    println!("ready");
    std::thread::sleep(Duration::from_secs(1));
    let start = Instant::now();
    let mut n = 0;
    while start.elapsed().as_secs_f32() < 5. {
        a.pos = 30. + (n % 1500) as f32 / 25.;
        let frame = Frame::draw(&a, 52, 26, start.elapsed().as_secs_f32());
        std::hint::black_box(frame.ansi(prev.as_ref()));
        prev = Some(frame);
        n += 1;
    }
    println!(
        "{n} frames {} seconds 26 rows",
        start.elapsed().as_secs_f32()
    );
    std::thread::sleep(Duration::from_millis(400))
}
fn main() -> io::Result<()> {
    let mut a = App::new(root());
    let has = |name: &str| env::args().any(|s| s == name);
    if has("--bench") {
        bench(a);
        return Ok(());
    }
    if has("--check-audio") {
        let Some(song) = a.songs.get(a.idx) else {
            return Err(io::Error::other("Library empty"));
        };
        let play_path = if let Some(ref kcfg) = a.kaggle {
            let p = kaggle::ensure_cached(kcfg, &root(), song)?;
            let lines = library::lyrics(&p, &kaggle::cache_dir());
            println!(
                "kaggle cached: {} ({} lyric lines)",
                p.display(),
                lines.len()
            );
            p
        } else {
            song.path.clone()
        };
        a.audio
            .play(&play_path, 0.)
            .map_err(|e| io::Error::other(e.to_string()))?;
        let sink = a.audio.sink.as_ref().unwrap();
        std::thread::sleep(Duration::from_millis(400));
        let first = sink.get_pos();
        assert!(!first.is_zero());
        sink.pause();
        std::thread::sleep(Duration::from_millis(100));
        let frozen = sink.get_pos();
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(sink.get_pos(), frozen);
        sink.try_seek(Duration::from_secs(30))
            .map_err(|e| io::Error::other(e.to_string()))?;
        sink.play();
        std::thread::sleep(Duration::from_millis(400));
        let at = sink.get_pos();
        assert!(at.as_secs_f32() > 30.);
        let peak = a
            .audio
            .analyze(0)
            .expect("PCM")
            .bars
            .into_iter()
            .fold(0f32, f32::max);
        println!("play {first:?}, pause {frozen:?}, seek/resume {at:?}, FFT peak {peak}");
        if has("--check-reactive") {
            a.menu = Menu::Closed;
            a.cfg["reactive"] = true.into();
            let (mut hits, mut blocks) = (0, 0);
            let (mut bass, mut energy) = (0f32, 0f32);
            for n in 0..150 {
                std::thread::sleep(Duration::from_millis(40));
                let sink = a.audio.sink.as_ref().unwrap();
                if sink.empty() {
                    break;
                }
                a.pos = sink.get_pos().as_secs_f32();
                if let Some(frame) = a.audio.analyze(a.reaction.seq) {
                    let prev = a.reaction.hit;
                    a.reaction.update(a.pos, &frame);
                    a.bars = frame.bars;
                    blocks += 1;
                    if prev != a.reaction.hit {
                        hits += 1
                    }
                    bass = bass.max(a.reaction.bass);
                    energy = energy.max(a.reaction.energy);
                }
                std::hint::black_box(Frame::draw(&a, 52, 26, n as f32 * 0.04));
            }
            println!(
                "blocks={blocks} peak_bass={bass:.3} peak_energy={energy:.3} hits={hits} snow_advance={:.3}",
                a.reaction.drift
            );
        }

        drop(a.audio.sink.take());
        if a.kaggle
            .as_ref()
            .is_some_and(|k| k.enabled && k.clean_cache)
        {
            kaggle::clear_cache();
        }
        return Ok(());
    }
    if has("--export-manifest") {
        let dir = root().join("music");
        let songs = library::scan(&dir);
        let manifest = kaggle::build_manifest_json(&songs);
        let out_path = dir.join("library.json");
        std::fs::write(&out_path, serde_json::to_string_pretty(&manifest).unwrap())?;
        println!("Exported {} songs to {}", songs.len(), out_path.display());
        return Ok(());
    }
    if has("--upload-song") {
        let args: Vec<String> = env::args().collect();
        let arg_val = |flag: &str| -> Option<PathBuf> {
            args.windows(2)
                .find(|w| w[0] == flag)
                .map(|w| PathBuf::from(&w[1]))
        };
        let audio = arg_val("--upload-song")
            .ok_or_else(|| io::Error::other("Missing --upload-song <path>"))?;
        let words = arg_val("--lyric");
        let kcfg = a
            .kaggle
            .clone()
            .ok_or_else(|| io::Error::other("Kaggle mode is not enabled in config.json"))?;
        let mut cb = |pct: f32, step: &str| {
            println!("[{:>3.0}%] {step}", pct * 100.);
        };
        let key = kaggle::upload_song_progress(&kcfg, audio, words, &mut cb)?;
        println!("Uploaded key: {key:?}");
        return Ok(());
    }
    if has("--check") {
        if let Some(ref kcfg) = a.kaggle {
            for song in &a.songs {
                println!(
                    "[kaggle:{}] {}  {:.1}s  lyrics={}",
                    kcfg.dataset, song.key, song.length, song.has_lyrics
                );
            }
            kaggle::clear_cache();
            return Ok(());
        }
        for song in &a.songs {
            let lines = library::lyrics(&song.path, &root().join("music"));
            let mut decoder =
                rodio::Decoder::try_from(std::fs::File::open(&song.path)?).expect("decode");
            assert!(decoder.next().is_some());
            println!("{}  {:.1}s  {} lines", song.key, song.length, lines.len())
        }
        return Ok(());
    }
    a.extended = has("--extended");
    a.lyrics_only = has("--lyrics");

    terminal(a)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    #[ignore = "needs its own Windows console"]
    fn console_fit() {
        let before = size().unwrap();
        {
            let _fit = console::Fit::new(CONSOLE_W, CONSOLE_H).unwrap();
            assert_eq!(size().unwrap(), (CONSOLE_W, CONSOLE_H));
            enable_raw_mode().unwrap();
            let _guard = Terminal;
            execute!(
                io::stdout(),
                EnterAlternateScreen,
                DisableLineWrap,
                cursor::Hide,
                EnableMouseCapture
            )
            .unwrap();
            console::tighten_alternate(CONSOLE_W, CONSOLE_H);
            assert_eq!(size().unwrap(), (CONSOLE_W, CONSOLE_H));
        }
        assert_eq!(size().unwrap(), before);
    }
    #[test]
    fn bass_tints_particles() {
        let mut a = App::new(root());
        a.menu = Menu::Closed;
        a.cfg["test_playing"] = true.into();
        a.cfg["snow_id"] = "snow_classic".into();
        a.cfg["reactive"] = true.into();
        a.cfg["theme"] = serde_json::Value::Null;
        a.cfg["border_id"] = "border_off".into();
        let soft = Frame::draw(&a, 52, 26, 0.5);
        a.reaction.bass = 1.;
        let strong = Frame::draw(&a, 52, 26, 0.5);
        assert!(soft
            .cells
            .iter()
            .zip(&strong.cells)
            .any(|(s, t)| s.0 == '●' && t.0 == s.0 && s.1 != t.1));
    }
    #[test]
    fn python_layout() {
        let mut a = App::new(root());
        let frame = Frame::draw(&a, 52, 26, 0.);
        let lines = frame
            .cells
            .chunks(52)
            .map(|r| r.iter().map(|c| c.0).collect::<String>())
            .collect::<Vec<_>>();
        println!("{}", lines.join("\n"));
        assert!(lines[4].contains("Chọn bài hát"));
        assert!(lines[12].contains("Giao diện"));
        assert!(lines[24].contains("|◄◄"));
        for i in [0, 2, 3, 4] {
            a.menu = Menu::Home;
            a.cursor = i;
            a.action(Action::Ok);
            assert!(
                a.menu
                    == [
                        Menu::Songs,
                        Menu::Home,
                        Menu::Effects,
                        Menu::Borders,
                        Menu::Snow
                    ][i]
            );
            for j in 0..a.items().len() {
                a.cursor = j;
                for h in [13, 20, 25, 26] {
                    view::sync_scroll(&mut a, h);
                    Frame::draw(&a, 32, h, 0.);
                }
            }
        }
    }
    #[test]
    fn offset_and_no_countdown() {
        let tmp = std::env::temp_dir().join(format!("cmd-lyrics-test-{}", std::process::id()));
        let music = tmp.join("music");
        std::fs::create_dir(&tmp).unwrap();
        std::fs::create_dir(&music).unwrap();
        for name in ["a", "b"] {
            std::fs::write(music.join(format!("{name}.mp3")), []).unwrap();
            std::fs::write(
                music.join(format!("{name}.lrc")),
                "[00:10]First\n[00:30]Second",
            )
            .unwrap();
        }
        let mut a = App::new(tmp.clone());
        a.action(Action::Offset(0.05));
        let mut b = App::new(tmp.clone());
        assert_eq!(b.offset(), 0.05);
        b.idx = 1;
        assert_eq!(b.offset(), 0.);
        b.menu = Menu::Closed;
        // Stage mid row on h=26 Menu::Closed (status=15) is (15 + 2) / 2 = 8
        // Verify overlapping wave bounce: note 0 falling while note 1 is already rising
        let f_wave = Frame::draw(&b, 52, 26, 0.48);
        let lifted = (0..3)
            .filter(|&k| (6..8).any(|y| f_wave.cells[y * 52 + 21 + k * 4].0 == '♪'))
            .count();
        assert!(lifted >= 2);
        for ext in [false, true] {
            b.extended = ext;
            for t in [0., 7., 8., 9., 27.] {
                b.pos = t;
                let text = Frame::draw(&b, 52, 26, t)
                    .cells
                    .iter()
                    .map(|c| c.0)
                    .collect::<String>();
                assert!(!text.contains("♪   3"));
                assert!(!text.contains("♪   2"));
                assert!(!text.contains("♪   1"));
            }
            b.pos = 8.;
            let text_intro = Frame::draw(&b, 52, 26, 8.)
                .cells
                .iter()
                .map(|c| c.0)
                .collect::<String>();
            assert!(text_intro.contains("First"));
            b.pos = 11.;
            let text_mid = Frame::draw(&b, 52, 26, 11.)
                .cells
                .iter()
                .map(|c| c.0)
                .collect::<String>();
            assert!(text_mid.contains("Second"));
        }
        for file in [
            "music/a.mp3",
            "music/b.mp3",
            "music/a.lrc",
            "music/b.lrc",
            "lyric-offsets.json",
        ] {
            std::fs::remove_file(tmp.join(file)).unwrap();
        }
        std::fs::remove_dir(music).unwrap();
        std::fs::remove_dir(tmp).unwrap();
    }
    #[test]
    fn bass_lights_every_border() {
        let mut a = App::new(root());
        a.menu = Menu::Closed;
        a.cfg["test_playing"] = true.into();
        a.cfg["test_static"] = true.into();
        a.cfg["theme"] = serde_json::Value::Null;
        a.pos = 1.;
        for &(id, _) in crate::catalog::BORDER_EFFECTS {
            if id == "border_off" {
                continue;
            }
            a.cfg["border_id"] = id.into();
            for active in [true, false] {
                a.cfg["reactive"] = active.into();
                a.reaction.bass = 0.;
                let quiet = Frame::draw(&a, 52, 26, 1.);
                a.reaction.bass = 1.;
                let loud = Frame::draw(&a, 52, 26, 1.);
                let changed = (0..52 * 26)
                    .filter(|&i| {
                        (i % 52 == 0 || i % 52 == 51 || i >= 25 * 52)
                            && quiet.cells[i] != loud.cells[i]
                    })
                    .count();
                if active {
                    for x in 0..52 {
                        let i = 25 * 52 + x;
                        for shift in [0, 8, 16] {
                            let channel = |color: u32| (color >> shift) & 255u32;
                            assert_eq!(
                                channel(quiet.cells[i].1),
                                (channel(loud.cells[i].1) as f32 * 0.53) as u32,
                                "{id}"
                            );
                        }
                    }
                }
                assert_eq!(changed > 0, active, "{id}");
            }
        }
    }
    #[test]
    fn theme_and_symmetry() {
        let tmp = std::env::temp_dir().join(format!("theme-test-{}", std::process::id()));
        std::fs::create_dir(&tmp).unwrap();
        let mut a = App::new(tmp.clone());
        let old = a.cfg["effect_id"].clone();
        for i in 0..8 {
            a.menu = Menu::Home;
            a.cursor = 8;
            a.action(Action::Ok);
            assert!(a.menu == Menu::Themes);
            a.cursor = i + 2;
            Frame::draw(&a, 52, 26, 0.);
            a.action(Action::Ok);
            let b = App::new(tmp.clone());
            assert_eq!(b.theme_index(), i + 1);
            assert_eq!(b.cfg["effect_id"], crate::catalog::EFFECTS[b.fx()].0);
            a.menu = Menu::Closed;
            a.cfg["test_playing"] = true.into();
            a.bars = std::array::from_fn(|x| (x + 8) as f32 / 40.);
            for live in [true, false] {
                a.cfg["reactive"] = live.into();
                for w in [30, 41, 52] {
                    let f = Frame::draw(&a, w, 26, 0.7);
                    for wy in 16..=18 {
                        let row = &f.cells[wy * w + 3..(wy + 1) * w - 3];
                        assert!(row.iter().eq(row.iter().rev()));
                    }
                    let base_row = &f.cells[18 * w + 3..19 * w - 3];
                    assert!(base_row.iter().any(|p| p.0 != ' '));
                }
            }
        }
        a.menu = Menu::Themes;
        a.cursor = 1;
        a.action(Action::Ok);
        assert_eq!(a.cfg["effect_id"], old);
        assert!(a.theme().is_none());
        std::fs::remove_file(tmp.join("config.json")).unwrap();
        std::fs::remove_dir(tmp).unwrap();
    }

    #[test]
    fn multi_row_equalizer() {
        let mut a = App::new(root());
        a.cfg["test_playing"] = true.into();
        a.cfg["staff_on"] = false.into();
        a.cfg["effect_id"] = "audio_spectrum".into();
        a.cfg["reactive"] = true.into();
        a.cfg["snow_id"] = "snow_off".into();
        a.bars = [0.75; 32];
        a.peaks = [0.95; 32];
        a.pos = a.lines.first().map_or(0., |l| l.at + 0.5);
        a.menu = Menu::Closed;
        for extended in [false, true] {
            a.extended = extended;
            for enabled in [true, false] {
                a.cfg["wave_enabled"] = enabled.into();
                let f = Frame::draw(&a, 52, 26, 0.25);
                let rows = f
                    .cells
                    .chunks(52)
                    .enumerate()
                    .filter(|(_, row)| row.iter().any(|c| "▁▂▃▄▅▆▇█▪▔".contains(c.0)))
                    .map(|(i, _)| i)
                    .collect::<Vec<_>>();
                if enabled {
                    assert_eq!(rows, vec![16, 17, 18]);
                } else {
                    assert!(rows.is_empty());
                }
            }
        }
    }
    #[test]
    fn edit_delete_and_progress_bar_ui() {
        let tmp = std::env::temp_dir().join(format!("crud-test-{}", std::process::id()));
        let music = tmp.join("music");
        let song_dir = music.join("test-song");
        std::fs::create_dir_all(&song_dir).unwrap();
        let mp3 = song_dir.join("test-song.mp3");
        let lrc = song_dir.join("test-song.lrc");
        let new_lrc = tmp.join("new.lrc");
        std::fs::write(&mp3, [1u8, 2, 3]).unwrap();
        std::fs::write(&lrc, "[00:01]Old").unwrap();
        std::fs::write(&new_lrc, "[00:01]New").unwrap();

        let mut a = App::new(tmp.clone());
        a.menu = Menu::Songs;
        a.cursor = 2;

        // Open Edit modal via F4
        handle_key(&mut a, KeyEvent::new(KeyCode::F(4), KeyModifiers::NONE));
        assert!(matches!(
            a.song_modal,
            app::SongModal::EditChoice {
                song_idx: 0,
                cursor: 0
            }
        ));
        let edit_txt = Frame::draw(&a, 52, 26, 0.2)
            .cells
            .iter()
            .map(|c| c.0)
            .collect::<String>();
        assert!(edit_txt.contains("SỬA BÀI HÁT"));
        handle_key(&mut a, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(a.song_modal == app::SongModal::None);

        // Open Delete confirm modal via Delete key
        handle_key(&mut a, KeyEvent::new(KeyCode::Delete, KeyModifiers::NONE));
        assert!(matches!(
            a.song_modal,
            app::SongModal::DeleteConfirm { song_idx: 0 }
        ));
        let del_txt = Frame::draw(&a, 52, 26, 0.2)
            .cells
            .iter()
            .map(|c| c.0)
            .collect::<String>();
        assert!(del_txt.contains("XÁC NHẬN XÓA"));
        handle_key(&mut a, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));

        // Render progress bar overlay
        a.job = Some(std::sync::Arc::new(std::sync::Mutex::new(app::JobStatus {
            title: "ĐANG THÊM BÀI HÁT".into(),
            step: "Đang tải lên Kaggle...".into(),
            pct: 0.65,
            done: false,
            error: None,
            result: None,
        })));
        let job_txt = Frame::draw(&a, 52, 26, 0.3)
            .cells
            .iter()
            .map(|c| c.0)
            .collect::<String>();
        assert!(job_txt.contains("65%"));
        assert!(job_txt.contains("█"));
        a.job = None;

        // Test replace lyric and delete local song files
        let replaced = library::replace_lyric(&mp3, &new_lrc).unwrap();
        assert_eq!(std::fs::read_to_string(replaced).unwrap(), "[00:01]New");
        library::delete_song_files(&music, &mp3).unwrap();
        assert!(!song_dir.exists());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn simulated_staff_and_lrc_bounce() {
        let tmp = std::env::temp_dir().join(format!("staff-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let song_dir = tmp.join("music").join("test-staff");
        std::fs::create_dir_all(&song_dir).unwrap();
        let mp3 = song_dir.join("test-staff.mp3");
        std::fs::write(&mp3, [1u8, 2, 3]).unwrap();
        std::fs::write(
            song_dir.join("test-staff.lrc"),
            "[00:01.00]<00:01.00>Và <00:01.50>nếu <00:02.00>thế <00:02.50>giới <00:03.00>ngoài <00:03.50>kia<00:04.00>\n[00:04.50]<00:04.50>Thì <00:05.00>lại <00:05.50>đây<00:06.00>",
        )
        .unwrap();

        let mut a = App::new(tmp.clone());
        assert_eq!(a.score.notes.len(), 9);
        assert!(!a.staff_visible());
        // Toggle simulated staff ON via K
        handle_key(
            &mut a,
            KeyEvent::new(KeyCode::Char('k'), KeyModifiers::NONE),
        );
        assert!(a.staff_visible());

        // Verify 2:1 window resize cycle via Z
        assert_eq!(a.window_dims(), (72, 36));
        handle_key(
            &mut a,
            KeyEvent::new(KeyCode::Char('z'), KeyModifiers::NONE),
        );
        assert_eq!(a.window_dims(), (80, 40));
        a.cfg["window_size"] = serde_json::json!(2);
        a.resize_requested = None;

        a.menu = Menu::Closed;
        // 1. Before singing begins (t = 0.2s): simulated staff + lyrics are pre-displayed stationary on 72x36
        a.pos = 0.2;
        let f_idle = Frame::draw(&a, 72, 36, 0.2);
        let rows_idle: Vec<String> = f_idle
            .cells
            .chunks(72)
            .map(|r| r.iter().map(|c| c.0).collect())
            .collect();
        // Flush top border on row 0 containing badge; removed header row (♫ = 96 / Trang)
        assert!(rows_idle[0].starts_with('╭') && rows_idle[0].ends_with('╮'));
        let all_idle = rows_idle.join("\n");
        assert!(!all_idle.contains("Trang "));
        assert!(!all_idle.contains("[-]"));
        assert!(!all_idle.contains("M Bật"));
        assert!(all_idle.contains("Và") && all_idle.contains("giới") && all_idle.contains("đây"));
        let staff_rows = rows_idle
            .iter()
            .filter(|r| r.contains('╟') && r.contains('╢'))
            .count();
        assert!(staff_rows >= 5);
        let va_base_y = rows_idle
            .iter()
            .position(|r| r.contains("Và"))
            .expect("idle lyric baseline for Và");
        let va_col = rows_idle[va_base_y]
            .chars()
            .collect::<Vec<_>>()
            .windows(2)
            .position(|w| w == ['V', 'à'])
            .unwrap();
        let note0_idle_y = (va_base_y.saturating_sub(7)..va_base_y)
            .find(|&y| {
                (5..30).any(|x| {
                    matches!(f_idle.cells[y * 72 + x].0, '♩' | '♪' | '♫' | '♬')
                        && x.abs_diff(va_col) <= 4
                })
            })
            .expect("idle text note 0 on staff");

        // 2. At timestamp 1.03s ("Và"): note 0 pops up immediately (+2 rows on 5-line staff) and word "Và" bounces up 1 row!
        a.pos = 1.03;
        let f_hit = Frame::draw(&a, 72, 36, 1.03);
        let rows_hit: Vec<String> = f_hit
            .cells
            .chunks(72)
            .map(|r| r.iter().map(|c| c.0).collect())
            .collect();
        assert!(rows_hit[va_base_y - 1].contains("Và"));
        assert!(rows_hit[va_base_y].contains("nếu") && rows_hit[va_base_y].contains("giới"));
        let note0_hit_y = (va_base_y.saturating_sub(9)..va_base_y)
            .find(|&y| {
                (5..30).any(|x| {
                    matches!(f_hit.cells[y * 72 + x].0, '♩' | '♪' | '♫' | '♬')
                        && (f_hit.cells[y * 72 + x].1 & (1 << 24)) != 0
                        && x.abs_diff(va_col) <= 4
                })
            })
            .expect("bounced active text note 0");
        assert!(note0_hit_y < note0_idle_y);

        // Verify slow step-by-step descent (never hovers, immediately glides down across sustain)
        a.pos = 1.25;
        let f_mid = Frame::draw(&a, 72, 36, 1.25);
        let note0_mid_y = (va_base_y.saturating_sub(9)..va_base_y)
            .find(|&y| {
                (5..30).any(|x| {
                    matches!(f_mid.cells[y * 72 + x].0, '♩' | '♪' | '♫' | '♬')
                        && x.abs_diff(va_col) <= 4
                })
            })
            .expect("mid-fall text note 0");
        assert!(
            note0_hit_y < note0_mid_y && note0_mid_y <= note0_idle_y,
            "note should immediately start descending: hit={note0_hit_y}, mid={note0_mid_y}, idle={note0_idle_y}"
        );

        // Verify strict 5-line, 3-line, and 1-line staff sizes & all 4 distinct note icon sizes
        for (sz, expected_lines) in [(0u64, 5usize), (1u64, 3usize), (2u64, 1usize)] {
            a.cfg["staff_size"] = sz.into();
            a.cfg["staff_rows"] = 1.into();
            let f_sz = Frame::draw(&a, 72, 36, 0.2);
            let cnt = f_sz
                .cells
                .chunks(72)
                .filter(|r| r.iter().any(|c| c.0 == '╟') && r.iter().any(|c| c.0 == '╢'))
                .count();
            assert_eq!(cnt, expected_lines, "staff_size={sz} line count mismatch");
        }
        // Verify 4-staff mode renders all 4 distinct staff frames even on compact 52x26 window!
        a.cfg["staff_rows"] = 4.into();
        a.cfg["staff_size"] = 0.into();
        let f_four_small = Frame::draw(&a, 52, 26, 0.2);
        let clef_count_52 = f_four_small
            .cells
            .chunks(52)
            .filter(|r| r.iter().take(5).any(|c| c.0 == '♫'))
            .count();
        assert_eq!(
            clef_count_52, 4,
            "4-staff mode on 52x26 must render 4 staff frames"
        );
        // Verify lyric STILL bounces up even in tight 4-staff 52x26 mode!
        a.pos = 0.2;
        let f_four_idle = Frame::draw(&a, 52, 26, 0.2);
        let rows_four_idle: Vec<String> = f_four_idle
            .cells
            .chunks(52)
            .map(|r| r.iter().map(|c| c.0).collect())
            .collect();
        let va_y_52 = rows_four_idle
            .iter()
            .position(|r| r.contains("Và"))
            .expect("Và baseline in 4-staff 52x26");
        a.pos = 1.03;
        let f_four_hit = Frame::draw(&a, 52, 26, 1.03);
        let rows_four_hit: Vec<String> = f_four_hit
            .cells
            .chunks(52)
            .map(|r| r.iter().map(|c| c.0).collect())
            .collect();
        assert!(
            rows_four_hit[va_y_52 - 1].contains("Và"),
            "lyric must still bounce up in 4-staff 52x26 mode"
        );
        // Verify 4-staff x 5-line renders all 20 staff lines on 72x36 with compact footer!
        let f_four_72 = Frame::draw(&a, 72, 36, 0.2);
        let staff_lines_72 = f_four_72
            .cells
            .chunks(72)
            .filter(|r| r.iter().any(|c| c.0 == '╟') && r.iter().any(|c| c.0 == '╢'))
            .count();
        assert_eq!(
            staff_lines_72, 20,
            "4-staff x 5-line on 72x36 must render all 20 staff lines"
        );

        // Verify all 4 note sizes strictly use ONLY ♩ ♪ ♫ ♬ (never dots or box-drawing notes)
        a.cfg["staff_rows"] = 1.into();
        a.cfg["staff_size"] = 0.into();
        for ns in 0u64..=3 {
            a.cfg["note_size"] = ns.into();
            let f_n = Frame::draw(&a, 72, 36, 0.2);
            assert!(
                f_n.cells
                    .iter()
                    .any(|c| matches!(c.0, '♩' | '♪' | '♫' | '♬')),
                "note_size={ns} must render text musical notes"
            );
            let interior_has_box_notes = (2..20)
                .any(|y| (5..68).any(|x| matches!(f_n.cells[y * 72 + x].0, '╭' | '╮' | '╒' | '╕')));
            assert!(
                !interior_has_box_notes,
                "note_size={ns} must not draw box-drawing notes"
            );
        }
        // note_size 3 renders 2-cell pairs of ♩ ♪ ♫ ♬
        a.cfg["note_size"] = 3.into();
        let f_n3 = Frame::draw(&a, 72, 36, 0.2);
        let pair_found = (0..f_n3.cells.len().saturating_sub(1)).any(|i| {
            matches!(f_n3.cells[i].0, '♩' | '♪' | '♫' | '♬')
                && matches!(f_n3.cells[i + 1].0, '♩' | '♪' | '♫' | '♬')
        });
        assert!(pair_found, "note_size=3 should render 2-cell note pairs");

        a.cfg["note_size"] = 1.into();
        a.cfg["staff_size"] = 0.into();
        a.cfg["staff_rows"] = 1.into();

        // 3. Verify 1-staff & 2-staff modes, compact 3-line mode, and zero word collision across all 5 sizes
        let mut a2 = App::new(tmp.clone());
        std::fs::write(
            song_dir.join("test-staff.lrc"),
            "[00:01.00]<00:01.00>tim <00:01.40>anh <00:01.80>mỗi <00:02.20>giây <00:02.60>• <00:03.00>Một <00:03.40>niềm <00:03.80>tin <00:04.20>đã <00:04.60>mất<00:05.00>",
        )
        .unwrap();
        a2.lines = library::lyrics(&mp3, &tmp.join("music"));
        a2.score = library::Score::from_lyrics(&a2.lines);
        assert!(a2.score.notes.iter().all(|n| n.lyric != "•"));
        a2.menu = Menu::Closed;
        a2.cfg["staff_on"] = true.into();
        a2.cfg["staff_rows"] = 2.into();
        a2.pos = 0.2;
        for &(tw, th, _) in app::WINDOW_SIZES {
            let f = Frame::draw(&a2, tw as usize, th as usize, 0.2);
            let txt: String = f.cells.iter().map(|c| c.0).collect();
            assert!(!txt.contains("mỗigiây"), "words touched at {tw}x{th}");
            assert!(!txt.contains("Mộtniềm"), "words touched at {tw}x{th}");
            assert!(!txt.contains("tinđã"), "words touched at {tw}x{th}");
            assert!(!txt.contains("[-]"), "old offset buttons should be removed");
            assert!(!txt.contains("[K:"), "old K button should be removed");
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn search_queue_presets_and_volume_ui() {
        let tmp = std::env::temp_dir().join(format!("ux-test-{}", std::process::id()));
        let music = tmp.join("music");
        std::fs::create_dir(&tmp).unwrap();
        std::fs::create_dir(&music).unwrap();
        for name in ["Mua Thu Ha Noi", "Dem Sao Bang"] {
            std::fs::write(music.join(format!("{name}.mp3")), []).unwrap();
        }
        assert_eq!(
            library::fold_vi("Mùa Thu Và Đêm Sao Băng"),
            "mua thu va dem sao bang"
        );
        let mut a = App::new(tmp.clone());
        a.menu = Menu::Songs;
        for ch in "dem sao".chars() {
            a.action(Action::SearchInput(ch));
        }
        assert_eq!(a.filtered_songs().len(), 1);
        a.action(Action::Back);
        assert!(a.song_query.is_empty());
        assert_eq!(a.filtered_songs().len(), 2);

        a.cursor = 3;
        a.action(Action::ToggleSongLike(None));
        assert!(a.is_song_liked(1));
        a.action(Action::ToggleQueue(None));
        assert_eq!(a.queue, vec![1]);

        // Volume slider was removed per UI cleanup; verify keyboard/scroll volume adjustment still works
        a.menu = Menu::Closed;
        a.action(Action::Volume(1.0));
        assert_eq!(a.num("volume"), 1.0);

        // Test presets 1..5 and Caps-Lock key handling
        a.action(Action::Preset(0));
        assert_eq!(a.cfg["border_id"], "vu_meter");
        handle_key(
            &mut a,
            KeyEvent::new(KeyCode::Char('A'), KeyModifiers::SHIFT),
        );
        assert!(a.auto_mix());
        handle_key(
            &mut a,
            KeyEvent::new(KeyCode::Char('?'), KeyModifiers::NONE),
        );
        assert!(a.show_help);
        let help_frame = Frame::draw(&a, 52, 26, 0.5);
        assert!(help_frame
            .cells
            .iter()
            .map(|c| c.0)
            .collect::<String>()
            .contains("PHÍM TẮT"));
        handle_key(&mut a, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(!a.show_help);

        // Test live preview & category filter in Menu::Effects
        a.menu = Menu::Effects;
        a.cursor = 1;
        for _ in 0..catalog::EFFECT_CATS.len() {
            let f = Frame::draw(&a, 52, 26, 0.8);
            assert!(f
                .cells
                .iter()
                .map(|c| c.0)
                .collect::<String>()
                .contains("Xem trước:"));
            a.action(Action::Right);
        }

        for file in [
            "music/Mua Thu Ha Noi.mp3",
            "music/Dem Sao Bang.mp3",
            "config.json",
            "favorites.txt",
        ] {
            let _ = std::fs::remove_file(tmp.join(file));
        }
        let _ = std::fs::remove_dir(music);
        let _ = std::fs::remove_dir(tmp);
    }
    #[test]
    fn all_styles() {
        let mut a = App::new(root());
        a.extended = true;
        a.menu = Menu::Closed;
        assert_eq!(
            (
                catalog::EFFECTS.len(),
                catalog::BORDER_EFFECTS.len(),
                catalog::SNOW_EFFECTS.len()
            ),
            (50, 18, 13)
        );
        for (i, style) in catalog::EFFECTS.iter().enumerate() {
            a.cfg["effect_id"] = style.0.into();
            a.cfg["border_id"] = catalog::BORDER_EFFECTS[i % 18].0.into();
            a.cfg["snow_id"] = catalog::SNOW_EFFECTS[i % 13].0.into();
            for &(w, h) in &[(0, 0), (32, 13), (52, 26), (72, 36)] {
                a.pos = a.lines.first().map_or(0., |l| l.at + 0.5);
                let frame = Frame::draw(&a, w, h, 1.);
                assert!(frame.ansi(Some(&frame)).is_empty());
            }
        }
    }
}
