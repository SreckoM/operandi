//! An Instancer's copies while it, its group, its point cloud or a mesh
//! that has nothing to do with it moves.
//!
//! Making 88,000 copies again on every frame of a drag took a third of a
//! second. But such a move leaves the copies as they are to each other:
//! all of them take the same matrix. So the view's expansion
//! (`replicator::expand`) keeps the copies it made and hands the scene a
//! [`Carried`]: the matrix each moved item, and each Instancer whose
//! copies moved, takes on top of where the kept items put it.
//! `Scene::world_matrix` reads it, so whoever asks where an item is gets
//! the moved place. Renders and exports never see one: they expand anew.
//!
//! Anything that isn't plainly such a move (another kind of item moved, a
//! simulation, copies that read a moved prototype's turn and size) gives
//! no answer here, and the copies are made anew as before.
use super::point_set;
use super::replicator::{copy_replicator, copy_variant_items};
use crate::scene_items::stamped_items::StampedItems;
use crate::{Item, Scene};
use glam::{DMat3, DMat4};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Matrices on top of an evaluated scene's kept items (module comment).
/// Never saved, and equal to any other, as the simulated poses are.
#[derive(Clone, Default)]
pub struct Carried(Arc<Steps>);

#[derive(Default, PartialEq)]
struct Steps {
    /// The moved items', by id.
    items: BTreeMap<u64, DMat4>,
    /// The copies', by their Instancer.
    copies: BTreeMap<u64, DMat4>,
}

impl Carried {
    pub fn is_empty(&self) -> bool {
        self.0.items.is_empty() && self.0.copies.is_empty()
    }

    /// What shown item `id` (an item or a copy) moved by.
    pub fn of(&self, id: u64) -> Option<DMat4> {
        if self.is_empty() {
            return None;
        }
        match copy_replicator(id) {
            Some(rep) => self.of_copies(rep),
            None => self.0.items.get(&id).copied(),
        }
    }

    /// Whether both move the same items by the same: a cache of places
    /// made under one still holds under the other.
    pub fn same_snapshot(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || *self.0 == *other.0
    }

    /// What Instancer `rep`'s copies moved by.
    pub fn of_copies(&self, rep: u64) -> Option<DMat4> {
        self.0.copies.get(&rep).copied()
    }
}

impl PartialEq for Carried {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for Carried {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Carried({} items)", self.0.items.len())
    }
}

/// More moved items (with all below them) than this are no drag of an
/// Instancer: make the copies anew.
const MOST: usize = 256;
/// A move that flattens the copies can't be undone from them.
const LEAST_VOLUME: f64 = 1e-12;
/// An Instancer this close to its group's place (relative to the size of
/// the numbers) hasn't moved its copies: rounding in the hierarchy.
const STILL: f64 = 1e-12;

/// Where Instancer `rep` puts points whose own space is `points`: moved,
/// turned and scaled by the Instancer too. Each item above the two counts
/// once, so moving a group that holds both moves the copies by as much as
/// the group, not twice: the Instancer's part is its placement within the
/// nearest item above both (the world without one).
pub(crate) fn points_world(scene: &Scene, rep: u64, points: DMat4) -> DMat4 {
    let Some((own, shared)) = own_part(scene, rep) else {
        return points;
    };
    let size = shared
        .to_cols_array()
        .into_iter()
        .fold(1., |m: f64, v| m.max(v.abs()));
    if own.abs_diff_eq(shared, STILL * size) {
        return points;
    }
    let carried = own * shared.inverse() * points;
    if carried.is_finite() { carried } else { points }
}

/// The world matrices of Instancer `rep` and of the nearest item above (or
/// at) both it and the item its points come from.
fn own_part(scene: &Scene, rep: u64) -> Option<(DMat4, DMat4)> {
    let source = scene.item(rep)?.replicator.as_deref()?.point_source;
    let origin = point_set::origin(scene, source)?;
    let above: BTreeSet<u64> = ancestry(scene, rep).collect();
    let shared = ancestry(scene, origin).find(|id| above.contains(id));
    let shared = match shared {
        Some(id) => scene.world_matrix(id).ok()?,
        None => DMat4::IDENTITY,
    };
    Some((scene.world_matrix(rep).ok()?, shared))
}

