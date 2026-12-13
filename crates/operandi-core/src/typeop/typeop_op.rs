//! TypeOp Rich Text as a Mesh Stack op (`typeop.richtext.item`): formatted
//! text (Markdown subset or TypeOp JSON) with several fonts, sizes and
//! materials, wrapping and alignment, built as letter polygons and added
//! to the op's input.
//!
//! Ported from Leonard Billeke's TypeOp kit for Modo (MIT; docs/DEPENDENCIES.md). The
//! values keep the kit's channel names, so its `item.channel` scripts and
//! presets port. The Modo glue (package, schematic links, commands) is
//! rebuilt on Operandi's Mesh Stack; the engine is ported.
//!
//! What it writes, as the kit did:
//! - one material per run (`{mat:Name}` in Markdown, `material` in JSON);
//! - polygon sets `TypeChar_0007`, `TypeWord_002`, `TypeLine_000` per
//!   letter, word and line (Write Selection Sets), and `TypeOp_Rim` for the
//!   walls of solid letters;
//! - weight maps `TypeOp_CharOrder`, `TypeOp_WordIndex`,
//!   `TypeOp_LineIndex` (0 to 1 in reading order) and `TypeOp_Random`,
//!   one value per letter so deformers move letters rigidly (Write Weight
//!   Maps).
//!
//! Provisional (Operandi's own reading of the kit, 2026-11-28):
//! - Output Curves gives closed polylines (or closed Curves) of the glyph
//!   contours; Points gives one point per letter with the maps, and
//!   `TypeOp_Index` (the letter's prototype band, for replicators) and
//!   `size`.
//! - File mode reads the file each time the op runs; change Reload to
//!   read an edited file again.
//! - Empty text shows the sample text while Placeholder When Empty is on,
//!   and adds nothing while it's off.
use crate::mesh_stack_builtin::{check, choice, count, distance};
use crate::meshop_types::InputScope;
use crate::meshop_types::{Field, FieldKind, OpContext, OpDef, OpNote, Typed, TypedOp};
use crate::typeop_document::{self as doc, Align, BlockRotate, Document, StyleMap};
use crate::typeop_effect as fx;
use crate::typeop_fonts as fonts;
use crate::typeop_layout::{Placed, layout};
use crate::typeop_tessellate::{GlyphCap, glyph_cap};
use crate::{CurveKind, Face, Mesh, PolygonRepresentation, Result};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub const RICH_TEXT_ID: &str = "typeop.richtext.item";
/// What an empty text shows while Placeholder When Empty is on.
pub const DEFAULT_TEXT: &str = "# TypeOp\n\nRich **text** in *Operandi*.";
/// At most this many letters (a guard against pasting a book).
const MAX_CHARS: usize = 20_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct RichTextOp {
    /// 0 the Text value, 1 a file.
    pub source: u32,
    pub text: String,
    pub file_path: String,
    /// Change to read the file again.
    pub reload: u32,
    pub font_regular: String,
    pub font_bold: String,
    pub font_italic: String,
    pub font_bold_italic: String,
    /// Capital height, metres.
    pub size: f64,
    /// 0 = no wrapping.
    pub frame_width: f64,
    /// 0 left, 1 centre, 2 right, 3 justified.
    pub align: u32,
    pub ligatures: bool,
    /// Hyphenate words that don't fit (typeop_hyphen.rs).
    pub hyphen_enable: bool,
    /// The hyphenation language (`de_DE`, `en_US`, `fr` ...) or the path
    /// of a `hyph_*.dic` file.
    pub hyphen_lang: String,
    pub frame_height: f64,
    pub frame_adv_x: f64,
    pub frame_adv_y: f64,
    pub line_spacing: f64,
    /// Extra advance per letter, em fraction.
    pub tracking: f64,
    /// Variable fonts: draw the letters at Weight (and Width) instead of
    /// the font's default instance; the layout stays.
    pub vf_enable: bool,
    /// The `wght` axis value (400 regular, 700 bold).
    pub vf_weight: f64,
    /// The `wdth` axis value, percent (100 normal).
    pub vf_width: f64,
    /// Added to Weight times each letter's effector activation.
    pub vf_fx_weight: f64,
    /// Axis values are rounded to this step (each step is one instance).
    pub vf_step: f64,
    /// Curve quality (chord tolerance 0.003 / resolution of the cap height).
    pub resolution: f64,
    /// 0 faces, 1 solid, 2 curves, 3 points.
    pub output_mode: u32,
    pub depth: f64,
    /// 0 polyline, 1 curve.
    pub curve_type: u32,
    pub rim_set: bool,
    pub write_maps: bool,
    pub write_sets: bool,
    pub block_transforms: bool,
    /// 0 off, 1 fixed, 2 offset, 3 upright.
    pub block_rotate: u32,
    /// Radians.
    pub block_rot_x: f64,
    pub block_rot_y: f64,
    pub block_rot_z: f64,
    pub placeholder: bool,
    /// Built-in effector: 0 off, 1 falloff (the falloff in its Falloffs slot), 2 time.
    pub fx_mode: u32,
    pub fx_invert: bool,
    pub fx_offset_x: f64,
    pub fx_offset_y: f64,
    pub fx_offset_z: f64,
    /// Radians, about Z.
    pub fx_rotate: f64,
    pub fx_rotate_x: f64,
    pub fx_rotate_y: f64,
    pub fx_scale_x: f64,
    pub fx_scale_y: f64,
    pub fx_scale_z: f64,
    /// Space added after each letter times its activation, metres; the
    /// letters after it on its line move aside (no rewrap).
    pub fx_tracking: f64,
    /// Time mode, seconds.
    pub fx_start: f64,
    pub fx_duration: f64,
    pub fx_stagger: f64,
    pub fx_ease: bool,
    /// 0 character, 1 word, 2 line, 3 block, 4 all.
    pub fx_pivot: u32,
    /// Text on a curve: the mesh item whose curves it follows (0 = none).
    pub curve_item: u64,
    /// Start along the curve, metres.
    pub curve_offset: f64,
    /// Which of the item's curves (counted from 0, in polygon order).
    pub curve_index: u32,
    /// Line i on curve Curve Index + i.
    pub curve_per_line: bool,
    /// Where the effector acts: 0 before the text goes onto the curve
    /// (world), 1 along it (curve, the default).
    pub fx_space: u32,
}
impl Default for RichTextOp {
    fn default() -> Self {
        Self {
            source: 0,
            text: String::new(),
            file_path: String::new(),
            reload: 0,
            font_regular: String::new(),
            font_bold: String::new(),
            font_italic: String::new(),
            font_bold_italic: String::new(),
            size: 0.1,
            frame_width: 0.,
            align: 0,
            ligatures: true,
            hyphen_enable: false,
            hyphen_lang: "de_DE".into(),
            frame_height: 0.,
            frame_adv_x: 0.,
            frame_adv_y: 0.,
            line_spacing: doc::LINE_SPACING,
            tracking: 0.,
            vf_enable: false,
            vf_weight: 400.,
            vf_width: 100.,
            vf_fx_weight: 0.,
            vf_step: 25.,
            resolution: 1.,
            output_mode: 0,
            depth: 0.02,
            curve_type: 0,
            rim_set: true,
            write_maps: true,
            write_sets: true,
            block_transforms: true,
            block_rotate: 0,
            block_rot_x: 0.,
            block_rot_y: 0.,
            block_rot_z: 0.,
            placeholder: true,
            fx_mode: 0,
            fx_invert: false,
            fx_offset_x: 0.,
            fx_offset_y: 0.,
            fx_offset_z: 0.,
            fx_rotate: 0.,
            fx_rotate_x: 0.,
            fx_rotate_y: 0.,
            fx_scale_x: 1.,
            fx_scale_y: 1.,
            fx_scale_z: 1.,
            fx_tracking: 0.,
            fx_start: 0.,
            fx_duration: 0.5,
            fx_stagger: 0.05,
            fx_ease: true,
            fx_pivot: 0,
            curve_item: 0,
            curve_offset: 0.,
            curve_index: 0,
            curve_per_line: false,
            fx_space: 1,
        }
    }
}

