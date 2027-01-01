use super::*;
use eframe::glow::{self, HasContext};
use egui::{pos2, vec2, Painter};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WindowCmd {
    Minimize,
    ToggleMaximize,
    Close,
}

pub struct Backdrop {
    pub(super) program: glow::Program,
    pub(super) vao: glow::VertexArray,
    tint: Option<glow::UniformLocation>,
    params: Option<glow::UniformLocation>,
    bounds: Option<glow::UniformLocation>,
}

impl Backdrop {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        Self::compile(gl, include_str!("glass.frag"))
    }
    pub(super) fn compile(gl: &glow::Context, fragment: &str) -> Result<Self, String> {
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
                (glow::FRAGMENT_SHADER, fragment),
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
        let q = chassis(rect);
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
    let clarity = post::panel(p, rect, radius);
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
    p.rect_filled(rect, round, alpha(body_bot, 1. - clarity * 0.52));
    let sheen_h = (rect.height() * 0.42).min(48.0);
    if sheen_h > 4.0 {
        let top_band = Rect::from_min_size(rect.min, vec2(rect.width(), sheen_h));
        p.with_clip_rect(top_band)
            .rect_filled(rect, round, alpha(body_top, 0.30 - clarity * 0.12));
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
    post::rim(p, rect, radius, accent, None);
    if let Some(mouse) = p.ctx().input(|i| i.pointer.hover_pos()).filter(|m| rect.contains(*m)) {
        let cx = mouse.x.clamp(x_l.min(x_r), x_r.max(x_l));
        let range = (rect.width() * 0.22).min(105.);
        let intensity = (1. - (mouse.y - rect.top()) / rect.height()).powi(2);
        for i in 0..16 {
            let offset = (i as f32 - 7.5) / 8.;
            let x = cx + range * offset;
            let from = (x - range / 16.).max(x_l);
            let to = (x + range / 16.).min(x_r);
            if to > from {
                p.line_segment([pos2(from,y_t),pos2(to,y_t)],
                    Stroke::new(1.7, alpha(spec_white, intensity * 0.44 * (1. - offset.abs()))));
            }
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

// Center the visible ink, including accents, independently of font line spacing.
fn centered_ink(g: &egui::Galley, center: Pos2) -> Pos2 {
    center - g.mesh_bounds.center().to_vec2()
}

pub fn bloom(p: &Painter, at: Pos2, g: &Arc<egui::Galley>, color: Color32, radius: f32) {
    let (samples, strength, scale) = post::halo(p);
    if samples == 0 || strength <= 0. { return; }
    for i in 0..samples {
        let delta = Vec2::angled(i as f32 * std::f32::consts::TAU / samples as f32);
        p.galley_with_override_text_color(at + delta * (radius * scale), g.clone(), alpha(color, strength));
    }
}

#[derive(Default)]
pub struct MenuMotion {
    previous: Option<Menu>,
    groups: [bool; 5],
    changed: f32,
    direction: f32,
    pub progress: f32,
    pub last_panel: Option<Rect>,
    pub last_lines: Vec<music::view::MenuText>,
    scroll_at: f32,
    last_selection: Option<(usize, usize)>,
}

impl MenuMotion {
    pub fn update(&mut self, a: &App, time: f32) {
        let groups = a.home_groups();
        let fold = a.menu == Menu::Home && self.groups != groups;
        if self.previous != Some(a.menu) || fold {
            self.direction = if fold && self.groups > groups { -1. } else { 1. };
            self.changed = time;
            self.scroll_at = time;
            self.groups = groups;
            self.previous = Some(a.menu);
        }
        let t = ((time - self.changed) / 0.16).clamp(0., 1.);
        self.progress = if a.on("reduce_motion") { 1. } else { 1. - (1. - t).powi(3) };
    }

    pub fn offset(&self, height: f32) -> Vec2 {
        vec2(0., (1. - self.progress) * height * 0.42 * self.direction)
    }

    pub fn scrollbar(&mut self, p: &Painter, frame: &Frame, origin: Pos2, cell: Vec2, time: f32, accent: Color32) {
        let Some((first,count,start,total)) = frame.menu_scroll else { return; };
        let x = origin.x + (frame.w as f32 - 2.12) * cell.x;
        let y = origin.y + first as f32 * cell.y;
        let height = count as f32 * cell.y;
        let selection = Some((frame.selected_row.unwrap_or(0), start));
        if self.last_selection != selection || p.ctx().input(|i| i.pointer.hover_pos().is_some_and(|m| (m.x-x).abs() < 24.)) {
            self.last_selection = selection;
            self.scroll_at = time;
        }
        let visibility = ((self.scroll_at + 1.45 - time) / 0.35).clamp(0., 1.);
        if visibility == 0. { return; }
        let length = (height * count as f32 / total as f32).max(10.).min(height);
        let top = y + (height-length) * start as f32 / (total-count) as f32;
        p.rect_filled(Rect::from_min_size(pos2(x-1.5,top),vec2(3.,length)),2,
                      alpha(stage::neon(accent),0.70*visibility));
    }
}

pub fn menu_line(p: &Painter, line: &music::view::MenuText, origin: Pos2, cell: Vec2,
                 accent: Color32, selected: bool) {
    use music::view::MenuTextKind::*;
    let h = cell.y;
    let left = origin.x + 2.3 * cell.x;
    let right = origin.x + (line.end as f32 - 0.3) * cell.x;
    let y = origin.y + (line.row as f32 + 0.5) * h;
    let center = pos2((left + right) * 0.5, y);
    let neon = stage::neon(accent);
    let (size, ink) = match line.kind {
        Heading => (1.22, mix(neon, Color32::WHITE, 0.82)),
        Caption | Navigation => (0.88, mix(accent, Color32::WHITE, 0.65)),
        Group => (0.94, mix(neon, Color32::WHITE, 0.34)),
        Item | Setting => (0.94, mix(accent, Color32::WHITE, if selected { 0.98 } else { 0.76 })),
    };
    let row = matches!(line.kind, Item | Setting | Group);
    let indent = if row { cell.x * 1.7 } else { 0. };
    let mut width = (right - left - indent).max(1.);
    let layout = |text: &str, width: f32, ink| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.into(), post::font(p, h * size), ink);
        job.wrap.max_width = width.max(1.);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        p.layout_job(job)
    };
    let mut label = line.text.as_str();
    if let (Setting, Some((name, value))) = (line.kind, label.split_once(": ")) {
        label = name;
        let value_ink = mix(neon, Color32::WHITE, 0.44);
        let value = layout(value, width * 0.44, value_ink);
        let mut at = centered_ink(&value, center);
        at.x = right - value.mesh_bounds.right();
        width -= value.size().x + cell.x;
        p.galley(at, value, value_ink);
    }
    let g = layout(label, width, ink);
    if !g.mesh_bounds.is_positive() { return; }
    let mut at = centered_ink(&g, center);
    if row {
        at.x = left + indent - g.mesh_bounds.left();
        if line.kind == Group {
            p.galley_with_override_text_color(at + vec2(h * 0.035, 0.), g.clone(), alpha(ink, 0.46));
        }
        if selected {
            let mark = pos2(left + 0.55 * cell.x, y);
            p.circle_filled(mark, h * 0.29, alpha(neon, 0.20));
            p.circle_filled(mark, h * 0.14, mix(neon, Color32::WHITE, 0.62));
        }
    }
    if line.kind == Heading || selected {
        bloom(p, at, &g, neon, (h * 0.09).clamp(1., 3.));
    }
    p.galley(at, g, ink);
}

/// Keep the title centered while reserving space for all three window controls.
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
        .map(|s| s.title.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("Chọn bài hát");
    let neon_col = stage::neon(accent);
    let ink = mix(neon_col, Color32::WHITE, 0.55);
    let size = (h * 1.15).min(34.);
    let mut g = p.layout_no_wrap(text.into(), post::font(p, size), ink);
    if g.mesh_bounds.height() > h * 1.22 {
        g = p.layout_no_wrap(text.into(), post::font(p, size * h * 1.22 / g.mesh_bounds.height()), ink);
    }

    // Keep symmetric around rect.center().x while leaving clean room for the 3 top-right LED dashes
    let dot_pad = h * 0.94 + 1.;
    let max_half = (right_limit - rect.center().x - dot_pad).min(rect.width() * 0.39);
    if max_half <= 1. || !g.mesh_bounds.is_positive() {
        return (rect.center().x, rect.center().x);
    }
    let w = g.mesh_bounds.width().min(max_half * 2.);
    let center = pos2(rect.center().x, rect.top() + h * 0.82);
    let clip = Rect::from_center_size(center, vec2(w + 4., h * 1.6));
    let extra = (g.mesh_bounds.width() - w).max(0.);
    let travel = extra / (h * 1.1).max(1.);
    let phase = (t % (2. * travel + 4.) - travel - 2.).abs();
    let x = (travel + 1. - phase).clamp(0., travel) * h * 1.1;
    let at = centered_ink(&g, center) + vec2(extra * 0.5 - x, 0.);
    let title = p.with_clip_rect(clip);
    bloom(&title, at, &g, neon_col, h * 0.16);
    bloom(&title, at, &g, neon_col, h * 0.065);
    title.galley(at, g.clone(), ink);
    // Bright upper rim and a soft highlight sweeping across the visible title.
    let mut top = clip;
    top.max.y = center.y;
    title.with_clip_rect(top).galley_with_override_text_color(at, g.clone(), mix(ink, Color32::WHITE, 0.48));
    let shine = center + vec2(((t * 0.20).fract() - 0.5) * (w + 3. * h), 0.);
    for width in [2.4, 1.6, 0.8] {
        let band = Rect::from_center_size(shine, vec2(h * width, clip.height()));
        title.with_clip_rect(band).galley_with_override_text_color(at, g.clone(), alpha(Color32::WHITE, 0.26));
    }

    let gap = w * 0.5 + h * 0.58;
    for side in [-1., 1.] {
        let at = center + vec2(side * gap, 0.);
        p.circle_filled(at, h * 0.17, alpha(neon_col, 0.22));
        p.circle_filled(at, h * 0.082, neon_col);
    }
    (center.x - gap - h * 0.36, center.x + gap + h * 0.36)
}

pub fn chassis(grid: Rect) -> Rect {
    grid.shrink(1.2)
}

pub fn corner_radius(frame: Rect) -> f32 {
    (frame.width().min(frame.height()) * 0.045).clamp(0., 26.)
}

pub const TAB_RADIUS: f32 = 7.5;
pub const TAB_MARGIN: f32 = 3.5;

// A continuous U-shaped rim. Sample the same arc for all bands so the
// translucent edge, neon stroke and body stay concentric at fractional DPI.
fn tab_body(p: &Painter, rect: Rect, upward: bool, bg: Color32, neon: Color32) {
    let aa = 0.72 / p.ctx().pixels_per_point().max(0.75);
    let body = mix(bg, neon, 0.17);
    let bands = [
        (2.6, Color32::TRANSPARENT),
        (aa, alpha(neon, 0.17)),
        (-aa, mix(neon, Color32::WHITE, 0.18)),
        (-1.45, neon),
        (-1.45 - aa, body),
    ];
    let sign = if upward { 1. } else { -1. };
    let cap = if upward { rect.top() } else { rect.bottom() };
    let base = if upward { rect.bottom() } else { rect.top() };
    let radius = TAB_RADIUS.min(rect.width() * 0.45).min(rect.height() * 0.95);
    let mut mesh = egui::Mesh::default();
    let stride = bands.len() as u32;
    let mut section = |center: Pos2, normal: Vec2| {
        let next = mesh.vertices.len() as u32;
        for (offset, ink) in bands {
            mesh.colored_vertex(center + normal * (radius + offset), ink);
        }
        if next != 0 {
            for k in next..next + stride - 1 {
                mesh.add_triangle(k - stride, k, k + 1);
                mesh.add_triangle(k - stride, k + 1, k + 1 - stride);
            }
        }
    };
    let left = rect.left() + radius;
    let right = rect.right() - radius;
    section(pos2(left, base), vec2(-1., 0.));
    for (x, start) in [(left, 0), (right, 16)] {
        for step in start..=start + 16 {
            let angle = step as f32 * std::f32::consts::PI / 32.;
            section(pos2(x, cap + sign * radius), vec2(-angle.cos(), -sign * angle.sin()));
        }
    }
    section(pos2(right, base), vec2(1., 0.));
    let end = mesh.vertices.len() as u32;
    for k in (2 * stride - 1..end - stride).step_by(stride as usize) {
        mesh.add_triangle(stride - 1, k, k + stride);
    }
    p.add(mesh);
}

#[test]
fn tab_edges_have_translucent_coverage() {
    let ctx = egui::Context::default();
    for scale in [1., 1.25, 1.5, 2.] {
        ctx.set_pixels_per_point(scale);
        let output = ctx.run_ui(Default::default(), |ui| {
            for up in [false, true] {
                tab_body(ui.painter(), Rect::from_min_size(pos2(5., 5.), vec2(30., 36.)),
                    up, Color32::BLACK, Color32::LIGHT_BLUE);
            }
        });
        let mut checked = 0;
        for shape in output.shapes {
            if let egui::Shape::Mesh(mesh) = shape.shape {
                assert!(mesh.is_valid());
                assert!(mesh.vertices.iter().any(|v| v.color.a() == 0));
                assert!(mesh.vertices.iter().any(|v| (1..255).contains(&v.color.a())));
                assert!(mesh.vertices.iter().any(|v| v.color.a() == 255));
                checked += 1;
            }
        }
        assert_eq!(checked, 2);
    }
}

#[derive(Clone, Copy, Default)]
pub struct TabMotion {
    pub lift: f32,
    velocity: f32,
    dwell: f32,
    linger: f32,
    press: f32,
    light: f32,
}

impl TabMotion {
    fn advance(&mut self, dt: f32, over: bool, sibling: bool, down: bool) {
        // Integrate in short steps to keep the spring stable at low frame rates.
        let steps = (dt * 300.).ceil().max(1.) as usize;
        let h = dt / steps as f32;
        for _ in 0..steps {
            if over {
                self.dwell += h;
                if self.dwell >= 0.04 || down || self.linger > 0. || self.lift > 0.05 {
                    self.linger = 0.12;
                }
            } else {
                self.dwell = 0.;
                self.linger = if sibling { 0. } else { (self.linger - h).max(0.) };
            }
            let open = self.linger > 0.;
            let (target, speed, damping) = if open { (1., 22., 0.70) } else { (0., 28., 1.) };
            self.velocity += h * speed * ((target - self.lift) * speed - 2. * damping * self.velocity);
            self.lift = (self.lift + h * self.velocity).clamp(0., 1.045);
            if (target - self.lift).abs() < 0.001 && self.velocity.abs() < 0.03 {
                self.lift = target;
                self.velocity = 0.;
            }
            let sink = if over && down { 1.7 } else { 0. };
            self.press += (sink - self.press) * h * 45.;
            self.light += ((over as u8 as f32) - self.light) * h * 36.;
        }
    }
}

#[test]
fn menu_heading_and_title_clear_the_frame() {
    use music::view::MenuTextKind;
    let ctx = egui::Context::default();
    setup_console_fonts(&ctx);
    let mut app = App::new(env::temp_dir().join("studio-menu-ink"));
    app.menu = Menu::Home;
    for (w, h, cols, rows) in [(360., 640., 55, 45), (800., 400., 72, 36), (500., 250., 52, 26)] {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
        let frame = Frame::draw_gui(&app, cols, rows, 0.);
        let cell = vec2(w / cols as f32, h / rows as f32);
        let _ = ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| {
            let p = ui.painter();
            app.cfg["lyric_font"] = "Manrope Bold".into();
            post::begin(&ctx, &app, Look::default(), None);
            assert_eq!(post::font(p, 15.).family, stage::lyric_family(&app));
            let (slots, width, _) = popup_slot_centers(rect);
            let limit = slots[0] - width * 0.5 - 6.;
            let (left, right) = title(p, rect, &app, Color32::LIGHT_BLUE, 0., cell.y, limit);
            assert!(right <= limit && left < right);
            assert!((left + right - w).abs() < 0.001);
            let header = frame.menu_text.iter().find(|l| l.kind == MenuTextKind::Heading).unwrap();
            assert_eq!(header.text, "MENU CHÍNH");
            assert!(frame.menu_text.iter().any(|l| l.kind == MenuTextKind::Navigation));
            menu_line(p, header, Pos2::ZERO, cell, Color32::LIGHT_BLUE, false);
            let g = p.layout_no_wrap(header.text.clone(), post::font(p, cell.y * 1.22), Color32::WHITE);
            let center = pos2(w * 0.5, cell.y * 2.5);
            let bounds = g.mesh_bounds.translate(centered_ink(&g, center).to_vec2());
            assert!(bounds.center().distance(center) < 0.01);
            assert!(bounds.top() > 1.56 * cell.y && bounds.bottom() < 3.4 * cell.y);
        });
    }
}

#[test]
fn tab_dwell_reversal_and_settling() {
    for fps in [30, 60, 144] {
        let mut tab = TabMotion::default();
        let dt = 1. / fps as f32;
        tab.advance(dt, true, false, false);
        assert_eq!(tab.lift, 0.);
        assert!(tab.light > 0.);
        let mut peak = 0_f32;
        for _ in 0..fps {
            tab.advance(dt, true, false, false);
            peak = peak.max(tab.lift);
        }
        assert!(peak > 1. && peak <= 1.045);
        assert_eq!(tab.lift, 1.);
        tab.advance(0.08, false, false, false);
        assert_eq!(tab.lift, 1.);
        tab.advance(0.04, false, true, false);
        assert!(tab.velocity < 0.);
        let before = tab.lift;
        tab.advance(0.001, true, false, false);
        assert!(tab.lift < before);
        for _ in 0..fps {
            tab.advance(dt, false, false, false);
        }
        assert_eq!(tab.lift, 0.);
    }
}

/// Compute the 3 top-right slot X centers and fixed housing width for the pop-up camera window buttons.
pub fn popup_slot_centers(grid_rect: Rect) -> ([f32; 3], f32, f32) {
    let q = chassis(grid_rect);
    let corner = corner_radius(q);
    let mod_w = (q.width() * 0.063).clamp(24.0, 30.0);
    let step = mod_w + 6.0;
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
    tabs: &mut [TabMotion; 3],
) -> (Option<WindowCmd>, [Option<Rect>; 3], bool) {
    let (centers, mod_w, slot_y) = popup_slot_centers(grid_rect);
    let max_rise = (mod_w * 1.02).clamp(25., 30.);
    let theme = stage::neon(accent);
    let breath = ctx.input(|i| (i.time * 2.5).sin() as f32);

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

    // Pick one LED even when expanded hit areas overlap.
    let half_w = mod_w * 0.5;
    let hovered = hover_pos.and_then(|pos| {
        (0..3).filter(|&i| {
            let reach = tabs[i].lift * max_rise;
            let top = if upward { slot_y - reach - 3. } else { screen.top() };
            let bottom = if upward { slot_y + 13.5 } else { slot_y + (reach + 4.).max(13.5) };
            (pos.x - centers[i]).abs() <= half_w + 2. + tabs[i].lift * 2.
                && (top..=bottom).contains(&pos.y)
        }).min_by(|&i, &j| (pos.x - centers[i]).abs().total_cmp(&(pos.x - centers[j]).abs()))
    });

    for i in 0..3 {
        let cx = centers[i];
        let over = hovered == Some(i);
        if over {
            any_hovered = true;
            if clicked {
                triggered = Some(cmds[i]);
            }
        }
        let tab = &mut tabs[i];
        tab.advance(dt, over, hovered.is_some() && !over, down);
        let u = tab.lift.min(1.);
        let rise = (tab.lift * max_rise - tab.press).max(0.);
        let tint = if i == 2 { mix(theme, Color32::from_rgb(255, 65, 88), u * u) } else { theme };
        let neon_col = mix(tint, Color32::WHITE, 0.12 * u + 0.12 * tab.light);
        let bright_core = mix(neon_col, Color32::WHITE, 0.78);
        let left = cx - half_w;
        let right = cx + half_w;

        if rise > 0.25 {
            if upward {
                let top_y = (slot_y - rise).max(screen.top());
                // Keep the binary Windows clip outside the antialiased mesh.
                tab_rects[i] = Some(Rect::from_min_max(
                    pos2(left - TAB_MARGIN, (top_y - TAB_MARGIN).max(screen.top())),
                    pos2(right + TAB_MARGIN, slot_y + 8.0),
                ));

                // Strictly clipped at `y <= slot_y + 0.5` so the module emerges UPWARD out of the top border slot!
                let clip_rect = Rect::from_min_max(
                    pos2(left - 10.0, screen.top()),
                    pos2(right + 10.0, slot_y + 0.5),
                );
                let cp = p.with_clip_rect(clip_rect);
                let mod_rect = Rect::from_min_max(pos2(left, top_y), pos2(right, slot_y + 6.0));
                tab_body(&cp, mod_rect, true, bg, neon_col);
                let ic = pos2(cx, top_y + max_rise * 0.54);
                let mut icon_layer = cp.clone();
                icon_layer.set_opacity(((u - 0.38) / 0.52).clamp(0., 1.));
                draw_cam_icon(&icon_layer, i, ic, mod_w, maximized, bg, neon_col, bright_core);
            } else {
                let clip_rect = Rect::from_min_max(
                    pos2(left - 10.0, slot_y - 0.5),
                    pos2(right + 10.0, (slot_y + max_rise + 12.0).min(screen.bottom())),
                );
                let cp = p.with_clip_rect(clip_rect);
                let bot_y = slot_y + rise;
                let mod_rect = Rect::from_min_max(pos2(left, slot_y - 6.0), pos2(right, bot_y));
                tab_body(&cp, mod_rect, false, bg, neon_col);
                let ic = pos2(cx, bot_y - max_rise * 0.52);
                let mut icon_layer = cp.clone();
                icon_layer.set_opacity(((u - 0.38) / 0.52).clamp(0., 1.));
                draw_cam_icon(&icon_layer, i, ic, mod_w, maximized, bg, neon_col, bright_core);
            }
        }

        // Leading Cap LED Strip (`—`)
        let cap_y = if upward { slot_y - rise + u } else { slot_y + rise - u };
        let cap_half = (half_w * 0.66).min(half_w - TAB_RADIUS * u + 0.5);
        let halo_alpha = 0.21 + 0.05 * breath + 0.12 * pulse + 0.18 * u + 0.20 * tab.light;
        let slot = [pos2(left - 1.5, slot_y), pos2(right + 1.5, slot_y)];
        p.line_segment(slot, Stroke::new(2.4, alpha(Color32::BLACK, 0.48 * u)));
        p.line_segment(slot, Stroke::new(1., alpha(theme, 0.68 * (1. - u))));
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
                Stroke::new(1.0, alpha(neon_col, 0.18 * u)),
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
    let s = (mod_w * 0.175).clamp(4.35, 5.4);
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
