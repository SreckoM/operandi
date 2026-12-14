//! The `input_devices` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

pub(crate) mod custom_modifiers;
#[cfg(test)]
pub(crate) mod custom_modifiers_tests;
pub(crate) mod drop_keys;
#[cfg(test)]
pub(crate) mod drop_keys_tests;
pub(crate) mod frame_panel;
#[cfg(test)]
pub(crate) mod frame_panel_tests;
pub(crate) mod input;
#[cfg(test)]
pub(crate) mod input_focus_tests;
#[cfg(test)]
pub(crate) mod items_list_keys_tests;
pub(crate) mod key_dispatch;
pub(crate) mod key_map_files;
#[cfg(test)]
pub(crate) mod key_map_files_tests;
pub(crate) mod key_toggles;
#[cfg(test)]
pub(crate) mod key_toggles_tests;
pub(crate) mod key_trace;
pub(crate) mod keymap;
pub(crate) mod keymap_file;
#[cfg(test)]
pub(crate) mod keymap_file_tests;
#[cfg(test)]
pub(crate) mod keymap_tests;
#[cfg(test)]
pub(crate) mod look_around_tests;
pub(crate) mod menu_chord_text;
#[cfg(test)]
pub(crate) mod mouse_rule_tests;
pub(crate) mod native;
#[cfg(test)]
pub(crate) mod nav_lock_hide_tests;
pub(crate) mod nav_pointer;
pub(crate) mod parity_keys;
pub(crate) mod reference_keymap;
#[cfg(test)]
pub(crate) mod reference_keymap_tests;
#[cfg(test)]
pub(crate) mod shifted_key_tests;
pub(crate) mod space_mode_keys;
pub(crate) mod space_mouse;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) mod tablet;
#[cfg(test)]
pub(crate) mod tool_keys_tests;
