//! The muscle commands (spec muscles-2026-11-28): Add Muscle (MU-16),
//! Attach Muscles (MU-23), Set Rest (MU-12) and the query the test bridge
//! reads (MU-24). Each edit is one undo step (UIC-224). The muscles a rig
//! gets (Add Arm Muscles, Add Body Muscles, Mirror Muscle) are in
//! muscle_rig.rs.
use crate::character_rig as cr;
use crate::locator::LocatorKind;
use crate::mesh_stack::{MeshOp, MeshStack, OpKind};
use crate::muscle::{self, MUSCLE_OP, MuscleValues, PUSH_OP, PushValues};
use crate::skin::SKIN_OP;
use crate::{Command, Editor, Result, Scene};
use glam::DVec3;
use serde_json::{Map, Value, json};

type Args = Map<String, Value>;

/// The group under a rig's root that holds its muscles (MU-41).
pub const MUSCLES_GROUP: &str = "Muscles";
/// A new muscle's wireframe colour (display RGB): a muscle red.
pub const MUSCLE_WIRE: [f64; 3] = [0.86, 0.27, 0.24];

pub(crate) fn id_arg(a: &Args, name: &str) -> Result<Option<u64>> {
    match a.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n
            .as_u64()
            .map(Some)
            .ok_or_else(|| format!("{name} is an item id")),
        Some(Value::String(s)) => s
            .trim()
            .parse()
            .map(Some)
            .map_err(|_| format!("{name} is an item id")),
        Some(_) => Err(format!("{name} is an item id")),
    }
}

pub(crate) fn ids(a: &Args, name: &str) -> Result<Option<Vec<u64>>> {
    match a.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => Ok(Some(vec![
            n.as_u64().ok_or(format!("{name} are item ids"))?,
        ])),
        Some(Value::String(s)) => s
            .split(',')
            .map(|p| p.trim().parse().map_err(|_| format!("{name} are item ids")))
            .collect::<Result<Vec<u64>>>()
            .map(Some),
        Some(Value::Array(list)) => list
            .iter()
            .map(|v| v.as_u64().ok_or_else(|| format!("{name} are item ids")))
            .collect::<Result<Vec<u64>>>()
            .map(Some),
        Some(_) => Err(format!("{name} are item ids")),
    }
}

fn new_op(stack: &mut MeshStack, at: usize, type_id: &str, values: Value) -> u64 {
    let id = stack.next_id;
    stack.next_id += 1;
    stack.ops.insert(
        at.min(stack.ops.len()),
        MeshOp {
            name: None,
            id,
            enabled: true,
            kind: OpKind::Op {
                type_id: type_id.into(),
                values,
            },
            selection: Vec::new(),
            falloffs: Vec::new(),
            stash: None,
            unplugged: false,
        },
    );
    id
}

pub(crate) fn write_op(
    scene: &mut Scene,
    item: u64,
    op: u64,
    type_id: &str,
    values: Value,
) -> Result<()> {
    let row = scene
        .item_mut(item)
        .and_then(|i| i.mesh_stack.as_mut())
        .and_then(|s| s.ops.iter_mut().find(|o| o.id == op))
        .ok_or("The mesh operation is gone")?;
    row.kind = OpKind::Op {
        type_id: type_id.into(),
        values,
    };
    Ok(())
}

pub(crate) fn to_value<T: serde::Serialize>(v: &T) -> Result<Value> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

/// MU-01, MU-16: a new mesh item named `name` whose Mesh Stack is a
/// Muscle step from `values`, its Rest Length measured from Start and End
/// as they are now (MU-12). The selection is left alone. Returns its id.
pub fn add_muscle(scene: &mut Scene, name: &str, mut values: MuscleValues) -> Result<u64> {
    let selection = scene.selection.clone();
    scene.new_mesh_named(Some(name.into()))?;
    scene.selection = selection;
    let id = scene.items.last().ok_or("No item was made")?.id;
    if let Ok((a, b)) = muscle::ends(scene, &values) {
        values.rest_length = (b - a).length();
    }
    let values = to_value(&values)?;
    muscle::parse_muscle(&values)?;
    let item = scene.item_mut(id).expect("made");
    // A muscle is easy to pick out in the view: its wire has its own
    // colour, an ordinary Draw Options colour the user can change
    // (Display tab, CP-D07).
    item.common.extras.draw_options = Some(crate::item_extras::DrawOptions {
        wireframe: crate::item_extras::WireColor::User,
        wire_color: MUSCLE_WIRE,
        ..Default::default()
    });
    let mut stack = MeshStack::default();
    new_op(&mut stack, 0, MUSCLE_OP, values);
    item.mesh_stack = Some(stack);
    Ok(id)
}

