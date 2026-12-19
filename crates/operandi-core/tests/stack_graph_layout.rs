//! Node graph 4.6: a Mesh Stack level's free layout and unplugged steps
//! (spec NG-457..NG-463). Places and unplugging are the stack's own
//! lines, one undo step each, and they're saved with the scene.
use operandi_core::*;
use serde_json::Value;

const CUBE: &str = "prim.cube.item";
const BEVEL: &str = "poly.bevel.item";

fn line(e: &mut Editor, text: &str) -> Result<Option<String>> {
    command_line::run_line(e, text).expect("headless")
}

fn ok(e: &mut Editor, text: &str) {
    line(e, text).unwrap_or_else(|err| panic!("{text}: {err}"));
}

fn refused(e: &mut Editor, text: &str) -> String {
    match line(e, text) {
        Err(err) => err.to_string(),
        Ok(_) => panic!("{text} should be refused"),
    }
}

/// A mesh with `types` added bottom to top; its id and the steps' ids.
fn stack(types: &[&str]) -> (Editor, u64, Vec<u64>) {
    let mut e = Editor::default();
    e.scene.new_mesh().unwrap();
    let id = e.scene.items[0].id;
    for t in types {
        e.dispatch(Command::MeshOpCreate((*t).into())).unwrap();
    }
    let ops = ops(&e, id).iter().map(|o| o.id).collect();
    (e, id, ops)
}

fn ops(e: &Editor, id: u64) -> Vec<mesh_stack::MeshOp> {
    e.scene
        .item(id)
        .unwrap()
        .mesh_stack
        .as_ref()
        .unwrap()
        .ops
        .clone()
}

fn layout(e: &Editor, id: u64) -> std::collections::BTreeMap<String, [f32; 2]> {
    e.scene
        .item(id)
        .unwrap()
        .mesh_stack
        .as_ref()
        .unwrap()
        .layout
        .clone()
}

fn verts(e: &Editor, id: u64) -> usize {
    e.stack_result(id).unwrap().mesh.vertices.len()
}

fn query(e: &mut Editor, id: u64) -> Value {
    let out = line(e, &format!("operandi.graph.query level:stack:{id}"))
        .unwrap()
        .unwrap();
    serde_json::from_str(&out).unwrap()
}

