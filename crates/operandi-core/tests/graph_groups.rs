//! Node graph 1.3 (#1385): groups on the rig level (NG-53..59), through
//! `operandi.graph.group*`.
use operandi_core::*;

fn line(e: &mut Editor, text: &str) -> Result<Option<String>> {
    command_line::run_line(e, text).expect("headless")
}

fn ok(e: &mut Editor, text: &str) {
    if let Err(err) = line(e, text) {
        panic!("{text}: {err}");
    }
}

fn refused(e: &mut Editor, text: &str) -> String {
    let before = e.scene.animation.rig.clone();
    let err = line(e, text).unwrap_err();
    assert_eq!(
        e.scene.animation.rig, before,
        "a refusal changes nothing: {err}"
    );
    err
}

/// Three items: a's pos.X drives b's pos.Y through link piece l1, and
/// b's pos.Z drives c's pos.Y through l2. Returns [a, b, c, l1, l2].
fn chain(e: &mut Editor) -> [String; 5] {
    let mut keys = vec![];
    for _ in 0..3 {
        e.scene.new_mesh().unwrap();
        keys.push(format!("item:{}", e.scene.items.last().unwrap().id));
    }
    let [a, b, c] = [keys[0].clone(), keys[1].clone(), keys[2].clone()];
    for (node, ch, side) in [
        (&a, "pos.X", "output"),
        (&b, "pos.Y", "input"),
        (&b, "pos.Z", "output"),
        (&c, "pos.Y", "input"),
    ] {
        ok(
            e,
            &format!("operandi.graph.map node:{node} channel:{ch} as:{side}"),
        );
    }
    let id = |k: &str| k.trim_start_matches("item:").to_owned();
    let last = |e: &Editor| format!("piece:{}", e.scene.animation.rig.pieces.last().unwrap().id);
    ok(
        e,
        &format!(
            "operandi.rig.linkAdd driven:{}:pos.Y driver:{}:pos.X mode:relationship",
            id(&b),
            id(&a)
        ),
    );
    let l1 = last(e);
    ok(
        e,
        &format!(
            "operandi.rig.linkAdd driven:{}:pos.Y driver:{}:pos.Z mode:relationship",
            id(&c),
            id(&b)
        ),
    );
    let l2 = last(e);
    [a, b, c, l1, l2]
}

/// Each port's source on a side of the listed group `i`.
fn sources(list: &serde_json::Value, i: usize, side: &str) -> Vec<String> {
    list[i][side]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["source"].as_str().unwrap_or("").to_owned())
        .collect()
}

