//! Smoke and fire in the app (physics stage 9, app side): the Smoke Domain
//! tab of a domain (a VDB Volume item, whose Volume tab still sets how the
//! smoke looks) and the Smoke Source tab of a source. The simulated smoke
//! shows through the volume like any VDB cache, so there is nothing extra
//! to draw.
//!
//! Every edit goes through `Command::Physics(PhysicsCommand::Smoke)`, the
//! same operations `operandi.physics.smoke.*` run (UIC-225). Labels and
//! defaults are provisional (PHYS-Q21).
use crate::*;
use operandi_core::physics_commands::PhysicsCommand;
use operandi_core::physics_smoke::{
    DomainEdit, MAX_CFL, MAX_SUBSTEPS, MIN_CFL, SmokeDomain, SmokeSource, SourceEdit,
};
use operandi_core::physics_smoke_commands::SmokeCommand;

/// The Properties tab of a Smoke Domain.
pub(crate) const DOMAIN_TAB: &str = "Smoke Domain";
/// The Properties tab of a smoke source.
pub(crate) const SOURCE_TAB: &str = "Smoke Source";

impl Operandi {
    /// The Smoke Domain tab (UIC-100..124 rows).
    pub(crate) fn smoke_domain_tab(&mut self, ui: &mut Ui) {
        let Some(item) = self.editor.scene.active().cloned() else {
            return;
        };
        let Some(old) = item.smoke_domain().cloned() else {
            return;
        };
        let solvers: Vec<(Option<u64>, String)> = std::iter::once((None, "First Solver".into()))
            .chain(
                self.editor
                    .scene
                    .dynamics_solvers()
                    .map(|s| (Some(s.id), s.name.clone())),
            )
            .collect();
        let mut next = old.clone();
        crate::form::rows::section(ui, "Domain", false, |ui| {
            domain_rows(ui, item.id, &mut next, &solvers);
        });
        crate::form::rows::section(ui, "Air", false, |ui| air_rows(ui, &mut next));
        crate::form::rows::section(ui, "Fire", false, |ui| fire_rows(ui, &mut next));
        let [x, y, z] = next.dims();
        ui.weak(format!("{x} × {y} × {z} voxels"));
        if crate::option_row::button(ui, "Export VDB Sequence…")
            .on_hover_text("Write every simulated frame as .vdb files for other programs")
            .clicked()
        {
            self.choose(
                crate::file_chooser::Choose::Folder {
                    folder: Default::default(),
                    title: "Choose the folder for the .vdb files",
                },
                crate::file_chooser::Purpose::SmokeExport(item.id),
            );
            return;
        }
        if crate::option_row::button(ui, "Remove Smoke").clicked() {
            self.run(Command::Physics(PhysicsCommand::Smoke(
                SmokeCommand::Remove {
                    items: self.editor.scene.picked_items(),
                },
            )));
            return;
        }
        if let Some(edit) = domain_change(&old, &next) {
            self.run(Command::Physics(PhysicsCommand::Smoke(
                SmokeCommand::EditDomain {
                    items: self.editor.scene.picked_items(),
                    edit,
                },
            )));
        }
        self.smoke_problems(ui, &item);
    }

    /// The Smoke Source tab.
    pub(crate) fn smoke_source_tab(&mut self, ui: &mut Ui) {
        let Some(item) = self.editor.scene.active().cloned() else {
            return;
        };
        let Some(old) = item.smoke_source().cloned() else {
            return;
        };
        let domains: Vec<(Option<u64>, String)> = std::iter::once((None, "Every Domain".into()))
            .chain(
                self.editor
                    .scene
                    .smoke_domains()
                    .map(|d| (Some(d.id), d.name.clone())),
            )
            .collect();
        let mut next = old.clone();
        crate::form::rows::section(ui, "Source", false, |ui| {
            source_rows(ui, item.id, item.is_mesh(), &mut next, &domains);
        });
        if crate::option_row::button(ui, "Remove Smoke").clicked() {
            self.run(Command::Physics(PhysicsCommand::Smoke(
                SmokeCommand::Remove {
                    items: self.editor.scene.picked_items(),
                },
            )));
            return;
        }
        if let Some(edit) = source_change(&old, &next) {
            self.run(Command::Physics(PhysicsCommand::Smoke(
                SmokeCommand::EditSource {
                    items: self.editor.scene.picked_items(),
                    edit,
                },
            )));
        }
        self.smoke_problems(ui, &item);
    }