fn node(q: &Value, key: &str) -> Value {
    q["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["key"] == key)
        .cloned()
        .unwrap_or(Value::Null)
}

fn wired(q: &Value, from: &str, to: &str) -> bool {
    q["wires"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["from"] == format!("{from}.mesh") && w["to"] == format!("{to}.mesh"))
}

#[test]
fn ng459_place_saves_where_nodes_go_in_one_undo_step() {
    let (mut e, id, ops) = stack(&[CUBE]);
    let undo = e.history.undo.len();
    let key = format!("op:{}", ops[0]);
    ok(
        &mut e,
        &format!(
            "operandi.graph.place level:stack:{id} nodes:{{{key},base}} along:{{200,0}} across:{{40,-20}}"
        ),
    );
    assert_eq!(layout(&e, id)[&key], [200., 40.]);
    assert_eq!(layout(&e, id)["base"], [0., -20.]);
    assert_eq!(e.history.undo.len(), undo + 1, "one undo step");
    assert_eq!(
        query(&mut e, id)["layout"][&key],
        serde_json::json!([200.0, 40.0])
    );
    // The same places again change nothing.
    let err = refused(
        &mut e,
        &format!("operandi.graph.place level:stack:{id} nodes:{{{key}}} along:200 across:40"),
    );
    assert!(err.contains("changes nothing"), "{err}");
    e.dispatch(Command::Undo).unwrap();
    assert!(layout(&e, id).is_empty());
    // A node that isn't on the level is refused.
    assert!(
        refused(
            &mut e,
            &format!("operandi.graph.place level:stack:{id} nodes:{{op:999}} along:0 across:0")
        )
        .contains("No node")
    );
}

#[test]
fn ng457_add_at_a_point_leaves_the_step_unplugged_there() {
    let (mut e, id, _) = stack(&[CUBE]);
    let before = verts(&e, id);
    let undo = e.history.undo.len();
    ok(
        &mut e,
        &format!("operandi.graph.add level:stack:{id} kind:{CUBE} along:300 across:120"),
    );
    let now = ops(&e, id);
    let new = now.last().unwrap();
    assert!(new.unplugged, "added on empty canvas: unplugged");
    assert_eq!(layout(&e, id)[&format!("op:{}", new.id)], [300., 120.]);
    assert_eq!(verts(&e, id), before, "an unplugged step isn't evaluated");
    assert_eq!(e.history.undo.len(), undo + 1, "one undo step");
    let q = query(&mut e, id);
    let key = format!("op:{}", new.id);
    assert_eq!(node(&q, &key)["unplugged"], true);
    assert!(
        !q["wires"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["to"].as_str().unwrap().starts_with(&key))
    );
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(ops(&e, id).len(), 1);
}

#[test]
fn ng462_wiring_an_unplugged_step_plugs_it_in_after_its_source() {
    let (mut e, id, ops0) = stack(&[CUBE, CUBE]);
    ok(
        &mut e,
        &format!("operandi.graph.add level:stack:{id} kind:{CUBE} along:0 across:300"),
    );
    let new = ops(&e, id).last().unwrap().id;
    let before = verts(&e, id);
    ok(
        &mut e,
        &format!(
            "operandi.graph.connect level:stack:{id} from:op:{}.mesh to:op:{new}.mesh",
            ops0[0]
        ),
    );
    let now = ops(&e, id);
    assert_eq!(
        now.iter().map(|o| o.id).collect::<Vec<_>>(),
        [ops0[0], new, ops0[1]]
    );
    assert!(!now[1].unplugged);
    assert!(verts(&e, id) > before, "plugged in, it's evaluated again");
    let q = query(&mut e, id);
    assert!(wired(&q, &format!("op:{}", ops0[0]), &format!("op:{new}")));
    assert!(wired(&q, &format!("op:{new}"), &format!("op:{}", ops0[1])));
}

#[test]
fn ng462_an_unplugged_step_wired_into_result_goes_on_top() {
    let (mut e, id, ops0) = stack(&[CUBE]);
    ok(
        &mut e,
        &format!("operandi.graph.add level:stack:{id} kind:{CUBE} along:0 across:300"),
    );
    let new = ops(&e, id).last().unwrap().id;
    ok(
        &mut e,
        &format!("operandi.graph.connect level:stack:{id} from:op:{new}.mesh to:result.mesh"),
    );
    let now = ops(&e, id);
    assert_eq!(now.iter().map(|o| o.id).collect::<Vec<_>>(), [ops0[0], new]);
    assert!(now.iter().all(|o| !o.unplugged));
}

#[test]
fn ng462_pulling_a_steps_chain_wire_unplugs_it_and_the_chain_closes() {
    let (mut e, id, ops0) = stack(&[CUBE, CUBE, CUBE]);
    let before = verts(&e, id);
    let undo = e.history.undo.len();
    ok(
        &mut e,
        &format!(
            "operandi.graph.disconnect level:stack:{id} to:op:{}.mesh",
            ops0[1]
        ),
    );
    let now = ops(&e, id);
    assert_eq!(
        now.iter().map(|o| o.id).collect::<Vec<_>>(),
        [ops0[0], ops0[2], ops0[1]],
        "unplugged moves to the end"
    );
    assert!(now[2].unplugged);
    assert!(verts(&e, id) < before);
    assert_eq!(e.history.undo.len(), undo + 1);
    let q = query(&mut e, id);
    assert!(wired(
        &q,
        &format!("op:{}", ops0[0]),
        &format!("op:{}", ops0[2])
    ));
    // Result's chain wire stays.
    assert!(
        refused(
            &mut e,
            &format!("operandi.graph.disconnect level:stack:{id} to:result.mesh")
        )
        .contains("chain")
    );
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(ops(&e, id).iter().map(|o| o.id).collect::<Vec<_>>(), ops0);
    assert_eq!(verts(&e, id), before);
}

#[test]
fn ng458_add_into_a_link_moves_nodes_to_make_room_in_the_same_step() {
    let (mut e, id, ops0) = stack(&[CUBE, CUBE]);
    let undo = e.history.undo.len();
    let top = format!("op:{}", ops0[1]);
    ok(
        &mut e,
        &format!(
            "operandi.graph.add level:stack:{id} kind:{BEVEL} after:op:{} along:200 across:0 place:{{{top}@400/0,result@600/0}}",
            ops0[0]
        ),
    );
    let now = ops(&e, id);
    assert_eq!((now[0].id, now[2].id), (ops0[0], ops0[1]));
    assert!(!now[1].unplugged, "inserted into the chain");
    let l = layout(&e, id);
    assert_eq!(l[&format!("op:{}", now[1].id)], [200., 0.]);
    assert_eq!((l[&top], l["result"]), ([400., 0.], [600., 0.]));
    assert_eq!(e.history.undo.len(), undo + 1);
}

#[test]
fn ng463_delete_forgets_the_deleted_nodes_places() {
    let (mut e, id, ops0) = stack(&[CUBE, CUBE]);
    let key = format!("op:{}", ops0[1]);
    ok(
        &mut e,
        &format!("operandi.graph.place level:stack:{id} nodes:{{{key}}} along:5 across:5"),
    );
    ok(
        &mut e,
        &format!("operandi.graph.delete level:stack:{id} nodes:{{{key}}}"),
    );
    assert!(!layout(&e, id).contains_key(&key));
    e.dispatch(Command::Undo).unwrap();
    assert!(layout(&e, id).contains_key(&key));
}

#[test]
fn ng457_a_placed_mesh_item_stays_on_the_level_unwired() {
    let (mut e, id, _) = stack(&[CUBE]);
    e.scene.new_mesh().unwrap();
    let other = e.scene.items.last().unwrap().id;
    let key = format!("item:{other}");
    ok(
        &mut e,
        &format!("operandi.graph.place level:stack:{id} nodes:{{{key}}} along:0 across:200"),
    );
    assert_eq!(node(&query(&mut e, id), &key)["role"], "item");
}

#[test]
fn ng459_layout_and_unplugged_steps_are_saved_with_the_scene() {
    let (mut e, id, ops0) = stack(&[CUBE, CUBE]);
    ok(
        &mut e,
        &format!(
            "operandi.graph.disconnect level:stack:{id} to:op:{}.mesh",
            ops0[0]
        ),
    );
    ok(
        &mut e,
        &format!("operandi.graph.place level:stack:{id} nodes:{{base}} along:-40 across:8"),
    );
    let bytes = persistence::encode(&e.scene).unwrap();
    let doc: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    if !doc.is_null() {
        assert_eq!(doc["version"], 157);
    }
    let scene = persistence::decode(&bytes).unwrap();
    let reopened = Editor {
        scene,
        ..Default::default()
    };
    assert_eq!(reopened.scene, e.scene);
    assert_eq!(verts(&reopened, id), verts(&e, id));
    assert!(ops(&reopened, id).last().unwrap().unplugged);
    assert_eq!(layout(&reopened, id)["base"], [-40., 8.]);
}

#[test]
fn ng462_unplug_by_command_and_back_keeps_settings() {
    let (mut e, id, ops0) = stack(&[CUBE, BEVEL]);
    let before = ops(&e, id)[1].clone();
    ok(
        &mut e,
        &format!("operandi.meshStack.unplug deformer:op:{id}:{}", ops0[1]),
    );
    assert!(ops(&e, id)[1].unplugged);
    ok(
        &mut e,
        &format!(
            "operandi.meshStack.unplug deformer:op:{id}:{} unplugged:false",
            ops0[1]
        ),
    );
    assert_eq!(ops(&e, id)[1], before);
}

#[test]
fn ng462_a_wire_that_skips_steps_leaves_them_unplugged_where_they_are() {
    // Base → A → B → C → D → E → Result; wire B → D: C comes off.
    let (mut e, id, o) = stack(&[CUBE, CUBE, CUBE, CUBE, CUBE]);
    let key = format!("op:{}", o[2]);
    ok(
        &mut e,
        &format!("operandi.graph.place level:stack:{id} nodes:{{{key}}} along:400 across:0"),
    );
    let undo = e.history.undo.len();
    ok(
        &mut e,
        &format!(
            "operandi.graph.connect level:stack:{id} from:op:{}.mesh to:op:{}.mesh",
            o[1], o[3]
        ),
    );
    let now = ops(&e, id);
    assert_eq!(
        now.iter().map(|op| op.id).collect::<Vec<_>>(),
        [o[0], o[1], o[3], o[4], o[2]]
    );
    assert_eq!(
        now.iter()
            .filter(|op| op.unplugged)
            .map(|op| op.id)
            .collect::<Vec<_>>(),
        [o[2]]
    );
    assert_eq!(layout(&e, id)[&key], [400., 0.], "left where it was");
    assert_eq!(e.history.undo.len(), undo + 1, "one undo step");
    let q = query(&mut e, id);
    assert!(wired(&q, &format!("op:{}", o[1]), &format!("op:{}", o[3])));
    // Base Mesh into a later step skips everything below it.
    ok(
        &mut e,
        &format!(
            "operandi.graph.connect level:stack:{id} from:base.mesh to:op:{}.mesh",
            o[3]
        ),
    );
    let live: Vec<u64> = ops(&e, id)
        .iter()
        .filter(|op| !op.unplugged)
        .map(|op| op.id)
        .collect();
    assert_eq!(live, [o[3], o[4]]);
    e.dispatch(Command::Undo).unwrap();
    e.dispatch(Command::Undo).unwrap();
    assert!(ops(&e, id).iter().all(|op| !op.unplugged));
}
