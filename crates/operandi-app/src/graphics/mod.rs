//! The `graphics` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

#[cfg(test)]
pub(crate) mod advanced_view_tests;
pub(crate) mod backdrop_gpu;
pub(crate) mod budget_depth;
pub(crate) mod budget_visibility;
pub(crate) mod build_behind;
#[cfg(test)]
pub(crate) mod close_zoom_shading_tests;
#[cfg(test)]
pub(crate) mod drag_patch_tests;
pub(crate) mod draw_calls;
#[cfg(test)]
pub(crate) mod draw_depth_tests;
#[cfg(test)]
pub(crate) mod drawing_equivalence_tests;
pub(crate) mod environment_gpu;
pub(crate) mod fill_cone;
pub(crate) mod fill_index;
pub(crate) mod fill_slim;
#[cfg(test)]
pub(crate) mod fill_slim_tests;
pub(crate) mod frame_key;
#[cfg(test)]
pub(crate) mod frame_reuse_tests;
pub(crate) mod frame_stats;
pub(crate) mod free_memory;
#[cfg(test)]
pub(crate) mod gl_count_tests;
pub(crate) mod gpu;
pub(crate) mod gpu_arena;
pub(crate) mod gpu_backend;
pub(crate) mod gpu_chunks;
pub(crate) mod gpu_memory;
pub(crate) mod gpu_requirements;
pub(crate) mod gpu_reset;
pub(crate) mod gpu_scene;
pub(crate) mod grid;
#[cfg(test)]
pub(crate) mod grid_depth_tests;
#[cfg(test)]
pub(crate) mod heavy_mesh_frames_tests;
pub(crate) mod instance_draw;
#[cfg(test)]
pub(crate) mod instance_draw_tests;
#[cfg(test)]
pub(crate) mod instancer_frames_tests;
pub(crate) mod item_kinds_gpu;
pub(crate) mod item_outline_gpu;
#[cfg(test)]
pub(crate) mod list_release_tests;
pub(crate) mod matcap;
pub(crate) mod matcap_render;
pub(crate) mod material_gpu;
#[cfg(test)]
pub(crate) mod material_gpu_tests;
pub(crate) mod memory_readout;
pub(crate) mod outline;
#[cfg(test)]
pub(crate) mod particle_draw_tests;
pub(crate) mod particle_gpu;
pub(crate) mod process_memory;
pub(crate) mod session_draw;
#[cfg(test)]
pub(crate) mod session_draw_tests;
pub(crate) mod session_handles;
#[cfg(test)]
pub(crate) mod session_handles_tests;
#[cfg(test)]
pub(crate) mod shared_geometry_tests;
#[cfg(test)]
pub(crate) mod small_patches_tests;
pub(crate) mod splat_cache;
#[cfg(test)]
pub(crate) mod splat_draw_tests;
pub(crate) mod splat_gpu;
#[cfg(test)]
pub(crate) mod static_mesh_view_tests;
pub(crate) mod storm_gpu;
pub(crate) mod subd_gpu;
#[cfg(test)]
pub(crate) mod subd_gpu_tests;
pub(crate) mod viewport_lighting;
pub(crate) mod viewport_shadows;
pub(crate) mod volume_cache;
pub(crate) mod volume_deform_cache;
#[cfg(test)]
pub(crate) mod volume_draw_tests;
pub(crate) mod volume_gpu;
pub(crate) mod wire_crowd;
#[cfg(test)]
pub(crate) mod wire_fade_tests;
pub(crate) mod wire_pull;
