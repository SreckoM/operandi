//! Immutable surface shared by display and component queries.
//! Scene-equal snapshots may reuse triangulation and the bounds tree; camera
//! and pointer are supplied to each query and are never stored in the cache.
use crate::{Camera, DVec3, Pos2, Rect, Scene, camera};

use operandi_core::kit_tool::{FaceFilter, FaceHit, WorldRay};

type Hit = (u64, u32, f64);

/// A curve or wire picks within this many points of the pointer.
const LINE_REACH: f32 = 12.;
#[derive(Clone, Copy)]
struct Bounds {
    min: DVec3,
    max: DVec3,
}
impl Bounds {
    fn empty() -> Self {
        Self {
            min: DVec3::splat(f64::INFINITY),
            max: DVec3::splat(f64::NEG_INFINITY),
        }
    }
    fn include(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }
    fn entry(self, origin: DVec3, direction: DVec3, limit: f64) -> Option<f64> {
        let mut near: f64 = 0.;
        let mut far = limit;
        for axis in 0..3 {
            // A conservative expansion keeps rays on shared edges eligible.
            let pad = 1e-10 * self.min[axis].abs().max(self.max[axis].abs()).max(1.);
            let lo = self.min[axis] - pad;
            let hi = self.max[axis] + pad;
            if direction[axis] == 0. {
                if origin[axis] < lo || origin[axis] > hi {
                    return None;
                }
            } else {
                let a = (lo - origin[axis]) / direction[axis];
                let b = (hi - origin[axis]) / direction[axis];
                near = near.max(a.min(b));
                far = far.min(a.max(b));
                if near > far {
                    return None;
                }
            }
        }
        Some(near)
    }
}
impl Bounds {
    /// Whether nothing in the box can lie within `LINE_REACH` of the
    /// pointer whose ray is `o`, `d`: a quick way past far-away curves and
    /// wires. Measured on the ball round the box, with the size of a pixel
    /// where the box is farthest; false where that size isn't known.
    fn misses(
        self,
        o: DVec3,
        d: DVec3,
        pixel: impl Fn(DVec3) -> Option<f64>,
        forward: DVec3,
    ) -> bool {
        let centre = (self.min + self.max) / 2.;
        let radius = (self.max - self.min).length() / 2.;
        let Some(pixel) = pixel(centre + forward * radius) else {
            return false;
        };
        let off = centre - o;
        // A hair over, for the screen position's rounding to f32.
        let reach = (radius + f64::from(LINE_REACH) * pixel) * 1.001;
        (off - d * off.dot(d)).length() > reach
    }
}
/// One triangle of a part: its corners as indices into `Part::points`.
/// Kept this small on purpose: a part holds one per drawn triangle, and
/// with the corner points and bounds stored in each (136 bytes) the
/// picking surface of a 48M-triangle scan took about 15 GB on the first
/// hover (2026-12-03).
#[derive(Clone, Copy)]
struct Triangle {
    corners: [u32; 3],
    face: u32,
    /// Position within its item's part, in build order: ties between
    /// equally near hits go to the earlier triangle (scene order).
    order: u32,
}
/// A triangle while its part's bounds tree is built, with the bounds the
/// tree sorts and groups by. Dropped once the tree is made.
#[derive(Clone, Copy)]
struct Built {
    triangle: Triangle,
    bounds: Bounds,
}
/// Each polygon's triangulation (`Part::corners`): corner indices into
/// the polygon's own vertex list, as `Mesh::surface_triangles` gives
/// them, all in one list rather than a list per polygon.
#[derive(Default, Clone, PartialEq, Debug)]
struct Corners {
    /// Per polygon: where its triangles start in `list`, and how many
    /// there are (`ABSENT`: the polygon has no entry, e.g. hidden).
    spans: Vec<(u32, u32)>,
    list: Vec<[u32; 3]>,
    /// Whether any polygon has an entry.
    any: bool,
}
/// `Corners::spans` count of a polygon without an entry.
const ABSENT: u32 = u32::MAX;
impl Corners {
    fn new(faces: usize) -> Self {
        Self {
            spans: vec![(0, ABSENT); faces],
            ..Self::default()
        }
    }
    /// Polygon `face`'s triangles, `None` when it has no entry.
    fn get(&self, face: usize) -> Option<&[[u32; 3]]> {
        let &(start, count) = self.spans.get(face)?;
        (count != ABSENT).then(|| &self.list[start as usize..(start + count) as usize])
    }
    fn is_empty(&self) -> bool {
        !self.any
    }
    /// Adds a run's polygons (`face_run`): `(face, count)` in list order.
    fn extend(&mut self, faces: &[(u32, u32)], list: &[[u32; 3]]) {
        let mut start = self.list.len() as u32;
        for &(face, count) in faces {
            self.spans[face as usize] = (start, count);
            start += count;
        }
        self.any |= !faces.is_empty();
        self.list.extend_from_slice(list);
    }
}
#[derive(Clone)]
enum Children {
    Leaf(std::ops::Range<usize>),
    Branch(usize, usize),
}
#[derive(Clone)]
struct Node {
    bounds: Bounds,
    children: Children,
}
/// One item's share of the picking surface, in world space, with its own
/// bounds tree. Kept per item so that editing one mesh rebuilds only that
/// mesh's part, not every mesh in the scene (bug report "Lag after
/// modeling operation on a large model": a 1-2 s pause after each tool
/// drag in a 400-mesh scene).
///
/// A big mesh's part is in the mesh's own space instead (`Place`): every
/// item showing the mesh shares it, and moving one builds nothing.
#[derive(Default)]
struct Part {
    corners: Corners,
    /// The points `triangles` index: the mesh's points, then any smooth
    /// surface's.
    points: Vec<DVec3>,
    triangles: Vec<Triangle>,
    lines: Vec<(u32, [DVec3; 2])>,
    nodes: Vec<Node>,
}
/// Where a hit sits in scene order: (part, triangle), for stable ties.
type Rank = (usize, usize);
/// A polygon hit, its stable rank and its triangle index in BVH order.
type RankedHit = (Hit, Rank, usize);

struct TriangleQuery<F> {
    near: f64,
    far: f64,
    /// Built-in picking keeps its original scene-order ties.
    stable_ids: bool,
    allows: F,
}

impl<F> TriangleQuery<F> {
    fn limit(&self, hit: Option<RankedHit>) -> f64 {
        hit.map_or(self.far, |((_, _, t), _, _)| t)
    }

    fn wins(&self, hit: Option<RankedHit>, next: Hit, rank: Rank) -> bool {
        next.2 >= self.near
            && next.2 <= self.far
            && hit.is_none_or(|(old, order, _)| {
                next.2 < old.2
                    || (next.2 == old.2
                        && if self.stable_ids {
                            (next.0, next.1, rank) < (old.0, old.1, order)
                        } else {
                            rank < order
                        })
            })
    }
}

/// Where an item puts a part built in its mesh's own space
/// (`own_space`): rays are taken into that space to be tested, with the
/// same distances along them, so hits compare with the other parts'.
#[derive(Clone, Copy)]
struct Place {
    to_world: glam::DMat4,
    to_local: glam::DMat4,
    /// `camera::TRIANGLE_HIT_LEAST` in the part's space: the edge-on
    /// test is a volume, which the placement scales by its determinant.
    least: f64,
}
impl Place {
    fn at(matrix: glam::DMat4) -> Self {
        let to_local = matrix.inverse();
        Self {
            to_world: matrix,
            to_local,
            least: camera::TRIANGLE_HIT_LEAST * to_local.determinant(),
        }
    }
}
/// One item's part of a surface.
#[derive(Clone)]
struct Placed {
    item: u64,
    part: std::sync::Arc<Part>,
    mesh_stamp: u64,
    /// `None`: the part is in world space.
    place: Option<Place>,
    /// Where the part is without `step` (`None`: in world space).
    kept: Option<glam::DMat4>,
    /// What a moved Instancer carries it by (`Scene::carried`).
    step: Option<glam::DMat4>,
}
impl Placed {
    /// Carried by `step` instead; whether that is another place.
    fn carry(&mut self, step: Option<glam::DMat4>) -> bool {
        if self.step == step {
            return false;
        }
        self.step = step;
        let at = match (step, self.kept) {
            (Some(step), kept) => Some(step * kept.unwrap_or(glam::DMat4::IDENTITY)),
            (None, kept) => kept,
        };
        self.place = at.map(Place::at);
        true
    }
    /// A world ray as the part's triangles see it, and the least
    /// determinant a hit on them needs.
    fn ray(&self, o: DVec3, d: DVec3) -> (DVec3, DVec3, f64) {
        match &self.place {
            Some(p) => (
                p.to_local.transform_point3(o),
                p.to_local.transform_vector3(d),
                p.least,
            ),
            None => (o, d, camera::TRIANGLE_HIT_LEAST),
        }
    }
    /// A point of the part in the world.
    fn world(&self, p: DVec3) -> DVec3 {
        self.place.map_or(p, |at| at.to_world.transform_point3(p))
    }
    /// The part's bounds in the world: the box round its own box's
    /// placed corners.
    fn bounds(&self) -> Bounds {
        let own = self.part.bounds();
        let Some(place) = &self.place else {
            return own;
        };
        if own.min.cmpgt(own.max).any() {
            return own;
        }
        (0..8).fold(Bounds::empty(), |b, k| {
            let corner = DVec3::new(
                if k & 1 == 0 { own.min.x } else { own.max.x },
                if k & 2 == 0 { own.min.y } else { own.max.y },
                if k & 4 == 0 { own.min.z } else { own.max.z },
            );
            let p = place.to_world.transform_point3(corner);
            b.include(Bounds { min: p, max: p })
        })
    }
}

/// Whether `item` at `matrix` picks on a part in its mesh's own space,
/// shared by every item showing the mesh: the meshes the viewport draws
/// that way (gpu_scene.rs `OWN_SPACE_POLYGONS`). A part took 0.3 s to
/// build for a 486k-quad mesh, per Mesh Instance and again after each
/// move (forum report, 2026-12-02). Mirrored items keep parts at their
/// places, as they keep their drawing.
fn own_space(item: &operandi_core::Item, matrix: glam::DMat4) -> bool {
    // An Instancer's copies share theirs whatever the mesh's size: a part
    // for each of 88,000 took 0.3 s to build.
    (item.mesh.polygon_count() >= crate::gpu_scene::OWN_SPACE_POLYGONS
        || operandi_core::replicator::copy_replicator(item.id).is_some())
        && matrix.is_finite()
        && matrix.determinant() > OWN_SPACE_FLAT
}
/// The least determinant a placement may have for rays to be taken into
/// the mesh's own space through its inverse.
const OWN_SPACE_FLAT: f64 = 1e-12;

/// What a part in a mesh's own space was built from: the mesh, its hidden
/// polygons, and its subdivision when the smooth surface is asked for.
struct SharedKey {
    mesh: operandi_core::MeshSlot,
    elements: operandi_core::ElementState,
    subdivision: Option<operandi_core::subdivision::SubdivisionSettings>,
    /// `None`: the mesh's own polygons (its cage; all a mesh without
    /// smooth polygons has). `Some`: with its smooth surface where one
    /// is held, and whether it was asked to be made.
    drawn: Option<bool>,
}
impl SharedKey {
    /// What a part of `item` shows when its smooth surface is asked for
    /// (`Some(evaluates)`) or not (`None`, the cage).
    fn drawn(item: &operandi_core::Item, smooth: Option<bool>) -> Option<bool> {
        smooth.filter(|_| operandi_core::subdivision::slot_has_smooth(&item.mesh))
    }
    fn of(item: &operandi_core::Item, drawn: Option<bool>) -> Self {
        Self {
            mesh: item.mesh.clone(),
            elements: item.elements.clone(),
            subdivision: item.subdivision.clone(),
            drawn,
        }
    }
    fn fits(&self, item: &operandi_core::Item, drawn: Option<bool>) -> bool {
        self.drawn == drawn
            && operandi_core::MeshSlot::same(&self.mesh, &item.mesh)
            && self.elements == item.elements
            && self.subdivision == item.subdivision
    }
}
/// A shared part, with the surface build (`SurfaceCache::builds`) that
/// last used it.
type SharedPart = (SharedKey, std::sync::Arc<Part>, u64);

