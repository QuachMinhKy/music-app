//! GPU effects use the current egui framebuffer. No pixel data is read back to the CPU.
use super::*;
use eframe::glow::{self, HasContext};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};

#[derive(Clone)]
struct Style {
    look: Look,
    quality: usize,
    family: FontFamily,
    gpu: Option<Arc<Gpu>>,
    textured: bool,
}

fn id() -> egui::Id {
    egui::Id::unique("glass_frame_style")
}

pub fn begin(ctx: &egui::Context, a: &App, look: Look, gpu: Option<Arc<Gpu>>) {
    let quality = stage::quality(a);
    let gpu = gpu.filter(|g| quality > 0 && !g.failed.load(Ordering::Relaxed));
    let textured =
        a.cfg["studio_bg"].as_u64().unwrap_or(0) != 0 && stage::value(a, "studio_light") > 0.;
    let style = Style {
        look,
        quality,
        family: stage::lyric_family(a),
        gpu,
        textured,
    };
    ctx.data_mut(|d| d.insert_temp(id(), style));
}

fn style(p: &egui::Painter) -> Style {
    p.ctx().data(|d| d.get_temp(id())).unwrap_or_else(|| Style {
        look: Look::default(),
        quality: 1,
        family: FontFamily::Proportional,
        gpu: None,
        textured: false,
    })
}

pub fn font(p: &egui::Painter, size: f32) -> FontId {
    FontId::new(size, style(p).family)
}

pub fn renderer_label(p: &egui::Painter) -> &'static str {
    let s = style(p);
    match (s.quality, s.gpu.is_some()) {
        (0, _) => "Chế độ nhẹ · không dùng Bloom GPU",
        (_, false) => "Đang dùng hiệu ứng dự phòng",
        (1, true) => "Bloom GPU · làm mờ kính khi có nền động",
        _ => "Bloom GPU · kính mờ Gaussian · viền SDF",
    }
}

pub fn halo(p: &egui::Painter) -> (usize, f32, f32) {
    let s = style(p);
    let count = if s.gpu.is_some() {
        [0, 0, 2, 4][s.quality]
    } else {
        [4, 6, 8, 8][s.quality]
    };
    let weight = if s.gpu.is_some() {
        0.075
    } else {
        0.8 / count as f32
    };
    (count, weight * s.look.glow, 0.5 + s.look.spread)
}

pub fn panel(p: &egui::Painter, rect: Rect, radius: f32) -> f32 {
    let s = style(p);
    if s.look.glass > 0. && rect.height() > 40. && (s.textured || s.quality >= 2) {
        if let Some(gpu) = s.gpu {
            gpu.paint(p, rect, Pass::Glass(radius, s.look.glass), s.quality);
        }
    }
    s.look.glass
}

pub fn bloom(p: &egui::Painter, rect: Rect, pulse: f32) {
    let s = style(p);
    if let Some(gpu) = s.gpu {
        if s.look.glow > 0. {
            gpu.paint(
                p,
                rect,
                Pass::Bloom(s.look.spread, s.look.glow * (0.25 + 0.05 * pulse)),
                s.quality,
            );
        }
    }
}

pub fn rim(
    p: &egui::Painter,
    rect: Rect,
    radius: f32,
    color: Color32,
    gaps: Option<&[(f32, f32)]>,
) {
    let s = style(p);
    let Some(gpu) = s.gpu else { return };
    if s.look.glow == 0. {
        return;
    }
    let mut skip = [-1.; 4];
    if let Some(gaps) = gaps {
        if gaps.len() == 4 {
            skip[0] = gaps[0].0 - rect.left();
            skip[1] = gaps[0].1 - rect.left();
        }
        if gaps.len() >= 3 {
            skip[2] = gaps[gaps.len() - 3].0 - rect.left();
            skip[3] = gaps[gaps.len() - 1].1 - rect.left();
        }
    }
    gpu.paint(
        p,
        rect,
        Pass::Rim(radius, color, skip, s.look.glow),
        s.quality,
    );
}

#[derive(Clone, Copy)]
enum Pass {
    Rim(f32, Color32, [f32; 4], f32),
    Glass(f32, f32),
    Bloom(f32, f32),
}

struct Scratch {
    size: [i32; 2],
    textures: [glow::Texture; 2],
    targets: [glow::Framebuffer; 2],
}

impl Scratch {
    unsafe fn create(gl: &glow::Context, size: [i32; 2]) -> Result<Self, String> {
        let mut textures = Vec::with_capacity(2);
        let mut targets = Vec::with_capacity(2);
        let result = (|| {
            for _ in 0..2 {
                let tex = gl.create_texture()?;
                textures.push(tex);
                gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                for param in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, param, glow::LINEAR as i32);
                }
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    size[0],
                    size[1],
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None),
                );
                let fbo = gl.create_framebuffer()?;
                targets.push(fbo);
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(fbo));
                gl.framebuffer_texture_2d(
                    glow::DRAW_FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    Some(tex),
                    0,
                );
                if gl.check_framebuffer_status(glow::DRAW_FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE
                {
                    return Err("Incomplete Glass framebuffer".into());
                }
            }
            Ok(Self {
                size,
                textures: [textures[0], textures[1]],
                targets: [targets[0], targets[1]],
            })
        })();
        if result.is_err() {
            for fb in targets {
                gl.delete_framebuffer(fb);
            }
            for tex in textures {
                gl.delete_texture(tex);
            }
        }
        result
    }

    unsafe fn release(self, gl: &glow::Context) {
        for fb in self.targets {
            gl.delete_framebuffer(fb);
        }
        for tex in self.textures {
            gl.delete_texture(tex);
        }
    }
}

