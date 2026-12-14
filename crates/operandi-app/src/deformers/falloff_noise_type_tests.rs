//! The Noise falloff's Type menu (falloff_noise_type.rs): it lists every
//! noise, starts on Smooth, and picking another reshapes a live tool.
use crate::deformers::falloff_panel::{FalloffFields, FalloffP};
use crate::tests::box_app;
use crate::tool_form::{Bind, ToolFields};
use crate::*;
use operandi_core::NoiseFalloff;
use operandi_core::deformers::falloff_noise_type::NoiseFalloffType;

const TYPE_KEY: &str = "falloff0_noise_type";

/// The Type row's choices and the current one's index.
fn type_row(a: &mut Operandi) -> (Vec<String>, usize) {
    let p: FalloffP = FalloffFields::params(a).unwrap();
    let form = FalloffFields::form(a, &p);
    let field = form
        .fields()
        .into_iter()
        .find(|f| f.row.key == TYPE_KEY)
        .expect("Type row");
    let Bind::Choice { get, .. } = &field.bind else {
        panic!("Type is a choice");
    };
    let crate::form::Kind::Choice(choices) = &field.row.kind else {
        panic!("Type is a dropdown (UIC-88)");
    };
    (choices.clone(), get(&p))
}

fn pick(a: &mut Operandi, index: usize) {
    let p: FalloffP = FalloffFields::params(a).unwrap();
    let form = FalloffFields::form(a, &p);
    let field = form
        .fields()
        .into_iter()
        .find(|f| f.row.key == TYPE_KEY)
        .expect("Type row");
    let Bind::Choice { set, .. } = &field.bind else {
        panic!("Type is a choice");
    };
    let mut q = p.clone();
    set(&mut q, index);
    FalloffFields::publish(a, q).unwrap();
    FalloffFields::published(a);
}

fn points(a: &Operandi) -> Vec<DVec3> {
    a.editor.scene.active().unwrap().mesh.vertices.clone()
}

#[test]
fn type_menu_lists_every_noise_and_reshapes_a_live_tool() {
    let mut a = box_app();
    a.run(Command::Mode(Mode::Vertex));
    let mut mesh =
        operandi_core::primitive::segmented_cube(DVec3::ZERO, DVec3::splat(2.), [6; 3]).unwrap();
    // Off the noise lattice, where Smooth is exactly 0.5.
    mesh.vertices
        .iter_mut()
        .for_each(|v| *v += DVec3::splat(0.013));
    a.editor.scene.active_mut().unwrap().mesh = mesh.into();
    let n = a.editor.scene.active().unwrap().mesh.vertices.len() as u32;
    a.editor.scene.selection.vertices = (0..n).collect();
    a.run(Command::SpatialFalloff(Some(Falloff::Noise(
        NoiseFalloff::default(),
    ))));
    a.activate(Tool::Scale);
    let mut p = a.editor.session.live.as_ref().unwrap().params.clone();
    p.scale_delta = DVec3::splat(1.);
    a.run(Command::Preview(p));
    let (choices, current) = type_row(&mut a);
    let labels: Vec<&str> = NoiseFalloffType::ALL.iter().map(|t| t.label()).collect();
    assert_eq!(choices, labels);
    assert_eq!(current, 0, "starts on Smooth");
    let smooth = points(&a);
    let ridged = NoiseFalloffType::ALL
        .iter()
        .position(|t| *t == NoiseFalloffType::RidgedMultifractal)
        .unwrap();
    pick(&mut a, ridged);
    assert_eq!(type_row(&mut a).1, ridged);
    match a.editor.spatial_falloff {
        Some(Falloff::Noise(n)) => assert_eq!(n.kind, NoiseFalloffType::RidgedMultifractal),
        ref other => panic!("Noise is active: {other:?}"),
    }
    assert!(
        smooth != points(&a),
        "the new noise reshapes the Scale: {}",
        a.status
    );
    // Back to Smooth gives the original shape again.
    pick(&mut a, 0);
    assert!(smooth == points(&a), "Smooth again");
}
