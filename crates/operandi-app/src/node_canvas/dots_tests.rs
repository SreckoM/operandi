//! Compact boxes' free port sides and the port fan (node graph spec
//! NG-77, NG-78, NG-79, NG-130).
use super::dots::{Edge, Fan, Orientation, facing, fan_ports};
use super::geometry::ScreenGeometry;
use super::geometry_tests::{at, node, port, wire};
use super::gesture::CanvasState;
use super::model::{BoxId, CanvasModel, Display, PortRef, Side};
use super::style::CanvasStyle;
use eframe::egui::{Pos2, pos2};

/// Compact boxes: `src` with outputs `out` and `spare`, and two targets,
/// one to its right and one below it, each with an input `in`.
fn compact_trio() -> CanvasModel {
    let mut m = CanvasModel {
        boxes: vec![
            node(
                "src",
                [0., 0., 100., 30.],
                vec![
                    port("out", Side::Output, 0.),
                    port("spare", Side::Output, 0.),
                ],
            ),
            node(
                "right",
                [300., 0., 100., 30.],
                vec![port("in", Side::Input, 0.)],
            ),
            node(
                "below",
                [0., 300., 100., 30.],
                vec![port("in", Side::Input, 0.)],
            ),
        ],
        wires: vec![
            wire("r", ("src", "out"), ("right", "in")),
            wire("b", ("src", "out"), ("below", "in")),
        ],
        ..CanvasModel::default()
    };
    for b in &mut m.boxes {
        b.display = Display::Compact;
    }
    m
}

fn dots_of(geo: &ScreenGeometry, node: &str, name: &str) -> Vec<(Pos2, Edge, bool)> {
    geo.dots()
        .iter()
        .filter(|d| d.port.node.0 == node && d.port.port == name)
        .map(|d| (d.pos, d.edge, d.fan))
        .collect()
}

#[test]
fn ng77_a_compact_dot_faces_the_node_at_the_other_end_inputs_upstream_outputs_downstream() {
    let o = Orientation::Horizontal;
    let c = pos2(0., 0.);
    assert_eq!(facing(Side::Output, c, pos2(100., 10.), o), Edge::Right);
    assert_eq!(facing(Side::Output, c, pos2(10., 100.), o), Edge::Bottom);
    // An output never leaves from the left or top, even to a node behind.
    assert_eq!(facing(Side::Output, c, pos2(-100., 0.), o), Edge::Right);
    assert_eq!(facing(Side::Output, c, pos2(0., -100.), o), Edge::Bottom);
    assert_eq!(facing(Side::Input, c, pos2(-100., 0.), o), Edge::Left);
    assert_eq!(facing(Side::Input, c, pos2(0., -100.), o), Edge::Top);
}

#[test]
fn ng79_near_the_diagonal_the_orientations_side_wins() {
    let c = pos2(0., 0.);
    // 50° below the horizontal: inside the 10° margin around 45°.
    let near = pos2(100., 119.);
    assert_eq!(
        facing(Side::Output, c, near, Orientation::Horizontal),
        Edge::Right
    );
    assert_eq!(
        facing(Side::Output, c, near, Orientation::Vertical),
        Edge::Bottom
    );
    // Well past it, the other side.
    assert_eq!(
        facing(Side::Output, c, pos2(100., 200.), Orientation::Horizontal),
        Edge::Bottom
    );
}

#[test]
fn ng77_a_port_wired_two_ways_has_a_dot_on_each_edge_and_an_unwired_port_none() {
    let model = compact_trio();
    let style = CanvasStyle::default();
    let geo = ScreenGeometry::new(&model, &style, &at(1.));
    let mut out = dots_of(&geo, "src", "out");
    out.sort_by_key(|d| d.1);
    assert_eq!(
        out,
        vec![
            (pos2(100., 15.), Edge::Right, false),
            (pos2(50., 30.), Edge::Bottom, false),
        ]
    );
    assert!(dots_of(&geo, "src", "spare").is_empty());
    assert_eq!(
        geo.port_pos(&PortRef::new("src", "spare", Side::Output)),
        None
    );
    assert_eq!(
        dots_of(&geo, "below", "in"),
        vec![(pos2(50., 300.), Edge::Top, false)]
    );
}

