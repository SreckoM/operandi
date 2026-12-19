//! A scene's item list with a content stamp (huge-scene B4, the first
//! change counter; workstream D builds on it).
//!
//! Caches that depend on the items (the picking surface first) used to
//! find out whether anything changed by comparing every item with a copy
//! they kept, and copying them all again after a change: with 100,000
//! items that was milliseconds on every pointer move. The stamp answers
//! "maybe changed?" at once, the way `MeshSlot`'s stamp does for a mesh:
//!
//! - Equal stamps mean equal items. A copy keeps its stamp; any mutable
//!   access (`DerefMut`, `iter_mut`, `push`, indexing to change a field)
//!   takes a fresh one, whether or not it then changes anything.
//! - Different stamps say nothing: compare the items as before. A cache
//!   that finds them equal can remember the new stamp.
//!
//! Copies also share the list itself (workstream D2): a copy is a
//! pointer, and the first mutable access to a shared copy gives it a list
//! of its own, at the moment it takes its fresh stamp. Every command
//! copies the scene several times and every undo step keeps two copies;
//! with 100,000 items each copy was 100 ms and 180 MB, whether or not the
//! command touched an item. So ask for `&mut` access only to change
//! something: a loop that borrows every item mutably "just in case"
//! copies the whole list.
//!
//! The list also keeps a trail (workstream D3, the per-item change
//! record): which items were borrowed mutably since a known earlier state
//! of the list, its base. Changing one item through `items[index]` adds
//! that index; anything wider (`iter_mut`, `push`, a range) gives up and
//! says "any of them". `rebase` starts a new trail from the list as it is
//! now; the editor does that as each command starts. Comparing a list
//! with its base then looks only at the items on the trail, and code that
//! keeps something per item (identities) can redo just those.
//!
//! `Item` holds no interior mutability (no cells or locks; a mesh slot's
//! lazily opened copy has the same contents), so nothing changes the items
//! without going through `&mut`.
use crate::Item;
use crate::fxhash::FxHashMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Stamps count up from 1, shared by every list, so two lists never get
/// the same stamp by chance.
static NEXT_STAMP: AtomicU64 = AtomicU64::new(1);

fn next_stamp() -> u64 {
    NEXT_STAMP.fetch_add(1, Ordering::Relaxed)
}

/// An evaluated copy's root instance ID (absent for a child) and shading random.
pub(crate) type ReplicaIdentities = FxHashMap<u64, (Option<u64>, u32)>;

/// The scene's items (`Scene::items`). Reads and edits go through the
/// `Vec<Item>` it derefs to; saved files see the plain list.
pub struct StampedItems {
    items: Arc<Vec<Item>>,
    // Computed only on expansion and shared with the evaluated snapshot.
    replica_identities: Option<Arc<ReplicaIdentities>>,
    stamp: u64,
    /// The stamp of the state the trail starts from. That state had as
    /// many items as this one, equal to these at every index the trail
    /// doesn't name.
    base: u64,
    /// The indexes borrowed mutably since the base; `None` when any item
    /// may have changed, or the list's length.
    trail: Option<Vec<u32>>,
}

/// A trail longer than this stops naming items: a command that touches
/// more than a handful is as well served by looking at every item, and
/// the trail is copied with every copy of the scene.
const TRAIL_MOST: usize = 64;

impl Serialize for StampedItems {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.items.serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for StampedItems {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Vec::deserialize(deserializer).map(Self::from)
    }
}

impl StampedItems {
    /// The content stamp: equal stamps mean equal items (module comment).
    pub fn stamp(&self) -> u64 {
        self.stamp
    }

    pub(crate) fn attach_replica_identities(&mut self, identities: ReplicaIdentities) {
        self.replica_identities = Some(Arc::new(identities));
    }

    /// How many Instancer copies (children included) the evaluated list
    /// holds; 0 for a document's own list.
    pub fn replica_count(&self) -> usize {
        self.replica_identities.as_ref().map_or(0, |ids| ids.len())
    }

    pub(crate) fn replica_identity(&self, id: u64) -> Option<(Option<u64>, u32)> {
        self.replica_identities.as_ref()?.get(&id).copied()
    }

    /// `Vec::push`, taking an item or the data for one (`ItemData`), so
    /// code that builds an item in place pushes it as it is.
    pub fn push(&mut self, item: impl Into<Item>) {
        (**self).push(item.into());
    }

