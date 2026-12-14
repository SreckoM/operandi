//! The `nodes` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

mod graph_components;
mod graph_keys;
pub mod graph_model;
mod graph_types;
pub mod graph_view;
pub mod node_graph;
pub mod node_graph_reader;
pub mod node_material;
pub mod node_view;
pub mod node_view_board;
pub mod node_view_commands;
pub mod node_view_settings;
