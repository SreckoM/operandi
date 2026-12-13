//! Auto Rig module commands (ACS3 parity lane 2f): add, delete, mirror,
//! duplicate, rename and set the properties of a rig's modules
//! (acs3_modules.rs), each one undo step made in Setup that the MCP
//! bridge reaches (ACS-00). They edit the rig's own module list and its
//! guides; Build Skeleton then makes, moves or removes the joints and
//! controllers to match.
//!
//! Adapted from Auto Character System 3 by Lukasz Pazera
//! (github.com/lukpazera/AutoCharacterSystem at 6805cdf6), Copyright (c)
//! 2024 Lukasz Pazera, MIT licence: LICENSES/MIT-AutoCharacterSystem.txt
//! (also in NOTICE). ACS3 names and what comes from them
//! (`Scripts/servers/rs_cmd_module_*.py`):
//!
//! - `rs.module.delete`: the module goes with its submodules, and a
//!   lead-side module takes its driven mirror twin along (ACS3's right
//!   side drives the left, `getSymmetryLinkedModules(driven=True)`).
//!   Modules plugged into it are disconnected, not deleted.
//! - `rs.module.duplicate`: a copy, submodules included, named after the
//!   original with the count of same-named modules plus one (`arm2`),
//!   its guides moved by an offset (default -0.1, 0, 0.1 m).
//! - `rs.module.mirror`: a left or right module gets a twin on the other
//!   side with its guides mirrored across the rig's X = 0 plane; centre
//!   modules can't be mirrored. `symmetry` links the two as twins.
//! - `rs.module.name` and `rs.module.side`: renaming and changing side
//!   re-name its parts' roles (`arm.L.forearm`), its submodules' too for
//!   a side change.
//!
//! Operandi's own (PROVISIONAL, MOD-Q01): `operandi.acs.moduleAdd`
//! makes the simple kinds (Joint, Adv Joint, Aim At Joint, FK Chain) with
//! guides above their socket, as ACS3 adds a module from its library;
//! the bigger kinds (Spine, Arm, Leg) come from duplicating or mirroring
//! one the rig has. Reset Guides only knows the preset's guides.
use crate::character_rig::{CharacterRig, Part, Side, add_locator, world_pos};
use crate::character_rig_commands::{NO_RIG, flag, num, setup_step, target_rig, text};
use crate::item_delete::ChildrenOnDelete;
use crate::locator::LocatorKind;
use crate::rigging::acs3_modules::{
    ADV_JOINT, AIM_AT_JOINT, ARM, BIPED_LEG, FK_CHAIN, JOINT, ModuleInstance, Plug, SPINE,
};
use crate::{Command, Editor, Result, Scene};
use glam::DVec3;
use serde_json::{Map, Value};

type Args = Map<String, Value>;

/// ACS3 `rs.module.duplicate`'s default offset (metres).
pub const DUPLICATE_OFFSET: DVec3 = DVec3::new(-0.1, 0., 0.1);
/// A new module's guides sit this far above its socket, and its tip this
/// far again, as fractions of the rig's reference size.
const ADD_LIFT: f64 = 0.05;
/// Largest segment count a module's `count` takes (the neck's and the
/// spine's options top out lower).
pub const MAX_SEGMENTS: u32 = 16;

/// The kinds `moduleAdd` makes from nothing.
pub const ADDABLE: [&str; 4] = [JOINT, ADV_JOINT, AIM_AT_JOINT, FK_CHAIN];

