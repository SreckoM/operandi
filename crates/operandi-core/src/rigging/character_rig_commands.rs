//! The character rig's commands (ACS-00: every feature is a named command
//! the MCP bridge reaches, with a query, UIC-160..165). Edits are one undo
//! step each (UIC-224); switching context is a UI command (ACS-02,
//! UIC-225). See character_rig.rs.
use crate::character_rig::{
    self as cr, BipedOptions, CharacterRig, RigContext, Side, side_of, world_pos,
};
/// The rig tab's Space and Resolution fields and the Bind Map dialog read
/// these (the app reaches core's rig modules through this one).
pub use crate::rigging::acs3_attach_commands::{ResolutionChoice, selected_resolutions};
pub use crate::rigging::acs3_bind_commands::{BindMapChoice, BindMapRow, bind_map_choice};
pub use crate::rigging::acs3_rig_clay;
pub use crate::rigging::acs3_space_commands::{SpaceChoice, selected_spaces};
use crate::{Command, Editor, Result, Scene};
use glam::DVec3;
use serde_json::{Map, Value, json};

type Args = Map<String, Value>;

/// The refusal when there's no rig to work on.
pub const NO_RIG: &str = "Add a Biped rig first (Rig tab ▸ New Biped Rig)";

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

pub(crate) fn num(a: &Args, name: &str) -> Result<Option<f64>> {
    match a.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => Ok(n.as_f64()),
        Some(Value::String(s)) => s
            .trim()
            .parse()
            .map(Some)
            .map_err(|_| format!("{name} is a number")),
        Some(_) => Err(format!("{name} is a number")),
    }
}

pub(crate) fn flag(a: &Args, name: &str) -> Result<Option<bool>> {
    match a.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(Value::String(s)) => crate::command_args::boolean(name, s).map(Some),
        Some(_) => Err(format!("{name} must be true or false")),
    }
}

pub(crate) fn text<'a>(a: &'a Args, name: &str) -> Option<&'a str> {
    a.get(name).and_then(Value::as_str)
}

fn vec3(a: &Args, name: &str) -> Result<Option<DVec3>> {
    let Some(v) = a.get(name) else {
        return Ok(None);
    };
    let parts: Vec<f64> = match v {
        Value::Null => return Ok(None),
        Value::String(s) => s
            .split(',')
            .map(|p| {
                p.trim()
                    .parse::<f64>()
                    .map_err(|_| format!("{name} is x,y,z"))
            })
            .collect::<Result<_>>()?,
        Value::Array(list) => list
            .iter()
            .map(|p| p.as_f64().ok_or_else(|| format!("{name} is x,y,z")))
            .collect::<Result<_>>()?,
        _ => return Err(format!("{name} is x,y,z")),
    };
    match parts.as_slice() {
        [x, y, z] if parts.iter().all(|v| v.is_finite()) => Ok(Some(DVec3::new(*x, *y, *z))),
        _ => Err(format!("{name} is x,y,z")),
    }
}

/// The rig a command works on (ACS-10 edit rig): `rig` (its root id),
/// else the rig of the selected item, else the newest rig.
pub fn target_rig(scene: &Scene, a: &Args) -> Result<u64> {
    if let Some(r) = id_arg(a, "rig")? {
        return scene
            .character_rig(r)
            .map(|c| c.root)
            .ok_or_else(|| format!("{r} isn't a character rig's root"));
    }
    scene
        .selected_items()
        .into_iter()
        .find_map(|i| scene.character_rig_of(i).map(|c| c.root))
        .or_else(|| scene.character_rigs().last().map(|c| c.root))
        .ok_or_else(|| NO_RIG.into())
}

/// A guide by id or by role (`leg.L.knee`) in rig `root`.
fn guide_arg(scene: &Scene, root: u64, a: &Args) -> Result<u64> {
    let rig = scene.character_rig(root).ok_or(NO_RIG)?;
    let v = a
        .get("guide")
        .ok_or("Give guide (an id or a role such as leg.L.knee)")?;
    if let Some(role) = v.as_str().filter(|s| s.contains('.')) {
        return rig
            .guide(role)
            .ok_or_else(|| format!("No guide {role} in this rig"));
    }
    let id = id_arg(a, "guide")?.ok_or("Give guide")?;
    rig.guides
        .iter()
        .any(|p| p.item == id)
        .then_some(id)
        .ok_or_else(|| format!("{id} isn't one of this rig's guides"))
}

