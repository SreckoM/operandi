//! Falloffs in the UI (specifications/falloff-2026-11-01, falloff spec
//! 2026-11-15 batch 1). The context-bar Falloff menu only chooses, adds and
//! clears (FO-15, FO-20..23, FO-Q10); every option lives in Tool Properties,
//! one section per layer under the active tool (FO-10..14, `FalloffFields`).
//! Every change goes through the falloff commands, so a live tool re-applies.
use crate::form::Unit;
use crate::tool_form::{self as tf, ToolFields, ToolForm};
use crate::unavailable::Gate;
use crate::*;
use operandi_core::deformers::falloff_noise_type::NoiseFalloffType;
use operandi_core::{
    AirbrushFalloff, CoplanarFalloff, CurvatureFalloff, CylinderFalloff, ElementFalloff,
    FalloffShape, FalloffSymmetric, ImageFalloff, LassoFalloff, LassoStyle, MixMode, NoiseFalloff,
    PathFalloff, RandomFalloff, RandomSource, ScreenFalloff, SelectionFalloff,
    SoftSelectionFalloff, TweakConnect, TweakMode, VertexMapFalloff, VertexMapMode,
};

use operandi_core::deformers::falloff_curve::FalloffCurve;

/// FO-30: the Shape choices, in menu order.
const SHAPES: [FalloffShape; 6] = [
    FalloffShape::Linear,
    FalloffShape::EaseIn,
    FalloffShape::EaseOut,
    FalloffShape::Smooth,
    FalloffShape::CUSTOM,
    FalloffShape::Curve(FalloffCurve::LINEAR),
];

/// Why In and Out are greyed (FO-12, UIC-117).
pub(crate) const IN_OUT_UNUSED: &str = "Only used when Shape is Custom";

/// FO-30a: the factory In and Out, shown greyed under other shapes.
/// Picking Custom starts from `FalloffShape::CUSTOM` (FAL-M-03).
const FACTORY_IN_OUT: (f64, f64) = (0., 0.);

/// FO-13 / FO-Q09: one label, "Shape", on every falloff (and Tweak's
/// Range). Approved bible deviation (Jason, 2026-11-15); the reference
/// says "Shape Preset" on the geometric falloffs.
pub(crate) const SHAPE: &str = "Shape";

/// `label` (FO-13), then In and Out, as Tool Properties rows (FO-12,
/// FAL-L-03). In and Out are always shown and greyed unless the shape is
/// Custom; greyed, they show the factory values. `shown` is the shape the
/// form is built for.
pub(crate) fn shape_fields<P: 'static>(
    key: &str,
    label: &str,
    shown: FalloffShape,
    get: impl Fn(&P) -> FalloffShape + 'static,
    set: impl Fn(&mut P, FalloffShape) + 'static,
) -> Vec<tf::Field<P>> {
    let get = std::rc::Rc::new(get);
    let set = std::rc::Rc::new(set);
    // Custom carries its In/Out values, so entries match by kind, not value.
    let index = |s: FalloffShape| {
        SHAPES
            .iter()
            .position(|c| std::mem::discriminant(c) == std::mem::discriminant(&s))
            .unwrap_or(0)
    };
    let names: Vec<(usize, &str)> = SHAPES
        .iter()
        .enumerate()
        .map(|(i, s)| (i, s.label()))
        .collect();
    let (g, g1, s) = (get.clone(), get.clone(), set.clone());
    let mut fields = vec![
        tf::choice(
            &format!("{key}-preset"),
            label,
            &names,
            move |p| index(g(p)),
            move |p, i| {
                if index(g1(p)) != i {
                    s(p, SHAPES[i]);
                }
            },
        )
        .tip("How the weight ramps from full to none"),
    ];
    let custom = matches!(shown, FalloffShape::Custom { .. });
    for (suffix, label) in [("in", "In"), ("out", "Out")] {
        let (g, s) = (get.clone(), set.clone());
        let read = move |p: &P| {
            let (ease_in, ease_out) = match g(p) {
                FalloffShape::Custom { ease_in, ease_out } => (ease_in, ease_out),
                _ => FACTORY_IN_OUT,
            };
            if suffix == "in" { ease_in } else { ease_out }
        };
        let g2 = get.clone();
        let tip = if suffix == "in" {
            "Strength near the start of the ramp. Which value is In and which is Out is provisional (FAL-Q02)"
        } else {
            "Strength near the end of the ramp. Which value is In and which is Out is provisional (FAL-Q02)"
        };
        fields.push(
            tf::number(
                &format!("{key}_{suffix}"),
                label,
                Unit::Scalar,
                read,
                move |p, v| {
                    if let FalloffShape::Custom {
                        mut ease_in,
                        mut ease_out,
                    } = g2(p)
                    {
                        if suffix == "in" {
                            ease_in = v;
                        } else {
                            ease_out = v;
                        }
                        s(p, FalloffShape::Custom { ease_in, ease_out });
                    }
                    Ok(())
                },
            )
            .suffix("")
            .tip(tip)
            .enabled_if(custom, IN_OUT_UNUSED),
        );
    }
    if let FalloffShape::Curve(curve) = shown {
        fields.insert(
            1,
            tf::curve(
                &format!("{key}_curve"),
                move |p| match get(p) {
                    FalloffShape::Curve(curve) => curve,
                    _ => curve,
                },
                move |p, curve| set(p, FalloffShape::Curve(curve)),
            ),
        );
    }
    fields
}

/// The falloff stack as Tool Properties edits it: layer 0 is the active
/// falloff with its own Mix Mode, then the layers added on top.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FalloffP {
    pub(crate) layers: Vec<(Falloff, MixMode)>,
}

impl FalloffP {
    pub(crate) fn of(editor: &operandi_core::Editor) -> Option<Self> {
        let first = editor.spatial_falloff?;
        let mut layers = vec![(first, editor.spatial_falloff_mix)];
        layers.extend(editor.added_falloffs.iter().copied());
        Some(Self { layers })
    }
}

/// The section title of a layer (FO-10: `<Type> Falloff`). Sections keep
/// their fold state per title, so layers of one type fold together.
pub(crate) fn section_name(f: Falloff) -> &'static str {
    match f {
        Falloff::Linear(_) => "Linear Falloff",
        Falloff::Radial(_) => "Radial Falloff",
        Falloff::Cylinder(_) => "Cylinder Falloff",
        Falloff::VertexMap(_) => "Vertex Map Falloff",
        Falloff::Selection(_) => "Selection Falloff",
        Falloff::SoftSelection(_) => "Soft Selection Falloff",
        Falloff::Element(_) => "Element Falloff",
        Falloff::Coplanar(_) => "Coplanar Falloff",
        Falloff::Screen(_) => "Screen Falloff",
        Falloff::Lasso(_) => "Lasso Falloff",
        Falloff::Airbrush(_) => "Airbrush Falloff",
        Falloff::Noise(_) => "Noise Falloff",
        Falloff::Image(_) => "Image Falloff",
        Falloff::Path(_) => "Path Falloff",
        Falloff::Curvature(_) => "Curvature Falloff",
        Falloff::Random(_) => "Random Falloff",
        Falloff::Invert => "Invert Falloff",
    }
}

/// Layer `i` of the stack (it exists while the form built for it is shown).
fn layer(p: &FalloffP, i: usize) -> Falloff {
    p.layers.get(i).map_or(Falloff::Invert, |l| l.0)
}
fn layer_mut(p: &mut FalloffP, i: usize) -> Option<&mut Falloff> {
    p.layers.get_mut(i).map(|l| &mut l.0)
}

fn shape_of(f: Falloff) -> FalloffShape {
    f.shape().unwrap_or_default()
}

fn set_shape_of(f: &mut Falloff, shape: FalloffShape) {
    if let Some(current) = f.shape_mut() {
        *current = shape;
    }
}

