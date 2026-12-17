//! `MeshCarry` step 2: `append_mesh` now runs on the shared helper. The
//! function as it was before (main 119135084, `geometry/mesh_attributes.rs`)
//! is kept at the bottom of this file word for word as the reference, and
//! random meshes must come out equal, refusals included: partly filled
//! maps, maps of the same name with different contents on both sides, UV
//! seams (equal coordinates, different record ids), typed maps that
//! disagree, unknown normal-map orders, UV ids running out, exceptional
//! edges, and invalid meshes.
use super::append;
use crate::mesh_attributes::absent_normal_rows;
use crate::{
    Face, Mesh, MeshAttributes, MeshCrease, NormalRow, PolygonRepresentation, Result, SetKind,
    SetRef, TypedMap,
};
use glam::{DVec2, DVec3, DVec4};
use std::collections::BTreeMap;

/// Random pairs each check runs on.
const ROUNDS: u64 = 300;

/// A small repeatable random source (an LCG; the constants are Knuth's
/// MMIX ones), so a failure names a round that fails again.
struct Random(u64);
impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
    fn unit(&mut self) -> f64 {
        self.below(1000) as f64 / 1000.
    }
}

/// Map names come from a small pool, so the two sides of an append often
/// share a name with different contents.
fn names(r: &mut Random) -> Vec<String> {
    (0..3)
        .filter(|_| r.chance(45))
        .map(|i| format!("map {i}"))
        .collect()
}

fn face(vertices: Vec<u32>, r: &mut Random) -> Face {
    let n = vertices.len();
    Face {
        vertices,
        uv: r
            .chance(20)
            .then(|| (0..n).map(|_| DVec2::new(r.unit(), r.unit())).collect()),
        material: format!("material {}", r.below(3)),
        smooth: r.chance(50),
        part: r.chance(40).then(|| format!("part {}", r.below(3))),
        material_label: r.chance(20).then(|| "label".to_string()),
    }
}

/// Valid geometry: a strip of quads sharing edges, loose triangles, and
/// now and then two fins on one strip edge (an exceptional edge, recorded
/// in the ledger as `validate` wants).
fn random_geometry(r: &mut Random) -> Mesh {
    let mut mesh = Mesh::default();
    let quads = r.below(4);
    if quads > 0 {
        for i in 0..=quads {
            mesh.vertices.push(DVec3::new(i as f64, 0., 0.));
            mesh.vertices.push(DVec3::new(i as f64, 1., 0.));
        }
        for i in 0..quads as u32 {
            let f = face(vec![2 * i, 2 * i + 2, 2 * i + 3, 2 * i + 1], r);
            mesh.faces.push(f);
        }
        if r.chance(20) {
            for z in [1., -1.] {
                mesh.vertices.push(DVec3::new(0., 0.5, z));
                let p = mesh.vertices.len() as u32 - 1;
                let f = face(vec![0, 1, p], r);
                mesh.faces.push(f);
            }
        }
    }
    for t in 0..r.below(3) {
        let base = mesh.vertices.len() as u32;
        let z = 5. + t as f64;
        mesh.vertices.extend([
            DVec3::new(0., 0., z),
            DVec3::new(1., 0., z),
            DVec3::new(0., 1., z),
        ]);
        let f = face(vec![base, base + 1, base + 2], r);
        mesh.faces.push(f);
    }
    // A point no polygon uses.
    if r.chance(20) {
        mesh.vertices.push(DVec3::splat(9.));
    }
    mesh.attributes.extrude_edge_uses = (*mesh.exceptional_edge_uses()).clone();
    mesh
}

/// Corner rows, filled at `percent` of the corners.
fn rows<T>(
    r: &mut Random,
    faces: &[Face],
    percent: u64,
    mut cell: impl FnMut(&mut Random) -> T,
) -> Vec<Vec<Option<T>>> {
    faces
        .iter()
        .map(|f| {
            f.vertices
                .iter()
                .map(|_| r.chance(percent).then(|| cell(r)))
                .collect()
        })
        .collect()
}