    /// `Vec::insert`. Its own method, not through `DerefMut`, so a call
    /// whose arguments read the list (`items.insert(items.len(), item)`)
    /// still compiles, as it did on a plain `Vec`.
    pub fn insert(&mut self, index: usize, item: Item) {
        (**self).insert(index, item);
    }

    /// `Vec::remove`, its own method for the same reason as `insert`.
    pub fn remove(&mut self, index: usize) -> Item {
        (**self).remove(index)
    }

    /// Starts a new trail from the list as it is now (module comment).
    /// Not a change: the stamp and the sharing stay.
    pub fn rebase(&mut self) {
        self.base = self.stamp;
        self.trail = Some(Vec::new());
    }

    /// The indexes at which this list may differ from `base`, an earlier
    /// state of it; every other item is equal and the lengths are. `None`
    /// when the trail doesn't start at `base` or stopped naming items:
    /// compare them all.
    pub fn changed_since(&self, base: &Self) -> Option<&[u32]> {
        if self.stamp == base.stamp {
            Some(&[])
        } else if self.base == base.stamp {
            self.trail.as_deref()
        } else {
            None
        }
    }

    /// The indexes at which this list may differ from `old`, from the two
    /// lists' trails: also when both started from the same base (two
    /// frames of one drag).
    fn may_differ(&self, old: &Self) -> Option<Vec<u32>> {
        let one = self
            .changed_since(old)
            .or_else(|| old.changed_since(self))
            .map(<[u32]>::to_vec);
        one.or_else(|| {
            let (a, b) = (self.trail.as_deref()?, old.trail.as_deref()?);
            (self.base == old.base).then(|| [a, b].concat())
        })
    }

    /// The indexes of the items placed elsewhere than in `old`, when their
    /// own transforms are all the two lists differ by; `None` when
    /// anything else does. Looks only at the items on the trails when it
    /// can, else at every item.
    pub fn moved_since(&self, old: &Self) -> Option<Vec<u32>> {
        if self.len() != old.len() {
            return None;
        }
        let trail = self.may_differ(old);
        let mut indexes = match trail {
            Some(trail) => trail,
            None => (0..u32::try_from(self.len()).ok()?).collect(),
        };
        indexes.sort_unstable();
        indexes.dedup();
        let mut moved = Vec::new();
        for k in indexes {
            let (now, then) = (&self.items[k as usize], &old.items[k as usize]);
            if now == then {
                continue;
            }
            let mut placed = then.clone();
            placed.transform = now.transform.clone();
            if placed != *now {
                return None;
            }
            moved.push(k);
        }
        Some(moved)
    }

    /// A fresh stamp and a list of this handle's own, for a mutable
    /// borrow of the items.
    fn own(&mut self) -> &mut Vec<Item> {
        self.stamp = next_stamp();
        if Arc::get_mut(&mut self.items).is_none() {
            // A plain copy is exactly full, so the usual next step, adding
            // an item, would move the whole list a second time and leave
            // it at twice the size; that slack would then sit in every
            // undo step sharing the list.
            let mut own = Vec::with_capacity(self.items.len() + headroom(self.items.len()));
            own.extend(self.items.iter().cloned());
            self.items = Arc::new(own);
        }
        Arc::get_mut(&mut self.items).expect("made unshared above")
    }

    /// Adds `index` to the trail.
    fn note(&mut self, index: usize) {
        let Some(trail) = &mut self.trail else {
            return;
        };
        let Ok(index) = u32::try_from(index) else {
            self.trail = None;
            return;
        };
        if !trail.contains(&index) {
            if trail.len() == TRAIL_MOST {
                self.trail = None;
            } else {
                trail.push(index);
            }
        }
    }

    /// True when both are the same allocation: a copy neither side has
    /// borrowed mutably since.
    pub fn same(a: &Self, b: &Self) -> bool {
        Arc::ptr_eq(&a.items, &b.items)
    }

    /// The list's allocation: an identity for as long as some handle
    /// keeps that allocation alive.
    pub fn addr(&self) -> usize {
        Arc::as_ptr(&self.items) as usize
    }

    /// Swaps in `items`, which the caller knows to equal the current ones
    /// (the same items without their lazily opened mesh copies,
    /// `static_mesh::shed_open_copies`), so the stamp is kept.
    pub(crate) fn replace_with_equal(&mut self, items: Vec<Item>) {
        debug_assert_eq!(self.items.len(), items.len());
        self.items = Arc::new(items);
    }

    /// The plain list, giving up the stamp: the list itself when nothing
    /// else shares it, else a copy.
    pub fn into_vec(self) -> Vec<Item> {
        Arc::unwrap_or_clone(self.items)
    }
}