/// The handler for `operandi.acs.module*`.
pub fn run(e: &mut Editor, name: &str, a: &Args) -> Result<Option<Command>> {
    let root = target_rig(&e.scene, a)?;
    let rig = e.scene.character_rig(root).ok_or(NO_RIG)?.clone();
    if !rig.is_acs3() {
        return Err("Module commands work on ACS3 rigs".into());
    }
    match name {
        "operandi.acs.moduleAdd" => {
            let spec = add_spec(&rig, a)?;
            let at = at_arg(a)?;
            setup_step(e, root, "Add Module", |e| {
                add(&mut e.scene, root, spec, at)?;
                Ok(true)
            })?;
        }
        "operandi.acs.moduleDelete" => {
            let id = module_arg(&rig, a)?;
            setup_step(e, root, "Delete Module", |e| {
                delete(&mut e.scene, root, &id)?;
                Ok(true)
            })?;
        }
        "operandi.acs.moduleDuplicate" => {
            let id = module_arg(&rig, a)?;
            let off = DVec3::new(
                num(a, "offX")?.unwrap_or(DUPLICATE_OFFSET.x),
                num(a, "offY")?.unwrap_or(DUPLICATE_OFFSET.y),
                num(a, "offZ")?.unwrap_or(DUPLICATE_OFFSET.z),
            );
            setup_step(e, root, "Duplicate Module", |e| {
                duplicate(&mut e.scene, root, &id, off)?;
                Ok(true)
            })?;
        }
        "operandi.acs.moduleMirror" => {
            let id = module_arg(&rig, a)?;
            let link = flag(a, "symmetry")?.unwrap_or(false);
            setup_step(e, root, "Mirror Module", |e| {
                mirror(&mut e.scene, root, &id, link)?;
                Ok(true)
            })?;
        }
        "operandi.acs.moduleRename" => {
            let id = module_arg(&rig, a)?;
            let new = text(a, "name").ok_or("Give name")?.trim().to_string();
            setup_step(e, root, "Rename Module", |e| {
                rename(&mut e.scene, root, &id, &new)?;
                Ok(true)
            })?;
        }
        "operandi.acs.moduleSet" => {
            let id = module_arg(&rig, a)?;
            setup_step(e, root, "Module Properties", |e| {
                set_properties(&mut e.scene, root, &id, a)?;
                Ok(true)
            })?;
        }
        _ => return Err(format!("Unknown module command {name}")),
    }
    Ok(None)
}

/// The module the `module` argument names (`arm.L`).
fn module_arg(rig: &CharacterRig, a: &Args) -> Result<String> {
    let id = text(a, "module")
        .ok_or("Give module (its id, arm.L)")?
        .trim();
    find(&rig.module_instances(), id)?;
    Ok(id.to_string())
}

fn find<'a>(list: &'a [ModuleInstance], id: &str) -> Result<&'a ModuleInstance> {
    list.iter()
        .find(|m| m.id() == id)
        .ok_or_else(|| format!("The rig has no module {id}"))
}

fn at_arg(a: &Args) -> Result<Option<DVec3>> {
    let Some(v) = text(a, "at") else {
        return Ok(None);
    };
    let p: Vec<f64> = v
        .split(',')
        .map(|s| {
            s.trim()
                .parse::<f64>()
                .map_err(|_| "at is x,y,z".to_string())
        })
        .collect::<Result<_>>()?;
    match p.as_slice() {
        [x, y, z] if p.iter().all(|v| v.is_finite()) => Ok(Some(DVec3::new(*x, *y, *z))),
        _ => Err("at is x,y,z".into()),
    }
}

/// Parses a side word.
pub fn parse_side(word: &str) -> Result<Side> {
    match word.trim().to_ascii_lowercase().as_str() {
        "c" | "center" | "centre" => Ok(Side::Centre),
        "l" | "left" => Ok(Side::Left),
        "r" | "right" => Ok(Side::Right),
        other => Err(format!("side is center, left or right, not {other}")),
    }
}

/// A module name: letters and digits, starting with a letter (it is the
/// first part of its pieces' roles, so no dots).
fn check_name(name: &str) -> Result<()> {
    let mut c = name.chars();
    if !c.next().is_some_and(|f| f.is_ascii_alphabetic()) || !c.all(|c| c.is_ascii_alphanumeric()) {
        return Err(format!(
            "A module name is letters and digits, starting with a letter, not \"{name}\""
        ));
    }
    Ok(())
}

