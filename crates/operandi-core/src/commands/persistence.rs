use crate::{Result, Scene};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{BufReader, Read, Write},
    path::Path,
};
/// Largest scene file read. Writing has no limit. This was a fixed 64 MiB
/// for writing and reading alike, which refused scenes of a few hundred
/// thousand polygons; reading is now checked section by section instead
/// (packed array lengths, string and point indices, `Scene::validate`),
/// and this only stops a file far bigger than any real scene from being
/// read into memory whole.
// Raised from 4 GiB (hidden-limits A2; Jason 2026-11-22: big scenes over
// 4 GB are common): scenes save at any size, and Open, crash recovery and
// the MCP bridge read whatever fits in memory. 256 GiB only stops a file
// with a damaged size from being read whole.
pub(super) const MAX_LOAD_BYTES: u64 = 256 << 30;
/// Newest native version this build reads and writes.
// Version numbers: renumber here (and in the tests that name them) when
// branches merge in another order. The physics stack (#698 to #862) took
// 97 to 106 on its branch and became 101 to 109 when it merged after
// main's 97 (stack rows), 99 (generators) and 100.
const CURRENT_VERSION: u32 = MOTION_BLUR_VERSION;

/// Version 166 (160 to 165 are taken by open branches; renumber at merge):
/// a camera's Motion Blur rows or a mesh's own motion blur rows
/// (motion_blur.rs, CP-21..CP-28). Older builds refuse the unknown fields;
/// a scene with neither keeps its older number.
const MOTION_BLUR_VERSION: u32 = 166;

fn has_motion_blur_rows(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        i.common.motion.is_some()
            || i.camera
                .as_ref()
                .is_some_and(|c| !c.motion_blur.is_default())
    })
}

/// Version 157: a Mesh Stack's node graph layout and its unplugged steps
/// (`MeshStack::layout`, `MeshOp::unplugged`, meshops/stack_layout.rs,
/// NG-459, NG-462). Older builds refuse the unknown fields; a scene
/// without either keeps its older number.
const STACK_GRAPH_VERSION: u32 = 157;

fn has_stack_graph(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        i.mesh_stack
            .as_ref()
            .is_some_and(|s| !s.layout.is_empty() || s.ops.iter().any(|o| o.unplugged))
    })
}

/// Version 159 (158 on its branch; renumbered at merge after the Mesh
/// Stack graph took 157): a Liquid's Push Bodies (physics_continua.rs).
/// A v158 build would leave the rigid bodies alone. Builds from 156 on wrote the
/// setting for liquids too without using it, so in an older file it is
/// taken as off ([`hold_old_liquids`]) instead of refused.
const LIQUID_PUSH_VERSION: u32 = 159;

fn has_liquid_push(scene: &Scene) -> bool {
    let pushes = |c: &crate::physics_continua::ContinuumSettings| c.push_bodies && c.kind.is_flip();
    (scene.items.iter()).any(|item| item.continuum().is_some_and(pushes))
}

/// A liquid from before version 159 leaves the bodies alone, as it did
/// when it was saved.
fn hold_old_liquids(doc: &mut Document) {
    if doc.version >= LIQUID_PUSH_VERSION {
        return;
    }
    for item in &mut doc.scene.items {
        if let Some(c) = item.continuum_mut()
            && c.kind.is_flip()
        {
            c.push_bodies = false;
        }
    }
}

/// Version 158 (157 on its branch): a Smoke Domain's or Liquid's CFL
/// Number and Max Substeps (physics_smoke.rs and physics_continua.rs). A
/// v157 build would drop them and take fine steps, as many as it takes.
const STEP_CAP_VERSION: u32 = 158;

fn has_step_cap(scene: &Scene) -> bool {
    use crate::physics_smoke::{OLD_CFL, OLD_MAX_SUBSTEPS};
    let old = |cfl: f64, most: u32| cfl == OLD_CFL && most == OLD_MAX_SUBSTEPS;
    scene.items.iter().any(|item| {
        item.smoke_domain()
            .is_some_and(|d| !old(d.cfl, d.max_substeps))
            || item
                .continuum()
                .is_some_and(|c| c.kind.is_flip() && !old(c.cfl, c.max_substeps))
    })
}

/// Version 156: a Material Body's Push Bodies (physics_continua.rs). A
/// v155 build would drop it and leave the rigid bodies alone.
const PUSH_BODIES_VERSION: u32 = 156;

fn has_push_bodies(scene: &Scene) -> bool {
    // Liquid (FLIP) leaves the setting aside.
    let pushes =
        |c: &crate::physics_continua::ContinuumSettings| c.push_bodies && !c.kind.is_flip();
    (scene.items.iter()).any(|item| item.continuum().is_some_and(pushes))
}

/// Version 155: a Smoke Domain's or Material Body's Grow (the solver
/// follows it past the domain, physics_smoke.rs and physics_continua.rs).
/// A v154 build would drop it and hold the simulation in the box.
const GROWING_DOMAIN_VERSION: u32 = 155;

fn has_growing_domain(scene: &Scene) -> bool {
    scene.items.iter().any(|item| {
        item.smoke_domain().is_some_and(|d| d.grow) || item.continuum().is_some_and(|c| c.grow)
    })
}

/// Version 154: a Stash step's stored mesh (`MeshOp::stash`,
/// meshop_stash.rs, NG-288a). Older builds refuse the unknown field; a
/// scene without one keeps its older number. (Main took 150 to 153 while
/// this branch waited.)
const STASH_VERSION: u32 = 154;

fn has_stash(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        i.mesh_stack
            .as_ref()
            .is_some_and(|s| s.ops.iter().any(|o| o.stash.is_some()))
    })
}

/// Version 153: a cloth's Method and Passes (Vertex Block Descent,
/// physics_cloth.rs). A v152 build would drop them and simulate XPBD.
const CLOTH_METHOD_VERSION: u32 = 153;

fn has_cloth_method(scene: &Scene) -> bool {
    use crate::physics::physics_cloth::{ClothMethod, PASSES};
    scene
        .items
        .iter()
        .filter_map(|item| item.cloth())
        .any(|c| c.method != ClothMethod::Xpbd || c.passes != PASSES)
}

/// Version 152: a Material Body's Method and Iterations (position-based
/// MPM, physics_continua.rs). A v151 build would refuse the unknown
/// fields.
const MPM_METHOD_VERSION: u32 = 152;

fn has_mpm_method(scene: &Scene) -> bool {
    scene
        .items
        .iter()
        .filter_map(|item| item.continuum())
        .any(|c| {
            c.method != crate::physics_continua::ContinuumMethod::Mls
                || c.iterations != crate::physics_continua::DEFAULT_ITERATIONS
        })
}

/// Version 151: wires from a kit node layer into a kit layer's port on a
/// material board (`nodes/kit_links.rs`, #1412). Older builds refuse a
/// wire from a layer; a scene without any keeps its older number.
const KIT_LAYER_WIRES_VERSION: u32 = 151;

/// Version 150: boxes taken off a material board's page
/// (`GroupNodes::removed`, node_view.rs, NG-201). Older builds refuse the
/// unknown field; a scene without any keeps its older number.
const BOARD_PAGE_VERSION: u32 = 150;

fn has_board_page_removals(scene: &Scene) -> bool {
    scene
        .shader_tree
        .node_views
        .values()
        .any(|g| !g.removed.is_empty())
}

/// Version 149: wire elbows on Schematic pages (`Workspace::elbows`,
/// schematic_elbows.rs, NG-135c). Older builds refuse the unknown field; a
/// scene without any keeps its older number.
const ELBOWS_VERSION: u32 = 149;

/// Version 148: notes on Schematic pages (`Workspace::notes`,
/// schematic_notes.rs, NG-135b). Older builds refuse the unknown field; a
/// scene without any keeps its older number.
const NOTES_VERSION: u32 = 148;

/// Version 147: Schematic pages that show live values
/// (`Workspace::show_values`, schematic_values.rs, NG-137). Older builds
/// refuse the unknown field; a scene without any keeps its older number.
const SHOW_VALUES_VERSION: u32 = 147;

fn has_show_values(scene: &Scene) -> bool {
    scene.animation.rig.workspaces.iter().any(|w| w.show_values)
}

/// Version 146: nodes pinned on a Schematic page (`Placement::pin`,
/// schematic_pin.rs, NG-212e). Older builds refuse the unknown field; a
/// scene without any keeps its older number.
const PINNED_NODES_VERSION: u32 = 146;

fn has_pinned_nodes(scene: &Scene) -> bool {
    scene
        .animation
        .rig
        .workspaces
        .iter()
        .flat_map(|w| &w.nodes)
        .any(|n| n.pin)
}

/// Version 145: group ports wired on one side and named after their
/// wires (`GroupPort::targets`, an empty `GroupPort::name`;
/// graph_group_ports.rs, NG-127e). Older builds refuse the unknown field
/// and the missing name; a scene without any keeps its older number.
const GROUP_PORT_SIDES_VERSION: u32 = 145;

fn has_group_port_sides(scene: &Scene) -> bool {
    scene
        .animation
        .rig
        .graph_groups
        .iter()
        .flat_map(|g| &g.ports)
        .any(|p| p.name.is_empty() || !p.targets.is_empty())
}

/// Version 144: meshes keep their vertex maps' order
/// (`MeshAttributes::map_order`, vertex_map_order.rs). Older builds refuse
/// the unknown field; a scene whose maps are all in name order keeps its
/// older number.
const MAP_ORDER_VERSION: u32 = 144;

fn has_map_order(scene: &Scene) -> bool {
    scene
        .items
        .iter()
        .any(|i| !i.mesh.attributes.map_order.is_empty())
}

/// Version 143: Layout Repeat and Reset can take effect at the last
/// authored key. Earlier native documents retain their original timing.
const LAYOUT_BOUNDARY_VERSION: u32 = 143;

/// Version 142: optional incoming weighted time solver. Ordinary curves
/// omit the key field and keep their older native version.
const BEZIER_TIME_VERSION: u32 = 142;

fn native_curves(scene: &Scene) -> impl Iterator<Item = &crate::anim_curve::Curve> {
    let anim = &scene.animation;
    anim.channels
        .values()
        .map(|channel| &channel.curve)
        .chain(anim.shadows.values())
        .chain(
            anim.rig
                .pieces
                .iter()
                .filter_map(|piece| piece.curve.as_ref()),
        )
}

fn has_layout_boundary(scene: &Scene) -> bool {
    native_curves(scene).any(|curve| curve.layout_boundary.is_some())
}

fn has_bezier_time(scene: &Scene) -> bool {
    native_curves(scene).any(|curve| {
        curve
            .keys
            .iter()
            .any(|key| key.bezier_time_in != crate::anim_curve::BezierTime::Precise)
    })
}

/// Version 141: an effector item's own Enable and settings
/// (`Effector::kind`, `enabled`, `settings`; meshop_effector_settings.rs,
/// EFX-01..03). Older builds refuse the unknown fields; a scene without
/// any keeps its older number.
const EFFECTOR_SETTINGS_VERSION: u32 = 141;

fn has_effector_settings(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        i.common
            .effector
            .as_deref()
            .is_some_and(|e| !e.kind.is_empty() || !e.enabled || !e.settings.is_empty())
    })
}

/// Version 140: kept group ports (`GraphGroup::ports`,
/// graph_group_ports.rs, NG-217). Older builds refuse the unknown field;
/// a scene without any keeps its older number.
const GROUP_PORTS_VERSION: u32 = 140;

fn has_group_ports(scene: &Scene) -> bool {
    scene
        .animation
        .rig
        .graph_groups
        .iter()
        .any(|g| !g.ports.is_empty())
}

/// Version 139: groups on the rig (`Rig::graph_groups`, graph_groups.rs,
/// NG-53). Older builds refuse the unknown field; a scene without any
/// keeps its older number.
const GRAPH_GROUPS_VERSION: u32 = 139;

fn has_graph_groups(scene: &Scene) -> bool {
    !scene.animation.rig.graph_groups.is_empty()
}

/// Version 138: a scene's OCIO config other than Standard (RP-01,
/// ocio_config.rs). Older builds refuse the unknown field; a Standard
/// scene keeps its older number.
const OCIO_CONFIG_VERSION: u32 = 138;

fn has_ocio_config(scene: &Scene) -> bool {
    !scene.render.ocio_config.is_standard()
}

/// Version 137: a scene image's Colorspace other than Default (RP-02,
/// image_colorspace.rs). Older builds refuse the unknown field; a scene
/// without any keeps its older number. (136 is taken by the effector
/// items, #1532; renumber if they merge in another order.)
const IMAGE_COLORSPACE_VERSION: u32 = 137;

fn has_image_colorspaces(scene: &Scene) -> bool {
    crate::render::image_colorspace::scene_has_colorspaces(scene)
}

/// Version 136: effector items (`ItemCommon::effector`,
/// meshop_effector.rs, MFP-05). Older builds refuse the unknown field; a
/// scene without any keeps its older number.
const EFFECTOR_ITEMS_VERSION: u32 = 136;

fn has_effector_items(scene: &Scene) -> bool {
    scene.items.iter().any(|i| i.is_effector())
}

/// Version 135: nodegraph ports on the rig (`Rig::graph_ports`,
/// graph_ports.rs, NG-64). Older builds refuse the unknown field; a scene
/// without any keeps its older number.
const GRAPH_PORTS_VERSION: u32 = 135;

fn has_graph_ports(scene: &Scene) -> bool {
    !scene.animation.rig.graph_ports.is_empty()
}

/// Version 134: item nodes' mapped channels on the rig (`Rig::node_maps`,
/// rig_node_maps.rs, NG-17a). Older builds refuse the unknown field; a
/// scene without any keeps its older number.
const NODE_MAPS_VERSION: u32 = 134;

fn has_node_maps(scene: &Scene) -> bool {
    !scene.animation.rig.node_maps.is_empty()
}

/// Version 133: a normal output's Normal Space (World, Camera, Image
/// Generation). Older builds refuse the unknown field, a clean refusal;
/// a scene without it keeps its older number.
const NORMAL_SPACE_VERSION: u32 = 133;

fn has_normal_space(scene: &Scene) -> bool {
    let outputs = &scene.shader_tree.outputs;
    outputs.values().any(|s| s.needs_v133())
}

/// Version 132: Weight Map Falloff items on Mesh Stack operations
/// (meshop_weight_map_falloff.rs, #1376).
const WEIGHT_MAP_FALLOFF_VERSION: u32 = 132;

fn has_weight_map_falloffs(scene: &Scene) -> bool {
    scene.has_weight_map_falloffs()
}

/// Version 131: a Noise falloff's Type (falloff_noise_type.rs). Only a
/// type other than Smooth needs it; an older build would read Smooth.
const NOISE_TYPE_VERSION: u32 = 131;

fn has_noise_types(scene: &Scene) -> bool {
    crate::deformers::falloff_noise_type::scene_has_noise_types(scene)
}

/// Version 130: stable polygon identities and Auto Rig Clay regions.
const RIG_CLAY_VERSION: u32 = 130;

fn has_rig_clay(scene: &Scene) -> bool {
    scene
        .character_rigs()
        .iter()
        .any(|rig| rig.clay_regions.is_some())
        || scene.items.iter().any(|item| {
            crate::rigging::acs3_rig_clay::has_polygon_ids(item.mesh.read().as_read().attributes())
        })
}

/// Version 129: Auto Rig naming and colour schemes and item colour overrides.
const RIG_SCHEMES_VERSION: u32 = 129;

fn has_rig_schemes(scene: &Scene) -> bool {
    scene.character_rigs().iter().any(|rig| {
        rig.alternate_names.is_some() || rig.colour_scheme.is_some() || !rig.item_colours.is_empty()
    })
}

/// Version 127: an Auto Rig's own module list (`CharacterRig::modules`,
/// acs3_modules.rs). A rig on its preset's list saves none and keeps its
/// older number.
const RIG_MODULES_VERSION: u32 = 127;

fn has_rig_modules(scene: &Scene) -> bool {
    scene
        .animation
        .rig
        .characters
        .iter()
        .any(|c| c.modules.is_some())
}

/// Version 126: Tags on Shader Tree layers (RS-T10, `LayerExtras::tags`).
const LAYER_TAGS_VERSION: u32 = 126;

fn has_layer_tags(scene: &Scene) -> bool {
    scene
        .shader_tree
        .nodes
        .iter()
        .any(|n| n.extras.tags.is_some())
}

/// Version 125: Transparent Background, the Volumes rows and the
/// Performance tab (cycles_extras.rs, RS-C27/C44/C45/C54/C56).
const RENDER_PERFORMANCE_VERSION: u32 = 125;

fn has_render_performance_rows(scene: &Scene) -> bool {
    scene.render.cycles.has_stage3_rows()
}

/// Version 124: the Render item's Cycles-only rows when they leave
/// Cycles' defaults (cycles_extras.rs, RS-C list).
const CYCLES_EXTRAS_VERSION: u32 = 124;

fn has_cycles_extras_rows(scene: &Scene) -> bool {
    !scene.render.cycles.is_default()
}

/// Version 123: the Render item's Antialiasing Filter and Filter Width
/// when they leave Gaussian 1.5 px (RS-S05).
const PIXEL_FILTER_VERSION: u32 = 123;

fn has_pixel_filter_rows(scene: &Scene) -> bool {
    scene.render.has_pixel_filter_rows()
}

/// Version 121: Haul column assignments (Channel Haul, CHL-183;
/// haul_assign.rs). A v120 build would forget them.
const HAUL_ASSIGNMENTS_VERSION: u32 = 121;

fn has_haul_assignments(scene: &Scene) -> bool {
    !scene.animation.hauls.is_empty()
}

/// Version 122: the Render item's Global Illumination rows (ambient,
/// indirect; global_illumination.rs). Older builds would refuse the
/// unknown `gi` field. (121 is taken by Channel Haul #1172.)
const GI_TAB_VERSION: u32 = 122;

fn has_gi_tab_rows(scene: &Scene) -> bool {
    !scene.render.gi.is_default()
}

/// Version 120: a Surface or Curve Generator with Max Points (#1168,
/// generator.rs). A v119 build would refuse the unknown field.
const GENERATOR_LIMIT_VERSION: u32 = 120;

fn has_generator_limits(scene: &Scene) -> bool {
    scene
        .items
        .iter()
        .filter_map(|item| item.generator.as_deref())
        .any(|g| g.max_points != 0)
}

/// Version 119: an item's transform stack with added Position, Rotation
/// or Scale entries (#1074, transform_stack.rs). A v118 build would drop
/// the entries and place the item differently.
const TRANSFORM_STACK_VERSION: u32 = 119;

fn has_transform_stack(scene: &Scene) -> bool {
    scene
        .items
        .iter()
        .any(|item| item.transform_stack.is_some())
}

