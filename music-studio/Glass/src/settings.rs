use super::*;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
pub enum Tab {
    #[default]
    Theme,
    Lyrics,
    Staff,
    Effects,
    Light,
    Audio,
    Performance,
    Keys,
}
pub const TABS: [(Tab, &str); 8] = [
    (Tab::Theme, "Giao diện"),
    (Tab::Lyrics, "Lyric"),
    (Tab::Staff, "Khuông nhạc"),
    (Tab::Effects, "Hiệu ứng"),
    (Tab::Light, "Ánh sáng"),
    (Tab::Audio, "Âm thanh"),
    (Tab::Performance, "Hiệu năng"),
    (Tab::Keys, "Phím tắt"),
];

fn toggle(ui: &mut egui::Ui, a: &mut App, key: &str, title: &str, default: bool) -> bool {
    let mut v = a.cfg[key].as_bool().unwrap_or(default);
    if ui.checkbox(&mut v, title).changed() {
        a.cfg[key] = v.into();
        true
    } else {
        false
    }
}

fn preview(ui: &mut egui::Ui, a: &App, lyrics: bool) {
    let accent = Look::read(a).accent(a);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 94.), egui::Sense::hover());
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect_filled(r, 9, background(a));
    p.rect_stroke(
        r,
        9,
        Stroke::new(1., alpha(accent, 0.32)),
        egui::StrokeKind::Inside,
    );
    let t = ui.input(|i| i.time.rem_euclid(2.4)) as f32;
    let middle = r.center().y - 4.;
    let g = 9.;
    let waiting = tone(a, accent, 0);
    let scan = (a.cfg["staff_scan"] != false)
        .then_some((r.left() + 38. + (r.width() - 38.) * t / 2.4, accent));
    let lines = [2, 1, 0][a.staff_size() as usize];
    if !a.on("staff_minimal") && !lyrics {
        for k in -lines..=lines {
            let y = middle + k as f32 * g;
            draw_vignette_staff_line(
                &p,
                r.left(),
                r.right(),
                y,
                tone(a, accent, 1),
                scan,
                &[],
                rail_style(a),
            );
        }
        draw_treble_clef(&p, r.left() + 18., middle, g, tone(a, accent, 2));
    }
    let family = lyric_family(a);
    let pad = if lyrics { 8. } else { 38. };
    let span = (r.width() - pad - 8.).max(1.);
    let words = ["Cùng", "nghe", "nhạc", "mỗi", "ngày", "nhé"];
    let size = (if lyrics { 20. } else { 13. }) * ratio(a, "lyric_scale");
    let font = FontId::new(size, family.clone());
    let gap = size * 0.45 * ratio(a, "word_space");
    let widths = words.map(|word| layout_width(&p, word, font.clone()) + gap);
    let full = widths.iter().sum::<f32>();
    let fit = (span / full).min(1.);
    let mut left = r.left() + pad + (span - full * fit) * 0.5;
    if lyrics {
        label(
            &p,
            &family,
            pos2(r.center().x, middle + 6. + 26. * ratio(a, "line_space")),
            "Câu tiếp theo",
            13.,
            span,
            alpha(waiting, 0.75),
        );
    }
    for (i, word) in words.iter().enumerate() {
        let at = i as f32 * 0.4;
        let b = motion(a, t, at, at + 0.4);
        let step = widths[i] * fit;
        let x = left + step * 0.5;
        left += step;
        let rest = middle + (1. - (i % 3) as f32) * g;
        let rad = radius(g, a.note_size());
        let (y, ty) = pair_positions(rest, middle + 34., r.top(), g, rad, 0.4, b);
        let ink = lyric_color(a, accent, t.min(at + 0.4), i as f32);
        let color = timed_color(t, at, ink, waiting, background(a));
        if !lyrics {
            draw_musical_note(&p, pos2(x, y), rad, g, 0.4, color, 0);
        }
        let ty = if lyrics {
            middle + 8. - (b * 6.).min(18.)
        } else {
            ty
        };
        sing_word(
            &p,
            a,
            &family,
            pos2(x, ty),
            word,
            size * fit,
            step - gap * fit * 0.42,
            color,
            waiting,
            (t - at) / 0.4,
        );
    }
}