/// Point-keyed values on some of the points.
fn on_points<T>(
    r: &mut Random,
    points: usize,
    mut value: impl FnMut(&mut Random) -> T,
) -> BTreeMap<u32, T> {
    let mut out = BTreeMap::new();
    for v in 0..points as u32 {
        if r.chance(40) {
            out.insert(v, value(r));
        }
    }
    out
}

/// UV maps with record ids. A corner's coordinates depend on its point and
/// one of two islands; its id on point, island and a random seam bit, so
/// equal coordinates can carry different ids. Ids sometimes start near
/// the top of `u32`, so an append can run out of them.
fn random_uvs(r: &mut Random, mesh: &mut Mesh) {
    for name in names(r) {
        // The highest possible id here is `base + 4 * points - 1`.
        let top = u32::MAX - 4 * mesh.vertices.len() as u32;
        let base = if r.chance(10) { top } else { 0 };
        let with_ids = r.chance(70);
        let mut coords = Vec::new();
        let mut ids = Vec::new();
        for f in mesh.faces.iter() {
            let (mut c, mut i) = (Vec::new(), Vec::new());
            for &v in &f.vertices {
                let island = r.below(2) as u32;
                let uv = r
                    .chance(75)
                    .then(|| DVec2::new(v as f64 * 0.1 + island as f64 * 0.5, island as f64));
                let id = (uv.is_some() && r.chance(80))
                    .then(|| base + v * 4 + island * 2 + r.below(2) as u32);
                c.push(uv);
                i.push(id);
            }
            coords.push(c);
            ids.push(i);
        }
        let points = mesh.vertices.len();
        if r.chance(40) {
            let uvs = on_points(r, points, |r| DVec2::new(r.unit(), r.unit()));
            mesh.attributes.point_uvs.insert(name.clone(), uvs);
        }
        if with_ids {
            mesh.attributes.uv_records.insert(name.clone(), ids);
        }
        mesh.uv_maps.insert(name, coords);
    }
}

fn random_point_data(r: &mut Random, a: &mut MeshAttributes, points: usize, faces: &[Face]) {
    for name in names(r) {
        let corners = if r.chance(40) {
            Vec::new()
        } else {
            rows(r, faces, 60, |r| vec![r.unit()])
        };
        let map = TypedMap {
            kind: "weight1".into(),
            dimension: 1,
            zero_default: r.chance(10),
            points: on_points(r, points, |r| vec![r.unit()]),
            corners,
        };
        a.typed_maps.insert(name, map);
    }
    for name in names(r) {
        a.vertex_sets
            .insert(name, on_points(r, points, |_| ()).into_keys().collect());
    }
    for name in names(r) {
        a.relative_morphs
            .insert(name, on_points(r, points, |r| DVec3::splat(r.unit())));
    }
    for name in names(r) {
        a.point_weights
            .insert(name, on_points(r, points, Random::unit));
    }
    for name in names(r) {
        a.point_colors
            .insert(name, on_points(r, points, |r| DVec4::splat(r.unit())));
    }
}