/// MU-23: makes `skin` ride `muscles`: adds them to its Muscle Push step,
/// which is made right after its skin step (on top of the stack when it
/// has none) the first time. Returns how many were new to it.
pub fn attach(scene: &mut Scene, skin: u64, muscles: &[u64]) -> Result<usize> {
    let item = scene
        .item(skin)
        .filter(|i| i.is_mesh())
        .ok_or("Attach Muscles needs a mesh for the muscles to push")?;
    if muscle::is_muscle(item) {
        return Err(format!(
            "{} is a muscle: pick the skin mesh last",
            item.name
        ));
    }
    for &m in muscles {
        let it = scene.item(m).ok_or_else(|| format!("No item {m}"))?;
        if !muscle::is_muscle(it) {
            return Err(format!(
                "{} isn't a muscle (it has no Muscle step)",
                it.name
            ));
        }
    }
    let (op, mut values) = match muscle::push_op(scene, skin) {
        Some((op, v)) => (Some(op), v),
        None => (None, PushValues::default()),
    };
    let mut added = 0;
    for &m in muscles {
        if !values.muscles.contains(&m) {
            values.muscles.push(m);
            added += 1;
        }
    }
    if added == 0 {
        return Ok(0);
    }
    let values = to_value(&values)?;
    match op {
        Some(op) => write_op(scene, skin, op, PUSH_OP, values)?,
        None => {
            let stack = scene
                .item_mut(skin)
                .expect("checked")
                .mesh_stack
                .get_or_insert_with(MeshStack::default);
            // MU-20: after the skin step, so it pushes the posed skin.
            let at = stack
                .ops
                .iter()
                .position(|o| o.kind.type_id() == SKIN_OP)
                .map_or(stack.ops.len(), |i| i + 1);
            new_op(stack, at, PUSH_OP, values);
        }
    }
    Ok(added)
}

/// MU-12 Set Rest: measures muscle `item`'s Rest Length again from where
/// Start and End are now. Returns the new length.
pub fn set_rest(scene: &mut Scene, item: u64) -> Result<f64> {
    let (op, mut v) = muscle::muscle_op(scene, item).ok_or("Select a muscle")?;
    let (a, b) = muscle::ends(scene, &v).map_err(|why| why.text().to_string())?;
    v.rest_length = (b - a).length();
    write_op(scene, item, op, MUSCLE_OP, to_value(&v)?)?;
    Ok(v.rest_length)
}

/// The Rest Length value Set Rest would write for Muscle step `op` of
/// `item` (the Properties button sets it with the ordinary set-values
/// command, as Wrap's Rebind does).
pub fn rest_length(scene: &Scene, item: u64, op: u64) -> Result<Value> {
    let (found, v) = muscle::muscle_op(scene, item).ok_or("The Muscle step is gone")?;
    if found != op {
        return Err("The Muscle step is gone".into());
    }
    let (a, b) = muscle::ends(scene, &v).map_err(|why| why.text().to_string())?;
    Ok((b - a).length().into())
}

/// MU-16 Add > Muscle: a muscle between the first two items picked; with
/// fewer than two, between two new locators 30 cm apart. Returns the
/// muscle's id (the last item).
pub fn add_from_picked(scene: &mut Scene) -> Result<u64> {
    let (start, end) = match scene.picked_items().as_slice() {
        [start, end, ..] => (*start, *end),
        _ => {
            let name = scene.free_name("Muscle Start");
            let start = cr::add_locator(scene, LocatorKind::Group, &name, None, DVec3::ZERO)?;
            let name = scene.free_name("Muscle End");
            let end = cr::add_locator(
                scene,
                LocatorKind::Group,
                &name,
                None,
                DVec3::new(0.3, 0., 0.),
            )?;
            (start, end)
        }
    };
    let name = scene.free_name("Muscle");
    add_muscle(
        scene,
        &name,
        MuscleValues {
            start,
            end,
            ..Default::default()
        },
    )
}

pub(crate) fn selected_muscles(scene: &Scene) -> Vec<u64> {
    scene
        .picked_items()
        .into_iter()
        .filter(|&i| scene.item(i).is_some_and(muscle::is_muscle))
        .collect()
}

