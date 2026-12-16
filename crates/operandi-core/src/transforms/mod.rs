//! The `transforms` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

pub(crate) mod absolute_scaling;
pub mod action_center;
pub mod action_center_modes;
pub mod align_tools;
pub mod angle_snap;
pub mod auto_axis;
pub mod center_placement;
pub mod element_center;
pub mod freeze;
pub mod item_pivots;
pub mod multi_tools;
pub mod multi_transform;
pub mod part_action_center;
pub mod pivot_service;
pub mod selection_axes;
pub(crate) mod set_position;
pub(crate) mod symmetrize_region;
pub mod symmetrize_tool;
pub mod symmetry;
pub mod symmetry_fix;
pub mod symmetry_sides;
pub mod symmetry_support;
pub mod transform_options;
pub mod transform_repeat;
pub mod units;
pub mod workplane_edit;
pub mod workplane_fit;
pub mod workplane_frame;