/// A vector row of layer `i`'s falloff.
fn layer_vector(
    i: usize,
    key: &str,
    label: &'static str,
    get: fn(&Falloff) -> Option<DVec3>,
    set: fn(&mut Falloff, usize, f64),
) -> Vec<tf::Field<FalloffP>> {
    tf::vector(
        &format!("falloff{i}_{key}"),
        label,
        Unit::Distance,
        move |p: &FalloffP| get(&layer(p, i)).unwrap_or_default(),
        move |p, a, v| {
            if !v.is_finite() {
                return Err(format!("{label} must be a number"));
            }
            if let Some(f) = layer_mut(p, i) {
                set(f, a, v);
            }
            Ok(())
        },
    )
}

/// Layer `i`'s shape rows.
fn layer_shape(i: usize, label: &str, shown: FalloffShape) -> Vec<tf::Field<FalloffP>> {
    let mut fields = shape_fields(
        &format!("falloff{i}_shape"),
        label,
        shown,
        move |p: &FalloffP| shape_of(layer(p, i)),
        move |p, s| {
            if let Some(f) = layer_mut(p, i) {
                set_shape_of(f, s);
            }
        },
    );
    for field in &mut fields {
        if let tf::Bind::Curve { layer, .. } = &mut field.bind {
            *layer = Some(i);
        }
    }
    fields
}

/// Show Vertex and Show Edge of a Soft Selection or Coplanar layer
/// (FO-47, FO-48): they draw on the first layer.
fn show_checks(i: usize) -> Vec<tf::Field<FalloffP>> {
    fn flags(f: &mut Falloff) -> Option<(&mut bool, &mut bool)> {
        match f {
            Falloff::SoftSelection(s) => Some((&mut s.show_vertex, &mut s.show_edge)),
            Falloff::Coplanar(c) => Some((&mut c.show_vertex, &mut c.show_edge)),
            _ => None,
        }
    }
    let read = move |p: &FalloffP, edge: bool| {
        let mut f = layer(p, i);
        flags(&mut f).is_some_and(|(v, e)| if edge { *e } else { *v })
    };
    let first = i == 0;
    let why = "Shown for the first falloff only";
    vec![
        tf::check(
            &format!("falloff{i}_show_vertex"),
            "Show Vertex",
            move |p: &FalloffP| read(p, false),
            move |p, on| {
                if let Some((v, _)) = layer_mut(p, i).and_then(flags) {
                    *v = on;
                }
            },
        )
        .tip("Tint the affected points by their weight")
        .enabled_if(first, why),
        tf::check(
            &format!("falloff{i}_show_edge"),
            "Show Edge",
            move |p: &FalloffP| read(p, true),
            move |p, on| {
                if let Some((_, e)) = layer_mut(p, i).and_then(flags) {
                    *e = on;
                }
            },
        )
        .tip("Tint the affected edges by their weight")
        .enabled_if(first, why),
    ]
}

/// Swap layer `i`'s falloff for `next` and publish the stack.
fn set_layer(app: &mut Operandi, i: usize, next: Falloff) {
    let Some(mut p) = FalloffP::of(&app.editor) else {
        return;
    };
    if let Some(f) = layer_mut(&mut p, i) {
        *f = next;
    }
    match FalloffFields::publish(app, p) {
        Ok(()) => app.clear_fields(),
        Err(e) => app.status = e,
    }
}
/// One layer's rows while they are gathered: fields first, then buttons,
/// then a note.
#[derive(Default)]
struct LayerRows {
    fields: Vec<tf::Field<FalloffP>>,
    buttons: Vec<tf::Button<FalloffP>>,
    note: Option<String>,
}

/// FO-35.
fn world_check(i: usize) -> tf::Field<FalloffP> {
    tf::check(
        &format!("falloff{i}_world"),
        "Use World Transforms",
        move |p: &FalloffP| match layer(p, i) {
            Falloff::Image(m) => m.world,
            f => f.uses_world(),
        },
        move |p, on| match layer_mut(p, i) {
            Some(Falloff::Linear(l)) => l.world = on,
            Some(Falloff::Radial(r)) => r.world = on,
            Some(Falloff::Cylinder(c)) => c.world = on,
            Some(Falloff::Noise(n)) => n.world = on,
            Some(Falloff::Path(n)) => n.world = on,
            Some(Falloff::Image(m)) => m.world = on,
            _ => {}
        },
    )
    .tip("On: positions and weights are in world space, so touching meshes deform as one. Off: each mesh uses its own axes and scale, measured where the mesh sits")
}

/// FO-05: the next press in the view draws this falloff.
fn draw_button() -> tf::Button<FalloffP> {
    tf::Button::run("Draw in View", |app: &mut Operandi| {
        app.falloff_draw_armed = true;
        app.status = "Press and drag in the view to draw the falloff".into();
    })
    .tip("The next press in the view sets the falloff's origin; drag to size it")
}

fn auto_size_layer(app: &mut Operandi, i: usize, axis: Option<usize>) {
    let Some(mut stack) = FalloffP::of(&app.editor) else {
        return;
    };
    let Some(field) = layer_mut(&mut stack, i) else {
        return;
    };
    let scene = &app.editor.scene;
    let symmetry = app.editor.active_symmetry();
    let fitted = match (*field, axis) {
        (Falloff::Linear(l), Some(a)) => l
            .auto_size_with_symmetry(scene, a, symmetry)
            .map(Falloff::Linear),
        (Falloff::Radial(r), None) => r
            .auto_size_with_symmetry(scene, symmetry)
            .map(Falloff::Radial),
        (Falloff::Cylinder(c), None) => c
            .auto_size_with_symmetry(scene, symmetry)
            .map(Falloff::Cylinder),
        _ => return,
    };
    match fitted {
        Ok(fit) => *field = fit,
        Err(e) => {
            app.status = e;
            return;
        }
    }
    if app.publish_form::<FalloffFields>(stack, vec![]) && i == 0 {
        // The fit places the primary handles. The next tool drag should use them.
        app.falloff_draw_armed = false;
    }
}

/// FO-40.
fn linear_rows(i: usize, l: operandi_core::LinearFalloff, rows: &mut LayerRows) {
    let world = || world_check(i);
    let draw = draw_button;
    let LayerRows {
        fields, buttons, ..
    } = rows;
    fields.extend(layer_vector(
        i,
        "start",
        "Start",
        |x| match x {
            Falloff::Linear(l) => Some(l.start),
            _ => None,
        },
        |x, a, v| {
            if let Falloff::Linear(l) = x {
                l.start[a] = v;
            }
        },
    ));
    fields.extend(layer_vector(
        i,
        "end",
        "End",
        |x| match x {
            Falloff::Linear(l) => Some(l.end),
            _ => None,
        },
        |x, a, v| {
            if let Falloff::Linear(l) = x {
                l.end[a] = v;
            }
        },
    ));
    for (axis, name) in ["X", "Y", "Z"].into_iter().enumerate() {
        buttons.push(
            tf::Button::run(format!("Auto Size {name}"), move |app| {
                auto_size_layer(app, i, Some(axis));
            })
            .tip(format!(
                "Fit Start and End to the selection's bounds along {name}"
            )),
        );
    }
    buttons.push(
        tf::Button::change("Reverse", move |p: &mut FalloffP| {
            if let Some(Falloff::Linear(l)) = layer_mut(p, i) {
                *l = l.reversed();
            }
        })
        .tip("Swap Start and End"),
    );
    fields.push(
        tf::choice(
            &format!("falloff{i}_symmetric"),
            "Symmetric",
            &[
                (FalloffSymmetric::None, "None"),
                (FalloffSymmetric::Start, "Start"),
                (FalloffSymmetric::End, "End"),
            ],
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Linear(l) => l.symmetric,
                _ => FalloffSymmetric::None,
            },
            move |p, s| {
                if let Some(Falloff::Linear(l)) = layer_mut(p, i) {
                    l.symmetric = s;
                }
            },
        )
        .tip("Mirror the ramp about Start or End"),
    );
    fields.push(world());
    if i == 0 {
        buttons.push(draw());
    }
    fields.extend(layer_shape(i, SHAPE, l.shape));
}