/// What the op reads from the stack besides its values: the scene time
/// and the falloff in its Falloffs slot, if any.
#[derive(Default)]
pub struct Env<'a> {
    /// Seconds.
    pub time: f64,
    pub falloff: Option<&'a dyn Fn(DVec3) -> f64>,
    /// The linked item's curves, finely sampled, in this item's space.
    pub curves: Vec<Vec<DVec3>>,
}

/// The curves of `mesh` (its polyline polygons) as dense point lists.
pub fn curves_of(mesh: &Mesh) -> Vec<Vec<DVec3>> {
    (0..mesh.faces.len())
        .filter_map(|f| match mesh.attributes.representations.get(f) {
            Some(PolygonRepresentation::Polyline { closed, curve }) => {
                let pts: Vec<DVec3> = mesh.faces[f]
                    .vertices
                    .iter()
                    .map(|&v| mesh.vertices[v as usize])
                    .collect();
                let mut dense =
                    crate::curves::sample_adaptive(&pts, *curve, *closed, 2f64.to_radians());
                if *closed && let Some(&first) = dense.first() {
                    dense.push(first);
                }
                (dense.len() >= 2).then_some(dense)
            }
            _ => None,
        })
        .collect()
}

/// A polyline by arc length: the point and the direction at `s` metres
/// from its start, `s` clamped to the curve (`true` when it was).
fn along(curve: &[DVec3], s: f64) -> (DVec3, DVec3, bool) {
    let total: f64 = curve.windows(2).map(|w| w[0].distance(w[1])).sum();
    let clamped = s < 0. || s > total;
    let mut left = s.clamp(0., total);
    for w in curve.windows(2) {
        let len = w[0].distance(w[1]);
        if len <= 0. {
            continue;
        }
        if left <= len {
            return (w[0].lerp(w[1], left / len), (w[1] - w[0]) / len, clamped);
        }
        left -= len;
    }
    let n = curve.len();
    let dir = (curve[n - 1] - curve[n - 2]).normalize_or(DVec3::X);
    (curve[n - 1], dir, clamped)
}

