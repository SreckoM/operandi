//! Node graph 1.4 (#1386): nodegraph ports on the rig level (NG-64..66),
//! through `operandi.graph.ngPort*`.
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

/// A scene with one item whose pos.X is mapped as an output, on a saved
/// workspace: (item id, workspace id).
fn scene(e: &mut Editor) -> (u64, u64) {
    e.scene.new_mesh().unwrap();
    let a = e.scene.items.last().unwrap().id;
    ok(
        e,
        &format!("operandi.graph.map node:item:{a} channel:pos.X as:output"),
    );
    ok(
        e,
        &format!("operandi.rig.workspaceAdd name:Main place:{{item:{a}@0/0}}"),
    );
    let ws = e.scene.animation.rig.workspaces[0].id;
    (a, ws)
}

#[test]
fn ng64_a_port_made_from_an_output_is_named_scoped_and_placed() {
    let mut e = Editor::default();
    let (a, ws) = scene(&mut e);
    ok(
        &mut e,
        &format!(
            "operandi.graph.ngPortAdd workspace:{ws} node:item:{a} channel:pos.X name:Height scope:global at:200/40"
        ),
    );
    let p = &e.scene.animation.rig.graph_ports[0];
    assert_eq!((p.name.as_str(), p.global), ("Height", true));
    assert_eq!(
        (p.node.as_str(), p.channel.as_str()),
        (format!("item:{a}").as_str(), "pos.X")
    );
    assert_eq!(p.instances.len(), 1);
    let i = &p.instances[0];
    assert_eq!((i.workspace, i.x, i.y, i.receiving), (ws, 200., 40., true));
    let q = command_exec::answer(&e, "operandi.graph.ngPorts", &Default::default())
        .unwrap()
        .unwrap();
    assert!(q.contains("\"Height\""), "{q}");
}

#[test]
fn ng64_the_default_name_is_the_source_and_names_stay_unique() {
    let mut e = Editor::default();
    let (a, ws) = scene(&mut e);
    let name =
        operandi_core::rigging::graph_ports::default_name(&e.scene, &format!("item:{a}"), "pos.X");
    assert!(name.ends_with(" pos.X"), "{name}");
    ok(
        &mut e,
        &format!("operandi.graph.ngPortAdd workspace:{ws} node:item:{a} channel:pos.X at:0/0"),
    );
    let p = &e.scene.animation.rig.graph_ports[0];
    assert_eq!(p.name, name);
    assert!(!p.global, "local by default (NG-66)");
    // The output already feeds a port: refused (NG-188 reuses it).
    let err = refused(
        &mut e,
        &format!("operandi.graph.ngPortAdd workspace:{ws} node:item:{a} channel:pos.X at:0/0"),
    );
    assert!(err.contains("already feeds"), "{err}");
    // A taken name.
    ok(
        &mut e,
        &format!("operandi.graph.map node:item:{a} channel:pos.Y as:output"),
    );
    let err = refused(
        &mut e,
        &format!(
            "operandi.graph.ngPortAdd workspace:{ws} node:item:{a} channel:pos.Y name:{{{name}}} at:0/0"
        ),
    );
    assert!(err.contains("already a nodegraph port"), "{err}");
    // A missing output.
    let err = refused(
        &mut e,
        &format!("operandi.graph.ngPortAdd workspace:{ws} node:item:{a} channel:rot.Z at:0/0"),
    );
    assert!(err.contains("no output"), "{err}");
}

#[test]
fn ng65_move_rename_rescope_and_delete_are_one_undo_step_each_and_save() {
    let mut e = Editor::default();
    let (a, ws) = scene(&mut e);
    ok(
        &mut e,
        &format!(
            "operandi.graph.ngPortAdd workspace:{ws} node:item:{a} channel:pos.X name:H at:0/0"
        ),
    );
    let id = e.scene.animation.rig.graph_ports[0].id;
    ok(
        &mut e,
        &format!("operandi.graph.ngPortMove port:{id} at:30/50"),
    );
    ok(
        &mut e,
        &format!("operandi.graph.ngPortSet port:{id} name:Lift scope:global"),
    );
    let p = &e.scene.animation.rig.graph_ports[0];
    assert_eq!(
        (p.name.as_str(), p.global, p.instances[0].x),
        ("Lift", true, 30.)
    );
    let back = persistence::decode(&persistence::encode(&e.scene).unwrap()).unwrap();
    assert_eq!(back.animation.rig, e.scene.animation.rig);
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene.animation.rig.graph_ports[0].name, "H");
    ok(&mut e, &format!("operandi.graph.ngPortRemove port:{id}"));
    assert!(e.scene.animation.rig.graph_ports.is_empty());
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene.animation.rig.graph_ports.len(), 1);
    let err = refused(
        &mut e,
        &format!("operandi.graph.ngPortSet port:{id} name:{{}}"),
    );
    assert!(err.contains("empty"), "{err}");
}