/// Solid Core (GitHub #214) of a Radial or Cylinder layer: the share of
/// the radius at full weight before Shape eases the rest.
fn solid_core_field(i: usize) -> tf::Field<FalloffP> {
    fn core(f: &mut Falloff) -> Option<&mut f64> {
        match f {
            Falloff::Radial(r) => Some(&mut r.solid_core),
            Falloff::Cylinder(c) => Some(&mut c.solid_core),
            _ => None,
        }
    }
    tf::percent(
        &format!("falloff{i}_solidCore"),
        "Solid Core",
        " %",
        move |p: &FalloffP| core(&mut layer(p, i)).map_or(0., |c| *c),
        move |p, v| {
            if !v.is_finite() || !(0. ..=100.).contains(&v) {
                return Err("Solid Core must be between 0 and 100%".into());
            }
            if let Some(c) = layer_mut(p, i).and_then(core) {
                *c = v / 100.;
            }
            Ok(())
        },
    )
    .tip("How much of the radius stays at full weight; Shape eases over the rest")
}

/// FO-41.
fn radial_rows(i: usize, r: operandi_core::RadialFalloff, rows: &mut LayerRows) {
    let world = || world_check(i);
    let draw = draw_button;
    let LayerRows {
        fields, buttons, ..
    } = rows;
    fields.extend(layer_vector(
        i,
        "center",
        "Center",
        |x| match x {
            Falloff::Radial(r) => Some(r.center),
            _ => None,
        },
        |x, a, v| {
            if let Falloff::Radial(r) = x {
                r.center[a] = v;
            }
        },
    ));
    fields.extend(layer_vector(
        i,
        "size",
        "Size",
        |x| match x {
            Falloff::Radial(r) => Some(r.size),
            _ => None,
        },
        |x, a, v| {
            if let Falloff::Radial(r) = x {
                r.size[a] = v;
            }
        },
    ));
    buttons.push(
        tf::Button::run("Auto Size", move |app| auto_size_layer(app, i, None))
            .tip("Fit the falloff to the selection's bounds"),
    );
    fields.push(world());
    if i == 0 {
        buttons.push(draw());
    }
    fields.extend(layer_shape(i, SHAPE, r.shape));
    fields.push(solid_core_field(i));
}

/// FO-42.
fn cylinder_rows(i: usize, c: CylinderFalloff, rows: &mut LayerRows) {
    let world = || world_check(i);
    let draw = draw_button;
    let LayerRows {
        fields, buttons, ..
    } = rows;
    fields.extend(layer_vector(
        i,
        "center",
        "Center",
        |x| match x {
            Falloff::Cylinder(c) => Some(c.center),
            _ => None,
        },
        |x, a, v| {
            if let Falloff::Cylinder(c) = x {
                c.center[a] = v;
            }
        },
    ));
    fields.extend(layer_vector(
        i,
        "size",
        "Size",
        |x| match x {
            Falloff::Cylinder(c) => Some(c.size),
            _ => None,
        },
        |x, a, v| {
            if let Falloff::Cylinder(c) = x {
                c.size[a] = v;
            }
        },
    ));
    fields.push(
        tf::choice(
            &format!("falloff{i}_axis"),
            "Axis",
            &[(0usize, "X"), (1, "Y"), (2, "Z")],
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Cylinder(c) => c.axis,
                _ => 1,
            },
            move |p, a| {
                if let Some(Falloff::Cylinder(c)) = layer_mut(p, i) {
                    c.axis = a;
                }
            },
        )
        .tip("The direction the tube runs; Size along it is unused"),
    );
    buttons.push(
        tf::Button::run("Auto Size", move |app| auto_size_layer(app, i, None))
            .tip("Fit the falloff to the selection's bounds"),
    );
    fields.push(world());
    if i == 0 {
        buttons.push(draw());
    }
    fields.extend(layer_shape(i, SHAPE, c.shape));
    fields.push(solid_core_field(i));
}

/// FO-49 (weight maps; colour and morph maps are batch 5).
fn vertex_map_rows(i: usize, v: VertexMapFalloff, rows: &mut LayerRows) {
    let LayerRows { fields, .. } = rows;
    fields.push(
        tf::choice(
            &format!("falloff{i}_vm_mode"),
            "Mode",
            &[
                (VertexMapMode::Magnitude, "Magnitude"),
                (VertexMapMode::Component, "Component"),
            ],
            move |p: &FalloffP| match layer(p, i) {
                Falloff::VertexMap(v) => v.mode,
                _ => VertexMapMode::Magnitude,
            },
            move |p, mode| {
                if let Some(Falloff::VertexMap(v)) = layer_mut(p, i) {
                    v.mode = mode;
                    if mode == VertexMapMode::Magnitude {
                        v.index = 0;
                    }
                }
            },
        )
        .tip("Reads the selected weight map (Weight Map in the Falloff menu)"),
    );
    fields.push(
        tf::count(
            &format!("falloff{i}_vm_index"),
            "Index",
            (0., 3.),
            "Index must be a whole number from 0 to 3",
            move |p: &FalloffP| match layer(p, i) {
                Falloff::VertexMap(v) => v.index as f64,
                _ => 0.,
            },
            move |p, n| {
                if let Some(Falloff::VertexMap(v)) = layer_mut(p, i) {
                    v.index = n;
                }
            },
        )
        .tip("Which channel Component mode reads")
        .enabled_if(
            v.mode == VertexMapMode::Component,
            "Index applies in Component mode",
        ),
    );
}

/// FO-46.
fn selection_rows(i: usize, s: SelectionFalloff, rows: &mut LayerRows) {
    let LayerRows { fields, .. } = rows;
    fields.push(
        tf::count(
            &format!("falloff{i}_steps"),
            "Steps",
            (1., operandi_core::falloff::MAX_SELECTION_STEPS as f64),
            "Steps must be a whole number from 1 to 1000",
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Selection(s) => s.steps as f64,
                _ => 1.,
            },
            move |p, n| {
                if let Some(Falloff::Selection(s)) = layer_mut(p, i) {
                    s.steps = n.max(1);
                }
            },
        )
        .tip("Rings the weight takes to rise from 0 on the selection's border to full. With a tool open, right-click in the view adds one; right-drag right for more, left for fewer"),
    );
    fields.extend(layer_shape(i, SHAPE, s.shape));
}

/// FO-47.
fn soft_selection_rows(i: usize, s: SoftSelectionFalloff, rows: &mut LayerRows) {
    let LayerRows { fields, .. } = rows;
    fields.push(
        tf::number(
            &format!("falloff{i}_soft_radius"),
            "Radius",
            Unit::Distance,
            move |p: &FalloffP| match layer(p, i) {
                Falloff::SoftSelection(s) => s.radius,
                _ => 0.,
            },
            move |p, v| {
                if !(v.is_finite() && v >= 0.) {
                    return Err("Radius must be zero or more".into());
                }
                if let Some(Falloff::SoftSelection(s)) = layer_mut(p, i) {
                    s.radius = v;
                }
                Ok(())
            },
        )
        .tip("How far beyond the selection the effect reaches. With a tool open, right-drag in the view: right for more, left for less"),
    );
    fields.push(
        tf::check(
            &format!("falloff{i}_soft_connect"),
            "Use Connectivity",
            move |p: &FalloffP| matches!(layer(p, i), Falloff::SoftSelection(s) if s.connectivity),
            move |p, on| {
                if let Some(Falloff::SoftSelection(s)) = layer_mut(p, i) {
                    s.connectivity = on;
                }
            },
        )
        .tip("Only points joined to the selection count, measured along the surface; off: straight-line distance"),
    );
    fields.extend(layer_shape(i, SHAPE, s.shape));
    fields.extend(show_checks(i));
}

