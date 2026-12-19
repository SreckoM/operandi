//! The item sets a view frame works out before it draws (view_ui.rs):
//! which items draw as boxes, which Instancer copies draw by instancing,
//! which items the graphics card keeps, and the muscles' wire colours.
use super::*;
use operandi_core::fxhash::FxHashSet;
use std::collections::{BTreeMap, BTreeSet};

impl Operandi {
    /// The items `scene` draws as wire boxes in this view: graphics memory
    /// stand-ins (gpu_memory.rs), with Bounding Box Threshold near the
    /// memory budget while the view is navigated, copies of an Instancer
    /// this view doesn't shade (G8 RP-3) and copies past their Instancer's
    /// viewport detail distance (`lod_boxes`, RP2-Q11).
    pub(super) fn boxed_items(
        &self,
        scene: &operandi_core::Scene,
        lod_boxes: Option<&BTreeSet<u64>>,
        over_cap: bool,
    ) -> FxHashSet<u64> {
        scene
            .items
            .iter()
            .map(|i| i.id)
            .filter(|id| {
                self.gpu_memory.unloaded(*id)
                    || (over_cap && self.draws_as_box(*id, true))
                    // A boxed copy's mesh is already the box's twelve
                    // lines (`boxed_replicas`), which the graphics card's
                    // shaded pass has no triangles for, so it goes through
                    // the box strokes.
                    || self.replica_boxed(*id)
                    || lod_boxes.is_some_and(|b| b.contains(id))
            })
            .collect()
    }

    /// Whether Bounding Box Threshold boxes items now: near the graphics
    /// memory budget, while the view is navigated.
    fn boxes_over_cap(&self) -> bool {
        self.gpu_memory.pressed()
            && self.viewport_preferences.box_threshold
                != crate::settings::viewport_preferences::BoxThreshold::None
            && matches!(
                self.navigation.as_ref().map(|g| &g.kind),
                Some(input::GestureKind::Navigate(_))
            )
    }

    /// Whether this view draws shaded Instancer copies by instancing
    /// (instance_batches.rs): some may be shaded, in a solid inactive look.
    /// With every copy a box there is nothing to gather.
    fn instances_copies(&self, orbit: &orbit_items::OrbitItems) -> bool {
        use crate::view::view_display::ReplicatorDisplay;
        let mode = self.editor.inferred_mode();
        let mode = mode.unwrap_or(self.editor.scene.selection.mode);
        let display = &self.display;
        !orbit.resident.is_empty()
            && !instance_batches::off()
            && display.settings.drawing.replicators != ReplicatorDisplay::None
            && display.group(false).is_some()
            && !crate::graphics::gpu::Look::pair(display, mode)[1].see_through()
    }

    /// MU-41: muscles draw as wire only, always in their own Draw Options
    /// colour (CP-D07; a new muscle gets a red), brighter while selected.
    /// Only a muscle with no colour of its own uses the view's wire colours.
    pub(super) fn muscle_wires(
        &self,
        scene: &operandi_core::Scene,
        orbit: &orbit_items::OrbitItems,
    ) -> BTreeMap<u64, Color32> {
        let muscles = orbit.muscles.iter().map(|&i| &scene.items[i]);
        muscles
            .map(|i| {
                let color = muscle_wire_color(
                    crate::items::item_extras_ui::draw_options_color(i),
                    self.editor.scene.selection.has_item(i.id),
                    || self.plain_wire_as(orbit.active.contains(&i.id)),
                );
                (i.id, color)
            })
            .collect()
    }
}

/// What a view's sets (`ViewSets`) depend on besides the items.
#[derive(Clone, PartialEq)]
struct SetsKey {
    /// The items, their placements and the selection
    /// (orbit_items.rs `generation`).
    items: u64,
    replicators: crate::view::view_display::ReplicatorDisplay,
    /// Whether this view draws shaded copies by instancing.
    instancing: bool,
    /// How many batches were found unfit for instancing (it only grows).
    refused: usize,
    /// Items left off the graphics card: to save its memory, and by hand.
    stand_ins: BTreeSet<u64>,
    unloads: BTreeSet<u64>,
}