/// Runs `edit` as one undo step in Setup mode (ACS-02: guides and the
/// bind skeleton are the rig's setup state), then puts Setup back as the
/// rig's context wants it.
pub(crate) fn setup_step(
    e: &mut Editor,
    root: u64,
    label: &str,
    edit: impl FnOnce(&mut Editor) -> Result<bool>,
) -> Result<()> {
    let was = e.scene.animation.setup;
    set_setup(e, true);
    let result = e.anim_step(label, edit);
    let want = e
        .scene
        .character_rig(root)
        .map_or(was, |c| c.context.is_setup());
    set_setup(e, want);
    result
}

pub(crate) fn set_setup(e: &mut Editor, on: bool) {
    if e.scene.animation.setup != on {
        e.scene.animation.setup = on;
        let now = e.scene.time.current;
        crate::animation::pose(&mut e.scene, now);
    }
}

/// The handler for every `operandi.acs.*` edit.
pub fn run(e: &mut Editor, name: &str, a: &Args) -> Result<Option<Command>> {
    match name {
        "operandi.acs.rigAdd" => rig_add(e, a),
        "operandi.acs.options" => options(e, a),
        "operandi.acs.context" => context(e, a),
        "operandi.acs.controllerMove" => controller_move(e, a),
        "operandi.acs.controllerTurn" => controller_turn(e, a),
        "operandi.acs.controllerScale" => controller_scale(e, a),
        "operandi.acs.panelSet" => panel_set(e, a),
        "operandi.acs.ikfk" => ikfk(e, a),
        "operandi.acs.guideMove" => guide_move(e, a),
        "operandi.acs.guideMirror" => guide_mirror(e, a),
        "operandi.acs.guideReset" => guide_reset(e, a),
        "operandi.acs.guideFit" => guide_fit(e, a),
        "operandi.acs.build" => build(e, a),
        _ => Err(format!("Unknown character rig command {name}")),
    }
}

/// `biped` is the ACS3 Biped; `simpleBiped` our first
/// milestone's own 15-guide biped.
fn rig_add(e: &mut Editor, a: &Args) -> Result<Option<Command>> {
    let (preset, default_name) = match text(a, "preset").unwrap_or("biped").trim() {
        p if p.eq_ignore_ascii_case("simpleBiped") => ("simpleBiped", "Biped"),
        p => match crate::rigging::acs3_templates::named(p) {
            Some(t) => (t.preset, t.label),
            None => {
                let names = crate::rigging::acs3_templates::names().join(", ");
                return Err(format!("preset is {names} or simpleBiped, not {p}"));
            }
        },
    };
    let height = num(a, "height")?.unwrap_or(1.8);
    let at = vec3(a, "position")?.unwrap_or(DVec3::ZERO);
    let label = text(a, "name").unwrap_or(default_name).to_string();
    if label.trim().is_empty() {
        return Err("name can't be empty".into());
    }
    let mut made = 0;
    e.anim_step(&format!("New {default_name} Rig"), |e| {
        made = cr::add_biped(&mut e.scene, preset, &label, at, height)?;
        e.scene.select_item(Some(made));
        Ok(true)
    })?;
    Ok(None)
}

