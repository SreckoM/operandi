//! The smoke and fire commands (physics stage 9, core side): adding Smoke
//! Domains, making items smoke or fire sources, their settings, and
//! exporting the simulated frames as `.vdb` files. They run as
//! `operandi.physics.smoke.*` lines, like the other physics commands.
//!
//! The names are Operandi's own placeholders (docs/COMMAND_NAMES.md);
//! placement and defaults are *provisional* (PHYS-Q21).
use glam::DVec3;
use serde_json::{Map, Value, json};

use crate::physics_commands::{PhysicsCommand, boolean, id_arg, number, text, vector};
use crate::physics_items::PhysicsData;
use crate::physics_smoke::{DomainEdit, SmokeSource, SourceEdit, SourceKind};
use crate::{Command, Editor, Result};

type Args = Map<String, Value>;

/// An undoable smoke edit (`PhysicsCommand::Smoke`).
#[derive(Clone, Debug, PartialEq)]
pub enum SmokeCommand {
    /// Adds a Smoke Domain at `position` (adds a Dynamics Solver when the
    /// scene has none) and selects it.
    AddDomain {
        position: DVec3,
    },
    /// Makes items smoke or fire sources; adds a domain under the first
    /// when the scene has none.
    MakeSource {
        items: Vec<u64>,
        kind: SourceKind,
    },
    /// Takes the smoke block off domains and sources (a domain stays a
    /// VDB Volume).
    Remove {
        items: Vec<u64>,
    },
    EditDomain {
        items: Vec<u64>,
        edit: DomainEdit,
    },
    EditSource {
        items: Vec<u64>,
        edit: SourceEdit,
    },
}

impl Editor {
    pub(crate) fn physics_smoke(&mut self, cmd: SmokeCommand) -> Result<()> {
        match cmd {
            SmokeCommand::AddDomain { position } => {
                if !position.is_finite() {
                    return Err("position must be finite".into());
                }
                let before = self.scene.clone();
                if self.scene.dynamics_solvers().next().is_none() {
                    self.scene.add_dynamics_solver()?;
                }
                let id = self.scene.add_smoke_domain(position)?;
                self.scene.select_item(Some(id));
                self.record("Add Smoke Domain".into(), before);
                Ok(())
            }
            SmokeCommand::MakeSource { items, kind } => {
                let items: Vec<u64> = items
                    .into_iter()
                    .filter(|&id| {
                        self.scene
                            .item(id)
                            .is_some_and(|i| i.can_be_smoke_source() || i.smoke_source().is_some())
                    })
                    .collect();
                let Some(&first) = items.first() else {
                    return Err("Select meshes or locators without other physics".into());
                };
                let before = self.scene.clone();
                if self.scene.dynamics_solvers().next().is_none() {
                    self.scene.add_dynamics_solver()?;
                }
                if self.scene.smoke_domains().next().is_none() {
                    // The domain's floor a little below the source.
                    let at = self
                        .scene
                        .world_matrix(first)?
                        .transform_point3(DVec3::ZERO);
                    self.scene.add_smoke_domain(at - DVec3::Y * 0.5)?;
                }
                for id in items {
                    if let Some(item) = self.scene.item_mut(id) {
                        let source = match item.smoke_source() {
                            // Another kind keeps where and when it emits.
                            Some(old) => SmokeSource {
                                domain: old.domain,
                                velocity: old.velocity,
                                radius: old.radius,
                                thickness: old.thickness,
                                start: old.start,
                                end: old.end,
                                ..SmokeSource::of(kind)
                            },
                            None => SmokeSource::of(kind),
                        };
                        item.common.physics = Some(Box::new(PhysicsData::SmokeSource(source)));
                    }
                }
                let label = match kind {
                    SourceKind::Smoke => "Make Smoke Source",
                    SourceKind::Fire => "Make Fire Source",
                };
                self.record(label.into(), before);
                Ok(())
            }
            SmokeCommand::Remove { items } => {
                let items = self.smoke_items(items, |i| {
                    i.smoke_domain().is_some() || i.smoke_source().is_some()
                })?;
                let before = self.scene.clone();
                for id in items {
                    if let Some(item) = self.scene.item_mut(id) {
                        item.common.physics = None;
                    }
                }
                self.record("Remove Smoke".into(), before);
                Ok(())
            }
            SmokeCommand::EditDomain { items, edit } => {
                if let DomainEdit::Solver(Some(id)) = edit
                    && self
                        .scene
                        .item(id)
                        .and_then(|i| i.dynamics_solver())
                        .is_none()
                {
                    return Err("That item isn't a Dynamics Solver".into());
                }
                let items = self.smoke_items(items, |i| i.smoke_domain().is_some())?;
                for &id in &items {
                    let d = self.scene.item(id).and_then(|i| i.smoke_domain());
                    edit.check(d.expect("filtered"))?;
                }
                let before = self.scene.clone();
                for id in items {
                    let item = self.scene.item_mut(id).expect("filtered");
                    if let Some(d) = item.smoke_domain_mut() {
                        edit.apply(d);
                    }
                    let (lo, hi) = item.smoke_domain().expect("filtered").local_box();
                    if let Some(v) = item.volume.as_deref_mut() {
                        v.bounds = Some([lo, hi]);
                    }
                }
                self.record(edit.label().into(), before);
                Ok(())
            }
            SmokeCommand::EditSource { items, edit } => {
                edit.check()?;
                if let SourceEdit::Domain(Some(id)) = edit
                    && self.scene.item(id).and_then(|i| i.smoke_domain()).is_none()
                {
                    return Err("That item isn't a Smoke Domain".into());
                }
                let items = self.smoke_items(items, |i| i.smoke_source().is_some())?;
                let before = self.scene.clone();
                for id in items {
                    if let Some(s) = self.scene.item_mut(id).and_then(|i| i.smoke_source_mut()) {
                        edit.apply(s);
                    }
                }
                self.record(edit.label().into(), before);
                Ok(())
            }
        }
    }