/// A placed glyph's geometry in the label's plane, before the block
/// matrix: its cap's points moved into place, with a depth per point once
/// something turned it out of the plane.
#[derive(Clone, Debug)]
pub struct Fragment {
    pub placed: Placed,
    pub cap: Arc<GlyphCap>,
    pub points: Vec<DVec2>,
    /// Depth per point, when a 3D turn gave it one.
    pub depth: Option<Vec<f64>>,
    /// Depth of the whole letter.
    pub z: f64,
}
impl Fragment {
    fn new(placed: Placed, tolerance_rel: f64) -> Self {
        let cap = glyph_cap(&placed.face, placed.glyph, tolerance_rel);
        let o = DVec2::new(placed.x, placed.y);
        let points = cap.points.iter().map(|p| o + *p * placed.scale).collect();
        Self {
            placed,
            cap,
            points,
            depth: None,
            z: 0.,
        }
    }
    /// The middle of its bounding box (its own pivot).
    pub fn pivot(&self) -> DVec3 {
        pivot_of(std::slice::from_ref(self))
    }
    fn point(&self, i: usize, z: f64) -> DVec3 {
        let p = self.points[i];
        DVec3::new(
            p.x,
            p.y,
            self.z + z + self.depth.as_ref().map_or(0., |d| d[i]),
        )
    }
}

/// Effector Tracking: `amount` times each letter's activation added after
/// it, so the letters after it on its line move aside.
fn track(placed: &mut [Placed], acts: &BTreeMap<u32, f64>, amount: f64) {
    let mut lines: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (i, p) in placed.iter().enumerate() {
        lines.entry(p.line_index).or_default().push(i);
    }
    for mut idx in lines.into_values() {
        idx.sort_by(|&a, &b| placed[a].x.total_cmp(&placed[b].x));
        let mut shift = 0.;
        let mut last_char = None;
        for i in idx {
            let p = &mut placed[i];
            // A letter of several glyphs adds its space once, after it.
            if let Some(prev) = last_char
                && prev != p.char_index
            {
                shift += amount * acts.get(&prev).copied().unwrap_or(0.);
            }
            last_char = Some(p.char_index);
            p.x += shift;
        }
    }
}

/// The middle of the fragments' combined bounding box, at their mean depth.
pub fn pivot_of(frags: &[Fragment]) -> DVec3 {
    let mut lo = DVec2::splat(f64::INFINITY);
    let mut hi = DVec2::splat(f64::NEG_INFINITY);
    for f in frags {
        for p in &f.points {
            lo = lo.min(*p);
            hi = hi.max(*p);
        }
    }
    if !lo.is_finite() {
        // A glyph with no outline sits at its origin.
        return frags
            .first()
            .map_or(DVec3::ZERO, |f| DVec3::new(f.placed.x, f.placed.y, f.z));
    }
    let z = frags.iter().map(|f| f.z).sum::<f64>() / frags.len().max(1) as f64;
    ((lo + hi) / 2.).extend(z)
}

impl RichTextOp {
    fn check(&self) -> Result<()> {
        crate::mesh_stack_builtin::finite(
            &[
                self.size,
                self.frame_width,
                self.frame_height,
                self.frame_adv_x,
                self.frame_adv_y,
                self.line_spacing,
                self.tracking,
                self.resolution,
                self.depth,
                self.block_rot_x,
                self.block_rot_y,
                self.block_rot_z,
                self.fx_offset_x,
                self.fx_offset_y,
                self.fx_offset_z,
                self.fx_rotate,
                self.fx_rotate_x,
                self.fx_rotate_y,
                self.fx_scale_x,
                self.fx_scale_y,
                self.fx_scale_z,
                self.fx_tracking,
                self.vf_weight,
                self.vf_width,
                self.vf_fx_weight,
                self.vf_step,
                self.fx_start,
                self.fx_duration,
                self.fx_stagger,
                self.curve_offset,
            ],
            "Rich Text values",
        )?;
        if self.size.is_nan() || self.size <= 0. {
            return Err("Size must be above 0".into());
        }
        if self.vf_step < 1. {
            return Err("Weight Step must be 1 or more".into());
        }
        if self.frame_width < 0. || self.frame_height < 0. || self.depth < 0. {
            return Err("Frame Width, Frame Height and Depth can't be negative".into());
        }
        if self.source > 1
            || self.align > 3
            || self.output_mode > 3
            || self.curve_type > 1
            || self.block_rotate > 3
            || self.fx_mode > 2
            || self.fx_pivot > 4
            || self.fx_space > 1
        {
            return Err("A choice is out of range".into());
        }
        Ok(())
    }

    /// The four slots, each resolved (an unknown font falls back to the
    /// slot's DejaVu face, with a note).
    fn style_map(&self, notes: &mut Vec<String>) -> StyleMap {
        let slot = |value: &str, default: &str, notes: &mut Vec<String>| {
            let v = value.trim();
            if v.is_empty() {
                return default.to_owned();
            }
            match fonts::face(v) {
                Ok(_) => v.to_owned(),
                Err(e) => {
                    notes.push(format!("{e}; using {default}"));
                    default.to_owned()
                }
            }
        };
        StyleMap {
            regular: slot(&self.font_regular, fonts::DEFAULT_REGULAR, notes),
            bold: slot(&self.font_bold, fonts::DEFAULT_BOLD, notes),
            italic: slot(&self.font_italic, fonts::DEFAULT_ITALIC, notes),
            bold_italic: slot(&self.font_bold_italic, fonts::DEFAULT_BOLD_ITALIC, notes),
        }
    }

    /// The text: the Text value, or the file (Markdown, TypeOp JSON, or a
    /// Word .docx turned into TypeOp JSON, as the kit reads them).
    fn source_text(&self, fonts: &StyleMap) -> Result<String> {
        if self.source == 1 {
            let path = self.file_path.trim();
            if path.is_empty() {
                return Err("File mode is on but no file is set".into());
            }
            if path.to_lowercase().ends_with(".docx") {
                let bytes = std::fs::read(path).map_err(|e| format!("Can't read {path}: {e}"))?;
                return crate::typeop_docx::docx_to_json(&bytes, fonts);
            }
            return std::fs::read_to_string(path).map_err(|e| format!("Can't read {path}: {e}"));
        }
        Ok(self.text.clone())
    }

