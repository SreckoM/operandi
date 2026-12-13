//! Viewport level of detail on an Instancer (RP2-Q11, provisional).
//! Acceptance criteria:
//!
//! 1. Full (the default) changes nothing.
//! 2. Bounding Box and Point replace far copies with wire lines and name
//!    them for the box strokes; Point's marker is small.
//! 3. Proxy draws the proxy mesh for far copies; a missing proxy leaves
//!    them in full.
//! 4. Copies nearer the eye than Detail Distance stay full.
//! 5. Renders (the evaluated scene) never change.
//! 6. Saves (version 99 only when set), reopens, undoes; a negative
//!    distance is refused.
use glam::DVec3;
use operandi_core::duplication::instance_lod::{InstanceLod, LodStyle, viewport_lod};
use operandi_core::evaluate::Purpose;
use operandi_core::item_list::AddItemKind;
use operandi_core::replicator::{self, Replicator};
use operandi_core::*;

fn new_mesh(e: &mut Editor, mesh: Mesh) -> u64 {
    e.dispatch(Command::NewMesh).unwrap();
    let id = e.scene.active().unwrap().id;
    e.scene.item_mut(id).unwrap().mesh = mesh.into();
    id
}

/// Points at x = 0, 10 and 100; a 1 m box (6 polygons) copied onto them;
/// a one-triangle proxy.
fn scene() -> (Editor, u64, u64) {
    let mut e = Editor::default();
    let cloud = new_mesh(
        &mut e,
        Mesh {
            vertices: vec![
                DVec3::ZERO,
                DVec3::new(10., 0., 0.),
                DVec3::new(100., 0., 0.),
            ],
            ..Default::default()
        },
    );
    let heavy = new_mesh(
        &mut e,
        Mesh::box_mesh(DVec3::ZERO, DVec3::splat(1.), 0).unwrap(),
    );
    let proxy = new_mesh(
        &mut e,
        Mesh {
            vertices: vec![DVec3::ZERO, DVec3::X * 0.1, DVec3::Y * 0.1],
            faces: vec![Face {
                vertices: vec![0, 1, 2],
                uv: None,
                material: String::new(),
                smooth: false,
                part: None,
                material_label: None,
            }]
            .into(),
            ..Default::default()
        },
    );
    e.dispatch(Command::AddItem(AddItemKind::Replicator))
        .unwrap();
    let rep = e.scene.selection.item.unwrap();
    e.dispatch(Command::SetReplicator {
        item: rep,
        settings: Box::new(Replicator {
            point_source: cloud,
            prototype: heavy,
            ..Default::default()
        }),
    })
    .unwrap();
    e.history.undo.clear();
    (e, rep, proxy)
}

fn set_lod(e: &mut Editor, rep: u64, lod: InstanceLod) -> Result<()> {
    let mut s = e
        .scene
        .item(rep)
        .unwrap()
        .replicator
        .as_deref()
        .unwrap()
        .clone();
    s.lod = lod;
    e.dispatch(Command::SetReplicator {
        item: rep,
        settings: Box::new(s),
    })
}

/// (x of the copy, polygon count) in `scene`, by x.
fn drawn(scene: &Scene, rep: u64) -> Vec<(f64, usize)> {
    let mut out: Vec<(f64, usize)> = scene
        .items
        .iter()
        .filter(|i| replicator::copy_replicator(i.id) == Some(rep))
        .map(|i| {
            (
                scene.world_matrix(i.id).unwrap().w_axis.x,
                i.mesh.polygon_count(),
            )
        })
        .collect();
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    out
}

const EYE: DVec3 = DVec3::new(0., 0., 5.);

#[test]
fn full_changes_nothing() {
    let (e, _, _) = scene();
    assert!(viewport_lod(&e.evaluated(Purpose::Final), EYE).is_none());
}

#[test]
fn box_and_point_replace_far_copies_with_wire() {
    let (mut e, rep, _) = scene();
    let full = drawn(&e.evaluated(Purpose::Final), rep);
    assert!(full.iter().all(|c| c.1 == 6));
    for style in [LodStyle::BoundingBox, LodStyle::Point] {
        set_lod(
            &mut e,
            rep,
            InstanceLod {
                style,
                ..Default::default()
            },
        )
        .unwrap();
        let ev = e.evaluated(Purpose::Final);
        let (shown, boxes) = viewport_lod(&ev, EYE).unwrap();
        let copies = drawn(&shown, rep);
        assert!(copies.iter().all(|c| c.1 == 12), "{style:?}: {copies:?}");
        assert_eq!(boxes.len(), 3);
        let size = shown
            .items
            .iter()
            .find(|i| boxes.contains(&i.id))
            .and_then(|i| i.mesh.bounds())
            .map(|(lo, hi)| (hi - lo).length())
            .unwrap();
        if style == LodStyle::Point {
            assert!(size < 0.1, "a point marker is small: {size}");
        } else {
            assert!((size - 3f64.sqrt()).abs() < 1e-6, "{size}");
        }
    }
}