#[derive(Clone, Default)]
pub(crate) struct Surface {
    /// Visible items' parts in scene order.
    parts: Vec<Placed>,
    /// Item id -> index in `parts`.
    index: std::sync::Arc<std::collections::HashMap<u64, usize>>,
    /// A bounds tree over the parts (indices into `order`).
    nodes: Vec<Node>,
    /// Part indices, arranged for `nodes`' leaves.
    order: Vec<usize>,
    bounds: Vec<Bounds>,
    /// The parts with polylines, which `pick_in` tries one by one.
    lined: Vec<usize>,
}
/// What one item's part was built from: the item itself (mesh, hidden
/// polygons, subdivision) and its world placement, which also carries its
/// parents' and any aim target's effect.
struct PartKey {
    item: operandi_core::Item,
    matrix: glam::DMat4,
    /// Whether its smooth surface was asked for (subdivision_view.rs
    /// `evaluates`: in a big scene only for the meshes being edited).
    smooth: bool,
}
/// Reuse while the scene's items are equal: the surface depends only on
/// their meshes, placements and visibility, never on the selection, so
/// picking a point or polygon doesn't rebuild it (that rebuild was a long
/// stall on large meshes). Shared mesh handles make unchanged comparisons
/// cheap; copy-on-write keeps the stored snapshot immutable. Only items
/// with geometry and their parents count (`picked_items`): moving a camera
/// or light with nothing under it (Camera view navigation) keeps it.
/// When the items do change, each item's part is reused while that item
/// and its world placement are unchanged, so only edited meshes rebuild.
///
/// Two scenes ask, and both are kept: the view's rollover and drawing read
/// the shown scene (a Mesh Stack item as its result) and clicks the
/// document scene (its Base Mesh, `Operandi::pick_surface`). With one
/// kept, each threw the other's away: a 786,000-polygon stack result was
/// built again twice per pointer move, about 0.6 s each (Steve's
/// ToroidalDwarrowdelf, 2026-11-29).
/// Picking surfaces kept (`SurfaceCache`): the shown scene's and the
/// document's.
const KEPT: usize = 2;
/// One item's part, with what it was built from.
type KeptPart = (PartKey, std::sync::Arc<Part>);
#[derive(Default)]
pub(crate) struct SurfaceCache {
    // Interior mutability so click handlers (which borrow the app
    // immutably) share it instead of building a fresh surface per click.
    // The last `KEPT` surfaces, the latest first.
    entry: std::cell::RefCell<Vec<(Picked, std::sync::Arc<Surface>)>>,
    /// Each item's last parts by item id, the latest first: up to `KEPT`,
    /// the item as each kept scene shows it.
    parts: std::cell::RefCell<std::collections::HashMap<u64, Vec<KeptPart>>>,
    /// Big meshes' parts in their own space (`own_space`), by the mesh's
    /// address: one for every item that shows the mesh, wherever it is.
    /// Kept while one of the last `KEPT` surfaces used them.
    shared: std::cell::RefCell<std::collections::HashMap<usize, Vec<SharedPart>>>,
    /// The items the rollover last saw (`settled`).
    rollover_seen: std::cell::RefCell<Option<Picked>>,
    /// Surfaces built so far (speed guards, Window > Frame Time).
    builds: std::cell::Cell<u64>,
    /// Item parts built so far (each surface build reuses the others).
    part_builds: std::cell::Cell<u64>,
    /// The subdivision cache's `epoch` the kept surfaces were built at.
    epoch: std::cell::Cell<u64>,
    /// Big meshes' parts being built ahead on worker threads
    /// (`warm_up`): what each is built from, and the part once made.
    warming: std::cell::RefCell<Vec<(SharedKey, Warming)>>,
    /// The item list stamp `warm_up` last saw, and since when; `None`
    /// once it has started the builds for those items.
    warm_seen: std::cell::Cell<Option<(u64, Option<std::time::Instant>)>>,
    /// Small meshes' parts being built ahead (`warm_up`), for the item
    /// list with this stamp.
    small_warming: std::cell::RefCell<Option<(u64, SmallWarming)>>,
    /// Whether `warm_up` runs this frame (not while a tool is live).
    warm_on: std::cell::Cell<bool>,
    /// Whether building the surface for the item list with this stamp
    /// means building many parts (`hover_waits`).
    big_rebuild: std::cell::Cell<Option<(u64, bool)>>,
}
/// Small meshes' parts built ahead on worker threads, by item id with the
/// placement each was built at: set once all are made (empty if building
/// them failed).
type SmallWarming = std::sync::Arc<
    std::sync::OnceLock<std::collections::HashMap<u64, (glam::DMat4, std::sync::Arc<Part>)>>,
>;
/// A part built ahead on a worker thread: set once it is made (to `None`
/// if building it failed, so nobody waits for it forever).
type Warming = std::sync::Arc<std::sync::OnceLock<Option<std::sync::Arc<Part>>>>;

/// How long the items must hold still before `warm_up` builds big meshes'
/// parts ahead: long enough that an import's first pictures and a run of
/// edits aren't slowed by it.
const WARM_AFTER: std::time::Duration = std::time::Duration::from_millis(500);
impl SurfaceCache {
    pub fn builds(&self) -> u64 {
        self.builds.get()
    }
    /// Item parts built so far: one per changed item, not one per item.
    #[cfg(test)]
    pub fn part_builds(&self) -> u64 {
        self.part_builds.get()
    }
    /// The kept surface of `scene`'s items, wherever its Instancers have
    /// moved their copies since. Stamps first: comparing the items with the
    /// other scene's surface goes over all of them, on every pointer move.
    fn kept(entry: &mut [(Picked, std::sync::Arc<Surface>)], scene: &Scene) -> Option<usize> {
        let stamp = scene.items.stamp();
        entry
            .iter()
            .position(|(picked, _)| picked.stamp == stamp)
            .or_else(|| {
                entry
                    .iter_mut()
                    .position(|(picked, _)| picked.same_items(scene))
            })
    }
    /// Whether the rollover may pick this frame: the surface is current,
    /// or the scene's items are the same as on the rollover's last frame.
    /// While something changes the scene every frame without a pointer
    /// drag (a numeric scrub, typed values, the MCP bridge), the rollover
    /// waits instead of rebuilding the surface each frame; it picks
    /// again on the first frame the scene holds still.
    pub fn settled(&self, scene: &Scene) -> bool {
        let mut seen = self.rollover_seen.borrow_mut();
        // The view can show other items than the kept surfaces' (copies at
        // a lower level of detail), so its own stamp is asked before they
        // are compared: that went over every copy on each pointer move.
        let stamp = scene.items.stamp();
        if seen.as_ref().is_some_and(|picked| picked.stamp == stamp) {
            return true;
        }
        let current = Self::kept(&mut self.entry.borrow_mut(), scene).is_some();
        let still = seen.as_mut().is_some_and(|picked| picked.same_items(scene));
        if !still {
            *seen = Some(Picked::of(scene));
        }
        current || still
    }
    /// Smooth polygons pick and hide on their evaluated surface from
    /// `smooth` (the one the viewport draws), not on the cage.
    pub fn get(
        &self,
        scene: &Scene,
        smooth: &crate::subdivision_view::SubdivisionCache,
    ) -> std::sync::Arc<Surface> {
        // The items whose surface is evaluated change with the meshes
        // being edited in a big scene: the kept surfaces go, and their
        // parts are built again where an item's `smooth` changed.
        let epoch = smooth.epoch();
        if self.epoch.replace(epoch) != epoch {
            self.entry.borrow_mut().clear();
        }
        {
            let mut entry = self.entry.borrow_mut();
            if let Some(k) = Self::kept(&mut entry, scene) {
                let (mut picked, mut surface) = entry.remove(k);
                // An Instancer moved: its copies' parts go along. Building
                // them all again made the first pointer move after every
                // drag wait (Leo, 2026-12-18).
                if !picked.carried.same_snapshot(&scene.carried) {
                    std::sync::Arc::make_mut(&mut surface).carry(&scene.carried);
                    picked.carried = scene.carried.clone();
                }
                entry.insert(0, (picked, surface.clone()));
                return surface;
            }
        }
        self.builds.set(self.builds.get() + 1);
        let build = self.builds.get();
        let mut parts = self.parts.borrow_mut();
        let mut shared = self.shared.borrow_mut();
        let mut kept = std::collections::HashMap::with_capacity(parts.len());
        let mut ahead = self.prebuild(scene, smooth, &parts);
        let surface = std::sync::Arc::new(Surface::assemble(scene, |item, matrix| {
            let evaluates = smooth.evaluates(item);
            if own_space(item, matrix) {
                let part = self.shared_part(&mut shared, item, Some(smooth), build);
                return (part, Some(Place::at(matrix)));
            }
            let mut had = parts.remove(&item.id).unwrap_or_default();
            let entry = match had.iter().position(|(key, _)| {
                key.matrix == matrix && key.smooth == evaluates && key.item == *item
            }) {
                Some(k) => had.remove(k),
                None => {
                    self.part_builds.set(self.part_builds.get() + 1);
                    let key = PartKey {
                        item: item.clone(),
                        matrix,
                        smooth: evaluates,
                    };
                    let part = ahead
                        .remove(&item.id)
                        .filter(|(at, _)| *at == matrix)
                        .map(|(_, part)| part)
                        .unwrap_or_else(|| {
                            std::sync::Arc::new(Part::build(item, matrix, Some(smooth)))
                        });
                    (key, part)
                }
            };
            let part = entry.1.clone();
            had.insert(0, entry);
            had.truncate(KEPT);
            kept.insert(item.id, had);
            (part, None)
        }));
        // Items gone or hidden drop their parts.
        *parts = kept;
        shared.retain(|_, of_mesh| {
            of_mesh.retain(|p| build - p.2 < KEPT as u64);
            !of_mesh.is_empty()
        });
        let mut entry = self.entry.borrow_mut();
        entry.insert(0, (Picked::of(scene), surface.clone()));
        entry.truncate(KEPT);
        surface
    }
}

/// The items without smooth polygons, too small for a shared part
/// (`own_space`), whose part isn't kept: what `SurfaceCache::prebuild`
/// and `warm_up` build on every core. With `smooth`, a kept part must
/// also have been built with the smooth surface as it asks now.
fn small_waiting<'a>(
    scene: &'a Scene,
    smooth: Option<&crate::subdivision_view::SubdivisionCache>,
    parts: &std::collections::HashMap<u64, Vec<KeptPart>>,
) -> Vec<(&'a operandi_core::Item, glam::DMat4)> {
    let display_hidden = scene.display_hidden();
    scene
        .items
        .iter()
        .filter(|item| item.visible && !display_hidden.contains(&item.id))
        .filter(|item| !operandi_core::subdivision::slot_has_smooth(&item.mesh))
        .filter_map(|item| Some((item, scene.kept_world_matrix(item.id).ok()?)))
        .filter(|(item, matrix)| {
            !own_space(item, *matrix)
                && !parts.get(&item.id).is_some_and(|had| {
                    had.iter().any(|(key, _)| {
                        key.matrix == *matrix
                            && smooth.is_none_or(|s| key.smooth == s.evaluates(item))
                            && key.item == **item
                    })
                })
        })
        .collect()
}

/// `waiting`'s parts, built on every core, by item id with the placement
/// each was built at.
fn build_parts(
    waiting: Vec<(&operandi_core::Item, glam::DMat4)>,
) -> std::collections::HashMap<u64, (glam::DMat4, std::sync::Arc<Part>)> {
    use rayon::prelude::*;
    waiting
        .into_par_iter()
        .map(|(item, matrix)| {
            let part = std::sync::Arc::new(Part::build(item, matrix, None));
            (item.id, (matrix, part))
        })
        .collect()
}

/// Parts to build from which `prebuild` puts them on every core: below
/// it the threads cost more than they save.
const PARALLEL_PARTS: usize = 8;

impl SurfaceCache {
    /// The parts `get` is about to build for items without smooth
    /// polygons, by item id with the placement each was built at: those
    /// `warm_up` built ahead for these items, the rest built now on every
    /// core. A big mesh's part already uses every core (`Part::build`),
    /// but a scene of thousands of small meshes built theirs one at a
    /// time: the first click to select in a 2,000-part scene stalled 4-5 s
    /// (huge-scene test, scene b). Items with smooth polygons read the
    /// subdivision cache, which is this thread's, so `get` builds those as
    /// before; so are big meshes' shared parts (`own_space`).
    fn prebuild(
        &self,
        scene: &Scene,
        smooth: &crate::subdivision_view::SubdivisionCache,
        parts: &std::collections::HashMap<u64, Vec<KeptPart>>,
    ) -> std::collections::HashMap<u64, (glam::DMat4, std::sync::Arc<Part>)> {
        let mut ahead = self.small_warmed(scene);
        let mut waiting = small_waiting(scene, Some(smooth), parts);
        waiting.retain(|(item, matrix)| !ahead.get(&item.id).is_some_and(|(at, _)| at == matrix));
        if waiting.len() >= PARALLEL_PARTS {
            ahead.extend(build_parts(waiting));
        }
        ahead
    }

    /// The small meshes' parts `warm_up` started for `scene`'s items,
    /// waiting for them if they aren't all made yet; none when it started
    /// them for other items.
    fn small_warmed(
        &self,
        scene: &Scene,
    ) -> std::collections::HashMap<u64, (glam::DMat4, std::sync::Arc<Part>)> {
        let mut small = self.small_warming.borrow_mut();
        match small.take() {
            Some((stamp, made)) if stamp == scene.items.stamp() => made.wait().clone(),
            other => {
                *small = other;
                Default::default()
            }
        }
    }

    /// A big mesh's part in the mesh's own space, from the parts kept
    /// (`shared`) or built now: with its smooth surface as `smooth` gives
    /// it, or its cage with none. Marks it used by surface `build`.
    fn shared_part(
        &self,
        shared: &mut std::collections::HashMap<usize, Vec<SharedPart>>,
        item: &operandi_core::Item,
        smooth: Option<&crate::subdivision_view::SubdivisionCache>,
        build: u64,
    ) -> std::sync::Arc<Part> {
        let drawn = SharedKey::drawn(item, smooth.map(|s| s.evaluates(item)));
        let of_mesh = shared.entry(item.mesh.cache_id()).or_default();
        if let Some(found) = of_mesh.iter_mut().find(|p| p.0.fits(item, drawn)) {
            found.2 = build;
            return found.1.clone();
        }
        self.part_builds.set(self.part_builds.get() + 1);
        let origin = glam::DMat4::IDENTITY;
        let part = self
            .warmed(item, drawn)
            .unwrap_or_else(|| std::sync::Arc::new(Part::build(item, origin, smooth)));
        of_mesh.push((SharedKey::of(item, drawn), part.clone(), build));
        part
    }

    /// The part `warm_up` started for `item`'s mesh as it is drawn now,
    /// waiting for it if it isn't made yet (sooner than starting again).
    fn warmed(
        &self,
        item: &operandi_core::Item,
        drawn: Option<bool>,
    ) -> Option<std::sync::Arc<Part>> {
        let mut warming = self.warming.borrow_mut();
        let k = warming.iter().position(|(key, _)| key.fits(item, drawn))?;
        let (_, made) = warming.remove(k);
        made.wait().clone()
    }