    /// The document the values describe.
    pub fn document(&self, notes: &mut Vec<String>) -> Result<Document> {
        let fonts = self.style_map(notes);
        let mut text = self.source_text(&fonts)?;
        if text.trim().is_empty() {
            text = if self.placeholder {
                DEFAULT_TEXT.into()
            } else {
                String::new()
            };
        }
        if text.chars().count() > MAX_CHARS {
            return Err(format!("Text is limited to {MAX_CHARS} characters"));
        }
        let json = text.trim_start().starts_with('{');
        let mut d = if json {
            let mut d = doc::load_json(&text, self.size, &fonts.regular)?;
            for p in &mut d.paragraphs {
                for r in &mut p.runs {
                    if let Err(e) = fonts::face(&r.font) {
                        notes.push(format!("{e}; using the regular font"));
                        r.font = fonts.regular.clone();
                    }
                }
            }
            if d.frame_width == 0. {
                d.frame_width = self.frame_width;
            }
            d
        } else {
            let mut d = doc::parse_markdown(
                &text,
                &fonts,
                self.size,
                self.line_spacing,
                crate::material::DEFAULT_MATERIAL,
            );
            d.frame_width = self.frame_width;
            // Align and Tracking apply to Markdown; JSON carries its own.
            for p in &mut d.paragraphs {
                p.align = Align::from_index(self.align);
                for r in &mut p.runs {
                    r.tracking += self.tracking;
                }
            }
            d
        };
        d.ligatures = self.ligatures;
        d.hyphenate = None;
        if self.hyphen_enable {
            let lang = self.hyphen_lang.trim();
            match crate::typeop_hyphen::hyphenator(lang) {
                Ok(_) => d.hyphenate = Some(lang.to_owned()),
                Err(e) => notes.push(format!("{e}; hyphenation is off")),
            }
            if self.frame_width <= 0. && d.frame_width <= 0. {
                notes.push("Hyphenation needs a Frame Width to wrap at".into());
            }
        }
        d.frame_height = self.frame_height;
        d.frame_advance = (self.frame_adv_x, self.frame_adv_y);
        notes.append(&mut d.warnings);
        let rotate = BlockRotate::from_index(self.block_rotate);
        for p in &mut d.paragraphs {
            if !self.block_transforms {
                p.transform = None;
            } else if let Some(m) = p.transform {
                p.transform = Some(doc::override_rotation(
                    m,
                    rotate,
                    self.block_rot_x.to_degrees(),
                    self.block_rot_y.to_degrees(),
                    self.block_rot_z.to_degrees(),
                ));
            }
        }
        Ok(d)
    }

    /// The letters, laid out and tessellated, before the block matrices.
    pub fn fragments(&self, notes: &mut Vec<String>) -> Result<(Document, Vec<Fragment>)> {
        self.fragments_in(&Env::default(), notes)
    }

    /// [`RichTextOp::fragments`] with the effector's shape changes, which
    /// come before the letters are tessellated (the kit's
    /// `_apply_tracking` and `_apply_variable_fonts`): Effector Tracking
    /// moves the letters after an active one aside, and Variable Font
    /// draws each letter at its weight. The layout itself stays (no
    /// rewrap), as in the kit.
    pub fn fragments_in(
        &self,
        env: &Env,
        notes: &mut Vec<String>,
    ) -> Result<(Document, Vec<Fragment>)> {
        let d = self.document(notes)?;
        let (mut placed, _) = layout(&d)?;
        let tol = 0.003 / self.resolution.max(0.05);
        let tracking = self.fx_mode != 0 && self.fx_tracking != 0.;
        let weighting = self.vf_enable && self.fx_mode != 0 && self.vf_fx_weight != 0.;
        let acts = if tracking || weighting {
            let first: Vec<Fragment> = placed
                .iter()
                .cloned()
                .map(|p| Fragment::new(p, tol))
                .collect();
            self.activations(env, &first)
        } else {
            None
        };
        if tracking && let Some(acts) = &acts {
            track(&mut placed, acts, self.fx_tracking);
        }
        if self.vf_enable {
            self.instance_fonts(&mut placed, acts.as_ref().filter(|_| weighting), notes);
        }
        let frags = placed.into_iter().map(|p| Fragment::new(p, tol)).collect();
        Ok((d, frags))
    }

    /// Each letter's face at Weight (plus Effector Weight times its
    /// activation) and Width, rounded to Weight Step.
    fn instance_fonts(
        &self,
        placed: &mut [Placed],
        acts: Option<&BTreeMap<u32, f64>>,
        notes: &mut Vec<String>,
    ) {
        let step = self.vf_step.max(1.);
        let round = |v: f64| ((v / step).round() * step) as f32;
        let mut static_fonts = BTreeSet::new();
        for p in placed {
            let axes = p.face.axes();
            if axes.is_empty() {
                static_fonts.insert(p.face.key.clone());
                continue;
            }
            let a = acts
                .and_then(|a| a.get(&p.char_index))
                .copied()
                .unwrap_or(0.);
            let mut want = vec![(*b"wght", round(self.vf_weight + a * self.vf_fx_weight))];
            if (self.vf_width - 100.).abs() > 1e-6 {
                want.push((*b"wdth", round(self.vf_width)));
            }
            p.face = p.face.instance(&want);
        }
        for key in static_fonts {
            notes.push(format!(
                "\"{key}\" isn't a variable font: Weight doesn't change it (try Lora)"
            ));
        }
    }

