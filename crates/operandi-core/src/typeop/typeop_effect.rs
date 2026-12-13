//! TypeOp's effects: the Rich Text op's built-in effector and the Text
//! Modifier op (`typeop.modifier.item`), both moving letters, words, lines
//! or blocks rigidly by an activation from 0 to 1.
//!
//! Ported from the TypeOp kit (`rigid_transform`, `group_fragments`,
//! `_mod_selected`, `_mod_activation`, `_apply_modifier_stack`). As there:
//! - a group (Transform Pivot: character, word, line, block or all) turns
//!   and scales about the middle of its combined bounding box and moves as
//!   one body, by the mean activation of its letters;
//! - scale first, then turn X, Y, Z, then the offset, each times the
//!   activation;
//! - the selector (letters, words or lines, From/To, a random share) and
//!   Randomize are stable per index and seed, so nothing flickers.
//!
//! Text Modifier reads which letter, word, line and block each point
//! belongs to from the identity maps Rich Text writes (`TypeOp_Char`,
//! `TypeOp_Word`, `TypeOp_Line`, `TypeOp_Block`), so several modifiers
//! stack in the Mesh Stack, each with its own falloff in its Falloffs slot.
//!
//! Provisional (Operandi's reading of the kit, 2026-11-28):
//! - A Text Modifier works on the mesh as Rich Text left it, so on a label
//!   with a block transform it turns about the mesh's axes, not the
//!   label's. The built-in effector acts before the block transform, as
//!   in the kit.
//! - The kit's modifier effects that change the letters' shapes (variable
//!   font weight, morph amount, tracking) aren't built here.
//! - Randomize and the random selector use Operandi's own stable hash, so
//!   the picks differ from the kit's for the same seed.
use crate::mesh_stack_builtin::{check, choice, count, distance};
use crate::meshop_types::InputScope;
use crate::meshop_types::{Field, FieldKind, OpContext, OpDef, OpNote, Typed, TypedOp};
use crate::{Mesh, Result};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

pub const MODIFIER_ID: &str = "typeop.modifier.item";
/// The identity maps: each point's letter, word, line and block index,
/// counted from 1.
pub const CHAR_MAP: &str = "TypeOp_Char";
pub const WORD_MAP: &str = "TypeOp_Word";
pub const LINE_MAP: &str = "TypeOp_Line";
pub const BLOCK_MAP: &str = "TypeOp_Block";

/// Which letters a point belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Identity {
    pub char: u32,
    pub word: u32,
    pub line: u32,
    pub block: u32,
}
impl Identity {
    /// The index of `unit` (0 character .. 3 block, 4 all).
    pub fn of(&self, unit: u32) -> u32 {
        match unit {
            1 => self.word,
            2 => self.line,
            3 => self.block,
            4 => 0,
            _ => self.char,
        }
    }
}

/// A rigid move: scale (1 = none), then turn X, Y, Z (radians), then move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rigid {
    pub offset: DVec3,
    pub turn: DVec3,
    pub scale: DVec3,
}
impl Rigid {
    /// The move at activation `a`, applied to `p` about `pivot`.
    pub fn apply(&self, p: DVec3, pivot: DVec3, a: f64) -> DVec3 {
        // A letter scaled to nothing keeps a millionth of its size, so its
        // polygons still have a facing (a polygon with none is invalid).
        let s = (DVec3::ONE + (self.scale - DVec3::ONE) * a)
            .map(|c| if c.abs() < 1e-6 { 1e-6 } else { c });
        let mut l = (p - pivot) * s;
        let (sx, cx) = (self.turn.x * a).sin_cos();
        let (sy, cy) = (self.turn.y * a).sin_cos();
        let (sz, cz) = (self.turn.z * a).sin_cos();
        l = DVec3::new(l.x, l.y * cx - l.z * sx, l.y * sx + l.z * cx);
        l = DVec3::new(l.x * cy + l.z * sy, l.y, -l.x * sy + l.z * cy);
        l = DVec3::new(l.x * cz - l.y * sz, l.x * sz + l.y * cz, l.z);
        pivot + l + self.offset * a
    }
    pub fn is_none(&self) -> bool {
        self.offset == DVec3::ZERO && self.turn == DVec3::ZERO && self.scale == DVec3::ONE
    }
}