/// FO-45.
fn element_rows(i: usize, e: ElementFalloff, rows: &mut LayerRows) {
    let LayerRows { fields, .. } = rows;
    let modes: Vec<(TweakMode, &str)> = TweakMode::ALL.iter().map(|&m| (m, m.label())).collect();
    fields.push(
        tf::choice(
            &format!("falloff{i}_el_mode"),
            "Element Mode",
            &modes,
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Element(e) => e.mode,
                _ => TweakMode::Auto,
            },
            move |p, m| {
                if let Some(Falloff::Element(e)) = layer_mut(p, i) {
                    e.mode = m;
                }
            },
        )
        .tip("Which kind of element a press picks; Auto takes the nearest"),
    );
    fields.push(
        tf::number(
            &format!("falloff{i}_el_range"),
            "Range",
            Unit::Distance,
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Element(e) => e.range,
                _ => 0.,
            },
            move |p, v| {
                if !(v.is_finite() && v >= 0.) {
                    return Err("Range must be zero or more".into());
                }
                if let Some(Falloff::Element(e)) = layer_mut(p, i) {
                    e.range = v;
                }
                Ok(())
            },
        )
        .tip(
            "Points within this distance of the picked element move too, less the farther they are",
        )
        .enabled_if(
            e.connect.uses_range(),
            "Rigid Connections moves the whole piece; Range is unused",
        ),
    );
    let connects: Vec<(TweakConnect, &str)> =
        TweakConnect::ALL.iter().map(|&c| (c, c.label())).collect();
    fields.push(
        tf::choice(
            &format!("falloff{i}_el_connect"),
            "Connected Elements",
            &connects,
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Element(e) => e.connect,
                _ => TweakConnect::Ignore,
            },
            move |p, c| {
                if let Some(Falloff::Element(e)) = layer_mut(p, i) {
                    e.connect = c;
                }
            },
        )
        .tip("Ignore: by distance only. Use Connectivity: only the picked piece. Rigid Connections: the whole piece. Edge Loops: the loop through a picked edge"),
    );
    fields.push(
        tf::check(
            &format!("falloff{i}_el_raycast"),
            "Always Raycast",
            move |p: &FalloffP| matches!(layer(p, i), Falloff::Element(e) if e.always_raycast),
            move |p, on| {
                if let Some(Falloff::Element(e)) = layer_mut(p, i) {
                    e.always_raycast = on;
                }
            },
        )
        .tip("Pick on the surface even in wireframe views. Operandi always picks on the surface it draws, so this is stored only (provisional)"),
    );
    fields.extend(layer_shape(i, SHAPE, e.shape));
}

/// FO-48.
fn coplanar_rows(i: usize, c: CoplanarFalloff, rows: &mut LayerRows) {
    let LayerRows { fields, .. } = rows;
    fields.push(
        tf::number(
            &format!("falloff{i}_cop_angle"),
            "Angle",
            Unit::Angle,
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Coplanar(c) => c.angle,
                _ => 0.,
            },
            move |p, v| {
                if !(v.is_finite() && (0. ..=180.).contains(&v)) {
                    return Err("Angle must be from 0° to 180°".into());
                }
                if let Some(Falloff::Coplanar(c)) = layer_mut(p, i) {
                    c.angle = v;
                }
                Ok(())
            },
        )
        .tip("Neighbouring polygons facing within this angle of the selection take part; 0° takes only those facing exactly the same way"),
    );
    fields.push(
        tf::check(
            &format!("falloff{i}_cop_connect"),
            "Use Connectivity",
            move |p: &FalloffP| matches!(layer(p, i), Falloff::Coplanar(c) if c.connectivity),
            move |p, on| {
                if let Some(Falloff::Coplanar(c)) = layer_mut(p, i) {
                    c.connectivity = on;
                }
            },
        )
        .tip("Spread only across polygons joined to the selection; off: any polygon facing the same way"),
    );
    fields.extend(layer_shape(i, SHAPE, c.shape));
    fields.extend(show_checks(i));
}

/// FO-43.
fn screen_rows(i: usize, rows: &mut LayerRows) {
    let draw = draw_button;
    let LayerRows {
        fields, buttons, ..
    } = rows;
    let px = |key: &'static str,
              label: &'static str,
              get: fn(ScreenFalloff) -> f64,
              set: fn(&mut ScreenFalloff, f64)| {
        tf::number(
            &format!("falloff{i}_{key}"),
            label,
            Unit::Suffix(" px"),
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Screen(s) => get(s),
                _ => 0.,
            },
            move |p, v| {
                if !v.is_finite() {
                    return Err(format!("{label} must be a number"));
                }
                if let Some(Falloff::Screen(s)) = layer_mut(p, i) {
                    set(s, v);
                }
                Ok(())
            },
        )
    };
    fields.push(
        px("scr_cx", "Center X", |s| s.center.x, |s, v| s.center.x = v)
            .tip("Pixels from the view's left edge"),
    );
    fields.push(
        px("scr_cy", "Center Y", |s| s.center.y, |s, v| s.center.y = v)
            .tip("Pixels from the view's top edge"),
    );
    fields.push(
        px("scr_size", "Size", |s| s.size, |s, v| s.size = v.max(0.))
            .tip("Radius of the circle on screen"),
    );
    fields.push(
        tf::check(
            &format!("falloff{i}_scr_transparent"),
            "Transparent",
            move |p: &FalloffP| matches!(layer(p, i), Falloff::Screen(s) if s.transparent),
            move |p, on| {
                if let Some(Falloff::Screen(s)) = layer_mut(p, i) {
                    s.transparent = on;
                }
            },
        )
        .tip("Off: only points on polygons facing the view are affected"),
    );
    buttons.push(draw());
}

/// FO-52.
fn lasso_rows(i: usize, rows: &mut LayerRows) {
    let draw = draw_button;
    let LayerRows {
        fields, buttons, ..
    } = rows;
    let styles: Vec<(LassoStyle, &str)> = LassoStyle::ALL.iter().map(|&s| (s, s.label())).collect();
    fields.push(
        tf::choice(
            &format!("falloff{i}_lasso_style"),
            "Style",
            &styles,
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Lasso(l) => l.style,
                _ => LassoStyle::Rectangle,
            },
            move |p, s| {
                if let Some(Falloff::Lasso(l)) = layer_mut(p, i) {
                    l.style = s;
                }
            },
        )
        .tip("The shape a drag draws: freehand, corner to corner, from the centre, or an ellipse in a box"),
    );
    fields.push(
        tf::number(
            &format!("falloff{i}_lasso_soft"),
            "Soft Border",
            Unit::Suffix(" px"),
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Lasso(l) => l.soft_border,
                _ => 0.,
            },
            move |p, v| {
                if !(v.is_finite() && v >= 0.) {
                    return Err("Soft Border must be zero or more".into());
                }
                if let Some(Falloff::Lasso(l)) = layer_mut(p, i) {
                    l.soft_border = v;
                }
                Ok(())
            },
        )
        .tip("Pixels over which the weight fades outside the shape"),
    );
    fields.push(
        tf::check(
            &format!("falloff{i}_world"),
            "Use World Transforms",
            move |p: &FalloffP| matches!(layer(p, i), Falloff::Lasso(l) if l.world),
            move |p, on| {
                if let Some(Falloff::Lasso(l)) = layer_mut(p, i) {
                    l.world = on;
                }
            },
        )
        .tip("Stored. The shape's weights are fixed when it is drawn, so moving meshes afterwards changes nothing (provisional)"),
    );
    buttons.push(draw());
}

