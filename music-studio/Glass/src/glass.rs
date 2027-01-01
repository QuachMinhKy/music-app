use super::*;
use eframe::glow::{self, HasContext};
use egui::{vec2, Painter};

pub struct Backdrop {
    program: glow::Program,
    vao: glow::VertexArray,
    tint: Option<glow::UniformLocation>,
    params: Option<glow::UniformLocation>,
}

impl Backdrop {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        // Called only from the eframe creation callback with the context current.
        unsafe {
            let program = gl.create_program()?;
            let sources = [(glow::VERTEX_SHADER, "#version 330 core
                out vec2 uv;
                void main(){
                    uv = vec2(gl_VertexID == 1 ? 2.0 : 0.0, gl_VertexID == 2 ? 2.0 : 0.0);
                    gl_Position = vec4(uv*2.0-1.0,0.0,1.0);
                }"), (glow::FRAGMENT_SHADER, include_str!("glass.frag"))];
            for (kind, src) in sources {
                let shader = match gl.create_shader(kind) {
                    Ok(s) => s,
                    Err(e) => { gl.delete_program(program); return Err(e); }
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
            let vao = gl.create_vertex_array().inspect_err(|_| gl.delete_program(program))?;
            Ok(Self { program, vao, tint: gl.get_uniform_location(program,"tint"),
                params: gl.get_uniform_location(program,"params") })
        }
    }
    pub fn release(&self, gl: &glow::Context) {
        unsafe { gl.delete_vertex_array(self.vao); gl.delete_program(self.program); }
    }
    pub fn paint(self: &Arc<Self>, p: &Painter, rect: Rect, accent: Color32, t: f32, pulse: f32, light: f32) {
        let fx = self.clone();
        let callback = eframe::egui_glow::CallbackFn::new(move |_, painter| unsafe {
            let gl = painter.gl();
            gl.use_program(Some(fx.program));
            gl.bind_vertex_array(Some(fx.vao));
            gl.uniform_3_f32(fx.tint.as_ref(),accent.r() as f32/255.,accent.g() as f32/255.,accent.b() as f32/255.);
            gl.uniform_4_f32(fx.params.as_ref(),t,pulse,light,rect.width()/rect.height());
            gl.draw_arrays(glow::TRIANGLES,0,3);
            gl.bind_vertex_array(None);
            gl.use_program(None);
        });
        p.add(egui::PaintCallback { rect, callback: Arc::new(callback) });
    }
}

pub fn icon(p: &Painter, paths: icons::Paths, center: Pos2, size: f32, color: Color32, fill: bool) {
    for path in paths {
        let mut points: Vec<_> = path.iter().map(|&(x,y)| center + vec2(x,y)*size).collect();
        if points.len() < 2 { continue; }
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

pub fn panel(p: &Painter, rect: Rect, bg: Color32, accent: Color32, radius: f32) {
    let round = radius as u8;
    p.rect_filled(rect.translate(vec2(0., 3.)), round, alpha(Color32::BLACK,0.18));
    p.rect_filled(rect, round, alpha(mix(bg,accent,0.085),0.83));
    p.rect_stroke(rect,round,Stroke::new(1.,alpha(accent,0.23)),egui::StrokeKind::Inside);
    p.line_segment([rect.left_top()+vec2(radius,1.),rect.right_top()+vec2(-radius,1.)],
        Stroke::new(1.,alpha(mix(accent,Color32::WHITE,0.6),0.13)));
}

pub fn title(p: &Painter, rect: Rect, a: &App, accent: Color32, t: f32, h: f32) -> (f32,f32) {
    let text = a.song().map_or("Music Studio Glass", |s| s.title.as_str());
    let ink = mix(accent,Color32::WHITE,0.78);
    let font = FontId::new(h * 0.73, FontFamily::Name("Be Vietnam Pro SemiBold".into()));
    let g = p.layout_no_wrap(text.into(),font,ink);
    let w = g.size().x.min(rect.width()*0.69);
    let center = rect.center_top() + vec2(0.,h*0.65);
    let clip = Rect::from_center_size(center,vec2(w+2.,h*1.25));
    let extra = (g.size().x-w).max(0.);
    let travel = extra / (h*1.1);
    let phase = (t % (2.*travel+4.) - travel-2.).abs();
    let x = (travel+1.-phase).clamp(0.,travel)*h*1.1;
    p.with_clip_rect(clip).galley(center - vec2(w*0.5+x,g.size().y*0.5),g,ink);
    let gap = w*0.5 + h*0.65;
    for side in [-1.,1.] {
        let at = center + vec2(side*gap,0.);
        p.circle_filled(at,h*0.15,alpha(accent,0.17));
        p.circle_filled(at,h*0.075,accent);
    }
    (center.x-gap-h*0.4, center.x+gap+h*0.4)
}
