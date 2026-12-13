//! Inputs shared by the resident and projected paths while the view moves.
//! Indexes refer to the evaluated item list, which can differ from the document
//! for a tool preview, a simulation, or an Instancer's level of detail.
use crate::{Operandi, gpu_scene, view_display::Group};
use glam::DMat4;
use operandi_core::fxhash::{FxHashMap, FxHashSet};
use operandi_core::{PolygonRepresentation, Scene};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

#[derive(PartialEq)]
struct ViewKey {
    shown: u64,
    document: u64,
    revision: u64,
    time: i64,
    meshes: bool,
    resident: bool,
    live: Option<u64>,
    selected: Option<u64>,
    also: operandi_core::SharedList<u64>,
    remembered: Option<u64>,
}

/// A layout can draw differently styled views in the same pass. Keep their
/// last plans independently and release views that have stopped drawing.
#[derive(Default)]
pub(crate) struct OrbitViews(BTreeMap<u32, (u64, OrbitItems)>);

impl OrbitViews {
    pub(super) fn take(&mut self, view: u32, pass: u64) -> OrbitItems {
        self.0
            .retain(|_, (last, _)| *last >= pass.saturating_sub(1));
        self.0
            .remove(&view)
            .map(|(_, items)| items)
            .unwrap_or_default()
    }

    pub(super) fn keep(&mut self, view: u32, pass: u64, items: OrbitItems) {
        self.0.insert(view, (pass, items));
    }

    #[cfg(test)]
    pub(super) fn get(&self, view: u32) -> &OrbitItems {
        &self.0[&view].1
    }
}

#[derive(Default)]
pub(crate) struct OrbitItems {
    key: Option<ViewKey>,
    #[cfg(test)]
    pub(super) resolutions: std::cell::Cell<u64>,
    pub(super) settled: RefCell<super::view_world::SettledRows>,
    pub(super) world: RefCell<Option<super::world_items::Saved>>,
    poses: Option<operandi_core::physics_items::PhysicsPoses>,
    pivots: BTreeMap<u64, operandi_core::rig::Pivot>,
    #[cfg(test)]
    placements_built: std::cell::Cell<u64>,
    matrices: RefCell<FxHashMap<u64, Option<DMat4>>>,
    look_groups: FxHashMap<u64, bool>,
    looks: [Option<Group>; 2],
    pub active: FxHashSet<u64>,
    pub hidden: BTreeSet<u64>,
    pub lines: Vec<(usize, Vec<usize>)>,
    pub smooth: Vec<usize>,
    pub resident: BTreeSet<u64>,
    pub park_candidates: Vec<usize>,
}

