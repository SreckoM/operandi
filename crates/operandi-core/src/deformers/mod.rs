//! The `deformers` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

pub mod bend;
pub mod deform;
pub mod deform_finish;
pub mod falloff;
pub mod falloff_curve;
pub mod falloff_noise_type;
pub mod falloff_path;
pub mod falloff_pattern;
pub mod falloff_random;
pub mod falloff_reach;
pub mod falloff_screen;
pub mod heat_weight;
pub mod laplacian_smooth;
pub mod poly_haul;
pub mod poly_haul_modes;
pub mod tweak;