    /// The text's own mesh (without the op's input).
    pub fn build(&self, env: &Env, notes: &mut Vec<String>) -> Result<Mesh> {
        self.check()?;
        if self.fx_mode == 1 && env.falloff.is_none() {
            notes.push("Effector Falloff needs a falloff in its Falloffs slot".into());
        }
        let (d, frags) = self.fragments_in(env, notes)?;
        let mut owner = Vec::new();
        let mut mesh = match self.output_mode {
            2 => self.curves(&frags, &mut owner),
            3 => self.points(&frags, &mut owner),
            _ => self.polygons(
                &frags,
                &mut owner,
                if self.output_mode == 1 {
                    self.depth
                } else {
                    0.
                },
            ),
        };
        let on_curve = !env.curves.is_empty();
        let acts = if on_curve && self.fx_space == 0 {
            self.place_on_curves(env, &frags, &owner, &mut mesh.vertices, notes);
            self.effector(env, &frags, &owner, &mut mesh.vertices)
        } else {
            let acts = self.effector(env, &frags, &owner, &mut mesh.vertices);
            if on_curve {
                self.place_on_curves(env, &frags, &owner, &mut mesh.vertices, notes);
            }
            acts
        };
        if !on_curve {
            apply_block_transforms(&d, &frags, &owner, &mut mesh.vertices);
        } else if d.paragraphs.iter().any(|p| p.transform.is_some()) {
            notes.push("On a curve, block transforms are ignored".into());
        }
        self.write_maps(&frags, &owner, acts.as_ref(), &mut mesh);
        Ok(mesh)
    }