/// `operandi.acs.options`.
fn options(e: &mut Editor, a: &Args) -> Result<Option<Command>> {
    let root = target_rig(&e.scene, a)?;
    let rig = e.scene.character_rig(root).ok_or(NO_RIG)?;
    let fields = BipedOptions::fields(&rig.preset);
    let mut options = rig.options;
    for &(field, _, _) in fields {
        // "more" / "fewer" step the count (the Rig tab's buttons).
        let now = f64::from(options.get(field).unwrap_or(0));
        let v = match text(a, field).map(str::trim) {
            Some("more") => Some(now + 1.),
            Some("fewer") => Some(now - 1.),
            _ => num(a, field)?,
        };
        if let Some(v) = v {
            if v.fract() != 0. || v < 0. {
                return Err(format!("{field} is a whole number"));
            }
            options.set_in(fields, field, v as u32)?;
        }
    }
    let symmetry = match text(a, "symmetry").map(str::trim) {
        Some("toggle") => Some(!e.scene.character_rig(root).is_some_and(|c| c.symmetry)),
        _ => flag(a, "symmetry")?,
    };
    let size = num(a, "referenceSize")?;
    if size.is_some_and(|s| !(s.is_finite() && s > 0.)) {
        return Err("referenceSize must be above 0".into());
    }
    setup_step(e, root, "Rig Options", |e| {
        let rig = e.scene.character_rig(root).expect("checked").clone();
        let mut changed = options != rig.options;
        let c = e.scene.character_rig_mut(root).expect("checked");
        c.options = options;
        if let Some(s) = symmetry
            && s != c.symmetry
        {
            c.symmetry = s;
            changed = true;
        }
        if let Some(s) = size
            && (s - rig.reference_size).abs() > 1e-12
        {
            // ACS-11: the guides scale about the root.
            c.reference_size = s;
            let k = s / rig.reference_size;
            let base = world_pos(&e.scene, root);
            for p in &rig.guides {
                if e.scene.item(p.item).is_some() {
                    let at = world_pos(&e.scene, p.item);
                    cr::set_world_pos(&mut e.scene, p.item, base + (at - base) * k)?;
                }
            }
            changed = true;
        }
        if options.spine != rig.options.spine {
            cr::sync_serial_guides(&mut e.scene, root)?;
        }
        if symmetry == Some(true) {
            cr::symmetrize(&mut e.scene, root, rig.lead_side())?;
        }
        // ACS-22: changing an option rebuilds that part.
        if options != rig.options && !rig.joints.is_empty() {
            cr::build_skeleton(&mut e.scene, root)?;
        }
        Ok(changed)
    })?;
    Ok(None)
}

/// ACS-02: a UI command; no undo step.
fn context(e: &mut Editor, a: &Args) -> Result<Option<Command>> {
    let root = target_rig(&e.scene, a)?;
    let context = RigContext::parse(text(a, "context").ok_or("Give context")?)?;
    let tool = e.settle_tool();
    if let Some(c) = e.scene.character_rig_mut(root) {
        c.context = context;
    }
    set_setup(e, context.is_setup());
    // A selected item the context hides is let go.
    if let Some(sel) = e.scene.selection.item
        && cr::hidden_by_context(&e.scene, sel)
    {
        e.scene.select_item(None);
    }
    e.resume_tool(tool);
    Ok(None)
}

/// Phase 2 step 2: a controller moved by a world offset (the
/// spline spine's Lower and Upper bend the spine this way).
fn controller_move(e: &mut Editor, a: &Args) -> Result<Option<Command>> {
    let root = target_rig(&e.scene, a)?;
    let ctrl = controller_arg(&e.scene, root, a)?;
    let by = vec3(a, "offset")?.ok_or("Give offset x,y,z (a world move)")?;
    e.anim_step("Move Controller", |e| {
        let parent = posed_parent(&e.scene, ctrl);
        let local = parent.inverse().transform_vector3(by);
        let item = e.scene.item_mut(ctrl).ok_or("No such controller")?;
        item.transform.translation = (item.transform.translation + local).map(crate::rig::clean);
        Ok(by != DVec3::ZERO)
    })?;
    Ok(None)
}

