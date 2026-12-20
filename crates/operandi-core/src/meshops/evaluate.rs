//! The evaluated scene (AR-01, KIT-2; master plan phase 0 door 4): the
//! one step that turns the document scene into what gets drawn, rendered,
//! exported and picked.
//!
//! Today that is Mesh Stack results (mesh_stack.rs): an item with a stack shows
//! its result instead of its Base Mesh. Later the same step applies
//! deformers, rigs and sims at the given time (AR-05 order: base mesh →
//! Mesh Stack → morphs → skinning → deformers → sim cache). Everyone who
//! needs the shown scene asks here, through [`crate::Editor::evaluated`],
//! so those later layers land in one place.
//!
//! What each reader gets differs only by [`Purpose`]:
//! - **Display**: the viewport. In the background, so a slow stack never
//!   blocks a frame; the item in Edit Base Mesh shows its Base Mesh
//!   (MO-27).
//! - **Final**: render, export, bridges, baking. Evaluated now on the
//!   caller's thread, never stale (SAFE-14).
//! - **Pick**: viewport picking and snapping. The document scene: tools
//!   edit the Base Mesh, and picking on a result would need a map back to
//!   Base Mesh elements (AR-04, provisional). The one exception is
//!   selecting on a stack's geometry (MSS-30/31): in a component mode the
//!   active mesh with a stack is drawn and picked at the selected row,
//!   and that selection numbers that geometry, not the Base Mesh
//!   (`Editor::evaluated`, mesh_stack_selection.rs).
use crate::Scene;
use std::borrow::Cow;

/// Who is asking, which decides how up to date and which mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// What the viewport draws: `base_edit` (Edit Base Mesh) shows its
    /// Base Mesh, and results come from background evaluation.
    Display { base_edit: Option<u64> },
    /// What renders, exports and bridges read: every result current.
    Final,
    /// What viewport picking and snapping read.
    Pick,
}

/// The scene as `purpose` sees it at `time` (exact ticks; nothing reads
/// it yet). Borrowed when nothing differs from the document scene.
pub fn evaluate<'a>(
    scene: &'a Scene,
    mesh_stack: &crate::mesh_stack::Runtime,
    eval: &crate::eval_state::EvalState,
    time: crate::time_tick::Tick,
    purpose: Purpose,
) -> Cow<'a, Scene> {
    let rigged = pose_step(scene, eval, time, purpose);
    shown_from(scene, rigged, mesh_stack, purpose)
}

/// Sample kit drivers before rig constraints and Mesh Stack inputs.
fn pose_step(
    scene: &Scene,
    eval: &crate::eval_state::EvalState,
    time: crate::time_tick::Tick,
    purpose: Purpose,
) -> Option<Scene> {
    let driven = eval.pose_drivers(scene, time);
    rig_step(driven.as_ref().unwrap_or(scene), eval, purpose).or(driven)
}

/// Rig pieces (RG-01; eval graph steps 4, 6): constrained and
/// parented items at their evaluated worlds, for every purpose (a
/// constrained item is picked where it shows). Mesh Stack links then read
/// the rigged worlds. `None` when the scene has no rig.
fn rig_step(scene: &Scene, eval: &crate::eval_state::EvalState, purpose: Purpose) -> Option<Scene> {
    if scene.animation.rig.pieces.is_empty() {
        return None;
    }
    // A jiggling muscle poses the document at other times (muscle.rs),
    // so the copy remembers it.
    let keep = purpose == Purpose::Final || crate::muscle::any_jiggle(scene);
    crate::rig_eval::apply(scene, &eval.rig(scene), keep)
}