#[test]
fn ng130_wires_leave_and_arrive_straight_out_of_their_dots_edges() {
    let model = compact_trio();
    let style = CanvasStyle::default();
    let geo = ScreenGeometry::new(&model, &style, &at(1.));
    let down = geo.wire_curve("b").unwrap();
    assert_eq!(down[0], pos2(50., 30.));
    assert_eq!(down[3], pos2(50., 300.));
    assert_eq!(down[1].x, 50., "leaves downward from the bottom edge");
    assert!(down[1].y > 30.);
    assert_eq!(down[2].x, 50., "arrives downward into the top edge");
    assert!(down[2].y < 300.);
    let across = geo.wire_curve("r").unwrap();
    assert_eq!(across[0], pos2(100., 15.));
    assert_eq!(across[1].y, 15.);
}

#[test]
fn ng79_dots_keep_their_side_while_a_box_is_dragged() {
    let model = compact_trio();
    let style = CanvasStyle::default();
    // Drag "below" up and to the right: by position its input would face
    // left now, but sides change only on release.
    let geo =
        ScreenGeometry::new(&model, &style, &at(1.)).with_moved(&BoxId::new("below"), [400., 20.]);
    let input = dots_of(&geo, "below", "in");
    assert_eq!(input, vec![(pos2(450., 20.), Edge::Top, false)]);
}

#[test]
fn a_hovered_compact_box_labels_its_own_dots_and_shows_its_other_ports_as_buttons_under_it() {
    let model = compact_trio();
    let style = CanvasStyle::default();
    let fan = fan_ports(&model, &Fan::Box(BoxId::new("src")), &|_, _| true);
    let geo = ScreenGeometry::new(&model, &style, &at(1.)).with_fan(fan);
    assert!(geo.fan_up(&BoxId::new("src")));
    // "out" has dots on the box: its fan dot sits on one of them (a label,
    // no new circle).
    let out = dots_of(&geo, "src", "out");
    let own: Vec<_> = out.iter().filter(|d| !d.2).map(|d| d.0).collect();
    let labelled: Vec<_> = out.iter().filter(|d| d.2).map(|d| d.0).collect();
    assert_eq!(labelled.len(), 1);
    assert!(own.contains(&labelled[0]), "on the box's own dot");
    // "spare" has no dot on the box: a button under it, at the
    // downstream corner, that takes hits.
    let spare = dots_of(&geo, "src", "spare");
    assert_eq!(spare.len(), 1);
    let (p, edge, is_fan) = spare[0];
    assert!(is_fan);
    assert_eq!(edge, Edge::Bottom);
    assert!(
        p.y > 30. && p.x > 50.,
        "under the box, on its right half: {p:?}"
    );
    assert_eq!(
        geo.port_at(p),
        Some(PortRef::new("src", "spare", Side::Output)),
        "a button can take a wire"
    );
}

#[test]
fn ng78_while_a_wire_is_drawn_other_compact_boxes_fan_the_ports_that_take_it() {
    let model = compact_trio();
    let from = PortRef::new("src", "spare", Side::Output);
    let only_right = |_: &PortRef, to: &PortRef| to.node.0 == "right";
    let fan = fan_ports(&model, &Fan::Accepting(from.clone()), &only_right);
    assert_eq!(fan.get(&BoxId::new("src")), Some(&vec![from]));
    assert_eq!(
        fan.get(&BoxId::new("right")),
        Some(&vec![PortRef::new("right", "in", Side::Input)])
    );
    assert!(
        !fan.contains_key(&BoxId::new("below")),
        "it refuses the wire"
    );
}

#[test]
fn ng78_the_fan_stays_up_near_its_box_and_drops_further_away() {
    let model = compact_trio();
    let style = CanvasStyle {
        port_fan: true,
        ..Default::default()
    };
    let geo = ScreenGeometry::new(&model, &style, &at(1.));
    let mut state = CanvasState::default();
    let over = pos2(50., 15.);
    assert_eq!(
        state.next_fan(&geo, Some(over)),
        Fan::Box(BoxId::new("src"))
    );
    // 40 units right of the box, within reach: still up.
    assert_eq!(
        state.next_fan(&geo, Some(pos2(140., 15.))),
        Fan::Box(BoxId::new("src"))
    );
    // Far away, or off the canvas: down.
    assert_eq!(state.next_fan(&geo, Some(pos2(200., 150.))), Fan::None);
    assert_eq!(
        state.next_fan(&geo, Some(over)),
        Fan::Box(BoxId::new("src"))
    );
    assert_eq!(state.next_fan(&geo, None), Fan::None);
    // Expanded boxes have no fan.
    let mut expanded = compact_trio();
    expanded.boxes[0].display = Display::Expanded;
    let geo = ScreenGeometry::new(&expanded, &style, &at(1.));
    assert_eq!(state.next_fan(&geo, Some(over)), Fan::None);
}

