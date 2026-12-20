//! Portable modeling state. No window, graphics, or platform API dependencies.
mod transforms;
#[allow(unused_imports)]
pub use transforms::workplane_edit;
pub use transforms::workplane_fit;
pub use transforms::workplane_frame;
#[allow(unused_imports)]
pub(crate) use transforms::{absolute_scaling, set_position};
#[allow(unused_imports)]
pub use transforms::{
    action_center, align_tools, angle_snap, auto_axis, element_center, freeze, item_pivots,
    multi_tools, multi_transform, part_action_center, pivot_service, selection_axes,
    symmetrize_tool, symmetry, symmetry_fix, symmetry_sides, symmetry_support, transform_repeat,
    units,
};
pub mod bake;
mod sculpting;
#[allow(unused_imports)]
pub use sculpting::{brush_engine, multires, remesh, remesh_voxel, sculpt, sculpt_blender};
mod painting;
#[allow(unused_imports)]
pub use painting::mesh_paint;
#[allow(unused_imports)]
pub use painting::{
    paint, paint_geometry_brush, paint_inks, paint_lasso, paint_sculpt, paint_starters,
    paint_stroke, paint_tips,
};
mod selections;
#[allow(unused_imports)]
pub use selections::{
    click_select, element_state, multi_active, select_conditional, select_tools, selection,
    selection_inference, selection_sets, tag_selection, uv_copy_selection,
};
#[allow(unused_imports)]
pub(crate) use selections::{
    mode_eligibility, selection_continuation, selection_neighbour_loop, selection_polygon_loop,
    selection_symmetry,
};
mod physics;
#[cfg(feature = "physics")]
#[allow(unused_imports)]
pub(crate) use physics::{
    physics_adapter, physics_bake, physics_cloth_adapter, physics_continua_adapter,
    physics_force_adapter, physics_particle_adapter, physics_replica_adapter,
    physics_smoke_adapter, physics_smoke_output,
};
#[allow(unused_imports)]
pub use physics::{
    physics_bond_strength, physics_cloth, physics_cloth_commands, physics_commands,
    physics_constraint_commands, physics_constraints, physics_continua, physics_continua_commands,
    physics_force_commands, physics_forces, physics_items, physics_particle_commands,
    physics_particles, physics_replicas, physics_runtime, physics_shatter, physics_shatter_presets,
    physics_smoke, physics_smoke_commands, physics_surface, physics_surface_cache,
    physics_surface_commands, physics_surface_mesh,
};
mod splats;
#[allow(unused_imports)]
pub use splats::{splat_cloud, splat_deform, splat_filter, splat_sort};
mod uv;
#[allow(unused_imports)]
pub(crate) use uv::corner_uv;
#[allow(unused_imports)]
pub use uv::{
    planar_texture, primitive_uv, uv_atlas, uv_box, uv_charts, uv_edit, uv_export, uv_maps, uv_ops,
    uv_peel, uv_pipe, uv_project, uv_relax, uv_seams, uv_symmetry, uv_tools,
};
/// Largest file read whole: interchange imports, Gaussian Splats captures
/// and VDB files. Text OBJ files of real models can be large;
/// the mesh validator's point/face budget still applies after parsing.
/// A text OBJ of 5 million polygons is about 500 MB, so this was raised
/// from 512 MiB; it only stops a file far bigger than any real model from
/// being read into memory whole.
/// Raised from 4 GiB with scene Open (hidden-limits B7): a 50M polygon OBJ
/// is 3-5 GB. What fits in memory is read.
pub(crate) const MAX_IMPORT_BYTES: u64 = 256 << 30;

