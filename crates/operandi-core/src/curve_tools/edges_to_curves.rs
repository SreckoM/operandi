//! Edges To Curves (spec edges-to-curves-types v1.1, E2C-01..34): the
//! selected edges become curves of one Curve Type. Shared by the Edge
//! tab's command (`pmodel.edgeToCurveCMD`, E2C-01..17) and the Mesh
//! Stack op (`pmodel.edgeToCurve.item`, E2C-30..34, meshop_edges_to_curves.rs).
//!
//! Point lists follow the spec's measured ones. Where Operandi's closed
//! flag draws exactly the same shape it is used (a closed Polyline, a
//! closed Bezier); a closed Spline Curve or B-Spline keeps the measured
//! open list with its wrapped points, because a closed element of those
//! kinds would draw a different shape.
use crate::curves::CurveKind;
use crate::meshop_curve_common::push_curve;
use crate::topology::edge_key;
use crate::{Mesh, Result};
use glam::DVec3;
use std::collections::{BTreeMap, BTreeSet};

/// Bezier Tangent Weight's default, and the weight the command uses
/// (E2C-30, E2C-Q1 answer: Bezier always works, at 0.5).
pub const DEFAULT_BEZIER_WEIGHT: f64 = 0.5;

/// Curve Type (E2C-03), in the reference's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EdgeCurveType {
    #[default]
    Polyline,
    Spline,
    Bezier,
    BSpline,
}

impl EdgeCurveType {
    pub const ALL: [Self; 4] = [Self::Polyline, Self::Spline, Self::Bezier, Self::BSpline];

    pub fn label(self) -> &'static str {
        match self {
            Self::Polyline => "Polyline",
            Self::Spline => "Spline Curve",
            Self::Bezier => "Bezier Curve",
            Self::BSpline => "B-Spline Curve",
        }
    }

    /// The argument's word (`curveType:<word>`).
    pub fn script_name(self) -> &'static str {
        match self {
            Self::Polyline => "polyline",
            Self::Spline => "spline",
            Self::Bezier => "bezier",
            Self::BSpline => "bspline",
        }
    }

    /// From its script name or label, any case.
    pub fn named(word: &str) -> Result<Self> {
        let word = word.trim_matches('"');
        Self::ALL
            .into_iter()
            .find(|t| {
                t.script_name().eq_ignore_ascii_case(word) || t.label().eq_ignore_ascii_case(word)
            })
            .ok_or_else(|| {
                format!("Edges To Curves: curveType is one of polyline, spline, bezier, bspline (not {word})")
            })
    }

    /// The saved index (the op's `crvType`, the order above).
    pub fn index(self) -> u32 {
        Self::ALL.iter().position(|&t| t == self).unwrap_or(0) as u32
    }

    pub fn from_index(i: u32) -> Option<Self> {
        Self::ALL.get(i as usize).copied()
    }
}

/// One curve to add: its points, kind and closure.
pub type CurvePoints = (Vec<DVec3>, CurveKind, bool);

/// Two directions closer to opposite than this count as a tie (E2C-54).
const STRAIGHT_TIE: f64 = 1e-6;

