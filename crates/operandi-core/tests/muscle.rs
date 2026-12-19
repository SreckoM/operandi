//! Muscles, demo slice (spec muscles-2026-11-28, MU-01..51): the Muscle
//! step, Muscle Push, jiggle, the commands and the Auto Rig hookup.
use glam::DVec3;
use operandi_core::mesh_stack::{MeshOp, MeshStack, OpKind, OpStatus};
use operandi_core::muscle::{self, MUSCLE_OP, MuscleValues, PUSH_OP, Shape};
use operandi_core::skin::{self, SkinValues};
use operandi_core::*;
use serde_json::{Value, json};
use std::f64::consts::FRAC_PI_2;

fn ok(e: &mut Editor, text: &str) {
    if let Err(err) = command_line::run_line(e, text).expect("headless") {
        panic!("{text}: {err}");
    }
}

fn err(e: &mut Editor, text: &str) -> String {
    command_line::run_line(e, text)
        .expect("headless")
        .expect_err("should be refused")
}

fn last(e: &Editor) -> u64 {
    e.scene.items.last().unwrap().id
}

/// Picks `ids` in order (the last is the primary).
fn pick(e: &mut Editor, ids: &[u64]) {
    let (primary, earlier) = ids.split_last().unwrap();
    e.scene.select_item(Some(*primary));
    e.scene.selection.also = earlier.to_vec().into();
}

/// An arm along X: shoulder at (-0.3,0,0), elbow at the origin, wrist at
/// (0.3,0,0). Turning the elbow about Z folds the wrist up towards +Y.
struct Arm {
    e: Editor,
    shoulder: u64,
    elbow: u64,
    wrist: u64,
}

fn arm() -> Arm {
    let mut e = Editor::default();
    let add = |e: &mut Editor, at: &str, parent: Option<u64>| {
        let parent = parent.map_or(String::new(), |p| format!(" parent:{p}"));
        ok(
            e,
            &format!("operandi.skel.add position:{at}{parent} preserveAlignment:true"),
        );
        last(e)
    };
    let shoulder = add(&mut e, "-0.3,0,0", None);
    let elbow = add(&mut e, "0,0,0", Some(shoulder));
    let wrist = add(&mut e, "0.3,0,0", Some(elbow));
    Arm {
        e,
        shoulder,
        elbow,
        wrist,
    }
}

/// The arm with a muscle from shoulder to wrist; the muscle's id.
fn arm_with_muscle() -> (Arm, u64) {
    let mut a = arm();
    pick(&mut a.e, &[a.shoulder, a.wrist]);
    ok(&mut a.e, "operandi.muscle.add");
    let m = last(&a.e);
    (a, m)
}

fn bend(a: &mut Arm, angle: f64) {
    a.e.scene.item_mut(a.elbow).unwrap().transform.rotation.z = angle;
}

/// What poses joint `role` in the Animate context: its Auto Rig
/// controller (ACS3 port phase 2) where it has one, else the joint.
fn drive(rig: &operandi_core::character_rig::CharacterRig, role: &str) -> u64 {
    rig.controller(role)
        .or_else(|| rig.joint(role))
        .unwrap_or_else(|| panic!("no joint {role}"))
}

fn values(e: &Editor, item: u64) -> MuscleValues {
    muscle::muscle_op(&e.scene, item).expect("a muscle").1
}

fn set(e: &mut Editor, item: u64, type_id: &str, change: Value) {
    let stack = e.scene.item_mut(item).unwrap().mesh_stack.as_mut().unwrap();
    let op = stack
        .ops
        .iter_mut()
        .find(|o| o.kind.type_id() == type_id)
        .unwrap();
    let mut v = op.kind.values();
    for (k, x) in change.as_object().unwrap() {
        v[k] = x.clone();
    }
    op.kind = OpKind::Op {
        type_id: type_id.into(),
        values: v,
    };
}

fn shown(e: &Editor, item: u64) -> Mesh {
    let s = e.evaluated(evaluate::Purpose::Final);
    s.item(item).unwrap().mesh.open().clone()
}

fn statuses(e: &Editor, item: u64) -> Vec<OpStatus> {
    e.mesh_stack
        .current(&e.scene, e.scene.item(item).unwrap())
        .unwrap()
        .statuses
}

/// The radius of ring `ring` (1..segments) of a muscle's shown mesh
/// around the line from its first point to its last.
fn ring_radius(mesh: &Mesh, sides: usize, ring: usize) -> f64 {
    let (a, b) = (mesh.vertices[0], *mesh.vertices.last().unwrap());
    let p = mesh.vertices[1 + (ring - 1) * sides];
    let along = (b - a).normalize();
    let out = p - a;
    (out - along * out.dot(along)).length()
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} vs {b}");
}

fn query(e: &Editor) -> Value {
    let text = command_exec::answer(e, "operandi.muscle.query", &Default::default())
        .expect("a query")
        .expect("it answers");
    serde_json::from_str(&text).unwrap()
}

// ------------------------------------------------------------ the Muscle step

#[test]
fn mu01_mu16_add_muscle_runs_between_the_two_picked_items() {
    let (mut a, m) = arm_with_muscle();
    let item = a.e.scene.item(m).unwrap();
    // MU-01: an ordinary mesh item with a Muscle step, selected.
    assert!(item.is_mesh() && muscle::is_muscle(item));
    assert_eq!(a.e.scene.selection.item, Some(m));
    let v = values(&a.e, m);
    assert_eq!((v.start, v.end), (a.shoulder, a.wrist));
    // MU-12: the Rest Length is their distance when it was made.
    near(v.rest_length, 0.6);
    // MU-10: the capsule runs from Start to End; a point at each end and
    // segments - 1 rings of sides points.
    let mesh = shown(&a.e, m);
    mesh.validate().unwrap();
    assert_eq!(mesh.vertices.len(), 2 + 11 * 12);
    assert!(mesh.vertices[0].distance(DVec3::new(-0.3, 0., 0.)) < 1e-9);
    assert!(
        mesh.vertices
            .last()
            .unwrap()
            .distance(DVec3::new(0.3, 0., 0.))
            < 1e-9
    );
    assert_eq!(statuses(&a.e, m), vec![OpStatus::Ok]);
    // One undo step takes it away again.
    a.e.dispatch(Command::Undo).unwrap();
    assert!(a.e.scene.item(m).is_none());
    a.e.dispatch(Command::Redo).unwrap();
    assert!(a.e.scene.item(m).is_some_and(muscle::is_muscle));
}

#[test]
fn a_new_muscle_has_its_own_wireframe_colour() {
    let (a, m) = arm_with_muscle();
    let draw =
        a.e.scene
            .item(m)
            .unwrap()
            .common
            .extras
            .draw_options
            .clone();
    let draw = draw.expect("draw options");
    assert!(draw.enable);
    assert_eq!(draw.wireframe, item_extras::WireColor::User);
    assert_eq!(draw.wire_color, muscle_commands::MUSCLE_WIRE);
}

#[test]
fn mu16_add_muscle_with_nothing_picked_makes_two_locators_30cm_apart() {
    let mut e = Editor::default();
    e.scene.select_item(None);
    ok(&mut e, "operandi.muscle.add");
    let m = last(&e);
    let v = values(&e, m);
    let (start, end) = (e.scene.item(v.start).unwrap(), e.scene.item(v.end).unwrap());
    assert!(start.is_group_locator() && end.is_group_locator());
    near(v.rest_length, 0.3);
    assert_eq!(shown(&e, m).vertices.len(), 2 + 11 * 12);
    // The Add Item list's Muscle entry does the same, as one undo step.
    let before = e.scene.items.len();
    e.dispatch(Command::AddItem(item_list::AddItemKind::Muscle))
        .unwrap();
    assert_eq!(e.scene.items.len(), before + 3);
    assert!(e.scene.active().is_some_and(muscle::is_muscle));
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene.items.len(), before);
    // With two items picked it runs between them.
    pick(&mut e, &[v.end, v.start]);
    e.dispatch(Command::AddItem(item_list::AddItemKind::Muscle))
        .unwrap();
    let flipped = values(&e, last(&e));
    assert_eq!((flipped.start, flipped.end), (v.end, v.start));
}

#[test]
fn mu11_fat_in_the_middle_thinner_at_the_ends_and_offsets_move_the_ends() {
    let (mut a, m) = arm_with_muscle();
    let mesh = shown(&a.e, m);
    near(ring_radius(&mesh, 12, 6), 0.035);
    assert!(ring_radius(&mesh, 12, 1) < ring_radius(&mesh, 12, 3));
    assert!(ring_radius(&mesh, 12, 3) < ring_radius(&mesh, 12, 6));
    near(ring_radius(&mesh, 12, 1), ring_radius(&mesh, 12, 11));
    // Offsets: the muscle starts a quarter of the way down and stops a
    // tenth short.
    set(
        &mut a.e,
        m,
        MUSCLE_OP,
        json!({"offsetStart": 0.25, "offsetEnd": 0.1, "sides": 6, "segments": 4}),
    );
    let mesh = shown(&a.e, m);
    assert_eq!(mesh.vertices.len(), 2 + 3 * 6);
    assert!(mesh.vertices[0].distance(DVec3::new(-0.15, 0., 0.)) < 1e-9);
    assert!(
        mesh.vertices
            .last()
            .unwrap()
            .distance(DVec3::new(0.24, 0., 0.))
            < 1e-9
    );
}

#[test]
fn mu13_shorter_is_fatter_longer_is_thinner_and_bulge_scales_it() {
    let (mut a, m) = arm_with_muscle();
    let rest_end = ring_radius(&shown(&a.e, m), 12, 1);
    bend(&mut a, FRAC_PI_2);
    // Shoulder to wrist is now 0.3 * sqrt(2).
    let ratio: f64 = 0.6 / (0.3 * 2f64.sqrt());
    let mesh = shown(&a.e, m);
    near(ring_radius(&mesh, 12, 6), 0.035 * ratio.sqrt());
    // The ends change less than the middle: a bulge, not a fat tube.
    let end_gain = ring_radius(&mesh, 12, 1) / rest_end;
    assert!(end_gain > 1. && end_gain < 1.1, "{end_gain}");
    // Bulge 50% is half the exponent; 0% never changes thickness.
    set(&mut a.e, m, MUSCLE_OP, json!({"bulge": 0.5}));
    near(
        ring_radius(&shown(&a.e, m), 12, 6),
        0.035 * ratio.powf(0.25),
    );
    set(&mut a.e, m, MUSCLE_OP, json!({"bulge": 0.}));
    near(ring_radius(&shown(&a.e, m), 12, 6), 0.035);
    // Longer than rest: thinner. Rest measured bent, then straightened.
    set(&mut a.e, m, MUSCLE_OP, json!({"bulge": 1.}));
    pick(&mut a.e, &[m]);
    ok(&mut a.e, "operandi.muscle.setRest");
    bend(&mut a, 0.);
    near(ring_radius(&shown(&a.e, m), 12, 6), 0.035 / ratio.sqrt());
}

#[test]
fn mu14_tension_adds_fatness_with_no_joint_moving() {
    let (mut a, m) = arm_with_muscle();
    set(&mut a.e, m, MUSCLE_OP, json!({"tension": 0.5}));
    near(ring_radius(&shown(&a.e, m), 12, 6), 0.035 * 1.5);
}

#[test]
fn mu70_tension_and_bulge_show_the_key_states_of_any_channel() {
    use operandi_core::animation::ChannelKey;
    use operandi_core::channel_state::{self, ChannelState};
    let (mut a, m) = arm_with_muscle();
    for (channel, field, value) in [
        ("muscleTension", "tension", 0.5),
        ("muscleBulge", "bulge", 2.),
    ] {
        let k = ChannelKey::new(m, channel);
        assert!(animation::keyable(&a.e.scene, m, channel), "{channel}");
        let now = |e: &Editor| channel_state::state(&e.scene, &k, e.key_time());
        ok(&mut a.e, "operandi.time.set frame:0");
        assert_eq!(now(&a.e), ChannelState::Static);
        // A light click: a key here.
        ok(
            &mut a.e,
            &format!("operandi.key.toggle channels:{m}:{channel}"),
        );
        assert_eq!(now(&a.e), ChannelState::Key);
        // Another frame: animated, no key there.
        ok(&mut a.e, "operandi.time.set frame:6");
        assert_eq!(now(&a.e), ChannelState::Animated);
        // Changing the value in Properties on an animated channel keys it
        // here (auto key), as a transform edit does.
        let op = muscle::muscle_op(&a.e.scene, m).unwrap().0;
        let mut values = serde_json::Map::new();
        values.insert(field.into(), value.into());
        a.e.dispatch(Command::MeshOpSet {
            op: mesh_stack_editor::OpRef { item: m, op },
            values,
        })
        .unwrap();
        assert_eq!(now(&a.e), ChannelState::Key);
        // Between the keys the value is on its way.
        ok(&mut a.e, "operandi.time.set frame:3");
        let v = serde_json::to_value(values_of(&a.e, m)).unwrap();
        let mid = v[field].as_f64().unwrap();
        let start = if field == "bulge" { 1. } else { 0. };
        assert!(mid > start + 0.01 && mid < value - 0.01, "{channel}: {mid}");
    }
    // Other Muscle values hold no keys.
    assert!(muscle::key_channel("radius").is_none());
    assert!(!animation::keyable(&a.e.scene, m, "muscleRadius"));
}

