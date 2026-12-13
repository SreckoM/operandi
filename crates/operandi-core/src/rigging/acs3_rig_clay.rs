//! Rig Clay, after Auto Character System 3 by Lukasz Pazera (6805cdf6),
//! MIT (LICENSES/MIT-AutoCharacterSystem.txt). Regions belong to the rig;
//! mesh records associate them with polygons through renumbering and pose.
use crate::character_rig::{CharacterRig, RigContext, Side};
use crate::character_rig_commands::{NO_RIG, flag, id_arg, ids, target_rig, text};
use crate::geometry::mesh_attributes::{CLAY_POLYGON_ID, MeshAttributes, TypedMap};
use crate::rigging::{acs3_attach, acs3_modules::ModuleInstance};
use crate::{Command, Editor, Mesh, Mode, Result, Scene, Symmetry};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

type Args = Map<String, Value>;
type Assignments = BTreeMap<u32, Target>;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Target {
    Module(String),
    Controller(String),
}

/// One owner per (mesh item, durable polygon id). Mesh-local ids are
/// distinct from face indices and never refer to another mesh's polygons.
pub type Regions = crate::Shared<BTreeMap<u64, BTreeMap<u64, Target>>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Default,
    Weights,
    Attachments,
    SelectionSets,
}

impl Source {
    fn parse(a: &Args) -> Result<Self> {
        Ok(
            match text(a, "source")
                .unwrap_or("default")
                .to_ascii_lowercase()
                .as_str()
            {
                "default" => Self::Default,
                "weights" => Self::Weights,
                "attachments" => Self::Attachments,
                "selectionsets" => Self::SelectionSets,
                _ => {
                    return Err(
                        "Rig Clay source must be Default, Weights, Attachments or Selection Sets"
                            .into(),
                    );
                }
            },
        )
    }
}

fn symmetry(a: &Args) -> Result<Symmetry> {
    Ok(
        match text(a, "symmetry")
            .unwrap_or("none")
            .to_ascii_lowercase()
            .as_str()
        {
            "none" => Symmetry::OFF,
            "axis" => Symmetry::x(),
            "topological" => Symmetry {
                topology: true,
                ..Symmetry::x()
            },
            _ => return Err("Rig Clay symmetry must be None, Axis or Topological".into()),
        },
    )
}

pub(crate) fn run(e: &mut Editor, name: &str, a: &Args) -> Result<Option<Command>> {
    if name == "operandi.acs.clayMode" {
        let enabled = flag(a, "enabled")?.unwrap_or(!e.session.rig_clay);
        if enabled && !e.scene.character_rigs().iter().any(animate) {
            return Err("Switch an Auto Rig to Animate Context to use Rig Clay".into());
        }
        e.session.rig_clay = enabled;
        return Ok(None);
    }
    e.require_idle()?;
    if e.i2_active() || e.session.has_active_task() {
        return Err("Drop or Cancel the active tool first".into());
    }
    let rig = if id_arg(a, "rig")?.is_some() {
        e.scene.character_rig(target_rig(&e.scene, a)?)
    } else {
        selected_rig(&e.scene)
    }
    .ok_or(NO_RIG)?;
    let root = rig.root;
    if !rig.is_acs3() || rig.controllers.is_empty() {
        return Err("Build an Auto Rig with controllers first".into());
    }
    let sym = symmetry(a)?;
    match name {
        "operandi.acs.clayAutoSetup" => {
            let source = Source::parse(a)?;
            let plan = auto_setup(&e.scene, rig, a, source, sym)?;
            e.anim_step("Auto Setup Rig Clay", |e| {
                write(&mut e.scene, root, plan, true)
            })?;
        }
        "operandi.acs.clayAssign" => {
            let target = target_arg(&e.scene, rig, a)?;
            let plan = assign_plan(&e.scene, rig, a, target, sym)?;
            e.anim_step("Assign Polygon Region", |e| {
                write(&mut e.scene, root, plan, false)
            })?;
        }
        "operandi.acs.clayClear" => {
            let target = target_arg(&e.scene, rig, a)?;
            let mesh = id_arg(a, "mesh")?;
            if mesh.is_some_and(|id| !is_rig_mesh(rig, id)) {
                return Err("Choose one of this rig's meshes".into());
            }
            let twin = sym
                .axis
                .and_then(|_| mirror_target(rig, &target, &rig.module_instances()));
            e.anim_step("Clear Polygon Region", |e| {
                clear(&mut e.scene, root, mesh, &target, twin.as_ref())
            })?;
        }
        _ => return Err("Unknown Rig Clay command".into()),
    }
    Ok(None)
}

