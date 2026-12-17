//! The Schematic's minimap (NG-135a, NG-152a).
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};

use super::schematic_canvas_tests::{Rig, button};
use super::schematic_minimap::{MapFit, MinimapArgs, minimap_args, placed};

/// A Schematic with its minimap shown.
fn map_rig() -> Rig {
    let mut rig = Rig::new();
    rig.s.a.ui_preferences.graph_minimap = true;
    rig.frame(vec![]);
    rig
}

fn click(rig: &mut Rig, at: Pos2) -> Vec<String> {
    let mut lines = vec![];
    for e in [
        Event::PointerMoved(at),
        button(at, PointerButton::Primary, true, Modifiers::NONE),
        button(at, PointerButton::Primary, false, Modifiers::NONE),
    ] {
        lines.extend(rig.frame(vec![e]).1);
    }
    lines.extend(rig.frame(vec![]).1);
    lines
}

fn drag(rig: &mut Rig, from: Pos2, to: Pos2) -> Vec<String> {
    let mut lines = vec![];
    let mid = from + (to - from) * 0.5;
    for e in [
        Event::PointerMoved(from),
        button(from, PointerButton::Primary, true, Modifiers::NONE),
        Event::PointerMoved(mid),
        Event::PointerMoved(to),
        button(to, PointerButton::Primary, false, Modifiers::NONE),
    ] {
        lines.extend(rig.frame(vec![e]).1);
    }
    lines.extend(rig.frame(vec![]).1);
    lines
}

#[test]
fn ng135a_the_map_sits_bottom_right_and_stays_inside_the_canvas() {
    let canvas = Rect::from_min_size(pos2(10., 20.), vec2(600., 400.));
    let r = placed(canvas, None);
    assert_eq!(r.size(), vec2(180., 120.));
    assert!(canvas.contains_rect(r));
    assert!((canvas.right() - r.right() - 8.).abs() < 1e-3, "{r:?}");
    // A place off the canvas is pulled back in; a tiny size grows to the
    // smallest.
    let r = placed(canvas, Some([900, -50, 20, 10]));
    assert!(canvas.contains_rect(r), "{r:?}");
    assert_eq!(r.size(), vec2(90., 60.));
    // A size with no place yet keeps the bottom right corner.
    let r = placed(canvas, Some([i32::MIN, i32::MIN, 240, 160]));
    assert_eq!(r.size(), vec2(240., 160.));
    assert!((canvas.bottom() - r.bottom() - 8.).abs() < 1e-3);
}

#[test]
fn ng135a_the_map_fits_page_and_visible_area_and_round_trips() {
    let region = Rect::from_min_max(pos2(-100., 0.), pos2(300., 100.));
    let body = Rect::from_min_size(pos2(0., 0.), vec2(180., 106.));
    let fit = MapFit::new(region, body);
    for p in [region.min, region.max, region.center()] {
        let m = fit.to_map(p);
        assert!(body.expand(0.01).contains(m), "{p:?} -> {m:?}");
        assert!((fit.to_page(m) - p).length() < 1e-3);
    }
}

#[test]
fn ng135a_minimap_arguments() {
    assert_eq!(
        minimap_args("on:toggle", true),
        Ok(MinimapArgs {
            on: Some(false),
            at: None,
            size: None
        })
    );
    assert_eq!(
        minimap_args("at:12,30 size:200x140", true),
        Ok(MinimapArgs {
            on: None,
            at: Some([12, 30]),
            size: Some([200, 140])
        })
    );
    assert_eq!(
        minimap_args("size:200×140", true).unwrap().size,
        Some([200, 140])
    );
    assert_eq!(
        minimap_args("", false).unwrap().on,
        Some(true),
        "no argument toggles"
    );
    assert!(minimap_args("on:maybe", true).is_err());
    assert!(minimap_args("size:0x10", true).is_err());
    assert!(minimap_args("colour:red", true).is_err());
}

