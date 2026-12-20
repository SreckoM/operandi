// Windows release builds open no console window beside the app; the log
// lines it showed are in Window > Diagnostics, and `--console` brings a
// console back (files/windows_console.rs). Debug builds keep theirs.
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]
mod files;
#[allow(unused_imports)]
use files::kit_import_ui;
#[allow(unused_imports)]
use files::kit_structure_ui;
#[allow(unused_imports)]
use files::{
    about, app_environment, bug_report, bug_report_capture, file_chooser, file_commands,
    image_decode, image_preview, image_viewer, image_viewer_ui, import, import_into,
    interchange_ui, open_documents, project_files, project_ui, recent_scenes, report_bug_dialog,
    resource_write, scenes, system_open, update_check, update_check_ui, update_install,
    usd_import_dialog,
};
#[cfg(test)]
#[allow(unused_imports)]
use files::{
    bridge_recovery_save_tests, cone_new_document_retention_tests, drop_files_tests,
    file_chooser_tests, file_error_tests, journal_tests, new_scene_empty_mesh_tests, scenes_tests,
};
mod transforms;
#[cfg(test)]
#[allow(unused_imports)]
use transforms::{
    absolute_scaling_tests, scale_offset_tests, scale_to_zero_tests, set_position_tests,
    symmetry_tests,
};
#[allow(unused_imports)]
use transforms::{
    absolute_scaling_ui, scale_offset_dialog, set_position_dialog, symmetrize_panel, symmetry_ui,
};
mod presets;
#[allow(unused_imports)]
use presets::{
    add_browser, online_library, online_library_ui, preset_browser, preset_browser_ui,
    preset_thumbs, preset_ui, profile_browser, profile_library, project_presets,
    tool_presets_panel, value_presets,
};
#[cfg(test)]
#[allow(unused_imports)]
use presets::{online_library_tests, preset_drop_tests, preset_ui_tests, tool_presets_tests};
mod anim;
#[allow(unused_imports)]
use anim::{
    anim_keys, anim_switch, anim_ui, channel_links_ui, channel_panel_ui, channel_row, clip_picker,
    physics_cache_bar, playblast_output, timeline,
};
#[cfg(test)]
#[allow(unused_imports)]
use anim::{anim_ui_tests, animated_scene_frames_tests, channel_panel_tests};
mod controls;
#[allow(unused_imports)]
use controls::{
    branding, collapse_line, colour_field, colour_picker, detents, icon_packs, icons, log_ring,
    numeric_tab, original_compatible, os_color, os_mouse, popup_title, range_labels,
    rendered_icons, scrub, tree_list, typography, ui_text, unavailable, value_display,
};
#[cfg(test)]
#[allow(unused_imports)]
use controls::{number_field_tests, numeric_tab_tests, scrub_tests, tree_list_tests};
mod commands;
#[cfg(feature = "qa")]
#[allow(unused_imports)]
use commands::qa;
#[allow(unused_imports)]
use commands::{
    command, command_handlers, command_history, command_history_ui, i2_route, identity_audit, mcp,
    mcp_pointer, python_ui, view_camera,
};
#[cfg(test)]
#[allow(unused_imports)]
use commands::{
    command_contract_tests, command_history_tests, command_line_tests, command_names_tests,
    command_registry_gaps, command_registry_tests, doors_tests, guide_menus_tests,
    guide_python_tests, guide_shortcuts_tests, mcp_pointer_tests, monkey_tests, python_ui_tests,
    ui_inventory,
};
mod create_tools;
#[allow(unused_imports)]
use create_tools::radius_feedback;
#[cfg(test)]
#[allow(unused_imports)]
use create_tools::radius_feedback_tests;
#[cfg(test)]
#[allow(unused_imports)]
use create_tools::{
    cone_numeric_repeat_history_tests, contour_tests, draw_point_mode_tests, draw_tools_tests,
    patch_safety_tests, pen_interactive_tests, pen_ui_tests, plane_teapot_tests,
    primitive_depth_drag_tests, primitive_falloff_tests, primitive_modifier_tests,
    primitive_ui_tests, solid_sketch_ui_tests,
};
#[allow(unused_imports)]
use create_tools::{
    cone_panel, contour_ui, curve_hands_on, curve_tab, draw_tools, ellipsoid_panel, guides_ui,
    pen_interactive_ui, primitive_input, primitive_panel, shape_panel, solid_sketch_ui,
};
mod items;
#[allow(unused_imports)]
use items::cable_sim_ui;
#[allow(unused_imports)]
use items::cage_ui;
#[allow(unused_imports)]
use items::python_meshop_ui;
#[allow(unused_imports)]
use items::transform_target;
#[cfg(test)]
#[allow(unused_imports)]
use items::transform_target_tests;
#[allow(unused_imports)]
use items::vertex_maps_ui;
#[cfg(test)]
#[allow(unused_imports)]
use items::vertex_maps_ui_tests;
#[allow(unused_imports)]
use items::{
    create_utility, duplicate_item_rows, groups_ui, item_common_ui, item_extras_ui, item_list_ui,
    item_transform_ui, items_tree, mesh_stack_falloff_ui, mesh_stack_selection_ui, mesh_stack_ui,
    meshblend_ui, physics_cloth_ui, physics_constraint_ui, physics_continua_ui, physics_force_ui,
    physics_particle_ui, physics_smoke_ui, physics_ui, replica_rows, replicator_ui,
    rich_text_editor_ui, splat_ui, statistics_ui, vertex_normal_ui, volume_ui,
};
#[cfg(test)]
#[allow(unused_imports)]
use items::{
    create_utility_tests, group_eye_tests, item_list_header_tests, mesh_stack_falloff_tests,
    mesh_stack_tests, replica_safety_tests, rich_text_editor_tests, scene_panel_tests,
    statistics_ui_tests,
};
mod painting_ui;
#[cfg(test)]
#[allow(unused_imports)]
use painting_ui::mesh_paint_tests;
#[allow(unused_imports)]
use painting_ui::mesh_paint_ui;
#[allow(unused_imports)]
use painting_ui::{
    painting, painting_brush, painting_inks, painting_layout, painting_prefs, painting_sculpt,
    painting_uv, painting_viewer,
};
#[cfg(test)]
#[allow(unused_imports)]
use painting_ui::{
    painting_autocreate_tests, painting_brush_tests, painting_drive_tests,
    painting_highlight_tests, painting_inks_tests, painting_layout_tests, painting_polish_tests,
    painting_prefs_tests, painting_sculpt_tests, painting_speed_tests, painting_starter_tests,
    painting_subd_tests, painting_tabs_tests, painting_tests, painting_uv_tests,
};
// The read-only Node Material graph draws through the shared node canvas
// (step 2); the editing parts wait for the board and the Schematic to move
// onto it (docs/ONE_SCHEMATIC_HANDOFF.md, steps 3-4). `expect` fails the
// build once nothing in it is unused, so this line cannot outlive its reason.
// Every editor draws through the canvas since step 4; these general parts
// (`show`, `Primary`, `rect`, `wire_curve`, `CancelReason::Caller`,
// `WireWidth::Scaled`) wait for the one window (step 5) or are tests' own.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "general canvas parts no editor uses yet")
)]
mod node_canvas;
mod nodes;
#[allow(unused_imports)]
use nodes::{graph_editor, materialx_ui, node_edit_ui, node_material_ui, node_view_open};
#[cfg(test)]
#[allow(unused_imports)]
use nodes::{
    materialx_ui_tests, node_edit_ui_tests, node_material_ui_tests, node_view_close_tests,
    node_view_open_tests, node_view_panel_tests, shader_layer_menu_tests,
};
mod view;
use crate::prefs_file::PrefsFile;
use snaps_panel::SnapPreset;
#[cfg(test)]
#[allow(unused_imports)]
use view::action_center_keys_tests;
#[cfg(test)]
#[allow(unused_imports)]
use view::frame_selection_tests;
#[cfg(test)]
#[allow(unused_imports)]
use view::rotate_ring_tests;
#[cfg(test)]
#[allow(unused_imports)]
use view::{
    ac_item_press_tests, ac_local_walls_tests, ac_press_tests, ac_rules_step1_tests,
    ac_rules_step3_tests, active_mesh_pick_tests, camera_view_settle_tests, extend_handles_tests,
    gizmo_grab_tests, handle_tips_tests, perf_view_tests, placement_snap_tests,
    plane_handles_tests, snap_mesh_stack_tests, snap_occluder_tests, snap_service_tests,
    snapping_tests, snaps_panel_tests, viewport_center_tests, zoom_to_surface_tests,
};
#[allow(unused_imports)]
use view::{
    action_center_click, camera, cursor_wrap, duplicate_view, handle_ids, handle_tips, haul_view,
    orbit_selected, orbit_throw, path_slice_view, path_tool_view, picking, selection_normals,
    slice_view, snap_kinds, snap_service, snapping, snaps_panel, subdivision_view, trackball_offer,
    view_display, view_display_ui, view_fov, view_nav, viewport_buttons, viewport_properties,
};
mod menus;
#[allow(unused_imports)]
use menus::{
    app_menu, help_menu, menu_forms, menu_shortcut_text, modeling_menu, native_menu, pie_forms,
    pie_menu,
};
#[cfg(test)]
#[allow(unused_imports)]
use menus::{handle_style_menu_tests, menu_forms_tests, pie_engine_tests, pie_menu_tests};
mod graphics;
#[allow(unused_imports)]
use graphics::volume_deform_cache;
#[allow(unused_imports)]
use graphics::{
    backdrop_gpu, environment_gpu, frame_stats, free_memory, gpu, gpu_arena, gpu_backend,
    gpu_chunks, gpu_memory, gpu_scene, grid, item_kinds_gpu, item_outline_gpu, matcap,
    matcap_render, material_gpu, outline, particle_gpu, session_draw, session_handles, splat_cache,
    splat_gpu, storm_gpu, subd_gpu, volume_cache, volume_gpu,
};
#[cfg(test)]
#[allow(unused_imports)]
use graphics::{
    drag_patch_tests, draw_depth_tests, drawing_equivalence_tests, gl_count_tests,
    grid_depth_tests, heavy_mesh_frames_tests, list_release_tests, material_gpu_tests,
    session_draw_tests, session_handles_tests, splat_draw_tests, subd_gpu_tests, volume_draw_tests,
};
mod render;
#[cfg(all(test, feature = "cycles", feature = "usd"))]
#[allow(unused_imports)]
use render::usd_render_tests;
#[allow(unused_imports)]
use render::{
    backdrop_ui, background_ui, bake_dialogs, camera_light_handles, camera_light_ui,
    camera_motion_ui, camera_props_ui, environment_preset_ui, environment_ui, exr_multilayer,
    light_tier2_ui, light_tier3_ui, lpe_rows, pass_group_tree_ui, post_effects_ui, preview,
    preview_ui, render_finish, render_item_ui, render_motion, render_passes_ui, render_ui,
    storm_view,
};
#[cfg(test)]
#[allow(unused_imports)]
use render::{
    background_ui_tests, camera_props_tests, environment_image_tests, environment_preset_tests,
    environment_ui_tests, light_properties_tests, light_view_tests, pass_group_tree_ui_tests,
    perspective_camera_key_tests, picture_capture_tests, post_effects_ui_tests,
    render_item_ui_tests, render_kit_tests, render_outputs_save_tests, render_passes_ui_tests,
    storm_view_tests, viewport_transparency_capture_tests,
};
mod polygons;
#[allow(unused_imports)]
use polygons::{
    bevel_panel, detriangulate_dialog, edit_panel, flip_it_dialog, mesh_cleanup_dialog,
    polygon_align, polygon_part_dialog, polygon_unify_dialog, reduction_panel, relax_mesh_dialog,
    smooth_shift_panel, spike_panel, subdivide_ui, taz_kits_dialog,
};
#[cfg(test)]
#[allow(unused_imports)]
use polygons::{
    drop_lag_tests, extrude_numeric_panel_live_tests, extrude_spike_chain_tests,
    flatten_ngons_ui_tests, flip_basic_tests, inset_shift_tests, polygon_align_tests,
    polygon_collapse_tests, polygon_part_dialog_tests, polygon_quadruple_tests,
    polygon_reduction_tests, polygon_remove_tests, polygon_spin_tests, polygon_split_tests,
    polygon_triple_tests, polygon_unify_tests, small_commands_tab_tests, smooth_shift_escape_tests,
    smooth_shift_picking_freshness_tests, subdivide_tab_tests, subdivision_tests,
    thicken_shell_live_tests, twist_bevel_tests,
};
mod rigging;
#[allow(unused_imports)]
use rigging::{
    bind_dialog_ui, character_rig_ui, influence_dialog_ui, muscle_live_ui, pose_tool_ui,
    rig_user_channels_ui, schematic_ui, skeleton_tool_ui,
};
#[cfg(test)]
#[allow(unused_imports)]
use rigging::{rig_tab_tests, rig_ui_tests, skeleton_tool_tests};
mod slicing;
#[cfg(test)]
#[allow(unused_imports)]
use slicing::{add_loop_slide_options_tests, path_slice_tools_tests, slice_tools_tests};
#[allow(unused_imports)]
use slicing::{boolean_dialog, cut_dialogs, drill_dialog, path_slice_panel, path_tool_panel};
mod edges;
#[allow(unused_imports)]
use edges::{bridge_panel, edge_panel, vertex_panel};
#[cfg(test)]
#[allow(unused_imports)]
use edges::{edge_loop_delete_tests, edge_tab_tests, vertex_panel_tests};
mod window_layout;
#[allow(unused_imports)]
use window_layout::{
    button_variants, dialog_place, floating, floating_level, form, form_app, form_editor,
    form_icons, layout, layout_keys, layouts_edit, option_row, palettes, panel_close, panel_dot,
    panel_maximize, panel_popover, panel_presets, panel_registry, panels, part_center_menu,
    side_tabs, tool_form, tool_split, tool_tab_cycle, toolbar_collapsed, toolbar_mode, toolbox,
    toolbox_form, view_tab_presets, views, window_pie, window_state, workbench, workspace,
};
#[cfg(test)]
#[allow(unused_imports)]
use window_layout::{
    button_variants_tests, form_editor_pie_tests, form_editor_tests, form_icons_tests,
    layout_keys_tests, layout_tests, layouts_edit_tests, layouts_tests, palettes_tests,
    pane_border_press_tests, panel_dot_tests, panel_maximize_tests, panel_popover_tests,
    panel_presets_tests, reset_layout_dock_tests, tool_tab_cycle_tests, toolbar_buttons_tests,
    toolbar_collapsed_tests, toolbar_mode_tests, toolbox_form_tests, toolbox_sets_tests,
    tooltip_names_tests, window_pie_tests, workbench_tests,
};
mod tools;
#[allow(unused_imports)]
use tools::{
    click_finish, drag_readout, drop_action_ui, empty_expand, field_handoff, help_mode, link_mode,
    live_fields, mini_properties, numeric_draft, poly_haul_drag, tag_mode_ui, tool_exit_hint,
    tool_framing, tool_info, tool_memory_sync, weld_drag,
};
#[cfg(test)]
#[allow(unused_imports)]
use tools::{
    click_finish_tests, click_start_tests, component_transform_tests, ctrl_constrain_tests,
    drag_anywhere_tests, drag_undo_guard_tests, drop_action_tests, empty_expand_tests,
    haul_meshop_tests, haul_session_tests, haul_tests, help_mode_tests, link_button_tests,
    mini_properties_tests, perf_big_scenes_tests, perf_drags_tests, perf_snapshot_tests,
    performance_tests, reset_tool_tests, tool_card_view_tests, tool_field_handoff_tests,
    tool_properties_header_tests, tool_speed_guard_tests,
};
mod settings;
#[allow(unused_imports)]
use settings::{
    color_theme, defaults_preferences, file_io_preferences, handle_preferences, input_map_editor,
    mesh_items_preferences, navigation_preferences, preferences, prefs_commands, prefs_file,
    render_preferences, selection_preferences, ui_preferences, undo_autosave, units_preferences,
    viewport_preferences,
};
#[cfg(test)]
#[allow(unused_imports)]
use settings::{
    history_limit_more_tests, history_limit_tests, preferences_tier1_tests,
    preferences_tier2_tests, prefs_checkbox_tests,
};
mod deformers;
#[allow(unused_imports)]
use deformers::{deform_panel, falloff_panel};
#[cfg(test)]
#[allow(unused_imports)]
use deformers::{
    deform_tab_tests, falloff_batch2_tests, falloff_batch3_tests, falloff_batch4_tests,
    falloff_batch5_tests, falloff_batch6_tests, falloff_noise_scale_tests, falloff_panel_tests,
    soft_move_falloff_tests, surface_tool_states_live_tests, tweak_tests, weights_distortion_tests,
};
mod materials;
#[allow(unused_imports)]
use materials::{
    display_shading, editor_color_ui, gradient_ui, material_layout, polygon_material_dialog,
    shading_panel,
};
#[cfg(test)]
#[allow(unused_imports)]
use materials::{material_editing_tests, polygon_material_tests, shading_panel_tests};
mod input_devices;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[allow(unused_imports)]
use input_devices::tablet;
#[allow(unused_imports)]
use input_devices::{drop_keys, input, key_toggles, menu_chord_text, native, space_mouse};
#[cfg(test)]
#[allow(unused_imports)]
use input_devices::{
    drop_keys_tests, input_focus_tests, key_toggles_tests, look_around_tests, mouse_rule_tests,
    nav_lock_hide_tests, shifted_key_tests,
};
mod duplication;
#[cfg(test)]
#[allow(unused_imports)]
use duplication::duplicate_tools_tests;
#[allow(unused_imports)]
use duplication::{duplicate_panel, duplicate_transform_panel};
mod kits;
#[allow(unused_imports)]
use kits::kit_manager;
#[cfg(test)]
#[allow(unused_imports)]
use kits::kit_manager_tests;
#[allow(unused_imports)]
use kits::kit_ui;
#[allow(unused_imports)]
use kits::kit_view;
#[allow(unused_imports)]
use kits::{kit_command_run, kit_commands};
#[cfg(test)]
#[allow(unused_imports)]
use kits::{kit_command_run_tests, kit_commands_tests, kit_reference_tests};
mod selections;
#[allow(unused_imports)]
use selections::{lasso, select_panel, select_tools_ui, selection_set_dialog};
#[cfg(test)]
#[allow(unused_imports)]
use selections::{
    lasso_ui_tests, multi_active_tests, select_tab_tests, selection_ui_tests, taz_kits_ui_tests,
};
mod layouts;
mod sculpting;
#[allow(unused_imports)]
use sculpting::{multires_ui, remesh_dialog, sculpt_ui};
#[cfg(test)]
#[allow(unused_imports)]
use sculpting::{multires_ui_tests, sculpt_ui_tests};
mod uv;
#[allow(unused_imports)]
use uv::{
    planar_texture_ui, uv_checker, uv_dialogs, uv_edit_ui, uv_editor, uv_ops_ui, uv_tool_forms,
};
#[cfg(test)]
#[allow(unused_imports)]
use uv::{uv_dialogs_tests, uv_editing_tests};
mod topology_tools;
#[allow(unused_imports)]
use topology_tools::{topology_mode, topology_pen_ui, topology_tab, topology_tools_ui};
#[cfg(test)]
#[allow(unused_imports)]
use topology_tools::{topology_mode_tests, topology_pen_ui_tests, topology_tools_ui_tests};
mod theme;
mod uv_view;
use camera::{Camera, View};
use eframe::egui::{self, *};
// Every drop-down is ours (press-drag pick, controls/dropdown.rs); this
// shadows the toolkit's `ComboBox` for `use crate::*` code.
use controls::dropdown::ComboBox;
use glam::DVec3;
use operandi_core::Scene;
use operandi_core::*;
use std::{collections::BTreeMap, path::PathBuf};

/// Bevel: does a handle drag after a released one stack a new bevel (true,
/// the old bevel-drag G2) or keep adjusting the same one (false: Jason's
/// hands-on check, 2026-11-09)? Panel edits always adjust the current bevel;
/// Shift+click or Shift+drag starts a new one either way.
pub(crate) const BEVEL_REDRAG_STACKS: bool = false;

#[derive(Clone, Copy, Debug)]
enum FileAction {
    New,
    Open,
    /// Open restricted to interchange formats (OBJ, STL, glTF, GEO).
    Import,
    SaveAs,
    /// Not a document change: never queued behind the unsaved-work prompt.
    Export(operandi_core::interchange::ExportFormat),
    /// Quit the app (every open scene).
    Close,
    /// Close the scene being edited (File > Close Scene, Cmd+W).
    CloseScene,
}
struct FileDialog {
    action: FileAction,
    path: String,
    overwrite: bool,
}
/// Each mesh's edge list for edge picking, by item.
type EdgeCache = std::collections::HashMap<
    u64,
    (
        operandi_core::Shared<operandi_core::Mesh>,
        std::sync::Arc<Vec<(u32, u32)>>,
    ),
>;
/// Small things kept until quit: Mini Properties' size, the last
/// component mode (for Toggle Item Mode) and the one-time notes while
/// they show (space_mode_keys.rs, trackball_offer.rs).
#[derive(Default)]
struct UntilQuit {
    /// The size Mini Properties' corner was dragged to (UIC-66); it opens
    /// that size next time.
    mini_properties_size: Option<Vec2>,
    /// CC-41: where the Channel Haul panel was when it last closed; it
    /// opens there next time (channel_haul_panel.rs).
    haul_panel: Option<mini_properties::MiniProperties>,
    /// The last Vertex, Edge or Polygon mode (space_mode_keys.rs).
    last_component_mode: Option<operandi_core::Mode>,
    /// When the "Try Trackball Rotation?" note started to show
    /// (trackball_offer.rs).
    trackball_offer: Option<f64>,
    /// The "Space for selection modes?" note: asked for, and when it
    /// started to show (space_mode_keys.rs).
    space_offer: Option<Option<f64>>,
}

#[derive(Default)]
struct PanelPopovers {
    /// The Panels pie's panel popover (panel_popover.rs).
    active: Option<panel_popover::PanelPopover>,
    /// Pinned popovers placed beside the active one.
    pinned: Vec<panel_popover::PanelPopover>,
    /// Mesh Constraint's popover (background_ui.rs).
    mesh_constraint: Option<Pos2>,
    mesh_constraint_pinned: bool,
    mesh_constraint_entered: bool,
}