fn random_polygon_data(r: &mut Random, a: &mut MeshAttributes, faces: &[Face]) {
    let count = faces.len() as u32;
    for name in names(r) {
        a.polygon_sets
            .insert(name, (0..count).filter(|_| r.chance(40)).collect());
    }
    for name in names(r) {
        a.corner_weights
            .insert(name, rows(r, faces, 60, Random::unit));
    }
    for name in names(r) {
        a.corner_colors
            .insert(name, rows(r, faces, 60, |r| DVec4::splat(r.unit())));
    }
    for name in names(r) {
        let normals = rows(r, faces, 60, |r| DVec3::splat(r.unit()));
        a.corner_normals
            .insert(name, normals.into_iter().map(NormalRow::from).collect());
    }
    // Usually a recorded order (sometimes reversed); without one, more
    // than one map is refused.
    if r.chance(75) {
        a.normal_map_order = a.corner_normals.keys().cloned().collect();
        if r.chance(50) {
            a.normal_map_order.reverse();
        }
    }
    if r.chance(50) {
        a.smoothing_labels = (0..count)
            .map(|i| r.chance(50).then(|| format!("group {}", i % 2)))
            .collect();
    }
    if r.chance(50) {
        a.representations = (0..count)
            .map(|_| {
                if r.chance(50) {
                    PolygonRepresentation::Subdivs
                } else {
                    PolygonRepresentation::Face
                }
            })
            .collect();
    }
    a.degenerate_faces = (0..count).filter(|_| r.chance(15)).collect();
}

fn random_edge_and_mesh_data(r: &mut Random, mesh: &mut Mesh) {
    let edges = mesh.edges();
    let points = mesh.vertices.len() as u32;
    let a = &mut mesh.attributes;
    for name in names(r) {
        let set = (0..r.below(4))
            .filter(|_| points > 1)
            .map(|_| {
                let x = r.below(points as usize - 1) as u32;
                (x, x + 1 + r.below((points - x - 1) as usize) as u32)
            })
            .collect();
        a.edge_sets.insert(name, set);
    }
    a.creases.clear();
    for &(a_point, b_point) in edges.iter() {
        if r.chance(25) {
            a.creases.push(MeshCrease {
                a: a_point,
                b: b_point,
                weight: r.unit(),
            });
        }
    }
    for name in names(r) {
        let group = (0..r.below(4))
            .map(|i| SetRef {
                kind: if r.chance(50) {
                    SetKind::Polygon
                } else {
                    SetKind::Vertex
                },
                name: format!("map {i}"),
            })
            .collect();
        a.set_groups.insert(name, group);
    }
    a.current_uv_map = r.chance(30).then(|| format!("map {}", r.below(3)));
}

/// A valid mesh with partly filled extra data; now and then (5%) one that
/// isn't valid, which both versions must refuse.
fn random_mesh(r: &mut Random) -> Mesh {
    let mut mesh = random_geometry(r);
    let faces: Vec<Face> = mesh.faces.to_vec();
    let points = mesh.vertices.len();
    random_uvs(r, &mut mesh);
    random_point_data(r, &mut mesh.attributes, points, &faces);
    random_polygon_data(r, &mut mesh.attributes, &faces);
    random_edge_and_mesh_data(r, &mut mesh);
    if r.chance(5) {
        mesh.attributes
            .vertex_sets
            .insert("bad".into(), [points as u32 + 3].into());
    }
    mesh
}

#[test]
fn append_matches_the_old_code() {
    let (mut kept, mut refused) = (0, BTreeMap::<String, usize>::new());
    for round in 0..ROUNDS {
        let mut r = Random(round);
        let target = random_mesh(&mut r);
        let generated = random_mesh(&mut r);
        let (mut old, mut new) = (target.clone(), target.clone());
        let old_result = old_append_mesh(&mut old, generated.clone());
        let new_result = append(&mut new, generated);
        assert_eq!(old_result, new_result, "round {round}");
        assert_eq!(old, new, "round {round}");
        match new_result {
            Ok(()) => kept += 1,
            Err(e) => {
                assert_eq!(new, target, "round {round}: a refusal changed the mesh");
                *refused.entry(e).or_default() += 1;
            }
        }
    }
    // The check means something only if most appends go through and every
    // kind of refusal shows up.
    assert!(
        kept > ROUNDS as usize / 2,
        "only {kept} appends went through"
    );
    for reason in [
        "Incompatible typed map",
        "Normal-map creation order is unknown",
        "UV record identity budget exhausted",
        "Invalid vertex set",
    ] {
        assert!(
            refused.keys().any(|e| e.starts_with(reason)),
            "no refusal \"{reason}\" in {refused:?}"
        );
    }
}