#[test]
fn ng189_a_giving_instance_feeds_inputs_and_can_be_removed() {
    let mut e = Editor::default();
    let (a, ws) = scene(&mut e);
    e.scene.new_mesh().unwrap();
    let b = e.scene.items.last().unwrap().id;
    ok(
        &mut e,
        &format!("operandi.graph.map node:item:{b} channel:pos.Y as:input"),
    );
    ok(
        &mut e,
        &format!(
            "operandi.graph.ngPortAdd workspace:{ws} node:item:{a} channel:pos.X name:H at:0/0"
        ),
    );
    let id = e.scene.animation.rig.graph_ports[0].id;
    ok(
        &mut e,
        &format!(
            "operandi.graph.ngPortPlace port:{id} workspace:{ws} at:300/0 feeds:item:{b}|pos.Y"
        ),
    );
    let i = &e.scene.animation.rig.graph_ports[0].instances[1];
    assert!(!i.receiving);
    assert_eq!(i.feeds, [format!("item:{b}|pos.Y")]);
    // Never back into its own source's node.
    let err = refused(
        &mut e,
        &format!("operandi.graph.ngPortFeed port:{id} instance:1 feeds:item:{a}|pos.X"),
    );
    assert!(err.contains("node it comes from"), "{err}");
    // The receiving instance can't be unplaced, nor feed.
    let err = refused(
        &mut e,
        &format!("operandi.graph.ngPortUnplace port:{id} instance:0"),
    );
    assert!(err.contains("receiving"), "{err}");
    ok(
        &mut e,
        &format!("operandi.graph.ngPortUnplace port:{id} instance:1"),
    );
    assert_eq!(e.scene.animation.rig.graph_ports[0].instances.len(), 1);
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene.animation.rig.graph_ports[0].instances.len(), 2);
}

#[test]
fn ng69_unbind_keeps_the_giving_instances_and_bind_gives_a_new_source() {
    let mut e = Editor::default();
    let (a, ws) = scene(&mut e);
    e.scene.new_mesh().unwrap();
    let b = e.scene.items.last().unwrap().id;
    e.scene.new_mesh().unwrap();
    let c = e.scene.items.last().unwrap().id;
    ok(
        &mut e,
        &format!("operandi.graph.map node:item:{b} channel:pos.Y as:input"),
    );
    ok(
        &mut e,
        &format!("operandi.graph.map node:item:{b} channel:pos.Z as:output"),
    );
    ok(
        &mut e,
        &format!("operandi.graph.map node:item:{c} channel:pos.X as:output"),
    );
    ok(
        &mut e,
        &format!(
            "operandi.graph.ngPortAdd workspace:{ws} node:item:{a} channel:pos.X name:H at:0/0"
        ),
    );
    let id = e.scene.animation.rig.graph_ports[0].id;
    ok(
        &mut e,
        &format!(
            "operandi.graph.ngPortPlace port:{id} workspace:{ws} at:300/0 feeds:item:{b}|pos.Y"
        ),
    );
    // A bound port can't be bound again.
    let bind = |node: u64, ch: &str| {
        format!(
            "operandi.graph.ngPortBind port:{id} workspace:{ws} node:item:{node} channel:{ch} at:10/10"
        )
    };
    let err = refused(&mut e, &bind(c, "pos.X"));
    assert!(err.contains("already has a source"), "{err}");

    ok(&mut e, &format!("operandi.graph.ngPortUnbind port:{id}"));
    let p = &e.scene.animation.rig.graph_ports[0];
    assert!(p.node.is_empty() && p.channel.is_empty());
    assert_eq!(p.instances.len(), 1, "the receiving instance goes");
    assert_eq!(p.instances[0].feeds, [format!("item:{b}|pos.Y")]);
    // Unbound ports save and reopen.
    let back = persistence::decode(&persistence::encode(&e.scene).unwrap()).unwrap();
    assert_eq!(back.animation.rig, e.scene.animation.rig);

    // Never from the node it feeds.
    let err = refused(&mut e, &bind(b, "pos.Z"));
    assert!(err.contains("node it comes from"), "{err}");
    ok(&mut e, &bind(c, "pos.X"));
    let p = &e.scene.animation.rig.graph_ports[0];
    assert_eq!(
        (p.node.as_str(), p.channel.as_str()),
        (format!("item:{c}").as_str(), "pos.X")
    );
    assert!(p.instances[0].receiving && !p.instances[1].receiving);
    assert_eq!((p.instances[0].x, p.instances[0].y), (10., 10.));

    e.dispatch(Command::Undo).unwrap();
    assert!(e.scene.animation.rig.graph_ports[0].node.is_empty());
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(
        e.scene.animation.rig.graph_ports[0].node,
        format!("item:{a}")
    );
    assert_eq!(e.scene.animation.rig.graph_ports[0].instances.len(), 2);
}
