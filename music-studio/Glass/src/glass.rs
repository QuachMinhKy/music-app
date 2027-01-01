use super::*;
use eframe::glow::{self, HasContext};
use egui::{pos2, vec2, CornerRadius, Painter};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WindowCmd {
    Minimize,
    ToggleMaximize,
    Close,
}

pub struct Backdrop {
    program: glow::Program,
    vao: glow::VertexArray,
    tint: Option<glow::UniformLocation>,
    params: Option<glow::UniformLocation>,
    bounds: Option<glow::UniformLocation>,
}

impl Backdrop {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        // Called only from the eframe creation callback with the context current.
        unsafe {
            let program = gl.create_program()?;
            let sources = [
                (
                    glow::VERTEX_SHADER,
                    "#version 330 core
                out vec2 uv;
                void main(){
                    uv = vec2(gl_VertexID == 1 ? 2.0 : 0.0, gl_VertexID == 2 ? 2.0 : 0.0);
                    gl_Position = vec4(uv*2.0-1.0,0.0,1.0);
                }",
                ),
                (glow::FRAGMENT_SHADER, include_str!("glass.frag")),
            ];
            for (kind, src) in sources {
                let shader = match gl.create_shader(kind) {
                    Ok(s) => s,
                    Err(e) => {
                        gl.delete_program(program);
                        return Err(e);
                    }
                };
                gl.shader_source(shader, src);
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    let e = gl.get_shader_info_log(shader);
                    gl.delete_shader(shader);
                    gl.delete_program(program);
                    return Err(e);
                }
                gl.attach_shader(program, shader);
                gl.delete_shader(shader);
            }
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                let e = gl.get_program_info_log(program);
                gl.delete_program(program);
                return Err(e);
            }
            let vao = gl
                .create_vertex_array()
                .inspect_err(|_| gl.delete_program(program))?;
            Ok(Self {
                program,
                vao,
                tint: gl.get_uniform_location(program, "tint"),
                params: gl.get_uniform_location(program, "params"),
                bounds: gl.get_uniform_location(program, "bounds"),
            })
        }
    }
    pub fn release(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_vertex_array(self.vao);
            gl.delete_program(self.program);
        }
    }
    pub fn paint(
        self: &Arc<Self>,
        p: &Painter,
        screen: Rect,
        rect: Rect,
        accent: Color32,
        t: f32,
        pulse: f32,
        light: f32,
    ) {
        let fx = self.clone();
        let q = rect.shrink(1.2);
        let sw = screen.width().max(1.0);
        let sh = screen.height().max(1.0);
        // Convert stage rect into OpenGL NDC (-1..1, Y up)
        let cx = ((q.center().x - screen.left()) / sw) * 2.0 - 1.0;
        let cy = 1.0 - ((q.center().y - screen.top()) / sh) * 2.0;
        let hw = (q.width() / sw).max(0.001);
        let hh = (q.height() / sh).max(0.001);
        let aspect = (q.width() / q.height().max(1.0)).clamp(0.5, 2.2);

        let callback = eframe::egui_glow::CallbackFn::new(move |_, painter| unsafe {
            let gl = painter.gl();
            gl.use_program(Some(fx.program));
            gl.bind_vertex_array(Some(fx.vao));
            gl.uniform_3_f32(
                fx.tint.as_ref(),
                accent.r() as f32 / 255.,
                accent.g() as f32 / 255.,
                accent.b() as f32 / 255.,
            );
            gl.uniform_4_f32(fx.params.as_ref(), t, pulse, light, aspect);
            gl.uniform_4_f32(fx.bounds.as_ref(), cx, cy, hw, hh);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.bind_vertex_array(None);
            gl.use_program(None);
        });
        p.add(egui::PaintCallback {
            rect: q,
            callback: Arc::new(callback),
        });
    }
}

pub fn icon(
    p: &Painter,
    paths: icons::Paths,
    center: Pos2,
    size: f32,
    color: Color32,
    fill: bool,
) {
    for path in paths {
        let mut points: Vec<_> = path
            .iter()
            .map(|&(x, y)| center + vec2(x, y) * size)
            .collect();
        if points.len() < 2 {
            continue;
        }
        let stroke = Stroke::new((size * 0.084).max(1.1), color);
        if points.len() > 3 && points.first() == points.last() {
            points.pop();
            if fill {
                p.add(egui::Shape::convex_polygon(points, color, stroke));
            } else {
                p.add(egui::Shape::closed_line(points, stroke));
            }
        } else {
            p.add(egui::Shape::line(points, stroke));
        }
    }
}