/// Version 118: locked channels (Channels list CHL-84, CHL-97).
const CHANNEL_LOCK_VERSION: u32 = 118;

fn has_locked_channels(scene: &Scene) -> bool {
    !scene.animation.locked.is_empty()
}

/// Version 117: explicitly changed liquid quality settings.
const LIQUID_QUALITY_VERSION: u32 = 117;

fn has_liquid_quality_settings(scene: &Scene) -> bool {
    scene
        .items
        .iter()
        .filter_map(|item| item.continuum())
        .any(|settings| {
            !settings.apic
                || !settings.reseed
                || settings.surface_tension != 0.0
                || settings.narrow_band != 0
        })
}

/// Version 116: optional material law parameters for sand, snow, soil and slurry.
const MATERIAL_VALUES_VERSION: u32 = 116;

fn has_fine_material_values(scene: &Scene) -> bool {
    scene
        .items
        .iter()
        .filter_map(|item| item.continuum())
        .any(|settings| settings.has_fine_material_settings())
}

/// Version 115: Particle Surface items.
const PARTICLE_SURFACE_VERSION: u32 = 115;

fn has_particle_surfaces(scene: &Scene) -> bool {
    scene.items.iter().any(|item| item.is_particle_surface())
}

/// Version 114: a null driver binding takes the default declared by the kit.
const KIT_DRIVER_DEFAULTS_VERSION: u32 = 114;

const KIT_PACKAGES_VERSION: u32 = 113;
/// Version 112: editable falloff curves, in tool context and falloff items.
const FALLOFF_CURVE_VERSION: u32 = 112;
/// Version 111 adds optional Fill and Fill Color to locator Draw Options.
const LOCATOR_FILL_VERSION: u32 = 111;
fn has_locator_fill_settings(scene: &Scene) -> bool {
    scene.items.iter().any(|item| {
        item.common
            .extras
            .draw_options
            .as_ref()
            .is_some_and(crate::item_extras::DrawOptions::has_fill_settings)
    })
}
/// Version 110: Mesh Stack falloffs are read in the mesh item's own space,
/// their transforms as item-space placements (FLS-01/02). Nothing new is
/// stored; the same numbers mean something else, so a scene that a v109
/// build, reading falloffs in the world, would shape differently is
/// stamped 110, and an older one has its falloffs placed so they act as
/// they did (meshop_falloff_item_space.rs, FLS-Q-OLD). A scene where both
/// readings agree keeps its older number.
const FALLOFF_ITEM_SPACE_VERSION: u32 = 110;
/// Version 109: bodies that start asleep until hit (`start_asleep`,
/// physics_items.rs); a v108 build would drop the setting.
const ACTIVATION_VERSION: u32 = 109;
fn has_v109_activation(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        matches!(
            i.common.physics.as_deref(),
            Some(crate::physics_items::PhysicsData::Body(b)) if b.start_asleep
        )
    })
}
/// Version 108: Bond Breaks particle emitters (physics_particles.rs,
/// stage 8c), a new emitter type a v107 build would refuse; a scene
/// without one keeps its number.
const BREAKS_VERSION: u32 = 108;
fn has_v108_breaks(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        matches!(
            i.common.physics.as_deref(),
            Some(crate::physics_items::PhysicsData::Emitter(e))
                if e.shape == crate::physics_particles::EmitterShape::Breaks
        )
    })
}
/// Version 107: Smoke Domains and smoke sources (physics_smoke.rs, stage
/// 9), two more kinds of physics block. A v106 build would refuse the
/// unknown variants; a scene without them keeps its number.
const SMOKE_VERSION: u32 = 107;
fn has_v107_smoke(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        matches!(
            i.common.physics.as_deref(),
            Some(
                crate::physics_items::PhysicsData::SmokeDomain(_)
                    | crate::physics_items::PhysicsData::SmokeSource(_)
            )
        )
    })
}
/// Version 106: material bodies, sand, snow, soil and liquids
/// (physics_continua.rs, stages 8 and 10), one more kind of physics block.
/// A v105 build would refuse the unknown variant; a scene without them
/// keeps its number.
const CONTINUUM_VERSION: u32 = 106;
fn has_v106_continua(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        matches!(
            i.common.physics.as_deref(),
            Some(crate::physics_items::PhysicsData::Continuum(_))
        )
    })
}
/// Version 105: the Bond constraint type (physics_constraints.rs, stage
/// 8b). A v104 build would refuse the unknown type; a scene without bonds
/// keeps its number.
const BOND_VERSION: u32 = 105;
fn has_v105_bonds(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        matches!(
            i.common.physics.as_deref(),
            Some(crate::physics_items::PhysicsData::Constraint(c))
                if c.kind == crate::physics_constraints::ConstraintType::Bond
        )
    })
}
/// A solver computing on the graphics card (`DynamicsSolver::compute`,
/// physics stage 7) came between cloth (104) and bonds (105): a v104
/// build would drop the setting, so it needs 105 (review of #862).
fn has_v105_gpu_compute(scene: &Scene) -> bool {
    (scene.items.iter())
        .filter_map(|i| i.dynamics_solver())
        .any(|s| s.compute != crate::physics_items::SolverCompute::Cpu)
}
/// Version 104: cloth (physics_cloth.rs), one more kind of physics block.
/// A v103 build would refuse the unknown variant; a scene without cloth
/// keeps its number.
const CLOTH_VERSION: u32 = 104;
fn has_v104_cloth(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        matches!(
            i.common.physics.as_deref(),
            Some(crate::physics_items::PhysicsData::Cloth(_))
        )
    })
}
/// Version 103: Particles items and Particle Emitters
/// (physics_particles.rs), two more kinds of physics block. A v102 build
/// would refuse the unknown variants; a scene without them keeps its
/// number.
const PARTICLE_VERSION: u32 = 103;
fn has_v103_particles(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        i.is_particle_emitter()
            || matches!(
                i.common.physics.as_deref(),
                Some(
                    crate::physics_items::PhysicsData::Particles(_)
                        | crate::physics_items::PhysicsData::Emitter(_)
                )
            )
    })
}
/// Version 102: Dynamics Force items (physics_forces.rs) and body goals.
/// A v101 build would refuse the new data. Scenes without forces or goals
/// keep their older number.
const FORCE_VERSION: u32 = 102;
fn has_v102_forces(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        i.is_physics_force()
            || match i.common.physics.as_deref() {
                Some(crate::physics_items::PhysicsData::Force(_)) => true,
                Some(crate::physics_items::PhysicsData::Body(b)) => b.has_goal_settings(),
                _ => false,
            }
    })
}
/// Version 101: Dynamics Constraint items (physics_constraints.rs). A v100
/// build would refuse the unknown kind. Scenes without constraints keep
/// their older number.
const CONSTRAINT_VERSION: u32 = 101;
fn has_v101_constraints(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        i.is_physics_constraint()
            || matches!(
                i.common.physics.as_deref(),
                Some(crate::physics_items::PhysicsData::Constraint(_))
            )
    })
}
/// The AVBD solver (`DynamicsSolver::method`) came after version 96 and
/// before constraints: an older build would drop the setting, so it
/// needs 101 (review of #862).
fn has_v101_avbd(scene: &Scene) -> bool {
    (scene.items.iter())
        .filter_map(|i| i.dynamics_solver())
        .any(|s| s.method != crate::physics_items::SolverMethod::Rapier)
}
/// Version 100: operation names and geometric selection coordinate spaces.
const STACK_ROW_PROPERTIES_VERSION: u32 = 100;
// The parity branch originally wrote these same fields as version 97.
const FIRST_STACK_ROW_PROPERTIES_VERSION: u32 = 97;

fn has_stack_row_properties(scene: &Scene) -> bool {
    let ops = scene
        .items
        .iter()
        .flat_map(|i| &i.mesh_stack)
        .flat_map(|s| &s.ops);
    let groups = scene
        .selection_items
        .items
        .iter()
        .filter_map(|i| match &i.kind {
            crate::meshop_selection::SelKind::Group { rows, .. } => Some(rows),
            _ => None,
        });
    ops.clone().any(|op| op.name.is_some())
        || ops
            .flat_map(|op| &op.selection)
            .chain(groups.flatten())
            .any(|row| row.space.is_some())
}

