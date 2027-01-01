use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub tone: f32,
    pub chroma: f32,
    pub glow: f32,
    pub spread: f32,
    pub glass: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            tone: 0.,
            chroma: 1.,
            glow: 1.,
            spread: 0.5,
            glass: 0.75,
        }
    }
}

fn key(app: &App) -> &'static str {
    app.preview_theme().map_or("_custom", |t| t.name)
}

impl Look {
    pub fn read(app: &App) -> Self {
        let data = &app.cfg["theme_looks"][key(app)];
        let get = |k: &str, default: f32, lo: f32, hi: f32| {
            data[k]
                .as_f64()
                .map_or(default, |v| (v as f32).clamp(lo, hi))
        };
        let d = Self::default();
        Self {
            tone: get("tone", d.tone, -1., 1.),
            chroma: get("chroma", d.chroma, 0., 2.),
            glow: get("glow", d.glow, 0., 2.),
            spread: get("spread", d.spread, 0., 1.),
            glass: get("glass", d.glass, 0., 1.),
        }
    }

    fn store(self, app: &mut App) {
        let name = key(app);
        if !app.cfg["theme_looks"].is_object() {
            app.cfg["theme_looks"] = serde_json::json!({});
        }
        app.cfg["theme_looks"][name] = serde_json::json!({
            "tone": self.tone, "chroma": self.chroma, "glow": self.glow,
            "spread": self.spread, "glass": self.glass
        });
    }

    pub fn controls(ui: &mut egui::Ui, app: &mut App) -> bool {
        let old = Self::read(app);
        let mut look = old;
        ui.collapsing("Màu sắc & kính · theo giao diện", |ui| {
            ui.label(app.preview_theme().map_or("Tùy chỉnh", |t| t.name));
            ui.small(post::renderer_label(ui.painter()));
            for (label, field, min, max) in [
                ("Đậm ↔ Nhạt", &mut look.tone, -100., 100.),
                ("Độ bão hòa", &mut look.chroma, 0., 200.),
                ("Cường độ neon", &mut look.glow, 0., 200.),
                ("Độ lan ánh sáng", &mut look.spread, 0., 100.),
                ("Độ trong của kính", &mut look.glass, 0., 100.),
            ] {
                let mut percent = *field * 100.;
                if ui
                    .add(
                        egui::Slider::new(&mut percent, min..=max)
                            .step_by(1.)
                            .suffix("%")
                            .text(label),
                    )
                    .changed()
                {
                    *field = percent / 100.;
                }
            }
            if ui
                .button("Khôi phục màu & kính của giao diện này")
                .clicked()
            {
                look = Self::default();
            }
        });
        if old != look {
            look.store(app);
            true
        } else {
            false
        }
    }

    pub fn accent(self, app: &App) -> Color32 {
        self.adjust(
            app.preview_theme()
                .map_or(rgb(0x6ea5ff), |t| rgb(t.colors[1])),
            false,
        )
    }

    // Preserve the OKLCH hue by scaling both Cartesian chroma components equally.
    pub fn adjust(self, color: Color32, surface: bool) -> Color32 {
        if self.tone == 0. && self.chroma == 1. {
            return color;
        }
        let [l, a, b] = lab(color);
        let target = match (surface, self.tone < 0.) {
            (true, true) => 0.065,
            (true, false) => 0.355,
            (false, true) => 0.49,
            (false, false) => 0.94,
        };
        let light = l + (target - l) * self.tone.abs();
        let convert = |scale: f32| {
            let (a, b) = (a * scale, b * scale);
            let x = (light + 0.39633778 * a + 0.21580376 * b).powi(3);
            let y = (light - 0.10556135 * a - 0.06385417 * b).powi(3);
            let z = (light - 0.08948418 * a - 1.2914855 * b).powi(3);
            [
                4.0767417 * x - 3.3077116 * y + 0.23096994 * z,
                -1.268438 * x + 2.6097574 * y - 0.3413194 * z,
                -0.004196086 * x - 0.7034186 * y + 1.7076147 * z,
            ]
        };
        // Map back into sRGB by reducing chroma before quantization.
        let (mut low, mut high) = (0., self.chroma);
        let mut channels = convert(high);
        if channels.iter().any(|v| !(0.0..=1.).contains(v)) {
            for _ in 0..10 {
                let mid = (low + high) * 0.5;
                if convert(mid).iter().all(|v| (0.0..=1.).contains(v)) {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            channels = convert(low);
        }
        let [r, g, b] = channels.map(|v| {
            let s = if v <= 0.0031308 {
                12.92 * v
            } else {
                1.055 * v.powf(1. / 2.4) - 0.055
            };
            (s * 255.).round() as u8
        });
        Color32::from_rgb(r, g, b)
    }
}

fn linear(v: u8) -> f32 {
    let x = v as f32 / 255.;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

fn lab(c: Color32) -> [f32; 3] {
    let [r, g, b] = [c.r(), c.g(), c.b()].map(linear);
    let x = (0.41222146 * r + 0.53633255 * g + 0.051445995 * b).cbrt();
    let y = (0.2119035 * r + 0.6806995 * g + 0.10739696 * b).cbrt();
    let z = (0.08830246 * r + 0.28171885 * g + 0.6299787 * b).cbrt();
    [
        0.21045426 * x + 0.7936178 * y - 0.004072047 * z,
        1.9779985 * x - 2.4285922 * y + 0.4505937 * z,
        0.02590404 * x + 0.78277177 * y - 0.80867577 * z,
    ]
}

pub fn readable(ink: Color32, bg: Color32) -> Color32 {
    let luminance =
        |c: Color32| 0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b());
    let min = 4.5 * (luminance(bg) + 0.05) - 0.05;
    if luminance(ink) >= min {
        return ink;
    }
    if min > 1. {
        return Color32::BLACK;
    }
    for i in 1..=16 {
        let adjusted = mix(ink, Color32::WHITE, i as f32 / 16.);
        if luminance(adjusted) >= min {
            return adjusted;
        }
    }
    Color32::WHITE
}

#[test]
fn tone_and_theme_round_trip() {
    let dir = env::temp_dir().join(format!("studio-look-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let mut app = App::new(dir.clone());
    app.menu = Menu::Closed;
    app.set_theme(1);
    let look = Look {
        tone: -0.65,
        chroma: 1.5,
        glass: 0.6,
        spread: 0.2,
        glow: 0.8,
    };
    look.store(&mut app);
    app.set_theme(2);
    assert_eq!(Look::read(&app), Look::default());
    app.set_theme(1);
    assert_eq!(Look::read(&App::new(dir)), look);
    for th in music::catalog::THEMES {
        let c = rgb(th.colors[1]);
        assert_eq!(Look::default().adjust(c, false), c);
        let gray = Look { chroma: 0., ..look }.adjust(c, false);
        assert!(gray.r().abs_diff(gray.b()) <= 1);
        let light = Look { tone: 1., ..look }.adjust(c, false);
        assert!(lab(light)[0] > lab(look.adjust(c, false))[0]);
    }
}
