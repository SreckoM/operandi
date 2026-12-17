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

/// The shown name of the first group's kept input `#1`.
fn kept_name(e: &Editor) -> serde_json::Value {
    let list = groups(e);
    let inputs = list[0]["inputs"].as_array().unwrap();
    inputs.iter().find(|p| p["key"] == "#1").unwrap()["name"].clone()
}

/// A node's name on the rig level.
fn node_label(e: &Editor, key: &str) -> String {
    let model = rig_schematic::build(&e.scene);
    model
        .nodes
        .iter()
        .find(|n| n.key == key)
        .unwrap()
        .label
        .clone()
}

#[test]
fn ng127e_an_unnamed_port_shows_the_node_it_is_wired_to() {
    let mut e = Editor::default();
    let [a, b, c, _l1, l2] = chain(&mut e);
    ok(
        &mut e,
        &format!("operandi.graph.group nodes:{b},{c},{l2} name:Arm"),
    );
    let id = e.scene.animation.rig.graph_groups[0].id;
    // A worked-out port: the member it feeds.
    let list = groups(&e);
    assert_eq!(list[0]["inputs"][0]["name"], node_label(&e, &b));
    assert_eq!(list[0]["inputs"][0]["renamed"], false);
    // A port made with nothing wired: `none`.
    ok(&mut e, &format!("operandi.graph.groupPortAdd group:{id}"));
    assert_eq!(kept_name(&e), "none");
    // Wired only from outside: the outside node.
    ok(
        &mut e,
        &format!("operandi.graph.groupPortSet group:{id} port:#1 source:{a}|pos.X"),
    );
    assert_eq!(kept_name(&e), node_label(&e, &a));
    // Then to a member: the member wins.
    ok(
        &mut e,
        &format!("operandi.graph.groupPortSet group:{id} port:#1 feeds:{c}|pos.X"),
    );
    assert_eq!(kept_name(&e), node_label(&e, &c));
    // A name given, then cleared: back to the member's.
    ok(
        &mut e,
        &format!("operandi.graph.groupPortSet group:{id} port:#1 name:Lift"),
    );
    assert_eq!(kept_name(&e), "Lift");
    ok(
        &mut e,
        &format!("operandi.graph.groupPortSet group:{id} port:#1 name:{{}}"),
    );
    assert_eq!(kept_name(&e), node_label(&e, &c));
    let back = persistence::decode(&persistence::encode(&e.scene).unwrap()).unwrap();
    assert_eq!(back.animation.rig, e.scene.animation.rig);
}

