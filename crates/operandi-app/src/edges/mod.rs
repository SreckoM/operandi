//! The `edges` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

pub(crate) mod bridge_panel;
#[cfg(test)]
pub(crate) mod edge_loop_delete_tests;
pub(crate) mod edge_panel;
#[cfg(test)]
pub(crate) mod edge_tab_tests;
pub(crate) mod edges_to_curves_ui;
pub(crate) mod vertex_panel;
#[cfg(test)]
pub(crate) mod vertex_panel_tests;