impl OrbitItems {
    pub(super) fn prepare(
        &mut self,
        app: &Operandi,
        scene: &Scene,
        live: Option<u64>,
        resident: bool,
    ) {
        let document = &app.editor.scene;
        // The two effective groups are view- and selection-dependent. Reading
        // them once per view also handles different looks in adjacent views.
        self.looks = app.projected_looks();
        let key = ViewKey {
            shown: scene.items.stamp(),
            document: document.items.stamp(),
            revision: app.editor.revision,
            time: scene.time.current.0,
            meshes: app.display.settings.drawing.meshes,
            resident,
            live,
            selected: document.selection.item,
            also: document.selection.also.clone(),
            remembered: document.last_mesh.0,
        };
        // Physics and rig pivots can move an entire branch without mutating
        // the item list, even twice at the same animation time.
        if self
            .poses
            .iter()
            .flat_map(|poses| poses.iter())
            .ne(scene.physics_poses.iter())
            || self.pivots != scene.animation.rig.pivots
        {
            self.invalidate_world();
            self.poses = Some(scene.physics_poses.clone());
            self.pivots.clone_from(&scene.animation.rig.pivots);
        }
        if self.key.as_ref() == Some(&key) {
            return;
        }
        self.key = Some(key);
        self.invalidate_world();
        self.active = document.active_item_set();
        self.hidden = scene.display_hidden();
        self.look_groups = document
            .items
            .iter()
            .filter(|i| !app.show_meshes_hides(i))
            .map(|i| (i.id, self.active.contains(&i.id)))
            .collect();
        self.resident.clear();
        self.park_candidates.clear();
        self.lines.clear();
        self.smooth.clear();
        for (index, item) in scene.items.iter().enumerate() {
            let held = resident
                && item.visible
                && !self.hidden.contains(&item.id)
                && !app.show_meshes_hides(item)
                && live != Some(item.id);
            if held {
                self.resident.insert(item.id);
                if operandi_core::subdivision::slot_has_smooth(&item.mesh) {
                    self.smooth.push(index);
                }
            }
            if resident && (!held || gpu_scene::hidden_whole(item)) {
                self.park_candidates.push(index);
            }
            // The projected path uses the document's look. Generated copies
            // have none, including copies that draw through an instance batch.
            if !item.visible
                || self.hidden.contains(&item.id)
                || !self.look_groups.contains_key(&item.id)
            {
                continue;
            }
            let mesh = item.mesh.read();
            let lines: Vec<_> = mesh
                .as_read()
                .attributes()
                .representations
                .iter()
                .take(item.mesh.polygon_count())
                .enumerate()
                .filter_map(|(face, kind)| {
                    matches!(kind, PolygonRepresentation::Polyline { .. }).then_some(face)
                })
                .collect();
            if !lines.is_empty() {
                self.lines.push((index, lines));
            }
        }
    }

    fn invalidate_world(&mut self) {
        self.matrices.get_mut().clear();
        self.world.get_mut().take();
        self.settled.get_mut().clear();
    }

    pub(super) fn look(&self, id: u64) -> Option<Group> {
        self.looks[usize::from(*self.look_groups.get(&id)?)]
    }