    /// Export VDB Sequence's folder was picked.
    pub(crate) fn smoke_export_chosen(&mut self, domain: u64, folder: std::path::PathBuf) {
        self.status = match self.editor.physics_export_smoke(&folder, &[domain]) {
            Ok(n) => format!("Wrote {n} .vdb files to {}", folder.display()),
            Err(e) => e,
        };
    }

    fn smoke_problems(&self, ui: &mut Ui, item: &operandi_core::Item) {
        let name = format!("{}:", item.name);
        let solvers: Vec<u64> = self.editor.scene.dynamics_solvers().map(|s| s.id).collect();
        for solver in solvers {
            for problem in self.editor.physics_problems(solver) {
                if problem.starts_with(&name) {
                    ui.colored_label(ui.visuals().error_fg_color, problem);
                }
            }
        }
    }
}

fn number(
    ui: &mut Ui,
    label: &str,
    value: &mut f64,
    speed: f64,
    range: (f64, f64),
    unit: &str,
    tip: &str,
) {
    crate::option_row::field_row(ui, label, |ui| {
        let r = ui.add(
            crate::numeric_tab::DragValue::new(value)
                .speed(speed)
                .range(range.0..=range.1)
                .max_decimals(4)
                .suffix(unit),
        );
        if !tip.is_empty() {
            r.on_hover_text(tip);
        }
    });
}

fn distance(ui: &mut Ui, label: &str, value: &mut f64, range: (f64, f64), tip: &str) {
    crate::option_row::field_row(ui, label, |ui| {
        ui.add(
            crate::numeric_tab::DragValue::new(value)
                .speed(0.001)
                .range(range.0..=range.1)
                .distance(),
        )
        .on_hover_text(tip);
    });
}

/// Enable, Solver, Voxel Size, Size, Grow, Substeps, Max Substeps, CFL
/// Number.
fn domain_rows(ui: &mut Ui, id: u64, next: &mut SmokeDomain, solvers: &[(Option<u64>, String)]) {
    crate::option_row::check(ui, "Enable", &mut next.enabled)
        .on_hover_text("Off leaves the domain empty without simulating it");
    let choices: Vec<(Option<u64>, &str)> = solvers.iter().map(|(i, n)| (*i, n.as_str())).collect();
    crate::option_row::choice(
        ui,
        &format!("smoke-solver-{id}"),
        "Solver",
        &mut next.solver,
        &choices,
    )
    .response
    .on_hover_text("The Dynamics Solver that simulates this smoke");
    distance(
        ui,
        "Voxel Size",
        &mut next.voxel_size,
        (0.001, 10.0),
        "Smaller is finer and much slower: half the size is eight times the voxels",
    );
    crate::option_row::vector(
        ui,
        "Size",
        &["X", "Y", "Z"],
        "The box: X and Z around the item, Y up from it",
        |ui, k| {
            ui.add(
                crate::numeric_tab::DragValue::new(&mut next.size[k])
                    .speed(0.01)
                    .range(0.01..=1.0e4)
                    .distance(),
            );
        },
    );
    crate::option_row::check(ui, "Grow", &mut next.grow).on_hover_text(
        "The box grows with the smoke past its open sides; off, smoke that leaves the box is gone",
    );
    let mut steps = f64::from(next.substeps);
    number(
        ui,
        "Substeps",
        &mut steps,
        1.0,
        (1.0, 64.0),
        "",
        "The fewest steps per frame",
    );
    next.substeps = steps.round() as u32;
    // The fewest steps are never more than the most (as `DomainEdit` has it).
    next.max_substeps = next.max_substeps.max(next.substeps);
    let mut most = f64::from(next.max_substeps);
    number(
        ui,
        "Max Substeps",
        &mut most,
        1.0,
        (1.0, f64::from(MAX_SUBSTEPS)),
        "",
        "The most steps per frame, however fast the air: fewer is faster, more is finer",
    );
    next.max_substeps = most.round() as u32;
    next.substeps = next.substeps.min(next.max_substeps);
    number(
        ui,
        "CFL Number",
        &mut next.cfl,
        0.1,
        (MIN_CFL, MAX_CFL),
        "",
        "Fast air takes more steps, up to Max Substeps: none moves it further \
         than this many voxels. Higher is faster and coarser",
    );
}