/// Runs `change`, which gives items another parent but leaves them where
/// they are, and then places each Instancer so its copies stay too. Which
/// items above count (`points_world`) depends on the hierarchy, so without
/// this, putting an Instancer into its cloud's group moved its copies. An
/// error leaves the items as they were.
pub(crate) fn copies_stay(
    scene: &mut Scene,
    change: impl FnOnce(&mut Scene) -> crate::Result<()>,
) -> crate::Result<()> {
    let own: Vec<(u64, DMat4)> = scene
        .items
        .iter()
        .filter(|i| i.replicator.is_some())
        .filter_map(|i| {
            let (own, shared) = own_part(scene, i.id)?;
            let part = own * shared.inverse();
            part.is_finite().then_some((i.id, part))
        })
        .collect();
    if own.is_empty() {
        return change(scene);
    }
    let before = scene.items.clone();
    let result = change(scene).and_then(|()| {
        for (rep, part) in own {
            let Some((now, shared)) = own_part(scene, rep) else {
                continue;
            };
            let wanted = part * shared;
            let there = wanted.abs_diff_eq(now, 1e-9 * now.w_axis.abs().max_element().max(1.));
            // A cloud put under its own Instancer: nothing is left to place.
            if !there && now != shared {
                scene.set_world_matrix(rep, wanted)?;
            }
        }
        Ok(())
    });
    if result.is_err() {
        scene.items = before;
    }
    result
}

/// Item `id` and the items above it, nearest first.
fn ancestry(scene: &Scene, id: u64) -> impl Iterator<Item = u64> + '_ {
    let up = move |id: &u64| scene.item(*id)?.parent;
    std::iter::successors(Some(id), up).take(scene.items.len())
}

/// Items the copies were made from, and the last ones found to differ from
/// them by placements only.
pub(super) struct Base {
    items: StampedItems,
    last: StampedItems,
    /// The indexes at which `last` differs from `items`.
    moved: Vec<u32>,
    /// The answer for `last`, when it had one: several views ask a frame.
    answer: Option<Carried>,
}

impl Base {
    pub(super) fn new(items: StampedItems) -> Self {
        Self {
            last: items.clone(),
            items,
            moved: Vec::new(),
            answer: Some(Carried::default()),
        }
    }

    pub(super) fn items(&self) -> &StampedItems {
        &self.items
    }

    /// What carries the copies made for these items over to `scene`'s, or
    /// `None` when they must be made anew.
    pub(super) fn carry(&mut self, scene: &Scene) -> Option<Carried> {
        if self.last.stamp() == scene.items.stamp() {
            return self.answer.clone();
        }
        self.answer = None;
        self.follow(&scene.items)?;
        let mut before = scene.clone();
        before.items = self.items.clone();
        before.carried = Carried::default();
        self.answer = carried(scene, &before, &self.moved);
        self.answer.clone()
    }

    /// Brings `last` and `moved` up to `now`.
    fn follow(&mut self, now: &StampedItems) -> Option<()> {
        let mut moved = now.moved_since(&self.last)?;
        moved.extend(&self.moved);
        moved.sort_unstable();
        moved.dedup();
        moved.retain(|&k| {
            let k = k as usize;
            now[k].transform != self.items[k].transform
        });
        self.last = now.clone();
        self.moved = moved;
        Some(())
    }
}

/// The matrices for `now`, whose items at `moved` have other placements
/// than in `before`.
fn carried(now: &Scene, before: &Scene, moved: &[u32]) -> Option<Carried> {
    if moved.is_empty() {
        return Some(Carried::default());
    }
    let below = with_children(now, moved)?;
    let reps: Vec<&Item> = now
        .items
        .iter()
        .filter(|i| i.replicator.is_some())
        .collect();
    let plain = |id: &u64| {
        now.item(*id).is_some_and(|i| {
            i.common.target.is_none()
                && (i.replicator.is_some() || i.is_group_locator() || i.is_mesh())
        })
    };
    if !below.iter().all(plain) || reads_moved(now, &below) {
        return None;
    }
    let mut out = Steps::default();
    for &id in &below {
        let step = step(now.world_matrix(id).ok()?, before.world_matrix(id).ok()?)?;
        out.items.insert(id, step);
    }
    for rep in reps {
        let settings = rep.replicator.as_deref()?;
        // Its copies may read a moved prototype's own turn and size.
        if copy_variant_items(now, settings)
            .iter()
            .chain([&settings.prototype, &settings.lod.proxy])
            .any(|id| below.contains(id))
        {
            return None;
        }
        let Some(origin) = point_set::origin(now, settings.point_source) else {
            continue;
        };
        if !below.contains(&rep.id) && !below.contains(&origin) {
            continue;
        }
        let at = |scene: &Scene| {
            let points = scene.world_matrix(origin).ok()?;
            Some(points_world(scene, rep.id, points))
        };
        out.copies.insert(rep.id, step(at(now)?, at(before)?)?);
    }
    Some(Carried(Arc::new(out)))
}