/// FO-44.
fn airbrush_rows(i: usize, rows: &mut LayerRows) {
    let LayerRows {
        fields, buttons, ..
    } = rows;
    fields.push(
        tf::number(
            &format!("falloff{i}_air_size"),
            "Size",
            Unit::Suffix(" px"),
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Airbrush(a) => a.size,
                _ => 0.,
            },
            move |p, v| {
                if !(v.is_finite() && v >= 0.) {
                    return Err("Size must be zero or more".into());
                }
                if let Some(Falloff::Airbrush(a)) = layer_mut(p, i) {
                    a.size = v;
                }
                Ok(())
            },
        )
        .tip("Brush radius on screen. Right-drag in the view: right for more, left for less"),
    );
    fields.push(
        tf::number(
            &format!("falloff{i}_air_strength"),
            "Strength",
            Unit::Percent,
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Airbrush(a) => a.strength * 100.,
                _ => 0.,
            },
            move |p, v| {
                if !(v.is_finite() && (0. ..=100.).contains(&v)) {
                    return Err("Strength must be from 0 % to 100 %".into());
                }
                if let Some(Falloff::Airbrush(a)) = layer_mut(p, i) {
                    a.strength = v / 100.;
                }
                Ok(())
            },
        )
        .tip("Weight each brush pass adds"),
    );
    fields.push(
        tf::check(
            &format!("falloff{i}_air_transparent"),
            "Transparent",
            move |p: &FalloffP| matches!(layer(p, i), Falloff::Airbrush(a) if a.transparent),
            move |p, on| {
                if let Some(Falloff::Airbrush(a)) = layer_mut(p, i) {
                    a.transparent = on;
                }
            },
        )
        .tip("Off: only points on polygons facing the view are painted"),
    );
    buttons.push(
        tf::Button::run("Clear Paint", move |app: &mut Operandi| {
            let kept = app
                .editor
                .falloff_stamps
                .iter()
                .filter(|((l, _), _)| *l != i)
                .map(|(k, v)| (*k, v.as_ref().clone()))
                .collect();
            app.run(Command::FalloffStamps(kept));
        })
        .tip("Start the painted weights again from nothing"),
    );
}

/// FO-50, with the noise Type menu (falloff_noise_type.rs, UIC-88/113).
fn noise_rows(i: usize, rows: &mut LayerRows) {
    let world = || world_check(i);
    let LayerRows { fields, .. } = rows;
    let types: Vec<(NoiseFalloffType, &str)> = NoiseFalloffType::ALL
        .into_iter()
        .map(|t| (t, t.label()))
        .collect();
    fields.push(
        tf::choice(
            &format!("falloff{i}_noise_type"),
            "Type",
            &types,
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Noise(n) => n.kind,
                _ => NoiseFalloffType::Smooth,
            },
            move |p, kind| {
                if let Some(Falloff::Noise(n)) = layer_mut(p, i) {
                    n.kind = kind;
                }
            },
        )
        .tip("Which noise sets the weights: Smooth is the original; the others are the texture noises"),
    );
    fields.push(
        tf::number(
            &format!("falloff{i}_noise_scale"),
            "Scale",
            Unit::Distance,
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Noise(n) => n.scale,
                _ => 1.,
            },
            move |p, v| {
                if !(v.is_finite() && v != 0.) {
                    return Err("Scale must be a number other than 0".into());
                }
                if let Some(Falloff::Noise(n)) = layer_mut(p, i) {
                    n.scale = v;
                }
                Ok(())
            },
        )
        .tip("Size of the noise blobs"),
    );
    fields.push(world());
}

/// FO-54.
fn image_rows(app: &Operandi, i: usize, m: ImageFalloff, rows: &mut LayerRows) {
    let world = || world_check(i);
    let LayerRows {
        fields, buttons, ..
    } = rows;
    let name = app
        .editor
        .falloff_image
        .as_ref()
        .and_then(|(p, _)| std::path::Path::new(p).file_name())
        .map_or("(none)".to_owned(), |n| n.to_string_lossy().into_owned());
    fields.push(
        tf::value(&format!("falloff{i}_image_name"), "Image", name)
            .tip("The picture whose brightness is the weight"),
    );
    buttons.push(
        tf::Button::run("Browse…", |app: &mut Operandi| app.choose_falloff_image())
            .tip("Choose the picture"),
    );
    let flag = |key: &'static str,
                label: &'static str,
                tip: &'static str,
                get: fn(ImageFalloff) -> bool,
                set: fn(&mut ImageFalloff, bool)| {
        tf::check(
            &format!("falloff{i}_{key}"),
            label,
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Image(m) => get(m),
                _ => false,
            },
            move |p, on| {
                if let Some(Falloff::Image(m)) = layer_mut(p, i) {
                    set(m, on);
                }
            },
        )
        .tip(tip)
    };
    let num = |key: &'static str,
               label: &'static str,
               unit: Unit,
               tip: &'static str,
               get: fn(ImageFalloff) -> f64,
               set: fn(&mut ImageFalloff, f64)| {
        tf::number(
            &format!("falloff{i}_{key}"),
            label,
            unit,
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Image(m) => get(m),
                _ => 0.,
            },
            move |p, v| {
                if !v.is_finite() {
                    return Err(format!("{label} must be a number"));
                }
                if let Some(Falloff::Image(m)) = layer_mut(p, i) {
                    set(m, v);
                }
                Ok(())
            },
        )
        .tip(tip)
    };
    fields.push(
        flag(
            "img_repeat",
            "Repeat",
            "Tile the picture; off, outside it weighs 0",
            |m| m.repeat,
            |m, v| m.repeat = v,
        )
        .enabled_if(!m.use_uv, "Repeat has no effect through a UV map"),
    );
    fields.push(num(
        "img_soft",
        "Soft Border",
        Unit::Percent,
        "Fade the picture's edges toward its centre",
        |m| m.soft_border,
        |m, v| m.soft_border = v.clamp(0., 100.),
    ));
    fields.push(flag(
        "img_uv",
        "Use Selected UV Map",
        "Look the picture up through the mesh's selected UV map instead of laying it over the view",
        |m| m.use_uv,
        |m, v| m.use_uv = v,
    ));
    fields.push(num(
        "img_scale",
        "Scale",
        Unit::Percent,
        "Size of the picture",
        |m| m.scale,
        |m, v| m.scale = v.max(0.01),
    ));
    fields.push(num(
        "img_px",
        "Pos X",
        Unit::Scalar,
        "Offset across, in picture widths",
        |m| m.pos.x,
        |m, v| m.pos.x = v,
    ));
    fields.push(num(
        "img_py",
        "Pos Y",
        Unit::Scalar,
        "Offset down, in picture heights",
        |m| m.pos.y,
        |m, v| m.pos.y = v,
    ));
    fields.push(num(
        "img_rot",
        "Rotation",
        Unit::Angle,
        "Turn the picture",
        |m| m.rotation,
        |m, v| m.rotation = v,
    ));
    fields.push(world());
}

/// FO-53.
fn path_rows(app: &Operandi, i: usize, rows: &mut LayerRows) {
    let world = || world_check(i);
    let LayerRows {
        fields,
        buttons,
        note: items_note,
    } = rows;
    fields.push(
        tf::number(
            &format!("falloff{i}_path_size"),
            "Size",
            Unit::Distance,
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Path(f) => f.size,
                _ => 1.,
            },
            move |p, v| {
                if !(v.is_finite() && v >= 0.) {
                    return Err("Size must be zero or more".into());
                }
                if let Some(Falloff::Path(f)) = layer_mut(p, i) {
                    f.size = v;
                }
                Ok(())
            },
        )
        .tip("Radius of the tube around the curve"),
    );
    fields.push(world());
    let editing = app.falloff_path_editing;
    buttons.push(
        tf::Button::run(
            if editing {
                "Stop Adding Points"
            } else {
                "Add Points"
            },
            |app: &mut Operandi| {
                app.falloff_path_editing = !app.falloff_path_editing;
                app.status = if app.falloff_path_editing {
                    "Click in the view to add path points; drag a point to move it".into()
                } else {
                    "Path editing off".into()
                };
            },
        )
        .tip("While on, each click in the view adds a point to the curve"),
    );
    buttons.push(
        tf::Button::run("Clear Path", |app: &mut Operandi| {
            app.run(Command::FalloffPath(Vec::new()))
        })
        .tip("Remove every path point"),
    );
    *items_note = Some(format!(
        "{} path point(s). Drag a point to move it.",
        app.editor.falloff_path.len()
    ));
}

