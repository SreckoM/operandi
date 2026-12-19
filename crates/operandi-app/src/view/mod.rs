//! The `view` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

#[cfg(test)]
pub(crate) mod ac_axis_handle_tests;
#[cfg(test)]
pub(crate) mod ac_center_grip_tests;
#[cfg(test)]
pub(crate) mod ac_item_press_tests;
#[cfg(test)]
pub(crate) mod ac_local_walls_tests;
#[cfg(test)]
pub(crate) mod ac_placement_tests;
#[cfg(test)]
pub(crate) mod ac_press_tests;
#[cfg(test)]
pub(crate) mod ac_right_press_tests;
#[cfg(test)]
pub(crate) mod ac_rules_step1_tests;
#[cfg(test)]
pub(crate) mod ac_rules_step3_tests;
pub(crate) mod action_center_click;
#[cfg(test)]
pub(crate) mod action_center_keys_tests;
pub(crate) mod action_center_menu;
#[cfg(test)]
pub(crate) mod action_center_menu_tests;
#[cfg(test)]
pub(crate) mod active_mesh_pick_tests;
pub(crate) mod advanced_view;
#[cfg(test)]
pub(crate) mod afs_single_element_handle_tests;
pub(crate) mod camera;
pub(crate) mod camera_view_menu;
#[cfg(test)]
pub(crate) mod camera_view_menu_tests;
#[cfg(test)]
pub(crate) mod camera_view_settle_tests;
pub(crate) mod copy_walks;
pub(crate) mod cursor_wrap;
pub(crate) mod curve_edges;
#[cfg(test)]
pub(crate) mod curve_edges_tests;
pub(crate) mod duplicate_view;
#[cfg(test)]
pub(crate) mod extend_handles_tests;
#[cfg(test)]
pub(crate) mod fit_empty_scene_tests;
#[cfg(test)]
pub(crate) mod frame_selection_tests;
#[cfg(test)]
pub(crate) mod gizmo_grab_tests;
pub(crate) mod handle_ids;
pub(crate) mod handle_tips;
#[cfg(test)]
pub(crate) mod handle_tips_tests;
pub(crate) mod haul_view;
#[cfg(test)]
mod item_move_parent_scale_tests;
pub(crate) mod orbit_selected;
pub(crate) mod orbit_throw;
#[cfg(test)]
pub(crate) mod orbit_throw_tests;
pub(crate) mod path_slice_view;
pub(crate) mod path_tool_view;
#[cfg(test)]
pub(crate) mod perf_view_tests;
pub(crate) mod picking;
#[cfg(test)]
pub(crate) mod placement_snap_tests;
#[cfg(test)]
pub(crate) mod plane_handles_tests;
#[cfg(test)]
pub(crate) mod ring_depth_tests;
#[cfg(test)]
pub(crate) mod rotate_ring_tests;
pub(crate) mod selection_normals;
pub(crate) mod slice_view;
pub(crate) mod snap_kinds;
#[cfg(test)]
pub(crate) mod snap_occluder_tests;
pub(crate) mod snap_service;
#[cfg(test)]
pub(crate) mod snap_service_tests;
pub(crate) mod snapping;
#[cfg(test)]
pub(crate) mod snapping_tests;
pub(crate) mod snaps_panel;
#[cfg(test)]
pub(crate) mod snaps_panel_tests;
pub(crate) mod subdivision_view;
pub(crate) mod trackball_offer;
pub(crate) mod view_display;
pub(crate) mod view_display_ui;
pub(crate) mod view_fov;
pub(crate) mod view_nav;
pub(crate) mod viewport_buttons;
#[cfg(test)]
pub(crate) mod viewport_center_tests;
pub(crate) mod viewport_properties;
#[cfg(test)]
pub(crate) mod zoom_to_surface_tests;