/// Phase 2 step 1: an FK controller turned about a world axis
/// through its own centre (the viewport drag's step, UIC-160).
/// Worlds are the posed ones: a spine Tweak rides on the spline.
fn controller_turn(e: &mut Editor, a: &Args) -> Result<Option<Command>> {
    let root = target_rig(&e.scene, a)?;
    let ctrl = controller_arg(&e.scene, root, a)?;
    let axis = vec3(a, "axis")?.unwrap_or(DVec3::Z);
    if axis.length_squared() < 1e-18 {
        return Err("axis can't be zero".into());
    }
    let angle = num(a, "angle")?.ok_or("Give angle (radians)")?;
    e.anim_step("Turn Controller", |e| {
        let world = crate::rig_commands::evaluated_world(&e.scene, ctrl);
        let (s, q, t) = world.to_scale_rotation_translation();
        let q = glam::DQuat::from_axis_angle(axis.normalize(), angle) * q;
        let parent = posed_parent(&e.scene, ctrl);
        let local = parent.inverse() * glam::DMat4::from_scale_rotation_translation(s, q, t);
        let (_, lq, _) = local.to_scale_rotation_translation();
        let item = e.scene.item_mut(ctrl).ok_or("No such controller")?;
        item.transform.rotation = item
            .transform
            .angles_for(lq.normalize())
            .map(crate::rig::clean);
        Ok(angle != 0.)
    })?;
    Ok(None)
}

/// Step 5: a stretch controller (or any controller) scaled; a
/// stretch controller's scale squashes and stretches its part.
fn controller_scale(e: &mut Editor, a: &Args) -> Result<Option<Command>> {
    let root = target_rig(&e.scene, a)?;
    let ctrl = controller_arg(&e.scene, root, a)?;
    let scale = match a.get("scale") {
        Some(Value::Number(n)) => DVec3::splat(n.as_f64().ok_or("scale is a number or x,y,z")?),
        Some(Value::String(t)) if !t.contains(',') => DVec3::splat(
            t.trim()
                .parse::<f64>()
                .map_err(|_| "scale is a number or x,y,z")?,
        ),
        _ => vec3(a, "scale")?.ok_or("Give scale (a number, or x,y,z)")?,
    };
    if !scale.is_finite() || scale.min_element() <= 0. {
        return Err("scale must be above 0".into());
    }
    e.anim_step("Scale Controller", |e| {
        let item = e.scene.item_mut(ctrl).ok_or("No such controller")?;
        let changed = item.transform.scale != scale;
        item.transform.scale = scale;
        Ok(changed)
    })?;
    Ok(None)
}

/// Step 5: one of a panel controller's channels, by the panel's
/// role (leg.L.panel) or its part (leg.L).
fn panel_set(e: &mut Editor, a: &Args) -> Result<Option<Command>> {
    let root = target_rig(&e.scene, a)?;
    let rig = e.scene.character_rig(root).ok_or(NO_RIG)?.clone();
    let which = text(a, "panel").ok_or("Give panel (leg.L, arm.R, spine, neck, thumb.L ...)")?;
    let panel = panel_arg(&rig, which)?;
    let channel = text(a, "channel").ok_or("Give channel (IKFKBlend, IKStretching ...)")?;
    let value = match a.get("value") {
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::String(t)) if t.trim().eq_ignore_ascii_case("true") => 1.,
        Some(Value::String(t)) if t.trim().eq_ignore_ascii_case("false") => 0.,
        _ => num(a, "value")?.ok_or("Give value")?,
    };
    let names: Vec<String> = e
        .scene
        .animation
        .rig
        .user
        .iter()
        .filter(|u| u.item == panel)
        .map(|u| u.name.clone())
        .collect();
    if !names.iter().any(|n| n == channel) {
        return Err(format!(
            "{which}'s panel has no channel {channel}; it has {}",
            names.join(", ")
        ));
    }
    let mut args = Args::new();
    args.insert("item".into(), panel.into());
    args.insert("name".into(), channel.into());
    args.insert("value".into(), value.into());
    crate::rig_user_set::run(e, "operandi.rig.userChannelSet", &args)
}