/// `moved` (indexes) and everything below them, unless that is a lot.
fn with_children(scene: &Scene, moved: &[u32]) -> Option<BTreeSet<u64>> {
    let mut out: BTreeSet<u64> = moved.iter().map(|&k| scene.items[k as usize].id).collect();
    loop {
        if out.len() > MOST {
            return None;
        }
        let more: Vec<u64> = scene
            .items
            .iter()
            .filter(|i| i.parent.is_some_and(|p| out.contains(&p)) && !out.contains(&i.id))
            .map(|i| i.id)
            .collect();
        if more.is_empty() {
            return Some(out);
        }
        out.extend(more);
    }
}

/// Whether something else in the scene reads where a moved item is: a
/// generator or Push Apart fed by it, or a copied hierarchy it is in.
fn reads_moved(scene: &Scene, moved: &BTreeSet<u64>) -> bool {
    let copied: BTreeSet<u64> = scene
        .items
        .iter()
        .filter_map(|i| i.replicator.as_deref().filter(|r| r.hierarchy))
        .flat_map(|r| copy_variant_items(scene, r))
        .collect();
    scene.items.iter().any(|i| {
        i.generator
            .as_ref()
            .is_some_and(|g| moved.contains(&g.source))
            || i.push_apart
                .as_ref()
                .is_some_and(|p| moved.contains(&p.input))
    }) || (!copied.is_empty()
        && moved
            .iter()
            .any(|&id| ancestry(scene, id).any(|above| copied.contains(&above))))
}