    fn smoke_items(&self, items: Vec<u64>, test: fn(&crate::Item) -> bool) -> Result<Vec<u64>> {
        let items: Vec<u64> = items
            .into_iter()
            .filter(|&id| self.scene.item(id).is_some_and(test))
            .collect();
        if items.is_empty() {
            return Err("Select a Smoke Domain or a smoke source".into());
        }
        Ok(items)
    }
}

fn items_arg(e: &Editor, a: &Args) -> Result<Vec<u64>> {
    match id_arg(a, "item")? {
        Some(id) if e.scene.item(id).is_some() => Ok(vec![id]),
        Some(id) => Err(format!("There is no item {id}")),
        None => Ok(e.scene.picked_items()),
    }
}

fn attr(a: &Args) -> Result<&str> {
    a.get("attr")
        .and_then(Value::as_str)
        .ok_or_else(|| "attr names the setting".to_string())
}

fn optional_id(a: &Args) -> Result<Option<u64>> {
    if text(a).is_ok_and(|t| t.eq_ignore_ascii_case("none")) {
        return Ok(None);
    }
    let v = number(a)?;
    if v.fract() != 0.0 || v < 0.0 {
        return Err("value is an item id, or none".into());
    }
    Ok((v != 0.0).then_some(v as u64))
}

fn optional_frame(a: &Args) -> Result<Option<i32>> {
    if text(a).is_ok_and(|t| t.eq_ignore_ascii_case("auto")) {
        return Ok(None);
    }
    let v = number(a)?;
    if v.fract() != 0.0 || !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&v) {
        return Err("value is a frame, or auto".into());
    }
    Ok(Some(v as i32))
}

/// `operandi.physics.smoke.set attr:<name> value:<v>`'s edit.
fn domain_edit(a: &Args) -> Result<DomainEdit> {
    Ok(match attr(a)? {
        "solver" => DomainEdit::Solver(optional_id(a)?),
        "enable" => DomainEdit::Enabled(boolean(a)?),
        "voxelSize" => DomainEdit::VoxelSize(number(a)?),
        "size" => DomainEdit::Size(vector(a)?),
        "buoyancy" => DomainEdit::Buoyancy(number(a)?),
        "weight" => DomainEdit::Weight(number(a)?),
        "fade" => DomainEdit::Fade(number(a)?),
        "cooling" => DomainEdit::Cooling(number(a)?),
        "swirl" => DomainEdit::Swirl(number(a)?),
        "collide" => DomainEdit::Collide(boolean(a)?),
        "closedFloor" => DomainEdit::ClosedFloor(boolean(a)?),
        "grow" => DomainEdit::Grow(boolean(a)?),
        "ignition" => DomainEdit::Ignition(number(a)?),
        "burnRate" => DomainEdit::BurnRate(number(a)?),
        "flameHeat" => DomainEdit::FlameHeat(number(a)?),
        "flameSmoke" => DomainEdit::FlameSmoke(number(a)?),
        "substeps" => {
            let v = number(a)?;
            if v.fract() != 0.0 || !(1.0..=64.0).contains(&v) {
                return Err("substeps is a whole number from 1 to 64".into());
            }
            DomainEdit::Substeps(v as u32)
        }
        "cfl" => DomainEdit::Cfl(number(a)?),
        "maxSubsteps" => {
            let v = number(a)?;
            if v.fract() != 0.0 || !(1.0..=64.0).contains(&v) {
                return Err("maxSubsteps is a whole number from 1 to 64".into());
            }
            DomainEdit::MaxSubsteps(v as u32)
        }
        other => return Err(format!("Unknown smoke domain setting {other}")),
    })
}