/// Buoyancy, Weight, Fade, Cooling, Swirl, Collide, Closed Floor.
fn air_rows(ui: &mut Ui, next: &mut SmokeDomain) {
    number(
        ui,
        "Buoyancy",
        &mut next.buoyancy,
        0.001,
        (-10.0, 10.0),
        "",
        "How fast hot air rises (m/s² per kelvin)",
    );
    number(
        ui,
        "Weight",
        &mut next.weight,
        0.01,
        (-100.0, 100.0),
        "",
        "How much thick smoke sinks",
    );
    number(
        ui,
        "Fade",
        &mut next.fade,
        0.01,
        (0.0, 100.0),
        " /s",
        "Share of the smoke lost per second",
    );
    number(
        ui,
        "Cooling",
        &mut next.cooling,
        0.01,
        (0.0, 100.0),
        " /s",
        "Share of the heat lost per second",
    );
    number(
        ui,
        "Swirl",
        &mut next.swirl,
        0.01,
        (0.0, 100.0),
        "",
        "How much small curls are kept",
    );
    crate::option_row::check(ui, "Collide", &mut next.collide)
        .on_hover_text("Rigid bodies block the smoke");
    crate::option_row::check(ui, "Closed Floor", &mut next.closed_floor)
        .on_hover_text("The floor is a wall the smoke spreads along; the other sides are open");
}

/// Ignition, Burn Rate, Flame Heat, Flame Smoke.
fn fire_rows(ui: &mut Ui, next: &mut SmokeDomain) {
    number(
        ui,
        "Ignition",
        &mut next.ignition,
        1.0,
        (0.0, 1.0e5),
        " K",
        "Fuel this much hotter than the air catches fire",
    );
    number(
        ui,
        "Burn Rate",
        &mut next.burn_rate,
        0.01,
        (0.0, 1.0e3),
        " /s",
        "Fuel burned per second",
    );
    number(
        ui,
        "Flame Heat",
        &mut next.flame_heat,
        1.0,
        (0.0, 1.0e5),
        " K",
        "Heat from each unit of fuel burned",
    );
    number(
        ui,
        "Flame Smoke",
        &mut next.flame_smoke,
        0.01,
        (0.0, 1.0e3),
        "",
        "Smoke left by each unit of fuel burned",
    );
}

/// Enable, Domain, Density, Temperature, Fuel, Velocity, Radius or
/// Thickness, Start, End.
fn source_rows(
    ui: &mut Ui,
    id: u64,
    mesh: bool,
    next: &mut SmokeSource,
    domains: &[(Option<u64>, String)],
) {
    crate::option_row::check(ui, "Enable", &mut next.enabled);
    let choices: Vec<(Option<u64>, &str)> = domains.iter().map(|(i, n)| (*i, n.as_str())).collect();
    crate::option_row::choice(
        ui,
        &format!("smoke-domain-{id}"),
        "Domain",
        &mut next.domain,
        &choices,
    )
    .response
    .on_hover_text("The Smoke Domain it fills");
    number(
        ui,
        "Density",
        &mut next.density,
        0.01,
        (0.0, 1.0e4),
        " /s",
        "Smoke added per second",
    );
    number(
        ui,
        "Temperature",
        &mut next.temperature,
        1.0,
        (0.0, 1.0e5),
        " K",
        "How much hotter than the air it makes it",
    );
    number(
        ui,
        "Fuel",
        &mut next.fuel,
        0.01,
        (0.0, 1.0e4),
        " /s",
        "Fuel added per second; it burns once hot enough",
    );
    crate::option_row::vector(
        ui,
        "Velocity",
        &["X", "Y", "Z"],
        "m/s it blows at, in the item's own axes",
        |ui, k| {
            ui.add(
                crate::numeric_tab::DragValue::new(&mut next.velocity[k])
                    .speed(0.01)
                    .max_decimals(3)
                    .suffix(" m/s"),
            );
        },
    );
    if mesh {
        distance(
            ui,
            "Thickness",
            &mut next.thickness,
            (0.001, 1.0e3),
            "How thick the shell around the mesh's surface is",
        );
    } else {
        distance(
            ui,
            "Radius",
            &mut next.radius,
            (0.001, 1.0e3),
            "The ball it emits from",
        );
    }
    frame_row(ui, "Start", &mut next.start);
    frame_row(ui, "End", &mut next.end);
}