fn groups(e: &Editor) -> serde_json::Value {
    let text = command_line::run_line(&mut e.clone(), "operandi.graph.groups")
        .expect("headless")
        .unwrap()
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn ng215_grouping_needs_two_nodes_and_makes_ports_from_the_wires() {
    let mut e = Editor::default();
    let [_a, b, c, l1, l2] = chain(&mut e);
    let wires = e.scene.animation.rig.clone().pieces;
    let err = refused(&mut e, &format!("operandi.graph.group nodes:{b}"));
    assert!(err.contains("two or more"), "{err}");
    let err = refused(&mut e, "operandi.graph.group nodes:item:999,item:998");
    assert!(err.contains("No node"), "{err}");

    ok(
        &mut e,
        &format!("operandi.graph.group nodes:{b},{c},{l2} name:Arm"),
    );
    let g = &e.scene.animation.rig.graph_groups[0];
    assert_eq!(g.name, "Arm");
    assert_eq!(g.members, [b.clone(), c.clone(), l2.clone()]);
    // NG-57: the rig's wires don't change.
    assert_eq!(e.scene.animation.rig.pieces, wires);
    // NG-59: one input for l1's value; b to c stays inside.
    let list = groups(&e);
    assert_eq!(sources(&list, 0, "inputs"), [format!("{l1}|out")]);
    assert!(sources(&list, 0, "outputs").is_empty());

    // Saved and reopened.
    let back = persistence::decode(&persistence::encode(&e.scene).unwrap()).unwrap();
    assert_eq!(back.animation.rig, e.scene.animation.rig);
    e.dispatch(Command::Undo).unwrap();
    assert!(e.scene.animation.rig.graph_groups.is_empty());
}

#[test]
fn ng53_groups_nest_and_ungroup_puts_members_back() {
    let mut e = Editor::default();
    let [a, b, c, l1, l2] = chain(&mut e);
    ok(&mut e, &format!("operandi.graph.group nodes:{a},{b},{l1}"));
    let inner = e.scene.animation.rig.graph_groups[0].id;
    // Mixed parents are refused.
    let err = refused(&mut e, &format!("operandi.graph.group nodes:{a},{c}"));
    assert!(err.contains("same group"), "{err}");
    ok(
        &mut e,
        &format!("operandi.graph.group nodes:group:{inner},{c},{l2} name:Outer"),
    );
    let outer = e.scene.animation.rig.graph_groups[1].id;
    assert_eq!(e.scene.animation.rig.graph_groups[0].parent, Some(outer));
    assert_eq!(e.scene.animation.rig.graph_groups[0].name, "Group");
    // The inner group's output carries b's pos.Z to c, inside Outer.
    let list = groups(&e);
    assert_eq!(sources(&list, 0, "outputs"), [format!("{b}|pos.Z")]);
    assert!(sources(&list, 1, "inputs").is_empty());

    ok(&mut e, &format!("operandi.graph.ungroup group:{outer}"));
    let g = &e.scene.animation.rig.graph_groups;
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].parent, None, "the inner group is back at the top");
    ok(&mut e, &format!("operandi.graph.ungroup group:{inner}"));
    assert!(e.scene.animation.rig.graph_groups.is_empty());
    e.dispatch(Command::Undo).unwrap();
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene.animation.rig.graph_groups.len(), 2);
}

#[test]
fn ng127a_a_group_opens_and_closes_per_workspace_and_renames() {
    let mut e = Editor::default();
    let [a, b, ..] = chain(&mut e);
    ok(
        &mut e,
        &format!("operandi.rig.workspaceAdd name:Main place:{{{a}@0/0,{b}@200/0}}"),
    );
    let ws = e.scene.animation.rig.workspaces[0].id;
    ok(&mut e, &format!("operandi.graph.group nodes:{a},{b}"));
    let id = e.scene.animation.rig.graph_groups[0].id;
    ok(
        &mut e,
        &format!("operandi.graph.groupOpen group:{id} workspace:{ws}"),
    );
    assert_eq!(e.scene.animation.rig.graph_groups[0].closed, [ws]);
    ok(
        &mut e,
        &format!("operandi.graph.groupOpen group:{id} workspace:{ws} open:true"),
    );
    assert!(e.scene.animation.rig.graph_groups[0].closed.is_empty());
    ok(
        &mut e,
        &format!("operandi.graph.groupRename group:group:{id} name:Legs"),
    );
    assert_eq!(e.scene.animation.rig.graph_groups[0].name, "Legs");
    let err = refused(
        &mut e,
        &format!("operandi.graph.groupRename group:{id} name:{{}}"),
    );
    assert!(err.contains("empty"), "{err}");
}