/// The edges as runs of points (E2C-50..54). Every edge is in exactly
/// one run. Where two selected edges meet they join; where three or more
/// meet, the pair closest to straight joins first, then the next pair of
/// the rest, and an edge left over ends there (ties: the pair whose
/// earlier edge was selected first, then by its other edge). A run starts
/// at the free end reached back through its earliest edge's first point;
/// `true` marks a loop, which starts at its earliest edge's first point.
/// Runs come in the order of their earliest selected edge.
pub fn edge_chains(edges: &[(u32, u32)], at: impl Fn(u32) -> DVec3) -> Vec<(Vec<u32>, bool)> {
    let mut seen = BTreeSet::new();
    let list: Vec<(u32, u32)> = edges
        .iter()
        .copied()
        .filter(|&(a, b)| a != b && seen.insert(edge_key(a, b)))
        .collect();
    let other = |e: usize, v: u32| if list[e].0 == v { list[e].1 } else { list[e].0 };
    let mut incident: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (e, &(a, b)) in list.iter().enumerate() {
        incident.entry(a).or_default().push(e);
        incident.entry(b).or_default().push(e);
    }
    // (edge, point) -> the edge it joins at that point.
    let mut link: BTreeMap<(usize, u32), usize> = BTreeMap::new();
    for (&v, here) in &incident {
        let away = |e: usize| (at(other(e, v)) - at(v)).normalize_or_zero();
        for (x, y) in straightest_pairs(here, away) {
            link.insert((x, v), y);
            link.insert((y, v), x);
        }
    }
    let mut used = vec![false; list.len()];
    let mut chains = Vec::new();
    for first in 0..list.len() {
        if used[first] {
            continue;
        }
        // Back to the run's free end, or round to `first` (a loop).
        let (mut e, mut v) = (first, list[first].0);
        for _ in 0..list.len() {
            match link.get(&(e, v)) {
                Some(&n) if n == first => {
                    (e, v) = (first, list[first].0);
                    break;
                }
                Some(&n) => (e, v) = (n, other(n, v)),
                None => break,
            }
        }
        let start = e;
        let mut chain = vec![v];
        let mut closed = false;
        loop {
            used[e] = true;
            let w = other(e, v);
            match link.get(&(e, w)) {
                Some(&n) if n == start => {
                    closed = true;
                    break;
                }
                Some(&n) if !used[n] => {
                    chain.push(w);
                    (e, v) = (n, w);
                }
                _ => {
                    chain.push(w);
                    break;
                }
            }
        }
        chains.push((chain, closed));
    }
    chains
}

/// E2C-54: the pairs of `here` (edge indices, in selection order) that
/// join at one point: two always join; of more, repeatedly the two whose
/// directions `away` from the point are closest to opposite.
fn straightest_pairs(here: &[usize], away: impl Fn(usize) -> DVec3) -> Vec<(usize, usize)> {
    if here.len() == 2 {
        return vec![(here[0], here[1])];
    }
    let mut left: Vec<usize> = here.to_vec();
    let mut pairs = Vec::new();
    while left.len() >= 2 {
        let mut best: Option<(f64, usize, usize)> = None;
        for (i, &x) in left.iter().enumerate() {
            for &y in &left[i + 1..] {
                let angle = away(x).dot(away(y)).clamp(-1., 1.).acos();
                // Lower indices come first, so a tie keeps the earlier pair.
                if best.is_none_or(|(b, _, _)| angle > b + STRAIGHT_TIE) {
                    best = Some((angle, x, y));
                }
            }
        }
        let Some((_, x, y)) = best else { break };
        pairs.push((x, y));
        left.retain(|&e| e != x && e != y);
    }
    pairs
}

/// The curve of `kind` for one run of points (E2C-10..12, E2C-20..22).
pub fn chain_curve(
    points: &[DVec3],
    closed: bool,
    kind: EdgeCurveType,
    weight: f64,
) -> CurvePoints {
    let closed = closed && points.len() >= 3;
    match kind {
        EdgeCurveType::Polyline => (points.to_vec(), CurveKind::Line, closed),
        EdgeCurveType::Spline if closed => {
            // E2C-11: one wrap point before, two after (n + 3 points).
            let n = points.len();
            let mut out = Vec::with_capacity(n + 3);
            out.push(points[n - 1]);
            out.extend_from_slice(points);
            out.extend_from_slice(&points[..2]);
            let kind = CurveKind::Curve {
                start_control: true,
                end_control: true,
            };
            (out, kind, false)
        }
        EdgeCurveType::Spline => {
            let kind = CurveKind::Curve {
                start_control: false,
                end_control: false,
            };
            (points.to_vec(), kind, false)
        }
        EdgeCurveType::BSpline => {
            // E2C-12: the run's points are the controls; a loop repeats
            // its first point at the end.
            let mut out = points.to_vec();
            if closed {
                out.push(points[0]);
            }
            (out, CurveKind::BSpline, false)
        }
        EdgeCurveType::Bezier => (
            bezier_points(points, closed, weight),
            CurveKind::Bezier,
            closed,
        ),
    }
}