/// Liquid-Glass frosted card with multi-layer ambient shadow & diagonal specular rim lighting.
pub fn panel(p: &Painter, rect: Rect, bg: Color32, accent: Color32, radius: f32) {
    if !rect.is_positive() {
        return;
    }
    let round = (radius.round() as u8).max(4);
    let neon_col = stage::neon(accent);

    // 1. Multi-layer soft ambient shadow
    p.rect_filled(
        rect.expand(2.5).translate(vec2(0., 4.0)),
        round.saturating_add(2),
        alpha(Color32::BLACK, 0.14),
    );
    p.rect_filled(
        rect.translate(vec2(0., 2.2)),
        round,
        alpha(Color32::BLACK, 0.22),
    );

    // 2. Frosted translucent glass body (subtle vertical sheen via upper & main fill)
    let body_top = mix(bg, accent, 0.125);
    let body_bot = mix(bg, accent, 0.065);
    p.rect_filled(rect, round, alpha(body_bot, 0.86));
    let sheen_h = (rect.height() * 0.42).min(48.0);
    if sheen_h > 4.0 {
        let top_band = Rect::from_min_size(rect.min, vec2(rect.width(), sheen_h));
        p.with_clip_rect(top_band)
            .rect_filled(rect, round, alpha(body_top, 0.24));
    }

    // 3. Base neon border + diagonal top-left specular rim highlight
    p.rect_stroke(
        rect,
        round,
        Stroke::new(1.0, alpha(accent, 0.25)),
        egui::StrokeKind::Inside,
    );
    let r_in = (radius * 0.85).min(rect.width() * 0.25);
    let spec_white = mix(neon_col, Color32::WHITE, 0.68);
    // Top specular highlight tapering from top-left toward top-right
    let x_l = rect.left() + r_in;
    let x_mid = rect.left() + rect.width() * 0.52;
    let x_r = rect.right() - r_in;
    let y_t = rect.top() + 0.8;
    if x_r > x_l + 4.0 {
        p.line_segment(
            [pos2(x_l, y_t), pos2(x_mid.min(x_r), y_t)],
            Stroke::new(1.15, alpha(spec_white, 0.30)),
        );
        if x_r > x_mid {
            p.line_segment(
                [pos2(x_mid, y_t), pos2(x_r, y_t)],
                Stroke::new(1.0, alpha(neon_col, 0.16)),
            );
        }
    }
    // Left vertical specular gleam near top-left corner
    let y_l0 = rect.top() + r_in;
    let y_l1 = (rect.top() + rect.height() * 0.42).min(rect.bottom() - r_in);
    if y_l1 > y_l0 + 2.0 {
        p.line_segment(
            [pos2(rect.left() + 0.8, y_l0), pos2(rect.left() + 0.8, y_l1)],
            Stroke::new(1.0, alpha(spec_white, 0.20)),
        );
    }
}

/// Centered song title on the top neon border (NO app name), leaving clean clearance for the 3 pop-up controls on top-right.
pub fn title(
    p: &Painter,
    rect: Rect,
    a: &App,
    accent: Color32,
    t: f32,
    h: f32,
    right_limit: f32,
) -> (f32, f32) {
    let text = a
        .song()
        .map_or("Chọn bài hát", |s| s.title.as_str());
    let ink = mix(accent, Color32::WHITE, 0.80);
    let neon_col = stage::neon(accent);
    let font = FontId::new(
        (h * 0.72).clamp(11.0, 22.0),
        FontFamily::Name("Be Vietnam Pro SemiBold".into()),
    );
    let g = p.layout_no_wrap(text.into(), font, ink);

    // Keep symmetric around rect.center().x while leaving clean room for the 3 top-right LED dashes
    let dot_pad = h * 0.55 + 5.0;
    let max_half = ((right_limit - rect.center().x) - dot_pad)
        .min(rect.width() * 0.39)
        .max(28.0);
    let w = g.size().x.min(max_half * 2.0);
    let center = pos2(rect.center().x, rect.top() + h * 0.58);
    let clip = Rect::from_center_size(center, vec2(w + 2., h * 1.28));
    let extra = (g.size().x - w).max(0.);
    let travel = extra / (h * 1.1).max(1.0);
    let phase = (t % (2. * travel + 4.) - travel - 2.).abs();
    let x = (travel + 1. - phase).max(0.).min(travel) * h * 1.1;
    p.with_clip_rect(clip)
        .galley(center - vec2(w * 0.5 + x, g.size().y * 0.5), g, ink);

    let gap = w * 0.5 + h * 0.58;
    for side in [-1., 1.] {
        let at = center + vec2(side * gap, 0.);
        p.circle_filled(at, h * 0.17, alpha(neon_col, 0.22));
        p.circle_filled(at, h * 0.082, neon_col);
    }
    (center.x - gap - h * 0.36, center.x + gap + h * 0.36)
}

/// Mechanical ease-in-out curve like a motorized pop-up phone camera.
#[inline]
fn motor_curve(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x < 0.5 {
        2.0 * x * x
    } else {
        1.0 - (-2.0 * x + 2.0).powi(2) * 0.5
    }
}