    /// Builds big meshes' picking parts on worker threads once `scene`'s
    /// items have held still for `WARM_AFTER`, so the first click or hover
    /// finds them made: building a 20-million-triangle mesh's part when
    /// it was first needed stalled that click 2-6 s (huge-scene test,
    /// scene a). Only meshes big enough for a part of their own
    /// (`own_space`) and without smooth polygons, whose part needs nothing
    /// from this thread. Returns whether to look again later (the items
    /// haven't held still long enough yet). Cheap when nothing changed:
    /// the item list's stamp says so.
    pub fn warm_up(&self, scene: &Scene) -> bool {
        let stamp = scene.items.stamp();
        let now = std::time::Instant::now();
        match self.warm_seen.get() {
            Some((seen, since)) if seen == stamp => match since {
                // Started for these items already.
                None => return false,
                Some(since) if now - since < WARM_AFTER => return true,
                Some(_) => {}
            },
            _ => {
                self.warm_seen.set(Some((stamp, Some(now))));
                return true;
            }
        }
        self.warm_seen.set(Some((stamp, None)));
        self.start_warming(scene);
        false
    }

    /// `warm_up`'s builds: every big mesh without smooth polygons whose
    /// part isn't kept or started yet. Parts started for meshes no longer
    /// shown are dropped.
    fn start_warming(&self, scene: &Scene) {
        let display_hidden = scene.display_hidden();
        let shared = self.shared.borrow();
        let mut warming = self.warming.borrow_mut();
        let mut wanted: Vec<(SharedKey, Warming)> = Vec::new();
        for item in scene
            .items
            .iter()
            .filter(|i| i.visible && !display_hidden.contains(&i.id))
            .filter(|i| !operandi_core::subdivision::slot_has_smooth(&i.mesh))
        {
            let Ok(matrix) = scene.world_matrix(item.id) else {
                continue;
            };
            let kept = |key: &SharedKey| key.fits(item, None);
            if !own_space(item, matrix)
                || wanted.iter().any(|(key, _)| kept(key))
                || shared
                    .get(&item.mesh.cache_id())
                    .is_some_and(|of_mesh| of_mesh.iter().any(|p| kept(&p.0)))
            {
                continue;
            }
            let made = match warming.iter().position(|(key, _)| kept(key)) {
                Some(k) => warming.swap_remove(k).1,
                None => {
                    let made = Warming::default();
                    let (job, part) = (item.clone(), made.clone());
                    rayon::spawn(move || {
                        let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            Part::build(&job, glam::DMat4::IDENTITY, None)
                        }));
                        let _ = part.set(built.ok().map(std::sync::Arc::new));
                    });
                    made
                }
            };
            wanted.push((SharedKey::of(item, None), made));
        }
        *warming = wanted;
        drop((shared, warming));
        self.start_small_warming(scene);
    }

    /// `start_warming`'s builds for small meshes: every part `get` would
    /// build on every core (`small_waiting`), in one job on worker threads.
    /// A 2,000-part scene's parts took 0.5 s at a tenth of its full size
    /// even so (huge-scene test, scene b).
    fn start_small_warming(&self, scene: &Scene) {
        let waiting: Vec<(operandi_core::Item, glam::DMat4)> =
            small_waiting(scene, None, &self.parts.borrow())
                .into_iter()
                .map(|(item, matrix)| (item.clone(), matrix))
                .collect();
        let started = (waiting.len() >= PARALLEL_PARTS).then(|| {
            let made = SmallWarming::default();
            let part = made.clone();
            rayon::spawn(move || {
                let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    build_parts(waiting.iter().map(|(item, m)| (item, *m)).collect())
                }));
                let _ = part.set(built.unwrap_or_default());
            });
            (scene.items.stamp(), made)
        });
        *self.small_warming.borrow_mut() = started;
    }

    /// Whether the rollover should wait rather than build the picking
    /// surface for `document`'s items this frame: while `warm_up` waits
    /// for them to hold still or is still building their parts, when the
    /// build would make many parts. Building them on the first hover over
    /// a freshly opened 2,000-part scene stalled that frame 3.9 s (Mac,
    /// huge-scene test, scene b); the rollover now shows once the parts
    /// are made. A small edit (a part or two) rolls over at once as before.
    pub fn hover_waits(&self, document: &Scene) -> bool {
        if !self.warm_on.get() {
            return false;
        }
        let stamp = document.items.stamp();
        let warming = match self.warm_seen.get() {
            Some((seen, None)) if seen == stamp => {
                let small = self.small_warming.borrow();
                let small_made = small
                    .as_ref()
                    .is_none_or(|(at, made)| *at != stamp || made.get().is_some());
                !small_made
                    || self
                        .warming
                        .borrow()
                        .iter()
                        .any(|(_, made)| made.get().is_none())
            }
            // Not yet held still for `WARM_AFTER`, or not yet seen.
            _ => true,
        };
        warming && self.big_rebuild(document)
    }

    /// Whether building the surface for `scene`'s items means building at
    /// least `PARALLEL_PARTS` parts or a big mesh's shared part; worked
    /// out once per item list.
    fn big_rebuild(&self, scene: &Scene) -> bool {
        let stamp = scene.items.stamp();
        if let Some((at, big)) = self.big_rebuild.get()
            && at == stamp
        {
            return big;
        }
        let shared = self.shared.borrow();
        let big = small_waiting(scene, None, &self.parts.borrow()).len() >= PARALLEL_PARTS
            || scene.items.iter().any(|item| {
                scene
                    .world_matrix(item.id)
                    .is_ok_and(|m| own_space(item, m))
                    && !shared.get(&item.mesh.cache_id()).is_some_and(|of_mesh| {
                        of_mesh
                            .iter()
                            .any(|p| p.0.fits(item, SharedKey::drawn(item, Some(false))))
                    })
            });
        self.big_rebuild.set(Some((stamp, big)));
        big
    }

    /// `scene`'s cage surface: every polygon as modelled, no smooth
    /// surfaces. Snapping hides targets behind it, and builds one (two,
    /// with the surface that leaves out what moves) when a drag starts;
    /// built whole in world space that took 5.8 s with nine items showing
    /// a 486k-quad mesh (2026-12-02). Big meshes take their shared parts
    /// (`own_space`), the ones picking already holds for a mesh without
    /// smooth polygons.
    pub fn cage(&self, scene: &Scene) -> Surface {
        let build = self.builds.get();
        let mut shared = self.shared.borrow_mut();
        Surface::assemble(scene, |item, matrix| {
            if own_space(item, matrix) {
                let part = self.shared_part(&mut shared, item, None, build);
                (part, Some(Place::at(matrix)))
            } else {
                (std::sync::Arc::new(Part::build(item, matrix, None)), None)
            }
        })
    }

    /// Bytes the kept surfaces and parts hold, each part counted once
    /// (the memory readout, huge-scene guardrails G4). Read only.
    pub(crate) fn bytes(&self) -> usize {
        use std::mem::size_of;
        let mut seen = std::collections::HashSet::new();
        let mut part = |p: &std::sync::Arc<Part>| {
            if !seen.insert(std::sync::Arc::as_ptr(p)) {
                return 0;
            }
            p.corners.spans.capacity() * size_of::<(u32, u32)>()
                + p.corners.list.capacity() * size_of::<[u32; 3]>()
                + p.points.capacity() * size_of::<DVec3>()
                + p.triangles.capacity() * size_of::<Triangle>()
                + p.lines.capacity() * size_of::<(u32, [DVec3; 2])>()
                + p.nodes.capacity() * size_of::<Node>()
        };
        let mut bytes = 0;
        for (_, surface) in self.entry.borrow().iter() {
            bytes += surface.parts.capacity() * size_of::<Placed>()
                + surface.index.capacity() * size_of::<(u64, usize)>()
                + surface.nodes.capacity() * size_of::<Node>()
                + surface.order.capacity() * size_of::<usize>()
                + surface.bounds.capacity() * size_of::<Bounds>();
            bytes += surface.parts.iter().map(|p| part(&p.part)).sum::<usize>();
        }
        for kept in self.parts.borrow().values() {
            bytes += kept.iter().map(|(_, p)| part(p)).sum::<usize>();
        }
        for kept in self.shared.borrow().values() {
            bytes += kept.iter().map(|(_, p, _)| part(p)).sum::<usize>();
        }
        bytes
    }
}

/// Which of `scene`'s items the picking surface depends on: those with
/// points (meshes, curves) and every parent above them (their placement
/// and visibility pass down). In scene order.
fn picks_from(scene: &Scene) -> Vec<bool> {
    let index: std::collections::HashMap<u64, usize> = scene
        .items
        .iter()
        .enumerate()
        .map(|(k, i)| (i.id, k))
        .collect();
    let mut keep = vec![false; scene.items.len()];
    for (k, item) in scene.items.iter().enumerate() {
        if item.mesh.point_count() == 0 || keep[k] {
            continue;
        }
        keep[k] = true;
        // Walk up until a parent already kept (or a loop, or the top).
        let mut parent = item.parent;
        while let Some(&p) = parent.and_then(|id| index.get(&id)) {
            if keep[p] {
                break;
            }
            keep[p] = true;
            parent = scene.items[p].parent;
        }
    }
    keep
}
fn picked_items(scene: &Scene) -> Vec<operandi_core::Item> {
    let keep = picks_from(scene);
    scene
        .items
        .iter()
        .zip(keep)
        .filter(|(_, k)| *k)
        .map(|(i, _)| i.clone())
        .collect()
}
/// The items a picking surface was built from (`picked_items`), with the
/// item list's stamp then (stamped_items.rs).
struct Picked {
    stamp: u64,
    items: Vec<operandi_core::Item>,
    /// What a moved Instancer carried its copies by (`Scene::carried`).
    carried: operandi_core::replica_carry::Carried,
}
impl Picked {
    fn of(scene: &Scene) -> Self {
        Self {
            stamp: scene.items.stamp(),
            items: picked_items(scene),
            carried: scene.carried.clone(),
        }
    }
    /// Whether `scene` still shows these items, wherever a moved Instancer
    /// carries its copies. The same stamp answers at once (huge-scene B4:
    /// with 100,000 items, rebuilding the id map and comparing every item
    /// took milliseconds on each pointer move).
    /// Another stamp only says the items were reachable for a change:
    /// they are compared, and a match keeps the new stamp.
    fn same_items(&mut self, scene: &Scene) -> bool {
        if self.stamp == scene.items.stamp() {
            // Until workstream D's counters are trusted everywhere.
            debug_assert!(
                same_picked(&self.items, scene),
                "same item stamp, different items"
            );
            return true;
        }
        super::copy_walks::note(scene.items.len());
        let same = same_picked(&self.items, scene);
        if same {
            self.stamp = scene.items.stamp();
        }
        same
    }
}
/// Whether `stored` (from `picked_items`) still matches `scene`, without
/// copying its items.
fn same_picked(stored: &[operandi_core::Item], scene: &Scene) -> bool {
    let keep = picks_from(scene);
    let mut now = scene
        .items
        .iter()
        .zip(keep)
        .filter_map(|(i, k)| k.then_some(i));
    stored.iter().all(|s| now.next() == Some(s)) && now.next().is_none()
}

impl crate::Operandi {
    /// The surface viewport picking and snapping read: the evaluated
    /// scene's Pick view (AR-01, `operandi_core::evaluate`): the document
    /// scene, except that in a component mode the active mesh with a
    /// Mesh Stack is picked on its geometry at the selected row (MSS-31,
    /// `mesh_stack_selection.rs`).
    /// Builds big meshes' picking parts ahead while nothing is being
    /// edited (`SurfaceCache::warm_up`); looks again soon while the items
    /// haven't held still long enough. From the document scene, not the
    /// evaluated one `pick_surface` reads: with a rig or Mesh Stack that
    /// is made anew on each call, too dear for every frame. A mesh it
    /// changes then just doesn't find its part made ahead.
    pub(crate) fn warm_picking(&self, ctx: &crate::egui::Context) {
        let on = self.editor.session.live.is_none();
        self.surface_cache.warm_on.set(on);
        // Not while the first picture is still filling in either: building
        // parts then took cores from the fill and slowed its frames by
        // about 0.25 s (huge-scene test, Mac, scenes b and c). The fill
        // asks for its own frames, so the next one looks again.
        if !on || self.gpu_memory.fill.waiting > 0 {
            return;
        }
        if self.surface_cache.warm_up(&self.editor.scene) {
            ctx.request_repaint_after(WARM_AFTER);
        }
    }

    pub(crate) fn pick_surface(&self) -> std::sync::Arc<Surface> {
        let scene = self
            .editor
            .evaluated(operandi_core::evaluate::Purpose::Pick);
        // Item mode picks what is drawn: an item whose Mesh Stack makes its
        // mesh (a MeshBlend Item has none of its own) is hit on its shown
        // result. Only the item is picked there, so nothing has to map
        // back to Base Mesh elements; component modes keep the document's
        // meshes (AR-04).
        if self.editor.scene.selection.mode == operandi_core::Mode::Item
            && let Some(shown) = self
                .editor
                .mesh_stack
                .display_scene(&scene, self.editor.base_edit)
        {
            return self.surface_cache.get(&shown, &self.subdivision_cache);
        }
        self.surface_cache.get(&scene, &self.subdivision_cache)
    }
}