/// The module `moduleAdd` makes from its arguments.
fn add_spec(rig: &CharacterRig, a: &Args) -> Result<ModuleInstance> {
    let kind = text(a, "kind").ok_or("Give kind (std.joint, std.fkChain ...)")?;
    let kind = ADDABLE.iter().find(|k| **k == kind.trim()).ok_or_else(|| {
        format!(
            "moduleAdd makes {}; duplicate or mirror a module the rig has for {kind}",
            ADDABLE.join(", ")
        )
    })?;
    let name = text(a, "name").ok_or("Give name")?.trim().to_string();
    check_name(&name)?;
    let side = text(a, "side").map_or(Ok(Side::Centre), parse_side)?;
    let list = rig.module_instances();
    let plug = match text(a, "plug").map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => {
            let target = find(&list, p)?;
            let socket = text(a, "socket").map_or_else(|| default_socket(target), str::to_string);
            Some(Plug {
                module: p.to_string(),
                socket,
            })
        }
        None => None,
    };
    let count = match num(a, "count")? {
        Some(n) => count_value(n)?,
        None => u32::from(*kind == FK_CHAIN),
    };
    Ok(ModuleInstance {
        name,
        kind: (*kind).into(),
        side,
        plug,
        owner: None,
        twin: None,
        options: Vec::new(),
        count,
        tip: None,
        controller: flag(a, "controller")?.unwrap_or(true),
    })
}

fn count_value(n: f64) -> Result<u32> {
    if n.fract() != 0. || !(1. ..=f64::from(MAX_SEGMENTS)).contains(&n) {
        return Err(format!("count is a whole number from 1 to {MAX_SEGMENTS}"));
    }
    Ok(n as u32)
}

/// The socket a module plugs into when none is named: a chain's end, a
/// limb's last joint, a single joint's main joint.
fn default_socket(target: &ModuleInstance) -> String {
    match target.kind.as_str() {
        FK_CHAIN => "end".into(),
        SPINE => "chest".into(),
        ARM => "hand".into(),
        BIPED_LEG => "foot".into(),
        ADV_JOINT | AIM_AT_JOINT => "base".into(),
        _ => "main".into(),
    }
}

/// The guide pieces a new module of `kind` gets.
fn new_pieces(m: &ModuleInstance) -> Vec<&'static str> {
    match m.kind.as_str() {
        FK_CHAIN => vec!["seg1", "tip"],
        ADV_JOINT | AIM_AT_JOINT => vec!["base", "tip"],
        _ => vec!["main"],
    }
}

/// Adds module `m` with new guides above its socket's guide (or at
/// `at`, the rig's root when it plugs into nothing).
pub fn add(scene: &mut Scene, root: u64, mut m: ModuleInstance, at: Option<DVec3>) -> Result<()> {
    let rig = scene.character_rig(root).ok_or(NO_RIG)?.clone();
    let mut list = rig.module_instances();
    if list.iter().any(|o| o.id() == m.id()) {
        return Err(format!("The rig already has a module {}", m.id()));
    }
    let socket_at = m.plug.as_ref().and_then(|p| {
        let target = list.iter().find(|t| t.id() == p.module)?;
        rig.guide(&target.socket(&p.socket, &rig.options))
    });
    let lift = DVec3::Y * ADD_LIFT * rig.reference_size;
    let base = at.unwrap_or_else(|| world_pos(scene, socket_at.unwrap_or(root)) + lift);
    let mut guides = rig.guides.clone();
    for (i, piece) in new_pieces(&m).into_iter().enumerate() {
        let role = m.role(piece);
        let p = base + lift * i as f64;
        let id = add_locator(
            scene,
            LocatorKind::Guide,
            &rig.guide_name(&role),
            Some(rig.guides_group),
            p,
        )?;
        guides.push(Part { role, item: id });
    }
    m.tip = matches!(m.kind.as_str(), FK_CHAIN | ADV_JOINT | AIM_AT_JOINT).then(|| m.role("tip"));
    list.push(m);
    store(scene, root, list, guides)
}