pub struct Gpu {
    shader: glass::Backdrop,
    mode: Option<glow::UniformLocation>,
    params: Option<glow::UniformLocation>,
    bounds: Option<glow::UniformLocation>,
    tint: Option<glow::UniformLocation>,
    gaps: Option<glow::UniformLocation>,
    scratch: Mutex<Option<Scratch>>,
    failed: AtomicBool,
}

impl Gpu {
    pub fn available(&self) -> bool {
        !self.failed.load(Ordering::Relaxed)
    }

    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        let shader = glass::Backdrop::compile(gl, include_str!("post.frag"))?;
        let loc = |name| unsafe { gl.get_uniform_location(shader.program, name) };
        Ok(Self {
            mode: loc("mode"),
            params: loc("params"),
            bounds: loc("bounds"),
            tint: loc("tint"),
            gaps: loc("gaps"),
            shader,
            scratch: Mutex::new(None),
            failed: AtomicBool::new(false),
        })
    }

    pub fn release(&self, gl: &glow::Context) {
        if let Some(buffers) = self.scratch.lock().unwrap().take() {
            unsafe {
                buffers.release(gl);
            }
        }
        self.shader.release(gl);
    }

    fn paint(self: &Arc<Self>, p: &egui::Painter, rect: Rect, pass: Pass, quality: usize) {
        let gpu = self.clone();
        let callback = eframe::egui_glow::CallbackFn::new(move |info, painter| unsafe {
            let gl = painter.gl();
            let vp = info.viewport_in_pixels();
            let (x, y, w, h) = (vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px);
            if w < 1 || h < 1 || gpu.failed.load(Ordering::Relaxed) {
                return;
            }
            gl.use_program(Some(gpu.shader.program));
            gl.bind_vertex_array(Some(gpu.shader.vao));
            let draw = |mode, a, b, c, d| {
                gl.uniform_1_i32(gpu.mode.as_ref(), mode);
                gl.uniform_4_f32(gpu.params.as_ref(), a, b, c, d);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
            };
            if let Pass::Rim(radius, ink, gaps, gain) = pass {
                gl.uniform_4_f32_slice(gpu.gaps.as_ref(), &gaps);
                gl.uniform_3_f32(
                    gpu.tint.as_ref(),
                    ink.r() as f32 / 255.,
                    ink.g() as f32 / 255.,
                    ink.b() as f32 / 255.,
                );
                draw(0, rect.width(), rect.height(), radius, gain);
            } else {
                // Allocate once per display size, then reuse for the deck, menu and bloom.
                let divisor = [4, 4, 3, 2][quality];
                let size = info
                    .screen_size_px
                    .map(|n| (n as i32 + divisor - 1) / divisor);
                let mut guard = gpu.scratch.lock().unwrap();
                gl.active_texture(glow::TEXTURE0);
                if guard.as_ref().map(|s| s.size) != Some(size) {
                    if let Some(old) = guard.take() {
                        old.release(gl);
                    }
                    match Scratch::create(gl, size) {
                        Ok(s) => *guard = Some(s),
                        Err(_) => gpu.failed.store(true, Ordering::Relaxed),
                    }
                }
                if let Some(s) = guard.as_ref() {
                    let rw = ((w + divisor - 1) / divisor).min(size[0]);
                    let rh = ((h + divisor - 1) / divisor).min(size[1]);
                    let (tw, th) = (size[0] as f32, size[1] as f32);
                    gl.disable(glow::SCISSOR_TEST);
                    gl.disable(glow::BLEND);
                    gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(s.targets[0]));
                    gl.blit_framebuffer(
                        x,
                        y,
                        x + w,
                        y + h,
                        0,
                        0,
                        rw,
                        rh,
                        glow::COLOR_BUFFER_BIT,
                        glow::LINEAR,
                    );
                    gl.viewport(0, 0, rw, rh);
                    gl.uniform_4_f32(
                        gpu.bounds.as_ref(),
                        rw as f32 / tw,
                        rh as f32 / th,
                        0.5 / tw,
                        0.5 / th,
                    );
                    let (mode, spread, radius, strength) = match pass {
                        Pass::Glass(r, opacity) => (2, 4., r, opacity),
                        Pass::Bloom(width, gain) => (1, 1.4 + width * 5., 0., gain),
                        _ => unreachable!(),
                    };
                    let stride = (spread * info.pixels_per_point / divisor as f32).max(0.65);
                    gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(s.targets[1]));
                    gl.bind_texture(glow::TEXTURE_2D, Some(s.textures[0]));
                    draw(mode, stride / tw, 0., 0., 0.);
                    gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(s.targets[0]));
                    gl.bind_texture(glow::TEXTURE_2D, Some(s.textures[1]));
                    draw(3, 0., stride / th, 0., 0.);
                    gl.enable(glow::BLEND);
                    gl.enable(glow::SCISSOR_TEST);
                    gl.viewport(x, y, w, h);
                    gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, painter.intermediate_fbo());
                    gl.bind_texture(glow::TEXTURE_2D, Some(s.textures[0]));
                    draw(mode + 3, rect.width(), rect.height(), radius, strength);
                } else {
                    gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, painter.intermediate_fbo());
                }
                gl.bind_texture(glow::TEXTURE_2D, None);
            }
            gl.bind_vertex_array(None);
            gl.use_program(None);
        });
        p.add(egui::PaintCallback {
            rect,
            callback: Arc::new(callback),
        });
    }
}