/// E2C-20..22: knot, out-handle, in-handle, knot... An inner knot P gets
/// handles P ± (w/4)(next − prev); an open end's handle is
/// P + (w/2)(neighbour − P). A loop's every knot is inner; it is stored
/// closed (the last span ends with the first knot's in-handle).
pub fn bezier_points(points: &[DVec3], closed: bool, weight: f64) -> Vec<DVec3> {
    let n = points.len();
    if n < 2 {
        return points.to_vec();
    }
    let at = |i: isize| points[i.rem_euclid(n as isize) as usize];
    // (in-handle, out-handle) of knot i.
    let handles = |i: usize| -> (DVec3, DVec3) {
        let p = points[i];
        let inner = closed || (i > 0 && i + 1 < n);
        if inner {
            let d = (at(i as isize + 1) - at(i as isize - 1)) * (weight / 4.);
            return (p - d, p + d);
        }
        let neighbour = if i == 0 { points[1] } else { points[n - 2] };
        let h = p + (neighbour - p) * (weight / 2.);
        (h, h)
    };
    let spans = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(3 * spans + 1);
    for (i, &p) in points.iter().enumerate().take(spans) {
        let j = (i + 1) % n;
        out.push(p);
        out.push(handles(i).1);
        out.push(handles(j).0);
    }
    if !closed {
        out.push(points[n - 1]);
    }
    out
}

/// The curves for `edges` of `mesh`: one per run (Single Curve), or one
/// two-point curve per edge (`per_edge`, Curve Per Edge, E2C-32).
pub fn edge_curves(
    mesh: &Mesh,
    edges: &[(u32, u32)],
    kind: EdgeCurveType,
    per_edge: bool,
    weight: f64,
) -> Vec<CurvePoints> {
    let p = |v: u32| mesh.vertices[v as usize];
    if per_edge {
        return edges
            .iter()
            .filter(|&&(a, b)| a != b)
            .map(|&(a, b)| chain_curve(&[p(a), p(b)], false, kind, weight))
            .collect();
    }
    edge_chains(edges, p)
        .into_iter()
        .map(|(chain, closed)| {
            let points: Vec<DVec3> = chain.into_iter().map(p).collect();
            chain_curve(&points, closed, kind, weight)
        })
        .collect()
}

/// Adds `curves` to `mesh` as new elements on new points (E2C-14), with
/// the first polygon's material. Returns the new elements' edges.
pub fn add_curves(mesh: &mut Mesh, curves: &[CurvePoints]) -> Vec<(u32, u32)> {
    let material = mesh.faces.first().map(|f| f.material.clone());
    let mut edges = Vec::new();
    for (points, kind, closed) in curves {
        let f = push_curve(mesh, points, *kind, *closed, None);
        if let Some(material) = &material {
            mesh.faces[f].material = material.clone();
        }
        let ids = &mesh.faces[f].vertices;
        edges.extend(ids.windows(2).map(|w| edge_key(w[0], w[1])));
        if *closed && let (Some(&a), Some(&b)) = (ids.first(), ids.last()) {
            edges.push(edge_key(a, b));
        }
    }
    edges
}

/// What the command made: the edited source mesh, or the new mesh.
pub enum EdgesToCurvesResult {
    /// The source mesh with the curves added, and their edges.
    InPlace(Mesh, Vec<(u32, u32)>),
    /// A mesh holding only the curves (Create New Mesh, E2C-04).
    NewMesh(Mesh),
}