/// The middle of the points' bounding box.
pub fn pivot(points: &[DVec3], members: &[u32]) -> DVec3 {
    let mut lo = DVec3::splat(f64::INFINITY);
    let mut hi = DVec3::splat(f64::NEG_INFINITY);
    for &i in members {
        lo = lo.min(points[i as usize]);
        hi = hi.max(points[i as usize]);
    }
    if lo.is_finite() {
        (lo + hi) / 2.
    } else {
        DVec3::ZERO
    }
}

/// Points grouped by `unit`, groups in index order, each group's
/// members by point and its letters.
pub fn groups(ids: &[Identity], unit: u32) -> BTreeMap<u32, Vec<u32>> {
    let mut out: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (i, id) in ids.iter().enumerate() {
        out.entry(id.of(unit)).or_default().push(i as u32);
    }
    out
}

/// Smoothstep, as the kit's Ease.
pub fn ease(a: f64) -> f64 {
    a * a * (3. - 2. * a)
}

/// Type-on: letter `char`'s activation at `t` seconds.
pub fn type_on(t: f64, start: f64, duration: f64, stagger: f64, char: u32) -> f64 {
    ((t - start - f64::from(char) * stagger) / duration.max(1e-6)).clamp(0., 1.)
}

/// A stable value in [0, 1) for these numbers.
pub fn hash01(a: u64, b: u64, c: u64) -> f64 {
    let mut x = a
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(b.wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(c.wrapping_mul(0x94D0_49BB_1331_11EB));
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x >> 11) as f64 / (1u64 << 53) as f64
}

/// Moves each group of `points` rigidly by its mean activation.
/// `activation` gives a letter's value from its identity and its own
/// pivot; `select` says whether a group takes part (any member passing).
pub fn move_groups(
    points: &mut [DVec3],
    ids: &[Identity],
    unit: u32,
    activation: impl Fn(&Identity, DVec3) -> f64,
    select: impl Fn(&Identity) -> bool,
    rigid: impl Fn(u32) -> Rigid,
) {
    let letters = groups(ids, 0);
    // A letter's activation at its own pivot, once per letter.
    let mut per_letter: BTreeMap<u32, f64> = BTreeMap::new();
    for (&c, members) in &letters {
        let id = ids[members[0] as usize];
        per_letter.insert(c, activation(&id, pivot(points, members)));
    }
    for (key, members) in groups(ids, unit) {
        if !members.iter().any(|&m| select(&ids[m as usize])) {
            continue;
        }
        let chars: std::collections::BTreeSet<u32> =
            members.iter().map(|&m| ids[m as usize].char).collect();
        let a = chars.iter().map(|c| per_letter[c]).sum::<f64>() / chars.len() as f64;
        if a == 0. {
            continue;
        }
        let r = rigid(key);
        let c = pivot(points, &members);
        for &m in &members {
            points[m as usize] = r.apply(points[m as usize], c, a);
        }
    }
}

/// Each point's identity from the maps Rich Text writes, or `None` when
/// they're missing.
pub fn identities(mesh: &Mesh) -> Option<Vec<Identity>> {
    let w = &mesh.attributes.point_weights;
    let maps = [CHAR_MAP, WORD_MAP, LINE_MAP, BLOCK_MAP].map(|n| w.get(n));
    if maps.iter().any(Option::is_none) {
        return None;
    }
    let get = |m: usize, i: u32| {
        maps[m]
            .and_then(|m| m.get(&i))
            .map_or(u32::MAX, |v| (v.round() - 1.).max(0.) as u32)
    };
    Some(
        (0..mesh.vertices.len() as u32)
            .map(|i| Identity {
                char: get(0, i),
                word: get(1, i),
                line: get(2, i),
                block: get(3, i),
            })
            .collect(),
    )
}

