//! Show values and live value tooltips on the rig Schematic (NG-137).
use eframe::egui::Shape;
use operandi_core::animation::ChannelKey;
use operandi_core::rigging::schematic_pages::PageId;

use super::schematic_canvas_tests::Rig;
use crate::node_canvas::geometry::Hits;
use crate::node_canvas::model::{BoxId, CanvasModel, PortRef, Side, Wire};

fn texts(shapes: &[Shape]) -> Vec<String> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text(t) => Some(t.galley.job.text.clone()),
            _ => None,
        })
        .collect()
}

/// The rig scene drawn compact, with item 0's pos.X (which feeds the
/// math piece) at 1.25.
fn compact_rig() -> (Rig, u64) {
    let mut rig = Rig::new();
    rig.s.a.ui_preferences.graph_compact = true;
    let key = ChannelKey::new(rig.s.ids[0], "pos.X");
    operandi_core::animation::write(&mut rig.s.a.editor.scene, &key, 1.25).unwrap();
    let Some(PageId::Saved(ws)) = rig.s.a.schematic.page else {
        panic!("a saved page");
    };
    rig.frame(vec![]);
    (rig, ws)
}

#[test]
fn ng137_values_label_connected_ports_while_the_page_shows_them() {
    let (mut rig, ws) = compact_rig();
    let (shapes, _) = rig.frame(vec![]);
    assert!(
        !texts(&shapes).contains(&"1.25".to_owned()),
        "off by default"
    );
    rig.s
        .a
        .execute(&format!("operandi.graph.showValues workspace:{ws}"));
    let (shapes, _) = rig.frame(vec![]);
    let shown = texts(&shapes);
    // Item 0's pos.X output and the math piece's input A carry it, and
    // the piece passes A through: its output and the rot.Y it drives.
    assert_eq!(
        shown.iter().filter(|t| *t == "1.25").count(),
        4,
        "{shown:?}"
    );
    // Undo hides them again: the toggle is one step on the page.
    rig.s.a.execute("undo");
    let (shapes, _) = rig.frame(vec![]);
    assert!(!texts(&shapes).contains(&"1.25".to_owned()));
}

#[test]
fn ng137_hovering_a_port_or_its_wire_gives_its_value() {
    let (mut rig, ws) = compact_rig();
    let page = PageId::Saved(ws);
    let view = rig.s.a.schematic_page(page);
    let mut model = CanvasModel::default();
    let port = PortRef {
        node: BoxId(format!("item:{}", rig.s.ids[0])),
        port: "pos.X".into(),
        side: Side::Output,
    };
    let hits = Hits {
        port: Some(port.clone()),
        ..Hits::default()
    };
    let tip = rig.s.a.schematic_value_tip(&hits, &view, &model);
    assert_eq!(tip.as_deref(), Some("pos.X = 1.25"));
    // A wire hovered: the value its output carries.
    model.wires.push(Wire {
        id: "w".into(),
        from: port,
        ..Wire::default()
    });
    let hits = Hits {
        wire: Some("w".into()),
        ..Hits::default()
    };
    let tip = rig.s.a.schematic_value_tip(&hits, &view, &model);
    assert_eq!(tip.as_deref(), Some("pos.X = 1.25"));
    // Nothing under the pointer: no tooltip.
    assert_eq!(
        rig.s.a.schematic_value_tip(&Hits::default(), &view, &model),
        None
    );
}