impl Default for StampedItems {
    fn default() -> Self {
        Vec::new().into()
    }
}

impl Clone for StampedItems {
    fn clone(&self) -> Self {
        Self {
            items: self.items.clone(),
            replica_identities: self.replica_identities.clone(),
            stamp: self.stamp,
            base: self.base,
            trail: self.trail.clone(),
        }
    }
}

impl std::fmt::Debug for StampedItems {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.items.fmt(f)
    }
}

/// Equal stamps answer at once; a list and its base compare the items on
/// the trail; otherwise all items are compared.
impl PartialEq for StampedItems {
    fn eq(&self, other: &Self) -> bool {
        if self.stamp == other.stamp || Self::same(self, other) {
            return true;
        }
        let trail = self
            .changed_since(other)
            .or_else(|| other.changed_since(self));
        let Some(trail) = trail else {
            return self.items == other.items;
        };
        let equal = trail
            .iter()
            .all(|&k| self.items[k as usize] == other.items[k as usize]);
        // The cross-check (workstream D4): in debug builds, which is every
        // test run, the trail's answer is held against the full compare.
        debug_assert_eq!(
            equal,
            self.items == other.items,
            "the item trail missed a change"
        );
        equal
    }
}

impl From<Vec<Item>> for StampedItems {
    fn from(items: Vec<Item>) -> Self {
        let stamp = next_stamp();
        Self {
            items: Arc::new(items),
            replica_identities: None,
            stamp,
            base: stamp,
            trail: Some(Vec::new()),
        }
    }
}

impl From<StampedItems> for Vec<Item> {
    fn from(list: StampedItems) -> Self {
        list.into_vec()
    }
}

impl FromIterator<Item> for StampedItems {
    fn from_iter<I: IntoIterator<Item = Item>>(iter: I) -> Self {
        Vec::from_iter(iter).into()
    }
}

impl std::ops::Deref for StampedItems {
    type Target = Vec<Item>;
    fn deref(&self) -> &Vec<Item> {
        &self.items
    }
}

/// Room left for new items when a shared list is copied to be changed:
/// a sixteenth of its length, and never fewer than four.
const HEADROOM_SHARE: usize = 16;
const HEADROOM_LEAST: usize = 4;

fn headroom(len: usize) -> usize {
    (len / HEADROOM_SHARE).max(HEADROOM_LEAST)
}

/// Any mutable access may change the items: a fresh stamp, and a list
/// of its own when a copy still shares this one. Through the whole list
/// any item may change, and their number, so the trail ends.
impl std::ops::DerefMut for StampedItems {
    fn deref_mut(&mut self) -> &mut Vec<Item> {
        self.trail = None;
        self.own()
    }
}

/// `items[index]` and `items[range]` for reading, as on the `Vec`.
impl<I: std::slice::SliceIndex<[Item]>> std::ops::Index<I> for StampedItems {
    type Output = I::Output;
    fn index(&self, index: I) -> &I::Output {
        &self.items[..][index]
    }
}

/// `items[index]` to change one item: it goes on the trail.
impl std::ops::IndexMut<usize> for StampedItems {
    fn index_mut(&mut self, index: usize) -> &mut Item {
        // Out of range panics below, as on the `Vec`, before anything is
        // noted.
        if index < self.items.len() {
            self.note(index);
        }
        &mut self.own()[index]
    }
}

/// `items[range]` to change several items: the trail ends.
macro_rules! index_mut_by_range {
    ($($range:ty),*) => {$(
        impl std::ops::IndexMut<$range> for StampedItems {
            fn index_mut(&mut self, index: $range) -> &mut [Item] {
                &mut (**self)[index]
            }
        }
    )*};
}
index_mut_by_range!(
    std::ops::Range<usize>,
    std::ops::RangeFrom<usize>,
    std::ops::RangeFull,
    std::ops::RangeInclusive<usize>,
    std::ops::RangeTo<usize>,
    std::ops::RangeToInclusive<usize>
);

impl IntoIterator for StampedItems {
    type Item = Item;
    type IntoIter = std::vec::IntoIter<Item>;
    fn into_iter(self) -> Self::IntoIter {
        self.into_vec().into_iter()
    }
}

