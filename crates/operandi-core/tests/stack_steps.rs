//! Node graph 4.6: adding and moving steps on a Mesh Stack graph level
//! (spec NG-170..173, NG-280). Each edit is the Mesh Stack's own lines,
//! one undo step.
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
    let ops = op_ids(&e, id);
    (e, id, ops)
}

fn op_ids(e: &Editor, id: u64) -> Vec<u64> {
    e.scene
        .item(id)
        .and_then(|i| i.mesh_stack.as_ref())
        .map_or_else(Vec::new, |s| s.ops.iter().map(|o| o.id).collect())
}

fn type_of(e: &Editor, id: u64, op: u64) -> String {
    let s = e.scene.item(id).unwrap().mesh_stack.as_ref().unwrap();
    s.ops
        .iter()
        .find(|o| o.id == op)
        .unwrap()
        .kind
        .type_id()
        .into()
}

#[test]
fn ng170_add_puts_a_new_step_at_the_top_in_one_undo_step() {
    let (mut e, id, ops) = stack(&[CUBE, CUBE]);
    let undo = e.history.undo.len();
    ok(
        &mut e,
        &format!("operandi.graph.add level:stack:{id} kind:{BEVEL}"),
    );
    let now = op_ids(&e, id);
    assert_eq!(now.len(), 3);
    assert_eq!(&now[..2], &ops[..]);
    assert_eq!(type_of(&e, id, now[2]), BEVEL);
    assert_eq!(e.history.undo.len(), undo + 1, "one undo step");
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(op_ids(&e, id), ops);
}

#[test]
fn ng173_add_after_a_node_puts_the_step_right_above_it() {
    let (mut e, id, ops) = stack(&[CUBE, CUBE]);
    ok(
        &mut e,
        &format!(
            "operandi.graph.add level:stack:{id} kind:{BEVEL} after:op:{}",
            ops[0]
        ),
    );
    let now = op_ids(&e, id);
    assert_eq!((now[0], now[2]), (ops[0], ops[1]));
    assert_eq!(type_of(&e, id, now[1]), BEVEL);
    ok(
        &mut e,
        &format!("operandi.graph.add level:stack:{id} kind:{BEVEL} after:base"),
    );
    assert_eq!(type_of(&e, id, op_ids(&e, id)[0]), BEVEL);
}

#[test]
fn ng170_add_works_on_a_mesh_that_isnt_selected_and_makes_it_active() {
    let (mut e, id, _) = stack(&[CUBE]);
    e.scene.new_mesh().unwrap();
    let other = e.scene.items.last().unwrap().id;
    e.scene.select_item(Some(other));
    ok(
        &mut e,
        &format!("operandi.graph.add level:stack:{id} kind:{BEVEL}"),
    );
    assert_eq!(op_ids(&e, id).len(), 2);
    assert!(op_ids(&e, other).is_empty());
    assert_eq!(e.scene.active().map(|i| i.id), Some(id));
}

#[test]
fn ng170_add_refuses_unknown_kinds_and_places_off_the_chain() {
    let (mut e, id, _) = stack(&[CUBE]);
    let why = refused(
        &mut e,
        &format!("operandi.graph.add level:stack:{id} kind:no.such"),
    );
    assert!(why.contains("isn't a mesh operation"), "{why}");
    let why = refused(
        &mut e,
        &format!("operandi.graph.add level:stack:{id} kind:{BEVEL} after:result"),
    );
    assert!(why.contains("after the Base Mesh or a step"), "{why}");
    let why = refused(&mut e, &format!("operandi.graph.add level:stack:{id}"));
    assert!(why.contains("kind"), "{why}");
}

#[test]
fn ng170_kinds_lists_the_op_types_add_operator_lists() {
    let (mut e, id, _) = stack(&[CUBE]);
    let text = line(&mut e, &format!("operandi.graph.kinds level:stack:{id}"))
        .unwrap()
        .unwrap();
    let kinds: Value = serde_json::from_str(&text).unwrap();
    let ids: Vec<&str> = kinds
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k["kind"].as_str().unwrap())
        .collect();
    assert!(ids.contains(&BEVEL));
    assert!(!ids.contains(&"falloff.meshop.item"), "retired (MSF-01)");
    assert!(!ids.contains(&"meshblend.item"), "makes its own item");
}

#[test]
fn ng280_move_to_places_a_step_and_leaves_one_already_there() {
    let (e, id, ops) = stack(&[CUBE, CUBE, CUBE]);
    let g = stack_level::build(&e, id).unwrap();
    let (_, lines) = stack_steps::move_to(&g, &format!("op:{}", ops[2]), 0).unwrap();
    assert_eq!(
        lines,
        [format!("item.parent item:op:{id}:{} position:0", ops[2])]
    );
    let (_, lines) = stack_steps::move_to(&g, &format!("op:{}", ops[1]), 1).unwrap();
    assert!(lines.is_empty());
    assert!(stack_steps::move_to(&g, "base", 1).is_err());
}