/// FO-51.
fn curvature_rows(i: usize, rows: &mut LayerRows) {
    let LayerRows { fields, .. } = rows;
    fields.push(
        tf::number(
            &format!("falloff{i}_curv_scale"),
            "Scale",
            Unit::Scalar,
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Curvature(f) => f.scale,
                _ => 1.,
            },
            move |p, v| {
                if !v.is_finite() {
                    return Err("Scale must be a number".into());
                }
                if let Some(Falloff::Curvature(f)) = layer_mut(p, i) {
                    f.scale = v;
                }
                Ok(())
            },
        )
        .tip("How strongly bumps (up) and dips (down) move away from half weight; negative swaps them"),
    );
}

/// Beyond Modo: Taz's RandomFalloff kit.
fn random_rows(i: usize, rows: &mut LayerRows) {
    let LayerRows { fields, .. } = rows;
    let sources: Vec<(RandomSource, &str)> =
        RandomSource::ALL.iter().map(|&s| (s, s.label())).collect();
    fields.push(
        tf::choice(
            &format!("falloff{i}_random_source"),
            "Source",
            &sources,
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Random(f) => f.source,
                _ => RandomSource::Element,
            },
            move |p, s| {
                if let Some(Falloff::Random(f)) = layer_mut(p, i) {
                    f.source = s;
                }
            },
        )
        .tip("What shares one random weight: each selected element, each connected piece, or each Part tag"),
    );
    fields.push(
        tf::count(
            &format!("falloff{i}_random_seed"),
            "Seed",
            (0., u32::MAX as f64),
            "Seed must be a whole number, 0 or more",
            move |p: &FalloffP| match layer(p, i) {
                Falloff::Random(f) => f.seed as f64,
                _ => 0.,
            },
            move |p, v| {
                if let Some(Falloff::Random(f)) = layer_mut(p, i) {
                    f.seed = v;
                }
            },
        )
        .tip("Another seed draws other weights; the same seed draws the same ones"),
    );
    fields.push(
        tf::check(
            &format!("falloff{i}_random_bipolar"),
            "Bipolar",
            move |p: &FalloffP| matches!(layer(p, i), Falloff::Random(f) if f.bipolar),
            move |p, on| {
                if let Some(Falloff::Random(f)) = layer_mut(p, i) {
                    f.bipolar = on;
                }
            },
        )
        .tip("Weights from -1 to 1 instead of 0 to 1, so some points move the other way"),
    );
}

/// Mix Mode, every layer's last field (FO-11).
fn mix_mode_field(i: usize) -> tf::Field<FalloffP> {
    let tip = if i == 0 {
        "How this falloff combines with the ones below it. On the first falloff it has no effect (FO-32)"
    } else {
        "How this falloff combines with the result of the ones before it"
    };
    let mixes: Vec<(MixMode, &str)> = MixMode::ALL.iter().map(|&m| (m, m.label())).collect();
    tf::choice(
        &format!("falloff{i}_mix"),
        "Mix Mode",
        &mixes,
        move |p: &FalloffP| p.layers.get(i).map_or(MixMode::Multiply, |l| l.1),
        move |p, m| {
            if let Some(l) = p.layers.get_mut(i) {
                l.1 = m;
            }
        },
    )
    .tip(tip)
}

/// One layer's section rows, in the spec's order with Mix Mode last
/// (FO-11, §4).
fn layer_items(app: &Operandi, i: usize, f: Falloff) -> Vec<tf::Item<FalloffP>> {
    let mut rows = LayerRows::default();
    match f {
        Falloff::Linear(l) => linear_rows(i, l, &mut rows),
        Falloff::Radial(r) => radial_rows(i, r, &mut rows),
        Falloff::Cylinder(c) => cylinder_rows(i, c, &mut rows),
        Falloff::VertexMap(v) => vertex_map_rows(i, v, &mut rows),
        Falloff::Selection(s) => selection_rows(i, s, &mut rows),
        Falloff::SoftSelection(s) => soft_selection_rows(i, s, &mut rows),
        Falloff::Element(e) => element_rows(i, e, &mut rows),
        Falloff::Coplanar(c) => coplanar_rows(i, c, &mut rows),
        Falloff::Screen(_) => screen_rows(i, &mut rows),
        Falloff::Lasso(_) => lasso_rows(i, &mut rows),
        Falloff::Airbrush(_) => airbrush_rows(i, &mut rows),
        Falloff::Noise(_) => noise_rows(i, &mut rows),
        Falloff::Image(m) => image_rows(app, i, m, &mut rows),
        Falloff::Path(_) => path_rows(app, i, &mut rows),
        Falloff::Curvature(_) => curvature_rows(i, &mut rows),
        Falloff::Random(_) => random_rows(i, &mut rows),
        // FO-33: no options and no Mix Mode.
        Falloff::Invert => {}
    }
    let LayerRows {
        mut fields,
        buttons,
        note: items_note,
    } = rows;
    if !matches!(f, Falloff::Invert) {
        fields.push(mix_mode_field(i));
    }
    let mut items: Vec<tf::Item<FalloffP>> = fields
        .into_iter()
        .map(|f| tf::Item::Field(Box::new(f)))
        .collect();
    // UIC-116: panel buttons fill the field column, one per row.
    items.extend(buttons.into_iter().map(tf::Item::Wide));
    // A deform preset's own falloff can be fitted again (DEFORM §2); a
    // Selection falloff already follows the selection.
    if i == 0
        && app
            .editor
            .session
            .preset
            .as_ref()
            .and_then(|p| p.row().falloff_kind())
            .is_some_and(|k| {
                use operandi_core::tool_preset::FalloffKind as K;
                matches!(k, K::Linear | K::Radial | K::Cylinder)
            })
    {
        items.push(tf::Item::Wide(
            tf::Button::run("Fit to Selection", |app: &mut Operandi| {
                let Some(row) = app.editor.session.preset.as_ref().map(|p| p.row()) else {
                    return;
                };
                match row.fitted_falloff(&app.editor.scene) {
                    Ok(Some(fitted)) => app.run(Command::SpatialFalloff(Some(fitted))),
                    Ok(None) => {}
                    Err(e) => app.status = e,
                }
            })
            .tip("Fit the falloff to the selection again"),
        ));
    }
    if let Some(note) = items_note {
        items.push(tf::Item::Note(note));
    }
    match f {
        Falloff::Invert => items.push(tf::Item::Note(
            "No options: inverts the weight of the falloffs before it.".into(),
        )),
        Falloff::VertexMap(_) => items.push(tf::Item::Note(
            "Reads the selected weight map; no handles.".into(),
        )),
        _ => {}
    }
    if i > 0 {
        items.push(tf::Item::Wide(
            tf::Button::change("Remove", move |p: &mut FalloffP| {
                if i < p.layers.len() {
                    p.layers.remove(i);
                }
            })
            .tip("Take this falloff off the stack"),
        ));
    }
    items
}

/// Tool Properties: one section per falloff layer, in stack order, under
/// the active tool's rows, or alone when no tool is open (FO-10, FO-16).
pub(crate) struct FalloffFields;