/// Version 99: Surface and Curve Generator items (`Item::generator`) and
/// Push Apart items (`Item::push_apart`), and Instancers with Any Item
/// Type on, per-instance time, copy overrides or viewport detail. An
/// older build would refuse the unknown field; a scene without one keeps
/// its older number.
const GENERATOR_VERSION: u32 = 99;
fn has_v99_generators(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        i.makes_points()
            || i.replicator.as_ref().is_some_and(|r| {
                r.any_item || !r.time.is_default() || !r.overrides.is_empty() || !r.lod.is_default()
            })
    })
}
/// Version 96: rigid-body physics (physics_items.rs): Dynamics Solver
/// items and the body block on mesh and locator items. A v95 build would
/// refuse the unknown fields; a scene with neither keeps its older number.
/// (Leo's branch had 93, then 95; main took 93-95 first, 2026-12-06.)
const PHYSICS_VERSION: u32 = 96;
fn has_v96_physics(scene: &Scene) -> bool {
    scene
        .items
        .iter()
        .any(|i| i.is_dynamics_solver() || i.common.physics.is_some())
}
/// Version 95: a work plane aligned onto a slanted selection keeps its
/// turn (`Workplane::rotation`, Work Plane spec WP-20..28). A v94 build
/// would refuse the unknown field; a scene whose work plane lies on a
/// major plane keeps its older number.
const WORKPLANE_FRAME_VERSION: u32 = 95;
/// Version 94: a scene with big mesh lists is saved with them outside its
/// JSON, as raw blocks (block_file.rs). Not a thing a scene holds but a
/// way its file is laid out, so it is the writer that stamps it
/// (`write_document`), not `native_version`; a scene encoded in memory,
/// a preset and a scene with no big mesh are plain JSON at their older
/// number.
const BLOCKS_VERSION: u32 = 94;
/// Version 93: big vertex normal maps written packed (mesh_pack.rs), as
/// points, polygons and UV maps have been since 34. A v92 build reads a
/// normal map only as arrays and would refuse the packed form; a scene
/// with no big normal map keeps its older number. This build reads both
/// forms at any version.
const PACKED_NORMALS_VERSION: u32 = 93;
fn has_v93_packed_normals(scene: &Scene) -> bool {
    scene
        .items
        .iter()
        .any(|i| crate::mesh_pack::mesh_packs_normals(&i.mesh))
}
/// Version 92: Tight Conversion on Mesh Stack selection rows
/// (`SelLink::tight`, GitHub #502). A v91 build would refuse the unknown
/// field; a scene with no tight row keeps its older number.
const TIGHT_CONVERT_VERSION: u32 = 92;
fn has_v92_tight_convert(scene: &Scene) -> bool {
    use crate::meshop_selection::SelKind;
    let op_rows = scene
        .items
        .iter()
        .flat_map(|i| &i.mesh_stack)
        .flat_map(|s| &s.ops)
        .flat_map(|o| &o.selection);
    let group_rows = scene
        .selection_items
        .items
        .iter()
        .filter_map(|i| match &i.kind {
            SelKind::Group { rows, .. } => Some(rows),
            _ => None,
        })
        .flatten();
    op_rows.chain(group_rows).any(|l| l.tight)
}
/// Version 91: Static Mesh items (`ItemCommon::static_mesh`,
/// static_mesh.rs, HS-14). A v90 build would refuse the unknown field; a
/// scene with none keeps its older number.
const STATIC_MESH_VERSION: u32 = 91;
fn has_v91_static_mesh(scene: &Scene) -> bool {
    scene.items.iter().any(|i| i.is_static_mesh())
}
/// Version 90: plain Locators (`LocatorKind::Plain`) and locator Display
/// Size / Shape settings (`ItemCommon::locator_shape`, locator_shape.rs,
/// LS-08). A v89 build would refuse both; a scene with neither keeps its
/// older number.
const LOCATOR_SHAPE_VERSION: u32 = 90;
fn has_v90_locator_shapes(scene: &Scene) -> bool {
    scene
        .items
        .iter()
        .any(|i| i.is_plain_locator() || i.common.locator_shape.is_some())
}
/// Version 89: kit materials in the Shader Tree (`LayerExtras::kit`,
/// kit_materials.rs). A v88 build would refuse the unknown field; a scene
/// with none keeps its older number.
const KIT_MATERIAL_VERSION: u32 = 89;
fn has_v89_kit_material(scene: &Scene) -> bool {
    scene
        .shader_tree
        .nodes
        .iter()
        .any(|n| n.extras.kit.is_some())
}
/// Version 88: an imported LXO's records kept for kits (`Scene::lxo_kept`,
/// lxo/kept.rs). A v87 build would refuse the unknown field; a scene
/// without them keeps its older number.
const LXO_KEPT_VERSION: u32 = 88;
fn has_v88_lxo_kept(scene: &Scene) -> bool {
    !scene.lxo_kept.is_empty()
}
/// Version 87: the Auto Rig's retargeting (`CharacterRig::retarget`,
/// acs3_retarget.rs). A v86 build would refuse the unknown field; a scene
/// with no retargeting keeps its older number.
const RETARGET_VERSION: u32 = 87;
fn has_v87_retarget(scene: &Scene) -> bool {
    scene
        .animation
        .rig
        .characters
        .iter()
        .any(|c| c.retarget.is_some())
}
/// Version 86: the Auto Rig's bind meshes, attachments and resolutions
/// (`CharacterRig::bind_meshes`, `attachments`, `resolutions`; acs3_bind.rs,
/// acs3_attach.rs). A v85 build would refuse the unknown field; a scene
/// whose rigs have none keeps its older number.
const BIND_MESHES_VERSION: u32 = 86;
fn has_v86_bind_meshes(scene: &Scene) -> bool {
    scene.animation.rig.characters.iter().any(|c| {
        !c.bind_meshes.is_empty() || !c.attachments.is_empty() || !c.resolutions.is_empty()
    })
}
/// Version 85: variant selections and payload state on items from USD
/// (`UsdOrigin::selections`, `payload`, `unloaded`; usd_variant_switch.rs). A v84 build would
/// refuse the unknown field; a scene with none keeps its older number.
const USD_VARIANTS_VERSION: u32 = 85;
fn has_v85_variant_selections(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        i.usd_origin
            .as_ref()
            .is_some_and(|o| !o.selections.is_empty() || o.payload || o.unloaded.is_some())
    })
}
/// Version 84: Reference items (`Item::reference`, reference_item.rs). A
/// v83 build would refuse the unknown field; a scene with no Reference
/// item keeps its older number.
const REFERENCE_VERSION: u32 = 84;
fn has_v84_reference(scene: &Scene) -> bool {
    scene.items.iter().any(|i| i.reference.is_some())
}
/// Version 83: imported items' USD origins (`Item::usd_origin`,
/// usd_origin.rs). A v82 build would refuse the unknown field; a scene
/// with no item imported from USD keeps its older number.
const USD_ORIGIN_VERSION: u32 = 83;
fn has_v83_usd_origin(scene: &Scene) -> bool {
    scene.items.iter().any(|i| i.usd_origin.is_some())
}
/// Version 82: item shear (`Transform::shear`, item_shear.rs). A v81 build
/// would refuse the unknown field; a scene with no skewed item keeps its
/// older number.
const ITEM_SHEAR_VERSION: u32 = 82;
fn has_v82_shear(scene: &Scene) -> bool {
    scene
        .items
        .iter()
        .any(|i| !crate::item_shear::is_none(&i.transform.shear))
}
/// Version 81: deformers and a proxy on VDB Volumes (`Item::mesh_stack`
/// and `Volume::proxy` on a volume item, volume_stack.rs). A v80 build
/// would refuse the stack (and the unknown field); a volume without
/// either keeps its older number.
const VOLUME_DEFORMERS_VERSION: u32 = 81;
fn has_v81_volume_deformers(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        i.volume
            .as_deref()
            .is_some_and(|v| v.proxy != 0 || i.mesh_stack.is_some())
    })
}
/// Version 80: the Auto Rig's spline spine (`CharacterRig::spine_rig`,
/// acs3_spline_spine.rs). A v79 build would refuse the unknown field.
const SPLINE_SPINE_VERSION: u32 = 80;
fn has_v80_spline_spine(scene: &Scene) -> bool {
    scene
        .animation
        .rig
        .characters
        .iter()
        .any(|c| !c.spine_rig.is_empty())
}
/// Version 79: settings added when the kit ports were completed (VDB
/// Volume sequences, Gamma and Cache Frames; ...). A v78 build would
/// refuse the unknown fields; a scene that leaves them at their defaults
/// keeps its older number.
const PORT_GAPS_VERSION: u32 = 79;
fn has_v79_port_gaps(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        i.volume.as_deref().is_some_and(|v| {
            v.sequence
                || v.frame_offset != 0
                || v.gamma != 1.0
                || v.cache_frames != crate::volume::DEFAULT_CACHE_FRAMES
        })
    })
}
/// Version 78: a render pass group's item list (`PassGroup::items`,
/// GitHub #188). A v77 build would refuse the unknown field; a scene
/// whose pass groups list no items keeps its older number.
const PASS_GROUP_ITEMS_VERSION: u32 = 78;
fn has_v78_pass_items(scene: &Scene) -> bool {
    scene
        .render_passes
        .groups
        .iter()
        .any(|g| !g.items.is_empty())
}
/// Version 77: kit renderers' own settings (`RenderSettings::
/// renderer_settings`, Hydra step H2). A v76 build would refuse the
/// unknown field.
const RENDERER_SETTINGS_VERSION: u32 = 77;
fn has_v77_renderer_settings(scene: &Scene) -> bool {
    !scene.render.renderer_settings.is_empty()
}
/// Version 76: Auto Rig controllers (`CharacterRig::controllers` and
/// Controller locators, acs3_controllers.rs). A v75 build would refuse the
/// unknown field and locator kind.
const RIG_CONTROLLERS_VERSION: u32 = 76;
fn has_v76_controllers(scene: &Scene) -> bool {
    scene
        .animation
        .rig
        .characters
        .iter()
        .any(|c| !c.controllers.is_empty())
        || scene
            .items
            .iter()
            .any(|i| i.locator == Some(crate::locator::LocatorKind::Controller))
}
/// Version 75: Mesh Stack selection items and links (`Scene::
/// selection_items`, `MeshOp::selection`, meshop_selection_items.rs). An
/// op's own Select by Index and selection ops (older versions) are read
/// and become items. A v74 build would refuse the unknown fields; a scene
/// with no selection rows keeps its older number.
const SELECTION_ITEMS_VERSION: u32 = 75;
fn has_v75_selection_items(scene: &Scene) -> bool {
    !scene.selection_items.is_empty()
        || scene.items.iter().any(|i| {
            i.mesh_stack
                .iter()
                .flat_map(|s| &s.ops)
                .any(|o| !o.selection.is_empty())
        })
}
/// Version 74: Mesh Stack falloff rows' own settings (GitHub #118,
/// `ChainLink::enable`, `invert` and the Override blend). A v73 build would
/// refuse the unknown fields or blend; a scene whose rows are all on, not
/// inverted and not Override keeps its older number.
const FALLOFF_ROWS_VERSION: u32 = 74;
fn has_v74_falloff_rows(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        i.mesh_stack
            .iter()
            .flat_map(|s| &s.ops)
            .flat_map(|o| &o.falloffs)
            .any(|l| l.uses_row_settings())
    })
}
/// Version 73: render pass groups (`Scene::render_passes`,
/// render_passes.rs). A v72 build would refuse the unknown field.
/// (70-72 are the kit renderer, VDB Volumes and Gaussian Splats.)
const RENDER_PASSES_VERSION: u32 = 73;
fn has_v73_render_passes(scene: &Scene) -> bool {
    !scene.render_passes.is_default()
}
/// Version 72: Gaussian Splats items (`Item::splats`, splat_item.rs). A
/// v71 build would refuse the unknown field; a scene without one keeps its
/// older number.
const SPLATS_VERSION: u32 = 72;
fn has_v72_splats(scene: &Scene) -> bool {
    scene.items.iter().any(|i| i.splats.is_some())
}
/// Version 71: VDB Volume items (`Item::volume`, volume.rs). A v70 build
/// would refuse the unknown field; a scene without one keeps its older
/// number.
const VOLUME_VERSION: u32 = 71;
fn has_v71_volumes(scene: &Scene) -> bool {
    scene.items.iter().any(|i| i.volume.is_some())
}
/// Version 70: the Render item's Renderer choice (`RenderSettings::
/// renderer`, renderer kits). A v69 build would refuse the unknown field;
/// a scene rendering with Cycles keeps its older number.
const RENDERER_VERSION: u32 = 70;
fn has_v70_renderer(scene: &Scene) -> bool {
    scene.render.uses_kit_renderer()
}
/// Version 69: falloff items and the Mesh Stack ops' Tool Chain links
/// (`Item::falloff`, `MeshOp::falloffs`, meshop_tool_chain.rs). A v68
/// build would refuse the unknown fields; a scene without either keeps
/// its older number.
const FALLOFF_ITEMS_VERSION: u32 = 69;
fn has_v69_falloffs(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        i.falloff.is_some()
            || i.mesh_stack
                .iter()
                .flat_map(|s| &s.ops)
                .any(|o| !o.falloffs.is_empty())
    })
}
/// Version 68: Bloom and Glare (`RenderSettings::post`, post_effects.rs).
/// A v67 build would refuse the unknown field; a scene with both off at
/// their defaults keeps its older number.
const POST_EFFECTS_VERSION: u32 = 68;
fn has_v68_post_effects(scene: &Scene) -> bool {
    !scene.render.post.is_default()
}
/// Version 67: Schematic workspaces and node places (`Rig::workspaces`,
/// schematic_pages.rs, SC-91). A v66 build would refuse the unknown field.
const SCHEMATIC_PAGES_VERSION: u32 = 67;
fn has_v67_workspaces(scene: &Scene) -> bool {
    !scene.animation.rig.workspaces.is_empty()
}
/// Version 66: channel sets (`Animation::channel_sets`, channel_sets.rs,
/// CP-70). A v65 build would refuse the unknown field.
const CHANNEL_SETS_VERSION: u32 = 66;
fn has_v66_channel_sets(scene: &Scene) -> bool {
    !scene.animation.channel_sets.is_empty() || scene.animation.current_set.is_some()
}
/// Version 65: every surface's MaterialX graph and its bindings
/// (`Document::material_graphs`, materialx/saved.rs; materials stage 4).
/// A v64 build would refuse the unknown field.
const SAVED_GRAPHS_VERSION: u32 = 65;
/// Version 64: multiresolution meshes (`Item::multires`, multires.rs). A
/// v63 build would refuse the unknown field; a scene without one keeps its
/// older number.
const MULTIRES_VERSION: u32 = 64;
fn has_v64_multires(scene: &Scene) -> bool {
    scene.items.iter().any(|i| i.multires.is_some())
}
/// Version 63: character rigs (`Rig::characters`, character_rig.rs) and
/// their Guide locators. A v62 build would refuse the unknown field.
const CHARACTER_RIG_VERSION: u32 = 63;
fn has_v63_characters(scene: &Scene) -> bool {
    !scene.animation.rig.characters.is_empty()
        || scene
            .items
            .iter()
            .any(|i| i.locator == Some(crate::locator::LocatorKind::Guide))
}
/// Version 62: rig pieces and pivots (`Animation::rig`, rig.rs). A v61
/// build would refuse the unknown field.
const RIG_VERSION: u32 = 62;
fn has_v62_rig(scene: &Scene) -> bool {
    // Joints (SK-10) came in with the rig, before 62 was released.
    !scene.animation.rig.is_default() || scene.items.iter().any(|i| i.is_joint())
}
/// Version 61: graph editor data (curve behaviours, cycles, weighted or
/// manual handles, shadows). A v60 build would refuse the unknown fields.
const GRAPH_EDITOR_VERSION: u32 = 61;
fn has_v61_graph(scene: &Scene) -> bool {
    scene.animation.has_graph_editor_data()
}
/// Version 60: animation (`Scene::animation`: key curves, time settings,
/// markers). An older build would refuse the unknown field; a scene with
/// no animation keeps its older number.
const ANIMATION_VERSION: u32 = 60;
fn has_v60_animation(scene: &Scene) -> bool {
    !scene.animation.is_default()
}
/// Version 59: the scene's Guides (G9 GD-3, `Scene::guides`). An older
/// build would refuse the unknown field; a scene with default guides keeps
/// its older number.
const GUIDES_VERSION: u32 = 59;
fn has_v59_guides(scene: &Scene) -> bool {
    !scene.guides.is_default()
}
/// Version 58: Replicator items (G8 RP-1, `Item::replicator`). An older
/// build would refuse the unknown field; a scene without one keeps its
/// older number.
const REPLICATOR_VERSION: u32 = 58;
fn has_v58_replicators(scene: &Scene) -> bool {
    scene.items.iter().any(|i| i.replicator.is_some())
}
/// Version 57: live patch polygons (G7 PC-7, `PolygonRepresentation::Patch`)
/// and a mesh's Patch Subdivisions. An older build would refuse the
/// unknown polygon kind or field; a scene without either keeps its older
/// number.
const PATCH_POLYGON_VERSION: u32 = 57;
fn has_v57_patches(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        i.subdivision
            .as_ref()
            .is_some_and(|s| s.patch_subdivisions != crate::patch_live::DEFAULT_CELLS)
            || (!i.mesh.is_packed() && crate::patch_live::has_patches(&i.mesh))
    })
}
/// Version 56: Material Groups' node views (free MaterialX nodes, wires,
/// box places; `ShaderTree::node_views`, node_view.rs). An older build
/// would refuse the unknown field; a scene without any keeps its older
/// number.
const NODE_VIEW_VERSION: u32 = 56;
fn has_v56_node_views(scene: &Scene) -> bool {
    !scene.shader_tree.node_views.is_empty()
}
/// Version 55: render outputs group D (Illumination / Diffuse Shading
/// (Unshadowed), Light Path Expressions and its expression, Shaded AA
/// Samples). Older builds refuse the unknown effect or field, a clean
/// refusal; a scene without any keeps its older number.
const RENDER_OUTPUTS_D_VERSION: u32 = 55;
fn has_v55_outputs(scene: &Scene) -> bool {
    use crate::shader_tree::NodeKind;
    let tree = &scene.shader_tree;
    tree.outputs.values().any(|s| s.needs_v55())
        || tree
            .nodes
            .iter()
            .any(|n| matches!(n.kind, NodeKind::RenderOutput(e) if e.needs_v55()))
}
/// Version 54: node graphs kept as MaterialX text (`StoredGraph::materialx`,
/// materials architecture slice 1). An older build would drop the text
/// without a word, so it must refuse the file; a scene without any keeps
/// its older number.
const MATERIALX_GRAPH_VERSION: u32 = 54;
fn has_v54_materialx_graphs(scene: &Scene) -> bool {
    scene
        .shader_tree
        .node_graphs
        .graphs
        .iter()
        .any(|g| g.materialx.is_some())
}
/// Version 52: material-value Render Outputs (`OutputEffect::material_value`,
/// material_values.rs). Older builds refuse the unknown effect, a clean
/// refusal; a scene without any keeps its older number.
const MATERIAL_VALUE_OUTPUTS_VERSION: u32 = 52;
fn has_v52_material_values(scene: &Scene) -> bool {
    scene.shader_tree.nodes.iter().any(|n| {
        matches!(
            n.kind,
            crate::shader_tree::NodeKind::RenderOutput(e) if e.material_value().is_some()
        )
    })
}
/// Version 53: the Cycles built-in Render Outputs (Illumination, UV
/// Coordinates, Segment ID, Cryptomatte) and the per-output Colorspace and
/// Cryptomatte settings (render_outputs.rs). Older builds refuse the
/// unknown effect or field, a clean refusal; a scene without any keeps its
/// older number.
const RENDER_OUTPUTS_V2_VERSION: u32 = 53;
fn has_v53_outputs(scene: &Scene) -> bool {
    use crate::shader_tree::NodeKind;
    let tree = &scene.shader_tree;
    tree.outputs.values().any(|s| s.needs_v53())
        || tree
            .nodes
            .iter()
            .any(|n| matches!(n.kind, NodeKind::RenderOutput(e) if e.needs_v53()))
}
/// Version 51: Mesh Instances (`Item::instance_of`, mesh_instance.rs).
/// Older builds refuse the unknown field, a clean refusal; a scene without
/// any keeps its older number.
const MESH_INSTANCE_VERSION: u32 = 51;
fn has_v51_instances(scene: &Scene) -> bool {
    scene.items.iter().any(|i| i.instance_of.is_some())
}
/// Version 50: Mesh Stack selection ops inside an op (until version 75
/// made them items). Read back as inline rows: before 50 an op could hold
/// only its own Select by Index, the first row.
const SELECTION_OPS_VERSION: u32 = 50;
fn has_v50_selops(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        i.mesh_stack.iter().flat_map(|s| &s.ops).any(|o| {
            o.selection.iter().enumerate().any(|(n, l)| {
                l.legacy.as_deref().is_some_and(|k| {
                    n > 0 || !matches!(k, crate::meshop_selection::SelKind::Index { .. })
                })
            })
        })
    })
}
/// Version 49 (master plan phase 0 doors): items of a kind a kit adds
/// (`Item::kit`, kit_item.rs; KIT-1) and the scene's time settings
/// (`Scene::time`, scene_time.rs; AR-02). Older builds refuse both as
/// unknown fields, which is a clean refusal; a scene with neither keeps
/// its older number.
const DOORS_VERSION: u32 = 49;
fn has_v49_doors(scene: &Scene) -> bool {
    !scene.time.is_default() || scene.items.iter().any(|i| i.kit.is_some())
}
/// Version 48: files inside the scene's project are saved as
/// `project:<relative/path>` (`project_paths.rs`, docs/PROJECT_SYSTEM.md
/// phase 2). Older builds would read those as missing files, so a scene
/// that has any is marked 48; one with only absolute paths keeps its
/// older number. Migration: none needed; older scenes' absolute paths load
/// unchanged and are rewritten only when saved inside a project.
const PROJECT_PATHS_VERSION: u32 = 48;
/// Version 47: meshes remember their selected UV map
/// (`MeshAttributes::current_uv_map`, UVE-1 section 1).
const UV_MAP_CURRENT_VERSION: u32 = 47;
fn has_v47_current_uv_map(scene: &Scene) -> bool {
    scene
        .items
        .iter()
        .any(|i| i.mesh.attributes.current_uv_map.is_some())
}
/// Version 46: the Render item's Direct Caustics section
/// (`RenderSettings::direct_caustics`). Files leave it out while it holds
/// its defaults.
const DIRECT_CAUSTICS_VERSION: u32 = 46;
fn has_v46_direct_caustics(scene: &Scene) -> bool {
    !scene.render.direct_caustics.is_default()
}
/// Version 45: meshes keep Solid Sketch nodes (`MeshAttributes::solid_sketch`).
const SOLID_SKETCH_VERSION: u32 = 45;
fn has_v45_solid_sketch(scene: &Scene) -> bool {
    scene
        .items
        .iter()
        .any(|i| i.mesh.attributes.solid_sketch.is_some())
}
/// Version 44: rotation order XYZ turns X first (Rz·Ry·Rx on column
/// vectors, the measured IT-O-H3 matrix, ETL-Q01); it turned Z first
/// before. Older items in XYZ whose angles the two readings turn
/// differently move to ZYX, which turns the old way
/// (`Scene::xyz_items_to_x_first`), so every saved scene looks the same.
/// Environment image locators set to Light Probe move back to Spherical
/// (`Scene::environment_light_probes_to_spherical`): Light Probe is a
/// mirror ball since v44 and drew as latitude-longitude before.
const XYZ_FIRST_VERSION: u32 = 44;
fn has_v44_xyz_first(scene: &Scene) -> bool {
    use crate::shader_tree::Projection;
    scene
        .items
        .iter()
        .any(|i| i.transform.xyz_meaning_changed())
        || scene.environment_image_locators().into_iter().any(|l| {
            scene
                .texture_locator(l)
                .is_some_and(|l| l.projection == Projection::LightProbe)
        })
}
/// Version 43: the environment image layer's Texture Locator. Item
/// transforms can hold the four rotation orders besides XYZ and ZXY
/// (`Transform::order`), Texture Locators hold U/V Tile Offset
/// (`TextureLocator::tile_offset`), and environment layers without a
/// locator get one on reading.
const ENV_LOCATOR_VERSION: u32 = 43;
fn has_v43_env_locators(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        i.transform.order.is_some()
            || i.texture_locator()
                .is_some_and(|l| l.tile_offset != [0.0; 2])
    })
}
/// Version 42: an environment preset's item group and material group
/// remember the preset (`ItemCommon::from_preset`,
/// `LayerExtras::from_preset`).
const FROM_PRESET_VERSION: u32 = 42;
fn has_v42_from_preset(scene: &Scene) -> bool {
    scene.items.iter().any(|i| i.common.from_preset.is_some())
        || scene
            .shader_tree
            .nodes
            .iter()
            .any(|n| n.extras.from_preset.is_some())
}
/// Version 41: the OpenPBR material channels (`MaterialChannels::openpbr`,
/// openpbr.rs). New materials have them (OpenPBR's defaults), so a scene
/// with an edited shader tree saves as v41; older files read the legacy
/// values.
const OPENPBR_VERSION: u32 = 41;
fn has_v41_openpbr(scene: &Scene) -> bool {
    use crate::shader_tree::NodeKind;
    // An untouched default tree isn't written at all.
    !scene.shader_tree.is_default()
        && scene
            .shader_tree
            .nodes
            .iter()
            .any(|n| matches!(&n.kind, NodeKind::Material(m) if !m.openpbr.is_legacy()))
}
/// Version 40: Mesh Stack Mirror and Array saved as a Clone Effector with a
/// `pmodel.mirror` / `pmodel.array` generator (registry rev 3). Version 39
/// files saved them flat as `mirror.clone.item` / `array.clone.item`; the
/// reader still takes that form.
const CLONE_EFFECTOR_VERSION: u32 = 40;
fn has_v40_clone_effectors(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        i.mesh_stack.as_ref().is_some_and(|s| {
            s.ops.iter().any(|o| {
                matches!(o.kind, crate::mesh_stack::OpKind::Op { .. })
                    && matches!(o.kind.type_id(), "mirror.clone.item" | "array.clone.item")
            })
        })
    })
}
/// Version 39: Mesh Stacks on mesh items (`Item::mesh_stack`, mesh_stack.rs).
const MESH_STACK_VERSION: u32 = 39;
fn has_v39_mesh_stack(scene: &Scene) -> bool {
    scene.items.iter().any(|i| i.mesh_stack.is_some())
}
/// Version 38: node graphs (the shader tree's Nodes section), Node
/// Material layers and texture layers driving their exposed inputs (Nodes
/// N1, NM-03).
const NODE_GRAPH_VERSION: u32 = 38;
fn has_v38_node_graphs(scene: &Scene) -> bool {
    use crate::shader_tree::NodeKind;
    let t = &scene.shader_tree;
    !t.node_graphs.is_empty()
        || t.nodes.iter().any(|n| match &n.kind {
            NodeKind::NodeMaterial(_) => true,
            NodeKind::Texture(x) => x.node_input.is_some(),
            _ => false,
        })
}
/// Version 37: a preset's licence and credit (`PresetHeader::source`,
/// converted materials). Scene files never carry it.
const PRESET_CREDIT_VERSION: u32 = 37;
/// Version 36: the Render item's rows (render item spec v1): frame size,
/// ray depths, Maximum Radiance, Indirect Caustics. Earlier files mean
/// Cycles' own values (`RenderSettings::default`).
const RENDER_ITEM_VERSION: u32 = 36;
fn has_v36_render_item(scene: &Scene) -> bool {
    scene.render.has_render_item_rows()
}
/// Version 35: an item's eye that also hides its children
/// (`Item::hides_children`, GV-01). Earlier files never set it.
const EYE_HIDES_CHILDREN_VERSION: u32 = 35;
fn has_v35_eyes(scene: &Scene) -> bool {
    scene.items.iter().any(|i| i.hides_children)
}
/// Version 34: big mesh arrays written packed (mesh_pack.rs). Readers
/// accept the packed and array forms at any version.
const PACKED_MESH_VERSION: u32 = 34;
fn has_v34_packed(scene: &Scene) -> bool {
    scene
        .items
        .iter()
        .any(|i| crate::mesh_pack::mesh_packs(&i.mesh))
}
/// Version 33: Environment items (`Item::environment`, environment.rs).
/// A scene with cameras or lights is written at 33 even without an
/// environment, so "no environment" survives: files before 33 that have a
/// camera or light (made in the app, which adds both) get the default
/// environment on load, so they keep a sky (coordinator's call,
/// 2026-11-09). Bare test scenes without lights stay at their old version.
const ENVIRONMENT_VERSION: u32 = 33;
fn has_v33_environments(scene: &Scene) -> bool {
    scene.items.iter().any(|i| i.environment.is_some()) || has_cameras_lights(scene)
}
/// Version 32: the shader layer menu's layer state (instances, the
/// Library and references; shader_layer_menu.rs).
const SHADER_MENU_VERSION: u32 = 32;
fn has_v32_shader_menu(scene: &Scene) -> bool {
    scene.shader_tree.nodes.iter().any(|n| !n.extras.is_empty())
}
/// Version 31: item and
/// shader layer Editor Colors (editor_color.rs).
const EDITOR_COLOR_VERSION: u32 = 31;
fn has_v31_editor_colors(scene: &Scene) -> bool {
    scene.items.iter().any(|i| i.common.editor_color.is_some())
        || scene
            .shader_tree
            .nodes
            .iter()
            .any(|n| n.layer.editor_color.is_some())
}
/// Version 30: Group Locator items (`Item::locator`, locator.rs).
const GROUP_LOCATOR_VERSION: u32 = 30;
fn has_v30_locators(scene: &Scene) -> bool {
    scene.items.iter().any(|i| i.locator.is_some())
}
/// Version 29: the other active meshes' component selections
/// (`Selection::others`, multi_active.rs).
const MULTI_ACTIVE_VERSION: u32 = 29;
fn has_v29_others(scene: &Scene) -> bool {
    !scene.selection.others.is_empty()
}
/// Version 28: locked vertices, edges and polygons (`Item::elements`,
/// element_state.rs). Hidden geometry is never saved.
const GEOMETRY_LOCK_VERSION: u32 = 28;
fn has_v28_locks(scene: &Scene) -> bool {
    scene.items.iter().any(|i| !i.elements.nothing_saved())
}
/// Version 25: Gabor Noise and Poisson Cells, and the locator's stored
/// Real World Size X/Y, Texture Replicator and Projection Camera.
const TEXTURES5_VERSION: u32 = 25;
fn has_v25_textures(scene: &Scene) -> bool {
    use crate::procedural::Pattern;
    scene.shader_tree.nodes.iter().any(|n| {
        matches!(
            &n.kind,
            crate::shader_tree::NodeKind::Texture(t)
                if matches!(&t.source, crate::shader_tree::TextureSource::Procedural(p)
                    if matches!(p.pattern, Pattern::Gabor { .. } | Pattern::Poisson { .. }))
        )
    }) || scene
        .items
        .iter()
        .filter_map(|i| i.texture_locator())
        .any(|l| {
            l.real_world_size_xy != [1., 1.]
                || l.replicator.is_some()
                || l.projection_camera.is_some()
        })
}
/// Version 24: Cellular, Wood, Ripples and Weave procedurals.
const MORE_PROCEDURALS_VERSION: u32 = 24;
fn has_v24_procedurals(scene: &Scene) -> bool {
    use crate::procedural::Pattern;
    scene.shader_tree.nodes.iter().any(|n| {
        matches!(
            &n.kind,
            crate::shader_tree::NodeKind::Texture(t)
                if matches!(&t.source, crate::shader_tree::TextureSource::Procedural(p)
                    if matches!(p.pattern, Pattern::Cellular { .. } | Pattern::Wood { .. }
                        | Pattern::Ripples { .. } | Pattern::Weave { .. }))
        )
    })
}
/// Version 23: Texture Locator option names from the full spec (Front
/// Culling, Random Offsets, Falloff, Tangent); older builds only knew the
/// stage 1 placeholders.
const LOCATOR_OPTIONS_VERSION: u32 = 23;
fn has_v23_locator_options(scene: &Scene) -> bool {
    use crate::texture_locator::{FalloffType, FrontCulling, RandomOffsets, TangentType};
    scene
        .items
        .iter()
        .filter_map(|i| i.texture_locator())
        .any(|l| {
            !matches!(l.front_culling, FrontCulling::ProjectThrough)
                || l.random_offsets != RandomOffsets::None
                || l.falloff_type != FalloffType::Cubic
                || l.tangent != TangentType::DpduDpdv
        })
}
/// Version 22: procedural texture layers (procedural.rs).
const PROCEDURAL_VERSION: u32 = 22;
fn has_v22_procedurals(scene: &Scene) -> bool {
    scene.shader_tree.nodes.iter().any(|n| {
        matches!(
            &n.kind,
            crate::shader_tree::NodeKind::Texture(t)
                if matches!(t.source, crate::shader_tree::TextureSource::Procedural(_))
        )
    })
}
/// Version 15 (shader tree Tier 1): Specular is an amount on a curve
/// (`material::specular_reflectance`); earlier files stored the
/// reflectance itself and are converted when read, so they look the same.
const SPECULAR_AMOUNT_VERSION: u32 = 15;
/// Version 16 (light properties Tier 1): portal lights and the Display /
/// Assembly settings every item shares (item_common.rs).
const ITEM_COMMON_VERSION: u32 = 16;
/// Version 18: item groups and Light Linking. (Both this and the Shading
/// Model were first numbered 17 on separate branches; groups moved up.)
const GROUPS_VERSION: u32 = 18;
/// Version 19: Texture Locator items. Older texture layers stored their
/// (never rendered) projection on the layer; reading one gives every such
/// layer a UV Map locator, so it looks as before.
const TEXTURE_LOCATOR_VERSION: u32 = 19;
fn has_v19_locators(scene: &Scene) -> bool {
    scene.items.iter().any(|i| i.texture.is_some())
}
/// Version 20 (camera properties): depth of field, Resolution Override,
/// the camera Background Image and Overlay, Set Focus Distance, Lens
/// Distortion and the projections beyond Perspective and Orthographic.
/// Older files load with those at their defaults.
const CAMERA_PROPS_VERSION: u32 = 20;
/// Whether `scene` needs version 20.
fn has_v20_cameras(scene: &Scene) -> bool {
    use crate::camera_light::{CameraSettings, Projection};
    let base = CameraSettings::default();
    scene
        .items
        .iter()
        .filter_map(|i| i.camera.as_ref())
        .any(|c| {
            !matches!(
                c.projection,
                Projection::Perspective | Projection::Orthographic
            ) || c.dof != base.dof
                || c.resolution != base.resolution
                || c.background != base.background
                || c.overlay.is_some()
                || c.focus_from_target
                || c.lens_distortion != 0.0
        })
}
/// Whether `scene` needs version 18.
fn has_v18_groups(scene: &Scene) -> bool {
    !scene.groups.is_empty()
        || scene
            .items
            .iter()
            .any(|i| i.light.as_ref().is_some_and(|l| l.linking.is_some()))
}
/// Version 21 (shader item v1): a Shader's control switches, multipliers,
/// light linking and fog (`ShaderChannels::more`). Older files load with
/// the starting values.
const SHADER_SETTINGS_VERSION: u32 = 21;
/// Version 27: the scene's render settings (`Scene::render`).
const RENDER_SETTINGS_VERSION: u32 = 27;
/// Version 26 (shader tree remaining, stages 2-6): Gradient, Vertex Map,
/// Variation, Process and Occlusion layers, group Scale, Render Output
/// settings and the newer Material settings.
const GRADIENT_VERSION: u32 = 26;
/// Whether `scene` needs version 26.
fn has_v26_gradients(scene: &Scene) -> bool {
    use crate::shader_tree::{NodeKind, OutputEffect};
    if !scene.shader_tree.outputs.is_empty() {
        return true;
    }
    scene.shader_tree.nodes.iter().any(|n| {
        match &n.kind {
            NodeKind::Group(g) if !g.scale.is_default() => return true,
            NodeKind::Material(m) if !m.more.is_default() => return true,
            NodeKind::Texture(t) if t.ignore_scale_group => return true,
            NodeKind::RenderOutput(e)
                if !matches!(e, OutputEffect::FinalColor | OutputEffect::Alpha) =>
            {
                return true;
            }
            _ => {}
        }
        matches!(
            &n.kind,
            crate::shader_tree::NodeKind::Texture(crate::shader_tree::TextureLayer {
                source: crate::shader_tree::TextureSource::Gradient(_)
                    | crate::shader_tree::TextureSource::VertexMap { .. }
                    | crate::shader_tree::TextureSource::Variation(_)
                    | crate::shader_tree::TextureSource::Process(_)
                    | crate::shader_tree::TextureSource::Occlusion(_),
                ..
            })
        )
    })
}
/// Whether `scene` needs version 21.
fn has_v21_shaders(scene: &Scene) -> bool {
    scene
        .shader_tree
        .nodes
        .iter()
        .any(|n| matches!(&n.kind, crate::shader_tree::NodeKind::Shader(s) if !s.more.is_default()))
}
/// Whether `scene` needs version 16.
fn has_v16_items(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        !i.common.is_default()
            || i.light.as_ref().is_some_and(|l| {
                use crate::camera_light::LightKind;
                !matches!(
                    l.kind,
                    LightKind::Directional | LightKind::Point | LightKind::Spot | LightKind::Area
                ) || l.environment_only
                    || l.sun != Default::default()
                    || l.prototype.is_some()
                    || !l.use_prototype_transform
                    || !l.photometry_file.is_empty()
                    || l.length != crate::camera_light_defaults::CYLINDER_LENGTH
                    || l.volumetrics.is_some()
                    || !l.lpe_label.is_empty()
                    || !l.layers.is_empty()
                    || l.blend_mode != crate::camera_light::LightBlend::Normal
            })
    })
}
/// Version 17 (Cycles translation map v0.1): a Material's Shading Model
/// beyond Principled and Match Specular. Older files load as Principled
/// with Match Specular on.
const SHADING_MODEL_VERSION: u32 = 17;
/// Whether `scene` needs version 17.
fn has_v17_materials(scene: &Scene) -> bool {
    scene.shader_tree.nodes.iter().any(|n| match &n.kind {
        crate::shader_tree::NodeKind::Material(m) => {
            m.shading_model != crate::shader_tree::ShadingModel::Principled || !m.match_specular
        }
        _ => false,
    })
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    format: String,
    version: u32,
    /// Set only in preset files (preset.rs, PB-Q1): a preset is a cut-down
    /// scene file with this header. Builds from before presets refuse such
    /// a file as an unknown field, which is a clean refusal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    preset: Option<crate::preset::PresetHeader>,
    scene: Scene,
    /// The materials' master copy (version 65): every surface as a
    /// MaterialX graph and the polygons bound to it. The scene's shader
    /// tree is the view's layout.
    #[serde(
        default,
        skip_serializing_if = "crate::materialx::saved::SavedGraphs::is_empty"
    )]
    material_graphs: crate::materialx::saved::SavedGraphs,
    /// Set only in a recovery journal written in parts (journal_parts.rs):
    /// the meshes kept in files of their own beside it. A scene or preset
    /// file never has it, and builds from before it refuse a journal that
    /// does as an unknown field.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    journal_parts: Vec<JournalPart>,
}
/// A mesh a recovery journal keeps in a file of its own (journal_parts.rs).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JournalPart {
    /// The item whose mesh it is.
    pub item: u64,
    /// The file's name in the journal's parts folder.
    pub file: String,
}
/// Edge selection sets and selection set groups arrived in version 13.
fn has_v13_sets(mesh: &crate::Mesh) -> bool {
    !mesh.attributes.edge_sets.is_empty() || !mesh.attributes.set_groups.is_empty()
}
/// Camera and light items (CL-1) need native version 13.
fn has_cameras_lights(scene: &Scene) -> bool {
    scene.render_camera.is_some()
        || scene
            .items
            .iter()
            .any(|i| i.camera.is_some() || i.light.is_some())
}
pub fn encode(scene: &Scene) -> Result<Vec<u8>> {
    encode_document(scene, None)
}
/// The oldest native version that can hold everything `scene` (saved
/// with `preset`, and material graphs when `has_graphs`) carries.
fn native_version(
    scene: &Scene,
    preset: Option<&crate::preset::PresetHeader>,
    has_graphs: bool,
) -> u32 {
    if let Some(version) = native_version_from_96(scene) {
        version
    } else if has_stack_row_properties(scene) {
        STACK_ROW_PROPERTIES_VERSION
    } else if has_v99_generators(scene) {
        GENERATOR_VERSION
    } else if scene.workplane.rotation.is_some() {
        WORKPLANE_FRAME_VERSION
    } else if has_v93_packed_normals(scene) {
        PACKED_NORMALS_VERSION
    } else if has_v92_tight_convert(scene) {
        TIGHT_CONVERT_VERSION
    } else if has_v91_static_mesh(scene) {
        STATIC_MESH_VERSION
    } else if has_v90_locator_shapes(scene) {
        LOCATOR_SHAPE_VERSION
    } else if has_v89_kit_material(scene) {
        KIT_MATERIAL_VERSION
    } else if has_v88_lxo_kept(scene) {
        LXO_KEPT_VERSION
    } else if has_v87_retarget(scene) {
        RETARGET_VERSION
    } else if has_v86_bind_meshes(scene) {
        BIND_MESHES_VERSION
    } else if has_v85_variant_selections(scene) {
        USD_VARIANTS_VERSION
    } else if has_v84_reference(scene) {
        REFERENCE_VERSION
    } else if has_v83_usd_origin(scene) {
        USD_ORIGIN_VERSION
    } else if has_v82_shear(scene) {
        ITEM_SHEAR_VERSION
    } else if has_v81_volume_deformers(scene) {
        VOLUME_DEFORMERS_VERSION
    } else if has_v80_spline_spine(scene) {
        SPLINE_SPINE_VERSION
    } else if has_v79_port_gaps(scene) {
        PORT_GAPS_VERSION
    } else if has_v78_pass_items(scene) {
        PASS_GROUP_ITEMS_VERSION
    } else if has_v77_renderer_settings(scene) {
        RENDERER_SETTINGS_VERSION
    } else if has_v76_controllers(scene) {
        RIG_CONTROLLERS_VERSION
    } else if has_v75_selection_items(scene) {
        SELECTION_ITEMS_VERSION
    } else if has_v74_falloff_rows(scene) {
        FALLOFF_ROWS_VERSION
    } else if has_v73_render_passes(scene) {
        RENDER_PASSES_VERSION
    } else if has_v72_splats(scene) {
        SPLATS_VERSION
    } else if has_v71_volumes(scene) {
        VOLUME_VERSION
    } else if has_v70_renderer(scene) {
        RENDERER_VERSION
    } else if has_v69_falloffs(scene) {
        FALLOFF_ITEMS_VERSION
    } else if has_v68_post_effects(scene) {
        POST_EFFECTS_VERSION
    } else if has_v67_workspaces(scene) {
        SCHEMATIC_PAGES_VERSION
    } else if has_v66_channel_sets(scene) {
        CHANNEL_SETS_VERSION
    } else if has_graphs {
        SAVED_GRAPHS_VERSION
    } else if has_v64_multires(scene) {
        MULTIRES_VERSION
    } else if has_v63_characters(scene) {
        CHARACTER_RIG_VERSION
    } else if has_v62_rig(scene) {
        RIG_VERSION
    } else if has_v61_graph(scene) {
        GRAPH_EDITOR_VERSION
    } else if has_v60_animation(scene) {
        ANIMATION_VERSION
    } else if has_v59_guides(scene) {
        GUIDES_VERSION
    } else if has_v58_replicators(scene) {
        REPLICATOR_VERSION
    } else if has_v57_patches(scene) {
        PATCH_POLYGON_VERSION
    } else if has_v56_node_views(scene) {
        NODE_VIEW_VERSION
    } else if has_v55_outputs(scene) {
        RENDER_OUTPUTS_D_VERSION
    } else if has_v54_materialx_graphs(scene) {
        MATERIALX_GRAPH_VERSION
    } else if has_v53_outputs(scene) {
        RENDER_OUTPUTS_V2_VERSION
    } else if has_v52_material_values(scene) {
        MATERIAL_VALUE_OUTPUTS_VERSION
    } else if has_v51_instances(scene) {
        MESH_INSTANCE_VERSION
    } else if has_v50_selops(scene) {
        SELECTION_OPS_VERSION
    } else if has_v49_doors(scene) {
        DOORS_VERSION
    } else if crate::project_paths::has_project_paths(scene) {
        PROJECT_PATHS_VERSION
    } else if has_v47_current_uv_map(scene) {
        UV_MAP_CURRENT_VERSION
    } else if has_v46_direct_caustics(scene) {
        DIRECT_CAUSTICS_VERSION
    } else if has_v45_solid_sketch(scene) {
        SOLID_SKETCH_VERSION
    } else if has_v44_xyz_first(scene) {
        XYZ_FIRST_VERSION
    } else if has_v43_env_locators(scene) {
        ENV_LOCATOR_VERSION
    } else if has_v42_from_preset(scene) {
        FROM_PRESET_VERSION
    } else if has_v41_openpbr(scene) {
        OPENPBR_VERSION
    } else if has_v40_clone_effectors(scene) {
        CLONE_EFFECTOR_VERSION
    } else if has_v39_mesh_stack(scene) {
        MESH_STACK_VERSION
    } else if has_v38_node_graphs(scene) {
        NODE_GRAPH_VERSION
    } else if preset.is_some_and(|p| p.source.is_some()) {
        PRESET_CREDIT_VERSION
    } else if has_v36_render_item(scene) {
        RENDER_ITEM_VERSION
    } else if has_v35_eyes(scene) {
        EYE_HIDES_CHILDREN_VERSION
    } else if has_v34_packed(scene) {
        PACKED_MESH_VERSION
    } else if has_v33_environments(scene) {
        ENVIRONMENT_VERSION
    } else if has_v32_shader_menu(scene) {
        SHADER_MENU_VERSION
    } else if has_v31_editor_colors(scene) {
        EDITOR_COLOR_VERSION
    } else if has_v30_locators(scene) {
        GROUP_LOCATOR_VERSION
    } else if has_v29_others(scene) {
        MULTI_ACTIVE_VERSION
    } else if has_v28_locks(scene) {
        GEOMETRY_LOCK_VERSION
    } else {
        early_native_version(scene)
    }
}