pub fn settings(
    ui: &mut egui::Ui,
    a: &mut App,
    open: &mut bool,
    draft: &mut Option<String>,
    tab: &mut Tab,
    bounds: Rect,
) {
    let base = background(a);
    let accent = Look::read(a).accent(a);
    let mut close = false;
    egui::Window::new("Cài đặt Glass")
        .title_bar(false)
        .frame(
            EguiFrame::new()
                .fill(alpha(mix(base, accent, 0.065), 0.98))
                .corner_radius(16)
                .inner_margin(14)
                .stroke(Stroke::new(1., alpha(accent, 0.45))),
        )
        .open(open)
        .resizable(true)
        .default_width(438.)
        .min_width(180.)
        .default_height(500.)
        .constrain_to(bounds.shrink(3.))
        .default_pos(bounds.center() - (bounds.size().min(vec2(466., 560.)) * 0.5))
        .max_size((bounds.size() - vec2(38., 68.)).max(vec2(185., 110.)))
        .show(ui, |ui| {
            let family = lyric_family(a);
            for font in ui.style_mut().text_styles.values_mut() {
                if font.family != FontFamily::Monospace {
                    font.family = family.clone();
                }
            }
            ui.spacing_mut().item_spacing = vec2(7., 7.);
            let visuals = ui.visuals_mut();
            visuals.selection.bg_fill = mix(base, accent, 0.38);
            visuals.selection.stroke.color = mix(accent, Color32::WHITE, 0.85);
            visuals.widgets.hovered.bg_fill = mix(base, accent, 0.32);
            visuals.widgets.inactive.bg_fill = mix(base, accent, 0.15);
            visuals.extreme_bg_color = base;
            visuals.hyperlink_color = accent;
            visuals.override_text_color = Some(mix(accent, Color32::WHITE, 0.82));
            visuals.widgets.inactive.weak_bg_fill = mix(base, accent, 0.12);
            visuals.widgets.hovered.weak_bg_fill = mix(base, accent, 0.24);
            let mut dirty = false;
            ui.horizontal(|ui| {
                let (icon, _) = ui.allocate_exact_size(vec2(18., 18.), egui::Sense::hover());
                glass::icon(
                    ui.painter(),
                    icons::SETTINGS,
                    icon.center(),
                    16.,
                    accent,
                    false,
                );
                ui.label(egui::RichText::new("Cài đặt Glass").size(16.).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = ui
                        .button(egui::RichText::new(" × ").size(17.))
                        .on_hover_text("Đóng · Esc")
                        .clicked();
                    if bounds.width() > 300. {
                        ui.small("F10");
                    }
                });
            });
            ui.separator();

            ui.spacing_mut().slider_width = (ui.available_width() * 0.30).clamp(54., 138.);
            if bounds.height() < 340. || bounds.width() < 340. {
                let selected = TABS.iter().find(|entry| entry.0 == *tab).unwrap().1;
                egui::ComboBox::from_id_salt("settings_section")
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        for (id, title) in TABS {
                            if ui.selectable_value(tab, id, title).changed() {
                                *draft = None;
                            }
                        }
                    });
            } else {
                ui.horizontal_wrapped(|ui| {
                    for (id, title) in TABS {
                        if ui.selectable_value(tab, id, title).changed() {
                            *draft = None;
                        }
                    }
                });
            }
            ui.separator();
            let demo = matches!(
                *tab,
                Tab::Lyrics | Tab::Staff | Tab::Theme | Tab::Light | Tab::Effects
            );
            let fixed = ui.available_height() > 235.;
            if demo && fixed {
                preview(ui, a, *tab == Tab::Lyrics);
            }
            egui::ScrollArea::vertical()
                .id_salt(*tab)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if demo && !fixed {
                        preview(ui, a, *tab == Tab::Lyrics);
                    }
                    for (key, label, items, default) in [
                        (
                            "studio_quality",
                            "Đồ họa",
                            &["Thấp", "Vừa", "Cao", "Ultra"][..],
                            1,
                        ),
                        ("studio_rate", "FPS", &["30", "60", "90", "120", "144"], 1),
                        (
                            "studio_bg",
                            "Nền",
                            &["Gốc", "Cực quang", "Sóng sáng", "Hoàng hôn"],
                            0,
                        ),
                        ("staff_rows", "Số khuông", &["1", "2", "3", "4"], 1),
                        ("staff_size", "Dòng kẻ", &["5", "3", "1"], 0),
                        ("note_size", "Nốt", &["Nhỏ", "Vừa", "Lớn", "Rất lớn"], 1),
                    ] {
                        let owner = match key {
                            "studio_quality" | "studio_rate" => Tab::Performance,
                            "studio_bg" => Tab::Effects,
                            _ => Tab::Staff,
                        };
                        if *tab != owner {
                            continue;
                        }
                        let base = usize::from(key == "staff_rows");
                        let idx =
                            (a.cfg[key].as_u64().unwrap_or(default) as usize).saturating_sub(base);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(label);
                            for (j, name) in items.iter().enumerate() {
                                if ui.selectable_label(idx == j, *name).clicked() {
                                    a.cfg[key] = (base + j).into();
                                    if matches!(key, "staff_rows" | "staff_size" | "note_size") {
                                        a.cfg["staff_on"] = true.into();
                                    }
                                    dirty = true;
                                }
                            }
                        });
                    }

                    match *tab {
                        Tab::Theme => {
                            ui.horizontal_wrapped(|ui| {
                                let (bounds, _) =
                                    ui.allocate_exact_size(vec2(18., 18.), egui::Sense::hover());
                                glass::icon(
                                    ui.painter(),
                                    icons::SETTINGS,
                                    bounds.center(),
                                    16.,
                                    accent,
                                    false,
                                );
                                ui.label("Tỉ lệ · F7");
                                for label in ["Gốc", "2:1", "9:16"] {
                                    if ui
                                        .selectable_label(a.aspect_label() == label, label)
                                        .clicked()
                                    {
                                        a.set_aspect(label);
                                    }
                                }
                            });
                            let selected = a.theme_index();
                            let mut choice = selected;
                            egui::ComboBox::from_label("Giao diện")
                                .selected_text(a.theme().map_or("Tùy chỉnh", |th| th.name))
                                .width(204.)
                                .height(280.)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut choice, 0, "Tùy chỉnh");
                                    for (i, th) in music::catalog::THEMES.iter().enumerate() {
                                        ui.horizontal(|ui| {
                                            let (rect, _) = ui.allocate_exact_size(
                                                vec2(48., 16.),
                                                egui::Sense::hover(),
                                            );
                                            for (j, color) in th.colors.iter().enumerate() {
                                                let center = rect.left_center()
                                                    + vec2(8. + 16. * j as f32, 0.);
                                                ui.painter().circle_filled(
                                                    center,
                                                    6.5,
                                                    rgb(*color),
                                                );
                                            }
                                            ui.selectable_value(&mut choice, i + 1, th.name);
                                        });
                                    }
                                });
                            if choice != selected {
                                a.set_theme(choice);
                                if a.menu == Menu::Themes {
                                    a.cursor = choice + 1;
                                } else if a.menu == Menu::Borders {
                                    a.cursor = 1;
                                    a.scroll = 0;
                                }
                            }
                        }
                        Tab::Lyrics => {
                            dirty |= toggle(ui, a, "studio_lyrics", "Lyric mượt", true);
                            if a.staff_on() {
                                if ui.button("Chuyển sang lời theo dòng").clicked() {
                                    a.cfg["staff_on"] = false.into();
                                    a.cfg["studio_lyrics"] = true.into();
                                    dirty = true;
                                }
                            } else if a.cfg["studio_lyrics"] == false {
                                ui.small("Bật Lyric mượt để áp dụng chuyển động và kiểu chữ.");
                            }
                            dirty |= toggle(
                                ui,
                                a,
                                "word_sweep",
                                "Quét màu theo thời gian từng từ",
                                true,
                            );
                            let mut face = match lyric_family(a) {
                                FontFamily::Name(name) => name.to_string(),
                                _ => "Mặc định".to_owned(),
                            };
                            ui.label("Kiểu chữ lyric và menu");
                            egui::ComboBox::from_id_salt("lyric_font")
                                .selected_text(&face)
                                .width(204.)
                                .height(280.)
                                .show_ui(ui, |ui| {
                                    for name in std::iter::once("Mặc định")
                                        .chain(LYRIC_FONTS.iter().map(|f| f.0))
                                    {
                                        let family = if name == "Mặc định" {
                                            FontFamily::Proportional
                                        } else {
                                            FontFamily::Name(name.into())
                                        };
                                        let sample = egui::RichText::new(name)
                                            .font(FontId::new(15., family));
                                        if ui
                                            .selectable_value(&mut face, name.to_owned(), sample)
                                            .changed()
                                        {
                                            a.cfg["lyric_font"] = name.into();
                                            dirty = true;
                                        }
                                    }
                                });

                            ui.horizontal_wrapped(|ui| {
                                ui.label("Màu chữ lyric");
                                let cur_id = a.lyric_color_id();
                                for &(id, name) in music::app::LYRIC_COLORS {
                                    if ui.selectable_label(cur_id == id, name).clicked() {
                                        a.cfg["lyric_color"] = id.into();
                                        dirty = true;
                                    }
                                }
                            });
                        }
                        Tab::Staff => {
                            dirty |= toggle(ui, a, "staff_on", "Hiện khuông nhạc", false);
                            dirty |= toggle(
                                ui,
                                a,
                                "staff_minimal",
                                "Tối giản · chỉ giữ nốt và lời",
                                false,
                            );
                            dirty |= toggle(ui, a, "staff_scan", "Vệt sáng chạy theo nốt", true);
                        }
                        Tab::Effects => {
                            {
                                let current = a.edge_style();
                                egui::ComboBox::from_label("Kiểu viền")
                                    .selected_text(THEME_EDGES[current].1)
                                    .width(185.)
                                    .show_ui(ui, |ui| {
                                        for (i, &(id, name)) in THEME_EDGES.iter().enumerate() {
                                            if ui.selectable_label(i == current, name).clicked() {
                                                a.cfg["border_id"] = id.into();
                                                dirty = true;
                                            }
                                        }
                                    });
                                let mut speed = a.edge_speed();
                                if ui
                                    .add(
                                        egui::Slider::new(&mut speed, 0.25..=3.)
                                            .step_by(0.05)
                                            .suffix("×")
                                            .text("Tốc độ viền"),
                                    )
                                    .changed()
                                {
                                    a.cfg["edge_speed"] = speed.into();
                                    dirty = true;
                                }
                                let mut tone = a.edge_tone() * 100.;
                                if ui
                                    .add(
                                        egui::Slider::new(&mut tone, -100.0..=100.0)
                                            .step_by(1.)
                                            .suffix("%")
                                            .text("Đậm ↔ Nhạt riêng viền"),
                                    )
                                    .changed()
                                {
                                    a.cfg["edge_tone"] = (tone / 100.).into();
                                    dirty = true;
                                }
                                ui.separator();
                            }

                            if a.preview_theme().is_some() {
                                let mut tint = tint(a) * 100.;
                                if ui
                                    .add(
                                        egui::Slider::new(&mut tint, 0.0..=100.)
                                            .suffix("%")
                                            .text("Sắc màu nền"),
                                    )
                                    .changed()
                                {
                                    a.cfg["studio_tint"] = (tint / 100.).into();
                                    dirty = true;
                                }
                            }
                            for (key, label) in [
                                ("studio_speed", "Tốc độ nền rơi (hạt)"),
                                ("studio_snow", "Cỡ tuyết"),
                                ("studio_light", "Độ sáng nền"),
                            ] {
                                let mut v = value(a, key);
                                if ui
                                    .add(egui::Slider::new(&mut v, 0.0..=2.0).text(label))
                                    .changed()
                                {
                                    a.cfg[key] = v.into();
                                    dirty = true;
                                }
                            }
                        }
                        Tab::Light => {
                            dirty |= Look::controls(ui, a);
                            ui.strong("Độ đậm theo giao diện");
                            for (i, &(key, label, _)) in music::app::TONES.iter().enumerate() {
                                let mut value = a.strength(i);
                                if ui
                                    .add(
                                        egui::Slider::new(&mut value, 0..=100)
                                            .suffix("%")
                                            .text(label),
                                    )
                                    .changed()
                                {
                                    a.cfg[key] = value.into();
                                    dirty = true;
                                }
                            }
                            if ui.button("Khôi phục độ đậm mặc định").clicked() {
                                for &(key, _, default) in &music::app::TONES {
                                    a.cfg[key] = default.into();
                                }
                                dirty = true;
                            }
                        }
                        Tab::Audio => {
                            let mut volume = a.num("volume") * 100.;
                            if ui
                                .add(
                                    egui::Slider::new(&mut volume, 0.0..=100.)
                                        .suffix("%")
                                        .text("Âm lượng"),
                                )
                                .changed()
                            {
                                a.action(Action::Volume(volume / 100.));
                            }
                            dirty |= toggle(ui, a, "menu_sfx", "Âm thanh menu", true);
                            let mut reactive = a.reactive();
                            if ui.checkbox(&mut reactive, "Ánh sáng theo nhạc").changed() {
                                a.action(Action::Reactive);
                            }
                        }
                        Tab::Performance => {
                            ui.small(post::renderer_label(ui.painter()));
                            dirty |= toggle(ui, a, "idle_saver", "Giảm FPS khi tạm dừng", true);
                            dirty |=
                                toggle(ui, a, "reduce_motion", "Giảm chuyển động giao diện", false);
                        }
                        Tab::Keys => {
                            for (keys, desc) in [
                                ("F10", "Cài đặt"),
                                ("F1", "Hướng dẫn đầy đủ"),
                                ("F6 / F7", "Kích thước / tỉ lệ"),
                                ("Space", "Phát hoặc tạm dừng"),
                                ("N / P", "Bài tiếp / bài trước"),
                                ("K", "Bật hoặc tắt khuông"),
                                ("J / I / O", "Số khuông / dòng / cỡ nốt"),
                                ("L", "Chỉ hiện lời"),
                                ("[ / ]", "Chỉnh lệch lời 50 ms"),
                                ("1–5", "Dùng preset"),
                                ("Shift + 1–5", "Lưu preset"),
                            ] {
                                ui.horizontal_wrapped(|ui| {
                                    ui.colored_label(accent, keys);
                                    ui.label(desc);
                                });
                            }
                        }
                    }
                    if matches!(*tab, Tab::Lyrics | Tab::Staff) {
                        ui.separator();
                        dirty |= bounce_control(ui, a, draft);
                        for &(key, title, lo, hi, _) in MOTION {
                            let staff = key.starts_with("rail_");
                            if (staff && *tab != Tab::Staff)
                                || (key.starts_with("line_") && *tab != Tab::Lyrics)
                            {
                                continue;
                            }
                            let mut v = setting(a, key);
                            if ui
                                .add(
                                    egui::Slider::new(&mut v, lo..=hi)
                                        .step_by(1.)
                                        .suffix("%")
                                        .text(title),
                                )
                                .changed()
                            {
                                a.cfg[key] = v.into();
                                dirty = true;
                            }
                        }
                        if ui.button("Đặt lại chuyển động và kích thước").clicked() {
                            for &(key, _, _, _, default) in MOTION {
                                if key.starts_with("rail_") && *tab != Tab::Staff
                                    || key.starts_with("line_") && *tab != Tab::Lyrics
                                {
                                    continue;
                                }
                                a.cfg[key] = default.into();
                            }
                            a.cfg["bounce_height"] = 1.0.into();
                            *draft = None;
                            dirty = true;
                        }
                    }
                });
            if dirty {
                a.save();
            }
        });
    if close {
        *open = false;
    }
}