/// Appending a mesh to itself: every map has the same name on both sides,
/// so this is the "same name, contents joined" case at its fullest.
#[test]
fn appending_a_mesh_to_itself_matches_the_old_code() {
    for round in 0..ROUNDS / 3 {
        let mut r = Random(round ^ 0xa99e);
        let mesh = random_mesh(&mut r);
        let (mut old, mut new) = (mesh.clone(), mesh.clone());
        assert_eq!(
            old_append_mesh(&mut old, mesh.clone()),
            append(&mut new, mesh),
            "round {round}"
        );
        assert_eq!(old, new, "round {round}");
    }
}

#[test]
fn plain_meshes_take_the_fast_path_with_the_same_result() {
    for round in 0..ROUNDS / 3 {
        let mut r = Random(round ^ 0x91a1);
        let (target, generated) = (random_geometry(&mut r), random_geometry(&mut r));
        let (mut old, mut new) = (target.clone(), target);
        assert_eq!(
            old_append_mesh(&mut old, generated.clone()),
            append(&mut new, generated),
            "round {round}"
        );
        assert_eq!(old, new, "round {round}");
    }
}

/// UV seams: two corners on one point with equal coordinates and
/// different ids stay two ids after an append, and the incoming ids move
/// past the target's.
#[test]
fn uv_seams_survive_an_append() {
    let mut r = Random(3);
    let mut mesh = Mesh {
        vertices: vec![DVec3::ZERO, DVec3::X, DVec3::Y, DVec3::new(1., 1., 0.)],
        ..Default::default()
    };
    for f in [[0, 1, 2], [1, 3, 2]] {
        mesh.faces.push(face(f.to_vec(), &mut r));
    }
    // Point 2 is in both polygons with equal coordinates, but on two
    // islands: ids 2 and 5.
    let same = Some(DVec2::new(0.5, 0.5));
    mesh.uv_maps.insert(
        "uv".into(),
        vec![vec![None, None, same], vec![None, None, same]],
    );
    mesh.attributes.uv_records.insert(
        "uv".into(),
        vec![vec![None, None, Some(2)], vec![None, None, Some(5)]],
    );
    mesh.validate().unwrap();
    let (mut old, mut new) = (mesh.clone(), mesh.clone());
    old_append_mesh(&mut old, mesh.clone()).unwrap();
    append(&mut new, mesh).unwrap();
    assert_eq!(old, new);
    assert_eq!(
        new.attributes.uv_records["uv"],
        [2, 5, 8, 11].map(|id| vec![None, None, Some(id)]).to_vec()
    );
}

/// Polygons in each speed-probe mesh.
const PROBE_FACES: usize = 1_000_000;

/// A grid-free million quads (all on four points: `validate` only needs
/// each polygon to be non-flat on its own) with a UV map, UV ids and a
/// normal map.
fn probe_mesh(faces: usize) -> Mesh {
    let mut mesh = Mesh {
        vertices: (0..faces)
            .flat_map(|i| {
                let x = i as f64;
                [
                    DVec3::new(x, 0., 0.),
                    DVec3::new(x + 1., 0., 0.),
                    DVec3::new(x + 1., 1., 0.),
                    DVec3::new(x, 1., 0.),
                ]
            })
            .collect(),
        ..Default::default()
    };
    *mesh.faces = (0..faces as u32)
        .map(|i| Face {
            vertices: (4 * i..4 * i + 4).collect(),
            uv: None,
            material: "Default".into(),
            smooth: true,
            part: None,
            material_label: None,
        })
        .collect();
    mesh.uv_maps.insert(
        "UV".into(),
        (0..faces)
            .map(|i| vec![Some(DVec2::splat(i as f64)); 4])
            .collect(),
    );
    mesh.attributes.uv_records.insert(
        "UV".into(),
        (0..faces as u32)
            .map(|i| (4 * i..4 * i + 4).map(Some).collect())
            .collect(),
    );
    mesh.attributes.corner_normals.insert(
        "Normals".into(),
        vec![NormalRow::filled(4, DVec3::Z); faces],
    );
    mesh
}