/// Whether a scene holds something a native version introduced.
type VersionCheck = fn(&Scene) -> bool;

/// The newest version `scene` needs among these features (96 and later).
fn native_version_from_96(scene: &Scene) -> Option<u32> {
    let checks: [(VersionCheck, u32); 62] = [
        (has_motion_blur_rows, MOTION_BLUR_VERSION),
        (has_liquid_push, LIQUID_PUSH_VERSION),
        (has_step_cap, STEP_CAP_VERSION),
        (has_stack_graph, STACK_GRAPH_VERSION),
        (has_push_bodies, PUSH_BODIES_VERSION),
        (has_growing_domain, GROWING_DOMAIN_VERSION),
        (has_stash, STASH_VERSION),
        (has_cloth_method, CLOTH_METHOD_VERSION),
        (has_mpm_method, MPM_METHOD_VERSION),
        (
            |s: &Scene| crate::kit_links::has_layer_wires(&s.shader_tree),
            KIT_LAYER_WIRES_VERSION,
        ),
        (has_board_page_removals, BOARD_PAGE_VERSION),
        (crate::rigging::schematic_elbows::has_elbows, ELBOWS_VERSION),
        (crate::rigging::schematic_notes::has_notes, NOTES_VERSION),
        (has_show_values, SHOW_VALUES_VERSION),
        (has_pinned_nodes, PINNED_NODES_VERSION),
        (has_group_port_sides, GROUP_PORT_SIDES_VERSION),
        (has_map_order, MAP_ORDER_VERSION),
        (has_layout_boundary, LAYOUT_BOUNDARY_VERSION),
        (has_bezier_time, BEZIER_TIME_VERSION),
        (has_effector_settings, EFFECTOR_SETTINGS_VERSION),
        (has_group_ports, GROUP_PORTS_VERSION),
        (has_graph_groups, GRAPH_GROUPS_VERSION),
        (has_ocio_config, OCIO_CONFIG_VERSION),
        (has_image_colorspaces, IMAGE_COLORSPACE_VERSION),
        (has_effector_items, EFFECTOR_ITEMS_VERSION),
        (has_graph_ports, GRAPH_PORTS_VERSION),
        (has_node_maps, NODE_MAPS_VERSION),
        (has_normal_space, NORMAL_SPACE_VERSION),
        (has_weight_map_falloffs, WEIGHT_MAP_FALLOFF_VERSION),
        (has_noise_types, NOISE_TYPE_VERSION),
        (has_rig_clay, RIG_CLAY_VERSION),
        (has_rig_schemes, RIG_SCHEMES_VERSION),
        (has_rig_modules, RIG_MODULES_VERSION),
        (has_layer_tags, LAYER_TAGS_VERSION),
        (has_render_performance_rows, RENDER_PERFORMANCE_VERSION),
        (has_cycles_extras_rows, CYCLES_EXTRAS_VERSION),
        (has_pixel_filter_rows, PIXEL_FILTER_VERSION),
        (has_gi_tab_rows, GI_TAB_VERSION),
        (has_haul_assignments, HAUL_ASSIGNMENTS_VERSION),
        (has_generator_limits, GENERATOR_LIMIT_VERSION),
        (has_transform_stack, TRANSFORM_STACK_VERSION),
        (has_locked_channels, CHANNEL_LOCK_VERSION),
        (has_liquid_quality_settings, LIQUID_QUALITY_VERSION),
        (has_fine_material_values, MATERIAL_VALUES_VERSION),
        (has_particle_surfaces, PARTICLE_SURFACE_VERSION),
        (
            crate::scene_items::kit_driver::has_unbound_inputs,
            KIT_DRIVER_DEFAULTS_VERSION,
        ),
        (
            crate::scene_items::kit_package::scene_has_packages,
            KIT_PACKAGES_VERSION,
        ),
        (
            crate::meshops::falloff_curve_commands::scene_has_curves,
            FALLOFF_CURVE_VERSION,
        ),
        (has_locator_fill_settings, LOCATOR_FILL_VERSION),
        (
            crate::meshops::meshop_falloff_item_space::reads_differently_in_the_world,
            FALLOFF_ITEM_SPACE_VERSION,
        ),
        (has_v109_activation, ACTIVATION_VERSION),
        (has_v108_breaks, BREAKS_VERSION),
        (has_v107_smoke, SMOKE_VERSION),
        (has_v106_continua, CONTINUUM_VERSION),
        (has_v105_bonds, BOND_VERSION),
        (has_v105_gpu_compute, BOND_VERSION),
        (has_v104_cloth, CLOTH_VERSION),
        (has_v103_particles, PARTICLE_VERSION),
        (has_v102_forces, FORCE_VERSION),
        (has_v101_constraints, CONSTRAINT_VERSION),
        (has_v101_avbd, CONSTRAINT_VERSION),
        (has_v96_physics, PHYSICS_VERSION),
    ];
    checks
        .into_iter()
        .find(|(has, _)| has(scene))
        .map(|(_, version)| version)
}