    pub(super) fn matrix(&self, scene: &Scene, id: u64) -> Option<DMat4> {
        // Lazy so batching 30,000 copies or hiding an item doesn't walk its
        // hierarchy. Invalid hierarchies are remembered too.
        *self.matrices.borrow_mut().entry(id).or_insert_with(|| {
            #[cfg(test)]
            self.placements_built.set(self.placements_built.get() + 1);
            scene.world_matrix(id).ok()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;
    use operandi_core::{Mesh, physics_items::PhysicsPoses};

    #[test]
    fn orbit_items_world_and_projected_lines_share_one_placement_across_frames() {
        let mut app = Operandi::empty();
        app.editor.scene.new_mesh().unwrap();
        let item = app.editor.scene.active_mut().unwrap();
        let id = item.id;
        let mut mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 0).unwrap();
        mesh.attributes
            .representations
            .push(PolygonRepresentation::Polyline {
                closed: true,
                curve: Default::default(),
            });
        item.mesh = mesh.into();
        app.force_resident = true;
        let ctx = eframe::egui::Context::default();
        crate::theme::install(&ctx);
        let frame = |a: &mut Operandi| {
            crate::tests::draw(a, &ctx, eframe::egui::vec2(1000., 700.), vec![]);
        };
        frame(&mut app);
        let built = app
            .resident_cache
            .orbit_views
            .get(app.drawing_view)
            .placements_built
            .get();
        assert!(built > 0);
        assert!(
            app.resident_cache
                .orbit_views
                .get(app.drawing_view)
                .matrices
                .borrow()
                .contains_key(&id)
        );
        let resolutions = app
            .resident_cache
            .orbit_views
            .get(app.drawing_view)
            .resolutions
            .get();
        assert!(resolutions > 0);
        app.camera.yaw += 0.25;
        frame(&mut app);
        assert_eq!(
            app.resident_cache
                .orbit_views
                .get(app.drawing_view)
                .placements_built
                .get(),
            built
        );
        assert_eq!(
            app.resident_cache
                .orbit_views
                .get(app.drawing_view)
                .resolutions
                .get(),
            resolutions
        );
        app.editor.scene.item_mut(id).unwrap().transform.translation = DVec3::X;
        frame(&mut app);
        let saved = app.resident_cache.orbit_views.get(app.drawing_view);
        assert!(saved.placements_built.get() > built);
        assert_eq!(
            saved.matrices.borrow()[&id],
            Some(DMat4::from_translation(DVec3::X))
        );
    }

    #[test]
    fn orbit_items_reuse_placements_until_scene_or_time_changes() {
        let mut app = Operandi::empty();
        let scene = &mut app.editor.scene;
        scene.new_mesh().unwrap();
        let parent = scene.active().unwrap().id;
        scene.new_mesh().unwrap();
        let child = scene.active().unwrap().id;
        scene.item_mut(child).unwrap().parent = Some(parent);
        let mut saved = OrbitItems::default();
        saved.prepare(&app, &app.editor.scene, None, true);
        assert_eq!(
            saved.matrix(&app.editor.scene, child),
            Some(DMat4::IDENTITY)
        );
        app.camera.yaw += 1.;
        saved.prepare(&app, &app.editor.scene, None, true);
        assert!(saved.matrices.borrow().contains_key(&child));

        app.editor
            .scene
            .item_mut(parent)
            .unwrap()
            .transform
            .translation = DVec3::X;
        saved.prepare(&app, &app.editor.scene, None, true);
        assert_eq!(
            saved.matrix(&app.editor.scene, child),
            Some(DMat4::from_translation(DVec3::X))
        );
        app.editor.scene.time.current.0 += 1;
        saved.prepare(&app, &app.editor.scene, None, true);
        assert!(saved.matrices.borrow().is_empty());
        // Simulation can also replace poses without touching items or time.
        let moved = DMat4::from_translation(DVec3::Y);
        app.editor.scene.physics_poses = PhysicsPoses::new([(parent, moved)].into());
        saved.prepare(&app, &app.editor.scene, None, true);
        assert_eq!(saved.matrix(&app.editor.scene, child), Some(moved));
        app.editor.scene.physics_poses = Default::default();
        saved.prepare(&app, &app.editor.scene, None, true);
        assert_eq!(
            saved.matrix(&app.editor.scene, child),
            Some(DMat4::from_translation(DVec3::X))
        );
        app.editor.scene.items.retain(|i| i.id != parent);
        saved.prepare(&app, &app.editor.scene, None, true);
        assert_eq!(saved.matrix(&app.editor.scene, child), None);
    }

    #[test]
    fn orbit_items_follow_selection_looks_and_evaluated_line_edits() {
        let mut app = Operandi::empty();
        app.editor.scene.new_mesh().unwrap();
        let id = app.editor.scene.active().unwrap().id;
        let mut saved = OrbitItems::default();
        app.display.settings.drawing.inactive_invisible = true;
        saved.prepare(&app, &app.editor.scene, None, true);
        assert!(saved.look(id).is_some());
        app.editor.scene.select_item(None);
        app.editor.scene.last_mesh.0 = None;
        saved.prepare(&app, &app.editor.scene, None, true);
        assert!(saved.look(id).is_none());
        app.display.settings.drawing.inactive_invisible = false;
        saved.prepare(&app, &app.editor.scene, None, true);
        assert!(saved.look(id).is_some());
        assert!(saved.lines.is_empty());
        let mut evaluated = app.editor.scene.clone();
        let mut mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 0).unwrap();
        mesh.attributes
            .representations
            .push(PolygonRepresentation::Polyline {
                closed: false,
                curve: Default::default(),
            });
        evaluated.item_mut(id).unwrap().mesh = mesh.into();
        saved.prepare(&app, &evaluated, None, true);
        assert_eq!(saved.lines, [(evaluated.item_index(id).unwrap(), vec![0])]);
        app.editor.scene.items.retain(|i| i.id != id);
        saved.prepare(&app, &evaluated, None, true);
        assert!(saved.look(id).is_none());
        assert!(saved.lines.is_empty());
    }
}
