//! The `duplication` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

pub mod best_fit;
pub mod cloud_set;
pub mod curve_generator;
pub mod duplicate;
pub mod duplicate_copier;
pub(crate) mod duplicate_hierarchy;
pub mod duplicate_items;
pub mod duplicate_sweep;
pub mod duplicate_transform;
pub mod generator;
pub mod instance_lod;
pub mod instance_override;
pub mod instance_time;
pub(crate) mod instancer_commands;
pub mod merge_instance;
pub mod mesh_instance;
pub mod point_set;
pub mod push_apart;
pub mod radial;
pub mod replica_carry;
pub mod replicator;
pub mod surface_generator;
pub mod transform_duplicate;