/// [`native_version`] for scenes nothing newer than version 27 needs.
fn early_native_version(scene: &Scene) -> u32 {
    if !scene.render.is_default() {
        RENDER_SETTINGS_VERSION
    } else if has_v26_gradients(scene) {
        GRADIENT_VERSION
    } else if has_v25_textures(scene) {
        TEXTURES5_VERSION
    } else if has_v24_procedurals(scene) {
        MORE_PROCEDURALS_VERSION
    } else if has_v23_locator_options(scene) {
        LOCATOR_OPTIONS_VERSION
    } else if has_v22_procedurals(scene) {
        PROCEDURAL_VERSION
    } else if has_v21_shaders(scene) {
        SHADER_SETTINGS_VERSION
    } else if has_v20_cameras(scene) {
        CAMERA_PROPS_VERSION
    } else if has_v19_locators(scene) {
        TEXTURE_LOCATOR_VERSION
    } else if has_v18_groups(scene) {
        GROUPS_VERSION
    } else if has_v17_materials(scene) {
        SHADING_MODEL_VERSION
    } else if has_v16_items(scene) {
        ITEM_COMMON_VERSION
    } else if !scene.shader_tree.is_default() || !scene.materials.is_empty() {
        SPECULAR_AMOUNT_VERSION
    } else if scene.items.iter().any(|i| has_v13_sets(&i.mesh)) || has_cameras_lights(scene) {
        13
    } else if scene.smoothing != crate::shading::SmoothingSettings::default() {
        12
    } else if !scene.images.is_empty() || scene.items.iter().any(|i| i.backdrop.is_some()) {
        11
    } else if scene.items.iter().any(|i| i.subdivision.is_some()) {
        10
    } else if scene.items.iter().any(|i| i.mesh.has_polylines()) {
        9
    } else if scene
        .items
        .iter()
        .any(|i| !i.mesh.attributes.normal_map_order.is_empty())
    {
        8
    } else if scene
        .items
        .iter()
        .any(|i| i.mesh.attributes.has_typed_data())
    {
        7
    } else if scene.items.iter().any(|i| {
        !i.mesh.attributes.point_uvs.is_empty()
            || !i.mesh.attributes.corner_weights.is_empty()
            || !i.mesh.attributes.corner_colors.is_empty()
            || !i.mesh.attributes.extrude_edge_uses.is_empty()
    }) {
        6
    } else if scene.items.iter().any(|i| {
        !i.mesh.attributes.relative_morphs.is_empty()
            || !i.mesh.attributes.smoothing_labels.is_empty()
    }) {
        5
    } else {
        4
    }
}

/// [`Document`] as it is written: the same fields in the same order, with
/// the scene borrowed, so encoding takes no copy of it.
#[derive(Serialize)]
struct DocumentOut<'a> {
    format: &'static str,
    version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    preset: Option<&'a crate::preset::PresetHeader>,
    scene: &'a Scene,
    #[serde(skip_serializing_if = "crate::materialx::saved::SavedGraphs::is_empty")]
    material_graphs: crate::materialx::saved::SavedGraphs,
    #[serde(skip_serializing_if = "<[JournalPart]>::is_empty")]
    journal_parts: &'a [JournalPart],
}

/// How a scene file's JSON is laid out. Both read back the same.
#[derive(Clone, Copy, PartialEq)]
enum Layout {
    /// A value a line, indented: scene and preset files, which people
    /// compare and keep under version control.
    Lines,
    /// No spaces or line ends: the recovery journal, which only Operandi
    /// reads. Under half the size of `Lines` for a mesh's long lists of
    /// numbers, so under half the time to write.
    Tight,
}

/// The checks a scene passes before it is written.
pub(super) fn check_for_save(scene: &Scene) -> Result<()> {
    scene.validate()?;
    scene.render.validate()?;
    if native_curves(scene).any(|curve| {
        curve
            .layout_boundary
            .is_some_and(|b| !b.reset_value.is_finite())
    }) {
        return Err("Layout reset value must be finite".into());
    }
    for item in &scene.items {
        item.elements.validate_locked(&item.mesh)?;
    }
    Ok(())
}

/// Checks `scene` and gives the document to write for it.
fn document_out<'a>(
    scene: &'a Scene,
    preset: Option<&'a crate::preset::PresetHeader>,
) -> Result<DocumentOut<'a>> {
    check_for_save(scene)?;
    Ok(document_unchecked(scene, preset, &[]))
}

/// The document to write for `scene`, which the caller has checked
/// (`check_for_save`), with the meshes `journal_parts` names left to
/// their own files.
fn document_unchecked<'a>(
    scene: &'a Scene,
    preset: Option<&'a crate::preset::PresetHeader>,
    journal_parts: &'a [JournalPart],
) -> DocumentOut<'a> {
    // Presets carry no graphs: loading one merges its layers into another
    // scene, whose own graphs then come from them.
    let material_graphs = if preset.is_none() {
        crate::materialx::saved::graphs(scene)
    } else {
        Default::default()
    };
    DocumentOut {
        format: "Operandi",
        version: native_version(scene, preset, !material_graphs.is_empty()),
        preset,
        scene,
        material_graphs,
        journal_parts,
    }
}

fn encode_document(scene: &Scene, preset: Option<&crate::preset::PresetHeader>) -> Result<Vec<u8>> {
    let posed = reopen_pose(scene);
    let scene = posed.as_ref().unwrap_or(scene);
    serde_json::to_vec_pretty(&document_out(scene, preset)?).map_err(|e| e.to_string())
}

/// Whether a reopened scene starts in Setup mode: SK-01 Setup mode isn't
/// saved, but a character rig's Setup context is (#1518, PROVISIONAL
/// SKQ-1).
fn reopens_in_setup(scene: &Scene) -> bool {
    scene
        .animation
        .rig
        .characters
        .iter()
        .any(|rig| rig.context.is_setup())
}

/// #1518: the scene posed as it will reopen, when Setup mode now differs
/// from how it reopens (Setup turned on by hand, or a new rig in a Setup
/// context before its first guide edit). Items are saved in that pose,
/// so a reopened scene shows and saves what was saved. `None` (no copy)
/// in the usual case.
fn reopen_pose(scene: &Scene) -> Option<Scene> {
    let setup = reopens_in_setup(scene);
    if scene.animation.setup == setup {
        return None;
    }
    let mut copy = scene.clone();
    copy.animation.setup = setup;
    let now = copy.time.current;
    crate::animation::pose(&mut copy, now);
    Some(copy)
}

/// Encodes `scene` into `out` as it goes, so the encoded file never sits
/// in memory whole (a 47-million-triangle scene's is 25 GB, on top of the
/// scene itself).
fn write_document(scene: &Scene, layout: Layout, out: &mut dyn Write) -> Result<()> {
    let posed = reopen_pose(scene);
    let scene = posed.as_ref().unwrap_or(scene);
    let mut doc = document_out(scene, None)?;
    // Big mesh lists go outside the JSON, as raw blocks (block_file.rs).
    if has_v34_packed(scene) || has_v93_packed_normals(scene) {
        doc.version = doc.version.max(BLOCKS_VERSION);
        let head = super::block_file::head_line(doc.format, doc.version);
        return super::block_file::write(out, &head, layout == Layout::Lines, &doc);
    }
    match layout {
        Layout::Lines => serde_json::to_writer_pretty(out, &doc),
        Layout::Tight => serde_json::to_writer(out, &doc),
    }
    .map_err(|e| e.to_string())
}

/// The format a journal's mesh file names on its first line.
const MESH_PART_FORMAT: &str = "Operandi mesh";

/// Writes one mesh of a recovery journal kept in parts (journal_parts.rs),
/// its lists as raw blocks.
pub(super) fn write_mesh_part(mesh: &crate::MeshSlot, out: &mut dyn Write) -> Result<()> {
    let head = super::block_file::head_line(MESH_PART_FORMAT, CURRENT_VERSION);
    super::block_file::write(out, &head, false, mesh)
}

/// Reads a mesh file of a recovery journal: one `write_mesh_part` wrote,
/// or the plain JSON of the builds before it.
pub(super) fn read_mesh_part(file: operandi_files::FileBytes) -> Result<crate::MeshSlot> {
    super::block_file::read(std::sync::Arc::new(file), |json| {
        serde_json::from_slice(json).map_err(|e| e.to_string())
    })
}

/// How much of a streamed save is gathered before it goes to the file
/// and the save asks whether to go on: big enough that the disk is
/// written in few calls, small enough that a quit is answered at once.
const SAVE_PIECE: usize = 4 << 20;

/// Passes what is written on to `file`, and stops with an error once
/// `go_on` says no (asked before every piece that reaches the file).
struct CalledOff<W: Write, F: Fn() -> bool> {
    file: W,
    go_on: F,
    stopped: bool,
}