#[test]
fn a_declared_port_with_no_wire_still_shows_hollow_on_its_default_edge() {
    let mut model = compact_trio();
    model.boxes[0].ports[1].declared = true;
    let style = CanvasStyle::default();
    let geo = ScreenGeometry::new(&model, &style, &at(1.));
    let spare = dots_of(&geo, "src", "spare");
    assert_eq!(spare.len(), 1, "shown although unwired");
    assert_eq!(spare[0].1, Edge::Right, "outputs downstream");
    assert!(!spare[0].2, "the box's own dot, not a fan dot");
    let d = geo.dots().iter().find(|d| d.port.port == "spare").unwrap();
    assert!(!d.wired, "hollow");
}

/// A frame round `m` (carrying it) with one input and one output port,
/// each in two halves, its title band 22 high.
fn framed() -> CanvasModel {
    let mut frame = node(
        "g",
        [0., 0., 300., 222.],
        vec![
            port("in:x", Side::Input, 0.),
            port("in:x", Side::Output, 0.),
            port("out:y", Side::Output, 0.),
            port("out:y", Side::Input, 0.),
        ],
    );
    frame.display = Display::Frame;
    frame.header_h = 22.;
    let mut m = CanvasModel {
        boxes: vec![frame, node("m", [100., 100., 100., 30.], vec![])],
        ..CanvasModel::default()
    };
    m.carries.insert(BoxId::new("g"), vec![BoxId::new("m")]);
    m
}

#[test]
fn a_frames_ports_sit_at_the_middle_of_their_edge() {
    let model = framed();
    let style = CanvasStyle::default();
    let geo = ScreenGeometry::new(&model, &style, &at(1.));
    // Body from y 22 to 222: middle 122.
    let ins = dots_of(&geo, "g", "in:x");
    assert!(ins.iter().all(|(p, ..)| *p == pos2(0., 122.)), "{ins:?}");
    let outs = dots_of(&geo, "g", "out:y");
    assert!(
        outs.iter().all(|(p, ..)| *p == pos2(300., 122.)),
        "{outs:?}"
    );
}

#[test]
fn a_frame_refits_round_its_members_while_one_is_dragged() {
    let model = framed();
    let style = CanvasStyle::default();
    let geo =
        ScreenGeometry::new(&model, &style, &at(1.)).with_moved(&BoxId::new("m"), [100., 300.]);
    let (_, frame) = geo.boxes().next().expect("the frame");
    // Same room round the member as before: 100 left, 100 above, 92 below.
    assert_eq!(frame.min, pos2(0., 200.));
    assert_eq!(frame.max, pos2(300., 422.));
}

#[test]
fn a_click_inside_a_frame_misses_it_its_title_band_hits_it() {
    let model = framed();
    let style = CanvasStyle::default();
    let geo = ScreenGeometry::new(&model, &style, &at(1.));
    assert_eq!(geo.box_at(pos2(150., 10.)), Some(BoxId::new("g")));
    assert_eq!(geo.box_at(pos2(30., 200.)), None);
}

#[test]
fn a_compact_nodes_dots_follow_where_their_wires_go() {
    // `src`'s first port goes to the lower target, its second to the
    // upper one: the dots swap so the wires don't cross.
    let mut model = CanvasModel {
        boxes: vec![
            node(
                "src",
                [0., 0., 100., 60.],
                vec![port("a", Side::Output, 0.), port("b", Side::Output, 0.)],
            ),
            node(
                "low",
                [300., 100., 100., 30.],
                vec![port("in", Side::Input, 0.)],
            ),
            node(
                "high",
                [300., -100., 100., 30.],
                vec![port("in", Side::Input, 0.)],
            ),
        ],
        wires: vec![
            wire("1", ("src", "a"), ("low", "in")),
            wire("2", ("src", "b"), ("high", "in")),
        ],
        ..CanvasModel::default()
    };
    for b in &mut model.boxes {
        b.display = Display::Compact;
    }
    let style = CanvasStyle::default();
    let geo = ScreenGeometry::new(&model, &style, &at(1.));
    let (a, b) = (
        dots_of(&geo, "src", "a")[0].0,
        dots_of(&geo, "src", "b")[0].0,
    );
    assert!(b.y < a.y, "a {a:?} b {b:?}");
}
