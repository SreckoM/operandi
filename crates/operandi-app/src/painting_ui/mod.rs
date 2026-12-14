//! The `painting_ui` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

#[cfg(test)]
pub(crate) mod mesh_paint_tests;
pub(crate) mod mesh_paint_ui;
pub(crate) mod paint_tool_drop;
#[cfg(test)]
pub(crate) mod paint_tool_drop_tests;
pub(crate) mod painting;
#[cfg(test)]
pub(crate) mod painting_autocreate_tests;
pub(crate) mod painting_brush;
#[cfg(test)]
pub(crate) mod painting_brush_tests;
#[cfg(test)]
pub(crate) mod painting_drive_tests;
#[cfg(test)]
pub(crate) mod painting_highlight_tests;
pub(crate) mod painting_inks;
#[cfg(test)]
pub(crate) mod painting_inks_tests;
pub(crate) mod painting_layout;
#[cfg(test)]
pub(crate) mod painting_layout_tests;
#[cfg(test)]
pub(crate) mod painting_polish_tests;
pub(crate) mod painting_prefs;
#[cfg(test)]
pub(crate) mod painting_prefs_tests;
pub(crate) mod painting_sculpt;
#[cfg(test)]
pub(crate) mod painting_sculpt_tests;
#[cfg(test)]
pub(crate) mod painting_speed_tests;
#[cfg(test)]
pub(crate) mod painting_starter_tests;
#[cfg(test)]
pub(crate) mod painting_subd_tests;
#[cfg(test)]
pub(crate) mod painting_tabs_tests;
#[cfg(test)]
pub(crate) mod painting_tests;
pub(crate) mod painting_uv;
#[cfg(test)]
pub(crate) mod painting_uv_tests;
pub(crate) mod painting_viewer;
pub(crate) mod pie_brushes;