/// The command's geometry (E2C-04..17): Single Curve runs at the default
/// Bezier weight; faces are kept (E2C-17).
pub fn edges_to_curves_geometry(
    mesh: &Mesh,
    edges: &[(u32, u32)],
    kind: EdgeCurveType,
    new_mesh: bool,
) -> Result<EdgesToCurvesResult> {
    let existing: BTreeSet<(u32, u32)> = mesh.edges().into_iter().collect();
    let mut taken = BTreeSet::new();
    let mut ordered = Vec::new();
    for &(a, b) in edges {
        if !existing.contains(&edge_key(a, b)) {
            return Err("A selected edge no longer exists".into());
        }
        if taken.insert(edge_key(a, b)) {
            ordered.push((a, b));
        }
    }
    if ordered.is_empty() {
        return Err("Select edges for Edges To Curves".into());
    }
    let curves = edge_curves(mesh, &ordered, kind, false, DEFAULT_BEZIER_WEIGHT);
    if new_mesh {
        let mut out = Mesh::default();
        add_curves(&mut out, &curves);
        out.validate()?;
        return Ok(EdgesToCurvesResult::NewMesh(out));
    }
    let mut out = mesh.clone();
    let made = add_curves(&mut out, &curves);
    out.validate()?;
    Ok(EdgesToCurvesResult::InPlace(out, made))
}

/// The new item's name (E2C-04).
pub const NEW_MESH_NAME: &str = "Curve Mesh";

impl crate::Editor {
    /// `pmodel.edgeToCurveCMD`: the selected edges (Edge mode) become
    /// curves of `kind`, in the active mesh as one undo step, or in a new
    /// "Curve Mesh" item (`new_mesh`). In place, the source's edge
    /// selection stays and the new curves aren't selected (E2C-41).
    pub(crate) fn edges_to_curves_command(
        &mut self,
        kind: EdgeCurveType,
        new_mesh: bool,
    ) -> Result<()> {
        let label = "Edges To Curves";
        let source = self.edge_insert_target(label)?;
        if self.scene.selection.mode != crate::Mode::Edge {
            return Err(format!("{label} works in Edge mode"));
        }
        let item = self.scene.item(source).ok_or("Missing item")?;
        let edges: Vec<(u32, u32)> = self.scene.selection.edges.iter().copied().collect();
        match edges_to_curves_geometry(&item.mesh, &edges, kind, new_mesh)? {
            EdgesToCurvesResult::InPlace(out, _) => {
                self.publish_edge_edit(source, out, label, None)
            }
            EdgesToCurvesResult::NewMesh(out) => self.add_curve_mesh(source, out, label),
        }
    }

    /// E2C-40/42: a new top-level mesh item holding `mesh`, where the
    /// curves were in the world, as one undo step. It becomes the only
    /// selected item, with nothing selected in it; the mode stays Edge.
    fn add_curve_mesh(&mut self, source: u64, mut mesh: Mesh, label: &str) -> Result<()> {
        let item = self.scene.item(source).ok_or("Missing item")?;
        // Top level: a source under a parent gives its world place to the
        // points; otherwise the new item takes the source's own transform.
        let transform = if item.parent.is_some() {
            let world = self.scene.world_matrix(source)?;
            let placed: Vec<DVec3> = mesh
                .vertices
                .iter()
                .map(|&p| world.transform_point3(p))
                .collect();
            mesh.vertices = placed;
            Default::default()
        } else {
            item.transform.clone()
        };
        let before = self.scene.clone();
        let next = self.scene.next_id.max(self.next_item_id);
        self.scene.next_id = next;
        if let Err(e) = self.scene.new_mesh() {
            self.scene = before;
            return Err(e);
        }
        self.next_item_id = self.scene.next_id;
        let name = self.scene.free_name(NEW_MESH_NAME);
        let id = {
            let new = self.scene.items.last_mut().ok_or("Missing item")?;
            new.name = name;
            new.transform = transform;
            new.parent = None;
            new.mesh = mesh.into();
            new.id
        };
        self.scene.select_item(Some(id));
        let selection = &mut self.scene.selection;
        selection.mode = crate::Mode::Edge;
        selection.vertices.clear();
        selection.edges.clear();
        selection.faces.clear();
        if let Err(e) = self.scene.validate() {
            self.scene = before;
            return Err(e);
        }
        self.record(label.into(), before);
        Ok(())
    }
}
