//! Render a repeatable sample into a hidden back buffer, excluding monitor vsync.
use super::*;
use eframe::glow::{self, HasContext};

pub fn run() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([480., 840.])
            .with_visible(false)
            .with_active(false),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    struct Finished;
    impl eframe::App for Finished {
        fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
    eframe::run_native(
        "Glass benchmark",
        options,
        Box::new(|cc| {
            let gl = cc.gl.as_ref().ok_or("OpenGL unavailable")?;
            measure(gl)?;
            Ok(Box::new(Finished))
        }),
    )
}

fn measure(gl: &Arc<glow::Context>) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    const SIZE: [u32; 2] = [405, 720];
    let dir = env::temp_dir().join(format!("glass-bench-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let sample = dir.join("sample.lrc");
    fs::write(
        &sample,
        "[00:00.00]Một hai ba bốn năm sáu bảy tám\n[00:03.00]Chín mười mười một mười hai mười ba",
    )?;
    let ctx = egui::Context::default();
    let mut studio = Studio::new(&ctx, App::new(dir.clone()));
    let a = &mut studio.app;
    a.lines = music::library::lyrics(&dir.join("sample.mp3"), &dir);
    a.score = music::library::Score::from_lyrics(&a.lines);
    fs::remove_file(sample)?;
    a.cfg["window_aspect"] = "9:16".into();
    a.cfg["staff_on"] = true.into();
    a.cfg["staff_rows"] = 3.into();
    a.cfg["theme"] = "Ruby Noir".into();
    a.cfg["lyric_font"] = "Be Vietnam Pro SemiBold".into();
    a.cfg["studio_bg"] = 1.into();
    studio.post = Some(Arc::new(post::Gpu::new(gl)?));
    studio.backdrop = Some(Arc::new(glass::Backdrop::new(gl)?));
    let mut renderer = eframe::egui_glow::Painter::new(gl.clone(), "", None, false)?;
    println!(
        "OpenGL {} 405x720, frame times including glFinish",
        unsafe { gl.get_parameter_string(glow::RENDERER) }
    );
    let mode = env::args_os().nth(2);
    let capture = mode.as_deref() == Some(std::ffi::OsStr::new("--capture-ui"));
    let classic = mode.as_deref() == Some(std::ffi::OsStr::new("--capture"));
    'quality: for quality in [1, 0, 2, 3] {
        studio.app.cfg["studio_quality"] = quality.into();
        for (rate, fps) in [(1, 60), (2, 90), (3, 120), (4, 144)] {
            studio.app.cfg["studio_rate"] = rate.into();
            let mut times = Vec::new();
            for i in 0..68 {
                let t = (i as f32 / fps as f32) % 5.;
                studio.app.menu = if i % 4 == 0 { Menu::Home } else { Menu::Closed };
                studio.app.pos = t;
                if capture {
                    studio.app.cfg["reduce_motion"] = true.into();
                    studio.app.cfg["staff_on"] = (i != 6).into();
                    studio.options = i >= 7;
                    studio.settings_tab = if i < 24 { stage::Tab::Staff } else { stage::Tab::Lyrics };
                    if i >= 6 { studio.app.menu = Menu::Closed; studio.app.pos = 1.36; }
                }
                let start = Instant::now();
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(405., 720.))),
                        predicted_dt: 1. / fps as f32,
                        ..Default::default()
                    },
                    |ui| studio.render(ui),
                );
                let meshes = ctx.tessellate(out.shapes, out.pixels_per_point);
                renderer.clear(SIZE, [0., 0., 0., 1.]);
                renderer.paint_and_update_textures(
                    SIZE,
                    out.pixels_per_point,
                    &meshes,
                    &mut out.textures_delta,
                );
                unsafe {
                    gl.finish();
                }
                if capture && matches!(i, 4 | 5 | 6 | 23 | 39) || classic && quality == 1 && rate == 1 && matches!(i,4|5) {
                    let mut pixels = vec![0u8; 405 * 720 * 4];
                    unsafe {
                        gl.read_pixels(
                            0,
                            0,
                            405,
                            720,
                            glow::BGRA,
                            glow::UNSIGNED_BYTE,
                            glow::PixelPackData::Slice(Some(&mut pixels)),
                        );
                    }
                    let prefix = if capture { "glass-ui" } else { "preview" };
                    fs::write(format!("target/{prefix}-{i}.bgra"), pixels)?;
                }
                if i >= 8 {
                    times.push(start.elapsed().as_secs_f64() * 1000.);
                }
                let error = unsafe { gl.get_error() };
                if error != glow::NO_ERROR {
                    return Err(format!("GL error {error:x}").into());
                }
                if !studio.post.as_ref().unwrap().available() {
                    return Err("Framebuffer unavailable".into());
                }
                if capture && i == 39 { break 'quality; }
            }
            times.sort_by(f64::total_cmp);
            println!(
                "quality {quality} target {fps}: median {:.2} ms, p95 {:.2} ms, budget {:.2} ms",
                times[30],
                times[56],
                1000. / fps as f64
            );
        }
    }
    renderer.destroy();
    studio.post.take().unwrap().release(gl);
    studio.backdrop.take().unwrap().release(gl);
    let _ = fs::remove_dir(dir);
    Ok(())
}