    /// Text on curves: each letter's middle goes to its x position as
    /// length along the curve, its baseline on the curve, turned to the
    /// curve's direction in XY; the curve's Z lifts it. The letters keep
    /// their shapes.
    fn place_on_curves(
        &self,
        env: &Env,
        frags: &[Fragment],
        owner: &[usize],
        points: &mut [DVec3],
        notes: &mut Vec<String>,
    ) {
        let mut members: Vec<Vec<usize>> = vec![Vec::new(); frags.len()];
        for (v, &fi) in owner.iter().enumerate() {
            members[fi].push(v);
        }
        let mut clamped = false;
        for (fi, f) in frags.iter().enumerate() {
            let m = &members[fi];
            if m.is_empty() {
                continue;
            }
            let line = if self.curve_per_line {
                f.placed.line_index
            } else {
                0
            };
            let ci = (self.curve_index as usize + line as usize).min(env.curves.len() - 1);
            let (lo, hi) = m
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| {
                    (lo.min(points[v].x), hi.max(points[v].x))
                });
            let cx = (lo + hi) / 2.;
            let (pos, dir, c) = along(&env.curves[ci], self.curve_offset + cx);
            clamped |= c;
            let (sa, ca) = dir.y.atan2(dir.x).sin_cos();
            let base = f.placed.y;
            for &v in m {
                let p = points[v];
                let (x, y) = (p.x - cx, p.y - base);
                points[v] = DVec3::new(
                    pos.x + x * ca - y * sa,
                    pos.y + x * sa + y * ca,
                    p.z + pos.z,
                );
            }
        }
        if clamped {
            notes.push("The text is longer than the curve: letters past the end stop there".into());
        }
    }

    /// Activation per letter, or `None` with the effector off.
    fn activations(&self, env: &Env, frags: &[Fragment]) -> Option<BTreeMap<u32, f64>> {
        let mut acts = BTreeMap::new();
        for f in frags {
            let a = match self.fx_mode {
                1 => env.falloff.map_or(0., |w| w(f.pivot()).clamp(0., 1.)),
                2 => fx::type_on(
                    env.time,
                    self.fx_start,
                    self.fx_duration,
                    self.fx_stagger,
                    f.placed.char_index,
                ),
                _ => return None,
            };
            let a = if self.fx_ease { fx::ease(a) } else { a };
            acts.insert(f.placed.char_index, if self.fx_invert { 1. - a } else { a });
        }
        Some(acts)
    }

    /// The built-in effector on the label's points, before the block
    /// matrices; the letters' activations.
    fn effector(
        &self,
        env: &Env,
        frags: &[Fragment],
        owner: &[usize],
        points: &mut [DVec3],
    ) -> Option<BTreeMap<u32, f64>> {
        let acts = self.activations(env, frags)?;
        let rigid = fx::Rigid {
            offset: DVec3::new(self.fx_offset_x, self.fx_offset_y, self.fx_offset_z),
            turn: DVec3::new(self.fx_rotate_x, self.fx_rotate_y, self.fx_rotate),
            scale: DVec3::new(self.fx_scale_x, self.fx_scale_y, self.fx_scale_z),
        };
        if !rigid.is_none() {
            let ids: Vec<fx::Identity> = owner
                .iter()
                .map(|&fi| identity(&frags[fi].placed))
                .collect();
            fx::move_groups(
                points,
                &ids,
                self.fx_pivot,
                |id, _| acts.get(&id.char).copied().unwrap_or(0.),
                |_| true,
                |_| rigid,
            );
        }
        Some(acts)
    }

    /// `owner` gets the fragment of each point.
    fn polygons(&self, frags: &[Fragment], owner: &mut Vec<usize>, depth: f64) -> Mesh {
        let mut mesh = Mesh::default();
        let mut walls = BTreeSet::new();
        let mut face_owner: Vec<usize> = Vec::new();
        for (fi, f) in frags.iter().enumerate() {
            let n = f.points.len() as u32;
            let base = mesh.vertices.len() as u32;
            let face = |v: Vec<u32>| Face {
                vertices: v,
                uv: None,
                material: f.placed.material.clone(),
                smooth: false,
                part: None,
                material_label: None,
            };
            let mut faces = Vec::new();
            if depth <= 0. {
                mesh.vertices
                    .extend((0..f.points.len()).map(|i| f.point(i, 0.)));
                faces.extend(
                    f.cap
                        .triangles
                        .iter()
                        .map(|t| face(t.iter().map(|i| base + i).collect())),
                );
            } else {
                let back = base + n;
                mesh.vertices
                    .extend((0..f.points.len()).map(|i| f.point(i, depth / 2.)));
                mesh.vertices
                    .extend((0..f.points.len()).map(|i| f.point(i, -depth / 2.)));
                for t in &f.cap.triangles {
                    faces.push(face(t.iter().map(|i| base + i).collect()));
                    faces.push(face(t.iter().rev().map(|i| back + i).collect()));
                }
                for [a, b] in &f.cap.border {
                    walls.insert((mesh.faces.len() + faces.len()) as u32);
                    faces.push(face(vec![base + a, back + a, back + b, base + b]));
                }
            }
            owner.extend(std::iter::repeat_n(fi, mesh.vertices.len() - base as usize));
            face_owner.extend(std::iter::repeat_n(fi, faces.len()));
            mesh.faces.extend(faces);
        }
        if self.write_sets {
            write_sets(frags, &face_owner, &mut mesh);
        }
        if self.rim_set && !walls.is_empty() {
            mesh.attributes
                .polygon_sets
                .insert("TypeOp_Rim".into(), walls);
        }
        mesh
    }

    fn curves(&self, frags: &[Fragment], owner: &mut Vec<usize>) -> Mesh {
        let mut mesh = Mesh::default();
        let mut face_owner = Vec::new();
        let curve = if self.curve_type == 1 {
            CurveKind::Curve {
                start_control: false,
                end_control: false,
            }
        } else {
            CurveKind::Line
        };
        for (fi, f) in frags.iter().enumerate() {
            let base = mesh.vertices.len() as u32;
            mesh.vertices
                .extend((0..f.points.len()).map(|i| f.point(i, 0.)));
            owner.extend(std::iter::repeat_n(fi, f.points.len()));
            for l in &f.cap.loops {
                mesh.faces.push(Face {
                    vertices: l.iter().map(|i| base + i).collect(),
                    uv: None,
                    material: f.placed.material.clone(),
                    smooth: false,
                    part: None,
                    material_label: None,
                });
                mesh.attributes
                    .representations
                    .push(PolygonRepresentation::Polyline {
                        closed: true,
                        curve,
                    });
                face_owner.push(fi);
            }
        }
        if self.write_sets {
            write_sets(frags, &face_owner, &mut mesh);
        }
        mesh
    }

    fn points(&self, frags: &[Fragment], owner: &mut Vec<usize>) -> Mesh {
        let mut mesh = Mesh::default();
        owner.extend(0..frags.len());
        mesh.vertices = frags.iter().map(Fragment::pivot).collect();
        // The replicator's prototype band per letter: letter i of the
        // sorted distinct letters owns [i/n, (i+1)/n); its middle is written.
        let letters: BTreeSet<&str> = frags.iter().map(|f| f.placed.text.as_str()).collect();
        let band: BTreeMap<&str, usize> =
            letters.iter().enumerate().map(|(i, l)| (*l, i)).collect();
        let n = letters.len().max(1) as f64;
        let index = frags
            .iter()
            .enumerate()
            .map(|(i, f)| (i as u32, (band[f.placed.text.as_str()] as f64 + 0.5) / n))
            .collect();
        mesh.attributes
            .point_weights
            .insert("TypeOp_Index".into(), index);
        let size = frags
            .iter()
            .enumerate()
            .map(|(i, f)| (i as u32, f.placed.size / self.size))
            .collect();
        mesh.attributes.point_weights.insert("size".into(), size);
        mesh
    }

    fn write_maps(
        &self,
        frags: &[Fragment],
        owner: &[usize],
        acts: Option<&BTreeMap<u32, f64>>,
        mesh: &mut Mesh,
    ) {
        if !self.write_maps || frags.is_empty() {
            return;
        }
        let per_point = |f: &dyn Fn(&Placed) -> f64| -> BTreeMap<u32, f64> {
            owner
                .iter()
                .enumerate()
                .map(|(v, &fi)| (v as u32, f(&frags[fi].placed)))
                .collect()
        };
        let pw = &mut mesh.attributes.point_weights;
        // Counted from 1, so no value is 0 (a weight of 0 means "not in the map").
        pw.insert(
            fx::CHAR_MAP.into(),
            per_point(&|p| f64::from(p.char_index) + 1.),
        );
        pw.insert(
            fx::WORD_MAP.into(),
            per_point(&|p| f64::from(p.word_index) + 1.),
        );
        pw.insert(
            fx::LINE_MAP.into(),
            per_point(&|p| f64::from(p.line_index) + 1.),
        );
        pw.insert(fx::BLOCK_MAP.into(), per_point(&|p| f64::from(p.para) + 1.));
        if let Some(acts) = acts {
            pw.insert(
                "TypeOp_Activation".into(),
                per_point(&|p| acts.get(&p.char_index).copied().unwrap_or(0.)),
            );
        }
        let max = |k: fn(&Placed) -> u32| {
            f64::from(frags.iter().map(|f| k(&f.placed)).max().unwrap_or(0).max(1))
        };
        let (dc, dw, dl) = (
            max(|p| p.char_index),
            max(|p| p.word_index),
            max(|p| p.line_index),
        );
        let mut maps: [BTreeMap<u32, f64>; 4] = Default::default();
        for (v, &fi) in owner.iter().enumerate() {
            let p = &frags[fi].placed;
            let v = v as u32;
            maps[0].insert(v, f64::from(p.char_index) / dc);
            maps[1].insert(v, f64::from(p.word_index) / dw);
            maps[2].insert(v, f64::from(p.line_index) / dl);
            maps[3].insert(v, random(p.char_index));
        }
        let [c, w, l, r] = maps;
        let pw = &mut mesh.attributes.point_weights;
        pw.insert("TypeOp_CharOrder".into(), c);
        pw.insert("TypeOp_WordIndex".into(), w);
        pw.insert("TypeOp_LineIndex".into(), l);
        pw.insert("TypeOp_Random".into(), r);
    }
}