/// Peak memory of this process since the last reset, in MB (Linux).
fn peak_mb() -> f64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<f64>().ok())
        .map_or(f64::NAN, |kb| kb / 1024.)
}

/// Reset the peak to what is in use now (Linux 4.0+).
fn reset_peak() {
    let _ = std::fs::write("/proc/self/clear_refs", "5");
}

/// Old against new time and peak memory, appending a small mesh and a
/// million-quad mesh to a million quads. Opt-in, alone (peak memory is
/// per process):
/// `cargo test --release --locked -p operandi-core --lib -- append::old_vs_new::speed_probe --ignored --nocapture --test-threads 1`
#[test]
#[ignore = "timing probe"]
fn speed_probe() {
    let target = probe_mesh(PROBE_FACES);
    let cases = [
        ("1 quad", probe_mesh(1)),
        ("1M quads", probe_mesh(PROBE_FACES)),
    ];
    for (name, generated) in cases {
        // Each version twice, alternating, so neither always runs on a
        // warmer allocator.
        for version in ["old", "new", "new", "old"] {
            let mut mesh = target.clone();
            let generated = generated.clone();
            reset_peak();
            let before = peak_mb();
            let start = std::time::Instant::now();
            if version == "old" {
                old_append_mesh(&mut mesh, generated).unwrap();
            } else {
                append(&mut mesh, generated).unwrap();
            }
            let time = start.elapsed();
            let extra = peak_mb() - before;
            println!("append {name}, {version}: {time:?}, peak +{extra:.0} MB");
        }
    }
}

// `append_mesh` and its helpers as they were before this change, for
// comparison only.

/// UV maps: a map only one side has gets empty rows for the other.
fn append_uv_maps(target: &Mesh, generated: &Mesh, out: &mut Mesh) {
    for name in generated.uv_maps.keys() {
        out.uv_maps.entry(name.clone()).or_insert_with(|| {
            target
                .faces
                .iter()
                .map(|f| vec![None; f.vertices.len()])
                .collect()
        });
    }
    for (name, map) in &mut out.uv_maps {
        match generated.uv_maps.get(name) {
            Some(new) => map.extend(new.clone()),
            None => map.extend(generated.faces.iter().map(|f| vec![None; f.vertices.len()])),
        }
    }
}

/// Named sets, renumbered; groups of the same name combine.
fn append_sets(generated: &Mesh, attr: &mut MeshAttributes, start: u32, face_start: usize) {
    for (name, set) in &generated.attributes.vertex_sets {
        attr.vertex_sets
            .entry(name.clone())
            .or_default()
            .extend(set.iter().map(|v| v + start));
    }
    for (name, set) in &generated.attributes.polygon_sets {
        attr.polygon_sets
            .entry(name.clone())
            .or_default()
            .extend(set.iter().map(|v| v + face_start as u32));
    }
    for (name, set) in &generated.attributes.edge_sets {
        attr.edge_sets
            .entry(name.clone())
            .or_default()
            .extend(set.iter().map(|&(a, b)| (a + start, b + start)));
    }
    // Groups of the same name combine: the union of their members, in
    // order, each once (Jason, 2026-11-22).
    for (name, members) in &generated.attributes.set_groups {
        let group = attr.set_groups.entry(name.clone()).or_default();
        for m in members {
            if !group.contains(m) {
                group.push(m.clone());
            }
        }
    }
}