/// Everything after the rig, up to the inputs Instancers read.
fn before_replicators(
    scene: &Scene,
    rigged: Option<Scene>,
    mesh_stack: &crate::mesh_stack::Runtime,
    purpose: Purpose,
) -> Option<Scene> {
    let base = rigged.as_ref().unwrap_or(scene);
    // Reference items' files (reference_item.rs) under them, before the
    // later steps so those treat the files' items like any other.
    // Picking keeps the document's items, as for Replicators.
    let referenced = match purpose {
        Purpose::Pick => None,
        _ => crate::meshops::reference_files::expand(base),
    };
    let base = referenced.as_ref().unwrap_or(base);
    let shown = match purpose {
        Purpose::Display { base_edit } => mesh_stack.display_scene(base, base_edit),
        Purpose::Final => mesh_stack.result_scene(base),
        Purpose::Pick => None,
    };
    let shown = shown.or(referenced).or(rigged);
    let shown = match purpose {
        Purpose::Pick => shown,
        _ => with_patches(shown.as_ref().unwrap_or(scene)).or(shown),
    };
    // Simulated particles (physics stage 4) as their items' points, before
    // Replicators so one on a Particles item copies onto every particle.
    let shown = match purpose {
        Purpose::Pick => shown,
        _ => crate::physics_particles::with_particles(shown.as_ref().unwrap_or(scene)).or(shown),
    };
    // Simulated smoke (physics stage 9): each domain's volume reads its
    // current frame's file.
    let shown = match purpose {
        Purpose::Pick => shown,
        _ => crate::physics_smoke::with_smoke(shown.as_ref().unwrap_or(scene)).or(shown),
    };
    // Simulated cloth (physics stage 6) as its meshes' points.
    let shown = match purpose {
        Purpose::Pick => shown,
        _ => crate::physics_cloth::with_cloth(shown.as_ref().unwrap_or(scene)).or(shown),
    };
    // Particle Surfaces (physics stage 11) around the particles above.
    match purpose {
        Purpose::Pick => shown,
        _ => crate::physics::physics_surface::with_particle_surfaces(
            shown.as_ref().unwrap_or(scene),
            matches!(purpose, Purpose::Display { .. }),
        )
        .or(shown),
    }
}

fn shown_from<'a>(
    scene: &'a Scene,
    rigged: Option<Scene>,
    mesh_stack: &crate::mesh_stack::Runtime,
    purpose: Purpose,
) -> Cow<'a, Scene> {
    let shown = before_replicators(scene, rigged, mesh_stack, purpose);
    // Replicators (G8 RP-1): each copy shows as a Mesh Instance of its
    // prototype, Display Density's share in the viewport and Density's in
    // renders and exports. Picking keeps the document's items.
    let shown = match purpose {
        Purpose::Pick => shown,
        Purpose::Display { .. } => {
            crate::replicator::expand(shown.as_ref().unwrap_or(scene), true).or(shown)
        }
        Purpose::Final => {
            crate::replicator::expand(shown.as_ref().unwrap_or(scene), false).or(shown)
        }
    };
    match shown {
        Some(s) => Cow::Owned(s),
        None => Cow::Borrowed(scene),
    }
}

/// Live patches (G7 PC-7) shown as their tessellation; `None` when no mesh
/// has one. Picking keeps the patch polygon (provisional, as for Mesh Stack results).
fn with_patches(scene: &Scene) -> Option<Scene> {
    let cells = |i: &crate::Item| {
        i.subdivision
            .as_ref()
            .map_or(crate::patch_live::DEFAULT_CELLS, |s| s.patch_subdivisions)
    };
    let changed: Vec<(usize, crate::MeshSlot)> = scene
        .items
        .iter()
        .enumerate()
        // Packed meshes are big imports nobody is editing; reading them
        // would open them.
        .filter(|(_, i)| i.is_mesh() && !i.mesh.is_packed())
        .filter_map(|(n, i)| crate::patch_live::shown(i.mesh.shared(), cells(i)).map(|m| (n, m)))
        .collect();
    if changed.is_empty() {
        return None;
    }
    let mut out = scene.clone();
    for (n, mesh) in changed {
        out.items[n].mesh = mesh;
    }
    Some(out)
}