/// Saves a module list and guide list on the rig.
fn store(scene: &mut Scene, root: u64, list: Vec<ModuleInstance>, guides: Vec<Part>) -> Result<()> {
    let c = scene.character_rig_mut(root).ok_or(NO_RIG)?;
    c.modules = Some(list);
    c.guides = guides;
    Ok(())
}

/// `id` and its submodules, recursively.
fn with_submodules(list: &[ModuleInstance], id: &str) -> Vec<String> {
    let mut out = vec![id.to_string()];
    let mut i = 0;
    while i < out.len() {
        let owner = out[i].clone();
        out.extend(
            list.iter()
                .filter(|m| m.owner.as_deref() == Some(owner.as_str()))
                .map(ModuleInstance::id),
        );
        i += 1;
    }
    out
}

/// Whether guide or part `role` belongs to module `id` (`arm.L`).
fn owned(role: &str, id: &str) -> bool {
    role.strip_prefix(id).is_some_and(|r| r.starts_with('.'))
}

/// Deletes module `id`, its submodules and, for a lead-side module, its
/// mirror twin (with the twin's submodules); their guides go too, and
/// modules plugged into them are disconnected (ACS3 `rs.module.delete`).
pub fn delete(scene: &mut Scene, root: u64, id: &str) -> Result<()> {
    let rig = scene.character_rig(root).ok_or(NO_RIG)?.clone();
    let list = rig.module_instances();
    let m = find(&list, id)?;
    let mut doomed = with_submodules(&list, id);
    if m.side == rig.lead_side()
        && let Some(twin) = m
            .twin
            .as_ref()
            .filter(|t| list.iter().any(|o| o.id() == **t))
    {
        doomed.extend(with_submodules(&list, twin));
    }
    let gone = |r: &str| doomed.iter().any(|d| owned(r, d));
    let items: Vec<u64> = rig
        .guides
        .iter()
        .filter(|g| gone(&g.role))
        .map(|g| g.item)
        .collect();
    let guides: Vec<Part> = rig
        .guides
        .iter()
        .filter(|g| !gone(&g.role))
        .cloned()
        .collect();
    let mut kept: Vec<ModuleInstance> = list
        .iter()
        .filter(|m| !doomed.contains(&m.id()))
        .cloned()
        .collect();
    for m in &mut kept {
        if m.plug.as_ref().is_some_and(|p| doomed.contains(&p.module)) {
            m.plug = None;
        }
        if m.twin.as_ref().is_some_and(|t| doomed.contains(t)) {
            m.twin = None;
        }
        // A tip on a deleted module's guide goes with it.
        if m.tip.as_deref().is_some_and(gone) {
            m.tip = None;
        }
    }
    keep_children(scene, &items, rig.guides_group)?;
    scene.delete_items(&items, ChildrenOnDelete::MoveToRoot)?;
    store(scene, root, kept, guides)
}

/// Moves the children of `items` that aren't in `items` under `group`,
/// in place, so deleting `items` leaves them in the rig.
fn keep_children(scene: &mut Scene, items: &[u64], group: u64) -> Result<()> {
    let orphans: Vec<u64> = scene
        .items
        .iter()
        .filter(|i| i.parent.is_some_and(|p| items.contains(&p)) && !items.contains(&i.id))
        .map(|i| i.id)
        .collect();
    for id in orphans {
        scene.set_parent(id, Some(group), true)?;
    }
    Ok(())
}

/// How a copy renames: a module id to its copy's id.
struct Copy {
    pairs: Vec<(String, String)>,
}

impl Copy {
    fn map(&self, id: &str) -> Option<&str> {
        self.pairs
            .iter()
            .find(|(from, _)| from == id)
            .map(|(_, to)| to.as_str())
    }
    /// A role of a copied module, renamed; `None` for other roles.
    fn role(&self, role: &str) -> Option<String> {
        self.pairs.iter().find_map(|(from, to)| {
            owned(role, from).then(|| format!("{to}{}", &role[from.len()..]))
        })
    }
}