// Declare session defaults with their fields so adding app state does not
// require maintaining a second field list in the launch code.
macro_rules! operandi_state {
    (
        ($($parameter:ident: $parameter_type:ty),* $(,)?);
        $(
            $(#[doc = $doc:literal])*
            $(#[cfg($condition:meta)])?
            $field:ident: $field_type:ty $(= $initial:expr)?,
        )*
    ) => {
        struct OperandiState {
            $(
                $(#[doc = $doc])*
                $(#[cfg($condition)])?
                $field: $field_type,
            )*
        }

        impl OperandiState {
            fn initial_state($($parameter: $parameter_type),*) -> Self {
                Self {
                    $(
                        $(#[cfg($condition)])?
                        $field: operandi_state!(@initial $($initial)?),
                    )*
                }
            }
        }
    };
    (@initial $value:expr) => { $value };
    (@initial) => { Default::default() };
}

operandi_state! {
    (
        environment: app_environment::AppEnvironment,
        commands: std::rc::Rc<command_handlers::Commands>,
        online: online_library::OnlineLibrary,
    );
    /// Every command and its handler (command_handlers.rs).
    commands: std::rc::Rc<command_handlers::Commands> = commands,
    /// The kit commands registered in `commands` (kit_command_run.rs).
    kits: kit_command_run::KitsLoaded,
    /// The install dialog and the Kit Manager (kit_manager.rs).
    kit_manager: kit_manager::KitManager,
    /// The Kits menu's entries and kit panels (kit_ui.rs).
    kit_ui: kit_ui::KitUi,
    surface_cache: picking::SurfaceCache,
    /// MU-71: the muscles' live wobble in the 3D view (muscle_live_ui.rs).
    muscle_live: muscle_live_ui::MuscleLive,
    /// Decoded Backdrop pictures, by file path (backdrop_ui.rs).
    backdrop_images: backdrop_ui::Images,
    /// Environment pictures decoded for the view's sky and lighting.
    sky_cache: environment_gpu::SkyCache,
    /// Hydra H4: the views in the Storm shading mode and their live
    /// sessions (storm_view.rs), by view key.
    storm_views: storm_view::LiveViews,
    /// A camera/light Properties number being dragged or typed: item, field
    /// key and shown value (camera_light_ui.rs).
    locator_draft: Option<(u64, &'static str, f64)>,
    /// Saved Film Back presets and a "(new preset)" name being typed
    /// (camera_props_ui.rs).
    film_backs: camera_props_ui::FilmBackPresets,
    /// Saved values behind numeric fields' preset arrows (UIC-55).
    value_presets: value_presets::ValuePresets,
    film_back_naming: Option<String>,
    subdivision_cache: subdivision_view::SubdivisionCache,
    /// VDB Volumes' voxels, read in the background (volume_cache.rs).
    volumes: volume_cache::VolumeCache,
    /// Gaussian Splats clouds, read in the background (splat_cache.rs).
    splat_clouds: splat_cache::SplatCache,
    /// Item geometry kept on the graphics card (CPU side).
    resident_cache: gpu_scene::Resident,
    /// Each mesh's edge list for edge picking, by item.
    edge_cache: std::cell::RefCell<EdgeCache>,
    /// Tweak's hover pick, reused while the pointer, view and mesh stay put.
    tweak_hover_cache: std::cell::RefCell<Option<viewport::tweak_view::HoverCache>>,
    /// Loop Slice's current loop on the model, kept while its options
    /// stay the same (PF-06, slice_view.rs).
    loop_slice_highlight: std::cell::RefCell<Option<slice_view::CurrentLoop>>,
    /// Live tool handle frames, computed once per drag (see `BaseMemo`).
    edge_slide_frame_memo: viewport::SymmetryMemo<Option<(DVec3, DVec3, f64)>>,
    vertex_frame_memo: viewport::VertexFrameMemo,
    edge_frame_memo: viewport::SymmetryMemo<Option<(DVec3, DVec3, DVec3)>>,
    /// The Bevels' gizmo direction: the selection's average normal, once
    /// per drag (`operandi_core::selection_normal`).
    selection_normal_memo: viewport::BaseMemo<(
        (operandi_core::Symmetry, operandi_core::NormalOf),
        Option<DVec3>,
    )>,
    /// Twist Bevel's first tube frame, Group off and on (twist_bevel_handles.rs).
    twist_bevel_frame_memo: viewport::BaseMemo<[Option<operandi_core::TubeFrame>; 2]>,
    /// A twist or Bend Direction ring drag's turn so far, in degrees, so
    /// it carries on past half a circle.
    twist_bevel_turn: Option<f64>,
    /// The base mesh's spanning points for `whole_mesh_drag`, once per drag.
    whole_mesh_basis_memo: viewport::BaseMemo<Option<[usize; 3]>>,
    /// Take the resident path without a GPU (benchmarks and tests).
    force_resident: bool,
    environment: app_environment::AppEnvironment = environment,
    bevel_ui: bevel_panel::BevelUi,
    profile_browser: profile_browser::ProfileBrowser,
    profile_library: profile_library::ProfileLibrary,
    import_job: Option<import::ImportJob>,
    import_ready: Option<import::PreparedImport>,
    import_message: Option<String>,
    queued_open: Option<PathBuf>,
    /// Files Finder, the Dock or the command line asked us to open
    /// (open_documents.rs), opened one at a time.
    document_opens: open_documents::Queue,
    editor: Editor,
    /// CS-01 (click-to-start): honour the tools' Auto-Activate flags, so a
    /// tool flagged off arms and waits for a click in a view. On in the
    /// real app; off in the test app, so older tests see tools start at
    /// once (click_start_tests.rs turns it on).
    click_to_start: bool,
    /// Window > MCP Bridge (mcp.rs).
    mcp: mcp::McpState,
    /// File > Render Viewport (Cycles) (render_ui.rs).
    render: render_ui::RenderState,
    /// The Preview window (F8; preview_ui.rs).
    preview: preview_ui::PreviewState,
    /// The Image Preview window: a texture on its own (image_preview.rs).
    image_preview: image_preview::ImagePreview,
    camera: Camera,
    /// The pointer's last position, for keys that act at it (NAV-12).
    nav_pointer: Option<eframe::egui::Pos2>,
    /// A turning view (view_nav.rs).
    view_motion: Option<view_nav::Motion>,
    /// LCK-25 Show Locked Mesh Items: locked geometry in its own colour.
    show_locked: bool = true,
    /// View ▸ Show Falloffs: tint points by falloff weight (FO-06).
    show_falloffs: bool = true,
    /// FO-05: the next press off the handles draws the geometric falloff
    /// (armed when one is chosen, or by its Draw button).
    falloff_draw_armed: bool,
    /// FO-52: the in-progress Lasso falloff outline, in view pixels.
    lasso_outline: Vec<glam::DVec2>,
    /// FO-54: the last browsed Image falloff picture, used for the picker folder.
    falloff_image: Option<(String, std::sync::Arc<operandi_core::GrayImage>)>,
    /// FO-53: clicks in the view add Path falloff points.
    falloff_path_editing: bool,
    /// The Path points at the press of a point drag.
    path_drag_base: Option<Vec<glam::DVec3>>,
    saved: Scene,
    path: Option<PathBuf>,
    status: String = "Ready · New Mesh to begin".into(),
    /// "Operandi crashed last time. Report it?" (bug_report.rs).
    crash_prompt: bug_report::CrashPrompt,
    /// Help > Check for Updates and the launch check (update_check.rs).
    update_check: update_check::UpdateCheck,
    /// Online libraries in the preset browser (online_library.rs).
    online: online_library::OnlineLibrary = online,
    bridge_ui: bridge_panel::BridgeUi,
    fields: BTreeMap<String, String>,
    confirmed_fields: BTreeMap<String, String>,
    field_errors: BTreeMap<String, String>,
    field_focus: Option<Id>,
    /// The focused Tool Properties field takes words, not a number, so
    /// letters typed into it are text, not shortcuts (drop_keys.rs).
    field_focus_words: bool,
    /// The Tool Properties field being drag-scrubbed, if any (scrub.rs).
    scrub: Option<scrub::Scrub>,
    /// What each Tool Properties number field holds, from its form row's
    /// unit, recorded as the row is drawn: the scrub step follows it, so a
    /// whole-number row scrubs in whole steps whatever its key is called
    /// (field sweep, 2026-12-14).
    field_kinds: std::collections::BTreeMap<String, scrub::Kind>,
    /// UIC-56: each linked field group's link mode, by group ("translation",
    /// "rotation", "scale"); per session.
    link_modes: std::collections::BTreeMap<String, link_mode::LinkMode>,
    /// The axis of the X/Y/Z group field `number` is drawing, if it is one
    /// (set around the call by Tool Properties, MN-06b).
    drawing_link: Option<usize>,
    /// The field `number` is drawing holds whole numbers only (a
    /// `tool_form::count` field), so it scrubs in whole steps whatever its
    /// key is called (set around the call by Tool Properties, PF-02).
    drawing_whole: bool,
    /// FreeHaul stage 2 (UIC-326): the hauls set on the fields' haul icons,
    /// per tool, over the factory table; for this session.
    haul_overrides: operandi_core::haul::overrides::Overrides,
    /// FreeHaul stage 4 (OH-20): the hauls saved as each tool's default,
    /// loaded at start (`hauling.json`).
    haul_saved: operandi_core::haul::saved::Saved,
    /// The tool whose number fields Tool Properties is drawing with haul
    /// icons (set around the draw by `tool_panel`, UIC-326).
    drawing_haul: Option<crate::haul_view::Owner>,
    /// The primary button is down in the viewport: everything from press
    /// to release is one tweak of the active tool (mid-tool undo).
    pointer_held: bool,
    /// MN-02: a tool key held down, and whether it has been used yet.
    key_hold: Option<key_toggles::KeyHold>,
    /// Status when this frame began, and whether `run` dispatched an action in
    /// this frame. Together they identify feedback an action (for example a
    /// Commands-row refusal) produced earlier in the same frame, so a numeric
    /// field's same-frame blur confirmation does not erase it.
    frame_status: String,
    frame_action: bool,
    editor_owned_input: bool,
    menu_owned_input: bool,
    /// The in-window menu bar is drawing or running an entry: its own
    /// popup is open, which mustn't grey its entries (app_menu.rs).
    in_window_bar: bool,
    modal_owned_input: bool,
    layout_owned_input: bool,
    /// A dock split's resize line was hovered or dragged last frame (#83):
    /// a press there resizes, it never reaches a view's tool.
    resize_line_hot: bool,
    /// The same, gathered while this frame's dock trees draw.
    resize_line_hot_now: bool,
    navigation: Option<input::Navigation>,
    /// Free Cursor: the current drag's put-backs.
    cursor_wrap: cursor_wrap::Wrap,
    i2_gesture_ticket: Option<operandi_core::ExtrudeStageTicket>,
    rename_item: Option<u64>,
    mesh_cleanup: Option<mesh_cleanup_dialog::CleanupDialog>,
    mesh_cleanup_notice: Option<String>,
    cleanup_options: mesh_cleanup_dialog::CleanupOptions,
    set_part: Option<polygon_part_dialog::SetPartDialog>,
    /// The last name Set Part applied this run (original-compatible A6).
    last_set_part: Option<String>,
    selection_set: Option<selection_set_dialog::SelectionSetDialog>,
    set_position: Option<set_position_dialog::PositionDialog>,
    scale_offset: Option<scale_offset_dialog::ScaleOffsetDialog>,
    /// Solid Sketch's pick-up question (solid_sketch_ui.rs).
    solid_sketch_ask: Option<solid_sketch_ui::SketchAsk>,
    /// Element or Screen action center waiting for its viewport click.
    /// A Snaps and Precision preset waits for the click that sets its
    /// centre (`snaps_panel.rs`).
    preset_center_click: bool,
    /// A Bevel handle drag was released (used when `bevel_redrag_stacks`).
    bevel_dragged: bool,
    /// Does a handle drag after a released one start a new bevel?
    /// `BEVEL_REDRAG_STACKS`; a field so tests can try both.
    bevel_redrag_stacks: bool = BEVEL_REDRAG_STACKS,
    set_material: Option<polygon_material_dialog::SetMaterialDialog>,
    align_notice: Option<polygon_align::AlignNotice>,
    /// A failed Save or Open, shown as a dialog (title, reason) until OK:
    /// the status line alone was easy to miss.
    file_error: Option<Box<(String, String)>>,
    unify: Option<polygon_unify_dialog::UnifyDialog>,
    /// The USD import options dialog (docs/BEHAVIOR-USD-IMPORT.md).
    usd_import: Option<usd_import_dialog::UsdImportDialog>,
    /// The OBJ import options dialog (files/obj_import_dialog.rs).
    obj_import: Option<files::obj_import_dialog::ObjImportDialog>,
    flip_it: Option<flip_it_dialog::FlipItDialog>,
    /// Help > Report Bug or Idea…'s capture and dialog (report_bug_dialog.rs).
    report_bug: report_bug_dialog::ReportBug,
    /// The last file shown in Finder by Report Bug (tests read it).
    revealed_path: Option<PathBuf>,
    /// Edit tab Subdivide/UnSubdivide/Freeze dialogs and saved settings.
    subdivide_ui: subdivide_ui::SubdivideUi,
    unify_count: Option<usize>,
    scene_fraction: f32 = 0.5,
    layout_capture: Option<layout::Capture>,
    /// The last press on a side bar's resize line and when: a second one
    /// soon after is a double-click, which collapses that bar.
    last_edge_press: Option<(layout::Divider, f64, Pos2)>,
    scene_divider_rect: Rect = Rect::NOTHING,
    scene_focus_tab: Option<panel_registry::PanelKind>,
    visible_scene_lists: BTreeMap<panel_registry::PanelKind, Rect>,
    scene_available_height: f32 = 1.,
    upper_frame: panel_registry::PanelGroup = Self::upper_sidebar_tabs(),
    /// Shading tab state: selected rows, expanded rows, drags (not saved).
    shading: shading_panel::ShadingPanel,
    /// The Properties panel's chosen category tab, and its tab rects (tests).
    properties_tab: String,
    properties_tab_rects: Vec<Rect>,
    lower_frame: panel_registry::PanelGroup = Self::lower_sidebar_tabs(),
    scene_rect: Rect = Rect::NOTHING,
    scene_rows: BTreeMap<u64, Rect>,
    /// The Items list's rows as last drawn, for drops from the 3D view (#55).
    items_drawn_rows: Vec<tree_list::TreeRow<items_tree::ItemKey>>,
    collapsed_items: std::collections::BTreeSet<u64>,
    /// Skins opened to their joint influences in the Items list (SK-36):
    /// (mesh, op).
    open_skins: std::collections::BTreeSet<(u64, u64)>,
    /// The rig row (piece, skin or influence) last clicked in the Items
    /// list.
    rig_row: Option<items_tree::ItemKey>,
    /// The Items list's scene root row: collapsed, and where it was drawn.
    scene_collapsed: bool,
    /// While a rename of a never-saved scene opens Save As: the name it
    /// suggests (`rename_scene`).
    scene_save_name: Option<String>,
    scene_root_rect: Option<Rect>,
    /// Work Plane Settings is a floating palette (UIC-183), so the 3D view
    /// and its shortcuts stay available while it is open.
    show_plane: bool,
    show_diagnostics: bool,
    /// Help > About Operandi (about.rs).
    show_about: bool,
    /// Text a command wants on the clipboard; the next frame copies it
    /// (commands run without a `Context`, help_menu.rs).
    copy_next: Option<String>,
    /// The last link handed to the browser (help_menu.rs); tests read it.
    opened_url: Option<String>,
    /// F1 / Help > What's This? (help_mode.rs).
    help_mode: help_mode::HelpMode,
    /// Window > Frame Time readout in the viewport.
    show_frame_time: bool,
    /// The Alt+Shift+wheel field of view readout: which view, and until
    /// when (egui time) it shows (view_fov.rs).
    fov_readout: Option<(u32, f64)>,
    /// The transform drag's per-axis label (drag_readout.rs).
    drag_readout: Option<drag_readout::DragReadout>,
    /// The main window title last sent to the OS (`sync_window_title`).
    window_title: String,
    frame_stats: frame_stats::FrameStats,
    /// The main window's place, saved on exit (window_state.rs).
    main_window: window_state::Tracker,
    orbit_bench: Option<frame_stats::OrbitBench>,
    drag_bench: Option<frame_stats::DragBench>,
    surface_mini_properties: bool,
    /// CV-03: the Space Mini Properties pop-over, when open.
    mini_properties: Option<mini_properties::MiniProperties>,
    /// Where the next Mini Properties opens (the pointer at the Space tap).
    mini_properties_anchor: Option<Pos2>,
    /// CC-42: each channel's value when the Channel Haul panel first
    /// listed it, so an edited one shows its yellow dot and can be put
    /// back (channel_haul_panel.rs).
    haul_panel_starts: BTreeMap<operandi_core::animation::ChannelKey, f64>,
    /// N03: where the in-window pop-overs (Mini Properties, Smooth Shift's
    /// mini window) were last drawn. Presses there belong to them, not to
    /// the viewport under them.
    overlay_rects: Vec<Rect>,
    item_fields: BTreeMap<String, String>,
    item_field_owner: Option<(u64, operandi_core::scene::Transform)>,
    prompt_focused: bool,
    tool_properties_open: bool = true,
    /// Tool Properties' share of the left panel body (`tool_split`).
    tool_split: f32 = tool_split::DEFAULT_FRACTION,
    /// The tool the take-over last applied for (`tool_split::activated`).
    tool_split_seen: Option<&'static str>,
    /// The left panel body height last drawn, for divider drags.
    tool_split_total: f32 = 1.,
    /// The shortest the tool drawer may be: what its tab strip needs.
    tool_list_min: f32 = tool_split::LIST_MIN_HEIGHT,
    /// The three-mode tool bar's hover strip (toolbar_mode.rs).
    toolbar: toolbar_mode::ToolbarState,
    /// The tool list / Tool Properties divider's grab rect and layer.
    tool_divider_rect: Rect = Rect::NOTHING,
    tool_divider_layer: Option<egui::LayerId>,
    category: toolbox::Category,
    /// The Create panel utility in use (Paste Tool, Ruler, Align…), if any.
    utility: Option<create_utility::Utility>,
    /// Sculpt brushes: the active one, every brush's settings and the
    /// stroke in progress (sculpt_ui.rs). Boxed: the app state is large.
    sculpt: Box<sculpt_ui::SculptState>,
    /// The Create > Draw curve tool in use, if any.
    draw: Option<draw_tools::DrawTool>,
    /// DPM-11: each draw tool's last Mode (Add/Edit/Delete/Insert), and
    /// the Tube's current point (SPEC-DRAW-POINT-MODE).
    point_modes: draw_tools::PointModes,
    /// Create panel groups folded shut, by title. They all start open.
    create_folded: std::collections::BTreeSet<String>,
    /// The Duplicate tools' source bounds for their handles, remembered
    /// per base mesh (duplicate_view.rs).
    duplicate_cache: std::cell::Cell<Option<duplicate_view::DupBounds>>,
    /// The open Detriangulate dialog (DT-10).
    detriangulate: Option<detriangulate_dialog::DetriangulateDialog>,
    curves_color: Option<curve_tab::CurvesColorDialog>,
    cut_dialog: Option<cut_dialogs::CutDialog>,
    curve_dialog: Option<curve_hands_on::CurveDialog>,
    /// Set Curves Color (CC-30): curves draw in this colour; a session
    /// display setting, never saved in the scene (curve_tab.rs).
    curve_color: Option<[u8; 3]>,
    /// The open Relax Mesh dialog (DP-22).
    relax_mesh: Option<relax_mesh_dialog::RelaxMeshDialog>,
    /// The UV view's Split and Sew brush while it is on (UVT-63).
    uv_brush: Option<uv_ops_ui::UvBrush>,
    /// The open Select tab tool dialog (SL-xx).
    select_dialog: Option<select_tools_ui::SelectDialog>,
    /// Heat Weight / Auto Part by Distance (Taz' kits).
    kit_dialog: Option<taz_kits_dialog::KitDialog>,
    /// Retopo Sketch's stroke so far (world points on the background).
    retopo_stroke: Vec<DVec3>,
    /// Mesh Paint's click or stroke in progress (mesh_paint_ui.rs).
    mesh_paint: mesh_paint_ui::Gesture,
    /// Mesh Paint's settings from its last use this session (#46): the
    /// next start picks them up.
    mesh_paint_memory: Option<operandi_core::mesh_paint::MeshPaintSettings>,
    /// Topology Pen's drag, weld and pre-highlight state.
    pen: topology_pen_ui::PenUi,
    /// Save Environment Preset…'s options dialog (environment_preset_ui.rs).
    env_preset_dialog: Option<environment_preset_ui::EnvPresetDialog>,
    /// The "turn on Global Illumination" hint was shown this session (EP).
    gi_hint_shown: bool,
    /// An environment preset dropped on a 3D view: the Replace / Add menu
    /// at that point (EP §Apply).
    env_drop_menu: Option<(std::path::PathBuf, Pos2)>,
    /// The open Remesh / Automatic Retopology dialog, the remesh running
    /// on its worker, and whether Remesh... last ran Voxel (remesh_dialog.rs).
    remesh: Option<remesh_dialog::RemeshDialog>,
    remesh_job: Option<remesh_dialog::RemeshJob>,
    remesh_last_voxel: bool = true,
    /// A kit importer's options dialog, and its import running on a worker
    /// (kit_import_ui.rs).
    kit_import_ask: Option<kit_import_ui::KitImportAsk>,
    kit_import_job: Option<kit_import_ui::KitImportJob>,
    lwo_bake_job: Option<files::lw_files::BakeJob>,
    /// The Import Structure panel: a file's parts to pick before a kit
    /// imports it (kit_structure_ui.rs).
    import_structure: Box<kit_structure_ui::ImportStructure>,
    /// UV Unwrap... or Pack UVs... while open (uv_dialogs.rs).
    uv_dialog: Option<uv_dialogs::UvDialog>,
    /// Atlas Unwrap..., Bake Curvature/Thickness... or Pad Texture to
    /// UVs... while open (bake_dialogs.rs).
    bake_dialog: Option<bake_dialogs::BakeDialog>,
    /// A bake or pad line waiting for its file panel's answer.
    bake_pending: Option<String>,
    /// 3D painting's dialogs, Images window and preferences (painting.rs).
    painting: painting::Painting,
    /// Views showing UV space instead of 3D (uv_view.rs), by view id.
    uv_views: BTreeMap<u32, uv_view::UvView>,
    /// UV views whose "3D" button was pressed this frame.
    uv_views_to_close: Vec<u32>,
    /// The open Boolean dialog (BOOL-23) and its refusal notice (BOOL-19).
    boolean: Option<boolean_dialog::BooleanDialog>,
    boolean_notice: Option<boolean_dialog::BooleanNotice>,
    /// The open Solid Drill or Axis Drill dialog (DRILL-08).
    drill: Option<drill_dialog::DrillDialog>,
    /// Armed Edge panel click tool (Add Loop / Add Point), if any.
    edge_click: Option<edge_panel::EdgeClick>,
    /// The Add Loop placement that subsequent presses can still slide.
    active_add_loop: Option<edge_panel::ActiveAddLoop>,
    /// Percent shown beside the pointer while an Add Loop slides.
    edge_insert_label: Option<(Pos2, String)>,
    /// Add Loop and Add Point tool properties (tool audit Tier 1).
    add_loop_settings: edge_panel::InsertSettings,
    add_point_settings: edge_panel::InsertSettings,
    /// Item list row being dragged for parenting.
    /// The Items list's view state (tree_list.rs, items_tree.rs).
    items_tree: Box<tree_list::TreeState<items_tree::ItemKey>>,
    /// The Items popover's own list state (panel_popover.rs).
    items_tree_copy: Box<tree_list::TreeState<items_tree::ItemKey>>,
    /// The panel Shift+A frames the selection in: the one under the
    /// pointer at the last key press (#1285).
    frame_panel: crate::input_devices::frame_panel::FramePanel,
    /// An Alt+click "show only this one" on an Items eye, and what it hid.
    item_solo: Option<(u64, Vec<u64>)>,
    /// The Groups list's view state.
    groups_tree: Box<tree_list::TreeState<groups_ui::GroupKey>>,
    /// The UV Maps panel's list state and its picked rows (uv_edit_ui.rs).
    uv_maps_tree: Box<tree_list::TreeState<usize>>,
    uv_maps_picked: Vec<usize>,
    /// Layouts: the layout bar, switching, the UV Editor window
    /// (layouts.rs, uv_editor.rs).
    layouts: layouts::Layouts,
    /// The Mesh Stack tab's list state and its drag gesture (mesh_stack_ui.rs).
    mesh_stack_tree: Box<tree_list::TreeState<mesh_stack_ui::OpKey>>,
    mesh_stack_gesture: Option<u64>,
    /// The undo step an effector settings drag folds into (effector_ui.rs).
    effector_gesture: Option<u64>,
    /// The Tool Chain falloff picked in the Mesh Stack list, with its op
    /// (mesh_stack_falloff_ui.rs): its handles show in the view.
    mesh_stack_falloff: Option<(operandi_core::mesh_stack_editor::OpRef, u64)>,
    /// The Mesh Stack list's input rows: which ops show their Selection and
    /// Falloffs the other way from the default, the Add Selection
    /// browser's op and the picked selection row (mesh_stack_selection_ui.rs).
    mesh_stack_toggled: mesh_stack_selection_ui::StackInputs,
    /// The open text editor window for an op's long text (#160;
    /// rich_text_editor_ui.rs).
    text_editor: Option<rich_text_editor_ui::TextEditorWindow>,
    /// The op the Add Tool Chain browser adds to.
    add_falloff_target: Option<operandi_core::mesh_stack_editor::OpRef>,
    /// The Add browsers (AB-01, AB-24): Add Operator, Add Selection and
    /// Add Item, each with its own remembered state and the button it
    /// opened from.
    add_browsers: std::collections::BTreeMap<&'static str, (add_browser::State, egui::Rect)>,
    /// Weld armed (WD-01), and the drag in progress (WD-02..05).
    vertex_weld: bool,
    weld_drag: Option<weld_drag::WeldDragState>,
    /// MV-C16 captured source item and polygons for Sync Index Order.
    sync_source: Option<(u64, [u32; 2])>,
    vertex_dialog: Option<vertex_panel::VertexDialog>,
    /// Construction plane of the current Pen draft (set by its first point).
    pen_plane: Option<(u8, DVec3)>,
    /// The last Symmetry notice shown for the open tool (symmetry_ui.rs).
    symmetry_notice: Option<String>,
    /// The open tool's selection inference line (SI-08), last shown.
    inference_notice: Option<String>,
    /// The Bend notice last shown (BN-45).
    bend_notice: Option<&'static str>,
    toolbox_rects: BTreeMap<String, Rect>,
    /// Toolbox and toolbar forms, shipped and the user's (layouts stage 3,
    /// form/command_form.rs).
    forms: form::command_form::FormStore = toolbox_form::shipped_store(None),
    /// Where each form command button was drawn last frame, by its command
    /// line (tests find buttons by line, toolbox_form.rs).
    form_rects: BTreeMap<String, Rect>,
    /// Workbench edit mode (layouts stage 4, workbench.rs).
    workbench: workbench::State,
    /// Live modifier state for buttons with Shift/Ctrl/Alt variants.
    button_variants: button_variants::State,
    name: String,
    command: String,
    arcade: commands::wormandi::Arcade,
    /// The Command History: records, logs and its panel (command_history.rs).
    /// Boxed: the app state is near the stack limit.
    history: Box<command_history::CommandHistory>,
    /// The Command History panel's list states (command_history_ui.rs).
    history_trees: Box<command_history_ui::HistoryTrees>,
    /// Why the line running now failed, when it did (the record's outcome).
    last_failure: Option<String>,
    file_dialog: Option<FileDialog>,
    /// Active project (docs/PROJECT_SYSTEM.md); None works exactly as before.
    project: Option<operandi_core::Project>,
    recent_projects: Vec<PathBuf>,
    /// File > Open Recent, newest first (recent_scenes.rs).
    recent_scenes: Vec<PathBuf>,
    project_dialog: Option<project_ui::ProjectDialog>,
    /// Status notes from copying added files into the project this frame
    /// (`project_files.rs`), put after the action's own status line.
    copy_notes: Vec<String>,
    /// Native file panels; None (tests) falls back to typed-path dialogs.
    chooser: Option<file_chooser::Chooser>,
    /// Native panels as sheets (the real app); tests use `chooser` instead.
    native_panels: bool,
    /// File…Help are in the system menu bar even though no AppKit menu is
    /// installed: the offscreen QA harness on macOS sets it so its captures
    /// match the real Mac window (see `menus_in_system_bar`).
    menus_in_system_bar: bool,
    /// A native panel that is open, waiting for the user.
    choosing: Option<file_chooser::Pending>,
    /// Tests: native-style panels held open (file_chooser.rs).
    #[cfg(test)]
    held_panel: Option<file_chooser::HeldAnswer>,
    pending: Option<FileAction>,
    allow_close: bool,
    ground_axes: bool = true,
    /// Orbit Selected's last pivot (orbit_selected.rs).
    orbit_pivot_memo: Option<Box<orbit_selected::PivotMemo>>,
    viewport_preferences: viewport_preferences::ViewportPreferences,
    input_preferences: preferences::InputPreferences,
    show_preferences: bool,
    /// The Preferences window's page and Colors-page state.
    preferences_ui: preferences::PreferencesUi,
    undo_autosave: undo_autosave::UndoAutosavePreferences,
    selection_preferences: selection_preferences::SelectionPreferences,
    handle_preferences: handle_preferences::HandlePreferences,
    /// Original-compatible A1: the active tool's handle zoom (see
    /// `Camera::handle_zoom`) as `handles` last found it; 1 with A1 off.
    /// Point squares drawn with those handles use it.
    handle_zoom: std::cell::Cell<f32> = std::cell::Cell::new(1.),
    /// #40: where the live tool's arrows start, in world space, as
    /// `handles` last placed them; axis drags track the pointer along it.
    handle_origin: std::cell::Cell<Option<DVec3>>,
    /// LP-SUN-13 places the user stored (sun-locations.json).
    sun_locations: light_tier3_ui::SunLocations,
    /// The top-bar Drop Action choice (drop_action_ui.rs).
    drop_action: drop_action_ui::DropActionPreferences,
    /// Items list header: Add Item, Select, Filter (item_list_ui.rs).
    item_list: item_list_ui::ItemListUi,
    /// A viewport press on an item that may become a drop.
    drop_drag: Option<drop_action_ui::DropDrag>,
    /// MeshBlend Pick Strips and the strip selection (#114).
    strip_pick: crate::items::meshblend_strip_pick::StripPick,
    snapping: snapping::SnappingPreferences,
    /// Mesh Constraint's saved settings (MC-06, background_ui.rs).
    mesh_constraint: background_ui::MeshConstraintPreferences,
    /// Vertex Normal Tools (vertex_normal_ui.rs, G9).
    vertex_normal_tools: vertex_normal_ui::VnState,
    /// The Statistics panel (statistics_ui.rs).
    statistics: Box<statistics_ui::StatsState>,
    /// The Channels panel (anim/channels_list_ui.rs).
    channels_list: Box<crate::anim::channels_list_ui::ChannelsList>,
    /// The Vertex Maps panel (vertex_maps_ui.rs, #147).
    vertex_maps: Box<vertex_maps_ui::VertexMapsPanel>,
    /// The Images panel (images_panel.rs, #1743).
    images_panel: materials::images_panel::ImagesPanel,
    /// The Render Passes panel and pass batch renders (render_passes_ui.rs).
    passes_ui: render_passes_ui::PassesUi,
    panel_popovers: PanelPopovers,
    /// Snapping Options window, open at this position (SN-04).
    snapping_options: Option<Pos2>,
    /// The Snapping popover is pinned (UIC-64), and the pointer has been
    /// over it since it opened (rolling off closes it only after that).
    snapping_pinned: bool,
    snapping_entered: bool,
    /// N06: Snapping Options was just opened by a click (see PopoverState).
    snapping_opening: bool,
    /// The Snapping popover's Mode dropdown (SN2-11; Global on open).
    snapping_mode: usize,
    /// The Preset row's (New Preset) / (Remove Preset) step under way, and
    /// a preset name being typed for it (SN2-12).
    snapping_preset_step: Option<snapping::PresetStep>,
    snapping_naming: String,
    /// The Absolute Scaling window's fields (session only, spec A3) and
    /// whether it is open.
    absolute: operandi_core::AbsoluteFields,
    absolute_open: bool,
    /// The read-only node graph window (NM-15).
    graph_window: node_material_ui::GraphWindow,
    /// What the Windows pie docked and split (window_pie.rs).
    window_pie: window_pie::WindowPie,
    /// The Snaps and Precision panel is open (snaps_panel.rs).
    snaps_open: bool,
    /// The preset browser (preset_browser.rs), boxed: Operandi is big.
    preset_browser: Box<preset_browser::PresetBrowser> = Self::start_preset_browser(),
    /// The running Snaps and Precision preset and the action context it
    /// replaced.
    snap_preset: Option<(SnapPreset, ActionContext)>,
    /// Planar Rotate Snap's rest direction and axis points.
    planar: viewport::precision_handles::PlanarState,
    /// The footprint the current radius drag sets (#42, radius_feedback.rs).
    radius_feedback: Option<radius_feedback::RadiusFeedback>,
    /// The snapping key held since it toggled (SN-02).
    snap_hold: Option<snapping::Hold>,
    /// Vertex targets for the current drag (SN-09).
    snap_session: snapping::Session,
    /// The shared point-snap caches every snap queries (`snap_service`).
    snap_service: snap_service::SnapService,
    /// The pre-highlighted target (SN-08) and whether the handle is on it.
    snap_marker: Option<(glam::DVec3, bool)>,
    /// The snap search's hiding surface without what moves, and what it
    /// was built from (`build_snap_session`).
    snap_occluder: Option<crate::snapping::SnapOccluder>,
    /// SN2-43b: where the dragged point would be without snapping, the
    /// reticle that hunts for targets.
    snap_reticle: Option<glam::DVec3>,
    units_preferences: units_preferences::UnitsPreferences,
    defaults_preferences: defaults_preferences::DefaultsPreferences,
    mesh_items_preferences: mesh_items_preferences::MeshItemsPreferences,
    /// Graphics memory watch and its stand-ins (gpu_memory.rs).
    gpu_memory: gpu_memory::MemoryWatch,
    ui_preferences: ui_preferences::UiPreferences,
    /// 3D mouse input and Preferences > Input > 3D Mouse (boxed: the
    /// app state is large).
    space_mouse: Box<space_mouse::SpaceMouse>,
    render_preferences: render_preferences::RenderPreferences,
    file_io_preferences: file_io_preferences::FileIoPreferences,
    /// Block System Sleep While Rendering.
    awake: render_preferences::Awake,
    autosave: undo_autosave::Autosave,
    axes: bool,
    plane_widget: bool = true,
    gpu: String = "GPU unavailable".into(),
    viewport_gpu: Option<gpu::ViewportGpu>,
    last_drawable: [u32; 2],
    /// Kept until quit: Mini Properties' size, the last component mode,
    /// the one-time notes (UntilQuit).
    until_quit: UntilQuit,
    /// UIC-189: floating windows are on top this frame (an Operandi window
    /// has the keyboard), and when one last had it (floating_level.rs).
    floating_on_top: bool,
    floating_focused_at: Option<f64>,
    viewport_rect: Rect = Rect::NOTHING,
    /// The views (views.rs): their layout, each view's camera and rect, the
    /// active one (whose camera is `camera`), and the one being drawn.
    views: operandi_layout::Layout = operandi_layout::Layout::single_viewport(),
    cameras: BTreeMap<u32, Camera>,
    /// The active view's display settings (view_display.rs), swapped like
    /// `camera`; the other views' are in `displays`. Show Verts (MV-C03),
    /// the grid and the shading style are per view.
    display: view_display::ViewDisplay,
    displays: BTreeMap<u32, view_display::ViewDisplay>,
    /// Saved viewport presets (kept with the preferences, not the scene).
    view_presets: view_display::Presets,
    preset_dialog: Option<view_display_ui::PresetDialog>,
    view_rects: BTreeMap<u32, Rect>,
    /// The view header's corner buttons (viewport_buttons.rs): Pan, Rotate,
    /// Zoom, Maximise and the Viewport Properties popover.
    corner: viewport_buttons::CornerState,
    /// MN-08: the docked panel shown alone in its group (`panel_maximize.rs`),
    /// and the panel a Maximise key was pressed over.
    panel_maximized: Option<operandi_layout::Pane>,
    panel_target: Option<operandi_layout::Pane>,
    /// Where the side panels drew last frame, outside the dock tree.
    side_panel_rects: std::collections::BTreeMap<operandi_layout::Pane, Rect>,
    /// Every panel's corner dot (panel_dot.rs) and View > Layout's locks.
    dots: panel_dot::DotState,
    active_view: u32,
    drawing_view: u32,
    /// True while a view other than the active one draws: no input.
    view_passive: bool,
    /// Palettes and the app's floating windows (layouts stage 6,
    /// palettes.rs).
    palettes: palettes::Palettes,
    /// The timeline strip (timeline.rs) and the animation jobs (anim_ui.rs).
    timeline: timeline::Timeline,
    /// The graph editor window (graph_editor.rs).
    graph: graph_editor::GraphEditor,
    /// The Channel Links window (channel_links_ui.rs, RG-50).
    links: channel_links_ui::ChannelLinks,
    /// The Schematic window (schematic_ui.rs, RG-70): the current
    /// Schematic panel's rig state (nodes/schematic_instances.rs).
    schematic: schematic_ui::SchematicView,
    /// Every Schematic panel; the current one's state is in `schematic`
    /// and `graph_window` (One Schematic step 5A).
    schematics: crate::nodes::schematic_instances::Instances<(
        schematic_ui::SchematicView,
        node_material_ui::GraphWindow,
    )>,
    /// The Skeleton tool (skeleton_tool_ui.rs, SK-10).
    skeleton: skeleton_tool_ui::SkeletonTool,
    /// The Pose tool (pose_tool_ui.rs, IK-50).
    pose: pose_tool_ui::PoseTool,
    /// The Script Console and the running script (python_ui.rs).
    python: python_ui::PythonConsole,
    /// Kits whose Python part is started (kit API 2).
    kit_pythons: kit_commands::KitPythons,
    anim_ui: anim_ui::AnimUi,
    /// The Form Editor (layouts stage 7, form_editor.rs).
    form_editor: form_editor::State,
    field_rects: BTreeMap<String, Rect>,
    text_editors: std::collections::HashSet<Id>,
    /// Each dialog's last OK'd values (UIC-95, form/).
    dialog_memory: form::Memory,
    /// What every tool finished with, per user (tool_memory_sync.rs, #1424).
    tool_memory: tool_memory_sync::ToolMemoryState,
    /// The Tool Presets panel and the user's presets (tool_presets_panel.rs, #1409).
    tool_presets: tool_presets_panel::ToolPresetsPanel,
    /// Counts gestures that write several items as one undo step
    /// (Item Transform over a multi-selection).
    fold_serial: u64,
    recovery_warning: Option<String>,
    journal_blocked: bool,
    /// The keys that fire in the current layout: `global_keys.actions` with
    /// the layout's own keys on top (layout_keys.rs, LAY-20).
    bindings: BTreeMap<String, String> = input::default_bindings(),
    /// The global input map, as saved in input-map.json: a key per
    /// action, and extra keys (IM-32) such as the Items list's L.
    global_keys: crate::input_devices::keymap_file::Keys = crate::input_devices::keymap_file::Keys::factory(),
    /// The layout keys `bindings` was last built with.
    layout_keys_applied: BTreeMap<String, String>,
    show_bindings: bool,
    input_map_ui: input_map_editor::State,
    lasso_style: lasso::Style,
    lasso_partial: bool,
    lasso_partial_held: bool,
    /// Lasso within selection (beyond Modo, Taz's SelectWithinSelection):
    /// a plain lasso keeps only the selected elements it encloses, through.
    lasso_within: bool,
    selection_context_requested: bool,
    /// Menu entries that can't apply to the selection, by label, with why
    /// (`not_applicable_now`), set when a selection menu opens.
    menu_not_applicable: std::collections::BTreeMap<&'static str, String>,
    /// A Command-press waiting for its release to open the modeling menu.
    modeling_menu_pressed: bool,
    /// Edge mode: time and place of the last ordinary select press, so the
    /// next one can make it a double-click (Select Loop).
    last_component_press: Option<(f64, Pos2)>,
    polygon_click_seeds: Option<PolygonClickSeeds>,
    /// This press applied Bridge or Spike on mouse down (click_finish.rs),
    /// so its release isn't a second Apply.
    numeric_press_applied: bool,
    /// The current selection press landed on something (an item in Item
    /// mode). Only such a press carries items to the Items list (#82).
    select_press_hit: bool,
    /// A Shift press that missed every component (empty_expand.rs), so a
    /// second one there makes Expand Selection.
    last_empty_shift_press: Option<(f64, Pos2)>,
    /// Opens the modeling menu this frame (modeling_menu.rs).
    modeling_menu_requested: bool,
    /// The open pie menu (pie_menu.rs), and one asked for by name.
    pie: Option<pie_menu::Open>,
    pie_request: Option<String>,
    /// Export Pie / Import Pie in progress (pie_forms.rs).
    pie_edit: pie_forms::State,
    segment_detent_pixels: f64 = 12.,
    native_numbers: Vec<native::NumberKey>,
    /// Numeric Enter as Tab: a keypad Enter press turned into Tab whose
    /// release hasn't arrived yet.
    keypad_enter_held: bool,
    /// The egui context, for work outside a frame's UI: applying
    /// preferences (Reset Preferences) and the registry commands that need
    /// the window (menus as forms: Compact / Standard, the MCP bridge,
    /// project presets). Set at the start of every frame and by
    /// `menu_action`.
    frame_ctx: Option<Context>,
    /// Ctrl was held as the current drag began: the constrain key on every
    /// platform, decided at the press for every tool and kept for the whole
    /// drag (HM-01). Rotate snaps to Rotation Snap Angle (HM-20/21), a Move
    /// haul locks to one work-plane axis (HM-10/11), a Scale axis handle
    /// scales uniformly (HM-30).
    handle_constrain: bool,
    /// Shift was held as the current drag began: a percent haul snaps to
    /// tens (PF-12, `percent_snap.rs`).
    handle_coarse: bool,
    /// The Planar locator's host item for World Coordinates off, memoised
    /// per locator and edit (planar_texture_ui.rs).
    planar_host: std::cell::RefCell<Option<(planar_texture_ui::HostKey, Option<u64>)>>,
    /// The locator the Shading panel's layer selection pointed at last
    /// frame: a change selects it (PD-Q02).
    layer_seen: Option<u64>,
    /// The axis this press's drag locked to, once the pointer has travelled
    /// far enough to pick it; reset per press. A Ctrl haul with
    /// Move/Transform: the work-plane axis (HM-12).
    haul_axis: Option<DVec3>,
    /// Tab chords bound in the input map, taken out of egui's input so they
    /// don't move widget focus (SDV-02); `keyboard` runs them.
    held_tab: Vec<Event>,
    recovery: Option<Scene>,
    /// Journals of further scenes open at the crash, restored with
    /// `recovery` into their own tabs.
    recovery_more: Vec<Scene>,
    /// The journal files `recovery` and `recovery_more` were read from.
    /// Recover and Discard delete only these; a journal that couldn't be
    /// read is never deleted (Astra P7-002).
    recovery_paths: Vec<PathBuf>,
    /// The open scenes (scenes.rs); the edited one's state is in the fields
    /// above.
    scenes: scenes::OpenScenes,
    journaled: Option<Scene>,
    /// A recovery journal write running in the background: the scene it
    /// wrote, or `None` for the write of a scene closed meanwhile
    /// (scenes.rs `close_active_scene`), whose file is gone again.
    journal_job: Option<std::thread::JoinHandle<operandi_core::Result<Option<Scene>>>>,
    /// When the recovery journal last wrote (see `journal_when_due`).
    journal_written: Option<std::time::Instant>,
    /// A failed recovery copy or auto-save showed its dialog; later
    /// failures use the status line only, until one succeeds.
    journal_error_shown: bool,
    autosave_error_shown: bool,
}
type Operandi = OperandiState;

/// Half the size of the box Fit frames when there is nothing to frame: a
/// 2 m box centred on the origin, (-1,-1,-1)..(1,1,1) (FE-01, #607).
const EMPTY_FIT_HALF_SIZE: DVec3 = DVec3::splat(1.);
/// Shortest gap between two crash-recovery journal writes, for every scene
/// (Jason, 2026-11-09: 15 s; was 1 s, which meant ~800 MB a second while
/// editing a 5-million-polygon scene).
const JOURNAL_INTERVAL: std::time::Duration = std::time::Duration::from_secs(15);
/// A journal write is followed by this many times its own length without
/// one, so writing takes a tenth of the time at most. A scene of tens of
/// millions of polygons is gigabytes and many seconds of every core to
/// write; rewritten 15 s after each change, it kept the whole computer
/// busy (a tester, 2026-12-05).
const JOURNAL_REST: u32 = 9;
/// The data folder exists, and the colour presets (#1513, CS-21) live in
/// its Presets/Colors folder.
fn prepare_data_folder(paths: &app_environment::AppPaths) {
    let _ = std::fs::create_dir_all(paths.data_root());
    crate::controls::colour_presets::set_folder(paths.presets().join("Colors"));
}
/// Input devices that start with the window: #1144's own orbit, pan and
/// zoom pointers, and pen pressure under X11 (pen_x11.rs).
fn install_input_devices() {
    crate::input_devices::nav_pointer::install();
    #[cfg(target_os = "linux")]
    crate::input_devices::pen_x11::start();
}

struct PolygonClickSeeds {
    selection: Box<operandi_core::Selection>,
    view: u32,
    tab: u64,
    revision: u64,
}

impl Operandi {
    /// The per-frame journal step. Each write forces the file to disk, which
    /// takes ~100 ms on macOS; writing every frame of a drag made dragging
    /// crawl (Jason, 2026-11-01). So: never mid-gesture (the result is
    /// written once it ends) and at most once per JOURNAL_INTERVAL, with a
    /// wake-up so the last change is still written when input stops.
    fn journal_when_due(&mut self, ctx: &Context) {
        // Collect the completion before computing what still needs saving.
        if let Some(job) = self.journal_job.as_ref() {
            if !job.is_finished() {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
            self.finish_journal();
        }
        let pending = !self.allow_close
            && self.dirty()
            && !self
                .journaled
                .as_ref()
                .is_some_and(|j| same_document(j, &self.editor.scene));
        if pending {
            if self.navigation.is_some() {
                return;
            }
            if let Some(last) = self.journal_written {
                let since = last.elapsed();
                let took = self
                    .scenes
                    .recovery
                    .write_took
                    .load(std::sync::atomic::Ordering::Relaxed);
                let gap = journal_gap(std::time::Duration::from_millis(took));
                if since < gap {
                    ctx.request_repaint_after(gap - since);
                    return;
                }
            }
        }
        if pending
            && !self.recovery_asking()
            && self.recovery_warning.is_none()
            && !self.journal_blocked
        {
            // Encoding and syncing a large scene takes long enough to stall
            // a frame (a visible hitch on every selection change of a big
            // imported model), so the write runs off the frame. The scene
            // snapshot shares its meshes, so taking it is cheap.
            let scene = self.editor.scene.clone();
            let path = self.journal_path();
            let gate = files::journal_gate::JournalGate::default();
            self.scenes.journal_gate = gate.clone();
            let took = self.scenes.recovery.write_took.clone();
            self.journal_job = Some(std::thread::spawn(move || {
                let started = std::time::Instant::now();
                let written = write_journal(&path, scene, &gate);
                let ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
                took.store(ms, std::sync::atomic::Ordering::Relaxed);
                written
            }));
            self.journal_written = Some(std::time::Instant::now());
            return;
        }
        let before = self.journaled.clone();
        self.journal();
        if self.journaled != before && self.journaled.is_some() {
            self.journal_written = Some(std::time::Instant::now());
        }
    }
    fn finish_journal(&mut self) {
        if let Some(job) = self.journal_job.take() {
            let result = job
                .join()
                .unwrap_or_else(|_| Err("the write stopped unexpectedly".into()));
            let result = result.map(|scene| {
                if let Some(scene) = scene {
                    self.journaled = Some(scene);
                }
            });
            self.journal_result(result);
        }
    }
    /// A recovery copy write finished. A failure shows a dialog the first
    /// time, then only the status line until a write succeeds.
    fn journal_result(&mut self, result: operandi_core::Result<()>) {
        match result {
            Ok(()) => self.journal_error_shown = false,
            Err(e) => {
                self.status = format!("Recovery journal unavailable: {e}");
                if !std::mem::replace(&mut self.journal_error_shown, true) {
                    self.report_file_error(
                        "Crash Recovery",
                        format!(
                            "The crash-recovery copy of this scene couldn't be written, so \
                             unsaved changes may be lost if Operandi quits unexpectedly. \
                             Save the scene to keep your work.\n\n\
                             Operandi keeps trying in the background. If this comes back, \
                             another program may be holding the file: often antivirus or a \
                             sync tool (OneDrive, Dropbox), or a second Operandi window.\n\n\
                             {e}\n\n\
                             This won't be shown again until a copy is written."
                        ),
                    );
                }
            }
        }
    }
    fn journal(&mut self) {
        // Quitting: the scenes were saved or discarded on purpose.
        if self.allow_close {
            return;
        }
        if self.recovery_asking() || self.recovery_warning.is_some() || self.journal_blocked {
            return;
        }
        if self.dirty() {
            if !self
                .journaled
                .as_ref()
                .is_some_and(|j| same_document(j, &self.editor.scene))
            {
                let path = self.journal_path();
                let result = journal_parts::save(&path, &self.editor.scene, || true).map(|_| ());
                if result.is_ok() {
                    self.journaled = Some(self.editor.scene.clone());
                }
                self.journal_result(result);
            }
        } else {
            journal_parts::remove(&self.journal_path());
            self.journaled = None;
        }
    }
    fn new(cc: &eframe::CreationContext<'_>, environment: app_environment::AppEnvironment) -> Self {
        // The user's colours first, so the very first frame draws with them.
        let scheme = color_theme::load(&environment.paths().color_theme());
        theme::install(&cc.egui_ctx);
        // Interface Scale (Preferences > Defaults > UI) is the one way to
        // zoom the interface; egui's own Cmd/Ctrl +/- zoom would fight it
        // every frame and isn't saved.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        native::install(cc.egui_ctx.clone());
        install_input_devices();
        open_documents::connect(cc.egui_ctx.clone());
        if let Some(s) = &cc.wgpu_render_state {
            graphics::gpu_reset::watch(&s.device, Some(cc.egui_ctx.clone()));
        }
        let gpu = cc
            .wgpu_render_state
            .as_ref()
            .map(|s| {
                format!(
                    "{:?} · {}",
                    s.adapter.get_info().backend,
                    s.adapter.get_info().name
                )
            })
            .unwrap_or_else(|| "GPU unavailable".into());
        let keys = input::load_keys(&environment.paths().input_map());
        let mut app = Self::with_environment(environment);
        app.click_to_start = true;
        app.native_panels = true;
        bug_report::set_gpu(&gpu);
        app.crash_prompt =
            bug_report::CrashPrompt::at_launch(&app.environment.paths().crashes(), &gpu);
        app.gpu = gpu;
        app.bindings = keys.actions.clone();
        app.global_keys = keys;
        app.viewport_gpu = cc.wgpu_render_state.clone().map(gpu::ViewportGpu::new);
        app.start_mcp_at_launch(&cc.egui_ctx);
        prepare_data_folder(app.environment.paths());
        app.first_run_tip();
        app.viewport_preferences = viewport_preferences::ViewportPreferences::load(
            &app.environment.paths().viewport_display(),
        );
        app.input_preferences =
            preferences::InputPreferences::load(&app.environment.paths().input_preferences());
        app.input_preferences.options.apply_style(&cc.egui_ctx);
        dialog_place::set_under_mouse(app.input_preferences.options.dialogs_under_mouse);
        app.selection_preferences = selection_preferences::SelectionPreferences::load(
            &app.environment.paths().selection_preferences(),
        );
        app.apply_launch_selection();
        app.handle_preferences = handle_preferences::HandlePreferences::load(
            &app.environment.paths().handle_preferences(),
        );
        app.sun_locations =
            light_tier3_ui::SunLocations::load(&app.environment.paths().sun_locations());
        app.drop_action =
            drop_action_ui::DropActionPreferences::load(&app.environment.paths().drop_action());
        app.item_list.prefs =
            item_list_ui::ItemListPreferences::load(&app.environment.paths().item_list());
        app.snapping =
            snapping::SnappingPreferences::load(&app.environment.paths().snapping_preferences());
        app.preview.saved = preview::Saved::load(&app.environment.paths().preview_window());
        app.load_subdivide_settings();
        app.load_sculpt_settings();
        // QA builds only: OPERANDI_QA_PREVIEW=1 opens the Preview and starts
        // it, for checking a build without pressing keys.
        if !mcp::packaged_release() && std::env::var_os("OPERANDI_QA_PREVIEW").is_some() {
            app.preview.open = true;
            app.preview.autostart = true;
        }
        app.dialog_memory = form::Memory::load(&app.environment.paths().dialog_values());
        app.load_tool_memory();
        app.load_tool_presets();
        // Panel sections' folds (UIC-107), shared by every panel.
        form::rows::set_folds(app.dialog_memory.panel(form::rows::FOLDS).folded);
        app.units_preferences =
            units_preferences::UnitsPreferences::load(&app.environment.paths().units_preferences());
        app.units_preferences.apply();
        app.defaults_preferences = defaults_preferences::DefaultsPreferences::load(
            &app.environment.paths().defaults_preferences(),
        );
        app.file_io_preferences = file_io_preferences::FileIoPreferences::load(
            &app.environment.paths().file_io_preferences(),
        );
        app.file_io_preferences.apply();
        app.film_backs =
            camera_props_ui::FilmBackPresets::load(&app.environment.paths().film_back_presets());
        app.value_presets =
            value_presets::ValuePresets::load(&app.environment.paths().value_presets());
        app.load_saved_hauls();
        app.render_preferences = render_preferences::RenderPreferences::load(
            &app.environment.paths().render_preferences(),
        );
        // The Render window's history, preferences and place (IV-12, UIC-73).
        app.render.prefs = image_viewer::ViewerPreferences::load(
            &app.environment.paths().image_viewer_preferences(),
        );
        app.render.viewer.saved =
            image_viewer::WindowSaved::load(&app.environment.paths().render_window());
        app.load_render_history();
        app.ui_preferences =
            ui_preferences::UiPreferences::load(&app.environment.paths().ui_preferences());
        app.ui_preferences.apply();
        app.load_icon_pack();
        app.space_mouse.prefs = space_mouse::SpaceMousePreferences::load(
            &app.environment.paths().space_mouse_preferences(),
        );
        app.mesh_items_preferences = mesh_items_preferences::MeshItemsPreferences::load(
            &app.environment.paths().mesh_items_preferences(),
        );
        // Names, Backdrop sizing and the lens new views start with; then
        // the first scene again, now that the preferences are known
        // (Default Scene, Item Drawing size), and the launch camera at the
        // preferred Flatness of Perspective.
        app.apply_user_defaults();
        app.camera
            .reflatten(camera::flatness_scale(app.viewport_preferences.flatness));
        app.initialize_new_document();
        app.launch_orbit_bench();
        app.launch_drag_bench();
        app.apply_launch_selection();
        app.apply_tool_defaults();
        app.preferences_ui.scheme = scheme;
        app.undo_autosave =
            undo_autosave::UndoAutosavePreferences::load(&app.environment.paths().undo_autosave());
        app.editor.rig_compensation = app.undo_autosave.rig_compensation;
        app.load_kits();
        app.update_check.prefs =
            update_check::UpdatePreferences::load(&app.environment.paths().update_preferences());
        app.online.prefs =
            online_library::OnlinePreferences::load(&app.environment.paths().online_preferences());
        app.view_presets = view_display::Presets::load(&app.environment.paths().viewport_presets());
        // Layouts (layouts.rs): the one open at quit, or the old layout
        // files read once as the Model layout.
        // The old app-wide locks seed each layout's own (LAY-48).
        app.dots.locks = panel_dot::LayoutLocks::load(&app.environment.paths().layout_locks());
        app.start_layouts();
        app.load_view_properties();
        app.restore_snapping_popover();
        app.load_mesh_constraint();
        app.load_palettes();
        app.load_form_groups();
        app.load_preset_browser();
        app.cleanup_options = mesh_cleanup_dialog::CleanupOptions::load(
            &app.environment
                .paths()
                .data_root()
                .join("mesh-cleanup.json"),
        );
        app.load_bevel_recipes();
        app.profile_browser =
            profile_browser::ProfileBrowser::load(&app.environment.paths().profile_browser());
        app.reload_profiles();
        app.finish_layout_migration(&cc.egui_ctx);
        app.load_projects();
        app.load_recent_scenes();
        app.read_recovery();
        app.queue_startup_documents();
        native_menu::install(cc.egui_ctx.clone(), app.menu_model(&cc.egui_ctx));
        #[cfg(target_os = "macos")]
        if !native_menu::installed() {
            app.status = "Native menu unavailable; using window menus".into();
        }
        app
    }
    fn queue_startup_documents(&mut self) {
        self.document_opens
            .extend(self.environment.document_arguments());
    }

    // Startup arguments and Finder opens share the File > Open route, one per frame.
    fn open_next_document(&mut self) {
        let busy = self.has_modal() || self.queued_open.is_some();
        if let Some(path) = self.document_opens.next(busy) {
            self.request_open_path(path);
        }
    }

    #[cfg(any(feature = "qa", test))]
    fn open_qa_fixture(&mut self) -> Result<()> {
        let fixture = self
            .environment
            .document_argument()
            .ok_or("QA needs original native fixture path")?;
        self.open(fixture);
        Ok(())
    }

    /// File > Export ▸ USD, scene.saveAs and the MCP bridge reach the USD
    /// writer through interchange (operandi-usd links OpenUSD only with the
    /// `usd` feature).
    fn install_usd_interchange() {
        operandi_core::interchange::set_usd_exporter(operandi_usd::export);
        operandi_core::interchange::set_usd_importer(operandi_usd::import);
    }
    /// The upper sidebar's tabs at start-up.
    fn upper_sidebar_tabs() -> panel_registry::PanelGroup {
        panel_registry::PanelGroup::new(
            "upper-sidebar-tabs",
            &[
                panel_registry::PanelKind::Items,
                panel_registry::PanelKind::ShaderTree,
                panel_registry::PanelKind::Groups,
                // Last, so the other tabs keep their places (MO-10
                // puts it beside the Items list; provisional).
                panel_registry::PanelKind::MeshStack,
            ],
        )
    }
    /// The Preset Browser at start-up, its thumbnails in the temp folder.
    fn start_preset_browser() -> Box<preset_browser::PresetBrowser> {
        Box::new(preset_browser::PresetBrowser::new(
            std::env::temp_dir().join("operandi-thumbs"),
        ))
    }
    /// The lower sidebar's tabs at start-up.
    fn lower_sidebar_tabs() -> panel_registry::PanelGroup {
        panel_registry::PanelGroup::new(
            "lower-sidebar-tabs",
            &[panel_registry::PanelKind::Properties],
        )
    }
    fn with_environment(environment: app_environment::AppEnvironment) -> Self {
        Self::install_usd_interchange();
        let commands = command_handlers::registry();
        let online = online_library::OnlineLibrary::new(environment.paths().online_libraries());
        Self::initial_state(environment, commands, online)
    }
    #[cfg(test)]
    fn empty() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT_ROOT: AtomicU64 = AtomicU64::new(0);
        let parent = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../development/stab07b-environment-20261026/test-data");
        std::fs::create_dir_all(&parent).expect("create app test data parent");
        let root = parent.join(format!(
            "{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("test clock after epoch")
                .as_nanos(),
            NEXT_ROOT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&root).expect("create exclusive app test data root");
        let mut app = Self::empty_at(root.clone());
        // Test apps are past the one-time Space note (space_mode_keys.rs),
        // so Space opens Mini Properties and nothing else.
        app.input_preferences.space_offered = true;
        // Test apps drag with an even feel (DF-01/DF-02 off), so the
        // measured drag rates keep their tests; drag_feel's tests turn it on.
        app.handle_preferences.vertical_drag_gain = 1.;
        app.handle_preferences.drag_slip_px = 0.;
        app.handle_preferences.drag_slip_deg = 0.;
        app.environment.scratch = Some(std::sync::Arc::new(app_environment::ScratchRoot(root)));
        app
    }
    /// An app on its own data folder (`root` exists), as after launch but
    /// without a window: tests that reopen a folder (layouts_tests.rs).
    #[cfg(test)]
    fn empty_at(root: PathBuf) -> Self {
        Self::with_environment(app_environment::AppEnvironment::from_inputs(
            Some(root.into_os_string()),
            None,
            Vec::new(),
            env!("CARGO_MANIFEST_DIR"),
        ))
    }
    /// Reads every recovery journal on its own (Astra P7-002): each healthy
    /// one is offered, in slot order, and a damaged one neither hides the
    /// others nor gets deleted. A damaged journal is copied aside for
    /// diagnosis first; if that copy fails, recovery writes stay off this
    /// session so nothing overwrites the original.
    fn read_recovery(&mut self) {
        self.offer_recovery(files::recovery_read::RECOVERY_READ_MOST);
    }
    /// `read_recovery`, reading at launch only when the journals come to
    /// `read_most` bytes at most.
    fn offer_recovery(&mut self, read_most: u64) {
        // Only journals no running copy of the app owns (recovery_owner.rs).
        self.scenes
            .owner
            .claim(self.environment.paths().data_root());
        let paths = scenes::orphan_journals(&self.environment, &mut self.scenes.owner);
        // Big ones wait for the answer: reading a huge scene's journal took
        // a launch minutes before its window showed (2026-12-05).
        if files::recovery_read::bytes(&paths) > read_most {
            self.scenes.recovery.found = paths;
            return;
        }
        self.take_recovery(files::recovery_read::read(paths));
    }
    /// The journals as read: the scenes Recover Scene offers, and what to
    /// say about the ones that couldn't be read.
    fn take_recovery(&mut self, read: Vec<files::recovery_read::Journal>) {
        let mut scenes = Vec::new();
        let mut paths = Vec::new();
        let mut problems = Vec::new();
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        for (path, scene) in read {
            match scene {
                Ok(scene) => {
                    scenes.push(scene);
                    paths.push(path);
                }
                Err(e) => {
                    let stem = path
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "recovery".into());
                    let backup = path.with_file_name(format!("{stem}-corrupt-{stamp}.opscene"));
                    match std::fs::copy(&path, &backup) {
                        Ok(_) => problems.push(format!(
                            "{e}. Diagnostic copy preserved at {}",
                            backup.display()
                        )),
                        Err(copy) => {
                            self.journal_blocked = true;
                            problems.push(format!(
                                "{e}; backup failed: {copy}. Original journal is preserved at {}; recovery writes disabled for this session",
                                path.display()
                            ));
                        }
                    }
                }
            }
        }
        self.recovery_warning = (!problems.is_empty()).then(|| problems.join("\n\n"));
        self.recovery_paths = paths;
        let mut scenes = scenes.into_iter();
        self.recovery = scenes.next();
        self.recovery_more = scenes.collect();
    }
    /// Recover Scene's OK with journals not read yet: read them off the
    /// frame, so the window stays live (`recovery_read_done`).
    pub(crate) fn recover_unread(&mut self) {
        let paths = std::mem::take(&mut self.scenes.recovery.found);
        self.status = "Reading the recovery journal…".into();
        self.scenes.recovery.reading = Some(files::recovery_read::Reading::start(paths));
    }
    /// The per-frame step while journals are read: once they are, the
    /// scenes are recovered as Recover Scene's OK does (the answer was
    /// given before the read).
    pub(crate) fn recovery_read_done(&mut self) {
        if !self
            .scenes
            .recovery
            .reading
            .as_ref()
            .is_some_and(|job| job.finished())
        {
            return;
        }
        let Some(job) = self.scenes.recovery.reading.take() else {
            return;
        };
        self.take_recovery(job.take());
        if self.recovery.is_some() {
            self.recover_journals();
        } else {
            self.status = "The recovery journal could not be read".into();
        }
    }
    /// Whether Recover Scene is asking or reading (it owns the input).
    pub(crate) fn recovery_asking(&self) -> bool {
        self.recovery.is_some()
            || !self.scenes.recovery.found.is_empty()
            || self.scenes.recovery.reading.is_some()
    }
    /// Recover Scene, OK: the first journal's scene replaces the new one
    /// and each further one opens in its own tab. The journals that were
    /// read are replaced by the recovered tabs' own; the first stays on
    /// disk as the open scene's, so the work is never only in memory.
    fn recover_journals(&mut self) {
        let Some(scene) = self.recovery.take() else {
            return;
        };
        let more = std::mem::take(&mut self.recovery_more);
        let first = self.journal_path();
        // The journal the scene was read from becomes this scene's own:
        // writing it out again took a huge scene minutes on the frame,
        // straight after Recover Scene's OK.
        // (Not with recovery writes off: a journal that couldn't be read
        // or copied aside may be at that path.)
        let mut paths = std::mem::take(&mut self.recovery_paths);
        let kept = !self.journal_blocked
            && !paths.is_empty()
            && (paths[0] == first || journal_parts::rename(&paths[0], &first).is_ok());
        if kept {
            paths.remove(0);
        }
        for path in paths {
            if path != first {
                journal_parts::remove(&path);
            }
        }
        self.journaled = kept.then(|| scene.clone());
        self.editor = Editor {
            scene,
            ..Default::default()
        };
        self.keep_tool_memory();
        self.name = self
            .editor
            .scene
            .active()
            .map(|i| i.name.clone())
            .unwrap_or_default();
        self.path = None;
        self.saved = Scene::default();
        self.clear_fields();
        self.status = "Recovered unsaved scene; Save As to preserve it".into();
        self.frame(false);
        if !kept {
            self.journal();
        }
        if !more.is_empty() {
            let count = more.len() + 1;
            self.recover_extra_scenes(more);
            self.status = format!("Recovered {count} unsaved scenes; Save As to preserve them");
        }
    }
    /// Recover Scene, Discard: deletes the journals that were read (never
    /// one that couldn't be read).
    fn discard_journals(&mut self) {
        self.recovery = None;
        self.recovery_more.clear();
        let unread = std::mem::take(&mut self.scenes.recovery.found);
        for path in std::mem::take(&mut self.recovery_paths)
            .into_iter()
            .chain(unread)
        {
            journal_parts::remove(&path);
        }
    }
    /// Recover Scene, Cancel: keeps every journal for the next launch. No
    /// recovery writes or journal deletions happen this session (UIC-96),
    /// so Close Scene and Quit leave them too (Astra P7-001).
    fn keep_journals(&mut self) {
        self.recovery = None;
        self.recovery_more.clear();
        self.recovery_paths.clear();
        self.scenes.recovery.found.clear();
        self.journal_blocked = true;
        self.status =
            "Recovery journal kept for the next launch; this session isn't journaled".into();
    }
    fn clear_fields(&mut self) {
        self.bridge_ui = Default::default();
        self.fields.clear();
        self.confirmed_fields.clear();
        self.field_errors.clear();
        self.field_focus = None;
    }
    fn field_label(key: &str) -> String {
        if let Some(label) = match key {
            "bevel_segments" => Some("Segments"),
            "bevel_shift_range" => Some("Shift Range"),
            "bevel_inset_range" => Some("Inset Range"),
            "bevel_angle" => Some("Max. Smoothing Angle"),
            "bevel_weld_range" => Some("Weld Range"),
            "edge_slide_distance" => Some("Distance"),
            "tweak_range" => Some("Range"),
            "vertex_slide_percent" => Some("Percent"),
            "slide_tension" => Some("Tension"),
            "edge_weight" => Some("Weight"),
            _ => None,
        } {
            return label.into();
        }
        if key == "inset" {
            return "Inset".into();
        }
        if key == "shift" {
            return "Shift".into();
        }
        if key == "radial_sides" || key == "extrude_sides" {
            return "Sides".into();
        }
        if key == "radial_segments" {
            return "Segments".into();
        }
        let axis = key.chars().last().and_then(|c| c.to_digit(10)).unwrap_or(0) as usize;
        format!(
            "{} {}",
            if key.starts_with("size") {
                "Size"
            } else if key.starts_with("position") {
                "Position"
            } else if key.starts_with("radius") {
                "Radius"
            } else if key.starts_with("min") {
                "Min"
            } else if key.starts_with("max") {
                "Max"
            } else if key.starts_with("extent") {
                "Extent"
            } else {
                "Transform"
            },
            ["X", "Y", "Z"][axis.min(2)]
        )
    }
    fn confirm_fields(&mut self) -> bool {
        // A form's publish can run a command that confirms fields first
        // (`run_ok_inner`), which publishes the same form again, without
        // end: scrubbing a Guides field overflowed the stack (field sweep,
        // 2026-12-14). A nested call has nothing to add: the outer one is
        // already confirming every field.
        thread_local! {
            static CONFIRMING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        struct Done;
        impl Drop for Done {
            fn drop(&mut self) {
                CONFIRMING.set(false);
            }
        }
        if CONFIRMING.replace(true) {
            return true;
        }
        let _done = Done;
        self.confirm_tool_fields()
    }
    /// Feedback produced by an action earlier in this frame, if any. A repeated
    /// identical message still counts, because `run` marks the frame.
    fn same_frame_action_status(&self) -> Option<String> {
        (self.frame_action || self.status != self.frame_status).then(|| self.status.clone())
    }
    /// Whether an editor tool session (live tool, primitive, Bridge, Spike,
    /// Pen or Reduction) is open.
    fn editor_tool_active(&self) -> bool {
        self.editor.session.has_active_task()
    }

    /// A viewport press began a gesture: everything it changes until the
    /// release is one undo step (mid-tool undo, Jason 2026-11-04/14). The
    /// editor holds the tweak open itself, so a gesture's updates join it
    /// whichever path they take to the editor (`run`, or a direct
    /// `editor.dispatch`); no tool or button sets this on its own.
    fn hold_pointer(&mut self) {
        self.pointer_held = true;
        self.editor.session.tweak_held = true;
    }

    /// The press is over: the next change starts a new step.
    fn release_pointer(&mut self) {
        self.pointer_held = false;
        self.editor.end_tweak();
    }

    /// Dispatch `c` and report the result in the status bar.
    fn run(&mut self, c: Command) {
        self.run_ok(c);
    }

    /// Like [`Self::run`], and returns true when the command succeeded, false
    /// when it was refused or failed. Use this instead of reading the status
    /// text to find out what happened.
    fn run_ok(&mut self, c: Command) -> bool {
        // W, E and R with an effector step picked act on its effector
        // item (items/effector_ui.rs).
        if let Some(ok) = self.effector_step_tool(&c) {
            return ok;
        }
        self.cancel_mesh_curve_preview();
        let starting_uv_bend = match &c {
            Command::Activate(Tool::Bend) => true,
            Command::ActivatePreset(id) => id == operandi_core::tool_preset::BEND_ROW,
            _ => false,
        } && self.is_uv_view(self.active_view);
        let ok = self.run_ok_inner(c);
        // Bend can preview its remembered angle as soon as it opens. Refit
        // that starting preview here, before the view starts handling drags.
        if ok
            && starting_uv_bend
            && self
                .editor
                .session
                .live
                .as_ref()
                .is_some_and(|live| live.tool == Tool::Bend)
        {
            let _ = self.editor.dispatch(Command::UvToolSpace(Some(None)));
        }
        // A refusal is the running line's outcome (Command History). The
        // click tools' "… off" ends aren't failures.
        if !ok && !self.status.ends_with(" off") {
            self.last_failure = Some(self.status.clone());
        }
        ok
    }
    fn run_ok_inner(&mut self, c: Command) -> bool {
        self.frame_action = true;
        // #265: a Mesh Paint stroke's shown copies aren't part of the scene.
        self.mesh_paint_set_aside();
        // A Camera view move still settling is the newest step.
        if matches!(c, Command::Undo | Command::Redo) {
            self.flush_camera_view();
        }
        // CS-01: the editor may have been replaced (a new or opened scene),
        // so the switch is passed on with every command.
        self.editor.auto_activate_flags = self.click_to_start;
        // Select Connected in a UV view follows UV islands (UVV-04).
        let c = match c {
            Command::Selection(SelectionOperation::Connected)
                if self.is_uv_view(self.active_view) =>
            {
                // The map the UV view shows (the mesh's selected map).
                Command::SelectUvIslands(
                    self.editor
                        .scene
                        .active()
                        .and_then(|i| operandi_core::uv_maps::current_map(&i.mesh)),
                )
            }
            c => c,
        };
        if self.align_notice.is_some() {
            self.status = "Close Align before using another command or tool".into();
            return false;
        }
        if self.unify.is_some() || self.unify_count.is_some() {
            self.status = "Close Unify before using another command or tool".into();
            return false;
        }
        if self.set_material.is_some() {
            self.status = "Close Set Material before using another command or tool".into();
            return false;
        }
        if self.scale_offset.is_some() {
            self.status = "Close Scale Offset before using another command or tool".into();
            return false;
        }
        // A dropped Pen polygon faces the viewer whichever way it was
        // clicked (a Flip Polygon option would invert that).
        if matches!(c, Command::Drop)
            && let Some(draft) = &self.editor.session.pen_draft
            && draft.points().len() >= 3
            && draft.options().output == PenType::Polygon
        {
            let points = draft.points();
            let ring = |f: &[u32]| -> DVec3 {
                (0..f.len())
                    .map(|i| points[f[i] as usize].cross(points[f[(i + 1) % f.len()] as usize]))
                    .sum()
            };
            // A Make Quads strip faces the viewer as a whole (provisional,
            // PMQ-Q2): the sum of its polygons' normals.
            let normal: DVec3 = if draft.options().strip() {
                // Already reversed by an earlier Drop that was refused?
                let reversed = draft.build_options().flip != draft.options().flip;
                operandi_core::pen_strip(points, reversed)
                    .iter()
                    .map(|f| ring(f))
                    .sum()
            } else {
                let all: Vec<u32> = (0..points.len() as u32).collect();
                ring(&all)
            };
            let center = points.iter().copied().sum::<DVec3>() / points.len() as f64;
            let (eye, _, _, forward) = self.camera.basis();
            let toward = if self.camera.view == View::Perspective {
                eye - center
            } else {
                -forward
            };
            if normal.dot(toward) < 0. {
                let _ = self.editor.dispatch(Command::PenReverse);
            }
        }
        // Add Loop / Add Point stay armed until dropped, cancelled or
        // replaced by another tool, like the other click tools.
        if let Some(tool) = self.edge_click
            && matches!(
                c,
                Command::Drop
                    | Command::Cancel
                    | Command::Activate(_)
                    | Command::PenStart
                    | Command::ArmReduction
            )
        {
            self.edge_click = None;
            if matches!(c, Command::Drop | Command::Cancel) && !self.editor_tool_active() {
                self.status = format!("{} off", tool.label());
                return false;
            }
        }
        // Weld ends the same way.
        if self.vertex_weld
            && matches!(
                c,
                Command::Drop
                    | Command::Cancel
                    | Command::Activate(_)
                    | Command::PenStart
                    | Command::ArmReduction
            )
        {
            self.vertex_weld = false;
            self.weld_drag = None;
            if matches!(c, Command::Drop | Command::Cancel) && !self.editor_tool_active() {
                self.status = "Weld off".into();
                return false;
            }
        }
        // An open Pen draft is dropped by the editor's tool switch.
        if matches!(&c, Command::ArmReduction) && self.set_position.is_some() {
            self.status = "Close Set Position before Polygon Reduction".into();
            return false;
        }
        // Unit insertion drops an open tool first (the editor stages both),
        // so pending field text is confirmed into it like any Drop. An
        // unfinished selection gesture still refuses, before any field text
        // is committed.
        if matches!(
            c,
            Command::InsertUnit { .. }
                | Command::InsertEllipsoidUnit(_)
                | Command::InsertShapeUnit(..)
        ) && self.editor.selection_start.is_some()
        {
            self.status = "Finish the selection gesture before unit insertion".into();
            return false;
        }
        if !matches!(
            c,
            Command::Pen(_)
                | Command::FlipPolygons
                | Command::Preview(_)
                | Command::ConfigureSmoothShift(_)
                | Command::ResetSmoothShift
                | Command::ConfigureBevel(_)
                | Command::ConfigureExtrude(_)
                | Command::ResetExtrude
                | Command::Cancel
                | Command::ResetEllipsoid
                | Command::ResetShape
                | Command::ResetBridge
                | Command::ResetSpike
                | Command::ResetToolAttributes
                | Command::ConfigureBridge(_)
                | Command::CleanupFloating(_)
                | Command::SetPart(_)
                | Command::SetPosition(_)
                | Command::AbsoluteScale(_)
                | Command::ScaleOffsetPolygon(_)
                | Command::FlattenNgons
                | Command::SetMaterial(_)
                | Command::UnifyPolygons(_)
                | Command::SpinQuads
                | Command::AlignPolygons
                | Command::SplitPolygon
                | Command::QuadruplePolygon
                | Command::Triple
                | Command::RemovePolygons
                | Command::MergePolygons
                | Command::CollapsePolygon
                | Command::MakePolygon
        ) && !self.confirm_fields()
        {
            return false;
        }
        let history_request = match &c {
            Command::Undo => Some(HistoryRequest::Undo),
            Command::Redo => Some(HistoryRequest::Redo),
            Command::Cancel => Some(HistoryRequest::Cancel),
            _ => None,
        };
        let continuing = matches!(c, Command::Continue);
        let was_live = self.editor.session.has_active_task();
        // A tree click re-targets a live transform tool (editor.rs): its
        // fields restart at zero like after Undo/Redo.
        let item_select = matches!(
            c,
            Command::SelectItem(_)
                | Command::SelectItems(_)
                | Command::ToggleItemSelection(_)
                | Command::SelectGroup(_)
        );
        let reset_ellipsoid = matches!(
            c,
            Command::ResetEllipsoid
                | Command::ResetShape
                | Command::ResetBridge
                | Command::ResetSpike
                | Command::ResetExtrude
                | Command::ResetSmoothShift
                | Command::ResetBevel
                | Command::ResetToolAttributes
        );
        let discard_draft = matches!(c, Command::Drop)
            && self.editor.session.live.as_ref().is_some_and(|l| {
                l.params
                    .radial
                    .is_some_and(|p| p.radius.min_element() == 0.)
            });
        let recipe_change = matches!(
            c,
            Command::BevelStateSave(_)
                | Command::BevelStateRename(_)
                | Command::BevelStateDelete
                | Command::BevelStateRecall(_)
        );
        let previous = recipe_change.then(|| self.editor.clone());
        let item_delete = matches!(c, Command::DeleteItems(_));
        let completion = if let Some(request) = history_request {
            self.editor
                .dispatch_history_reported(request)
                .map(Some)
                .map_err(|failure| failure.to_string())
        } else {
            // A held viewport drag or field scrub makes one tweak of the
            // active tool, however many previews it sends (mid-tool undo).
            let held = std::mem::replace(
                &mut self.editor.session.tweak_held,
                self.pointer_held || self.scrub.is_some(),
            );
            // A colour field's drag or pick is one undo step across frames
            // and items (colour_field.rs); a caller's own gesture (a
            // Render item field drag, an environment layer) is kept.
            let outer = self.editor.history.undo_fold;
            self.editor.history.undo_fold = colour_field::frame_gesture().or(outer);
            // Subdivide checks its result against the computer's memory
            // and undo against free memory (scenes replace the editor, so
            // they are set on every command).
            self.editor.free_memory = operandi_core::FreeMemory(Some(
                self.subdivide_ui
                    .free_memory
                    .unwrap_or(free_memory::free_bytes),
            ));
            self.editor.total_memory = operandi_core::FreeMemory(Some(
                self.subdivide_ui
                    .total_memory
                    .unwrap_or(free_memory::total_bytes),
            ));
            let result = self.editor.dispatch(c).map(|()| None);
            self.editor.history.undo_fold = outer;
            self.editor.session.tweak_held = held;
            result
        };
        match completion {
            Ok(completion) => {
                if recipe_change && let Err(e) = self.save_bevel_recipes() {
                    self.editor = previous.unwrap();
                    self.status = format!("Could not save Bevel recipes: {e}");
                    return false;
                }
                if completion.is_some() {
                    self.navigation = None;
                    self.i2_gesture_ticket = None;
                }
                let foreground_closed = completion.as_ref().map_or_else(
                    || was_live && !self.editor.session.has_active_task(),
                    |completion| completion.foreground_closed,
                );
                if completion.as_ref().is_some_and(|c| {
                    c.restored_local() || matches!(&c.effect, HistoryEffect::PenPointUndo)
                }) || reset_ellipsoid
                    || continuing
                    || foreground_closed
                    || (item_select && was_live)
                    // Undo/Redo restart a live transform tool at zero, and
                    // the fields of a tool that keeps running through
                    // history (the primitives) show its current values.
                    || (completion.is_some() && self.editor.session.has_active_task())
                {
                    self.clear_fields();
                    if self.editor.session.live.is_none() {
                        self.surface_mini_properties = false;
                    }
                }
                let discarded = completion.as_ref().and_then(|c| match &c.effect {
                    HistoryEffect::PreviewDiscarded { label } => Some(label.clone()),
                    _ => None,
                });
                let tool_change = completion.as_ref().and_then(|c| match &c.effect {
                    HistoryEffect::ToolClosed { label } => Some(format!("Undo closed {label}")),
                    HistoryEffect::ToolReopened { label } => Some(format!("Redo opened {label}")),
                    HistoryEffect::TweakUndone { label } => {
                        Some(format!("Undo · {label} is still active"))
                    }
                    HistoryEffect::TweakRedone { label } => {
                        Some(format!("Redo · {label} is still active"))
                    }
                    _ => None,
                });
                // UIC-160: report the committed delete on the shared command route.
                self.status = if item_delete && let Some(note) = self.editor.command_note.take() {
                    note
                } else if let Some(label) = discarded {
                    format!("{label} preview undone · the tool is still active")
                } else if let Some(status) = tool_change {
                    status
                } else if continuing {
                    "New stage ready on selected caps · ordinary handles edit this stage; Shift-click continues".into()
                } else if discard_draft {
                    "Flat draft discarded; preceding geometry retained".into()
                } else if self
                    .editor
                    .session
                    .live
                    .as_ref()
                    .is_some_and(|l| l.tool == Tool::Tweak)
                {
                    // TWR-13: say what the right button does with Tweak.
                    viewport::tweak_view::TWEAK_HINT.into()
                } else if let Some(armed) = self.editor.armed_status() {
                    // CS-06: an armed tool says how to start it.
                    armed
                } else {
                    "Ready".into()
                };
                if let Some(i) = self.editor.scene.active() {
                    self.name = i.name.clone();
                }
                true
            }
            Err(e) => {
                self.status = e;
                false
            }
        }
    }
    fn activate(&mut self, t: Tool) {
        let before = self.editor.session.live.as_ref().map(|l| l.tool);
        self.run(Command::Activate(t));
        if self.editor.session.live.as_ref().map(|l| l.tool) != before {
            self.clear_fields();
        }
    }
    fn dirty(&self) -> bool {
        self.dirty_by(same_document)
    }
    /// `dirty` with exact scene equality: an equal copy of a mesh (an undo
    /// that rebuilt it) is unchanged. Too slow for every frame; the MCP
    /// bridge asks it once per call, so a full undo leaves its document
    /// clean and the next scene_load isn't refused.
    pub(crate) fn dirty_exactly(&self) -> bool {
        self.dirty_by(|a, b| a == b)
    }
    fn dirty_by(&self, same: fn(&Scene, &Scene) -> bool) -> bool {
        needs_saving(&self.editor, &self.saved, same)
    }
    fn request_file(&mut self, a: FileAction) {
        if self.pending.is_some() || self.file_dialog.is_some() {
            return;
        }
        if let FileAction::Export(format) = a {
            self.request_export(format);
            return;
        }
        // New and Open keep the current scene, tool and all, in its tab, so
        // there is nothing to save first.
        if matches!(a, FileAction::New | FileAction::Open | FileAction::Import) {
            self.do_file(a);
            return;
        }
        // Quit: the edited scene is clean, but another may not be.
        if matches!(a, FileAction::Close) {
            self.scenes.quit_discarded.clear();
        }
        if matches!(a, FileAction::SaveAs) {
            let before = self.editor.clone();
            let confirmed = self.confirmed_fields.clone();
            let errors = self.field_errors.clone();
            if !self.save_field_edits() {
                return;
            }
            self.editor = before;
            self.confirmed_fields = confirmed;
            self.field_errors = errors;
            // The native panel asks before replacing an existing file.
            let (folder, name) = file_chooser::split(&self.save_dialog_default());
            if self.choose(
                file_chooser::Choose::Save { folder, name },
                file_chooser::Purpose::SaveAs,
            ) {
                return;
            }
            self.file_dialog = Some(FileDialog {
                action: a,
                path: self.save_dialog_default(),
                overwrite: false,
            });
        } else if self.dirty()
            || self.editor.session.live.is_some()
            || self.editor.session.pen_draft.is_some()
            || self
                .editor
                .session
                .ellipsoid
                .as_ref()
                .is_some_and(|s| s.preview.is_some())
            || self
                .editor
                .session
                .shape
                .as_ref()
                .is_some_and(|s| s.preview.is_some())
        {
            self.pending = Some(a);
            self.prompt_focused = false;
        } else {
            self.do_file(a);
        }
    }
    // The initial mesh belongs to the document baseline, not edit history.
    // Keep generic empty editors available for loading and isolated tests.
    fn initialize_new_document(&mut self) {
        // CA-CON-003/015: a new scene alone keeps Cone's pure settings: an
        // active session's confirmed valid values, else the Drop-stored ones.
        // A session holding a field error keeps the stored values (unchanged
        // behavior; no invalid-draft policy is admitted). The selected UV map
        // names a map of the old document, so it keeps its New default.
        let current = self
            .editor
            .session
            .cone
            .as_ref()
            .filter(|s| s.error.is_none())
            .map_or(
                self.editor.presets.get::<operandi_core::ConePreset>(),
                |s| &s.requested,
            );
        let cone_preset = ConeParameters {
            selected_uv_map: None,
            ..current.clone()
        };
        let fresh = Editor {
            bevel_states: self.editor.bevel_states.clone(),
            bevel_state: self.editor.bevel_state.clone(),
            bevel_profile: self.editor.bevel_profile.clone(),
            ..Default::default()
        };
        let old = std::mem::replace(&mut self.editor, fresh);
        self.keep_tool_memory();
        // What the scene this replaces left (Close Scene on the last
        // scene) is freed off the UI thread (background_drop.rs).
        files::background_drop::drop_in_background(old);
        self.editor
            .presets
            .set::<operandi_core::ConePreset>(cone_preset);
        // Default Scene (Preferences > Defaults > Application): a scene
        // file every new scene starts from, untitled. Provisional (PREF-Q9):
        // Operandi scene files only; one that won't load is skipped with a
        // status line.
        let mut status = None;
        let default_scene = self.defaults_preferences.default_scene.trim().to_owned();
        let template = (!default_scene.is_empty())
            .then(
                || match persistence::load(std::path::Path::new(&default_scene)) {
                    Ok(scene) => Some(scene),
                    Err(e) => {
                        status = Some(format!("Default Scene {default_scene}: {e}"));
                        None
                    }
                },
            )
            .flatten();
        if let Some(scene) = template {
            self.editor.scene = scene;
        } else {
            self.editor
                .scene
                .new_mesh()
                .expect("fresh scene has capacity for its first mesh");
            // CL-1: every new scene also gets one camera and one directional
            // light (opened files keep what they have). The mesh stays
            // selected.
            self.editor
                .scene
                .add_default_camera_and_light()
                .expect("fresh scene has capacity for its camera and light");
            // RI-05: and the new-scene render settings.
            self.editor.scene.use_new_scene_render_settings();
            // New scene spec NS01: the mesh selected, in Item mode.
            self.editor.scene.selection.mode = Mode::Item;
            // Item Drawing: Default Size for New Scenes.
            self.editor.scene.item_draw_size = self.viewport_preferences.item_draw_size;
        }
        self.editor.next_item_id = self.editor.scene.next_id;
        self.apply_tool_defaults();
        let old_saved = std::mem::replace(&mut self.saved, self.editor.scene.clone());
        files::background_drop::drop_in_background(old_saved);
        self.path = None;
        self.name = self
            .editor
            .scene
            .active()
            .map(|i| i.name.clone())
            .unwrap_or_default();
        self.clear_fields();
        self.status = status.unwrap_or_else(|| "New scene".into());
    }
    fn do_file(&mut self, a: FileAction) {
        match a {
            FileAction::New => self.new_scene_tab(),
            FileAction::Open | FileAction::Import => {
                if let Some(path) = self.queued_open.take() {
                    self.open(path);
                    return;
                }
                let (folder, _) = file_chooser::split(&self.open_dialog_default());
                let request = if matches!(a, FileAction::Import) {
                    file_chooser::Choose::Import { folder }
                } else {
                    file_chooser::Choose::Open { folder }
                };
                // PG-07: Import adds to the current scene.
                let purpose = if matches!(a, FileAction::Import) {
                    file_chooser::Purpose::Import
                } else {
                    file_chooser::Purpose::Open
                };
                if self.choose(request, purpose) {
                    return;
                }
                self.file_dialog = Some(FileDialog {
                    action: a,
                    path: self.open_dialog_default(),
                    overwrite: false,
                });
            }
            FileAction::SaveAs | FileAction::Export(_) => self.request_file(a),
            // Closing waits while the scene's image save panels are open,
            // so their answers write this scene's pixels (Astra P8-001).
            FileAction::Close | FileAction::CloseScene if self.image_saves_pending() => {
                self.painting.after_images = Some(painting::AfterImages::File(a));
            }
            FileAction::Close => self.continue_quit(),
            FileAction::CloseScene => {
                self.close_active_scene();
                if self.scenes.closing_all {
                    self.close_all_step();
                }
            }
        }
    }
    fn open(&mut self, path: PathBuf) {
        use std::io::Read;
        if self.refuse_empty_file("Open", &path) {
            return;
        }
        let mut magic = [0u8; 4];
        let form = std::fs::File::open(&path)
            .and_then(|mut f| f.read_exact(&mut magic))
            .is_ok()
            && &magic == b"FORM";
        // LWO files are FORM containers too: a FORM file is an LXO only
        // when its extension isn't one the interchange readers take.
        if form && !interchange::is_importable(&path)
            || path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("lxo") || e.eq_ignore_ascii_case("lxp"))
        {
            self.begin_lxo(path);
            return;
        }
        // USD asks its import options first (docs/BEHAVIOR-USD-IMPORT.md).
        if interchange::is_usd(&path) {
            self.ask_usd_import(path);
            return;
        }
        // So does OBJ (OI-01, files/obj_import_dialog.rs).
        if files::obj_import_dialog::is_obj(&path) {
            self.ask_obj_import(path, kit_import_ui::Destination::NewScene);
            return;
        }
        // A kit's file type asks its options and reads in the background
        // (kit_import_ui.rs).
        if kit_import_ui::kit_importer_for_path(&path).is_some() {
            self.open_with_kit(&path);
            return;
        }
        if interchange::is_importable(&path) {
            // A big model file reads behind the progress window.
            if files::background_import::reads_in_background(&path) {
                self.start_file_import(&path, kit_import_ui::Destination::NewScene);
            } else {
                self.import_interchange(path);
            }
            return;
        }
        // A preset dropped on the app or picked in Open loads into the
        // current scene, as File > Load Preset… does (PB-50).
        if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(operandi_core::preset::is_preset_extension)
        {
            let group = self.preset_target_group();
            self.load_preset_from(path, group, true);
            return;
        }
        if self.switch_to_open_file(&path) {
            return;
        }
        match persistence::load(&path) {
            Ok(scene) => self.open_loaded(path, scene),
            Err(e) => {
                self.status = format!("Open {}: {e}", path.display());
                self.report_file_error("Open", format!("Couldn't open {}.\n\n{e}", path.display()));
            }
        }
    }
    /// Makes `scene`, read from `path`, the open document.
    fn open_loaded(&mut self, path: PathBuf, scene: Scene) {
        self.make_room_for_document();
        self.editor = Editor {
            bevel_states: self.editor.bevel_states.clone(),
            bevel_state: self.editor.bevel_state.clone(),
            bevel_profile: self.editor.bevel_profile.clone(),
            scene: scene.clone(),
            ..Default::default()
        };
        self.keep_tool_memory();
        self.editor.restore_tool_curves();
        self.saved = scene;
        self.remember_scene(&path);
        self.editor.physics_load_cache(&path);
        self.path = Some(path);
        self.clear_fields();
        self.name = self
            .editor
            .scene
            .active()
            .map(|i| i.name.clone())
            .unwrap_or_default();
        self.status = "Scene opened".into();
        self.frame(false);
    }
    /// Shows a failed Save or Open as a dialog, as well as in the status line.
    fn report_file_error(&mut self, title: &str, message: String) {
        self.file_error = Some(Box::new((title.into(), message)));
    }
    fn file_error_dialog(&mut self, ctx: &Context) {
        let Some(error) = self.file_error.clone() else {
            return;
        };
        if self.show_notice(ctx, &error.0, &error.1) != form::Outcome::Open {
            self.file_error = None;
        }
    }
    fn save_field_edits(&mut self) -> bool {
        if self
            .editor
            .scene
            .active()
            .is_some_and(|item| item.name != self.name)
        {
            self.status =
                "Confirm the mesh name with Enter/Rename, or Escape to revert before Save".into();
            return false;
        }
        self.confirm_fields()
    }
    fn save(&mut self, path: PathBuf) -> bool {
        self.cancel_mesh_curve_preview();
        self.cancel_tool_curve_preview();
        let before = self.editor.clone();
        let fields = self.fields.clone();
        let confirmed = self.confirmed_fields.clone();
        let errors = self.field_errors.clone();
        if !self.save_field_edits() {
            return false;
        }
        match self.editor.save_committed(&path) {
            Ok(()) => {
                self.clear_fields();
                self.saved = self.editor.scene.clone();
                self.remember_scene(&path);
                self.status = "Scene saved".into();
                self.physics_after_save(&path);
                self.path = Some(path);
                self.after_scene_save();
                true
            }
            Err(e) => {
                // A failed save leaves the panel as it was.
                self.editor = before;
                self.fields = fields;
                self.confirmed_fields = confirmed;
                self.field_errors = errors;
                // Loud: a dialog as well as the status line. The title
                // keeps its "*" and the scene keeps its old name and path.
                self.report_file_error(
                    "Save",
                    format!("The scene was not saved; nothing changed on disk.\n\n{e}"),
                );
                self.status = e;
                false
            }
        }
    }
    fn save_current(&mut self) {
        if let Some(p) = self.path.clone() {
            self.save(p);
        } else {
            self.request_file(FileAction::SaveAs);
        }
    }
    fn frame(&mut self, selection: bool) {
        // #1285: Shift+A over the Items list or Shader Tree shows the
        // selection there instead.
        if selection && self.frame_in_panel() {
            return;
        }
        if self.schematic.frame_target {
            self.schematic.fit = Some(selection);
            return;
        }
        // A and Shift+A in a UV view frame its UVs (UVV-05).
        if self.uv_view_frame(selection) {
            return;
        }
        // Frame what the views show: an open tool's preview included, and
        // for items with a Mesh Stack their result (AR-01), not their Base
        // Mesh, which may be empty.
        let snapshot = self.editor.shown_display();
        let scene = snapshot.as_ref().unwrap_or(&self.editor.scene);
        // With a creation tool open, A frames the shape being made.
        let tool_points = (!selection)
            .then(|| self.creation_tool_frame_points())
            .flatten();
        let framing_tool = tool_points.is_some();
        let mut points = tool_points.unwrap_or_default();
        // #164: Items mode frames every selected item; the component modes
        // the selection on the active mesh.
        let whole_items: std::collections::HashSet<u64> = if scene.selection.mode == Mode::Item {
            scene.selected_items().into_iter().collect()
        } else {
            Default::default()
        };
        let selected_whole_item = |id: u64| whole_items.contains(&id);
        // #1464: every active mesh's components count, not just the
        // primary item's (a component picked on a second selected mesh
        // lives in that mesh's own selection).
        let active_meshes: std::collections::HashSet<u64> =
            scene.shown_active_meshes().into_iter().collect();
        for i in scene
            .items
            .iter()
            .filter(|i| !framing_tool && scene.shows(i))
        {
            let targeted = if scene.selection.mode == Mode::Item {
                selected_whole_item(i.id)
            } else {
                Some(i.id) == scene.selection.item || active_meshes.contains(&i.id)
            };
            if selection && !targeted {
                continue;
            }
            // #164: where the item really is, its parents' moves included.
            let world = scene.world_matrix(i.id).ok();
            let place = |v: DVec3| match world {
                Some(m) => m.transform_point3(v),
                None => i.transform.point(v),
            };
            if selection {
                let selected = &scene.selection;
                match selected.mode {
                    Mode::Vertex => points.extend(
                        selected
                            .vertices_of(i.id)
                            .iter()
                            .filter_map(|&v| i.mesh.vertices.get(v as usize))
                            .map(|&v| place(v)),
                    ),
                    Mode::Edge => {
                        for &(a, b) in selected.edges_of(i.id) {
                            points.extend([
                                place(i.mesh.vertices[a as usize]),
                                place(i.mesh.vertices[b as usize]),
                            ]);
                        }
                    }
                    Mode::Polygon => {
                        for &f in selected.faces_of(i.id) {
                            points.extend(
                                i.mesh.faces[f as usize]
                                    .vertices
                                    .iter()
                                    .map(|&v| place(i.mesh.vertices[v as usize])),
                            );
                        }
                    }
                    // An item with no points (a camera, light or
                    // locator) frames by its position.
                    Mode::Item if i.mesh.vertices.is_empty() => points.push(place(DVec3::ZERO)),
                    Mode::Item | Mode::Center | Mode::Pivot => {
                        points.extend(i.mesh.vertices.iter().map(|&v| place(v)))
                    }
                }
            } else {
                points.extend(i.mesh.vertices.iter().map(|&v| place(v)));
            }
            // BD-42: view fitting includes the Backdrops this view draws
            // (unless Include Backdrops in Viewport Fitting is off).
            if self.viewport_preferences.backdrop_fitting
                && (!selection || selected_whole_item(i.id))
                && self.display.settings.drawing.backdrops
                && i.backdrop
                    .as_ref()
                    .is_some_and(|b| b.drawn_in(backdrop_ui::view_kind(self.camera.view)))
                && let Some(corners) = backdrop_ui::shown_corners(scene, i.id)
            {
                points.extend(corners);
            }
            // Gaussian Splats frame by their box.
            if (!selection || selected_whole_item(i.id))
                && let Some(s) = i.splats.as_deref()
                && let Some([lo, hi]) = splat_ui::splat_box(&self.splat_clouds, s)
            {
                points.extend((0..8).map(|k| {
                    place(DVec3::new(
                        if k & 1 == 0 { lo.x } else { hi.x },
                        if k & 2 == 0 { lo.y } else { hi.y },
                        if k & 4 == 0 { lo.z } else { hi.z },
                    ))
                }));
            }
            // A VDB Volume frames by its box.
            if (!selection || selected_whole_item(i.id))
                && let Some(v) = i.volume.as_deref()
                && let Some([lo, hi]) =
                    volume_ui::volume_box(&self.volumes, i.id, v, scene.time.current_frame())
            {
                points.extend((0..8).map(|k| {
                    place(DVec3::new(
                        if k & 1 == 0 { lo.x } else { hi.x },
                        if k & 2 == 0 { lo.y } else { hi.y },
                        if k & 4 == 0 { lo.z } else { hi.z },
                    ))
                }));
            }
        }
        if points.is_empty() {
            self.frame_nothing(selection);
            return;
        }
        let lo = points
            .iter()
            .copied()
            .fold(DVec3::splat(f64::INFINITY), DVec3::min);
        let hi = points
            .iter()
            .copied()
            .fold(DVec3::splat(f64::NEG_INFINITY), DVec3::max);
        self.fit_view_to(lo, hi);
    }
    /// Fit with nothing to frame (#607). Shift+A with nothing selected
    /// does what A does (FE-05); A with no visible geometry (an empty
    /// scene, every mesh hidden; cameras and lights don't count) frames a
    /// fixed box at the origin, keeping the view's rotation (FE-01..04).
    fn frame_nothing(&mut self, selection: bool) {
        if selection {
            self.frame(false);
            return;
        }
        self.fit_view_to(-EMPTY_FIT_HALF_SIZE, EMPTY_FIT_HALF_SIZE);
    }
    /// Frame's last step: centre the view on the box `lo`..`hi` and back
    /// off until it fits.
    fn fit_view_to(&mut self, lo: DVec3, hi: DVec3) {
        self.camera.target = (lo + hi) * 0.5;
        let r = self.viewport_rect;
        // FK-2: in Camera view the box fits the render picture, at the
        // camera's own lens, rather than the whole view.
        let picture = (self.camera.through && r.is_finite() && r.is_positive())
            .then(|| self.camera_view_picture(r))
            .flatten();
        let fit = picture.unwrap_or(r);
        let (w, h) = if fit.is_finite() && fit.is_positive() {
            (fit.width(), fit.height())
        } else {
            (1., 1.)
        };
        // fit_distance assumes the default lens; a view whose lens kept its
        // world scale through Maximise frames the same way. Camera view's
        // lens spans the whole view, the picture only part of it.
        let lens = match picture {
            Some(p) => self.camera.lens * f64::from(r.height() / p.height()) / camera::DEFAULT_LENS,
            None if self.camera.looks_through() => 1.,
            None => self.camera.lens / camera::DEFAULT_LENS,
        };
        self.camera.distance = self
            .units_preferences
            .fit_distance((hi - lo).length(), w, h)
            * lens;
        // A framed view is back at a normal distance: the fixed near clip.
        self.camera.near_depth = f64::INFINITY;
        if let Some(picture) = picture {
            // Frame the selection at the centre of the render picture,
            // which Film Offset can move away from the optical axis.
            let offset = picture.center() - r.center();
            let (_, right, up, _) = self.camera.basis();
            let metres_per_point =
                self.camera.distance / (f64::from(r.height()) * self.camera.lens);
            self.camera.target -=
                (right * f64::from(offset.x) - up * f64::from(offset.y)) * metres_per_point;
            self.write_framed_camera();
        }
    }
    fn shortcut(&self, name: &str) -> String {
        self.bindings
            .get(name)
            .filter(|s| !s.is_empty())
            .map(|s| format!("  [{}] ", input::display_chord(s)))
            .unwrap_or_default()
    }
    /// A text or number field has keyboard focus, so every app shortcut is
    /// off and its keys (M, Tab, digits...) go to the field. Any egui text
    /// edit counts, listed in `text_editors` or not, so a field drawn
    /// without registering itself can't leak its keys to the shortcuts.
    fn text_editor_focused(&self, ctx: &Context) -> bool {
        let Some(id) = ctx.memory(|m| m.focused()) else {
            return false;
        };
        self.text_editors.contains(&id) || numeric_tab::is_text_field(ctx, id)
    }
    fn has_modal(&self) -> bool {
        self.open_dialog().is_some()
    }
    /// The open modal dialog's name, if one is open (the MCP bridge names
    /// it when it refuses an edit).
    fn open_dialog(&self) -> Option<&'static str> {
        let open = [
            (self.arcade.active(), "arcade"),
            (self.choosing.is_some(), "file chooser"),
            (self.layouts.dialog.is_some(), "layout dialog"),
            (self.import_job.is_some(), "import progress"),
            (self.import_ready.is_some(), "import options"),
            (self.usd_import.is_some(), "USD import options"),
            (self.obj_import.is_some(), "OBJ import options"),
            (self.import_message.is_some(), "import message"),
            (self.file_dialog.is_some(), "file dialog"),
            (self.project_dialog.is_some(), "project dialog"),
            (self.pending.is_some(), "unsaved changes question"),
            (self.scenes.confirm_close_all, "Close All question"),
            (self.scenes.confirm_delete_children, "Delete question"),
            (
                self.scenes.confirm_last_mesh.is_some(),
                "last mesh item question",
            ),
            (self.show_bindings, "Key Bindings window"),
            (self.show_preferences, "Preferences window"),
            (self.preset_browser.asking(), "Preset Browser question"),
            (
                self.preferences_ui.confirm_reset,
                "Reset Preferences question",
            ),
            (self.recovery_asking(), "auto-save recovery question"),
            (
                self.recovery_warning.is_some(),
                "auto-save recovery warning",
            ),
            (self.mesh_cleanup.is_some(), "Mesh Cleanup dialog"),
            (self.mesh_cleanup_notice.is_some(), "Mesh Cleanup result"),
            (self.set_part.is_some(), "Set Part dialog"),
            (
                self.shading.rename_material.is_some(),
                "Rename Material dialog",
            ),
            (self.kit_manager.dialog_open(), "kit dialog"),
            (self.saving_profile(), "Save Profile Preset dialog"),
            (self.selection_set.is_some(), "Selection Set dialog"),
            (self.set_position.is_some(), "Set Position dialog"),
            (self.vertex_dialog.is_some(), "vertex dialog"),
            (self.scale_offset.is_some(), "Scale/Offset dialog"),
            (self.solid_sketch_ask.is_some(), "Solid Sketch question"),
            (self.set_material.is_some(), "Set Material dialog"),
            (self.align_notice.is_some(), "Align notice"),
            (self.file_error.is_some(), "file error"),
            (self.unify.is_some(), "Unify dialog"),
            (self.flip_it.is_some(), "Flip It dialog"),
            (self.report_bug.is_modal(), "Report Bug or Idea dialog"),
            (self.unify_count.is_some(), "Unify result"),
            (self.preset_dialog.is_some(), "preset dialog"),
            (self.subdivide_ui.open(), "Subdivide dialog"),
            (self.detriangulate.is_some(), "Detriangulate dialog"),
            (self.curves_color.is_some(), "Set Curves Color dialog"),
            (self.cut_dialog.is_some(), "Dicer dialog"),
            (self.curve_dialog.is_some(), "curve dialog"),
            (self.relax_mesh.is_some(), "Relax Mesh dialog"),
            (self.select_dialog.is_some(), "selection tool dialog"),
            (self.kit_dialog.is_some(), "kit dialog"),
            (
                self.env_preset_dialog.is_some(),
                "Save Environment Preset dialog",
            ),
            (self.remesh.is_some(), "Remesh dialog"),
            (self.remesh_job.is_some(), "Remesh progress"),
            (self.kit_import_ask.is_some(), "kit import options dialog"),
            (self.kit_import_job.is_some(), "kit import progress"),
            (self.lwo_bake_job.is_some(), "LWO material bake progress"),
            (self.uv_dialog.is_some(), "UV dialog"),
            (self.bake_dialog.is_some(), "bake dialog"),
            (self.painting_dialog_open(), "painting dialog"),
            (self.boolean.is_some(), "Boolean dialog"),
            (self.boolean_notice.is_some(), "Boolean notice"),
            (self.drill.is_some(), "Drill dialog"),
            // Astra P8-003: it was missing, so a queued Open could run
            // under it and the answer delete same-numbered layers there.
            (
                self.shading.confirm_delete.is_some(),
                "shader Delete question",
            ),
            // Last: it waits until every dialog above is closed.
            (self.update_dialog_open(), update_check_ui::DIALOG_NAME),
        ];
        open.into_iter().find(|(on, _)| *on).map(|(_, name)| name)
    }
    fn editor_input_allowed(&self, ctx: &Context) -> bool {
        !self.modal_owned_input
            && !self.menu_owned_input
            && !self.has_modal()
            && !egui::Popup::is_any_open(ctx)
    }
    fn begin_input(&mut self, ctx: &Context) {
        self.cancel_dot_drag(ctx);
        // Keys and hints follow the current layout's key context (LAY-20).
        self.sync_layout_keys();
        // G13: follow the custom modifier keys held down.
        // The Input Map records with its draft's modifiers.
        crate::input_devices::custom_modifiers::set_designated(if self.show_bindings {
            &self.input_map_ui.modifiers_draft
        } else {
            &self.global_keys.modifiers
        });
        ctx.input(|i| crate::input_devices::custom_modifiers::note_events(&i.events));
        // UIC-51: a Tab taken from a numeric field moves focus before
        // anything draws, so the old field accepts and the new one opens.
        numeric_tab::begin_pass(ctx);
        self.release_idle_field_over_view(ctx);
        self.accept_item_field_on_press(ctx);
        self.drop_key_in_tool_field(ctx);
        self.drop_paint_keys(ctx);
        self.drop_uv_brush_keys(ctx);
        self.frame_status = self.status.clone();
        self.frame_action = false;
        self.menu_owned_input = native_menu::tracking()
            || self.pie.is_some()
            || egui::Popup::is_any_open(ctx)
            || self.corner.properties.owns_input();
        self.modal_owned_input = self.has_modal();
        self.arcade.show(ctx);
        self.editor_owned_input = self.text_editor_focused(ctx)
            || self.escape_left_a_field(ctx)
            || self.menu_owned_input
            || self.modal_owned_input;
        let scene_focus_rect = self
            .scene_focus_tab
            .and_then(|kind| self.visible_scene_lists.get(&kind).copied())
            .unwrap_or(self.scene_rect);
        if ctx.memory(|m|m.has_focus(Id::new("scene-list-focus"))) && ctx.input(|i| i.events.iter().any(|e| matches!(e,Event::PointerButton{pos,pressed:true,..} if !scene_focus_rect.contains(*pos)))) {
            ctx.memory_mut(|m|m.surrender_focus(Id::new("scene-list-focus")));
        }
        self.layout_owned_input = self.layout_input(ctx);
        self.resize_line_hot = std::mem::take(&mut self.resize_line_hot_now);
        self.button_variants.update(ctx);
    }
    /// SDV-02: when no text field has focus and Tab (with its modifiers) is
    /// bound in the input map, Tab is a shortcut, not egui focus travel. A
    /// focused value field keeps Tab.
    fn hold_bound_tab(&mut self, ctx: &Context, input: &mut RawInput) {
        if self.text_editor_focused(ctx)
            || self.has_modal()
            || egui::Popup::is_any_open(ctx)
            || native_menu::tracking()
        {
            return;
        }
        let bound = |mods: &Modifiers| {
            self.bindings
                .values()
                .any(|b| input::matches_chord(b, Key::Tab, *mods))
        };
        let mut held = Vec::new();
        input.events.retain(|event| match event {
            Event::Key {
                key: Key::Tab,
                modifiers,
                pressed,
                ..
            } if bound(modifiers) => {
                if *pressed {
                    held.push(event.clone());
                }
                false
            }
            _ => true,
        });
        self.held_tab.extend(held);
    }
    fn finish_keyboard_input(&mut self, ctx: &Context) {
        self.keyboard(ctx);
        // Shortcuts can activate another tool, so settle the UV brush after them.
        self.keep_uv_brush_exclusive();
    }

    fn keyboard(&mut self, ctx: &Context) {
        // MN-02: a held tool key's release, before anything can return.
        self.key_hold_frame(ctx);
        let held_tab = std::mem::take(&mut self.held_tab);
        // The quick layout switcher owns the keys while it is open (UIC-18).
        if self.switcher_input(ctx, &held_tab) {
            return;
        }
        // An open pie menu owns the keys and clicks.
        if self.pie_input(ctx) {
            return;
        }
        // DA-6: Esc during a drop drag ends it without a change.
        if self.drop_drag.is_some()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.cancel_drop();
            ctx.request_repaint();
            return;
        }
        // Escape during a Weld drag cancels just that drag (nothing has
        // changed yet) and leaves Weld armed for another.
        if self.weld_drag.is_some()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.weld_drag = None;
            self.status = "Weld drag cancelled".into();
            ctx.request_repaint();
            return;
        }
        if self.navigation.is_some() {
            return;
        }
        // Pie keys open over any popup (closing it), so they come first.
        if self.pie_keys(ctx) {
            return;
        }
        if self.modal_owned_input || self.menu_owned_input || self.has_modal() {
            return;
        }
        // Next/Previous Tool Tab, also with a field focused (tool_tab_cycle.rs).
        self.tool_tab_keys(ctx);
        if let Some(action) = ctx.input(|i| input::file_shortcut(&i.events)) {
            match action {
                input::FileShortcut::Save => {
                    if self.file_dialog.is_none() && self.pending.is_none() {
                        self.save_current();
                    }
                }
                // #88: the Mac's standard File chords; File > New, Open… and
                // Save As… run the same lines.
                input::FileShortcut::New => self.execute("scene.new"),
                input::FileShortcut::Open => self.execute("scene.open"),
                input::FileShortcut::SaveAs => self.execute("scene.saveAs"),
                input::FileShortcut::Close => self.request_file(FileAction::CloseScene),
                input::FileShortcut::CloseAll => self.request_close_all(),
            }
            ctx.request_repaint();
            return;
        }
        if self.show_diagnostics
            || self.show_about
            || self.layout_owned_input
            || self.menu_owned_input
            || self.editor_owned_input
            || egui::Popup::is_any_open(ctx)
            || self.text_editor_focused(ctx)
            || self.file_dialog.is_some()
            || self.pending.is_some()
            || self.show_bindings
            || self.recovery.is_some()
            || self.recovery_warning.is_some()
        {
            return;
        }
        if self.tool_keys(ctx) {
            return;
        }
        self.run_key_commands(ctx, &held_tab);
    }
    /// Keys a tool or widget owns before the input map: Image Ink's
    /// widget, item walking, the Esc clears and drops, Q to drop a Draw
    /// tool, Create utility or sculpt brush, and Mini Properties. True when
    /// one of them took the key.
    fn tool_keys(&mut self, ctx: &Context) -> bool {
        // PNT-171: E/R/D/F size and turn Image Ink's widget while it shows.
        if self.ink_widget_keys(ctx) {
            ctx.request_repaint();
            return true;
        }
        // CP-A04: arrow keys walk between items in Item mode.
        if self.pick_walk_key(ctx) {
            ctx.request_repaint();
            return true;
        }
        // SPEC-BACKGROUND-CONSTRAINT: Esc over a view with no tool edit in
        // progress gets rid of the background constraint.
        if self.escape_clears_background_constraint()
            && ctx
                .pointer_hover_pos()
                .is_some_and(|p| self.viewport_rect.contains(p))
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.toggle_background_constraint();
            ctx.request_repaint();
            return true;
        }
        // FO-02: Esc over a view with no tool edit in progress clears the
        // falloff.
        if self.escape_clears_falloff()
            && ctx
                .pointer_hover_pos()
                .is_some_and(|p| self.viewport_rect.contains(p))
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.run(Command::SpatialFalloff(None));
            self.status = "Falloff cleared".into();
            ctx.request_repaint();
            return true;
        }
        let i2_escape_owner = self.i2_escape_owner();
        // Create's points are a scratch preview: Escape over the viewport
        // cancels them, as its panel says ("Esc cancels").
        let create_escape_owner = self
            .editor
            .session
            .live
            .as_ref()
            .is_some_and(|l| l.tool == Tool::VertexCreate);
        if (i2_escape_owner || self.vertex_weld || create_escape_owner)
            && ctx
                .pointer_hover_pos()
                .is_some_and(|p| self.viewport_rect.contains(p))
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.run(if create_escape_owner {
                Command::Cancel
            } else {
                Command::Drop
            });
            ctx.request_repaint();
            return true;
        }
        // CV-01/02/04: Q (the Drop binding) and Esc drop a Draw tool, a
        // Create utility or a sculpt brush like other tools (Space did that
        // before CV-03): the curve stays, the tool goes. Esc only over the
        // viewport, as for Weld, so panels keep theirs.
        if self.draw.is_some() || self.utility.is_some() || self.sculpt.brush.is_some() {
            let drop_chord = self.bindings.get("Drop").cloned().unwrap_or_default();
            let over_view = ctx
                .pointer_hover_pos()
                .is_some_and(|p| self.viewport_rect.contains(p));
            let hit = ctx.input(|i| {
                i.events.iter().find_map(|event| match event {
                    Event::Key {
                        key,
                        pressed: true,
                        repeat: false,
                        modifiers,
                        ..
                    } if input::matches_chord(&drop_chord, *key, *modifiers)
                        || (over_view && *key == Key::Escape && modifiers.is_none()) =>
                    {
                        Some((*modifiers, *key))
                    }
                    _ => None,
                })
            });
            if let Some((modifiers, key)) = hit {
                ctx.input_mut(|i| i.consume_key(modifiers, key));
                if self.utility.is_some() {
                    self.drop_utility();
                } else if self.sculpt.brush.is_some() {
                    self.drop_sculpt();
                } else {
                    self.drop_draw();
                }
                ctx.request_repaint();
                return true;
            }
        }
        // CV-03 / MP-01 / UIC-66: the Mini Properties key (Space by default,
        // remappable) opens it at the pointer; the same key again closes it.
        let mini_chord = self
            .bindings
            .get(mini_properties::ACTION)
            .cloned()
            .unwrap_or_default();
        let mini_hit = ctx.input(|i| {
            i.events.iter().find_map(|event| match event {
                Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } if input::matches_chord(&mini_chord, *key, *modifiers) => {
                    Some((*modifiers, *key))
                }
                _ => None,
            })
        });
        if let Some((modifiers, key)) = mini_hit
            && ctx.input_mut(|i| i.consume_key(modifiers, key))
        {
            self.mini_properties_anchor = ctx.pointer_hover_pos();
            self.execute(mini_properties::SPACE_LINE);
            ctx.request_repaint();
            return true;
        }
        false
    }
    /// Runs the commands the input map binds to this frame's key presses
    /// (and the window's Cut/Copy/Paste events), with `held_tab`'s
    /// replayed Tab presses.
    fn run_key_commands(&mut self, ctx: &Context, held_tab: &[Event]) {
        let mut commands = Vec::new();
        // Which key ran each command, for key toggles (MN-02).
        let mut command_keys: Vec<(String, Key)> = Vec::new();
        let mut conflict = false;
        let mut missing_physical = false;
        let scope = self.key_scope(ctx);
        use input_devices::key_dispatch::KeyPress;
        let mut numbers = self.native_numbers.iter();
        ctx.input(|i| {
            for event in i.events.iter().chain(held_tab) {
                if let Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } = event
                {
                    let digit = input::physical_digit(*key);
                    let location = input::key_location(
                        digit,
                        digit.and_then(|digit| {
                            numbers
                                .find(|n| n.digit == digit && n.pressed)
                                .map(|n| n.keypad)
                        }),
                    );
                    missing_physical |= digit.is_some() && location.is_none();
                    let press = KeyPress {
                        key: *key,
                        modifiers: *modifiers,
                        digit: digit.is_some(),
                        location,
                    };
                    let event_commands = self.key_event_commands(&scope, press);
                    conflict |= event_commands.len() > 1;
                    if event_commands.len() == 1 {
                        command_keys.push((event_commands[0].clone(), *key));
                        commands.extend(event_commands);
                    }
                }
            }
        });
        if missing_physical {
            self.status="Physical main/keypad identity unavailable for this digit; use labeled mode/view controls".into();
        }
        if conflict {
            self.status =
                "Input map conflict: assign unique keys before invoking this shortcut".into();
            return;
        }
        // The window turns Cmd+X/C/V into Cut/Copy/Paste events, which may
        // come instead of (or as well as) the key: run each once.
        ctx.input(|i| {
            for event in &i.events {
                let action = match event {
                    Event::Cut => "Cut Selection",
                    Event::Copy => "Copy Selection",
                    Event::Paste(_) => "Paste Selection",
                    _ => continue,
                };
                if self.bindings.get(action).is_some_and(|b| !b.is_empty()) {
                    commands.push(action.into());
                }
            }
        });
        let mut seen = std::collections::BTreeSet::new();
        commands.retain(|c| {
            !matches!(
                c.as_str(),
                "Cut Selection" | "Copy Selection" | "Paste Selection"
            ) || seen.insert(c.clone())
        });
        // #133: over a panel's channel rows, Copy and Paste take the
        // selected channels' values instead of the geometry.
        if crate::form::rows::pointer_over_channels(ctx) {
            for c in &mut commands {
                match c.as_str() {
                    "Copy Selection" if !self.editor.anim.selected_channels.is_empty() => {
                        *c = "operandi.channel.copy".into();
                    }
                    "Paste Selection" if !self.editor.anim.channel_clipboard.is_empty() => {
                        *c = "operandi.channel.paste".into();
                    }
                    _ => {}
                }
            }
        }
        for c in commands {
            if scope.pointer_over_view && viewport_buttons::hovered_view_action(&c) {
                self.activate_view(scope.hovered_view);
            }
            let before = self.editor.session.active_task();
            self.execute_from(operandi_core::Source::Key, &c);
            if let Some(&(_, key)) = command_keys.iter().find(|(a, _)| *a == c) {
                self.note_key_hold(key, before);
            }
            ctx.request_repaint();
        }
    }
    /// Runs a line from a button, menu or pie (the source the drawing code
    /// set, `CommandHistory::ui_source`) and records it (UIC-224).
    fn execute(&mut self, text: &str) {
        // Pick to Add takes a clicked button's line instead (LAY-82); it
        // reads no names, so it isn't one of the sub-parsers.
        let picked = self.workbench_take_pick(text);
        if picked {
            return;
        }
        self.execute_from(self.history.ui_source, text);
    }
    /// Runs one line, unrecorded: `execute_from` records around it.
    fn execute_line(&mut self, text: &str) {
        // The kit commands this app has on, for the lines that run on the
        // editor alone (scenes replace the editor).
        self.share_kit_commands();
        // Deprecated command, tool and argument names become the current
        // ones here, so menus, pie entries, saved bindings and typed lines
        // all reach the parsers below under one name (command_names.rs).
        let rewritten =
            match operandi_core::command_names::rewrite(text, self.editor.scene.selection.mode) {
                Ok(r) => r,
                Err(e) => {
                    self.last_failure = Some(e.clone());
                    self.status = e;
                    return;
                }
            };
        for (old, new) in &rewritten.renamed {
            if let Some(note) = operandi_core::command_names::first_deprecation(old, new) {
                log_ring::log_line!("{note}");
            }
        }
        let text = rewritten.text.as_str();
        // A Modo-named command the parser knows by its phrase (UIC-165):
        // `app.undo` runs as `Undo` (command_registry::parser_spelling).
        let spelled;
        let text = match operandi_core::command_registry::parser_spelling(text) {
            Some(Ok(line)) => {
                spelled = line;
                spelled.as_str()
            }
            Some(Err(e)) => {
                self.last_failure = Some(e.clone());
                self.status = e;
                return;
            }
            None => text,
        };
        // A registry command with a handler (command_handlers.rs). Lines no
        // handler takes yet go through the older parsers below.
        if self.run_registered(text) {
            return;
        }
        if self.kit_python_command(text) {
            return;
        }
        if self.sculpt_execute(text) {
            return;
        }
        if self.canonical_command(text) {
            return;
        }
        if let Some(payload) = text.trim().strip_prefix("pen ") {
            match PenInput::parse(payload) {
                Ok(input) => self.run(Command::Pen(input)),
                Err(error) => self.status = error,
            }
            return;
        }
        let lowered = text.trim().to_lowercase();
        if let Some(rest) = lowered
            .strip_prefix("smooth shift ")
            .or_else(|| lowered.strip_prefix("thicken "))
            && let Some((name, value)) = rest.split_once(' ')
            && [
                "offset",
                "scale",
                "angle",
                "thicken",
                "sharp",
                "angle_weight",
                "both_sides",
            ]
            .contains(&name)
        {
            if !self.confirm_fields() {
                return;
            }
            let Some(l) = self
                .editor
                .session
                .live
                .as_ref()
                .filter(|l| l.tool.is_smooth_shift())
            else {
                self.status = "Activate Smooth Shift or Thicken first".into();
                return;
            };
            let mut p = l.params.smooth_shift;
            let result = (|| -> Result<()> {
                match name {
                    "offset" => {
                        p.offset = numeric::parse_quantity(value, numeric::Quantity::Distance)?
                    }
                    "scale" => {
                        p.scale = numeric::parse_quantity(value, numeric::Quantity::Percent)? / 100.
                    }
                    "angle" => p.angle = numeric::parse_quantity(value, numeric::Quantity::Angle)?,
                    _ => {
                        let b = match value {
                            "true" | "on" | "1" => true,
                            "false" | "off" | "0" => false,
                            _ => return Err("Use true/on/1 or false/off/0".into()),
                        };
                        match name {
                            "thicken" => p.thicken = b,
                            "sharp" => p.sharp = b,
                            "angle_weight" => p.angle_weight = b,
                            _ => p.both_sides = b,
                        }
                    }
                }
                self.editor.dispatch(Command::ConfigureSmoothShift(p))
            })();
            match result {
                Ok(()) => {
                    self.clear_fields();
                    self.status = "Ready".into();
                }
                Err(e) => self.status = e,
            }
            return;
        }

        // "Open Render Window" is its own phrase: the registry's longest
        // name decides (it used to open a file of that name in lower case).
        if let Some(path) = strip_prefix_ignoring_case(text.trim(), "open ")
            .or_else(|| strip_prefix_ignoring_case(text.trim(), "scene.open "))
            .map(|p| {
                let p = p.trim();
                strip_prefix_ignoring_case(p, "filename:").unwrap_or(p)
            })
            && operandi_core::command_registry::find_line(text)
                .is_some_and(|(e, _)| e.name == "scene.open")
        {
            self.request_open_path(PathBuf::from(path.trim()));
            return;
        }
        if let Some(value) = strip_prefix_ignoring_case(text.trim(), "spike strength ") {
            match numeric::parse_quantity(value, numeric::Quantity::Scalar) {
                Ok(value) => {
                    self.run(Command::ConfigureSpike(value));
                    if self.editor.session.spike.is_some() {
                        self.sync_numeric_value(
                            "spi_strength",
                            self.editor.session.spike.as_ref().unwrap().requested,
                            "",
                        );
                    }
                }
                Err(error) => self.status = error,
            }
            return;
        }
        if text.trim().to_lowercase().starts_with("select set ") {
            self.run(Command::SelectPolygonSet(text.trim()[11..].to_owned()));
            return;
        }
        if self.execute_bridge_parameter(text) {
            return;
        }
        if self.execute_pie_command(&lowered) {
            return;
        }
        // Commands that run without a window (command_exec), typed.
        if self.headless_command(text) {
            return;
        }
        self.last_failure = Some("Unknown command".into());
        self.status = "Unknown command. Use Cube, Sphere, Cylinder, Bevel, Extrude, Move, Rotate, Scale, Drop, Cancel, Undo, Redo, New Mesh or Frame All".into();
    }
}
/// `text` after `prefix`, which matches in any case like the other phrases.
fn strip_prefix_ignoring_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    text.get(..prefix.len())
        .filter(|head| head.eq_ignore_ascii_case(prefix))
        .map(|_| &text[prefix.len()..])
}
impl Operandi {
    /// Saves panel section folds after one changed (UIC-107).
    fn save_section_folds(&mut self) {
        if !form::rows::take_folds_dirty() {
            return;
        }
        let mut state = self.dialog_memory.panel(form::rows::FOLDS);
        state.folded = form::rows::folds();
        self.dialog_memory.set_panel(form::rows::FOLDS, state);
        if let Err(error) = self
            .dialog_memory
            .save(&self.environment.paths().dialog_values())
        {
            self.status = format!("Could not keep the panel's folds: {error}");
        }
    }
    fn compose(&mut self, ctx: &Context) {
        self.shading.file_drop = None;
        // A Preferences colour change reaches every widget from this frame on.
        theme::refresh(ctx);
        // Tool values a drag changed are recorded before its release lands
        // (Command History, CMD-14); again after the panels drew.
        self.history_frame(ctx, true);
        self.dot_frame_begin();
        self.workbench_frame_begin(ctx);
        self.form_editor_frame_begin(ctx);
        self.tick_view_motion(ctx);
        self.tick_space_mouse(ctx);
        // Decided once per frame: the dock tree is out of `views` while it
        // draws, so panels drawn inside it can't ask the tree themselves.
        self.layouts.message_line_here = self.message_line_in_tool_properties();
        // Playback, the rows' key requests and frame jobs (anim_ui.rs).
        self.anim_frame(ctx);
        // A running script's calls and the Script Console (python_ui.rs).
        self.python_frame(ctx);
        self.kit_worker_frame(ctx);
        // Alt+Tab / Alt+Shift+Tab presses the raw-input hook kept.
        self.tool_set_cycle_keys(ctx);
        self.toolbar(ctx);
        self.timeline_panel(ctx);
        // The workbench row along the top, when shown (LAY-82).
        self.workbench_top_bar(ctx);
        self.dock_work_area(ctx);
        // Rebuild hit regions from panels drawn this frame, in tree order.
        self.toolbox_rects.clear();
        self.form_rects.clear();
        self.tool_divider_rect = Rect::NOTHING;
        self.scene_divider_rect = Rect::NOTHING;
        self.scene_rect = Rect::NOTHING;
        self.visible_scene_lists.clear();
        self.sidebars(ctx);
        self.viewport(ctx);
        self.autosave_frame(ctx);
        self.floating_windows(ctx);
        self.side_copy_windows(ctx);
        self.palettes_frame(ctx);
        self.finish_kit_widget_frame();
        self.dot_requests();
        self.close_panel_requests();
        self.zone_requests();
        self.render_window(ctx);
        self.image_preview_window(ctx);
        self.node_view_frame();
        self.schematic_extra_windows(ctx);
        self.preview_window(ctx);
        self.snapping_window(ctx);
        self.mesh_constraint_window(ctx);
        self.sync_mesh_constraint();
        self.snaps_window(ctx);
        self.absolute_window(ctx);
        self.preset_browser_frame(ctx);
        self.update_snap_hold(ctx);
        let mut overlay_rects = Vec::new();
        if self.surface_mini_properties
            && self
                .editor
                .session
                .live
                .as_ref()
                .is_some_and(|l| l.tool.is_smooth_shift())
        {
            let mut open = true;
            let shown = Window::new("Smooth Shift · Mini Properties")
                .id(Id::new("surface-mini"))
                .open(&mut open)
                .default_width(300.)
                .show(ctx, |ui| {
                    crate::form::rows::scope(ui, "smooth-shift-mini", |ui| {
                        self.tool_panel::<smooth_shift_panel::SurfaceFields>(ui)
                    })
                });
            overlay_rects.extend(shown.map(|s| s.response.rect));
            self.surface_mini_properties = open;
        }
        overlay_rects.extend(self.channel_panel(ctx));
        overlay_rects.extend(self.mini_properties_window(ctx));
        overlay_rects.extend(self.space_offer_ui(ctx));
        overlay_rects.extend(self.panel_popover_frame(ctx));
        self.overlay_rects = overlay_rects;
        self.workspace_dialogs(ctx);
        self.backdrop_clip_chooser(ctx);
        self.gradient_editor_window(ctx);
        self.text_editor_window(ctx);
        self.about_window(ctx);
        self.project_dialog_window(ctx);
        self.dialogs(ctx);
        self.mesh_cleanup_dialog(ctx);
        self.set_part_dialog(ctx);
        self.rename_material_dialog(ctx);
        self.kit_manager_dialogs(ctx);
        self.save_profile_dialog(ctx);
        self.selection_set_dialog(ctx);
        // The Channels panel's and Properties tab's user channel dialogs.
        self.channels_list_user_dialog(ctx);
        self.preset_dialog_window(ctx);
        self.set_position_dialog(ctx);
        self.vertex_dialog_window(ctx);
        self.set_material_dialog(ctx);
        self.align_notice_dialog(ctx);
        self.file_error_dialog(ctx);
        self.unify_dialog(ctx);
        self.usd_import_dialog(ctx);
        self.obj_import_dialog(ctx);
        self.flip_it_dialog(ctx);
        self.report_bug_frame(ctx);
        self.update_check_dialogs(ctx);
        self.subdivide_dialogs(ctx);
        self.detriangulate_dialog(ctx);
        self.curves_color_dialog(ctx);
        self.cut_dialog_frame(ctx);
        self.curve_dialog_frame(ctx);
        self.relax_mesh_dialog(ctx);
        self.select_tools_dialog(ctx);
        self.kit_dialogs(ctx);
        self.environment_preset_dialog(ctx);
        self.environment_drop_menu(ctx);
        self.remesh_dialogs(ctx);
        self.kit_import_dialogs(ctx);
        self.lwo_bake_progress(ctx);
        self.uv_dialogs(ctx);
        self.bake_dialogs(ctx);
        self.painting_frame(ctx);
        self.boolean_dialog(ctx);
        self.drill_dialog(ctx);
        self.save_subdivide_settings();
        self.save_sculpt_settings();
        self.scale_offset_dialog(ctx);
        self.solid_sketch_dialog(ctx);
        self.preferences_window(ctx);
        self.reset_preferences_dialog(ctx);
        self.watch_gpu_memory();
        self.wake_for_gpu_memory(ctx);
        self.layout_cursor(ctx);
        self.pie_window(ctx);
        self.workbench_frame_end(ctx);
        self.route_os_file_drop(ctx, self.shading.file_drop);
        self.history_frame(ctx, false);
        self.help_mode_after_compose(ctx);
        // What this frame opened of a Static Mesh to build or read it goes
        // back to its packed form (static_mesh.rs, HS-11). Undo steps share
        // the item list, so the copies a read opened are shed from all of
        // them first; packing through the shared list would copy it and
        // leave the steps holding the open meshes.
        self.editor.shed_open_copies();
        self.editor.scene.pack_static();
        // Big meshes' picking parts, built ahead while nothing changes.
        self.warm_picking(ctx);
    }
}
impl Operandi {
    /// Sends the main window title to the OS, only when it changed. Every
    /// viewport command makes egui draw another frame, so sending it each
    /// frame kept the app redrawing at the display's full rate (120 fps on
    /// ProMotion) with nothing happening, called NSWindow setTitle every
    /// frame, and kept the main thread waiting on the display, which on a
    /// tester's Mac delayed every click (2026-11-12).
    fn sync_window_title(&mut self, ctx: &Context) {
        let title = format!(
            "{}{} — {}{}{}",
            bug_report::titled(self.environment.title()),
            self.project
                .as_ref()
                .map(|p| format!(" — {}", p.name()))
                .unwrap_or_default(),
            self.path
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or("Untitled".into()),
            if self.dirty() { " *" } else { "" },
            self.mcp_title()
        );
        if title != self.window_title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }
    }
}