impl ToolFields for FalloffFields {
    const HAUL_PANEL: Option<crate::haul_view::Panel> = Some(crate::haul_view::Panel::Falloff);
    type P = FalloffP;
    fn params(app: &Operandi) -> Option<FalloffP> {
        FalloffP::of(&app.editor)
    }
    fn form(app: &Operandi, p: &FalloffP) -> ToolForm<FalloffP> {
        let mut f = ToolForm::new();
        for (i, &(falloff, _)) in p.layers.iter().enumerate() {
            f.section(section_name(falloff), false, layer_items(app, i, falloff));
        }
        f.note("Esc in the view clears the falloff when no tool edit is in progress.");
        f
    }
    fn publish(app: &mut Operandi, p: FalloffP) -> Result<()> {
        for (field, _) in &p.layers {
            field.validate()?;
        }
        let screen = app.screen_layer();
        let started = app.editor.begin_falloff_edit();
        let result = publish_stack(app, p);
        if result.is_ok() {
            if screen != app.screen_layer() {
                app.restamp_screen_falloffs();
            }
            if started && !app.editor.session.tweak_held {
                app.editor.finish_falloff_edit();
            }
        } else if started {
            app.editor.cancel_falloff_edit()?;
        }
        result
    }
    fn published(app: &mut Operandi) {
        app.status = "Falloff changed".into();
    }
}

fn publish_stack(app: &mut Operandi, p: FalloffP) -> Result<()> {
    let Some(&(first, mix)) = p.layers.first() else {
        return app.editor.dispatch(Command::SpatialFalloff(None));
    };
    if app.editor.spatial_falloff != Some(first) {
        app.editor.dispatch(Command::SpatialFalloff(Some(first)))?;
    }
    if app.editor.spatial_falloff_mix != mix {
        app.editor.dispatch(Command::SpatialFalloffMix(mix))?;
    }
    let added = p.layers[1..].to_vec();
    if app.editor.added_falloffs != added {
        app.editor.dispatch(Command::AddedFalloffs(added))?;
    }
    Ok(())
}

/// The first Selection layer of the stack and where it is (0 = the active
/// falloff), for the right-click Steps gesture (FO-46).
pub(crate) fn selection_layer(editor: &operandi_core::Editor) -> Option<(usize, SelectionFalloff)> {
    let p = FalloffP::of(editor)?;
    p.layers.iter().enumerate().find_map(|(i, (f, _))| match f {
        Falloff::Selection(s) => Some((i, *s)),
        _ => None,
    })
}

/// The first Soft Selection layer of the stack and where it is, for the
/// right-drag Radius gesture (FO-47, FO-Q05).
pub(crate) fn soft_selection_layer(
    editor: &operandi_core::Editor,
) -> Option<(usize, SoftSelectionFalloff)> {
    let p = FalloffP::of(editor)?;
    p.layers.iter().enumerate().find_map(|(i, (f, _))| match f {
        Falloff::SoftSelection(s) => Some((i, *s)),
        _ => None,
    })
}

/// Set Soft Selection layer `i`'s Radius (the right-drag gesture).
pub(crate) fn set_soft_selection_radius(app: &mut Operandi, i: usize, radius: f64) {
    if let Some((_, mut s)) = soft_selection_layer(&app.editor).filter(|(at, _)| *at == i)
        && s.radius != radius
    {
        s.radius = radius;
        set_layer(app, i, Falloff::SoftSelection(s));
    }
}

/// Set Selection layer `i`'s Steps (the right-click gesture).
pub(crate) fn set_selection_steps(app: &mut Operandi, i: usize, steps: u32) {
    if let Some((_, mut s)) = selection_layer(&app.editor).filter(|(at, _)| *at == i) {
        s.steps = steps;
        set_layer(app, i, Falloff::Selection(s));
    }
}

/// FO-04: Cylinder chosen while a tool is open fits the selection's
/// bounding box (Linear and Radial keep their last settings, FAL-M-03).
pub(crate) fn fitted_on_choose(editor: &operandi_core::Editor, f: Falloff) -> Falloff {
    match f {
        Falloff::Cylinder(c) if editor.session.live.is_some() => c
            .auto_size_with_symmetry(&editor.scene, editor.active_symmetry())
            .map_or(f, Falloff::Cylinder),
        _ => f,
    }
}

impl Operandi {
    /// The context-bar Falloff menu: choose a type (replacing the stack),
    /// Add one on top, or Clear Falloffs (FO-15, FO-20..23). Options are
    /// in Tool Properties (FO-Q10).
    pub(crate) fn falloff_menu(&mut self, ui: &mut Ui) {
        self.menu_owned_input = true;
        let enabled = self
            .editor
            .session
            .live
            .as_ref()
            .is_none_or(|l| l.tool.card().layers.falloff);
        if !enabled {
            ui.weak("Drop the current tool to change the falloff.");
        }
        ui.gated_ui(
            crate::unavailable::unless(enabled, "The active tool has no falloff; drop it first"),
            |ui| {
                let current = self.editor.spatial_falloff;
                let mut next = current;
                ui.set_min_width(180.);
                // FO-20, the built types (batch 1).
                if ui.selectable_label(current.is_none(), "(none)").clicked() {
                    next = None;
                }
                let kinds = self.falloff_types();
                for (kind, tip) in kinds {
                    let on = current.is_some_and(|c| {
                        std::mem::discriminant(&c) == std::mem::discriminant(&kind)
                    });
                    if ui
                        .selectable_label(on, kind.label())
                        .on_hover_text(tip)
                        .clicked()
                        && !on
                    {
                        next = Some(kind);
                    }
                }
                if next != current {
                    self.choose_tool_falloff(next);
                }
                ui.separator();
                let has = current.is_some();
                self.invert_falloff_entry(ui, has);
                ui.separator();
                // FO-21, the built types in the spec's order.
                let none = crate::unavailable::unless(
                    has,
                    "Choose a falloff first; added ones stack on top",
                );
                ui.gated_ui(none, |ui| {
                    ui.menu_button("Add", |ui| {
                        for f in self.add_choices() {
                            if ui.button(f.label()).clicked() {
                                let mut added = self.editor.added_falloffs.clone();
                                added.push((f, MixMode::Multiply));
                                self.run(Command::AddedFalloffs(added));
                                ui.close();
                            }
                        }
                    })
                    .response
                    .on_hover_text("Stack another falloff on top, with its own Mix Mode");
                });
                // FO-22.
                let clicked = ui
                    .gated(
                        crate::unavailable::unless(has, "No falloff is active"),
                        egui::Button::new("Clear Falloffs"),
                    )
                    .on_hover_text("Remove every falloff layer")
                    .clicked();
                if clicked {
                    self.run(Command::SpatialFalloff(None));
                    ui.close();
                }
                ui.separator();
                self.vertex_map_row(ui, true);
            },
        );
        ui.weak("Options are in Tool Properties.");
    }