fn values_of(e: &Editor, item: u64) -> MuscleValues {
    values(e, item)
}

#[test]
fn mu14_tension_holds_keys() {
    let (mut a, m) = arm_with_muscle();
    let key = format!("operandi.key.set channels:{m}:muscleTension");
    ok(&mut a.e, &key);
    ok(&mut a.e, "operandi.time.set frame:4");
    set(&mut a.e, m, MUSCLE_OP, json!({"tension": 1.0}));
    ok(&mut a.e, &key);
    // Halfway there the muscle is part tensed; at each key it's exact.
    ok(&mut a.e, "operandi.time.set frame:2");
    let mid = values(&a.e, m).tension;
    assert!(mid > 0.05 && mid < 0.95, "{mid}");
    near(ring_radius(&shown(&a.e, m), 12, 6), 0.035 * (1. + mid));
    ok(&mut a.e, "operandi.time.set frame:0");
    near(values(&a.e, m).tension, 0.);
    ok(&mut a.e, "operandi.time.set frame:4");
    near(values(&a.e, m).tension, 1.);
    // Undo takes the second key away again.
    a.e.dispatch(Command::Undo).unwrap();
    ok(&mut a.e, "operandi.time.set frame:2");
    near(values(&a.e, m).tension, 0.);
}

#[test]
fn mu12_set_rest_measures_the_length_again() {
    let (mut a, m) = arm_with_muscle();
    bend(&mut a, FRAC_PI_2);
    assert!(ring_radius(&shown(&a.e, m), 12, 6) > 0.04);
    pick(&mut a.e, &[m]);
    let steps = a.e.history.undo.len();
    ok(&mut a.e, "operandi.muscle.setRest");
    assert_eq!(a.e.history.undo.len(), steps + 1);
    near(values(&a.e, m).rest_length, 0.3 * 2f64.sqrt());
    near(ring_radius(&shown(&a.e, m), 12, 6), 0.035);
    // The Properties button writes the same value.
    let op = muscle::muscle_op(&a.e.scene, m).unwrap().0;
    bend(&mut a, 0.);
    near(
        muscle_commands::rest_length(&a.e.scene, m, op)
            .unwrap()
            .as_f64()
            .unwrap(),
        0.6,
    );
    a.e.dispatch(Command::Undo).unwrap();
    near(values(&a.e, m).rest_length, 0.6);
}

#[test]
fn mu15_no_start_or_end_or_both_in_one_place_makes_nothing_and_says_so() {
    let (mut a, m) = arm_with_muscle();
    let noted = |e: &Editor, word: &str| match &statuses(e, m)[0] {
        OpStatus::Noted(notes) => {
            assert!(
                notes[0].problem && notes[0].text.contains(word),
                "{notes:?}"
            )
        }
        other => panic!("expected a note, got {other:?}"),
    };
    set(&mut a.e, m, MUSCLE_OP, json!({"end": 0}));
    assert!(shown(&a.e, m).vertices.is_empty());
    noted(&a.e, "Pick a Start and an End");
    // A deleted item is a missing one.
    set(&mut a.e, m, MUSCLE_OP, json!({"end": 999_999}));
    assert!(shown(&a.e, m).vertices.is_empty());
    noted(&a.e, "Pick a Start and an End");
    // Both in the same place.
    let shoulder = a.shoulder;
    set(&mut a.e, m, MUSCLE_OP, json!({"end": shoulder}));
    assert!(shown(&a.e, m).vertices.is_empty());
    noted(&a.e, "same place");
}

#[test]
fn mu01_moving_the_muscle_item_leaves_the_capsule_between_its_ends() {
    let (mut a, m) = arm_with_muscle();
    a.e.scene.item_mut(m).unwrap().transform.translation = DVec3::new(1., 2., 3.);
    let s = a.e.evaluated(evaluate::Purpose::Final);
    let first = s.world_point(m, s.item(m).unwrap().mesh.open().vertices[0]);
    assert!(first.distance(DVec3::new(-0.3, 0., 0.)) < 1e-9);
}

// ------------------------------------------------------------ Muscle Push

/// The first of a [`skin_mesh`]'s loose points (after its box's eight).
const P: usize = 8;

/// A skin mesh: a box far from the arm plus loose points at `points`
/// (numbered from [`P`]), with or without a skin step; its id.
fn skin_mesh(a: &mut Arm, points: &[DVec3], bound: bool) -> u64 {
    a.e.scene.new_mesh().unwrap();
    let id = last(&a.e);
    let mut m = primitive::cube_geometry(DVec3::new(5., 5., 5.), DVec3::splat(0.1)).unwrap();
    m.vertices.extend_from_slice(points);
    let item = a.e.scene.item_mut(id).unwrap();
    item.mesh = m.into();
    if bound {
        let mut values = SkinValues::default();
        values.add(a.shoulder, "Shoulder");
        item.mesh_stack = Some(MeshStack {
            layout: Default::default(),
            ops: vec![MeshOp {
                name: None,
                id: 0,
                enabled: true,
                kind: OpKind::Op {
                    type_id: skin::SKIN_OP.into(),
                    values: serde_json::to_value(values).unwrap(),
                },
                selection: Vec::new(),
                falloffs: Vec::new(),
                stash: None,
                unplugged: false,
            }],
            next_id: 1,
        });
    }
    id
}

fn op_types(e: &Editor, item: u64) -> Vec<String> {
    e.scene
        .item(item)
        .unwrap()
        .mesh_stack
        .as_ref()
        .map(|s| s.ops.iter().map(|o| o.kind.type_id().to_owned()).collect())
        .unwrap_or_default()
}

#[test]
fn mu20_mu23_attach_adds_a_push_step_after_the_skin_once() {
    let (mut a, m) = arm_with_muscle();
    let skin_id = skin_mesh(&mut a, &[DVec3::new(0., 0.04, 0.)], true);
    // A deformer added on top earlier stays on top: the push goes right
    // after the skin.
    pick(&mut a.e, &[skin_id]);
    a.e.dispatch(Command::MeshOpCreate("deform.wrap.item".into()))
        .unwrap();
    pick(&mut a.e, &[m, skin_id]);
    let steps = a.e.history.undo.len();
    ok(&mut a.e, "operandi.muscle.attach");
    assert_eq!(a.e.history.undo.len(), steps + 1);
    assert_eq!(
        op_types(&a.e, skin_id),
        vec![skin::SKIN_OP, PUSH_OP, "deform.wrap.item"]
    );
    assert_eq!(muscle::push_op(&a.e.scene, skin_id).unwrap().1.muscles, [m]);
    // Again with the same muscle: nothing happens, no undo step.
    ok(&mut a.e, "operandi.muscle.attach");
    assert_eq!(a.e.history.undo.len(), steps + 1);
    assert_eq!(muscle::push_op(&a.e.scene, skin_id).unwrap().1.muscles, [m]);
    // A second muscle extends the same step.
    pick(&mut a.e, &[a.shoulder, a.elbow]);
    ok(&mut a.e, "operandi.muscle.add");
    let second = last(&a.e);
    ok(
        &mut a.e,
        &format!("operandi.muscle.attach item:{skin_id} muscles:{second}"),
    );
    assert_eq!(
        muscle::push_op(&a.e.scene, skin_id).unwrap().1.muscles,
        [m, second]
    );
    assert_eq!(op_types(&a.e, skin_id).len(), 3);
    // Refusals: a muscle as the skin, a mesh that isn't a muscle.
    assert!(
        err(
            &mut a.e,
            &format!("operandi.muscle.attach item:{m} muscles:{second}")
        )
        .contains("is a muscle")
    );
    assert!(
        err(
            &mut a.e,
            &format!("operandi.muscle.attach item:{skin_id} muscles:{skin_id}")
        )
        .contains("isn't a muscle")
    );
    // Undo and redo.
    a.e.dispatch(Command::Undo).unwrap();
    assert_eq!(muscle::push_op(&a.e.scene, skin_id).unwrap().1.muscles, [m]);
    a.e.dispatch(Command::Redo).unwrap();
    assert_eq!(
        muscle::push_op(&a.e.scene, skin_id).unwrap().1.muscles,
        [m, second]
    );
}

#[test]
fn mu21_the_skin_is_pushed_out_by_the_gain_in_radius_fading_over_reach() {
    let (mut a, m) = arm_with_muscle();
    // Points over the middle of the bent muscle's line would move with
    // the bend; keep the arm straight and fatten with Tension instead.
    let points = [
        DVec3::new(0., 0.02, 0.),   // inside the muscle
        DVec3::new(0., 0.05, 0.),   // within Reach of its surface
        DVec3::new(0., 0.0649, 0.), // at the edge of Reach
        DVec3::new(0., 0.08, 0.),   // beyond Reach
        DVec3::new(0., 0., 0.03),   // inside, another side
    ];
    let skin_id = skin_mesh(&mut a, &points, false);
    pick(&mut a.e, &[m, skin_id]);
    ok(&mut a.e, "operandi.muscle.attach");
    // At rest nothing moves.
    let rest = shown(&a.e, skin_id);
    for (i, p) in points.iter().enumerate() {
        assert!(rest.vertices[P + i].distance(*p) < 1e-12);
    }
    set(&mut a.e, m, MUSCLE_OP, json!({"tension": 0.4}));
    let gain = 0.035 * 0.4;
    let moved = shown(&a.e, skin_id);
    // Inside: the whole gain, straight out from the centre line.
    assert!(moved.vertices[P].distance(DVec3::new(0., 0.02 + gain, 0.)) < 1e-9);
    assert!(moved.vertices[P + 4].distance(DVec3::new(0., 0., 0.03 + gain)) < 1e-9);
    // In the Reach band: part of it (half way out, a smooth step gives
    // exactly half).
    near(moved.vertices[P + 1].y - 0.05, gain * 0.5);
    // At the edge almost nothing, beyond it nothing.
    assert!(moved.vertices[P + 2].y - 0.0649 < gain * 0.001);
    assert_eq!(moved.vertices[P + 3], points[3]);
    // Strength scales it.
    set(&mut a.e, skin_id, PUSH_OP, json!({"strength": 0.5}));
    near(shown(&a.e, skin_id).vertices[P].y, 0.02 + gain * 0.5);
    set(&mut a.e, skin_id, PUSH_OP, json!({"strength": 1.}));
    // A thinning muscle pulls the skin in by the same rule.
    set(&mut a.e, m, MUSCLE_OP, json!({"tension": -0.2}));
    near(shown(&a.e, skin_id).vertices[P].y, 0.02 - 0.035 * 0.2);
    // A weight map limits it to its points.
    set(&mut a.e, m, MUSCLE_OP, json!({"tension": 0.4}));
    {
        let item = a.e.scene.item_mut(skin_id).unwrap();
        let mut mesh = item.mesh.open().clone();
        mesh.attributes
            .point_weights
            .insert("Arm".into(), [(P as u32, 0.25)].into());
        item.mesh = mesh.into();
    }
    set(&mut a.e, skin_id, PUSH_OP, json!({"weightMap": "Arm"}));
    let weighted = shown(&a.e, skin_id);
    near(weighted.vertices[P].y, 0.02 + gain * 0.25);
    assert_eq!(weighted.vertices[P + 4], points[4]);
}

#[test]
fn mu21_two_muscles_pushes_add_up() {
    let (mut a, m) = arm_with_muscle();
    pick(&mut a.e, &[a.shoulder, a.wrist]);
    ok(&mut a.e, "operandi.muscle.add");
    let second = last(&a.e);
    let skin_id = skin_mesh(&mut a, &[DVec3::new(0., 0.02, 0.)], false);
    ok(
        &mut a.e,
        &format!("operandi.muscle.attach item:{skin_id} muscles:{m},{second}"),
    );
    set(&mut a.e, m, MUSCLE_OP, json!({"tension": 0.4}));
    set(&mut a.e, second, MUSCLE_OP, json!({"tension": 0.2}));
    near(shown(&a.e, skin_id).vertices[P].y, 0.02 + 0.035 * 0.6);
}