/// Copies the modules `ids` (renamed by `rename`) and their guides, each
/// copied guide put at `place(world position)`. Plugs, owners and twins
/// among the copies follow them; a plug outside goes to `outside(plug)`.
/// Returns the new modules' ids.
fn copy_modules(
    scene: &mut Scene,
    root: u64,
    ids: &[String],
    rename: &dyn Fn(&ModuleInstance) -> (String, Side),
    place: &dyn Fn(&Scene, DVec3) -> DVec3,
    outside: &dyn Fn(&Plug) -> Plug,
) -> Result<Copy> {
    let rig = scene.character_rig(root).ok_or(NO_RIG)?.clone();
    let mut list = rig.module_instances();
    let originals: Vec<ModuleInstance> = ids
        .iter()
        .map(|id| find(&list, id).cloned())
        .collect::<Result<_>>()?;
    let copy = Copy {
        pairs: originals
            .iter()
            .map(|m| {
                let (name, side) = rename(m);
                (m.id(), format!("{name}.{}", side.token()))
            })
            .collect(),
    };
    for (_, to) in &copy.pairs {
        if list.iter().any(|m| m.id() == *to) {
            return Err(format!("The rig already has a module {to}"));
        }
    }
    let mut guides = rig.guides.clone();
    let mut made: Vec<(String, u64)> = Vec::new();
    // Guides in rig order, so parents come first.
    for g in &rig.guides {
        let Some(role) = copy.role(&g.role) else {
            continue;
        };
        let parent = scene.item(g.item).and_then(|i| i.parent);
        let parent = parent
            .and_then(|p| rig.guides.iter().find(|o| o.item == p))
            .and_then(|o| {
                let r = copy.role(&o.role)?;
                made.iter().find(|(m, _)| *m == r).map(|(_, id)| *id)
            })
            .or(parent)
            .unwrap_or(rig.guides_group);
        let p = place(scene, world_pos(scene, g.item));
        let id = add_locator(
            scene,
            LocatorKind::Guide,
            &rig.guide_name(&role),
            Some(parent),
            p,
        )?;
        made.push((role.clone(), id));
        guides.push(Part { role, item: id });
    }
    for m in &originals {
        let mut n = m.clone();
        let (name, side) = rename(m);
        n.name = name;
        n.side = side;
        n.plug = m.plug.as_ref().map(|p| match copy.map(&p.module) {
            Some(to) => Plug {
                module: to.into(),
                socket: p.socket.clone(),
            },
            None => outside(p),
        });
        n.owner = m
            .owner
            .as_ref()
            .map(|o| copy.map(o).unwrap_or(o).to_string());
        n.twin = m
            .twin
            .as_ref()
            .and_then(|t| copy.map(t))
            .map(str::to_string);
        n.tip = m
            .tip
            .as_ref()
            .map(|t| copy.role(t).unwrap_or_else(|| t.clone()));
        list.push(n);
    }
    store(scene, root, list, guides)?;
    Ok(copy)
}

/// Duplicates module `id` with its submodules, guides moved by `offset`
/// (ACS3 `rs.module.duplicate`). Returns the copy's id.
pub fn duplicate(scene: &mut Scene, root: u64, id: &str, offset: DVec3) -> Result<String> {
    let rig = scene.character_rig(root).ok_or(NO_RIG)?.clone();
    let list = rig.module_instances();
    let m = find(&list, id)?.clone();
    let ids = with_submodules(&list, id);
    // ACS3 `_generateDuplicatedModuleName`: name + (count of same-named
    // modules on its side + 1),
    // stepped on past names the rig has.
    let taken = |n: &str| list.iter().any(|o| o.name == n);
    let mut x = list
        .iter()
        .filter(|o| o.name == m.name && o.side == m.side)
        .count()
        + 1;
    while taken(&format!("{}{x}", m.name)) {
        x += 1;
    }
    let new_name = format!("{}{x}", m.name);
    let top = m.id();
    let copy = copy_modules(
        scene,
        root,
        &ids,
        &|o| {
            let name = if o.id() == top {
                new_name.clone()
            } else {
                format!("{}{x}", o.name)
            };
            (name, o.side)
        },
        &|_, p| p + offset,
        &|p| p.clone(),
    )?;
    Ok(copy.map(id).expect("copied").to_string())
}

