//! Chamfer Edit "didn't work at all" (Jason, 2026-12-14): under any action
//! centre but (none) it refused to start, and a left drag couldn't narrow a
//! chamfer. Started as the toolbox does, on a UV-mapped cube with one
//! chamfered edge and the Automatic action centre: right widens, left
//! narrows, too far left stops at the last good result, the right button
//! sets Segments (loop-slice drag table: Chamfer edit).
use crate::tests::draw;
use crate::tools::haul_tests::{SIZE, haul, open_space};
use crate::*;
use operandi_core::haul::feel;

/// A 2 m cube with the primitive UVs, one edge chamfered 0.2, its strip
/// selected in Polygon mode, under the Automatic action centre.
fn chamfered_cube(ctx: &Context) -> Operandi {
    theme::install(ctx);
    let mut a = Operandi::empty();
    a.run(Command::NewMesh);
    let size = DVec3::splat(2.);
    let mut cube = operandi_core::Mesh::box_mesh(DVec3::ZERO, size, 0).unwrap();
    operandi_core::add_cube_uvs(&mut cube, DVec3::ZERO, size).unwrap();
    let edge = cube.edges()[0];
    a.editor.scene.active_mut().unwrap().mesh = cube.into();
    a.run(Command::Mode(Mode::Edge));
    a.editor.scene.selection.edges = vec![edge].into();
    a.editor
        .dispatch(Command::Activate(Tool::EdgeChamfer))
        .unwrap();
    let mut p = a.editor.session.live.as_ref().unwrap().params.clone();
    p.chamfer.offset = 0.2;
    a.editor.dispatch(Command::Preview(p)).unwrap();
    a.editor.dispatch(Command::Drop).unwrap();
    a.run(Command::Mode(Mode::Polygon));
    let strip = (mesh(&a).faces.len() - 1) as u32;
    a.editor.scene.selection.faces = vec![strip].into();
    a.editor.action_context = operandi_core::ActionContext {
        center: operandi_core::CenterMode::Automatic,
        ..Default::default()
    };
    a.camera.view = View::Perspective;
    draw(&mut a, ctx, SIZE, vec![]);
    a
}

fn mesh(a: &Operandi) -> operandi_core::Mesh {
    (*a.editor.scene.active().unwrap().mesh).clone()
}

fn chamfer(a: &Operandi) -> operandi_core::ChamferParameters {
    a.editor.session.live.as_ref().unwrap().params.chamfer
}

#[test]
fn chamfer_edit_starts_under_automatic_and_drags_both_ways() {
    let ctx = Context::default();
    let mut a = chamfered_cube(&ctx);
    a.run_command_line("tool.set chamfer.edit on");
    draw(&mut a, &ctx, SIZE, vec![]);
    assert_eq!(
        a.editor.session.live.as_ref().map(|l| l.tool),
        Some(Tool::Chamfer),
        "{}",
        a.status
    );
    let before = mesh(&a);
    let from = open_space(&a);
    let left = PointerButton::Primary;
    // Right widens: the strip's border points move, nothing else changes.
    haul(
        &mut a,
        &ctx,
        left,
        from,
        from + vec2(40., 0.),
        Modifiers::NONE,
    );
    let wide = chamfer(&a).offset;
    assert!(wide > 0., "{}", a.status);
    let widened = mesh(&a);
    let moved = |m: &operandi_core::Mesh| {
        m.vertices
            .iter()
            .zip(&before.vertices)
            .filter(|(x, y)| x.distance(**y) > 1e-9)
            .count()
    };
    assert_eq!(moved(&widened), 4, "{}", a.status);
    // Left narrows, past where it started (Offset below 0).
    haul(
        &mut a,
        &ctx,
        left,
        from,
        from - vec2(45., 0.),
        Modifiers::NONE,
    );
    let narrow = chamfer(&a).offset;
    assert!(narrow < 0. && narrow > -0.2, "{narrow}: {}", a.status);
    assert_eq!(moved(&mesh(&a)), 4);
    // Far left would close the chamfer: refused, the last result stays.
    let kept = mesh(&a);
    haul(
        &mut a,
        &ctx,
        left,
        from,
        from - vec2(600., 0.),
        Modifiers::NONE,
    );
    assert_eq!(mesh(&a), kept);
    assert_eq!(chamfer(&a).offset, narrow);
    assert!(a.status.contains("narrows"), "{}", a.status);
    mesh(&a).validate().unwrap();
    // The right button sets Segments, in whole steps.
    let step = feel::WHOLE_STEP_PX;
    haul(
        &mut a,
        &ctx,
        PointerButton::Secondary,
        from,
        from + vec2(step * 2. + 1., 0.),
        Modifiers::NONE,
    );
    assert_eq!(chamfer(&a).segments, 3, "{}", a.status);
    assert!(mesh(&a).faces.len() > before.faces.len(), "{}", a.status);
}