/// The handler for the `operandi.muscle.*` edits.
pub fn run(e: &mut Editor, name: &str, a: &Args) -> Result<Option<Command>> {
    match name {
        "operandi.muscle.add" => {
            let ends = match (id_arg(a, "start")?, id_arg(a, "end")?) {
                (Some(s), Some(n)) => Some((s, n)),
                (None, None) => None,
                _ => return Err("Give both start and end, or neither".into()),
            };
            if let Some((s, n)) = ends {
                for id in [s, n] {
                    if e.scene.item(id).is_none() {
                        return Err(format!("No item {id}"));
                    }
                }
                if s == n {
                    return Err("Start and End must be two different items".into());
                }
            }
            e.anim_step("Add Muscle", |e| {
                let scene = &mut e.scene;
                let id = match ends {
                    Some((start, end)) => {
                        let name = scene.free_name("Muscle");
                        add_muscle(
                            scene,
                            &name,
                            MuscleValues {
                                start,
                                end,
                                ..Default::default()
                            },
                        )?
                    }
                    None => add_from_picked(scene)?,
                };
                scene.select_item(Some(id));
                Ok(true)
            })?;
            Ok(None)
        }
        "operandi.muscle.attach" => {
            // MU-23: the muscles, then the skin mesh.
            let picked = e.scene.picked_items();
            let skin = match id_arg(a, "item")? {
                Some(id) => id,
                None => picked
                    .iter()
                    .rev()
                    .copied()
                    .find(|&i| {
                        e.scene
                            .item(i)
                            .is_some_and(|it| it.is_mesh() && !muscle::is_muscle(it))
                    })
                    .ok_or("Select the muscles, then the mesh they push")?,
            };
            let muscles = match ids(a, "muscles")? {
                Some(m) => m,
                None => selected_muscles(&e.scene),
            };
            if muscles.is_empty() {
                return Err("Select the muscles, then the mesh they push".into());
            }
            e.anim_step("Attach Muscles", |e| {
                Ok(attach(&mut e.scene, skin, &muscles)? > 0)
            })?;
            Ok(None)
        }
        "operandi.muscle.setRest" => {
            let muscles = match ids(a, "items")? {
                Some(m) => m,
                None => selected_muscles(&e.scene),
            };
            if muscles.is_empty() {
                return Err("Select a muscle".into());
            }
            e.anim_step("Set Rest", |e| {
                for &m in &muscles {
                    set_rest(&mut e.scene, m)?;
                }
                Ok(true)
            })?;
            Ok(None)
        }
        "operandi.muscle.addArmMuscles"
        | "operandi.muscle.addBodyMuscles"
        | "operandi.muscle.mirror" => crate::muscle_rig::run(e, name, a),
        "operandi.muscle.query" => Ok(None),
        _ => Err(format!("Unknown muscle command {name}")),
    }
}

fn point(p: DVec3) -> Value {
    json!([p.x, p.y, p.z])
}

/// `operandi.muscle.query` (MU-24): every muscle with its values and its
/// shape now, and every mesh that rides muscles.
pub fn answer(e: &Editor, name: &str, a: &Args) -> Option<Result<String>> {
    if name != "operandi.muscle.query" {
        return None;
    }
    Some((|| {
        let only = id_arg(a, "item")?;
        let scene = e.evaluated(crate::evaluate::Purpose::Final);
        let scene: &Scene = &scene;
        let wanted = |id: u64| only.is_none_or(|o| o == id);
        let mut muscles = Vec::new();
        let mut skins = Vec::new();
        for item in &scene.items {
            if !wanted(item.id) {
                continue;
            }
            if let Some((op, v)) = muscle::muscle_op(scene, item.id) {
                let mut row = json!({
                    "item": item.id,
                    "name": item.name,
                    "op": op,
                    "values": to_value(&v)?,
                });
                match muscle::shape(scene, &v) {
                    Ok(s) => {
                        let (a, b) = muscle::ends(scene, &v).map_err(|w| w.text().to_string())?;
                        row["length"] = (b - a).length().into();
                        row["start"] = point(s.a);
                        row["end"] = point(s.b);
                        row["fatness"] = s.fat.into();
                        row["restRadius"] = s.rest_radius(0.5).into();
                        row["radius"] = s.radius(0.5).into();
                    }
                    Err(why) => row["problem"] = why.text().into(),
                }
                row["points"] = item.mesh.vertices.len().into();
                muscles.push(row);
            }
            if let Some((op, v)) = muscle::push_op(scene, item.id) {
                let after_skin = item.mesh_stack.as_ref().is_some_and(|s| {
                    let at = |id: &str| s.ops.iter().position(|o| o.kind.type_id() == id);
                    match (at(SKIN_OP), at(PUSH_OP)) {
                        (Some(skin), Some(push)) => push > skin,
                        _ => true,
                    }
                });
                skins.push(json!({
                    "item": item.id,
                    "name": item.name,
                    "op": op,
                    "muscles": v.muscles,
                    "reach": v.reach,
                    "strength": v.strength,
                    "weightMap": v.weight_map,
                    "afterSkin": after_skin,
                }));
            }
        }
        Ok(json!({ "muscles": muscles, "skins": skins }).to_string())
    })())
}