/// Typed maps: refuses a map whose kind differs between the two.
fn append_typed_maps(
    target: &Mesh,
    generated: &Mesh,
    attr: &mut MeshAttributes,
    start: u32,
) -> Result<()> {
    for (name, map) in &generated.attributes.typed_maps {
        if let Some(old) = attr.typed_maps.get(name)
            && (old.kind != map.kind
                || old.dimension != map.dimension
                || old.zero_default != map.zero_default)
        {
            return Err(format!("Incompatible typed map {name}"));
        }
        attr.typed_maps
            .entry(name.clone())
            .or_insert_with(|| TypedMap {
                kind: map.kind.clone(),
                dimension: map.dimension,
                zero_default: map.zero_default,
                points: BTreeMap::new(),
                corners: target
                    .faces
                    .iter()
                    .map(|f| vec![None; f.vertices.len()])
                    .collect(),
            });
    }
    for (name, map) in &mut attr.typed_maps {
        let new = generated.attributes.typed_maps.get(name);
        let needs_corners = !map.corners.is_empty() || new.is_some_and(|m| !m.corners.is_empty());
        if map.corners.is_empty() && needs_corners {
            map.corners = target
                .faces
                .iter()
                .map(|f| vec![None; f.vertices.len()])
                .collect();
        }
        if let Some(new) = generated.attributes.typed_maps.get(name) {
            map.points
                .extend(new.points.iter().map(|(&v, x)| (v + start, x.clone())));
            if needs_corners {
                map.corners.extend(if new.corners.is_empty() {
                    generated
                        .faces
                        .iter()
                        .map(|f| vec![None; f.vertices.len()])
                        .collect()
                } else {
                    new.corners.clone()
                });
            }
        } else if needs_corners {
            map.corners
                .extend(generated.faces.iter().map(|f| vec![None; f.vertices.len()]));
        }
    }
    Ok(())
}

/// Point UVs and the exceptional edge-use ledger, renumbered.
fn append_point_uvs_and_edge_uses(
    generated: &Mesh,
    attr: &mut MeshAttributes,
    start: u32,
    face_start: usize,
) -> Result<()> {
    for (name, map) in &generated.attributes.point_uvs {
        attr.point_uvs
            .entry(name.clone())
            .or_default()
            .extend(map.iter().map(|(&v, &p)| (v + start, p)));
    }
    for (name, uses) in &generated.attributes.extrude_edge_uses {
        let (a, b) = name.split_once(':').ok_or("Invalid extrusion edge")?;
        let a: u32 = a.parse().map_err(|_| "Invalid extrusion edge")?;
        let b: u32 = b.parse().map_err(|_| "Invalid extrusion edge")?;
        attr.extrude_edge_uses.insert(
            format!("{}:{}", a + start, b + start),
            uses.iter()
                .map(|[f, a, b]| [f + face_start as u32, a + start, b + start])
                .collect(),
        );
    }
    Ok(())
}

/// Corner weight and colour maps.
fn append_corner_weights_and_colors(target: &Mesh, generated: &Mesh, attr: &mut MeshAttributes) {
    for name in generated.attributes.corner_weights.keys() {
        attr.corner_weights.entry(name.clone()).or_insert_with(|| {
            target
                .faces
                .iter()
                .map(|f| vec![None; f.vertices.len()])
                .collect()
        });
    }
    for (name, map) in &mut attr.corner_weights {
        map.extend(
            generated
                .attributes
                .corner_weights
                .get(name)
                .cloned()
                .unwrap_or_else(|| {
                    generated
                        .faces
                        .iter()
                        .map(|f| vec![None; f.vertices.len()])
                        .collect()
                }),
        );
    }
    for name in generated.attributes.corner_colors.keys() {
        attr.corner_colors.entry(name.clone()).or_insert_with(|| {
            target
                .faces
                .iter()
                .map(|f| vec![None; f.vertices.len()])
                .collect()
        });
    }
    for (name, map) in &mut attr.corner_colors {
        map.extend(
            generated
                .attributes
                .corner_colors
                .get(name)
                .cloned()
                .unwrap_or_else(|| {
                    generated
                        .faces
                        .iter()
                        .map(|f| vec![None; f.vertices.len()])
                        .collect()
                }),
        );
    }
}