/// The item sets of a view's graphics-card frame. They follow the items,
/// not the camera, so an orbiting view keeps the last frame's: with 88,000
/// Instancer copies, building them and asking them about every copy took
/// most of an orbit frame.
#[derive(Default)]
pub(crate) struct ViewSets {
    key: Option<SetsKey>,
    /// New with every build (replica_boxes.rs replays by it).
    pub id: u64,
    /// Items that draw as their bounding box (`Operandi::boxed_items`).
    pub boxed: FxHashSet<u64>,
    /// The Instancer copies drawn by instancing, and their batches.
    pub instanced: instance_batches::Gathered,
    /// The items the graphics card keeps for this view: the shown ones but
    /// graphics memory stand-ins and the copies a batch draws, and the
    /// batches.
    pub held: FxHashSet<u64>,
    /// Resident items with something to draw that no batch and no box
    /// list draws: the only ones a frame walks one by one.
    pub walk: Vec<usize>,
    /// Boxed Instancer copies, drawn from their Instancer's box list.
    pub box_copies: Vec<usize>,
    #[cfg(test)]
    pub builds: u64,
}

impl ViewSets {
    /// Readies the sets for this frame: as they were unless the items or
    /// what the view does with them changed. Boxes that follow the camera
    /// (`lod_boxes`, Bounding Box Threshold) are worked out every frame.
    pub(super) fn prepare(
        &mut self,
        app: &Operandi,
        batches: &mut instance_batches::InstanceBatches,
        scene: &operandi_core::Scene,
        orbit: &orbit_items::OrbitItems,
        lod_boxes: Option<&BTreeSet<u64>>,
    ) {
        let instancing = app.instances_copies(orbit);
        let over_cap = app.boxes_over_cap();
        let key = (!over_cap && lod_boxes.is_none()).then(|| SetsKey {
            items: orbit.generation,
            replicators: app.display.settings.drawing.replicators,
            instancing,
            refused: batches.refused.len(),
            stand_ins: app.gpu_memory.stand_ins.clone(),
            unloads: app.gpu_memory.manual_unloads.clone(),
        });
        if key.is_some() && key == self.key {
            return;
        }
        crate::view::copy_walks::note(scene.items.len());
        self.key = key;
        self.id = orbit_items::next_generation();
        #[cfg(test)]
        {
            self.builds += 1;
        }
        let resident = &orbit.resident;
        self.boxed = app.boxed_items(scene, lod_boxes, over_cap);
        self.instanced = if instancing {
            batches.gather(scene, |i| {
                resident.contains(&i.id) && !self.boxed.contains(&i.id)
            })
        } else {
            Default::default()
        };
        let members = &self.instanced.members;
        self.held.clear();
        self.held.extend(
            resident
                .iter()
                .copied()
                .filter(|id| !app.gpu_memory.stand_ins.contains(id) && !members.contains(id))
                .chain(self.instanced.ids()),
        );
        self.walk.clear();
        self.box_copies.clear();
        for (index, item) in scene.items.iter().enumerate() {
            // A mesh with every polygon hidden draws nothing and builds
            // nothing: what it had built stays parked for Unhide
            // (gpu_scene.rs `Resident::park`).
            if !resident.contains(&item.id)
                || members.contains(&item.id)
                || crate::gpu_scene::hidden_whole(item)
            {
                continue;
            }
            let copy = operandi_core::replicator::copy_replicator(item.id).is_some();
            if copy && self.boxed.contains(&item.id) {
                self.box_copies.push(index);
            } else {
                self.walk.push(index);
            }
        }
    }
}

/// What the views keep across frames for drawing Instancers: the box
/// lists and the instancing batches. It lives in egui's memory (taken for
/// a frame and put back), like the orbit throw's samples, so the app's
/// start-up list of fields doesn't grow.
#[derive(Clone, Default)]
pub(super) struct InstancerDraw {
    pub boxes: replica_boxes::ReplicaBoxes,
    pub batches: instance_batches::InstanceBatches,
}

impl InstancerDraw {
    fn id() -> egui::Id {
        egui::Id::new("operandi-instancer-draw")
    }
    /// This frame's: what earlier frames kept, or new.
    pub(super) fn take(ctx: &egui::Context) -> Self {
        ctx.data_mut(|d| d.remove_temp::<Self>(Self::id()))
            .unwrap_or_default()
    }
    /// Kept for the next frame.
    pub(super) fn keep(self, ctx: &egui::Context) {
        ctx.data_mut(|d| d.insert_temp(Self::id(), self));
    }
}