#[test]
fn ng218_group_move_takes_nodes_in_out_and_across_and_removes_empty_groups() {
    let mut e = Editor::default();
    let [a, b, c, l1, l2] = chain(&mut e);
    ok(
        &mut e,
        &format!("operandi.graph.group nodes:{a},{l1} name:A"),
    );
    ok(
        &mut e,
        &format!("operandi.graph.group nodes:{c},{l2} name:C"),
    );
    let [ga, gc] = [0, 1].map(|i| e.scene.animation.rig.graph_groups[i].id);
    let wires = e.scene.animation.rig.pieces.clone();
    // In: b joins A; its wire from l1 is now inside, so A's output
    // carries b's pos.Z (NG-59b).
    ok(
        &mut e,
        &format!("operandi.graph.groupMove nodes:{b} group:{ga}"),
    );
    assert!(e.scene.animation.rig.graph_groups[0].members.contains(&b));
    assert_eq!(sources(&groups(&e), 0, "outputs"), [format!("{b}|pos.Z")]);
    // Straight across, A to C, in one step (Q47).
    ok(
        &mut e,
        &format!("operandi.graph.groupMove nodes:{b} group:group:{gc}"),
    );
    assert!(e.scene.animation.rig.graph_groups[1].members.contains(&b));
    assert!(!e.scene.animation.rig.graph_groups[0].members.contains(&b));
    // Out to the level; the wires never changed (NG-57).
    ok(
        &mut e,
        &format!("operandi.graph.groupMove nodes:{b},{a},{l1} group:level"),
    );
    assert_eq!(e.scene.animation.rig.pieces, wires);
    // A is empty now, so it's gone.
    let g = &e.scene.animation.rig.graph_groups;
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].id, gc);
    let err = refused(
        &mut e,
        &format!("operandi.graph.groupMove nodes:group:{gc} group:{gc}"),
    );
    assert!(err.contains("inside itself"), "{err}");
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene.animation.rig.graph_groups.len(), 2);
}

#[test]
fn ng217_kept_ports_are_made_named_reordered_and_removed() {
    let mut e = Editor::default();
    let [a, b, c, l1, l2] = chain(&mut e);
    ok(
        &mut e,
        &format!("operandi.graph.group nodes:{b},{c},{l2} name:Arm"),
    );
    let id = e.scene.animation.rig.graph_groups[0].id;
    // A worked-out port becomes kept when renamed, and keeps its source.
    ok(
        &mut e,
        &format!("operandi.graph.groupPortSet group:{id} port:{l1}|out name:Lift"),
    );
    let list = groups(&e);
    assert_eq!(list[0]["inputs"][0]["name"], "Lift");
    assert_eq!(list[0]["inputs"][0]["key"], "#1");
    assert_eq!(sources(&list, 0, "inputs"), [format!("{l1}|out")]);
    // An input made with no wire: unused until it feeds a member (NG-128a).
    ok(
        &mut e,
        &format!("operandi.graph.groupPortAdd group:{id} name:Spare"),
    );
    let list = groups(&e);
    assert_eq!(list[0]["inputs"][1]["used"], false);
    ok(
        &mut e,
        &format!("operandi.graph.groupPortAdd group:{id} feeds:{c}|pos.X"),
    );
    let list = groups(&e);
    assert_eq!(list[0]["inputs"][2]["name"], "pos.X");
    assert_eq!(list[0]["inputs"][2]["used"], true);
    // Reordered to the front.
    ok(
        &mut e,
        &format!("operandi.graph.groupPortSet group:{id} port:#3 index:0"),
    );
    assert_eq!(groups(&e)[0]["inputs"][0]["key"], "#3");
    // Refused: an outside node as a feed, or a member as an input's source.
    let err = refused(
        &mut e,
        &format!("operandi.graph.groupPortAdd group:{id} feeds:{a}|pos.X"),
    );
    assert!(err.contains("not inside"), "{err}");
    let err = refused(
        &mut e,
        &format!("operandi.graph.groupPortSet group:{id} port:#2 source:{b}|pos.Z"),
    );
    assert!(err.contains("inside the group"), "{err}");
    ok(
        &mut e,
        &format!("operandi.graph.groupPortRemove group:{id} port:#2"),
    );
    assert_eq!(e.scene.animation.rig.graph_groups[0].ports.len(), 2);
    // Saved and reopened.
    let back = persistence::decode(&persistence::encode(&e.scene).unwrap()).unwrap();
    assert_eq!(back.animation.rig, e.scene.animation.rig);
}