pub use action_center::*;
mod curve_tools;
pub use align_tools::{
    GroundAlign, GroundMode, QuickAlign, QuickAlignKind, SelectionAxisMode, Tack, TackOptions,
};
#[allow(unused_imports)]
pub use curve_tools::{
    contour, curve_boolean, curve_commands, curve_convert, curve_edge_pieces, curve_edit,
    curve_fit, curve_ops, curves, edges_to_curves, patch, patch_live, path_tools, pen,
    pen_interactive, sketch, sketch_extrude, solid_sketch_editor, solid_sketch_store,
    solid_sketch_symmetry, text, topology_pen,
};
mod commands;
#[allow(unused_imports)]
pub use commands::{
    clipboard, command_args, command_exec, command_line, command_names, command_record,
    command_runtime, journal_parts, persistence, user_defaults,
};
#[allow(unused_imports)]
pub(crate) use commands::{
    document_state, history_completion, history_policy, history_settings, session_ownership,
    undo_history, undo_memory,
};
mod slicing;
pub use slicing::add_loop_split::add_loop_with;
#[allow(unused_imports)]
pub(crate) use slicing::support_edges;
#[allow(unused_imports)]
pub use slicing::{axis_slice, boolean, dicer, drill, multi_slice, path_slice, slice};
mod meshops;
#[allow(unused_imports)]
pub use meshops::meshop_cable_geometry;
#[allow(unused_imports)]
pub(crate) use meshops::meshop_cable_grow;
#[allow(unused_imports)]
pub use meshops::meshop_cable_sim;
pub use meshops::meshop_mdd;
#[allow(unused_imports)]
pub use meshops::meshop_python;
#[allow(unused_imports)]
pub use meshops::meshop_python_data;
// Its own line: the app and tests name WeightMapFalloff (#1376).
pub use meshops::meshop_weight_map_falloff;
#[allow(unused_imports)]
pub use meshops::volume_stack;
#[allow(unused_imports)]
pub use meshops::{
    eval_build, eval_graph, eval_state, evaluate, generator_ops, mesh_stack, mesh_stack_deform,
    mesh_stack_editor, mesh_stack_items, mesh_stack_selection, mesh_stack_tools, meshop_cage,
    meshop_cage_commands, meshop_channels, meshop_conditional_loop, meshop_curve_source,
    meshop_deformer_influence, meshop_effector, meshop_effector_controls, meshop_effector_settings,
    meshop_lattice, meshop_screw, meshop_selection, meshop_selection_items, meshop_stash,
    meshop_tool_chain, meshop_tool_pipe, meshop_types, meshop_uv_transform, meshop_wrap,
    procedural, screw_parts, script_mesh, splat_stack, stack_level, stack_steps,
};
#[allow(unused_imports)]
pub(crate) use meshops::{
    mesh_stack_builtin, meshop_arc, meshop_assign_selection_set, meshop_bend,
    meshop_bezier_deformer, meshop_bridge, meshop_chamfer_edit, meshop_create_uv_map,
    meshop_create_vertex_map, meshop_curve_boolean, meshop_curve_common, meshop_curve_constraint,
    meshop_curve_convert, meshop_curve_deform_common, meshop_curve_fill, meshop_curve_rebuild,
    meshop_curve_rebuild_spans, meshop_curve_slice, meshop_curve_sweep, meshop_curve_winding,
    meshop_cutter_common, meshop_deformer_common, meshop_edge_slide, meshop_edges_to_curves,
    meshop_flood_weight, meshop_geodesic_weight, meshop_hard_edge, meshop_lace, meshop_loop_slice,
    meshop_magnet, meshop_morph_influence, meshop_part_tag, meshop_pen_slice, meshop_polygon_type,
    meshop_primitive_slice, meshop_push_influence, meshop_radial_sweep, meshop_rotate_effector,
    meshop_scene, meshop_set_edge_weight, meshop_set_rgb, meshop_set_seam,
    meshop_set_vertex_normals, meshop_set_weight, meshop_spline_deformer, meshop_text,
    meshop_thicken, meshop_transform_effector, meshop_twist, meshop_uv_flip, meshop_uv_relax,
    meshop_uv_to_mesh, meshop_uv_unwrap_relax, meshop_vertex_map_common, primitive_ops,
    screw_heads, screw_marks,
};
mod scene_items;
pub use clipboard::{Clipboard, PastePlacement};
#[allow(unused_imports)]
pub use scene_items::{
    background_constraint, guides, identity, identity_block, item_common, item_common_channels,
    item_delete, item_extras, item_groups, item_list, item_merge, item_put, item_query,
    item_reference, item_shear, item_target, item_transform_ops, kept_records, kit_item, last_mesh,
    polygon_groups, profile, profile_preset, project, project_paths, scene, scene_index,
    scene_time, splat_bake_sequence, splat_item, stamped_items, static_mesh, statistics,
    statistics_edit, transform_stack, transform_stack_commands, usd_origin, vdb_write,
    vertex_map_order, volume, volume_bricks, volume_sequence,
};
#[allow(unused_imports)]
pub(crate) use scene_items::{identity_editor, splat_channels, volume_channels};
mod typeop;
pub use curve_edit::{AddGeometry, CurveEdit};
pub use text::{TextJustification, TextLocation, TextOutput, TextParameters, TextSplit};
#[allow(unused_imports)]
pub use typeop::{
    typeop_document, typeop_docx, typeop_effect, typeop_fonts, typeop_hyphen, typeop_layout,
    typeop_markup, typeop_op, typeop_tessellate,
};
mod primitives;
pub use pen::*;
#[allow(unused_imports)]
pub use primitives::{
    cone, cone_editor, ellipsoid, plane_item, primitive, primitive_shapes, shape_falloff, shapes,
    teapot, unit_insert,
};
#[allow(unused_imports)]
pub(crate) use primitives::{cone_grid, ellipsoid_editor, shape_editor};
pub use unit_insert::UnitShape;
mod render;
#[allow(unused_imports)]
pub(crate) use render::environment_channels;
pub use render::ocio_config;
#[allow(unused_imports)]
pub use render::{
    backdrop, camera_light, camera_light_defaults, camera_props, environment,
    light_path_expressions, locator, locator_shape, per_light_outputs, photometry, physical_sun,
    post_effects, render_outputs, render_passes, render_settings,
};
mod tools;
pub use tools::kit_tool;
#[allow(unused_imports)]
pub use tools::{
    active_task, channel_haul_session, click_start, drop_action, haul, numeric, scaffold,
    tool_card, tool_preset, tool_preset_user,
};
#[allow(unused_imports)]
pub(crate) use tools::{
    live_apply, mid_tool_undo, numeric_session, preset_store, tool_reset, tool_session, tool_yield,
};
mod cable;
#[allow(unused_imports)]
pub(crate) use cable::{
    cable_build, cable_bundle, cable_frames, cable_grow_tree, cable_inputs, cable_materials,
    cable_profiles, cable_sections, cable_sim_bake, cable_sim_newton, cable_sim_rod,
    cable_sim_scene, cable_strands, cable_ties, cable_topology,
};
pub use drop_action::DropAction;
pub mod editor;
pub use command_record::{CommandClass, CommandRecord, RecordLog, Source, StepRecords};
pub use history_settings::*;
mod geometry;
#[allow(unused_imports)]
pub(crate) use geometry::slice_cut;
#[allow(unused_imports)]
pub use geometry::{
    component_modes, fxhash, heat_geodesic, mesh, mesh_attributes, mesh_pack, mesh_slot,
    packed_mesh, polygon_kind, shared, topology, topology_cache,
};
pub mod polygons;
#[allow(unused_imports)]
pub use polygons::{
    auto_part, bevel, correspondence, detriangulate, extrude, fix_black_dots, inset, keyholes,
    live_extrude, loop_subdivide, mesh_cleanup, mesh_cleanup_ops, polygon, polygon_collapse,
    polygon_make, polygon_material, polygon_merge, polygon_part, polygon_remove, polygon_subdivide,
    polygon_tags, polygon_triple, polygon_unify, reduction, skeleton_tool, smart_inset,
    smooth_shift, spike, straight_skeleton, topology_cleanup, twist_bevel, vertex_commands,
    vertex_map_texture, vertex_normals,
};
#[allow(unused_imports)]
pub(crate) use polygons::{
    bevel_editor, bevel_profile, bevel_weld, flatten_ngons, flip, flip_it, polygon_align,
    polygon_quadruple, polygon_scale_offset, polygon_spin, polygon_split, reduction_editor,
    reduction_qem, smooth_shift_editor, spike_editor,
};
pub mod deformers;
#[allow(unused_imports)]
pub use deformers::{
    bend, deform, deform_finish, falloff, falloff_path, falloff_pattern, falloff_random,
    falloff_reach, falloff_screen, heat_weight, laplacian_smooth, poly_haul, poly_haul_modes,
    tweak,
};
pub mod interchange;
pub mod lxo;
pub use component_modes::{Mode, SetKind, SetRef};
pub use keyholes::{KeyholeSplit, has_keyholes, repeats_a_point, split_keyholes};
pub use polygon_kind::{CurveKind, PolygonRepresentation};
mod materials;
#[allow(unused_imports)]
pub use materials::shader_osl;
#[allow(unused_imports)]
pub use materials::{
    blender_principled, colour_math, cycles_noise, cycles_voronoi, dispersion, editor_color,
    gradient, material, material_values, process_occlusion, shader_eval, shader_func,
    shader_instances, shader_layer_menu, shader_library, shader_tree, shader_wgsl, shading,
    texture_locator,
};
pub mod subdivision;
pub use polygon::*;
pub mod nodes;
#[allow(unused_imports)]
pub use nodes::{
    graph_view, kit_links, material_graph, node_graph, node_graph_reader, node_material, node_view,
    node_view_board, node_view_commands, node_view_settings,
};
mod anim;
pub mod materialx;
pub mod openpbr;
#[allow(unused_imports)]
pub use anim::{
    anim_camera_channels, anim_commands, anim_curve, anim_edit, anim_graph, animation,
    channel_lock, channel_menu_edits, channel_set_values, channel_sets, channel_state, channels,
    haul_assign, layer_channels, time_tick, transform_channel,
};
pub use flatten_ngons::*;
pub use material::{Material, MaterialKind};
pub use polygon_material::*;
pub use polygon_tags::*;
pub use shader_tree::ShaderTreeEdit;
mod edges;
#[allow(unused_imports)]
pub use edges::{
    bridge, chamfer, diagonal_redirect, edge_bevel, edge_commands, edge_crease, edge_extend,
    edge_extrude, edge_insert, edge_relax, edge_slide, edge_zip,
};
#[allow(unused_imports)]
pub(crate) use edges::{bridge_commands, bridge_editor, edge_bevel_junctions};
pub mod duplication;
#[allow(unused_imports)]
pub use duplication::best_fit;
#[allow(unused_imports)]
pub(crate) use duplication::duplicate_hierarchy;
#[allow(unused_imports)]
pub use duplication::{
    duplicate, duplicate_copier, duplicate_items, duplicate_sweep, duplicate_transform,
    merge_instance, mesh_instance, radial, replica_carry, replicator, transform_duplicate,
};
pub use editor_color::EditorColor;
pub use polygon_part::*;
pub use polygon_unify::*;
pub use tag_selection::{TagRegion, TagSelection};
pub mod rigging;
#[allow(unused_imports)]
pub use rigging::{
    acs3_biped, acs3_controllers, acs3_ik, acs3_ikfk, acs3_links, acs3_panels, acs3_spline_spine,
    acs3_stretch, acs3_twist, character_rig, character_rig_commands, ik, ik_body, ik_commands,
    ik_joint, ik_switch, muscle, muscle_commands, muscle_rig, pose_tool, rig, rig_commands,
    rig_eval, rig_expression, rig_list, rig_schematic, rig_user_set, schematic_layout,
    schematic_pages, skeleton, skin, skin_bind, skin_commands, skin_influence, skin_weights,
};
pub mod command_registry;
pub use absolute_scaling::*;
#[allow(unused_imports)]
pub use command_registry::scene_sample;
#[allow(unused_imports)]
pub use command_registry::scene_snapshot;
pub use detriangulate::{DetriangulateOptions, DetriangulatePreset};
pub use edge_bevel::{
    CornerPattern, EdgeBevelMode, EdgeBevelOptions, EdgeBevelPreset, EdgeBevelResult,
    EdgeBevelSettings, EdgeBevelShape, EdgeBevelToolPreset, EdgeChamferToolPreset, EdgeEnd,
    edge_bevel_geometry, edge_bevel_with,
};
pub use edge_commands::{
    EdgeCommand, edge_bridge, edge_bridge_geometry, edge_command_geometry, edge_delete_geometry,
    edge_join_symmetric_geometry, edge_subdivide_geometry,
};
pub use edge_crease::edge_crease_geometry;
pub use edge_extend::{
    EXTEND_UV_MAP, EdgeExtendOptions, ExtendHandles, ExtendHaul, ExtendPlane, ExtendShape,
    ExtendUvs, edge_extend_at_zero, edge_extend_geometry, edge_extend_shaped,
};
pub use edge_extrude::{edge_extrude_geometry, edge_extrude_with};
pub use edge_relax::edge_relax_geometry;
pub use edge_slide::{
    SlideExtras, edge_slide_extra, edge_slide_geometry, edge_slide_weighted, edge_slide_with,
};
pub use mesh_cleanup::*;
pub use part_action_center::{PartBox, PartCenter, PartSource, part_clusters};
pub use polygon_collapse::*;
pub use polygon_merge::*;
pub use polygon_remove::*;
pub use polygon_subdivide::{
    SubdivideBoundary, SubdivideMethod, SubdivideOptions, SubdivideOutcome, SubdividePreset,
    UnsubdivideOptions, UnsubdividePreset,
};
pub use polygon_triple::*;
pub use set_position::*;
pub use skeleton_tool::{SkeletonMode, SkeletonOptions, SkeletonOutcome, skeleton_geometry};
pub mod kits;
#[allow(unused_imports)]
pub use kits::kit_fields;
#[allow(unused_imports)]
pub use kits::kit_meshop;
#[allow(unused_imports)]
pub use kits::kit_panel;
#[allow(unused_imports)]
pub use kits::kit_progress;
#[allow(unused_imports)]
pub use kits::kit_structure;
#[allow(unused_imports)]
pub use kits::{
    kit_commands, kit_folder, kit_import, kit_live, kit_manifest, kit_reference, kit_render,
    live_delta, render_renderer, render_snapshot,
};
pub mod meshblend;
pub use axis_slice::{AxisSlice, AxisSliceMode, axis_slice_bounds, axis_slice_planes};
pub use boolean::{BooleanOp, BooleanOptions, BooleanProblem, DriveMesh};
pub use drill::{DrillAxis, DrillKind, DrillOp, DrillOptions};
pub use duplicate::{
    Array, Circle, CloneLine, Copies, DuplicateParameters, Lathe, Mirror, MirrorMode, RadialArray,
    Sweep, UvsAround,
};
pub use edge_insert::{EdgeInsertOptions, add_loop, add_loop_ring, add_point, add_point_with};
pub use mesh_slot::{MeshSlot, MeshView};
pub use packed_mesh::{MeshRead, PackedBuilder, PackedMesh};
pub use path_slice::{
    CurveSlice, CutPath, PathCutResult, PathCutter, PenSlice, PrimitiveShape, PrimitiveSlice,
    ShapePlace, SliceAxis, SliceOperation, path_cut,
};
pub use polygon_make::*;
pub use profile::{
    CustomProfile, Profile, ProfileAxis, ProfileDimension, ProfileGroup, ProfilePick, ProfilePoint,
    ProfileShape, ProfileSource,
};
pub use slice::{
    EdgeSlice, LoopSlice, LoopSliceEdit, LoopSliceMode, OffsetSide, PlaneCut, PlaneSliceAxis,
    PolygonSlice, SliceParameters, SlicePoint, SliceShow,
};
pub use tweak::{
    TweakConnect, TweakElement, TweakGrab, TweakMirror, TweakMode, TweakOptions, TweakPlan,
    edge_loop_points, tweak_apply, tweak_mirror, tweak_mirror_points, tweak_plan, tweak_points,
    tweak_points_mirrored,
};
pub use vertex_commands::{
    MakeType, MergeOptions, ReorderMode, VERTEX_BEVEL_MAX_ROUND_LEVEL, VertexCommand,
    VertexMergePreset, WeldDrop, add_points, make_polygon_from_points, make_polygon_typed,
    sync_index_order, vertex_bevel_geometry, vertex_bevel_round, vertex_command_geometry,
    vertex_extrude_geometry, vertex_extrude_with, vertex_join_symmetric_geometry,
    vertex_merge_geometry, vertex_merge_with, vertex_slide_direction, vertex_slide_geometry,
    vertex_tear_geometry, weld_drag_geometry, weld_points,
};
pub mod preset;
pub use active_task::ActiveTask;
pub use bend::BendOptions;
pub use deform::{DeformPreset, PushNormals, SmoothMethod, SmoothOptions};
pub use deform_finish::{
    JitterOptions, LinearAlignOptions, LinearMode, QuantizeOptions, RadialAlignOptions, RadialMode,
    RelaxMeshOptions,
};
pub use editor::*;
pub use element_center::{CenterPress, element_axes, element_frame};
pub use falloff::{
    ActiveFalloff, CylinderFalloff, Falloff, FalloffShape, FalloffSymmetric, LinearFalloff,
    MixMode, RadialFalloff, SelectionFalloff, VertexMapFalloff, VertexMapMode,
};
pub use falloff_path::{CurvatureFalloff, PathFalloff};
pub use falloff_pattern::{GrayImage, ImageFalloff, NoiseFalloff};
pub use falloff_random::{RandomFalloff, RandomSource};
pub use falloff_reach::{CoplanarFalloff, ElementFalloff, SoftSelectionFalloff};
pub use falloff_screen::{AirbrushFalloff, LassoFalloff, LassoStyle, ScreenFalloff};
pub use mesh::*;
pub use multi_active::ComponentSelection;
pub use preset::reference_item;
pub use preset_store::{PresetKey, ToolPresets};
pub use primitive::*;
pub use primitive_shapes::*;
pub use primitive_uv::*;
pub use project::Project;
pub use radial::*;
pub use scene::*;
pub use selection::*;
pub use selection_sets::UseSetMode;
pub use shape_falloff::{FalloffSample, FalloffSpacing, ShapeFalloff, ShapeWeights};
pub use tool_preset::{PresetRow, PresetSession};
pub use tool_session::ToolSession;
pub use topology_pen::{PenEdit, PenMode, TopologyPenOptions};
pub use undo_history::History;
// The rest stays under `sculpt::` (its `Stroke` would clash with egui's in
// the app's glob imports).
pub use sculpt::{SculptBrush, SculptEdit, SculptItemEdit, SculptSettings};
pub use selections::shared_list::SharedList;
pub use shared::Shared;
pub use symmetry::{Side, SymmetrizeSide, Symmetry};
pub use tool_card::ToolCard;
pub type Result<T> = std::result::Result<T, String>;