#[test]
fn mu21_push_fades_smoothly_and_never_past_reach() {
    let shape = Shape {
        a: DVec3::new(-1., 0., 0.),
        b: DVec3::new(1., 0., 0.),
        radius: 0.1,
        end_radius: 0.5,
        fat: 1.5,
        peak: muscle::PEAK_MIDDLE,
        collide: false,
    };
    let mut before = f64::MAX;
    for i in 0..=40 {
        let d = 0.05 + i as f64 * 0.005;
        let push = muscle::push(&shape, 0.1, DVec3::new(0., d, 0.)).y;
        assert!(push >= 0. && push <= before + 1e-12, "at {d}: {push}");
        before = push;
    }
    assert_eq!(
        muscle::push(&shape, 0.1, DVec3::new(0., 0.2001, 0.)),
        DVec3::ZERO
    );
    // Past the ends of the line the ends' radius counts, and they don't
    // change, so nothing moves.
    assert!(muscle::push(&shape, 0.1, DVec3::new(1.02, 0.01, 0.)).length() < 1e-12);
}

#[test]
fn mu22_nothing_is_bound_so_the_skin_mesh_can_change() {
    let (mut a, m) = arm_with_muscle();
    let skin_id = skin_mesh(&mut a, &[DVec3::new(0., 0.02, 0.)], false);
    pick(&mut a.e, &[m, skin_id]);
    ok(&mut a.e, "operandi.muscle.attach");
    set(&mut a.e, m, MUSCLE_OP, json!({"tension": 0.4}));
    // A different mesh with more points: still pushed, no rebind.
    {
        let item = a.e.scene.item_mut(skin_id).unwrap();
        let mut mesh = item.mesh.open().clone();
        mesh.vertices.push(DVec3::new(0.05, 0., -0.02));
        item.mesh = mesh.into();
    }
    let moved = shown(&a.e, skin_id);
    assert_eq!(statuses(&a.e, skin_id), vec![OpStatus::Ok]);
    assert!(moved.vertices.last().unwrap().z < -0.02 - 0.01);
    // A deleted muscle is a note, not a failure, and stops pushing.
    a.e.scene.items.retain(|i| i.id != m);
    assert!(matches!(&statuses(&a.e, skin_id)[0], OpStatus::Noted(n) if n[0].problem));
    near(shown(&a.e, skin_id).vertices[P].y, 0.02);
}

#[test]
fn mu20_the_push_works_on_the_posed_skin() {
    let (mut a, m) = arm_with_muscle();
    // A point weighted to the shoulder, sitting over the muscle.
    let skin_id = skin_mesh(&mut a, &[DVec3::new(-0.15, 0.03, 0.)], true);
    {
        let item = a.e.scene.item_mut(skin_id).unwrap();
        let mut mesh = item.mesh.open().clone();
        mesh.attributes
            .point_weights
            .insert("Shoulder".into(), [(P as u32, 1.)].into());
        item.mesh = mesh.into();
    }
    for j in [a.shoulder, a.elbow, a.wrist] {
        skin::ensure_setup_channels(&mut a.e.scene, j);
    }
    pick(&mut a.e, &[m, skin_id]);
    ok(&mut a.e, "operandi.muscle.attach");
    set(&mut a.e, skin_id, PUSH_OP, json!({"reach": 0.2}));
    bend(&mut a, FRAC_PI_2);
    let p = shown(&a.e, skin_id).vertices[P];
    // The muscle's line now runs from the shoulder up to the wrist at
    // (0, 0.3, 0); the point was pushed away from that line.
    let (s, w) = (DVec3::new(-0.3, 0., 0.), DVec3::new(0., 0.3, 0.));
    let along = (w - s).normalize();
    let away = |q: DVec3| ((q - s) - along * (q - s).dot(along)).length();
    assert!(away(p) > away(DVec3::new(-0.15, 0.03, 0.)) + 1e-4);
}

// ------------------------------------------------------------ undo, files, bridge

#[test]
fn mu24_save_and_reopen_keeps_the_muscles_and_the_query_reads_them() {
    let (mut a, m) = arm_with_muscle();
    let skin_id = skin_mesh(&mut a, &[DVec3::new(0., 0.02, 0.)], false);
    pick(&mut a.e, &[m, skin_id]);
    ok(&mut a.e, "operandi.muscle.attach");
    set(
        &mut a.e,
        m,
        MUSCLE_OP,
        json!({"tension": 0.25, "jiggle": 0.5}),
    );
    bend(&mut a, FRAC_PI_2);
    let bytes = persistence::encode(&a.e.scene).unwrap();
    let back = persistence::decode(&bytes).unwrap();
    assert_eq!(persistence::encode(&back).unwrap(), bytes);
    let reopened = Editor {
        scene: back,
        ..Default::default()
    };
    assert_eq!(values(&reopened, m), values(&a.e, m));
    assert_eq!(shown(&reopened, m), shown(&a.e, m));
    assert_eq!(shown(&reopened, skin_id), shown(&a.e, skin_id));
    // The query: the muscle's values and shape now, and the skin.
    let q = query(&a.e);
    let row = &q["muscles"][0];
    assert_eq!(row["item"], m);
    near(row["length"].as_f64().unwrap(), 0.3 * 2f64.sqrt());
    near(row["values"]["restLength"].as_f64().unwrap(), 0.6);
    let fat = (0.6f64 / (0.3 * 2f64.sqrt())).sqrt() * 1.25;
    near(row["fatness"].as_f64().unwrap(), fat);
    near(row["radius"].as_f64().unwrap(), 0.035 * fat);
    assert_eq!(row["points"], 2 + 11 * 12);
    assert_eq!(q["skins"][0]["item"], skin_id);
    assert_eq!(q["skins"][0]["muscles"], json!([m]));
}

// ------------------------------------------------------------ jiggle

/// The muscle arm with the elbow keyed from straight at frame 0 to a
/// right angle at frame 4, then held: a fast bend and a hard stop.
fn snapping_arm(jiggle: f64) -> (Arm, u64) {
    let (mut a, m) = arm_with_muscle();
    let elbow = a.elbow;
    ok(
        &mut a.e,
        &format!("operandi.key.set channels:{elbow}:rot.Z"),
    );
    ok(&mut a.e, "operandi.time.set frame:4");
    let mut transform = a.e.scene.item(elbow).unwrap().transform.clone();
    transform.rotation.z = FRAC_PI_2;
    a.e.dispatch(Command::ItemTransform {
        item: elbow,
        transform,
    })
    .unwrap();
    set(&mut a.e, m, MUSCLE_OP, json!({"jiggle": jiggle}));
    (a, m)
}

fn fat_at(a: &mut Arm, frame: i64) -> f64 {
    ok(&mut a.e, &format!("operandi.time.set frame:{frame}"));
    query(&a.e)["muscles"][0]["fatness"].as_f64().unwrap()
}

#[test]
fn mu30_jiggle_lags_overshoots_then_settles() {
    let (mut plain, _) = snapping_arm(0.);
    let (mut a, _) = snapping_arm(1.);
    let held = fat_at(&mut plain, 4);
    near(held, (0.6f64 / (0.3 * 2f64.sqrt())).sqrt());
    // While the arm snaps shut the fatness lags behind.
    assert!(fat_at(&mut a, 2) < fat_at(&mut plain, 2) - 1e-3);
    // After the hard stop it overshoots...
    let peak = (4..16).map(|f| fat_at(&mut a, f)).fold(0., f64::max);
    assert!(peak > held + 0.01, "peak {peak} vs {held}");
    // ...and wobbles back below before it settles.
    let dip = (4..24).map(|f| fat_at(&mut a, f)).fold(f64::MAX, f64::min);
    assert!(dip < held - 1e-3, "dip {dip} vs {held}");
    assert!((fat_at(&mut a, 60) - held).abs() < 1e-3);
    // Half the Jiggle is half the wobble.
    let (mut half, _) = snapping_arm(0.5);
    let (full, target) = (fat_at(&mut a, 7), fat_at(&mut plain, 7));
    near(fat_at(&mut half, 7), target + (full - target) * 0.5);
}

#[test]
fn mu31_a_frame_looks_the_same_however_you_get_there() {
    let (mut a, m) = snapping_arm(1.);
    // Played forward.
    let mut played = Vec::new();
    for f in 0..=12 {
        ok(&mut a.e, &format!("operandi.time.set frame:{f}"));
        played.push(shown(&a.e, m));
    }
    // Jumped to, out of order, in a fresh document from the saved file.
    let bytes = persistence::encode(&a.e.scene).unwrap();
    let mut fresh = Editor {
        scene: persistence::decode(&bytes).unwrap(),
        ..Default::default()
    };
    for f in [12, 3, 9, 6, 7, 0] {
        ok(&mut fresh, &format!("operandi.time.set frame:{f}"));
        assert_eq!(shown(&fresh, m), played[f as usize], "frame {f}");
    }
    // Scrubbed backwards in the first document.
    for f in (0..=12).rev() {
        ok(&mut a.e, &format!("operandi.time.set frame:{f}"));
        assert_eq!(shown(&a.e, m), played[f as usize], "frame {f}");
    }
}

#[test]
fn mu32_no_animation_no_jiggle_and_no_rerun_on_time_without_it() {
    // Nothing animated: Jiggle changes nothing, wherever the arm is.
    let (mut a, m) = arm_with_muscle();
    bend(&mut a, FRAC_PI_2);
    let plain = shown(&a.e, m);
    set(&mut a.e, m, MUSCLE_OP, json!({"jiggle": 1.}));
    assert_eq!(shown(&a.e, m), plain);
    // Jiggle at 0: a time change doesn't run the step again.
    set(&mut a.e, m, MUSCLE_OP, json!({"jiggle": 0.}));
    shown(&a.e, m);
    let runs = a.e.mesh_stack.op_runs();
    ok(&mut a.e, "operandi.time.set frame:30");
    shown(&a.e, m);
    assert_eq!(a.e.mesh_stack.op_runs(), runs);
    // It only says it reads the time while Jiggle is above 0.
    let reads_time = |e: &Editor| {
        e.scene.item(m).unwrap().mesh_stack.as_ref().unwrap().ops[0]
            .kind
            .uses_time()
    };
    assert!(!reads_time(&a.e));
    set(&mut a.e, m, MUSCLE_OP, json!({"jiggle": 0.3}));
    assert!(reads_time(&a.e));
}

// ------------------------------------------------------- live jiggle

fn fat_now(a: &Arm, m: u64) -> f64 {
    muscle::shape(&a.e.scene, &values(&a.e, m)).unwrap().fat
}

#[test]
fn mu71_a_hand_move_wobbles_in_the_view_then_settles_in_half_a_second() {
    // Nothing animated, playback stopped: MU-32 gives no jiggle at all.
    let (mut a, m) = arm_with_muscle();
    set(&mut a.e, m, MUSCLE_OP, json!({"jiggle": 1.}));
    let time = a.e.scene.time.current;
    let mut live = muscle::LiveJiggle::default();
    let straight = fat_now(&a, m);
    assert_eq!(live.frame(0., time, || fat_now(&a, m)), straight);
    assert!(!live.moving());
    // The elbow is dragged shut by hand: the view's muscle lags behind.
    bend(&mut a, FRAC_PI_2);
    let bent = fat_now(&a, m);
    assert!(bent > straight + 0.05);
    let first = live.frame(1. / 60., time, || fat_now(&a, m));
    assert!(first < bent - 0.01, "{first} vs {bent}");
    assert!(live.moving());
    // Asked for twice in one frame (the Muscle step, then a Muscle Push),
    // it is one shape.
    let twice = live.frame(1. / 60., time, || (fat_now(&a, m), fat_now(&a, m)));
    assert_eq!(twice.0, twice.1);
    // Outside the view's frame nothing wobbles, mid-wobble too (MU-31),
    // and the document is as it was (never saved).
    assert_eq!(fat_now(&a, m), bent);
    // Let go: it overshoots, and is still half a second later.
    let mut peak = 0f64;
    let mut frames = 0;
    while live.moving() {
        peak = peak.max(live.frame(1. / 60., time, || fat_now(&a, m)));
        frames += 1;
        assert!(frames <= 33, "still wobbling after {frames} frames");
    }
    assert!(peak > bent + 1e-3, "peak {peak} vs {bent}");
    assert_eq!(live.frame(1. / 60., time, || fat_now(&a, m)), bent);
}