/// Whether the rig currently participates in viewport Rig Clay.
pub fn animate(rig: &CharacterRig) -> bool {
    rig.is_acs3() && rig.context == RigContext::Animate && !rig.controllers.is_empty()
}

fn module_of(role: &str) -> Option<&str> {
    role.rsplit_once('.').map(|(module, _)| module)
}

fn main_controller(scene: &Scene, rig: &CharacterRig, module: &str) -> Option<u64> {
    rig.controllers
        .iter()
        .filter(|part| module_of(&part.role) == Some(module))
        .find(|part| scene.drawn_in_viewport(part.item, true))
        .map(|part| part.item)
}

fn resolve(scene: &Scene, rig: &CharacterRig, target: &Target) -> Option<u64> {
    match target {
        Target::Module(module) => main_controller(scene, rig, module),
        Target::Controller(role) => rig.controller(role),
    }
}

/// Modules with at least one built controller, in rig module order.
pub fn module_choices(rig: &CharacterRig) -> Vec<String> {
    rig.module_instances()
        .iter()
        .map(ModuleInstance::id)
        .filter(|id| {
            rig.controllers
                .iter()
                .any(|p| module_of(&p.role) == Some(id))
        })
        .collect()
}

fn target_arg(scene: &Scene, rig: &CharacterRig, a: &Args) -> Result<Target> {
    match (text(a, "module"), text(a, "controller")) {
        (Some(_), Some(_)) => Err("Choose a module or a controller for the region".into()),
        (Some(module), None) if module_choices(rig).iter().any(|id| id == module) => {
            Ok(Target::Module(module.into()))
        }
        (None, Some(role)) if rig.controller(role).is_some() => Ok(Target::Controller(role.into())),
        (None, None) => scene
            .picked_items()
            .iter()
            .rev()
            .find_map(|&id| rig.controllers.iter().find(|p| p.item == id))
            .map(|p| Target::Controller(p.role.clone()))
            .ok_or_else(|| "Choose a module or controller for the region".into()),
        _ => Err("That module or controller is unavailable on this rig".into()),
    }
}

fn is_rig_mesh(rig: &CharacterRig, mesh: u64) -> bool {
    rig.bind_meshes.contains(&mesh) || rig.attachments.iter().any(|a| a.item == mesh)
}

/// Prefer the rig of a selected part or rig mesh, otherwise the newest rig.
pub fn selected_rig(scene: &Scene) -> Option<&CharacterRig> {
    let rigs = scene.character_rigs();
    scene
        .selected_items()
        .into_iter()
        .find_map(|id| {
            scene
                .character_rig_of(id)
                .or_else(|| rigs.iter().rev().find(|r| is_rig_mesh(r, id)))
        })
        .or_else(|| rigs.last())
}

fn setup_meshes(scene: &Scene, rig: &CharacterRig, a: &Args) -> Result<Vec<u64>> {
    let explicit = id_arg(a, "mesh")?;
    if explicit.is_some_and(|id| !is_rig_mesh(rig, id) || scene.item(id).is_none()) {
        return Err("Choose one of this rig's meshes".into());
    }
    let selected = scene.selected_items();
    let selected_mesh = selected
        .iter()
        .any(|&id| scene.item(id).is_some_and(|i| i.is_mesh()));
    let meshes: BTreeSet<u64> = rig
        .bind_meshes
        .iter()
        .copied()
        .chain(rig.attachments.iter().map(|a| a.item))
        .filter(|&id| match explicit {
            Some(mesh) => id == mesh,
            None if selected_mesh => selected.contains(&id),
            None => !acs3_attach::hidden_by_resolution(rig, id),
        })
        .filter(|&id| scene.item(id).is_some())
        .collect();
    if meshes.is_empty() {
        return Err("Select a mesh assigned or attached to this rig".into());
    }
    Ok(meshes.into_iter().collect())
}