pub use cone::*;
pub use inset::{InsetResult, inset_geometry, shift_geometry};
pub use mesh_attributes::*;
pub use mesh_cleanup_ops::{CleanupOption, CleanupResult, mesh_cleanup_geometry};
pub use smart_inset::{
    SmartInsetMode, SmartInsetParameters, SmartInsetResult, smart_inset_geometry,
};

pub use numeric_session::*;

pub use ellipsoid::*;

pub use element_state::{ElementKind, ElementMask, ElementOp, ElementState, Protection};
pub use shapes::*;

pub use spike::*;

pub use extrude::*;

pub use smooth_shift::*;

pub use bevel::*;

pub use twist_bevel::{
    TubeFrame, TwistAxis, TwistBevelOptions, TwistBevelPipe, TwistBevelResult, twist_bevel_frames,
    twist_bevel_geometry, twist_bevel_rings,
};

pub use bevel_editor::*;

pub use bevel_profile::*;

pub use correspondence::*;
pub use identity::*;

pub use identity_block::LazyIdentity;

pub use live_extrude::*;

pub use history_policy::*;
pub use mid_tool_undo::{ToolReopen, ToolTweaks};

pub use history_completion::*;

pub use mode_eligibility::*;

pub use bridge::*;

pub use pen_interactive::*;
pub use reduction::*;
pub use reduction_editor::*;
pub use remesh::{CountMode, OctreeMode, OctreeOptions, RemeshOp, RetopoOptions, VoxelOptions};

pub use chamfer::*;

pub use poly_haul::*;
pub use poly_haul_modes::{HaulAmount, HaulTarget, PolyHaulMode, poly_haul_mode_geometry};

pub mod solid_sketch;
pub use sketch_extrude::*;
pub use solid_sketch_editor::{SketchEdit, SketchSession};
