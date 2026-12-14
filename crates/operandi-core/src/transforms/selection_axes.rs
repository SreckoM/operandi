//! A-SEL and C-BORDER (AC-RULES v6): the axes the Selection and Selection
//! Border Action Centers give every tool, and Selection Border's border.
//!
//! **AFS-02 (2026-12-14).** The frame is worked out in the item's own
//! space and turns with the item; X and Z each point so that their largest
//! part is positive, Y = Z × X.
//!
//! **A-SEL.** The frame is the principal axes of the points the tool moves
//! (the eigenvectors of their covariance about their average): X along the
//! largest spread, Y the middle one, Z the least. A flat patch gets Z across
//! it, a long strip X along its length. It replaces "Y = the average
//! normal" (2026-11-27), and it never refuses a selection for its shape.
//!
//! **C-BORDER.** The border edges are edges of selected polygons that an
//! unselected polygon uses too; open mesh edges don't count.
use crate::{Mesh, Mode, Selection};
use glam::{DMat3, DMat4, DVec3};
use std::collections::{BTreeMap, BTreeSet};

/// A-SEL "Ties": spreads within this (relative to the largest) are equal.
const TIE: f64 = 1e-6;
/// A component smaller than this counts as zero in the sign rules.
const ZERO: f64 = 1e-9;

/// A-SEL's frame for `points` (columns X, Y, Z; right-handed), in the
/// space the points are given in (the item's own space, AFS-02 rule 1).
///
/// Signs (AFS-02 rule 3): X and Z each point so that their largest part is
/// positive (a near tie in size goes to the first of X, Y, Z); Y = Z × X.
/// The polygons' normals no longer choose Z's side: a patch facing down
/// gets the same Z as one facing up, as measured (2026-12-14).
///
/// Ties: where two spreads are equal, the higher-ranked axis of the pair
/// takes the direction nearest X (then Y, then Z) made square to the third
/// axis. `None` (no preferred direction: World) when all three are equal
/// or there are fewer than two points.
pub fn principal_frame(points: &[DVec3]) -> Option<DMat3> {
    if points.len() < 2 {
        return None;
    }
    let [(most, e0), (middle, _), (least, e2)] = crate::action_center::principal_axes(points);
    if !(most.is_finite() && most > 1e-24) {
        // Every point in one place.
        return None;
    }
    let equal = |a: f64, b: f64| (a - b).abs() <= TIE * most;
    if equal(most, least) {
        return None;
    }
    let (x, z) = if equal(most, middle) {
        // X and Y tie; Z is settled, X goes nearest X across it.
        (nearest_world_axis(e2), e2)
    } else if equal(middle, least) {
        // Y and Z tie; X is settled, Y goes nearest X across it.
        (e0, e0.cross(nearest_world_axis(e0)))
    } else {
        (e0, e2)
    };
    let x = largest_part_positive(x);
    // Squared up against X, so the frame is exactly orthonormal.
    let z = (z - x * z.dot(x)).normalize_or_zero();
    if z == DVec3::ZERO || !z.is_finite() {
        return None;
    }
    let z = largest_part_positive(z);
    Some(DMat3::from_cols(x, z.cross(x), z))
}

/// Relative size under which two parts of a unit direction count as equal
/// for `largest_part_positive` (a direction exactly between two axes).
const PART_TIE: f64 = 1e-9;

/// `v` or `-v`: the one whose largest part is positive (AFS-02 rule 3);
/// parts equal in size go to the first of X, Y, Z.
pub fn largest_part_positive(v: DVec3) -> DVec3 {
    let parts = v.to_array();
    let most = parts.iter().fold(0f64, |m, c| m.max(c.abs()));
    match parts
        .into_iter()
        .find(|c| c.abs() >= most - PART_TIE && c.abs() > ZERO)
    {
        Some(c) if c < 0. => -v,
        _ => v,
    }
}

/// An item-space frame placed in the world by the item's matrix `world`:
/// X by the matrix, Z (a normal) by its inverse transpose, squared up and
/// right-handed again. `None` when the matrix flattens it.
pub fn frame_to_world(axes: DMat3, world: DMat4) -> Option<DMat3> {
    let linear = DMat3::from_mat4(world);
    if linear == DMat3::IDENTITY {
        return Some(axes);
    }
    let z = (linear.inverse().transpose() * axes.z_axis).normalize_or_zero();
    let y = z.cross(linear * axes.x_axis).normalize_or_zero();
    let ok = |v: DVec3| v.is_finite() && v != DVec3::ZERO;
    (ok(z) && ok(y)).then(|| DMat3::from_cols(y.cross(z), y, z))
}

