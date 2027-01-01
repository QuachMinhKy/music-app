use super::*;
#[test]
fn reference_frames() {
    if std::env::var_os("MUSIC_COMPARE").is_none() {
        return;
    }
    let raw =
        std::fs::read_to_string("target/frames.json").expect("Run reference.py before comparison");
    type Sample = (
        usize,
        usize,
        String,
        usize,
        usize,
        f32,
        Vec<(char, u32, u32)>,
    );
    let frames: Vec<Sample> = serde_json::from_str(&raw).unwrap();
    assert!(frames.len() >= 471);
    let mut a = App::new(crate::root());
    a.cfg["test_static"] = true.into();
    a.cfg["reactive"] = false.into();
    let mut errors = std::collections::BTreeMap::new();
    let mut examples = std::collections::BTreeMap::new();
    for (w, h, tab, idx, scroll, t, expected) in frames {
        a.menu = match tab.as_str() {
            "songs" => Menu::Songs,
            "main" => Menu::Home,
            "lyric" => Menu::Effects,
            "border" => Menu::Borders,
            "snow" => Menu::Snow,
            _ => Menu::Closed,
        };
        let playing = a.menu == Menu::Closed;
        a.cfg["test_playing"] = playing.into();
        if let Some(id) = tab.strip_prefix("fx") {
            let fx = id.parse::<usize>().unwrap();
            a.cfg["effect_id"] = EFFECTS[fx].0.into();
            a.cfg["border_id"] = BORDER_EFFECTS[fx % 10].0.into();
            a.cfg["music_show_rest"] = (scroll != 0).into();
        }
        a.cursor = idx;
        a.scroll = scroll;
        a.pos = if playing { idx as f32 } else { 0. };
        let f = Frame::draw(&a, w, h, t);
        for (i, (c, ink, bg)) in expected.into_iter().enumerate() {
            let (ch, fg) = f.cells[i];
            let kind = if ch != c {
                "glyph"
            } else if bg != f.bg[i] {
                "bg"
            } else if ch != ' ' && ink != fg {
                "fg"
            } else {
                continue;
            };
            let key = format!("{tab} {w} {kind}");
            *errors.entry(key.clone()).or_insert(0) += 1;
            examples.entry(key).or_insert_with(|| {
                format!(
                    "idx={idx} x{} y{} {c:?} {ink:x}/{bg:x} vs {ch:?} {fg:x}/{:x}",
                    i % w,
                    i / w,
                    f.bg[i]
                )
            });
        }
    }
    for (k, n) in &errors {
        println!("{k} {n} {}", examples[k])
    }
    assert!(errors.is_empty());
}
