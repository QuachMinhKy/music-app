use super::*;
use egui::{pos2, vec2};
use music::app::SongFilter;

pub fn id() -> egui::Id { egui::Id::unique("studio_song_query") }

pub fn draw(ui: &mut egui::Ui, a: &mut App, grid: Rect, cell: Vec2,
            accent: Color32, bg: Color32, options: bool) {
    let family = stage::lyric_family(a);
    let font = |size| FontId::new(size, family.clone());
    let h = cell.y;
    let width = grid.width() - 4. * cell.x;
    let row = |y: f32, height: f32| Rect::from_center_size(
        pos2(grid.center().x, grid.top() + y * h), vec2(width, height * h));
    let header = row(2.45, 1.12);
    let field = row(4.18, 1.83);
    let tabs = row(6.55, 1.6);
    let p = ui.painter().clone();
    let fg = mix(accent, Color32::WHITE, 0.78);
    let small = (h * 0.69).min(width / 23.).max(7.);
    let radius = (h * 0.5) as u8;
    p.rect_filled(row(4.87, 5.93), radius, bg);
    p.text(header.left_center() + vec2(0.32*h, 0.), Align2::LEFT_CENTER,
        "‹  Thư viện nhạc", font(small * 1.2), fg);
    let count = a.filtered_songs().len();
    let status = if count == 0 { "Không tìm thấy".to_string() } else { format!("{count} bài") };
    p.text(header.right_center() - vec2(h*0.32, 0.), Align2::RIGHT_CENTER,
        status, font(small), accent);
    let focused = ui.memory(|m| m.has_focus(id()));
    p.rect_filled(field, radius, mix(bg, accent, 0.11));
    p.rect_stroke(field, radius, Stroke::new(1.3, alpha(accent, if focused { 0.95 } else { 0.46 })),
        egui::StrokeKind::Inside);
    glass::icon(&p,icons::SEARCH,field.left_center()+vec2(h*0.85,0.),h*0.91,accent,false);
    let area = field.shrink2(vec2(h*1.67, 0.));
    if !options && !focused { ui.memory_mut(|m| m.request_focus(id())); }
    let edit = ui.place(area, egui::TextEdit::singleline(&mut a.song_query)
        .id(id()).char_limit(128).interactive(!options).frame(EguiFrame::NONE)
        .desired_width(area.width()).align(Align2::LEFT_CENTER)
        .font(font(small*1.06)).text_color(fg)
        .hint_text(egui::RichText::new("Tìm tên bài hát, ca sĩ…").color(alpha(fg, 0.65))));
    if edit.changed() { a.reset_song_results(); }
    if !a.song_query.is_empty() {
        let center = field.right_center() - vec2(h * 0.87, 0.);
        let hit = ui.interact(Rect::from_center_size(center, Vec2::splat(h*1.45)),
            egui::Id::unique("clear_song_search"), egui::Sense::click());
        p.circle_filled(center, 0.49*h, alpha(accent, if hit.hovered() { 0.4 } else { 0.18 }));
        for dy in [-1., 1.] {
            let delta = vec2(1., dy) * (0.19*h);
            p.line_segment([center-delta, center+delta], Stroke::new(1.5, fg));
        }
        if hit.clicked() && !options {
            a.song_query.clear();
            a.reset_song_results();
            edit.request_focus();
        }
    }
    let filters = [(SongFilter::All, "Tất cả"), (SongFilter::Liked, "Yêu thích"), (SongFilter::Queue, "Hàng đợi")];
    for (i, (filter, title)) in filters.into_iter().enumerate() {
        let rect = Rect::from_center_size(tabs.center() + vec2((i as f32 - 1.)*width/3., 0.),
            vec2(width/3. - h*0.28, tabs.height()));
        let hit = ui.interact(rect, egui::Id::unique(("song_filter", i)), egui::Sense::click());
        if hit.clicked() && !options {
            a.set_song_filter(filter);
            edit.request_focus();
        }
        let selected = a.song_filter == filter;
        p.rect_filled(rect, 255, if selected { accent } else {
            mix(bg, accent, if hit.hovered() { 0.22 } else { 0.09 })
        });
        p.text(rect.center(), Align2::CENTER_CENTER, title, font(small),
            if selected { bg } else { fg });
    }
}