/// A frame, or Auto (from the start / to the end).
fn frame_row(ui: &mut Ui, label: &str, value: &mut Option<i32>) {
    crate::option_row::field_row(ui, label, |ui| {
        let mut auto = value.is_none();
        if ui.checkbox(&mut auto, "Auto").changed() {
            *value = if auto { None } else { Some(0) };
        }
        if let Some(f) = value.as_mut() {
            ui.add(crate::numeric_tab::DragValue::new(f).speed(0.2));
        }
    });
}

fn domain_change(old: &SmokeDomain, new: &SmokeDomain) -> Option<DomainEdit> {
    let edits = [
        (old.enabled != new.enabled).then_some(DomainEdit::Enabled(new.enabled)),
        (old.solver != new.solver).then_some(DomainEdit::Solver(new.solver)),
        (old.voxel_size != new.voxel_size).then_some(DomainEdit::VoxelSize(new.voxel_size)),
        (old.size != new.size).then_some(DomainEdit::Size(new.size)),
        (old.substeps != new.substeps).then_some(DomainEdit::Substeps(new.substeps)),
        (old.max_substeps != new.max_substeps).then_some(DomainEdit::MaxSubsteps(new.max_substeps)),
        (old.cfl != new.cfl).then_some(DomainEdit::Cfl(new.cfl)),
        (old.buoyancy != new.buoyancy).then_some(DomainEdit::Buoyancy(new.buoyancy)),
        (old.weight != new.weight).then_some(DomainEdit::Weight(new.weight)),
        (old.fade != new.fade).then_some(DomainEdit::Fade(new.fade)),
        (old.cooling != new.cooling).then_some(DomainEdit::Cooling(new.cooling)),
        (old.swirl != new.swirl).then_some(DomainEdit::Swirl(new.swirl)),
        (old.collide != new.collide).then_some(DomainEdit::Collide(new.collide)),
        (old.grow != new.grow).then_some(DomainEdit::Grow(new.grow)),
        (old.closed_floor != new.closed_floor).then_some(DomainEdit::ClosedFloor(new.closed_floor)),
        (old.ignition != new.ignition).then_some(DomainEdit::Ignition(new.ignition)),
        (old.burn_rate != new.burn_rate).then_some(DomainEdit::BurnRate(new.burn_rate)),
        (old.flame_heat != new.flame_heat).then_some(DomainEdit::FlameHeat(new.flame_heat)),
        (old.flame_smoke != new.flame_smoke).then_some(DomainEdit::FlameSmoke(new.flame_smoke)),
    ];
    edits.into_iter().flatten().next()
}

fn source_change(old: &SmokeSource, new: &SmokeSource) -> Option<SourceEdit> {
    let edits = [
        (old.enabled != new.enabled).then_some(SourceEdit::Enabled(new.enabled)),
        (old.domain != new.domain).then_some(SourceEdit::Domain(new.domain)),
        (old.density != new.density).then_some(SourceEdit::Density(new.density)),
        (old.temperature != new.temperature).then_some(SourceEdit::Temperature(new.temperature)),
        (old.fuel != new.fuel).then_some(SourceEdit::Fuel(new.fuel)),
        (old.velocity != new.velocity).then_some(SourceEdit::Velocity(new.velocity)),
        (old.radius != new.radius).then_some(SourceEdit::Radius(new.radius)),
        (old.thickness != new.thickness).then_some(SourceEdit::Thickness(new.thickness)),
        (old.start != new.start).then_some(SourceEdit::Start(new.start)),
        (old.end != new.end).then_some(SourceEdit::End(new.end)),
    ];
    edits.into_iter().flatten().next()
}