/// The kit's stable per-letter random value in [0, 1].
pub fn random(char_index: u32) -> f64 {
    ((u64::from(char_index) * 2_654_435_761) % 1_000_003) as f64 / 1_000_002.
}

fn identity(p: &Placed) -> fx::Identity {
    fx::Identity {
        char: p.char_index,
        word: p.word_index,
        line: p.line_index,
        block: p.para,
    }
}

fn write_sets(frags: &[Fragment], face_owner: &[usize], mesh: &mut Mesh) {
    let sets = &mut mesh.attributes.polygon_sets;
    for (face, &fi) in face_owner.iter().enumerate() {
        let p = &frags[fi].placed;
        for name in [
            format!("TypeChar_{:04}", p.char_index),
            format!("TypeWord_{:03}", p.word_index),
            format!("TypeLine_{:03}", p.line_index),
        ] {
            sets.entry(name).or_default().insert(face as u32);
        }
    }
}

/// The paragraphs' matrices on the finished points, the last step.
fn apply_block_transforms(d: &Document, frags: &[Fragment], owner: &[usize], points: &mut [DVec3]) {
    for (p, &fi) in points.iter_mut().zip(owner) {
        if let Some(m) = d.paragraphs[frags[fi].placed.para as usize].transform {
            *p = DVec3::new(
                m[0] * p.x + m[1] * p.y + m[2] * p.z + m[3],
                m[4] * p.x + m[5] * p.y + m[6] * p.z + m[7],
                m[8] * p.x + m[9] * p.y + m[10] * p.z + m[11],
            );
        }
    }
}

impl TypedOp for RichTextOp {
    fn run(&self, ctx: &OpContext) -> Result<Mesh> {
        let mut notes = Vec::new();
        let weigh = ctx.falloff.map(|w| w.weigher());
        let mut curves = Vec::new();
        if self.curve_item != 0 {
            for source in ctx.sources()? {
                curves.extend(curves_of(&source.local_mesh()));
            }
            if curves.is_empty() {
                notes.push("The Curve item has no curves".into());
            }
        }
        let env = Env {
            time: ctx.time.seconds(),
            falloff: weigh.as_ref().map(|w| w as &dyn Fn(DVec3) -> f64),
            curves,
        };
        let text = self.build(&env, &mut notes);
        for n in notes {
            ctx.note(OpNote {
                item: 0,
                text: n,
                problem: true,
            });
        }
        let text = text?;
        let mut out = ctx.input.clone();
        let first = out.faces.len() as u32;
        crate::append_mesh(&mut out, text)?;
        let n = out.faces.len() as u32;
        ctx.tag(&mut out, "text", first..n);
        Ok(out)
    }
}