/// Morphs and smoothing labels.
fn append_morphs_and_labels(
    generated: &Mesh,
    attr: &mut MeshAttributes,
    start: u32,
    face_start: usize,
) {
    for (name, map) in &generated.attributes.relative_morphs {
        attr.relative_morphs
            .entry(name.clone())
            .or_default()
            .extend(map.iter().map(|(&i, &delta)| (i + start, delta)));
    }
    if !attr.smoothing_labels.is_empty() || !generated.attributes.smoothing_labels.is_empty() {
        if attr.smoothing_labels.is_empty() {
            attr.smoothing_labels.resize(face_start, None);
        }
        if generated.attributes.smoothing_labels.is_empty() {
            attr.smoothing_labels
                .extend(vec![None; generated.faces.len()]);
        } else {
            attr.smoothing_labels
                .extend(generated.attributes.smoothing_labels.clone());
        }
    }
}

/// UV record identities: the new records are offset past the old ones.
fn append_uv_records(target: &Mesh, generated: &Mesh, attr: &mut MeshAttributes) -> Result<()> {
    for name in generated.attributes.uv_records.keys() {
        attr.uv_records.entry(name.clone()).or_insert_with(|| {
            target
                .faces
                .iter()
                .map(|f| vec![None; f.vertices.len()])
                .collect()
        });
    }
    for (name, records) in &mut attr.uv_records {
        if let Some(new) = generated.attributes.uv_records.get(name) {
            // Source IDs remain byte-for-byte unchanged; offset only new records.
            // Missing legacy identity stays unknown, rather than inferring a seam.
            let offset = match records.iter().flatten().flatten().max() {
                Some(id) => id
                    .checked_add(1)
                    .ok_or("UV record identity budget exhausted")?,
                None => 0,
            };
            for face in new {
                let ids = face
                    .iter()
                    .map(|id| {
                        id.map(|id| {
                            id.checked_add(offset)
                                .ok_or("UV record identity budget exhausted")
                        })
                        .transpose()
                    })
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                records.push(ids);
            }
        } else {
            records.extend(generated.faces.iter().map(|f| vec![None; f.vertices.len()]));
        }
    }
    Ok(())
}

/// Polygon representations.
fn append_representations(generated: &Mesh, attr: &mut MeshAttributes, face_start: usize) {
    if !attr.representations.is_empty() || !generated.attributes.representations.is_empty() {
        if attr.representations.is_empty() {
            attr.representations
                .resize(face_start, PolygonRepresentation::Face);
        }
        if generated.attributes.representations.is_empty() {
            attr.representations
                .extend(vec![PolygonRepresentation::Face; generated.faces.len()]);
        } else {
            attr.representations
                .extend(&generated.attributes.representations);
        }
    }
}

/// Normal maps and their creation order.
fn append_normals(target: &Mesh, generated: &Mesh, attr: &mut MeshAttributes) -> Result<()> {
    if !attr.normal_map_order.is_empty() || !generated.attributes.normal_map_order.is_empty() {
        if attr.normal_map_order.is_empty() {
            if attr.corner_normals.len() > 1 {
                return Err("Normal-map creation order is unknown in destination".into());
            }
            attr.normal_map_order = attr.corner_normals.keys().cloned().collect();
        }
        let names: Vec<_> = if generated.attributes.normal_map_order.is_empty() {
            generated
                .attributes
                .corner_normals
                .keys()
                .cloned()
                .collect()
        } else {
            generated.attributes.normal_map_order.clone()
        };
        if generated.attributes.normal_map_order.is_empty() && names.len() > 1 {
            return Err("Normal-map creation order is unknown in appended mesh".into());
        }
        for n in names {
            if !attr.normal_map_order.contains(&n) {
                attr.normal_map_order.push(n);
            }
        }
    }
    for name in generated.attributes.corner_normals.keys() {
        attr.corner_normals
            .entry(name.clone())
            .or_insert_with(|| absent_normal_rows(&target.faces));
    }
    for (name, map) in &mut attr.corner_normals {
        match generated.attributes.corner_normals.get(name) {
            Some(new) => map.extend(new.iter().cloned()),
            None => map.extend(absent_normal_rows(&generated.faces)),
        }
    }
    Ok(())
}

