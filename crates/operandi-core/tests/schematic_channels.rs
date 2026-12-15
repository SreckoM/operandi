//! #54, NG-177: channels dragged into the Schematic: their item comes
//! onto the page (where it isn't yet) with those channels mapped on its
//! node, as outputs unless as:input says otherwise, one undo step. Old
//! files' per-page channels become mapped outputs when read.
use operandi_core::rigging::rig_node_maps;
use operandi_core::schematic_layout::Metrics;
use operandi_core::schematic_pages::{self, PageId};
use operandi_core::*;

fn line(e: &mut Editor, text: &str) -> Result<Option<String>> {
    command_line::run_line(e, text).expect("a headless command line")
}
fn ok(e: &mut Editor, text: &str) {
    line(e, text).unwrap_or_else(|err| panic!("{text}: {err}"));
}

fn scene() -> (Editor, u64, u64) {
    let mut e = Editor::default();
    e.dispatch(Command::NewMesh).unwrap();
    let mesh = e.scene.active().unwrap().id;
    ok(&mut e, "operandi.rig.workspaceAdd name:Arms");
    let ws = e.scene.animation.rig.workspaces.last().unwrap().id;
    (e, mesh, ws)
}

#[test]
fn dropped_channels_put_their_item_on_the_page_with_ports() {
    let (mut e, mesh, ws) = scene();
    let undo = e.history.undo.len();
    ok(
        &mut e,
        &format!(
            "operandi.rig.schematicChannels workspace:{ws} channels:{mesh}:pos.X,{mesh}:rot.Y at:40/60"
        ),
    );
    assert_eq!(e.history.undo.len(), undo + 1, "one undo step");
    let view = schematic_pages::page(&e.scene, PageId::Saved(ws), &Metrics::default());
    let key = format!("item:{mesh}");
    let node = view
        .schematic
        .nodes
        .iter()
        .find(|n| n.key == key)
        .expect("the item is on the page");
    for port in ["pos.X", "rot.Y"] {
        assert!(
            node.outputs.iter().any(|p| p == port),
            "{port}: {:?} {:?}",
            node.outputs,
            e.scene.animation.rig.node_maps
        );
        assert!(
            !node.inputs.iter().any(|p| p == port),
            "{port}: output only"
        );
    }
    assert_eq!(view.positions[&key], [40., 60.]);
    // Again with one more: the item stays put and gains the port.
    ok(
        &mut e,
        &format!("operandi.rig.schematicChannels workspace:{ws} channels:{mesh}:scl.Z at:300/300"),
    );
    let view = schematic_pages::page(&e.scene, PageId::Saved(ws), &Metrics::default());
    assert_eq!(view.positions[&key], [40., 60.], "already there: not moved");
    let node = view.schematic.nodes.iter().find(|n| n.key == key).unwrap();
    assert!(node.outputs.iter().any(|p| p == "scl.Z"));
    // Undo takes back one drop at a time. The mapping is node data, not
    // page data (NG-17a).
    e.dispatch(Command::Undo).unwrap();
    let map = rig_node_maps::map_of(&e.scene, mesh).expect("mapped");
    assert_eq!(map.outputs, vec!["pos.X".to_owned(), "rot.Y".to_owned()]);
    let w = &e.scene.animation.rig.workspaces.last().unwrap().nodes[0];
    assert!(w.channels.is_empty());
}

#[test]
fn as_input_maps_a_dropped_channel_as_an_input() {
    let (mut e, mesh, ws) = scene();
    ok(
        &mut e,
        &format!("operandi.rig.schematicChannels workspace:{ws} channels:{mesh}:pos.Y as:input"),
    );
    let map = rig_node_maps::map_of(&e.scene, mesh).expect("mapped");
    assert_eq!(map.inputs, vec!["pos.Y".to_owned()]);
    // Dropped again, as an output: already shown, left as it is.
    ok(
        &mut e,
        &format!("operandi.rig.schematicChannels workspace:{ws} channels:{mesh}:pos.Y"),
    );
    let map = rig_node_maps::map_of(&e.scene, mesh).expect("mapped");
    assert_eq!(map.inputs, vec!["pos.Y".to_owned()]);
    assert!(map.outputs.is_empty());
    let err = line(
        &mut e,
        &format!("operandi.rig.schematicChannels workspace:{ws} channels:{mesh}:pos.Y as:none"),
    )
    .unwrap_err();
    assert!(err.contains("none"), "{err}");
}

#[test]
fn old_files_page_channels_become_mapped_outputs_when_read() {
    let (mut e, mesh, ws) = scene();
    ok(
        &mut e,
        &format!("operandi.rig.schematicPlace workspace:{ws} place:item:{mesh}@10/10"),
    );
    // What an older build saved: the channels on the page's node.
    let w = e
        .scene
        .animation
        .rig
        .workspaces
        .iter_mut()
        .find(|w| w.id == ws)
        .unwrap();
    w.nodes[0].channels = vec!["pos.X".into(), "rot.Z".into()];
    let dir = std::env::temp_dir().join(format!("op-page-channels-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("old.opscene");
    persistence::save(&path, &e.scene).unwrap();
    let scene = persistence::load(&path).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    let map = rig_node_maps::map_of(&scene, mesh).expect("mapped");
    assert_eq!(map.outputs, vec!["pos.X".to_owned(), "rot.Z".to_owned()]);
    assert!(map.inputs.is_empty());
    let w = scene
        .animation
        .rig
        .workspaces
        .iter()
        .find(|w| w.id == ws)
        .unwrap();
    assert!(w.nodes.iter().all(|n| n.channels.is_empty()));
}

#[test]
fn bad_channels_are_refused() {
    let (mut e, mesh, ws) = scene();
    let err = line(
        &mut e,
        &format!("operandi.rig.schematicChannels workspace:{ws} channels:{mesh}:nothing.here"),
    )
    .unwrap_err();
    assert!(err.contains("nothing.here"), "{err}");
    let err = line(
        &mut e,
        &format!("operandi.rig.schematicChannels workspace:{ws} channels:999:pos.X"),
    )
    .unwrap_err();
    assert!(!err.is_empty());
}
