// SPDX-FileCopyrightText: 2025-2026 Yoshiaki Tazaki
// SPDX-FileCopyrightText: 2026 Operandi contributors
//
// SPDX-License-Identifier: MPL-2.0
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.
//
// After Yoshiaki Tazaki's PartActionCenter kit
// (https://github.com/tazee/PartActionCenter, 64b9929): its part sources
// and box positions. Written fresh in Rust; none of the kit's Modo SDK
// code is used.

//! The Part Action Center (beyond Modo): every part of what the tool moves
//! turns and scales about its own point, a chosen spot on the part's world
//! bounding box (its middle, or the middle of one of its six sides).
//!
//! What a part is comes from the Source:
//! * **Selection Island**: the pieces the selection falls into, joined
//!   through the selection itself (as Local's clusters); with nothing
//!   selected, each connected piece of the mesh.
//! * **Part Tag**: points whose polygon carries the same Part tag (a point
//!   between two parts goes with its first polygon); untagged polygons
//!   make one part.
//! * **All Selected**: one box round everything the tool moves.
//!
//! The axes are the tool's (World unless another axis rule is chosen); the
//! box is measured in world space, so Bottom is the lowest world Y even on
//! a turned item. The kit's View position (the box side facing away from
//! the camera) needs the view in the core and isn't built.
use crate::{LocalClusters, LocalPiece, Mesh, Mode, Selection};
use glam::{DMat4, DVec3};
use std::collections::{BTreeMap, BTreeSet};

/// Where on each part's world bounding box its centre sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PartBox {
    #[default]
    Center,
    /// Lowest world Y.
    Bottom,
    /// Highest world Y.
    Top,
    /// Lowest world Z.
    Back,
    /// Highest world Z.
    Front,
    /// Lowest world X.
    Left,
    /// Highest world X.
    Right,
}

impl PartBox {
    /// Menu order.
    pub const ALL: [Self; 7] = [
        Self::Center,
        Self::Bottom,
        Self::Top,
        Self::Back,
        Self::Front,
        Self::Left,
        Self::Right,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Center => "Center",
            Self::Bottom => "Bottom",
            Self::Top => "Top",
            Self::Back => "Back",
            Self::Front => "Front",
            Self::Left => "Left",
            Self::Right => "Right",
        }
    }
    /// Script word (the kit's).
    pub fn script_name(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::Bottom => "bottom",
            Self::Top => "top",
            Self::Back => "back",
            Self::Front => "front",
            Self::Left => "left",
            Self::Right => "right",
        }
    }
    pub fn parse(text: &str) -> Option<Self> {
        let t = text.trim();
        Self::ALL
            .into_iter()
            .find(|b| t.eq_ignore_ascii_case(b.script_name()))
    }
    /// The point on the box `lo`..`hi` this position names.
    pub fn point(self, lo: DVec3, hi: DVec3) -> DVec3 {
        let mut p = (lo + hi) / 2.;
        match self {
            Self::Center => {}
            Self::Bottom => p.y = lo.y,
            Self::Top => p.y = hi.y,
            Self::Back => p.z = lo.z,
            Self::Front => p.z = hi.z,
            Self::Left => p.x = lo.x,
            Self::Right => p.x = hi.x,
        }
        p
    }
}

/// What makes a part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PartSource {
    #[default]
    Island,
    PartTag,
    AllSelected,
}

impl PartSource {
    pub const ALL: [Self; 3] = [Self::Island, Self::PartTag, Self::AllSelected];
    pub fn label(self) -> &'static str {
        match self {
            Self::Island => "Selection Island",
            Self::PartTag => "Part Tag",
            Self::AllSelected => "All Selected",
        }
    }
    /// Script word (the kit's).
    pub fn script_name(self) -> &'static str {
        match self {
            Self::Island => "island",
            Self::PartTag => "partTag",
            Self::AllSelected => "allSel",
        }
    }
    pub fn parse(text: &str) -> Option<Self> {
        let t = text.trim();
        Self::ALL
            .into_iter()
            .find(|s| t.eq_ignore_ascii_case(s.script_name()))
    }
}

/// The Part Action Center's settings: where on the box, and what a part is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PartCenter {
    pub position: PartBox,
    pub source: PartSource,
}

/// The parts of `moved` (points of `mesh`, whose world matrix is `world`):
/// each part's piece has its centre at the chosen spot of its world box,
/// given back in the item's own space, and no axes of its own (the tool's
/// axes). Parts are numbered in the order of their lowest point.
pub fn part_clusters(
    mesh: &Mesh,
    moved: &BTreeSet<u32>,
    selection: &Selection,
    part: PartCenter,
    world: DMat4,
) -> LocalClusters {
    // Each moved point's group key.
    let group_of: BTreeMap<u32, usize> = match part.source {
        PartSource::AllSelected => moved.iter().map(|&v| (v, 0)).collect(),
        PartSource::Island => crate::local_clusters(mesh, moved, selection).of,
        PartSource::PartTag => part_tag_groups(mesh, moved, selection),
    };
    let mut boxes: BTreeMap<usize, (DVec3, DVec3)> = BTreeMap::new();
    for (&v, &g) in &group_of {
        let Some(&p) = mesh.vertices.get(v as usize) else {
            continue;
        };
        let p = world.transform_point3(p);
        let e = boxes
            .entry(g)
            .or_insert((DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)));
        e.0 = e.0.min(p);
        e.1 = e.1.max(p);
    }
    let back = if world.determinant().is_finite() && world.determinant() != 0. {
        world.inverse()
    } else {
        DMat4::IDENTITY
    };
    let mut number: BTreeMap<usize, usize> = BTreeMap::new();
    let mut out = LocalClusters::default();
    for (&v, &g) in &group_of {
        let Some(&(lo, hi)) = boxes.get(&g) else {
            continue;
        };
        let cluster = *number.entry(g).or_insert_with(|| {
            out.pieces.push(LocalPiece {
                center: back.transform_point3(part.position.point(lo, hi)),
                axes: None,
                line: None,
                voted: false,
                selection_signs: false,
                turn: None,
            });
            out.pieces.len() - 1
        });
        out.of.insert(v, cluster);
    }
    out
}

/// Part Tag groups: each moved point goes with the Part tag of its first
/// polygon (the selected ones in Polygon mode); untagged polygons share one
/// group, and a point on no polygon joins that group too.
fn part_tag_groups(
    mesh: &Mesh,
    moved: &BTreeSet<u32>,
    selection: &Selection,
) -> BTreeMap<u32, usize> {
    let only_selected = selection.mode == Mode::Polygon && !selection.faces.is_empty();
    let chosen: BTreeSet<u32> = if only_selected {
        selection.faces.iter().copied().collect()
    } else {
        BTreeSet::new()
    };
    let mut tag_of: BTreeMap<u32, &str> = BTreeMap::new();
    for (f, face) in mesh.faces.iter().enumerate() {
        if only_selected && !chosen.contains(&(f as u32)) {
            continue;
        }
        let tag = face.part.as_deref().unwrap_or("");
        for &v in &face.vertices {
            if moved.contains(&v) {
                tag_of.entry(v).or_insert(tag);
            }
        }
    }
    let mut ids: BTreeMap<&str, usize> = BTreeMap::new();
    moved
        .iter()
        .map(|&v| {
            let tag = tag_of.get(&v).copied().unwrap_or("");
            let next = ids.len();
            (v, *ids.entry(tag).or_insert(next))
        })
        .collect()
}