// ------------------------------------------------------------ Text Modifier

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct TextModifierOp {
    /// What From/To count: 0 letters, 1 words, 2 lines.
    pub mod_scope: u32,
    pub mod_start: f64,
    /// -1 = to the end.
    pub mod_end: f64,
    /// The share of the selected elements it hits (1 = all).
    pub mod_random: f64,
    pub mod_seed: u32,
    /// 0 constant, 1 time, 2 falloff (the falloff in its Falloffs slot).
    pub mod_mode: u32,
    pub mod_t_start: f64,
    pub mod_t_dur: f64,
    pub mod_t_stagger: f64,
    pub mod_ease: bool,
    pub mod_invert: bool,
    pub mod_strength: f64,
    pub mod_offset_x: f64,
    pub mod_offset_y: f64,
    pub mod_offset_z: f64,
    /// Radians, about Z.
    pub mod_rotate: f64,
    pub mod_rotate_x: f64,
    pub mod_rotate_y: f64,
    pub mod_scale_x: f64,
    pub mod_scale_y: f64,
    pub mod_scale_z: f64,
    /// 0 = every group gets the same move; 1 = each a random share of it,
    /// sign included.
    pub mod_randomize: f64,
    /// 0 character, 1 word, 2 line, 3 block, 4 all.
    pub mod_pivot: u32,
}
impl Default for TextModifierOp {
    fn default() -> Self {
        Self {
            mod_scope: 0,
            mod_start: 0.,
            mod_end: -1.,
            mod_random: 1.,
            mod_seed: 1,
            mod_mode: 0,
            mod_t_start: 0.,
            mod_t_dur: 0.5,
            mod_t_stagger: 0.05,
            mod_ease: true,
            mod_invert: false,
            mod_strength: 1.,
            mod_offset_x: 0.,
            mod_offset_y: 0.,
            mod_offset_z: 0.,
            mod_rotate: 0.,
            mod_rotate_x: 0.,
            mod_rotate_y: 0.,
            mod_scale_x: 1.,
            mod_scale_y: 1.,
            mod_scale_z: 1.,
            mod_randomize: 0.,
            mod_pivot: 0,
        }
    }
}
impl TextModifierOp {
    fn selected(&self, id: &Identity) -> bool {
        let idx = id.of(self.mod_scope.min(2));
        if f64::from(idx) < self.mod_start.round()
            || (self.mod_end >= 0. && f64::from(idx) > self.mod_end.round())
        {
            return false;
        }
        self.mod_random >= 1.
            || hash01(u64::from(self.mod_seed), u64::from(idx), 1) < self.mod_random
    }
    fn activation(&self, a: f64) -> f64 {
        let a = if self.mod_ease { ease(a) } else { a };
        let a = if self.mod_invert { 1. - a } else { a };
        a * self.mod_strength
    }
    /// The move's factor for component `comp` of group `g`.
    fn rand(&self, g: u32, comp: u64) -> f64 {
        if self.mod_randomize <= 0. {
            return 1.;
        }
        let r = hash01(u64::from(self.mod_seed), u64::from(g), 100 + comp) * 2. - 1.;
        1. + self.mod_randomize * (r - 1.)
    }
    fn rigid(&self, g: u32) -> Rigid {
        let s = |v: f64, c| 1. + (v - 1.) * self.rand(g, c);
        Rigid {
            offset: DVec3::new(
                self.mod_offset_x * self.rand(g, 0),
                self.mod_offset_y * self.rand(g, 1),
                self.mod_offset_z * self.rand(g, 2),
            ),
            turn: DVec3::new(
                self.mod_rotate_x * self.rand(g, 3),
                self.mod_rotate_y * self.rand(g, 4),
                self.mod_rotate * self.rand(g, 5),
            ),
            scale: DVec3::new(
                s(self.mod_scale_x, 7),
                s(self.mod_scale_y, 8),
                s(self.mod_scale_z, 9),
            ),
        }
    }
}
impl TypedOp for TextModifierOp {
    fn run(&self, ctx: &OpContext) -> Result<Mesh> {
        let v = [
            self.mod_start,
            self.mod_end,
            self.mod_random,
            self.mod_t_start,
            self.mod_t_dur,
            self.mod_t_stagger,
            self.mod_strength,
            self.mod_offset_x,
            self.mod_offset_y,
            self.mod_offset_z,
            self.mod_rotate,
            self.mod_rotate_x,
            self.mod_rotate_y,
            self.mod_scale_x,
            self.mod_scale_y,
            self.mod_scale_z,
            self.mod_randomize,
        ];
        crate::mesh_stack_builtin::finite(&v, "Text Modifier values")?;
        if self.mod_scope > 2 || self.mod_mode > 2 || self.mod_pivot > 4 {
            return Err("A choice is out of range".into());
        }
        let mut out = ctx.input.clone();
        let Some(ids) = identities(&out) else {
            ctx.note(OpNote {
                item: 0,
                text: "Needs a Rich Text step below with Write Weight Maps on".into(),
                problem: true,
            });
            return Ok(out);
        };
        let t = ctx.time.seconds();
        let weigh = ctx.falloff.map(|w| w.weigher());
        if self.mod_mode == 2 && weigh.is_none() {
            ctx.note(OpNote {
                item: 0,
                text: "Activation Falloff needs a falloff in its Falloffs slot".into(),
                problem: true,
            });
        }
        let activation = |id: &Identity, at: DVec3| {
            let raw = match self.mod_mode {
                1 => type_on(
                    t,
                    self.mod_t_start,
                    self.mod_t_dur,
                    self.mod_t_stagger,
                    id.char,
                ),
                2 => weigh.as_ref().map_or(0., |w| w(at).clamp(0., 1.)),
                _ => 1.,
            };
            self.activation(raw)
        };
        move_groups(
            &mut out.vertices,
            &ids,
            self.mod_pivot,
            activation,
            |id| self.selected(id),
            |g| self.rigid(g),
        );
        Ok(out)
    }
}

