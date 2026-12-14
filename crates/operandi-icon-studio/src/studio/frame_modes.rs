//! The mode bar's Center and Pivot selection-mode icons (the nested
//! Center / Pivot button beside Materials). Both show the same clay cube
//! with its frame drawn apart from it, as the viewport draws it in those
//! modes: Center a ring round a dot at the item's origin, Pivot a diamond
//! with a line back to the origin.
use super::*;

/// The item: a clay cube up and to the left of the picture's middle, so
/// the markers sit right of it, clear of the shadows the key light (from
/// the upper left) casts.
const CUBE_AT: (f64, f64) = (-0.25, 0.12);
/// The item cube's edge length.
const CUBE_SIZE: f64 = 0.8;
/// Where the origin sits in the picture: lower right, clear of the cube.
const ORIGIN_AT: (f64, f64) = (0.48, -0.48);
/// Where the pivot sits in the picture: upper right, above the origin.
const PIVOT_AT: (f64, f64) = (0.5, 0.42);
/// How far the markers are pulled toward the camera, so the cube never
/// hides them (along the view, so they keep their place in the picture).
const TOWARD_CAMERA: f64 = 0.6;
/// The Center ring's radius and wire thickness.
const RING_RADIUS: f64 = 0.27;
const RING_WIRE: f64 = 0.07;
/// Segments round the Center ring.
const RING_STEPS: u32 = 48;
/// The dot in the ring (Center) or at the origin end of the line (Pivot).
const DOT_RADIUS: f64 = 0.1;
/// The Pivot diamond's half-height and thickness.
const DIAMOND_RADIUS: f64 = 0.26;
const DIAMOND_DEPTH: f64 = 0.12;
/// The Pivot line's thickness.
const LINE_WIRE: f64 = 0.04;

/// The slug of a Center / Pivot mode sample, or `None` for any other.
pub(super) fn slug(sample: Sample) -> Option<&'static str> {
    Some(match sample {
        Sample::CenterMode => "center-mode",
        Sample::PivotMode => "pivot-mode",
        _ => return None,
    })
}

/// The mesh of a Center / Pivot mode sample, or `None` for any other.
pub(super) fn sample_mesh(sample: Sample) -> Result<Option<Mesh>> {
    Ok(Some(match sample {
        Sample::CenterMode => center_mode()?,
        Sample::PivotMode => pivot_mode()?,
        _ => return Ok(None),
    }))
}

/// A point at (x, y) in the picture (screen right and up), pulled
/// toward the camera.
fn marker_at((x, y): (f64, f64)) -> DVec3 {
    let (right, up) = screen_axes();
    right * x + up * y + DVec3::ONE.normalize() * TOWARD_CAMERA
}

fn item_cube() -> Result<Mesh> {
    let (right, up) = screen_axes();
    cube_at(right * CUBE_AT.0 + up * CUBE_AT.1, CUBE_SIZE, CLAY)
}

/// Center: the cube, and a selected ring round a selected dot at its
/// origin, facing the viewer as the view's Center marker does.
fn center_mode() -> Result<Mesh> {
    let (right, up) = screen_axes();
    let origin = marker_at(ORIGIN_AT);
    let ring: Vec<DVec3> = (0..=RING_STEPS)
        .map(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / f64::from(RING_STEPS);
            origin + (right * a.cos() + up * a.sin()) * RING_RADIUS
        })
        .collect();
    merge(vec![
        item_cube()?,
        tube(&ring, RING_WIRE, 12, "Selected")?,
        ball(origin, DOT_RADIUS, "Selected")?,
    ])
}

/// Pivot: the cube, a selected diamond facing the viewer at the pivot
/// and an ink line down to an ink dot at the origin, as the view draws it.
fn pivot_mode() -> Result<Mesh> {
    let (right, up) = screen_axes();
    let toward = DVec3::ONE.normalize();
    let origin = marker_at(ORIGIN_AT);
    let pivot = marker_at(PIVOT_AT);
    let r = DIAMOND_RADIUS;
    let diamond = slab(
        &[(0., -r), (r, 0.), (0., r), (-r, 0.)],
        DIAMOND_DEPTH,
        "Selected",
    )?;
    let diamond = deformed(diamond, |v| pivot + right * v.x + up * v.y + toward * v.z);
    merge(vec![
        item_cube()?,
        tube(&[origin, pivot], LINE_WIRE, 10, "Ink")?,
        ball(origin, DOT_RADIUS, "Ink")?,
        diamond,
    ])
}
