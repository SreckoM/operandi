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