pub(crate) fn entries() -> Vec<Arc<dyn OpDef>> {
    let num = |k, l| Field::new(k, l, FieldKind::Number);
    let angle = |k, l| Field::new(k, l, FieldKind::Angle);
    let percent = |k, l| Field::new(k, l, FieldKind::Percent);
    let mut def = Typed::<TextModifierOp>::new(
        MODIFIER_ID,
        "Text Modifier",
        "Create/TypeOp",
        false,
        vec![
            choice("modScope", "Select", &["Letters", "Words", "Lines"]),
            num("modStart", "From"),
            num("modEnd", "To (-1 = End)"),
            percent("modRandom", "Random Share"),
            count("modSeed", "Seed", 0, u32::MAX),
            choice("modMode", "Activation", &["Constant", "Time", "Falloff"]),
            num("modTStart", "Start Time"),
            num("modTDur", "Duration"),
            num("modTStagger", "Stagger"),
            check("modEase", "Ease"),
            check("modInvert", "Invert"),
            percent("modStrength", "Strength"),
            distance("modOffsetX", "Offset X"),
            distance("modOffsetY", "Offset Y"),
            distance("modOffsetZ", "Offset Z"),
            angle("modRotateX", "Rotation X"),
            angle("modRotateY", "Rotation Y"),
            angle("modRotate", "Rotation Z"),
            percent("modScaleX", "Scale X"),
            percent("modScaleY", "Scale Y"),
            percent("modScaleZ", "Scale Z"),
            percent("modRandomize", "Randomize"),
            choice(
                "modPivot",
                "Transform Pivot",
                &["Character", "Word", "Line", "Block", "All"],
            ),
        ],
    );
    def.time = true;
    vec![Arc::new(ModifierDef(def))]
}

/// The table entry, with the values that don't apply greyed (UIC-117).
struct ModifierDef(Typed<TextModifierOp>);
impl OpDef for ModifierDef {
    fn input_scope(&self, _values: &serde_json::Value, _scene: &crate::Scene) -> InputScope {
        InputScope::Values
    }

