//! Delete on the rig Schematic (Sylvain, 2026-12-17): item nodes leave
//! the page; pieces and groups, with all they hold, are deleted for good.
use operandi_core::rigging::graph_groups;
use operandi_core::schematic_pages::{self, PageId};

use super::schematic_canvas_tests::Rig;
use super::schematic_delete::{item_wires, plan};

fn run(rig: &mut Rig, line: &str) {
    rig.s.a.execute(line);
    assert!(
        rig.s.a.history.log.records.back().is_some_and(|r| r.ok),
        "{line}: {}",
        rig.s.a.status
    );
}

#[test]
fn deleting_a_group_takes_everything_inside_it() {
    let mut rig = Rig::new();
    let (a, b, piece) = (rig.item(0), rig.item(1), rig.piece_key());
    run(
        &mut rig,
        &format!("operandi.graph.group nodes:{a},{piece} name:Inner"),
    );
    let inner = graph_groups::groups(&rig.s.a.editor.scene)[0].id;
    let inner_key = graph_groups::group_key(inner);
    run(
        &mut rig,
        &format!("operandi.graph.group nodes:{inner_key},{b} name:Outer"),
    );
    let scene = &rig.s.a.editor.scene;
    let outer = graph_groups::groups(scene)
        .iter()
        .find(|g| g.id != inner)
        .unwrap()
        .id;
    let ws = scene.animation.rig.workspaces[0].id;
    let p = plan(scene, PageId::Saved(ws), &[graph_groups::group_key(outer)]);
    // Innermost group first; the piece is deleted; the items only leave
    // the page.
    assert_eq!(p.groups, [inner, outer]);
    let piece_id: u64 = piece.trim_start_matches("piece:").parse().unwrap();
    assert_eq!(p.pieces, [piece_id]);
    let mut off = p.off_page.clone();
    off.sort();
    let mut want = vec![a.clone(), b.clone()];
    want.sort();
    assert_eq!(off, want);
    for line in p.lines() {
        run(&mut rig, &line);
    }
    let scene = &rig.s.a.editor.scene;
    assert!(graph_groups::groups(scene).is_empty());
    assert!(!scene.animation.rig.pieces.iter().any(|x| x.id == piece_id));
}

#[test]
fn delete_on_the_unplaced_page_deletes_pieces_and_never_saves_a_page() {
    let rig = Rig::new();
    let (a, piece) = (rig.item(0), rig.piece_key());
    let p = plan(&rig.s.a.editor.scene, PageId::Unplaced, &[a, piece]);
    // No page removal there: it would save the Unplaced page as a new one.
    assert!(p.off_page.is_empty(), "{p:?}");
    assert_eq!(p.pieces.len(), 1);
}

#[test]
fn a_plain_link_on_no_page_makes_no_unplaced_page() {
    let mut rig = Rig::new();
    // The scene's plain link (item 1's pos.X to item 2's scl.Z) is drawn
    // as a wire, so it has no node to place anywhere.
    let ws = rig.s.a.editor.scene.animation.rig.workspaces[0].id;
    let piece = rig.piece_key();
    run(
        &mut rig,
        &format!(
            "operandi.rig.remove piece:{}",
            piece.trim_start_matches("piece:")
        ),
    );
    run(
        &mut rig,
        &format!("operandi.rig.workspaceRemove workspace:{ws}"),
    );
    run(&mut rig, "operandi.rig.workspaceAdd name:Other");
    let pages = schematic_pages::pages(&rig.s.a.editor.scene);
    assert!(
        !pages.iter().any(|(p, _)| *p == PageId::Unplaced),
        "{pages:?}"
    );
}

#[test]
fn an_item_node_leaves_this_page_only_and_takes_its_wires() {
    let mut rig = Rig::new();
    let a = rig.item(0);
    let first = rig.s.a.editor.scene.animation.rig.workspaces[0].id;
    run(
        &mut rig,
        &format!("operandi.rig.workspaceAdd name:Second place:{a}@0/0"),
    );
    let scene = &rig.s.a.editor.scene;
    let second = scene.animation.rig.workspaces[1].id;
    let view = schematic_pages::page(scene, PageId::Saved(first), &Default::default());
    let p = plan(scene, PageId::Saved(first), std::slice::from_ref(&a));
    assert_eq!(p.off_page, std::slice::from_ref(&a));
    let wires = item_wires(&p, &view.schematic.wires);
    assert!(!wires.is_empty(), "the scene wires item 0");
    run(
        &mut rig,
        &format!("operandi.rig.schematicRemove workspace:{first} nodes:{{{a}}}"),
    );
    for (piece, port) in &wires {
        run(
            &mut rig,
            &format!("operandi.rig.unwire piece:{piece} port:{{{port}}}"),
        );
    }
    let scene = &rig.s.a.editor.scene;
    let on = |ws: u64| {
        scene
            .animation
            .rig
            .workspaces
            .iter()
            .find(|w| w.id == ws)
            .is_some_and(|w| w.nodes.iter().any(|n| n.key == a))
    };
    assert!(!on(first), "gone from this page");
    assert!(on(second), "still on the other page");
    let view = schematic_pages::page(scene, PageId::Saved(second), &Default::default());
    assert!(
        view.schematic
            .wires
            .iter()
            .all(|w| w.from != a && w.to != a || w.locked),
        "its wires are gone"
    );
    let id: u64 = a.trim_start_matches("item:").parse().unwrap();
    assert!(scene.items.iter().any(|i| i.id == id), "the item stays");
}
