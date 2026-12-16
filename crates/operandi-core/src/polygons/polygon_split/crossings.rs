//! Plan a straight cut over a connected planar run of polygons.

use super::{TRIPLE_LENGTH_TOLERANCE, chart, require_simple};
use crate::geometry::slice_cut::{self, Chord, CutResult, EdgeCut, Node};
use crate::polygon_triple::TRIPLE_PLANARITY_TOLERANCE;
use crate::{Mesh, Result};
use glam::{DVec2, DVec3};
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
enum Boundary {
    Vertex(u32),
    Edge(EdgeCut),
}

#[derive(Clone, Copy)]
struct Hit {
    along: f64,
    boundary: Boundary,
}

struct Segment {
    start: DVec3,
    end: DVec3,
    direction: DVec3,
    length: f64,
}

impl Segment {
    /// Find the first boundary after entry, provided the interval between
    /// them lies inside this polygon.
    fn exit(&self, mesh: &Mesh, face: usize, entry: f64) -> Option<Hit> {
        let vertices = &mesh.faces[face].vertices;
        let points: Vec<_> = vertices
            .iter()
            .map(|&v| mesh.vertices[v as usize])
            .collect();
        let plane = chart(&points).ok()?;
        let tolerance = TRIPLE_LENGTH_TOLERANCE * plane.extent;
        if [self.start, self.end].iter().any(|&p| {
            (p - points[0]).dot(plane.normal).abs() > TRIPLE_PLANARITY_TOLERANCE * plane.extent
        }) {
            return None;
        }
        require_simple(&plane.points, tolerance).ok()?;
        let side = plane.normal.cross(self.direction).normalize();
        let ring: Vec<_> = points
            .iter()
            .map(|&point| {
                let offset = point - self.start;
                let across = offset.dot(side);
                DVec2::new(
                    offset.dot(self.direction),
                    if across.abs() <= tolerance {
                        0.
                    } else {
                        across
                    },
                )
            })
            .collect();
        let sides = ring
            .iter()
            .copied()
            .zip(ring.iter().copied().cycle().skip(1));
        let mut next: Option<Hit> = None;
        for (i, (a, b)) in sides.clone().enumerate() {
            let hit = if a.y == 0. {
                Hit {
                    along: a.x,
                    boundary: Boundary::Vertex(vertices[i]),
                }
            } else if a.y * b.y < 0. {
                let t = a.y / (a.y - b.y);
                Hit {
                    along: a.x + t * (b.x - a.x),
                    boundary: Boundary::Edge(EdgeCut {
                        a: vertices[i],
                        b: vertices[(i + 1) % vertices.len()],
                        t,
                        at: None,
                    }),
                }
            } else {
                continue;
            };
            if hit.along > entry + tolerance
                && hit.along <= self.length + tolerance
                && next.is_none_or(|previous| hit.along < previous.along)
            {
                next = Some(hit);
            }
        }
        let next = next?;
        let middle = (entry + next.along) * 0.5;
        // Test the midpoint with a ray along the cut line. A collinear
        // boundary interval is already on an edge and needs no chord.
        let mut inside = false;
        for (a, b) in sides {
            if a.y == 0. && b.y == 0. && (a.x.min(b.x)..=a.x.max(b.x)).contains(&middle) {
                return None;
            }
            if (a.y > 0.) != (b.y > 0.) && a.x + (b.x - a.x) * a.y / (a.y - b.y) > middle {
                inside = !inside;
            }
        }
        inside.then_some(next)
    }
}

pub(super) fn cut_across_faces(mesh: &Mesh, from: u32, to: u32) -> Result<Option<CutResult>> {
    let start = mesh.vertices[from as usize];
    let end = mesh.vertices[to as usize];
    let direction = end - start;
    let Some(unit) = direction.try_normalize() else {
        return Ok(None);
    };
    let segment = Segment {
        start,
        end,
        direction: unit,
        length: direction.length(),
    };
    let point_faces = mesh.point_faces();
    let mut at = Hit {
        along: 0.,
        boundary: Boundary::Vertex(from),
    };
    let mut node = Node::Point(from);
    let mut visited = BTreeSet::new();
    let mut cuts = Vec::new();
    let mut chords = Vec::new();
    loop {
        let faces = match at.boundary {
            Boundary::Vertex(v) => point_faces.of(v).iter().map(|&f| f as usize).collect(),
            Boundary::Edge(cut) => slice_cut::faces_of_edge(mesh, &point_faces, cut.a, cut.b),
        };
        let mut exits = faces.into_iter().filter_map(|f| {
            if visited.contains(&f)
                || mesh.is_polyline(f)
                || mesh.attributes.degenerate_faces.contains(&(f as u32))
            {
                return None;
            }
            segment.exit(mesh, f, at.along).map(|exit| (f, exit))
        });
        let (face, exit) = match (exits.next(), exits.next()) {
            (Some(only), None) => only,
            _ => return Ok(None),
        };
        let next_node = match exit.boundary {
            Boundary::Vertex(v) => Node::Point(v),
            Boundary::Edge(cut) => {
                let index = cuts.len();
                cuts.push(cut);
                Node::Cut(index)
            }
        };
        chords.push(Chord {
            face,
            from: node,
            to: next_node,
            through: Vec::new(),
        });
        if next_node == Node::Point(to) {
            break;
        }
        visited.insert(face);
        at = exit;
        node = next_node;
    }
    if cuts.is_empty() {
        return Ok(None);
    }
    slice_cut::cut(mesh, &cuts, &[], &chords).map(Some)
}