pub(crate) fn entries() -> Vec<Arc<dyn OpDef>> {
    let num = |k, l| Field::new(k, l, FieldKind::Number);
    let text = |k, l| Field::new(k, l, FieldKind::Text);
    let angle = |k, l| Field::new(k, l, FieldKind::Angle);
    let percent = |k, l| Field::new(k, l, FieldKind::Percent);
    let font = |k, l| Field::new(k, l, FieldKind::Font);
    let mut def = Typed::<RichTextOp>::new(
        RICH_TEXT_ID,
        "Rich Text",
        "Create/TypeOp",
        false,
        vec![
            choice("source", "Source", &["Text", "File"]),
            Field::new("text", "Text", FieldKind::LongText),
            text("filePath", "Text File"),
            count("reload", "Reload File", 0, u32::MAX),
            font("fontRegular", "Font"),
            font("fontBold", "Bold Font"),
            font("fontItalic", "Italic Font"),
            font("fontBoldItalic", "Bold Italic Font"),
            distance("size", "Size"),
            distance("frameWidth", "Frame Width"),
            choice(
                "align",
                "Alignment",
                &["Left", "Center", "Right", "Justify"],
            ),
            num("lineSpacing", "Line Spacing"),
            num("tracking", "Tracking"),
            check("ligatures", "Ligatures"),
            check("hyphenEnable", "Hyphenate"),
            text("hyphenLang", "Hyphenation Language"),
            distance("frameHeight", "Frame Height"),
            distance("frameAdvX", "Next Frame X"),
            distance("frameAdvY", "Next Frame Y"),
            num("resolution", "Resolution"),
            check("vfEnable", "Variable Font"),
            num("vfWeight", "Weight"),
            num("vfWidth", "Width"),
            num("vfFxWeight", "Effector Weight"),
            num("vfStep", "Weight Step"),
            choice(
                "outputMode",
                "Output",
                &["Faces", "Solid", "Curves", "Points"],
            ),
            distance("depth", "Depth"),
            choice("curveType", "Curve Type", &["Polyline", "Curve"]),
            check("writeMaps", "Write Weight Maps"),
            check("writeSets", "Write Selection Sets"),
            check("rimSet", "Rim Selection Set"),
            check("blockTransforms", "Use Block Transforms"),
            choice(
                "blockRotate",
                "Block Rotation",
                &["Off", "Fixed", "Offset", "Upright"],
            ),
            angle("blockRotX", "Block Rotation X"),
            angle("blockRotY", "Block Rotation Y"),
            angle("blockRotZ", "Block Rotation Z"),
            check("placeholder", "Placeholder When Empty"),
            choice("fxMode", "Effector", &["Off", "Falloff", "Time"]),
            check("fxInvert", "Invert"),
            distance("fxOffsetX", "Offset X"),
            distance("fxOffsetY", "Offset Y"),
            distance("fxOffsetZ", "Offset Z"),
            angle("fxRotateX", "Rotation X"),
            angle("fxRotateY", "Rotation Y"),
            angle("fxRotate", "Rotation Z"),
            percent("fxScaleX", "Scale X"),
            percent("fxScaleY", "Scale Y"),
            percent("fxScaleZ", "Scale Z"),
            distance("fxTracking", "Effector Tracking"),
            num("fxStart", "Start Time"),
            num("fxDuration", "Duration"),
            num("fxStagger", "Stagger"),
            check("fxEase", "Ease"),
            choice(
                "fxPivot",
                "Transform Pivot",
                &["Character", "Word", "Line", "Block", "All"],
            ),
            Field::new("curveItem", "Curve", FieldKind::Item),
            distance("curveOffset", "Curve Offset"),
            count("curveIndex", "Curve Index", 0, 9999),
            check("curvePerLine", "Curve per Line"),
            choice("fxSpace", "Effector Space", &["World", "Curve"]),
        ],
    )
    .with_groups(&[("text", "Rich Text")]);
    def.time = true;
    vec![Arc::new(RichTextDef(def))]
}

/// The table entry, with the values that don't apply greyed (UIC-117).
struct RichTextDef(Typed<RichTextOp>);
impl OpDef for RichTextDef {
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
    fn groups(&self) -> Vec<(String, String)> {
        self.0.groups()
    }
    fn uses_time(&self) -> bool {
        true
    }
    fn field_unavailable(&self, key: &str, values: &serde_json::Value) -> Option<String> {
        let v: RichTextOp = serde_json::from_value(values.clone()).unwrap_or_default();
        let json = v.source == 0 && v.text.trim_start().starts_with('{');
        let why = |cond: bool, reason: &str| (!cond).then(|| reason.to_owned());
        match key {
            "text" => why(v.source == 0, "Source is File"),
            "filePath" | "reload" => why(v.source == 1, "Source is Text"),
            "align" | "tracking" | "lineSpacing" => {
                why(!json, "A JSON document sets this per paragraph")
            }
            "depth" => why(v.output_mode == 1, "Only for Solid output"),
            "curveType" => why(v.output_mode == 2, "Only for Curves output"),
            "rimSet" => why(v.output_mode == 1, "Only for Solid output"),
            "frameAdvX" | "frameAdvY" => why(v.frame_height > 0., "Frame Height is 0 (one frame)"),
            "hyphenLang" => why(v.hyphen_enable, "Hyphenate is off"),
            "vfWeight" | "vfWidth" | "vfStep" => why(v.vf_enable, "Variable Font is off"),
            "vfFxWeight" => why(
                v.vf_enable && v.fx_mode != 0,
                "Needs Variable Font and an Effector",
            ),
            "blockRotate" => why(v.block_transforms, "Use Block Transforms is off"),
            "blockRotX" | "blockRotY" | "blockRotZ" => why(
                v.block_transforms && matches!(v.block_rotate, 1 | 2),
                "Block Rotation is Off or Upright",
            ),
            "fxStart" | "fxDuration" | "fxStagger" => why(v.fx_mode == 2, "Effector isn't Time"),
            k if k.starts_with("fx") && k != "fxMode" && k != "fxSpace" => {
                why(v.fx_mode != 0, "Effector is Off")
            }
            "curveOffset" | "curveIndex" | "curvePerLine" | "fxSpace" => {
                why(v.curve_item != 0, "No Curve item")
            }
            _ => None,
        }
    }
    fn run(&self, ctx: &OpContext, values: &serde_json::Value) -> Result<Mesh> {
        self.0.run(ctx, values)
    }
}