impl eframe::App for Operandi {
    fn on_exit(&mut self) {
        self.main_window
            .save(&self.environment.paths().main_window());
        // A quit during a camera drag keeps the view (persist_layout waits
        // for the drag to end).
        self.persist_layout_on_exit();
        // TLM-08: the tools' last values, even with a tool still open.
        self.sync_tool_memory();
        self.save_tool_memory();
        self.sync_tool_presets();
        self.autosave_quit();
        // Last, with everything saved: the scenes need not be freed one
        // polygon at a time (background_drop.rs, review B5).
        self.forget_scenes_on_quit();
        // A downloaded update installs once this process has ended
        // (update_install.rs); everything above is saved by now.
        self.install_update_on_exit();
        files::out_of_memory::disarm();
    }
    fn raw_input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        self.input_preferences.options.adjust_input(input);
        // Help mode's click and Esc reach no control (help_mode.rs).
        self.help_mode_take_input(input);
        // A drop-down's press-drag pick lands as a click (dropdown.rs).
        controls::dropdown::take_input(ctx, input);
        // A numeric field's Tab moves to the next field (UIC-51); only the
        // rest may become a bound Tab shortcut.
        numeric_tab::take_tab(ctx, input);
        // Ctrl+Tab / Ctrl+Shift+Tab page the tool tabs (tool_tab_cycle.rs).
        self.take_tool_tab_keys(ctx, input);
        // Alt+Tab / Alt+Shift+Tab switch tool sets (tool_set_cycle.rs).
        self.take_tool_set_keys(ctx, input);
        self.hold_bound_tab(ctx, input);
        // The drag benchmark's scripted pointer events.
        if let Some(bench) = &mut self.drag_bench {
            input.events.append(&mut bench.events);
        }
        // The MCP bridge's pointer_stroke (mcp_pointer.rs).
        self.mcp_take_stroke_input(input);
        // Puck buttons press their shortcuts as keys (space_mouse/buttons.rs).
        self.space_mouse_take_events(&mut input.events);
        self.native_numbers = native::take_numbers();
        // Input > Pen Tablet: the curve is applied where samples arrive.
        tablet::set_curve(self.input_preferences.pen_pressure_curve);
        // Windows and Linux pens (macOS records them in native.rs).
        #[cfg(not(target_os = "macos"))]
        crate::input_devices::pen_feed::feed(&input.events);
        self.space_mouse_take_numbers();
        self.input_preferences.options.keypad_enter_to_tab(
            &mut input.events,
            native::take_keypad_enters(),
            &mut self.keypad_enter_held,
        );
        let allowed = !self.text_editor_focused(ctx)
            && !self.has_modal()
            && !egui::Popup::is_any_open(ctx)
            && !native_menu::tracking();
        for number in &self.native_numbers {
            if number.digit == 8 && !number.keypad {
                self.lasso_partial_held = number.pressed && allowed;
            }
        }
        if input
            .events
            .iter()
            .any(|event| matches!(event, Event::WindowFocused(false)))
        {
            self.lasso_partial_held = false;
        }
    }
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        // A graphics driver reset: keep the work and restart (gpu_reset.rs).
        self.restart_after_gpu_reset();
        self.frame_stats.begin();
        self.frame_ctx = Some(ctx.clone());
        self.update_floating_level(ctx);
        if let Some(text) = self.copy_next.take() {
            ctx.copy_text(text);
        }
        // Mesh Stacks evaluate on worker threads in the app (SAFE-02); a
        // finished result repaints.
        self.editor.mesh_stack.ensure_background(|| {
            let ctx = ctx.clone();
            std::sync::Arc::new(move || ctx.request_repaint())
        });
        // #980: a drag lets a slow stack's running evaluation land (live),
        // or holds every stack until the mouse-up with Defer Mesh Stacks
        // During Interaction.
        self.editor
            .mesh_stack
            .set_interaction(operandi_core::mesh_stack::Interaction {
                dragging: ctx.input(|i| i.pointer.any_down()),
                defer: self.mesh_items_preferences.defer_mesh_stacks,
            });
        // MSS-32: a selection made on a stack's geometry is cleared once a
        // background result shows its level changed.
        self.editor.settle_stack_selection();
        if let Some(note) = self.editor.stack_selection_note.take() {
            self.status = note;
        }
        // Interface Scale (ui_preferences.rs) before anything is laid out.
        ui_preferences::sync_zoom(ctx);
        crate::settings::scale_change::forget_area_sizes_on_scale_change(ctx);
        let zoom = ctx.zoom_factor();
        ctx.input(|i| self.main_window.observe_zoomed(i.viewport(), zoom));
        colour_field::begin_frame();
        // Selection Fill Opacity / Selection Style for every view's drawing.
        theme::set_selection_fill(self.selection_preferences.fill_percent());
        self.sync_tag_shader_selection();
        self.strip_pick.sync(&self.editor.scene);
        self.take_picker_color_units();
        self.poll_import();
        self.poll_choice(ctx);
        self.flush_copy_notes();
        self.serve_mcp(ctx);
        self.poll_render(ctx);
        self.sync_render_card();
        self.poll_preview(ctx);
        self.notice_changed_references();
        // VDB Volumes read in the background: draw them once ready.
        if self.volumes.poll() {
            ctx.request_repaint();
        }
        if self.volumes.loading() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        // Gaussian Splats too; their background sorts land a frame or two
        // later, so keep drawing while any are shown.
        if self.splat_clouds.poll() {
            ctx.request_repaint();
        }
        if self.splat_clouds.loading() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        self.remember_action_context();
        self.sync_tool_memory();
        self.sync_tool_presets();
        self.remember_component_mode();
        self.settle_topology_pen();
        self.apply_render_preferences();
        self.document_opens.extend(open_documents::take());
        self.open_next_document();
        self.begin_input(ctx);
        if (native::take_quit() || ctx.input(|i| i.viewport().close_requested()))
            && !self.allow_close
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            // Changed images are listed first (PNT-34), in every scene.
            self.begin_quit();
        }
        if self.allow_close {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if let Some(error) = native_menu::take_error() {
            self.status = error;
        }
        let actions = native_menu::take_actions();
        if !actions.is_empty() {
            for action in actions {
                self.menu_action(ctx, action);
            }
            // The native menu owns activation input for this frame, so Return,
            // digit navigation or a released accelerator cannot also model.
            self.menu_owned_input = true;
            self.editor_owned_input = true;
            self.lasso_partial_held = false;
        }
        self.compose(ctx);
        self.settle_curve_previews(ctx);
        self.save_section_folds();
        self.mcp_after_compose();
        if let Some(status) = self.crash_prompt.ui(ctx) {
            self.status = status;
        }
        self.keep_utility_exclusive();
        self.keep_sculpt_exclusive();
        self.keep_paint_exclusive();
        self.keep_draw_valid();
        self.sync_symmetry_notice();
        // What the last Reset or Freeze skipped (locked items, animated
        // channels), however it was run.
        if let Some(note) = self.editor.transform_note.take() {
            self.status = note;
        }
        // The meshes a several-mesh tool left as they were, and why.
        if let Some(note) = self.editor.skipped_meshes_note.take() {
            self.status = note;
        }
        self.finish_keyboard_input(ctx);
        native_menu::sync(
            self.menu_model(ctx),
            input::preferences_key_equivalent(
                self.bindings
                    .get(app_menu::PREFERENCES_LINE)
                    .map(String::as_str),
            ),
        );
        self.persist_layout(ctx);
        self.journal_when_due(ctx);
        identity_audit::capture(self, ctx);
        self.sync_window_title(ctx);
        log_ring::note_status(&self.status);
        follow_input(ctx);
        self.end_frame(ctx);
        // After the first frame, so the window is up before any prompt.
        self.launch_update_check(ctx);
        graphics::memory_readout::note_start();
        files::startup_failure::mark_started();
        bug_report::test_crash_after_first_frame();
    }
}
/// A frame that had a click, a key or typed text asks for one more.
/// Much of what input does lands after the panels that show it were drawn
/// (shortcuts run in `keyboard` after `compose`, a viewport click changes
/// the selection after the item list drew), and an idle app draws only on
/// input: without the extra frame a click showed only on the next mouse
/// move, a small delay on every click (Leo, 2026-12-01). The next frame
/// has no input, so the app comes to rest after it.
pub(crate) fn follow_input(ctx: &Context) {
    let acted = ctx.input(|i| {
        i.events.iter().any(|e| {
            matches!(
                e,
                Event::PointerButton { .. }
                    | Event::Key { .. }
                    | Event::Text(_)
                    | Event::Paste(_)
                    | Event::MouseWheel { .. }
            )
        })
    });
    if acted {
        ctx.request_repaint();
    }
}

