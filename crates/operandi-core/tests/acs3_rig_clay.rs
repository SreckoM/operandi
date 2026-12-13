//! Rig Clay on an original two-quad mesh, through the command registry.
use glam::DVec3;
use operandi_core::character_rig_commands::acs3_rig_clay::{self as clay, Target};
use operandi_core::*;

fn run(e: &mut Editor, line: &str) -> Result<()> {
    command_line::run_line(e, line)
        .expect("registered command")
        .map(|_| ())
}

fn ok(e: &mut Editor, line: &str) {
    run(e, line).unwrap_or_else(|err| panic!("{line}: {err}"));
}

fn mesh() -> Mesh {
    let points = [(-1., 0.), (0., 0.), (1., 0.), (-1., 1.), (0., 1.), (1., 1.)];
    Mesh {
        vertices: points
            .into_iter()
            .map(|(x, y)| DVec3::new(x, y, 0.))
            .collect(),
        faces: [vec![1, 2, 5, 4], vec![0, 1, 4, 3]]
            .into_iter()
            .map(|vertices| Face {
                vertices,
                uv: None,
                material: String::new(),
                smooth: false,
                part: None,
                material_label: None,
            })
            .collect(),
        ..Default::default()
    }
}

fn rig_mesh() -> (Editor, u64) {
    let mut e = Editor::default();
    ok(&mut e, "operandi.acs.rigAdd height:1.8");
    ok(&mut e, "operandi.acs.build");
    e.scene.new_mesh().unwrap();
    let id = e.scene.selection.item.unwrap();
    e.scene.item_mut(id).unwrap().mesh = mesh().into();
    ok(&mut e, &format!("operandi.acs.meshAssign items:{id}"));
    ok(&mut e, "operandi.acs.context context:animate");
    (e, id)
}

fn target(s: &Scene, mesh: u64, f: u32) -> Option<Target> {
    clay::hit(s, mesh, &s.item(mesh)?.mesh, f).map(|h| h.target.clone())
}

fn module(module: &str) -> Option<Target> {
    Some(Target::Module(module.into()))
}

#[test]
fn assign_undo_redo_and_reopen_keep_the_same_polygons_and_controller() {
    let (mut e, id) = rig_mesh();
    let old = String::from_utf8(persistence::encode(&e.scene).unwrap()).unwrap();
    assert!(!old.contains("\"clayRegions\""));
    assert!(!old.contains("\"version\": 130"));
    let before = e.history.undo.len();
    ok(
        &mut e,
        &format!("operandi.acs.clayAssign mesh:{id} polygons:[0] controller:head.C.base"),
    );
    let expected = Some(Target::Controller("head.C.base".into()));
    assert_eq!(e.history.undo.len(), before + 1);
    assert_eq!(target(&e.scene, id, 0), expected);
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(target(&e.scene, id, 0), None);
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(target(&e.scene, id, 0), expected);

    let bytes = persistence::encode(&e.scene).unwrap();
    let reopened = persistence::decode(&bytes).unwrap();
    assert_eq!(target(&reopened, id, 0), expected);
    assert_eq!(target(&reopened, id, 1), None);
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains("\"version\": 130"));
    let wrong = text.replacen("\"version\": 130", "\"version\": 129", 1);
    assert!(
        persistence::decode(wrong.as_bytes())
            .unwrap_err()
            .contains("130")
    );
}

#[test]
fn polygon_removal_keeps_a_survivors_id_and_does_not_assign_its_old_slot() {
    let (mut e, id) = rig_mesh();
    ok(
        &mut e,
        &format!("operandi.acs.clayAssign mesh:{id} polygons:[1] module:arm.R"),
    );
    let old = clay::polygon_id(&e.scene.item(id).unwrap().mesh, 1);
    let kept = remove_faces(&e.scene.item(id).unwrap().mesh, &[0]).unwrap();
    e.scene.item_mut(id).unwrap().mesh = kept.mesh.into();
    let new = clay::polygon_id(&e.scene.item(id).unwrap().mesh, 0);
    assert_eq!(old, new);
    assert_eq!(target(&e.scene, id, 0), module("arm.R"));
}

#[test]
fn axis_assign_and_clear_one_region_and_its_twin() {
    let (mut e, id) = rig_mesh();
    ok(
        &mut e,
        &format!("operandi.acs.clayAssign mesh:{id} polygons:[0] module:arm.L symmetry:axis"),
    );
    assert_eq!(target(&e.scene, id, 0), module("arm.L"));
    assert_eq!(target(&e.scene, id, 1), module("arm.R"));
    ok(&mut e, "operandi.acs.clayClear module:arm.L symmetry:axis");
    assert_eq!(target(&e.scene, id, 0), None);
    assert_eq!(target(&e.scene, id, 1), None);
    let save = String::from_utf8(persistence::encode(&e.scene).unwrap()).unwrap();
    assert!(!save.contains("\"version\": 130"));
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(target(&e.scene, id, 1), module("arm.R"));
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(target(&e.scene, id, 1), None);
}

