//! The `menus` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

pub(crate) mod app_menu;
#[cfg(test)]
pub(crate) mod handle_style_menu_tests;
pub(crate) mod help_menu;
pub(crate) mod menu_forms;
#[cfg(test)]
pub(crate) mod menu_forms_tests;
pub(crate) mod menu_shortcut_text;
pub(crate) mod modeling_menu;
pub(crate) mod native_menu;
pub(crate) mod pie_brushes;
#[cfg(test)]
pub(crate) mod pie_engine_tests;
#[cfg(test)]
pub(crate) mod pie_fill_b_tests;
#[cfg(test)]
pub(crate) mod pie_fill_tests;
pub(crate) mod pie_forms;
pub(crate) mod pie_inactive;
#[cfg(test)]
pub(crate) mod pie_inactive_tests;
pub(crate) mod pie_menu;
#[cfg(test)]
pub(crate) mod pie_menu_tests;
#[cfg(test)]
pub(crate) mod pie_toggles_tests;
pub(crate) mod pie_tool_option;
