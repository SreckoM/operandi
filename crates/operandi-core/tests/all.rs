//! Every core integration test in one test program.
//!
//! Each `tests/*.rs` file used to build as its own program: about 240 links
//! of a ~100 MB binary, and on macOS a first-launch security scan of each
//! one, on every core change. Here they are modules of one program instead,
//! so a core change links once and launches once (Jason, 2026-11-15).
//!
//! The files stay where they were, so their relative paths (`#[path]`,
//! `include_str!`) still work. `autotests = false` in Cargo.toml stops Cargo
//! from also building each file alone, so a new file must be listed below:
//! `every_test_file_is_listed` fails, naming the line to add, until it is.
//! Run one file's tests with `cargo test --locked --workspace -- <file>::`
//! (a name filter; `--test all` or `-p operandi-core` alone would pick other
//! dependency features and rebuild).
//!
//! Several files include the same helper (`support/clean_spec.rs`) with
//! `#[path]`, each as its own copy, as when they were separate programs;
//! hence the `duplicate_mod` allowance.
#![allow(clippy::duplicate_mod)]

#[path = "a31_combined.rs"]
mod a31_combined;
#[path = "a37_combined.rs"]
mod a37_combined;
#[path = "abc_hierarchy.rs"]
mod abc_hierarchy;
#[path = "abc_normals.rs"]
mod abc_normals;
#[cfg(operandi_specs)]
#[path = "absolute_scaling_spec.rs"]
mod absolute_scaling_spec;
#[path = "ac_local_opposite_walls.rs"]
mod ac_local_opposite_walls;
#[path = "ac_local_touching_faces.rs"]
mod ac_local_touching_faces;
#[path = "ac_rules_step1.rs"]
mod ac_rules_step1;
#[path = "ac_rules_step2.rs"]
mod ac_rules_step2;
#[path = "ac_rules_step3.rs"]
mod ac_rules_step3;
#[path = "ac_rules_step4.rs"]
mod ac_rules_step4;
#[path = "ac_rules_step5_workplane.rs"]
mod ac_rules_step5_workplane;
#[path = "ac_rules_step6.rs"]
mod ac_rules_step6;
#[path = "ac_rules_step7.rs"]
mod ac_rules_step7;
#[path = "ac_symmetry_rulebook.rs"]
mod ac_symmetry_rulebook;
#[path = "acs3_aim.rs"]
mod acs3_aim;
#[path = "acs3_attach.rs"]
mod acs3_attach;
#[path = "acs3_base.rs"]
mod acs3_base;
#[path = "acs3_bind.rs"]
mod acs3_bind;
#[path = "acs3_biped.rs"]
mod acs3_biped;
#[path = "acs3_biped_snapshot.rs"]
mod acs3_biped_snapshot;
#[path = "acs3_biped_variants.rs"]
mod acs3_biped_variants;
#[path = "acs3_car.rs"]
mod acs3_car;
#[path = "acs3_controllers.rs"]
mod acs3_controllers;
#[path = "acs3_ik.rs"]
mod acs3_ik;
#[path = "acs3_ikfk.rs"]
mod acs3_ikfk;
#[path = "acs3_leftovers.rs"]
mod acs3_leftovers;
#[path = "acs3_lxp_presets.rs"]
mod acs3_lxp_presets;
#[path = "acs3_module_commands.rs"]
mod acs3_module_commands;
#[path = "acs3_modules.rs"]
mod acs3_modules;
#[path = "acs3_quadruped.rs"]
mod acs3_quadruped;
#[path = "acs3_retarget.rs"]
mod acs3_retarget;
#[path = "acs3_retarget_biped.rs"]
mod acs3_retarget_biped;
#[path = "acs3_retarget_skeleton.rs"]
mod acs3_retarget_skeleton;
#[path = "acs3_rig_clay.rs"]
mod acs3_rig_clay;
#[path = "acs3_root_motion.rs"]
mod acs3_root_motion;
#[path = "acs3_schemes.rs"]
mod acs3_schemes;
#[path = "acs3_skeleton_bake.rs"]
mod acs3_skeleton_bake;
#[path = "acs3_spaces.rs"]
mod acs3_spaces;
#[path = "acs3_spline_spine.rs"]
mod acs3_spline_spine;
#[path = "acs3_standardize.rs"]
mod acs3_standardize;
#[path = "acs3_stretch_panels.rs"]
mod acs3_stretch_panels;
#[path = "action_center_islands.rs"]
mod action_center_islands;
#[path = "action_center_local_axes.rs"]
mod action_center_local_axes;
#[path = "action_center_local_edges.rs"]
mod action_center_local_edges;
#[path = "action_center_rulebook.rs"]
mod action_center_rulebook;
#[cfg(operandi_specs)]
#[path = "action_center_scale_clean_spec.rs"]
mod action_center_scale_clean_spec;
#[path = "action_centers.rs"]
mod action_centers;
#[path = "active_task.rs"]
mod active_task;
#[path = "add_loop_slide_options.rs"]
mod add_loop_slide_options;
#[path = "add_loop_split_options.rs"]
mod add_loop_split_options;
#[path = "afs_ac_frame.rs"]
mod afs_ac_frame;
#[path = "afs_local_pieces.rs"]
mod afs_local_pieces;
#[path = "afs_single_elements.rs"]
mod afs_single_elements;
#[path = "afs_typed_rotate.rs"]
mod afs_typed_rotate;
#[path = "animation_graph.rs"]
mod animation_graph;
#[path = "animation_time_keys.rs"]
mod animation_time_keys;
#[path = "animation_timeline.rs"]
mod animation_timeline;
#[cfg(operandi_specs)]
#[path = "axis_slice_cases.rs"]
mod axis_slice_cases;
#[path = "backdrop.rs"]
mod backdrop;
#[path = "backdrop_gaps.rs"]
mod backdrop_gaps;
#[path = "background_constraint.rs"]
mod background_constraint;
#[path = "bend.rs"]
mod bend;
#[path = "bend_spine_fit.rs"]
mod bend_spine_fit;
#[path = "bend_v21.rs"]
mod bend_v21;
#[cfg(operandi_specs)]
#[path = "bevel_activation_clean_spec.rs"]
mod bevel_activation_clean_spec;
#[path = "bevel_amendment.rs"]
mod bevel_amendment;
#[path = "bevel_drag_clean_spec.rs"]
mod bevel_drag_clean_spec;
#[path = "bevel_zero_weight_corners.rs"]
mod bevel_zero_weight_corners;
#[path = "big_mesh_probe.rs"]
mod big_mesh_probe;
#[path = "big_scene_save.rs"]
mod big_scene_save;
#[path = "booleans.rs"]
mod booleans;
#[path = "box_haul.rs"]
mod box_haul;
#[path = "bridge_clean_spec.rs"]
mod bridge_clean_spec;
#[path = "bridge_edges.rs"]
mod bridge_edges;
#[path = "bridge_parity_spec.rs"]
mod bridge_parity_spec;
#[path = "bridge_s1.rs"]
mod bridge_s1;
#[path = "cage_deformer.rs"]
mod cage_deformer;
#[path = "camera_light.rs"]
mod camera_light;
#[path = "camera_properties.rs"]
mod camera_properties;
#[path = "capsule_drawn_height.rs"]
mod capsule_drawn_height;
#[path = "cdt_triangulate.rs"]
mod cdt_triangulate;
#[path = "center_pivot.rs"]
mod center_pivot;
#[path = "chamfer_basic.rs"]
mod chamfer_basic;
#[cfg(operandi_specs)]
#[path = "chamfer_edit_clean_spec.rs"]
mod chamfer_edit_clean_spec;
#[path = "channel_copy_paste.rs"]
mod channel_copy_paste;
#[path = "channel_haul_drag.rs"]
mod channel_haul_drag;
#[path = "channel_lock.rs"]
mod channel_lock;
#[path = "channel_presets.rs"]
mod channel_presets;
#[path = "character_rig.rs"]
mod character_rig;
#[path = "checkpoint_boundary.rs"]
mod checkpoint_boundary;
#[cfg(operandi_specs)]
#[path = "checks_ac_mesh_stack_replay.rs"]
mod checks_ac_mesh_stack_replay;
#[path = "click_start.rs"]
mod click_start;
#[path = "clipboard.rs"]
mod clipboard;
#[path = "command_conventions_clean_spec.rs"]
mod command_conventions_clean_spec;
#[path = "command_runtime.rs"]
mod command_runtime;
#[path = "cone_bulge.rs"]
mod cone_bulge;
#[path = "cone_clean_spec.rs"]
mod cone_clean_spec;
#[path = "cone_grid.rs"]
mod cone_grid;
#[path = "cone_numeric.rs"]
mod cone_numeric;
#[path = "contour_spec.rs"]
mod contour_spec;
#[path = "curve_boolean.rs"]
mod curve_boolean;
#[path = "curve_commands.rs"]
mod curve_commands;
#[path = "curve_convert.rs"]
mod curve_convert;
#[path = "curve_deformer_items.rs"]
mod curve_deformer_items;
#[path = "curve_edge_pieces.rs"]
mod curve_edge_pieces;
#[path = "curve_edit.rs"]
mod curve_edit;
#[path = "curve_extrude_carry.rs"]
mod curve_extrude_carry;
#[path = "curve_fill_uvs.rs"]
mod curve_fill_uvs;
#[path = "curve_generator.rs"]
mod curve_generator;
#[path = "curve_point_delete.rs"]
mod curve_point_delete;
#[path = "cylinder_quad_grid.rs"]
mod cylinder_quad_grid;
#[path = "deform_finish.rs"]
mod deform_finish;
#[path = "deform_presets.rs"]
mod deform_presets;
#[path = "deformer_influence.rs"]
mod deformer_influence;
#[path = "delete_orphan_points.rs"]
mod delete_orphan_points;
#[path = "diagonal_redirect_spec.rs"]
mod diagonal_redirect_spec;
#[path = "dicer.rs"]
mod dicer;
#[path = "document_state_tool_session.rs"]
mod document_state_tool_session;
#[path = "doors.rs"]
mod doors;
#[path = "drag_cost_probe.rs"]
mod drag_cost_probe;
#[path = "drag_creation_clean_spec.rs"]
mod drag_creation_clean_spec;
#[path = "drills.rs"]
mod drills;
#[path = "drop_action.rs"]
mod drop_action;
#[path = "duplicate_hierarchy.rs"]
mod duplicate_hierarchy;
#[path = "duplicate_instances.rs"]
mod duplicate_instances;
#[path = "duplicate_points.rs"]
mod duplicate_points;
#[path = "duplicate_tools.rs"]
mod duplicate_tools;
#[path = "duplicate_transform.rs"]
mod duplicate_transform;
#[path = "edge_bevel.rs"]
mod edge_bevel;
#[path = "edge_bevel_bend.rs"]
mod edge_bevel_bend;
#[path = "edge_bevel_cap_edges.rs"]
mod edge_bevel_cap_edges;
#[path = "edge_bevel_cap_point.rs"]
mod edge_bevel_cap_point;
#[path = "edge_bevel_chain_bends.rs"]
mod edge_bevel_chain_bends;
#[path = "edge_bevel_corner_data.rs"]
mod edge_bevel_corner_data;
#[path = "edge_bevel_corner_pattern.rs"]
mod edge_bevel_corner_pattern;
#[path = "edge_bevel_folds.rs"]
mod edge_bevel_folds;
#[path = "edge_bevel_hole.rs"]
mod edge_bevel_hole;
#[path = "edge_bevel_inner_corner.rs"]
mod edge_bevel_inner_corner;
#[path = "edge_bevel_inset_diagonals.rs"]
mod edge_bevel_inset_diagonals;
#[path = "edge_bevel_l_shape.rs"]
mod edge_bevel_l_shape;
#[cfg(operandi_specs)]
#[path = "edge_bevel_measured.rs"]
mod edge_bevel_measured;
#[path = "edge_bevel_miter_cap.rs"]
mod edge_bevel_miter_cap;
#[path = "edge_bevel_miter_ring.rs"]
mod edge_bevel_miter_ring;
#[path = "edge_bevel_normal_map.rs"]
mod edge_bevel_normal_map;
#[path = "edge_bevel_options.rs"]
mod edge_bevel_options;
#[path = "edge_bevel_pleat.rs"]
mod edge_bevel_pleat;
#[path = "edge_bevel_roundness.rs"]
mod edge_bevel_roundness;
#[path = "edge_bevel_square_kept_corner.rs"]
mod edge_bevel_square_kept_corner;
#[path = "edge_bevel_stuck.rs"]
mod edge_bevel_stuck;
#[path = "edge_bevel_support.rs"]
mod edge_bevel_support;
#[path = "edge_bevel_tapered_caps.rs"]
mod edge_bevel_tapered_caps;
#[path = "edge_commands.rs"]
mod edge_commands;
#[path = "edge_delete_border_points.rs"]
mod edge_delete_border_points;
#[path = "edge_extend_extrude.rs"]
mod edge_extend_extrude;
#[path = "edge_extend_rotate_scale.rs"]
mod edge_extend_rotate_scale;
#[path = "edge_insert.rs"]
mod edge_insert;
#[path = "edge_loop_delete.rs"]
mod edge_loop_delete;
#[path = "edge_loop_double_click.rs"]
mod edge_loop_double_click;
#[path = "edge_relax_chains.rs"]
mod edge_relax_chains;
#[path = "edge_relax_tension_propagate.rs"]
mod edge_relax_tension_propagate;
#[path = "edge_slide_duplicate.rs"]
mod edge_slide_duplicate;
#[cfg(operandi_specs)]
#[path = "edge_slide_measured.rs"]
mod edge_slide_measured;
#[path = "edge_slide_stop.rs"]
mod edge_slide_stop;
#[path = "edge_zip_spec.rs"]
mod edge_zip_spec;
#[path = "edges_to_curves.rs"]
mod edges_to_curves;
#[path = "editor_color.rs"]
mod editor_color;
#[path = "effector_items.rs"]
mod effector_items;
#[path = "effector_lattice.rs"]
mod effector_lattice;
#[path = "effector_procedural.rs"]
mod effector_procedural;
#[path = "effector_settings.rs"]
mod effector_settings;
#[path = "ellipsoid_clean_spec.rs"]
mod ellipsoid_clean_spec;
#[path = "ellipsoid_numeric.rs"]
mod ellipsoid_numeric;
#[path = "empty_files.rs"]
mod empty_files;
#[path = "empty_mesh_item_transform.rs"]
mod empty_mesh_item_transform;
#[path = "env_texture_locator.rs"]
mod env_texture_locator;
#[path = "environments.rs"]
mod environments;
#[path = "eval_build.rs"]
mod eval_build;
#[path = "eval_driver_modifiers.rs"]
mod eval_driver_modifiers;
#[path = "eval_driver_records.rs"]
mod eval_driver_records;
#[path = "eval_drivers.rs"]
mod eval_drivers;
#[path = "eval_graph.rs"]
mod eval_graph;
#[path = "eval_probe.rs"]
mod eval_probe;
#[path = "expand_selection_ops.rs"]
mod expand_selection_ops;
#[cfg(operandi_specs)]
#[path = "extrude_clean_spec.rs"]
mod extrude_clean_spec;
#[path = "extrude_landed_points.rs"]
mod extrude_landed_points;
#[path = "eye_hides_children.rs"]
mod eye_hides_children;
#[path = "falloff.rs"]
mod falloff;
#[path = "falloff_batch3.rs"]
mod falloff_batch3;
#[path = "falloff_curve.rs"]
mod falloff_curve;
#[path = "falloff_more_tools.rs"]
mod falloff_more_tools;
#[path = "falloff_noise_type.rs"]
mod falloff_noise_type;
#[path = "falloff_path.rs"]
mod falloff_path;
#[path = "falloff_pattern.rs"]
mod falloff_pattern;
#[path = "falloff_random.rs"]
mod falloff_random;
#[path = "falloff_reach.rs"]
mod falloff_reach;
#[path = "falloff_screen.rs"]
mod falloff_screen;
#[path = "falloff_solid_core.rs"]
mod falloff_solid_core;
#[path = "fix_black_dots_spec.rs"]
mod fix_black_dots_spec;
#[path = "flip_basic.rs"]
mod flip_basic;
#[path = "flip_triple_integration.rs"]
mod flip_triple_integration;
#[path = "freeze_curves.rs"]
mod freeze_curves;
#[path = "freeze_transforms.rs"]
mod freeze_transforms;
#[path = "gaussian_splats.rs"]
mod gaussian_splats;
#[path = "generator_ops.rs"]
mod generator_ops;
#[path = "gradient.rs"]
mod gradient;
#[path = "graph_edit.rs"]
mod graph_edit;
#[path = "graph_groups.rs"]
mod graph_groups;
#[path = "graph_ports.rs"]
mod graph_ports;
#[path = "graph_query.rs"]
mod graph_query;
#[path = "group_locators.rs"]
mod group_locators;
#[path = "group_material_extras.rs"]
mod group_material_extras;
#[path = "grow_shrink_keeps_tool.rs"]
mod grow_shrink_keeps_tool;
#[path = "haul.rs"]
mod haul;
#[path = "haul_assignments.rs"]
mod haul_assignments;
#[path = "heat_geodesic.rs"]
mod heat_geodesic;
#[path = "heavy_mesh_bench.rs"]
mod heavy_mesh_bench;
#[path = "heavy_mesh_parallel.rs"]
mod heavy_mesh_parallel;
#[path = "history_completion.rs"]
mod history_completion;
#[path = "i1_completion.rs"]
mod i1_completion;
#[path = "i1_identity.rs"]
mod i1_identity;
#[path = "i1_review_corrections.rs"]
mod i1_review_corrections;
#[path = "i2_fastpath_guard.rs"]
mod i2_fastpath_guard;
#[path = "i2_gap_confirmation.rs"]
mod i2_gap_confirmation;
#[path = "i2_live_history.rs"]
mod i2_live_history;
#[path = "i2_origin_active_save_confirmation.rs"]
mod i2_origin_active_save_confirmation;
#[path = "i2_review_fixes.rs"]
mod i2_review_fixes;
#[path = "identity_blocks.rs"]
mod identity_blocks;
#[path = "identity_positions.rs"]
mod identity_positions;
#[path = "ik_body.rs"]
mod ik_body;
#[path = "ik_chain.rs"]
mod ik_chain;
#[path = "ik_limits.rs"]
mod ik_limits;
#[path = "ik_switch.rs"]
mod ik_switch;
#[path = "ik_ties.rs"]
mod ik_ties;
#[path = "ik_two_bone.rs"]
mod ik_two_bone;
#[path = "import_skip_unreadable.rs"]
mod import_skip_unreadable;
#[path = "incidence_effects.rs"]
mod incidence_effects;
#[cfg(operandi_specs)]
#[path = "inset_clean_spec.rs"]
mod inset_clean_spec;
#[path = "inset_shift_tools.rs"]
mod inset_shift_tools;
#[path = "instance_lod.rs"]
mod instance_lod;
#[path = "instance_override.rs"]
mod instance_override;
#[path = "instance_time.rs"]
mod instance_time;
#[path = "item_gimbal_rings.rs"]
mod item_gimbal_rings;
#[path = "item_groups.rs"]
mod item_groups;
#[path = "item_list_header.rs"]
mod item_list_header;
#[path = "item_menu_many.rs"]
mod item_menu_many;
#[path = "item_reorder.rs"]
mod item_reorder;
#[path = "item_shear.rs"]
mod item_shear;
#[path = "item_tabs_tier3.rs"]
mod item_tabs_tier3;
#[cfg(operandi_specs)]
#[path = "item_transforms_measured.rs"]
mod item_transforms_measured;
#[path = "join_symmetry.rs"]
mod join_symmetry;
#[path = "kit_api_contract.rs"]
mod kit_api_contract;
#[path = "kit_commands.rs"]
mod kit_commands;
#[path = "kit_compatibility.rs"]
mod kit_compatibility;
#[path = "kit_hydra.rs"]
mod kit_hydra;
#[path = "kit_item_kinds.rs"]
mod kit_item_kinds;
#[path = "kit_live.rs"]
mod kit_live;
#[path = "kit_material_nodes.rs"]
mod kit_material_nodes;
#[path = "kit_materials.rs"]
mod kit_materials;
#[path = "kit_meshop_bulk.rs"]
mod kit_meshop_bulk;
#[path = "kit_packages.rs"]
mod kit_packages;
#[path = "kit_reach.rs"]
mod kit_reach;
#[path = "kit_reference.rs"]
mod kit_reference;
#[path = "kit_renderers.rs"]
mod kit_renderers;
#[path = "kits.rs"]
mod kits;
#[path = "last_mesh.rs"]
mod last_mesh;
#[path = "last_mesh_delete.rs"]
mod last_mesh_delete;
#[path = "layer_channel_keys.rs"]
mod layer_channel_keys;
#[path = "leftover_parity_options.rs"]
mod leftover_parity_options;
#[path = "light_properties.rs"]
mod light_properties;
#[path = "light_properties_tier2.rs"]
mod light_properties_tier2;
#[path = "light_properties_tier3.rs"]
mod light_properties_tier3;
#[path = "light_type_convert.rs"]
mod light_type_convert;
#[path = "local_tunnel_rings.rs"]
mod local_tunnel_rings;
#[path = "locator_shapes.rs"]
mod locator_shapes;
#[path = "lock_hide.rs"]
mod lock_hide;
#[path = "loop_ngon_rim.rs"]
mod loop_ngon_rim;
#[path = "loop_slice_options.rs"]
mod loop_slice_options;
#[path = "loop_slice_selection.rs"]
mod loop_slice_selection;
#[path = "loop_slice_surface_probe.rs"]
mod loop_slice_surface_probe;
#[path = "loop_symmetry.rs"]
mod loop_symmetry;
#[path = "lxo.rs"]
mod lxo;
#[path = "lxo_acs3_import.rs"]
mod lxo_acs3_import;
#[path = "lxo_acs3_rig_read.rs"]
mod lxo_acs3_rig_read;
#[cfg(operandi_specs)]
#[path = "lxo_anim_rig_spec.rs"]
mod lxo_anim_rig_spec;
#[path = "lxo_animation.rs"]
mod lxo_animation;
#[path = "lxo_budget_preflight.rs"]
mod lxo_budget_preflight;
#[path = "lxo_kept.rs"]
mod lxo_kept;
#[path = "lxo_legacy.rs"]
mod lxo_legacy;
#[path = "lxo_legacy_acs3.rs"]
mod lxo_legacy_acs3;
#[path = "lxo_local_corpus.rs"]
mod lxo_local_corpus;
#[path = "lxo_mesh_preset.rs"]
mod lxo_mesh_preset;
#[path = "lxo_old_formats.rs"]
mod lxo_old_formats;
#[path = "lxo_old_scenes.rs"]
mod lxo_old_scenes;
#[cfg(operandi_specs)]
#[path = "lxo_phase1_clean_spec.rs"]
mod lxo_phase1_clean_spec;
#[path = "lxo_resource_safety.rs"]
mod lxo_resource_safety;
#[path = "lxo_short_polygons.rs"]
mod lxo_short_polygons;
#[path = "lxp_local_presets.rs"]
mod lxp_local_presets;
#[path = "m2_demo_scenes.rs"]
mod m2_demo_scenes;
#[path = "m3_vertex_tools.rs"]
mod m3_vertex_tools;
#[cfg(operandi_specs)]
#[path = "make_edges_clean_spec.rs"]
mod make_edges_clean_spec;
#[path = "make_polygon_symmetry.rs"]
mod make_polygon_symmetry;
#[cfg(operandi_specs)]
#[path = "make_split_clean_spec.rs"]
mod make_split_clean_spec;
#[path = "material_distance_fields.rs"]
mod material_distance_fields;
#[path = "material_graph.rs"]
mod material_graph;
#[path = "material_graphs_saved.rs"]
mod material_graphs_saved;
#[path = "material_rename.rs"]
mod material_rename;
#[path = "merge_align.rs"]
mod merge_align;
#[path = "merge_holes.rs"]
mod merge_holes;
#[path = "merge_instance_spec.rs"]
mod merge_instance_spec;
#[path = "mesh_cleanup_basic.rs"]
mod mesh_cleanup_basic;
#[cfg(operandi_specs)]
#[path = "mesh_cleanup_clean_spec.rs"]
mod mesh_cleanup_clean_spec;
#[cfg(operandi_specs)]
#[path = "mesh_commands_measured.rs"]
mod mesh_commands_measured;
#[path = "mesh_paint_spec.rs"]
mod mesh_paint_spec;
#[path = "mesh_size_limit.rs"]
mod mesh_size_limit;
#[path = "mesh_stack_boolean_merge.rs"]
mod mesh_stack_boolean_merge;
#[path = "mesh_stack_group_scripts.rs"]
mod mesh_stack_group_scripts;
#[path = "mesh_stack_links.rs"]
mod mesh_stack_links;
#[path = "mesh_stack_selops.rs"]
mod mesh_stack_selops;
#[path = "mesh_stack_stress.rs"]
mod mesh_stack_stress;
#[path = "mesh_stack_tools.rs"]
mod mesh_stack_tools;
#[path = "meshblend.rs"]
mod meshblend;
#[path = "meshblend_corpus.rs"]
mod meshblend_corpus;
#[path = "meshblend_strips.rs"]
mod meshblend_strips;
#[path = "meshop_arc.rs"]
mod meshop_arc;
#[path = "meshop_assign_selection_set.rs"]
mod meshop_assign_selection_set;
#[path = "meshop_bevel_options.rs"]
mod meshop_bevel_options;
#[path = "meshop_bevel_regions.rs"]
mod meshop_bevel_regions;
#[path = "meshop_bridge.rs"]
mod meshop_bridge;
#[path = "meshop_cable_geometry.rs"]
mod meshop_cable_geometry;
#[path = "meshop_cable_grow.rs"]
mod meshop_cable_grow;
#[path = "meshop_cable_sim.rs"]
mod meshop_cable_sim;
#[path = "meshop_chamfer_edit.rs"]
mod meshop_chamfer_edit;
#[path = "meshop_channel_haul.rs"]
mod meshop_channel_haul;
#[path = "meshop_clone_falloff.rs"]
mod meshop_clone_falloff;
#[path = "meshop_clone_rotate_mirror.rs"]
mod meshop_clone_rotate_mirror;
#[path = "meshop_clone_settings.rs"]
mod meshop_clone_settings;
#[path = "meshop_curve_boolean.rs"]
mod meshop_curve_boolean;
#[path = "meshop_curve_convert.rs"]
mod meshop_curve_convert;
#[path = "meshop_curve_fill.rs"]
mod meshop_curve_fill;
#[path = "meshop_curve_rebuild.rs"]
mod meshop_curve_rebuild;
#[path = "meshop_curve_rebuild_spans.rs"]
mod meshop_curve_rebuild_spans;
#[path = "meshop_curve_sweep.rs"]
mod meshop_curve_sweep;
#[path = "meshop_curve_to_bezier.rs"]
mod meshop_curve_to_bezier;
#[path = "meshop_curve_winding.rs"]
mod meshop_curve_winding;
#[path = "meshop_deformers_batch10.rs"]
mod meshop_deformers_batch10;
#[path = "meshop_deformers_batch11.rs"]
mod meshop_deformers_batch11;
#[path = "meshop_deformers_batch12.rs"]
mod meshop_deformers_batch12;
#[path = "meshop_deformers_batch13.rs"]
mod meshop_deformers_batch13;
#[path = "meshop_deformers_batch14.rs"]
mod meshop_deformers_batch14;
#[path = "meshop_deformers_batch8.rs"]
mod meshop_deformers_batch8;
#[path = "meshop_edge_slide.rs"]
mod meshop_edge_slide;
#[path = "meshop_edges_to_curves.rs"]
mod meshop_edges_to_curves;
#[path = "meshop_element_selection.rs"]
mod meshop_element_selection;
#[path = "meshop_falloff_batch7.rs"]
mod meshop_falloff_batch7;
#[path = "meshop_falloff_channels.rs"]
mod meshop_falloff_channels;
#[path = "meshop_falloff_groups.rs"]
mod meshop_falloff_groups;
#[path = "meshop_falloff_helpers.rs"]
mod meshop_falloff_helpers;
#[path = "meshop_falloff_local_space.rs"]
mod meshop_falloff_local_space;
#[path = "meshop_falloff_old_scenes.rs"]
mod meshop_falloff_old_scenes;
#[path = "meshop_falloff_stack.rs"]
mod meshop_falloff_stack;
#[path = "meshop_falloff_weight_map.rs"]
mod meshop_falloff_weight_map;
#[path = "meshop_freeze.rs"]
mod meshop_freeze;
#[path = "meshop_ghost_view.rs"]
mod meshop_ghost_view;
#[path = "meshop_group_rows.rs"]
mod meshop_group_rows;
#[path = "meshop_grow_shrink.rs"]
mod meshop_grow_shrink;
#[path = "meshop_hard_edge.rs"]
mod meshop_hard_edge;
#[path = "meshop_inputs_g4_g5.rs"]
mod meshop_inputs_g4_g5;
#[path = "meshop_lace.rs"]
mod meshop_lace;
#[path = "meshop_loop_ring.rs"]
mod meshop_loop_ring;
#[path = "meshop_loop_slice.rs"]
mod meshop_loop_slice;
#[path = "meshop_option_order.rs"]
mod meshop_option_order;
#[path = "meshop_part_tag.rs"]
mod meshop_part_tag;
#[path = "meshop_path_clone_settings.rs"]
mod meshop_path_clone_settings;
#[path = "meshop_path_corner_angle.rs"]
mod meshop_path_corner_angle;
#[path = "meshop_path_corner_uvs.rs"]
mod meshop_path_corner_uvs;
#[path = "meshop_polygon_type.rs"]
mod meshop_polygon_type;
#[path = "meshop_primitive_bounds.rs"]
mod meshop_primitive_bounds;
#[path = "meshop_primitive_polygon_type.rs"]
mod meshop_primitive_polygon_type;
#[path = "meshop_python.rs"]
mod meshop_python;
#[path = "meshop_radial_sweep.rs"]
mod meshop_radial_sweep;
#[path = "meshop_row_picks.rs"]
mod meshop_row_picks;
#[path = "meshop_scaling_guard.rs"]
mod meshop_scaling_guard;
#[path = "meshop_screw.rs"]
mod meshop_screw;
#[path = "meshop_select_on_stack.rs"]
mod meshop_select_on_stack;
#[path = "meshop_selection_groups.rs"]
mod meshop_selection_groups;
#[path = "meshop_selection_items.rs"]
mod meshop_selection_items;
#[path = "meshop_selops_batch2.rs"]
mod meshop_selops_batch2;
#[path = "meshop_set_edge_weight.rs"]
mod meshop_set_edge_weight;
#[path = "meshop_slicers_batch5.rs"]
mod meshop_slicers_batch5;
#[path = "meshop_stash.rs"]
mod meshop_stash;
#[path = "meshop_text.rs"]
mod meshop_text;
#[path = "meshop_thicken.rs"]
mod meshop_thicken;
#[path = "meshop_tidy_selops.rs"]
mod meshop_tidy_selops;
#[path = "meshop_tight_convert.rs"]
mod meshop_tight_convert;
#[path = "meshop_tool_pipe_batch6.rs"]
mod meshop_tool_pipe_batch6;
#[path = "meshop_uv_batch4.rs"]
mod meshop_uv_batch4;
#[path = "meshop_uv_transform.rs"]
mod meshop_uv_transform;
#[path = "meshop_vertex_maps_batch4.rs"]
mod meshop_vertex_maps_batch4;
#[path = "meshop_weight_ops.rs"]
mod meshop_weight_ops;
#[path = "mid_tool_undo.rs"]
mod mid_tool_undo;
#[path = "mode_availability.rs"]
mod mode_availability;
#[path = "multi_active_meshes.rs"]
mod multi_active_meshes;
#[path = "multi_active_tools.rs"]
mod multi_active_tools;
#[path = "multi_active_transforms.rs"]
mod multi_active_transforms;
#[path = "multi_mesh_undo_trim.rs"]
mod multi_mesh_undo_trim;
#[path = "multires.rs"]
mod multires;
#[path = "muscle.rs"]
mod muscle;
#[path = "native_wire_contract.rs"]
mod native_wire_contract;
#[cfg(operandi_specs)]
#[path = "new_mesh_clean_spec.rs"]
mod new_mesh_clean_spec;
#[cfg(operandi_specs)]
#[path = "new_point_uvs_measured.rs"]
mod new_point_uvs_measured;
#[cfg(operandi_specs)]
#[path = "new_primitives_oracles.rs"]
mod new_primitives_oracles;
#[path = "new_primitives_session.rs"]
mod new_primitives_session;
#[path = "new_scene_clean_spec.rs"]
mod new_scene_clean_spec;
#[path = "nits_batch_3.rs"]
mod nits_batch_3;
#[path = "nits_batch_4.rs"]
mod nits_batch_4;
#[path = "nits_batch_5.rs"]
mod nits_batch_5;
#[path = "no_keyholes.rs"]
mod no_keyholes;
#[path = "normal_bake_probe.rs"]
mod normal_bake_probe;
#[path = "numeric_session_guard.rs"]
mod numeric_session_guard;
#[path = "obj_normals.rs"]
mod obj_normals;
#[cfg(operandi_specs)]
#[path = "offset_flatten_clean_spec.rs"]
mod offset_flatten_clean_spec;
#[path = "one_point_polygon.rs"]
mod one_point_polygon;
#[path = "packed_mesh.rs"]
mod packed_mesh;
#[path = "paint_identity.rs"]
mod paint_identity;
#[path = "paint_images.rs"]
mod paint_images;
#[path = "paint_inks.rs"]
mod paint_inks;
#[path = "paint_sculpt.rs"]
mod paint_sculpt;
#[path = "paint_strokes.rs"]
mod paint_strokes;
#[path = "paint_tips_strokes.rs"]
mod paint_tips_strokes;
#[path = "paint_tools.rs"]
mod paint_tools;
#[path = "paint_uv.rs"]
mod paint_uv;
#[path = "parity_mesh_tools.rs"]
mod parity_mesh_tools;
#[path = "parity_selection.rs"]
mod parity_selection;
#[path = "part_action_center.rs"]
mod part_action_center;
#[path = "patch_live.rs"]
mod patch_live;
#[path = "path_from_curve.rs"]
mod path_from_curve;
#[cfg(operandi_specs)]
#[path = "path_slice_cases.rs"]
mod path_slice_cases;
#[path = "path_slice_tools.rs"]
mod path_slice_tools;
#[path = "path_stretch.rs"]
mod path_stretch;
#[path = "path_tools.rs"]
mod path_tools;
#[path = "pen_clean_spec.rs"]
mod pen_clean_spec;
#[path = "pen_interactive_basic.rs"]
mod pen_interactive_basic;
#[path = "pen_interactive_general.rs"]
mod pen_interactive_general;
#[path = "pen_interactive_options.rs"]
mod pen_interactive_options;
#[path = "pen_make_quads.rs"]
mod pen_make_quads;
#[path = "pen_merge.rs"]
mod pen_merge;
#[path = "pen_numeric.rs"]
mod pen_numeric;
#[path = "pen_options_uvs.rs"]
mod pen_options_uvs;
#[path = "pen_walls.rs"]
mod pen_walls;
#[path = "perf_snapshot.rs"]
mod perf_snapshot;
#[path = "performance_invariants.rs"]
mod performance_invariants;
#[path = "physics_activation.rs"]
mod physics_activation;
#[path = "physics_bond_strength.rs"]
mod physics_bond_strength;
#[path = "physics_channels.rs"]
mod physics_channels;
#[path = "physics_cloth.rs"]
mod physics_cloth;
#[path = "physics_constraints.rs"]
mod physics_constraints;
#[path = "physics_continua.rs"]
mod physics_continua;
#[path = "physics_continua_ground.rs"]
mod physics_continua_ground;
#[path = "physics_continua_values.rs"]
mod physics_continua_values;
#[path = "physics_core.rs"]
mod physics_core;
#[path = "physics_forces.rs"]
mod physics_forces;
#[path = "physics_gpu.rs"]
mod physics_gpu;
#[path = "physics_grinder.rs"]
mod physics_grinder;
#[path = "physics_particles.rs"]
mod physics_particles;
#[path = "physics_replicas.rs"]
mod physics_replicas;
#[path = "physics_rope.rs"]
mod physics_rope;
#[path = "physics_shatter.rs"]
mod physics_shatter;
#[path = "physics_shatter_crumbs.rs"]
mod physics_shatter_crumbs;
#[path = "physics_shatter_hit.rs"]
mod physics_shatter_hit;
#[path = "physics_shatter_levels.rs"]
mod physics_shatter_levels;
#[path = "physics_shatter_look.rs"]
mod physics_shatter_look;
#[path = "physics_smoke.rs"]
mod physics_smoke;
#[path = "physics_solver_uses.rs"]
mod physics_solver_uses;
#[path = "physics_surface.rs"]
mod physics_surface;
#[path = "physics_surface_cache.rs"]
mod physics_surface_cache;
#[path = "pick_order.rs"]
mod pick_order;
#[cfg(operandi_specs)]
#[path = "poly_flip_clean_spec.rs"]
mod poly_flip_clean_spec;
#[path = "poly_haul_clean_spec.rs"]
mod poly_haul_clean_spec;
#[cfg(operandi_specs)]
#[path = "poly_haul_modes_clean_spec.rs"]
mod poly_haul_modes_clean_spec;
#[path = "poly_reduce_clean_spec.rs"]
mod poly_reduce_clean_spec;
#[path = "polygon_align_basic.rs"]
mod polygon_align_basic;
#[path = "polygon_bevel_measured.rs"]
mod polygon_bevel_measured;
#[path = "polygon_bevel_weld_segments.rs"]
mod polygon_bevel_weld_segments;
#[path = "polygon_collapse_basic.rs"]
mod polygon_collapse_basic;
#[path = "polygon_connected_double_click.rs"]
mod polygon_connected_double_click;
#[cfg(operandi_specs)]
#[path = "polygon_extrude_measured.rs"]
mod polygon_extrude_measured;
#[path = "polygon_loop_many.rs"]
mod polygon_loop_many;
#[path = "polygon_make_basic.rs"]
mod polygon_make_basic;
#[path = "polygon_merge.rs"]
mod polygon_merge;
#[path = "polygon_quadruple_basic.rs"]
mod polygon_quadruple_basic;
#[path = "polygon_reduction.rs"]
mod polygon_reduction;
#[path = "polygon_remove.rs"]
mod polygon_remove;
#[path = "polygon_scale_offset_affine.rs"]
mod polygon_scale_offset_affine;
#[path = "polygon_scale_offset_core.rs"]
mod polygon_scale_offset_core;
#[path = "polygon_scale_offset_eligibility.rs"]
mod polygon_scale_offset_eligibility;
#[path = "polygon_set_part_upgrade.rs"]
mod polygon_set_part_upgrade;
#[path = "polygon_slice_axis.rs"]
mod polygon_slice_axis;
#[path = "polygon_spin_basic.rs"]
mod polygon_spin_basic;
#[path = "polygon_subdivide.rs"]
mod polygon_subdivide;
#[path = "polygon_triple.rs"]
mod polygon_triple;
#[path = "polygon_unify_basic.rs"]
mod polygon_unify_basic;
#[path = "polygons_m17.rs"]
mod polygons_m17;
#[cfg(operandi_specs)]
#[path = "polyscale_offset_clean_spec.rs"]
mod polyscale_offset_clean_spec;
#[path = "pose_tool.rs"]
mod pose_tool;
#[path = "post_effects.rs"]
mod post_effects;
#[path = "primitive_falloff.rs"]
mod primitive_falloff;
#[path = "primitive_falloff_numeric.rs"]
mod primitive_falloff_numeric;
#[path = "primitive_moved_mesh.rs"]
mod primitive_moved_mesh;
#[path = "primitive_no_mesh.rs"]
mod primitive_no_mesh;
#[path = "primitive_parity_options.rs"]
mod primitive_parity_options;
#[path = "primitive_settings.rs"]
mod primitive_settings;
#[path = "primitive_uvs.rs"]
mod primitive_uvs;
#[path = "primitives_m16.rs"]
mod primitives_m16;
#[path = "primitives_measured.rs"]
mod primitives_measured;
#[path = "process_occlusion.rs"]
mod process_occlusion;
#[path = "profile_library.rs"]
mod profile_library;
#[path = "project.rs"]
mod project;
#[path = "project_paths.rs"]
mod project_paths;
#[path = "push_apart.rs"]
mod push_apart;
#[cfg(operandi_specs)]
#[path = "quadruple_clean_spec.rs"]
mod quadruple_clean_spec;
#[path = "ready_to_edit.rs"]
mod ready_to_edit;
#[path = "reference_item.rs"]
mod reference_item;
#[path = "render_item.rs"]
mod render_item;
#[path = "render_normal_space.rs"]
mod render_normal_space;
#[path = "render_outputs.rs"]
mod render_outputs;
#[path = "render_outputs_d.rs"]
mod render_outputs_d;
#[path = "render_passes.rs"]
mod render_passes;
#[path = "replicator.rs"]
mod replicator;
#[path = "replicator_any_item.rs"]
mod replicator_any_item;
#[path = "replicator_move.rs"]
mod replicator_move;
#[path = "rig_bake.rs"]
mod rig_bake;
#[path = "rig_expression.rs"]
mod rig_expression;
#[path = "rig_links.rs"]
mod rig_links;
#[path = "rig_list.rs"]
mod rig_list;
#[path = "rig_milestones.rs"]
mod rig_milestones;
#[path = "rig_modifiers.rs"]
mod rig_modifiers;
#[path = "rig_node_maps.rs"]
mod rig_node_maps;
#[path = "rig_phase4.rs"]
mod rig_phase4;
#[path = "rig_phase5_milestones.rs"]
mod rig_phase5_milestones;
#[path = "rig_phase6_milestones.rs"]
mod rig_phase6_milestones;
#[path = "rig_schematic.rs"]
mod rig_schematic;
#[path = "rig_setup.rs"]
mod rig_setup;
#[path = "rounded_cube_quad_ball.rs"]
mod rounded_cube_quad_ball;
#[path = "scale_to_zero.rs"]
mod scale_to_zero;
#[path = "scene_budget.rs"]
mod scene_budget;
#[path = "scene_building_scripts.rs"]
mod scene_building_scripts;
#[path = "scene_transfer.rs"]
mod scene_transfer;
#[path = "schematic_channels.rs"]
mod schematic_channels;
#[path = "schematic_elbows.rs"]
mod schematic_elbows;
#[path = "schematic_layout.rs"]
mod schematic_layout;
#[path = "schematic_notes.rs"]
mod schematic_notes;
#[path = "schematic_pages.rs"]
mod schematic_pages;
#[path = "schematic_pins.rs"]
mod schematic_pins;
#[path = "schematic_values.rs"]
mod schematic_values;
#[path = "script_item_targets.rs"]
mod script_item_targets;
#[path = "script_visibility_and_text_channels.rs"]
mod script_visibility_and_text_channels;
#[path = "scripts_gate.rs"]
mod scripts_gate;
#[path = "sculpt_brush_engine.rs"]
mod sculpt_brush_engine;
#[cfg(operandi_specs)]
#[path = "sculpt_feel_cases.rs"]
mod sculpt_feel_cases;
#[path = "sculpt_selection.rs"]
mod sculpt_selection;
#[path = "select_ops_keep_tool.rs"]
mod select_ops_keep_tool;
#[path = "select_tools.rs"]
mod select_tools;
#[path = "selection_continuation_m15.rs"]
mod selection_continuation_m15;
#[path = "selection_dense_mesh.rs"]
mod selection_dense_mesh;
#[path = "selection_falloff.rs"]
mod selection_falloff;
#[path = "selection_inference.rs"]
mod selection_inference;
#[path = "selection_lists_shared.rs"]
mod selection_lists_shared;
#[path = "selection_loop_extend.rs"]
mod selection_loop_extend;
#[path = "selection_m15.rs"]
mod selection_m15;
#[path = "selection_measured.rs"]
mod selection_measured;
#[path = "selection_mixed_topology.rs"]
mod selection_mixed_topology;
#[path = "selection_next_loop.rs"]
mod selection_next_loop;
#[path = "selection_sets.rs"]
mod selection_sets;
#[path = "set_material_existing.rs"]
mod set_material_existing;
#[path = "set_position_basic.rs"]
mod set_position_basic;
#[path = "set_position_clean_spec.rs"]
mod set_position_clean_spec;
#[cfg(operandi_specs)]
#[path = "set_tags_clean_spec.rs"]
mod set_tags_clean_spec;
#[path = "shader_layer_image.rs"]
mod shader_layer_image;
#[path = "shader_layer_menu.rs"]
mod shader_layer_menu;
#[path = "shader_settings.rs"]
mod shader_settings;
#[path = "shader_tree_stale_selection.rs"]
mod shader_tree_stale_selection;
#[path = "shared_payloads.rs"]
mod shared_payloads;
#[path = "skeleton.rs"]
mod skeleton;
#[path = "sketch_extrude_clean_spec.rs"]
mod sketch_extrude_clean_spec;
#[path = "sketch_extrude_drag_clean_spec.rs"]
mod sketch_extrude_drag_clean_spec;
#[path = "skin.rs"]
mod skin;
#[path = "skin_bind.rs"]
mod skin_bind;
#[path = "skin_influence.rs"]
mod skin_influence;
#[path = "skin_weights.rs"]
mod skin_weights;
#[path = "slice_tools.rs"]
mod slice_tools;
#[path = "smart_inset.rs"]
mod smart_inset;
#[path = "smooth_curvature_flow.rs"]
mod smooth_curvature_flow;
#[path = "smooth_shading.rs"]
mod smooth_shading;
#[path = "smooth_shift.rs"]
mod smooth_shift;
#[path = "smooth_shift_clean_spec.rs"]
mod smooth_shift_clean_spec;
#[path = "solid_sketch_symmetry.rs"]
mod solid_sketch_symmetry;
#[path = "solid_sketch_tool.rs"]
mod solid_sketch_tool;
#[path = "spike_numeric.rs"]
mod spike_numeric;
#[cfg(operandi_specs)]
#[path = "spikey_clean_spec.rs"]
mod spikey_clean_spec;
#[path = "splat_deformers.rs"]
mod splat_deformers;
#[path = "splat_items.rs"]
mod splat_items;
#[path = "stab01_history_policy.rs"]
mod stab01_history_policy;
#[path = "stab02_ownership.rs"]
mod stab02_ownership;
#[path = "stab02c_activation.rs"]
mod stab02c_activation;
#[path = "stack_falloff_drag_probe.rs"]
mod stack_falloff_drag_probe;
#[path = "stack_graph_layout.rs"]
mod stack_graph_layout;
#[path = "stack_level.rs"]
mod stack_level;
#[path = "stack_steps.rs"]
mod stack_steps;
#[path = "static_mesh.rs"]
mod static_mesh;
#[path = "statistics.rs"]
mod statistics;
#[path = "straight_skeleton.rs"]
mod straight_skeleton;
#[path = "subdivide_loop.rs"]
mod subdivide_loop;
#[path = "subdivision_commands.rs"]
mod subdivision_commands;
#[path = "surface_generator.rs"]
mod surface_generator;
#[path = "symmetrize_tool.rs"]
mod symmetrize_tool;
#[path = "symmetry.rs"]
mod symmetry;
#[path = "symmetry_creation.rs"]
mod symmetry_creation;
#[path = "symmetry_movement.rs"]
mod symmetry_movement;
#[path = "symmetry_phase2.rs"]
mod symmetry_phase2;
#[path = "symmetry_phase3.rs"]
mod symmetry_phase3;
#[path = "symmetry_selection.rs"]
mod symmetry_selection;
#[path = "taz_kits.rs"]
mod taz_kits;
#[path = "teapot_spec.rs"]
mod teapot_spec;
#[cfg(operandi_specs)]
#[path = "tool_activation_live.rs"]
mod tool_activation_live;
#[path = "tool_apply_once.rs"]
mod tool_apply_once;
#[path = "tool_card.rs"]
mod tool_card;
#[path = "tool_list.rs"]
mod tool_list;
#[path = "tool_preset_golden.rs"]
mod tool_preset_golden;
#[path = "tool_presets.rs"]
mod tool_presets;
#[path = "tool_speed_probe.rs"]
mod tool_speed_probe;
#[path = "tool_switch.rs"]
mod tool_switch;
#[path = "tool_switch_drop.rs"]
mod tool_switch_drop;
#[path = "tool_uvs.rs"]
mod tool_uvs;
#[path = "tools_arent_modal.rs"]
mod tools_arent_modal;
#[path = "topology_cleanup.rs"]
mod topology_cleanup;
#[path = "topology_pen.rs"]
mod topology_pen;
#[path = "topology_tools.rs"]
mod topology_tools;
#[path = "transform_duplicate.rs"]
mod transform_duplicate;
#[path = "transform_keeps_flat_faces.rs"]
mod transform_keeps_flat_faces;
#[path = "transform_parity_options.rs"]
mod transform_parity_options;
#[path = "transform_stack_bypass.rs"]
mod transform_stack_bypass;
#[path = "transform_stack_commands.rs"]
mod transform_stack_commands;
#[path = "transform_stack_keys.rs"]
mod transform_stack_keys;
#[path = "transform_steps.rs"]
mod transform_steps;
#[path = "transformed_component_tools.rs"]
mod transformed_component_tools;
#[path = "tree_list_commands.rs"]
mod tree_list_commands;
#[path = "tree_select_keeps_tool.rs"]
mod tree_select_keeps_tool;
#[cfg(operandi_specs)]
#[path = "tweak_oracles.rs"]
mod tweak_oracles;
#[path = "twist_bevel.rs"]
mod twist_bevel;
#[path = "twist_bevel_options.rs"]
mod twist_bevel_options;
#[path = "typeop_rich_text.rs"]
mod typeop_rich_text;
#[path = "undo_fold.rs"]
mod undo_fold;
#[path = "undo_marks.rs"]
mod undo_marks;
#[path = "undo_memory_budget.rs"]
mod undo_memory_budget;
#[path = "unicode_file_names.rs"]
mod unicode_file_names;
#[cfg(operandi_specs)]
#[path = "unit_primitive_clean_spec.rs"]
mod unit_primitive_clean_spec;
#[path = "unit_primitives.rs"]
mod unit_primitives;
#[path = "unit_shapes.rs"]
mod unit_shapes;
#[path = "usd_origin.rs"]
mod usd_origin;
#[path = "uv_atlas_peel_export.rs"]
mod uv_atlas_peel_export;
#[path = "uv_copy_pick.rs"]
mod uv_copy_pick;
#[path = "uv_editing.rs"]
mod uv_editing;
#[path = "uv_map_paste.rs"]
mod uv_map_paste;
#[path = "uv_ops.rs"]
mod uv_ops;
#[path = "uv_project_relax.rs"]
mod uv_project_relax;
#[path = "uv_seams_symmetry.rs"]
mod uv_seams_symmetry;
#[path = "uv_straighten.rs"]
mod uv_straighten;
#[path = "uv_tools_spec.rs"]
mod uv_tools_spec;
#[path = "uv_transform_pipe.rs"]
mod uv_transform_pipe;
#[path = "value_nodes.rs"]
mod value_nodes;
#[path = "vdb_deformers.rs"]
mod vdb_deformers;
#[path = "vdb_volumes.rs"]
mod vdb_volumes;
#[path = "vdb_write.rs"]
mod vdb_write;
#[path = "vertex_bevel_round.rs"]
mod vertex_bevel_round;
#[path = "vertex_join_shared_polygon.rs"]
mod vertex_join_shared_polygon;
#[path = "vertex_map_falloff.rs"]
mod vertex_map_falloff;
#[path = "vertex_map_order.rs"]
mod vertex_map_order;
#[path = "vertex_map_tools.rs"]
mod vertex_map_tools;
#[path = "vertex_merge.rs"]
mod vertex_merge;
#[path = "vertex_normals.rs"]
mod vertex_normals;
#[path = "vertex_remove_cases.rs"]
mod vertex_remove_cases;
#[path = "vertex_tool_options.rs"]
mod vertex_tool_options;
#[path = "vertex_tool_options_clean_spec.rs"]
mod vertex_tool_options_clean_spec;
#[path = "vertex_variation.rs"]
mod vertex_variation;
#[path = "weld_drag.rs"]
mod weld_drag;
#[path = "workflow.rs"]
mod workflow;
#[path = "workplane_edit.rs"]
mod workplane_edit;
#[path = "workplane_fit.rs"]
mod workplane_fit;
#[path = "workplane_match.rs"]
mod workplane_match;

