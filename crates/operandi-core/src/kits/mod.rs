//! The `kits` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

pub mod kit_commands;
pub mod kit_contract;
pub mod kit_drawings;
pub mod kit_driver_package;
pub mod kit_fields;
pub mod kit_folder;
pub mod kit_get;
pub mod kit_hydra;
pub mod kit_import;
pub mod kit_item_commands;
pub mod kit_items;
pub mod kit_live;
pub mod kit_manifest;
pub mod kit_materials;
pub mod kit_meshop;
pub mod kit_meshop_bulk;
pub mod kit_panel;
pub mod kit_progress;
pub mod kit_reference;
pub mod kit_render;
pub mod kit_structure;
pub mod kit_worker_package;
pub mod live_delta;
pub mod no_console;
pub mod render_renderer;
pub mod render_snapshot;