/// An item filter for `Surface::pick_in` / `visible_in`: `None` (every
/// item) when `items` is empty.
pub(crate) fn limit(items: &[u64]) -> Option<&[u64]> {
    (!items.is_empty()).then_some(items)
}
/// Convert a screen-space span fraction to its world-space fraction.
pub(crate) fn span_world_parameter(camera: &Camera, t: f32, za: f64, zb: f64) -> f64 {
    let t = t as f64;
    if camera.view == crate::camera::View::Perspective {
        (t / zb) / ((1. - t) / za + t / zb)
    } else {
        t
    }
}
impl std::fmt::Debug for Surface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Surface({} triangles)", self.triangle_count())
    }
}

/// The axis of `bounds`' longest side.
fn longest_axis(bounds: Bounds) -> usize {
    let extent = bounds.max - bounds.min;
    if extent.x >= extent.y && extent.x >= extent.z {
        0
    } else if extent.y >= extent.z {
        1
    } else {
        2
    }
}

/// Polygons from which a part's triangles are made on every core, and
/// triangles from which the two halves of its bounds tree are built side
/// by side: below these the threads cost more than they save.
const PARALLEL_FACES: usize = 16_384;
const PARALLEL_TREE: usize = 32_768;

impl Built {
    /// Triangle `corners` (indices into `points`) of polygon `face`.
    fn of(points: &[DVec3], corners: [u32; 3], face: u32) -> Self {
        let bounds = corners.iter().fold(Bounds::empty(), |b, &c| {
            let p = points[c as usize];
            b.include(Bounds { min: p, max: p })
        });
        Self {
            triangle: Triangle {
                corners,
                face,
                order: 0,
            },
            bounds,
        }
    }
}

/// A run of polygons' share of a part: their triangles (numbered when the
/// runs are joined), each polygon's triangulation as `(face, count)` and
/// the triangles of all of them in one list, and polyline spans.
type FaceRun = (
    Vec<Built>,
    (Vec<(u32, u32)>, Vec<[u32; 3]>),
    Vec<(u32, [DVec3; 2])>,
);

/// Polygons `range` of `item` for its part, at the points `world` (the
/// mesh's points placed): `hidden` ones give nothing, `covered` ones
/// (drawn as smooth surface) only their triangulation.
fn face_run(
    item: &operandi_core::Item,
    world: &[DVec3],
    hidden: &[bool],
    covered: &[bool],
    range: std::ops::Range<usize>,
) -> FaceRun {
    let (mut triangles, mut lines) = (Vec::new(), Vec::new());
    let (mut faces, mut list) = (Vec::new(), Vec::new());
    for fi in range {
        let face = &item.mesh.faces[fi];
        if hidden[fi] {
            continue;
        }
        if let Some(operandi_core::PolygonRepresentation::Polyline {
            closed,
            curve: operandi_core::CurveKind::Bezier,
        }) = item.mesh.attributes.representations.get(fi)
        {
            // Pick the displayed cubic, not the straight cage between its handles.
            use operandi_core::curves::{CurveKind, FREEZE_STEPS, sample};
            let points: Vec<_> = face.vertices.iter().map(|&v| world[v as usize]).collect();
            let mut samples = sample(&points, CurveKind::Bezier, *closed, FREEZE_STEPS);
            if *closed && let Some(&first) = samples.first() {
                samples.push(first);
            }
            lines.extend(
                samples
                    .windows(2)
                    .map(|pair| (fi as u32, [pair[0], pair[1]])),
            );
            continue;
        }
        if item.mesh.is_polyline(fi) {
            lines.extend(
                item.mesh
                    .element_spans(fi)
                    .map(|(a, b)| (fi as u32, [world[a as usize], world[b as usize]])),
            );
            continue;
        }
        // A polygon the ear clipper refuses (a self-crossing outline
        // kept from an import) still draws and picks, as a fan.
        let of_face = item.mesh.surface_triangles(fi).unwrap_or_else(|_| {
            (1..face.vertices.len().saturating_sub(1))
                .map(|i| [0, i, i + 1])
                .collect()
        });
        if !covered[fi] {
            for triangle in &of_face {
                let corners = triangle.map(|i| face.vertices[i]);
                triangles.push(Built::of(world, corners, fi as u32));
            }
        }
        faces.push((fi as u32, of_face.len() as u32));
        list.extend(of_face.iter().map(|t| t.map(|i| i as u32)));
    }
    (triangles, (faces, list), lines)
}

/// The bounds tree over `triangles` (the part's list from `first` on), as
/// `Part::nodes` holds it: a node, then its first half's nodes, then its
/// second half's. The halves of a big list are built on two threads; the
/// tree comes out the same.
fn tree_of(triangles: &mut [Built], first: usize) -> Vec<Node> {
    if triangles.len() < PARALLEL_TREE {
        let mut nodes = Vec::new();
        tree_into(&mut nodes, triangles, first);
        return nodes;
    }
    let (bounds, mid) = halve(triangles);
    let (a, b) = triangles.split_at_mut(mid);
    let (left, right) = rayon::join(|| tree_of(a, first), || tree_of(b, first + mid));
    let (left_at, right_at) = (1, 1 + left.len());
    let mut nodes = Vec::with_capacity(right_at + right.len());
    nodes.push(Node {
        bounds,
        children: Children::Branch(left_at, right_at),
    });
    for (at, half) in [(left_at, left), (right_at, right)] {
        nodes.extend(half.into_iter().map(|mut node| {
            if let Children::Branch(x, y) = &mut node.children {
                *x += at;
                *y += at;
            }
            node
        }));
    }
    nodes
}
/// `tree_of` on this thread, onto the end of `nodes`; returns its node.
fn tree_into(nodes: &mut Vec<Node>, triangles: &mut [Built], first: usize) -> usize {
    let node = nodes.len();
    if triangles.len() <= LEAF_TRIANGLES {
        let bounds = triangles
            .iter()
            .fold(Bounds::empty(), |b, t| b.include(t.bounds));
        nodes.push(Node {
            bounds,
            children: Children::Leaf(first..first + triangles.len()),
        });
        return node;
    }
    let (bounds, mid) = halve(triangles);
    nodes.push(Node {
        bounds,
        children: Children::Leaf(first..first + triangles.len()),
    });
    let (a, b) = triangles.split_at_mut(mid);
    let left = tree_into(nodes, a, first);
    let right = tree_into(nodes, b, first + mid);
    nodes[node].children = Children::Branch(left, right);
    node
}
/// The most triangles a leaf of a part's bounds tree holds.
const LEAF_TRIANGLES: usize = 8;
/// Puts the half of `triangles` lying lower along their bounds' longest
/// axis first; returns the bounds and where the second half starts.
fn halve(triangles: &mut [Built]) -> (Bounds, usize) {
    let bounds = triangles
        .iter()
        .fold(Bounds::empty(), |b, t| b.include(t.bounds));
    let axis = longest_axis(bounds);
    let mid = triangles.len() / 2;
    triangles.select_nth_unstable_by(mid, |a, b| {
        (a.bounds.min[axis] + a.bounds.max[axis])
            .total_cmp(&(b.bounds.min[axis] + b.bounds.max[axis]))
            .then(a.triangle.order.cmp(&b.triangle.order))
    });
    (bounds, mid)
}

/// The polygons of `item` a smooth surface covers (drawn as `evaluated`
/// instead of their cage), and that surface's triangles: a fan per
/// evaluated piece, so picking and hiding follow what is drawn. The
/// pieces' points go on the end of `points` (the mesh's, placed), which
/// their corners index.
fn smooth_triangles(
    item: &operandi_core::Item,
    evaluated: &crate::subdivision_view::Evaluated,
    matrix: glam::DMat4,
    hidden: &[bool],
    points: &mut Vec<DVec3>,
) -> (Vec<bool>, Vec<Built>) {
    let mut covered = hidden.to_vec();
    let mut triangles = Vec::new();
    let base = points.len() as u32;
    points.extend(
        evaluated
            .mesh
            .vertices
            .iter()
            .map(|&v| matrix.transform_point3(v)),
    );
    for (piece, face) in evaluated.mesh.faces.iter().enumerate() {
        let Some(&source) = evaluated.sources.get(piece) else {
            continue;
        };
        if source >= covered.len()
            || hidden[source]
            || !operandi_core::subdivision::is_smooth_polygon(&item.mesh, source)
        {
            continue;
        }
        covered[source] = true;
        for i in 1..face.vertices.len().saturating_sub(1) {
            let corners = [0, i, i + 1].map(|k| base + face.vertices[k]);
            triangles.push(Built::of(points, corners, source as u32));
        }
    }
    (covered, triangles)
}

impl Part {
    /// `item`'s triangles and polylines in world space (`matrix`).
    fn build(
        item: &operandi_core::Item,
        matrix: glam::DMat4,
        smooth: Option<&crate::subdivision_view::SubdivisionCache>,
    ) -> Self {
        let mut out = Self {
            points: item
                .mesh
                .vertices
                .iter()
                .map(|&v| matrix.transform_point3(v))
                .collect(),
            ..Self::default()
        };
        // HID-03: hidden polygons aren't drawn, so they don't pick or
        // hide what is behind them. Marking them covered skips both
        // loops below.
        let faces = item.mesh.polygon_count();
        let hidden = (!item.elements.hidden.is_empty())
            .then(|| operandi_core::Protection::of(&item.mesh, &item.elements))
            .flatten()
            .map(|p| p.face_hidden)
            .unwrap_or_else(|| vec![false; faces]);
        // Cage polygons drawn as smooth surface pick on the evaluated
        // surface, not the invisible cage.
        let (covered, mut built) = match smooth.and_then(|cache| cache.smooth(item)) {
            Some(evaluated) => smooth_triangles(item, &evaluated, matrix, &hidden, &mut out.points),
            None => (hidden.clone(), Vec::new()),
        };
        // The polygons, a run at a time: on every core for a big mesh
        // (its part was 0.3 s for 486k quads on one, at the first hover
        // after every edit), joined in polygon order so the part is the
        // same either way.
        let world = &out.points[..item.mesh.vertices.len()];
        let run = |range: std::ops::Range<usize>| face_run(item, world, &hidden, &covered, range);
        let runs: Vec<FaceRun> = if faces >= PARALLEL_FACES {
            use rayon::prelude::*;
            let size = faces.div_ceil(rayon::current_num_threads() * 4).max(1024);
            (0..faces.div_ceil(size))
                .into_par_iter()
                .map(|r| run(r * size..((r + 1) * size).min(faces)))
                .collect()
        } else {
            vec![run(0..faces)]
        };
        out.corners = Corners::new(faces);
        built.reserve(runs.iter().map(|r| r.0.len()).sum());
        for (triangles, (of_faces, list), lines) in runs {
            built.extend(triangles);
            out.corners.extend(&of_faces, &list);
            out.lines.extend(lines);
        }
        out.set_triangles(built);
        out
    }
    /// Numbers `built` in order, builds the bounds tree over it, and keeps
    /// the triangles without their bounds.
    fn set_triangles(&mut self, mut built: Vec<Built>) {
        for (order, b) in built.iter_mut().enumerate() {
            b.triangle.order = order as u32;
        }
        if !built.is_empty() {
            self.nodes = tree_of(&mut built, 0);
        }
        self.triangles = built.iter().map(|b| b.triangle).collect();
    }
    /// The corner points of `triangle`, one of this part's.
    fn triangle_points(&self, triangle: &Triangle) -> [DVec3; 3] {
        triangle.corners.map(|c| self.points[c as usize])
    }
    fn bounds(&self) -> Bounds {
        let lines = self
            .lines
            .iter()
            .flat_map(|(_, s)| s)
            .fold(Bounds::empty(), |b, &p| {
                b.include(Bounds { min: p, max: p })
            });
        self.nodes
            .first()
            .map_or(lines, |root| root.bounds.include(lines))
    }
    /// The nearest hit of ray `o`, `d` (in the part's space) on the
    /// triangles under `node`, as item `of.0`'s at scene rank `of.1`.
    #[allow(clippy::too_many_arguments)] // recursive walk state
    fn visit(
        &self,
        of: (u64, usize),
        node: usize,
        entry: f64,
        (o, d, least): (DVec3, DVec3, f64),
        hit: &mut Option<RankedHit>,
        tests: &mut usize,
        query: &TriangleQuery<impl Fn(u64) -> bool>,
    ) {
        let limit = query.limit(*hit);
        // The parent already intersected this bound to order its children.
        // Reuse that entry distance; only the nearest-hit limit can shrink
        // while visiting the first sibling. Equality still admits stable ties.
        if entry > limit {
            return;
        }
        match &self.nodes[node].children {
            Children::Leaf(range) => {
                for index in range.clone() {
                    let triangle = &self.triangles[index];
                    *tests += 1;
                    let [a, b, c] = self.triangle_points(triangle);
                    let at = (of.1, triangle.order as usize);
                    if let Some(t) = camera::triangle_hit_over(o, d, a, b, c, least)
                        && query.wins(*hit, (of.0, triangle.face, t), at)
                    {
                        *hit = Some(((of.0, triangle.face, t), at, index));
                    }
                }
            }
            Children::Branch(a, b) => {
                let first = self.nodes[*a].bounds.entry(o, d, limit);
                let second = self.nodes[*b].bounds.entry(o, d, limit);
                let children = if first.unwrap_or(f64::INFINITY) <= second.unwrap_or(f64::INFINITY)
                {
                    [(*a, first), (*b, second)]
                } else {
                    [(*b, second), (*a, first)]
                };
                for (child, entry) in children {
                    if let Some(entry) = entry {
                        self.visit(of, child, entry, (o, d, least), hit, tests, query);
                    }
                }
            }
        }
    }
}