/// The matrix that takes `before` to `now`; `None` when either is flat or
/// the move mirrors (the copies' faces would turn inside out).
fn step(now: DMat4, before: DMat4) -> Option<DMat4> {
    let volume = |m: DMat4| DMat3::from_mat4(m).determinant();
    if volume(now).abs() < LEAST_VOLUME || volume(before).abs() < LEAST_VOLUME {
        return None;
    }
    let step = now * before.inverse();
    (step.is_finite() && volume(step) > 0.).then_some(step)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_list::AddItemKind;
    use crate::replicator::{Replicator, expand_anew};
    use crate::{Command, Editor, Mesh};
    use glam::DVec3;

    struct Made {
        e: Editor,
        group: u64,
        cloud: u64,
        rep: u64,
        proto: u64,
        /// A mesh no Instancer reads.
        other: u64,
    }

    /// A group with a turned cloud of four points and an Instancer, and a
    /// prototype box outside it.
    fn made() -> Made {
        let mut e = Editor::default();
        let mut mesh = |m: Mesh| {
            e.dispatch(Command::NewMesh).unwrap();
            let item = e.scene.active_mut().unwrap();
            item.mesh = m.into();
            item.id
        };
        let proto = mesh(Mesh::box_mesh(DVec3::ZERO, DVec3::splat(0.5), 0).unwrap());
        let cloud = mesh(Mesh {
            vertices: (0..4).map(|k| DVec3::new(f64::from(k), 0., 1.)).collect(),
            ..Default::default()
        });
        let other = mesh(Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 0).unwrap());
        e.dispatch(Command::AddItem(AddItemKind::GroupLocator))
            .unwrap();
        let group = e.scene.selection.item.unwrap();
        e.dispatch(Command::AddItem(AddItemKind::Replicator))
            .unwrap();
        let rep = e.scene.selection.item.unwrap();
        for id in [cloud, rep] {
            e.scene.item_mut(id).unwrap().parent = Some(group);
        }
        e.scene.item_mut(rep).unwrap().replicator = Some(Box::new(Replicator {
            point_source: cloud,
            prototype: proto,
            random_rotation: DVec3::splat(40.),
            random_scale: DVec3::splat(20.),
            ..Default::default()
        }));
        e.scene.item_mut(cloud).unwrap().transform.rotation.y = 0.4;
        e.scene.item_mut(group).unwrap().transform.translation = DVec3::new(5., 0., -2.);
        Made {
            e,
            group,
            cloud,
            rep,
            proto,
            other,
        }
    }

    /// Every shown item's world matrix.
    fn worlds(scene: &Scene) -> Vec<(u64, DMat4)> {
        let of = |i: &Item| (i.id, scene.world_matrix(i.id).unwrap());
        scene.items.iter().map(of).collect()
    }

    /// The kept copies carried to `scene`, as `replicator::expand` does;
    /// `None` when they have to be made anew.
    fn kept(base: &mut Base, copies: &Scene, scene: &Scene) -> Option<Scene> {
        let mut out = scene.clone();
        out.items = copies.items.clone();
        out.carried = base.carry(scene)?;
        Some(out)
    }

    fn same(a: &Scene, b: &Scene, what: &str) {
        let (a, b) = (worlds(a), worlds(b));
        assert_eq!(a.len(), b.len(), "{what}");
        for ((ia, a), (ib, b)) in a.iter().zip(&b) {
            assert_eq!(ia, ib, "{what}");
            assert!(a.abs_diff_eq(*b, 1e-9), "{what}: item {ia}\n{a}\n{b}");
        }
    }

    /// The Instancer, its group, its cloud and a mesh beside them moved, turned and scaled, one
    /// after another and together: the kept copies, carried along, are
    /// where copies made anew are, frame after frame.
    #[test]
    fn carried_copies_are_where_new_ones_would_be() {
        let mut m = made();
        let first = expand_anew(&m.e.scene, true).unwrap();
        let mut base = Base::new(m.e.scene.items.clone());
        for frame in 1..6 {
            let by = f64::from(frame);
            for (k, id) in [m.rep, m.group, m.cloud, m.other].into_iter().enumerate() {
                let t = &mut m.e.scene.item_mut(id).unwrap().transform;
                t.translation += DVec3::new(0.3 * by, k as f64, -0.2);
                t.rotation += DVec3::new(0.1, 0.2 * by, 0.05);
                t.scale *= DVec3::splat(1.1);
                let anew = expand_anew(&m.e.scene, true).unwrap();
                let shown = kept(&mut base, &first, &m.e.scene).expect("carried");
                assert_eq!(shown.items.stamp(), first.items.stamp());
                same(&shown, &anew, &format!("frame {frame}, item {k}"));
            }
        }
    }

    /// Moves the copies can't just follow make them anew.
    #[test]
    fn other_moves_make_the_copies_anew() {
        type Edit = fn(&mut Made);
        let edits: [(&str, Edit); 6] = [
            ("the prototype moves", |m| {
                m.e.scene.item_mut(m.proto).unwrap().transform.translation.x = 1.;
            }),
            ("the Instancer's settings change", |m| {
                let i = m.e.scene.item_mut(m.rep).unwrap();
                i.replicator.as_mut().unwrap().seed += 1;
            }),
            ("a point moves", |m| {
                m.e.scene.item_mut(m.cloud).unwrap().mesh.vertices[0].x -= 1.;
            }),
            ("the Instancer mirrors", |m| {
                m.e.scene.item_mut(m.rep).unwrap().transform.scale.x = -1.;
            }),
            ("the Instancer flattens", |m| {
                m.e.scene.item_mut(m.rep).unwrap().transform.scale.x = 0.;
            }),
            ("the prototype turns with the group", |m| {
                m.e.scene.item_mut(m.proto).unwrap().parent = Some(m.group);
            }),
        ];
        for (what, edit) in edits {
            let mut m = made();
            let mut base = Base::new(m.e.scene.items.clone());
            edit(&mut m);
            assert!(base.carry(&m.e.scene).is_none(), "{what}");
        }
        // The prototype inside the moved group: its turn is in the copies.
        let mut m = made();
        m.e.scene.item_mut(m.proto).unwrap().parent = Some(m.group);
        let mut base = Base::new(m.e.scene.items.clone());
        m.e.scene.item_mut(m.group).unwrap().transform.rotation.y = 1.;
        assert!(base.carry(&m.e.scene).is_none());
    }
}