/// Test files that build as their own program (`[[test]]` in Cargo.toml)
/// because they count something process-wide, which every other test here
/// would add to: two install a counting global allocator, and `mesh_slot`
/// reads the global count of packed-mesh opens.
const OWN_PROGRAM: &[&str] = &[
    "lxo_allocation_measurement",
    "mesh_slot",
    "packed_mesh_probe",
];

#[test]
fn every_test_file_is_listed() {
    let listed: std::collections::BTreeSet<&str> = include_str!("all.rs")
        .lines()
        .filter_map(|line| line.strip_prefix("mod ")?.strip_suffix(';'))
        .collect();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut missing = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
        if name != "all" && !OWN_PROGRAM.contains(&name.as_str()) && !listed.contains(name.as_str())
        {
            missing.push(name);
        }
    }
    missing.sort();
    let lines: Vec<String> = missing
        .iter()
        .map(|n| format!("#[path = \"{n}.rs\"]\nmod {n};"))
        .collect();
    assert!(
        missing.is_empty(),
        "these tests/*.rs files are not in tests/all.rs, so they never run; add:\n{}",
        lines.join("\n")
    );
    for name in &listed {
        assert!(
            dir.join(format!("{name}.rs")).exists(),
            "tests/all.rs lists {name}.rs, which is gone"
        );
    }
}

/// Contributor rule (Jason, 2026-11-19): shared registry files take one
/// added line per new file, in sorted order, so parallel branches add
/// lines in different places and merge without clashes.
#[test]
fn test_files_are_listed_in_sorted_order() {
    let listed: Vec<&str> = include_str!("all.rs")
        .lines()
        .filter_map(|line| line.strip_prefix("mod ")?.strip_suffix(';'))
        .collect();
    let mut sorted = listed.clone();
    sorted.sort_unstable();
    if let Some((at, (have, want))) = listed
        .iter()
        .zip(&sorted)
        .enumerate()
        .find(|(_, (a, b))| a != b)
    {
        panic!(
            "tests/all.rs: mod lines must stay in sorted order; line {} is `{have}`, \
             expected `{want}` there",
            at + 1
        );
    }
}
