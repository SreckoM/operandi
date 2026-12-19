//! Node graph 4.1 (#1403): a mesh item's Mesh Stack as the graph level
//! `stack:<item>` (spec page 05 section 4, NG-279..281, NG-286). The chain
//! is the stack order; other meshes come in as linked items; a branch
//! inside one stack is refused for now.
use operandi_core::*;
use serde_json::Value;

fn line(e: &mut Editor, text: &str) -> Result<Option<String>> {
    command_line::run_line(e, text).expect("headless")
}

fn ok(e: &mut Editor, text: &str) -> Option<String> {
    line(e, text).unwrap_or_else(|err| panic!("{text}: {err}"))
}

fn refused(e: &mut Editor, text: &str) -> String {
    match line(e, text) {
        Err(err) => err.to_string(),
        Ok(_) => panic!("{text} should be refused"),
    }
}

fn read(e: &mut Editor, text: &str) -> Value {
    serde_json::from_str(&ok(e, text).expect("an answer")).unwrap()
}

/// A mesh (selected) with `types` added bottom to top; its id and the
/// steps' ids in stack order.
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

fn keys(q: &Value) -> Vec<String> {
    q["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["key"].as_str().unwrap().to_owned())
        .collect()
}

fn wires(q: &Value) -> Vec<(String, String)> {
    q["wires"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            (
                w["from"].as_str().unwrap().to_owned(),
                w["to"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

const CUBE: &str = "prim.cube.item";

#[test]
fn ng280_the_level_is_base_mesh_the_steps_in_order_then_result() {
    let (mut e, id, ops) = stack(&[CUBE, CUBE]);
    let levels = read(&mut e, "operandi.graph.levels");
    let level = format!("stack:{id}");
    assert!(
        levels
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l["level"] == level.as_str() && l["domain"] == "mesh"),
        "{levels}"
    );
    ok(
        &mut e,
        &format!("deformer.enable deformer:op:{id}:{} enable:false", ops[1]),
    );
    let q = read(&mut e, &format!("operandi.graph.query level:{level}"));
    let (a, b) = (format!("op:{}", ops[0]), format!("op:{}", ops[1]));
    assert_eq!(keys(&q), ["base", a.as_str(), b.as_str(), "result"]);
    assert_eq!(
        wires(&q),
        [
            ("base.mesh".into(), format!("{a}.mesh")),
            (format!("{a}.mesh"), format!("{b}.mesh")),
            (format!("{b}.mesh"), "result.mesh".into()),
        ]
    );
    assert_eq!(q["nodes"][0]["locked"], true);
    assert_eq!(q["nodes"][1]["enabled"], true);
    assert_eq!(
        q["nodes"][2]["enabled"], false,
        "the eye is a node state (NG-286)"
    );
    assert_eq!(q["nodes"][1]["inputs"][0]["type"], "mesh");
    // A plain mesh has no stack level.
    e.scene.new_mesh().unwrap();
    let plain = e.scene.items.last().unwrap().id;
    let err = refused(&mut e, &format!("operandi.graph.query level:stack:{plain}"));
    assert!(err.contains("has no Mesh Stack"), "{err}");
}

#[test]
fn ng280_rewiring_the_chain_reorders_the_stack_in_one_undo_step() {
    let (mut e, id, ops) = stack(&[CUBE, CUBE, CUBE]);
    let level = format!("stack:{id}");
    let undo = e.history.undo.len();
    // C into A: C goes right below A.
    ok(
        &mut e,
        &format!(
            "operandi.graph.connect level:{level} from:op:{}.mesh to:op:{}.mesh",
            ops[2], ops[0]
        ),
    );
    assert_eq!(op_ids(&e, id), [ops[2], ops[0], ops[1]]);
    assert_eq!(e.history.undo.len(), undo + 1, "one undo step");
    // Forward, past A: A is skipped and comes off the chain (NG-462).
    ok(
        &mut e,
        &format!(
            "operandi.graph.connect level:{level} from:op:{}.mesh to:result.mesh",
            ops[2]
        ),
    );
    let unplugged: Vec<bool> = e
        .scene
        .item(id)
        .unwrap()
        .mesh_stack
        .as_ref()
        .unwrap()
        .ops
        .iter()
        .map(|o| o.unplugged)
        .collect();
    assert_eq!(op_ids(&e, id), [ops[2], ops[0], ops[1]]);
    assert_eq!(unplugged, [false, true, true]);
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(op_ids(&e, id), [ops[2], ops[0], ops[1]]);
    // Result's chain wire can't just be cut (a step's unplugs it, NG-462).
    let err = refused(
        &mut e,
        &format!("operandi.graph.disconnect level:{level} to:result.mesh"),
    );
    assert!(err.contains("stack order"), "{err}");
}

#[test]
fn ng281_other_meshes_come_in_as_linked_items_and_branches_are_refused() {
    let (mut e, id, ops) = stack(&[CUBE]);
    e.scene.new_mesh().unwrap();
    let other = e.scene.items.last().unwrap().id;
    e.scene.selection.item = Some(id);
    e.dispatch(Command::MeshOpSelect(None)).unwrap();
    e.dispatch(Command::MeshOpCreate("boolean.meshop.item".into()))
        .unwrap();
    let boolean = *op_ids(&e, id).last().unwrap();
    assert_ne!(boolean, ops[0]);
    let level = format!("stack:{id}");
    let to = format!("op:{boolean}.driver");
    // Another step of the same stack can't feed it (NG-281).
    let err = refused(
        &mut e,
        &format!(
            "operandi.graph.connect level:{level} from:op:{}.mesh to:{to}",
            ops[0]
        ),
    );
    assert!(err.contains("NG-281"), "{err}");
    let err = refused(
        &mut e,
        &format!("operandi.graph.connect level:{level} from:base.mesh to:{to}"),
    );
    assert!(err.contains("NG-281"), "{err}");
    ok(
        &mut e,
        &format!("operandi.graph.connect level:{level} from:item:{other}.mesh to:{to}"),
    );
    let q = read(&mut e, &format!("operandi.graph.query level:{level}"));
    assert!(keys(&q).contains(&format!("item:{other}")), "{q}");
    assert!(wires(&q).contains(&(format!("item:{other}.mesh"), to.clone())));
    // Deleting the linked item's node unlinks it; the item stays (NG-12).
    ok(
        &mut e,
        &format!("operandi.graph.delete level:{level} nodes:{{item:{other}}}"),
    );
    let q = read(&mut e, &format!("operandi.graph.query level:{level}"));
    assert!(!keys(&q).contains(&format!("item:{other}")), "{q}");
    assert!(e.scene.item(other).is_some(), "the item itself stays");
}

#[test]
fn ng281_merge_meshes_keeps_a_list_of_linked_items() {
    let (mut e, id, _) = stack(&[CUBE]);
    let mut others = Vec::new();
    for _ in 0..2 {
        e.scene.new_mesh().unwrap();
        others.push(e.scene.items.last().unwrap().id);
    }
    e.scene.selection.item = Some(id);
    e.dispatch(Command::MeshOpCreate("pmodel.meshmerge".into()))
        .unwrap();
    let merge = *op_ids(&e, id).last().unwrap();
    let level = format!("stack:{id}");
    for o in &others {
        ok(
            &mut e,
            &format!(
                "operandi.graph.connect level:{level} from:item:{o}.mesh to:op:{merge}.sources"
            ),
        );
    }
    let sources = |e: &Editor| {
        e.scene
            .item(id)
            .unwrap()
            .mesh_stack
            .as_ref()
            .unwrap()
            .ops
            .last()
            .unwrap()
            .kind
            .values()["sources"]
            .clone()
    };
    assert_eq!(sources(&e), serde_json::json!(others));
    ok(
        &mut e,
        &format!(
            "operandi.graph.disconnect level:{level} from:item:{}.mesh to:op:{merge}.sources",
            others[0]
        ),
    );
    assert_eq!(sources(&e), serde_json::json!([others[1]]));
}

#[test]
fn ng279_deleting_steps_and_locked_nodes() {
    let (mut e, id, ops) = stack(&[CUBE, CUBE]);
    let level = format!("stack:{id}");
    let err = refused(
        &mut e,
        &format!("operandi.graph.delete level:{level} nodes:{{base}}"),
    );
    assert!(err.contains("locked"), "{err}");
    let undo = e.history.undo.len();
    ok(
        &mut e,
        &format!(
            "operandi.graph.delete level:{level} nodes:{{op:{}}}",
            ops[0]
        ),
    );
    assert_eq!(op_ids(&e, id), [ops[1]]);
    assert_eq!(e.history.undo.len(), undo + 1);
    let can = read(
        &mut e,
        &format!("operandi.graph.canConnect level:{level} from:base.mesh to:result.mesh"),
    );
    // Base Mesh straight into Result skips the step: it comes off.
    assert_eq!(can["ok"], true);
    let err = refused(
        &mut e,
        &format!("operandi.graph.pageAdd level:{level} name:Two"),
    );
    assert!(
        err.contains("isn't available on a Mesh Stack level"),
        "{err}"
    );
}

// Node graph 4.2 (#1404): mesh port types (NG-21a, Q1d, Q1e).

const BEVEL: &str = "poly.bevel.item";

/// The step `op`'s selection item ids and falloff item ids, bottom first.
fn sel_and_falloffs(e: &Editor, id: u64, op: u64) -> (Vec<u64>, Vec<u64>) {
    let step = e
        .scene
        .item(id)
        .unwrap()
        .mesh_stack
        .as_ref()
        .unwrap()
        .ops
        .iter()
        .find(|o| o.id == op)
        .unwrap()
        .clone();
    (
        step.selection.iter().map(|l| l.item).collect(),
        step.falloffs.iter().map(|l| l.falloff).collect(),
    )
}

/// The node `key`'s ports on `side` as (name, type, array).
fn ports(q: &Value, key: &str, side: &str) -> Vec<(String, String, bool)> {
    q["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["key"] == key)
        .unwrap_or_else(|| panic!("no node {key}: {q}"))[side]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["name"].as_str().unwrap().to_owned(),
                p["type"].as_str().unwrap().to_owned(),
                p["array"].as_bool().unwrap(),
            )
        })
        .collect()
}

/// A cube and two bevels; the first has a selection and a falloff.
fn bevels() -> (Editor, u64, [u64; 2], u64, u64) {
    let (mut e, id, ops) = stack(&[CUBE, BEVEL, BEVEL]);
    let first = format!("op:{id}:{}", ops[1]);
    ok(
        &mut e,
        &format!("selop.create type:index.selop.item item:{first}"),
    );
    ok(&mut e, &format!("meshop.falloffAdd type:linear op:{first}"));
    let (sel, falloffs) = sel_and_falloffs(&e, id, ops[1]);
    (e, id, [ops[1], ops[2]], sel[0], falloffs[0])
}

#[test]
fn ng21a_steps_have_typed_selection_and_falloff_inputs() {
    let (mut e, id, [first, _], sel, falloff) = bevels();
    let q = read(&mut e, &format!("operandi.graph.query level:stack:{id}"));
    let inputs = ports(&q, &format!("op:{first}"), "inputs");
    let typed = |name: &str| inputs.iter().find(|p| p.0 == name).cloned();
    assert_eq!(typed("mesh"), Some(("mesh".into(), "mesh".into(), false)));
    assert_eq!(
        typed("selection"),
        Some(("selection".into(), "selection".into(), false))
    );
    assert_eq!(
        typed("falloff"),
        Some(("falloff".into(), "falloff".into(), false))
    );
    // A selection item takes the rows below it and gives the result up
    // (NG-283).
    for side in ["inputs", "outputs"] {
        assert_eq!(
            ports(&q, &format!("sel:{sel}"), side),
            vec![("selection".into(), "selection".into(), false)]
        );
    }
    assert_eq!(
        ports(&q, &format!("falloff:{falloff}"), "outputs"),
        vec![("falloff".into(), "falloff".into(), false)]
    );
    let w = wires(&q);
    assert!(w.contains(&(
        format!("sel:{sel}.selection"),
        format!("op:{first}.selection")
    )));
    assert!(w.contains(&(
        format!("falloff:{falloff}.falloff"),
        format!("op:{first}.falloff")
    )));
}

#[test]
fn ng21a_only_the_same_type_connects() {
    let (mut e, id, [_, second], sel, falloff) = bevels();
    let level = format!("stack:{id}");
    let err = refused(
        &mut e,
        &format!(
            "operandi.graph.connect level:{level} from:falloff:{falloff}.falloff to:op:{second}.selection"
        ),
    );
    assert!(err.contains("don't connect"), "{err}");
    let err = refused(
        &mut e,
        &format!(
            "operandi.graph.connect level:{level} from:sel:{sel}.selection to:op:{second}.mesh"
        ),
    );
    assert!(err.contains("don't connect"), "{err}");
}

#[test]
fn q1d_a_curve_input_takes_a_linked_item_s_curves_not_its_mesh() {
    let (mut e, id, _) = stack(&[CUBE]);
    e.scene.new_mesh().unwrap();
    let path = e.scene.items.last().unwrap().id;
    e.scene.selection.item = Some(id);
    e.dispatch(Command::MeshOpSelect(None)).unwrap();
    e.dispatch(Command::MeshOpCreate("deform.spline.item".into()))
        .unwrap();
    let spline = *op_ids(&e, id).last().unwrap();
    let level = format!("stack:{id}");
    let to = format!("op:{spline}.curveItem");
    let err = refused(
        &mut e,
        &format!("operandi.graph.connect level:{level} from:item:{path}.mesh to:{to}"),
    );
    assert!(err.contains("don't connect"), "{err}");
    ok(
        &mut e,
        &format!("operandi.graph.connect level:{level} from:item:{path}.curve to:{to}"),
    );
    let q = read(&mut e, &format!("operandi.graph.query level:{level}"));
    assert!(
        wires(&q).contains(&(format!("item:{path}.curve"), to)),
        "{q}"
    );
}

#[test]
fn ng283_ng284_a_selection_and_a_falloff_are_shared_by_wiring_them() {
    let (mut e, id, [first, second], sel, falloff) = bevels();
    let level = format!("stack:{id}");
    ok(
        &mut e,
        &format!(
            "operandi.graph.connect level:{level} from:sel:{sel}.selection to:op:{second}.selection"
        ),
    );
    ok(
        &mut e,
        &format!(
            "operandi.graph.connect level:{level} from:falloff:{falloff}.falloff to:op:{second}.falloff"
        ),
    );
    assert_eq!(sel_and_falloffs(&e, id, second), (vec![sel], vec![falloff]));
    // Wiring it twice into the same chain is refused.
    let err = refused(
        &mut e,
        &format!(
            "operandi.graph.connect level:{level} from:sel:{sel}.selection to:op:{second}.selection"
        ),
    );
    assert!(err.contains("already in this selection chain"), "{err}");
    // One undo takes one link back.
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(sel_and_falloffs(&e, id, second), (vec![sel], vec![]));
    ok(
        &mut e,
        &format!("operandi.graph.disconnect level:{level} to:op:{second}.selection"),
    );
    assert_eq!(sel_and_falloffs(&e, id, second), (vec![], vec![]));
    // Deleting the reference nodes unlinks them; the items stay (NG-12).
    ok(
        &mut e,
        &format!("operandi.graph.delete level:{level} nodes:{{sel:{sel},falloff:{falloff}}}"),
    );
    assert_eq!(sel_and_falloffs(&e, id, first), (vec![], vec![]));
    assert!(e.scene.selection_items.get(sel).is_some());
    assert!(e.scene.item(falloff).is_some());
}

// Node graph 4.3 (#1405): selections and falloffs chain (NG-283, NG-284);
// Symmetry and Work Plane steps stay on the chain and the steps they act
// on say so (NG-285).

const SYMMETRY: &str = "symmetry.tool.item";
const WORK_PLANE: &str = "pmodel.workplane.item";

fn notes(q: &Value, key: &str) -> Vec<String> {
    q["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["key"] == key)
        .unwrap()["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

fn selections(e: &Editor, id: u64, op: u64) -> Vec<u64> {
    sel_and_falloffs(e, id, op).0
}

#[test]
fn ng283_selection_rows_chain_bottom_first_into_the_step() {
    let (mut e, id, [first, _], low, _) = bevels();
    let at = format!("op:{id}:{first}");
    ok(
        &mut e,
        &format!("selop.create type:operandi.symmetric.selop item:{at}"),
    );
    let high = *selections(&e, id, first).last().unwrap();
    let q = read(&mut e, &format!("operandi.graph.query level:stack:{id}"));
    let w = wires(&q);
    // The bottom row feeds the one above it, which feeds the step.
    assert!(
        w.contains(&(
            format!("sel:{low}.selection"),
            format!("sel:{high}.selection")
        )),
        "{q}"
    );
    assert!(
        w.contains(&(
            format!("sel:{high}.selection"),
            format!("op:{first}.selection")
        )),
        "{q}"
    );
    assert!(!w.contains(&(
        format!("sel:{low}.selection"),
        format!("op:{first}.selection")
    )));
}

#[test]
fn ng283_wiring_into_a_row_puts_it_below_that_row_and_unwiring_closes_up() {
    let (mut e, id, [first, second], low, _) = bevels();
    let level = format!("stack:{id}");
    // A Symmetric row on the second bevel: wire the first bevel's
    // selection under it, so it's mirrored there.
    let at = format!("op:{id}:{second}");
    ok(
        &mut e,
        &format!("selop.create type:operandi.symmetric.selop item:{at}"),
    );
    let sym = selections(&e, id, second)[0];
    ok(
        &mut e,
        &format!(
            "operandi.graph.connect level:{level} from:sel:{low}.selection to:sel:{sym}.selection"
        ),
    );
    assert_eq!(selections(&e, id, second), vec![low, sym]);
    // One undo step.
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(selections(&e, id, second), vec![sym]);
    e.dispatch(Command::Redo).unwrap();
    // Taking the wire into the Symmetric row away unlinks the row below.
    ok(
        &mut e,
        &format!("operandi.graph.disconnect level:{level} to:sel:{sym}.selection"),
    );
    assert_eq!(selections(&e, id, second), vec![sym]);
    assert_eq!(
        selections(&e, id, first),
        vec![low],
        "the first bevel keeps it"
    );
}

#[test]
fn ng284_falloffs_chain_the_same_way() {
    let (mut e, id, [first, _], _, low) = bevels();
    let at = format!("op:{id}:{first}");
    ok(&mut e, &format!("meshop.falloffAdd type:radial op:{at}"));
    let high = *sel_and_falloffs(&e, id, first).1.last().unwrap();
    let q = read(&mut e, &format!("operandi.graph.query level:stack:{id}"));
    let w = wires(&q);
    assert!(
        w.contains(&(
            format!("falloff:{low}.falloff"),
            format!("falloff:{high}.falloff")
        )),
        "{q}"
    );
    assert!(
        w.contains(&(
            format!("falloff:{high}.falloff"),
            format!("op:{first}.falloff")
        )),
        "{q}"
    );
}

#[test]
fn ng285_steps_say_what_symmetry_and_work_plane_set_for_them() {
    let (mut e, id, ops) = stack(&[CUBE, SYMMETRY, BEVEL, WORK_PLANE, CUBE]);
    let k = |i: usize| format!("op:{}", ops[i]);
    ok(
        &mut e,
        &format!("selop.create type:index.selop.item item:op:{id}:{}", ops[2]),
    );
    ok(
        &mut e,
        &format!(
            "item.channel name:offsety value:0.5 item:op:{id}:{}",
            ops[3]
        ),
    );
    let q = read(&mut e, &format!("operandi.graph.query level:stack:{id}"));
    // The Bevel has a selection, so Symmetry mirrors it; the Cube after
    // Work Plane is placed on it; the first Cube has neither.
    assert_eq!(notes(&q, &k(2)), vec!["mirrored X".to_owned()]);
    assert_eq!(notes(&q, &k(4)), vec!["on Work Plane".to_owned()]);
    assert!(notes(&q, &k(0)).is_empty());
    // The pipe steps stay on the chain (NG-285).
    assert!(wires(&q).contains(&(format!("{}.mesh", k(1)), format!("{}.mesh", k(2)))));
    // Turned off, Symmetry sets nothing.
    ok(
        &mut e,
        &format!("deformer.enable deformer:op:{id}:{} enable:false", ops[1]),
    );
    let q = read(&mut e, &format!("operandi.graph.query level:stack:{id}"));
    assert!(notes(&q, &k(2)).is_empty());
}