/// The world's axes seen in the item's own space, as an item-space frame
/// (X by the inverse matrix, Z as a normal by the transpose, squared up),
/// so `frame_to_world` gives them back. The identity for an unturned item.
pub fn world_axes_in_item(world: DMat4) -> DMat3 {
    let linear = DMat3::from_mat4(world);
    if linear == DMat3::IDENTITY || linear.determinant().abs() <= 1e-300 {
        return DMat3::IDENTITY;
    }
    let x = (linear.inverse() * DVec3::X).normalize_or_zero();
    let z = (linear.transpose() * DVec3::Z).normalize_or_zero();
    let y = z.cross(x).normalize_or_zero();
    if y == DVec3::ZERO || !y.is_finite() {
        return DMat3::IDENTITY;
    }
    DMat3::from_cols(y.cross(z), y, z)
}

/// World X made square to unit `axis`; world Y, then world Z, when the
/// one before runs along `axis`.
fn nearest_world_axis(axis: DVec3) -> DVec3 {
    [DVec3::X, DVec3::Y, DVec3::Z]
        .into_iter()
        .map(|w| w - axis * w.dot(axis))
        .find(|v| v.length() > 1e-6)
        .map_or(DVec3::X, DVec3::normalize)
}

/// A-SEL for a mesh's selection, in world space (`world` is the item's
/// world matrix).
///
/// The points are the ones the tool moves: the selected points, both ends
/// of each selected edge, every corner of each selected polygon; every
/// point with nothing selected. The frame is worked out in the item's own
/// space and turns with the item (AFS-02 rule 1), so typed values go the
/// same way on a turned item as on an unturned one.
///
/// `side` (S-02, Symmetry): only what is on the side it accepts counts
/// (it is asked about a point's place in the item's own space): a selected
/// point on that side; a selected polygon with a corner there, with all
/// its corners; a selected edge with an end there, with both ends. So a
/// polygon lying across the plane counts whole, its corners on the other
/// side too (ACR-Q10: the two recorded cases with such a polygon,
/// ACS-H-select-x-PC-scale and -pairstraddle-scale, were scaled along
/// exactly these axes; the edge rule follows by analogy). Nothing there
/// gives World, and so does a selection with no preferred direction (a
/// whole cube, AFS-02).
pub fn selection_axes(
    mesh: &Mesh,
    selection: &Selection,
    world: DMat4,
    side: Option<&dyn Fn(DVec3) -> bool>,
) -> DMat3 {
    let points = moved_points(mesh, selection, side);
    principal_frame(&points)
        .and_then(|axes| frame_to_world(axes, world))
        .unwrap_or(DMat3::IDENTITY)
}

/// The item-space positions of the points A-SEL reads (`selection_axes`),
/// each once.
pub fn moved_points(
    mesh: &Mesh,
    selection: &Selection,
    side: Option<&dyn Fn(DVec3) -> bool>,
) -> Vec<DVec3> {
    let count = mesh.vertices.len();
    let nothing = match selection.mode {
        Mode::Vertex => selection.vertices.is_empty(),
        Mode::Edge => selection.edges.is_empty(),
        Mode::Polygon => selection.faces.is_empty(),
        Mode::Item | Mode::Center | Mode::Pivot => true,
    };
    let keeps = |v: u32| {
        mesh.vertices
            .get(v as usize)
            .is_some_and(|&p| side.is_none_or(|keep| keep(p)))
    };
    // One flag per point, so each counts once however often it is named.
    let mut moved = vec![false; count];
    let mut mark = |v: u32| {
        if let Some(flag) = moved.get_mut(v as usize) {
            *flag = true;
        }
    };
    if nothing {
        (0..count as u32).filter(|&v| keeps(v)).for_each(&mut mark);
    } else {
        match selection.mode {
            Mode::Vertex => selection
                .vertices
                .iter()
                .copied()
                .filter(|&v| keeps(v))
                .for_each(&mut mark),
            Mode::Edge => {
                for &(a, b) in &selection.edges {
                    if keeps(a) || keeps(b) {
                        mark(a);
                        mark(b);
                    }
                }
            }
            _ => {
                for &f in &selection.faces {
                    if let Some(face) = mesh.faces.get(f as usize)
                        && face.vertices.iter().any(|&v| keeps(v))
                    {
                        face.vertices.iter().copied().for_each(&mut mark);
                    }
                }
            }
        }
    }
    moved
        .iter()
        .zip(&mesh.vertices)
        .filter(|(flag, _)| **flag)
        .map(|(_, &p)| p)
        .collect()
}

/// C-BORDER: the points of the border edges of polygons `faces` of `mesh`:
/// edges of those polygons that at least one other polygon uses too. Open
/// edges (one polygon only) and edges inside the group don't count. Empty
/// when there is no such edge (a whole closed mesh, an open sheet picked
/// whole).
pub fn border_points(mesh: &Mesh, faces: impl IntoIterator<Item = usize>) -> BTreeSet<u32> {
    let chosen: BTreeSet<usize> = faces
        .into_iter()
        .filter(|&f| f < mesh.faces.len() && !mesh.is_polyline(f))
        .collect();
    let mut uses: BTreeMap<(u32, u32), usize> = BTreeMap::new();
    for &f in &chosen {
        let face = &mesh.faces[f].vertices;
        for (i, &a) in face.iter().enumerate() {
            let b = face[(i + 1) % face.len()];
            *uses.entry(crate::topology::edge_key(a, b)).or_default() += 1;
        }
    }
    let on_edge = mesh.edge_faces();
    uses.into_iter()
        .filter(|(edge, chosen_uses)| {
            on_edge
                .get(edge)
                .is_some_and(|all| all.len() > *chosen_uses)
        })
        .flat_map(|((a, b), _)| [a, b])
        .collect()
}

