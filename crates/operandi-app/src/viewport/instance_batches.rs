//! Which Instancer copies a view draws by instancing (issue #790), and
//! their batches: per Instancer and prototype mesh, one item standing for
//! the prototype (its geometry built once, in its own space) and the
//! copies' placements (graphics/instance_draw.rs draws them in one call
//! per pass).
//!
//! A copy is drawn this way when it is a plain shaded mesh in the
//! inactive look: shown, not boxed, not being drawn by a primitive tool,
//! with no subdivision surface. The rest draw one by one as before: copies
//! in a see-through inactive look (Transparency Overrides), and the
//! batches whose geometry the instanced pipelines can't draw (see-through
//! or cut-out materials, a wire kept per stroke without its point table);
//! those batches are `refused` for good.
use crate::graphics::instance_draw::InstanceList;
use glam::DMat4;
use operandi_core::fxhash::{FxHashMap, FxHashSet, FxHasher};
use operandi_core::{Item, Scene};
use std::hash::Hasher;
use std::sync::Arc;

/// Batch ids: above every document item's and copy's id (copies count
/// from 1 << 62, replicator.rs `COPY_BASE`).
const BATCH_BASE: u64 = 1 << 63;

thread_local! {
    /// Tests: every copy drawn one by one, as before instancing.
    pub(crate) static OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// One batch: the item standing for its prototype and its copies.
pub(crate) struct Batch {
    /// The prototype's geometry: the first copy at the origin, with the
    /// batch's id.
    pub item: Item,
    pub list: InstanceList,
}

/// What one gathering found, for one frame of one view.
#[derive(Default)]
pub(crate) struct Gathered {
    pub batches: Vec<Batch>,
    /// The copies the batches draw (the view leaves them out of its item
    /// walk).
    pub members: FxHashSet<u64>,
}

impl Gathered {
    /// The batches' ids (kept on the graphics card with the items).
    pub(crate) fn ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.batches.iter().map(|b| b.list.id)
    }
}

/// The batches across frames: each batch's copies' placements, made
/// again only when its copies or the scene change.
#[derive(Clone, Default)]
pub(crate) struct InstanceBatches {
    /// Per batch: its Instancer, the key its placements were made for,
    /// and them.
    made: FxHashMap<u64, (u64, u64, InstanceList)>,
    /// Batches drawn one copy at a time (see the module comment).
    pub refused: FxHashSet<u64>,
    /// The copies that could be batched, for the scene stamp they were
    /// found for: (index, Instancer, batch id). Walking 20,000 items and
    /// their meshes every frame cost a tenth of an orbit frame.
    candidates: Option<(u64, Vec<Candidate>)>,
}

impl InstanceBatches {
    /// The batches of `scene`'s copies that `draws` lets through.
    pub(crate) fn gather(&mut self, scene: &Scene, draws: impl Fn(&Item) -> bool) -> Gathered {
        if OFF.with(std::cell::Cell::get) {
            return Gathered::default();
        }
        let stamp = scene.items.stamp();
        if self.candidates.as_ref().is_none_or(|(s, _)| *s != stamp) {
            self.candidates = Some((stamp, candidates(scene)));
        }
        let candidates = self.candidates.as_ref().map(|(_, c)| c.as_slice());
        // (Instancer, prototype mesh) → batch id, member indexes and a
        // hash of the members.
        let mut groups: FxHashMap<u64, Group> = Default::default();
        for &(n, rep, id) in candidates.unwrap_or_default() {
            let item = &scene.items[n];
            if self.refused.contains(&id) || !draws(item) {
                continue;
            }
            let group = groups.entry(id).or_default();
            group.owner = rep;
            let matrix = scene.world_matrix(item.id).ok();
            group.members.push((n, matrix));
            group.hash.write_u64(item.id);
            // Physics and rig pivots may move a copy without touching its item stamp.
            if let Some(matrix) = matrix {
                for value in matrix.to_cols_array() {
                    group.hash.write_u64(value.to_bits());
                }
            }
        }
        let mut out = Gathered::default();
        let mut ids: Vec<u64> = groups.keys().copied().collect();
        ids.sort_unstable();
        for id in ids {
            let Group {
                owner: rep,
                members,
                hash,
            } = groups.remove(&id).unwrap_or_default();
            let key = hash.finish() ^ stamp.rotate_left(29);
            let list = match self.made.get(&id) {
                Some((_, k, list)) if *k == key => list.clone(),
                _ => {
                    let list = placements(scene, id, key, &members);
                    self.made.insert(id, (rep, key, list.clone()));
                    list
                }
            };
            let mut item = scene.items[members[0].0].clone();
            item.id = id;
            item.parent = None;
            item.transform = Default::default();
            out.members
                .extend(members.iter().map(|&(n, _)| scene.items[n].id));
            out.batches.push(Batch { item, list });
        }
        out
    }