/// Phase 2 step 4: a limb's IK/FK switch, matching by default.
fn ikfk(e: &mut Editor, a: &Args) -> Result<Option<Command>> {
    let root = target_rig(&e.scene, a)?;
    let rig = e.scene.character_rig(root).ok_or(NO_RIG)?.clone();
    let limb = match text(a, "limb") {
        Some(t) => crate::acs3_ikfk::parse_limb(t)
            .ok_or_else(|| format!("limb is arm.L, arm.R, leg.L or leg.R, not {t}"))?,
        None => e
            .scene
            .selection
            .item
            .and_then(|i| rig.role_of(i))
            .and_then(crate::acs3_ikfk::limb_of)
            .ok_or("Select a controller of the arm or leg to switch, or give limb")?,
    };
    let now = crate::acs3_ikfk::amount(&e.scene, &rig, limb)
        .ok_or_else(|| format!("The {} has no IK; Build Skeleton makes it", limb.label()))?;
    let ik = match text(a, "to").map(str::trim).unwrap_or("toggle") {
        "ik" | "IK" => true,
        "fk" | "FK" => false,
        "toggle" => now < 0.5,
        other => return Err(format!("to is ik, fk or toggle, not {other}")),
    };
    let matching = flag(a, "match")?.unwrap_or(true);
    let label = if ik { "Switch to IK" } else { "Switch to FK" };
    e.anim_step(label, |e| {
        crate::acs3_ikfk::switch(&mut e.scene, &rig, limb, ik, matching)?;
        Ok(true)
    })?;
    Ok(None)
}

/// `operandi.acs.guideMove`.
fn guide_move(e: &mut Editor, a: &Args) -> Result<Option<Command>> {
    let root = target_rig(&e.scene, a)?;
    let guide = guide_arg(&e.scene, root, a)?;
    let to = vec3(a, "position")?.ok_or("Give position x,y,z")?;
    setup_step(e, root, "Move Guide", |e| {
        cr::set_world_pos(&mut e.scene, guide, to)?;
        if e.scene.character_rig(root).is_some_and(|c| c.symmetry) {
            let side = side_of(
                e.scene
                    .character_rig(root)
                    .and_then(|c| c.role_of(guide))
                    .unwrap_or(""),
            );
            let lead = if side == Side::Right {
                Side::Right
            } else {
                Side::Left
            };
            cr::symmetrize(&mut e.scene, root, lead)?;
        }
        e.scene.select_item(Some(guide));
        Ok(true)
    })?;
    Ok(None)
}

/// `operandi.acs.guideMirror`.
fn guide_mirror(e: &mut Editor, a: &Args) -> Result<Option<Command>> {
    let root = target_rig(&e.scene, a)?;
    let from = match text(a, "from")
        .unwrap_or("left")
        .to_ascii_lowercase()
        .as_str()
    {
        "left" | "l" => Side::Left,
        "right" | "r" => Side::Right,
        other => return Err(format!("from is left or right, not {other}")),
    };
    setup_step(e, root, "Mirror Guides", |e| {
        let before = e.scene.clone();
        cr::symmetrize(&mut e.scene, root, from)?;
        Ok(before.items != e.scene.items)
    })?;
    Ok(None)
}

/// `operandi.acs.guideReset`.
fn guide_reset(e: &mut Editor, a: &Args) -> Result<Option<Command>> {
    let root = target_rig(&e.scene, a)?;
    setup_step(e, root, "Reset Guides", |e| {
        let before = e.scene.clone();
        restore_missing_guides(&mut e.scene, root)?;
        cr::place_template(&mut e.scene, root)?;
        Ok(before != e.scene)
    })?;
    Ok(None)
}

/// `operandi.acs.guideFit`.
fn guide_fit(e: &mut Editor, a: &Args) -> Result<Option<Command>> {
    let root = target_rig(&e.scene, a)?;
    let mesh = match id_arg(a, "mesh")? {
        Some(m) => m,
        None => e
            .scene
            .selected_items()
            .into_iter()
            .find(|&i| e.scene.item(i).is_some_and(|i| i.is_mesh()))
            .ok_or("Select the character's mesh to fit the guides to")?,
    };
    if !e.scene.item(mesh).is_some_and(|i| i.is_mesh()) {
        return Err(format!("{mesh} isn't a mesh item"));
    }
    let embed = flag(a, "embed")?.unwrap_or(true);
    setup_step(e, root, "Fit Guides to Mesh", |e| {
        cr::fit_to_mesh(&mut e.scene, root, mesh, embed)?;
        Ok(true)
    })?;
    Ok(None)
}