#[test]
fn mu71_only_a_hand_move_wobbles() {
    let (mut a, m) = arm_with_muscle();
    set(&mut a.e, m, MUSCLE_OP, json!({"jiggle": 1.}));
    let time = a.e.scene.time.current;
    let mut live = muscle::LiveJiggle::default();
    live.frame(0., time, || fat_now(&a, m));
    // A change of time with the move (stepping, scrubbing) is no hand move.
    bend(&mut a, FRAC_PI_2);
    let later = operandi_core::time_tick::Tick(time.0 + 1000);
    assert_eq!(
        live.frame(1. / 60., later, || fat_now(&a, m)),
        fat_now(&a, m)
    );
    assert!(!live.moving());
    // Nor is a changed value on the muscle itself.
    set(&mut a.e, m, MUSCLE_OP, json!({"tension": 0.5}));
    assert_eq!(
        live.frame(1. / 60., later, || fat_now(&a, m)),
        fat_now(&a, m)
    );
    assert!(!live.moving());
    // Setup mode never wobbles.
    a.e.scene.animation.setup = true;
    live.frame(1. / 60., later, || fat_now(&a, m));
    bend(&mut a, 0.);
    assert_eq!(
        live.frame(1. / 60., later, || fat_now(&a, m)),
        fat_now(&a, m)
    );
    // Jiggle at 0 has nothing to wobble.
    a.e.scene.animation.setup = false;
    set(&mut a.e, m, MUSCLE_OP, json!({"jiggle": 0.}));
    live.frame(1. / 60., later, || fat_now(&a, m));
    bend(&mut a, FRAC_PI_2);
    assert_eq!(
        live.frame(1. / 60., later, || fat_now(&a, m)),
        fat_now(&a, m)
    );
    assert!(!live.moving());
}

#[test]
fn mu71_the_view_shows_the_wobble_and_a_render_does_not() {
    let (mut a, m) = arm_with_muscle();
    set(&mut a.e, m, MUSCLE_OP, json!({"jiggle": 1.}));
    let time = a.e.scene.time.current;
    let mut live = muscle::LiveJiggle::default();
    live.frame(0., time, || shown(&a.e, m));
    bend(&mut a, FRAC_PI_2);
    let plain = shown(&a.e, m);
    let wobbling = live.frame(1. / 60., time, || shown(&a.e, m));
    assert_ne!(wobbling, plain);
    // What renders and exports read is the plain shape, mid-wobble.
    assert_eq!(shown(&a.e, m), plain);
    let rendered = a.e.evaluated(evaluate::Purpose::Final);
    assert_eq!(rendered.item(m).unwrap().mesh.open(), &plain);
}

// ------------------------------------------------------------ Auto Rig

/// An ACS3 Biped with its skeleton built and a box bound to it.
fn bound_biped() -> (Editor, u64, u64) {
    // (These arguments are size then centre, the other way round from
    // what cube_geometry takes, so the "body" has no points; the tests
    // written on it don't need any.)
    bound_biped_of(
        primitive::cube_geometry(DVec3::new(1.6, 1.8, 0.4), DVec3::new(0., 0.9, 0.)).unwrap(),
    )
}

/// An ACS3 Biped with its skeleton built and `body` bound to it.
fn bound_biped_of(body: Mesh) -> (Editor, u64, u64) {
    let mut e = Editor::default();
    ok(&mut e, "operandi.acs.rigAdd height:1.8");
    let root = e.scene.character_rigs().last().unwrap().root;
    ok(&mut e, "operandi.acs.build");
    e.scene.new_mesh().unwrap();
    let mesh = last(&e);
    e.scene.item_mut(mesh).unwrap().mesh = body.into();
    ok(
        &mut e,
        &format!("operandi.acs.bind rig:{root} items:{mesh} type:distance"),
    );
    // These tests pose the limbs by their FK controllers: the legs' IK
    // (ACS3's default, acs3_ik.rs) is turned off.
    for p in e.scene.animation.rig.pieces.iter_mut() {
        if p.kind == ik::TWO_BONE {
            p.set("blend", 0.).unwrap();
        } else if p.kind == "rotation" {
            p.set("influence", 0.).unwrap();
        }
    }
    (e, root, mesh)
}

#[test]
fn mu40_mu41_add_arm_muscles_on_a_bound_acs3_biped() {
    let (mut e, root, mesh) = bound_biped();
    let steps = e.history.undo.len();
    let items = e.scene.items.len();
    ok(&mut e, &format!("operandi.muscle.addArmMuscles rig:{root}"));
    // One undo step.
    assert_eq!(e.history.undo.len(), steps + 1);
    // MU-41: a "Muscles" group under the rig holds the four muscles.
    let group = e
        .scene
        .items
        .iter()
        .find(|i| i.parent == Some(root) && i.name == muscle_commands::MUSCLES_GROUP)
        .expect("a Muscles group")
        .id;
    let muscles: Vec<(String, u64)> = e
        .scene
        .items
        .iter()
        .filter(|i| i.parent == Some(group))
        .map(|i| (i.name.clone(), i.id))
        .collect();
    let names: Vec<&str> = muscles.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["Bicep_L", "Tricep_L", "Bicep_R", "Tricep_R"]);
    for (_, id) in &muscles {
        let item = e.scene.item(*id).unwrap();
        assert!(muscle::is_muscle(item));
        // Hidden in renders by default.
        assert!(muscle::hidden_in_render(item));
        assert!(!shown(&e, *id).vertices.is_empty());
    }
    // Attached to the bound mesh, after its skin.
    let q = query(&e);
    let skin_row = &q["skins"][0];
    assert_eq!(skin_row["item"], mesh);
    assert_eq!(skin_row["afterSkin"], true);
    assert_eq!(skin_row["muscles"].as_array().unwrap().len(), 4);
    // Mirrored left to right, bicep in front of the tricep.
    let by = |name: &str| {
        q["muscles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["name"] == name)
            .unwrap_or_else(|| panic!("no {name}"))
            .clone()
    };
    let start = |name: &str| {
        let p = &by(name)["start"];
        DVec3::new(
            p[0].as_f64().unwrap(),
            p[1].as_f64().unwrap(),
            p[2].as_f64().unwrap(),
        )
    };
    let (bl, br, tl) = (start("Bicep_L"), start("Bicep_R"), start("Tricep_L"));
    assert!(bl.distance(DVec3::new(-br.x, br.y, br.z)) < 1e-6);
    assert!(bl.x.abs() > 0.1);
    assert!(bl.z > tl.z + 0.03, "bicep {bl} in front of tricep {tl}");
    // Run again: nothing new.
    ok(&mut e, &format!("operandi.muscle.addArmMuscles rig:{root}"));
    assert_eq!(e.history.undo.len(), steps + 1);
    // Folding the elbow forward fattens the bicep and thins the tricep.
    ok(&mut e, "operandi.acs.context context:animate");
    let rig = e.scene.character_rigs().last().unwrap().clone();
    let (fore, hand) = (
        drive(&rig, "arm.L.forearm"),
        rig.joint("arm.L.hand").unwrap(),
    );
    let hand_z = |e: &Editor| {
        let s = e.evaluated(evaluate::Purpose::Final);
        s.world_matrix(hand).unwrap().w_axis.z
    };
    let straight = hand_z(&e);
    // Find the turn of the forearm joint that swings the hand forward.
    let mut best = (0, 0., straight);
    for axis in 0..3 {
        for angle in [2.2, -2.2] {
            e.scene.item_mut(fore).unwrap().transform.rotation[axis] += angle;
            let z = hand_z(&e);
            if z > best.2 {
                best = (axis, angle, z);
            }
            e.scene.item_mut(fore).unwrap().transform.rotation[axis] -= angle;
        }
    }
    assert!(best.2 > straight + 0.05, "the elbow folds forward");
    e.scene.item_mut(fore).unwrap().transform.rotation[best.0] += best.1;
    let q = query(&e);
    let fat = |name: &str| {
        q["muscles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["name"] == name)
            .unwrap()["fatness"]
            .as_f64()
            .unwrap()
    };
    assert!(fat("Bicep_L") > 1.15, "bicep {}", fat("Bicep_L"));
    assert!(fat("Tricep_L") < 0.99, "tricep {}", fat("Tricep_L"));
    near(fat("Bicep_R"), 1.);
    // Undo takes the muscles, their anchors and the push step away.
    e.scene.item_mut(fore).unwrap().transform.rotation[best.0] -= best.1;
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene.items.len(), items);
    assert!(muscle::push_op(&e.scene, mesh).is_none());
}

