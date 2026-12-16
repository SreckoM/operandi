//! The `settings` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

pub(crate) mod color_management_preferences;
pub(crate) mod color_scheme_xml;
pub(crate) mod color_theme;
pub(crate) mod conditional_commands;
#[cfg(test)]
pub(crate) mod conditional_commands_tests;
pub(crate) mod defaults_preferences;
pub(crate) mod file_io_preferences;
pub(crate) mod handle_preferences;
#[cfg(test)]
pub(crate) mod history_limit_more_tests;
#[cfg(test)]
pub(crate) mod history_limit_tests;
pub(crate) mod input_map_editor;
pub(crate) mod input_map_extra_keys;
#[cfg(test)]
pub(crate) mod input_map_extra_keys_tests;
pub(crate) mod input_map_files;
#[cfg(test)]
pub(crate) mod input_map_files_tests;
pub(crate) mod input_map_modifiers;
pub(crate) mod input_map_views;
#[cfg(test)]
pub(crate) mod input_map_views_tests;
pub(crate) mod key_commands;
#[cfg(test)]
pub(crate) mod key_commands_tests;
pub(crate) mod mesh_items_preferences;
pub(crate) mod mouse_actions;
#[cfg(test)]
pub(crate) mod mouse_actions_tests;
pub(crate) mod mouse_map;
#[cfg(test)]
pub(crate) mod mouse_map_tests;
pub(crate) mod navigation_preferences;
pub(crate) mod preferences;
#[cfg(test)]
pub(crate) mod preferences_tier1_tests;
#[cfg(test)]
pub(crate) mod preferences_tier2_tests;
#[cfg(test)]
pub(crate) mod prefs_checkbox_tests;
pub(crate) mod prefs_commands;
pub(crate) mod prefs_file;
pub(crate) mod render_preferences;
pub(crate) mod selection_preferences;
pub(crate) mod ui_preferences;
pub(crate) mod undo_autosave;
pub(crate) mod units_preferences;
pub(crate) mod viewport_preferences;