    fn id(&self) -> &str {
        self.0.id()
    }
    fn label(&self) -> &str {
        self.0.label()
    }
    fn folder(&self) -> &str {
        self.0.folder()
    }
    fn takes_selection(&self) -> bool {
        false
    }
    fn fields(&self) -> &[Field] {
        self.0.fields()
    }
    fn defaults(&self) -> serde_json::Value {
        self.0.defaults()
    }
    fn read(&self, version: u32, values: &serde_json::Value) -> Result<serde_json::Value> {
        self.0.read(version, values)
    }
    fn uses_time(&self) -> bool {
        true
    }
    fn field_unavailable(&self, key: &str, values: &serde_json::Value) -> Option<String> {
        let v: TextModifierOp = serde_json::from_value(values.clone()).unwrap_or_default();
        match key {
            "modTStart" | "modTDur" | "modTStagger" if v.mod_mode != 1 => {
                Some("Activation isn't Time".into())
            }
            "modSeed" if v.mod_random >= 1. && v.mod_randomize <= 0. => {
                Some("Random Share is 100% and Randomize 0%".into())
            }
            _ => None,
        }
    }
    fn run(&self, ctx: &OpContext, values: &serde_json::Value) -> Result<Mesh> {
        self.0.run(ctx, values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rigid_moves_scale_then_turn_then_offset() {
        let r = Rigid {
            offset: DVec3::new(1., 0., 0.),
            turn: DVec3::new(0., 0., std::f64::consts::FRAC_PI_2),
            scale: DVec3::splat(2.),
        };
        let p = r.apply(DVec3::new(1., 0., 0.), DVec3::ZERO, 1.);
        assert!((p - DVec3::new(1., 2., 0.)).length() < 1e-12);
        assert_eq!(r.apply(DVec3::X, DVec3::ZERO, 0.), DVec3::X);
    }

    #[test]
    fn a_group_moves_as_one_body_by_its_mean_activation() {
        // Two letters of one word, side by side.
        let mut pts = vec![
            DVec3::new(0., 0., 0.),
            DVec3::new(1., 0., 0.),
            DVec3::new(2., 0., 0.),
            DVec3::new(3., 0., 0.),
        ];
        let ids: Vec<Identity> = [0, 0, 1, 1]
            .iter()
            .map(|&c| Identity {
                char: c,
                ..Default::default()
            })
            .collect();
        let half = Rigid {
            offset: DVec3::ZERO,
            turn: DVec3::new(0., 0., std::f64::consts::PI),
            scale: DVec3::ONE,
        };
        // Letter 0 fully on, letter 1 off: the word turns by half.
        move_groups(
            &mut pts,
            &ids,
            1,
            |id, _| if id.char == 0 { 1. } else { 0. },
            |_| true,
            |_| half,
        );
        // Turned 90 degrees about the word's middle (1.5, 0): x becomes y.
        assert!(
            (pts[0] - DVec3::new(1.5, -1.5, 0.)).length() < 1e-9,
            "{:?}",
            pts[0]
        );
        assert!((pts[3] - DVec3::new(1.5, 1.5, 0.)).length() < 1e-9);
    }

    #[test]
    fn selection_is_stable_per_seed() {
        let m = TextModifierOp {
            mod_random: 0.3,
            ..Default::default()
        };
        let ids: Vec<Identity> = (0..1000)
            .map(|c| Identity {
                char: c,
                ..Default::default()
            })
            .collect();
        let a: Vec<bool> = ids.iter().map(|i| m.selected(i)).collect();
        let b: Vec<bool> = ids.iter().map(|i| m.selected(i)).collect();
        assert_eq!(a, b);
        let share = a.iter().filter(|&&x| x).count();
        assert!((200..400).contains(&share), "{share}");
        let ranged = TextModifierOp {
            mod_start: 2.,
            mod_end: 3.,
            ..Default::default()
        };
        assert_eq!(ids.iter().filter(|i| ranged.selected(i)).count(), 2);
    }
}