fn auto_setup(
    scene: &Scene,
    rig: &CharacterRig,
    a: &Args,
    source: Source,
    sym: Symmetry,
) -> Result<BTreeMap<u64, Assignments>> {
    let modules = rig.module_instances();
    let known: BTreeSet<_> = module_choices(rig).into_iter().collect();
    let joint_modules: BTreeMap<_, _> = rig
        .joints
        .iter()
        .filter_map(|p| Some((p.item, module_of(&p.role)?)))
        .collect();
    let mut plan = BTreeMap::new();
    for id in setup_meshes(scene, rig, a)? {
        let item = scene.item(id).ok_or("Missing Rig Clay mesh")?;
        let attached = rig.attachments.iter().find(|a| a.item == id);
        let mut faces = match (source, attached) {
            (Source::SelectionSets, _) => from_sets(rig, &item.mesh, &known)?,
            (Source::Default | Source::Attachments, Some(a)) => {
                let module = joint_modules.get(&a.joint).filter(|m| known.contains(**m));
                (0..item.mesh.faces.len() as u32)
                    .filter_map(|f| Some((f, Target::Module(module?.to_string()))))
                    .collect()
            }
            (Source::Default | Source::Weights, _) => {
                from_weights(scene, id, &item.mesh, &joint_modules, &known)
            }
            _ => Assignments::new(),
        };
        faces.retain(|&f, _| surface_face(&item.mesh, f));
        add_mirrors(rig, &modules, &item.mesh, sym, &mut faces);
        if !faces.is_empty() {
            plan.insert(id, faces);
        }
    }
    if plan.is_empty() {
        return Err("No polygons matched the chosen Rig Clay source".into());
    }
    Ok(plan)
}

fn surface_face(mesh: &Mesh, face: u32) -> bool {
    let f = face as usize;
    mesh.faces
        .get(f)
        .is_some_and(|p| p.vertices.len() >= 3 && !mesh.is_polyline(f))
}

fn from_sets(rig: &CharacterRig, mesh: &Mesh, modules: &BTreeSet<String>) -> Result<Assignments> {
    let choices = modules
        .iter()
        .map(|m| (m, Target::Module(m.clone())))
        .chain(
            rig.controllers
                .iter()
                .map(|p| (&p.role, Target::Controller(p.role.clone()))),
        );
    let mut faces = Assignments::new();
    for (name, target) in choices {
        if let Some(set) = mesh.attributes.polygon_sets.get(name) {
            for &face in set {
                if faces.insert(face, target.clone()).is_some() {
                    return Err(format!(
                        "Polygon {face} belongs to overlapping Rig Clay selection sets"
                    ));
                }
            }
        }
    }
    Ok(faces)
}

fn from_weights(
    scene: &Scene,
    id: u64,
    mesh: &Mesh,
    joint_modules: &BTreeMap<u64, &str>,
    known: &BTreeSet<String>,
) -> Assignments {
    let Ok((_, skin)) = crate::skin_commands::skin_op(scene, id) else {
        return Assignments::new();
    };
    let influences: Vec<_> = skin
        .joints
        .iter()
        .zip(&skin.maps)
        .zip(&skin.enabled)
        .filter_map(|((&joint, map), &enabled)| {
            enabled.then_some(())?;
            Some((
                joint,
                *joint_modules.get(&joint)?,
                mesh.attributes.point_weights.get(map)?,
            ))
        })
        .collect();
    mesh.faces
        .iter()
        .enumerate()
        .filter_map(|(f, face)| {
            let (_, module, _) = influences
                .iter()
                .map(|(joint, module, weights)| {
                    let weight: f64 = face.vertices.iter().filter_map(|v| weights.get(v)).sum();
                    (joint, module, weight)
                })
                .filter(|(_, _, weight)| *weight > 0.)
                .max_by(|a, b| a.2.total_cmp(&b.2).then_with(|| b.0.cmp(a.0)))?;
            known
                .contains(*module)
                .then(|| (f as u32, Target::Module(module.to_string())))
        })
        .collect()
}