/// Forgets the box lists and instance batches of Instancers no longer in
/// `scene`, here and on the graphics card.
pub(super) fn retain_instancer_lists(
    scene: &operandi_core::Scene,
    InstancerDraw { boxes, batches }: &mut InstancerDraw,
    gpu: &mut crate::graphics::gpu::ViewportGpu,
) {
    let reps: BTreeSet<u64> = scene
        .items
        .iter()
        .filter(|i| i.replicator.is_some())
        .map(|i| i.id)
        .collect();
    boxes.retain(&reps);
    gpu.retain_replica_boxes(&boxes.ids());
    batches.retain(&reps);
    gpu.retain_instance_lists(&batches.ids());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::view_display::ReplicatorDisplay;
    use operandi_core::item_list::AddItemKind;
    use operandi_core::replicator::{Replicator, copy_replicator};

    const COPIES: usize = 5;

    /// A mesh, and an Instancer copying it onto `COPIES` points, drawn with
    /// the resident path. Returns the app, the mesh and the Instancer.
    fn instancer() -> (Operandi, u64, u64) {
        let mut app = crate::tests::box_app();
        app.force_resident = true;
        let mesh = app.editor.scene.active().unwrap().id;
        app.run(Command::NewMesh);
        let cloud = app.editor.scene.active().unwrap().id;
        app.editor.scene.item_mut(cloud).unwrap().mesh = operandi_core::Mesh {
            vertices: (0..COPIES)
                .map(|k| DVec3::new(k as f64 * 3., 0., 0.))
                .collect(),
            ..Default::default()
        }
        .into();
        app.run(Command::AddItem(AddItemKind::Replicator));
        let rep = app.editor.scene.selection.item.unwrap();
        app.run(Command::SetReplicator {
            item: rep,
            settings: Box::new(Replicator {
                point_source: cloud,
                prototype: mesh,
                ..Default::default()
            }),
        });
        app.run(Command::SelectItem(None));
        (app, mesh, rep)
    }

    /// A view's lists and sets over the scene it shows. The scene is worked
    /// out on request, not each frame: the evaluation's memos are shared by
    /// every test running now, so a frame could get an equal, new list.
    struct Shown {
        scene: operandi_core::Scene,
        orbit: orbit_items::OrbitItems,
        batches: instance_batches::InstanceBatches,
    }

    impl Shown {
        fn new(app: &Operandi) -> Self {
            let mut shown = Self {
                scene: evaluated(app),
                orbit: Default::default(),
                batches: Default::default(),
            };
            shown.frame(app);
            shown
        }

        /// Readies a frame and returns how often the sets have been built.
        fn frame(&mut self, app: &Operandi) -> u64 {
            self.orbit.prepare(app, &self.scene, None, true);
            let mut sets = std::mem::take(&mut self.orbit.sets);
            sets.prepare(app, &mut self.batches, &self.scene, &self.orbit, None);
            self.orbit.sets = sets;
            self.orbit.sets.builds
        }

        /// How many copies are boxes, in a batch, and walked one by one.
        fn copies(&self) -> [usize; 3] {
            let sets = &self.orbit.sets;
            let alone = sets.walk.iter().map(|&i| self.scene.items[i].id);
            let alone = alone.filter(|id| copy_replicator(*id).is_some());
            let batched = sets.instanced.members.len();
            [sets.box_copies.len(), batched, alone.count()]
        }

        /// After an edit: the sets are built again, as a new view would
        /// build them, and an orbit then keeps them.
        fn follows(&mut self, app: &mut Operandi, what: &str, expected: [usize; 3]) {
            let before = self.orbit.sets.builds;
            let built = self.frame(app);
            assert!(built > before, "{what} builds the sets");
            assert_eq!(self.copies(), expected, "{what}");
            let mut fresh = Self {
                scene: self.scene.clone(),
                orbit: Default::default(),
                batches: Default::default(),
            };
            fresh.frame(app);
            let (kept, new) = (&self.orbit.sets, &fresh.orbit.sets);
            assert_eq!(kept.boxed, new.boxed, "boxed after {what}");
            assert_eq!(kept.held, new.held, "held after {what}");
            assert_eq!(kept.walk, new.walk, "walk after {what}");
            assert_eq!(kept.box_copies, new.box_copies, "copies after {what}");
            for _ in 0..3 {
                app.camera.yaw += 0.1;
                assert_eq!(self.frame(app), built, "an orbit after {what}");
            }
        }
    }

    /// The scene `app`'s view shows, as `view_scene_snapshots` makes it.
    fn evaluated(app: &Operandi) -> operandi_core::Scene {
        let purpose = operandi_core::evaluate::Purpose::Display { base_edit: None };
        let scene = app.editor.evaluated(purpose).into_owned();
        app.boxed_replicas(&scene).unwrap_or(scene)
    }

    #[test]
    fn view_sets_survive_an_orbit_and_follow_edits() {
        let (mut app, mesh, rep) = instancer();
        let mut shown = Shown::new(&app);
        assert_eq!(shown.copies(), [COPIES, 0, 0]);
        type Edit = fn(&mut Operandi, u64, u64);
        let edits: [(&str, Edit, [usize; 3]); 6] = [
            (
                "a moved prototype",
                |a, mesh, _| {
                    a.editor.scene.item_mut(mesh).unwrap().transform.translation = DVec3::Y;
                },
                [COPIES, 0, 0],
            ),
            (
                "a time change",
                |a, _, _| a.editor.scene.time.current.0 += 1,
                [COPIES, 0, 0],
            ),
            (
                "a selection",
                |a, mesh, _| a.run(Command::SelectItem(Some(mesh))),
                [COPIES, 0, 0],
            ),
            (
                "hiding the Instancer",
                |a, _, rep| a.editor.scene.item_mut(rep).unwrap().visible = false,
                [0, 0, 0],
            ),
            (
                "showing it",
                |a, _, rep| a.editor.scene.item_mut(rep).unwrap().visible = true,
                [COPIES, 0, 0],
            ),
            (
                "deleting it",
                |a, _, rep| a.editor.scene.items.retain(|i| i.id != rep),
                [0, 0, 0],
            ),
        ];
        for (what, edit, expected) in edits {
            edit(&mut app, mesh, rep);
            shown.scene = evaluated(&app);
            shown.follows(&mut app, what, expected);
        }
    }

    /// Moving the Instancer carries the copies: no list is made again, and
    /// every copy's matrix follows.
    #[test]
    fn a_moved_instancer_keeps_the_view_sets() {
        // Evaluations are memoized per thread-shared slot, so another
        // test's scene can come between two frames; the second look then
        // finds the copies kept.
        let (mut app, _, rep) = instancer();
        let mut shown = Shown::new(&app);
        let kept = (0..20).any(|step| {
            shown.scene = evaluated(&app);
            let built = shown.frame(&app);
            let t = &mut app.editor.scene.item_mut(rep).unwrap().transform;
            t.translation.y = f64::from(step) + 1.;
            shown.scene = evaluated(&app);
            let same = shown.frame(&app) == built;
            for item in shown.scene.items.iter() {
                let Some(m) = shown.orbit.matrix(&shown.scene, item.id) else {
                    continue;
                };
                assert_eq!(Some(m), shown.scene.world_matrix(item.id).ok());
                if copy_replicator(item.id).is_some() {
                    assert_eq!(m.w_axis.y, f64::from(step) + 1.);
                }
            }
            same
        });
        assert!(kept, "the copies are carried along");
    }

    /// The view's own choices: shading the copies, shading the selected
    /// Instancer's, and leaving an item off the graphics card.
    #[test]
    fn view_sets_follow_the_view_and_memory() {
        let (mut app, mesh, rep) = instancer();
        let mut shown = Shown::new(&app);
        app.display.settings.drawing.replicators = ReplicatorDisplay::All;
        shown.scene = evaluated(&app);
        shown.follows(&mut app, "All", [0, COPIES, 0]);

        app.display.settings.drawing.replicators = ReplicatorDisplay::Selected;
        shown.scene = evaluated(&app);
        shown.follows(&mut app, "Selected", [COPIES, 0, 0]);
        app.run(Command::SelectItem(Some(rep)));
        shown.scene = evaluated(&app);
        shown.follows(&mut app, "selecting", [0, COPIES, 0]);

        // Found unfit for instancing: the copies draw one by one.
        let batch = shown.orbit.sets.instanced.batches[0].list.id;
        shown.batches.refused.insert(batch);
        shown.frame(&app);
        assert_eq!(shown.copies(), [0, 0, COPIES]);

        assert!(shown.orbit.sets.held.contains(&mesh));
        app.gpu_memory.stand_ins.insert(mesh);
        shown.frame(&app);
        let sets = &shown.orbit.sets;
        assert!(sets.boxed.contains(&mesh) && !sets.held.contains(&mesh));
    }
}