impl<W: Write, F: Fn() -> bool> Write for CalledOff<W, F> {
    fn write(&mut self, piece: &[u8]) -> std::io::Result<usize> {
        if self.stopped || !(self.go_on)() {
            self.stopped = true;
            return Err(std::io::Error::other("the save was called off"));
        }
        self.file.write(piece)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

/// Runs `write` into the open temporary `file` through a buffer;
/// `Ok(false)` when `go_on` called it off part way (the caller removes
/// the file). The file is the handle that created it: opening it again
/// can be refused on Windows while a scanner reads it (#1586).
fn stream_into(
    file: &mut std::fs::File,
    go_on: impl Fn() -> bool,
    write: impl FnOnce(&mut dyn Write) -> Result<()>,
) -> Result<bool> {
    let guarded = CalledOff {
        file,
        go_on,
        stopped: false,
    };
    let mut out = std::io::BufWriter::with_capacity(SAVE_PIECE, guarded);
    let written = write(&mut out).and_then(|()| out.flush().map_err(|e| e.to_string()));
    match (written, out.get_ref().stopped) {
        (_, true) => Ok(false),
        (written, false) => written.map(|()| true),
    }
}

/// Writes a file at `path` atomically (the one safe file writer) from
/// what `write` puts out, a piece at a time; `Ok(false)`, with nothing
/// left behind, when `go_on` (asked before every piece) called it off.
pub(super) fn stream_atomic(
    path: &Path,
    go_on: impl Fn() -> bool,
    write: impl FnOnce(&mut dyn Write) -> Result<()>,
) -> Result<bool> {
    stream_replacing(path, go_on, write, true)
}

/// [`stream_atomic`] without waiting for the disk
/// (`operandi_files::write_atomic_unsynced_into`): for the many mesh
/// files of a journal, which are synced together afterwards.
pub(super) fn stream_atomic_unsynced(
    path: &Path,
    go_on: impl Fn() -> bool,
    write: impl FnOnce(&mut dyn Write) -> Result<()>,
) -> Result<bool> {
    stream_replacing(path, go_on, write, false)
}

fn stream_replacing(
    path: &Path,
    go_on: impl Fn() -> bool,
    write: impl FnOnce(&mut dyn Write) -> Result<()>,
    synced: bool,
) -> Result<bool> {
    if !go_on() {
        return Ok(false);
    }
    let fill = |file: &mut std::fs::File| match stream_into(file, &go_on, write)? {
        true => Ok(()),
        false => Err(CALLED_OFF.into()),
    };
    let written = if synced {
        operandi_files::write_atomic_into(path, fill)
    } else {
        operandi_files::write_atomic_unsynced_into(path, fill)
    };
    match written {
        Ok(()) => Ok(true),
        Err(e) if e == CALLED_OFF => Ok(false),
        Err(e) => Err(e),
    }
}

/// Writes the small file of a recovery journal kept in parts: `scene`
/// (checked by the caller, its big meshes emptied) and the list of the
/// files that hold those meshes.
pub(super) fn write_journal_document(
    scene: &Scene,
    journal_parts: &[JournalPart],
    out: &mut dyn Write,
) -> Result<()> {
    serde_json::to_writer(out, &document_unchecked(scene, None, journal_parts))
        .map_err(|e| e.to_string())
}

/// Reads the mesh a journal part names (journal_parts.rs).
pub(super) type PartReader<'a> = &'a (dyn Fn(&JournalPart) -> Result<crate::MeshSlot> + Sync);

/// How many of a journal's mesh files are read and decoded at once. One
/// after another, a 47-million-triangle scene's 1,301 files took 12 of the
/// 16 s its recovery took, on one core of ten (2026-12-06). No more than a
/// few, as for writing them (`journal_parts::PART_WRITERS`): each file
/// being decoded holds its blobs beside the mesh they become.
const PART_READERS: usize = 4;

/// Puts the meshes a journal kept in files of their own back into the
/// parsed document, before anything looks at it.
fn take_journal_parts(doc: &mut Document, read: Option<PartReader>) -> Result<()> {
    if doc.journal_parts.is_empty() {
        return Ok(());
    }
    use rayon::prelude::*;
    let read = read.ok_or("This is a recovery journal, not a scene file")?;
    let parts = std::mem::take(&mut doc.journal_parts);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(PART_READERS)
        .build()
        .map_err(|e| format!("Cannot start the journal's readers: {e}"))?;
    let meshes: Result<Vec<_>> = pool.install(|| parts.par_iter().map(read).collect());
    for (part, mesh) in parts.iter().zip(meshes?) {
        let item = (doc.scene.items.iter_mut())
            .find(|i| i.id == part.item)
            .ok_or("Invalid recovery journal: a mesh file belongs to no item")?;
        item.mesh = mesh;
    }
    Ok(())
}
pub fn decode(bytes: &[u8]) -> Result<Scene> {
    match decode_document(bytes, false, None)? {
        (scene, None) => Ok(scene),
        (_, Some(_)) => Err(PRESET_NOT_SCENE.into()),
    }
}
const PRESET_NOT_SCENE: &str =
    "This is an Operandi preset, not a scene; load it with File > Load Preset…";
/// What to tell the user when `bytes` is an Operandi file of a version
/// newer than this build reads; `None` for any other file.
fn newer_file(bytes: &[u8]) -> Option<String> {
    let (format, version) = destination_header(bytes).ok()?;
    let version = version.filter(|&v| v > u64::from(CURRENT_VERSION))?;
    (format.as_deref() == Some("Operandi")).then(|| {
        format!(
            "This scene was saved by a newer Operandi (file version {version}; this one \
             reads up to {CURRENT_VERSION}). Update Operandi to open it"
        )
    })
}
/// A scene file or a preset file: the scene and the preset header, if any.
fn decode_document(
    bytes: &[u8],
    keep_broken_polygons: bool,
    journal_parts: Option<PartReader>,
) -> Result<(Scene, Option<crate::preset::PresetHeader>)> {
    if bytes.len() as u64 > MAX_LOAD_BYTES {
        return Err(too_big());
    }
    super::block_file::read_borrowed(bytes, |json| {
        decode_json(json, keep_broken_polygons, journal_parts)
    })
}
/// [`decode_document`] for a file read from disk, whose bytes the lists
/// kept in blocks are read straight out of (block_file.rs).
fn decode_file(
    file: operandi_files::FileBytes,
    keep_broken_polygons: bool,
    journal_parts: Option<PartReader>,
) -> Result<(Scene, Option<crate::preset::PresetHeader>)> {
    if file.len() as u64 > MAX_LOAD_BYTES {
        return Err(too_big());
    }
    super::block_file::read(std::sync::Arc::new(file), |json| {
        decode_json(json, keep_broken_polygons, journal_parts)
    })
}
/// Decodes a document from its JSON (all of a plain file; the JSON part
/// of one kept in blocks, which the caller has made readable).
fn decode_json(
    bytes: &[u8],
    keep_broken_polygons: bool,
    journal_parts: Option<PartReader>,
) -> Result<(Scene, Option<crate::preset::PresetHeader>)> {
    // A newer build's file usually fails to parse here (a field or a
    // packed form this build doesn't know), so the version is looked at
    // first on that path: "saved by a newer Operandi" is the message the
    // user can act on, not the parser's.
    let mut doc: Document = serde_json::from_slice(bytes)
        .map_err(|e| newer_file(bytes).unwrap_or_else(|| format!("Invalid scene: {e}")))?;
    if let Some(newer) = newer_file(bytes) {
        return Err(newer);
    }
    if doc.format != "Operandi" || !(1..=CURRENT_VERSION).contains(&doc.version) {
        return Err("Unsupported Operandi scene format/version; existing scene preserved".into());
    }
    take_journal_parts(&mut doc, journal_parts)?;
    hold_old_liquids(&mut doc);
    check_newer_features(&doc)?;
    check_features_from_28(&doc)?;
    for item in &doc.scene.items {
        item.elements.validate(&item.mesh)?;
    }
    if doc.version < RENDER_SETTINGS_VERSION && !doc.scene.render.is_default() {
        return Err("Render settings require native version 27".into());
    }
    doc.scene.render.validate()?;
    check_features_to_26(&doc)?;
    settle_document(doc, keep_broken_polygons)
}
/// `decode_document`'s refusals of a file that holds what its version
/// can't (native versions 28 and up), newest first.
fn check_features_from_28(doc: &Document) -> Result<()> {
    if doc.version < SELECTION_ITEMS_VERSION && !doc.scene.selection_items.is_empty() {
        return Err("Mesh Stack selection items require native version 75".into());
    }
    if doc.version < FALLOFF_ROWS_VERSION && has_v74_falloff_rows(&doc.scene) {
        return Err("These Mesh Stack falloff row settings require native version 74".into());
    }
    if doc.version < RENDER_PASSES_VERSION && has_v73_render_passes(&doc.scene) {
        return Err("Render passes require native version 73".into());
    }
    if doc.version < SPLATS_VERSION && has_v72_splats(&doc.scene) {
        return Err("Gaussian Splats require native version 72".into());
    }
    if doc.version < VOLUME_VERSION && has_v71_volumes(&doc.scene) {
        return Err("VDB Volumes require native version 71".into());
    }
    if doc.version < RENDERER_VERSION && has_v70_renderer(&doc.scene) {
        return Err("A kit renderer requires native version 70".into());
    }
    if doc.version < FALLOFF_ITEMS_VERSION && has_v69_falloffs(&doc.scene) {
        return Err("Falloff items require native version 69".into());
    }
    if doc.version < POST_EFFECTS_VERSION && has_v68_post_effects(&doc.scene) {
        return Err("Bloom and Glare require native version 68".into());
    }
    if doc.version < SCHEMATIC_PAGES_VERSION && has_v67_workspaces(&doc.scene) {
        return Err("Schematic workspaces require native version 67".into());
    }
    if doc.version < CHANNEL_SETS_VERSION && has_v66_channel_sets(&doc.scene) {
        return Err("Channel sets require native version 66".into());
    }
    if doc.version < SAVED_GRAPHS_VERSION && !doc.material_graphs.is_empty() {
        return Err("Saved material graphs require native version 65".into());
    }
    if doc.version < MULTIRES_VERSION && has_v64_multires(&doc.scene) {
        return Err("Multiresolution meshes require native version 64".into());
    }
    if doc.version < CHARACTER_RIG_VERSION && has_v63_characters(&doc.scene) {
        return Err("Character rigs require native version 63".into());
    }
    if doc.version < RIG_VERSION && has_v62_rig(&doc.scene) {
        return Err("Rig pieces require native version 62".into());
    }
    if doc.version < GRAPH_EDITOR_VERSION && has_v61_graph(&doc.scene) {
        return Err("Graph editor animation requires native version 61".into());
    }
    if doc.version < ANIMATION_VERSION && has_v60_animation(&doc.scene) {
        return Err("Animation requires native version 60".into());
    }
    if doc.version < GUIDES_VERSION && has_v59_guides(&doc.scene) {
        return Err("Guides require native version 59".into());
    }
    if doc.version < REPLICATOR_VERSION && has_v58_replicators(&doc.scene) {
        return Err("Instancers require native version 58".into());
    }
    if doc.version < PATCH_POLYGON_VERSION && has_v57_patches(&doc.scene) {
        return Err("Live patches require native version 57".into());
    }
    if doc.version < NODE_VIEW_VERSION && has_v56_node_views(&doc.scene) {
        return Err("Material node views require native version 56".into());
    }
    if doc.version < MATERIALX_GRAPH_VERSION && has_v54_materialx_graphs(&doc.scene) {
        return Err("MaterialX graphs require native version 54".into());
    }
    if doc.version < RENDER_OUTPUTS_V2_VERSION && has_v53_outputs(&doc.scene) {
        return Err("These Render Outputs require native version 53".into());
    }
    if doc.version < MESH_INSTANCE_VERSION && has_v51_instances(&doc.scene) {
        return Err("Mesh Instances require native version 51".into());
    }
    if doc.version < SELECTION_OPS_VERSION && has_v50_selops(&doc.scene) {
        return Err("Mesh Stack selection operations require native version 50".into());
    }
    if doc.version < DOORS_VERSION && has_v49_doors(&doc.scene) {
        return Err("Kit items and scene time settings require native version 49".into());
    }
    if doc.version < UV_MAP_CURRENT_VERSION && has_v47_current_uv_map(&doc.scene) {
        return Err("A selected UV map requires native version 47".into());
    }
    if doc.version < DIRECT_CAUSTICS_VERSION && has_v46_direct_caustics(&doc.scene) {
        return Err("Direct Caustics settings require native version 46".into());
    }
    if doc.version < SOLID_SKETCH_VERSION && has_v45_solid_sketch(&doc.scene) {
        return Err("Solid Sketch data requires native version 45".into());
    }
    if doc.version < NODE_GRAPH_VERSION && has_v38_node_graphs(&doc.scene) {
        return Err("Node Materials require native version 38".into());
    }
    if doc.version < PRESET_CREDIT_VERSION
        && doc.preset.as_ref().is_some_and(|p| p.source.is_some())
    {
        return Err("Preset licence and credit require native version 37".into());
    }
    if doc.version < RENDER_ITEM_VERSION && doc.scene.render.has_render_item_rows() {
        return Err("Render item settings require native version 36".into());
    }
    if doc.version < EYE_HIDES_CHILDREN_VERSION && has_v35_eyes(&doc.scene) {
        return Err("An eye that hides its children requires native version 35".into());
    }
    if doc.version < ENVIRONMENT_VERSION && doc.scene.items.iter().any(|i| i.environment.is_some())
    {
        return Err("Environment items require native version 33".into());
    }
    if doc.version < SHADER_MENU_VERSION && has_v32_shader_menu(&doc.scene) {
        return Err("Shader layer instances and the Library require native version 32".into());
    }
    if doc.version < EDITOR_COLOR_VERSION && has_v31_editor_colors(&doc.scene) {
        return Err("Editor colors require native version 31".into());
    }
    if doc.version < GROUP_LOCATOR_VERSION && has_v30_locators(&doc.scene) {
        return Err("Group Locators require native version 30".into());
    }
    if doc.version < MULTI_ACTIVE_VERSION && has_v29_others(&doc.scene) {
        return Err("Selections on several active meshes require native version 29".into());
    }
    if doc.version < GEOMETRY_LOCK_VERSION && has_v28_locks(&doc.scene) {
        return Err("Locked geometry requires native version 28".into());
    }
    Ok(())
}
/// The same for native versions 26 and down.
fn check_features_to_26(doc: &Document) -> Result<()> {
    if doc.version < GRADIENT_VERSION && has_v26_gradients(&doc.scene) {
        return Err("Gradient, Vertex Map, Variation, Process and Occlusion layers, group Scale, Render Outputs and the newer Material settings require native version 26".into());
    }
    if doc.version < TEXTURES5_VERSION && has_v25_textures(&doc.scene) {
        return Err(
            "Gabor Noise, Poisson Cells and these locator settings require native version 25"
                .into(),
        );
    }
    if doc.version < MORE_PROCEDURALS_VERSION && has_v24_procedurals(&doc.scene) {
        return Err("Cellular, Wood, Ripples and Weave require native version 24".into());
    }
    if doc.version < LOCATOR_OPTIONS_VERSION && has_v23_locator_options(&doc.scene) {
        // Stage 1 files hold the placeholder names, read through aliases.
        if doc.version < TEXTURE_LOCATOR_VERSION {
            return Err("Texture Locator options require native version 23".into());
        }
    }
    if doc.version < PROCEDURAL_VERSION && has_v22_procedurals(&doc.scene) {
        return Err("Procedural textures require native version 22".into());
    }
    if doc.version < SHADER_SETTINGS_VERSION && has_v21_shaders(&doc.scene) {
        return Err(
            "Shader control, light linking and fog settings require native version 21".into(),
        );
    }
    if doc.version < CAMERA_PROPS_VERSION && has_v20_cameras(&doc.scene) {
        return Err("Camera properties (depth of field, overlays, background images) require native version 20".into());
    }
    if doc.version < TEXTURE_LOCATOR_VERSION && has_v19_locators(&doc.scene) {
        return Err("Texture Locators require native version 19".into());
    }
    if doc.version < GROUPS_VERSION && has_v18_groups(&doc.scene) {
        return Err("Item groups and Light Linking require native version 18".into());
    }
    if doc.version < SHADING_MODEL_VERSION && has_v17_materials(&doc.scene) {
        return Err(
            "Material Shading Model and Match Specular settings require native version 17".into(),
        );
    }
    if doc.version < ITEM_COMMON_VERSION && has_v16_items(&doc.scene) {
        return Err("Light properties (portals, Tier 2 lights, Physical Sun, targets, item Display/Assembly) require native version 16".into());
    }
    if doc.version < 14 && !doc.scene.shader_tree.is_default() {
        return Err("Shader tree layers require native version 14".into());
    }
    if doc.version < 13 && doc.scene.items.iter().any(|i| has_v13_sets(&i.mesh)) {
        return Err("Edge selection sets and set groups require native version 13".into());
    }
    if doc.version < 13 && has_cameras_lights(&doc.scene) {
        return Err("Cameras and lights require native version 13".into());
    }
    if doc.version < 12 && doc.scene.smoothing != crate::shading::SmoothingSettings::default() {
        return Err("Smoothing settings require native version 12".into());
    }
    if doc.version < 11
        && (!doc.scene.images.is_empty() || doc.scene.items.iter().any(|i| i.backdrop.is_some()))
    {
        return Err("Backdrops require native version 11".into());
    }
    if doc.version < 10 && doc.scene.items.iter().any(|i| i.subdivision.is_some()) {
        return Err("Subdivision settings require native version 10".into());
    }
    if doc.version < 9 && doc.scene.items.iter().any(|i| i.mesh.has_polylines()) {
        return Err("Polyline semantics require native version 9".into());
    }
    if doc.version < 8
        && doc
            .scene
            .items
            .iter()
            .any(|i| !i.mesh.attributes.normal_map_order.is_empty())
    {
        return Err("Normal-map creation order requires native version 8".into());
    }
    if doc.version < 7
        && doc
            .scene
            .items
            .iter()
            .any(|i| i.mesh.attributes.has_typed_data())
    {
        return Err("Typed maps and named sets require native version 7".into());
    }
    if doc.version < 6
        && doc.scene.items.iter().any(|i| {
            !i.mesh.attributes.point_uvs.is_empty()
                || !i.mesh.attributes.corner_weights.is_empty()
                || !i.mesh.attributes.corner_colors.is_empty()
                || !i.mesh.attributes.extrude_edge_uses.is_empty()
        })
    {
        return Err("Extrude point/corner storage requires native version 6".into());
    }
    if doc.version < 5
        && doc.scene.items.iter().any(|i| {
            !i.mesh.attributes.relative_morphs.is_empty()
                || !i.mesh.attributes.smoothing_labels.is_empty()
        })
    {
        return Err("Relative morphs and smoothing labels require native version 5".into());
    }
    Ok(())
}
/// The scene of a parsed and checked document, brought up to date from
/// its version, checked and with its materials' saved graphs opened.
fn settle_document(
    doc: Document,
    keep_broken_polygons: bool,
) -> Result<(Scene, Option<crate::preset::PresetHeader>)> {
    let mut scene = doc.scene;
    // Channels dragged onto Schematic pages (#54) become mapped outputs.
    crate::rigging::rig_node_maps::adopt_page_channels(&mut scene);
    // First, so everything below reads the angles as they were saved.
    if doc.version < XYZ_FIRST_VERSION {
        scene.xyz_items_to_x_first();
    }
    scene.settle_environment_transforms();
    // The Final Color output's old Bloom rows become the scene's Bloom.
    scene.move_old_output_bloom();
    if doc.version < ENVIRONMENT_VERSION && has_cameras_lights(&scene) {
        scene.ensure_environment()?;
    }
    if doc.version < SPECULAR_AMOUNT_VERSION {
        scene.convert_specular_from_reflectance();
    }
    // Texture layers from before version 19 (or written without one) get
    // their locators.
    let mut next = scene.next_id;
    scene.give_layers_locators(&mut next)?;
    // Environment layers without a locator get one at identity (v43).
    scene.give_environment_layers_locators(&mut next)?;
    if doc.version < XYZ_FIRST_VERSION {
        scene.environment_light_probes_to_spherical();
    }
    // A scene written elsewhere may hold polygons with mixed winding or an
    // edge shared by three polygons without listing those edges. Record
    // them as the file importers do, rather than refusing to open it.
    for item in &mut scene.items {
        if keep_broken_polygons {
            crate::mesh_cleanup::keep_broken_polygons(&mut item.mesh);
        }
        if item.mesh.attributes.extrude_edge_uses.is_empty() {
            let exceptions = crate::interchange::edge_exceptions(&item.mesh);
            if !exceptions.is_empty() {
                item.mesh.attributes.extrude_edge_uses = exceptions;
            }
        }
        // Checked now, while the edge uses just found are still remembered
        // (the topology memo keeps only a few meshes); `Scene::validate`
        // below then skips this mesh.
        item.mesh.validate()?;
    }
    // Instances take their sources' values for every setting they don't
    // override (shader_instances.rs).
    scene.shader_tree.sync_instances(None)?;
    // Mesh Instances show their sources' meshes (mesh_instance.rs).
    scene.sync_instances(None);
    // A file whose op links loop opens with the closing ops turned off
    // (SAFE-07).
    crate::mesh_stack::break_loops(&mut scene);
    // FLS-Q-OLD: falloffs read in the world before 110 keep their effect.
    // Before the Falloff steps below become falloff items, which are made
    // in item space already.
    if doc.version < FALLOFF_ITEM_SPACE_VERSION {
        crate::meshops::meshop_falloff_item_space::place_in_item_space(&mut scene);
    }
    // MSF-01: Falloff steps become falloff items in their ops' Tool Chains.
    crate::meshop_tool_chain::retire_falloff_steps(&mut scene)?;
    scene.drop_falloff_links();
    // DI-07: deformer steps have no Selection input any more; first, so
    // an old step's own rows never become items.
    crate::meshops::meshop_deformer_influence::retire_deformer_selections(&mut scene);
    // MFP-05: effector steps saved with their own placement get their
    // effector item, placed to deform as they did.
    crate::meshops::meshop_effector::adopt_effector_items(&mut scene);
    // EFX-01: settings saved on effector steps move onto their effector.
    crate::meshops::meshop_effector_settings::flush_all(&mut scene);
    // MSS-01: an op's own selection rows (older versions) become items.
    crate::meshop_selection_items::adopt_legacy(&mut scene);
    // CHL-70: old item-extras user channels join the rig's user channels.
    crate::rigging::rig_user_adopt::adopt_item_extras_channels(&mut scene);
    scene.validate()?;
    // #1518: Setup mode follows the rigs' saved context (`reopen_pose`
    // saved the items in that pose).
    scene.animation.setup = reopens_in_setup(&scene);
    // TK-42: a reopened scene shows its curves at the saved time; edits
    // that were never keyed don't survive closing it.
    let now = scene.time.current;
    crate::animation::pose(&mut scene, now);
    // Last, on the scene as it was saved: the saved graphs are the truth
    // where the layers now differ (materials stage 4).
    crate::materialx::saved::open(&mut scene, &doc.material_graphs)?;
    Ok((scene, doc.preset))
}

/// `check_newer_features` for the Render item's rows (versions 122 to 125)
/// and the motion blur rows (166).
fn check_newer_render_rows(doc: &Document) -> Result<()> {
    let rows: [(VersionCheck, u32, &str); 5] = [
        (
            has_motion_blur_rows,
            MOTION_BLUR_VERSION,
            "Motion Blur rows",
        ),
        (
            has_render_performance_rows,
            RENDER_PERFORMANCE_VERSION,
            "Performance rows",
        ),
        (has_cycles_extras_rows, CYCLES_EXTRAS_VERSION, "Cycles rows"),
        (
            has_pixel_filter_rows,
            PIXEL_FILTER_VERSION,
            "Antialiasing Filter rows",
        ),
        (has_gi_tab_rows, GI_TAB_VERSION, "Global Illumination rows"),
    ];
    match rows
        .into_iter()
        .find(|(has, version, _)| doc.version < *version && has(&doc.scene))
    {
        Some((_, version, what)) => Err(format!("{what} require native version {version}")),
        None => Ok(()),
    }
}

/// [`check_newer_features`] for growing domains and the cloth and Material
/// Body methods.
fn check_simulation_methods(doc: &Document) -> Result<()> {
    if doc.version < STEP_CAP_VERSION && has_step_cap(&doc.scene) {
        return Err(format!(
            "A CFL Number or Max Substeps on smoke or liquid requires native version {STEP_CAP_VERSION}"
        ));
    }
    if doc.version < PUSH_BODIES_VERSION && has_push_bodies(&doc.scene) {
        return Err(format!(
            "Material that pushes bodies requires native version {PUSH_BODIES_VERSION}"
        ));
    }
    if doc.version < GROWING_DOMAIN_VERSION && has_growing_domain(&doc.scene) {
        return Err(format!(
            "Growing simulation domains require native version {GROWING_DOMAIN_VERSION}"
        ));
    }
    if doc.version < CLOTH_METHOD_VERSION && has_cloth_method(&doc.scene) {
        return Err(format!(
            "Cloth methods require native version {CLOTH_METHOD_VERSION}"
        ));
    }
    if doc.version < MPM_METHOD_VERSION && has_mpm_method(&doc.scene) {
        return Err(format!(
            "Material Body methods require native version {MPM_METHOD_VERSION}"
        ));
    }
    Ok(())
}

/// Material board and Schematic page features (versions 145 to 151), in the
/// order [`check_features_from_120`] has always checked them.
fn check_graph_page_features(doc: &Document) -> Result<()> {
    if doc.version < KIT_LAYER_WIRES_VERSION
        && crate::kit_links::has_layer_wires(&doc.scene.shader_tree)
    {
        return Err(format!(
            "Wires between kit layers on a material board require native version {KIT_LAYER_WIRES_VERSION}"
        ));
    }
    if doc.version < BOARD_PAGE_VERSION && has_board_page_removals(&doc.scene) {
        return Err(format!(
            "Nodes taken off a material board's page require native version {BOARD_PAGE_VERSION}"
        ));
    }
    if doc.version < ELBOWS_VERSION && crate::rigging::schematic_elbows::has_elbows(&doc.scene) {
        return Err(format!(
            "Schematic wire elbows require native version {ELBOWS_VERSION}"
        ));
    }
    if doc.version < NOTES_VERSION && crate::rigging::schematic_notes::has_notes(&doc.scene) {
        return Err(format!(
            "Schematic notes require native version {NOTES_VERSION}"
        ));
    }
    if doc.version < SHOW_VALUES_VERSION && has_show_values(&doc.scene) {
        return Err(format!(
            "Schematic pages showing values require native version {SHOW_VALUES_VERSION}"
        ));
    }
    if doc.version < PINNED_NODES_VERSION && has_pinned_nodes(&doc.scene) {
        return Err(format!(
            "Pinned Schematic nodes require native version {PINNED_NODES_VERSION}"
        ));
    }
    if doc.version < GROUP_PORT_SIDES_VERSION && has_group_port_sides(&doc.scene) {
        return Err(format!(
            "Group ports wired on one side require native version {GROUP_PORT_SIDES_VERSION}"
        ));
    }
    Ok(())
}

/// [`check_newer_features`] for versions 120 and later.
fn check_features_from_120(doc: &Document) -> Result<()> {
    if doc.version < STACK_GRAPH_VERSION && has_stack_graph(&doc.scene) {
        return Err(format!(
            "Mesh Stack graph layouts and unplugged steps require native version {STACK_GRAPH_VERSION}"
        ));
    }
    if doc.version < STASH_VERSION && has_stash(&doc.scene) {
        return Err(format!(
            "Stash steps' stored meshes require native version {STASH_VERSION}"
        ));
    }
    check_simulation_methods(doc)?;
    check_graph_page_features(doc)?;
    if doc.version < MAP_ORDER_VERSION && has_map_order(&doc.scene) {
        return Err(format!(
            "Vertex map order requires native version {MAP_ORDER_VERSION}"
        ));
    }
    if doc.version < LAYOUT_BOUNDARY_VERSION && has_layout_boundary(&doc.scene) {
        return Err(format!(
            "Layout endpoint timing requires native version {LAYOUT_BOUNDARY_VERSION}"
        ));
    }
    if doc.version < BEZIER_TIME_VERSION && has_bezier_time(&doc.scene) {
        return Err(format!(
            "Weighted time interpolation requires native version {BEZIER_TIME_VERSION}"
        ));
    }
    if doc.version < GROUP_PORTS_VERSION && has_group_ports(&doc.scene) {
        return Err(format!(
            "Group ports require native version {GROUP_PORTS_VERSION}"
        ));
    }
    if doc.version < GRAPH_GROUPS_VERSION && has_graph_groups(&doc.scene) {
        return Err(format!(
            "Groups require native version {GRAPH_GROUPS_VERSION}"
        ));
    }
    if doc.version < OCIO_CONFIG_VERSION && has_ocio_config(&doc.scene) {
        return Err(format!(
            "A scene's OCIO config requires native version {OCIO_CONFIG_VERSION}"
        ));
    }
    if doc.version < IMAGE_COLORSPACE_VERSION && has_image_colorspaces(&doc.scene) {
        return Err(format!(
            "An image's Colorspace requires native version {IMAGE_COLORSPACE_VERSION}"
        ));
    }
    if doc.version < EFFECTOR_SETTINGS_VERSION && has_effector_settings(&doc.scene) {
        return Err(format!(
            "Effector settings require native version {EFFECTOR_SETTINGS_VERSION}"
        ));
    }
    if doc.version < EFFECTOR_ITEMS_VERSION && has_effector_items(&doc.scene) {
        return Err(format!(
            "Effector items require native version {EFFECTOR_ITEMS_VERSION}"
        ));
    }
    if doc.version < GRAPH_PORTS_VERSION && has_graph_ports(&doc.scene) {
        return Err(format!(
            "Nodegraph ports require native version {GRAPH_PORTS_VERSION}"
        ));
    }
    if doc.version < NODE_MAPS_VERSION && has_node_maps(&doc.scene) {
        return Err(format!(
            "Mapped Schematic channels require native version {NODE_MAPS_VERSION}"
        ));
    }
    if doc.version < NORMAL_SPACE_VERSION && has_normal_space(&doc.scene) {
        return Err(format!(
            "A normal output's Normal Space requires native version {NORMAL_SPACE_VERSION}"
        ));
    }
    if doc.version < WEIGHT_MAP_FALLOFF_VERSION && has_weight_map_falloffs(&doc.scene) {
        return Err(format!(
            "Weight Map Falloffs require native version {WEIGHT_MAP_FALLOFF_VERSION}"
        ));
    }
    if doc.version < NOISE_TYPE_VERSION && has_noise_types(&doc.scene) {
        return Err(format!(
            "Noise falloff types require native version {NOISE_TYPE_VERSION}"
        ));
    }
    if doc.version < RIG_CLAY_VERSION && has_rig_clay(&doc.scene) {
        return Err(format!(
            "Rig Clay requires native version {RIG_CLAY_VERSION}"
        ));
    }
    if doc.version < RIG_SCHEMES_VERSION && has_rig_schemes(&doc.scene) {
        return Err(format!(
            "Auto Rig schemes require native version {RIG_SCHEMES_VERSION}"
        ));
    }
    if doc.version < RIG_MODULES_VERSION && has_rig_modules(&doc.scene) {
        return Err(format!(
            "An Auto Rig's own module list requires native version {RIG_MODULES_VERSION}"
        ));
    }
    if doc.version < LAYER_TAGS_VERSION && has_layer_tags(&doc.scene) {
        return Err(format!(
            "Shader Tree layer tags require native version {LAYER_TAGS_VERSION}"
        ));
    }
    check_newer_render_rows(doc)?;
    if doc.version < HAUL_ASSIGNMENTS_VERSION && has_haul_assignments(&doc.scene) {
        return Err(format!(
            "Haul assignments require native version {HAUL_ASSIGNMENTS_VERSION}"
        ));
    }
    if doc.version < GENERATOR_LIMIT_VERSION && has_generator_limits(&doc.scene) {
        return Err(format!(
            "Generator Max Points require native version {GENERATOR_LIMIT_VERSION}"
        ));
    }
    Ok(())
}

/// Refuses a file that says it is older than the features it holds
/// (versions 52, 55 and 76 onwards; decode_document checks the rest).
fn check_newer_features(doc: &Document) -> Result<()> {
    check_features_from_120(doc)?;
    if doc.version < TRANSFORM_STACK_VERSION && has_transform_stack(&doc.scene) {
        return Err(format!(
            "Transform stacks require native version {TRANSFORM_STACK_VERSION}"
        ));
    }
    if doc.version < CHANNEL_LOCK_VERSION && has_locked_channels(&doc.scene) {
        return Err(format!(
            "Locked channels require native version {CHANNEL_LOCK_VERSION}"
        ));
    }
    if doc.version < LIQUID_QUALITY_VERSION && has_liquid_quality_settings(&doc.scene) {
        return Err(format!(
            "Liquid quality settings require native version {LIQUID_QUALITY_VERSION}"
        ));
    }
    if doc.version < MATERIAL_VALUES_VERSION && has_fine_material_values(&doc.scene) {
        return Err(format!(
            "Material Body values require native version {MATERIAL_VALUES_VERSION}"
        ));
    }
    if doc.version < PARTICLE_SURFACE_VERSION && has_particle_surfaces(&doc.scene) {
        return Err(format!(
            "Particle Surfaces require native version {PARTICLE_SURFACE_VERSION}"
        ));
    }
    if doc.version < KIT_DRIVER_DEFAULTS_VERSION
        && crate::scene_items::kit_driver::has_unbound_inputs(&doc.scene)
    {
        return Err(format!(
            "Unbound kit driver inputs require native version {KIT_DRIVER_DEFAULTS_VERSION}"
        ));
    }
    if doc.version < KIT_PACKAGES_VERSION
        && crate::scene_items::kit_package::scene_has_packages(&doc.scene)
    {
        return Err(format!(
            "Kit packages require native version {KIT_PACKAGES_VERSION}"
        ));
    }
    if doc.version < FALLOFF_CURVE_VERSION
        && crate::meshops::falloff_curve_commands::scene_has_curves(&doc.scene)
    {
        return Err(format!(
            "Falloff Curve requires native version {FALLOFF_CURVE_VERSION}"
        ));
    }
    if doc.version < LOCATOR_FILL_VERSION && has_locator_fill_settings(&doc.scene) {
        return Err(format!(
            "Locator fill settings require native version {LOCATOR_FILL_VERSION}"
        ));
    }
    if doc.version < FIRST_STACK_ROW_PROPERTIES_VERSION && has_stack_row_properties(&doc.scene) {
        return Err("Mesh Stack names and selection spaces require native version 97".into());
    }
    if doc.version < MATERIAL_VALUE_OUTPUTS_VERSION && has_v52_material_values(&doc.scene) {
        return Err("Material-value Render Outputs require native version 52".into());
    }
    if doc.version < RENDER_OUTPUTS_D_VERSION && has_v55_outputs(&doc.scene) {
        return Err("These Render Outputs require native version 55".into());
    }
    if doc.version < ACTIVATION_VERSION && has_v109_activation(&doc.scene) {
        return Err("Bodies that start asleep require native version 109".into());
    }
    if doc.version < BREAKS_VERSION && has_v108_breaks(&doc.scene) {
        return Err("Bond Breaks particle emitters require native version 108".into());
    }
    if doc.version < SMOKE_VERSION && has_v107_smoke(&doc.scene) {
        return Err("Smoke Domains and smoke sources require native version 107".into());
    }
    if doc.version < CONTINUUM_VERSION && has_v106_continua(&doc.scene) {
        return Err("Sand, snow, soil and liquids require native version 106".into());
    }
    if doc.version < BOND_VERSION && has_v105_bonds(&doc.scene) {
        return Err("Bond constraints require native version 105".into());
    }
    if doc.version < CLOTH_VERSION && has_v104_cloth(&doc.scene) {
        return Err("Cloth requires native version 104".into());
    }
    if doc.version < PARTICLE_VERSION && has_v103_particles(&doc.scene) {
        return Err("Particles and Particle Emitters require native version 103".into());
    }
    if doc.version < FORCE_VERSION && has_v102_forces(&doc.scene) {
        return Err("Dynamics Forces and goals require native version 102".into());
    }
    if doc.version < CONSTRAINT_VERSION && has_v101_constraints(&doc.scene) {
        return Err("Dynamics Constraints require native version 101".into());
    }
    if doc.version < PHYSICS_VERSION && has_v96_physics(&doc.scene) {
        return Err("Physics bodies and Dynamics Solvers require native version 96".into());
    }
    if doc.version < TIGHT_CONVERT_VERSION && has_v92_tight_convert(&doc.scene) {
        return Err("Tight Conversion on selection rows requires native version 92".into());
    }
    if doc.version < STATIC_MESH_VERSION && has_v91_static_mesh(&doc.scene) {
        return Err("Static Mesh items require native version 91".into());
    }
    if doc.version < LOCATOR_SHAPE_VERSION && has_v90_locator_shapes(&doc.scene) {
        return Err("Locators and locator shapes require native version 90".into());
    }
    if doc.version < LXO_KEPT_VERSION && has_v88_lxo_kept(&doc.scene) {
        return Err("Records kept from an LXO import require native version 88".into());
    }
    if doc.version < RETARGET_VERSION && has_v87_retarget(&doc.scene) {
        return Err("The Auto Rig's retargeting requires native version 87".into());
    }
    if doc.version < BIND_MESHES_VERSION && has_v86_bind_meshes(&doc.scene) {
        return Err(
            "The Auto Rig's bind meshes, attachments and resolutions require native version 86"
                .into(),
        );
    }
    if doc.version < USD_VARIANTS_VERSION && has_v85_variant_selections(&doc.scene) {
        return Err("USD variant selections and payloads require native version 85".into());
    }
    if doc.version < REFERENCE_VERSION && has_v84_reference(&doc.scene) {
        return Err("Reference items require native version 84".into());
    }
    if doc.version < USD_ORIGIN_VERSION && has_v83_usd_origin(&doc.scene) {
        return Err("USD origins require native version 83".into());
    }
    if doc.version < ITEM_SHEAR_VERSION && has_v82_shear(&doc.scene) {
        return Err("Item shear requires native version 82".into());
    }
    if doc.version < VOLUME_DEFORMERS_VERSION && has_v81_volume_deformers(&doc.scene) {
        return Err("Deformers on VDB Volumes require native version 81".into());
    }
    if doc.version < SPLINE_SPINE_VERSION && has_v80_spline_spine(&doc.scene) {
        return Err("The Auto Rig's spline spine requires native version 80".into());
    }
    if doc.version < PORT_GAPS_VERSION && has_v79_port_gaps(&doc.scene) {
        return Err("These settings require native version 79".into());
    }
    if doc.version < PASS_GROUP_ITEMS_VERSION && has_v78_pass_items(&doc.scene) {
        return Err("Items in render pass groups require native version 78".into());
    }
    if doc.version < RENDERER_SETTINGS_VERSION && has_v77_renderer_settings(&doc.scene) {
        return Err("Renderer settings require native version 77".into());
    }
    if doc.version < RIG_CONTROLLERS_VERSION && has_v76_controllers(&doc.scene) {
        return Err("Auto Rig controllers require native version 76".into());
    }
    Ok(())
}
/// Reads a recovery journal's small file at `path`, taking each mesh it
/// keeps in a file of its own from `read` (journal_parts.rs). A journal
/// written whole, as older builds wrote them, reads the same.
pub(super) fn load_journal_document(path: &Path, read: PartReader) -> Result<Scene> {
    let (mut scene, preset) = decode_file(read_limited(path)?, false, Some(read))?;
    if preset.is_some() {
        return Err("This is an Operandi preset, not a recovery journal".into());
    }
    crate::project_paths::resolve(&mut scene, path);
    scene.pack_static();
    Ok(scene)
}
/// Read a scene file. `project:` references are resolved against the
/// project the file is in (`project_paths::resolve`), so in memory every
/// path is absolute again.
pub fn load(path: &Path) -> Result<Scene> {
    let mut scene = match decode_file(read_limited(path)?, false, None)? {
        (scene, None) => scene,
        (_, Some(_)) => return Err(PRESET_NOT_SCENE.into()),
    };
    crate::project_paths::resolve(&mut scene, path);
    scene.pack_static();
    Ok(scene)
}
/// `load` for the MCP test bridge (BRQ-60 checks): a scene whose meshes
/// hold 1- or 2-point, repeated-point or zero-area polygons opens as-is,
/// in their order and with their points, for Mesh Cleanup to fix
/// (`mesh_cleanup::keep_broken_polygons`). Never used by File > Open.
pub fn load_keeping_broken_polygons(path: &Path) -> Result<Scene> {
    let (mut scene, preset) = decode_file(read_limited(path)?, true, None)?;
    if preset.is_some() {
        return Err("This is an Operandi preset, not a scene".into());
    }
    crate::project_paths::resolve(&mut scene, path);
    Ok(scene)
}
/// `load`, and when that refuses the file, `load_keeping_broken_polygons`
/// (the MCP test bridge; the first refusal is the one reported).
pub fn load_for_bridge(path: &Path) -> Result<Scene> {
    load(path).or_else(|strict| load_keeping_broken_polygons(path).map_err(|_| strict))
}
fn read_limited(path: &Path) -> Result<operandi_files::FileBytes> {
    operandi_files::view_whole(path, MAX_LOAD_BYTES)
}
/// A file size as people read it ("5.6 GB"), for messages about scene
/// files.
pub fn size_text(bytes: u64) -> String {
    operandi_files::size_text(bytes)
}
fn too_big() -> String {
    format!(
        "The scene is larger than the {} any scene file may be",
        operandi_files::size_text(MAX_LOAD_BYTES)
    )
}
/// Read top-level header fields in any order without decoding scene data.
fn destination_header(reader: impl Read) -> Result<(Option<String>, Option<u64>)> {
    use serde::de::{IgnoredAny, MapAccess, Visitor};
    struct Header<'a>(&'a mut (Option<String>, Option<u64>));

    impl<'de> Visitor<'de> for Header<'_> {
        type Value = ();

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a document object")
        }

        fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> std::result::Result<(), M::Error> {
            while let Some(key) = map.next_key::<String>()? {
                match key.as_str() {
                    "format" => {
                        let value = map.next_value::<serde_json::Value>()?;
                        self.0.0 = value.as_str().map(str::to_owned);
                    }
                    "version" => self.0.1 = map.next_value::<serde_json::Value>()?.as_u64(),
                    _ => {
                        map.next_value::<IgnoredAny>()?;
                    }
                }
                if self.0.0.is_some() && self.0.1.is_some() {
                    break;
                }
            }
            Ok(())
        }
    }

    let mut header = (None, None);
    // Keep a recognized header even if the rest is damaged or left unread.
    let result = serde::Deserializer::deserialize_map(
        &mut serde_json::Deserializer::from_reader(reader),
        Header(&mut header),
    );
    if let Err(e) = result
        && e.is_io()
    {
        return Err(format!("Cannot inspect destination: {e}"));
    }
    Ok(header)
}
/// Read a preset file (PB-50). A scene file is refused: scenes aren't
/// presets (PB-31 opens them as their own scene instead).
pub fn load_preset(path: &Path) -> Result<crate::preset::Preset> {
    match decode_file(read_limited(path)?, false, None)? {
        (mut scene, Some(header)) => {
            // A picture named relative to the preset (a content pack that
            // keeps its maps next to its presets, convert.rs) is found from
            // the preset's folder wherever the pack was copied.
            if let Some(folder) = path.parent() {
                for image in &mut scene.images {
                    let p = Path::new(&image.path);
                    if !image.path.is_empty() && p.is_relative() {
                        // Stored with `/` (preset_image_path); rebuilding it
                        // from its parts gives this system's separators, so
                        // on Windows it matches the picture's native path.
                        let rel: std::path::PathBuf = p.components().collect();
                        image.path = folder.join(rel).to_string_lossy().into_owned();
                    }
                }
            }
            Ok(crate::preset::Preset { header, scene })
        }
        (_, None) => Err("That's a scene file, not a preset; open it with File > Open…".into()),
    }
}
/// Read only a preset file's header (kind and thumbnail) without reading
/// its scene, for the preset browser's listing (CD-10, PB-106). Operandi
/// writes the header before the scene, so reading stops there; a file
/// written some other way is read whole.
pub fn read_preset_header(path: &Path) -> Result<crate::preset::PresetHeader> {
    #[derive(Deserialize)]
    struct HeaderOnly {
        format: String,
        version: u32,
        #[serde(default)]
        preset: Option<crate::preset::PresetHeader>,
    }
    const PREFIX: u64 = 8 << 20;
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut prefix = Vec::new();
    file.take(PREFIX)
        .read_to_end(&mut prefix)
        .map_err(|e| e.to_string())?;
    // Only scenes are kept in blocks, and their header isn't at the head.
    if super::block_file::starts_as_blocks(&prefix) {
        return Err("That's a scene file, not a preset".into());
    }
    let marker = b"\n  \"scene\":";
    if let Some(at) = prefix.windows(marker.len()).position(|w| w == marker) {
        let mut head = prefix[..at].to_vec();
        while head
            .last()
            .is_some_and(|c| c.is_ascii_whitespace() || *c == b',')
        {
            head.pop();
        }
        head.extend_from_slice(b"\n}");
        if let Ok(doc) = serde_json::from_slice::<HeaderOnly>(&head) {
            if doc.format != "Operandi" || !(1..=CURRENT_VERSION).contains(&doc.version) {
                return Err("Unsupported Operandi preset format/version".into());
            }
            return doc
                .preset
                .ok_or_else(|| "That's a scene file, not a preset".into());
        }
    }
    load_preset(path).map(|p| p.header)
}
/// Put `png` into a preset file's thumbnail slot (PB-52, PB-112's Replace
/// thumbnail), keeping everything else. `None` clears it.
pub fn set_preset_thumbnail(path: &Path, png: Option<&[u8]>) -> Result<()> {
    use base64::Engine;
    let mut preset = load_preset(path)?;
    preset.header.thumbnail = png.map(|p| base64::engine::general_purpose::STANDARD.encode(p));
    save_preset(path, &preset)
}
/// The PNG bytes in a preset header's thumbnail slot, if any.
pub fn preset_thumbnail(header: &crate::preset::PresetHeader) -> Option<Vec<u8>> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(header.thumbnail.as_deref()?)
        .ok()
}
/// A preset file's bytes, as [`save_preset`] writes them.
pub fn encode_preset(preset: &crate::preset::Preset) -> Result<Vec<u8>> {
    encode_document(&preset.scene, Some(&preset.header))
}
/// Write a preset file, as atomically as a scene (PB-40..42). The path
/// must end in `.oppreset`.
pub fn save_preset(path: &Path, preset: &crate::preset::Preset) -> Result<()> {
    // An environment preset is .openv; .oppreset stays accepted for it,
    // as builds before .openv wrote.
    let want = crate::preset::extension_for(preset.header.kind);
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let fits = ext.eq_ignore_ascii_case(want)
        || (preset.header.kind == crate::preset::PresetKind::Environment
            && ext.eq_ignore_ascii_case(crate::preset::PRESET_EXTENSION));
    if !fits {
        return Err(format!("A preset of this kind needs a .{want} file name"));
    }
    let relative = relative_preset_images(path, preset);
    let scene = relative.as_ref().unwrap_or(&preset.scene);
    let data = encode_document(scene, Some(&preset.header))?;
    write_atomic(path, &data)
}
/// `preset`'s scene with every picture inside the preset file's folder
/// named relative to that folder, or `None` when nothing changes.
/// [`load_preset`] turns such names back into full paths, so a preset
/// rewritten after a load (a new thumbnail, a re-render) stays portable
/// with its folder instead of pinning this machine's paths. Pictures
/// outside the folder keep their paths.
fn relative_preset_images(path: &Path, preset: &crate::preset::Preset) -> Option<Scene> {
    let folder = path.parent().filter(|f| !f.as_os_str().is_empty())?;
    let rel = |image: &str| {
        Path::new(image)
            .strip_prefix(folder)
            .ok()
            .filter(|r| !r.as_os_str().is_empty())
            // Stored with `/` on every system, as preset_image_path does, so
            // a preset saved on Windows finds its maps elsewhere.
            .map(|r| {
                r.components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/")
            })
    };
    if !preset.scene.images.iter().any(|i| rel(&i.path).is_some()) {
        return None;
    }
    let mut scene = preset.scene.clone();
    for image in &mut scene.images {
        if let Some(r) = rel(&image.path) {
            image.path = r;
        }
    }
    Some(scene)
}
/// Written through the one safe file writer (`operandi_files`): a unique
/// temporary beside the file, synced, then renamed over it. Errors keep
/// the previous file; no existing temporary is overwritten.
///
/// Files inside the project enclosing `path` are written project-relative
/// (`project_paths`); the scene in memory is left as it is.
pub fn save(path: &Path, scene: &Scene) -> Result<()> {
    save_streamed(path, scene, Layout::Lines, || true).map(|_| ())
}
/// `save` for background writes a quit may call off (the app's recovery
/// journal): `go_on` is asked before the write starts and again before
/// every piece of it; once it says no the write stops, nothing is left
/// behind and this returns false. The file is written without spaces or
/// line ends ([`Layout::Tight`]); `load` reads it like any scene file.
pub fn save_unless_called_off(
    path: &Path,
    scene: &Scene,
    go_on: impl Fn() -> bool,
) -> Result<bool> {
    save_streamed(path, scene, Layout::Tight, go_on)
}
/// The error `save_streamed` hands the safe file writer to make it drop
/// its temporary after a call-off; never shown.
const CALLED_OFF: &str = "called off";