/// Creases, point weights and colours, and degenerate faces, renumbered.
fn append_point_data(generated: &Mesh, attr: &mut MeshAttributes, start: u32, face_start: usize) {
    attr.creases
        .extend(generated.attributes.creases.iter().map(|c| MeshCrease {
            a: c.a + start,
            b: c.b + start,
            weight: c.weight,
        }));
    for (name, map) in &generated.attributes.point_weights {
        attr.point_weights
            .entry(name.clone())
            .or_default()
            .extend(map.iter().map(|(&i, &w)| (i + start, w)));
    }
    for (name, map) in &generated.attributes.point_colors {
        attr.point_colors
            .entry(name.clone())
            .or_default()
            .extend(map.iter().map(|(&i, &c)| (i + start, c)));
    }
    attr.degenerate_faces.extend(
        generated
            .attributes
            .degenerate_faces
            .iter()
            .map(|&i| i + face_start as u32),
    );
}

/// Atomic append preserving all original vertex IDs, cycles, tags and assignments.
/// New map/normal slots on existing geometry are absent; equal UV coordinates
/// never merge corners. Crease IDs are offset, not regenerated from edge order.
fn old_append_mesh(target: &mut Mesh, generated: Mesh) -> Result<()> {
    target.validate()?;
    generated.validate()?;
    // Every attribute named, with no `..`: a field added to MeshAttributes
    // doesn't build until it is handled below (Astra P3-002: edge sets and
    // selection-set groups were silently dropped, which lost named
    // selections on Merge Items, Paste and duplicate).
    let MeshAttributes {
        typed_maps: _,
        vertex_sets: _,
        polygon_sets: _,
        edge_sets: _,
        set_groups: _,
        point_uvs: _,
        corner_weights: _,
        corner_colors: _,
        extrude_edge_uses: _,
        relative_morphs: _,
        smoothing_labels: _,
        representations: _,
        creases: _,
        uv_records: _,
        normal_map_order: _,
        corner_normals: _,
        point_weights: _,
        point_colors: _,
        degenerate_faces: _,
        // The target's own sketch stays; a Solid Sketch belongs to the
        // mesh it was drawn on.
        solid_sketch: _,
        current_uv_map: _,
        map_order: _,
    } = &*generated.attributes;
    if target
        .vertices
        .len()
        .saturating_add(generated.vertices.len())
        > crate::MAX_MESH_ELEMENTS
        || target.faces.len().saturating_add(generated.faces.len()) > crate::MAX_MESH_ELEMENTS
    {
        return Err("Mesh append budget exceeded".into());
    }
    let mut out = target.clone();
    let start = out.vertices.len() as u32;
    let face_start = out.faces.len();
    append_uv_maps(target, &generated, &mut out);
    let attr = &mut out.attributes;
    append_sets(&generated, attr, start, face_start);
    append_typed_maps(target, &generated, attr, start)?;
    append_point_uvs_and_edge_uses(&generated, attr, start, face_start)?;
    append_corner_weights_and_colors(target, &generated, attr);
    append_morphs_and_labels(&generated, attr, start, face_start);
    append_uv_records(target, &generated, attr)?;
    append_representations(&generated, attr, face_start);
    append_normals(target, &generated, attr)?;
    append_point_data(&generated, attr, start, face_start);
    out.vertices.extend(generated.vertices);
    out.faces.extend(generated.faces.into_iter().map(|mut f| {
        for i in &mut f.vertices {
            *i += start;
        }
        f
    }));
    out.validate()?;
    *target = out;
    Ok(())
}