#[test]
fn topological_assign_maps_the_twin_on_an_asymmetric_mesh() {
    let (mut e, id) = rig_mesh();
    let mesh = &mut e.scene.item_mut(id).unwrap().mesh;
    mesh.vertices[0].x = -2.;
    mesh.vertices[3].x = -3.;
    ok(
        &mut e,
        &format!("operandi.acs.clayAssign mesh:{id} polygons:[0] module:arm.L symmetry:axis"),
    );
    assert_eq!(target(&e.scene, id, 1), None);
    ok(
        &mut e,
        &format!(
            "operandi.acs.clayAssign mesh:{id} polygons:[0] module:arm.L symmetry:topological"
        ),
    );
    assert_eq!(target(&e.scene, id, 1), module("arm.R"));
}

#[test]
fn auto_setup_uses_dominant_joint_weight_and_the_attached_joint() {
    let (mut e, bind) = rig_mesh();
    let rig = &e.scene.character_rigs()[0];
    let left = rig.joint("arm.L.forearm").unwrap();
    let right = rig.joint("arm.R.hand").unwrap();
    let head = rig.joint("head.C.base").unwrap();
    let mut skin = skin::SkinValues::default();
    skin.add(left, "Left");
    skin.add(right, "Right");
    {
        let weights = &mut e
            .scene
            .item_mut(bind)
            .unwrap()
            .mesh
            .attributes
            .point_weights;
        weights.insert("Left".into(), [(2, 1.), (5, 1.)].into());
        weights.insert("Right".into(), [(0, 1.), (3, 1.)].into());
    }
    skin_bind::insert_skin(&mut e.scene, bind, &skin).unwrap();
    e.scene.new_mesh().unwrap();
    let rigid = e.scene.selection.item.unwrap();
    e.scene.item_mut(rigid).unwrap().mesh = mesh().into();
    ok(
        &mut e,
        &format!("operandi.acs.rigidAttach items:{rigid} joint:{head}"),
    );
    ok(&mut e, "operandi.acs.context context:animate");
    e.scene.select_item(None);
    ok(&mut e, "operandi.acs.clayAutoSetup");
    assert_eq!(target(&e.scene, bind, 0), module("arm.L"));
    assert_eq!(target(&e.scene, bind, 1), module("arm.R"));
    assert_eq!(target(&e.scene, rigid, 0), module("head.C"));
    assert_eq!(target(&e.scene, rigid, 1), module("head.C"));
    let posed = e.evaluated(operandi_core::evaluate::Purpose::Display { base_edit: None });
    assert!(clay::hit(&e.scene, bind, &posed.item(bind).unwrap().mesh, 0).is_some());
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(target(&e.scene, rigid, 0), None);
    assert_eq!(target(&e.scene, bind, 0), None);
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(target(&e.scene, rigid, 0), module("head.C"));
}

#[test]
fn auto_setup_selection_sets_and_invalid_assignments_are_atomic() {
    let (mut e, id) = rig_mesh();
    e.scene
        .item_mut(id)
        .unwrap()
        .mesh
        .attributes
        .polygon_sets
        .insert("arm.L".into(), [0].into());
    ok(
        &mut e,
        &format!("operandi.acs.clayAutoSetup mesh:{id} source:selectionSets symmetry:axis"),
    );
    assert_eq!(target(&e.scene, id, 0), module("arm.L"));
    assert_eq!(target(&e.scene, id, 1), module("arm.R"));
    e.scene
        .item_mut(id)
        .unwrap()
        .mesh
        .attributes
        .polygon_sets
        .insert("head.C".into(), [0].into());
    let before = e.scene.clone();
    let undo = e.history.undo.len();
    for line in [
        format!("operandi.acs.clayAutoSetup mesh:{id} source:selectionSets"),
        format!("operandi.acs.clayAssign mesh:{id} polygons:[0,4] module:arm.R"),
        format!("operandi.acs.clayAssign mesh:{id} polygons:[] module:arm.R"),
        format!("operandi.acs.clayAssign mesh:{id} polygons:[0] module:unknown.C"),
    ] {
        assert!(run(&mut e, &line).is_err(), "{line}");
        assert_eq!(e.scene, before);
        assert_eq!(e.history.undo.len(), undo);
    }
}

#[test]
fn clay_mode_is_only_available_in_animate_and_does_not_dirty_or_serialize() {
    let (mut e, _) = rig_mesh();
    ok(&mut e, "operandi.acs.context context:guide");
    assert!(run(&mut e, "operandi.acs.clayMode enabled:true").is_err());
    ok(&mut e, "operandi.acs.context context:animate");
    let before = persistence::encode(&e.scene).unwrap();
    let undo = e.history.undo.len();
    ok(&mut e, "operandi.acs.clayMode");
    assert!(e.session.rig_clay);
    assert_eq!(persistence::encode(&e.scene).unwrap(), before);
    assert_eq!(e.history.undo.len(), undo);
    ok(&mut e, "operandi.acs.clayMode");
    assert!(!e.session.rig_clay);
}