/// `p` mirrored across the rig root's X = 0 plane.
fn mirrored(scene: &Scene, root: u64, p: DVec3) -> DVec3 {
    let world = scene.world_matrix(root).unwrap_or_default();
    let mut local = world.inverse().transform_point3(p);
    local.x = -local.x;
    world.transform_point3(local)
}

/// Gives left or right module `id` (and its submodules) a twin on the
/// other side with mirrored guides (ACS3 `rs.module.mirror`); `link`
/// makes them mirror twins. A plug into a sided module goes to that
/// module's twin when it has one. Returns the new module's id.
pub fn mirror(scene: &mut Scene, root: u64, id: &str, link: bool) -> Result<String> {
    let rig = scene.character_rig(root).ok_or(NO_RIG)?.clone();
    let list = rig.module_instances();
    let m = find(&list, id)?;
    if m.side == Side::Centre {
        return Err(format!(
            "{id} is a centre module; only left and right modules mirror"
        ));
    }
    let ids = with_submodules(&list, id);
    let twin_of = |module: &str| -> Option<String> {
        let t = list.iter().find(|o| o.id() == module)?;
        if t.side == Side::Centre {
            return None;
        }
        let other = format!("{}.{}", t.name, t.side.other().token());
        list.iter().any(|o| o.id() == other).then_some(other)
    };
    let copy = copy_modules(
        scene,
        root,
        &ids,
        &|o| (o.name.clone(), o.side.other()),
        &|s, p| mirrored(s, root, p),
        &|p| Plug {
            module: twin_of(&p.module).unwrap_or_else(|| p.module.clone()),
            socket: p.socket.clone(),
        },
    )?;
    if link {
        let c = scene.character_rig_mut(root).ok_or(NO_RIG)?;
        let list = c.modules.as_mut().expect("stored");
        for (from, to) in &copy.pairs {
            for m in list.iter_mut() {
                if m.id() == *from {
                    m.twin = Some(to.clone());
                } else if m.id() == *to {
                    m.twin = Some(from.clone());
                }
            }
        }
    }
    Ok(copy.map(id).expect("copied").to_string())
}

/// Gives module `id` a new name (ACS3 `rs.module.name`): its parts'
/// roles and its guides' names follow, and so do other modules' plugs,
/// owners, twins and tips that name it.
pub fn rename(scene: &mut Scene, root: u64, id: &str, name: &str) -> Result<()> {
    check_name(name)?;
    let rig = scene.character_rig(root).ok_or(NO_RIG)?;
    let m = find(&rig.module_instances(), id)?.clone();
    re_id(
        scene,
        root,
        &[(id.to_string(), format!("{name}.{}", m.side.token()))],
    )
}

/// Moves module `id` and its submodules to `side` (ACS3
/// `rs.module.side`), guides staying where they are.
fn set_side(scene: &mut Scene, root: u64, id: &str, side: Side) -> Result<()> {
    let rig = scene.character_rig(root).ok_or(NO_RIG)?;
    let list = rig.module_instances();
    let pairs = with_submodules(&list, id)
        .into_iter()
        .map(|i| {
            let m = find(&list, &i).expect("listed");
            let to = format!("{}.{}", m.name, side.token());
            (i, to)
        })
        .filter(|(from, to)| from != to)
        .collect::<Vec<_>>();
    re_id(scene, root, &pairs)
}