impl<'a> IntoIterator for &'a StampedItems {
    type Item = &'a Item;
    type IntoIter = std::slice::Iter<'a, Item>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

impl<'a> IntoIterator for &'a mut StampedItems {
    type Item = &'a mut Item;
    type IntoIter = std::slice::IterMut<'a, Item>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl Extend<Item> for StampedItems {
    fn extend<I: IntoIterator<Item = Item>>(&mut self, iter: I) {
        (**self).extend(iter);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Scene;

    #[test]
    fn copies_keep_the_stamp_and_edits_change_it() {
        let mut scene = Scene::default();
        scene.new_mesh().unwrap();
        let copy = scene.clone();
        assert_eq!(copy.items.stamp(), scene.items.stamp());
        // A read keeps it.
        let _ = scene.items.iter().count();
        assert_eq!(copy.items.stamp(), scene.items.stamp());
        // An edit, even one that ends up changing nothing, takes a new one.
        scene.items[0].name = "Box".into();
        assert_ne!(copy.items.stamp(), scene.items.stamp());
        let before = scene.items.stamp();
        for item in &mut scene.items {
            item.visible = true;
        }
        assert_ne!(scene.items.stamp(), before);
    }

    #[test]
    fn copies_share_the_list_until_one_is_edited() {
        let mut scene = Scene::default();
        scene.new_mesh().unwrap();
        let copy = scene.clone();
        assert!(StampedItems::same(&scene.items, &copy.items));
        let _ = scene.items.iter().count();
        assert!(StampedItems::same(&scene.items, &copy.items));
        scene.items[0].name = "Box".into();
        assert!(!StampedItems::same(&scene.items, &copy.items));
        assert_eq!(copy.items[0].name, "Mesh");
        // The plain list of a shared copy is a copy; the other is whole.
        let again = copy.clone();
        assert_eq!(again.items.into_vec().len(), 1);
        assert_eq!(copy.items.len(), 1);
    }

    #[test]
    fn the_trail_names_the_items_changed_since_its_base() {
        let mut scene = Scene::default();
        for _ in 0..3 {
            scene.new_mesh().unwrap();
        }
        // Adding items ended the trail; a rebase starts one.
        let before = scene.clone();
        assert_eq!(scene.items.changed_since(&before.items), Some(&[][..]));
        scene.items.rebase();
        scene.items[2].name = "Two".into();
        scene.items[0].visible = true;
        scene.items[2].visible = true;
        assert_eq!(scene.items.changed_since(&before.items), Some(&[2, 0][..]));
        assert_ne!(scene.items, before.items);
        assert_ne!(before.items, scene.items);
        // Not from another base, and not after a wider borrow.
        let later = scene.clone();
        scene.items[1].name = "One".into();
        assert_eq!(scene.items.changed_since(&later.items), None);
        assert_ne!(scene.items, later.items);
        for item in &mut scene.items {
            item.visible = true;
        }
        assert_eq!(scene.items.changed_since(&before.items), None);
        // A copy carries the trail; changing an item back compares equal.
        let mut again = before.clone();
        again.items.rebase();
        again.items[1].name = "x".into();
        let copy = again.clone();
        assert_eq!(copy.items.changed_since(&before.items), Some(&[1][..]));
        again.items[1].name = before.items[1].name.clone();
        assert_eq!(again.items, before.items);
        // More items than the trail holds: it stops naming them.
        let mut many: StampedItems = (0..=TRAIL_MOST).map(|_| before.items[0].clone()).collect();
        let base = many.clone();
        many.rebase();
        for k in 0..TRAIL_MOST {
            many[k].visible = false;
        }
        assert_eq!(
            many.changed_since(&base).map(<[u32]>::len),
            Some(TRAIL_MOST)
        );
        many[TRAIL_MOST].visible = false;
        assert_eq!(many.changed_since(&base), None);
    }

    #[test]
    fn equality_is_by_contents_when_stamps_differ() {
        let mut a = Scene::default();
        a.new_mesh().unwrap();
        let mut b = a.clone();
        b.items[0].visible = true; // already true: new stamp, same items
        assert_ne!(a.items.stamp(), b.items.stamp());
        assert_eq!(a.items, b.items);
        b.items[0].name = "Other".into();
        assert_ne!(a.items, b.items);
    }

    #[test]
    fn saved_as_a_plain_list() {
        let mut scene = Scene::default();
        scene.new_mesh().unwrap();
        let list = serde_json::to_value(&scene.items).unwrap();
        assert_eq!(list, serde_json::to_value(&*scene.items).unwrap());
        let back: StampedItems = serde_json::from_value(list).unwrap();
        assert_eq!(back, scene.items);
    }
}