/// `operandi.acs.build`.
fn build(e: &mut Editor, a: &Args) -> Result<Option<Command>> {
    let root = target_rig(&e.scene, a)?;
    setup_step(e, root, "Build Skeleton", |e| {
        let before = e.scene.clone();
        cr::build_skeleton(&mut e.scene, root)?;
        Ok(before != e.scene)
    })?;
    Ok(None)
}

/// Guides deleted by hand come back (at the origin; placing follows).
fn restore_missing_guides(scene: &mut Scene, root: u64) -> Result<()> {
    let rig = scene.character_rig(root).ok_or(NO_RIG)?.clone();
    let mut guides = rig.guides.clone();
    let template = rig.template();
    for (role, parent, _) in template.clone() {
        if guides.iter().any(|p| p.role == role) {
            continue;
        }
        let parent_item = parent
            .and_then(|p| guides.iter().find(|g| g.role == p).map(|g| g.item))
            .unwrap_or(rig.guides_group);
        let id = cr::add_locator(
            scene,
            crate::locator::LocatorKind::Guide,
            &rig.guide_name(&role),
            Some(parent_item),
            DVec3::ZERO,
        )?;
        guides.push(crate::character_rig::Part { role, item: id });
    }
    // Parents first, in template order.
    let order: Vec<String> = template.into_iter().map(|g| g.0).collect();
    guides.sort_by_key(|p| order.iter().position(|r| *r == p.role));
    scene.character_rig_mut(root).expect("checked").guides = guides;
    crate::rigging::acs3_car::guide_channels(scene, root);
    Ok(())
}

