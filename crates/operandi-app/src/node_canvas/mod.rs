//! The `node_canvas` area (docs/CODEMAP.md): one box-and-wire canvas for
//! every node graph (docs/ONE_SCHEMATIC_HANDOFF.md, step 1). It knows
//! nothing about rigs or materials; levels hand it a model and act on
//! what it reports.

pub(crate) mod canvas;
#[cfg(test)]
pub(crate) mod canvas_tests;
pub(crate) mod dots;
#[cfg(test)]
pub(crate) mod dots_tests;
pub(crate) mod events;
pub(crate) mod geometry;
#[cfg(test)]
pub(crate) mod geometry_extremes_tests;
#[cfg(test)]
pub(crate) mod geometry_tests;
pub(crate) mod gesture;
#[cfg(test)]
pub(crate) mod gesture_options_tests;
#[cfg(test)]
pub(crate) mod gesture_tests;
pub(crate) mod marking;
#[cfg(test)]
pub(crate) mod marking_tests;
pub(crate) mod model;
pub(crate) mod nav;
#[cfg(test)]
pub(crate) mod nav_tests;
pub(crate) mod paint;
pub(crate) mod paint_banks;
pub(crate) mod paint_fan;
#[cfg(test)]
pub(crate) mod paint_tests;
pub(crate) mod port_looks;
#[cfg(test)]
pub(crate) mod rig_options_tests;
#[cfg(test)]
pub(crate) mod robustness_tests;
pub(crate) mod style;
#[cfg(test)]
pub(crate) mod style_tests;
pub(crate) mod view;
#[cfg(test)]
pub(crate) mod view_extremes_tests;
#[cfg(test)]
pub(crate) mod view_tests;
