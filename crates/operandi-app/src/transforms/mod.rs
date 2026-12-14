//! The `transforms` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

#[cfg(test)]
pub(crate) mod absolute_scaling_tests;
pub(crate) mod absolute_scaling_ui;
pub(crate) mod center_pivot_button;
pub(crate) mod center_pivot_ui;
pub(crate) mod scale_offset_dialog;
#[cfg(test)]
pub(crate) mod scale_offset_tests;
#[cfg(test)]
pub(crate) mod scale_to_zero_tests;
pub(crate) mod set_position_dialog;
#[cfg(test)]
pub(crate) mod set_position_tests;
pub(crate) mod symmetrize_panel;
#[cfg(test)]
pub(crate) mod symmetry_tests;
pub(crate) mod symmetry_ui;
