//! Whole-frame timings on a generated million-polygon mesh (heavy-mesh-speed,
//! 2026-11-24), waiting for the graphics device each frame so a frame
//! includes the CPU-side geometry rebuild, the upload and the GPU drawing.
//! No scene files needed:
//! `cargo test --release -p operandi-app heavy_mesh_frames -- --ignored --nocapture`
//!
//! Cases: the first frame (a full build of the mesh's GPU geometry); a
//! still frame; Move-dragging one polygon; Move-dragging every
//! point (what a deformer does to the viewport each frame); posing the
//! elbow of a skinned arm (evaluation + skin + redraw). Each drag also
//! prints the bytes uploaded per frame.
use crate::perf_drags_tests::{Bench, drag, report};
use crate::*;
use operandi_core::mesh_stack::{MeshOp, MeshStack, OpKind};
use operandi_core::skin::{self, SkinValues};
use std::collections::BTreeMap;

/// A `side` × `side` quad grid in XZ, centred on the origin, `size` wide.
fn grid(side: u32, size: f64) -> operandi_core::Mesh {
    let row = side + 1;
    let step = size / f64::from(side);
    let mut mesh = operandi_core::Mesh {
        vertices: (0..row * row)
            .map(|i| {
                DVec3::new(
                    f64::from(i % row) * step - size / 2.,
                    0.,
                    f64::from(i / row) * step - size / 2.,
                )
            })
            .collect(),
        ..Default::default()
    };
    *mesh.faces = (0..side * side)
        .map(|k| {
            let (x, y) = (k % side, k / side);
            operandi_core::Face {
                vertices: vec![
                    y * row + x,
                    (y + 1) * row + x,
                    (y + 1) * row + x + 1,
                    y * row + x + 1,
                ],
                uv: None,
                material: String::new(),
                smooth: true,
                part: None,
                material_label: None,
            }
        })
        .collect();
    mesh
}

fn bench() -> (Bench, Operandi) {
    let state = crate::performance_tests::headless_gpu().expect("graphics device");
    let ctx = Context::default();
    theme::install(&ctx);
    ctx.data_mut(|d| d.insert_temp(Id::new("simulation-scale"), 2f32));
    let b = Bench {
        ctx,
        device: state.device.clone(),
        size: vec2(1440., 900.),
    };
    let mut a = Operandi::empty();
    a.viewport_gpu = Some(gpu::ViewportGpu::new(state));
    a.camera.view = crate::camera::View::Perspective;
    b.frame(&mut a, vec![]);
    (b, a)
}

fn uploaded(a: &Operandi) -> u64 {
    a.rebuild_totals().uploaded
}

#[test]
#[ignore = "opt-in whole-frame timings; run in release with --nocapture"]
fn heavy_mesh_frames() {
    let side = 1000; // 1,000,000 quads
    // OPERANDI_HEAVY_ONLY=<case> (pose, drag_1_polygon, drag_all_points):
    // only that case, for a profiler.
    let only = std::env::var("OPERANDI_HEAVY_ONLY").ok();
    if only.as_deref() == Some("pose") {
        return posing(side);
    }
    let (b, mut a) = bench();
    a.editor.scene.new_mesh().unwrap();
    a.editor.scene.items.last_mut().unwrap().mesh = grid(side, 4.).into();
    a.run(Command::Mode(Mode::Polygon));
    a.frame(false);
    // The first frame builds the whole mesh's GPU geometry (as opening it,
    // or an edit that changes its polygons, does).
    let first = b.frame(&mut a, vec![]);
    crate::perf_drags_tests::one("grid1m/first_frame_full_build", first);
    let mut still: Vec<f64> = (0..20).map(|_| b.frame(&mut a, vec![])).collect();
    report("grid1m/still_frame", &mut still);
    let points = a.editor.scene.items[0].mesh.vertices.len() as u32;
    let polygons = a.editor.scene.items[0].mesh.faces.len() as u32;
    for (label, mode) in [
        ("drag_1_polygon", Mode::Polygon),
        ("drag_all_points", Mode::Vertex),
    ] {
        if only.as_deref().is_some_and(|o| o != label) {
            continue;
        }
        a.run(Command::Mode(mode));
        match mode {
            Mode::Vertex => a.editor.scene.selection.vertices = (0..points).collect(),
            _ => a.editor.scene.selection.faces = vec![polygons / 2].into(),
        }
        a.activate(Tool::Move);
        let before = uploaded(&a);
        let (mut times, _) = drag(&b, &mut a, 30);
        let per_frame = (uploaded(&a) - before) / times.len().max(1) as u64;
        report(&format!("grid1m/{label}"), &mut times);
        println!("PERF grid1m/{label}_upload bytes_per_frame={per_frame}");
        a.run(Command::Drop);
        b.frame(&mut a, vec![]);
    }
    if only.is_none() {
        posing(side);
    }
}

