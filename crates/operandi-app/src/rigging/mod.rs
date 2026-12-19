//! The `rigging` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

pub(crate) mod acs3_resolution_field;
pub(crate) mod acs3_rig_clay_ui;
pub(crate) mod acs3_space_field;
pub(crate) mod auto_rig_files_ui;
pub(crate) mod bind_dialog_ui;
pub(crate) mod bind_map_dialog_ui;
pub(crate) mod character_rig_ui;
#[cfg(test)]
pub(crate) mod graph_edit_history_tests;
pub(crate) mod influence_dialog_ui;
pub(crate) mod muscle_live_ui;
pub(crate) mod pose_tool_ui;
#[cfg(test)]
pub(crate) mod rig_tab_tests;
#[cfg(test)]
pub(crate) mod rig_ui_tests;
pub(crate) mod rig_user_channels_ui;
pub(crate) mod schematic_arrange;
#[cfg(test)]
pub(crate) mod schematic_arrange_tests;
pub(crate) mod schematic_canvas;
#[cfg(test)]
pub(crate) mod schematic_canvas_tests;
pub(crate) mod schematic_channel_pick;
#[cfg(test)]
pub(crate) mod schematic_channel_pick_tests;
pub(crate) mod schematic_delete;
#[cfg(test)]
pub(crate) mod schematic_delete_tests;
pub(crate) mod schematic_display;
#[cfg(test)]
pub(crate) mod schematic_display_tests;
#[cfg(test)]
pub(crate) mod schematic_elbows_tests;
pub(crate) mod schematic_elbows_ui;
pub(crate) mod schematic_flow_turn;
pub(crate) mod schematic_group_cuts;
pub(crate) mod schematic_group_drag;
pub(crate) mod schematic_group_level;
pub(crate) mod schematic_group_props;
pub(crate) mod schematic_group_wire;
pub(crate) mod schematic_groups;
#[cfg(test)]
pub(crate) mod schematic_groups_tests;
#[cfg(test)]
pub(crate) mod schematic_helpers_tests;
pub(crate) mod schematic_item_drop;
#[cfg(test)]
pub(crate) mod schematic_item_drop_tests;
#[cfg(test)]
pub(crate) mod schematic_kit_wire_tests;
#[cfg(test)]
pub(crate) mod schematic_lost_drag_tests;
pub(crate) mod schematic_menu_list;
pub(crate) mod schematic_menu_wire;
pub(crate) mod schematic_minimap;
#[cfg(test)]
pub(crate) mod schematic_minimap_tests;
pub(crate) mod schematic_ng_ports;
#[cfg(test)]
pub(crate) mod schematic_notes_tests;
pub(crate) mod schematic_notes_ui;
pub(crate) mod schematic_pin_ui;
#[cfg(test)]
pub(crate) mod schematic_pin_ui_tests;
#[cfg(test)]
pub(crate) mod schematic_port_hover_tests;
pub(crate) mod schematic_replace_wire;
#[cfg(test)]
pub(crate) mod schematic_replace_wire_tests;
pub(crate) mod schematic_select;
#[cfg(test)]
pub(crate) mod schematic_select_tests;
pub(crate) mod schematic_ui;
#[cfg(test)]
pub(crate) mod schematic_unmap_tests;
#[cfg(test)]
pub(crate) mod schematic_values_tests;
pub(crate) mod schematic_values_ui;
#[cfg(test)]
pub(crate) mod skeleton_tool_tests;
pub(crate) mod skeleton_tool_ui;
mod stack_add;
pub(crate) mod stack_canvas;
#[cfg(test)]
pub(crate) mod stack_canvas_tests;
mod stack_menu;