/// Scene equality for unsaved-changes and recovery checks, which run
/// several times a frame. A mesh counts as unchanged only when it is the
/// same shared allocation: comparing a large mesh's contents polygon by
/// polygon every frame cost an imported scene (whose baseline holds an
/// equal but separate copy) a large part of each frame. An equal copy reads
/// as changed, which only means a save is offered.
pub(crate) fn same_document(a: &Scene, b: &Scene) -> bool {
    a.items.len() == b.items.len()
        && a.items
            .iter()
            .zip(&b.items)
            .all(|(x, y)| operandi_core::Shared::same(x.mesh.shared(), y.mesh.shared()))
        && a == b
}
mod viewport;
#[cfg(test)]
#[allow(unused_imports)]
use viewport::handle_tracking_tests;
#[cfg(test)]
#[allow(unused_imports)]
use viewport::item_outline_tests;
#[cfg(test)]
#[allow(unused_imports)]
use viewport::item_rollover_tests;
#[cfg(test)]
#[allow(unused_imports)]
use viewport::meshop_handles_tests;
#[cfg(test)]
#[allow(unused_imports)]
use viewport::pick_glyphs_tests;
#[cfg(test)]
#[allow(unused_imports)]
use viewport::work_plane_tests;
/// One "does this scene need saving?" rule for the open scene and the
/// parked ones alike (Astra P8-002: a parked tab's numeric preview was
/// skipped by Quit): the scene differs from the saved one, or an Ellipsoid
/// or shape preview is waiting to be applied.
fn needs_saving(editor: &Editor, saved: &Scene, same: fn(&Scene, &Scene) -> bool) -> bool {
    !same(&editor.scene, saved)
        || editor
            .session
            .ellipsoid
            .as_ref()
            .is_some_and(|s| s.preview.is_some())
        || editor
            .session
            .shape
            .as_ref()
            .is_some_and(|s| s.preview.is_some())
}