/// The grid skinned to a two-joint arm along X; each frame turns the
/// elbow a little, as a posing drag or animation playback does.
fn posing(side: u32) {
    let (b, mut a) = bench();
    let e = &mut a.editor;
    let run = |e: &mut operandi_core::Editor, text: &str| {
        if let Err(err) = operandi_core::command_line::run_line(e, text).expect("headless") {
            panic!("{text}: {err}");
        }
    };
    run(
        e,
        "operandi.skel.add position:-2,0,0 preserveAlignment:true",
    );
    let shoulder = e.scene.items.last().unwrap().id;
    run(
        e,
        &format!("operandi.skel.add position:0,0,0 parent:{shoulder} preserveAlignment:true"),
    );
    let elbow = e.scene.items.last().unwrap().id;
    e.scene.new_mesh().unwrap();
    let mesh = e.scene.items.last().unwrap().id;
    let mut m = grid(side, 4.);
    let (mut upper, mut lower) = (BTreeMap::new(), BTreeMap::new());
    for (p, v) in m.vertices.iter().enumerate() {
        let w = ((v.x + 2.) / 4. * 3. - 1.).clamp(0., 1.);
        if w < 1. {
            upper.insert(p as u32, 1. - w);
        }
        if w > 0. {
            lower.insert(p as u32, w);
        }
    }
    m.attributes.point_weights.insert("Shoulder".into(), upper);
    m.attributes.point_weights.insert("Elbow".into(), lower);
    let mut values = SkinValues {
        interpolation: skin::LINEAR,
        ..Default::default()
    };
    values.add(shoulder, "Shoulder");
    values.add(elbow, "Elbow");
    let item = e.scene.item_mut(mesh).unwrap();
    item.mesh = m.into();
    item.mesh_stack = Some(MeshStack {
        layout: Default::default(),
        ops: vec![MeshOp {
            name: None,
            id: 0,
            enabled: true,
            kind: OpKind::Op {
                type_id: skin::SKIN_OP.into(),
                values: serde_json::to_value(values).unwrap(),
            },
            selection: Vec::new(),
            falloffs: Vec::new(),
            stash: None,
            unplugged: false,
        }],
        next_id: 1,
    });
    for j in [shoulder, elbow] {
        skin::ensure_setup_channels(&mut e.scene, j);
    }
    a.frame(false);
    for _ in 0..3 {
        b.frame(&mut a, vec![]);
    }
    let before = uploaded(&a);
    let frames = std::env::var("OPERANDI_PERF_DRAG_FRAMES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(20u32);
    let totals = a.rebuild_totals();
    let mut times: Vec<f64> = (1..=frames)
        .map(|k| {
            a.editor.scene.item_mut(elbow).unwrap().transform.rotation.z = 0.01 * f64::from(k);
            b.frame(&mut a, vec![])
        })
        .collect();
    let per_frame = (uploaded(&a) - before) / times.len() as u64;
    println!(
        "PERF   pose before={totals:?} after={:?}",
        a.rebuild_totals()
    );
    report("grid1m/pose_skinned_elbow", &mut times);
    println!("PERF grid1m/pose_skinned_elbow_upload bytes_per_frame={per_frame}");
}

/// Instance and Duplicate Item on a ~700k-polygon mesh, three copies each,
/// each with the frame that shows it (forum report, 2026-11-24):
/// `cargo test --release -p operandi-app heavy_instancing -- --ignored --nocapture`
#[test]
#[ignore = "opt-in whole-frame timings; run in release with --nocapture"]
fn heavy_instancing_frames() {
    for (label, command) in [
        ("instance", Command::InstanceItems),
        ("duplicate_item", Command::DuplicateItem),
    ] {
        let (b, mut a) = bench();
        a.editor.scene.new_mesh().unwrap();
        let source = a.editor.scene.items.last().unwrap().id;
        a.editor.scene.items.last_mut().unwrap().mesh = grid(837, 4.).into();
        a.frame(false);
        b.frame(&mut a, vec![]);
        b.frame(&mut a, vec![]);
        // OPERANDI_HEAVY_COPIES: more copies, for a profiler.
        let copies = std::env::var("OPERANDI_HEAVY_COPIES")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(3);
        for k in 1..=copies {
            a.editor.scene.select_item(Some(source));
            let t = std::time::Instant::now();
            a.run(command.clone());
            let command_ms = crate::perf_drags_tests::ms(t);
            let frame = b.frame(&mut a, vec![]);
            println!(
                "PERF grid700k/{label}_copy{k} command_ms={command_ms:.1} frame_ms={frame:.1} total_ms={:.1}",
                command_ms + frame
            );
        }
        let mut still: Vec<f64> = (0..10).map(|_| b.frame(&mut a, vec![])).collect();
        report(&format!("grid700k/{label}_4_items_still"), &mut still);
    }
}

/// A big mesh shown by several Mesh Instances (forum report, 2026-12-02: a
/// 486k-quad model lagged badly once instanced): making the instances, a
/// still frame, an orbit, a hover, then Move-dragging one instance,
/// letting go and dropping the tool. Prints what each step built and
/// uploaded, and the memory held.
/// `cargo test --release -p operandi-app instanced_big_mesh -- --ignored --nocapture`
/// `OPERANDI_PERF_FILE=<scene>` instances that scene's biggest mesh instead
/// of the generated grid; `OPERANDI_HEAVY_COPIES` sets how many (8).
#[test]
#[ignore = "opt-in whole-frame timings; run in release with --nocapture"]
fn instanced_big_mesh_frames() {
    let (b, mut a) = bench();
    let source = match std::env::var_os("OPERANDI_PERF_FILE") {
        Some(path) => {
            a.open(PathBuf::from(path));
            let biggest = a
                .editor
                .scene
                .items
                .iter()
                .max_by_key(|i| i.mesh.faces.len())
                .expect("a mesh");
            biggest.id
        }
        None => {
            a.editor.scene.new_mesh().unwrap();
            // 697 x 697: the report's 486k quads.
            a.editor.scene.items.last_mut().unwrap().mesh = grid(697, 4.).into();
            a.editor.scene.items.last().unwrap().id
        }
    };
    let polygons = a.editor.scene.item(source).unwrap().mesh.faces.len();
    a.run(Command::Mode(Mode::Item));
    a.frame(false);
    crate::perf_drags_tests::one("instances/first_frame", b.frame(&mut a, vec![]));
    b.frame(&mut a, vec![]);
    let memory = |a: &mut Operandi, label: &str| {
        // The memory watch reads the card every quarter second.
        std::thread::sleep(std::time::Duration::from_millis(300));
        a.watch_gpu_memory();
        println!(
            "PERF instances/memory {label} card_mb={:.0} lists_mb={:.0} totals={:?}",
            a.gpu_memory.last.map_or(-1., |s| s.used as f64 / 1e6),
            a.resident_cache.bytes() as f64 / 1e6,
            a.rebuild_totals()
        );
    };
    println!("PERF instances/source polygons={polygons}");
    memory(&mut a, "1_item");
    let copies = std::env::var("OPERANDI_HEAVY_COPIES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8);
    let mut last = source;
    for k in 1..=copies {
        a.editor.scene.select_item(Some(source));
        let known: std::collections::BTreeSet<u64> =
            a.editor.scene.items.iter().map(|i| i.id).collect();
        let t = std::time::Instant::now();
        a.run(Command::InstanceItems);
        let command_ms = crate::perf_drags_tests::ms(t);
        let new = a
            .editor
            .scene
            .items
            .iter_mut()
            .find(|i| !known.contains(&i.id))
            .expect("an instance");
        new.transform.translation.x += 5. * f64::from(k);
        last = new.id;
        let frame = b.frame(&mut a, vec![]);
        println!("PERF instances/copy{k} command_ms={command_ms:.1} frame_ms={frame:.1}");
    }
    memory(&mut a, "with_instances");
    // OPERANDI_PERF_FIT: every instance in view, nothing selected.
    if std::env::var_os("OPERANDI_PERF_FIT").is_some() {
        a.editor.scene.select_item(None);
        a.frame(false);
        b.frame(&mut a, vec![]);
    }
    let mut still: Vec<f64> = (0..10).map(|_| b.frame(&mut a, vec![])).collect();
    report("instances/still", &mut still);
    // The frame's own work, apart from the wait for the card to draw it.
    let mut work: Vec<f64> = (0..10)
        .map(|_| {
            let t = std::time::Instant::now();
            std::hint::black_box(crate::tests::draw(&mut a, &b.ctx, b.size, vec![]));
            let work = crate::perf_drags_tests::ms(t);
            let _ = b
                .device
                .poll(egui_wgpu::wgpu::PollType::wait_indefinitely());
            work
        })
        .collect();
    report("instances/still_work", &mut work);
    // What the card spends on the wire: the same frame without it.
    let shown = a.display.settings;
    a.display.settings.active.overlay = view_display::Overlay::None;
    a.display.settings.inactive.overlay = view_display::Overlay::None;
    b.frame(&mut a, vec![]);
    let mut plain: Vec<f64> = (0..10).map(|_| b.frame(&mut a, vec![])).collect();
    report("instances/still_no_wire", &mut plain);
    a.display.settings = shown;
    b.frame(&mut a, vec![]);
    // OPERANDI_PERF_SIZES: the still frame at fewer pixels a point (the
    // same layout), to tell the pixels' share from the triangles'.
    if std::env::var_os("OPERANDI_PERF_SIZES").is_some() {
        for scale in [2f32, 1., 0.5] {
            b.ctx
                .data_mut(|d| d.insert_temp(Id::new("simulation-scale"), scale));
            b.frame(&mut a, vec![]);
            let mut times: Vec<f64> = (0..10).map(|_| b.frame(&mut a, vec![])).collect();
            report(&format!("instances/still_pixels_x{scale}"), &mut times);
        }
        b.ctx
            .data_mut(|d| d.insert_temp(Id::new("simulation-scale"), 2f32));
        b.frame(&mut a, vec![]);
        // The frame against how many of the items are shown: what a mesh
        // costs, and what the frame costs with none.
        let ids: Vec<u64> = a.editor.scene.items.iter().map(|i| i.id).collect();
        for shown in [0, 1, 3, ids.len()] {
            for (k, id) in ids.iter().enumerate() {
                a.editor.scene.item_mut(*id).unwrap().visible = k < shown;
            }
            b.frame(&mut a, vec![]);
            b.frame(&mut a, vec![]);
            let mut times: Vec<f64> = (0..10).map(|_| b.frame(&mut a, vec![])).collect();
            report(&format!("instances/still_{shown}_items"), &mut times);
        }
        // And without any fill: the wire style.
        let shown = a.display.settings;
        a.display.settings.active.style = view_display::Style::Wireframe;
        a.display.settings.inactive.style = view_display::Style::Wireframe;
        b.frame(&mut a, vec![]);
        let mut times: Vec<f64> = (0..10).map(|_| b.frame(&mut a, vec![])).collect();
        report("instances/still_wireframe_style", &mut times);
        a.display.settings = shown;
        b.frame(&mut a, vec![]);
    }
    let mut orbit: Vec<f64> = (0..30)
        .map(|_| {
            a.camera.yaw += std::f64::consts::TAU / 120.;
            b.frame(&mut a, vec![])
        })
        .collect();
    report("instances/orbit", &mut orbit);
    // The pointer over the view: the first hover builds what picking reads.
    let centre = a.viewport_rect.center();
    let hover = |b: &Bench, a: &mut Operandi, k: f32| {
        b.frame(a, vec![Event::PointerMoved(centre + vec2(k, k))])
    };
    crate::perf_drags_tests::one("instances/first_hover", hover(&b, &mut a, 0.));
    crate::perf_drags_tests::one("instances/next_hover", hover(&b, &mut a, 2.));
    // OPERANDI_PERF_SNAP: the drag with snapping on, which gathers its
    // targets when the drag starts.
    if std::env::var_os("OPERANDI_PERF_SNAP").is_some() {
        a.snapping.enabled = true;
    }
    // Move one instance with the tool's handle and let go.
    a.editor.scene.select_item(Some(last));
    a.activate(Tool::Move);
    b.frame(&mut a, vec![]);
    let place = |a: &Operandi| a.editor.scene.item(last).unwrap().transform.translation;
    let (from, before) = (place(&a), a.rebuild_totals());
    let (mut times, release) = drag(&b, &mut a, 30);
    report("instances/drag_1_instance", &mut times);
    crate::perf_drags_tests::one("instances/drag_release", release);
    // After letting go: the hover picks on the moved instance, and
    // dropping the tool settles its drawing at the new place.
    crate::perf_drags_tests::one("instances/hover_after_release", hover(&b, &mut a, 4.));
    let released = a.rebuild_totals();
    a.run(Command::Drop);
    crate::perf_drags_tests::one("instances/tool_drop", b.frame(&mut a, vec![]));
    crate::perf_drags_tests::one("instances/hover_after_drop", hover(&b, &mut a, 6.));
    println!(
        "PERF instances/drag moved={} before={before:?} released={released:?} dropped={:?}",
        place(&a) != from,
        a.rebuild_totals()
    );
    memory(&mut a, "end");
}