impl crate::Editor {
    /// The scene as `purpose` sees it at the scene's current time (AR-01).
    /// The viewport, Cycles, export, the bridge and picking all read the
    /// shown scene through this.
    pub fn evaluated(&self, purpose: Purpose) -> Cow<'_, Scene> {
        let rigged = pose_step(&self.scene, &self.eval, self.scene.time.current, purpose);
        // The viewport draws and picks a stack's geometry at the selected
        // row while selecting on it (MSS-31, mesh_stack_selection.rs),
        // read on the rigged scene the stacks evaluate on.
        let base = rigged.as_ref().unwrap_or(&self.scene);
        let view = match purpose {
            Purpose::Final => None,
            // A caller's own Edit Base Mesh item shows its Base Mesh.
            Purpose::Display { base_edit } => self.stack_view_on(base, base_edit),
            Purpose::Pick => self.stack_view_on(base, None),
        };
        let shown = shown_from(&self.scene, rigged, &self.mesh_stack, purpose);
        match view {
            Some(view) => view.apply(shown),
            None => shown,
        }
    }
    /// The scene as `purpose` sees it at `time` instead of the current
    /// time: the document posed there (keys, then rig and Mesh Stacks).
    /// Motion blur reads the scene across the shutter through this.
    /// Physics shows its current state at every time.
    pub fn evaluated_at(&self, time: crate::time_tick::Tick, purpose: Purpose) -> Scene {
        let mut posed = self.scene.clone();
        posed.time.current = time;
        crate::animation::pose(&mut posed, time);
        evaluate(&posed, &self.mesh_stack, &self.eval, time, purpose).into_owned()
    }
    /// The shown scene just before copy expansion. Picking reads the same
    /// point sources as the viewport, and destructive edits use current results.
    pub fn before_replicators(&self, purpose: Purpose) -> Cow<'_, Scene> {
        let rigged = pose_step(&self.scene, &self.eval, self.scene.time.current, purpose);
        before_replicators(&self.scene, rigged, &self.mesh_stack, purpose)
            .map_or(Cow::Borrowed(&self.scene), Cow::Owned)
    }

    /// The scene Mesh Stacks evaluate on for the view and renders: the
    /// document with the rig applied (constrained and skinned items'
    /// joints where they are posed now). Panels and selection that ask
    /// for a stack's result read it on this scene, through
    /// [`Self::stack_result`], so they share the view's cached result: a
    /// stack asked on the unposed document instead sees other inputs and
    /// runs again, and the two would take turns forever.
    pub fn stack_scene(&self) -> Cow<'_, Scene> {
        evaluate(
            &self.scene,
            &self.mesh_stack,
            &self.eval,
            self.scene.time.current,
            Purpose::Pick,
        )
    }
    /// Item `item`'s Mesh Stack result as the view shows it (see
    /// [`Self::stack_scene`]); `None` without a stack or before the first
    /// background result.
    pub fn stack_result(&self, item: u64) -> Option<crate::mesh_stack::Evaluated> {
        let scene = self.stack_scene();
        let item = scene.item(item)?;
        self.mesh_stack.result(&scene, item)
    }
    /// The scene with the rig applied at the current frame (drivers and
    /// rig pieces), without Mesh Stacks: what the Schematic's live values
    /// read (NG-137). Borrowed when nothing is rigged.
    pub fn posed(&self) -> Cow<'_, Scene> {
        match pose_step(
            &self.scene,
            &self.eval,
            self.scene.time.current,
            Purpose::Pick,
        ) {
            Some(s) => Cow::Owned(s),
            None => Cow::Borrowed(&self.scene),
        }
    }

    /// What the viewport draws: `None` when it is the document scene.
    pub fn evaluated_display(&self) -> Option<Scene> {
        if let Some(base) = self.unchanged_frame_edit_display() {
            return Some(
                evaluate(
                    base,
                    &self.mesh_stack,
                    &self.eval,
                    base.time.current,
                    Purpose::Display {
                        base_edit: self.base_edit,
                    },
                )
                .into_owned(),
            );
        }
        match self.evaluated(Purpose::Display {
            base_edit: self.base_edit,
        }) {
            Cow::Owned(s) => Some(s),
            Cow::Borrowed(_) => None,
        }
    }
    /// The preview of an open numeric tool that stands in for the whole
    /// scene until it is applied (Ellipsoid, Torus/Capsule/Arc/Tube...,
    /// Cone). Tools that edit the scene live (Cube, Sphere, Cylinder and
    /// the modelling tools) show their preview in `scene` itself.
    pub fn tool_preview_display(&self) -> Option<Scene> {
        let ok = |r: crate::Result<Option<Scene>>| r.ok().flatten();
        ok(self.ellipsoid_preview_scene())
            .or_else(|| ok(self.shape_preview_scene()))
            .or_else(|| ok(self.cone_preview_scene()))
    }
    /// Everything the viewport shows when it isn't the document scene: an
    /// open tool's preview, else the Mesh Stack result. Drawing and view
    /// framing (Frame All / Frame Selection) both read this, so framing
    /// always takes in what the active tool is previewing (Jason,
    /// 2026-11-21).
    pub fn shown_display(&self) -> Option<Scene> {
        self.tool_preview_display()
            .or_else(|| self.evaluated_display())
    }
}