    /// Forgets the batches of Instancers not in `reps` (deleted or gone
    /// from the scene).
    pub(crate) fn retain(&mut self, reps: &std::collections::BTreeSet<u64>) {
        self.made.retain(|_, (rep, ..)| reps.contains(rep));
    }

    /// Every batch made and kept, for the graphics card's lists.
    pub(crate) fn ids(&self) -> std::collections::BTreeSet<u64> {
        self.made.keys().copied().collect()
    }
}

#[derive(Default)]
struct Group {
    owner: u64,
    members: Vec<(usize, Option<DMat4>)>,
    hash: FxHasher,
}

/// A copy that could be batched: its index, Instancer and batch id.
type Candidate = (usize, u64, u64);

/// `scene`'s copies that could be batched (plain meshes with polygons,
/// shown, no subdivision surface): their indexes, Instancers and batches.
fn candidates(scene: &Scene) -> Vec<Candidate> {
    let mut out = Vec::new();
    for (n, item) in scene.items.iter().enumerate() {
        let Some(rep) = operandi_core::replicator::copy_replicator(item.id) else {
            continue;
        };
        if !item.is_mesh()
            || item.mesh.polygon_count() == 0
            || operandi_core::subdivision::slot_has_smooth(&item.mesh)
            || crate::gpu_scene::hidden_whole(item)
        {
            continue;
        }
        // Identical mesh storage can belong to two distinct prototypes.
        // Keep their item-dependent shading in separate batches.
        out.push((
            n,
            rep,
            batch_id(rep, item.mesh.cache_id(), item.instance_of),
        ));
    }
    out
}

/// The batch of Instancer `rep`'s copies with the same geometry and prototype.
fn batch_id(rep: u64, mesh: usize, prototype: Option<u64>) -> u64 {
    let mut h = FxHasher::default();
    h.write_u64(rep);
    h.write_usize(mesh);
    std::hash::Hash::hash(&prototype, &mut h);
    BATCH_BASE | (h.finish() >> 1)
}

/// The copies `members` (indexes into `scene.items`) placed, with their
/// world bounds.
fn placements(
    scene: &Scene,
    id: u64,
    key: u64,
    members: &[(usize, Option<DMat4>)],
) -> InstanceList {
    let mut matrices = Vec::with_capacity(members.len());
    let mut bounds: Option<([f32; 3], [f32; 3])> = None;
    for &(n, matrix) in members {
        let item = &scene.items[n];
        let Some(m) = matrix else {
            continue;
        };
        if let Some(b) = item.mesh.bounds().and_then(|b| moved(b, m)) {
            bounds = Some(match bounds {
                Some((lo, hi)) => (
                    std::array::from_fn(|k| lo[k].min(b.0[k])),
                    std::array::from_fn(|k| hi[k].max(b.1[k])),
                ),
                None => b,
            });
        }
        matrices.push(m.as_mat4());
    }
    InstanceList {
        id,
        key,
        matrices: Arc::new(matrices),
        bounds,
    }
}

