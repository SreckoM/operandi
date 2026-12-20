//! The `window_layout` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

pub(crate) mod button_variants;
#[cfg(test)]
pub(crate) mod button_variants_tests;
pub(crate) mod diagnostics_window;
pub(crate) mod dialog_place;
pub(crate) mod falloff_curve_ui;
pub(crate) mod floating;
pub(crate) mod floating_level;
pub(crate) mod form;
pub(crate) mod form_app;
pub(crate) mod form_editor;
#[cfg(test)]
pub(crate) mod form_editor_pie_tests;
#[cfg(test)]
pub(crate) mod form_editor_tests;
pub(crate) mod form_icons;
#[cfg(test)]
pub(crate) mod form_icons_tests;
pub(crate) mod haul_panels;
pub(crate) mod layout;
pub(crate) mod layout_keys;
#[cfg(test)]
pub(crate) mod layout_keys_tests;
#[cfg(test)]
pub(crate) mod layout_tests;
pub(crate) mod layouts_edit;
#[cfg(test)]
pub(crate) mod layouts_edit_tests;
#[cfg(test)]
pub(crate) mod layouts_tests;
pub(crate) mod mode_bar_overflow;
#[cfg(test)]
pub(crate) mod narrow_window_tests;
pub(crate) mod option_row;
pub(crate) mod palettes;
#[cfg(test)]
pub(crate) mod palettes_tests;
#[cfg(test)]
pub(crate) mod pane_border_press_tests;
pub(crate) mod panel_close;
pub(crate) mod panel_dot;
#[cfg(test)]
pub(crate) mod panel_dot_tests;
pub(crate) mod panel_maximize;
#[cfg(test)]
pub(crate) mod panel_maximize_tests;
pub(crate) mod panel_popover;
#[cfg(test)]
pub(crate) mod panel_popover_tests;
pub(crate) mod panel_presets;
#[cfg(test)]
pub(crate) mod panel_presets_tests;
pub(crate) mod panel_registry;
pub(crate) mod panels;
pub(crate) mod part_center_menu;
#[cfg(test)]
pub(crate) mod reset_layout_dock_tests;
pub(crate) mod selection_toggles;
#[cfg(test)]
pub(crate) mod selection_toggles_tests;
pub(crate) mod side_copies;
pub(crate) mod side_tabs;
pub(crate) mod tool_form;
pub(crate) mod tool_form_haul;
pub(crate) mod tool_set_cycle;
#[cfg(test)]
pub(crate) mod tool_set_cycle_tests;
pub(crate) mod tool_set_segment;
pub(crate) mod tool_split;
pub(crate) mod tool_tab_cycle;
#[cfg(test)]
pub(crate) mod tool_tab_cycle_tests;
pub(crate) mod tool_tab_order;
#[cfg(test)]
pub(crate) mod tool_tab_order_tests;
#[cfg(test)]
pub(crate) mod toolbar_buttons_tests;
pub(crate) mod toolbar_collapsed;
#[cfg(test)]
pub(crate) mod toolbar_collapsed_tests;
pub(crate) mod toolbar_mode;
#[cfg(test)]
pub(crate) mod toolbar_mode_tests;
pub(crate) mod toolbar_scroll_bars;
#[cfg(test)]
pub(crate) mod toolbar_scroll_bars_tests;
#[cfg(test)]
pub(crate) mod toolbar_width_tests;
pub(crate) mod toolbox;
pub(crate) mod toolbox_flick;
#[cfg(test)]
pub(crate) mod toolbox_flick_tests;
pub(crate) mod toolbox_form;
#[cfg(test)]
pub(crate) mod toolbox_form_tests;
#[cfg(test)]
pub(crate) mod toolbox_press_drag_tests;
pub(crate) mod toolbox_rhythm;
#[cfg(test)]
pub(crate) mod toolbox_rhythm_tests;
#[cfg(test)]
pub(crate) mod toolbox_sets_tests;
#[cfg(test)]
pub(crate) mod tooltip_names_tests;
pub(crate) mod view_tab_presets;
pub(crate) mod views;
pub(crate) mod window_pie;
#[cfg(test)]
pub(crate) mod window_pie_tests;
pub(crate) mod window_state;
pub(crate) mod workbench;
#[cfg(test)]
pub(crate) mod workbench_tests;
pub(crate) mod workspace;
pub(crate) mod zone_menu;
pub(crate) mod zone_toggles;
#[cfg(test)]
pub(crate) mod zone_toggles_tests;