impl Surface {
    #[cfg(test)]
    pub fn new(scene: &Scene) -> Self {
        Self::with_smooth(scene, None)
    }
    /// A surface of `scene` built whole in world space (tests compare the
    /// kept and shared parts against it).
    #[cfg(test)]
    pub fn with_smooth(
        scene: &Scene,
        smooth: Option<&crate::subdivision_view::SubdivisionCache>,
    ) -> Self {
        Self::assemble(scene, |item, matrix| {
            (std::sync::Arc::new(Part::build(item, matrix, smooth)), None)
        })
    }
    /// The surface of `scene`'s item `id` alone: MeshBlend strip picking
    /// (meshblend_strip_pick.rs) picks on that item's drawn result.
    pub fn of_item(scene: &Scene, id: u64) -> Self {
        Self::assemble(scene, |item, matrix| {
            let part = if item.id == id {
                Part::build(item, matrix, None)
            } else {
                Part::default()
            };
            (std::sync::Arc::new(part), None)
        })
    }
    /// The surface of `scene`'s drawn items, each item's part from `part`
    /// (built fresh, or reused by `SurfaceCache`), with its placement when
    /// the part is in the mesh's own space.
    fn assemble(
        scene: &Scene,
        mut part: impl FnMut(&operandi_core::Item, glam::DMat4) -> (std::sync::Arc<Part>, Option<Place>),
    ) -> Self {
        super::copy_walks::note(scene.items.len());
        let mut out = Self::default();
        let mut index = std::collections::HashMap::new();
        // CP-D01: items Display Visible hides aren't drawn, so they neither
        // pick nor hide what's behind them.
        let display_hidden = scene.display_hidden();
        for item in scene
            .items
            .iter()
            .filter(|item| item.visible && !display_hidden.contains(&item.id))
        {
            let Ok(matrix) = scene.kept_world_matrix(item.id) else {
                continue;
            };
            let (part, place) = part(item, matrix);
            if part.triangles.is_empty() && part.lines.is_empty() && part.corners.is_empty() {
                continue;
            }
            let placed = Placed {
                item: item.id,
                part,
                mesh_stamp: item.mesh.stamp(),
                kept: place.as_ref().map(|at| at.to_world),
                place,
                step: None,
            };
            index.insert(item.id, out.parts.len());
            out.bounds.push(placed.bounds());
            if !placed.part.lines.is_empty() {
                out.lined.push(out.parts.len());
            }
            out.parts.push(placed);
        }
        // Only parts with triangles go in the tree; lines are read by
        // `pick_in` directly.
        out.order = (0..out.parts.len())
            .filter(|&k| !out.parts[k].part.triangles.is_empty())
            .collect();
        if !out.order.is_empty() {
            out.build_tree(0, out.order.len());
        }
        out.index = std::sync::Arc::new(index);
        out.carry(&scene.carried);
        out
    }
    /// Puts the parts of items a moved Instancer carries where `carried`
    /// says. The tree keeps its shape and only its boxes are fitted again.
    fn carry(&mut self, carried: &operandi_core::replica_carry::Carried) {
        super::copy_walks::note(self.parts.len());
        let mut moved = false;
        for (placed, bounds) in self.parts.iter_mut().zip(&mut self.bounds) {
            if placed.carry(carried.of(placed.item)) {
                *bounds = placed.bounds();
                moved = true;
            }
        }
        if !moved {
            return;
        }
        // Children come after their parents.
        for k in (0..self.nodes.len()).rev() {
            let bounds = match &self.nodes[k].children {
                Children::Leaf(range) => self.order[range.clone()]
                    .iter()
                    .fold(Bounds::empty(), |b, &part| b.include(self.bounds[part])),
                Children::Branch(a, b) => self.nodes[*a].bounds.include(self.nodes[*b].bounds),
            };
            self.nodes[k].bounds = bounds;
        }
    }
    fn build_tree(&mut self, start: usize, end: usize) -> usize {
        let bounds = self.order[start..end]
            .iter()
            .fold(Bounds::empty(), |b, &k| b.include(self.bounds[k]));
        let node = self.nodes.len();
        self.nodes.push(Node {
            bounds,
            children: Children::Leaf(start..end),
        });
        if end - start > 2 {
            let axis = longest_axis(bounds);
            let mid = start + (end - start) / 2;
            let all = &self.bounds;
            self.order[start..end].select_nth_unstable_by(mid - start, |&a, &b| {
                (all[a].min[axis] + all[a].max[axis])
                    .total_cmp(&(all[b].min[axis] + all[b].max[axis]))
                    .then(a.cmp(&b))
            });
            let left = self.build_tree(start, mid);
            let right = self.build_tree(mid, end);
            self.nodes[node].children = Children::Branch(left, right);
        }
        node
    }
    #[cfg(test)]
    pub fn corners(&self, item: u64, face: usize) -> &[[u32; 3]] {
        self.visible_corners(item, face).unwrap_or_default()
    }
    /// Triangulation of a shown surface polygon, including a smooth cage
    /// polygon. Hidden polygons have no entry.
    pub fn visible_corners(&self, item: u64, face: usize) -> Option<&[[u32; 3]]> {
        self.index
            .get(&item)
            .and_then(|&k| self.parts[k].part.corners.get(face))
    }
    fn triangle_count(&self) -> usize {
        self.parts.iter().map(|p| p.part.triangles.len()).sum()
    }
    #[allow(clippy::too_many_arguments)] // recursive walk state
    fn visit(
        &self,
        node: usize,
        entry: f64,
        o: DVec3,
        d: DVec3,
        hit: &mut Option<RankedHit>,
        tests: &mut usize,
        query: &TriangleQuery<impl Fn(u64) -> bool>,
    ) {
        let limit = query.limit(*hit);
        if entry > limit {
            return;
        }
        match &self.nodes[node].children {
            Children::Leaf(range) => {
                for &k in &self.order[range.clone()] {
                    let placed = &self.parts[k];
                    // An item filter skips other items: the ray passes
                    // through them.
                    if !(query.allows)(placed.item) {
                        continue;
                    }
                    let limit = query.limit(*hit);
                    let ray = placed.ray(o, d);
                    if let Some(entry) = placed.part.nodes[0].bounds.entry(ray.0, ray.1, limit) {
                        placed
                            .part
                            .visit((placed.item, k), 0, entry, ray, hit, tests, query);
                    }
                }
            }
            Children::Branch(a, b) => {
                let first = self.nodes[*a].bounds.entry(o, d, limit);
                let second = self.nodes[*b].bounds.entry(o, d, limit);
                let children = if first.unwrap_or(f64::INFINITY) <= second.unwrap_or(f64::INFINITY)
                {
                    [(*a, first), (*b, second)]
                } else {
                    [(*b, second), (*a, first)]
                };
                for (child, entry) in children {
                    if let Some(entry) = entry {
                        self.visit(child, entry, o, d, hit, tests, query);
                    }
                }
            }
        }
    }
    #[cfg(test)]
    fn query(&self, o: DVec3, d: DVec3) -> (Option<Hit>, usize) {
        self.query_in(o, d, None)
    }
    /// `query` seeing only `only`'s triangles when it is set.
    fn query_in(&self, o: DVec3, d: DVec3, only: Option<&[u64]>) -> (Option<Hit>, usize) {
        let (hit, tests) = self.query_triangles(o, d, only);
        (hit.map(|(hit, _, _)| hit), tests)
    }

    fn query_triangles(
        &self,
        o: DVec3,
        d: DVec3,
        only: Option<&[u64]>,
    ) -> (Option<RankedHit>, usize) {
        self.trace_triangles(
            o,
            d,
            &TriangleQuery {
                near: 0.,
                far: f64::INFINITY,
                stable_ids: false,
                allows: |item| only.is_none_or(|only| only.contains(&item)),
            },
        )
    }

    fn trace_triangles(
        &self,
        o: DVec3,
        d: DVec3,
        query: &TriangleQuery<impl Fn(u64) -> bool>,
    ) -> (Option<RankedHit>, usize) {
        let mut hit = None;
        let mut tests = 0;
        if let Some(root) = self.nodes.first()
            && let Some(entry) = root.bounds.entry(o, d, query.far)
        {
            self.visit(0, entry, o, d, &mut hit, &mut tests, query);
        }
        (hit, tests)
    }

    /// API 4 front-face query on the same BVH as ordinary picks. The
    /// mesh stamp belongs to the evaluated surface, even for generated faces.
    #[allow(dead_code)] // Called by the API 4 viewport adapter.
    pub(crate) fn kit_face(
        &self,
        scene: &Scene,
        ray: WorldRay,
        filter: FaceFilter<'_>,
    ) -> Option<(FaceHit, u64)> {
        let ((item, face, distance), (part, _), triangle) = self
            .trace_triangles(
                ray.origin(),
                ray.direction(),
                &TriangleQuery {
                    near: ray.near(),
                    far: ray.far(),
                    stable_ids: true,
                    allows: |id| {
                        scene.item(id).is_some_and(|item| {
                            filter.allows(item.id, item.is_viewport_selectable())
                        })
                    },
                },
            )
            .0?;
        let placed = &self.parts[part];
        let [a, b, c] = placed
            .part
            .triangle_points(&placed.part.triangles[triangle])
            .map(|point| placed.world(point));
        Some((
            FaceHit {
                item,
                face,
                distance,
                normal: (b - a).cross(c - a).normalize_or_zero(),
            },
            placed.mesh_stamp,
        ))
    }

    /// The actual triangle point and normal under the pointer, including
    /// evaluated geometry. Polylines have no surface normal.
    pub(crate) fn pick_point_normal(
        &self,
        camera: &Camera,
        p: Pos2,
        r: Rect,
    ) -> Option<(DVec3, DVec3)> {
        let (origin, direction) = camera.ray(p, r);
        let ((_, _, distance), (part, _), triangle) =
            self.query_triangles(origin, direction, None).0?;
        let placed = &self.parts[part];
        let [a, b, c] = placed
            .part
            .triangle_points(&placed.part.triangles[triangle])
            .map(|point| placed.world(point));
        let normal = (b - a).cross(c - a).normalize_or_zero();
        let normal = if normal.dot(direction) > 0. {
            -normal
        } else {
            normal
        };
        Some((origin + direction * distance, normal))
    }