/// Compute the 3 top-right slot X centers and fixed housing width for the pop-up camera window buttons.
pub fn popup_slot_centers(grid_rect: Rect) -> ([f32; 3], f32, f32) {
    let q = grid_rect.shrink(1.2);
    let corner = (q.width().min(q.height()) * 0.045).min(26.0);
    let mod_w = (q.width() * 0.042).clamp(15.5, 20.0);
    let step = mod_w + 4.0;
    let right_cx = q.right() - corner.max(10.0) - mod_w * 0.5 - 2.0;
    let centers = [right_cx - step * 2.0, right_cx - step, right_cx];
    (centers, mod_w, q.top() + 0.4)
}

/// Render & interact with the 3 "Camera thò thụt" (motorized upward pop-up) LED window control buttons.
/// In normal floating window mode (`!maximized`), hovering a dash slides that camera module UPWARD
/// ABOVE the top edge of the app (`slot_y - rise .. slot_y`), while Win32 `SetWindowRgn` dynamically
/// shapes the OS window tightly to `chassis U rising_tabs` so there is ZERO outer transparent border!
pub fn popup_window_controls(
    ctx: &egui::Context,
    p: &Painter,
    screen: Rect,
    grid_rect: Rect,
    bg: Color32,
    accent: Color32,
    pulse: f32,
    dt: f32,
    maximized: bool,
    os_cursor: Option<Pos2>,
    lifts: &mut [f32; 3],
) -> (Option<WindowCmd>, [Option<Rect>; 3], bool) {
    let (centers, mod_w, slot_y) = popup_slot_centers(grid_rect);
    let max_rise = (mod_w * 1.02).clamp(16.5, 19.5);
    let neon_col = stage::neon(accent);
    let bright_core = mix(neon_col, Color32::WHITE, 0.78);

    let (egui_pos, clicked, down) = ctx.input(|i| {
        (
            i.pointer.hover_pos().or(i.pointer.interact_pos()),
            i.pointer.primary_clicked(),
            i.pointer.primary_down(),
        )
    });
    let hover_pos = os_cursor.or(egui_pos);

    let cmds = [
        WindowCmd::Minimize,
        WindowCmd::ToggleMaximize,
        WindowCmd::Close,
    ];
    let mut triggered = None;
    let mut any_hovered = false;
    let mut tab_rects = [None; 3];
    let upward = !maximized && (slot_y - screen.top()) >= 14.0;

    for i in 0..3 {
        let cx = centers[i];
        let half_w = mod_w * 0.5;

        let hit_rect = if upward {
            // When retracted, top trigger starts at slot_y - 2.0 (right on the flush LED dash);
            // once rising, hitbox expands upward with the rising tab so the cursor can follow it up!
            let cur_rise = motor_curve(lifts[i]) * max_rise;
            Rect::from_min_max(
                pos2(cx - half_w - 2.2, (slot_y - cur_rise - 3.0).max(screen.top())),
                pos2(cx + half_w + 2.2, slot_y + 10.5),
            )
        } else {
            Rect::from_min_max(
                pos2(cx - half_w - 2.2, screen.top()),
                pos2(cx + half_w + 2.2, slot_y + max_rise + 5.0),
            )
        };
        let over = hover_pos.is_some_and(|pos| hit_rect.contains(pos));
        if over {
            any_hovered = true;
            if clicked {
                triggered = Some(cmds[i]);
            }
        }

        let rate_up = 5.4;
        let rate_dn = 4.6;
        lifts[i] = (lifts[i] + if over { dt * rate_up } else { -dt * rate_dn }).clamp(0.0, 1.0);
        let u = motor_curve(lifts[i]);
        let press_sink = if over && down { 1.5 } else { 0.0 };
        let rise = (u * max_rise - press_sink).max(0.0);

        let left = cx - half_w;
        let right = cx + half_w;

        if rise > 0.25 {
            if upward {
                let top_y = (slot_y - rise).max(screen.top());
                // Report physical bounding rect (including 2px LED border glow margin) for Win32 SetWindowRgn!
                tab_rects[i] = Some(Rect::from_min_max(
                    pos2(left - 2.0, (top_y - 2.0).max(screen.top())),
                    pos2(right + 2.0, slot_y + 8.0),
                ));

                // Strictly clipped at `y <= slot_y + 0.5` so the module emerges UPWARD out of the top border slot!
                let clip_rect = Rect::from_min_max(
                    pos2(left - 10.0, screen.top()),
                    pos2(right + 10.0, slot_y + 0.5),
                );
                let cp = p.with_clip_rect(clip_rect);
                let mod_rect = Rect::from_min_max(pos2(left, top_y), pos2(right, slot_y + 6.0));
                let top_round = CornerRadius {
                    nw: 5,
                    ne: 5,
                    sw: 0,
                    se: 0,
                };

                cp.rect_filled(mod_rect.expand(1.2), top_round, alpha(neon_col, 0.26 * u));
                cp.rect_filled(mod_rect, top_round, alpha(mix(bg, neon_col, 0.17), 0.98));
                cp.rect_stroke(
                    mod_rect,
                    top_round,
                    Stroke::new(1.45, alpha(neon_col, 0.98)),
                    egui::StrokeKind::Inside,
                );

                let ic = pos2(cx, top_y + max_rise * 0.54);
                draw_cam_icon(&cp, i, ic, mod_w, maximized, bg, neon_col, bright_core);
            } else {
                let clip_rect = Rect::from_min_max(
                    pos2(left - 10.0, slot_y - 0.5),
                    pos2(right + 10.0, (slot_y + max_rise + 12.0).min(screen.bottom())),
                );
                let cp = p.with_clip_rect(clip_rect);
                let bot_y = slot_y + rise;
                let mod_rect = Rect::from_min_max(pos2(left, slot_y - 6.0), pos2(right, bot_y));
                let bot_round = CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: 5,
                    se: 5,
                };

                cp.rect_filled(mod_rect.expand(1.4), bot_round, alpha(neon_col, 0.25 * u));
                cp.rect_filled(mod_rect, bot_round, alpha(mix(bg, neon_col, 0.17), 0.98));
                cp.rect_stroke(
                    mod_rect,
                    bot_round,
                    Stroke::new(1.45, alpha(neon_col, 0.98)),
                    egui::StrokeKind::Inside,
                );

                let ic = pos2(cx, bot_y - max_rise * 0.52);
                draw_cam_icon(&cp, i, ic, mod_w, maximized, bg, neon_col, bright_core);
            }
        }

        // Leading Cap LED Strip (`—`)
        let cap_y = if upward { slot_y - rise } else { slot_y + rise };
        let cap_half = (half_w * 0.66).max(4.8);
        let halo_alpha = 0.22 + 0.12 * pulse + 0.18 * u;
        p.line_segment(
            [pos2(cx - cap_half - 1.0, cap_y), pos2(cx + cap_half + 1.0, cap_y)],
            Stroke::new(3.8, alpha(neon_col, halo_alpha)),
        );
        p.line_segment(
            [pos2(cx - cap_half, cap_y), pos2(cx + cap_half, cap_y)],
            Stroke::new(2.0, alpha(neon_col, 0.97)),
        );
        p.line_segment(
            [pos2(cx - cap_half + 0.8, cap_y), pos2(cx + cap_half - 0.8, cap_y)],
            Stroke::new(0.95, alpha(bright_core, 0.96)),
        );

        if rise > 0.5 {
            p.line_segment(
                [pos2(left - 0.8, slot_y), pos2(right + 0.8, slot_y)],
                Stroke::new(1.0, alpha(neon_col, 0.44 * u)),
            );
        }
    }

    if any_hovered {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    (triggered, tab_rects, any_hovered)
}

