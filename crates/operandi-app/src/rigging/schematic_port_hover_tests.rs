//! A port lights up under the pointer (Sylvain, 2026-12-15), so it is
//! clear what a press will grab.
use super::schematic_canvas_tests::Rig;
use eframe::egui::epaint::Shape;
use eframe::egui::{Event, Pos2};

/// Rings drawn at `at`: circles with a stroke, centred within a point.
fn rings_at(shapes: &[Shape], at: Pos2) -> usize {
    shapes
        .iter()
        .filter(|s| match s {
            Shape::Circle(c) => c.center.distance(at) < 1. && c.stroke.width > 1.5,
            _ => false,
        })
        .count()
}

#[test]
fn a_port_under_the_pointer_gets_a_ring_and_loses_it_when_the_pointer_leaves() {
    let mut rig = Rig::new();
    let piece = rig.piece_key();
    let at = rig.port(&piece, "A", false);
    let (shapes, _) = rig.frame(vec![Event::PointerMoved(at)]);
    assert_eq!(rings_at(&shapes, at), 1, "lit");
    let away = rig.canvas().min + eframe::egui::vec2(4., 4.);
    let (shapes, _) = rig.frame(vec![Event::PointerMoved(away)]);
    assert_eq!(rings_at(&shapes, at), 0, "not lit once the pointer leaves");
}