/// Bounds `(lo, hi)` moved through `m`: the box round the moved corners.
fn moved((lo, hi): (glam::DVec3, glam::DVec3), m: DMat4) -> Option<([f32; 3], [f32; 3])> {
    let mut out: Option<([f32; 3], [f32; 3])> = None;
    for k in 0..8 {
        let p = glam::DVec3::new(
            if k & 1 == 0 { lo.x } else { hi.x },
            if k & 2 == 0 { lo.y } else { hi.y },
            if k & 4 == 0 { lo.z } else { hi.z },
        );
        let q = m.transform_point3(p).as_vec3().to_array();
        out = Some(match out {
            Some((a, b)) => (
                std::array::from_fn(|i| a[i].min(q[i])),
                std::array::from_fn(|i| b[i].max(q[i])),
            ),
            None => (q, q),
        });
    }
    out.filter(|(a, b)| a.iter().chain(b).all(|v| v.is_finite()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;
    use operandi_core::evaluate::Purpose;
    use operandi_core::item_list::AddItemKind;
    use operandi_core::replicator::Replicator;
    use operandi_core::{Command, Editor, Mesh};

    /// Three points along X and an Instancer copying a 0.2 m box.
    fn scene() -> (Editor, u64) {
        let mut e = Editor::default();
        e.dispatch(Command::NewMesh).unwrap();
        let cloud = e.scene.active().unwrap().id;
        e.scene.item_mut(cloud).unwrap().mesh = Mesh {
            vertices: (0..3).map(|k| DVec3::new(k as f64 * 2., 0., 0.)).collect(),
            ..Default::default()
        }
        .into();
        e.dispatch(Command::NewMesh).unwrap();
        let proto = e.scene.active().unwrap().id;
        e.scene.item_mut(proto).unwrap().mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::splat(0.2), 0)
            .unwrap()
            .into();
        e.dispatch(Command::AddItem(AddItemKind::Replicator))
            .unwrap();
        let rep = e.scene.selection.item.unwrap();
        e.dispatch(Command::SetReplicator {
            item: rep,
            settings: Box::new(Replicator {
                point_source: cloud,
                prototype: proto,
                ..Default::default()
            }),
        })
        .unwrap();
        (e, rep)
    }

    #[test]
    fn distinct_prototypes_can_share_a_mesh_without_sharing_a_batch() {
        let (mut editor, rep) = scene();
        let mut settings = editor
            .scene
            .item(rep)
            .unwrap()
            .replicator
            .as_deref()
            .unwrap()
            .clone();
        let mesh = editor.scene.item(settings.prototype).unwrap().mesh.clone();
        editor.dispatch(Command::NewMesh).unwrap();
        let other = editor.scene.active().unwrap().id;
        editor.scene.item_mut(other).unwrap().mesh = mesh;
        settings.variants = [settings.prototype, other]
            .map(|item| operandi_core::replicator::Variant {
                item,
                ..Default::default()
            })
            .into();
        settings.pick = operandi_core::replicator::VariantPick::Sequential;
        editor
            .dispatch(Command::SetReplicator {
                item: rep,
                settings: Box::new(settings),
            })
            .unwrap();
        let shown = editor.evaluated(Purpose::Display { base_edit: None });
        let groups = InstanceBatches::default().gather(&shown, |_| true);
        assert_eq!(groups.batches.len(), 2);
        assert_eq!(groups.members.len(), 3);
    }

    #[test]
    fn world_items_batch_refreshes_placements_when_only_the_physics_pose_changes() {
        let (e, _) = scene();
        let mut shown = e
            .evaluated(Purpose::Display { base_edit: None })
            .into_owned();
        let mut batches = InstanceBatches::default();
        let before = batches.gather(&shown, |_| true);
        let id = *before.members.iter().min().unwrap();
        let stamp = shown.items.stamp();
        shown.physics_poses = operandi_core::physics_items::PhysicsPoses::new(
            [(id, DMat4::from_translation(DVec3::Y))].into(),
        );
        let after = batches.gather(&shown, |_| true);
        assert_eq!(shown.items.stamp(), stamp);
        assert_ne!(before.batches[0].list.key, after.batches[0].list.key);
        assert!(
            after.batches[0]
                .list
                .matrices
                .iter()
                .any(|m| m.w_axis.y == 1.)
        );
    }

    #[test]
    fn copies_of_one_prototype_make_one_batch() {
        let (e, _) = scene();
        let shown = e.evaluated(Purpose::Display { base_edit: None });
        let mut batches = InstanceBatches::default();
        let got = batches.gather(&shown, |_| true);
        assert_eq!(got.batches.len(), 1);
        assert_eq!(got.members.len(), 3);
        let batch = &got.batches[0];
        assert!(batch.item.id >= BATCH_BASE);
        assert_eq!(batch.item.transform, Default::default());
        let xs: Vec<f32> = batch.list.matrices.iter().map(|m| m.w_axis.x).collect();
        assert_eq!(xs, [0., 2., 4.]);
        let (lo, hi) = batch.list.bounds.unwrap();
        assert!((lo[0] + 0.1).abs() < 1e-6 && (hi[0] - 4.1).abs() < 1e-6);
        // The same scene again: the same placements, not made anew.
        let again = batches.gather(&shown, |_| true);
        assert!(Arc::ptr_eq(
            &again.batches[0].list.matrices,
            &batch.list.matrices
        ));
        // A copy left out: a new key and two placements.
        let first = *got.members.iter().min().unwrap();
        let fewer = batches.gather(&shown, |i| i.id != first);
        assert_ne!(fewer.batches[0].list.key, batch.list.key);
        assert_eq!(fewer.batches[0].list.matrices.len(), 2);
        // A refused batch draws its copies one by one.
        batches.refused.insert(batch.list.id);
        assert!(batches.gather(&shown, |_| true).batches.is_empty());
        batches.retain(&Default::default());
        assert!(batches.ids().is_empty());
    }
}