fn rig_json(scene: &Scene, c: &CharacterRig) -> Value {
    // Where the rig puts each item now (`posed`): controllers drive the
    // joints, and the spline spine moves its Tweaks.
    let posed = crate::rig_eval::evaluate(scene);
    let part = |p: &crate::character_rig::Part| {
        let item = scene.item(p.item);
        let at = posed
            .world
            .get(&p.item)
            .map_or_else(|| world_pos(scene, p.item), |m| m.w_axis.truncate());
        json!({
            "role": p.role,
            "id": p.item,
            "name": item.map(|i| i.name.clone()),
            "side": side_of(&p.role).token(),
            "parent": item.and_then(|i| i.parent),
            "position": world_pos(scene, p.item).to_array().map(crate::rig::clean),
            "posed": at.to_array().map(crate::rig::clean),
        })
    };
    let mut options = Map::new();
    for (field, _, _) in BipedOptions::fields(&c.preset) {
        options.insert((*field).into(), json!(c.options.get(field)));
    }
    let modules: Vec<Value> = c
        .modules()
        .into_iter()
        .map(|(kind, side, opts)| {
            json!({
                "module": kind,
                "side": side.token(),
                "options": opts,
                "guides": c.guides.iter()
                    .filter(|p| p.role.starts_with(&format!("{kind}.{}.", side.token())))
                    .map(|p| p.item).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "root": c.root,
        "name": scene.item(c.root).map(|i| i.name.clone()),
        "preset": c.preset,
        "namingScheme": if c.alternate_names.is_some() { "alternate" } else { "standard" },
        "colorScheme": c.colour_scheme,
        "itemColors": c.item_colours,
        "context": c.context.name(),
        "symmetry": c.symmetry,
        "referenceSize": c.reference_size,
        "options": options,
        "modules": modules,
        "guidesGroup": c.guides_group,
        "skeletonGroup": c.skeleton_group,
        "guides": c.guides.iter().map(part).collect::<Vec<_>>(),
        "joints": c.joints.iter().map(part).collect::<Vec<_>>(),
        "controllers": c.controllers.iter().map(part).collect::<Vec<_>>(),
        "spineRig": c.spine_rig.iter().map(part).collect::<Vec<_>>(),
        "panels": c.controllers.iter()
            .filter(|p| crate::rigging::acs3_panels::is_role(&p.role))
            .map(|p| {
                let mut channels = Map::new();
                for u in scene.animation.rig.user.iter().filter(|u| u.item == p.item) {
                    channels.insert(u.name.clone(), json!(u.get(&u.name)));
                }
                json!({"role": p.role, "id": p.item, "channels": channels})
            })
            .collect::<Vec<_>>(),
        "stretchScale": c.controllers.iter()
            .filter(|p| crate::rigging::acs3_stretch::is_role(&p.role))
            .map(|p| {
                let s = scene.item(p.item).map_or(DVec3::ONE, |i| i.transform.scale);
                (p.role.clone(), json!(s.to_array()))
            })
            .collect::<Map<String, Value>>(),
        "spaces": crate::rigging::acs3_spaces::query(scene, c),
        "boundMeshes": cr::bound_meshes(scene, c),
        "bindMeshes": crate::rigging::acs3_bind::meshes_json(scene, c),
        "attach": crate::rigging::acs3_attach::json(scene, c),
        "retarget": crate::rigging::acs3_retarget::query(scene, c),
    })
}

/// The controller `controller` names (an item id, or the role of the
/// joint it drives, or `spine.C.lower` / `spine.C.upper`).
pub(crate) fn controller_arg(scene: &Scene, root: u64, a: &Args) -> Result<u64> {
    let rig = scene.character_rig(root).ok_or(NO_RIG)?;
    let ctrl = match a.get("controller") {
        Some(Value::Number(n)) => n.as_u64().ok_or("controller is an item id or a role")?,
        Some(Value::String(t)) => match t.trim().parse::<u64>() {
            Ok(id) => id,
            Err(_) => rig
                .controller(t.trim())
                .ok_or_else(|| format!("No controller for {}", t.trim()))?,
        },
        _ => return Err("Give controller (an id or a joint role)".into()),
    };
    if !rig.controllers.iter().any(|p| p.item == ctrl) {
        return Err(format!("{ctrl} isn't one of the rig's controllers"));
    }
    Ok(ctrl)
}

/// The panel `which` names: its role (`leg.L.panel`), its part (`leg.L`,
/// `spine`, `neck`, `thumb.R`) or its item id.
fn panel_arg(rig: &CharacterRig, which: &str) -> Result<u64> {
    let which = which.trim();
    let id = match which.parse::<u64>() {
        Ok(id) => Some(id),
        Err(_) => {
            let base = which.strip_suffix(".panel").unwrap_or(which);
            let base = if base.contains('.') {
                base.to_string()
            } else {
                format!("{base}.C")
            };
            rig.controller(&format!("{base}.panel"))
        }
    };
    id.filter(|id| {
        rig.controllers
            .iter()
            .any(|p| p.item == *id && crate::rigging::acs3_panels::is_role(&p.role))
    })
    .ok_or_else(|| format!("No panel {which}; Build Skeleton makes the panels"))
}

/// The posed space `id`'s own transform lives in: its parent's posed
/// world, or its Space Switcher's space when Dynamic (step 6).
fn posed_parent(scene: &Scene, id: u64) -> glam::DMat4 {
    crate::rigging::acs3_spaces::parent_space(scene, id)
}

/// `operandi.acs.query`: the scene's rigs (or `rig`'s) as JSON.
pub fn answer(e: &Editor, name: &str, a: &Args) -> Option<Result<String>> {
    if name != "operandi.acs.query" {
        return None;
    }
    Some((|| {
        let rigs: Vec<Value> = match id_arg(a, "rig")? {
            Some(r) => vec![rig_json(
                &e.scene,
                e.scene
                    .character_rig(r)
                    .ok_or_else(|| format!("{r} isn't a character rig's root"))?,
            )],
            None => e
                .scene
                .character_rigs()
                .iter()
                .map(|c| rig_json(&e.scene, c))
                .collect(),
        };
        Ok(json!({ "rigs": rigs }).to_string())
    })())
}