/// The launch arguments as text, for the command-line modes below. A
/// file name that isn't valid Unicode (possible on Linux) is kept as it is
/// for opening (`AppEnvironment`) and only shown lossily
/// here; `std::env::args` would panic on it (Astra P8-007).
fn command_line_words(raw: impl Iterator<Item = std::ffi::OsString>) -> Vec<String> {
    raw.map(|a| a.to_string_lossy().into_owned()).collect()
}

/// The app's memory allocator on Windows. The system's own slows to a
/// crawl once a scene holds tens of millions of small blocks (a huge
/// mesh keeps one or more per polygon): a tester's 47-million-triangle
/// OBJ took ten minutes to become usable (2026-12-05). Measured on
/// Windows with a 25-million-triangle file: import 44 s -> 18 s, building
/// the parts for the card 255 s -> 23 s, closing the scene 19 s -> 2 s,
/// an orbit frame 61 ms -> 41 ms. macOS and Linux keep the system's (no
/// such cliff there). Each is wrapped so that running out of memory
/// leaves a note the next launch reports (files/out_of_memory.rs).
#[cfg(target_os = "windows")]
#[global_allocator]
static GLOBAL: files::out_of_memory::Watched<mimalloc::MiMalloc> =
    files::out_of_memory::Watched(mimalloc::MiMalloc);