#[test]
fn proxy_draws_the_proxy_mesh_and_needs_one() {
    let (mut e, rep, proxy) = scene();
    set_lod(
        &mut e,
        rep,
        InstanceLod {
            style: LodStyle::Proxy,
            ..Default::default()
        },
    )
    .unwrap();
    // No proxy picked: copies stay full.
    assert!(viewport_lod(&e.evaluated(Purpose::Final), EYE).is_none());
    set_lod(
        &mut e,
        rep,
        InstanceLod {
            style: LodStyle::Proxy,
            proxy,
            ..Default::default()
        },
    )
    .unwrap();
    let ev = e.evaluated(Purpose::Final);
    let (shown, boxes) = viewport_lod(&ev, EYE).unwrap();
    assert!(boxes.is_empty());
    assert!(drawn(&shown, rep).iter().all(|c| c.1 == 1));
}

#[test]
fn near_copies_stay_full_and_renders_never_change() {
    let (mut e, rep, _) = scene();
    let before = drawn(&e.evaluated(Purpose::Final), rep);
    set_lod(
        &mut e,
        rep,
        InstanceLod {
            style: LodStyle::BoundingBox,
            distance: 20.,
            ..Default::default()
        },
    )
    .unwrap();
    let ev = e.evaluated(Purpose::Final);
    assert_eq!(drawn(&ev, rep), before, "the render scene is untouched");
    let (shown, boxes) = viewport_lod(&ev, EYE).unwrap();
    let copies = drawn(&shown, rep);
    assert_eq!(copies[0], before[0]);
    assert_eq!(copies[1], before[1]);
    assert_eq!(copies[2].1, 12, "the copy 100 m away is a box");
    assert_eq!(boxes.len(), 1);
}

#[test]
fn lod_saves_reopens_undoes_and_refuses_bad_values() {
    let (mut e, rep, proxy) = scene();
    let doc: serde_json::Value =
        serde_json::from_slice(&persistence::encode(&e.scene).unwrap()).unwrap();
    assert_ne!(doc["version"], 99);
    let lod = InstanceLod {
        style: LodStyle::Proxy,
        distance: 25.,
        proxy,
    };
    set_lod(&mut e, rep, lod.clone()).unwrap();
    let bytes = persistence::encode(&e.scene).unwrap();
    let doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(doc["version"], 99);
    assert_eq!(persistence::decode(&bytes).unwrap(), e.scene);
    let now = |e: &Editor| {
        e.scene
            .item(rep)
            .unwrap()
            .replicator
            .as_deref()
            .unwrap()
            .lod
            .clone()
    };
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(now(&e), InstanceLod::default());
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(now(&e), lod);
    for distance in [-1., f64::INFINITY] {
        assert!(
            set_lod(
                &mut e,
                rep,
                InstanceLod {
                    distance,
                    ..lod.clone()
                }
            )
            .is_err()
        );
    }
    assert_eq!(now(&e), lod);
}

#[test]
fn replica_view_tracks_distance_crossings_and_same_time_poses() {
    use operandi_core::duplication::instance_lod::ViewportLod;
    let (mut e, rep, _) = scene();
    set_lod(
        &mut e,
        rep,
        InstanceLod {
            style: LodStyle::BoundingBox,
            distance: 25.,
            proxy: 0,
        },
    )
    .unwrap();
    let mut scene = e.evaluated(Purpose::Final).into_owned();
    let mut lod = ViewportLod::default();
    let (first, far) = lod.shown(&scene, EYE, e.revision).unwrap();
    assert_eq!(far.len(), 1);
    let (same, again) = lod.shown(&scene, EYE + DVec3::X, e.revision).unwrap();
    assert_eq!(first.items.stamp(), same.items.stamp());
    assert!(std::sync::Arc::ptr_eq(&far, &again));

    let other_eye = EYE + 100. * DVec3::X;
    let (crossed, others) = lod.shown(&scene, other_eye, e.revision).unwrap();
    assert_eq!(others.len(), 2);
    assert!(others.is_disjoint(&far));
    assert_eq!(drawn(&crossed, rep)[2].1, 6);
    let moving = *others.first().unwrap();
    scene.physics_poses = physics_items::PhysicsPoses::new(
        [(moving, glam::DMat4::from_translation(other_eye))].into(),
    );
    let (_, changed) = lod.shown(&scene, other_eye, e.revision).unwrap();
    assert_eq!(changed.len(), 1);
    assert!(!changed.contains(&moving));
}