fn draw_cam_icon(
    cp: &Painter,
    idx: usize,
    ic: Pos2,
    mod_w: f32,
    maximized: bool,
    bg: Color32,
    neon_col: Color32,
    bright_core: Color32,
) {
    let s = (mod_w * 0.175).clamp(2.9, 3.6);
    let glow_stroke = Stroke::new(2.8, alpha(neon_col, 0.34));
    let main_stroke = Stroke::new(1.45, bright_core);
    for st in [glow_stroke, main_stroke] {
        match idx {
            0 => {
                cp.line_segment([pos2(ic.x - s, ic.y), pos2(ic.x + s, ic.y)], st);
            }
            1 => {
                let r = Rect::from_center_size(ic, Vec2::splat(s * 1.85));
                if maximized {
                    let back = r.shrink(0.6).translate(vec2(1.1, -1.1));
                    let front = r.shrink(0.6).translate(vec2(-0.8, 0.8));
                    cp.rect_stroke(back, 1, st, egui::StrokeKind::Middle);
                    cp.rect_filled(front, 1, mix(bg, neon_col, 0.17));
                    cp.rect_stroke(front, 1, st, egui::StrokeKind::Middle);
                } else {
                    cp.rect_stroke(r, 1, st, egui::StrokeKind::Middle);
                }
            }
            _ => {
                cp.line_segment(
                    [pos2(ic.x - s * 0.9, ic.y - s * 0.9), pos2(ic.x + s * 0.9, ic.y + s * 0.9)],
                    st,
                );
                cp.line_segment(
                    [pos2(ic.x + s * 0.9, ic.y - s * 0.9), pos2(ic.x - s * 0.9, ic.y + s * 0.9)],
                    st,
                );
            }
        }
    }
}