fn assign_plan(
    scene: &Scene,
    rig: &CharacterRig,
    a: &Args,
    target: Target,
    sym: Symmetry,
) -> Result<BTreeMap<u64, Assignments>> {
    let mesh = id_arg(a, "mesh")?;
    let explicit = ids(a, "polygons")?;
    let targets: Vec<_> = if let Some(polys) = explicit {
        let id = mesh.or(scene.selection.item).ok_or("Choose a rig mesh")?;
        let polys = polys
            .into_iter()
            .map(|f| u32::try_from(f).map_err(|_| "Invalid polygon index"))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        vec![(id, polys)]
    } else {
        if scene.selection.mode != Mode::Polygon || scene.selection.tag.is_some() {
            return Err("Select polygons before assigning a region".into());
        }
        mesh.map_or_else(|| scene.selected_items(), |id| vec![id])
            .into_iter()
            .filter_map(|id| {
                let faces = scene.selection.faces_of(id);
                (!faces.is_empty()).then(|| (id, faces.to_vec()))
            })
            .collect()
    };
    if targets.iter().all(|(_, faces)| faces.is_empty()) {
        return Err("Select polygons before assigning a region".into());
    }
    let modules = rig.module_instances();
    targets
        .into_iter()
        .map(|(id, selected)| {
            let item = scene
                .item(id)
                .filter(|_| is_rig_mesh(rig, id))
                .ok_or("Assign polygons on a mesh assigned or attached to this rig")?;
            if selected.iter().any(|&face| !surface_face(&item.mesh, face)) {
                return Err("Rig Clay needs existing surface polygons".into());
            }
            let mut faces = selected.into_iter().map(|f| (f, target.clone())).collect();
            add_mirrors(rig, &modules, &item.mesh, sym, &mut faces);
            Ok((id, faces))
        })
        .collect()
}

fn mirror_target(
    rig: &CharacterRig,
    target: &Target,
    modules: &[ModuleInstance],
) -> Option<Target> {
    let (module, piece) = match target {
        Target::Module(id) => (id.as_str(), None),
        Target::Controller(role) => {
            let (module, piece) = role.rsplit_once('.')?;
            (module, Some(piece))
        }
    };
    let module = modules.iter().find(|m| m.id() == module)?;
    if module.side == Side::Centre {
        return Some(target.clone());
    }
    let twin = module.twin.as_ref()?;
    match piece {
        None if rig
            .controllers
            .iter()
            .any(|p| module_of(&p.role) == Some(twin)) =>
        {
            Some(Target::Module(twin.clone()))
        }
        Some(piece) => {
            let role = format!("{twin}.{piece}");
            rig.controller(&role).map(|_| Target::Controller(role))
        }
        None => None,
    }
}

fn face_key(points: impl IntoIterator<Item = u32>) -> Vec<u32> {
    let mut key: Vec<_> = points.into_iter().collect();
    key.sort_unstable();
    key
}

fn add_mirrors(
    rig: &CharacterRig,
    modules: &[ModuleInstance],
    mesh: &Mesh,
    sym: Symmetry,
    faces: &mut Assignments,
) {
    if sym.axis.is_none() || faces.is_empty() {
        return;
    }
    let originals: Vec<_> = (0..mesh.vertices.len() as u32).collect();
    let points = crate::symmetry::partners_of(mesh, sym, &originals);
    let mut by_key = BTreeMap::new();
    for (f, polygon) in mesh
        .faces
        .iter()
        .enumerate()
        .filter(|(f, _)| surface_face(mesh, *f as u32))
    {
        let key = face_key(polygon.vertices.iter().copied());
        // Two coincident polygons have no unambiguous counterpart.
        by_key
            .entry(key)
            .and_modify(|f| *f = None)
            .or_insert(Some(f as u32));
    }
    let mirrored: Vec<_> = faces
        .iter()
        .filter_map(|(&f, target)| {
            let vertices = mesh.faces[f as usize]
                .vertices
                .iter()
                .map(|&p| points.get(p as usize).copied().flatten())
                .collect::<Option<Vec<_>>>()?;
            let counterpart = by_key.get(&face_key(vertices)).copied().flatten()?;
            let target = mirror_target(rig, target, modules)?;
            Some((counterpart, target))
        })
        .collect();
    for (face, target) in mirrored {
        faces.entry(face).or_insert(target);
    }
}

