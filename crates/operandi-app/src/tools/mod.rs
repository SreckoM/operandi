//! The `tools` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

pub(crate) mod auto_action_center_ui;
#[cfg(test)]
pub(crate) mod auto_action_center_ui_tests;
#[cfg(test)]
pub(crate) mod chamfer_edit_drag_tests;
pub(crate) mod click_finish;
#[cfg(test)]
pub(crate) mod click_finish_tests;
#[cfg(test)]
pub(crate) mod click_start_tests;
#[cfg(test)]
pub(crate) mod component_transform_tests;
#[cfg(test)]
pub(crate) mod creation_repeat_tests;
#[cfg(test)]
pub(crate) mod ctrl_constrain_tests;
#[cfg(test)]
pub(crate) mod drag_anywhere_tests;
#[cfg(test)]
pub(crate) mod drag_parity_tests;
pub(crate) mod drag_readout;
#[cfg(test)]
pub(crate) mod drag_undo_guard_tests;
#[cfg(test)]
pub(crate) mod drop_action_tests;
pub(crate) mod drop_action_ui;
pub(crate) mod edge_relax_panel;
pub(crate) mod edge_slide_panel;
pub(crate) mod empty_expand;
#[cfg(test)]
pub(crate) mod empty_expand_tests;
pub(crate) mod field_handoff;
#[cfg(test)]
pub(crate) mod haul_meshop_tests;
#[cfg(test)]
pub(crate) mod haul_session_tests;
#[cfg(test)]
pub(crate) mod haul_tests;
#[cfg(test)]
pub(crate) mod haul_user_tests;
pub(crate) mod help_mode;
#[cfg(test)]
pub(crate) mod help_mode_tests;
#[cfg(test)]
pub(crate) mod huge_scene_shapes;
#[cfg(test)]
pub(crate) mod huge_scene_tests;
#[cfg(test)]
pub(crate) mod link_button_tests;
pub(crate) mod link_mode;
pub(crate) mod live_fields;
pub(crate) mod mini_fields;
#[cfg(test)]
pub(crate) mod mini_fields_tests;
pub(crate) mod mini_properties;
#[cfg(test)]
pub(crate) mod mini_properties_tests;
pub(crate) mod numeric_draft;
#[cfg(test)]
pub(crate) mod perf_big_scenes_tests;
#[cfg(test)]
pub(crate) mod perf_drags_tests;
#[cfg(test)]
pub(crate) mod perf_snapshot_tests;
#[cfg(test)]
pub(crate) mod performance_tests;
pub(crate) mod pie_tool_option;
pub(crate) mod poly_haul_drag;
#[cfg(test)]
pub(crate) mod reset_tool_tests;
#[cfg(test)]
pub(crate) mod stack_drag_frames_tests;
pub(crate) mod tag_mode_ui;
#[cfg(test)]
pub(crate) mod tool_card_view_tests;
pub(crate) mod tool_exit_hint;
#[cfg(test)]
pub(crate) mod tool_field_handoff_tests;
pub(crate) mod tool_framing;
pub(crate) mod tool_info;
#[cfg(test)]
pub(crate) mod tool_properties_header_tests;
#[cfg(test)]
pub(crate) mod tool_speed_guard_tests;
pub(crate) mod transform_options_ui;
#[cfg(test)]
pub(crate) mod transform_options_ui_tests;
pub(crate) mod weld_drag;