    pub fn pick(&self, camera: &Camera, p: Pos2, r: Rect) -> Option<Hit> {
        self.pick_in(camera, p, r, None)
    }
    /// Every polygon the segment `a`..`b` passes through, strictly between
    /// its ends: (item, face, fraction along the segment). Intersection
    /// snapping (SN2-31) reads it.
    pub fn segment_hits(&self, a: DVec3, b: DVec3) -> Vec<(u64, u32, f64)> {
        let length = (b - a).length();
        let mut out = Vec::new();
        if length < 1e-12 {
            return out;
        }
        let d = (b - a) / length;
        for placed in &self.parts {
            let part = &placed.part;
            // The segment as the part sees it, the same distances along it.
            let (a, d, least) = placed.ray(a, d);
            let mut stack = vec![0usize];
            while let Some(node) = stack.pop() {
                let Some(n) = part.nodes.get(node) else {
                    continue;
                };
                if n.bounds.entry(a, d, length).is_none() {
                    continue;
                }
                match &n.children {
                    Children::Leaf(range) => {
                        for t in &part.triangles[range.clone()] {
                            let [p, q, r] = part.triangle_points(t);
                            // Either side: an edge may pass through from behind.
                            let hit = camera::triangle_hit_over(a, d, p, q, r, least)
                                .or_else(|| camera::triangle_hit_over(a, d, p, r, q, least));
                            if let Some(at) = hit
                                && at > length * 1e-6
                                && at < length * (1. - 1e-6)
                            {
                                out.push((placed.item, t.face, at / length));
                            }
                        }
                    }
                    Children::Branch(x, y) => {
                        stack.push(*x);
                        stack.push(*y);
                    }
                }
            }
        }
        out.sort_by(|x, y| x.2.total_cmp(&y.2));
        out.dedup_by(|x, y| x.0 == y.0 && x.1 == y.1);
        out
    }
    /// The polygon under `p` (item, face, distance along the pointer's
    /// ray), ignoring curves and polylines: what Polygon snapping lands on.
    pub fn polygon_under(&self, camera: &Camera, p: Pos2, r: Rect) -> Option<Hit> {
        let (o, d) = camera.ray(p, r);
        self.query_in(o, d, None).0
    }
    /// `pick` limited to the items in `only` when it is set: other items neither
    /// pick nor hide it (Pick Other Meshes in Component Modes off).
    pub fn pick_in(&self, camera: &Camera, p: Pos2, r: Rect, only: Option<&[u64]>) -> Option<Hit> {
        let (o, d) = camera.ray(p, r);
        let hit = self.query_in(o, d, only).0;
        let mut line: Option<(f32, Hit)> = None;
        // The view basis once, not per line end.
        let projector = camera.projector(r);
        let (_, _, _, forward) = camera.basis();
        super::copy_walks::note(self.lined.len());
        for &k in &self.lined {
            let (placed, bounds) = (&self.parts[k], &self.bounds[k]);
            let item = placed.item;
            let part = &placed.part;
            if only.is_some_and(|only| !only.contains(&item))
                || bounds.misses(o, d, |far| camera.metres_per_pixel(far, r), forward)
            {
                continue;
            }
            for &(element, ends) in &part.lines {
                let [a, b] = ends.map(|p| placed.world(p));
                if let (Some((qa, za)), Some((qb, zb))) =
                    (projector.project(a), projector.project(b))
                {
                    let delta = qb - qa;
                    let t = ((p - qa).dot(delta) / delta.length_sq().max(1e-8)).clamp(0., 1.);
                    // Screen interpolation is perspective divided. Recover the
                    // geometric span parameter before comparing against surface depth.
                    let t = span_world_parameter(camera, t, za, zb);
                    let world = a.lerp(b, t);
                    let depth = (world - o).dot(d);
                    let distance = crate::input::segment_distance(p, qa, qb);
                    if distance < LINE_REACH
                        && depth > 0.
                        && self.visible_in(camera, world, r, only)
                        && hit.is_none_or(|h| depth <= h.2 + 1e-5)
                        && line.is_none_or(|(old, h)| {
                            distance < old || (distance == old && depth < h.2)
                        })
                    {
                        // Match direct edge picking: nearest screen span first,
                        // then depth. A neighboring span near a corner must not
                        // replace the exact projected hit with a shallower endpoint.
                        line = Some((distance, (item, element, depth)));
                    }
                }
            }
        }
        line.map(|(_, hit)| hit).or(hit)
    }
    pub fn visible(&self, camera: &Camera, world: DVec3, r: Rect) -> bool {
        self.visible_in(camera, world, r, None)
    }
    /// `visible` with only `only`'s surfaces able to hide `world` when
    /// it is set.
    pub fn visible_in(&self, camera: &Camera, world: DVec3, r: Rect, only: Option<&[u64]>) -> bool {
        if camera.project(world, r).is_none() {
            return false;
        }
        // Aim the ray at `world` itself. Going through its screen position
        // (f32) moved the ray off the point by the rounding, and on a
        // surface seen at an angle a neighbouring polygon then lay in front
        // by more than the tolerance: points hid behind their own polygons,
        // more often the larger the scene (the lasso missed points on a
        // 10 m sphere). The tolerance also grows with depth for that reason.
        let (eye, _, _, forward) = camera.basis();
        let (o, d) = if camera.view == crate::camera::View::Perspective {
            (eye, (world - eye).normalize())
        } else {
            // From the front of the drawn slab (`Camera::ortho_depth`), as
            // `Camera::ray` does, so surfaces the zoomed-in eye has passed
            // still hide what lies behind them.
            let front = (world - eye).dot(forward) + camera.ortho_depth().0;
            (world - forward * front, forward)
        };
        let depth = (world - o).dot(d);
        let tolerance = 1e-5_f64.max(depth.abs() * 1e-6);
        self.query_in(o, d, only)
            .0
            .is_none_or(|(_, _, t)| t + tolerance >= depth)
    }
    /// Every triangle as (scene-order rank, item, face, corners).
    #[cfg(test)]
    fn triangle_list(&self) -> Vec<(Rank, u64, u32, [DVec3; 3])> {
        let mut out: Vec<_> = self
            .parts
            .iter()
            .enumerate()
            .flat_map(|(k, p)| {
                p.part.triangles.iter().map(move |t| {
                    let points = p.part.triangle_points(t).map(|q| p.world(q));
                    ((k, t.order as usize), p.item, t.face, points)
                })
            })
            .collect();
        out.sort_by_key(|x| x.0);
        out
    }
    /// Every polyline span as (item, element, ends), in scene order.
    #[cfg(test)]
    fn line_list(&self) -> Vec<(u64, u32, [DVec3; 2])> {
        self.parts
            .iter()
            .flat_map(|p| {
                p.part
                    .lines
                    .iter()
                    .map(move |&(e, s)| (p.item, e, s.map(|q| p.world(q))))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Mode, View, pos2, vec2};
    use operandi_core::{Face, Mesh, RadialParameters};

    fn sphere(sides: u32, segments: u32) -> Scene {
        let mut scene = Scene::default();
        scene.new_mesh().unwrap();
        scene.active_mut().unwrap().mesh = operandi_core::radial::globe_geometry(
            DVec3::ZERO,
            RadialParameters {
                radius: DVec3::ONE,
                sides,
                segments,
            },
        )
        .unwrap()
        .into();
        scene
    }
    // Independent exhaustive traversal retains the original scene/face/corner
    // ordering and sidedness, without bounds pruning or reordered triangles.
    fn reference(scene: &Scene) -> Vec<(u64, u32, [DVec3; 3])> {
        scene
            .items
            .iter()
            .filter(|i| i.visible)
            .flat_map(|i| {
                i.mesh.faces.iter().enumerate().flat_map(move |(fi, f)| {
                    // Same fan fallback as `Surface::new` for refused shapes.
                    i.mesh
                        .surface_triangles(fi)
                        .unwrap_or_else(|_| {
                            (1..f.vertices.len().saturating_sub(1))
                                .map(|k| [0, k, k + 1])
                                .collect()
                        })
                        .into_iter()
                        .map(move |tri| {
                            (
                                i.id,
                                fi as u32,
                                tri.map(|c| {
                                    i.transform.point(i.mesh.vertices[f.vertices[c] as usize])
                                }),
                            )
                        })
                })
            })
            .collect()
    }
    fn brute(triangles: &[(u64, u32, [DVec3; 3])], o: DVec3, d: DVec3) -> Option<Hit> {
        let mut hit = None;
        for &(item, face, [a, b, c]) in triangles {
            if let Some(t) = camera::triangle_hit_over(o, d, a, b, c, camera::TRIANGLE_HIT_LEAST)
                && hit.is_none_or(|(_, _, old)| t < old)
            {
                hit = Some((item, face, t));
            }
        }
        hit
    }
    fn assert_cached_matches_fresh(cache: &mut SurfaceCache, scene: &Scene) {
        let actual = cache.get(scene, &Default::default());
        let fresh = Surface::new(scene);
        let corners = |s: &Surface| {
            s.parts
                .iter()
                .map(|p| (p.item, p.part.corners.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(corners(&actual), corners(&fresh));
        assert_eq!(actual.triangle_list(), fresh.triangle_list());
        assert_eq!(actual.line_list(), fresh.line_list());
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(700., 700.));
        for view in [View::Perspective, View::Front, View::Top] {
            let camera = Camera {
                view,
                ..Default::default()
            };
            for point in [pos2(100., 100.), pos2(350., 350.), pos2(500., 320.)] {
                assert_eq!(
                    actual.pick(&camera, point, rect),
                    fresh.pick(&camera, point, rect)
                );
            }
            for point in [DVec3::ZERO, DVec3::new(0.3, 0.2, 0.)] {
                assert_eq!(
                    actual.visible(&camera, point, rect),
                    fresh.visible(&camera, point, rect)
                );
            }
        }
    }

    #[test]
    fn editing_one_item_rebuilds_only_its_part() {
        let mut scene = sphere(8, 4);
        for k in 1..5 {
            scene.new_mesh().unwrap();
            scene.items[k].mesh = scene.items[0].mesh.clone();
            scene.items[k].transform.translation.x = 3. * k as f64;
        }
        let cache = SurfaceCache::default();
        let _ = cache.get(&scene, &Default::default());
        let parts = cache.part_builds();
        scene.items[2].mesh.vertices[0].z += 0.3;
        let _ = cache.get(&scene, &Default::default());
        assert_eq!(cache.part_builds(), parts + 1, "one mesh edited");
        // Moving a parent moves its children too: both rebuild.
        scene.items[4].parent = Some(scene.items[3].id);
        scene.items[3].transform.translation.y = 1.;
        let _ = cache.get(&scene, &Default::default());
        assert_eq!(
            cache.part_builds(),
            parts + 3,
            "a parent and its child moved"
        );
        // Hiding one drops its part; showing it again finds the scene
        // before it was hidden still kept.
        scene.items[1].visible = false;
        let _ = cache.get(&scene, &Default::default());
        assert_eq!(cache.part_builds(), parts + 3);
        scene.items[1].visible = true;
        let _ = cache.get(&scene, &Default::default());
        assert_eq!(cache.part_builds(), parts + 3);
        // Once that scene is gone too, showing it builds its part once.
        scene.items[1].visible = false;
        let _ = cache.get(&scene, &Default::default());
        scene.items[0].transform.translation.y = 1.;
        let _ = cache.get(&scene, &Default::default());
        let before = cache.part_builds();
        scene.items[1].visible = true;
        let _ = cache.get(&scene, &Default::default());
        assert_eq!(cache.part_builds(), before + 1);
        let mut cache = cache;
        assert_cached_matches_fresh(&mut cache, &scene);
    }

    /// `surface`'s hits against a surface of `scene` built whole in world
    /// space, and against every triangle tested in turn: rays at each
    /// item from all round, and segments through each.
    fn assert_hits_as_in_world_space(surface: &Surface, scene: &Scene) {
        let fresh = Surface::new(scene);
        let triangles = reference(scene);
        let same = |a: Option<Hit>, b: Option<Hit>, what: &str| match (a, b) {
            (Some(a), Some(b)) => {
                assert_eq!((a.0, a.1), (b.0, b.1), "{what}");
                assert!((a.2 - b.2).abs() < 1e-9 * b.2.abs().max(1.), "{what}");
            }
            (a, b) => assert_eq!(a, b, "{what}"),
        };
        let mut rays = 0;
        for item in &scene.items {
            let centre = item.transform.translation;
            for k in 0..24 {
                let (turn, tilt) = (k as f64 * 1.37, (k as f64 * 0.61).sin());
                let from = DVec3::new(turn.cos(), tilt, turn.sin()).normalize();
                // Off the centre, so the ray meets the polygons at a slant.
                let aim = centre + DVec3::new(0.21, -0.13, 0.17) * (1. + k as f64 * 0.05);
                let (o, d) = (aim + from * 12., -from);
                let hit = surface.query(o, d).0;
                same(hit, fresh.query(o, d).0, "against a world-space surface");
                if k % 6 == 0 {
                    same(hit, brute(&triangles, o, d), "against every triangle");
                }
                rays += hit.is_some() as usize;
                let (a, b) = (aim + from * 3., aim - from * 3.);
                let (through, expected) = (surface.segment_hits(a, b), fresh.segment_hits(a, b));
                assert_eq!(through.len(), expected.len());
                for (x, y) in through.iter().zip(&expected) {
                    assert_eq!((x.0, x.1), (y.0, y.1));
                    assert!((x.2 - y.2).abs() < 1e-9);
                }
            }
        }
        assert!(rays > 12 * scene.items.len(), "most rays hit: {rays}");
    }

    /// A big mesh picks on one part, in the mesh's own space, for every
    /// item that shows it; moving, turning or scaling one builds nothing
    /// (forum report, 2026-12-02: 0.3 s per Mesh Instance of a 486k-quad
    /// model, and again after each move).
    #[test]
    fn big_meshes_parts_are_built_ahead_once_the_items_hold_still() {
        let mut scene = sphere(230, 115);
        scene.new_mesh().unwrap();
        scene.items[1].mesh = scene.items[0].mesh.clone();
        scene.items[1].transform.translation.x = 4.;
        let cache = SurfaceCache::default();
        // Not at once: the items have to hold still first.
        assert!(cache.warm_up(&scene));
        assert!(cache.warming.borrow().is_empty());
        std::thread::sleep(WARM_AFTER);
        assert!(!cache.warm_up(&scene), "started");
        assert_eq!(
            cache.warming.borrow().len(),
            1,
            "one part for the shared mesh"
        );
        assert!(!cache.warm_up(&scene), "nothing more for the same items");
        // The click takes the part made ahead, and it is the part a build
        // on the spot makes.
        let surface = cache.get(&scene, &Default::default());
        assert!(cache.warming.borrow().is_empty());
        assert_hits_as_in_world_space(&surface, &scene);
        let fresh = SurfaceCache::default().get(&scene, &Default::default());
        assert_eq!(surface.triangle_list(), fresh.triangle_list());
        // An edit starts the wait again.
        scene.items[0].transform.translation.y = 1.;
        assert!(cache.warm_up(&scene));
    }

    #[test]
    fn big_meshes_share_one_part_and_moving_them_builds_nothing() {
        let mut scene = sphere(230, 115);
        assert!(scene.items[0].mesh.polygon_count() >= crate::gpu_scene::OWN_SPACE_POLYGONS);
        for k in 1..4 {
            scene.new_mesh().unwrap();
            scene.items[k].mesh = scene.items[0].mesh.clone();
            scene.items[k].transform.translation.x = 4. * k as f64;
        }
        scene.items[1].transform.rotation = DVec3::new(0.3, 0.7, 0.1);
        scene.items[1].transform.scale = DVec3::new(1.5, 0.5, 2.);
        // Mirrored: a part at its own place, as before.
        scene.items[2].transform.scale.x = -1.;
        let cache = SurfaceCache::default();
        let surface = cache.get(&scene, &Default::default());
        assert_eq!(
            cache.part_builds(),
            2,
            "the shared part and the mirrored item's"
        );
        assert_hits_as_in_world_space(&surface, &scene);
        // Moved, turned and scaled: the same part, placed anew.
        scene.items[1].transform.translation.y = 2.;
        scene.items[3].transform.rotation.z = 1.;
        scene.items[0].transform.scale = DVec3::splat(0.4);
        let surface = cache.get(&scene, &Default::default());
        assert_eq!(cache.part_builds(), 2);
        assert_hits_as_in_world_space(&surface, &scene);
        // Snapping's cage surface takes the same parts (these polygons
        // have no smooth surface, so their cage is what picking holds):
        // nothing is built for the three, and it hits as one built whole.
        let cage = cache.cage(&scene);
        assert_eq!(cache.part_builds(), 2);
        assert_hits_as_in_world_space(&cage, &scene);
        // The scene before the move is still kept, and costs nothing either.
        scene.items[1].transform.translation.y = 0.;
        let _ = cache.get(&scene, &Default::default());
        assert_eq!(cache.part_builds(), 2);
        // An edit of the mesh they share builds its part once for all.
        let mut mesh = (*scene.items[0].mesh).clone();
        mesh.vertices[0] *= 1.3;
        let mesh: operandi_core::MeshSlot = mesh.into();
        for k in [0, 1, 3] {
            scene.items[k].mesh = mesh.clone();
        }
        let surface = cache.get(&scene, &Default::default());
        assert_eq!(cache.part_builds(), 3);
        assert_hits_as_in_world_space(&surface, &scene);
        // Hidden polygons on one of them: a part of its own.
        scene.items[3].elements.hidden.faces = (0..200).collect();
        let surface = cache.get(&scene, &Default::default());
        assert_eq!(cache.part_builds(), 4);
        assert!(surface.visible_corners(scene.items[3].id, 0).is_none());
        assert!(surface.visible_corners(scene.items[1].id, 0).is_some());
    }

    /// A part's triangle stays small: a part holds one per drawn
    /// triangle, so its size is most of a big scene's picking memory
    /// (136 bytes each made a 48M-triangle scan's surface about 15 GB).
    #[test]
    fn a_picking_triangle_takes_20_bytes() {
        assert_eq!(std::mem::size_of::<Triangle>(), 20);
    }

    /// Hidden polygons have no triangulation entry, shown ones do (even
    /// one drawn as smooth surface), and an item without any has none.
    #[test]
    fn corners_keep_entries_only_for_shown_polygons() {
        let mut c = Corners::new(4);
        assert!(c.is_empty() && c.get(0).is_none() && c.get(9).is_none());
        c.extend(&[(1, 2), (3, 0)], &[[0, 1, 2], [0, 2, 3]]);
        assert!(!c.is_empty());
        assert_eq!(c.get(0), None);
        assert_eq!(c.get(1), Some(&[[0, 1, 2], [0, 2, 3]][..]));
        assert_eq!(c.get(2), None);
        assert_eq!(c.get(3), Some(&[][..]));
        c.extend(&[(2, 1)], &[[2, 1, 0]]);
        assert_eq!(c.get(2), Some(&[[2, 1, 0]][..]));
        assert_eq!(c.get(1).map(<[_]>::len), Some(2));
    }

    /// A big mesh's part, made on every core, is the part one thread
    /// makes: the same triangles in the same order under the same tree.
    #[test]
    fn a_part_made_on_every_core_is_the_one_made_on_one() {
        let scene = sphere(230, 115);
        let item = &scene.items[0];
        let faces = item.mesh.polygon_count();
        let part = Part::build(item, glam::DMat4::IDENTITY, None);
        assert!(faces >= PARALLEL_FACES && part.triangles.len() >= PARALLEL_TREE);
        let none = vec![false; faces];
        let (mut built, (of_faces, list), lines) =
            face_run(item, &item.mesh.vertices, &none, &none, 0..faces);
        for (order, b) in built.iter_mut().enumerate() {
            b.triangle.order = order as u32;
        }
        let mut nodes = Vec::new();
        tree_into(&mut nodes, &mut built, 0);
        let triangles: Vec<Triangle> = built.iter().map(|b| b.triangle).collect();
        let mut corners = Corners::new(faces);
        corners.extend(&of_faces, &list);
        let listed =
            |t: &[Triangle]| -> Vec<_> { t.iter().map(|t| (t.corners, t.face, t.order)).collect() };
        let tree = |n: &[Node]| -> Vec<_> {
            n.iter()
                .map(|n| {
                    let children = match &n.children {
                        Children::Leaf(r) => (true, r.start, r.end),
                        Children::Branch(a, b) => (false, *a, *b),
                    };
                    (n.bounds.min.to_array(), n.bounds.max.to_array(), children)
                })
                .collect()
        };
        assert!(listed(&part.triangles) == listed(&triangles));
        assert!(tree(&part.nodes) == tree(&nodes));
        assert_eq!(part.corners, corners);
        assert_eq!(part.points, item.mesh.vertices);
        assert!(part.lines.is_empty() && lines.is_empty());
    }

    /// Timing probe for huge-scene B4: with 100,000 one-triangle items,
    /// how long the picking cache takes to see that nothing changed
    /// (`get` and the rollover's `settled`, after the first build). Run
    /// with `cargo test --release -p operandi-app -- pick_cache_hit_time --ignored --nocapture`.
    #[test]
    #[ignore = "timing probe"]
    fn pick_cache_hit_time() {
        let items = 100_000;
        let mut scene = Scene::default();
        for k in 0..items {
            scene.new_mesh_named(Some(format!("Part {k}"))).unwrap();
            let item = scene.items.last_mut().unwrap();
            item.mesh = Mesh {
                vertices: vec![DVec3::ZERO, DVec3::X, DVec3::Y],
                faces: vec![Face {
                    vertices: vec![0, 1, 2],
                    uv: None,
                    material: "Default".into(),
                    smooth: false,
                    part: None,
                    material_label: None,
                }]
                .into(),
                ..Default::default()
            }
            .into();
            item.transform.translation.x = k as f64;
        }
        let cache = SurfaceCache::default();
        let smooth = Default::default();
        let start = std::time::Instant::now();
        let first = cache.get(&scene, &smooth);
        let _ = cache.settled(&scene);
        println!("B4 {items} items: first build {:.2?}", start.elapsed());
        for _ in 0..3 {
            let start = std::time::Instant::now();
            let again = cache.get(&scene, &smooth);
            let get = start.elapsed();
            let start = std::time::Instant::now();
            assert!(cache.settled(&scene));
            let settled = start.elapsed();
            assert!(std::sync::Arc::ptr_eq(&first, &again));
            println!("B4 {items} items, nothing changed: get {get:.2?}, settled {settled:.2?}");
        }
    }

    #[test]
    fn many_small_parts_built_on_every_core_match_one_at_a_time() {
        // Enough small meshes for `prebuild`, one of them moved and one
        // edited after the first build so some parts are kept and some
        // built again.
        let mut scene = sphere(8, 4);
        for k in 0..(PARALLEL_PARTS as u32 * 3) {
            scene.new_mesh().unwrap();
            let item = scene.items.last_mut().unwrap();
            item.mesh = operandi_core::radial::globe_geometry(
                DVec3::new(k as f64 * 0.1, 0., 0.),
                RadialParameters {
                    radius: DVec3::splat(0.2),
                    sides: 6,
                    segments: 3,
                },
            )
            .unwrap()
            .into();
        }
        let mut cache = SurfaceCache::default();
        assert_cached_matches_fresh(&mut cache, &scene);
        let builds = cache.part_builds();
        scene.items[3].transform.translation.y = 0.5;
        scene.items[5].visible = false;
        assert_cached_matches_fresh(&mut cache, &scene);
        assert_eq!(cache.part_builds(), builds + 1, "only the moved item");
    }

    /// The rollover waits for many small parts to be made ahead rather than
    /// building them itself, then finds them made; one edited item rolls
    /// over at once.
    #[test]
    fn the_rollover_waits_for_many_parts_made_ahead() {
        let mut scene = sphere(8, 4);
        for k in 0..(PARALLEL_PARTS as u32 * 3) {
            scene.new_mesh().unwrap();
            let item = scene.items.last_mut().unwrap();
            item.mesh = operandi_core::radial::globe_geometry(
                DVec3::new(k as f64 * 0.1, 0., 0.),
                RadialParameters {
                    radius: DVec3::splat(0.2),
                    sides: 6,
                    segments: 3,
                },
            )
            .unwrap()
            .into();
        }
        let cache = SurfaceCache::default();
        assert!(!cache.hover_waits(&scene), "no warm-up running: as before");
        cache.warm_on.set(true);
        assert!(cache.warm_up(&scene));
        assert!(cache.hover_waits(&scene), "not held still yet");
        std::thread::sleep(WARM_AFTER);
        assert!(!cache.warm_up(&scene), "started");
        let made = cache.small_warming.borrow().as_ref().unwrap().1.clone();
        made.wait();
        assert!(!cache.hover_waits(&scene), "made");
        let surface = cache.get(&scene, &Default::default());
        assert_eq!(cache.part_builds(), scene.items.len() as u64);
        assert!(cache.small_warming.borrow().is_none(), "taken");
        let fresh = SurfaceCache::default().get(&scene, &Default::default());
        assert_eq!(surface.triangle_list(), fresh.triangle_list());
        // One item moved: one part to build, no wait.
        scene.items[3].transform.translation.y = 0.5;
        assert!(cache.warm_up(&scene));
        assert!(!cache.hover_waits(&scene));
    }

    /// The picking cache's quick answer (huge-scene B4) needs frames that
    /// change nothing to leave the item list's stamp alone: a frame that
    /// borrowed the items mutably for nothing would send every pointer
    /// move back to comparing every item.
    #[test]
    fn idle_frames_keep_the_item_stamp() {
        let mut a = crate::tests::box_app();
        let ctx = crate::egui::Context::default();
        crate::theme::install(&ctx);
        let size = vec2(1440., 900.);
        for _ in 0..3 {
            crate::tests::draw(&mut a, &ctx, size, vec![]);
        }
        let stamp = a.editor.scene.items.stamp();
        let over = pos2(720., 450.);
        for _ in 0..3 {
            crate::tests::draw(&mut a, &ctx, size, vec![]);
            crate::tests::draw(
                &mut a,
                &ctx,
                size,
                vec![crate::egui::Event::PointerMoved(over)],
            );
        }
        assert_eq!(a.editor.scene.items.stamp(), stamp);
    }

    #[test]
    fn two_scenes_asked_in_turn_are_each_built_once() {
        // The view asks with the shown scene (a stack result) and clicks
        // with the document's (its Base Mesh): asking in turn rebuilt both
        // every time.
        let shown = sphere(8, 4);
        let mut document = shown.clone();
        document.items[0].mesh = Default::default();
        let cache = SurfaceCache::default();
        let a = cache.get(&shown, &Default::default());
        let b = cache.get(&document, &Default::default());
        let builds = cache.builds();
        for _ in 0..3 {
            assert!(std::sync::Arc::ptr_eq(
                &a,
                &cache.get(&shown, &Default::default())
            ));
            assert!(std::sync::Arc::ptr_eq(
                &b,
                &cache.get(&document, &Default::default())
            ));
            assert!(cache.settled(&shown) && cache.settled(&document));
        }
        assert_eq!(cache.builds(), builds, "no rebuilds");
        // A third scene pushes out the one asked least recently.
        let mut moved = shown.clone();
        moved.items[0].transform.translation.x = 1.;
        let _ = cache.get(&moved, &Default::default());
        let _ = cache.get(&document, &Default::default());
        assert_eq!(cache.builds(), builds + 1);
        let _ = cache.get(&shown, &Default::default());
        assert_eq!(cache.builds(), builds + 2);
    }

    #[test]
    fn cache_matches_fresh_after_scene_mutations_and_history() {
        use crate::{Command, Editor, Parameters, Tool};
        let mut scene = sphere(8, 4);
        scene.new_mesh().unwrap();
        scene.items[1].parent = Some(1);
        scene.items[0].transform.rotation = DVec3::new(0.2, 0.4, 0.1);
        scene.items[0].transform.scale = DVec3::new(2., 0.5, 1.5);
        scene.items[1].mesh = scene.items[0].mesh.clone();
        scene.items[1].transform.rotation = DVec3::new(-0.3, 0.1, 0.2);
        scene.items[1].transform.scale = DVec3::new(0.8, 1.4, 0.6);
        scene.new_mesh().unwrap();
        scene.items[2].parent = Some(2);
        scene.items[2].mesh = scene.items[0].mesh.clone();
        scene.items[2].transform.rotation = DVec3::new(0.1, -0.2, 0.3);
        scene.items[2].transform.scale = DVec3::new(1.1, 0.7, 1.3);
        let mut cache = SurfaceCache::default();
        assert_cached_matches_fresh(&mut cache, &scene);
        let cached = cache.get(&scene, &Default::default());
        assert!(std::sync::Arc::ptr_eq(
            &cached,
            &cache.get(&scene, &Default::default())
        ));
        scene.items[0].visible = false; // hidden parent, visible child
        assert_cached_matches_fresh(&mut cache, &scene);
        scene.items[1].visible = false;
        assert_cached_matches_fresh(&mut cache, &scene);
        scene.items[1].visible = true;
        scene.items[1].mesh.vertices[0].x += 0.2; // COW mutation
        assert_cached_matches_fresh(&mut cache, &scene);
        scene.items[0].transform.translation.x = 2.;
        assert_cached_matches_fresh(&mut cache, &scene);
        scene.items[1].parent = None;
        assert_cached_matches_fresh(&mut cache, &scene);
        scene.items[1].parent = Some(2); // invalid hierarchy is skipped, as fresh
        assert_cached_matches_fresh(&mut cache, &scene);
        scene = sphere(6, 3); // document replacement
        assert_cached_matches_fresh(&mut cache, &scene);
        let mut editor = Editor {
            scene,
            ..Default::default()
        };
        editor.dispatch(Command::Activate(Tool::Box)).unwrap();
        editor
            .dispatch(Command::Preview(Parameters {
                size: DVec3::splat(1.),
                ..Default::default()
            }))
            .unwrap();
        assert_cached_matches_fresh(&mut cache, &editor.scene);
        editor
            .dispatch(Command::Preview(Parameters {
                size: DVec3::splat(2.),
                ..Default::default()
            }))
            .unwrap();
        assert_cached_matches_fresh(&mut cache, &editor.scene);
        editor.dispatch(Command::Cancel).unwrap();
        assert_cached_matches_fresh(&mut cache, &editor.scene);
        editor.dispatch(Command::Activate(Tool::Box)).unwrap();
        editor
            .dispatch(Command::Preview(Parameters {
                size: DVec3::splat(1.),
                ..Default::default()
            }))
            .unwrap();
        editor.dispatch(Command::Drop).unwrap();
        assert_cached_matches_fresh(&mut cache, &editor.scene);
        editor.dispatch(Command::Undo).unwrap();
        assert_cached_matches_fresh(&mut cache, &editor.scene);
        editor.dispatch(Command::Redo).unwrap();
        assert_cached_matches_fresh(&mut cache, &editor.scene);
    }

    /// A part passed over by its ball (`Bounds::misses`) has no line end or
    /// span within reach, in perspective and flat views alike.
    #[test]
    fn a_missed_box_has_no_point_within_line_reach() {
        let r = Rect::from_min_size(Pos2::ZERO, crate::egui::vec2(900., 600.));
        let mut camera = Camera::default();
        let (mut missed, mut near) = (0, 0);
        for view in [crate::View::Perspective, crate::View::Front] {
            camera.view = view;
            let (_, _, _, forward) = camera.basis();
            for k in 0..4000u32 {
                let at = |n: u32| f64::from(k.wrapping_mul(n) % 997) / 997. - 0.5;
                let a = DVec3::new(at(7), at(31), at(101)) * 6.;
                let b = a + DVec3::new(at(13), at(53), at(211)) * 2.;
                let bounds = Bounds {
                    min: a.min(b),
                    max: a.max(b),
                };
                let p = Pos2::new(450. + at(17) as f32 * 800., 300. + at(71) as f32 * 500.);
                let (o, d) = camera.ray(p, r);
                let misses = bounds.misses(o, d, |w| camera.metres_per_pixel(w, r), forward);
                let (Some(qa), Some(qb)) = (camera.project(a, r), camera.project(b, r)) else {
                    continue;
                };
                let within = crate::input::segment_distance(p, qa.0, qb.0) < LINE_REACH;
                assert!(!(misses && within), "{view:?} {k}");
                missed += usize::from(misses);
                near += usize::from(within);
            }
        }
        assert!(missed > 1000 && near > 20, "{missed} missed, {near} near");
    }

    #[test]
    fn equal_document_polyline_and_query_context_match_fresh() {
        use operandi_core::PolygonRepresentation;
        let mut scene = Scene::default();
        scene.new_mesh().unwrap();
        let mesh = &mut scene.active_mut().unwrap().mesh;
        *mesh = Mesh {
            vertices: vec![DVec3::ZERO, DVec3::X, DVec3::new(1., 1., 0.)],
            faces: vec![Face {
                vertices: vec![0, 1, 2],
                uv: None,
                material: String::new(),
                smooth: false,
                part: None,
                material_label: None,
            }]
            .into(),
            ..Default::default()
        }
        .into();
        mesh.attributes.representations = vec![PolygonRepresentation::Polyline {
            closed: false,
            curve: Default::default(),
        }];
        scene.validate().unwrap();
        let mut cache = SurfaceCache::default();
        let first = cache.get(&scene, &Default::default());
        let separate: Scene = serde_json::from_slice(&serde_json::to_vec(&scene).unwrap()).unwrap();
        assert!(!operandi_core::Shared::same(
            scene.items[0].mesh.shared(),
            separate.items[0].mesh.shared()
        ));
        assert_eq!(scene, separate);
        assert!(std::sync::Arc::ptr_eq(
            &first,
            &cache.get(&separate, &Default::default())
        ));
        assert_eq!(first.line_list().len(), 2);
        let fresh = Surface::new(&separate);
        for view in [View::Front, View::Perspective] {
            let camera = Camera {
                view,
                distance: 5.,
                ..Default::default()
            };
            for rect in [
                Rect::from_min_size(Pos2::ZERO, vec2(700., 700.)),
                Rect::from_min_size(pos2(20., 30.), vec2(1400., 900.)),
            ] {
                for point in [
                    rect.center(),
                    rect.left_top(),
                    rect.center() + vec2(10., -3.),
                ] {
                    assert_eq!(
                        first.pick(&camera, point, rect),
                        fresh.pick(&camera, point, rect)
                    );
                }
            }
        }
        let mut selection = separate.clone();
        selection.selection.mode = Mode::Item;
        // A selection change alone reuses the surface; it depends only on
        // the items.
        let changed = cache.get(&selection, &Default::default());
        assert!(std::sync::Arc::ptr_eq(&first, &changed));
        assert_cached_matches_fresh(&mut cache, &selection);
    }

    #[test]
    fn per_item_world_matrix_matches_authoritative_point_after_hierarchy_changes() {
        let mut scene = sphere(6, 3);
        scene.new_mesh().unwrap();
        scene.new_mesh().unwrap();
        scene.items[1].parent = Some(1);
        scene.items[2].parent = Some(2);
        for (i, item) in scene.items.iter_mut().enumerate() {
            item.transform.rotation = DVec3::new(0.1 + i as f64 * 0.2, -0.3, 0.4);
            item.transform.scale = DVec3::new(1.5, 0.7 + i as f64 * 0.1, 2.);
        }
        for step in 0..3 {
            if step == 1 {
                scene.items[0].transform.translation.x = 3.;
            }
            if step == 2 {
                scene.items[1].parent = Some(2);
            }
            for item in &scene.items {
                let matrix = scene.world_matrix(item.id).ok();
                for point in [DVec3::ZERO, DVec3::new(0.3, -1., 2.)] {
                    let actual = matrix.map_or(DVec3::NAN, |m| m.transform_point3(point));
                    let expected = scene.world_point(item.id, point);
                    if expected.is_nan() {
                        assert!(actual.is_nan());
                    } else {
                        assert_eq!(actual, expected);
                    }
                }
            }
        }
    }

    #[test]
    fn indexed_hits_match_exhaustive_surface_across_views_and_shared_edges() {
        let mut scene = sphere(24, 12);
        scene.items[0].transform.translation = DVec3::new(-0.3, 0.2, 0.);
        scene.items[0].transform.rotation = DVec3::new(0.2, -0.4, 0.1);
        scene.items[0].transform.scale = DVec3::new(1., 0.8, 1.2);
        // Coincident visible instances exercise stable first-hit ties.
        scene.new_mesh().unwrap();
        scene.items[1].mesh = scene.items[0].mesh.clone();
        scene.items[1].transform = scene.items[0].transform.clone();
        scene.new_mesh().unwrap();
        scene.items[2].mesh = Mesh::box_mesh(DVec3::new(0., 0., 1.5), DVec3::splat(0.5), 0)
            .unwrap()
            .into();
        scene.items[2].visible = false;
        let surface = Surface::new(&scene);
        let reference = reference(&scene);
        let r = Rect::from_min_size(Pos2::ZERO, vec2(700., 700.));
        for view in [
            View::Perspective,
            View::Orthographic,
            View::Top,
            View::Bottom,
            View::Front,
            View::Back,
            View::Right,
            View::Left,
        ] {
            let camera = Camera {
                view,
                distance: 4.,
                ..Default::default()
            };
            let mut queries = vec![r.center()];
            for x in 0..15 {
                for y in 0..15 {
                    queries.push(pos2(x as f32 * 50., y as f32 * 50.));
                }
            }
            for &v in &scene.items[0].mesh.vertices {
                if let Some((p, _)) = camera.project(scene.items[0].transform.point(v), r) {
                    queries.push(p);
                }
            }
            for p in queries {
                let (o, d) = camera.ray(p, r);
                assert_eq!(
                    surface.pick(&camera, p, r),
                    brute(&reference, o, d),
                    "{view:?} {p:?}"
                );
            }
        }
    }
    #[test]
    fn reused_bounds_keep_inside_parallel_grazing_and_nearest_sibling_hits() {
        let mut scene = Scene::default();
        // Overlapping bounds and coincident instances exercise a limit that
        // shrinks after one sibling, including stable equal-distance ties.
        for (center, size) in [
            (DVec3::ZERO, DVec3::splat(2.)),
            (DVec3::Z * 3., DVec3::splat(2.)),
            (DVec3::ZERO, DVec3::splat(2.)),
            (DVec3::X * 0.5, DVec3::new(1e-6, 4., 6.)),
        ] {
            scene.new_mesh().unwrap();
            scene.active_mut().unwrap().mesh = Mesh::box_mesh(center, size, 0).unwrap().into();
        }
        let surface = Surface::new(&scene);
        let reference = reference(&scene);
        for z in [-10., -1., 0., 1., 10.] {
            for x in [-1.00000000001, -1., 0., 0.5, 1., 1.00000000001] {
                let origin = DVec3::new(x, 0., z);
                for direction in [
                    DVec3::Z,
                    -DVec3::Z,
                    DVec3::X,
                    DVec3::Y,
                    DVec3::new(1e-12, 0., 1.).normalize(),
                ] {
                    assert_eq!(
                        surface.query(origin, direction).0,
                        brute(&reference, origin, direction),
                        "{origin:?} {direction:?}"
                    );
                }
            }
        }
    }
    #[test]
    fn concave_and_nonplanar_surfaces_keep_display_triangulation() {
        let mut scene = sphere(8, 4);
        scene.new_mesh().unwrap();
        let mesh = &mut scene.active_mut().unwrap().mesh;
        mesh.vertices = vec![
            DVec3::new(-2., -1., 2.),
            DVec3::new(2., -1., 2.),
            DVec3::new(2., 1., 2.1),
            DVec3::new(0., 0., 2.),
            DVec3::new(-2., 1., 2.),
        ];
        mesh.faces.push(Face {
            vertices: vec![0, 1, 2, 3, 4],
            uv: None,
            material: "concave".into(),
            smooth: false,
            part: None,
            material_label: None,
        });
        let surface = Surface::new(&scene);
        let reference = reference(&scene);
        let camera = Camera {
            view: View::Front,
            distance: 5.,
            ..Default::default()
        };
        let r = Rect::from_min_size(Pos2::ZERO, vec2(700., 700.));
        for item in &scene.items {
            for fi in 0..item.mesh.polygon_count() {
                assert_eq!(
                    surface
                        .corners(item.id, fi)
                        .iter()
                        .map(|t| t.map(|i| i as usize))
                        .collect::<Vec<_>>(),
                    item.mesh.surface_triangles(fi).unwrap()
                );
            }
        }
        for x in 0..25 {
            for y in 0..25 {
                let p = pos2(x as f32 * 28., y as f32 * 28.);
                let (o, d) = camera.ray(p, r);
                assert_eq!(surface.pick(&camera, p, r), brute(&reference, o, d));
            }
        }
    }
    #[test]
    fn component_visibility_prunes_dense_mesh_instead_of_testing_every_face() {
        let scene = sphere(96, 48);
        let before = scene.clone();
        let surface = Surface::new(&scene);
        let camera = Camera::default();
        let r = Rect::from_min_size(Pos2::ZERO, vec2(1000., 1000.));
        let mut tests = 0;
        let mut queries = 0;
        let mut hits = 0;
        for &v in scene.items[0].mesh.vertices.iter().step_by(5) {
            let p = camera.project(v, r).unwrap().0;
            let (o, d) = camera.ray(p, r);
            let (hit, count) = surface.query(o, d);
            hits += usize::from(hit.is_some());
            tests += count;
            queries += 1;
        }
        assert!(hits > queries / 2);
        assert!(
            tests < queries * surface.triangle_count() / 20,
            "{tests} triangle tests for {queries} rays"
        );
        assert_eq!(scene, before, "picking must not mutate mesh or attributes");
    }
    #[test]
    fn snapshots_follow_geometry_visibility_and_mode_without_stale_hits() {
        let mut scene = sphere(24, 12);
        let r = Rect::from_min_size(Pos2::ZERO, vec2(700., 700.));
        let camera = Camera {
            view: View::Front,
            ..Default::default()
        };
        let original = Surface::new(&scene);
        assert!(original.pick(&camera, r.center(), r).is_some());
        for mode in [Mode::Vertex, Mode::Edge, Mode::Polygon, Mode::Item] {
            scene.selection.mode = mode;
            assert_eq!(
                Surface::new(&scene).pick(&camera, r.center(), r),
                original.pick(&camera, r.center(), r)
            );
        }
        scene.items[0].transform.translation.x = 10.;
        assert!(Surface::new(&scene).pick(&camera, r.center(), r).is_none());
        scene.items[0].transform.translation.x = 0.;
        scene.items[0].visible = false;
        assert!(Surface::new(&scene).pick(&camera, r.center(), r).is_none());
        assert!(
            original.pick(&camera, r.center(), r).is_some(),
            "snapshot owns immutable geometry"
        );
        assert!(
            Surface::new(&Scene::default())
                .pick(&camera, r.center(), r)
                .is_none()
        );
        // Orthographic views draw a slab about the orbit centre (bug #2),
        // so "behind the eye" means in front of that slab.
        let reach = crate::camera::ORTHO_REACH.max(camera.distance);
        assert!(
            !original.visible(&camera, DVec3::new(0., 0., 2. * reach), r),
            "point in front of the drawn slab"
        );
    }
}

/// Points and edges near a pointer path, already projected (see
/// `Operandi::pick_candidates`), in item and index order.
#[derive(Default)]
pub(crate) struct PickCandidates {
    /// (item, point, screen position, world position).
    pub(crate) points: Vec<(u64, u32, Pos2, DVec3)>,
    /// (item, ends, screen position and depth of each end, world ends).
    #[allow(clippy::type_complexity)]
    pub(crate) edges: Vec<(u64, u32, u32, [(Pos2, f64); 2], [DVec3; 2])>,
}

impl PickCandidates {
    /// Each edge candidate's ends, screen ends and world ends.
    #[allow(clippy::type_complexity)]
    pub(crate) fn edge_spans(
        &self,
    ) -> impl Iterator<Item = (u32, u32, [(Pos2, f64); 2], [DVec3; 2])> + '_ {
        self.edges.iter().map(|&(_, a, b, q, w)| (a, b, q, w))
    }
}