/// Whether a mesh carries durable Rig Clay polygon identities.
pub(crate) fn has_polygon_ids(attributes: &MeshAttributes) -> bool {
    attributes.typed_maps.contains_key(CLAY_POLYGON_ID)
}

/// Each corner carries both exactly representable halves of the id, its
/// ordinal and the source polygon size. A cycle of all the original
/// corners survives rotation or Flip. Split and welded polygons with
/// partial or mixed records have no id.
pub fn polygon_id(mesh: &Mesh, face: u32) -> Option<u64> {
    let map = mesh.attributes.typed_maps.get(CLAY_POLYGON_ID)?;
    let row = map.corners.get(face as usize)?;
    let len = row.len();
    if len != mesh.faces.get(face as usize)?.vertices.len() {
        return None;
    }
    let [high, low, first, size] = row.first()?.as_deref()? else {
        return None;
    };
    let start = exact_u32(*first)? as usize;
    if start >= len || *size != len as f64 {
        return None;
    }
    let mut forward = true;
    let mut reverse = true;
    for (i, corner) in row.iter().enumerate() {
        let [hi, lo, ordinal, count] = corner.as_deref()? else {
            return None;
        };
        if (hi, lo, count) != (high, low, size) {
            return None;
        }
        forward &= *ordinal == ((start + i) % len) as f64;
        reverse &= *ordinal == ((start + len - i) % len) as f64;
    }
    if !forward && !reverse {
        return None;
    }
    Some((u64::from(exact_u32(*high)?) << 32) | u64::from(exact_u32(*low)?))
}

fn exact_u32(value: f64) -> Option<u32> {
    let integer = value as u32;
    (f64::from(integer) == value).then_some(integer)
}

fn set_polygon_id(mesh: &mut Mesh, face: u32, id: u64) -> Result<()> {
    let rows = &mut mesh
        .attributes
        .typed_maps
        .entry(CLAY_POLYGON_ID.to_owned())
        .or_insert_with(|| TypedMap {
            kind: CLAY_POLYGON_ID.into(),
            dimension: 4,
            zero_default: false,
            points: BTreeMap::new(),
            corners: Vec::new(),
        })
        .corners;
    if rows.is_empty() {
        *rows = mesh
            .faces
            .iter()
            .map(|f| vec![None; f.vertices.len()])
            .collect();
    }
    let row = rows
        .get_mut(face as usize)
        .ok_or("Rig Clay polygon layout changed")?;
    let high = f64::from((id >> 32) as u32);
    let low = f64::from(id as u32);
    let len = row.len() as f64;
    for (i, corner) in row.iter_mut().enumerate() {
        *corner = Some(vec![high, low, i as f64, len]);
    }
    Ok(())
}