/// C-BORDER's points for a selection: `border_points` of the selected
/// polygons. Empty in Edge, Vertex and Item mode, where Selection Border is
/// Selection.
pub fn selection_border_points(mesh: &Mesh, selection: &Selection) -> BTreeSet<u32> {
    if selection.mode != Mode::Polygon {
        return BTreeSet::new();
    }
    border_points(mesh, selection.faces.iter().map(|&f| f as usize))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: DVec3, b: DVec3) {
        assert!((a - b).length() < 1e-9, "{a:?} != {b:?}");
    }

    /// The corners of a box of half sizes `h`, turned by `turn`.
    fn box_points(h: DVec3, turn: glam::DQuat) -> Vec<DVec3> {
        let mut out = Vec::new();
        for x in [-1., 1.] {
            for y in [-1., 1.] {
                for z in [-1., 1.] {
                    out.push(turn * (h * DVec3::new(x, y, z)) + DVec3::new(3., -2., 5.));
                }
            }
        }
        out
    }

    #[test]
    fn x_is_the_largest_spread_and_z_the_least() {
        let turn = glam::DQuat::from_rotation_z(0.3) * glam::DQuat::from_rotation_x(-0.5);
        let f = principal_frame(&box_points(DVec3::new(1., 3., 2.), turn)).unwrap();
        // The box's own Y is longest, its Z next, its X shortest.
        assert!(f.x_axis.dot(turn * DVec3::Y).abs() > 1. - 1e-9);
        assert!(f.y_axis.dot(turn * DVec3::Z).abs() > 1. - 1e-9);
        assert!(f.z_axis.dot(turn * DVec3::X).abs() > 1. - 1e-9);
        close(f.x_axis, largest_part_positive(f.x_axis));
        close(f.z_axis, largest_part_positive(f.z_axis));
        close(f.y_axis, f.z_axis.cross(f.x_axis));
    }

    /// AFS-02 rule 3: X and Z point so their largest part is positive;
    /// the polygons' facing doesn't choose Z's side any more.
    #[test]
    fn largest_part_of_x_and_z_is_positive() {
        let flat: Vec<DVec3> = [(0., 0.), (4., 0.), (4., 1.), (0., 1.)]
            .map(|(x, z)| DVec3::new(x, 0., z))
            .to_vec();
        let f = principal_frame(&flat).unwrap();
        close(f.x_axis, DVec3::X);
        close(f.z_axis, DVec3::Y);
        close(f.y_axis, -DVec3::Z);
        // The measured L-patch directions keep their signs.
        close(
            largest_part_positive(DVec3::new(0., 0.316, -0.949)),
            DVec3::new(0., -0.316, 0.949),
        );
        close(
            largest_part_positive(DVec3::new(0.541, 0.58, -0.609)),
            DVec3::new(-0.541, -0.58, 0.609),
        );
    }

    #[test]
    fn ties_take_the_direction_nearest_world_x() {
        // A square turned 45° in the ground plane: X and Y tie.
        let square: Vec<DVec3> = [(1., 0.), (0., 1.), (-1., 0.), (0., -1.)]
            .map(|(x, z)| DVec3::new(x, 0., z))
            .to_vec();
        let f = principal_frame(&square).unwrap();
        close(f.x_axis, DVec3::X);
        close(f.z_axis, DVec3::Y);
        // A square bar along world Z: Y and Z tie, Y goes nearest world X.
        let bar =
            principal_frame(&box_points(DVec3::new(1., 1., 4.), glam::DQuat::IDENTITY)).unwrap();
        close(bar.x_axis, DVec3::Z);
        assert!(bar.y_axis.dot(DVec3::X).abs() > 1. - 1e-9);
        close(bar.y_axis, bar.z_axis.cross(bar.x_axis));
        // A straight line: the same tie.
        let line = principal_frame(&[DVec3::ZERO, DVec3::new(0., 2., 0.)]).unwrap();
        close(line.x_axis, DVec3::Y);
        assert!(line.y_axis.dot(DVec3::X).abs() > 1. - 1e-9);
    }

    #[test]
    fn nothing_to_go_on_is_world() {
        let cube = box_points(DVec3::ONE, glam::DQuat::from_rotation_y(0.4));
        assert_eq!(principal_frame(&cube), None);
        assert_eq!(principal_frame(&[]), None);
        assert_eq!(principal_frame(&[DVec3::ONE]), None);
        assert_eq!(principal_frame(&[DVec3::ONE, DVec3::ONE]), None);
    }
}
