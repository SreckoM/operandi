//! The `deformers` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

pub(crate) mod deform_panel;
#[cfg(test)]
pub(crate) mod deform_tab_tests;
#[cfg(test)]
pub(crate) mod falloff_batch2_tests;
#[cfg(test)]
pub(crate) mod falloff_batch3_tests;
#[cfg(test)]
pub(crate) mod falloff_batch4_tests;
#[cfg(test)]
pub(crate) mod falloff_batch5_tests;
#[cfg(test)]
pub(crate) mod falloff_batch6_tests;
#[cfg(test)]
pub(crate) mod falloff_noise_scale_tests;
#[cfg(test)]
pub(crate) mod falloff_noise_type_tests;
pub(crate) mod falloff_panel;
#[cfg(test)]
pub(crate) mod falloff_panel_tests;
#[cfg(test)]
pub(crate) mod soft_move_falloff_tests;
#[cfg(test)]
pub(crate) mod surface_tool_states_live_tests;
#[cfg(test)]
pub(crate) mod tweak_tests;
#[cfg(test)]
pub(crate) mod weight_map_menus_tests;
#[cfg(test)]
pub(crate) mod weights_distortion_tests;