/// `operandi.physics.smoke.sourceSet attr:<name> value:<v>`'s edit.
fn source_edit(a: &Args) -> Result<SourceEdit> {
    Ok(match attr(a)? {
        "domain" => SourceEdit::Domain(optional_id(a)?),
        "enable" => SourceEdit::Enabled(boolean(a)?),
        "density" => SourceEdit::Density(number(a)?),
        "temperature" => SourceEdit::Temperature(number(a)?),
        "fuel" => SourceEdit::Fuel(number(a)?),
        "velocity" => SourceEdit::Velocity(vector(a)?),
        "radius" => SourceEdit::Radius(number(a)?),
        "thickness" => SourceEdit::Thickness(number(a)?),
        "start" => SourceEdit::Start(optional_frame(a)?),
        "end" => SourceEdit::End(optional_frame(a)?),
        other => return Err(format!("Unknown smoke source setting {other}")),
    })
}

fn position_arg(e: &Editor, a: &Args) -> Result<DVec3> {
    match a.get("position") {
        None | Some(Value::Null) => {
            // Under the selected item, else at the origin.
            Ok(e.scene
                .selection
                .item
                .and_then(|id| e.scene.world_matrix(id).ok())
                .map_or(DVec3::ZERO, |m| m.transform_point3(DVec3::ZERO)))
        }
        Some(v) => {
            let mut args = Args::new();
            args.insert("value".into(), v.clone());
            vector(&args).map_err(|_| "position is [x, y, z]".to_string())
        }
    }
}

/// The handler of `operandi.physics.smoke.*`.
pub fn run(e: &mut Editor, name: &str, a: &Args) -> Result<Option<Command>> {
    let cmd = match name {
        "operandi.physics.smoke.add" => SmokeCommand::AddDomain {
            position: position_arg(e, a)?,
        },
        "operandi.physics.smoke.source" => SmokeCommand::MakeSource {
            items: items_arg(e, a)?,
            kind: match a.get("type").and_then(Value::as_str) {
                None => SourceKind::Smoke,
                Some(w) => SourceKind::from_word(w)
                    .ok_or_else(|| format!("Unknown source type {w}: smoke or fire"))?,
            },
        },
        "operandi.physics.smoke.remove" => SmokeCommand::Remove {
            items: items_arg(e, a)?,
        },
        "operandi.physics.smoke.set" => SmokeCommand::EditDomain {
            items: items_arg(e, a)?,
            edit: domain_edit(a)?,
        },
        "operandi.physics.smoke.sourceSet" => SmokeCommand::EditSource {
            items: items_arg(e, a)?,
            edit: source_edit(a)?,
        },
        "operandi.physics.smoke.export" => {
            let folder = a
                .get("folder")
                .and_then(Value::as_str)
                .filter(|f| !f.trim().is_empty())
                .ok_or("folder names where the .vdb files go")?;
            let items: Vec<u64> = match id_arg(a, "item")? {
                Some(id) => vec![id],
                None => e
                    .scene
                    .picked_items()
                    .into_iter()
                    .filter(|&id| e.scene.item(id).is_some_and(|i| i.smoke_domain().is_some()))
                    .collect(),
            };
            e.physics_export_smoke(std::path::Path::new(folder.trim()), &items)?;
            return Ok(None);
        }
        _ => return Err(format!("Unknown physics command {name}")),
    };
    Ok(Some(Command::Physics(PhysicsCommand::Smoke(cmd))))
}

/// The domains and sources for `operandi.physics.query`.
pub fn query(e: &Editor) -> (Vec<Value>, Vec<Value>) {
    let domains = e
        .scene
        .smoke_domains()
        .map(|item| {
            let d = item.smoke_domain().expect("filtered");
            json!({
                "item": item.id,
                "name": item.name,
                "enable": d.enabled,
                "solver": e.scene.solver_of_smoke(item),
                "voxelSize": d.voxel_size,
                "size": d.size.to_array(),
                "voxels": d.dims(),
                "buoyancy": d.buoyancy,
                "weight": d.weight,
                "fade": d.fade,
                "cooling": d.cooling,
                "swirl": d.swirl,
                "collide": d.collide,
                "closedFloor": d.closed_floor,
                "grow": d.grow,
                "ignition": d.ignition,
                "burnRate": d.burn_rate,
                "flameHeat": d.flame_heat,
                "flameSmoke": d.flame_smoke,
                "substeps": d.substeps,
                "cfl": d.cfl,
                "maxSubsteps": d.max_substeps,
                "file": e.scene.smoke_files.get(item.id).map(|p| p.to_string_lossy()),
            })
        })
        .collect();
    let sources = e
        .scene
        .smoke_sources()
        .map(|item| {
            let s = item.smoke_source().expect("filtered");
            json!({
                "item": item.id,
                "name": item.name,
                "enable": s.enabled,
                "domain": s.domain,
                "density": s.density,
                "temperature": s.temperature,
                "fuel": s.fuel,
                "velocity": s.velocity.to_array(),
                "radius": s.radius,
                "thickness": s.thickness,
                "start": s.start,
                "end": s.end,
            })
        })
        .collect();
    (domains, sources)
}
