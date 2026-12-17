//! The toolbar's Arrange picks its nodes (NG-212d): the selection, or
//! the whole page when nothing is selected, hand-placed nodes included.
use super::schematic_canvas_tests::Rig;

fn page_keys(rig: &mut Rig) -> Vec<String> {
    let page = rig.s.a.schematic.page.expect("a page");
    rig.s
        .a
        .schematic_page(page)
        .positions
        .keys()
        .cloned()
        .collect()
}

fn clear(rig: &mut Rig) {
    rig.s.a.schematic.selected_nodes.clear();
    rig.s.a.editor.scene.selection.item = None;
    rig.s.a.editor.scene.selection.also.clear();
}

#[test]
fn ng212d_nothing_selected_arranges_every_node_on_the_page() {
    let mut rig = Rig::new();
    clear(&mut rig);
    let all = page_keys(&mut rig);
    assert!(all.len() > 1, "the test page has several nodes");
    let page = rig.s.a.schematic.page.unwrap();
    let view = rig.s.a.schematic_page(page);
    assert_eq!(rig.s.a.schematic_arrange_keys(&view), Ok(all));
}

#[test]
fn ng212d_one_node_selected_says_why_and_two_arrange_only_those() {
    let mut rig = Rig::new();
    clear(&mut rig);
    let all = page_keys(&mut rig);
    let page = rig.s.a.schematic.page.unwrap();
    let view = rig.s.a.schematic_page(page);
    rig.s.a.schematic.selected_nodes.insert(all[0].clone());
    assert!(rig.s.a.schematic_arrange_keys(&view).is_err());
    rig.s.a.schematic.selected_nodes.insert(all[1].clone());
    assert_eq!(
        rig.s.a.schematic_arrange_keys(&view),
        Ok(vec![all[0].clone(), all[1].clone()])
    );
}

#[test]
fn ng212d_items_selected_outside_the_schematic_dont_narrow_arrange() {
    let mut rig = Rig::new();
    clear(&mut rig);
    let all = page_keys(&mut rig);
    // Two items picked in the item list, nothing on the canvas.
    let ids = rig.s.ids;
    rig.s.a.editor.scene.selection.item = Some(ids[0]);
    rig.s.a.editor.scene.selection.also = vec![ids[1]].into();
    let page = rig.s.a.schematic.page.unwrap();
    let view = rig.s.a.schematic_page(page);
    assert_eq!(rig.s.a.schematic_arrange_keys(&view), Ok(all.clone()));
}

#[test]
fn ng212_arrange_runs_top_to_bottom_when_the_flow_runs_down() {
    let mut rig = Rig::new();
    clear(&mut rig);
    let page = rig.s.a.schematic.page.unwrap();
    let view = rig.s.a.schematic_page(page);
    rig.s.a.ui_preferences.rig_vertical = true;
    let line = rig.s.a.schematic_arrange_line(&view).expect("a line");
    assert!(line.contains(" vertical:true"), "{line}");
    rig.s.a.ui_preferences.rig_vertical = false;
    let line = rig.s.a.schematic_arrange_line(&view).expect("a line");
    assert!(!line.contains("vertical"), "{line}");
}