#[test]
fn ng152a_a_click_in_the_map_centres_the_view_there() {
    let mut rig = map_rig();
    let map = rig.s.a.schematic.minimap_rect.expect("the minimap shows");
    let at = map.center() + vec2(30., 20.);
    let lines = click(&mut rig, at);
    let line = lines
        .iter()
        .find(|l| l.starts_with("operandi.graph.centerView center:"))
        .unwrap_or_else(|| panic!("{lines:?}"));
    let (x, y) = line["operandi.graph.centerView center:".len()..]
        .split_once(',')
        .unwrap();
    let (x, y): (f32, f32) = (x.parse().unwrap(), y.parse().unwrap());
    let _ = placed;
    let [cx, cy] = rig.s.a.schematic.centre;
    assert!(
        (pos2(cx, cy) - pos2(x, y)).length() < 1.0,
        "{cx},{cy} vs {x},{y}"
    );
    // Panning is never an undo step, and nothing was selected or boxed.
    assert!(lines.iter().all(|l| !l.contains("select")), "{lines:?}");
}

#[test]
fn ng135a_the_cross_hides_the_map_and_the_toolbar_brings_it_back() {
    let mut rig = map_rig();
    let map = rig.s.a.schematic.minimap_rect.expect("the minimap shows");
    let lines = click(&mut rig, pos2(map.right() - 7., map.top() + 7.));
    assert!(
        lines.contains(&"operandi.graph.minimap on:false".to_string()),
        "{lines:?}"
    );
    assert!(!rig.s.a.ui_preferences.graph_minimap);
    rig.s.a.execute("operandi.graph.minimap on:toggle");
    assert!(rig.s.a.ui_preferences.graph_minimap);
}

#[test]
fn ng135a_dragging_the_strip_moves_the_map_and_the_corner_resizes_it() {
    let mut rig = map_rig();
    let map = rig.s.a.schematic.minimap_rect.expect("the minimap shows");
    let lines = drag(
        &mut rig,
        map.left_top() + vec2(30., 7.),
        map.left_top() + vec2(-170., -93.),
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("operandi.graph.minimap at:")),
        "{lines:?}"
    );
    let [x, y, w, h] = rig.s.a.ui_preferences.graph_minimap_rect.expect("a place");
    let _ = (x, y);
    let moved = rig.s.a.schematic.minimap_rect.unwrap();
    assert!(
        (moved.min - (map.min + vec2(-200., -100.))).length() < 2.,
        "{moved:?}"
    );
    let lines = drag(
        &mut rig,
        moved.right_bottom() - vec2(4., 4.),
        moved.right_bottom() + vec2(56., 36.),
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("operandi.graph.minimap size:")),
        "{lines:?}"
    );
    let [_, _, w2, h2] = rig.s.a.ui_preferences.graph_minimap_rect.unwrap();
    assert_eq!((w2, h2), (w + 60, h + 40));
}

/// The visible area's frame on the map: the unfilled rectangle inside
/// the map's border.
fn seen_frame(rig: &mut Rig) -> Rect {
    let map = rig.s.a.schematic.minimap_rect.expect("the minimap shows");
    let (shapes, _) = rig.frame(vec![]);
    shapes
        .iter()
        .find_map(|s| match s {
            eframe::egui::Shape::Rect(r)
                if r.fill.a() == 0 && r.rect != map && map.contains_rect(r.rect) =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("the visible area's frame")
}

#[test]
fn ng152a_grabbing_the_frame_moves_the_view_without_drift() {
    let mut rig = map_rig();
    let start = rig.s.a.schematic.centre;
    let frame = seen_frame(&mut rig);
    // Grabbed off its centre and let go without moving: the view stays.
    let grab = frame.center() + vec2(frame.width() * 0.25, 0.);
    click(&mut rig, grab);
    let now = rig.s.a.schematic.centre;
    assert!(
        (pos2(now[0], now[1]) - pos2(start[0], start[1])).length() < 1.0,
        "{start:?} -> {now:?}"
    );
    // Out and back in one press: the view comes back where it was, even
    // though the map would fit differently once the view moved.
    let mut lines = vec![];
    for e in [
        Event::PointerMoved(grab),
        button(grab, PointerButton::Primary, true, Modifiers::NONE),
        Event::PointerMoved(grab + vec2(40., 25.)),
        Event::PointerMoved(grab + vec2(80., 50.)),
        Event::PointerMoved(grab + vec2(40., 25.)),
        Event::PointerMoved(grab),
        button(grab, PointerButton::Primary, false, Modifiers::NONE),
    ] {
        lines.extend(rig.frame(vec![e]).1);
    }
    lines.extend(rig.frame(vec![]).1);
    let end = rig.s.a.schematic.centre;
    assert!(
        (pos2(end[0], end[1]) - pos2(start[0], start[1])).length() < 1.0,
        "{start:?} -> {end:?} {lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("operandi.graph.centerView")),
        "{lines:?}"
    );
}