/// Encodes `scene` straight into a temporary beside `path` and renames
/// it over `path` when it is whole (the one safe file writer).
fn save_streamed(
    path: &Path,
    scene: &Scene,
    layout: Layout,
    go_on: impl Fn() -> bool,
) -> Result<bool> {
    guard_destination(path, scene)?;
    path.file_name().ok_or("Choose a scene file path")?;
    let relative = crate::project_paths::project_root_for(path)
        .and_then(|root| crate::project_paths::to_project_relative(scene, &root));
    let scene = relative.as_ref().unwrap_or(scene);
    stream_atomic(path, go_on, |out| write_document(scene, layout, out))
}
/// Tests: the next save on this thread fails before writing anything
/// (`operandi_files::refuse_next_write_on_this_thread`).
#[doc(hidden)]
pub fn refuse_next_save_on_this_thread() {
    operandi_files::refuse_next_write_on_this_thread();
}
pub(crate) fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    path.file_name().ok_or("Choose a scene file path")?;
    operandi_files::write_atomic(path, data)
}

/// Check extension and source identity before creating any output temporary.
pub fn guard_destination(path: &Path, scene: &Scene) -> Result<()> {
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("opscene"))
    {
        return Err("Save requires a separate .opscene path; use File > Export for LXO".into());
    }
    if path.exists() {
        let file = File::open(path).map_err(|e| format!("Cannot inspect destination: {e}"))?;
        // Normal saves put the header first. Reordered files are streamed
        // until the header is found, without allocating their scene data.
        // Only recognized native headers establish a version guard.
        let (format, version) = destination_header(BufReader::new(file))?;
        if format.as_deref() == Some("Operandi")
            && !version.is_some_and(|v| (1..=u64::from(CURRENT_VERSION)).contains(&v))
        {
            return Err("Unsupported destination native version; existing file preserved".into());
        }
    }
    if let Some(source) = &scene.import_source {
        let original = Path::new(&source.path);
        if path == original
            || (path.canonicalize().ok().is_some()
                && path.canonicalize().ok() == original.canonicalize().ok())
        {
            return Err(
                "The imported LXO source is read-only; choose a separate native file".into(),
            );
        }
        #[cfg(unix)]
        if let Ok(meta) = path.metadata() {
            use std::os::unix::fs::MetadataExt;
            if source.device == Some(meta.dev()) && source.inode == Some(meta.ino()) {
                return Err("Destination aliases the read-only LXO source".into());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn save_guards_newer_native_destinations_even_after_large_nested_values() {
    let folder =
        std::env::temp_dir().join(format!("operandi-ordered-header-{}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    let path = folder.join("existing.opscene");
    let scene = Scene::default();
    let scene_member = format!(
        r#""scene":{{"version":1,"items":[{{"format":"Other","text":"{}"}}]}}"#,
        "x".repeat(80_000)
    );
    let future = CURRENT_VERSION + 1;
    for (format, version, protected) in [
        ("Operandi", future, true),
        ("Operandi", CURRENT_VERSION, false),
        ("Other", future, false),
    ] {
        let fields = [
            &format!(r#""format":"{format}""#),
            &format!(r#""version":{version}"#),
            &scene_member,
        ];
        for permutation in [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ] {
            let [a, b, c] = permutation.map(|i| fields[i]);
            let bytes = format!("{{{a},{b},{c}}}").into_bytes();
            std::fs::write(&path, &bytes).unwrap();
            let result = save(&path, &scene);
            if protected {
                assert!(
                    result
                        .unwrap_err()
                        .contains("Unsupported destination native version")
                );
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
            } else {
                result.unwrap();
                assert_eq!(std::fs::read(&path).unwrap(), encode(&scene).unwrap());
            }
        }
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[cfg(test)]
mod stream_tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "operandi-save-stream-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn cube_scene() -> Scene {
        let mut scene = Scene::default();
        scene.new_mesh().unwrap();
        scene.items.last_mut().unwrap().mesh =
            crate::primitives::primitive::cube_geometry(glam::DVec3::ZERO, glam::DVec3::ONE)
                .unwrap()
                .into();
        scene
    }

    /// A scene of one flat grid of `n` by `n` quads, each corner with a
    /// normal and a UV.
    fn grid_scene(n: usize) -> Scene {
        use crate::NormalRow;
        let mut mesh = crate::Mesh::default();
        for z in 0..=n {
            for x in 0..=n {
                mesh.vertices.push(glam::DVec3::new(x as f64, 0., z as f64));
            }
        }
        let at = |x: usize, z: usize| (z * (n + 1) + x) as u32;
        let mut faces = Vec::new();
        for z in 0..n {
            for x in 0..n {
                faces.push(crate::Face {
                    vertices: vec![at(x, z), at(x, z + 1), at(x + 1, z + 1), at(x + 1, z)],
                    uv: None,
                    material: "Default".into(),
                    smooth: false,
                    part: None,
                    material_label: None,
                });
            }
        }
        mesh.faces = faces.into();
        let rows = vec![NormalRow::from(vec![Some(glam::DVec3::Y); 4]); n * n];
        let a = &mut mesh.attributes;
        a.corner_normals.insert("normal".into(), rows);
        let uvs = (0..n * n)
            .map(|i| vec![Some(glam::DVec2::new(i as f64, 0.25)); 4])
            .collect();
        mesh.uv_maps.insert("Texture".into(), uvs);
        let mut scene = Scene::default();
        scene.new_mesh().unwrap();
        scene.items.last_mut().unwrap().mesh = mesh.into();
        scene
    }

    /// A scene with a big mesh is saved with its lists as raw blocks
    /// (version 94): smaller than the base64 form, no blob left in the
    /// JSON, and it reads back the same from the file and from memory,
    /// in both layouts.
    #[test]
    fn a_big_scene_is_saved_in_blocks_and_reads_back() {
        let dir = folder("blocks");
        let scene = grid_scene(40);
        let (lines, tight) = (dir.join("lines.opscene"), dir.join("tight.opscene"));
        save(&lines, &scene).unwrap();
        assert!(save_unless_called_off(&tight, &scene, || true).unwrap());
        for path in [&lines, &tight] {
            let bytes = std::fs::read(path).unwrap();
            let head = format!("{{\"format\":\"Operandi\",\"version\":{BLOCKS_VERSION},");
            assert!(bytes.starts_with(head.as_bytes()));
            assert!(bytes.ends_with(b"OPBLOCK1"));
            assert!(!bytes.windows(7).any(|w| w == b"\"blobs\""));
            assert!(bytes.len() < encode(&scene).unwrap().len());
            assert_eq!(load(path).unwrap(), scene);
            assert_eq!(decode(&bytes).unwrap(), scene);
            // What looks at the head of a file finds a scene of this
            // version, and no preset.
            let header = destination_header(&bytes[..]).unwrap();
            assert_eq!(
                header,
                (Some("Operandi".into()), Some(BLOCKS_VERSION.into()))
            );
            assert!(read_preset_header(path).unwrap_err().contains("scene file"));
        }
        // Saving over a scene kept in blocks is allowed (the destination
        // check reads its head).
        save(&lines, &scene).unwrap();
        // The scene encoded in memory, and a small scene's file, stay
        // plain JSON at their older number.
        let plain: serde_json::Value = serde_json::from_slice(&encode(&scene).unwrap()).unwrap();
        assert_eq!(plain["version"], PACKED_NORMALS_VERSION);
        let small = dir.join("small.opscene");
        save(&small, &cube_scene()).unwrap();
        assert!(std::fs::read(&small).unwrap().starts_with(b"{\n"));
    }

    /// A file kept in blocks that was cut short or changed on disk is
    /// refused with a message, whichever part was hit.
    #[test]
    fn a_damaged_block_file_is_refused() {
        let dir = folder("damaged");
        let path = dir.join("a.opscene");
        save(&path, &grid_scene(40)).unwrap();
        let whole = std::fs::read(&path).unwrap();
        let json_at = u64::from_le_bytes(whole[whole.len() - 28..][..8].try_into().unwrap());
        // A byte of a block, a byte of the JSON, and the foot's offsets.
        for at in [200, json_at as usize + 40, whole.len() - 28] {
            let mut bytes = whole.clone();
            bytes[at] ^= 0x55;
            std::fs::write(&path, &bytes).unwrap();
            let said = load(&path).unwrap_err();
            assert!(
                said.contains("damaged") || said.contains("outside the file"),
                "{at}: {said}"
            );
        }
        // Cut short: the foot is gone, so it isn't a scene at all.
        std::fs::write(&path, &whole[..whole.len() / 2]).unwrap();
        assert!(load(&path).is_err());
    }

    /// A save in blocks that is called off part way stops, leaves the
    /// earlier file alone and nothing else behind.
    #[test]
    fn a_block_save_called_off_leaves_the_earlier_file() {
        let dir = folder("blocks-off");
        let path = dir.join("a.opscene");
        save(&path, &cube_scene()).unwrap();
        let before = std::fs::read(&path).unwrap();
        let asked = std::sync::atomic::AtomicU32::new(0);
        // Yes before the save starts, no at its first piece.
        let once = || asked.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 1;
        assert!(!save_unless_called_off(&path, &grid_scene(40), once).unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    }

    /// A streamed save writes the bytes `encode` gives, so files keep
    /// their shape.
    #[test]
    fn a_streamed_save_is_what_encode_gives() {
        let dir = folder("same");
        let scene = cube_scene();
        let path = dir.join("a.opscene");
        save(&path, &scene).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), encode(&scene).unwrap());
        assert_eq!(load(&path).unwrap(), scene);
    }

    /// A scene with a big vertex normal map is written at version 93 with
    /// the map packed and reads back the same; a small one keeps its
    /// older number and its arrays. A file from a newer build says so,
    /// whether or not this build can parse it.
    #[test]
    fn big_normal_maps_are_packed_at_version_93() {
        let scene_of = grid_scene;
        let big = scene_of(32);
        assert!(crate::mesh_pack::packs(32 * 32));
        let bytes = encode(&big).unwrap();
        let doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(doc["version"], PACKED_NORMALS_VERSION);
        assert_eq!(decode(&bytes).unwrap(), big);
        let small = scene_of(2);
        let doc: serde_json::Value = serde_json::from_slice(&encode(&small).unwrap()).unwrap();
        assert!(doc["version"].as_u64().unwrap() < u64::from(PACKED_NORMALS_VERSION));
        // The same file as the build before this one wrote it, arrays
        // throughout, still opens.
        let mut arrays = serde_json::to_value(scene_of(2)).unwrap();
        let rows = serde_json::to_value(vec![vec![[0.0, 1.0, 0.0]; 4]; 4]).unwrap();
        arrays["items"][0]["mesh"]["attributes"]["corner_normals"]["normal"] = rows;
        assert_eq!(serde_json::from_value::<Scene>(arrays).unwrap(), small);
        // A newer build's file: parseable or not, the message is the same.
        let mut newer = serde_json::from_slice::<serde_json::Value>(&bytes).unwrap();
        newer["version"] = (CURRENT_VERSION + 1).into();
        let said = decode(&serde_json::to_vec(&newer).unwrap()).unwrap_err();
        assert!(said.contains("saved by a newer Operandi"), "{said}");
        newer["scene"]["a_field_from_the_future"] = 1.into();
        let said = decode(&serde_json::to_vec(&newer).unwrap()).unwrap_err();
        assert!(said.contains("saved by a newer Operandi"), "{said}");
    }

    /// The journal's tight layout is smaller and reads back the same.
    #[test]
    fn a_tight_save_is_smaller_and_reads_back() {
        let dir = folder("tight");
        let scene = cube_scene();
        let (lines, tight) = (dir.join("lines.opscene"), dir.join("tight.opscene"));
        save(&lines, &scene).unwrap();
        assert!(save_unless_called_off(&tight, &scene, || true).unwrap());
        let size = |p: &Path| std::fs::metadata(p).unwrap().len();
        assert!(size(&tight) < size(&lines));
        assert_eq!(load(&tight).unwrap(), scene);
    }

    /// Called off before it starts or part way: nothing written, no
    /// temporary left, and an earlier file is kept.
    #[test]
    fn a_save_called_off_leaves_nothing_behind() {
        let dir = folder("off");
        let scene = cube_scene();
        let path = dir.join("j.opscene");
        assert!(!save_unless_called_off(&path, &scene, || false).unwrap());
        let asked = std::cell::Cell::new(0);
        let once = || asked.replace(asked.get() + 1) == 0;
        assert!(!save_unless_called_off(&path, &scene, once).unwrap());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        save(&path, &scene).unwrap();
        let before = std::fs::read(&path).unwrap();
        let asked = std::cell::Cell::new(0);
        let once = || asked.replace(asked.get() + 1) == 0;
        assert!(!save_unless_called_off(&path, &scene, once).unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    }
}