/// MU-72: the hand test's steps that can be scripted (the rest is
/// docs/MUSCLES_ARM_GUI_QA.md).
#[test]
fn mu72_add_arm_muscles_in_use() {
    let (mut e, root, mesh) = bound_biped();
    // A second mesh bound to the same rig gets the muscles too.
    e.scene.new_mesh().unwrap();
    let sleeve = last(&e);
    let geo = primitive::cube_geometry(DVec3::new(1.6, 0.2, 0.2), DVec3::new(0., 1.4, 0.)).unwrap();
    e.scene.item_mut(sleeve).unwrap().mesh = geo.into();
    ok(
        &mut e,
        &format!("operandi.acs.bind rig:{root} items:{sleeve} type:distance"),
    );
    // Run from Animate, at a frame that isn't the first, with the skin
    // mesh selected instead of the rig.
    ok(&mut e, "operandi.acs.context context:animate");
    ok(&mut e, "operandi.time.set frame:12");
    pick(&mut e, &[mesh]);
    ok(&mut e, "operandi.muscle.addArmMuscles");
    assert!(!e.scene.animation.setup, "left in the mode it was run in");
    let q = query(&e);
    assert_eq!(q["muscles"].as_array().unwrap().len(), 4);
    let skins = q["skins"].as_array().unwrap();
    assert_eq!(skins.len(), 2);
    for row in skins {
        assert_eq!(row["afterSkin"], true);
        assert_eq!(row["muscles"].as_array().unwrap().len(), 4);
    }
    // At rest every muscle is at its rest fatness and inside the body box.
    for m in q["muscles"].as_array().unwrap() {
        near(m["fatness"].as_f64().unwrap(), 1.);
        for end in ["start", "end"] {
            let p = &m[end];
            let (x, y, z) = (
                p[0].as_f64().unwrap(),
                p[1].as_f64().unwrap(),
                p[2].as_f64().unwrap(),
            );
            assert!(
                x.abs() < 0.8 && (0. ..1.8).contains(&y) && z.abs() < 0.2,
                "{} {end} at {x},{y},{z}",
                m["name"]
            );
        }
    }
    // Undo and redo agree.
    let with = e.scene.items.len();
    e.dispatch(Command::Undo).unwrap();
    assert!(muscle::push_op(&e.scene, mesh).is_none());
    assert!(muscle::push_op(&e.scene, sleeve).is_none());
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(e.scene.items.len(), with);
    assert_eq!(query(&e), q);
    // Save and reopen: the same muscles, and no doubles on a second run.
    let bytes = persistence::encode(&e.scene).unwrap();
    let mut fresh = Editor {
        scene: persistence::decode(&bytes).unwrap(),
        ..Default::default()
    };
    assert_eq!(query(&fresh), q);
    let steps = fresh.history.undo.len();
    ok(
        &mut fresh,
        &format!("operandi.muscle.addArmMuscles rig:{root}"),
    );
    assert_eq!(fresh.history.undo.len(), steps);
    assert_eq!(fresh.scene.items.len(), with);
    // A mesh bound afterwards gets the muscles on the next run: a small
    // box of skin around the left bicep.
    let bicep = q["muscles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "Bicep_L")
        .unwrap();
    let at = |end: &str| {
        let p = &bicep[end];
        DVec3::new(
            p[0].as_f64().unwrap(),
            p[1].as_f64().unwrap(),
            p[2].as_f64().unwrap(),
        )
    };
    let middle = (at("start") + at("end")) * 0.5;
    ok(&mut e, "operandi.acs.context context:meshes");
    e.scene.new_mesh().unwrap();
    let sleeve = last(&e);
    let geo = primitive::cube_geometry(middle, DVec3::splat(0.09)).unwrap();
    e.scene.item_mut(sleeve).unwrap().mesh = geo.into();
    ok(
        &mut e,
        &format!("operandi.acs.bind rig:{root} items:{sleeve} type:distance"),
    );
    ok(&mut e, &format!("operandi.muscle.addArmMuscles rig:{root}"));
    assert_eq!(e.scene.items.len(), with + 1);
    assert_eq!(query(&e)["skins"].as_array().unwrap().len(), 3);
    ok(&mut e, "operandi.acs.context context:animate");
    // Folding an elbow moves the skin that covers the arm.
    let rig = e.scene.character_rigs().last().unwrap().clone();
    let fore = drive(&rig, "arm.L.forearm");
    let off = |e: &mut Editor, on: bool| {
        let item = e.scene.item_mut(sleeve).unwrap();
        for op in &mut item.mesh_stack.as_mut().unwrap().ops {
            if op.kind.type_id() == PUSH_OP {
                op.enabled = on;
            }
        }
    };
    let mut moved = 0.;
    for (axis, angle) in [
        (0, 2.2),
        (0, -2.2),
        (1, 2.2),
        (1, -2.2),
        (2, 2.2),
        (2, -2.2),
    ] {
        e.scene.item_mut(fore).unwrap().transform.rotation[axis] += angle;
        let pushed = shown(&e, sleeve);
        off(&mut e, false);
        let plain = shown(&e, sleeve);
        off(&mut e, true);
        let most = pushed
            .vertices
            .iter()
            .zip(&plain.vertices)
            .map(|(a, b)| a.distance(*b))
            .fold(0., f64::max);
        moved = f64::max(moved, most);
        e.scene.item_mut(fore).unwrap().transform.rotation[axis] -= angle;
    }
    assert!(moved > 1e-3, "the push moved the skin by {moved}");
    // The arm muscles' forearm ends sit on the forearm bone itself, so
    // twisting the forearm about its own length can't move them (Mac QA,
    // B step 6).
    let hand = rig.joint("arm.L.hand").unwrap();
    let fore = rig.joint("arm.L.forearm").unwrap();
    let world = |e: &Editor, id: u64| e.scene.world_matrix(id).unwrap().w_axis.truncate();
    let (f, h) = (world(&e, fore), world(&e, hand));
    for name in ["Bicep_L End", "Tricep_L End"] {
        let end = e.scene.items.iter().find(|i| i.name == name).unwrap();
        assert_eq!(end.parent, Some(fore));
        let p = world(&e, end.id);
        let off = (p - f).cross((h - f).normalize()).length();
        assert!(off < 1e-9, "{name} is {off} off the bone");
    }
}

#[test]
fn mu40_add_arm_muscles_needs_an_acs3_biped_with_a_skeleton() {
    let mut e = Editor::default();
    ok(&mut e, "operandi.acs.rigAdd");
    assert!(err(&mut e, "operandi.muscle.addArmMuscles").contains("Build the skeleton"));
    let mut e = Editor::default();
    ok(&mut e, "operandi.acs.rigAdd preset:simpleBiped");
    ok(&mut e, "operandi.acs.build");
    assert!(err(&mut e, "operandi.muscle.addArmMuscles").contains("ACS3 Biped"));
}

#[test]
fn mu41_show_in_renders_brings_a_muscle_back() {
    let (mut a, m) = arm_with_muscle();
    assert!(muscle::hidden_in_render(a.e.scene.item(m).unwrap()));
    set(&mut a.e, m, MUSCLE_OP, json!({"render": true}));
    assert!(!muscle::hidden_in_render(a.e.scene.item(m).unwrap()));
    // An ordinary mesh never is.
    a.e.scene.new_mesh().unwrap();
    let plain = last(&a.e);
    assert!(!muscle::hidden_in_render(a.e.scene.item(plain).unwrap()));
}

// ------------------------------------------------------------ demo scene

/// MU-50: builds the demo scene and saves it where
/// `OPERANDI_MUSCLE_DEMO` says (an `.opscene` path). An arm along X with
/// a bicep and a tricep, the elbow keyed from straight to 140 degrees
/// over one second with a hard stop, and Jiggle on.
/// Run: `OPERANDI_MUSCLE_DEMO=/path/Muscle-Demo.opscene cargo test --locked
/// --workspace -- muscle::mu50 --ignored --nocapture`
#[test]
#[ignore = "writes the demo scene; needs OPERANDI_MUSCLE_DEMO"]
fn mu50_build_the_demo_scene() {
    use operandi_core::character_rig::add_locator;
    use operandi_core::locator::LocatorKind;
    let path = std::env::var("OPERANDI_MUSCLE_DEMO").expect("OPERANDI_MUSCLE_DEMO=<file.opscene>");
    let mut e = Editor::default();
    let y = 1.4;
    let joint = |e: &mut Editor, x: f64, parent: Option<u64>| {
        let parent = parent.map_or(String::new(), |p| format!(" parent:{p}"));
        ok(
            e,
            &format!("operandi.skel.add position:{x},{y},0{parent} preserveAlignment:true"),
        );
        last(e)
    };
    let shoulder = joint(&mut e, -0.3, None);
    let elbow = joint(&mut e, 0., Some(shoulder));
    let _wrist = joint(&mut e, 0.27, Some(elbow));
    // The arm: a capsule along X, dense enough to show the bulge.
    e.scene.new_mesh_named(Some("Arm".into())).unwrap();
    let arm = last(&e);
    let body = shapes::capsule_geometry(&shapes::CapsuleParameters {
        position: DVec3::new(-0.015, y, 0.),
        radius: DVec3::new(0.33, 0.045, 0.045),
        sides: 32,
        segments: 48,
        end_segments: 6,
        end_size: 0.045,
        axis: 0,
        ..Default::default()
    })
    .unwrap();
    e.scene.item_mut(arm).unwrap().mesh = body.into();
    ok(&mut e, "operandi.anim.setup on:true");
    ok(
        &mut e,
        &format!("operandi.skin.bind items:{arm} root:{shoulder} type:distance"),
    );
    // Bicep on the side the forearm folds towards (+Y), tricep behind.
    let mut muscles = Vec::new();
    for (name, side, start_x, end_x, radius) in [
        ("Bicep", 1., -0.26, 0.07, 0.03),
        ("Tricep", -1., -0.26, -0.03, 0.026),
    ] {
        // Both start on the upper arm; the bicep ends on the forearm, the
        // tricep on the point of the elbow (which rides the forearm too).
        let (from, to) = (shoulder, elbow);
        let s = add_locator(
            &mut e.scene,
            LocatorKind::Group,
            &format!("{name} Start"),
            Some(from),
            DVec3::new(start_x, y + side * 0.02, 0.),
        )
        .unwrap();
        let t = add_locator(
            &mut e.scene,
            LocatorKind::Group,
            &format!("{name} End"),
            Some(to),
            DVec3::new(end_x, y + side * 0.012, 0.),
        )
        .unwrap();
        ok(&mut e, &format!("operandi.muscle.add start:{s} end:{t}"));
        let m = last(&e);
        e.scene.item_mut(m).unwrap().name = name.into();
        set(
            &mut e,
            m,
            MUSCLE_OP,
            json!({"radius": radius, "jiggle": 1.0, "stiffness": 0.0, "damping": 0.1}),
        );
        muscles.push(m);
    }
    let list = muscles
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    ok(
        &mut e,
        &format!("operandi.muscle.attach item:{arm} muscles:{list}"),
    );
    ok(&mut e, "operandi.anim.setup on:false");
    // The bend: straight at frame 0, 140 degrees one second later.
    let second = e.scene.time.rate.as_f64().round() as i64;
    ok(&mut e, "operandi.time.set frame:0");
    ok(&mut e, &format!("operandi.key.set channels:{elbow}:rot.Z"));
    ok(&mut e, &format!("operandi.time.set frame:{second}"));
    let mut transform = e.scene.item(elbow).unwrap().transform.clone();
    transform.rotation.z = 140f64.to_radians();
    e.dispatch(Command::ItemTransform {
        item: elbow,
        transform,
    })
    .unwrap();
    ok(&mut e, &format!("operandi.key.set channels:{elbow}:rot.Z"));
    // The hard stop: the bend is still speeding up when it ends.
    ok(
        &mut e,
        &format!("operandi.key.select keys:{elbow}:rot.Z@{second}"),
    );
    let slope = 2. * 140f64.to_radians() / second as f64;
    ok(&mut e, "operandi.key.break");
    ok(
        &mut e,
        &format!("operandi.key.handle side:in slope:{slope}"),
    );
    ok(&mut e, "operandi.key.select mode:clear");
    // What the demo shows, frame by frame.
    for frame in (0..=second + 12).step_by(2) {
        ok(&mut e, &format!("operandi.time.set frame:{frame}"));
        let q = query(&e);
        println!(
            "frame {frame:3}: bicep {:.3}  tricep {:.3}",
            q["muscles"][0]["fatness"].as_f64().unwrap(),
            q["muscles"][1]["fatness"].as_f64().unwrap()
        );
    }
    ok(&mut e, "operandi.time.set frame:0");
    assert!(statuses(&e, arm).iter().all(|s| *s == OpStatus::Ok));
    persistence::save(std::path::Path::new(&path), &e.scene).unwrap();
    println!("saved {path}");
}

// ------------------------------------------------- body muscles (part C)

fn muscle_row(q: &Value, name: &str) -> Value {
    q["muscles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == name)
        .unwrap_or_else(|| panic!("no {name}"))
        .clone()
}

fn point(v: &Value) -> DVec3 {
    DVec3::new(
        v[0].as_f64().unwrap(),
        v[1].as_f64().unwrap(),
        v[2].as_f64().unwrap(),
    )
}

fn fatness_of(e: &Editor, name: &str) -> f64 {
    muscle_row(&query(e), name)["fatness"].as_f64().unwrap()
}

const BODY: [&str; 15] = [
    "Bicep",
    "Tricep",
    "Forearm_Top",
    "Forearm_Under",
    "Thigh_Front",
    "Thigh_Back",
    "Calf",
    "Pectoral",
    // MU-100 (stage 3).
    "Deltoid",
    "Trapezius",
    "Lat",
    "Glute",
    "Abs",
    "Neck",
    "Jaw",
];

/// Both sides of every muscle in [`BODY`].
const BODY_COUNT: usize = 2 * BODY.len();

#[test]
fn mu80_add_body_muscles_on_a_bound_acs3_biped() {
    let (mut e, root, mesh) = bound_biped();
    let steps = e.history.undo.len();
    let items = e.scene.items.len();
    ok(
        &mut e,
        &format!("operandi.muscle.addBodyMuscles rig:{root}"),
    );
    assert_eq!(e.history.undo.len(), steps + 1, "one undo step");
    let q = query(&e);
    assert_eq!(q["muscles"].as_array().unwrap().len(), BODY_COUNT);
    // MU-81: all in the rig's Muscles group, all pushing the bound mesh.
    let group = e
        .scene
        .items
        .iter()
        .find(|i| i.parent == Some(root) && i.name == muscle_commands::MUSCLES_GROUP)
        .expect("a Muscles group")
        .id;
    let in_group = e
        .scene
        .items
        .iter()
        .filter(|i| i.parent == Some(group) && muscle::is_muscle(i))
        .count();
    assert_eq!(in_group, BODY_COUNT);
    assert_eq!(q["skins"][0]["item"], mesh);
    assert_eq!(
        q["skins"][0]["muscles"].as_array().unwrap().len(),
        BODY_COUNT
    );
    for name in BODY {
        let (l, r) = (
            muscle_row(&q, &format!("{name}_L")),
            muscle_row(&q, &format!("{name}_R")),
        );
        // Left and right mirror each other, at rest fatness.
        for end in ["start", "end"] {
            let (a, b) = (point(&l[end]), point(&r[end]));
            assert!(
                a.distance(DVec3::new(-b.x, b.y, b.z)) < 1e-6,
                "{name} {end}: {a} vs {b}"
            );
            // Under the skin: inside the body the rig was bound to.
            assert!(
                a.x.abs() < 0.8 && (0. ..1.8).contains(&a.y) && a.z.abs() < 0.2,
                "{name} {end} at {a}"
            );
        }
        assert!(
            point(&l["start"]).x.abs() > 0.02,
            "{name} is off the middle"
        );
        near(l["fatness"].as_f64().unwrap(), 1.);
        // MU-110: a rig's muscles collide.
        assert_eq!(l["values"]["collide"], true, "{name}");
        // A sensible muscle: longer than it is fat.
        let length = point(&l["start"]).distance(point(&l["end"]));
        let radius = l["values"]["radius"].as_f64().unwrap();
        assert!(length > 3. * radius, "{name}: {length} long, {radius} fat");
    }
    // Run again: nothing new, no undo step.
    ok(
        &mut e,
        &format!("operandi.muscle.addBodyMuscles rig:{root}"),
    );
    assert_eq!(e.history.undo.len(), steps + 1);
    assert_eq!(query(&e), q);
    // Each new muscle answers to the joint it crosses: some turn of that
    // joint fattens it. The leg turns by its FK controllers (it starts in
    // IK, where the shin follows the foot).
    ok(&mut e, "operandi.acs.context context:animate");
    ok(&mut e, "operandi.acs.ikfk limb:leg.L to:fk match:false");
    let rig = e.scene.character_rigs().last().unwrap().clone();
    let most = |e: &mut Editor, role: &str, name: &str| {
        let joint = drive(&rig, role);
        let mut best = (0., 0, 0.);
        for axis in 0..3 {
            for angle in [0.9, -0.9] {
                e.scene.item_mut(joint).unwrap().transform.rotation[axis] += angle;
                let fat = fatness_of(e, name);
                if fat > best.0 {
                    best = (fat, axis, angle);
                }
                e.scene.item_mut(joint).unwrap().transform.rotation[axis] -= angle;
            }
        }
        best
    };
    for (role, name) in [
        ("arm.L.hand", "Forearm_Top_L"),
        ("arm.L.hand", "Forearm_Under_L"),
        ("leg.L.shin", "Thigh_Back_L"),
        ("leg.L.shin", "Thigh_Front_L"),
        ("leg.L.foot", "Calf_L"),
        ("arm.L.arm", "Pectoral_L"),
        // MU-103 (stage 3).
        ("arm.L.arm", "Deltoid_L"),
        ("shoulder.L.base", "Trapezius_L"),
        ("arm.L.arm", "Lat_L"),
        ("leg.L.thigh", "Glute_L"),
        ("spine.C.chest", "Abs_L"),
        ("head.C.base", "Neck_L"),
        ("jaw.C.main", "Jaw_L"),
    ] {
        let (fat, ..) = most(&mut e, role, name);
        assert!(fat > 1.025, "{name} only reaches {fat} when {role} turns");
    }
    // What fattens one side of a limb thins the other.
    for (role, a, b) in [
        ("arm.L.hand", "Forearm_Top_L", "Forearm_Under_L"),
        ("leg.L.shin", "Thigh_Back_L", "Thigh_Front_L"),
    ] {
        let (_, axis, angle) = most(&mut e, role, a);
        let joint = drive(&rig, role);
        e.scene.item_mut(joint).unwrap().transform.rotation[axis] += angle;
        assert!(fatness_of(&e, b) < 0.995, "{b} with {a} flexed");
        // The other side of the body doesn't notice.
        near(fatness_of(&e, &a.replace("_L", "_R")), 1.);
        e.scene.item_mut(joint).unwrap().transform.rotation[axis] -= angle;
    }
    // Undo takes all of it away (after the leg's switch to FK).
    e.dispatch(Command::Undo).unwrap();
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene.items.len(), items);
    assert!(muscle::push_op(&e.scene, mesh).is_none());
}

#[test]
fn mu80_sizes_follow_the_rigs_size() {
    let radius_of = |height: f64| {
        let mut e = Editor::default();
        ok(&mut e, &format!("operandi.acs.rigAdd height:{height}"));
        ok(&mut e, "operandi.acs.build");
        ok(&mut e, "operandi.muscle.addBodyMuscles");
        let q = query(&e);
        let row = muscle_row(&q, "Thigh_Front_L");
        (
            row["values"]["radius"].as_f64().unwrap(),
            point(&row["start"]).distance(point(&row["end"])),
        )
    };
    let (tall, small) = (radius_of(1.8), radius_of(0.9));
    near(tall.0, small.0 * 2.);
    assert!((tall.1 - small.1 * 2.).abs() < 1e-6);
}

#[test]
fn mu81_body_muscles_add_only_what_is_missing() {
    let (mut e, root, _) = bound_biped();
    ok(&mut e, &format!("operandi.muscle.addArmMuscles rig:{root}"));
    let arms: Vec<(String, u64)> = e
        .scene
        .items
        .iter()
        .filter(|i| muscle::is_muscle(i))
        .map(|i| (i.name.clone(), i.id))
        .collect();
    assert_eq!(arms.len(), 4);
    let steps = e.history.undo.len();
    ok(
        &mut e,
        &format!("operandi.muscle.addBodyMuscles rig:{root}"),
    );
    assert_eq!(e.history.undo.len(), steps + 1);
    let all: Vec<(String, u64)> = e
        .scene
        .items
        .iter()
        .filter(|i| muscle::is_muscle(i))
        .map(|i| (i.name.clone(), i.id))
        .collect();
    assert_eq!(all.len(), BODY_COUNT);
    // The arm muscles are the ones that were there, not doubles.
    for arm in &arms {
        assert_eq!(all.iter().filter(|m| m.0 == arm.0).count(), 1);
        assert!(all.contains(arm));
    }
    assert_eq!(
        query(&e)["skins"][0]["muscles"].as_array().unwrap().len(),
        BODY_COUNT
    );
    // Needs an ACS3 Biped with its skeleton.
    let mut bare = Editor::default();
    ok(&mut bare, "operandi.acs.rigAdd");
    assert!(err(&mut bare, "operandi.muscle.addBodyMuscles").contains("Build the skeleton"));
    assert_eq!(
        bare.scene
            .items
            .iter()
            .filter(|i| i.name == "Muscles")
            .count(),
        0
    );
}

#[test]
fn mu82_mirror_makes_then_updates_a_free_muscles_twin() {
    let mut e = Editor::default();
    let locator = |e: &mut Editor, name: &str, at: DVec3| {
        let id = e.scene.add_group_locator_named(Some(name.into())).unwrap();
        e.scene.item_mut(id).unwrap().transform.translation = at;
        id
    };
    let a = locator(&mut e, "Top", DVec3::new(0.2, 1., 0.1));
    let b = locator(&mut e, "Bottom", DVec3::new(0.3, 0.6, 0.));
    ok(&mut e, &format!("operandi.muscle.add start:{a} end:{b}"));
    let m = last(&e);
    set(
        &mut e,
        m,
        MUSCLE_OP,
        json!({"radius": 0.05, "tension": 0.25}),
    );
    let (steps, items) = (e.history.undo.len(), e.scene.items.len());
    pick(&mut e, &[m]);
    ok(&mut e, "operandi.muscle.mirror");
    assert_eq!(e.history.undo.len(), steps + 1, "one undo step");
    // A twin and its two anchors.
    assert_eq!(e.scene.items.len(), items + 3);
    let twin = e
        .scene
        .items
        .iter()
        .find(|i| i.name == "Muscle Mirror")
        .expect("the twin")
        .id;
    let world = |e: &Editor, id: u64| e.scene.world_matrix(id).unwrap().w_axis.truncate();
    let check = |e: &Editor| {
        let (v, t) = (values(e, m), values(e, twin));
        for (mine, theirs) in [(v.start, t.start), (v.end, t.end)] {
            assert_ne!(mine, theirs);
            let (p, q) = (world(e, mine), world(e, theirs));
            assert!(p.distance(DVec3::new(-q.x, q.y, q.z)) < 1e-9, "{p} vs {q}");
        }
        assert_eq!(
            MuscleValues {
                start: v.start,
                end: v.end,
                ..t
            },
            v
        );
    };
    check(&e);
    assert_eq!(shown(&e, twin).vertices.len(), shown(&e, m).vertices.len());
    // Change the muscle and move an end: mirroring again updates the twin
    // and makes nothing new.
    set(&mut e, m, MUSCLE_OP, json!({"radius": 0.02, "bulge": 0.5}));
    e.scene.item_mut(a).unwrap().transform.translation = DVec3::new(0.4, 1.1, 0.);
    let items = e.scene.items.len();
    ok(&mut e, &format!("operandi.muscle.mirror item:{m}"));
    assert_eq!(e.scene.items.len(), items);
    check(&e);
    // Mirroring the twin comes back to the muscle itself.
    ok(&mut e, &format!("operandi.muscle.mirror item:{twin}"));
    assert_eq!(e.scene.items.len(), items);
    check(&e);
    // Nothing changed: no undo step.
    let steps = e.history.undo.len();
    ok(&mut e, &format!("operandi.muscle.mirror item:{m}"));
    assert_eq!(e.history.undo.len(), steps);
    // Not a muscle, nothing picked.
    assert!(err(&mut e, &format!("operandi.muscle.mirror item:{a}")).contains("isn't a muscle"));
    pick(&mut e, &[a]);
    assert!(err(&mut e, "operandi.muscle.mirror").contains("Select a muscle"));
}

#[test]
fn mu82_mirror_on_a_rig_uses_the_other_sides_joints() {
    let (mut e, root, mesh) = bound_biped();
    ok(&mut e, &format!("operandi.muscle.addArmMuscles rig:{root}"));
    let rig = e.scene.character_rigs().last().unwrap().clone();
    let id_of =
        |e: &Editor, name: &str| e.scene.items.iter().find(|i| i.name == name).map(|i| i.id);
    let (left, right) = (id_of(&e, "Bicep_L").unwrap(), id_of(&e, "Bicep_R").unwrap());
    // Reshape the left bicep, then mirror: the right one follows, and
    // nothing new is made.
    set(
        &mut e,
        left,
        MUSCLE_OP,
        json!({"radius": 0.05, "jiggle": 0.4}),
    );
    let start = values(&e, left).start;
    e.scene.item_mut(start).unwrap().transform.translation.y += 0.03;
    let items = e.scene.items.len();
    ok(&mut e, &format!("operandi.muscle.mirror item:{left}"));
    assert_eq!(e.scene.items.len(), items);
    let q = query(&e);
    let (l, r) = (muscle_row(&q, "Bicep_L"), muscle_row(&q, "Bicep_R"));
    for end in ["start", "end"] {
        let (a, b) = (point(&l[end]), point(&r[end]));
        assert!(a.distance(DVec3::new(-b.x, b.y, b.z)) < 1e-6, "{a} vs {b}");
    }
    let (lv, rv) = (values(&e, left), values(&e, right));
    assert_eq!(
        (rv.radius, rv.jiggle, rv.rest_length),
        (0.05, 0.4, lv.rest_length)
    );
    // A hand-made muscle straight between rig joints, chest to left arm:
    // its twin runs from the same chest joint to the right arm, with no
    // new anchors, and pushes the same mesh.
    let (chest, arm_l, arm_r) = (
        rig.joint("spine.C.chest").unwrap(),
        rig.joint("arm.L.arm").unwrap(),
        rig.joint("arm.R.arm").unwrap(),
    );
    ok(
        &mut e,
        &format!("operandi.muscle.add start:{chest} end:{arm_l}"),
    );
    let lat = last(&e);
    e.scene.item_mut(lat).unwrap().name = "Lat_L".into();
    ok(
        &mut e,
        &format!("operandi.muscle.attach item:{mesh} muscles:{lat}"),
    );
    let items = e.scene.items.len();
    // Mirrored from Animate, mid-pose: the setup pose is what is mirrored.
    ok(&mut e, "operandi.acs.context context:animate");
    e.scene.item_mut(arm_l).unwrap().transform.rotation.z = 0.7;
    ok(&mut e, &format!("operandi.muscle.mirror item:{lat}"));
    e.scene.item_mut(arm_l).unwrap().transform.rotation.z = 0.;
    assert_eq!(e.scene.items.len(), items + 1);
    let twin = id_of(&e, "Lat_R").expect("Lat_R");
    let tv = values(&e, twin);
    assert_eq!((tv.start, tv.end), (chest, arm_r));
    near(tv.rest_length, values(&e, lat).rest_length);
    let pushed = muscle::push_op(&e.scene, mesh).unwrap().1.muscles;
    assert!(pushed.contains(&twin));
    // One undo takes the twin away again.
    e.dispatch(Command::Undo).unwrap();
    assert!(id_of(&e, "Lat_R").is_none());
    // A muscle along the middle has no other side.
    let tip = rig.joint("spine.C.chestTip").unwrap();
    ok(
        &mut e,
        &format!("operandi.muscle.add start:{chest} end:{tip}"),
    );
    let mid = last(&e);
    assert!(err(&mut e, &format!("operandi.muscle.mirror item:{mid}")).contains("middle"));
}

/// Mac QA, part C step 7: with the left elbow keyed bent and that frame
/// showing, muscles are still placed, measured and mirrored in the setup
/// pose, and the scene is left in the mode and pose it was in.
#[test]
fn mu80_mu82_keyed_poses_dont_move_where_muscles_go() {
    let (mut posed, root, _) = bound_biped();
    let (mut plain, plain_root, _) = bound_biped();
    let rig = posed.scene.character_rigs().last().unwrap().clone();
    let fore = drive(&rig, "arm.L.forearm");
    ok(&mut posed, "operandi.acs.context context:animate");
    ok(
        &mut posed,
        &format!("operandi.key.set channels:{fore}:rot.Y"),
    );
    ok(&mut posed, "operandi.time.set frame:20");
    let mut transform = posed.scene.item(fore).unwrap().transform.clone();
    transform.rotation.y += 1.3;
    posed
        .dispatch(Command::ItemTransform {
            item: fore,
            transform,
        })
        .unwrap();
    ok(
        &mut posed,
        &format!("operandi.key.set channels:{fore}:rot.Y"),
    );
    let bent = posed.scene.item(fore).unwrap().transform.rotation.y;
    // Added on the bent frame: the same muscles as on an unposed rig.
    ok(
        &mut posed,
        &format!("operandi.muscle.addBodyMuscles rig:{root}"),
    );
    ok(
        &mut plain,
        &format!("operandi.muscle.addBodyMuscles rig:{plain_root}"),
    );
    assert!(!posed.scene.animation.setup);
    assert_eq!(posed.scene.item(fore).unwrap().transform.rotation.y, bent);
    let id_of = |e: &Editor, name: &str| e.scene.items.iter().find(|i| i.name == name).unwrap().id;
    for name in ["Bicep_L", "Tricep_L", "Bicep_R", "Calf_L"] {
        let (a, b) = (
            values(&posed, id_of(&posed, name)),
            values(&plain, id_of(&plain, name)),
        );
        near(a.rest_length, b.rest_length);
        for end in ["Start", "End"] {
            let anchor = format!("{name} {end}");
            let (p, q) = (
                posed.scene.item(id_of(&posed, &anchor)).unwrap(),
                plain.scene.item(id_of(&plain, &anchor)).unwrap(),
            );
            assert!(
                p.transform.translation.distance(q.transform.translation) < 1e-9,
                "{anchor}"
            );
        }
    }
    // Showing the bent frame, the left bicep is flexed and the right isn't.
    assert!(fatness_of(&posed, "Bicep_L") > 1.02);
    near(fatness_of(&posed, "Bicep_R"), 1.);
    // Mirror the left bicep there: the right one stays where it was (the
    // mirror of the left's setup pose), not at the mirror of the bent arm.
    let (left, right) = (id_of(&posed, "Bicep_L"), id_of(&posed, "Bicep_R"));
    let end_r = id_of(&posed, "Bicep_R End");
    let was = posed.scene.item(end_r).unwrap().transform.translation;
    set(&mut posed, left, MUSCLE_OP, json!({"radius": 0.04}));
    ok(&mut posed, &format!("operandi.muscle.mirror item:{left}"));
    assert_eq!(values(&posed, right).radius, 0.04);
    let now = posed.scene.item(end_r).unwrap().transform.translation;
    assert!(now.distance(was) < 1e-9, "{now} vs {was}");
    near(fatness_of(&posed, "Bicep_R"), 1.);
    // Undo leaves the frame, the pose and the mode alone.
    posed.dispatch(Command::Undo).unwrap();
    assert!(!posed.scene.animation.setup);
    assert_eq!(posed.scene.item(fore).unwrap().transform.rotation.y, bent);
    assert_ne!(values(&posed, right).radius, 0.04);
}

#[test]
fn mu82_names_swap_sides() {
    use operandi_core::muscle_rig::other_side;
    assert_eq!(other_side("Bicep_L").as_deref(), Some("Bicep_R"));
    assert_eq!(
        other_side("Bicep_R Start").as_deref(),
        Some("Bicep_L Start")
    );
    assert_eq!(
        other_side("Forearm_Top_L").as_deref(),
        Some("Forearm_Top_R")
    );
    assert_eq!(other_side("Thigh_Left"), None);
    assert_eq!(other_side("Muscle"), None);
}

/// A bound biped with the body muscles jiggling, the left elbow keyed
/// from frame 0 to 12, at frame 8 (the body demo, small).
fn jiggling_biped() -> (Editor, u64) {
    // A body of 6 x 6 x 2 polygons a side, so pushes have points to move.
    let body = primitive::segmented_cube(
        DVec3::new(0., 0.9, 0.),
        DVec3::new(1.6, 1.8, 0.4),
        [6, 6, 2],
    )
    .unwrap();
    let (mut e, root, mesh) = bound_biped_of(body);
    ok(
        &mut e,
        &format!("operandi.muscle.addBodyMuscles rig:{root}"),
    );
    let muscles: Vec<u64> = e
        .scene
        .items
        .iter()
        .filter(|i| muscle::is_muscle(i))
        .map(|i| i.id)
        .collect();
    for m in muscles {
        set(
            &mut e,
            m,
            MUSCLE_OP,
            json!({"jiggle": 0.6, "stiffness": 0.2}),
        );
    }
    ok(&mut e, "operandi.acs.context context:animate");
    let rig = e.scene.character_rigs().last().unwrap().clone();
    let fore = drive(&rig, "arm.L.forearm");
    let channel = format!("{fore}:rot.Z");
    ok(&mut e, "operandi.time.set frame:0");
    ok(&mut e, &format!("operandi.key.set channels:{channel}"));
    ok(&mut e, "operandi.time.set frame:12");
    let mut transform = e.scene.item(fore).unwrap().transform.clone();
    transform.rotation.z += 1.5;
    e.dispatch(Command::ItemTransform {
        item: fore,
        transform,
    })
    .unwrap();
    ok(&mut e, &format!("operandi.key.set channels:{channel}"));
    ok(&mut e, "operandi.time.set frame:8");
    (e, mesh)
}

/// Muscle demo speed: nothing changed, nothing runs again. The view
/// (with the skinned mesh selected on in a component mode, MSS-31), the
/// Mesh Stack panel's statuses and picking all read the stacks on the
/// same rigged scene, so asking again reuses every result. Before, the
/// panel and the stack view asked on the unposed document: each frame
/// ran the skin's steps twice, and with background evaluation each run
/// woke the view for another frame, forever.
#[test]
fn mu84_an_idle_view_runs_no_step_again() {
    let (mut e, mesh) = jiggling_biped();
    e.scene.selection.mode = Mode::Polygon;
    e.scene.selection.item = Some(mesh);
    let muscle = e
        .scene
        .items
        .iter()
        .find(|i| i.name == "Bicep_L")
        .unwrap()
        .id;
    let display = evaluate::Purpose::Display { base_edit: None };
    let frame = |e: &Editor| {
        let shown = e.evaluated(display).into_owned();
        e.stack_result(mesh).expect("the skin's result");
        e.stack_result(muscle).expect("the muscle's result");
        e.evaluated(evaluate::Purpose::Pick);
        shown
    };
    let first = frame(&e);
    let runs = e.mesh_stack.op_runs();
    for _ in 0..3 {
        assert_eq!(frame(&e), first);
    }
    assert_eq!(e.mesh_stack.op_runs(), runs, "an idle frame ran steps");
    // The panel shows the result the view draws: posed, pushed.
    let shown = first.item(mesh).unwrap().mesh.vertices.clone();
    assert_eq!(e.stack_result(mesh).unwrap().mesh.vertices, shown);
    assert_ne!(shown, e.scene.item(mesh).unwrap().mesh.vertices);

    // With background evaluation (the app), once the results are in,
    // frames start no more work.
    e.mesh_stack.set_background(true, None);
    frame(&e);
    e.mesh_stack.wait();
    let runs = e.mesh_stack.op_runs();
    for _ in 0..3 {
        frame(&e);
        e.mesh_stack.wait();
    }
    assert_eq!(e.mesh_stack.op_runs(), runs, "background work while idle");
}

/// Muscle demo speed: the jiggle memo never changes an answer (MU-31).
/// A frame reached by playing, by jumping, after a hand move that's
/// undone, or in a fresh session looks the same, bit for bit.
#[test]
fn mu84_remembered_jiggle_looks_the_same_however_you_get_there() {
    let display = evaluate::Purpose::Display { base_edit: None };
    let (mut played, _) = jiggling_biped();
    let (fresh, _) = jiggling_biped();
    let at8 = fresh.evaluated(display).into_owned();
    for f in 0..=8 {
        ok(&mut played, &format!("operandi.time.set frame:{f}"));
        played.evaluated(display);
    }
    assert_eq!(played.evaluated(display).into_owned(), at8);
    // A hand move on a value no key drives changes the whole window;
    // moving it back gives the same frame again.
    let rig = played.scene.character_rigs().last().unwrap().clone();
    let upper = drive(&rig, "arm.L.arm");
    let was = played.scene.item(upper).unwrap().transform.rotation.x;
    played.scene.item_mut(upper).unwrap().transform.rotation.x = was + 0.4;
    let moved = played.evaluated(display).into_owned();
    assert_ne!(moved, at8);
    played.scene.item_mut(upper).unwrap().transform.rotation.x = was;
    assert_eq!(played.evaluated(display).into_owned(), at8);
}

/// MU-83: writes the second demo scene: an ACS3 Biped with a stand-in
/// body of capsules bound to it, the full set of body muscles with
/// Jiggle on, and a one-second flex (both elbows and both knees fold
/// and stop hard).
/// Run: `OPERANDI_MUSCLE_DEMO=/path/Muscle-Demo-Body.opscene cargo test
/// --locked --workspace -- muscle::mu83 --ignored --nocapture`
#[test]
#[ignore = "writes the demo scene; needs OPERANDI_MUSCLE_DEMO"]
fn mu83_build_the_body_demo_scene() {
    let path = std::env::var("OPERANDI_MUSCLE_DEMO").expect("OPERANDI_MUSCLE_DEMO=<file.opscene>");
    let mut e = Editor::default();
    ok(&mut e, "operandi.acs.rigAdd height:1.8");
    let root = e.scene.character_rigs().last().unwrap().root;
    ok(&mut e, "operandi.acs.build");
    let rig = e.scene.character_rigs().last().unwrap().clone();
    let at = |e: &Editor, role: &str| {
        e.scene
            .world_matrix(rig.joint(role).unwrap_or_else(|| panic!("no {role}")))
            .unwrap()
            .w_axis
            .truncate()
    };
    // A capsule of skin around each bone, dense enough to show a bulge.
    let mut skins = Vec::new();
    let mut limb = |e: &mut Editor, name: &str, from: &str, to: &str, radius: f64| {
        let (a, b) = (at(e, from), at(e, to));
        let half = (b - a).length() * 0.5 + radius * 0.6;
        let mut mesh = shapes::capsule_geometry(&shapes::CapsuleParameters {
            position: DVec3::ZERO,
            radius: DVec3::new(half, radius, radius),
            sides: 28,
            segments: 36,
            end_segments: 5,
            end_size: radius,
            axis: 0,
            ..Default::default()
        })
        .unwrap();
        let turn = glam::DQuat::from_rotation_arc(DVec3::X, (b - a).normalize());
        for v in &mut mesh.vertices {
            *v = (a + b) * 0.5 + turn * *v;
        }
        e.scene.new_mesh_named(Some(name.into())).unwrap();
        let id = last(e);
        e.scene.item_mut(id).unwrap().mesh = mesh.into();
        skins.push(id);
    };
    limb(&mut e, "Torso", "spine.C.root", "neck.C.seg1", 0.15);
    for s in ["L", "R"] {
        let r = |role: &str| role.replace("{s}", s);
        limb(
            &mut e,
            &r("UpperArm_{s}"),
            &r("arm.{s}.arm"),
            &r("arm.{s}.forearm"),
            0.05,
        );
        limb(
            &mut e,
            &r("Forearm_{s}"),
            &r("arm.{s}.forearm"),
            &r("arm.{s}.hand"),
            0.04,
        );
        limb(
            &mut e,
            &r("Thigh_{s}"),
            &r("leg.{s}.thigh"),
            &r("leg.{s}.shin"),
            0.085,
        );
        limb(
            &mut e,
            &r("Shin_{s}"),
            &r("leg.{s}.shin"),
            &r("leg.{s}.foot"),
            0.06,
        );
    }
    let list = skins
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    ok(
        &mut e,
        &format!("operandi.acs.bind rig:{root} items:{list} type:distance"),
    );
    // The flex poses the limbs by their FK controllers: the legs' IK
    // (ACS3's default) is turned off, as in `bound_biped`.
    for p in e.scene.animation.rig.pieces.iter_mut() {
        if p.kind == ik::TWO_BONE {
            p.set("blend", 0.).unwrap();
        } else if p.kind == "rotation" {
            p.set("influence", 0.).unwrap();
        }
    }
    ok(
        &mut e,
        &format!("operandi.muscle.addBodyMuscles rig:{root}"),
    );
    let muscles: Vec<u64> = e
        .scene
        .items
        .iter()
        .filter(|i| muscle::is_muscle(i))
        .map(|i| i.id)
        .collect();
    assert_eq!(muscles.len(), BODY_COUNT);
    for &m in &muscles {
        set(
            &mut e,
            m,
            MUSCLE_OP,
            json!({"jiggle": 0.6, "stiffness": 0.2, "damping": 0.15}),
        );
    }
    ok(&mut e, "operandi.acs.context context:animate");
    // The flex: elbows fold the hands forward and knees fold the feet
    // back, from the rest pose at frame 0 to folded one second later.
    let second = e.scene.time.rate.as_f64().round() as i64;
    let forward = e.scene.world_matrix(root).unwrap().z_axis.truncate();
    for (role, tip, name, angle, way) in [
        ("arm.L.forearm", "arm.L.hand", "Bicep_L", 2.0f64, 1.),
        ("arm.R.forearm", "arm.R.hand", "Bicep_R", 2.0, 1.),
        ("leg.L.shin", "leg.L.foot", "Thigh_Back_L", 1.1, -1.),
        ("leg.R.shin", "leg.R.foot", "Thigh_Back_R", 1.1, -1.),
    ] {
        let joint = drive(&rig, role);
        let tip = rig.joint(tip).unwrap();
        let reach = |e: &Editor| {
            let s = e.evaluated(evaluate::Purpose::Final);
            s.world_matrix(tip).unwrap().w_axis.truncate().dot(forward) * way
        };
        // A joint's rest rotation isn't zero: turn from where it is.
        let rest = e.scene.item(joint).unwrap().transform.rotation;
        let mut best = (f64::MIN, 0, 0.);
        for axis in 0..3 {
            for turn in [angle, -angle] {
                e.scene.item_mut(joint).unwrap().transform.rotation[axis] = rest[axis] + turn;
                let far = reach(&e);
                if far > best.0 {
                    best = (far, axis, rest[axis] + turn);
                }
                e.scene.item_mut(joint).unwrap().transform.rotation[axis] = rest[axis];
            }
        }
        let channel = format!("{joint}:rot.{}", ["X", "Y", "Z"][best.1]);
        ok(&mut e, "operandi.time.set frame:0");
        ok(&mut e, &format!("operandi.key.set channels:{channel}"));
        ok(&mut e, &format!("operandi.time.set frame:{second}"));
        let mut transform = e.scene.item(joint).unwrap().transform.clone();
        transform.rotation[best.1] = best.2;
        e.dispatch(Command::ItemTransform {
            item: joint,
            transform,
        })
        .unwrap();
        ok(&mut e, &format!("operandi.key.set channels:{channel}"));
        // The hard stop: still speeding up when it ends.
        ok(
            &mut e,
            &format!("operandi.key.select keys:{channel}@{second}"),
        );
        ok(&mut e, "operandi.key.break");
        ok(
            &mut e,
            &format!(
                "operandi.key.handle side:in slope:{}",
                2. * (best.2 - rest[best.1]) / second as f64
            ),
        );
        ok(&mut e, "operandi.key.select mode:clear");
        println!("{role}: {name} reaches {:.3}", fatness_of(&e, name));
        assert!(
            fatness_of(&e, name) > 1.02,
            "{name} fattens as {role} folds"
        );
    }
    for frame in (0..=second + 12).step_by(4) {
        ok(&mut e, &format!("operandi.time.set frame:{frame}"));
        println!(
            "frame {frame:3}: bicep {:.3}  tricep {:.3}  thigh back {:.3}  thigh front {:.3}",
            fatness_of(&e, "Bicep_L"),
            fatness_of(&e, "Tricep_L"),
            fatness_of(&e, "Thigh_Back_L"),
            fatness_of(&e, "Thigh_Front_L"),
        );
    }
    ok(&mut e, "operandi.time.set frame:0");
    for &skin in &skins {
        assert!(statuses(&e, skin).iter().all(|s| *s == OpStatus::Ok));
    }
    persistence::save(std::path::Path::new(&path), &e.scene).unwrap();
    println!("saved {path}");
}

/// How long the body demo (MU-83) takes to evaluate for the view: the
/// same frame again (idle), the next frame (playback) and a controller
/// turned a little (a drag), drawn as the app draws (inside the live
/// jiggle's frame, MU-71) with stacks evaluated on this thread.
/// Run: `OPERANDI_MUSCLE_DEMO=/path/Muscle-Demo-Body.opscene cargo test
/// --release --locked --workspace -- muscle::mu83_demo_speed_probe --ignored --nocapture`
#[test]
#[ignore = "timing probe; needs OPERANDI_MUSCLE_DEMO"]
fn mu83_demo_speed_probe() {
    let path = std::env::var("OPERANDI_MUSCLE_DEMO").expect("OPERANDI_MUSCLE_DEMO=<file.opscene>");
    let mut e = Editor {
        scene: persistence::load(std::path::Path::new(&path)).unwrap(),
        ..Default::default()
    };
    let display = evaluate::Purpose::Display { base_edit: None };
    let mut live = muscle::LiveJiggle::default();
    let mut view = |e: &Editor| {
        let t = std::time::Instant::now();
        let shown = live.frame(1. / 60., e.scene.time.current, || {
            e.evaluated(display).into_owned()
        });
        std::hint::black_box(shown);
        t.elapsed().as_secs_f64() * 1e3
    };
    let ms = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    ok(&mut e, "operandi.time.set frame:12");
    let first = view(&e);
    let runs = e.mesh_stack.op_runs();
    let idle: Vec<f64> = (0..10).map(|_| view(&e)).collect();
    let idle_runs = e.mesh_stack.op_runs() - runs;
    let mut play = Vec::new();
    for f in 13..37 {
        ok(&mut e, &format!("operandi.time.set frame:{f}"));
        play.push(view(&e));
    }
    let rig = e.scene.character_rigs().last().unwrap().clone();
    let fore = drive(&rig, "arm.L.forearm");
    let mut drag = Vec::new();
    for n in 0..20 {
        e.scene.item_mut(fore).unwrap().transform.rotation.x += 0.01 * (n % 3) as f64;
        drag.push(view(&e));
    }
    println!(
        "first {first:.1} ms · idle {:.1} ms ({idle_runs} steps run) · playback {:.1} ms · drag {:.1} ms",
        ms(&idle),
        ms(&play),
        ms(&drag)
    );
}

// ------------------------------------------------- stage 3: Peak (part C)

#[test]
fn mu120_peak_moves_the_fattest_part_and_old_scenes_keep_the_middle() {
    let (mut a, m) = arm_with_muscle();
    assert_eq!(values(&a.e, m).peak, muscle::PEAK_MIDDLE);
    set(&mut a.e, m, MUSCLE_OP, json!({"peak": 0.75}));
    let mesh = shown(&a.e, m);
    // Ring 9 of 12 is three quarters of the way along: now the fattest.
    near(ring_radius(&mesh, 12, 9), 0.035);
    for ring in (1..=11).filter(|r| *r != 9) {
        assert!(
            ring_radius(&mesh, 12, ring) < 0.035,
            "ring {ring} is as fat as the peak"
        );
    }
    // The belly runs up to the peak and down again.
    assert!(ring_radius(&mesh, 12, 3) < ring_radius(&mesh, 12, 6));
    assert!(ring_radius(&mesh, 12, 6) < ring_radius(&mesh, 12, 9));
    assert!(ring_radius(&mesh, 12, 11) < ring_radius(&mesh, 12, 10));
    // Out of range is refused.
    let mut too_far = serde_json::to_value(values(&a.e, m)).unwrap();
    too_far["peak"] = 0.95.into();
    assert!(muscle::parse_muscle(&too_far).is_err());
    // A Muscle step saved before Peak and Collide reads as the middle,
    // not colliding (MU-110, MU-120).
    let mut old = serde_json::to_value(MuscleValues::default()).unwrap();
    old.as_object_mut().unwrap().remove("peak");
    old.as_object_mut().unwrap().remove("collide");
    let read = muscle::parse_muscle(&old).unwrap();
    assert_eq!(read, MuscleValues::default());
    assert!(!read.collide);
}

#[test]
fn mu121_the_skin_swells_most_over_the_peak() {
    let (mut a, m) = arm_with_muscle();
    // Inside the muscle, three quarters of the way along.
    let at = DVec3::new(0.15, 0.015, 0.);
    let skin_id = skin_mesh(&mut a, &[at], false);
    pick(&mut a.e, &[m, skin_id]);
    ok(&mut a.e, "operandi.muscle.attach");
    set(&mut a.e, m, MUSCLE_OP, json!({"tension": 0.4}));
    let middle_peak = shown(&a.e, skin_id).vertices[P].y - at.y;
    set(&mut a.e, m, MUSCLE_OP, json!({"peak": 0.75}));
    let there = shown(&a.e, skin_id).vertices[P].y - at.y;
    // The whole gain of the peak's radius, more than before.
    near(there, 0.035 * 0.4);
    assert!(there > middle_peak + 1e-4, "{there} vs {middle_peak}");
}

// --------------------------------------------- stage 3: collisions (part B)

/// A second muscle on the arm, parallel to the first and `above` it,
/// between two locators of its own.
fn second_muscle(a: &mut Arm, above: f64) -> u64 {
    a.e.scene.select_item(None);
    ok(&mut a.e, "operandi.muscle.add");
    let m = last(&a.e);
    let v = values(&a.e, m);
    for (end, x) in [(v.start, -0.3), (v.end, 0.3)] {
        a.e.scene.item_mut(end).unwrap().transform.translation = DVec3::new(x, above, 0.);
    }
    ok(&mut a.e, &format!("operandi.muscle.setRest items:{m}"));
    m
}

fn highest(mesh: &Mesh) -> f64 {
    mesh.vertices.iter().map(|p| p.y).fold(f64::MIN, f64::max)
}

fn lowest(mesh: &Mesh) -> f64 {
    mesh.vertices.iter().map(|p| p.y).fold(f64::MAX, f64::min)
}

#[test]
fn mu110_mu111_colliding_muscles_flatten_and_meet_halfway() {
    let (mut a, m) = arm_with_muscle();
    let second = second_muscle(&mut a, 0.05);
    // MU-110: Add Muscle leaves Collide off; they pass through.
    assert!(!values(&a.e, m).collide);
    near(highest(&shown(&a.e, m)), 0.035);
    near(lowest(&shown(&a.e, second)), 0.05 - 0.035);
    // One on is not enough: it needs another colliding muscle.
    set(&mut a.e, m, MUSCLE_OP, json!({"collide": true}));
    near(highest(&shown(&a.e, m)), 0.035);
    // Both on: they meet about halfway between their centre lines.
    set(&mut a.e, second, MUSCLE_OP, json!({"collide": true}));
    // (The points straight up and down meet exactly halfway; the ones
    // beside them are pushed a little sideways too, so stay a touch
    // higher or lower.)
    let (low, high) = (shown(&a.e, m), shown(&a.e, second));
    assert!((highest(&low) - 0.025).abs() < 0.003, "{}", highest(&low));
    assert!((lowest(&high) - 0.025).abs() < 0.003, "{}", lowest(&high));
    // Only where they touch: the undersides are as they were.
    near(lowest(&low), -0.035);
    near(highest(&high), 0.05 + 0.035);
    // MU-113: worked out from where they are, so moving one away
    // undoes it.
    let v = values(&a.e, second);
    for end in [v.start, v.end] {
        a.e.scene.item_mut(end).unwrap().transform.translation.y = 0.5;
    }
    near(highest(&shown(&a.e, m)), 0.035);
}

#[test]
fn mu111_a_muscle_is_never_flattened_past_its_middle() {
    let thin = Shape {
        a: DVec3::new(-1., 0., 0.),
        b: DVec3::new(1., 0., 0.),
        radius: 0.05,
        end_radius: 1.,
        fat: 1.,
        peak: muscle::PEAK_MIDDLE,
        collide: true,
    };
    // A much fatter muscle whose middle is under the thin one's: it
    // pushes the thin one's underside up, towards its own middle.
    let fat = Shape {
        a: DVec3::new(-1., -0.3, 0.),
        b: DVec3::new(1., -0.3, 0.),
        radius: 0.6,
        end_radius: 1.,
        ..thin
    };
    let before = vec![DVec3::new(0., -0.05, 0.), DVec3::new(0.5, -0.04, 0.03)];
    let mut after = before.clone();
    muscle::collide::flatten(&mut after, &thin, &[fat]);
    for (b, p) in before.iter().zip(&after) {
        assert!(p.y > b.y, "{b} wasn't pushed up: {p}");
        // Still below the middle: (y, z) points the same way as before.
        let (was, now) = (DVec3::new(0., b.y, b.z), DVec3::new(0., p.y, p.z));
        assert!(was.dot(now) > 0., "{b} went past the middle to {p}");
    }
}

#[test]
fn mu112_colliding_muscles_push_the_skin_once() {
    let (mut a, m) = arm_with_muscle();
    pick(&mut a.e, &[a.shoulder, a.wrist]);
    ok(&mut a.e, "operandi.muscle.add");
    let second = last(&a.e);
    let skin_id = skin_mesh(&mut a, &[DVec3::new(0., 0.02, 0.)], false);
    ok(
        &mut a.e,
        &format!("operandi.muscle.attach item:{skin_id} muscles:{m},{second}"),
    );
    set(
        &mut a.e,
        m,
        MUSCLE_OP,
        json!({"tension": 0.4, "collide": true}),
    );
    set(&mut a.e, second, MUSCLE_OP, json!({"tension": 0.2}));
    // One colliding, one not: they still add up (MU-21).
    near(shown(&a.e, skin_id).vertices[P].y, 0.02 + 0.035 * 0.6);
    // Both colliding: the stronger push alone.
    set(&mut a.e, second, MUSCLE_OP, json!({"collide": true}));
    near(shown(&a.e, skin_id).vertices[P].y, 0.02 + 0.035 * 0.4);
}

#[test]
fn mu112_strongest_wins_keeps_each_direction_once() {
    use muscle::collide::strongest_wins;
    let up = DVec3::new(0., 0.01, 0.);
    // Same way: the longer one.
    assert!(strongest_wins(vec![up, up * 2.]).distance(up * 2.) < 1e-12);
    // Square to each other: both, since neither pushes the other's way.
    let side = DVec3::new(0.01, 0., 0.);
    assert!(strongest_wins(vec![up, side]).distance(up + side) < 1e-12);
    // Opposite ways: they cancel as far as the weaker goes.
    assert!(strongest_wins(vec![up * 2., -up]).distance(up) < 1e-12);
    assert_eq!(strongest_wins(Vec::new()), DVec3::ZERO);
}
