//! Read-only generated Layout 2025.0.5 evidence. SDK positions are in
//! Layout world metres. SaveTransformed supplies the independent mesh data.
use super::*;
use crate::{Scene, animation, persistence};
use glam::DVec3;
use std::fs;

const SCENES: [(&str, usize); 9] = [
    ("01-pivot-control.lws", 7),
    ("02-pivot-control-scale.lws", 7),
    ("03-pivot-rotated.lws", 7),
    ("04-pivot-rotated-scale.lws", 7),
    ("05-handles.lws", 66),
    ("06-controls.lws", 88),
    ("07-pivot-large.lws", 8),
    ("08-pivot-large-scale.lws", 8),
    ("09-rate30.lws", 44),
];

#[derive(Clone)]
pub(super) struct Point<'a> {
    pub(super) name: &'a str,
    pub(super) id: u32,
    pub(super) frame: i64,
    pub(super) kind: &'a str,
    pub(super) xyz: DVec3,
}

fn points<'a>(csv: &'a str, scene: &str, count: usize) -> Vec<Point<'a>> {
    let mut seen = BTreeSet::new();
    let mut rows = Vec::new();
    for line in csv.lines().skip(1) {
        let fields = line.split(',').collect::<Vec<_>>();
        let [file, name, id, frame, kind, x, y, z] = fields[..] else {
            panic!("Unexpected generated capture row {line}")
        };
        assert!(SCENES.iter().any(|(shot, _)| *shot == file));
        if file != scene {
            continue;
        }
        if count == 7 && kind == "world_vertex_0" {
            assert_eq!([x, y, z], ["", "", ""]);
            continue;
        }
        assert!(matches!(
            kind,
            "world_pivot" | "world_origin" | "world_vertex_0"
        ));
        let id = u32::from_str_radix(id, 16).unwrap();
        let frame = frame.parse().unwrap();
        assert!(seen.insert((id, frame, kind)));
        let xyz = DVec3::from_array([x, y, z].map(|s| s.parse().unwrap()));
        assert!(xyz.is_finite());
        rows.push(Point {
            name,
            id,
            frame,
            kind,
            xyz,
        });
    }
    assert_eq!(rows.len(), count);
    rows
}

fn world(scene: &Scene, id: u64, point: &Point<'_>) -> DVec3 {
    let time = scene.time.rate.tick_of(point.frame);
    let scene = animation::evaluate_at(scene, time);
    let item = scene.item(id).unwrap();
    let matrix = scene.world_matrix(id).unwrap();
    let p = match point.kind {
        "world_pivot" => scene.item_pivot(id).unwrap(),
        "world_vertex_0" => matrix.transform_point3(item.mesh.vertices[0]),
        _ => {
            assert_eq!(item.name, point.name);
            matrix.w_axis.truncate()
        }
    };
    DVec3::new(p.x, p.y, -p.z)
}

pub(super) fn compare(shot: &LayoutShot<'_>, scene: &Scene, points: &[Point<'_>]) -> f64 {
    let mut max = 0_f64;
    for p in points {
        let got = world(scene, shot.items[&p.id], p);
        let error = (got - p.xyz).abs().max_element();
        assert!(
            error < 5e-7,
            "{} frame {} {got:?} vs {:?}",
            p.name,
            p.frame,
            p.xyz
        );
        max = max.max(error);
    }
    max
}

// Decode only the four generated PNTS triples from the independent LWO3.
// No automatic object centering or scene transform is applied to them.
pub(super) fn transformed(path: &Path) -> Vec<DVec3> {
    let bytes = fs::read(path).unwrap();
    assert_eq!(&bytes[..4], b"FORM");
    assert_eq!(&bytes[8..12], b"LWO3");
    let len = |b: &[u8]| u32::from_be_bytes(b.try_into().unwrap()) as usize;
    assert_eq!(len(&bytes[4..8]), bytes.len() - 8);
    let mut rest = &bytes[12..];
    let mut result = Vec::new();
    while !rest.is_empty() {
        let size = len(&rest[4..8]);
        if &rest[..4] == b"PNTS" {
            assert_eq!(size, 48);
            assert!(result.is_empty());
            for point in rest[8..8 + size].as_chunks::<12>().0 {
                let p = [0, 4, 8]
                    .map(|i| f64::from(f32::from_be_bytes(point[i..i + 4].try_into().unwrap())));
                result.push(DVec3::from_array(p));
            }
        }
        rest = &rest[8 + size + size % 2..];
    }
    assert_eq!(result.len(), 4);
    result
}

pub(super) fn compare_vertices(scene: &Scene, marker: u64, expected: &[DVec3]) -> f64 {
    let matrix = scene.world_matrix(marker).unwrap();
    let points = &scene.item(marker).unwrap().mesh.vertices;
    assert_eq!(points.len(), expected.len());
    let mut max = 0_f64;
    for (i, world_point) in expected.iter().enumerate() {
        let p = matrix.transform_point3(points[i]);
        let error = (DVec3::new(p.x, p.y, -p.z) - *world_point)
            .abs()
            .max_element();
        assert!(error < 5e-7, "vertex {i} component error {error}");
        max = max.max(error);
    }
    max
}

fn inspect(root: &Path, input: &Path, index: usize) {
    let (name, count) = SCENES[index];
    let csv = fs::read_to_string(root.join("observations.csv")).unwrap();
    let points = points(&csv, name, count);
    let bytes = fs::read(input.join(name)).unwrap();
    // SaveSceneCopy preserved the relative marker.lwo reference and wrote
    // no geometry. Resolve returned bytes beside the actual original marker.
    let shot = read_layout_2025(&bytes, &root.join(name)).unwrap();
    assert_eq!(
        shot.scene.time.rate.as_f64(),
        if index == 8 { 30. } else { 24. }
    );
    let reopened = persistence::decode(&persistence::encode(&shot.scene).unwrap()).unwrap();
    let mut max = compare(&shot, &shot.scene, &points).max(compare(&shot, &reopened, &points));
    if matches!(index, 6 | 7) {
        let world = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_WORLD").unwrap());
        let path = world.join(name.replace(".lws", "-world.lwo"));
        let expected = transformed(&path);
        let marker = shot.items[&0x10000000];
        for scene in [&shot.scene, &reopened] {
            max = max.max(compare_vertices(scene, marker, &expected));
        }
        println!("{name} all four independent mesh points checked");
    }
    println!("{name} {count} positions, including native reopen, max component error {max:.9e} m");
}

#[test]
#[ignore = "Set OPERANDI_LWS_2025_CAPTURE to the generated lead-01 capture directory"]
fn layout_2025_original_and_resaved_world_positions() {
    let root = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_CAPTURE").unwrap());
    for input in [&root, &root.join("returns")] {
        println!("Checking {}", input.display());
        for i in 0..5 {
            inspect(&root, input, i);
        }
    }
}

#[test]
#[ignore = "Set OPERANDI_LWS_2025_CAPTURE to lead-01 and OPERANDI_LWS_2025_WORLD to the generated LWO3 folder"]
fn layout_2025_followup_positions_and_transformed_vertices() {
    let first = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_CAPTURE").unwrap());
    for i in 5..9 {
        let root = first.with_file_name(if i == 8 { "lead-03" } else { "lead-02" });
        for input in [&root, &root.join("returns")] {
            println!("Checking {}", input.display());
            inspect(&root, input, i);
        }
    }
}