    /// The Falloff menu's types, each with its tooltip, in menu order
    /// (FO-20). PF-07: the list ends with Coplanar; Invert isn't a type,
    /// it has its own entry after them (`invert_falloff_entry`).
    pub(crate) fn falloff_types(&self) -> [(Falloff, &'static str); 16] {
        [
            (
                self.editor.linear_falloff_preset.into(),
                "A ramp from Start (full) to End (none)",
            ),
            (
                Falloff::Cylinder(CylinderFalloff::default()),
                "Full along a tube's axis, none at its wall",
            ),
            (
                self.editor.radial_falloff_preset.into(),
                "Full at the centre, none at the edge of an ellipsoid",
            ),
            (
                Falloff::Airbrush(AirbrushFalloff::default()),
                "Paint the falloff by dragging over the mesh; it builds up as you scrub",
            ),
            (
                Falloff::Screen(ScreenFalloff::default()),
                "A circle on screen: press for its centre, drag for its size",
            ),
            (
                Falloff::Element(ElementFalloff::default()),
                "Press on a vertex, edge or polygon and drag it; Range spreads the move around it",
            ),
            (
                Falloff::Noise(NoiseFalloff::default()),
                "Smooth 3D noise: roughs up a surface with Move",
            ),
            (
                Falloff::Curvature(CurvatureFalloff::default()),
                "Weights from how sharply the surface bends",
            ),
            (
                Falloff::Random(RandomFalloff::default()),
                "A random weight per element, connected piece or Part tag",
            ),
            (
                Falloff::VertexMap(VertexMapFalloff::default()),
                "Weights from the selected weight map (VMF-01)",
            ),
            (
                Falloff::Selection(SelectionFalloff::default()),
                "Weights from the component selection: 0 on its border, rising inward",
            ),
            (
                Falloff::SoftSelection(SoftSelectionFalloff::default()),
                "The selection at full weight, fading out over Radius beyond it",
            ),
            (
                Falloff::Lasso(LassoFalloff::default()),
                "A shape drawn on screen; inside is full, outside none",
            ),
            (
                Falloff::Path(PathFalloff::default()),
                "A tube around a curve: click in the view to add its points",
            ),
            (
                Falloff::Image(ImageFalloff::default()),
                "A picture's brightness, laid over the view or through the UV map",
            ),
            (
                Falloff::Coplanar(CoplanarFalloff::default()),
                "The selection plus neighbouring polygons facing within Angle of it",
            ),
        ]
    }

    /// PF-07: the Falloff menu's Invert entry, between the types and Add.
    /// It stacks an Invert layer on the falloff in use (VMF-12) rather
    /// than replacing it, so it needs one to act on.
    fn invert_falloff_entry(&mut self, ui: &mut Ui, has: bool) {
        let clicked = ui
            .gated(
                crate::unavailable::unless(
                    has,
                    "Choose a falloff first; Invert turns its weights round",
                ),
                egui::Button::new(Falloff::Invert.label()),
            )
            .on_hover_text("Stack an Invert layer on top: 1 − the weight of the falloffs before it")
            .clicked();
        if clicked {
            self.stack_invert_falloff();
            ui.close();
        }
    }

    /// Stacks an Invert layer on top of the falloffs in use (PF-07).
    pub(crate) fn stack_invert_falloff(&mut self) {
        let mut added = self.editor.added_falloffs.clone();
        added.push((Falloff::Invert, MixMode::Multiply));
        self.run(Command::AddedFalloffs(added));
    }

    pub(crate) fn choose_tool_falloff(&mut self, next: Option<Falloff>) {
        let next = next.map(|f| fitted_on_choose(&self.editor, f));
        let started = self.editor.begin_falloff_edit();
        if self.run_ok(Command::SpatialFalloff(next)) {
            // FO-05/53: drawn kinds wait for a press, Path for clicks.
            self.falloff_draw_armed = next.is_some_and(|f| {
                f.has_handles() || matches!(f, Falloff::Screen(_) | Falloff::Lasso(_))
            });
            self.falloff_path_editing = matches!(next, Some(Falloff::Path(_)));
            if matches!(next, Some(Falloff::Image(_))) && self.editor.falloff_image.is_none() {
                self.editor.falloff_image = self.falloff_image.clone();
            }
            self.restamp_screen_falloffs();
        }
        if started {
            self.editor.finish_falloff_edit();
        }
    }

    /// FO-21: what Add offers, built types only, in the spec's order.
    pub(crate) fn add_choices(&self) -> [Falloff; 17] {
        [
            Falloff::Invert,
            Falloff::from(self.editor.linear_falloff_preset),
            Falloff::Cylinder(CylinderFalloff::default()),
            Falloff::from(self.editor.radial_falloff_preset),
            Falloff::Airbrush(AirbrushFalloff::default()),
            Falloff::Screen(ScreenFalloff::default()),
            Falloff::Element(ElementFalloff::default()),
            Falloff::Noise(NoiseFalloff::default()),
            Falloff::Curvature(CurvatureFalloff::default()),
            Falloff::Random(RandomFalloff::default()),
            Falloff::VertexMap(VertexMapFalloff::default()),
            Falloff::Path(PathFalloff::default()),
            Falloff::Lasso(LassoFalloff::default()),
            Falloff::Image(ImageFalloff::default()),
            Falloff::Selection(SelectionFalloff::default()),
            // FO-21 (proposed): Soft Selection and Coplanar can stack too.
            Falloff::SoftSelection(SoftSelectionFalloff::default()),
            Falloff::Coplanar(CoplanarFalloff::default()),
        ]
    }

    /// The first Element layer of the stack (FO-45), whose options the
    /// press-to-pick uses.
    pub(crate) fn element_falloff(&self) -> Option<ElementFalloff> {
        FalloffP::of(&self.editor)?
            .layers
            .iter()
            .find_map(|(f, _)| match f {
                Falloff::Element(e) => Some(*e),
                _ => None,
            })
    }

    /// Esc over a view with no tool edit in progress clears the falloff
    /// (FO-02), as it does Constrain to Background.
    pub(crate) fn escape_clears_falloff(&self) -> bool {
        self.editor.spatial_falloff.is_some()
            && !self.editor.session.live.as_ref().is_some_and(|l| l.applied)
            && self
                .editor
                .session
                .pen_draft
                .as_ref()
                .is_none_or(|d| d.points().is_empty())
            && self.draw.is_none()
            && self.utility.is_none()
            && self.sculpt.brush.is_none()
    }

    /// VM-02: the selected weight map of the active mesh, which the Vertex
    /// Map falloff reads and the Vertex Map Tools paint.
    pub(crate) fn weight_map_row(&mut self, ui: &mut Ui) {
        self.vertex_map_row(ui, false);
    }

    /// The map picker; `in_menu` (the Falloff menu) also lists morph and
    /// colour maps, as a submenu.
    fn vertex_map_row(&mut self, ui: &mut Ui, in_menu: bool) {
        // FO-49: the Vertex Map falloff also reads morph and colour maps,
        // listed after the weight maps with their kind.
        let names: Vec<(String, &str)> = self
            .editor
            .scene
            .active()
            .map(|i| {
                let a = &i.mesh.attributes;
                a.point_weights
                    .keys()
                    .map(|n| (n.clone(), ""))
                    .chain(
                        a.relative_morphs
                            .keys()
                            .filter(|_| in_menu)
                            .map(|n| (n.clone(), " (morph)")),
                    )
                    .chain(
                        a.corner_colors
                            .keys()
                            .filter(|_| in_menu)
                            .map(|n| (n.clone(), " (colour)")),
                    )
                    .collect()
            })
            .unwrap_or_default();
        let current = self.editor.selected_weight_map.clone();
        let shown = current.clone().unwrap_or_else(|| "(none)".into());
        let mut next = current.clone();
        // Each entry's place, for tests ("Weight Map: <name>").
        let mut drawn: Vec<(String, egui::Rect)> = Vec::new();
        let entries = |ui: &mut Ui| {
            let none = ui.selectable_label(current.is_none(), "(none)");
            drawn.push(("Weight Map: (none)".into(), none.rect));
            if none.clicked() {
                next = None;
            }
            for (n, kind) in &names {
                let r = ui.selectable_label(current.as_deref() == Some(n), format!("{n}{kind}"));
                drawn.push((format!("Weight Map: {n}"), r.rect));
                if r.clicked() {
                    next = Some(n.clone());
                }
            }
        };
        if in_menu {
            // #1377: inside the Falloff menu a dropdown can't open (the
            // menu closes on the click that would open it), so the maps
            // are a submenu; picking one closes the menu like a type does.
            let r = ui
                .menu_button(format!("Weight Map: {shown}"), entries)
                .response
                .on_hover_text(
                    "The weight map the Vertex Map falloff reads and the \
                     Vertex Map tools paint (VM-02)",
                );
            #[cfg(test)]
            {
                let rects = &mut self.layouts.mode_bar_rects;
                rects.insert("Falloff Weight Map".into(), r.rect);
                rects.extend(drawn);
            }
            #[cfg(not(test))]
            let _ = (r, drawn);
        } else {
            option_row::dropdown(ui, "weight-map", "Weight Map", &shown, entries);
        }
        if next != current {
            self.run(Command::SelectWeightMap(next));
        }
    }
}
