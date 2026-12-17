//! Node graph 1.7 (#1389): pinned nodes (NG-212e) and Arrange's safe zone
//! (NG-212f) on the rig Schematic.
use operandi_core::*;
use std::collections::BTreeMap;

fn ok(e: &mut Editor, text: &str) {
    if let Err(err) = command_line::run_line(e, text).expect("headless") {
        panic!("{text}: {err}");
    }
}

/// Three items: a drives b through link l1, b drives c through l2.
/// Returns [a, b, c, l1, l2].
fn chain(e: &mut Editor) -> [String; 5] {
    let mut keys = vec![];
    for _ in 0..3 {
        e.scene.new_mesh().unwrap();
        keys.push(format!("item:{}", e.scene.items.last().unwrap().id));
    }
    let [a, b, c] = [keys[0].clone(), keys[1].clone(), keys[2].clone()];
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

/// The chain on one workspace, every node piled at the origin except
/// those in `at`. Returns the workspace id.
fn page(e: &mut Editor, keys: &[String; 5], at: &[(&String, [f32; 2])]) -> u64 {
    let place: Vec<String> = keys
        .iter()
        .map(|k| {
            let p = at.iter().find(|(x, _)| *x == k).map_or([0., 0.], |a| a.1);
            format!("{k}@{}/{}", p[0], p[1])
        })
        .collect();
    ok(
        e,
        &format!(
            "operandi.rig.workspaceAdd name:Main place:{{{}}}",
            place.join(",")
        ),
    );
    e.scene.animation.rig.workspaces[0].id
}

/// Every node's box on workspace `ws`: x0, y0, x1, y1.
fn rects(e: &Editor, ws: u64) -> BTreeMap<String, [f32; 4]> {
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

fn pinned(e: &Editor, key: &str) -> bool {
    e.scene.animation.rig.workspaces[0]
        .nodes
        .iter()
        .any(|n| n.key == key && n.pin)
}

fn version(e: &Editor) -> serde_json::Value {
    let saved: serde_json::Value =
        serde_json::from_slice(&persistence::encode(&e.scene).unwrap()).unwrap();
    saved["version"].clone()
}

#[test]
fn ng212e_pin_toggles_saves_as_145_and_refuses_nodes_off_the_page() {
    let mut e = Editor::default();
    let keys = chain(&mut e);
    let [a, b, ..] = keys.clone();
    let ws = page(&mut e, &keys, &[]);
    let before = version(&e);
    ok(
        &mut e,
        &format!("operandi.graph.pin workspace:{ws} nodes:{b}"),
    );
    assert!(pinned(&e, &b));
    assert_eq!(version(&e), 146);
    let back = persistence::decode(&persistence::encode(&e.scene).unwrap()).unwrap();
    assert_eq!(back.animation.rig, e.scene.animation.rig);
    // Toggle pins both unless both are pinned; then it unpins both.
    ok(
        &mut e,
        &format!("operandi.graph.pin workspace:{ws} nodes:{a},{b}"),
    );
    assert!(pinned(&e, &a) && pinned(&e, &b));
    ok(
        &mut e,
        &format!("operandi.graph.pin workspace:{ws} nodes:{a},{b}"),
    );
    assert!(!pinned(&e, &a) && !pinned(&e, &b));
    assert_eq!(version(&e), before, "no pin: the older number");
    e.scene.new_mesh().unwrap();
    let off = format!("item:{}", e.scene.items.last().unwrap().id);
    let err = command_line::run_line(
        &mut e,
        &format!("operandi.graph.pin workspace:{ws} nodes:{off}"),
    )
    .expect("headless")
    .unwrap_err();
    assert!(err.contains("isn't on workspace"), "{err}");
}

#[test]
fn ng212e_arrange_never_moves_a_pinned_node_and_slides_others_past_it() {
    let mut e = Editor::default();
    let keys = chain(&mut e);
    let [a, b, c, l1, l2] = keys.clone();
    let ws = page(&mut e, &keys, &[(&b, [700., 400.])]);
    ok(
        &mut e,
        &format!("operandi.graph.pin workspace:{ws} nodes:{b} on:true"),
    );
    ok(
        &mut e,
        &format!("operandi.rig.schematicArrange workspace:{ws} nodes:{{{a},{b},{c},{l1},{l2}}}"),
    );
    let r = rects(&e, ws);
    assert_eq!([r[&b][0], r[&b][1]], [700., 400.], "the pin stays");
    let overlaps =
        |p: [f32; 4], q: [f32; 4]| p[0] < q[2] && q[0] < p[2] && p[1] < q[3] && q[1] < p[3];
    for k in [&a, &c, &l1, &l2] {
        assert!(!overlaps(r[k], r[&b]), "{k} {:?} clear of the pin", r[k]);
    }
    // Still by data flow: a, l1 upstream of the pin, l2, c downstream.
    assert!(r[&l1][2] <= r[&b][0] && r[&b][2] <= r[&l2][0]);
}

#[test]
fn ng212e_a_group_with_a_pinned_member_is_laid_out_round_it() {
    let mut e = Editor::default();
    let keys = chain(&mut e);
    let [a, b, c, l1, l2] = keys.clone();
    let ws = page(&mut e, &keys, &[(&l2, [900., -200.])]);
    ok(
        &mut e,
        &format!("operandi.graph.group nodes:{b},{l2} name:Mid"),
    );
    ok(
        &mut e,
        &format!("operandi.graph.pin workspace:{ws} nodes:{l2}"),
    );
    ok(
        &mut e,
        &format!("operandi.rig.schematicArrange workspace:{ws} nodes:{{{a},{b},{c},{l1},{l2}}}"),
    );
    let r = rects(&e, ws);
    assert_eq!(
        [r[&l2][0], r[&l2][1]],
        [900., -200.],
        "the pinned member stays"
    );
    assert!(
        r[&b][2] <= r[&l2][0],
        "its group laid out round it: b upstream"
    );
}

#[test]
fn ng212f_the_safe_zone_sets_the_gaps() {
    let gaps = |safe: Option<f32>| {
        let mut e = Editor::default();
        let keys = chain(&mut e);
        let [a, b, c, l1, l2] = keys.clone();
        let ws = page(&mut e, &keys, &[]);
        let extra = safe.map_or(String::new(), |s| format!(" safeZone:{s}"));
        ok(
            &mut e,
            &format!(
                "operandi.rig.schematicArrange workspace:{ws} nodes:{{{a},{b},{c},{l1},{l2}}}{extra}"
            ),
        );
        let r = rects(&e, ws);
        r[&l1][0] - r[&a][2]
    };
    // Columns two safe zones and a little curve room apart.
    assert_eq!(gaps(None), 2. * 24. + 8.);
    assert_eq!(gaps(Some(40.)), 2. * 40. + 8.);
}