#[test]
fn ng127e_an_output_port_keeps_outside_inputs_with_nothing_feeding_it() {
    let mut e = Editor::default();
    let [a, b, c, _l1, l2] = chain(&mut e);
    ok(
        &mut e,
        &format!("operandi.graph.group nodes:{b},{c},{l2} name:Arm"),
    );
    let id = e.scene.animation.rig.graph_groups[0].id;
    ok(
        &mut e,
        &format!("operandi.graph.groupPortAdd group:{id} side:output targets:{a}|pos.Y"),
    );
    let list = groups(&e);
    let out = &list[0]["outputs"][0];
    assert_eq!(out["targets"][0], format!("{a}|pos.Y"));
    assert_eq!(out["source"], serde_json::Value::Null);
    // Named after the outside node, its only end.
    assert_eq!(out["name"], node_label(&e, &a));
    // A member is not an outside input.
    let err = refused(
        &mut e,
        &format!("operandi.graph.groupPortSet group:{id} port:#1 targets:{b}|pos.Y"),
    );
    assert!(err.contains("inside the group"), "{err}");
    let back = persistence::decode(&persistence::encode(&e.scene).unwrap()).unwrap();
    assert_eq!(back.animation.rig, e.scene.animation.rig);
    // Saved as version 145; a named port wired on both sides keeps 140.
    let version = |e: &Editor| {
        let saved: serde_json::Value =
            serde_json::from_slice(&persistence::encode(&e.scene).unwrap()).unwrap();
        saved["version"].clone()
    };
    assert_eq!(version(&e), 145);
    ok(
        &mut e,
        &format!("operandi.graph.groupPortSet group:{id} port:#1 name:Out targets:{{}}"),
    );
    assert_eq!(version(&e), 140);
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
    assert_eq!(list[0]["inputs"][2]["name"], node_label(&e, &c));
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

/// Each node's rect on workspace `ws`: [left, top, right, bottom].
fn rects(e: &Editor, ws: u64) -> std::collections::BTreeMap<String, [f32; 4]> {
    let m = schematic_layout::Metrics::default();
    let model = rig_schematic::build(&e.scene);
    let w = e
        .scene
        .animation
        .rig
        .workspaces
        .iter()
        .find(|w| w.id == ws)
        .unwrap();
    w.nodes
        .iter()
        .map(|n| {
            let h = model
                .nodes
                .iter()
                .find(|x| x.key == n.key)
                .map_or(m.head_h + m.row_h + 6., |x| m.height(x));
            (n.key.clone(), [n.x, n.y, n.x + m.node_w, n.y + h])
        })
        .collect()
}

#[test]
fn ng212c_arrange_lays_a_group_out_as_one_block_its_frame_size() {
    use operandi_core::rigging::graph_group_arrange::room;
    let mut e = Editor::default();
    let [a, b, c, l1, l2] = chain(&mut e);
    // Everything piled on one spot, so only Arrange can pull them apart.
    ok(
        &mut e,
        &format!(
            "operandi.rig.workspaceAdd name:Main place:{{{a}@0/0,{b}@0/0,{c}@0/0,{l1}@0/0,{l2}@0/0}}"
        ),
    );
    let ws = e.scene.animation.rig.workspaces[0].id;
    ok(
        &mut e,
        &format!("operandi.graph.group nodes:{b},{l2} name:Mid"),
    );
    let id = e.scene.animation.rig.graph_groups[0].id;
    ok(
        &mut e,
        &format!("operandi.rig.schematicArrange workspace:{ws} nodes:{{{a},{b},{c},{l1},{l2}}}"),
    );
    let r = rects(&e, ws);
    let model = rig_schematic::build(&e.scene);
    let room = room(&e.scene, &model, id, false);
    let (mb, ml) = (r[&b], r[&l2]);
    let frame = [
        mb[0].min(ml[0]) - room.left,
        mb[1].min(ml[1]) - room.top,
        mb[2].max(ml[2]) + room.right,
        (mb[3].max(ml[3]) + room.bottom).max(mb[1].min(ml[1]) - room.top + room.min_h),
    ];
    let overlaps =
        |p: [f32; 4], q: [f32; 4]| p[0] < q[2] && q[0] < p[2] && p[1] < q[3] && q[1] < p[3];
    for k in [&a, &l1, &c] {
        assert!(
            !overlaps(r[k], frame),
            "{k} {:?} clear of the frame {frame:?}",
            r[k]
        );
    }
    // Inside: the member fed from outside upstream, the one feeding out
    // downstream; outside: the flow runs a, l1, the block, c.
    assert!(mb[0] < ml[0], "b before l2 inside");
    assert!(r[&l1][2] <= frame[0], "l1 upstream of the block");
    assert!(frame[2] <= r[&c][0], "c downstream of the block");
    // Arranging again changes nothing.
    let before = e.scene.animation.rig.workspaces.clone();
    ok(
        &mut e,
        &format!("operandi.rig.schematicArrange workspace:{ws} nodes:{{{a},{b},{c},{l1},{l2}}}"),
    );
    assert_eq!(e.scene.animation.rig.workspaces, before);
}

#[test]
fn ng212d_chosen_members_of_a_group_not_wholly_chosen_stay_inside_it() {
    let mut e = Editor::default();
    let [a, b, c, l1, l2] = chain(&mut e);
    ok(
        &mut e,
        &format!(
            "operandi.rig.workspaceAdd name:Main place:{{{a}@0/0,{b}@600/300,{l2}@620/310,{c}@900/0,{l1}@300/0}}"
        ),
    );
    let ws = e.scene.animation.rig.workspaces[0].id;
    ok(
        &mut e,
        &format!("operandi.graph.group nodes:{b},{l2},{c} name:Mid"),
    );
    let before = rects(&e, ws);
    let mid = |r: &std::collections::BTreeMap<String, [f32; 4]>| {
        [(r[&b][0] + r[&l2][0]) / 2., (r[&b][1] + r[&l2][1]) / 2.]
    };
    ok(
        &mut e,
        &format!("operandi.rig.schematicArrange workspace:{ws} nodes:{{{b},{l2}}}"),
    );
    let after = rects(&e, ws);
    assert_eq!(after[&c], before[&c], "c isn't chosen");
    assert_eq!(after[&a], before[&a]);
    let (m0, m1) = (mid(&before), mid(&after));
    assert!(
        (m0[0] - m1[0]).abs() < 0.5 && (m0[1] - m1[1]).abs() < 0.5,
        "in place: {m0:?} {m1:?}"
    );
    assert!(after[&b][2] <= after[&l2][0], "laid out by flow");
}

#[test]
fn ng212_arrange_with_vertical_lays_the_flow_top_to_bottom_groups_as_blocks() {
    use operandi_core::rigging::graph_group_arrange::room;
    let mut e = Editor::default();
    let [a, b, c, l1, l2] = chain(&mut e);
    ok(
        &mut e,
        &format!(
            "operandi.rig.workspaceAdd name:Main place:{{{a}@0/0,{b}@0/0,{c}@0/0,{l1}@0/0,{l2}@0/0}}"
        ),
    );
    let ws = e.scene.animation.rig.workspaces[0].id;
    ok(
        &mut e,
        &format!("operandi.graph.group nodes:{b},{l2} name:Mid"),
    );
    let id = e.scene.animation.rig.graph_groups[0].id;
    ok(
        &mut e,
        &format!(
            "operandi.rig.schematicArrange workspace:{ws} nodes:{{{a},{b},{c},{l1},{l2}}} vertical:true"
        ),
    );
    let r = rects(&e, ws);
    let model = rig_schematic::build(&e.scene);
    // Along the flow (down the page): above the members the title band
    // and the input bank, below them the output bank.
    let room = room(&e.scene, &model, id, true);
    let (mb, ml) = (r[&b], r[&l2]);
    let frame = [
        mb[0].min(ml[0]) - room.top,
        mb[1].min(ml[1]) - room.left,
        mb[2].max(ml[2]) + room.bottom,
        mb[3].max(ml[3]) + room.right,
    ];
    let overlaps =
        |p: [f32; 4], q: [f32; 4]| p[0] < q[2] && q[0] < p[2] && p[1] < q[3] && q[1] < p[3];
    for k in [&a, &l1, &c] {
        assert!(
            !overlaps(r[k], frame),
            "{k} {:?} clear of the frame {frame:?}",
            r[k]
        );
    }
    assert!(r[&a][3] <= r[&l1][1], "a above l1");
    assert!(r[&l1][3] <= frame[1], "l1 above the block");
    assert!(mb[3] <= ml[1], "b above l2 inside");
    assert!(frame[3] <= r[&c][1], "c below the block");
}
