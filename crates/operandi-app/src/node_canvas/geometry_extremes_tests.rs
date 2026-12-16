//! The canvas's pure wire-distance and go-in-mark helpers at their edges:
//! wire ends, zero-length wires, reversed curves, points past a wire's
//! end, and go-in marks on headers of any size.
use super::geometry::{go_in_mark, wire_distance, wire_distance_to_samples};
use eframe::egui::{Pos2, Rect, pos2, vec2};

/// A straight wire from `a` to `b`: control points a third of the way along.
fn straight(a: Pos2, b: Pos2) -> [Pos2; 4] {
    [a, a + (b - a) / 3., a + (b - a) * 2. / 3., b]
}

/// An S-shaped wire from (0, 0) to (100, 100).
const S_CURVE: [Pos2; 4] = [
    pos2(0., 0.),
    pos2(50., 0.),
    pos2(50., 100.),
    pos2(100., 100.),
];

/// True when `x` and `y` differ by less than a thousandth.
fn close(x: f32, y: f32) -> bool {
    (x - y).abs() < 1e-3
}

#[test]
fn both_ends_of_a_wire_are_on_it_by_either_measure() {
    for end in [S_CURVE[0], S_CURVE[3]] {
        assert!(close(wire_distance(S_CURVE, end), 0.), "{end:?}");
        assert!(close(wire_distance_to_samples(S_CURVE, end), 0.), "{end:?}");
    }
}

#[test]
fn a_zero_length_wire_is_a_single_point() {
    let dot = [pos2(10., 10.); 4];
    let p = pos2(13., 14.);
    assert!(close(wire_distance(dot, p), 5.));
    assert!(close(wire_distance_to_samples(dot, p), 5.));
}

#[test]
fn a_reversed_curve_is_the_same_distance_away() {
    let reversed = [S_CURVE[3], S_CURVE[2], S_CURVE[1], S_CURVE[0]];
    for p in [pos2(30., 70.), pos2(-20., 5.), pos2(60., 40.)] {
        assert!(
            close(wire_distance(S_CURVE, p), wire_distance(reversed, p)),
            "{p:?}"
        );
    }
}

#[test]
fn the_sample_measure_is_never_nearer_than_the_segment_measure() {
    let points = [
        pos2(0., 0.),
        pos2(25., 12.),
        pos2(50., 50.),
        pos2(77., 91.),
        pos2(-40., 130.),
    ];
    for p in points {
        let gap = wire_distance_to_samples(S_CURVE, p) - wire_distance(S_CURVE, p);
        assert!(gap >= -1e-3, "{p:?}: {gap}");
    }
}

#[test]
fn past_either_end_of_a_straight_wire_the_end_is_nearest() {
    let short = straight(pos2(0., 0.), pos2(10., 0.));
    assert!(close(wire_distance(short, pos2(4., 3.)), 3.), "beside it");
    assert!(close(wire_distance(short, pos2(-3., 4.)), 5.), "before it");
    assert!(close(wire_distance(short, pos2(13., -4.)), 5.), "past it");
    let long = straight(pos2(0., 0.), pos2(100., 0.));
    assert!(close(wire_distance(long, pos2(130., 40.)), 50.));
}

#[test]
fn the_go_in_mark_is_a_square_at_the_headers_right_end() {
    let r = Rect::from_min_size(pos2(40., 30.), vec2(200., 120.));
    let mark = go_in_mark(r, 24.);
    // 0.7 of the header, centred half a header in from the right and top.
    assert!(close(mark.width(), 16.8) && close(mark.height(), 16.8));
    assert!(close(mark.center().x, 228.) && close(mark.center().y, 42.));
    assert!(r.contains_rect(mark));
}

#[test]
fn the_go_in_mark_scales_with_the_header_and_vanishes_without_one() {
    let r = Rect::from_min_size(pos2(40., 30.), vec2(200., 120.));
    assert!(close(
        go_in_mark(r, 48.).width(),
        2. * go_in_mark(r, 24.).width()
    ));
    let none = go_in_mark(r, 0.);
    assert!(close(none.width(), 0.) && close(none.height(), 0.));
    assert!(close(none.center().x, 240.) && close(none.center().y, 30.));
}