#[cfg(not(target_os = "windows"))]
#[global_allocator]
static GLOBAL: files::out_of_memory::Watched<std::alloc::System> =
    files::out_of_memory::Watched(std::alloc::System);

fn main() -> eframe::Result {
    let args = command_line_words(std::env::args_os().skip(1));
    files::windows_console::prepare(&args);
    crate::kits::kit_worker::run_child_if_requested(&args);
    // The app is its own MCP helper (Window > Copy MCP Setup): an AI app
    // starts it with --mcp-attach, and no window opens.
    if let Some(code) = crate::commands::mcp_setup::helper_mode(&args) {
        std::process::exit(code);
    }
    if args.first().map(String::as_str) == Some("--check-bundled-python") {
        match operandi_python::check_bundled() {
            Ok(output) => print!("{output}"),
            Err(error) => {
                eprintln!("Bundled Python check failed: {error}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    // Release builds prove their bundled OpenUSD works (scripts/build-release.sh).
    if args.first().map(String::as_str) == Some("--check-bundled-usd") {
        match operandi_usd::self_check::run() {
            Ok(output) => print!("{output}"),
            Err(error) => {
                eprintln!("Bundled USD check failed: {error}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let environment = app_environment::AppEnvironment::capture();
    // Windows with the console hidden: its output goes to a log file per
    // launch, so a launch that dies early still says why (#1747).
    files::windows_console::log_to_file(environment.paths().data_root());
    log_ring::log_line!(
        "Operandi {} ({}) on {}",
        bug_report::VERSION,
        bug_report::COMMIT,
        bug_report::os_description()
    );
    // Crash files go to <data folder>/crashes (OPERANDI_DEV_DATA for QA apps).
    bug_report::install_panic_hook(environment.paths().crashes());
    // Last run's out-of-memory note becomes a crash file for the prompt.
    files::out_of_memory::arm(&environment.paths().crashes());
    // Windows: a crash in a library or driver leaves a note the same way.
    files::native_crash::arm(&environment.paths().crashes());
    // Windows: a launch that dies before its window says so in a box.
    files::startup_failure::prepare(&environment.paths().crashes());
    // Kits' min_operandi is checked against this app's version.
    operandi_core::kit_manifest::set_operandi_version(env!("CARGO_PKG_VERSION"));
    operandi_python::setup_meshops(environment.paths().data_root());
    // Bulk thumbnail re-render (PB-114 look change): no window opens.
    if args.first().map(String::as_str) == Some("--rerender-thumbnails") {
        std::process::exit(preset_thumbs::rerender_command(&args[1..]));
    }
    // The library pack's own mesh presets with rendered thumbnails.
    if args.first().map(String::as_str) == Some("--write-starter-meshes") {
        std::process::exit(preset_thumbs::write_starter_meshes_command(&args[1..]));
    }
    // Operandi's own matcap renders (matcap_render.rs): no window opens.
    if args.first().map(String::as_str) == Some("--render-matcap") {
        std::process::exit(matcap_render::command(&args[1..]));
    }
    #[cfg(feature = "qa")]
    if qa::offscreen_requested() {
        if let Err(e) = qa::offscreen(environment) {
            log_ring::log_line!("QA render failed: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    // A kit picture that took the app down last time stays hidden (#239).
    kits::kit_picture::start_guard(environment.paths().data_root());
    // The main window opens where it was last closed, unless that place is
    // on no screen now (window_state.rs).
    let saved_window = window_state::MainWindow::load(&environment.paths().main_window());
    let screens = window_state::screens(saved_window.pixels_per_point);
    let window = saved_window.placement(screens.as_deref());
    if saved_window.position.is_some() && window.position.is_none() {
        log_ring::log_line!("The saved window place is off screen; opening at the default place.");
    }
    let mut options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: gpu::wgpu_configuration(),
        viewport: window
            .apply(egui::ViewportBuilder::default())
            .with_app_id("org.operandi.rust.m15.dev"),
        ..Default::default()
    };
    // The logo Dock tile as the window/Dock icon.
    // The full wordmark is reserved for surfaces with enough space. On macOS
    // a runtime icon replaces the bundle's, so inside an .app we leave it to
    // the bundle (Liquid Glass on macOS 26+, the .icns before that). Leaving
    // the icon unset isn't enough: eframe then sets its own egui icon. An
    // empty IconData is eframe's documented "don't set an icon".
    if running_from_macos_app_bundle() {
        options.viewport = options.viewport.with_icon(egui::IconData::default());
    } else {
        match eframe::icon_data::from_png_bytes(branding::DOCK_ICON) {
            Ok(icon) => options.viewport = options.viewport.with_icon(icon),
            Err(error) => log_ring::log_line!("Approved Operandi app icon unavailable: {error}"),
        }
    }
    // Keep the same options on normal builds.
    options.viewport = options.viewport.with_app_id("org.operandi.rust.m15.dev");
    // Before the event loop starts, so a file that launched the app opens.
    #[cfg(target_os = "macos")]
    open_documents::install_before_launch();
    let title = environment.title().to_owned();
    let result = eframe::run_native(
        &title,
        options,
        Box::new(move |cc| {
            // A driver the viewport can't use gets a message, not a crash.
            if let Some(unsupported) = unsupported_graphics(cc) {
                return Ok(Box::new(unsupported));
            }
            let mut app = Operandi::new(cc, environment);
            // Start from the restored state, so a window opened maximised
            // keeps its normal size and place for next time.
            app.main_window = window_state::Tracker::new(window);
            Ok(Box::new(app))
        }),
    );
    if let Err(error) = &result {
        log_ring::log_line!("Operandi couldn't open its window: {error}");
        files::startup_failure::on_failed_start(error);
    }
    result
}

/// The "driver not supported" window when the graphics device the window
/// opened with falls short of what the viewport's shaders need
/// (gpu_requirements.rs); None when it is enough or there is no device.
fn unsupported_graphics(
    cc: &eframe::CreationContext<'_>,
) -> Option<graphics::gpu_requirements::UnsupportedGraphics> {
    let state = cc.wgpu_render_state.as_ref()?;
    let missing = graphics::gpu_requirements::shortfalls(&state.device.limits());
    if missing.is_empty() {
        return None;
    }
    let info = state.adapter.get_info();
    let gpu = format!("{:?} · {}", info.backend, info.name);
    Some(graphics::gpu_requirements::UnsupportedGraphics::new(
        gpu, missing,
    ))
}

/// True when this executable sits in `<name>.app/Contents/MacOS/` on macOS,
/// so the bundle supplies the Dock icon. False for `cargo run` and on other
/// platforms.
fn running_from_macos_app_bundle() -> bool {
    cfg!(target_os = "macos")
        && std::env::current_exe()
            .ok()
            .is_some_and(|exe| is_in_app_bundle(&exe))
}

fn is_in_app_bundle(exe: &std::path::Path) -> bool {
    let mut dirs = exe.ancestors().skip(1);
    let (Some(macos), Some(contents), Some(app)) = (dirs.next(), dirs.next(), dirs.next()) else {
        return false;
    };
    macos.file_name().is_some_and(|n| n == "MacOS")
        && contents.file_name().is_some_and(|n| n == "Contents")
        && app.extension().is_some_and(|e| e == "app")
}

#[cfg(test)]
mod app_bundle_icon_tests {
    use super::is_in_app_bundle;
    use std::path::Path;

    #[test]
    fn bundled_executable_is_detected() {
        assert!(is_in_app_bundle(Path::new(
            "/Users/x/Operandi Builds/Operandi main abc1234.app/Contents/MacOS/operandi-app"
        )));
    }

    #[test]
    fn cargo_target_executable_is_not_bundled() {
        assert!(!is_in_app_bundle(Path::new(
            "/Users/x/Operandi/target/release/operandi-app"
        )));
        assert!(!is_in_app_bundle(Path::new("/Contents/MacOS/operandi-app")));
        assert!(!is_in_app_bundle(Path::new("operandi-app")));
    }
}

#[cfg(test)]
mod bevel_gizmo_tests;
#[cfg(test)]
mod handle_arrow_tests;
#[cfg(test)]
mod tests;

/// The shortest gap from the start of one journal write to the next,
/// after a write that took `took`: `JOURNAL_INTERVAL`, or the write and
/// its rest (`JOURNAL_REST`) where that is longer.
fn journal_gap(took: std::time::Duration) -> std::time::Duration {
    JOURNAL_INTERVAL.max(took * (JOURNAL_REST + 1))
}

/// The recovery journal write's thread (`journal_when_due`): encode, then
/// write unless quit abandoned it meanwhile (journal_gate.rs), which
/// returns `None` like the write of a closed scene.
fn write_journal(
    path: &std::path::Path,
    scene: Scene,
    gate: &files::journal_gate::JournalGate,
) -> operandi_core::Result<Option<Scene>> {
    let written = journal_parts::save(path, &scene, || gate.start_writing())?;
    Ok(written.map(|_| scene))
}