fn write(
    scene: &mut Scene,
    root: u64,
    plan: BTreeMap<u64, Assignments>,
    replace: bool,
) -> Result<bool> {
    let original = scene
        .character_rig(root)
        .ok_or(NO_RIG)?
        .clay_regions
        .clone();
    let mut regions = original.clone().unwrap_or_default();
    for (id, faces) in plan {
        let mut next = scene
            .character_rigs()
            .iter()
            .filter_map(|rig| {
                rig.clay_regions
                    .as_ref()?
                    .get(&id)?
                    .last_key_value()
                    .map(|(&last, _)| last)
            })
            .max()
            .unwrap_or(0);
        let mesh = &mut scene.item_mut(id).ok_or("Missing Rig Clay mesh")?.mesh;
        if has_polygon_ids(&mesh.attributes) {
            let top = (0..mesh.faces.len() as u32)
                .filter_map(|face| polygon_id(mesh, face))
                .max();
            next = next.max(top.unwrap_or(0));
        }
        let entries = regions.entry(id).or_default();
        if replace {
            entries.clear();
        }
        for (face, target) in faces {
            let key = if let Some(key) = polygon_id(mesh, face) {
                key
            } else {
                next = next
                    .checked_add(1)
                    .ok_or("Rig Clay polygon identities exhausted")?;
                set_polygon_id(mesh, face, next)?;
                next
            };
            entries.insert(key, target);
        }
    }
    let changed = Some(&regions) != original.as_ref();
    scene.character_rig_mut(root).ok_or(NO_RIG)?.clay_regions = Some(regions);
    Ok(changed)
}

fn clear(
    scene: &mut Scene,
    root: u64,
    mesh: Option<u64>,
    target: &Target,
    twin: Option<&Target>,
) -> Result<bool> {
    let rig = scene.character_rig_mut(root).ok_or(NO_RIG)?;
    let Some(regions) = &mut rig.clay_regions else {
        return Ok(false);
    };
    let mut changed = false;
    let mut emptied = Vec::new();
    regions.retain(|&id, entries| {
        if mesh.is_none_or(|m| m == id) {
            let before = entries.len();
            entries.retain(|_, t| t != target && Some(&*t) != twin);
            changed |= entries.len() != before;
        }
        if entries.is_empty() {
            emptied.push(id);
        }
        !entries.is_empty()
    });
    if regions.is_empty() {
        rig.clay_regions = None;
    }
    for id in emptied {
        let still_used = scene.character_rigs().iter().any(|rig| {
            rig.clay_regions
                .as_ref()
                .is_some_and(|r| r.contains_key(&id))
        });
        if !still_used && let Some(item) = scene.item_mut(id) {
            item.mesh.attributes.typed_maps.remove(CLAY_POLYGON_ID);
        }
    }
    Ok(changed)
}

/// A resolved hit can mark the rest of the same region without changing selection.
pub struct Hit<'a> {
    pub controller: u64,
    pub target: &'a Target,
    regions: &'a Regions,
    rig: &'a CharacterRig,
}

impl Hit<'_> {
    /// Meshes with assignments for this rig, including the hovered mesh.
    pub fn meshes(&self) -> impl Iterator<Item = u64> {
        self.regions
            .keys()
            .copied()
            .filter(|&id| is_rig_mesh(self.rig, id))
    }

    /// Source face indices of this region on a given rig mesh.
    pub fn faces(&self, id: u64, mesh: &Mesh) -> impl Iterator<Item = u32> {
        (0..mesh.faces.len() as u32).filter(move |&face| {
            let Some(entries) = self.regions.get(&id) else {
                return false;
            };
            polygon_id(mesh, face).and_then(|id| entries.get(&id)) == Some(self.target)
        })
    }
}

/// Resolve a drawn polygon on a participating rig. The drawn mesh's
/// durable record must agree with its own topology (skin keeps the ids).
pub fn hit<'a>(scene: &'a Scene, mesh: u64, drawn: &Mesh, face: u32) -> Option<Hit<'a>> {
    let key = polygon_id(drawn, face)?;
    // When several rigs share a mesh, the selected rig wins, then the newest.
    let preferred = selected_rig(scene).map(|rig| rig.root);
    let rigs = scene.character_rigs();
    rigs.iter()
        .filter(|r| Some(r.root) == preferred)
        .chain(rigs.iter().rev().filter(|r| Some(r.root) != preferred))
        .filter(|r| animate(r) && is_rig_mesh(r, mesh))
        .find_map(|rig| {
            let regions = rig.clay_regions.as_ref()?;
            let target = regions.get(&mesh)?.get(&key)?;
            Some(Hit {
                controller: resolve(scene, rig, target)?,
                target,
                regions,
                rig,
            })
        })
}