#[test]
fn the_go_in_mark_ignores_the_boxs_height() {
    let short = Rect::from_min_size(pos2(0., 0.), vec2(100., 10.));
    let tall = Rect::from_min_size(pos2(0., 0.), vec2(100., 400.));
    assert_eq!(go_in_mark(short, 20.), go_in_mark(tall, 20.));
}

/// A lopsided wire: no symmetry for a shared mistake in both measures to
/// hide behind (independent review, 2026-12-16).
const LOPSIDED: [Pos2; 4] = [
    pos2(0., 0.),
    pos2(120., -40.),
    pos2(30., 90.),
    pos2(160., 70.),
];

/// Pieces the canvas measures a wire in (`WIRE_SAMPLES` in geometry.rs).
const CANVAS_PIECES: f64 = 16.;

/// The distance from `p` to the curve `c`, worked out on its own: the
/// nearest of very many points along it, in double precision.
fn reference_distance(c: [Pos2; 4], p: Pos2) -> f64 {
    const POINTS: usize = 200_000;
    let x = |q: Pos2| [f64::from(q.x), f64::from(q.y)];
    let [p0, p1, p2, p3] = c.map(x);
    let [px, py] = x(p);
    (0..=POINTS)
        .map(|i| {
            let t = i as f64 / POINTS as f64;
            let u = 1. - t;
            let w = [u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t];
            let qx = w[0] * p0[0] + w[1] * p1[0] + w[2] * p2[0] + w[3] * p3[0];
            let qy = w[0] * p0[1] + w[1] * p1[1] + w[2] * p2[1] + w[3] * p3[1];
            (qx - px).hypot(qy - py)
        })
        .fold(f64::MAX, f64::min)
}

/// How far `CANVAS_PIECES` straight pieces can stray from the curve:
/// an eighth of the largest second derivative times a piece's `t` step
/// squared, where the second derivative is at most six times the larger
/// second difference of the control points.
fn piece_error(c: [Pos2; 4]) -> f64 {
    let d = |a: Pos2, b: Pos2, m: Pos2| {
        f64::from((a + (b.to_vec2() - m.to_vec2() * 2.)).to_vec2().length())
    };
    let second = 6. * d(c[0], c[2], c[1]).max(d(c[1], c[3], c[2]));
    second / 8. / (CANVAS_PIECES * CANVAS_PIECES)
}

/// How far a point can be from the nearest sample: half the longest step
/// between samples, which the first derivative (at most three times the
/// longest control leg) bounds.
fn sample_error(c: [Pos2; 4]) -> f64 {
    let leg = (0..3)
        .map(|i| f64::from((c[i + 1] - c[i]).length()))
        .fold(0., f64::max);
    3. * leg / CANVAS_PIECES / 2.
}

#[test]
fn a_lopsided_wire_measures_like_an_independent_reference() {
    let probes = [
        pos2(60., 10.),
        pos2(100., 60.),
        pos2(-20., 5.),
        pos2(170., 90.),
        pos2(75., 30.),
        pos2(40., 120.),
    ];
    let (pieces, samples) = (piece_error(LOPSIDED), sample_error(LOPSIDED));
    for p in probes {
        let truth = reference_distance(LOPSIDED, p);
        let by_pieces = f64::from(wire_distance(LOPSIDED, p));
        let by_samples = f64::from(wire_distance_to_samples(LOPSIDED, p));
        assert!(
            (by_pieces - truth).abs() <= pieces + 1e-3,
            "{p:?}: {by_pieces} vs {truth} (±{pieces})"
        );
        assert!(
            by_samples >= truth - 1e-3,
            "{p:?}: samples nearer than the curve"
        );
        assert!(
            by_samples - truth <= samples + pieces,
            "{p:?}: {by_samples} vs {truth}"
        );
        // Reversed, the same distance.
        let back = [LOPSIDED[3], LOPSIDED[2], LOPSIDED[1], LOPSIDED[0]];
        assert!(
            close(wire_distance(back, p), wire_distance(LOPSIDED, p)),
            "{p:?}"
        );
    }
}
