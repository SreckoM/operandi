//! The `slicing` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

#[cfg(test)]
pub(crate) mod add_loop_slide_options_tests;
pub(crate) mod boolean_dialog;
pub(crate) mod cut_dialogs;
pub(crate) mod drill_dialog;
pub(crate) mod path_slice_panel;
#[cfg(test)]
pub(crate) mod path_slice_tools_tests;
pub(crate) mod path_tool_panel;
#[cfg(test)]
pub(crate) mod slice_snapping_tests;
#[cfg(test)]
pub(crate) mod slice_tools_tests;
