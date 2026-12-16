//! The `kits` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

pub(crate) mod kit_command_run;
#[cfg(test)]
pub(crate) mod kit_command_run_tests;
pub(crate) mod kit_commands;
#[cfg(test)]
pub(crate) mod kit_commands_tests;
pub(crate) mod kit_get_ui;
#[cfg(test)]
pub(crate) mod kit_get_ui_tests;
pub(crate) mod kit_library_preferences;
pub(crate) mod kit_manager;
#[cfg(test)]
pub(crate) mod kit_manager_tests;
pub(crate) mod kit_material_ui;
pub(crate) mod kit_picture;
#[cfg(test)]
pub(crate) mod kit_reference_tests;
pub(crate) mod kit_stack;
pub(crate) mod kit_ui;
pub(crate) mod kit_view;
pub(crate) mod kit_widget;
pub(crate) mod kit_worker;
#[cfg(test)]
mod lightwave_package_qa;
