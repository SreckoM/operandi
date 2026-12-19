//! Inputs shared by the resident and projected paths while the view moves.
//! Indexes refer to the evaluated item list, which can differ from the document
//! for a tool preview, a simulation, or an Instancer's level of detail.
use crate::{Operandi, gpu_scene, view_display::Group};
use glam::DMat4;
use operandi_core::fxhash::{FxHashMap, FxHashSet};
use operandi_core::{PolygonRepresentation, Scene};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};

/// A number no other call returned: what the views work out from the items
/// carries one, so a later frame can tell it is still the same.
pub(super) fn next_generation() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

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

#[derive(Default)]
pub(crate) struct OrbitItems {
    key: Option<ViewKey>,
    /// New whenever the lists below or an item's placement may have
    /// changed; the view's sets built from them follow it
    /// (view_item_sets.rs `ViewSets`).
    pub(super) generation: u64,
    poses: Option<operandi_core::physics_items::PhysicsPoses>,
    /// The document's items the lists were made for.
    document: Option<operandi_core::stamped_items::StampedItems>,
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
    pub resident: FxHashSet<u64>,
    /// Resident meshes big enough for a space of their own
    /// (gpu_scene.rs `OWN_SPACE_POLYGONS`).
    pub big: Vec<usize>,
    /// Shown items with a look that the graphics card doesn't hold: the
    /// projected path's. With thousands of copies on the card, asking each
    /// of them every frame was a sixth of an orbit frame.
    pub projected: Vec<usize>,
    pub muscles: Vec<usize>,
    /// The views' sets, made from these lists (taken while a view draws).
    pub(super) sets: super::view_item_sets::ViewSets,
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
            self.matrices.get_mut().clear();
            self.generation = next_generation();
            self.poses = Some(scene.physics_poses.clone());
            self.pivots.clone_from(&scene.animation.rig.pivots);
        }
        if self.key.as_ref() == Some(&key) {
            return;
        }
        let only_moved = self.only_moved(&key, document);
        self.document = Some(document.items.clone());
        self.key = Some(key);
        if only_moved {
            return;
        }
        crate::view::copy_walks::note(scene.items.len());
        self.generation = next_generation();
        self.matrices.get_mut().clear();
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
        self.big.clear();
        self.projected.clear();
        self.muscles.clear();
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
                if item.mesh.polygon_count() >= gpu_scene::OWN_SPACE_POLYGONS {
                    self.big.push(index);
                }
            }
            if resident && (!held || gpu_scene::hidden_whole(item)) {
                self.park_candidates.push(index);
            }
            if operandi_core::muscle::is_muscle(item) {
                self.muscles.push(index);
            }
            // The projected path uses the document's look. Generated copies
            // have none, including copies that draw through an instance batch.
            if !item.visible
                || self.hidden.contains(&item.id)
                || !self.look_groups.contains_key(&item.id)
            {
                continue;
            }
            if !held && !app.show_meshes_hides(item) {
                self.projected.push(index);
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

    pub(super) fn look(&self, id: u64) -> Option<Group> {
        self.looks[usize::from(*self.look_groups.get(&id)?)]
    }

    /// A drag of an Instancer gives the view the same items again and what
    /// to carry them by (`Scene::carried`, which `matrix` adds). The document
    /// then differs by transforms alone, and no list here reads those.
    fn only_moved(&self, key: &ViewKey, document: &Scene) -> bool {
        let (Some(old), Some(items)) = (&self.key, &self.document) else {
            return false;
        };
        let same = ViewKey {
            document: key.document,
            revision: key.revision,
            also: old.also.clone(),
            ..*old
        };
        old.document != key.document && same == *key && document.items.moved_since(items).is_some()
    }

    /// Where shown item `id` is now.
    pub(super) fn matrix(&self, scene: &Scene, id: u64) -> Option<DMat4> {
        let kept = self.kept_matrix(scene, id)?;
        Some(scene.carried.of(id).map_or(kept, |step| step * kept))
    }

    /// Where the kept items put `id`, before a drag carries it along: what
    /// lists built once for many copies are made from.
    pub(super) fn kept_matrix(&self, scene: &Scene, id: u64) -> Option<DMat4> {
        // Lazy so batching 30,000 copies or hiding an item doesn't walk its
        // hierarchy. Invalid hierarchies are remembered too.
        *self.matrices.borrow_mut().entry(id).or_insert_with(|| {
            #[cfg(test)]
            self.placements_built.set(self.placements_built.get() + 1);
            scene.kept_world_matrix(id).ok()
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
        let built = app.resident_cache.orbit_items.placements_built.get();
        assert!(built > 0);
        assert!(
            app.resident_cache
                .orbit_items
                .matrices
                .borrow()
                .contains_key(&id)
        );
        app.camera.yaw += 0.25;
        frame(&mut app);
        assert_eq!(app.resident_cache.orbit_items.placements_built.get(), built);
        app.editor.scene.item_mut(id).unwrap().transform.translation = DVec3::X;
        frame(&mut app);
        let saved = &app.resident_cache.orbit_items;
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
        let before = saved.generation;
        app.editor.scene.physics_poses = PhysicsPoses::new([(parent, moved)].into());
        saved.prepare(&app, &app.editor.scene, None, true);
        assert_eq!(saved.matrix(&app.editor.scene, child), Some(moved));
        assert_ne!(saved.generation, before, "the box lists follow a pose");
        let posed = saved.generation;
        saved.prepare(&app, &app.editor.scene, None, true);
        assert_eq!(saved.generation, posed);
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
        assert!(saved.projected.is_empty(), "the card draws it");
        saved.prepare(&app, &app.editor.scene, Some(id), true);
        let index = app.editor.scene.item_index(id).unwrap();
        assert_eq!(saved.projected, [index], "a primitive tool draws it");
        saved.prepare(&app, &app.editor.scene, None, false);
        assert!(saved.projected.contains(&index), "no card");
        saved.prepare(&app, &app.editor.scene, None, true);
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