/// Renames modules (`from` id to `to` id) everywhere the rig names them.
fn re_id(scene: &mut Scene, root: u64, pairs: &[(String, String)]) -> Result<()> {
    if pairs.is_empty() {
        return Ok(());
    }
    let rig = scene.character_rig(root).ok_or(NO_RIG)?.clone();
    let mut list = rig.module_instances();
    for (_, to) in pairs {
        if !pairs.iter().any(|(f, _)| f == to) && list.iter().any(|m| m.id() == *to) {
            return Err(format!("The rig already has a module {to}"));
        }
    }
    let copy = Copy {
        pairs: pairs.to_vec(),
    };
    let swap = |s: &mut String| {
        if let Some(n) = copy.map(s) {
            *s = n.to_string();
        }
    };
    for m in &mut list {
        if let Some(to) = copy.map(&m.id()) {
            let (name, side) = to.split_once('.').expect("id");
            m.name = name.into();
            m.side = parse_side(side)?;
        }
        if let Some(p) = &mut m.plug {
            swap(&mut p.module);
        }
        m.owner.as_mut().map(swap);
        m.twin.as_mut().map(swap);
        if let Some(t) = &mut m.tip
            && let Some(r) = copy.role(t)
        {
            *t = r;
        }
    }
    let c = scene.character_rig_mut(root).ok_or(NO_RIG)?;
    c.modules = Some(list);
    let mut renamed = Vec::new();
    for parts in [&mut c.guides, &mut c.joints, &mut c.controllers] {
        for p in parts.iter_mut() {
            if let Some(r) = copy.role(&p.role) {
                p.role = r;
                renamed.push(p.item);
            }
        }
    }
    let guides: Vec<(u64, String)> = c
        .guides
        .iter()
        .filter(|g| renamed.contains(&g.item))
        .map(|g| (g.item, c.guide_name(&g.role)))
        .collect();
    for (item, name) in guides {
        if let Some(i) = scene.item_mut(item) {
            i.name = name;
        }
    }
    Ok(())
}

/// Sets module `id`'s properties from `a`: side, count (a chain's
/// segments; detaches it from the rig-wide option), controller, plug and
/// socket.
fn set_properties(scene: &mut Scene, root: u64, id: &str, a: &Args) -> Result<()> {
    let rig = scene.character_rig(root).ok_or(NO_RIG)?.clone();
    let mut list = rig.module_instances();
    let i = list
        .iter()
        .position(|m| m.id() == id)
        .ok_or_else(|| format!("The rig has no module {id}"))?;
    let mut changed = false;
    if let Some(n) = num(a, "count")? {
        if list[i].kind != FK_CHAIN {
            return Err("count is a chain's segment count; this module isn't a chain".into());
        }
        list[i].count = count_value(n)?;
        list[i].options.clear();
        changed = true;
    }
    if let Some(on) = flag(a, "controller")? {
        list[i].controller = on;
        changed = true;
    }
    if let Some(p) = text(a, "plug").map(str::trim) {
        list[i].plug = if p.is_empty() || p == "none" {
            None
        } else {
            if with_submodules(&list, id).iter().any(|s| s == p) {
                return Err("A module can't plug into itself or its submodules".into());
            }
            let target = find(&list, p)?;
            let socket = text(a, "socket").map_or_else(|| default_socket(target), str::to_string);
            Some(Plug {
                module: p.into(),
                socket,
            })
        };
        changed = true;
    } else if let Some(s) = text(a, "socket") {
        let plug = list[i]
            .plug
            .as_mut()
            .ok_or("The module plugs into nothing")?;
        plug.socket = s.trim().into();
        changed = true;
    }
    scene.character_rig_mut(root).ok_or(NO_RIG)?.modules = Some(list);
    let side = text(a, "side").map(parse_side).transpose()?;
    if let Some(side) = side {
        set_side(scene, root, id, side)?;
        changed = true;
    }
    if !changed {
        return Err("Give side, count, controller, plug or socket".into());
    }
    Ok(())
}
