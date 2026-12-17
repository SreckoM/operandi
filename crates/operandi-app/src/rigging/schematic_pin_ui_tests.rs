//! P, the Pin button, the safe zone and the status after Arrange on the
//! rig Schematic (NG-212b, NG-212e, NG-212f).
use super::schematic_canvas_tests::Rig;

fn pinned(rig: &Rig, key: &str) -> bool {
    rig.s.a.editor.scene.animation.rig.workspaces[0]
        .nodes
        .iter()
        .any(|n| n.key == key && n.pin)
}

#[test]
fn ng212e_p_pins_then_unpins_the_selected_nodes() {
    let mut rig = Rig::new();
    let a = format!("item:{}", rig.s.ids[0]);
    rig.s.a.schematic.selected_nodes = [a.clone()].into();
    rig.s.a.execute("operandi.graph.pinSelection");
    let (_, lines) = rig.frame(vec![]);
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("operandi.graph.pin ") && l.contains(&a)),
        "{lines:?}"
    );
    assert!(pinned(&rig, &a));
    rig.s.a.execute("operandi.graph.pinSelection");
    rig.frame(vec![]);
    assert!(!pinned(&rig, &a), "P again unpins");
    // Nothing selected: nothing to pin, and the canvas says so.
    rig.s.a.schematic.selected_nodes.clear();
    rig.s.a.execute("operandi.graph.pinSelection");
    let (_, lines) = rig.frame(vec![]);
    assert!(!lines.iter().any(|l| l.starts_with("operandi.graph.pin ")));
    assert_eq!(
        rig.s.a.schematic.note.as_deref(),
        Some("Select nodes to pin them")
    );
}

#[test]
fn ng212e_arrange_says_how_many_crossings_and_pins() {
    let mut rig = Rig::new();
    let a = format!("item:{}", rig.s.ids[0]);
    rig.s.a.schematic.selected_nodes = [a.clone()].into();
    rig.s.a.execute("operandi.graph.pinSelection");
    rig.frame(vec![]);
    let before = rig.s.a.editor.scene.animation.rig.workspaces[0]
        .nodes
        .iter()
        .find(|n| n.key == a)
        .map(|n| [n.x, n.y]);
    rig.s.a.schematic.selected_nodes.clear();
    let page = rig.s.a.schematic.page.unwrap();
    let view = rig.s.a.schematic_page(page);
    let line = rig.s.a.schematic_arrange_line(&view).expect("a line");
    let ws = rig.s.a.editor.scene.animation.rig.workspaces[0].id;
    rig.s
        .a
        .schematic_run(vec![line.replace("{ws}", &ws.to_string())]);
    let note = rig.s.a.schematic.note.clone().unwrap_or_default();
    assert!(
        note.starts_with("Arrange: ")
            && note.contains("crossings before")
            && note.ends_with("1 pinned node stayed"),
        "{note}"
    );
    let after = rig.s.a.editor.scene.animation.rig.workspaces[0]
        .nodes
        .iter()
        .find(|n| n.key == a)
        .map(|n| [n.x, n.y]);
    assert_eq!(before, after, "the pinned node stayed");
}

#[test]
fn ng212f_the_safe_zone_is_a_preference_arrange_passes_on() {
    let mut rig = Rig::new();
    rig.s.a.schematic.selected_nodes.clear();
    let page = rig.s.a.schematic.page.unwrap();
    let view = rig.s.a.schematic_page(page);
    let line = rig.s.a.schematic_arrange_line(&view).expect("a line");
    assert!(
        !line.contains("safeZone"),
        "the default isn't spelt out: {line}"
    );
    rig.s.a.execute("operandi.graph.arrangeSafeZone value:40");
    assert_eq!(rig.s.a.ui_preferences.arrange_safe_zone, 40);
    let line = rig.s.a.schematic_arrange_line(&view).expect("a line");
    assert!(line.contains(" safeZone:40"), "{line}");
    rig.s.a.execute("operandi.graph.arrangeSafeZone value:-3");
    assert_eq!(rig.s.a.ui_preferences.arrange_safe_zone, 40, "refused");
    assert!(
        rig.s.a.status.contains("value is a number"),
        "{}",
        rig.s.a.status
    );
}
