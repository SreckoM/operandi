//! The icon studio: Operandi's own UI icons rendered from small 3D scenes
//! with Cycles, so every rendered icon shares one camera, one light rig
//! and one set of materials.
//!
//! The studio scene ([`studio_scene`], saved as
//! `tools/icon-studio/studio.opscene`) holds what every icon shares:
//!
//! - an orthographic camera looking down the (1, 1, 1) diagonal at the
//!   origin, the same 30° isometric view as the vector icon generator
//!   (`tools/operandi-icons`), scaled so a 1 m cube centred on the origin
//!   fills the picture as the generator's unit cube fills its 32 px canvas;
//! - a key light from above and to the left and a soft 4-colour sky, tuned
//!   so a clay cube's top, left and right faces come out near the
//!   generator's top, left and right greys;
//! - one material per [`MATERIALS`] entry, picked by polygon tag, in the
//!   generator's palette (yellow-orange is always "selected", cyan new
//!   geometry, red/green/blue X/Y/Z).
//!
//! An icon scene is a copy of the studio with geometry added (File > Save
//! As in Operandi). At render time only its geometry is used:
//! [`render_scene`] puts the icon's items into a fresh copy of the studio,
//! so the studio's camera, lights, sky and materials always win and an
//! icon can't drift from the shared look by editing its own copy.
mod channels;
mod frame_modes;

use glam::DVec3;
use operandi_core::shader_tree::{
    GroupMask, MaterialChannels, NewLayer, NodeKind, TagMask, TagType,
};
use operandi_core::{Mesh, Result, Scene, Transform};

/// The pixel sizes every icon is rendered at, each also at 2× for
/// high-density screens.
pub const SIZES: [u32; 4] = [16, 20, 24, 32];

/// Half the picture's height (and width) in metres: a 1 m cube seen along
/// the diagonal spans 2·√(2/3) m from top to bottom, and the generator draws
/// that span 25.8 px tall on its 32 px canvas (`UNIT` = 12.9 px per edge).
pub const HALF_SIZE: f64 = 1.0127;

/// How far from the origin the camera sits along the diagonal, metres.
/// Anything outside the icon box is far closer, so nothing is clipped.
pub const CAMERA_DISTANCE: f64 = 10.;

/// The polygon tag of the material untagged polygons fall back to.
pub const CLAY: &str = "Clay";

/// One shared material: the polygon tag that picks it and its colour as
/// sRGB hex (the generator's palette, `conventions.py`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StudioMaterial {
    pub tag: &'static str,
    pub hex: u32,
    pub roughness: f64,
    pub metallic: f64,
    /// Glow strength (Luminous Intensity); 0 for everything but Glow.
    pub luminous: f64,
}

/// The shared materials, the Base Material (Clay) first. Clay is a light
/// neutral that the light rig shades into the generator's face greys.
pub const MATERIALS: [StudioMaterial; 8] = [
    StudioMaterial {
        tag: CLAY,
        hex: 0xE4E9EE,
        roughness: 0.6,
        metallic: 0.,
        luminous: 0.,
    },
    StudioMaterial {
        tag: "Selected",
        hex: 0xFFD470,
        roughness: 0.5,
        metallic: 0.,
        luminous: 0.,
    },
    StudioMaterial {
        tag: "New",
        hex: 0x56B4D3,
        roughness: 0.5,
        metallic: 0.,
        luminous: 0.,
    },
    StudioMaterial {
        tag: "Axis X",
        hex: 0xD85C58,
        roughness: 0.5,
        metallic: 0.,
        luminous: 0.,
    },
    StudioMaterial {
        tag: "Axis Y",
        hex: 0x4EAA73,
        roughness: 0.5,
        metallic: 0.,
        luminous: 0.,
    },
    StudioMaterial {
        tag: "Axis Z",
        hex: 0x4C8CD6,
        roughness: 0.5,
        metallic: 0.,
        luminous: 0.,
    },
    // Lit things (lights, lamps): a warm white that glows, so it reads as
    // light rather than as "selected" yellow-orange (Jason, 2026-11-20).
    StudioMaterial {
        tag: "Glow",
        hex: 0xFFE4A0,
        roughness: 0.5,
        metallic: 0.,
        luminous: 0.45,
    },
    StudioMaterial {
        tag: "Ink",
        hex: 0x263442,
        roughness: 0.7,
        metallic: 0.,
        luminous: 0.,
    },
];

/// The ink colour the renderer outlines silhouettes with (sRGB hex), for
/// the set used on light interface colours.
pub const INK: u32 = 0x263442;
/// The light outline, for the set used on dark interface colours: the
/// generator's foreground on its dark previews.
pub const LIGHT_INK: u32 = 0xDCE3E9;

/// The direction toward the key light: mostly from above, tipped toward
/// +Z so the left (+Z) face is lit less than the top and the right (+X)
/// face sees only the sky, as in the generator's shading.
pub fn key_direction() -> DVec3 {
    DVec3::new(-0.08, 0.95, 0.37).normalize()
}

/// The key light's irradiance, W/m², and colour (linear). Provisional:
/// tuned so a clay cube's faces land within a few levels of the
/// generator's face greys (see the icon studio README).
pub const KEY_INTENSITY: f64 = 2.54;
pub const KEY_COLOR: [f64; 3] = [1.0, 0.97, 0.86];
/// The key's angular size in degrees: soft shadow edges.
pub const KEY_SPREAD_DEGREES: f64 = 3.;

/// Samples per pixel the studio renders with. Icons are tiny, so plenty
/// of samples are cheap, and they anti-alias edges at render time.
pub const SAMPLES: u32 = 512;

/// An sRGB hex colour as linear RGB.
pub fn linear_from_hex(hex: u32) -> [f64; 3] {
    let channel = |shift: u32| {
        let s = f64::from((hex >> shift) & 0xFF) / 255.;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    [channel(16), channel(8), channel(0)]
}

fn set_material(m: &mut MaterialChannels, look: &StudioMaterial) {
    m.diffuse_color = linear_from_hex(look.hex);
    m.roughness = look.roughness;
    m.metallic = look.metallic;
    if look.luminous > 0. {
        m.luminous_color = linear_from_hex(look.hex);
        m.luminous_intensity = look.luminous;
    }
    m.smoothing = 1.;
    m.smoothing_angle = 40.;
}

/// Writes `look` onto the shader tree's Base Material.
fn set_base_material(scene: &mut Scene, look: &StudioMaterial) -> Result<()> {
    let base = scene
        .shader_tree
        .nodes
        .iter()
        .find(|n| matches!(n.kind, NodeKind::Material(_)))
        .ok_or("The studio's shader tree has no Base Material")?;
    let mut node = base.clone();
    if let NodeKind::Material(m) = &mut node.kind {
        set_material(m, look);
    }
    scene.shader_tree.replace(node)
}

/// A material group for polygons tagged `look.tag`, holding one material.
fn add_tag_material(scene: &mut Scene, look: &StudioMaterial) -> Result<()> {
    let group = scene.shader_tree.add(NewLayer::Group, None)?;
    let mut node = scene.shader_tree.get(group).ok_or("no group")?.clone();
    node.name = look.tag.into();
    node.kind = NodeKind::Group(GroupMask {
        tag_type: TagType::Material,
        tag: TagMask::Name(look.tag.into()),
        ..GroupMask::default()
    });
    scene.shader_tree.replace(node)?;
    let material = scene.shader_tree.add(NewLayer::Material, Some(group))?;
    let mut node = scene
        .shader_tree
        .get(material)
        .ok_or("no material")?
        .clone();
    node.parent = Some(group);
    node.name = format!("{} Material", look.tag);
    if let NodeKind::Material(m) = &mut node.kind {
        set_material(m, look);
    }
    scene.shader_tree.replace(node)
}

/// The camera's settings: orthographic, framing [`HALF_SIZE`] metres
/// either side of the centre on a square picture.
pub fn camera_settings() -> operandi_core::camera_light::CameraSettings {
    let mut camera = operandi_core::camera_light::new_scene_camera_settings();
    camera.projection = operandi_core::camera_light::Projection::Orthographic;
    let (_, half_tan) = camera.half_tangents(1.);
    // Orthographic size is the frame a perspective lens would see at the
    // Target Distance (CL-Q02), so the distance sets the size.
    camera.target_distance = HALF_SIZE / half_tan;
    camera.focus_distance = CAMERA_DISTANCE;
    camera.clipping = false;
    camera
}

fn aimed(eye: DVec3, target: DVec3) -> Transform {
    Transform {
        translation: eye,
        rotation: operandi_core::camera_light::look_at_rotation(eye, target),
        ..Default::default()
    }
}

/// The studio: camera, key light, sky and shared materials, no geometry.
pub fn studio_scene() -> Result<Scene> {
    let mut scene = Scene::default();
    let eye = DVec3::ONE.normalize() * CAMERA_DISTANCE;
    let camera = scene.add_camera(camera_settings(), aimed(eye, DVec3::ZERO))?;
    scene.set_render_camera(camera)?;
    if let Some(item) = scene.items.iter_mut().find(|i| i.id == camera) {
        item.name = "Icon Camera".into();
    }

    let key = operandi_core::camera_light::LightSettings {
        intensity: KEY_INTENSITY,
        color: KEY_COLOR,
        spread_angle: KEY_SPREAD_DEGREES.to_radians(),
        ..Default::default()
    };
    let key_at = key_direction() * CAMERA_DISTANCE;
    let light = scene.add_light(key, aimed(key_at, DVec3::ZERO))?;
    if let Some(item) = scene.items.iter_mut().find(|i| i.id == light) {
        item.name = "Key Light".into();
    }

    let sky = scene.add_environment()?;
    if let Some(env) = scene
        .items
        .iter_mut()
        .find(|i| i.id == sky)
        .and_then(|i| i.environment.as_mut())
    {
        // A soft, slightly cool sky: the faces the key doesn't reach still
        // read, cooler than the lit ones. The camera never sees it
        // (renders are transparent).
        let m = &mut env.material.settings;
        // About half the fill the first, softer rig had, with a brighter
        // key and crisper shadows (Jason chose the more dramatic look,
        // 2026-11-20).
        m.zenith = [0.194, 0.225, 0.252];
        m.sky = [0.167, 0.194, 0.239];
        m.ground = [0.117, 0.140, 0.171];
        m.nadir = [0.081, 0.095, 0.122];
        m.sky_exponent = 2.;
        m.ground_exponent = 2.;
    }
    if let Some(item) = scene.items.iter_mut().find(|i| i.id == sky) {
        item.name = "Icon Sky".into();
    }

    set_base_material(&mut scene, &MATERIALS[0])?;
    for look in &MATERIALS[1..] {
        add_tag_material(&mut scene, look)?;
    }

    scene.render.frame = [32, 32];
    scene.render.samples = SAMPLES;
    scene.render.denoise = false;
    Ok(scene)
}

/// A sample icon the studio can write, to prove the pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sample {
    /// The cube primitive: a clay cube.
    Cube,
    /// Polygon selection: a clay cube with its top face selected.
    SelectedFace,
    /// The sphere primitive.
    Sphere,
    /// The cylinder primitive.
    Cylinder,
    /// Edge Bevel: a cube with its top-left edge cut, the new face cyan.
    EdgeBevel,
    /// A point light: a glowing bulb on a dark screw base.
    PointLight,
    Cone,
    Torus,
    Capsule,
    Ellipsoid,
    /// Vertex selection mode: the cube's visible corners selected.
    SelectedVertices,
    /// Edge selection mode: the cube's visible edges selected.
    SelectedEdges,
    /// Polygon Bevel: the cube's upper right edge cut, the cut cyan.
    Bevel,
    /// Extrude: a box whose top grew upward, new sides cyan, top selected.
    Extrude,
    /// Spike: a cyan pyramid rising from a box's top.
    Spike,
    /// Curve: a cyan curve through four light points.
    Curve,
    /// Bezier Curve: a cyan curve with a selected tangent handle.
    BezierCurve,
    /// B-Spline: a cyan curve pulled toward a cage of light points.
    BSpline,
    /// Pen: a flat polygon with its points, the newest edge cyan.
    Pen,
    /// Tube: a pipe swept through cyan points.
    Tube,
    /// Arc: a cyan quarter arc of edges and points round a centre.
    Arc,
    /// Bridge: two blocks joined by a cyan bridge.
    Bridge,
    /// Thicken: a thin plate whose new sides are cyan.
    Thicken,
    /// Smooth Shift: top and front pushed out together, cyan walls between.
    SmoothShift,
    /// Edge Extrude: the top right edge pulled out into a cyan ridge.
    EdgeExtrude,
    /// Edge Chamfer: the front edge cut into one flat cyan strip.
    EdgeChamfer,
    /// Vertex Bevel: the upper right corner cut off by a cyan triangle.
    VertexBevel,
    /// Vertex Extrude: the upper right corner pulled out into a cyan point.
    VertexExtrude,
    /// Loop Slice: three evenly spaced cyan loops round the cube.
    LoopSlice,
    /// Inset: a selected inner top face joined to the cube's corners.
    Inset,
    /// Triple: the cube's faces split into triangles by cyan diagonals.
    Triple,
    /// A mesh item: a small cube.
    MeshItem,
    /// A scene: a cube standing on a ground plate.
    Scene,
    /// Copy: a cube and its copy with a cyan top.
    Copy,
    /// Clone: a cube and two copies with cyan tops in a line.
    Clone,
    /// Array: a cube and its copies with cyan tops in a three by three grid.
    Array,
    /// Radial Array: a cube and its copies with cyan tops round a circle.
    RadialArray,
    /// Dicer: the cube cut into four blocks, pulled apart.
    Dicer,
    /// Julienne: the cube cut into three slabs, pulled apart.
    Julienne,
    /// Taper: a column narrowing toward its top.
    Taper,
    /// Bulge: a column swollen round its middle.
    Bulge,
    /// Flare: a column opening out toward its top.
    Flare,
    /// Twist: a square column wrung about its axis.
    Twist,
    /// Bend: a straight bar bent up through a quarter turn.
    Bend,
    /// Shear: a block whose top slides along a red X arrow.
    Shear,
    /// Text: an extruded capital T.
    Text,
    /// Twist Bevel: a tapering cyan tube curling up from the top face, its tip selected.
    TwistBevel,
    /// Poly Haul: the selected top face with an arrow pushing it out.
    PolyHaul,
    /// Shift: the selected top and front faces moved out on their own, the box left open.
    Shift,
    /// Scale Offset: the selected top face shrunk, the sides leaning in to follow.
    ScaleOffset,
    /// Scale Offset Detach: a smaller selected face lifted off the top on new cyan points.
    ScaleOffsetDetach,
    /// Add Loop: one cyan edge loop round the cube.
    AddLoop,
    /// Add Point: a new cyan point on the cube's front top edge.
    AddPoint,
    /// Edge Extend: a plate extended past its selected border edge by a cyan row.
    EdgeExtend,
    /// Edge Crease: the selected front edge with cyan sharpness marks.
    EdgeCrease,
    /// Vertex Tear: the upper right corner torn off and lifted, selected.
    VertexTear,
    /// Merge: two blocks joined at a cyan seam, arrows pointing in.
    Merge,
    /// Unmerge: a block split in two, arrows pointing apart.
    Unmerge,
    /// Ground Align: a selected block over its cyan footprint on the ground.
    GroundAlign,
    /// Mirror: a step block and its cyan-topped mirror image either side of a cyan plane.
    Mirror,
    /// Boolean: a cyan ball sunk through the cube's top.
    Boolean,
    /// Sketch Extrude: a selected square profile and a cyan path to sweep along.
    SketchExtrude,
    /// Curve Extrude: a selected square profile and a cyan curve with knots.
    CurveExtrude,
    /// Bezier Extrude: a selected profile and a cyan Bezier curve with end handles.
    BezierExtrude,
    /// B-Spline Extrude: a selected profile and a cyan B-spline in its cage.
    BsplineExtrude,
    /// Pen Extrude: a selected profile and a cyan path of straight segments.
    PenExtrude,
    /// Curve Clone: a cube and cyan-topped copies along a curve with knots.
    CurveClone,
    /// Bezier Clone: cubes along a Bezier curve with end handles.
    BezierClone,
    /// B-Spline Clone: cubes along a B-spline in its cage.
    BsplineClone,
    /// Pen Clone: cubes along straight segments between knots.
    PenClone,
    /// Scatter Clone: cubes dropped at loose spots on a flat patch.
    ScatterClone,
    /// Chamfer: the upper right edge rounded into cyan rows.
    Chamfer,
    /// Edge Slide: a selected edge on the top with a two-way arrow.
    EdgeSlide,
    /// Edge Relax: a jagged chain smoothed into a cyan curve.
    EdgeRelax,
    /// Vertex Merge: three selected points drawn into one.
    VertexMerge,
    /// Vertex Weld: a selected point moving onto the cube's corner.
    VertexWeld,
    /// Vertex Slide: a selected point on an edge with a two-way arrow.
    VertexSlide,
    /// Detriangulate: faint diagonals fading from the cube's faces.
    Detriangulate,
    /// Symmetrize: one half kept, the other mirrored from it in cyan, welded
    /// along a selected seam.
    Symmetrize,
    /// Topology Pen: a flat strip of quads with a new cyan quad pulled out
    /// of its end edge, the two new points as dots.
    TopologyPen,
    /// Link off (an X/Y/Z group's link button, UIC-56): a broken chain,
    /// two links pulled apart.
    LinkIndependent,
    /// Link: same value. Two equal links joined.
    LinkCopy,
    /// Link: scale together. A big link joined to a small one.
    LinkProportional,
    /// Link: add together. Two equal links joined, with a cyan plus.
    LinkRelative,
    /// Fix Black Dots: a dark pinch dot on a plate, ringed in cyan.
    FixBlackDots,
    /// Edge Zip: the rows either side of a selected loop pulled onto it.
    EdgeZip,
    /// Diagonal Re-Direct: two selected quads meeting at a corner, a cyan diagonal through it.
    DiagonalRedirect,
    /// Contour: a cyan ring loop laid round a background ball.
    Contour,
    /// Mesh Paint: cyan copies brushed onto a plate inside a selected brush ring.
    MeshPaint,
    /// Mesh Paint Instance: a selected source above, linked to the cyan copies on the plate.
    MeshPaintInstance,
    /// Clone as a Replicator: the copies sit on dark points (a point cloud).
    ReplicaClone,
    /// CurveClone as a Replicator: the copies sit on dark points (a point cloud).
    CurveReplica,
    /// BezierClone as a Replicator: the copies sit on dark points (a point cloud).
    BezierReplica,
    /// BsplineClone as a Replicator: the copies sit on dark points (a point cloud).
    BsplineReplica,
    /// PenClone as a Replicator: the copies sit on dark points (a point cloud).
    PenReplicate,
    /// ScatterClone as a Replicator: the copies sit on dark points (a point cloud).
    ReplicaScatter,
    /// Array as a Replicator: the copies sit on dark points (a point cloud).
    ReplicaArray,
    /// RadialArray as a Replicator: the copies sit on dark points (a point cloud).
    ReplicaRadialArray,
    /// Mirror as a Replicator: the copies sit on dark points (a point cloud).
    ReplicaMirror,
    /// MeshPaint as a Replicator: the copies sit on dark points (a point cloud).
    MeshPaintReplica,
    /// Clone as instances: the copies linked to the source by dashed lines.
    InstanceClone,
    /// CurveClone as instances: the copies linked to the source by dashed lines.
    CurveInstance,
    /// BezierClone as instances: the copies linked to the source by dashed lines.
    BezierInstance,
    /// BsplineClone as instances: the copies linked to the source by dashed lines.
    BsplineInstance,
    /// PenClone as instances: the copies linked to the source by dashed lines.
    PenInstance,
    /// ScatterClone as instances: the copies linked to the source by dashed lines.
    InstanceScatter,
    /// Array as instances: the copies linked to the source by dashed lines.
    InstanceArray,
    /// RadialArray as instances: the copies linked to the source by dashed lines.
    InstanceRadialArray,
    /// Mirror as instances: the copies linked to the source by dashed lines.
    InstanceMirror,
    /// Vertex Normal Tools: a ball with cyan normal arrows.
    VertexNormalTools,
    /// Recalculate Vertex Normals: a cube with a cyan normal out of each face.
    RecalculateNormals,
    /// Harden: a selected hard edge, its two faces' normals split apart.
    HardenNormals,
    /// Soften: a rounded edge with one cyan normal across it.
    SoftenNormals,
    /// Select Hard Edges: a cube with its hard edges selected.
    SelectHardEdges,
    /// Transfer Normals: a source ball's normals copied onto a plate.
    TransferNormals,
    /// Spin Polygon Vertex Indices: a selected quad with a cyan turning arrow.
    SpinVertexIndices,
    /// Guides: light cyan guide lines across a plate, a point snapped to one.
    Guides,
    /// Timeline: a clock face.
    TimelineClock,
    /// First Frame: a bar and a triangle pointing to it.
    FirstFrame,
    /// Last Frame: a triangle pointing to a bar.
    LastFrame,
    /// Previous Frame: a small triangle stepping left off a frame tile.
    PreviousFrame,
    /// Next Frame: a small triangle stepping right off a frame tile.
    NextFrame,
    /// Play: a triangle.
    Play,
    /// Stop: a square.
    Stop,
    /// Previous Key: a triangle pointing left to a cyan key.
    PreviousKey,
    /// Next Key: a triangle pointing right to a cyan key.
    NextKey,
    /// First Key: a bar beside a cyan key.
    FirstKey,
    /// Last Key: a cyan key beside a bar.
    LastKey,
    /// Key Selected Channels: a cyan key on three channel lines.
    KeyChannels,
    /// Key Selected Items: a cyan key over a cube.
    KeyItems,
    /// Insert Frame: a cyan plus over a frame tile.
    InsertFrame,
    /// Remove Frame: a dark minus over a frame tile.
    RemoveFrame,
    /// Apply: a cyan key with a cyan tick.
    ApplyKeys,
    /// Discard: a cyan key with a dark cross.
    DiscardKeys,
    /// Auto Key: a cyan key ringed by a turning arrow.
    AutoKey,
    /// Graph Editor: a dark curve with cyan keys on a tile.
    GraphEditor,
    /// Key Keeping Shape: a new cyan key set on a curve that keeps its shape.
    KeyKeepingShape,
    /// Break: a key whose two selected handles point apart.
    BreakTangents,
    /// Unify: a key whose selected handles line up.
    UnifyTangents,
    /// Pre behaviour: a curve repeated before its first key.
    PreBehaviour,
    /// Post behaviour: a curve repeated after its last key.
    PostBehaviour,
    /// Cycle: a wave with a turning arrow.
    CycleCurve,
    /// Shadow copy: a curve and its grey shadow.
    ShadowCopy,
    /// Shadow swap: a curve and its shadow with a two-way arrow.
    ShadowSwap,
    /// Normalised: a wave held between two bars.
    Normalised,
    /// Stacked: three curves one above another.
    Stacked,
    /// Isolate: one cyan curve among grey ones.
    IsolateCurve,
    /// Velocity: a curve with an arrow along its slope.
    Velocity,
    /// Link Related: two keys joined by a link.
    LinkRelated,
    /// Box Scale: keys inside a selected box with corner handles.
    BoxScale,
    /// Retime: keys on a curve over a two-way time arrow.
    Retime,
    /// Speed: a dial with a cyan-tipped needle.
    CurveSpeed,
    /// In slope: a key with its incoming handle selected.
    InSlope,
    /// Out slope: a key with its outgoing handle selected.
    OutSlope,
    /// Presets: three stacked cards with curve shapes.
    CurvePresets,
    /// Animation Editors: a panel with a curve above a row of keys.
    AnimationEditors,
    /// Constrain: a cyan cone aimed at a cube along a dashed line.
    Constrain,
    /// Hierarchy: a parent cube above two children, joined by dark links.
    Hierarchy,
    /// Channel Links: two channel sliders joined by a cyan link.
    ChannelLinks,
    /// Schematic: three node tiles wired together in cyan.
    Schematic,
    /// Bake: a curve set with a cyan key at every frame.
    BakeKeys,
    /// Setup: a skeleton standing in its straight rest pose on a selected base.
    SetupPose,
    /// Skeleton: a joint chain with its newest bone and joint cyan.
    SkeletonTool,
    /// Skin: a bent mesh tube bound to the cyan bones beside it.
    SkinMesh,
    /// Apply IK (Two-Bone): a bent two-bone limb reaching a cyan goal.
    IkTwoBone,
    /// Apply IK (Chain): a curving bone chain reaching a cyan goal.
    IkChain,
    /// IK Up Vector: a bent limb whose knee points at a selected pole.
    IkUpVector,
    /// IK Goal: a cyan target with a bone tip in it.
    IkGoal,
    /// Pose tool: a limb pinned at its root, its tip dragged by a cyan arrow.
    PoseTool,
    /// Assign IK (full body): a figure with cyan goals at its hands and feet.
    IkFullBody,
    /// Switch IK/FK: a limb with a cyan IK goal at its tip and a selected FK turn at its root.
    IkFkSwitch,
    /// Unparent: a selected child cut from its parent.
    Unparent,
    /// Add Parent: a child linked up to a new cyan parent.
    AddParent,
    /// Compensation: the parent moves, the child stays pinned.
    Compensation,
    /// Add Joints to Bind: a skin tube gaining a cyan joint.
    AddJointsToBind,
    /// Smooth weights: red weight columns in an even hill.
    SmoothWeights,
    /// Normalize weights: stacked columns all reaching one cyan line.
    NormalizeWeights,
    /// Mirror weights: red columns mirrored across a cyan line.
    MirrorWeights,
    /// Isolate weights: one red column among grey ones.
    IsolateWeights,
    /// Split Left/Right: red columns left, blue right, a dark divider.
    SplitWeights,
    /// Bake weights: red columns pressed onto a selected strip.
    BakeWeights,
    /// Add Position Task: an IK goal with a cyan move cross.
    AddPositionTask,
    /// Add Orientation Task: an IK goal with a cyan turn arrow.
    AddOrientationTask,
    /// IK/FK Set Keys: a cyan key beside an IK goal.
    IkFkSetKeys,
    /// Select Switch Channels: a switch with a selected knob.
    SelectSwitchChannels,
    /// Select IK Solvers: a selected limb with its goal.
    SelectIkSolvers,
    /// Match Goal: the goal snapped onto the limb's tip.
    MatchGoal,
    /// Update Rest Pose: a T-pose with a cyan refresh arrow.
    UpdateRestPose,
    /// Disable IK: a limb and goal struck through.
    DisableIk,
    /// Remove IK: a limb and goal with a dark cross.
    RemoveIk,
    /// Action Center World: X, Y and Z arrows from the world origin.
    ActionWorld,
    /// Action Center Local: a turned cube with its own axes.
    ActionLocal,
    /// Camera: a movie camera with two reels.
    Camera,
    /// Spot light: a lamp housing with a glowing lens.
    SpotLight,
    /// Area light: a glowing panel.
    AreaLight,
    /// Directional light: parallel glowing rays.
    DirectionalLight,
    /// Cylinder light: a glowing tube with caps.
    CylinderLight,
    /// Dome light: a glowing dome on a base.
    DomeLight,
    /// Photometric light: a housing over a glowing light pattern.
    PhotometricLight,
    /// Portal light: a window with sky-blue panes.
    PortalLight,
    /// Backdrop: a picture plate with hills and a sun.
    Backdrop,
    /// Duplicate item: a cube and its cyan copy.
    DuplicateItem,
    /// Duplicate Hierarchy: a parent and child and their cyan copy.
    DuplicateHierarchy,
    /// Key Position: move arrows and a key.
    KeyPosition,
    /// Key Rotation: a turn arrow and a key.
    KeyRotation,
    /// Key Scale: a growing square and a key.
    KeyScale,
    /// Key Transforms: a key with X, Y and Z arrows.
    KeyTransforms,
    /// Auto Key off: the auto key loop with a grey key struck through.
    AutoKeyOff,
    /// Auto Key animated channels: the loop with a key over a curve.
    AutoKeyAnimated,
    /// Auto Key all channels: the loop with three keys.
    AutoKeyAll,
    /// Playblast: a film strip with a play arrow.
    Playblast,
    /// Render frame range: frames with a rendered ball and a range bracket.
    RenderRange,
    /// Time ranges: a time ruler with two coloured ranges.
    TimeRanges,
    /// Snapping options: a magnet with sliders.
    SnapOptions,
    /// Snaps and Precision: a magnet over a ruler.
    SnapsPrecision,
    /// Insert: a cyan item put between a parent and its child.
    RigInsert,
    /// Extract: an item pulled out of a hierarchy.
    RigExtract,
    /// Parent to Group Locator: a cyan locator over two items.
    GroupLocator,
    /// Rotation constraint: an item turning with its target.
    ConstrainRotation,
    /// Scale constraint: an item scaling with its target.
    ConstrainScale,
    /// Transform constraint: an item moving with its target.
    ConstrainTransform,
    /// Direction constraint: an item aimed at its target.
    ConstrainDirection,
    /// Distance constraint: a measured gap to the target.
    ConstrainDistance,
    /// Path constraint: an item on a cyan path.
    ConstrainPath,
    /// Path Position constraint: an item sliding along a path.
    ConstrainPathPosition,
    /// Path Normal constraint: an item following the path's normal.
    ConstrainPathNormal,
    /// Position constraint, several targets.
    ConstrainPositionMulti,
    /// Rotation constraint, several targets.
    ConstrainRotationMulti,
    /// Direction constraint, several targets.
    ConstrainDirectionMulti,
    /// Remove Dynamic Parent: a cyan parent link crossed out.
    RemoveDynamicParent,
    /// Unbind: a skin and its bones with a broken link.
    Unbind,
    /// New Biped Rig: a cyan skeleton figure.
    BipedRig,
    /// Fit Guides to Mesh: cyan guides inside a body.
    GuideFit,
    /// Guide Symmetry: guide halves either side of a centre line.
    GuideSymmetry,
    /// Mirror guides left to right.
    GuideMirrorLr,
    /// Mirror guides right to left.
    GuideMirrorRl,
    /// Reset Guides: guides with a cyan reset arrow.
    GuideReset,
    /// Guide context: the guide dots.
    ContextGuide,
    /// Assemble context: the rig's pieces apart.
    ContextAssemble,
    /// Meshes context: the body mesh.
    ContextMeshes,
    /// Form context: the skeleton with cyan control rings.
    ContextForm,
    /// Animate context: a posed skeleton and a key.
    ContextAnimate,
    /// Build Skeleton: a cyan skeleton through the guides.
    BuildSkeleton,
    /// More joints: a chain and a plus.
    MoreJoints,
    /// Fewer joints: a chain and a minus.
    FewerJoints,
    /// Add Level: a cyan level on the stack.
    AddLevel,
    /// Level Up: up the stack to the top level.
    LevelUp,
    /// Level Down: down the stack to the base level.
    LevelDown,
    /// Delete Higher Levels: the top level crossed out.
    DeleteHigher,
    /// Apply Multiresolution: levels pressed into the mesh.
    ApplyMultires,
    /// Sculpt Push: a dent pressed into a block, with the brush ring.
    SculptPush,
    /// Sculpt Move: a bump pulled up.
    SculptMove,
    /// Sculpt Inflate: a dome swelling outward.
    SculptInflate,
    /// Sculpt Fold: a sharp folded ridge.
    SculptFold,
    /// Sculpt Carve: a V groove cut across.
    SculptCarve,
    /// Sculpt Scar: a narrow cut with raised lips.
    SculptScar,
    /// Sculpt Clay: stacked layers built up.
    SculptClay,
    /// Sculpt Smooth: rough surface turning smooth.
    SculptSmooth,
    /// Sculpt Attenuate: ripples flattened under the brush.
    SculptAttenuate,
    /// Sculpt Smudge: a bump dragged into a tail.
    SculptSmudge,
    /// Sculpt Flatten: a hill with its top planed flat.
    SculptFlatten,
    /// Sculpt Emboss: a raised cross pattern.
    SculptEmboss,
    /// Sculpt Spin: a swirl with a turning arrow.
    SculptSpin,
    /// Sculpt Center Pinch: a sharp peak pinched to a point.
    SculptCenterPinch,
    /// Sculpt Tangent Pinch: a ridge pinched to a line.
    SculptTangentPinch,
    /// Vertex Map Paint: a red weight stroke.
    VmapPaint,
    /// Vertex Map Smooth: a red patch, ragged edge smoothed.
    VmapSmooth,
    /// Vertex Map Scale Down: a red patch with a down arrow.
    VmapScaleDown,
    /// Vertex Map Erase: a red patch with a stroke erased.
    VmapErase,
    /// Vertex Map Set Value: all red, with a slider.
    VmapSetValue,
    /// Smooth brush tip: a soft bell.
    TipSmooth,
    /// Hard brush tip: a flat-topped disc.
    TipHard,
    /// Sphere brush tip: a half ball.
    TipSphere,
    /// Procedural brush tip: rings round a bump.
    TipProcedural,
    /// Stamp brush tip: a raised cross.
    TipStamp,
    /// Text brush tip: a raised letter T.
    TipText,
    /// Texture brush tip: a raised checker.
    TipTexture,
    /// Mirror Operation: a cube, its cyan mirror twin and an operation stack.
    MirrorOperation,
    /// Transfer from Background: weights flowing up from a background mesh.
    VmapTransfer,
    /// Select Soft: a cube's rounded edge selected.
    SelectSoftEdges,
    /// Convert to Hard Edges: a cube outlined in crisp orange edges.
    ConvertHardEdges,
    /// Toggle Vertex Normal Maps: corner normals struck through.
    ToggleVertexNormals,
    /// Morph to Normals: a ball pushed out along its normals.
    MorphToNormals,
    /// Split Normals: two normals apart at each end of a ridge.
    SplitNormals,
    /// Bake Curvature: a bumpy patch, hollows dark, with an image tile.
    BakeCurvature,
    /// Bake Thickness: thin parts dark, thick light, with an image tile.
    BakeThickness,
    /// Pad Texture to UVs: an island bleeding outward on its tile.
    PadTexture,
    /// Add Fur Texture: short strands on a cyan tile.
    AddFurTexture,
    /// Geometry to Brush: a cube turning into a brush tip.
    GeometryToBrush,
    /// Relax Mesh: a crumpled grid easing flat.
    RelaxMesh,
    /// Convert to Vector Displacement: a grey tile turning into RGB.
    VectorDisplacement,
    /// Remesh: uneven triangles becoming an even grid.
    Remesh,
    /// Environment: a sky dome with a sun.
    EnvironmentItem,
    /// Sketch: a pencil drawing a stroke.
    SketchTool,
    /// Quick Align: a selected cube moved onto another.
    QuickAlignTool,
    /// Ruler: a ruler with ticks.
    RulerTool,
    /// Protractor: a half disc with a selected arm.
    ProtractorTool,
    /// Dimensions: a cube with its size arrows.
    DimensionsTool,
    /// Snapping: a magnet holding a point.
    SnappingToggle,
    /// Paint target: a red bullseye on an image tile.
    PaintTarget,
    /// Airbrush: a spray can with red spray.
    PaintAirbrush,
    /// Paintbrush: a brush with a red stroke.
    PaintPaintbrush,
    /// Eraser: an eraser over a broken stroke.
    PaintEraser,
    /// Clone: a stroke copied from a source mark.
    PaintClone,
    /// Line: a straight red line between two points.
    PaintLine,
    /// Fill: a tipped bucket over a red fill.
    PaintFill,
    /// Linear Gradient: warm bands with an arrow.
    PaintLinearGradient,
    /// Radial Gradient: warm rings.
    PaintRadialGradient,
    /// Smudge: a red blob smeared along an arrow.
    PaintSmudge,
    /// Blur: a water drop over a soft stroke.
    PaintBlur,
    /// Sharpen: a sharp point over a stroke.
    PaintSharpen,
    /// Lasso: a rope loop round a selected area.
    PaintLasso,
    /// Save Preset: a brush tip going into a drawer.
    PaintSavePreset,
    /// Image Ink nozzle: a nozzle scattering pieces.
    PaintNozzle,
    /// Image ink: an ink drop over a picture.
    InkImage,
    /// Parametric ink: an ink drop with sliders.
    InkParametric,
    /// Random ink: an ink drop and a die.
    InkRandom,
    /// Projection ink: a projector beam on an ink drop.
    InkProjection,
    /// Add Color Texture: RGB bands and a plus.
    AddColorTexture,
    /// Add Displacement Texture: a bumpy patch and a plus.
    AddDisplacementTexture,
    /// Add Mask Texture: black and white bands and a plus.
    AddMaskTexture,
    /// Invert: a tile and its inverse.
    ImageInvert,
    /// Clear: a painted tile crossed out.
    ImageClear,
    /// Expand Seams: an island pushed outward.
    ImageExpandSeams,
    /// Set Resolution: a pixel grid with size arrows.
    ImageSetResolution,
    /// Flatten: stacked layers pressed into one.
    ImageFlatten,
    /// Duplicate transform: a row of copies with a move handle.
    DuplicateTransform,
    /// Tack: a cube pinned onto a surface.
    TackTool,
    /// Solid Drill: a cyan shape drilled through a block.
    SolidDrill,
    /// Axis Drill: a drill shape through a block along an axis.
    AxisDrill,
    /// Curve Boolean: two loops and their union outline.
    CurveBoolean,
    /// Automatic Retopology: a ball with clean quad flow.
    AutoRetopology,
    /// Retopo Sketch: a stroke leaving a strip of quads.
    RetopoSketch,
    /// Retopo Edge Lock: a padlock on an edge.
    RetopoEdgeLock,
    /// Retopo Edge Flow: an edge loop with an arrow.
    RetopoEdgeFlow,
    /// Freeze curve: a curve turning into a polygon strip.
    CurveFreeze,
    /// Make Open Curve: a curve with free ends.
    CurveMakeOpen,
    /// Make Closed Curves: a closed loop.
    CurveMakeClosed,
    /// Make Curve Fill: a loop with a cyan face.
    CurveMakeFill,
    /// Edges to Curves: selected edges becoming a curve.
    EdgesToCurves,
    /// Open Curve Offset: a curve and its offset copy.
    CurveOffsetOpen,
    /// Curve Offset Trio: a curve and three offsets.
    CurveOffsetTrio,
    /// Closed Curve Offset: a loop and its offset.
    CurveOffsetClosed,
    /// Convert Curves: points changing style along a curve.
    CurveConvert,
    /// Bezier Tangent: a Bezier point with both handles.
    BezierTangent,
    /// Set Curves Color: a curve with colour swatches.
    CurveColor,
    /// Align Winding: two loops turning the same way.
    CurveWinding,
    /// Cut: a selected cube lifted out of its dashed outline.
    EditCut,
    /// Paste: a cyan cube on a clipboard.
    EditPaste,
    /// Paste Tool: a cyan cube dropped onto a surface.
    PasteTool,
    /// Draw Patch: a cyan patch inside four selected curves.
    DrawPatch,
    /// Solid Sketch: a stroke swelling into a solid.
    SolidSketchTool,
    /// Push: a cube pushed out along its normals.
    DeformPush,
    /// Smooth: a rough ball turning smooth.
    DeformSmooth,
    /// Element Move: one point with move arrows.
    ElementMove,
    /// Element Push: a soft dent pushed in.
    ElementPush,
    /// Flex: a column flexed at a selected point.
    DeformFlex,
    /// Jitter: cubes shaken out of line.
    DeformJitter,
    /// Linear Align: points pulled onto a line.
    LinearAlign,
    /// Radial Align: points on a circle.
    RadialAlign,
    /// Quantize: a surface stepped into levels.
    DeformQuantize,
    /// Sculpt: a bump with a brush ring.
    DeformSculpt,
    /// Soft Drag: a soft bump dragged sideways.
    SoftDrag,
    /// Soft Move: a soft bump moved up.
    SoftMove,
    /// Soft selection move: a soft bump with move axes.
    SoftSelectionMove,
    /// Soft selection rotate: a soft bump with rotate rings.
    SoftSelectionRotate,
    /// Soft selection scale: a soft bump with scale handles.
    SoftSelectionScale,
    /// Soft selection transform: a soft bump with every handle.
    SoftSelectionTransform,
    /// Swirl: a spiral on a surface.
    DeformSwirl,
    /// Vortex: a widening helix.
    DeformVortex,
    /// Radial Sweep: a profile swept round an axis.
    RadialSweepTool,
    /// Edge Slice: a cut across a cube's edge.
    EdgeSliceTool,
    /// Polygon Slice: a polygon cut by a line.
    PolygonSliceTool,
    /// Curve Slice: a cube cut along a curve.
    CurveSliceTool,
    /// Pen Slice: a cube cut along a pen path.
    PenSliceTool,
    /// Axis Slice: a cube cut by an axis plane.
    AxisSliceTool,
    /// Primitive Slice: a circle cut into a cube.
    PrimitiveSliceTool,
    /// Freeze: a smooth ball frozen into facets.
    FreezeSubdivision,
    /// Subdivision surface: a smooth ball in its cage.
    SdsSubdivide,
    /// Subdivide smooth: a rounded ball with new loops.
    SubdivideSmooth,
    /// Subdivide faceted: a cube with each face split.
    SubdivideFaceted,
    /// Subdivide options: a split cube with sliders.
    SubdivideOptions,
    /// Unsubdivide: a split cube losing its loops.
    Unsubdivide,
    /// Flatten N-gons: a polygon pressed flat.
    FlattenNgons,
    /// Poly Reduct: a dense ball becoming a low one.
    PolyReduct,
    /// Create vertex: a new point on a surface.
    VertexCreate,
    /// Transform: move, rotate and scale handles together.
    TransformGizmo,
    /// UV Project: a cube projected onto the UV square.
    UvProject,
    /// Project from View: lines from the eye onto the UV square.
    UvProjectView,
    /// Unwrap: a cube unfolded into a cross.
    UvUnwrap,
    /// Relax: an island with its grid evened out.
    UvRelax,
    /// Pelt: an island stretched to the corners.
    UvPelt,
    /// Island Align: islands against one edge.
    UvIslandAlign,
    /// Quick Align: an island laid straight.
    UvQuickAlign,
    /// Orient: an island turning to the axes.
    UvOrient,
    /// To Origin: an island moved to the corner.
    UvToOrigin,
    /// Texel Density: a checker on an island.
    UvTexelDensity,
    /// Split: an island cut in two.
    UvSplit,
    /// Sew: two islands stitched together.
    UvSew,
    /// Move and Sew: an island moved to its partner.
    UvMoveSew,
    /// Select Border: an island's outline selected.
    UvSelectBorder,
    /// Rectangle: an island squared off.
    UvRectangle,
    /// Peeler: a curved quad strip laid out as a straight row.
    UvPeeler,
    /// Export UVs: the UV layout drawn on a page, sent out.
    UvExport,
    /// Atlas: many islands in the square.
    UvAtlas,
    /// Pack: islands packed tight.
    UvPack,
    /// Fit: an island filling the square.
    UvFit,
    /// Flip U: an island flipped across.
    UvFlipU,
    /// Flip V: an island flipped up and down.
    UvFlipV,
    /// Mirror U: an island mirrored across a line.
    UvMirrorU,
    /// Mirror V: an island mirrored up and down.
    UvMirrorV,
    /// Align Up: islands against the top.
    UvAlignUp,
    /// Align Down: islands against the bottom.
    UvAlignDown,
    /// Align Left: islands against the left.
    UvAlignLeft,
    /// Align Right: islands against the right.
    UvAlignRight,
    /// UV Seam: a cube with a dashed seam.
    UvSeamDialog,
    /// Add Seam: a seam and a plus.
    UvSeamAdd,
    /// Clear Seam: a seam and a cross.
    UvSeamClear,
    /// Select Seam: a seam and a pointer.
    UvSeamSelect,
    /// Seam Marker: a seam and a marker pen.
    UvSeamMarker,
    /// Delete Map: an island crossed out.
    UvDeleteMap,
    /// Unwrap Tool: a seamed cube and its unfolded cross.
    UvUnwrapTool,
    /// Unwrap and Relax: an unfolded cross with an even grid.
    UvUnwrapRelax,
    /// Quick U: an island laid along U.
    UvQuickU,
    /// Quick V: an island laid along V.
    UvQuickV,
    /// Island U Center: islands on the middle line.
    UvIslandUCenter,
    /// Island U Max: islands against the right.
    UvIslandUMax,
    /// Island V Min: islands against the bottom.
    UvIslandVMin,
    /// Island V Center: islands on the middle line.
    UvIslandVCenter,
    /// Island V Max: islands against the top.
    UvIslandVMax,
    /// UV symmetry off.
    UvSymOff,
    /// UV symmetry in U.
    UvSymU,
    /// UV symmetry in V.
    UvSymV,
    /// UV symmetry centre.
    UvSymCenter,
    /// UV Symmetrize: one half copied to the other.
    UvSymmetrize,
    /// UV brush: a brush ring over an island.
    UvBrush,
    /// Error UVs: an island with a warning sign.
    UvErrors,
    /// Unmapped: an empty dashed island outline.
    UvUnmapped,
    /// Copy UVs: an island and its copy.
    UvCopy,
    /// Cut UVs: an island lifted out of its outline.
    UvCut,
    /// Paste UVs: an island dropped in.
    UvPaste,
    /// Delete UVs: a selected island crossed out.
    UvDelete,
    /// Set Value: an island with a slider.
    UvSetValue,
    /// Rotate: an island with a turn arrow.
    UvRotate,
    /// Select Tile: one of four tiles selected.
    UvSelectTile,
    /// Tile left.
    UvTileLeft,
    /// Tile right.
    UvTileRight,
    /// Tile up.
    UvTileUp,
    /// Tile down.
    UvTileDown,
    /// Move: a cube with its three move arrows.
    MoveTool,
    /// Rotate: a cube with its three rotate rings.
    RotateTool,
    /// Scale: a cube with its three scale handles.
    ScaleTool,
    /// Transform: a cube with move, rotate and scale handles.
    TransformTool,
    /// Action Center: a pivot dot on a cube.
    ActionCenterIcon,
    /// Falloff: bars falling off along a curve.
    FalloffIcon,
    /// Symmetry: two selected cubes either side of a plane.
    SymmetryIcon,
    /// Work Plane: a grid with its normal.
    WorkplaneIcon,
    /// Script: a page of code with a play arrow.
    ScriptActionIcon,
    /// Drag snap: a magnet pulling a cube.
    DragSnapIcon,
    /// Rigid drag snap: a magnet pulling two linked cubes.
    DragSnapRigid,
    /// Planar rotate snap: a ring of snap stops.
    PlanarRotateSnap,
    /// Planar rotate snap about an axis.
    PlanarRotateSnapAxis,
    /// Absolute scale: a cube scaled to a measured size.
    ScaleAbsolute,
    /// Absolute size: a selected cube with its dimensions.
    SizeAbsolute,
    /// Absolute Scaling: a cube over a ruler.
    AbsoluteScaling,
    /// Advanced handles: move arrows with plane handles.
    AdvancedHandles,
    /// Bug report: a red beetle.
    BugIcon,
    /// Channels panel header (CHL-130): Load Animated Only.
    ChannelsAnimatedOnly,
    /// Channels panel header (CHL-130): Load Group Members.
    ChannelsGroupMembers,
    /// Channels panel header (CHL-130): Load Item Channels.
    ChannelsItem,
    /// Channels panel header (CHL-130): Load Selected.
    ChannelsLoadSelected,
    /// Channels panel header (CHL-130): Lock.
    ChannelsLock,
    /// Channels panel header (CHL-130): view options gear.
    ChannelsOptions,
    /// Channels panel header (CHL-130): search funnel.
    ChannelsSearch,
    /// Channels panel header (CHL-130): search funnel, lit while the row is open.
    ChannelsSearchOn,
    /// Channels panel header (CHL-130): Load Transform Channels.
    ChannelsTransform,
    /// Channels panel Haul column: drag arrows any way (CHL-184 hover).
    HaulDragAny,
    /// Channels panel Haul column: sideways drag (CHL-181).
    HaulDragSideways,
    /// Channels panel Haul column: up-and-down drag (CHL-181).
    HaulDragUpDown,
    /// Channels panel Haul column: mouse, no button (CHL-184).
    HaulMouse,
    /// Channels panel Haul column: mouse, left button.
    HaulMouseLeft,
    /// Channels panel Haul column: mouse, middle button.
    HaulMouseMiddle,
    /// Channels panel Haul column: mouse, right button.
    HaulMouseRight,
    /// Render: a ball lit on a stage.
    RenderIcon,
    /// Material tag: a tag and a red material ball.
    TagMaterial,
    /// Part tag: a tag and a selected block.
    TagPart,
    /// Smoothing group tag: a tag and a smooth ball.
    TagSmoothingGroup,
    /// Selection set tag: a tag and selected dots.
    TagSelectionSet,
    /// Shader tree output: an image tile with an arrow out.
    TreeOutputItem,
    /// Shader: a shaded ball.
    TreeShaderItem,
    /// Material: a red ball.
    TreeMaterialItem,
    /// Group: stacked layers.
    TreeGroupItem,
    /// Texture: a checker tile.
    TreeTextureItem,
    /// Folder: a yellow folder.
    TreeFolderItem,
    /// Reference: a tile with chain links.
    TreeReferenceItem,
    /// Node material: linked nodes.
    TreeNodeMaterialItem,
    /// Environment: a sky dome over ground.
    TreeEnvironmentItem,
    /// UV map: an island on the UV square.
    TreeUvMapItem,
    /// Effect: a glowing star.
    TreeEffectItem,
    /// PSD layers: three stacked image layers.
    PsdLayers,
    /// Paint layout: a palette.
    LayoutPaint,
    AddBodyMuscles,
    MirrorMuscle,
    Muscle,
    AttachMuscles,
    AddInfluence,
    /// Select All: every tile of a grid selected.
    SelectAll,
    /// Invert: half a grid selected, a two-way arrow across.
    SelectInvert,
    /// Connected: one island of tiles selected, another not.
    SelectConnected,
    /// Invert Connected: the other island selected, a two-way arrow.
    SelectInvertConnected,
    /// Grow: a selected middle with a new ring round it.
    SelectGrow,
    /// Shrink: a selected middle, its old ring dark.
    SelectShrink,
    /// Loop: a band round a sliced cube selected.
    SelectLoop,
    /// Ring: the edges across a band selected.
    SelectRing,
    /// Next Loop: the middle band selected, the one above new.
    SelectNextLoop,
    /// Previous Loop: the middle band selected, the one below new.
    SelectPreviousLoop,
    /// Close Loop: part of a band selected, the gap new.
    SelectCloseLoop,
    /// More: a selected patch and a plus.
    SelectMore,
    /// Less: a selected patch and a minus.
    SelectLess,
    /// Boundary: the outer edge of a grid selected.
    SelectBoundary,
    /// Symmetrical: a tile and its mirror selected, the X axis between.
    SelectSymmetrical,
    /// Between: two selected tiles, those between new.
    SelectBetween,
    /// Shortest Path: two selected corners, a stepped path between new.
    SelectShortestPath,
    /// Conditional Loop: part of a band selected, stopping at a dark mark.
    SelectConditionalLoop,
    /// Conditional Loop Tool: the same with a pointer.
    SelectConditionalLoopTool,
    /// Convert to Vertices: a selected top face, its corners new.
    ConvertToVertices,
    /// Convert to Edges: a selected top face, its edges new.
    ConvertToEdges,
    /// Convert to Polygons: selected corners, the face between new.
    ConvertToPolygons,
    /// Coplanar Polygons Tool: the level tiles selected, raised ones not, a pointer.
    SelectCoplanarTool,
    /// Coplanar Edges: edges on the level part of a grid selected.
    SelectCoplanarEdges,
    /// Colinear Vertices: points in a line selected, one off it not.
    SelectColinear,
    /// Diagonal: the diagonal tiles of a grid selected.
    SelectDiagonal,
    /// Sharp: a roof's ridge selected.
    SelectSharp,
    /// Assign Selection Set: selected tiles and a plus.
    SelectionSetAssign,
    /// Create Selection Set Group: selected tiles and a new block.
    SelectionSetGroup,
    /// Use Selection Set: an arrow down onto selected tiles.
    SelectionSetUse,
    /// Delete Selection Set: selected tiles struck through.
    SelectionSetDelete,
    /// Lazy Selection: a pointer trailing a few selected tiles.
    SelectLazy,
    /// Center X: a block with a red arrow back to the middle.
    CenterX,
    /// Center Y: a block with a green arrow back to the middle.
    CenterY,
    /// Center Z: a block with a blue arrow back to the middle.
    CenterZ,
    /// Center All: three axis arrows into the middle.
    CenterAll,
    /// Drop Weld: two points pulled onto a selected one.
    VertexDropWeld,
    /// Make Polygon: four selected points with a new face between.
    VertexMakePolygon,
    /// Show Vertices: a cube with its corners marked.
    VertexShow,
    /// Vertex Split: a selected point split in two.
    VertexSplit,
    /// Split Edge: an edge opened at a selected point.
    VertexSplitEdge,
    /// Split: a face cut between two selected corners.
    PolygonSplit,
    /// Set Position: a selected point on a crosshair.
    VertexSetPosition,
    /// Align: points pulled onto one line.
    VertexAlign,
    /// Join: two selected points joined by a new edge.
    VertexJoin,
    /// Join Averaged: two points meeting halfway.
    VertexJoinAveraged,
    /// Collapse: four points pulled into a new one.
    VertexCollapse,
    /// Remove: a selected point struck out.
    VertexRemove,
    /// Remove Edge: a point on an edge struck out, the edge kept.
    VertexRemoveEdge,
    /// Reorder Index: points with a turning arrow.
    VertexReorderIndex,
    /// Sync Index Order: two rows of points linked one to one.
    VertexSyncIndex,
    /// Grow Quads: a selected edge with a new row of quads past it.
    EdgeGrowQuads,
    /// Fill Quads: a selected border with new quads inside.
    EdgeFillQuads,
    /// Set Position: a selected edge on a crosshair.
    EdgeSetPosition,
    /// Edge Split: a selected edge opened in two.
    EdgeSplit,
    /// Edge Spin: a selected diagonal with a turning arrow.
    EdgeSpin,
    /// Join: two selected edges meeting in one.
    EdgeJoin,
    /// Join Averaged: two edges and a selected one halfway.
    EdgeJoinAveraged,
    /// Edge Collapse: an edge pulled into a new point.
    EdgeCollapse,
    /// Edge Remove: a selected edge struck out.
    EdgeRemove,
    /// Unbevel: a cut corner with its sharp edge new.
    EdgeUnbevel,
    /// Edge Subdivide: a selected edge with new points along it.
    EdgeSubdivide,
    /// Triple Fan: a selected quad split into a fan of new triangles round a new middle point.
    PolyTripleFan,
    /// Flip: a selected face with its new normal pointing down into it.
    PolyFlip,
    /// Flip It: a selected half and its new mirror across a red line.
    PolyFlipIt,
    /// Flip It Origin: the same mirrored about a dark origin point.
    PolyFlipItOrigin,
    /// Merge: two faces become one new face, the old edge dashed.
    PolyMerge,
    /// Remove: a selected tile struck out.
    PolyRemove,
    /// Collapse: a face's corners pulled into a new point.
    PolyCollapse,
    /// Collapse Selection: a selected patch pulled into one new point.
    PolyCollapseSelection,
    /// Spin Quad: two selected tiles with a turning arrow.
    PolySpinQuad,
    /// Unify: tiles whose normals all point up.
    PolyUnify,
    /// Quadruple: a selected face cut in four by new lines.
    PolyQuadruple,
    /// Align: a tipped face laid flat on the selected one.
    PolyAlign,
    /// Merge Instance: a cyan instance wireframe joining a solid cube.
    MergeInstance,
    /// Topology Mode: a new wire grid over a clay surface.
    TopologyMode,
    /// Constrain to Background: new points pressed onto a clay ball.
    ConstrainBackground,
    /// Soft Selection: a soft bump with a selected middle.
    SoftSelection,
    /// Hair Guide: new curves growing from a plate.
    HairGuide,
    /// Live Deformers: a bump with a new bone over it.
    LiveDeformers,
    /// Lock Borders: a selected border with a padlock.
    LockBorders,
    /// Lock Corners: selected corners with a padlock.
    LockCorners,
    /// Clear Mask: masked dark tiles struck out.
    MaskClear,
    /// Bake Falloff: tiles darkening along a falloff, a new arrow onto them.
    MaskBakeFalloff,
    /// Duplicate Tools: a block and its new copy with a paint drop.
    DuplicateTools,
    /// Copy to Morph: a ball and its new squashed shape.
    CopyToMorph,
    /// Convert to Multiresolution: a cube becoming a new faceted ball.
    ConvertMultires,
    /// Background to Multiresolution: a clay ball with a new faceted one in front.
    BackgroundMultires,
    /// Heat Weight: a limb warming red round a new bone.
    HeatWeight,
    /// FBX export: a page with a red band and an arrow out.
    ExportFbx,
    /// glTF Binary export: a page with a blue band and an arrow out.
    ExportGlb,
    /// glTF export: a page with a cyan band and an arrow out.
    ExportGltf,
    /// OBJ export: a page with a dark band and an arrow out.
    ExportObj,
    /// USDZ export: a page with a yellow band and an arrow out.
    ExportUsdz,
    /// Cage Deformer: a clay ball pulled by the new wire cage round it, one corner selected and drawn out.
    CageDeformer,
    /// Center selection mode: a clay cube with its centre (origin) drawn
    /// apart from it as a selected ring round a dot.
    CenterMode,
    /// Pivot selection mode: a clay cube with a selected diamond (the
    /// pivot) and an ink line back to its centre.
    PivotMode,
}

impl Sample {
    pub const ALL: [Sample; 603] = [
        Sample::Cube,
        Sample::SelectedFace,
        Sample::Sphere,
        Sample::Cylinder,
        Sample::EdgeBevel,
        Sample::PointLight,
        Sample::Cone,
        Sample::Torus,
        Sample::Capsule,
        Sample::Ellipsoid,
        Sample::SelectedVertices,
        Sample::SelectedEdges,
        Sample::Bevel,
        Sample::Extrude,
        Sample::Spike,
        Sample::Curve,
        Sample::BezierCurve,
        Sample::BSpline,
        Sample::Pen,
        Sample::Tube,
        Sample::Arc,
        Sample::Bridge,
        Sample::Thicken,
        Sample::SmoothShift,
        Sample::EdgeExtrude,
        Sample::EdgeChamfer,
        Sample::VertexBevel,
        Sample::VertexExtrude,
        Sample::LoopSlice,
        Sample::Inset,
        Sample::Triple,
        Sample::MeshItem,
        Sample::Scene,
        Sample::Copy,
        Sample::Clone,
        Sample::Array,
        Sample::RadialArray,
        Sample::Dicer,
        Sample::Julienne,
        Sample::Taper,
        Sample::Bulge,
        Sample::Flare,
        Sample::Twist,
        Sample::Bend,
        Sample::Shear,
        Sample::Text,
        Sample::TwistBevel,
        Sample::PolyHaul,
        Sample::Shift,
        Sample::ScaleOffset,
        Sample::ScaleOffsetDetach,
        Sample::AddLoop,
        Sample::AddPoint,
        Sample::EdgeExtend,
        Sample::EdgeCrease,
        Sample::VertexTear,
        Sample::Merge,
        Sample::Unmerge,
        Sample::GroundAlign,
        Sample::Mirror,
        Sample::Boolean,
        Sample::SketchExtrude,
        Sample::CurveExtrude,
        Sample::BezierExtrude,
        Sample::BsplineExtrude,
        Sample::PenExtrude,
        Sample::CurveClone,
        Sample::BezierClone,
        Sample::BsplineClone,
        Sample::PenClone,
        Sample::ScatterClone,
        Sample::Chamfer,
        Sample::EdgeSlide,
        Sample::EdgeRelax,
        Sample::VertexMerge,
        Sample::VertexWeld,
        Sample::VertexSlide,
        Sample::Detriangulate,
        Sample::Symmetrize,
        Sample::TopologyPen,
        Sample::LinkIndependent,
        Sample::LinkCopy,
        Sample::LinkProportional,
        Sample::LinkRelative,
        Sample::FixBlackDots,
        Sample::EdgeZip,
        Sample::DiagonalRedirect,
        Sample::Contour,
        Sample::MeshPaint,
        Sample::MeshPaintInstance,
        Sample::ReplicaClone,
        Sample::CurveReplica,
        Sample::BezierReplica,
        Sample::BsplineReplica,
        Sample::PenReplicate,
        Sample::ReplicaScatter,
        Sample::ReplicaArray,
        Sample::ReplicaRadialArray,
        Sample::ReplicaMirror,
        Sample::MeshPaintReplica,
        Sample::InstanceClone,
        Sample::CurveInstance,
        Sample::BezierInstance,
        Sample::BsplineInstance,
        Sample::PenInstance,
        Sample::InstanceScatter,
        Sample::InstanceArray,
        Sample::InstanceRadialArray,
        Sample::InstanceMirror,
        Sample::VertexNormalTools,
        Sample::RecalculateNormals,
        Sample::HardenNormals,
        Sample::SoftenNormals,
        Sample::SelectHardEdges,
        Sample::TransferNormals,
        Sample::SpinVertexIndices,
        Sample::Guides,
        Sample::TimelineClock,
        Sample::FirstFrame,
        Sample::LastFrame,
        Sample::PreviousFrame,
        Sample::NextFrame,
        Sample::Play,
        Sample::Stop,
        Sample::PreviousKey,
        Sample::NextKey,
        Sample::FirstKey,
        Sample::LastKey,
        Sample::KeyChannels,
        Sample::KeyItems,
        Sample::InsertFrame,
        Sample::RemoveFrame,
        Sample::ApplyKeys,
        Sample::DiscardKeys,
        Sample::AutoKey,
        Sample::GraphEditor,
        Sample::KeyKeepingShape,
        Sample::BreakTangents,
        Sample::UnifyTangents,
        Sample::PreBehaviour,
        Sample::PostBehaviour,
        Sample::CycleCurve,
        Sample::ShadowCopy,
        Sample::ShadowSwap,
        Sample::Normalised,
        Sample::Stacked,
        Sample::IsolateCurve,
        Sample::Velocity,
        Sample::LinkRelated,
        Sample::BoxScale,
        Sample::Retime,
        Sample::CurveSpeed,
        Sample::InSlope,
        Sample::OutSlope,
        Sample::CurvePresets,
        Sample::AnimationEditors,
        Sample::Constrain,
        Sample::Hierarchy,
        Sample::ChannelLinks,
        Sample::Schematic,
        Sample::BakeKeys,
        Sample::SetupPose,
        Sample::SkeletonTool,
        Sample::SkinMesh,
        Sample::IkTwoBone,
        Sample::IkChain,
        Sample::IkUpVector,
        Sample::IkGoal,
        Sample::PoseTool,
        Sample::IkFullBody,
        Sample::IkFkSwitch,
        Sample::Unparent,
        Sample::AddParent,
        Sample::Compensation,
        Sample::AddJointsToBind,
        Sample::SmoothWeights,
        Sample::NormalizeWeights,
        Sample::MirrorWeights,
        Sample::IsolateWeights,
        Sample::SplitWeights,
        Sample::BakeWeights,
        Sample::AddPositionTask,
        Sample::AddOrientationTask,
        Sample::IkFkSetKeys,
        Sample::SelectSwitchChannels,
        Sample::SelectIkSolvers,
        Sample::MatchGoal,
        Sample::UpdateRestPose,
        Sample::DisableIk,
        Sample::RemoveIk,
        Sample::ActionWorld,
        Sample::ActionLocal,
        Sample::Camera,
        Sample::SpotLight,
        Sample::AreaLight,
        Sample::DirectionalLight,
        Sample::CylinderLight,
        Sample::DomeLight,
        Sample::PhotometricLight,
        Sample::PortalLight,
        Sample::Backdrop,
        Sample::DuplicateItem,
        Sample::DuplicateHierarchy,
        Sample::KeyPosition,
        Sample::KeyRotation,
        Sample::KeyScale,
        Sample::KeyTransforms,
        Sample::AutoKeyOff,
        Sample::AutoKeyAnimated,
        Sample::AutoKeyAll,
        Sample::Playblast,
        Sample::RenderRange,
        Sample::TimeRanges,
        Sample::SnapOptions,
        Sample::SnapsPrecision,
        Sample::RigInsert,
        Sample::RigExtract,
        Sample::GroupLocator,
        Sample::ConstrainRotation,
        Sample::ConstrainScale,
        Sample::ConstrainTransform,
        Sample::ConstrainDirection,
        Sample::ConstrainDistance,
        Sample::ConstrainPath,
        Sample::ConstrainPathPosition,
        Sample::ConstrainPathNormal,
        Sample::ConstrainPositionMulti,
        Sample::ConstrainRotationMulti,
        Sample::ConstrainDirectionMulti,
        Sample::RemoveDynamicParent,
        Sample::Unbind,
        Sample::BipedRig,
        Sample::GuideFit,
        Sample::GuideSymmetry,
        Sample::GuideMirrorLr,
        Sample::GuideMirrorRl,
        Sample::GuideReset,
        Sample::ContextGuide,
        Sample::ContextAssemble,
        Sample::ContextMeshes,
        Sample::ContextForm,
        Sample::ContextAnimate,
        Sample::BuildSkeleton,
        Sample::MoreJoints,
        Sample::FewerJoints,
        Sample::AddLevel,
        Sample::LevelUp,
        Sample::LevelDown,
        Sample::DeleteHigher,
        Sample::ApplyMultires,
        Sample::SculptPush,
        Sample::SculptMove,
        Sample::SculptInflate,
        Sample::SculptFold,
        Sample::SculptCarve,
        Sample::SculptScar,
        Sample::SculptClay,
        Sample::SculptSmooth,
        Sample::SculptAttenuate,
        Sample::SculptSmudge,
        Sample::SculptFlatten,
        Sample::SculptEmboss,
        Sample::SculptSpin,
        Sample::SculptCenterPinch,
        Sample::SculptTangentPinch,
        Sample::VmapPaint,
        Sample::VmapSmooth,
        Sample::VmapScaleDown,
        Sample::VmapErase,
        Sample::VmapSetValue,
        Sample::TipSmooth,
        Sample::TipHard,
        Sample::TipSphere,
        Sample::TipProcedural,
        Sample::TipStamp,
        Sample::TipText,
        Sample::TipTexture,
        Sample::MirrorOperation,
        Sample::VmapTransfer,
        Sample::SelectSoftEdges,
        Sample::ConvertHardEdges,
        Sample::ToggleVertexNormals,
        Sample::MorphToNormals,
        Sample::SplitNormals,
        Sample::BakeCurvature,
        Sample::BakeThickness,
        Sample::PadTexture,
        Sample::AddFurTexture,
        Sample::GeometryToBrush,
        Sample::RelaxMesh,
        Sample::VectorDisplacement,
        Sample::Remesh,
        Sample::EnvironmentItem,
        Sample::SketchTool,
        Sample::QuickAlignTool,
        Sample::RulerTool,
        Sample::ProtractorTool,
        Sample::DimensionsTool,
        Sample::SnappingToggle,
        Sample::PaintTarget,
        Sample::PaintAirbrush,
        Sample::PaintPaintbrush,
        Sample::PaintEraser,
        Sample::PaintClone,
        Sample::PaintLine,
        Sample::PaintFill,
        Sample::PaintLinearGradient,
        Sample::PaintRadialGradient,
        Sample::PaintSmudge,
        Sample::PaintBlur,
        Sample::PaintSharpen,
        Sample::PaintLasso,
        Sample::PaintSavePreset,
        Sample::PaintNozzle,
        Sample::InkImage,
        Sample::InkParametric,
        Sample::InkRandom,
        Sample::InkProjection,
        Sample::AddColorTexture,
        Sample::AddDisplacementTexture,
        Sample::AddMaskTexture,
        Sample::ImageInvert,
        Sample::ImageClear,
        Sample::ImageExpandSeams,
        Sample::ImageSetResolution,
        Sample::ImageFlatten,
        Sample::DuplicateTransform,
        Sample::TackTool,
        Sample::SolidDrill,
        Sample::AxisDrill,
        Sample::CurveBoolean,
        Sample::AutoRetopology,
        Sample::RetopoSketch,
        Sample::RetopoEdgeLock,
        Sample::RetopoEdgeFlow,
        Sample::CurveFreeze,
        Sample::CurveMakeOpen,
        Sample::CurveMakeClosed,
        Sample::CurveMakeFill,
        Sample::EdgesToCurves,
        Sample::CurveOffsetOpen,
        Sample::CurveOffsetTrio,
        Sample::CurveOffsetClosed,
        Sample::CurveConvert,
        Sample::BezierTangent,
        Sample::CurveColor,
        Sample::CurveWinding,
        Sample::EditCut,
        Sample::EditPaste,
        Sample::PasteTool,
        Sample::DrawPatch,
        Sample::SolidSketchTool,
        Sample::DeformPush,
        Sample::DeformSmooth,
        Sample::ElementMove,
        Sample::ElementPush,
        Sample::DeformFlex,
        Sample::DeformJitter,
        Sample::LinearAlign,
        Sample::RadialAlign,
        Sample::DeformQuantize,
        Sample::DeformSculpt,
        Sample::SoftDrag,
        Sample::SoftMove,
        Sample::SoftSelectionMove,
        Sample::SoftSelectionRotate,
        Sample::SoftSelectionScale,
        Sample::SoftSelectionTransform,
        Sample::DeformSwirl,
        Sample::DeformVortex,
        Sample::RadialSweepTool,
        Sample::EdgeSliceTool,
        Sample::PolygonSliceTool,
        Sample::CurveSliceTool,
        Sample::PenSliceTool,
        Sample::AxisSliceTool,
        Sample::PrimitiveSliceTool,
        Sample::FreezeSubdivision,
        Sample::SdsSubdivide,
        Sample::SubdivideSmooth,
        Sample::SubdivideFaceted,
        Sample::SubdivideOptions,
        Sample::Unsubdivide,
        Sample::FlattenNgons,
        Sample::PolyReduct,
        Sample::VertexCreate,
        Sample::TransformGizmo,
        Sample::UvProject,
        Sample::UvProjectView,
        Sample::UvUnwrap,
        Sample::UvRelax,
        Sample::UvPelt,
        Sample::UvIslandAlign,
        Sample::UvQuickAlign,
        Sample::UvOrient,
        Sample::UvToOrigin,
        Sample::UvTexelDensity,
        Sample::UvSplit,
        Sample::UvSew,
        Sample::UvMoveSew,
        Sample::UvSelectBorder,
        Sample::UvRectangle,
        Sample::UvPeeler,
        Sample::UvExport,
        Sample::UvAtlas,
        Sample::UvPack,
        Sample::UvFit,
        Sample::UvFlipU,
        Sample::UvFlipV,
        Sample::UvMirrorU,
        Sample::UvMirrorV,
        Sample::UvAlignUp,
        Sample::UvAlignDown,
        Sample::UvAlignLeft,
        Sample::UvAlignRight,
        Sample::UvSeamDialog,
        Sample::UvSeamAdd,
        Sample::UvSeamClear,
        Sample::UvSeamSelect,
        Sample::UvSeamMarker,
        Sample::UvDeleteMap,
        Sample::UvUnwrapTool,
        Sample::UvUnwrapRelax,
        Sample::UvQuickU,
        Sample::UvQuickV,
        Sample::UvIslandUCenter,
        Sample::UvIslandUMax,
        Sample::UvIslandVMin,
        Sample::UvIslandVCenter,
        Sample::UvIslandVMax,
        Sample::UvSymOff,
        Sample::UvSymU,
        Sample::UvSymV,
        Sample::UvSymCenter,
        Sample::UvSymmetrize,
        Sample::UvBrush,
        Sample::UvErrors,
        Sample::UvUnmapped,
        Sample::UvCopy,
        Sample::UvCut,
        Sample::UvPaste,
        Sample::UvDelete,
        Sample::UvSetValue,
        Sample::UvRotate,
        Sample::UvSelectTile,
        Sample::UvTileLeft,
        Sample::UvTileRight,
        Sample::UvTileUp,
        Sample::UvTileDown,
        Sample::MoveTool,
        Sample::RotateTool,
        Sample::ScaleTool,
        Sample::TransformTool,
        Sample::ActionCenterIcon,
        Sample::FalloffIcon,
        Sample::SymmetryIcon,
        Sample::WorkplaneIcon,
        Sample::ScriptActionIcon,
        Sample::DragSnapIcon,
        Sample::DragSnapRigid,
        Sample::PlanarRotateSnap,
        Sample::PlanarRotateSnapAxis,
        Sample::ScaleAbsolute,
        Sample::SizeAbsolute,
        Sample::AbsoluteScaling,
        Sample::AdvancedHandles,
        Sample::BugIcon,
        Sample::ChannelsAnimatedOnly,
        Sample::ChannelsGroupMembers,
        Sample::ChannelsItem,
        Sample::ChannelsLoadSelected,
        Sample::ChannelsLock,
        Sample::ChannelsOptions,
        Sample::ChannelsSearch,
        Sample::ChannelsSearchOn,
        Sample::ChannelsTransform,
        Sample::HaulDragAny,
        Sample::HaulDragSideways,
        Sample::HaulDragUpDown,
        Sample::HaulMouse,
        Sample::HaulMouseLeft,
        Sample::HaulMouseMiddle,
        Sample::HaulMouseRight,
        Sample::RenderIcon,
        Sample::TagMaterial,
        Sample::TagPart,
        Sample::TagSmoothingGroup,
        Sample::TagSelectionSet,
        Sample::TreeOutputItem,
        Sample::TreeShaderItem,
        Sample::TreeMaterialItem,
        Sample::TreeGroupItem,
        Sample::TreeTextureItem,
        Sample::TreeFolderItem,
        Sample::TreeReferenceItem,
        Sample::TreeNodeMaterialItem,
        Sample::TreeEnvironmentItem,
        Sample::TreeUvMapItem,
        Sample::TreeEffectItem,
        Sample::PsdLayers,
        Sample::LayoutPaint,
        Sample::AddBodyMuscles,
        Sample::MirrorMuscle,
        Sample::Muscle,
        Sample::AttachMuscles,
        Sample::AddInfluence,
        Sample::SelectAll,
        Sample::SelectInvert,
        Sample::SelectConnected,
        Sample::SelectInvertConnected,
        Sample::SelectGrow,
        Sample::SelectShrink,
        Sample::SelectLoop,
        Sample::SelectRing,
        Sample::SelectNextLoop,
        Sample::SelectPreviousLoop,
        Sample::SelectCloseLoop,
        Sample::SelectMore,
        Sample::SelectLess,
        Sample::SelectBoundary,
        Sample::SelectSymmetrical,
        Sample::SelectBetween,
        Sample::SelectShortestPath,
        Sample::SelectConditionalLoop,
        Sample::SelectConditionalLoopTool,
        Sample::ConvertToVertices,
        Sample::ConvertToEdges,
        Sample::ConvertToPolygons,
        Sample::SelectCoplanarTool,
        Sample::SelectCoplanarEdges,
        Sample::SelectColinear,
        Sample::SelectDiagonal,
        Sample::SelectSharp,
        Sample::SelectionSetAssign,
        Sample::SelectionSetGroup,
        Sample::SelectionSetUse,
        Sample::SelectionSetDelete,
        Sample::SelectLazy,
        Sample::CenterX,
        Sample::CenterY,
        Sample::CenterZ,
        Sample::CenterAll,
        Sample::VertexDropWeld,
        Sample::VertexMakePolygon,
        Sample::VertexShow,
        Sample::VertexSplit,
        Sample::VertexSplitEdge,
        Sample::PolygonSplit,
        Sample::VertexSetPosition,
        Sample::VertexAlign,
        Sample::VertexJoin,
        Sample::VertexJoinAveraged,
        Sample::VertexCollapse,
        Sample::VertexRemove,
        Sample::VertexRemoveEdge,
        Sample::VertexReorderIndex,
        Sample::VertexSyncIndex,
        Sample::EdgeGrowQuads,
        Sample::EdgeFillQuads,
        Sample::EdgeSetPosition,
        Sample::EdgeSplit,
        Sample::EdgeSpin,
        Sample::EdgeJoin,
        Sample::EdgeJoinAveraged,
        Sample::EdgeCollapse,
        Sample::EdgeRemove,
        Sample::EdgeUnbevel,
        Sample::EdgeSubdivide,
        Sample::PolyTripleFan,
        Sample::PolyFlip,
        Sample::PolyFlipIt,
        Sample::PolyFlipItOrigin,
        Sample::PolyMerge,
        Sample::PolyRemove,
        Sample::PolyCollapse,
        Sample::PolyCollapseSelection,
        Sample::PolySpinQuad,
        Sample::PolyUnify,
        Sample::PolyQuadruple,
        Sample::PolyAlign,
        Sample::MergeInstance,
        Sample::TopologyMode,
        Sample::ConstrainBackground,
        Sample::SoftSelection,
        Sample::HairGuide,
        Sample::LiveDeformers,
        Sample::LockBorders,
        Sample::LockCorners,
        Sample::MaskClear,
        Sample::MaskBakeFalloff,
        Sample::DuplicateTools,
        Sample::CopyToMorph,
        Sample::ConvertMultires,
        Sample::BackgroundMultires,
        Sample::HeatWeight,
        Sample::ExportFbx,
        Sample::ExportGlb,
        Sample::ExportGltf,
        Sample::ExportObj,
        Sample::ExportUsdz,
        Sample::CageDeformer,
        Sample::CenterMode,
        Sample::PivotMode,
    ];

    /// File stem and icon slug.
    pub fn slug(self) -> &'static str {
        match self {
            Sample::Cube => "prim-cube",
            Sample::SelectedFace => "select-polygon",
            Sample::Sphere => "prim-sphere",
            Sample::Cylinder => "prim-cylinder",
            Sample::EdgeBevel => "edge-bevel",
            Sample::PointLight => "light-point",
            Sample::Cone => "prim-cone",
            Sample::Torus => "prim-torus",
            Sample::Capsule => "prim-capsule",
            Sample::Ellipsoid => "prim-ellipsoid",
            Sample::SelectedVertices => "select-vertex",
            Sample::SelectedEdges => "select-edge",
            Sample::Bevel => "poly-bevel",
            Sample::Extrude => "poly-extrude",
            Sample::Spike => "poly-spike",
            Sample::Curve => "curve",
            Sample::BezierCurve => "curve-bezier",
            Sample::BSpline => "curve-bspline",
            Sample::Pen => "pen",
            Sample::Tube => "prim-tube",
            Sample::Arc => "prim-arc",
            Sample::Bridge => "poly-bridge",
            Sample::Thicken => "poly-thicken",
            Sample::SmoothShift => "poly-smooth-shift",
            Sample::EdgeExtrude => "edge-extrude",
            Sample::EdgeChamfer => "edge-chamfer",
            Sample::VertexBevel => "vertex-bevel",
            Sample::VertexExtrude => "vertex-extrude",
            Sample::LoopSlice => "loop-slice",
            Sample::Inset => "poly-inset",
            Sample::Triple => "poly-triple",
            Sample::MeshItem => "item-mesh",
            Sample::Scene => "scene",
            Sample::Copy => "copy",
            Sample::Clone => "dup-clone",
            Sample::Array => "dup-array",
            Sample::RadialArray => "dup-radial-array",
            Sample::Dicer => "slice-dicer",
            Sample::Julienne => "slice-julienne",
            Sample::Taper => "deform-taper",
            Sample::Bulge => "deform-bulge",
            Sample::Flare => "deform-flare",
            Sample::Twist => "deform-twist",
            Sample::Bend => "deform-bend",
            Sample::Shear => "deform-shear",
            Sample::Text => "text",
            Sample::TwistBevel => "poly-twist-bevel",
            Sample::PolyHaul => "poly-haul",
            Sample::Shift => "poly-shift",
            Sample::ScaleOffset => "poly-scale-offset",
            Sample::ScaleOffsetDetach => "poly-scale-offset-detach",
            Sample::AddLoop => "edge-add-loop",
            Sample::AddPoint => "edge-add-point",
            Sample::EdgeExtend => "edge-extend",
            Sample::EdgeCrease => "edge-crease",
            Sample::VertexTear => "vertex-tear",
            Sample::Merge => "item-merge",
            Sample::Unmerge => "item-unmerge",
            Sample::GroundAlign => "ground-align",
            Sample::Mirror => "dup-mirror",
            Sample::Boolean => "poly-boolean",
            Sample::SketchExtrude => "curve-sketch-extrude",
            Sample::CurveExtrude => "curve-extrude",
            Sample::BezierExtrude => "curve-bezier-extrude",
            Sample::BsplineExtrude => "curve-bspline-extrude",
            Sample::PenExtrude => "curve-pen-extrude",
            Sample::CurveClone => "curve-clone",
            Sample::BezierClone => "curve-bezier-clone",
            Sample::BsplineClone => "curve-bspline-clone",
            Sample::PenClone => "curve-pen-clone",
            Sample::ScatterClone => "curve-scatter-clone",
            Sample::Chamfer => "poly-chamfer",
            Sample::EdgeSlide => "edge-slide",
            Sample::EdgeRelax => "edge-relax",
            Sample::VertexMerge => "vertex-merge",
            Sample::VertexWeld => "vertex-weld",
            Sample::TopologyPen => "topology-pen",
            Sample::VertexSlide => "vertex-slide",
            Sample::Detriangulate => "poly-detriangulate",
            Sample::Symmetrize => "symmetrize",
            Sample::LinkIndependent => "link-independent",
            Sample::LinkCopy => "link-copy",
            Sample::LinkProportional => "link-proportional",
            Sample::LinkRelative => "link-relative",
            Sample::FixBlackDots => "fix-black-dots",
            Sample::EdgeZip => "edge-zip",
            Sample::DiagonalRedirect => "diagonal-redirect",
            Sample::Contour => "contour",
            Sample::MeshPaint => "mesh-paint",
            Sample::MeshPaintInstance => "mesh-paint-instance",
            Sample::ReplicaClone => "replica-clone",
            Sample::CurveReplica => "curve-replica",
            Sample::BezierReplica => "bezier-replica",
            Sample::BsplineReplica => "bspline-replica",
            Sample::PenReplicate => "pen-replicate",
            Sample::ReplicaScatter => "replica-scatter",
            Sample::ReplicaArray => "replica-array",
            Sample::ReplicaRadialArray => "replica-radial-array",
            Sample::ReplicaMirror => "replica-mirror",
            Sample::MeshPaintReplica => "mesh-paint-replica",
            Sample::InstanceClone => "instance-clone",
            Sample::CurveInstance => "curve-instance",
            Sample::BezierInstance => "bezier-instance",
            Sample::BsplineInstance => "bspline-instance",
            Sample::PenInstance => "pen-instance",
            Sample::InstanceScatter => "instance-scatter",
            Sample::InstanceArray => "instance-array",
            Sample::InstanceRadialArray => "instance-radial-array",
            Sample::InstanceMirror => "instance-mirror",
            Sample::VertexNormalTools => "vertex-normal-tools",
            Sample::RecalculateNormals => "recalculate-normals",
            Sample::HardenNormals => "harden-normals",
            Sample::SoftenNormals => "soften-normals",
            Sample::SelectHardEdges => "select-hard-edges",
            Sample::TransferNormals => "transfer-normals",
            Sample::SpinVertexIndices => "spin-vertex-indices",
            Sample::Guides => "guides",
            Sample::TimelineClock => "timeline-clock",
            Sample::FirstFrame => "first-frame",
            Sample::LastFrame => "last-frame",
            Sample::PreviousFrame => "previous-frame",
            Sample::NextFrame => "next-frame",
            Sample::Play => "play",
            Sample::Stop => "stop",
            Sample::PreviousKey => "previous-key",
            Sample::NextKey => "next-key",
            Sample::FirstKey => "first-key",
            Sample::LastKey => "last-key",
            Sample::KeyChannels => "key-channels",
            Sample::KeyItems => "key-items",
            Sample::InsertFrame => "insert-frame",
            Sample::RemoveFrame => "remove-frame",
            Sample::ApplyKeys => "apply-keys",
            Sample::DiscardKeys => "discard-keys",
            Sample::AutoKey => "auto-key",
            Sample::GraphEditor => "graph-editor",
            Sample::KeyKeepingShape => "key-keeping-shape",
            Sample::BreakTangents => "break-tangents",
            Sample::UnifyTangents => "unify-tangents",
            Sample::PreBehaviour => "pre-behaviour",
            Sample::PostBehaviour => "post-behaviour",
            Sample::CycleCurve => "cycle-curve",
            Sample::ShadowCopy => "shadow-copy",
            Sample::ShadowSwap => "shadow-swap",
            Sample::Normalised => "normalised",
            Sample::Stacked => "stacked",
            Sample::IsolateCurve => "isolate-curve",
            Sample::Velocity => "velocity",
            Sample::LinkRelated => "link-related",
            Sample::BoxScale => "box-scale",
            Sample::Retime => "retime",
            Sample::CurveSpeed => "curve-speed",
            Sample::InSlope => "in-slope",
            Sample::OutSlope => "out-slope",
            Sample::CurvePresets => "curve-presets",
            Sample::AnimationEditors => "animation-editors",
            Sample::Constrain => "constrain",
            Sample::Hierarchy => "hierarchy",
            Sample::ChannelLinks => "channel-links",
            Sample::Schematic => "schematic",
            Sample::BakeKeys => "bake-keys",
            Sample::SetupPose => "setup-pose",
            Sample::SkeletonTool => "skeleton-tool",
            Sample::SkinMesh => "skin-mesh",
            Sample::IkTwoBone => "ik-two-bone",
            Sample::IkChain => "ik-chain",
            Sample::IkUpVector => "ik-up-vector",
            Sample::IkGoal => "ik-goal",
            Sample::PoseTool => "pose-tool",
            Sample::IkFullBody => "ik-full-body",
            Sample::IkFkSwitch => "ik-fk-switch",
            Sample::Unparent => "unparent",
            Sample::AddParent => "add-parent",
            Sample::Compensation => "compensation",
            Sample::AddJointsToBind => "add-joints-to-bind",
            Sample::SmoothWeights => "smooth-weights",
            Sample::NormalizeWeights => "normalize-weights",
            Sample::MirrorWeights => "mirror-weights",
            Sample::IsolateWeights => "isolate-weights",
            Sample::SplitWeights => "split-weights",
            Sample::BakeWeights => "bake-weights",
            Sample::AddPositionTask => "add-position-task",
            Sample::AddOrientationTask => "add-orientation-task",
            Sample::IkFkSetKeys => "ik-fk-set-keys",
            Sample::SelectSwitchChannels => "select-switch-channels",
            Sample::SelectIkSolvers => "select-ik-solvers",
            Sample::MatchGoal => "match-goal",
            Sample::UpdateRestPose => "update-rest-pose",
            Sample::DisableIk => "disable-ik",
            Sample::RemoveIk => "remove-ik",
            Sample::ActionWorld => "action-world",
            Sample::ActionLocal => "action-local",
            Sample::Camera => "camera",
            Sample::SpotLight => "light-spot",
            Sample::AreaLight => "light-area",
            Sample::DirectionalLight => "light-directional",
            Sample::CylinderLight => "light-cylinder",
            Sample::DomeLight => "light-dome",
            Sample::PhotometricLight => "light-photometric",
            Sample::PortalLight => "light-portal",
            Sample::Backdrop => "backdrop",
            Sample::DuplicateItem => "duplicate-item",
            Sample::DuplicateHierarchy => "duplicate-hierarchy",
            Sample::KeyPosition => "key-position",
            Sample::KeyRotation => "key-rotation",
            Sample::KeyScale => "key-scale",
            Sample::KeyTransforms => "key-transforms",
            Sample::AutoKeyOff => "auto-key-off",
            Sample::AutoKeyAnimated => "auto-key-animated",
            Sample::AutoKeyAll => "auto-key-all",
            Sample::Playblast => "playblast",
            Sample::RenderRange => "render-range",
            Sample::TimeRanges => "time-ranges",
            Sample::SnapOptions => "snap-options",
            Sample::SnapsPrecision => "snaps-precision",
            Sample::RigInsert => "rig-insert",
            Sample::RigExtract => "rig-extract",
            Sample::GroupLocator => "parent-group-locator",
            Sample::ConstrainRotation => "constrain-rotation",
            Sample::ConstrainScale => "constrain-scale",
            Sample::ConstrainTransform => "constrain-transform",
            Sample::ConstrainDirection => "constrain-direction",
            Sample::ConstrainDistance => "constrain-distance",
            Sample::ConstrainPath => "constrain-path",
            Sample::ConstrainPathPosition => "constrain-path-position",
            Sample::ConstrainPathNormal => "constrain-path-normal",
            Sample::ConstrainPositionMulti => "constrain-position-multi",
            Sample::ConstrainRotationMulti => "constrain-rotation-multi",
            Sample::ConstrainDirectionMulti => "constrain-direction-multi",
            Sample::RemoveDynamicParent => "remove-dynamic-parent",
            Sample::Unbind => "unbind",
            Sample::BipedRig => "biped-rig",
            Sample::GuideFit => "guide-fit",
            Sample::GuideSymmetry => "guide-symmetry",
            Sample::GuideMirrorLr => "guide-mirror-lr",
            Sample::GuideMirrorRl => "guide-mirror-rl",
            Sample::GuideReset => "guide-reset",
            Sample::ContextGuide => "context-guide",
            Sample::ContextAssemble => "context-assemble",
            Sample::ContextMeshes => "context-meshes",
            Sample::ContextForm => "context-form",
            Sample::ContextAnimate => "context-animate",
            Sample::BuildSkeleton => "build-skeleton",
            Sample::MoreJoints => "more-joints",
            Sample::FewerJoints => "fewer-joints",
            Sample::AddLevel => "multires-add-level",
            Sample::LevelUp => "multires-level-up",
            Sample::LevelDown => "multires-level-down",
            Sample::DeleteHigher => "multires-delete-higher",
            Sample::ApplyMultires => "multires-apply",
            Sample::SculptPush => "sculpt-push",
            Sample::SculptMove => "sculpt-move",
            Sample::SculptInflate => "sculpt-inflate",
            Sample::SculptFold => "sculpt-fold",
            Sample::SculptCarve => "sculpt-carve",
            Sample::SculptScar => "sculpt-scar",
            Sample::SculptClay => "sculpt-clay",
            Sample::SculptSmooth => "sculpt-smooth",
            Sample::SculptAttenuate => "sculpt-attenuate",
            Sample::SculptSmudge => "sculpt-smudge",
            Sample::SculptFlatten => "sculpt-flatten",
            Sample::SculptEmboss => "sculpt-emboss",
            Sample::SculptSpin => "sculpt-spin",
            Sample::SculptCenterPinch => "sculpt-center-pinch",
            Sample::SculptTangentPinch => "sculpt-tangent-pinch",
            Sample::VmapPaint => "vmap-paint",
            Sample::VmapSmooth => "vmap-smooth",
            Sample::VmapScaleDown => "vmap-scale-down",
            Sample::VmapErase => "vmap-erase",
            Sample::VmapSetValue => "vmap-set-value",
            Sample::TipSmooth => "tip-smooth",
            Sample::TipHard => "tip-hard",
            Sample::TipSphere => "tip-sphere",
            Sample::TipProcedural => "tip-procedural",
            Sample::TipStamp => "tip-stamp",
            Sample::TipText => "tip-text",
            Sample::TipTexture => "tip-texture",
            Sample::MirrorOperation => "mirror-operation",
            Sample::VmapTransfer => "vmap-transfer",
            Sample::SelectSoftEdges => "select-soft-edges",
            Sample::ConvertHardEdges => "convert-hard-edges",
            Sample::ToggleVertexNormals => "toggle-vertex-normals",
            Sample::MorphToNormals => "morph-to-normals",
            Sample::SplitNormals => "split-normals",
            Sample::BakeCurvature => "bake-curvature",
            Sample::BakeThickness => "bake-thickness",
            Sample::PadTexture => "pad-texture",
            Sample::AddFurTexture => "add-fur-texture",
            Sample::GeometryToBrush => "geometry-to-brush",
            Sample::RelaxMesh => "relax-mesh",
            Sample::VectorDisplacement => "vector-displacement",
            Sample::Remesh => "remesh",
            Sample::EnvironmentItem => "environment",
            Sample::SketchTool => "sketch",
            Sample::QuickAlignTool => "quick-align",
            Sample::RulerTool => "ruler",
            Sample::ProtractorTool => "protractor",
            Sample::DimensionsTool => "dimensions",
            Sample::SnappingToggle => "snapping",
            Sample::PaintTarget => "paint-target",
            Sample::PaintAirbrush => "paint-airbrush",
            Sample::PaintPaintbrush => "paint-paintbrush",
            Sample::PaintEraser => "paint-eraser",
            Sample::PaintClone => "paint-clone",
            Sample::PaintLine => "paint-line",
            Sample::PaintFill => "paint-fill",
            Sample::PaintLinearGradient => "paint-linear-gradient",
            Sample::PaintRadialGradient => "paint-radial-gradient",
            Sample::PaintSmudge => "paint-smudge",
            Sample::PaintBlur => "paint-blur",
            Sample::PaintSharpen => "paint-sharpen",
            Sample::PaintLasso => "paint-lasso",
            Sample::PaintSavePreset => "paint-save-preset",
            Sample::PaintNozzle => "paint-nozzle",
            Sample::InkImage => "ink-image",
            Sample::InkParametric => "ink-parametric",
            Sample::InkRandom => "ink-random",
            Sample::InkProjection => "ink-projection",
            Sample::AddColorTexture => "add-color-texture",
            Sample::AddDisplacementTexture => "add-displacement-texture",
            Sample::AddMaskTexture => "add-mask-texture",
            Sample::ImageInvert => "image-invert",
            Sample::ImageClear => "image-clear",
            Sample::ImageExpandSeams => "image-expand-seams",
            Sample::ImageSetResolution => "image-set-resolution",
            Sample::ImageFlatten => "image-flatten",
            Sample::DuplicateTransform => "duplicate-transform",
            Sample::TackTool => "tack-tool",
            Sample::SolidDrill => "solid-drill",
            Sample::AxisDrill => "axis-drill",
            Sample::CurveBoolean => "curve-boolean",
            Sample::AutoRetopology => "auto-retopology",
            Sample::RetopoSketch => "retopo-sketch",
            Sample::RetopoEdgeLock => "retopo-edge-lock",
            Sample::RetopoEdgeFlow => "retopo-edge-flow",
            Sample::CurveFreeze => "curve-freeze",
            Sample::CurveMakeOpen => "curve-make-open",
            Sample::CurveMakeClosed => "curve-make-closed",
            Sample::CurveMakeFill => "curve-make-fill",
            Sample::EdgesToCurves => "edges-to-curves",
            Sample::CurveOffsetOpen => "curve-offset-open",
            Sample::CurveOffsetTrio => "curve-offset-trio",
            Sample::CurveOffsetClosed => "curve-offset-closed",
            Sample::CurveConvert => "curve-convert",
            Sample::BezierTangent => "bezier-tangent",
            Sample::CurveColor => "curve-color",
            Sample::CurveWinding => "curve-winding",
            Sample::EditCut => "cut",
            Sample::EditPaste => "paste",
            Sample::PasteTool => "paste-tool",
            Sample::DrawPatch => "draw-patch",
            Sample::SolidSketchTool => "solid-sketch",
            Sample::DeformPush => "push",
            Sample::DeformSmooth => "smooth",
            Sample::ElementMove => "element-move",
            Sample::ElementPush => "element-push",
            Sample::DeformFlex => "flex",
            Sample::DeformJitter => "jitter",
            Sample::LinearAlign => "linear-align",
            Sample::RadialAlign => "radial-align",
            Sample::DeformQuantize => "quantize",
            Sample::DeformSculpt => "sculpt",
            Sample::SoftDrag => "soft-drag",
            Sample::SoftMove => "soft-move",
            Sample::SoftSelectionMove => "soft-selection-move",
            Sample::SoftSelectionRotate => "soft-selection-rotate",
            Sample::SoftSelectionScale => "soft-selection-scale",
            Sample::SoftSelectionTransform => "soft-selection-transform",
            Sample::DeformSwirl => "swirl",
            Sample::DeformVortex => "vortex",
            Sample::RadialSweepTool => "radial-sweep",
            Sample::EdgeSliceTool => "edge-slice",
            Sample::PolygonSliceTool => "polygon-slice",
            Sample::CurveSliceTool => "curve-slice",
            Sample::PenSliceTool => "pen-slice",
            Sample::AxisSliceTool => "axis-slice",
            Sample::PrimitiveSliceTool => "primitive-slice",
            Sample::FreezeSubdivision => "freeze",
            Sample::SdsSubdivide => "sds-subdivide",
            Sample::SubdivideSmooth => "subdivide-smooth",
            Sample::SubdivideFaceted => "subdivide-faceted",
            Sample::SubdivideOptions => "subdivide-options",
            Sample::Unsubdivide => "unsubdivide",
            Sample::FlattenNgons => "flatten-ngons",
            Sample::PolyReduct => "poly-reduct",
            Sample::VertexCreate => "vertex-create",
            Sample::TransformGizmo => "uv-box-transform",
            Sample::MoveTool => "move-tool",
            Sample::RotateTool => "rotate-tool",
            Sample::ScaleTool => "scale-tool",
            Sample::TransformTool => "transform-tool",
            Sample::ActionCenterIcon => "action-center",
            Sample::FalloffIcon => "falloff",
            Sample::SymmetryIcon => "symmetry",
            Sample::WorkplaneIcon => "workplane",
            Sample::ScriptActionIcon => "script-action",
            Sample::DragSnapIcon => "drag-snap",
            Sample::DragSnapRigid => "drag-snap-rigid",
            Sample::PlanarRotateSnap => "planar-rotate-snap",
            Sample::PlanarRotateSnapAxis => "planar-rotate-snap-axis",
            Sample::ScaleAbsolute => "scale-absolute",
            Sample::SizeAbsolute => "size-absolute",
            Sample::AbsoluteScaling => "absolute-scaling",
            Sample::AdvancedHandles => "advanced-handles",
            Sample::BugIcon => "bug",
            Sample::RenderIcon => "render",
            Sample::TagMaterial => "tag-material",
            Sample::TagPart => "tag-part",
            Sample::TagSmoothingGroup => "tag-smoothing-group",
            Sample::TagSelectionSet => "tag-selection-set",
            Sample::TreeOutputItem => "tree-output",
            Sample::TreeShaderItem => "tree-shader",
            Sample::TreeMaterialItem => "tree-material",
            Sample::TreeGroupItem => "tree-group",
            Sample::TreeTextureItem => "tree-texture",
            Sample::TreeFolderItem => "tree-folder",
            Sample::TreeReferenceItem => "tree-reference",
            Sample::TreeNodeMaterialItem => "tree-node-material",
            Sample::TreeEnvironmentItem => "tree-environment",
            Sample::TreeUvMapItem => "tree-uv-map",
            Sample::TreeEffectItem => "tree-effect",
            Sample::PsdLayers => "psd-layers",
            Sample::LayoutPaint => "layout-paint",
            Sample::AddBodyMuscles => "add-body-muscles",
            Sample::MirrorMuscle => "mirror-muscle",
            Sample::Muscle => "muscle",
            Sample::AttachMuscles => "attach-muscles",
            Sample::AddInfluence => "add-influence",
            Sample::SelectAll => "select-all",
            Sample::SelectInvert => "select-invert",
            Sample::SelectConnected => "select-connected",
            Sample::SelectInvertConnected => "select-invert-connected",
            Sample::SelectGrow => "select-grow",
            Sample::SelectShrink => "select-shrink",
            Sample::SelectLoop => "select-loop",
            Sample::SelectRing => "select-ring",
            Sample::SelectNextLoop => "select-next-loop",
            Sample::SelectPreviousLoop => "select-previous-loop",
            Sample::SelectCloseLoop => "select-close-loop",
            Sample::SelectMore => "select-more",
            Sample::SelectLess => "select-less",
            Sample::SelectBoundary => "select-boundary",
            Sample::SelectSymmetrical => "select-symmetrical",
            Sample::SelectBetween => "select-between",
            Sample::SelectShortestPath => "select-shortest-path",
            Sample::SelectConditionalLoop => "select-conditional-loop",
            Sample::SelectConditionalLoopTool => "select-conditional-loop-tool",
            Sample::ConvertToVertices => "convert-to-vertices",
            Sample::ConvertToEdges => "convert-to-edges",
            Sample::ConvertToPolygons => "convert-to-polygons",
            Sample::SelectCoplanarTool => "select-coplanar-tool",
            Sample::SelectCoplanarEdges => "select-coplanar-edges",
            Sample::SelectColinear => "select-colinear",
            Sample::SelectDiagonal => "select-diagonal",
            Sample::SelectSharp => "select-sharp",
            Sample::SelectionSetAssign => "selection-set-assign",
            Sample::SelectionSetGroup => "selection-set-group",
            Sample::SelectionSetUse => "selection-set-use",
            Sample::SelectionSetDelete => "selection-set-delete",
            Sample::SelectLazy => "select-lazy",
            Sample::CenterX => "center-x",
            Sample::CenterY => "center-y",
            Sample::CenterZ => "center-z",
            Sample::CenterAll => "center-all",
            Sample::VertexDropWeld => "vertex-drop-weld",
            Sample::VertexMakePolygon => "vertex-make-polygon",
            Sample::VertexShow => "vertex-show",
            Sample::VertexSplit => "vertex-split",
            Sample::VertexSplitEdge => "vertex-split-edge",
            Sample::PolygonSplit => "polygon-split",
            Sample::VertexSetPosition => "vertex-set-position",
            Sample::VertexAlign => "vertex-align",
            Sample::VertexJoin => "vertex-join",
            Sample::VertexJoinAveraged => "vertex-join-averaged",
            Sample::VertexCollapse => "vertex-collapse",
            Sample::VertexRemove => "vertex-remove",
            Sample::VertexRemoveEdge => "vertex-remove-edge",
            Sample::VertexReorderIndex => "vertex-reorder-index",
            Sample::VertexSyncIndex => "vertex-sync-index",
            Sample::EdgeGrowQuads => "edge-grow-quads",
            Sample::EdgeFillQuads => "edge-fill-quads",
            Sample::EdgeSetPosition => "edge-set-position",
            Sample::EdgeSplit => "edge-split",
            Sample::EdgeSpin => "edge-spin",
            Sample::EdgeJoin => "edge-join",
            Sample::EdgeJoinAveraged => "edge-join-averaged",
            Sample::EdgeCollapse => "edge-collapse",
            Sample::EdgeRemove => "edge-remove",
            Sample::EdgeUnbevel => "edge-unbevel",
            Sample::EdgeSubdivide => "edge-subdivide",
            Sample::PolyTripleFan => "poly-triple-fan",
            Sample::PolyFlip => "poly-flip",
            Sample::PolyFlipIt => "poly-flip-it",
            Sample::PolyFlipItOrigin => "poly-flip-it-origin",
            Sample::PolyMerge => "poly-merge",
            Sample::PolyRemove => "poly-remove",
            Sample::PolyCollapse => "poly-collapse",
            Sample::PolyCollapseSelection => "poly-collapse-selection",
            Sample::PolySpinQuad => "poly-spin-quad",
            Sample::PolyUnify => "poly-unify",
            Sample::PolyQuadruple => "poly-quadruple",
            Sample::PolyAlign => "poly-align",
            Sample::MergeInstance => "merge-instance",
            Sample::TopologyMode => "topology-mode",
            Sample::ConstrainBackground => "constrain-background",
            Sample::SoftSelection => "soft-selection",
            Sample::HairGuide => "hair-guide",
            Sample::LiveDeformers => "live-deformers",
            Sample::LockBorders => "lock-borders",
            Sample::LockCorners => "lock-corners",
            Sample::MaskClear => "mask-clear",
            Sample::MaskBakeFalloff => "mask-bake-falloff",
            Sample::DuplicateTools => "duplicate-tools",
            Sample::CopyToMorph => "copy-to-morph",
            Sample::ConvertMultires => "convert-multires",
            Sample::BackgroundMultires => "background-multires",
            Sample::HeatWeight => "heat-weight",
            Sample::ExportFbx => "export-fbx",
            Sample::ExportGlb => "export-glb",
            Sample::ExportGltf => "export-gltf",
            Sample::ExportObj => "export-obj",
            Sample::ExportUsdz => "export-usdz",
            Sample::CageDeformer => "cage-deformer",
            // The UV tab's samples are named in `uv_slug` (split when touched).
            other => other.uv_slug().unwrap_or_default(),
        }
    }

    /// The slug of a UV tab sample, or `None` for any other sample.
    fn uv_slug(self) -> Option<&'static str> {
        Some(match self {
            Sample::UvProject => "uv-project",
            Sample::UvProjectView => "uv-project-view",
            Sample::UvUnwrap => "uv-unwrap",
            Sample::UvRelax => "uv-relax",
            Sample::UvPelt => "uv-pelt",
            Sample::UvIslandAlign => "uv-island-align",
            Sample::UvQuickAlign => "uv-quick-align",
            Sample::UvOrient => "uv-orient",
            Sample::UvToOrigin => "uv-to-origin",
            Sample::UvTexelDensity => "uv-texel-density",
            Sample::UvSplit => "uv-split",
            Sample::UvSew => "uv-sew",
            Sample::UvMoveSew => "uv-move-sew",
            Sample::UvSelectBorder => "uv-select-border",
            Sample::UvRectangle => "uv-rectangle",
            Sample::UvPeeler => "uv-peeler",
            Sample::UvExport => "uv-export",
            Sample::UvAtlas => "uv-atlas",
            Sample::UvPack => "uv-pack",
            Sample::UvFit => "uv-fit",
            Sample::UvFlipU => "uv-flip-u",
            Sample::UvFlipV => "uv-flip-v",
            Sample::UvMirrorU => "uv-mirror-u",
            Sample::UvMirrorV => "uv-mirror-v",
            Sample::UvAlignUp => "uv-align-up",
            Sample::UvAlignDown => "uv-align-down",
            Sample::UvAlignLeft => "uv-align-left",
            Sample::UvAlignRight => "uv-align-right",
            Sample::UvSeamDialog => "uv-seam",
            Sample::UvSeamAdd => "uv-seam-add",
            Sample::UvSeamClear => "uv-seam-clear",
            Sample::UvSeamSelect => "uv-seam-select",
            Sample::UvSeamMarker => "uv-seam-marker",
            Sample::UvDeleteMap => "uv-delete-map",
            Sample::UvUnwrapTool => "uv-unwrap-tool",
            Sample::UvUnwrapRelax => "uv-unwrap-relax",
            Sample::UvQuickU => "uv-quick-u",
            Sample::UvQuickV => "uv-quick-v",
            Sample::UvIslandUCenter => "uv-island-u-center",
            Sample::UvIslandUMax => "uv-island-u-max",
            Sample::UvIslandVMin => "uv-island-v-min",
            Sample::UvIslandVCenter => "uv-island-v-center",
            Sample::UvIslandVMax => "uv-island-v-max",
            Sample::UvSymOff => "uv-sym-off",
            Sample::UvSymU => "uv-sym-u",
            Sample::UvSymV => "uv-sym-v",
            Sample::UvSymCenter => "uv-sym-center",
            Sample::UvSymmetrize => "uv-symmetrize",
            Sample::UvBrush => "uv-brush",
            Sample::UvErrors => "uv-errors",
            Sample::UvUnmapped => "uv-unmapped",
            Sample::UvCopy => "uv-copy",
            Sample::UvCut => "uv-cut",
            Sample::UvPaste => "uv-paste",
            Sample::UvDelete => "uv-delete",
            Sample::UvSetValue => "uv-set-value",
            Sample::UvRotate => "uv-rotate",
            Sample::UvSelectTile => "uv-select-tile",
            Sample::UvTileLeft => "uv-tile-left",
            Sample::UvTileRight => "uv-tile-right",
            Sample::UvTileUp => "uv-tile-up",
            Sample::UvTileDown => "uv-tile-down",
            // The Channels panel's samples are named in their own module.
            _ => return channels::slug(self),
        })
    }

    pub fn named(name: &str) -> Option<Sample> {
        Self::ALL.into_iter().find(|s| s.slug() == name)
    }
}

fn tagged(mut mesh: Mesh, tag: &str) -> Mesh {
    for face in &mut mesh.faces {
        face.material = tag.into();
    }
    mesh
}

fn polygon(vertices: Vec<u32>, tag: &str) -> operandi_core::Face {
    operandi_core::Face {
        vertices,
        uv: None,
        material: tag.into(),
        smooth: false,
        part: None,
        material_label: None,
    }
}

/// A 1 m cube with the edge between its top (+Y) and front (+Z) faces cut
/// back `cut` metres: a pentagon profile in the YZ plane run along X. The
/// cut face is tagged New, the rest Clay.
fn bevelled_cube(cut: f64) -> Result<Mesh> {
    let h = 0.5;
    // Profile (z, y), clockwise seen from +X (where +Z points left).
    let profile = [(-h, -h), (h, -h), (h, h - cut), (h - cut, h), (-h, h)];
    let mut mesh = Mesh::default();
    for x in [-h, h] {
        for &(z, y) in &profile {
            mesh.vertices.push(DVec3::new(x, y, z));
        }
    }
    let n = profile.len() as u32;
    // Caps wind counter-clockwise seen from outside: -X takes the profile
    // as it is, +X backwards.
    mesh.faces.push(polygon((0..n).collect(), CLAY));
    mesh.faces.push(polygon((n..2 * n).rev().collect(), CLAY));
    for i in 0..n {
        let j = (i + 1) % n;
        // Side i joins profile points i and j; side 2 is the cut.
        let tag = if i == 2 { "New" } else { CLAY };
        mesh.faces.push(polygon(vec![i, i + n, j + n, j], tag));
    }
    mesh.validate()?;
    Ok(mesh)
}

/// `profile` (radius, height) turned about +Y with `sides` steps. A point
/// with radius 0 is a pole; `closed` joins the last point back to the
/// first (a torus). Polygons face away from the axis for a profile that
/// runs bottom to top on the outside.
pub fn revolve(profile: &[(f64, f64)], sides: u32, closed: bool, tag: &str) -> Result<Mesh> {
    let mut mesh = Mesh::default();
    let mut rings: Vec<Vec<u32>> = Vec::new();
    for &(r, y) in profile {
        let start = mesh.vertices.len() as u32;
        if r.abs() < 1e-9 {
            mesh.vertices.push(DVec3::new(0., y, 0.));
            rings.push(vec![start; sides as usize]);
        } else {
            for k in 0..sides {
                let a = std::f64::consts::TAU * f64::from(k) / f64::from(sides);
                mesh.vertices.push(DVec3::new(r * a.cos(), y, r * a.sin()));
            }
            rings.push((start..start + sides).collect());
        }
    }
    let spans = if closed { rings.len() } else { rings.len() - 1 };
    for i in 0..spans {
        let (lo, hi) = (&rings[i], &rings[(i + 1) % rings.len()]);
        for k in 0..sides as usize {
            let n = (k + 1) % sides as usize;
            let mut v = vec![lo[k], hi[k], hi[n], lo[n]];
            v.dedup();
            if v.len() > 1 && v[0] == v[v.len() - 1] {
                v.pop();
            }
            if v.len() >= 3 {
                mesh.faces.push(polygon(v, tag));
            }
        }
    }
    mesh.validate()?;
    Ok(mesh)
}

/// A round tube of `radius` through `points` (a polyline), closed at both
/// ends, each ring square to the path.
pub fn tube(points: &[DVec3], radius: f64, sides: u32, tag: &str) -> Result<Mesh> {
    tube_with(points, |_| radius, sides, tag)
}

/// [`tube`] whose radius at each point is `radius(t)`, `t` running 0 to 1
/// along the points.
pub fn tube_with(
    points: &[DVec3],
    radius: impl Fn(f64) -> f64,
    sides: u32,
    tag: &str,
) -> Result<Mesh> {
    if points.len() < 2 {
        return Err("A tube needs two points".into());
    }
    let mut mesh = Mesh::default();
    let tangent = |i: usize| {
        let a = points[i.saturating_sub(1)];
        let b = points[(i + 1).min(points.len() - 1)];
        (b - a).normalize_or(DVec3::Y)
    };
    // Parallel transport: each ring turns the least from the last.
    let t0 = tangent(0);
    let mut side = t0.any_orthonormal_vector();
    for (i, &p) in points.iter().enumerate() {
        let t = tangent(i);
        side = (side - t * side.dot(t)).normalize_or(t.any_orthonormal_vector());
        let up = t.cross(side);
        for k in 0..sides {
            let a = std::f64::consts::TAU * f64::from(k) / f64::from(sides);
            let r = radius(i as f64 / (points.len() - 1) as f64);
            mesh.vertices.push(p + (side * a.cos() + up * a.sin()) * r);
        }
    }
    let ring = |i: usize, k: u32| (i as u32) * sides + k % sides;
    for i in 0..points.len() - 1 {
        for k in 0..sides {
            mesh.faces.push(polygon(
                vec![
                    ring(i, k),
                    ring(i, k + 1),
                    ring(i + 1, k + 1),
                    ring(i + 1, k),
                ],
                tag,
            ));
        }
    }
    let last = points.len() - 1;
    mesh.faces
        .push(polygon((0..sides).rev().map(|k| ring(0, k)).collect(), tag));
    mesh.faces
        .push(polygon((0..sides).map(|k| ring(last, k)).collect(), tag));
    mesh.validate()?;
    Ok(mesh)
}

/// A small ball (a curve's point, a selected vertex).
fn ball(center: DVec3, radius: f64, tag: &str) -> Result<Mesh> {
    Ok(tagged(
        operandi_core::radial::globe_geometry(
            center,
            operandi_core::radial::RadialParameters {
                radius: DVec3::splat(radius),
                sides: 24,
                segments: 12,
            },
        )?,
        tag,
    ))
}

/// A smooth curve through `points` (Catmull-Rom), `steps` pieces per span.
pub fn through(points: &[DVec3], steps: usize) -> Vec<DVec3> {
    let n = points.len();
    let at = |i: isize| points[i.clamp(0, n as isize - 1) as usize];
    let mut out = Vec::new();
    for i in 0..n.saturating_sub(1) {
        let (p0, p1, p2, p3) = (
            at(i as isize - 1),
            at(i as isize),
            at(i as isize + 1),
            at(i as isize + 2),
        );
        for s in 0..steps {
            let t = s as f64 / steps as f64;
            let t2 = t * t;
            let t3 = t2 * t;
            out.push(
                0.5 * (2. * p1
                    + (p2 - p0) * t
                    + (2. * p0 - 5. * p1 + 4. * p2 - p3) * t2
                    + (3. * p1 - p0 - 3. * p2 + p3) * t3),
            );
        }
    }
    if let Some(&last) = points.last() {
        out.push(last);
    }
    out
}

fn merge(meshes: Vec<Mesh>) -> Result<Mesh> {
    let mut all = Mesh::default();
    for mesh in meshes {
        operandi_core::primitive::append_geometry(&mut all, mesh)?;
    }
    Ok(all)
}

/// A box from `min` to `max`, its top tagged `top`, sides `sides` and
/// bottom `bottom`.
fn tagged_box(min: DVec3, max: DVec3, top: &str, sides: &str, bottom: &str) -> Result<Mesh> {
    let mut mesh = operandi_core::primitive::cube_geometry((min + max) * 0.5, max - min)?;
    let mid = (min.y + max.y) * 0.5;
    for i in 0..mesh.faces.len() {
        let ys: Vec<f64> = mesh.faces[i]
            .vertices
            .iter()
            .map(|&v| mesh.vertices[v as usize].y)
            .collect();
        mesh.faces[i].material = if ys.iter().all(|&y| y > mid) {
            top
        } else if ys.iter().all(|&y| y < mid) {
            bottom
        } else {
            sides
        }
        .into();
    }
    Ok(mesh)
}

/// The cube's corners the camera sees: all but the one at (−, −, −).
fn visible_corners() -> Vec<DVec3> {
    let mut out = Vec::new();
    for x in [-0.5, 0.5] {
        for y in [-0.5, 0.5] {
            for z in [-0.5, 0.5] {
                if x > 0. || y > 0. || z > 0. {
                    out.push(DVec3::new(x, y, z));
                }
            }
        }
    }
    out
}

/// A box from `min` to `max` whose faces are tagged by `tag_of(normal)`.
fn box_by_normal(min: DVec3, max: DVec3, tag_of: impl Fn(DVec3) -> &'static str) -> Result<Mesh> {
    let mut mesh = operandi_core::primitive::cube_geometry((min + max) * 0.5, max - min)?;
    let centre = (min + max) * 0.5;
    for i in 0..mesh.faces.len() {
        let p: Vec<DVec3> = mesh.faces[i]
            .vertices
            .iter()
            .map(|&v| mesh.vertices[v as usize])
            .collect();
        let c = p.iter().copied().sum::<DVec3>() / p.len() as f64;
        let d = (c - centre) / ((max - min) * 0.5);
        // The face's outward axis: the centroid's largest offset.
        let normal = if d.x.abs() >= d.y.abs() && d.x.abs() >= d.z.abs() {
            DVec3::X * d.x.signum()
        } else if d.y.abs() >= d.z.abs() {
            DVec3::Y * d.y.signum()
        } else {
            DVec3::Z * d.z.signum()
        };
        mesh.faces[i].material = tag_of(normal).into();
    }
    Ok(mesh)
}

/// `mesh` with the corner at `corner` cut back `cut` along each of its
/// edges; returns the new points (in no order) and the mesh.
fn cut_corner(mut mesh: Mesh, corner: DVec3, cut: f64) -> Result<(Mesh, Vec<u32>)> {
    let v = mesh
        .vertices
        .iter()
        .position(|p| p.distance(corner) < 1e-9)
        .ok_or("no such corner")? as u32;
    let mut made: Vec<(u32, u32)> = Vec::new(); // (neighbour, new point)
    let mut point_toward = |mesh: &mut Mesh, n: u32| -> u32 {
        if let Some(&(_, p)) = made.iter().find(|(m, _)| *m == n) {
            return p;
        }
        let a = mesh.vertices[v as usize];
        let b = mesh.vertices[n as usize];
        mesh.vertices.push(a + (b - a).normalize() * cut);
        let p = mesh.vertices.len() as u32 - 1;
        made.push((n, p));
        p
    };
    for f in 0..mesh.faces.len() {
        let verts = mesh.faces[f].vertices.clone();
        let Some(i) = verts.iter().position(|&x| x == v) else {
            continue;
        };
        let k = verts.len();
        let prev = verts[(i + k - 1) % k];
        let next = verts[(i + 1) % k];
        let (a, b) = (point_toward(&mut mesh, prev), point_toward(&mut mesh, next));
        let mut out = verts.clone();
        out.splice(i..=i, [a, b]);
        mesh.faces[f].vertices = out;
    }
    // The old corner point is no longer used; leave it (unused points are
    // allowed) rather than renumber.
    let new: Vec<u32> = made.iter().map(|(_, p)| *p).collect();
    Ok((mesh, new))
}

/// `points` ordered to wind counter-clockwise seen from `outward`.
fn wound(mesh: &Mesh, mut points: Vec<u32>, outward: DVec3) -> Vec<u32> {
    let p: Vec<DVec3> = points.iter().map(|&i| mesh.vertices[i as usize]).collect();
    let c = p.iter().copied().sum::<DVec3>() / p.len() as f64;
    let side = outward.any_orthonormal_vector();
    let up = outward.cross(side);
    let angle = |q: DVec3| (q - c).dot(up).atan2((q - c).dot(side));
    let mut order: Vec<(f64, u32)> = p
        .iter()
        .zip(&points)
        .map(|(&q, &i)| (angle(q), i))
        .collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    points = order.into_iter().map(|(_, i)| i).collect();
    points
}

/// Uniform cubic B-spline through the control `cage`'s pull, `steps` per
/// span, clamped to start and end at the cage's ends.
fn bspline(cage: &[DVec3], steps: usize) -> Vec<DVec3> {
    let mut pts = vec![cage[0], cage[0]];
    pts.extend_from_slice(cage);
    pts.push(cage[cage.len() - 1]);
    pts.push(cage[cage.len() - 1]);
    let mut out = Vec::new();
    for i in 0..pts.len() - 3 {
        let (p0, p1, p2, p3) = (pts[i], pts[i + 1], pts[i + 2], pts[i + 3]);
        for s in 0..steps {
            let t = s as f64 / steps as f64;
            let (t2, t3) = (t * t, t * t * t);
            out.push(
                (p0 * (1. - t).powi(3)
                    + p1 * (3. * t3 - 6. * t2 + 4.)
                    + p2 * (-3. * t3 + 3. * t2 + 3. * t + 1.)
                    + p3 * t3)
                    / 6.,
            );
        }
    }
    out.push(cage[cage.len() - 1]);
    out
}

/// A square column `2 * half` wide and `2 * half_height` tall about the
/// origin, cut into `segments` along Y so it can be deformed, faces Clay.
fn column(half: f64, half_height: f64, segments: u32) -> Result<Mesh> {
    let r = half * std::f64::consts::SQRT_2;
    let mut profile = vec![(0., -half_height)];
    for k in 0..=segments {
        let y = -half_height + 2. * half_height * f64::from(k) / f64::from(segments);
        profile.push((r, y));
    }
    profile.push((0., half_height));
    let mut mesh = revolve(&profile, 4, false, CLAY)?;
    // Turn the four-sided ring so its sides face ±X and ±Z.
    let c = std::f64::consts::FRAC_1_SQRT_2;
    for v in &mut mesh.vertices {
        *v = DVec3::new(c * (v.x - v.z), v.y, c * (v.x + v.z));
    }
    Ok(mesh)
}

/// An arrow from `from` to `to`: a shaft and a cone head.
fn arrow(from: DVec3, to: DVec3, radius: f64, tag: &str) -> Result<Mesh> {
    let dir = (to - from).normalize();
    let head = radius * 3.2;
    let neck = to - dir * head * 1.4;
    let mut cone = revolve(&[(0., 0.), (head, 0.), (0., head * 1.4)], 16, false, tag)?;
    let turn = glam::DQuat::from_rotation_arc(DVec3::Y, dir);
    for v in &mut cone.vertices {
        *v = neck + turn * *v;
    }
    merge(vec![tube(&[from, neck], radius, 12, tag)?, cone])
}

/// A cube of side `size` at `centre`, its top tagged `top`.
fn cube_at(centre: DVec3, size: f64, top: &'static str) -> Result<Mesh> {
    let h = DVec3::splat(size * 0.5);
    tagged_box(centre - h, centre + h, top, CLAY, CLAY)
}

/// Applies `f` to every point.
fn deformed(mut mesh: Mesh, f: impl Fn(DVec3) -> DVec3) -> Mesh {
    for v in &mut mesh.vertices {
        *v = f(*v);
    }
    mesh
}

/// A 1 m cube with the edge between its top (+Y) and front (+Z) faces
/// rounded to `radius` in `segments` flat rows, tagged New.
fn rounded_cube(radius: f64, segments: u32) -> Result<Mesh> {
    let h = 0.5;
    // Profile (z, y), clockwise seen from +X, as in `bevelled_cube`.
    let mut profile = vec![(-h, -h), (h, -h)];
    for k in 0..=segments {
        let a = std::f64::consts::FRAC_PI_2 * f64::from(k) / f64::from(segments);
        profile.push((h - radius + radius * a.cos(), h - radius + radius * a.sin()));
    }
    profile.push((-h, h));
    let mut mesh = Mesh::default();
    for x in [-h, h] {
        for &(z, y) in &profile {
            mesh.vertices.push(DVec3::new(x, y, z));
        }
    }
    let n = profile.len() as u32;
    mesh.faces.push(polygon((0..n).collect(), CLAY));
    mesh.faces.push(polygon((n..2 * n).rev().collect(), CLAY));
    for i in 0..n {
        let j = (i + 1) % n;
        let rounded = (2..2 + segments).contains(&i);
        mesh.faces.push(polygon(
            vec![i, i + n, j + n, j],
            if rounded { "New" } else { CLAY },
        ));
    }
    mesh.validate()?;
    Ok(mesh)
}

/// The point `t` (0 to 1) of the way along `path` by length.
fn along(path: &[DVec3], t: f64) -> DVec3 {
    let total: f64 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = total * t.clamp(0., 1.);
    for w in path.windows(2) {
        let d = w[0].distance(w[1]);
        if left <= d && d > 0. {
            return w[0].lerp(w[1], left / d);
        }
        left -= d;
    }
    *path.last().unwrap_or(&DVec3::ZERO)
}

/// A curve tool's pieces: the cyan `path`, Clay balls at `knots`, and a
/// selected handle through each of `handles` (centre, half-vector).
fn curve_parts(path: &[DVec3], knots: &[DVec3], handles: &[(DVec3, DVec3)]) -> Result<Vec<Mesh>> {
    let mut parts = vec![tube(path, 0.055, 12, "New")?];
    for &k in knots {
        parts.push(ball(k, 0.08, CLAY)?);
    }
    for &(c, half) in handles {
        parts.push(tube(&[c - half, c + half], 0.03, 8, "Selected")?);
        parts.push(ball(c + half, 0.07, "Selected")?);
    }
    Ok(parts)
}

/// The picture's right and up, in the world.
fn screen_axes() -> (DVec3, DVec3) {
    let forward = -DVec3::ONE.normalize();
    let right = forward.cross(DVec3::Y).normalize();
    (right, right.cross(forward))
}

/// The extrude family's swept path: an S from the lower left, leaving
/// its profile toward the back, to the upper right.
fn sweep_points() -> [DVec3; 4] {
    let (r, u) = screen_axes();
    let back = -DVec3::ONE.normalize();
    let start = r * -0.42 + u * -0.45;
    [
        start,
        r * 0.1 + u * -0.3 + back * 0.25,
        r * -0.1 + u * 0.2,
        r * 0.45 + u * 0.45 + back * 0.2,
    ]
}

/// The clone family's path, across the picture on the ground, zigzagging
/// in depth so it shows as a wave.
fn clone_points() -> [DVec3; 4] {
    [
        DVec3::new(-0.6, -0.3, 0.25),
        DVec3::new(-0.2, -0.3, -0.35),
        DVec3::new(0.2, -0.3, 0.35),
        DVec3::new(0.55, -0.3, -0.2),
    ]
}

/// A square profile plate square to `path`'s start, selected.
fn profile_plate(path: &[DVec3]) -> Result<Mesh> {
    let t = (path[1] - path[0]).normalize();
    let plate = box_by_normal(
        DVec3::new(-0.22, -0.22, -0.025),
        DVec3::new(0.22, 0.22, 0.025),
        |_| "Selected",
    )?;
    let turn = glam::DQuat::from_rotation_arc(DVec3::Z, t);
    Ok(deformed(plate, |v| path[0] + turn * v))
}

/// Cubes along `path` at even steps, the first Clay-topped.
fn cubes_along(path: &[DVec3], count: u32) -> Result<Vec<Mesh>> {
    (0..count)
        .map(|k| {
            let p = along(path, f64::from(k) / f64::from(count - 1));
            cube_at(p + DVec3::Y * 0.14, 0.28, if k == 0 { CLAY } else { "New" })
        })
        .collect()
}

/// A double-headed arrow from `a` to `b`.
fn two_way(a: DVec3, b: DVec3, radius: f64, tag: &str) -> Result<Mesh> {
    let mid = (a + b) * 0.5;
    merge(vec![
        arrow(mid, a, radius, tag)?,
        arrow(mid, b, radius, tag)?,
    ])
}

/// One chain link lying in the picture: a rounded slot `length` long and
/// `width` wide (outside), its long side along `along` (screen right/up
/// weights), tilted `tilt` degrees about that side so a joined link
/// reads as passing through its neighbour.
fn chain_link(
    centre: (f64, f64),
    along: (f64, f64),
    length: f64,
    width: f64,
    tilt: f64,
) -> Result<Mesh> {
    let (right, up) = screen_axes();
    let depth = right.cross(up);
    let dir = (right * along.0 + up * along.1).normalize();
    let side = depth.cross(dir).normalize();
    let tilt = tilt.to_radians();
    let side = side * tilt.cos() + depth * tilt.sin();
    let thick = width * 0.24;
    let (r, half) = (width * 0.5 - thick * 0.5, (length - width) * 0.5);
    let middle = right * centre.0 + up * centre.1;
    let mut path = Vec::new();
    // Round the slot: one end's half circle, then the other's.
    for (end, from) in [
        (half, -std::f64::consts::FRAC_PI_2),
        (-half, std::f64::consts::FRAC_PI_2),
    ] {
        for k in 0..=16 {
            let a = from + std::f64::consts::PI * f64::from(k) / 16.;
            path.push(middle + dir * (end + r * a.cos()) + side * (r * a.sin()));
        }
    }
    path.push(path[0]);
    tube(&path, thick * 0.5, 14, CLAY)
}

/// `mesh` tipped `degrees` toward the camera about the picture's
/// horizontal, so a flat plate shows its face.
fn tipped(mesh: Mesh, degrees: f64) -> Mesh {
    let across = DVec3::new(1., 0., -1.).normalize();
    let tip = glam::DQuat::from_axis_angle(across, degrees.to_radians());
    deformed(mesh, |v| tip * v)
}

/// A thin square Clay plate `2 * half` across, its top at y = -0.05.
fn plate(half: f64) -> Result<Mesh> {
    tagged_box(
        DVec3::new(-half, -0.13, -half),
        DVec3::new(half, -0.05, half),
        CLAY,
        CLAY,
        CLAY,
    )
}

/// How a duplicate tool's Instance or Replica sibling makes its copies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CopyStyle {
    /// Instance items: each copy drawn as a cyan wireframe of its shape.
    Instance,
    /// A Replicator: each copy drawn as a cyan point cloud of its shape.
    Replica,
}

/// `mesh`'s edges, each once.
fn mesh_edges(mesh: &Mesh) -> Vec<(DVec3, DVec3)> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for f in &mesh.faces {
        let n = f.vertices.len();
        for k in 0..n {
            let (a, b) = (f.vertices[k], f.vertices[(k + 1) % n]);
            if seen.insert((a.min(b), a.max(b))) {
                out.push((mesh.vertices[a as usize], mesh.vertices[b as usize]));
            }
        }
    }
    out
}

/// `proxy` as a wireframe (Instance) or a point cloud (Replica).
fn copy_in_style(proxy: &Mesh, style: CopyStyle, size: f64) -> Result<Mesh> {
    let edges = mesh_edges(proxy);
    let mut parts = Vec::new();
    match style {
        CopyStyle::Instance => {
            for (a, b) in edges {
                parts.push(tube(&[a, b], (size * 0.07).max(0.018), 6, "New")?);
            }
        }
        CopyStyle::Replica => {
            let mut points: Vec<DVec3> = Vec::new();
            let mut add = |p: DVec3| {
                if !points.iter().any(|q| q.distance(p) < 1e-6) {
                    points.push(p);
                }
            };
            for (a, b) in edges {
                add(a);
                add(b);
                add((a + b) * 0.5);
            }
            for p in points {
                parts.push(ball(p, (size * 0.11).max(0.03), "New")?);
            }
        }
    }
    merge(parts)
}

/// A duplicate tool's picture: fixed parts, an optional source (mesh and
/// centre), and the copies (mesh, centre, half height).
struct Layout {
    base: Vec<Mesh>,
    source: Option<(Mesh, DVec3)>,
    copies: Vec<(Mesh, DVec3, f64)>,
    /// Applied to everything at the end (turns and tips).
    finish: fn(Mesh) -> Mesh,
}

/// The layout of the copies-making tool `family` draws (Clone, the curve
/// clones, Scatter, Array, Radial Array, Mirror, Mesh Paint).
fn dup_layout(family: Sample) -> Result<Layout> {
    let cube = |c: DVec3, size: f64| -> Result<(Mesh, DVec3, f64)> {
        Ok((cube_at(c, size, "New")?, c, size * 0.5))
    };
    let along_path = |base: Vec<Mesh>, path: &[DVec3]| -> Result<Layout> {
        let at = |k: u32| along(path, f64::from(k) / 3.) + DVec3::Y * 0.14;
        Ok(Layout {
            base,
            source: Some((cube_at(at(0), 0.28, CLAY)?, at(0))),
            copies: (1..4).map(|k| cube(at(k), 0.28)).collect::<Result<_>>()?,
            finish: |m| m,
        })
    };
    Ok(match family {
        Sample::Clone => {
            let across = DVec3::new(1., 0., -1.).normalize();
            Layout {
                base: Vec::new(),
                source: Some((cube_at(across * -0.5, 0.38, CLAY)?, across * -0.5)),
                copies: vec![cube(DVec3::ZERO, 0.38)?, cube(across * 0.5, 0.38)?],
                finish: |m| m,
            }
        }
        Sample::CurveClone => {
            let pts = clone_points();
            let path = through(&pts, 16);
            along_path(curve_parts(&path, &pts, &[])?, &path)?
        }
        Sample::BezierClone => {
            let pts = clone_points();
            let path = through(&[pts[0], pts[2], pts[3]], 20);
            let (a, b) = (path[0], path[path.len() - 1]);
            let ta = (path[1] - path[0]).normalize() * 0.18;
            let tb = (path[path.len() - 1] - path[path.len() - 2]).normalize() * 0.18;
            along_path(curve_parts(&path, &[], &[(a, -ta), (b, tb)])?, &path)?
        }
        Sample::BsplineClone => {
            let pts = clone_points();
            let path = bspline(&pts, 16);
            let mut base = curve_parts(&path, &pts, &[])?;
            base.push(tube(&pts, 0.025, 8, CLAY)?);
            along_path(base, &path)?
        }
        Sample::PenClone => {
            let pts = clone_points();
            along_path(curve_parts(&pts, &pts, &[])?, &pts)?
        }
        Sample::ScatterClone => {
            let spots = [
                (-0.3, 0.25),
                (0.05, 0.35),
                (0.3, -0.05),
                (-0.15, -0.2),
                (0.15, -0.38),
            ];
            let at = |(x, z): (f64, f64)| DVec3::new(x, -0.34, z);
            Layout {
                base: vec![tagged_box(
                    DVec3::new(-0.55, -0.5, -0.55),
                    DVec3::new(0.55, -0.44, 0.55),
                    CLAY,
                    CLAY,
                    CLAY,
                )?],
                source: Some((cube_at(at(spots[0]), 0.2, CLAY)?, at(spots[0]))),
                copies: spots[1..]
                    .iter()
                    .map(|&s| cube(at(s), 0.2))
                    .collect::<Result<_>>()?,
                finish: |m| m,
            }
        }
        Sample::Array => {
            let at = |i: i32, j: i32| DVec3::new(f64::from(i) * 0.36, -0.1, f64::from(j) * 0.36);
            let mut copies = Vec::new();
            for i in -1..=1 {
                for j in -1..=1 {
                    if (i, j) != (-1, -1) {
                        copies.push(cube(at(i, j), 0.24)?);
                    }
                }
            }
            Layout {
                base: Vec::new(),
                source: Some((cube_at(at(-1, -1), 0.24, CLAY)?, at(-1, -1))),
                copies,
                finish: |m| m,
            }
        }
        Sample::RadialArray => {
            let at = |k: i32| {
                let a = std::f64::consts::TAU * f64::from(k) / 6.;
                DVec3::new(0.48 * a.cos(), -0.1, 0.48 * a.sin())
            };
            Layout {
                base: Vec::new(),
                source: Some((cube_at(at(0), 0.24, CLAY)?, at(0))),
                copies: (1..6).map(|k| cube(at(k), 0.24)).collect::<Result<_>>()?,
                finish: |m| m,
            }
        }
        Sample::Mirror => {
            let step = |sign: f64, top: &'static str| -> Result<Mesh> {
                let lo = |x0: f64, x1: f64| (x0.min(x1), x0.max(x1));
                let (a0, a1) = lo(sign * 0.08, sign * 0.5);
                let (b0, b1) = lo(sign * 0.08, sign * 0.28);
                merge(vec![
                    tagged_box(
                        DVec3::new(a0, -0.5, -0.35),
                        DVec3::new(a1, -0.1, 0.35),
                        top,
                        CLAY,
                        CLAY,
                    )?,
                    tagged_box(
                        DVec3::new(b0, -0.1, -0.35),
                        DVec3::new(b1, 0.3, 0.35),
                        top,
                        CLAY,
                        CLAY,
                    )?,
                ])
            };
            Layout {
                base: vec![tagged_box(
                    DVec3::new(-0.015, -0.55, -0.5),
                    DVec3::new(0.015, 0.45, 0.5),
                    "New",
                    "New",
                    "New",
                )?],
                source: Some((step(-1., CLAY)?, DVec3::new(-0.29, -0.1, 0.))),
                copies: vec![(step(1., "New")?, DVec3::new(0.29, -0.1, 0.), 0.4)],
                // Turned so the mirror plane is square to the picture.
                finish: |m| {
                    let turn = glam::DQuat::from_rotation_y(std::f64::consts::FRAC_PI_4);
                    deformed(m, |v| turn * v)
                },
            }
        }
        Sample::MeshPaint => {
            let ring: Vec<DVec3> = (0..=40)
                .map(|k| {
                    let a = std::f64::consts::TAU * f64::from(k) / 40.;
                    DVec3::new(0.38 * a.cos(), -0.02, 0.38 * a.sin())
                })
                .collect();
            let spots = [
                (-0.18, 0.12),
                (0.12, 0.2),
                (0.15, -0.15),
                (-0.12, -0.18),
                (0., 0.),
            ];
            Layout {
                base: vec![plate(0.55)?, tube(&ring, 0.03, 8, "Selected")?],
                source: None,
                copies: spots
                    .iter()
                    .map(|&(x, z)| {
                        let c = DVec3::new(x, 0.02, z);
                        // A coarse ball, so its wireframe and points stay few.
                        let coarse = operandi_core::radial::globe_geometry(
                            c,
                            operandi_core::radial::RadialParameters {
                                radius: DVec3::splat(0.1),
                                sides: 6,
                                segments: 4,
                            },
                        )?;
                        Ok((coarse, c, 0.1))
                    })
                    .collect::<Result<_>>()?,
                finish: |m| tipped(m, 25.),
            }
        }
        other => return Err(format!("{other:?} has no duplicate layout")),
    })
}

/// `family`'s picture with its copies made in `style`.
fn styled(family: Sample, style: CopyStyle) -> Result<Mesh> {
    let layout = dup_layout(family)?;
    let mut parts = layout.base;
    if let Some((mesh, _)) = layout.source {
        parts.push(mesh);
    }
    for (mesh, _centre, half) in layout.copies {
        // A copy's size sets its wire and point thickness.
        let size = (half * 2.).min(0.45);
        parts.push(copy_in_style(&mesh, style, size)?);
    }
    Ok((layout.finish)(merge(parts)?))
}

/// A flat symbol's frame: local X right, Y up, Z out of the symbol,
/// turned to face the camera at three quarters so its thickness shows.
fn symbol_frame() -> glam::DQuat {
    let toward = DVec3::ONE.normalize();
    let (right, up) = screen_axes();
    let out = (toward * 0.9 - right * 0.42).normalize();
    let up = (up - out * up.dot(out)).normalize();
    let right = up.cross(out);
    glam::DQuat::from_mat3(&glam::DMat3::from_cols(right, up, out))
}

/// A symbol piece: the 2D polygon `outline` (counter-clockwise, convex)
/// extruded `depth` deep, in the symbol plane.
fn slab(outline: &[(f64, f64)], depth: f64, tag: &str) -> Result<Mesh> {
    let n = outline.len() as u32;
    let mut mesh = Mesh::default();
    for z in [-depth * 0.5, depth * 0.5] {
        for &(x, y) in outline {
            mesh.vertices.push(DVec3::new(x, y, z));
        }
    }
    mesh.faces.push(polygon((0..n).rev().collect(), tag));
    mesh.faces.push(polygon((n..2 * n).collect(), tag));
    for i in 0..n {
        let j = (i + 1) % n;
        mesh.faces.push(polygon(vec![i, j, j + n, i + n], tag));
    }
    mesh.validate()?;
    Ok(mesh)
}

/// A bar from (x0, y0) to (x1, y1) and `width` across, as a slab.
fn bar(x0: f64, y0: f64, x1: f64, y1: f64, width: f64, depth: f64, tag: &str) -> Result<Mesh> {
    let d = DVec3::new(x1 - x0, y1 - y0, 0.).normalize();
    let side = DVec3::new(-d.y, d.x, 0.) * (width * 0.5);
    slab(
        &[
            (x0 - side.x, y0 - side.y),
            (x1 - side.x, y1 - side.y),
            (x1 + side.x, y1 + side.y),
            (x0 + side.x, y0 + side.y),
        ],
        depth,
        tag,
    )
}

/// A triangle pointing right (`dir` 1) or left (-1), centred on (cx, cy).
fn pointer(cx: f64, cy: f64, size: f64, dir: f64, tag: &str) -> Result<Mesh> {
    let h = size * 0.5;
    let pts = if dir > 0. {
        vec![
            (cx - h * 0.85, cy - h),
            (cx + h * 0.85, cy),
            (cx - h * 0.85, cy + h),
        ]
    } else {
        vec![
            (cx + h * 0.85, cy - h),
            (cx + h * 0.85, cy + h),
            (cx - h * 0.85, cy),
        ]
    };
    slab(&pts, 0.14, tag)
}

/// A key: a cyan diamond centred on (cx, cy).
fn key(cx: f64, cy: f64, size: f64) -> Result<Mesh> {
    let h = size * 0.5;
    slab(
        &[(cx, cy - h), (cx + h, cy), (cx, cy + h), (cx - h, cy)],
        0.16,
        "New",
    )
}

/// A frame tile: a thin Clay plate, one frame.
fn frame_tile(cx: f64, cy: f64, w: f64, h: f64) -> Result<Mesh> {
    let mut tile = slab(
        &[
            (cx - w, cy - h),
            (cx + w, cy - h),
            (cx + w, cy + h),
            (cx - w, cy + h),
        ],
        0.06,
        CLAY,
    )?;
    for v in &mut tile.vertices {
        v.z -= 0.1;
    }
    Ok(tile)
}

/// `parts` turned into the symbol frame.
fn symbol(parts: Vec<Mesh>) -> Result<Mesh> {
    let q = symbol_frame();
    Ok(deformed(merge(parts)?, |v| q * v))
}

/// A curve in the symbol plane: `y = f(x)` from `x0` to `x1`, as a tube
/// raised a little off any tile behind it.
fn graph_curve(x0: f64, x1: f64, f: impl Fn(f64) -> f64, radius: f64, tag: &str) -> Result<Mesh> {
    let pts: Vec<DVec3> = (0..=32)
        .map(|k| {
            let x = x0 + (x1 - x0) * f64::from(k) / 32.;
            DVec3::new(x, f(x), 0.04)
        })
        .collect();
    tube(&pts, radius, 10, tag)
}

/// The graph editor's sample curve: an S from low left to high right.
fn s_curve(x: f64) -> f64 {
    0.28 * (x * 4.2).sin() + 0.1 * x
}

/// A key with two selected tangent handles at `left` and `right`
/// (angles, radians, from +X), `len` long.
fn key_handles(cx: f64, cy: f64, left: f64, right: f64, len: f64) -> Result<Vec<Mesh>> {
    let mut parts = vec![key(cx, cy, 0.3)?];
    for a in [left, right] {
        let end = DVec3::new(cx + len * a.cos(), cy + len * a.sin(), 0.06);
        parts.push(tube(
            &[DVec3::new(cx, cy, 0.06), end],
            0.035,
            8,
            "Selected",
        )?);
        parts.push(ball(end, 0.07, "Selected")?);
    }
    Ok(parts)
}

/// A bone from joint `a` to joint `b`: a four-sided spindle, widest a
/// fifth of the way along.
fn bone(a: DVec3, b: DVec3, width: f64, tag: &str) -> Result<Mesh> {
    let len = a.distance(b);
    let mut m = revolve(&[(0., 0.), (width, len * 0.2), (0., len)], 4, false, tag)?;
    let turn = glam::DQuat::from_rotation_arc(DVec3::Y, (b - a).normalize());
    m = deformed(m, |v| a + turn * v);
    Ok(m)
}

/// A joint chain: a ball at each joint, a bone between each pair.
fn chain(joints: &[DVec3], bone_tag: &str, joint_tag: &str) -> Result<Vec<Mesh>> {
    let mut parts = Vec::new();
    for w in joints.windows(2) {
        parts.push(bone(w[0], w[1], 0.09, bone_tag)?);
    }
    for &j in joints {
        parts.push(ball(j, 0.075, joint_tag)?);
    }
    Ok(parts)
}

/// A muscle belly's radius `t` of the way along: thin tendons at the
/// ends, `peak` at the middle.
fn muscle_radius(t: f64, peak: f64) -> f64 {
    0.035 + (peak - 0.035) * (std::f64::consts::PI * t).sin().powf(1.6)
}

/// A point in the picture's plane through the origin: `x` across, `y` up.
fn flat(x: f64, y: f64) -> DVec3 {
    DVec3::new(1., 0., -1.).normalize() * x + DVec3::Y * y
}

/// An IK goal: a cyan ring in the picture's plane round a cyan dot.
fn ik_target(centre: DVec3, radius: f64) -> Result<Vec<Mesh>> {
    let ring: Vec<DVec3> = (0..=40)
        .map(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / 40.;
            centre + flat(radius * a.cos(), radius * a.sin())
        })
        .collect();
    Ok(vec![
        tube(&ring, 0.045, 10, "New")?,
        ball(centre, 0.07, "New")?,
    ])
}

/// A thick joint chain for small icons: fat bones, big joints.
fn thick_chain(joints: &[DVec3], tag: &str) -> Result<Vec<Mesh>> {
    let mut parts = Vec::new();
    for w in joints.windows(2) {
        parts.push(bone(w[0], w[1], 0.13, tag)?);
    }
    for &j in joints {
        parts.push(ball(j, 0.1, tag)?);
    }
    Ok(parts)
}

/// Weight columns in the symbol plane: one bar per height, on a base.
fn weight_columns(heights: &[(f64, &'static str)]) -> Result<Vec<Mesh>> {
    let n = heights.len() as f64;
    let w = 1.0 / n;
    let mut parts = vec![bar(-0.55, -0.42, 0.55, -0.42, 0.06, 0.08, CLAY)?];
    for (k, &(h, tag)) in heights.iter().enumerate() {
        let x = -0.5 + w * (k as f64 + 0.5);
        let half = w * 0.44;
        parts.push(slab(
            &[
                (x - half, -0.38),
                (x + half, -0.38),
                (x + half, -0.38 + h),
                (x - half, -0.38 + h),
            ],
            0.16,
            tag,
        )?);
    }
    Ok(parts)
}

/// A turning arrow round `centre` in the picture's plane.
fn turn_arrow(centre: DVec3, radius: f64, tag: &str) -> Result<Vec<Mesh>> {
    let arc: Vec<DVec3> = (0..=20)
        .map(|k| {
            let a = 0.4 + std::f64::consts::TAU * 0.75 * f64::from(k) / 20.;
            centre + flat(radius * a.cos(), radius * a.sin())
        })
        .collect();
    let n = arc.len();
    Ok(vec![
        tube(&arc[..n - 2], 0.045, 10, tag)?,
        arrow(
            arc[n - 3],
            arc[n - 1] + (arc[n - 1] - arc[n - 3]),
            0.045,
            tag,
        )?,
    ])
}

/// A plain two-bone limb with its goal, for the IK management icons.
fn limb_with_goal(goal_tag: &str) -> Result<Vec<Mesh>> {
    let goal = flat(0.38, -0.3);
    let mut parts = thick_chain(&[flat(-0.45, -0.3), flat(-0.05, 0.3), goal], CLAY)?;
    let mut ring = ik_target(goal, 0.18)?;
    if goal_tag != "New" {
        for m in &mut ring {
            for f in &mut m.faces {
                f.material = goal_tag.into();
            }
        }
    }
    parts.extend(ring);
    Ok(parts)
}

/// A thick dark bar across the picture (struck through).
fn strike(a: DVec3, b: DVec3) -> Result<Mesh> {
    let toward = DVec3::ONE.normalize() * 0.25;
    tube(&[a + toward, b + toward], 0.06, 10, "Ink")
}

/// A cube centred on `c` with every face one tag.
fn block(c: DVec3, size: f64, tag: &str) -> Result<Mesh> {
    let h = DVec3::splat(size * 0.5);
    tagged_box(c - h, c + h, tag, tag, tag)
}

/// A box from `min` to `max`, every face one tag.
fn block_by(min: DVec3, max: DVec3, tag: &str) -> Result<Mesh> {
    tagged_box(min, max, tag, tag, tag)
}

/// `d` metres toward the viewer.
fn toward(d: f64) -> DVec3 {
    DVec3::ONE.normalize() * d
}

/// A dashed Ink link from `a` to `b` in `dashes` dashes.
fn dashed(a: DVec3, b: DVec3, dashes: u32) -> Result<Vec<Mesh>> {
    let n = f64::from(dashes * 2 - 1);
    (0..dashes)
        .map(|k| {
            let t0 = f64::from(k * 2) / n;
            let t1 = f64::from(k * 2 + 1) / n;
            tube(&[a.lerp(b, t0), a.lerp(b, t1)], 0.035, 8, "Ink")
        })
        .collect()
}

/// A plus sign in the picture's plane, `size` across, in front of `c`.
fn plus(c: DVec3, size: f64, tag: &str) -> Result<Vec<Mesh>> {
    let (h, c) = (size * 0.5, c + toward(0.2));
    Ok(vec![
        tube(&[c + flat(-h, 0.), c + flat(h, 0.)], 0.065, 10, tag)?,
        tube(&[c + flat(0., -h), c + flat(0., h)], 0.065, 10, tag)?,
    ])
}

/// A minus sign in the picture's plane, `size` across, in front of `c`.
fn minus(c: DVec3, size: f64, tag: &str) -> Result<Mesh> {
    let (h, c) = (size * 0.5, c + toward(0.2));
    tube(&[c + flat(-h, 0.), c + flat(h, 0.)], 0.065, 10, tag)
}

/// A locator: three crossed bars along X, Y and Z.
fn locator(c: DVec3, size: f64, tag: &str) -> Result<Vec<Mesh>> {
    [DVec3::X, DVec3::Y, DVec3::Z]
        .into_iter()
        .map(|a| tube(&[c - a * size, c + a * size], 0.05, 10, tag))
        .collect()
}

/// A horseshoe magnet in the picture's plane, opening upward: a red body
/// with Clay tips.
fn magnet(c: DVec3, size: f64) -> Result<Vec<Mesh>> {
    use std::f64::consts::PI;
    let mut path = vec![c + flat(-size, size * 0.45)];
    path.extend((0..=16).map(|k| {
        let a = PI + PI * f64::from(k) / 16.;
        c + flat(size * a.cos(), size * a.sin())
    }));
    path.push(c + flat(size, size * 0.45));
    let r = size * 0.34;
    Ok(vec![
        tube(&path, r, 16, "Axis X")?,
        tube(
            &[c + flat(-size, size * 0.45), c + flat(-size, size)],
            r,
            16,
            CLAY,
        )?,
        tube(
            &[c + flat(size, size * 0.45), c + flat(size, size)],
            r,
            16,
            CLAY,
        )?,
    ])
}

/// A turning arrow round (cx, cy) in the symbol plane.
fn symbol_arc(cx: f64, cy: f64, radius: f64, tag: &str) -> Result<Vec<Mesh>> {
    let arc: Vec<DVec3> = (0..=30)
        .map(|k| {
            let a = 0.4 + std::f64::consts::TAU * 0.78 * f64::from(k) / 30.;
            DVec3::new(cx + radius * a.cos(), cy + radius * a.sin(), 0.)
        })
        .collect();
    let n = arc.len();
    Ok(vec![
        tube(&arc[..n - 2], 0.045, 10, tag)?,
        arrow(
            arc[n - 3],
            arc[n - 1] + (arc[n - 1] - arc[n - 3]),
            0.045,
            tag,
        )?,
    ])
}

/// A diamond key in the symbol plane in any tag.
fn key_tagged(cx: f64, cy: f64, size: f64, tag: &str) -> Result<Mesh> {
    let h = size * 0.5;
    slab(
        &[(cx, cy - h), (cx + h, cy), (cx, cy + h), (cx - h, cy)],
        0.16,
        tag,
    )
}

/// The stick figure the Auto Rig icons share, in the picture's plane:
/// spine, two arms, two legs, as (across, up) joints.
fn figure() -> Vec<Vec<(f64, f64)>> {
    let arm = [(0., 0.3), (-0.22, 0.3), (-0.42, 0.15), (-0.58, 0.)];
    let leg = [(0., -0.1), (-0.14, -0.14), (-0.16, -0.4), (-0.17, -0.64)];
    vec![
        vec![(0., -0.1), (0., 0.3), (0., 0.42), (0., 0.58)],
        arm.to_vec(),
        arm.iter().map(|&(x, y)| (-x, y)).collect(),
        leg.to_vec(),
        leg.iter().map(|&(x, y)| (-x, y)).collect(),
    ]
}

/// The figure's joints, once each.
fn figure_joints() -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    for p in figure().into_iter().flatten() {
        if !out
            .iter()
            .any(|q| (q.0 - p.0).abs() < 1e-9 && (q.1 - p.1).abs() < 1e-9)
        {
            out.push(p);
        }
    }
    out
}

/// Guide dots on the figure's joints, tagged by which side they're on.
fn guide_dots(tag_of: impl Fn(f64) -> &'static str) -> Result<Vec<Mesh>> {
    figure_joints()
        .into_iter()
        .map(|(x, y)| ball(flat(x, y) + toward(0.12), 0.085, tag_of(x)))
        .collect()
}

/// A figure chain: bones a little bolder than `chain`'s, joints a
/// little smaller than `thick_chain`'s, so a whole body still reads.
fn figure_chain(joints: &[DVec3], tag: &str) -> Result<Vec<Mesh>> {
    let mut parts = Vec::new();
    for w in joints.windows(2) {
        parts.push(bone(w[0], w[1], 0.1, tag)?);
    }
    for &j in joints {
        parts.push(ball(j, 0.08, tag)?);
    }
    Ok(parts)
}

/// The figure as a skeleton.
fn figure_skeleton(tag: &str) -> Result<Vec<Mesh>> {
    let mut parts = Vec::new();
    for c in figure() {
        let pts: Vec<DVec3> = c.iter().map(|&(x, y)| flat(x, y)).collect();
        parts.extend(figure_chain(&pts, tag)?);
    }
    Ok(parts)
}

/// The figure as a body mesh: a tube down each limb and a round head.
fn figure_body() -> Result<Vec<Mesh>> {
    let mut parts = vec![ball(flat(0., 0.6), 0.17, CLAY)?];
    for c in figure() {
        let pts: Vec<DVec3> = c.iter().map(|&(x, y)| flat(x, y)).collect();
        parts.push(tube(&pts, 0.12, 16, CLAY)?);
    }
    parts.push(ball(flat(0., 0.12), 0.2, CLAY)?);
    Ok(parts)
}

/// A constrained item (selected) and its targets, with dashed links when
/// `links`.
fn constraint_base(item: DVec3, targets: &[DVec3], links: bool) -> Result<Vec<Mesh>> {
    let mut parts = vec![cube_at(item, 0.3, "Selected")?];
    for &t in targets {
        parts.push(cube_at(t, 0.32, CLAY)?);
        if links {
            let d = (t - item).normalize();
            parts.extend(dashed(item + d * 0.24, t - d * 0.26, 3)?);
        }
    }
    Ok(parts)
}

/// The path the path constraints follow.
fn constraint_path() -> Vec<DVec3> {
    through(
        &[
            flat(-0.6, -0.42),
            flat(-0.2, 0.08),
            flat(0.2, -0.05),
            flat(0.6, 0.42),
        ],
        24,
    )
}

/// A multiresolution level: a thin square plate at height `y`.
fn level_plate(y: f64, top: &'static str) -> Result<Mesh> {
    box_by_normal(
        DVec3::new(-0.42, y - 0.045, -0.42),
        DVec3::new(0.42, y + 0.045, 0.42),
        move |n| if n == DVec3::Y { top } else { CLAY },
    )
}

/// A new multiresolution level: a cyan plate at height `y`.
fn block_plate(y: f64) -> Result<Mesh> {
    tagged_box(
        DVec3::new(-0.42, y - 0.045, -0.42),
        DVec3::new(0.42, y + 0.045, 0.42),
        "New",
        "New",
        "New",
    )
}

/// A sculpt patch: a square block `2 * half` across whose top is the
/// height field `h(x, z)` on an `n` by `n` grid, each top quad tagged by
/// `tag_of` at its centre, standing on a flat base at least 0.18 deep.
fn heightfield(
    n: u32,
    half: f64,
    h: impl Fn(f64, f64) -> f64,
    tag_of: impl Fn(f64, f64) -> &'static str,
) -> Result<Mesh> {
    let at = |i: u32| -half + 2. * half * f64::from(i) / f64::from(n);
    let mut mesh = Mesh::default();
    for i in 0..=n {
        for j in 0..=n {
            let (x, z) = (at(i), at(j));
            mesh.vertices.push(DVec3::new(x, h(x, z), z));
        }
    }
    let top = |i: u32, j: u32| i * (n + 1) + j;
    for i in 0..n {
        for j in 0..n {
            let (x, z) = ((at(i) + at(i + 1)) * 0.5, (at(j) + at(j + 1)) * 0.5);
            mesh.faces.push(polygon(
                vec![top(i, j), top(i, j + 1), top(i + 1, j + 1), top(i + 1, j)],
                tag_of(x, z),
            ));
        }
    }
    // The rim, walked once round, and the base under it.
    let mut rim = Vec::new();
    rim.extend((0..n).map(|j| top(0, j)));
    rim.extend((0..n).map(|i| top(i, n)));
    rim.extend((0..n).map(|j| top(n, n - j)));
    rim.extend((0..n).map(|i| top(n - i, 0)));
    // The base sits 0.18 under the lowest point, never above -0.18.
    let lowest = mesh.vertices.iter().map(|v| v.y).fold(0., f64::min);
    let base = (lowest - 0.18).min(-0.18);
    let first_low = mesh.vertices.len() as u32;
    for &t in &rim {
        let v = mesh.vertices[t as usize];
        mesh.vertices.push(DVec3::new(v.x, base, v.z));
    }
    let count = rim.len() as u32;
    for k in 0..count {
        let k1 = (k + 1) % count;
        let quad = vec![
            rim[k as usize],
            rim[k1 as usize],
            first_low + k1,
            first_low + k,
        ];
        let p: Vec<DVec3> = quad.iter().map(|&i| mesh.vertices[i as usize]).collect();
        let normal = (p[1] - p[0]).cross(p[3] - p[0]);
        let mid = p.iter().copied().sum::<DVec3>() / 4.;
        let outward = DVec3::new(mid.x, 0., mid.z);
        let quad = if normal.dot(outward) < 0. {
            quad.into_iter().rev().collect()
        } else {
            quad
        };
        mesh.faces.push(polygon(quad, CLAY));
    }
    // Opposite to the walk the walls' low edges follow.
    let bottom = (first_low..first_low + count).rev().collect();
    mesh.faces.push(polygon(bottom, CLAY));
    mesh.validate()?;
    Ok(mesh)
}

/// A brush ring: a cyan circle of `radius` in the ground plane at height
/// `y`, centred over (`x`, `z`).
fn brush_ring(x: f64, z: f64, y: f64, radius: f64) -> Result<Mesh> {
    let ring: Vec<DVec3> = (0..=48)
        .map(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / 48.;
            DVec3::new(x + radius * a.cos(), y, z + radius * a.sin())
        })
        .collect();
    tube(&ring, 0.035, 8, "New")
}

/// A bump falling off as a bell: 1 at the centre.
fn bell(r: f64, width: f64) -> f64 {
    (-(r / width).powi(2)).exp()
}

/// A smooth step from 0 at `a` to 1 at `b`.
fn smooth_step(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// A brush tip on a Clay disc: the tip's cyan profile (radius, height,
/// ending on the axis) turned about the vertical.
fn brush_tip(profile: &[(f64, f64)]) -> Result<Mesh> {
    let mut p = vec![(0., -0.02)];
    p.extend(profile.iter().copied());
    merge(vec![
        revolve(
            &[(0., -0.02), (0.58, -0.02), (0.58, -0.14), (0., -0.14)],
            48,
            false,
            CLAY,
        )?,
        revolve(&p, 48, false, "New")?,
    ])
}

/// `mesh` with every face tagged `from` retagged `to`.
fn retagged(mut mesh: Mesh, from: &str, to: &str) -> Mesh {
    for f in &mut mesh.faces {
        if f.material == from {
            f.material = to.into();
        }
    }
    mesh
}

/// An image tile in the symbol plane: a thin Clay square, `half` across
/// half, centred on (cx, cy), set a little behind what sits on it.
fn image_tile(cx: f64, cy: f64, half: f64, tag: &str) -> Result<Mesh> {
    let tile = slab(
        &[
            (cx - half, cy - half),
            (cx + half, cy - half),
            (cx + half, cy + half),
            (cx - half, cy + half),
        ],
        0.06,
        tag,
    )?;
    Ok(deformed(tile, |v| v - DVec3::Z * 0.06))
}

/// The nine edges of a cube of `size` at `c` that the camera sees.
fn visible_cube_edges(c: DVec3, size: f64) -> Vec<(DVec3, DVec3)> {
    let h = size * 0.5;
    let p = |x: f64, y: f64, z: f64| c + DVec3::new(x, y, z) * h;
    vec![
        (p(-1., 1., -1.), p(1., 1., -1.)),
        (p(1., 1., -1.), p(1., 1., 1.)),
        (p(1., 1., 1.), p(-1., 1., 1.)),
        (p(-1., 1., 1.), p(-1., 1., -1.)),
        (p(1., 1., 1.), p(1., -1., 1.)),
        (p(1., 1., -1.), p(1., -1., -1.)),
        (p(-1., 1., 1.), p(-1., -1., 1.)),
        (p(1., -1., 1.), p(-1., -1., 1.)),
        (p(1., -1., 1.), p(1., -1., -1.)),
    ]
}

/// A red ink drop standing at `c`, `size` tall.
fn ink_drop(c: DVec3, size: f64) -> Result<Mesh> {
    let profile: Vec<(f64, f64)> = [
        (0., -0.5),
        (0.26, -0.42),
        (0.36, -0.22),
        (0.3, 0.02),
        (0.14, 0.26),
        (0., 0.5),
    ]
    .iter()
    .map(|&(r, y)| (r * size, y * size))
    .collect();
    Ok(deformed(revolve(&profile, 32, false, "Axis X")?, |v| c + v))
}

/// A square of `tags` stripes across the symbol plane, left to right.
fn stripes(x0: f64, y0: f64, x1: f64, y1: f64, tags: &[&str], depth: f64) -> Result<Vec<Mesh>> {
    let w = (x1 - x0) / tags.len() as f64;
    tags.iter()
        .enumerate()
        .map(|(k, tag)| {
            let a = x0 + w * k as f64;
            slab(&[(a, y0), (a + w, y0), (a + w, y1), (a, y1)], depth, tag)
        })
        .collect()
}

/// A paint stroke in the symbol plane: a red tube through `points`.
fn paint_stroke(points: &[(f64, f64)], radius: f64) -> Result<Mesh> {
    let pts: Vec<DVec3> = points
        .iter()
        .map(|&(x, y)| DVec3::new(x, y, 0.02))
        .collect();
    tube(&through(&pts, 8), radius, 10, "Axis X")
}

/// Points round a circle of `r` about `c` in the picture's plane.
fn circle_points(c: DVec3, r: f64, n: u32) -> Vec<DVec3> {
    (0..=n)
        .map(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / f64::from(n);
            c + flat(r * a.cos(), r * a.sin())
        })
        .collect()
}

/// A flat ribbon `width` wide along `path`, facing the viewer: the
/// polygon strip a frozen curve becomes.
fn ribbon(path: &[DVec3], width: f64, tag: &str) -> Result<Mesh> {
    let view = DVec3::ONE.normalize();
    let mut mesh = Mesh::default();
    for (i, &p) in path.iter().enumerate() {
        let a = path[i.saturating_sub(1)];
        let b = path[(i + 1).min(path.len() - 1)];
        let side = (b - a).cross(view).normalize() * (width * 0.5);
        mesh.vertices.push(p - side);
        mesh.vertices.push(p + side);
    }
    // The side vector keeps one handedness along the path, so one test
    // on the first quad orients them all.
    let p: Vec<DVec3> = [0usize, 2, 1].iter().map(|&k| mesh.vertices[k]).collect();
    let flip = (p[1] - p[0]).cross(p[2] - p[0]).dot(view) < 0.;
    for i in 0..path.len() as u32 - 1 {
        let (a, b) = (2 * i, 2 * i + 2);
        let quad = vec![a, b, b + 1, a + 1];
        let quad = if flip {
            quad.into_iter().rev().collect()
        } else {
            quad
        };
        mesh.faces.push(polygon(quad, tag));
    }
    mesh.validate()?;
    Ok(mesh)
}

/// A padlock standing at `c`: a Clay body and an Ink shackle.
fn padlock(c: DVec3, size: f64) -> Result<Vec<Mesh>> {
    let h = size * 0.5;
    let arc: Vec<DVec3> = (0..=16)
        .map(|k| {
            let a = std::f64::consts::PI * f64::from(k) / 16.;
            c + flat(h * 0.6 * a.cos(), h * 0.4 + h * 0.7 * a.sin())
        })
        .collect();
    Ok(vec![
        block_by(
            c - DVec3::new(h, h * 0.6, h * 0.5),
            c + DVec3::new(h, h * 0.4, h * 0.5),
            "Selected",
        )?,
        tube(&arc, size * 0.09, 10, "Ink")?,
    ])
}

/// A soft-selection patch: a bump whose centre is selected, for the soft
/// and element tools.
fn soft_patch(height: f64) -> Result<Mesh> {
    heightfield(
        32,
        0.55,
        move |x, z| height * 1.4 * bell((x * x + z * z).sqrt(), 0.3),
        |x, z| {
            if (x * x + z * z).sqrt() < 0.14 {
                "Selected"
            } else {
                CLAY
            }
        },
    )
}

/// The cyan cut lines that split a cube's three visible faces in two.
fn cube_cross_lines(c: DVec3, size: f64, tag: &str) -> Result<Vec<Mesh>> {
    let h = size * 0.5 + 0.005;
    let p = |x: f64, y: f64, z: f64| c + DVec3::new(x, y, z) * h;
    [
        (p(-1., 1., 0.), p(1., 1., 0.)),
        (p(0., 1., -1.), p(0., 1., 1.)),
        (p(1., -1., 0.), p(1., 1., 0.)),
        (p(1., 0., -1.), p(1., 0., 1.)),
        (p(-1., 0., 1.), p(1., 0., 1.)),
        (p(0., -1., 1.), p(0., 1., 1.)),
    ]
    .into_iter()
    .map(|(a, b)| tube(&[a, b], 0.03, 8, tag))
    .collect()
}

/// A low, faceted ball: `sides` round and `bands` from pole to pole.
fn faceted_ball(c: DVec3, r: f64, sides: u32, bands: u32, tag: &str) -> Result<Mesh> {
    let profile: Vec<(f64, f64)> = (0..=bands)
        .map(|k| {
            let a = -std::f64::consts::FRAC_PI_2
                + std::f64::consts::PI * f64::from(k) / f64::from(bands);
            (r * a.cos(), r * a.sin())
        })
        .collect();
    Ok(deformed(revolve(&profile, sides, false, tag)?, |v| c + v))
}

/// The UV 0-1 square in the symbol plane: a Clay tile with an Ink rim.
fn uv_square() -> Result<Vec<Mesh>> {
    let h = 0.55;
    Ok(vec![
        image_tile(0., 0., h, CLAY)?,
        bar(-h, -h, h, -h, 0.04, 0.08, "Ink")?,
        bar(h, -h, h, h, 0.04, 0.08, "Ink")?,
        bar(h, h, -h, h, 0.04, 0.08, "Ink")?,
        bar(-h, h, -h, -h, 0.04, 0.08, "Ink")?,
    ])
}

/// A UV island: a pentagon `s` across centred on (cx, cy).
fn island(cx: f64, cy: f64, s: f64, tag: &str) -> Result<Mesh> {
    let pts: Vec<(f64, f64)> = [
        (-0.5, -0.4),
        (0.4, -0.5),
        (0.5, 0.2),
        (0.0, 0.5),
        (-0.5, 0.25),
    ]
    .iter()
    .map(|&(x, y)| (cx + x * s, cy + y * s))
    .collect();
    let m = slab(&pts, 0.1, tag)?;
    Ok(deformed(m, |v| v + DVec3::Z * 0.03))
}

/// A cyan arrow in the symbol plane, raised over the square.
fn uv_arrow(x0: f64, y0: f64, x1: f64, y1: f64) -> Result<Mesh> {
    arrow(
        DVec3::new(x0, y0, 0.1),
        DVec3::new(x1, y1, 0.1),
        0.045,
        "New",
    )
}

/// A dashed line in the symbol plane.
fn uv_dashed(x0: f64, y0: f64, x1: f64, y1: f64, tag: &str) -> Result<Vec<Mesh>> {
    (0..5)
        .map(|k| {
            let (t0, t1) = (f64::from(k * 2) / 9., f64::from(k * 2 + 1) / 9.);
            bar(
                x0 + (x1 - x0) * t0,
                y0 + (y1 - y0) * t0,
                x0 + (x1 - x0) * t1,
                y0 + (y1 - y0) * t1,
                0.04,
                0.14,
                tag,
            )
        })
        .collect()
}

/// A bold Ink cross over (cx, cy) in the symbol plane.
fn uv_cross(cx: f64, cy: f64, s: f64) -> Result<Vec<Mesh>> {
    Ok(vec![
        bar(cx - s, cy - s, cx + s, cy + s, 0.08, 0.3, "Ink")?,
        bar(cx - s, cy + s, cx + s, cy - s, 0.08, 0.3, "Ink")?,
    ])
}

/// A cube with a dashed orange seam down its top-right edge.
fn seam_cube(c: DVec3, size: f64) -> Result<Vec<Mesh>> {
    let h = size * 0.5 + 0.01;
    let mut parts = vec![cube_at(c, size, CLAY)?];
    for k in 0..4 {
        let (t0, t1) = (-1. + 0.5 * f64::from(k), -0.75 + 0.5 * f64::from(k));
        parts.push(tube(
            &[c + DVec3::new(h, h, h * t0), c + DVec3::new(h, h, h * t1)],
            0.045,
            8,
            "Selected",
        )?);
        parts.push(tube(
            &[c + DVec3::new(h, h * -t0, h), c + DVec3::new(h, h * -t1, h)],
            0.045,
            8,
            "Selected",
        )?);
    }
    Ok(parts)
}

/// `parts` on the UV square, in the symbol frame.
fn on_uv(parts: Vec<Mesh>) -> Result<Mesh> {
    let mut all = uv_square()?;
    all.extend(parts);
    symbol(all)
}

/// A luggage tag in the symbol plane: a Clay pentagon with an Ink hole,
/// pointing left, `s` across, at (cx, cy).
fn tag_label(cx: f64, cy: f64, s: f64) -> Result<Vec<Mesh>> {
    let pts: Vec<(f64, f64)> = [
        (-0.5, 0.0),
        (-0.2, -0.3),
        (0.5, -0.3),
        (0.5, 0.3),
        (-0.2, 0.3),
    ]
    .iter()
    .map(|&(x, y)| (cx + x * s, cy + y * s))
    .collect();
    let hole: Vec<(f64, f64)> = (0..16)
        .map(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / 16.;
            (cx - 0.22 * s + 0.07 * s * a.cos(), cy + 0.07 * s * a.sin())
        })
        .collect();
    Ok(vec![
        slab(&pts, 0.08, CLAY)?,
        deformed(slab(&hole, 0.06, "Ink")?, |v| v + DVec3::Z * 0.03),
    ])
}

/// A small cube with its three axis handles: arrows (`move`), rings
/// (`rotate`) or cube-ended bars (`scale`), the set the transform row
/// shares.
fn gizmo(arrows: bool, rings: bool, boxes: bool) -> Result<Vec<Mesh>> {
    let mut parts = vec![cube_at(DVec3::ZERO, 0.26, CLAY)?];
    for (a, tag) in [
        (DVec3::X, "Axis X"),
        (DVec3::Y, "Axis Y"),
        (DVec3::Z, "Axis Z"),
    ] {
        if arrows {
            parts.push(arrow(a * 0.14, a * 0.66, 0.05, tag)?);
        }
        if boxes {
            if !arrows {
                parts.push(tube(&[a * 0.14, a * 0.5], 0.035, 8, tag)?);
            }
            parts.push(block(a * if arrows { 0.38 } else { 0.56 }, 0.13, tag)?);
        }
        if rings {
            let side = a.any_orthonormal_vector();
            let up = a.cross(side);
            let r = if arrows { 0.34 } else { 0.5 };
            let pts: Vec<DVec3> = (0..=48)
                .map(|k| {
                    let t = std::f64::consts::TAU * f64::from(k) / 48.;
                    (side * t.cos() + up * t.sin()) * r
                })
                .collect();
            parts.push(tube(&pts, if arrows { 0.025 } else { 0.04 }, 8, tag)?);
        }
    }
    Ok(parts)
}

/// The transform row's cube with its three axes from the near top
/// corner, as the old flat icons draw them: X red to the right, the
/// depth axis green to the left, up blue. Arrows, or bars ending in
/// boxes for Scale.
fn row_axes(cube: f64, length: f64, boxes: bool) -> Result<Vec<Mesh>> {
    let corner = DVec3::splat(cube * 0.5);
    let mut parts = vec![cube_at(DVec3::ZERO, cube, CLAY)?];
    for (a, tag) in [
        (DVec3::X, "Axis X"),
        (DVec3::Z, "Axis Y"),
        (DVec3::Y, "Axis Z"),
    ] {
        let end = corner + a * length;
        if boxes {
            parts.push(tube(&[corner, end], 0.054, 10, tag)?);
            parts.push(block(end, 0.23, tag)?);
        } else {
            parts.push(arrow(corner, end, 0.054, tag)?);
        }
    }
    parts.push(ball(corner, 0.05, "Ink")?);
    Ok(parts)
}

/// The geometry of a sample, inside the icon box.
/// A square of `n` by `n` tiles on a thin plate, the 1 m box across;
/// `tag_of(i, j)` tags each tile's top (i along X, j along Z).
fn tile_grid(n: usize, tag_of: impl Fn(usize, usize) -> &'static str) -> Result<Mesh> {
    let mut cells = Vec::new();
    for i in 0..n {
        for j in 0..n {
            cells.push((i, j, tag_of(i, j)));
        }
    }
    let mut parts = vec![tagged_box(
        DVec3::new(-0.5, -0.16, -0.5),
        DVec3::new(0.5, -0.08, 0.5),
        CLAY,
        CLAY,
        CLAY,
    )?];
    parts.push(tiles(n, &cells)?);
    merge(parts)
}

/// Raised tiles at `(i, j)` of an `n` by `n` square the 1 m box across,
/// each top tagged; no plate under them.
fn tiles(n: usize, cells: &[(usize, usize, &'static str)]) -> Result<Mesh> {
    let step = 1. / n as f64;
    let gap = 0.035;
    let mut parts = Vec::new();
    for &(i, j, tag) in cells {
        let x = -0.5 + step * i as f64;
        let z = -0.5 + step * j as f64;
        parts.push(tagged_box(
            DVec3::new(x + gap, -0.08, z + gap),
            DVec3::new(x + step - gap, 0.02, z + step - gap),
            tag,
            CLAY,
            CLAY,
        )?);
    }
    merge(parts)
}

/// A cube in three stacked bands (bottom 0, middle 1, top 2), each face
/// tagged by `tag_of(band, outward normal)`: loops round it read as bands.
fn sliced_cube(tag_of: impl Fn(usize, DVec3) -> &'static str) -> Result<Mesh> {
    let h = 0.48;
    let edges = [-h, -0.17, 0.17, h];
    let mut parts = Vec::new();
    for band in 0..3 {
        let gap = 0.015;
        parts.push(box_by_normal(
            DVec3::new(-h, edges[band] + gap, -h),
            DVec3::new(h, edges[band + 1] - gap, h),
            |n| tag_of(band, n),
        )?);
    }
    merge(parts)
}

/// Tiles of an `n` by `n` square, each `(i, j, top tag, lift)`; a lift
/// raises that tile off the level ones.
fn lifted_tiles(n: usize, cells: &[(usize, usize, &'static str, f64)]) -> Result<Mesh> {
    let step = 1. / n as f64;
    let gap = 0.035;
    let mut parts = vec![tagged_box(
        DVec3::new(-0.5, -0.16, -0.5),
        DVec3::new(0.5, -0.08, 0.5),
        CLAY,
        CLAY,
        CLAY,
    )?];
    for &(i, j, tag, lift) in cells {
        let x = -0.5 + step * i as f64;
        let z = -0.5 + step * j as f64;
        parts.push(tagged_box(
            DVec3::new(x + gap, -0.08, z + gap),
            DVec3::new(x + step - gap, 0.02 + lift, z + step - gap),
            tag,
            CLAY,
            CLAY,
        )?);
    }
    merge(parts)
}

/// A small Ink arrow pointing down-left at the picture's middle: "click
/// here", for the tool versions of selection commands.
fn click_arrow() -> Result<Mesh> {
    arrow(flat(0.5, 0.62), flat(0.2, 0.28), 0.045, "Ink")
}

/// A cube with its top face tagged `top`, its visible top corners and
/// edges as balls and tubes tagged `corners` and `edges` (None: left out).
fn marked_cube(top: &'static str, corners: Option<&str>, edges: Option<&str>) -> Result<Mesh> {
    let h = 0.42;
    let mut parts = vec![box_by_normal(
        DVec3::new(-h, -h, -h),
        DVec3::new(h, h, h),
        |n| if n == DVec3::Y { top } else { CLAY },
    )?];
    let y = h + 0.005;
    let ring = [
        DVec3::new(-h, y, -h),
        DVec3::new(h, y, -h),
        DVec3::new(h, y, h),
        DVec3::new(-h, y, h),
        DVec3::new(-h, y, -h),
    ];
    if let Some(tag) = edges {
        parts.push(tube(&ring, 0.04, 10, tag)?);
    }
    if let Some(tag) = corners {
        for &p in &ring[..4] {
            parts.push(ball(p, 0.075, tag)?);
        }
    }
    merge(parts)
}

/// A point on the work plate at (x, z): its ball, tagged.
fn dot(x: f64, z: f64, tag: &str) -> Result<Mesh> {
    ball(DVec3::new(x, 0.03, z), 0.085, tag)
}

/// An edge on the work plate from (x0, z0) to (x1, z1), tagged.
fn wire(a: (f64, f64), b: (f64, f64), tag: &str) -> Result<Mesh> {
    tube(
        &[DVec3::new(a.0, 0.01, a.1), DVec3::new(b.0, 0.01, b.1)],
        0.035,
        10,
        tag,
    )
}

/// An arrow over the work plate from (x0, z0) to (x1, z1).
fn plate_arrow(a: (f64, f64), b: (f64, f64), tag: &str) -> Result<Mesh> {
    arrow(
        DVec3::new(a.0, 0.06, a.1),
        DVec3::new(b.0, 0.06, b.1),
        0.03,
        tag,
    )
}

/// The work plate under a small mesh: a square of 2 by 2 quads drawn as
/// Clay edges and points, with `skip` points left out.
fn wire_quads(skip: &[(i32, i32)]) -> Result<Vec<Mesh>> {
    let s = 0.36;
    let mut parts = vec![plate(0.5)?];
    for k in -1..=1 {
        let t = s * f64::from(k);
        parts.push(wire((-s, t), (s, t), CLAY)?);
        parts.push(wire((t, -s), (t, s), CLAY)?);
    }
    for i in -1..=1 {
        for j in -1..=1 {
            if !skip.contains(&(i, j)) {
                parts.push(dot(s * f64::from(i), s * f64::from(j), CLAY)?);
            }
        }
    }
    Ok(parts)
}

/// A flat face on the work plate, `half` across, tagged.
fn plate_face(cx: f64, cz: f64, half: f64, tag: &str) -> Result<Mesh> {
    tagged_box(
        DVec3::new(cx - half, -0.05, cz - half),
        DVec3::new(cx + half, -0.0, cz + half),
        tag,
        CLAY,
        CLAY,
    )
}

/// A file page in the symbol plane with a coloured band and a cube on it,
/// and a new arrow out to the right: an export.
fn export_page(band: &'static str) -> Result<Mesh> {
    let page = [
        (-0.42, -0.5),
        (0.18, -0.5),
        (0.18, 0.3),
        (-0.04, 0.52),
        (-0.42, 0.52),
    ];
    let mut parts = vec![slab(&page, 0.08, CLAY)?];
    parts.push(slab(
        &[(-0.42, -0.5), (0.18, -0.5), (0.18, -0.26), (-0.42, -0.26)],
        0.1,
        band,
    )?);
    parts.push(deformed(block(DVec3::ZERO, 0.24, CLAY)?, |v| {
        v + DVec3::new(-0.12, 0.08, 0.12)
    }));
    parts.push(arrow(
        DVec3::new(0.08, 0.0, 0.18),
        DVec3::new(0.58, 0.0, 0.18),
        0.06,
        "New",
    )?);
    symbol(parts)
}

/// Cells in a Peeler strip.
const PEELER_CELLS: u32 = 4;
/// Gap between a Peeler strip's cells, as a share of one cell, so the
/// quads read as a grid at 16 px.
const PEELER_GAP: f64 = 0.14;

/// Peeler: a curved strip of selected quads in the top-left corner, laid
/// out below as a straight New row.
fn uv_peeler() -> Result<Mesh> {
    use std::f64::consts::FRAC_PI_2;
    let (cx, cy, r0, r1) = (-0.5, 0.5, 0.18, 0.44);
    let at = |r: f64, a: f64| (cx + r * a.cos(), cy + r * a.sin());
    let n = f64::from(PEELER_CELLS);
    let mut parts = Vec::new();
    for k in 0..PEELER_CELLS {
        let step = FRAC_PI_2 / n;
        let a0 = -FRAC_PI_2 + step * (f64::from(k) + PEELER_GAP * 0.5);
        let a1 = a0 + step * (1. - PEELER_GAP);
        parts.push(slab(
            &[at(r0, a0), at(r1, a0), at(r1, a1), at(r0, a1)],
            0.1,
            "Selected",
        )?);
    }
    let (x0, x1, y0, y1) = (-0.44, 0.44, -0.44, -0.2);
    let w = (x1 - x0) / n;
    for k in 0..PEELER_CELLS {
        let a = x0 + w * (f64::from(k) + PEELER_GAP * 0.5);
        let b = a + w * (1. - PEELER_GAP);
        parts.push(slab(&[(a, y0), (b, y0), (b, y1), (a, y1)], 0.1, "New")?);
    }
    parts.push(uv_arrow(0.1, 0.22, 0.28, -0.08)?);
    on_uv(parts)
}

/// Export UVs: a file page with the UV layout drawn on it in Ink lines,
/// and the new arrow out to the right, as the other exports have.
fn uv_export() -> Result<Mesh> {
    let page = [
        (-0.42, -0.5),
        (0.18, -0.5),
        (0.18, 0.3),
        (-0.04, 0.52),
        (-0.42, 0.52),
    ];
    let mut parts = vec![slab(&page, 0.08, CLAY)?];
    let outline: Vec<(f64, f64)> = [
        (-0.5, -0.4),
        (0.4, -0.5),
        (0.5, 0.2),
        (0.0, 0.5),
        (-0.5, 0.25),
    ]
    .iter()
    .map(|&(x, y)| (-0.13 + x * 0.44, y * 0.44))
    .collect();
    let raise = |v: DVec3| v + DVec3::Z * 0.03;
    for (i, &(xa, ya)) in outline.iter().enumerate() {
        let (xb, yb) = outline[(i + 1) % outline.len()];
        parts.push(deformed(bar(xa, ya, xb, yb, 0.05, 0.08, "Ink")?, raise));
    }
    // One inner edge so it reads as a mesh's layout, not a plain shape.
    let ((xa, ya), (xb, yb)) = (outline[0], outline[2]);
    parts.push(deformed(bar(xa, ya, xb, yb, 0.04, 0.08, "Ink")?, raise));
    parts.push(arrow(
        DVec3::new(0.08, 0.0, 0.18),
        DVec3::new(0.58, 0.0, 0.18),
        0.06,
        "New",
    )?);
    symbol(parts)
}

/// A soft bump like `soft_patch`'s, every quad tagged `tag`.
fn soft_patch_tagged(height: f64, tag: &'static str) -> Result<Mesh> {
    heightfield(
        32,
        0.55,
        move |x, z| height * 1.4 * bell((x * x + z * z).sqrt(), 0.3),
        move |_, _| tag,
    )
}

fn sample_mesh(sample: Sample) -> Result<Mesh> {
    use operandi_core::radial::{RadialParameters, cylinder_geometry, globe_geometry};
    // The UV tab's samples are built in their own functions (split when
    // touched); each answers `None` for samples it doesn't draw.
    for uv_samples in [
        uv_sample_mesh_1,
        uv_sample_mesh_2,
        uv_sample_mesh_3,
        uv_sample_mesh_4,
        uv_sample_mesh_5,
        uv_sample_mesh_6,
    ] {
        if let Some(mesh) = uv_samples(sample)? {
            return Ok(mesh);
        }
    }
    Ok(match sample {
        Sample::Cube => tagged(
            operandi_core::primitive::cube_geometry(DVec3::ZERO, DVec3::ONE)?,
            CLAY,
        ),
        Sample::SelectedFace => {
            let mut mesh = sample_mesh(Sample::Cube)?;
            // The face whose points all sit on top.
            let top = mesh
                .faces
                .iter()
                .position(|f| f.vertices.iter().all(|&v| mesh.vertices[v as usize].y > 0.))
                .ok_or("The cube has no top face")?;
            mesh.faces[top].material = "Selected".into();
            mesh
        }
        Sample::Sphere => tagged(
            globe_geometry(
                DVec3::ZERO,
                RadialParameters {
                    radius: DVec3::splat(0.62),
                    sides: 48,
                    segments: 24,
                },
            )?,
            CLAY,
        ),
        Sample::Cylinder => tagged(
            cylinder_geometry(
                DVec3::ZERO,
                RadialParameters {
                    radius: DVec3::new(0.45, 0.5, 0.45),
                    sides: 48,
                    segments: 1,
                },
            )?,
            CLAY,
        ),
        Sample::EdgeBevel => bevelled_cube(0.4)?,
        Sample::Cone => revolve(&[(0., -0.5), (0.5, -0.5), (0., 0.55)], 48, false, CLAY)?,
        Sample::Torus => {
            let profile: Vec<(f64, f64)> = (0..24)
                .map(|k| {
                    // Round the tube's section from the bottom, outside first.
                    let a =
                        -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * f64::from(k) / 24.;
                    (0.47 + 0.2 * a.cos(), 0.2 * a.sin())
                })
                .collect();
            revolve(&profile, 48, true, CLAY)?
        }
        Sample::Capsule => {
            let (r, half) = (0.34, 0.24);
            let mut profile = vec![(0., -half - r)];
            for k in 1..8 {
                let a = std::f64::consts::FRAC_PI_2 * f64::from(k) / 8.;
                profile.push((r * a.sin(), -half - r * a.cos()));
            }
            for k in 0..=8 {
                let a = std::f64::consts::FRAC_PI_2 * f64::from(k) / 8.;
                profile.push((r * a.cos(), half + r * a.sin()));
            }
            profile.push((0., half + r));
            profile.dedup();
            revolve(&profile, 48, false, CLAY)?
        }
        Sample::Ellipsoid => tagged(
            globe_geometry(
                DVec3::ZERO,
                RadialParameters {
                    radius: DVec3::new(0.62, 0.36, 0.62),
                    sides: 48,
                    segments: 24,
                },
            )?,
            CLAY,
        ),
        Sample::SelectedVertices => {
            let mut parts = vec![sample_mesh(Sample::Cube)?];
            for corner in visible_corners() {
                parts.push(ball(corner, 0.065, "Selected")?);
            }
            merge(parts)?
        }
        Sample::SelectedEdges => {
            let mut parts = vec![sample_mesh(Sample::Cube)?];
            let corners = visible_corners();
            for (i, &a) in corners.iter().enumerate() {
                for &b in &corners[i + 1..] {
                    // Cube edges join corners one axis apart.
                    if ((a - b).abs().element_sum() - 1.).abs() < 1e-9 {
                        parts.push(tube(&[a, b], 0.045, 12, "Selected")?);
                    }
                }
            }
            merge(parts)?
        }
        Sample::Bevel => {
            // The edge-bevel cut turned a quarter about Y: from top/front
            // to top/right. Swapping X and Z mirrors, so windings flip.
            let mut mesh = bevelled_cube(0.4)?;
            for v in &mut mesh.vertices {
                *v = DVec3::new(v.z, v.y, v.x);
            }
            for f in &mut mesh.faces {
                f.vertices.reverse();
            }
            mesh
        }
        Sample::Extrude => merge(vec![
            tagged_box(
                DVec3::new(-0.45, -0.5, -0.45),
                DVec3::new(0.45, 0., 0.45),
                CLAY,
                CLAY,
                CLAY,
            )?,
            tagged_box(
                DVec3::new(-0.45, 0., -0.45),
                DVec3::new(0.45, 0.5, 0.45),
                "Selected",
                "New",
                CLAY,
            )?,
        ])?,
        Sample::Spike => {
            let base = tagged_box(
                DVec3::new(-0.45, -0.5, -0.45),
                DVec3::new(0.45, 0.05, 0.45),
                CLAY,
                CLAY,
                CLAY,
            )?;
            let mut spike = revolve(&[(0., 0.05), (0.636, 0.05), (0., 0.8)], 4, false, "New")?;
            // Turn the four-sided cone so its base matches the box's top.
            for v in &mut spike.vertices {
                let (x, z) = (v.x, v.z);
                let c = std::f64::consts::FRAC_1_SQRT_2;
                *v = DVec3::new(c * (x - z), v.y, c * (x + z));
            }
            // Seen straight down the studio's diagonal a pyramid's point
            // faces the camera and its height vanishes (Jason, 2026-11-20:
            // "a more angled view"). The camera is shared, so the subject
            // tips instead: half way from +Y to the picture's up, so
            // the spike stands up in the picture and its sides show.
            let screen_up =
                (DVec3::Y - DVec3::ONE.normalize() * DVec3::ONE.normalize().y).normalize();
            let tip = glam::DQuat::IDENTITY
                .slerp(glam::DQuat::from_rotation_arc(DVec3::Y, screen_up), 0.5);
            let mut mesh = merge(vec![base, spike])?;
            for v in &mut mesh.vertices {
                *v = tip * *v;
            }
            mesh
        }
        Sample::Curve => {
            let points = [
                DVec3::new(-0.55, -0.45, 0.45),
                DVec3::new(-0.15, 0.4, 0.2),
                DVec3::new(0.15, -0.35, -0.15),
                DVec3::new(0.5, 0.45, -0.5),
            ];
            let mut parts = vec![tube(&through(&points, 16), 0.075, 12, "New")?];
            for p in points {
                parts.push(ball(p, 0.12, CLAY)?);
            }
            merge(parts)?
        }
        Sample::BSpline => {
            let cage = [
                DVec3::new(-0.55, -0.45, 0.45),
                DVec3::new(-0.35, 0.45, 0.35),
                DVec3::new(0.3, 0.45, -0.3),
                DVec3::new(0.5, -0.45, -0.5),
            ];
            let mut parts = vec![
                tube(&bspline(&cage, 16), 0.075, 12, "New")?,
                tube(&cage, 0.03, 8, CLAY)?,
            ];
            for p in cage {
                parts.push(ball(p, 0.1, CLAY)?);
            }
            merge(parts)?
        }
        Sample::Pen => {
            let ring: Vec<DVec3> = [
                (-0.55, 0.1),
                (-0.1, -0.55),
                (0.55, -0.35),
                (0.45, 0.4),
                (-0.2, 0.55),
            ]
            .iter()
            .map(|&(x, z)| DVec3::new(x, -0.05, z))
            .collect();
            let mut plate = Mesh {
                vertices: ring.clone(),
                ..Default::default()
            };
            let up = wound(&plate, (0..ring.len() as u32).collect(), DVec3::Y);
            plate.faces.push(polygon(up, CLAY));
            let mut parts = vec![plate];
            let n = ring.len();
            for i in 0..n - 1 {
                parts.push(tube(&[ring[i], ring[i + 1]], 0.035, 10, CLAY)?);
            }
            // The edge closing the polygon is the newest.
            parts.push(tube(&[ring[n - 1], ring[0]], 0.05, 10, "New")?);
            for p in &ring {
                parts.push(ball(*p, 0.09, CLAY)?);
            }
            // Tipped 15° toward the camera so the flat polygon reads
            // (Jason, 2026-11-20).
            let across = DVec3::new(1., 0., -1.).normalize();
            let tip = glam::DQuat::from_axis_angle(across, 15f64.to_radians());
            let mut mesh = merge(parts)?;
            for v in &mut mesh.vertices {
                *v = tip * *v;
            }
            mesh
        }
        Sample::Tube => {
            let points = [
                DVec3::new(-0.45, -0.45, 0.45),
                DVec3::new(-0.3, 0.3, 0.1),
                DVec3::new(0.25, 0.1, -0.2),
                DVec3::new(0.45, 0.45, -0.45),
            ];
            let mut parts = vec![tube(&through(&points, 16), 0.17, 24, CLAY)?];
            for p in points {
                parts.push(ball(p, 0.1, "New")?);
            }
            merge(parts)?
        }
        Sample::Arc => {
            // Stood up square to the camera: lying flat, the arc is seen
            // edge-on from above.
            let across = DVec3::new(1., 0., -1.).normalize();
            let centre = (across + DVec3::Y) * -0.35;
            let arc: Vec<DVec3> = (0..=6)
                .map(|k| {
                    let a = std::f64::consts::FRAC_PI_2 * f64::from(k) / 6.;
                    centre + (across * a.cos() + DVec3::Y * a.sin()) * 0.85
                })
                .collect();
            let mut parts = Vec::new();
            for w in arc.windows(2) {
                parts.push(tube(w, 0.045, 10, "New")?);
            }
            for p in &arc {
                parts.push(ball(*p, 0.08, "New")?);
            }
            parts.push(ball(centre, 0.07, "Ink")?);
            merge(parts)?
        }
        Sample::Bridge => {
            let block = |x0: f64, x1: f64| {
                tagged_box(
                    DVec3::new(x0, -0.5, -0.3),
                    DVec3::new(x1, 0.3, 0.3),
                    CLAY,
                    CLAY,
                    CLAY,
                )
            };
            merge(vec![
                block(-0.5, -0.15)?,
                block(0.15, 0.5)?,
                tagged_box(
                    DVec3::new(-0.15, -0.05, -0.3),
                    DVec3::new(0.15, 0.3, 0.3),
                    "New",
                    "New",
                    "New",
                )?,
            ])?
        }
        Sample::Thicken => tagged_box(
            DVec3::new(-0.5, -0.12, -0.5),
            DVec3::new(0.5, 0.12, 0.5),
            CLAY,
            "New",
            CLAY,
        )?,
        Sample::SmoothShift => merge(vec![
            tagged_box(
                DVec3::new(-0.5, -0.5, -0.5),
                DVec3::new(0.3, 0.3, 0.3),
                CLAY,
                CLAY,
                CLAY,
            )?,
            box_by_normal(
                DVec3::new(-0.5, 0.3, -0.5),
                DVec3::new(0.3, 0.5, 0.5),
                |n| {
                    if n == DVec3::Y { "Selected" } else { "New" }
                },
            )?,
            box_by_normal(
                DVec3::new(-0.5, -0.5, 0.3),
                DVec3::new(0.3, 0.5, 0.5),
                |n| {
                    if n == DVec3::Z { "Selected" } else { "New" }
                },
            )?,
        ])?,
        Sample::EdgeExtrude => {
            // A triangular ridge along the top right edge (+X, +Y, along Z).
            let o = 0.17;
            let mut ridge = Mesh::default();
            for z in [-0.5, 0.5] {
                ridge.vertices.push(DVec3::new(0.5, 0.5, z));
                ridge.vertices.push(DVec3::new(0.5 - 0.25, 0.5, z));
                ridge.vertices.push(DVec3::new(0.5 + o, 0.5 + o, z));
                ridge.vertices.push(DVec3::new(0.5, 0.5 - 0.25, z));
            }
            // Ends (−Z, +Z) and the two outer slopes.
            ridge.faces.push(polygon(vec![0, 1, 2, 3], "New"));
            ridge.faces.push(polygon(vec![7, 6, 5, 4], "New"));
            ridge.faces.push(polygon(vec![1, 5, 6, 2], "New"));
            ridge.faces.push(polygon(vec![2, 6, 7, 3], "New"));
            merge(vec![sample_mesh(Sample::Cube)?, ridge])?
        }
        Sample::EdgeChamfer => {
            // The edge-bevel cut moved from top/front to the vertical front
            // edge: swap X and Y (a mirror, so windings flip).
            let mut mesh = bevelled_cube(0.4)?;
            for v in &mut mesh.vertices {
                *v = DVec3::new(v.y, v.x, v.z);
            }
            for f in &mut mesh.faces {
                f.vertices.reverse();
            }
            mesh
        }
        Sample::VertexBevel => {
            // The corner nearest the camera, so the cut faces it.
            let corner = DVec3::splat(0.5);
            let (mut mesh, new) = cut_corner(sample_mesh(Sample::Cube)?, corner, 0.4)?;
            let tri = wound(&mesh, new, corner.normalize());
            mesh.faces.push(polygon(tri, "New"));
            mesh
        }
        Sample::VertexExtrude => {
            // The upper right corner, side-on, so the point's length shows.
            let corner = DVec3::new(0.5, 0.5, -0.5);
            let (mut mesh, new) = cut_corner(sample_mesh(Sample::Cube)?, corner, 0.35)?;
            let tri = wound(&mesh, new, corner.normalize());
            mesh.vertices.push(corner + corner.normalize() * 0.18);
            let apex = mesh.vertices.len() as u32 - 1;
            for i in 0..3 {
                mesh.faces
                    .push(polygon(vec![tri[i], tri[(i + 1) % 3], apex], "New"));
            }
            mesh
        }
        Sample::Inset => {
            let mut mesh = sample_mesh(Sample::Cube)?;
            let top = mesh
                .faces
                .iter()
                .position(|f| f.vertices.iter().all(|&v| mesh.vertices[v as usize].y > 0.))
                .ok_or("The cube has no top face")?;
            let outer = mesh.faces[top].vertices.clone();
            let start = mesh.vertices.len() as u32;
            for &v in &outer {
                let p = mesh.vertices[v as usize];
                mesh.vertices.push(DVec3::new(p.x * 0.55, p.y, p.z * 0.55));
            }
            let n = outer.len();
            mesh.faces[top].vertices = (start..start + n as u32).collect();
            mesh.faces[top].material = "Selected".into();
            for i in 0..n {
                let j = (i + 1) % n;
                mesh.faces.push(polygon(
                    vec![outer[i], outer[j], start + j as u32, start + i as u32],
                    CLAY,
                ));
            }
            mesh
        }
        Sample::Triple => {
            let mut parts = vec![sample_mesh(Sample::Cube)?];
            let h = 0.505;
            for (a, b) in [
                (DVec3::new(-h, h, -h), DVec3::new(h, h, h)),
                (DVec3::new(h, h, -h), DVec3::new(h, -h, h)),
                (DVec3::new(-h, h, h), DVec3::new(h, -h, h)),
            ] {
                parts.push(tube(&[a, b], 0.035, 8, "New")?);
            }
            merge(parts)?
        }
        Sample::MeshItem => cube_at(DVec3::ZERO, 0.85, CLAY)?,
        Sample::Scene => merge(vec![
            tagged_box(
                DVec3::new(-0.55, -0.5, -0.55),
                DVec3::new(0.55, -0.4, 0.55),
                CLAY,
                CLAY,
                CLAY,
            )?,
            cube_at(DVec3::new(0., -0.1, 0.), 0.6, CLAY)?,
        ])?,
        Sample::Copy => {
            // Side by side across the picture, the copy a little higher.
            let across = DVec3::new(1., 0., -1.).normalize();
            merge(vec![
                cube_at(across * -0.3 - DVec3::Y * 0.12, 0.48, CLAY)?,
                cube_at(across * 0.3 + DVec3::Y * 0.12, 0.48, "New")?,
            ])?
        }
        Sample::Clone => {
            let across = DVec3::new(1., 0., -1.).normalize();
            let mut parts = Vec::new();
            for (k, top) in [(-1., CLAY), (0., "New"), (1., "New")] {
                parts.push(cube_at(across * k * 0.5, 0.38, top)?);
            }
            merge(parts)?
        }
        Sample::Array => {
            let mut parts = Vec::new();
            for i in -1..=1 {
                for j in -1..=1 {
                    let top = if i == -1 && j == -1 { CLAY } else { "New" };
                    parts.push(cube_at(
                        DVec3::new(f64::from(i) * 0.36, -0.1, f64::from(j) * 0.36),
                        0.24,
                        top,
                    )?);
                }
            }
            merge(parts)?
        }
        Sample::RadialArray => {
            let mut parts = Vec::new();
            for k in 0..6 {
                let a = std::f64::consts::TAU * f64::from(k) / 6.;
                let top = if k == 0 { CLAY } else { "New" };
                parts.push(cube_at(
                    DVec3::new(0.48 * a.cos(), -0.1, 0.48 * a.sin()),
                    0.24,
                    top,
                )?);
            }
            merge(parts)?
        }
        Sample::Dicer => {
            let mut parts = Vec::new();
            for x in [-1., 1.] {
                for z in [-1., 1.] {
                    let c = DVec3::new(x * 0.26, 0., z * 0.26);
                    let h = DVec3::new(0.21, 0.45, 0.21);
                    parts.push(tagged_box(c - h, c + h, CLAY, CLAY, CLAY)?);
                }
            }
            merge(parts)?
        }
        Sample::Julienne => {
            let mut parts = Vec::new();
            for x in [-1., 0., 1.] {
                let c = DVec3::new(x * 0.36, 0., 0.);
                let h = DVec3::new(0.14, 0.45, 0.45);
                parts.push(tagged_box(c - h, c + h, CLAY, CLAY, CLAY)?);
            }
            merge(parts)?
        }
        Sample::Taper => deformed(column(0.4, 0.5, 8)?, |p| {
            let t = p.y + 0.5;
            let s = 1. - 0.6 * t;
            DVec3::new(p.x * s, p.y, p.z * s)
        }),
        Sample::Bulge => deformed(column(0.4, 0.5, 12)?, |p| {
            let t = p.y + 0.5;
            let s = 0.55 + 0.45 * (std::f64::consts::PI * t).sin();
            DVec3::new(p.x * s, p.y, p.z * s)
        }),
        Sample::Flare => deformed(column(0.45, 0.5, 10)?, |p| {
            let t = p.y + 0.5;
            let s = 0.45 + 0.55 * t * t;
            DVec3::new(p.x * s, p.y, p.z * s)
        }),
        Sample::Twist => deformed(column(0.3, 0.5, 16)?, |p| {
            let a = (p.y + 0.5) * std::f64::consts::FRAC_PI_2 * 1.4;
            DVec3::new(
                p.x * a.cos() - p.z * a.sin(),
                p.y,
                p.x * a.sin() + p.z * a.cos(),
            )
        }),
        Sample::Bend => {
            // A bar along its length (the column's Y) bent up a quarter turn
            // in the XY plane.
            let length = 1.4;
            let radius = length / std::f64::consts::FRAC_PI_2;
            // Bent in the picture's plane: X turned to point across it.
            let turn = glam::DQuat::from_rotation_y(std::f64::consts::FRAC_PI_4);
            deformed(column(0.17, length * 0.5, 16)?, |p| {
                let a = (p.y + length * 0.5) / radius;
                let (s, c) = a.sin_cos();
                let centre = DVec3::new(radius * s, radius * (1. - c), 0.);
                let normal = DVec3::new(-s, c, 0.);
                // The column's X becomes the offset across the bar.
                turn * (centre + normal * -p.x + DVec3::new(-0.45, -0.45, p.z))
            })
        }
        Sample::Shear => merge(vec![
            deformed(column(0.32, 0.4, 6)?, |p| {
                let t = p.y + 0.4;
                DVec3::new(p.x - 0.12 + t * 0.32, p.y - 0.08, p.z)
            }),
            arrow(
                DVec3::new(-0.05, 0.45, 0.),
                DVec3::new(0.55, 0.45, 0.),
                0.035,
                "Axis X",
            )?,
        ])?,
        Sample::Text => {
            let bar = tagged_box(
                DVec3::new(-0.45, 0.22, -0.13),
                DVec3::new(0.45, 0.5, 0.13),
                CLAY,
                CLAY,
                CLAY,
            )?;
            let stem = tagged_box(
                DVec3::new(-0.14, -0.5, -0.13),
                DVec3::new(0.14, 0.22, 0.13),
                CLAY,
                CLAY,
                CLAY,
            )?;
            // Turned to face the camera.
            let turn = glam::DQuat::from_rotation_y(std::f64::consts::FRAC_PI_4);
            deformed(merge(vec![bar, stem])?, |p| turn * p)
        }
        Sample::TwistBevel => {
            let base = tagged_box(
                DVec3::new(-0.42, -0.5, -0.42),
                DVec3::new(0.42, -0.05, 0.42),
                CLAY,
                CLAY,
                CLAY,
            )?;
            let path: Vec<DVec3> = (0..=24)
                .map(|k| {
                    let t = f64::from(k) / 24.;
                    let a = t * std::f64::consts::PI * 1.3;
                    DVec3::new(0.22 * t * a.cos(), -0.05 + 0.55 * t, 0.22 * t * a.sin())
                })
                .collect();
            let tip = *path.last().ok_or("empty path")?;
            merge(vec![
                base,
                tube_with(&path, |t| 0.26 * (1. - 0.6 * t), 24, "New")?,
                ball(tip, 0.11, "Selected")?,
            ])?
        }
        Sample::PolyHaul => merge(vec![
            tagged_box(
                DVec3::new(-0.45, -0.5, -0.45),
                DVec3::new(0.45, 0.15, 0.45),
                "Selected",
                CLAY,
                CLAY,
            )?,
            arrow(
                DVec3::new(0., 0.15, 0.),
                DVec3::new(0., 0.62, 0.),
                0.05,
                "New",
            )?,
        ])?,
        Sample::Shift => {
            // The cube without its top and front, and those two faces as
            // plates moved out.
            let mut open = sample_mesh(Sample::Cube)?;
            open.faces.retain(|f| {
                let c: DVec3 = f
                    .vertices
                    .iter()
                    .map(|&v| open.vertices[v as usize])
                    .sum::<DVec3>()
                    / f.vertices.len() as f64;
                c.y < 0.4 && c.z < 0.4
            });
            let plate = |min: DVec3, max: DVec3, out: DVec3| {
                box_by_normal(min, max, move |n| if n == out { "Selected" } else { "New" })
            };
            // Shrunk so the moved-out plates stay inside the picture.
            let shifted = merge(vec![
                open,
                plate(
                    DVec3::new(-0.5, 0.78, -0.5),
                    DVec3::new(0.5, 0.84, 0.5),
                    DVec3::Y,
                )?,
                plate(
                    DVec3::new(-0.5, -0.5, 0.78),
                    DVec3::new(0.5, 0.5, 0.84),
                    DVec3::Z,
                )?,
            ])?;
            deformed(shifted, |v| v * 0.72)
        }
        Sample::ScaleOffset => {
            let frustum = revolve(
                &[(0., -0.5), (0.707, -0.5), (0.4, 0.5), (0., 0.5)],
                4,
                false,
                CLAY,
            )?;
            let c = std::f64::consts::FRAC_1_SQRT_2;
            let mut mesh = deformed(frustum, |v| {
                DVec3::new(c * (v.x - v.z), v.y, c * (v.x + v.z))
            });
            for i in 0..mesh.faces.len() {
                if mesh.faces[i]
                    .vertices
                    .iter()
                    .all(|&v| mesh.vertices[v as usize].y > 0.4)
                {
                    mesh.faces[i].material = "Selected".into();
                }
            }
            mesh
        }
        Sample::ScaleOffsetDetach => {
            let mut parts = vec![tagged_box(
                DVec3::new(-0.45, -0.5, -0.45),
                DVec3::new(0.45, 0.1, 0.45),
                CLAY,
                CLAY,
                CLAY,
            )?];
            let h = 0.24;
            parts.push(box_by_normal(
                DVec3::new(-h, 0.36, -h),
                DVec3::new(h, 0.4, h),
                |n| if n == DVec3::Y { "Selected" } else { CLAY },
            )?);
            for (x, z) in [(-h, -h), (h, -h), (h, h), (-h, h)] {
                parts.push(ball(DVec3::new(x, 0.4, z), 0.07, "New")?);
            }
            merge(parts)?
        }
        Sample::AddLoop => {
            let r = 0.505;
            let square = [
                DVec3::new(-r, 0., -r),
                DVec3::new(r, 0., -r),
                DVec3::new(r, 0., r),
                DVec3::new(-r, 0., r),
                DVec3::new(-r, 0., -r),
            ];
            let mut parts = vec![sample_mesh(Sample::Cube)?];
            for w in square.windows(2) {
                parts.push(tube(w, 0.04, 8, "New")?);
            }
            merge(parts)?
        }
        Sample::AddPoint => merge(vec![
            sample_mesh(Sample::Cube)?,
            ball(DVec3::new(0., 0.5, 0.5), 0.11, "New")?,
        ])?,
        Sample::EdgeExtend => {
            let edge = 0.12;
            merge(vec![
                tagged_box(
                    DVec3::new(-0.5, -0.04, -0.5),
                    DVec3::new(edge, 0.04, 0.5),
                    CLAY,
                    CLAY,
                    CLAY,
                )?,
                tagged_box(
                    DVec3::new(edge, -0.04, -0.5),
                    DVec3::new(0.5, 0.04, 0.5),
                    "New",
                    "New",
                    "New",
                )?,
                tube(
                    &[DVec3::new(edge, 0.05, -0.5), DVec3::new(edge, 0.05, 0.5)],
                    0.04,
                    10,
                    "Selected",
                )?,
            ])?
        }
        Sample::EdgeCrease => {
            let h = 0.505;
            let mut parts = vec![
                sample_mesh(Sample::Cube)?,
                tube(
                    &[DVec3::new(h, -h, h), DVec3::new(h, h, h)],
                    0.05,
                    10,
                    "Selected",
                )?,
            ];
            // Short cyan ticks across the edge.
            let out = DVec3::new(1., 0., 1.).normalize();
            let side = DVec3::new(1., 0., -1.).normalize();
            for y in [-0.25, 0., 0.25] {
                let c = DVec3::new(h, y, h) + out * 0.02;
                parts.push(tube(&[c - side * 0.16, c + side * 0.16], 0.03, 8, "New")?);
            }
            merge(parts)?
        }
        Sample::VertexTear => {
            let corner = DVec3::new(0.5, 0.5, -0.5);
            let cut = 0.4;
            let (mut mesh, new) = cut_corner(sample_mesh(Sample::Cube)?, corner, cut)?;
            let tri = wound(&mesh, new.clone(), corner.normalize());
            mesh.faces.push(polygon(tri, CLAY));
            // The torn-off piece: the corner and its three cut points, lifted.
            let lift = DVec3::new(0., 0.16, 0.) + corner.normalize() * 0.05;
            let mut piece = Mesh::default();
            piece.vertices.push(corner + lift);
            for &i in &new {
                piece.vertices.push(mesh.vertices[i as usize] + lift);
            }
            let base = wound(&piece, vec![1, 2, 3], -corner.normalize());
            piece.faces.push(polygon(base.clone(), "Selected"));
            for i in 0..3 {
                let (a, b) = (base[i], base[(i + 1) % 3]);
                piece.faces.push(polygon(vec![b, a, 0], "Selected"));
            }
            merge(vec![mesh, piece])?
        }
        Sample::Merge => {
            let across = DVec3::new(1., 0., -1.).normalize();
            merge(vec![
                cube_at(-across * 0.27, 0.5, CLAY)?,
                cube_at(across * 0.27, 0.5, CLAY)?,
                deformed(
                    tagged_box(
                        DVec3::new(-0.03, -0.24, -0.24),
                        DVec3::new(0.03, 0.24, 0.24),
                        "New",
                        "New",
                        "New",
                    )?,
                    // Square to `across`: X turned onto it.
                    |v| glam::DQuat::from_rotation_y(std::f64::consts::FRAC_PI_4) * v,
                ),
                arrow(
                    -across * 0.75 + DVec3::Y * 0.45,
                    -across * 0.3 + DVec3::Y * 0.45,
                    0.025,
                    "Ink",
                )?,
                arrow(
                    across * 0.75 + DVec3::Y * 0.45,
                    across * 0.3 + DVec3::Y * 0.45,
                    0.025,
                    "Ink",
                )?,
            ])?
        }
        Sample::Unmerge => {
            let across = DVec3::new(1., 0., -1.).normalize();
            merge(vec![
                cube_at(-across * 0.32 - DVec3::Y * 0.1, 0.45, CLAY)?,
                cube_at(across * 0.32 - DVec3::Y * 0.1, 0.45, CLAY)?,
                arrow(
                    DVec3::Y * 0.42 - across * 0.08,
                    DVec3::Y * 0.42 - across * 0.6,
                    0.025,
                    "Ink",
                )?,
                arrow(
                    DVec3::Y * 0.42 + across * 0.08,
                    DVec3::Y * 0.42 + across * 0.6,
                    0.025,
                    "Ink",
                )?,
            ])?
        }
        Sample::GroundAlign => merge(vec![
            tagged_box(
                DVec3::new(-0.55, -0.5, -0.55),
                DVec3::new(0.55, -0.44, 0.55),
                CLAY,
                CLAY,
                CLAY,
            )?,
            tagged_box(
                DVec3::new(-0.25, -0.44, -0.25),
                DVec3::new(0.25, -0.42, 0.25),
                "New",
                "New",
                "New",
            )?,
            box_by_normal(
                DVec3::new(-0.25, 0.05, -0.25),
                DVec3::new(0.25, 0.55, 0.25),
                |_| "Selected",
            )?,
            arrow(
                DVec3::new(0., 0.02, 0.),
                DVec3::new(0., -0.34, 0.),
                0.035,
                "Ink",
            )?,
        ])?,
        Sample::Mirror => {
            // A step block on −X, its mirror on +X with cyan tops, and the
            // mirror plane between.
            let step = |sign: f64, top: &'static str| -> Result<Mesh> {
                let lo = |x0: f64, x1: f64| (x0.min(x1), x0.max(x1));
                let (a0, a1) = lo(sign * 0.08, sign * 0.5);
                let (b0, b1) = lo(sign * 0.08, sign * 0.28);
                merge(vec![
                    tagged_box(
                        DVec3::new(a0, -0.5, -0.35),
                        DVec3::new(a1, -0.1, 0.35),
                        top,
                        CLAY,
                        CLAY,
                    )?,
                    tagged_box(
                        DVec3::new(b0, -0.1, -0.35),
                        DVec3::new(b1, 0.3, 0.35),
                        top,
                        CLAY,
                        CLAY,
                    )?,
                ])
            };
            // Turned so the mirror plane is square to the picture.
            let turn = glam::DQuat::from_rotation_y(std::f64::consts::FRAC_PI_4);
            let both = merge(vec![
                step(-1., CLAY)?,
                step(1., "New")?,
                tagged_box(
                    DVec3::new(-0.015, -0.55, -0.5),
                    DVec3::new(0.015, 0.45, 0.5),
                    "New",
                    "New",
                    "New",
                )?,
            ])?;
            deformed(both, |v| turn * v)
        }
        Sample::Boolean => merge(vec![
            tagged_box(
                DVec3::new(-0.45, -0.5, -0.45),
                DVec3::new(0.45, 0.2, 0.45),
                CLAY,
                CLAY,
                CLAY,
            )?,
            ball(DVec3::new(0.05, 0.22, 0.05), 0.36, "New")?,
        ])?,
        Sample::SketchExtrude => {
            let path = through(&sweep_points(), 16);
            let mut parts = curve_parts(&path, &[], &[])?;
            parts.push(profile_plate(&path)?);
            merge(parts)?
        }
        Sample::CurveExtrude => {
            let pts = sweep_points();
            let path = through(&pts, 16);
            let mut parts = curve_parts(&path, &pts[1..], &[])?;
            parts.push(profile_plate(&path)?);
            merge(parts)?
        }
        Sample::BezierExtrude => {
            let pts = sweep_points();
            let path = through(&[pts[0], pts[2], pts[3]], 20);
            let tangent = |i: usize| (path[i + 1] - path[i]).normalize() * 0.2;
            let last = path.len() - 2;
            let mut parts = curve_parts(&path, &[pts[3]], &[(pts[3], tangent(last))])?;
            parts.push(profile_plate(&path)?);
            merge(parts)?
        }
        Sample::BsplineExtrude => {
            let pts = sweep_points();
            let path = bspline(&pts, 16);
            let mut parts = curve_parts(&path, &pts[1..], &[])?;
            parts.push(tube(&pts, 0.025, 8, CLAY)?);
            parts.push(profile_plate(&path)?);
            merge(parts)?
        }
        Sample::PenExtrude => {
            let pts = sweep_points();
            let mut parts = curve_parts(&pts, &pts[1..], &[])?;
            parts.push(profile_plate(&pts)?);
            merge(parts)?
        }
        Sample::CurveClone => {
            let pts = clone_points();
            let path = through(&pts, 16);
            let mut parts = curve_parts(&path, &pts, &[])?;
            parts.extend(cubes_along(&path, 4)?);
            merge(parts)?
        }
        Sample::BezierClone => {
            let pts = clone_points();
            let path = through(&[pts[0], pts[2], pts[3]], 20);
            let (a, b) = (path[0], path[path.len() - 1]);
            let ta = (path[1] - path[0]).normalize() * 0.18;
            let tb = (path[path.len() - 1] - path[path.len() - 2]).normalize() * 0.18;
            let mut parts = curve_parts(&path, &[], &[(a, -ta), (b, tb)])?;
            parts.extend(cubes_along(&path, 4)?);
            merge(parts)?
        }
        Sample::BsplineClone => {
            let pts = clone_points();
            let path = bspline(&pts, 16);
            let mut parts = curve_parts(&path, &pts, &[])?;
            parts.push(tube(&pts, 0.025, 8, CLAY)?);
            parts.extend(cubes_along(&path, 4)?);
            merge(parts)?
        }
        Sample::PenClone => {
            let pts = clone_points();
            let mut parts = curve_parts(&pts, &pts, &[])?;
            parts.extend(cubes_along(&pts, 4)?);
            merge(parts)?
        }
        Sample::ScatterClone => {
            let mut parts = vec![tagged_box(
                DVec3::new(-0.55, -0.5, -0.55),
                DVec3::new(0.55, -0.44, 0.55),
                CLAY,
                CLAY,
                CLAY,
            )?];
            for (k, (x, z)) in [
                (-0.3, 0.25),
                (0.05, 0.35),
                (0.3, -0.05),
                (-0.15, -0.2),
                (0.15, -0.38),
            ]
            .into_iter()
            .enumerate()
            {
                parts.push(cube_at(
                    DVec3::new(x, -0.34, z),
                    0.2,
                    if k == 0 { CLAY } else { "New" },
                )?);
            }
            merge(parts)?
        }
        Sample::Chamfer => {
            // The rounded edge turned from top/front to top/right, as Bevel.
            let mesh = rounded_cube(0.42, 4)?;
            let mut mesh = deformed(mesh, |v| DVec3::new(v.z, v.y, v.x));
            for f in &mut mesh.faces {
                f.vertices.reverse();
            }
            mesh
        }
        Sample::EdgeSlide => merge(vec![
            sample_mesh(Sample::Cube)?,
            tube(
                &[DVec3::new(-0.5, 0.505, 0.), DVec3::new(0.5, 0.505, 0.)],
                0.045,
                10,
                "Selected",
            )?,
            two_way(
                DVec3::new(0., 0.56, -0.42),
                DVec3::new(0., 0.56, 0.42),
                0.03,
                "Ink",
            )?,
        ])?,
        Sample::EdgeRelax => {
            let jagged: Vec<DVec3> = (0..=6)
                .map(|k| {
                    let t = f64::from(k) / 6.;
                    let wobble = if k % 2 == 0 { 0.18 } else { -0.18 };
                    DVec3::new(-0.55 + 1.1 * t, -0.15 + wobble, 0.45 - 0.9 * t)
                })
                .collect();
            let smooth: Vec<DVec3> = (0..=24)
                .map(|k| {
                    let t = f64::from(k) / 24.;
                    DVec3::new(-0.55 + 1.1 * t, 0.25 + 0.1 * (t * 6.).sin(), 0.45 - 0.9 * t)
                })
                .collect();
            let mut parts = vec![
                tube(&jagged, 0.03, 8, CLAY)?,
                tube(&smooth, 0.055, 12, "New")?,
            ];
            for p in &jagged {
                parts.push(ball(*p, 0.06, CLAY)?);
            }
            merge(parts)?
        }
        Sample::VertexMerge => {
            let target = DVec3::new(0., 0.5, 0.);
            let mut parts = vec![sample_mesh(Sample::Cube)?, ball(target, 0.13, "New")?];
            for p in [
                DVec3::new(-0.4, 0.5, 0.35),
                DVec3::new(0.35, 0.5, 0.35),
                DVec3::new(0.35, 0.5, -0.4),
            ] {
                parts.push(ball(p, 0.12, "Selected")?);
                parts.push(arrow(
                    p + (target - p) * 0.25,
                    p + (target - p) * 0.7,
                    0.035,
                    "Ink",
                )?);
            }
            merge(parts)?
        }
        Sample::TopologyPen => {
            // Three flat quads along X (clay), then the new quad (cyan)
            // pulled out of the end edge and lifted a little, as if still
            // on the drag; its two new points are the yellow dots.
            let t = 0.06;
            let tile = |x0: f64, x1: f64, z0: f64, z1: f64, y: f64, tag: &str| {
                tagged_box(
                    DVec3::new(x0, y - t, z0),
                    DVec3::new(x1, y + t, z1),
                    tag,
                    tag,
                    tag,
                )
            };
            let (y, y_new) = (-0.1, 0.1);
            merge(vec![
                tile(-0.8, -0.32, -0.62, -0.14, y, CLAY)?,
                tile(-0.29, 0.19, -0.62, -0.14, y, CLAY)?,
                tile(-0.8, -0.32, -0.11, 0.37, y, CLAY)?,
                tile(-0.29, 0.19, -0.11, 0.37, y, CLAY)?,
                tile(0.25, 0.73, -0.11, 0.37, y_new, "New")?,
                ball(DVec3::new(0.73, y_new + t, -0.11), 0.13, "Selected")?,
                ball(DVec3::new(0.73, y_new + t, 0.37), 0.13, "Selected")?,
            ])?
        }
        Sample::VertexWeld => {
            let corner = DVec3::splat(0.5);
            let from = DVec3::new(0.5, 0.5, -0.25);
            merge(vec![
                sample_mesh(Sample::Cube)?,
                ball(from, 0.13, "Selected")?,
                ball(corner, 0.1, "New")?,
                arrow(
                    from + DVec3::Z * 0.15,
                    corner - DVec3::Z * 0.13,
                    0.04,
                    "Ink",
                )?,
            ])?
        }
        Sample::VertexSlide => {
            let h = 0.5;
            merge(vec![
                sample_mesh(Sample::Cube)?,
                ball(DVec3::new(0., h, h), 0.13, "Selected")?,
                two_way(
                    DVec3::new(-0.45, h + 0.14, h + 0.14),
                    DVec3::new(0.45, h + 0.14, h + 0.14),
                    0.04,
                    "Ink",
                )?,
            ])?
        }
        Sample::Detriangulate => {
            let mut parts = vec![sample_mesh(Sample::Cube)?];
            let h = 0.505;
            // Each visible face's diagonal as a fading dashed line.
            for (a, b) in [
                (DVec3::new(-h, h, -h), DVec3::new(h, h, h)),
                (DVec3::new(h, h, -h), DVec3::new(h, -h, h)),
                (DVec3::new(-h, h, h), DVec3::new(h, -h, h)),
            ] {
                for k in [0., 2., 4.] {
                    let (t0, t1) = (k / 6. + 0.05, (k + 1.) / 6. + 0.05);
                    parts.push(tube(&[a.lerp(b, t0), a.lerp(b, t1)], 0.025, 8, "Ink")?);
                }
            }
            merge(parts)?
        }
        Sample::LinkIndependent => {
            // Broken: the two links apart along the chain's line.
            merge(vec![
                chain_link((-0.5, -0.3), (1., 0.55), 0.95, 0.56, 0.)?,
                chain_link((0.5, 0.3), (1., 0.55), 0.95, 0.56, 0.)?,
            ])?
        }
        Sample::LinkCopy => merge(vec![
            chain_link((-0.29, -0.29), (1., 1.), 1.15, 0.62, 0.)?,
            chain_link((0.29, 0.29), (1., 1.), 1.15, 0.62, 70.)?,
        ])?,
        Sample::LinkProportional => merge(vec![
            chain_link((-0.27, -0.27), (1., 1.), 1.35, 0.74, 0.)?,
            chain_link((0.16, 0.16), (1., 1.), 0.62, 0.36, 70.)?,
        ])?,
        Sample::LinkRelative => {
            let mut parts = vec![
                chain_link((-0.1, -0.4), (1., 1.), 1.0, 0.56, 0.)?,
                chain_link((0.41, 0.11), (1., 1.), 1.0, 0.56, 70.)?,
            ];
            // The plus, new geometry, in the free top-left corner.
            let (right, up) = screen_axes();
            let c = right * -0.52 + up * 0.46;
            let arm = 0.27;
            parts.push(tube(&[c - right * arm, c + right * arm], 0.09, 12, "New")?);
            parts.push(tube(&[c - up * arm, c + up * arm], 0.09, 12, "New")?);
            merge(parts)?
        }
        Sample::Symmetrize => {
            // A round body cut at X = 0: the kept +X half Clay, the mirrored
            // −X half cyan, and the welded seam ring selected. (Mirror shows
            // two separate copies and a plane; this shows one welded whole.)
            let mut body = operandi_core::radial::globe_geometry(
                DVec3::ZERO,
                operandi_core::radial::RadialParameters {
                    radius: DVec3::new(0.5, 0.58, 0.5),
                    sides: 48,
                    segments: 24,
                },
            )?;
            for i in 0..body.faces.len() {
                let x: f64 = body.faces[i]
                    .vertices
                    .iter()
                    .map(|&v| body.vertices[v as usize].x)
                    .sum();
                body.faces[i].material = if x >= 0. { CLAY } else { "New" }.into();
            }
            let ring: Vec<DVec3> = (0..=48)
                .map(|k| {
                    let a = std::f64::consts::TAU * f64::from(k) / 48.;
                    DVec3::new(0., 0.585 * a.sin(), 0.505 * a.cos())
                })
                .collect();
            // Turned most of the way to put the cut square to the picture,
            // so both halves show and the seam reads as a narrow ring.
            let turn = glam::DQuat::from_rotation_y(35f64.to_radians());
            let all = merge(vec![body, tube(&ring, 0.035, 10, "Selected")?])?;
            deformed(all, |v| turn * v)
        }
        Sample::FixBlackDots => {
            let ring: Vec<DVec3> = (0..=32)
                .map(|k| {
                    let a = std::f64::consts::TAU * f64::from(k) / 32.;
                    DVec3::new(0.3 * a.cos(), -0.02, 0.3 * a.sin())
                })
                .collect();
            tipped(
                merge(vec![
                    plate(0.55)?,
                    ball(DVec3::new(0., -0.08, 0.), 0.14, "Ink")?,
                    tube(&ring, 0.045, 10, "New")?,
                ])?,
                25.,
            )
        }
        Sample::EdgeZip => {
            let line = |z: f64, tag: &str, r: f64| {
                tube(
                    &[DVec3::new(-0.5, -0.03, z), DVec3::new(0.5, -0.03, z)],
                    r,
                    10,
                    tag,
                )
            };
            let mut parts = vec![
                plate(0.55)?,
                line(0., "Selected", 0.045)?,
                line(0.38, CLAY, 0.03)?,
                line(-0.38, CLAY, 0.03)?,
            ];
            for x in [-0.25, 0.25] {
                for side in [1., -1.] {
                    parts.push(arrow(
                        DVec3::new(x, 0.05, 0.36 * side),
                        DVec3::new(x, 0.05, 0.08 * side),
                        0.045,
                        "New",
                    )?);
                }
            }
            tipped(merge(parts)?, 25.)
        }
        Sample::DiagonalRedirect => {
            let mut parts = vec![plate(0.55)?];
            // Two diagonal cells of a 2x2 grid selected, meeting at the centre.
            for (x0, z0) in [(-0.5, -0.5), (0., 0.)] {
                parts.push(box_by_normal(
                    DVec3::new(x0 + 0.02, -0.05, z0 + 0.02),
                    DVec3::new(x0 + 0.48, -0.03, z0 + 0.48),
                    |n| if n == DVec3::Y { "Selected" } else { CLAY },
                )?);
            }
            for t in [-0.5, 0., 0.5] {
                parts.push(tube(
                    &[DVec3::new(t, -0.02, -0.5), DVec3::new(t, -0.02, 0.5)],
                    0.02,
                    8,
                    CLAY,
                )?);
                parts.push(tube(
                    &[DVec3::new(-0.5, -0.02, t), DVec3::new(0.5, -0.02, t)],
                    0.02,
                    8,
                    CLAY,
                )?);
            }
            parts.push(tube(
                &[DVec3::new(-0.5, 0., 0.5), DVec3::new(0.5, 0., -0.5)],
                0.045,
                10,
                "New",
            )?);
            tipped(merge(parts)?, 25.)
        }
        Sample::Contour => {
            let ring: Vec<DVec3> = (0..=48)
                .map(|k| {
                    let a = std::f64::consts::TAU * f64::from(k) / 48.;
                    let p = DVec3::new(0.53 * a.cos(), 0., 0.53 * a.sin());
                    glam::DQuat::from_axis_angle(DVec3::new(1., 0., -1.).normalize(), -0.45) * p
                })
                .collect();
            merge(vec![
                ball(DVec3::ZERO, 0.5, CLAY)?,
                tube(&ring, 0.045, 10, "New")?,
            ])?
        }
        Sample::MeshPaint => {
            let mut parts = vec![plate(0.55)?];
            for (x, z) in [
                (-0.18, 0.12),
                (0.12, 0.2),
                (0.15, -0.15),
                (-0.12, -0.18),
                (0., 0.),
            ] {
                parts.push(ball(DVec3::new(x, 0.02, z), 0.1, "New")?);
            }
            let ring: Vec<DVec3> = (0..=40)
                .map(|k| {
                    let a = std::f64::consts::TAU * f64::from(k) / 40.;
                    DVec3::new(0.38 * a.cos(), -0.02, 0.38 * a.sin())
                })
                .collect();
            parts.push(tube(&ring, 0.03, 8, "Selected")?);
            tipped(merge(parts)?, 25.)
        }
        Sample::MeshPaintInstance => {
            let source = DVec3::new(-0.15, 0.45, -0.15);
            let mut parts = vec![plate(0.55)?, ball(source, 0.13, "Selected")?];
            for (x, z) in [(-0.25, 0.25), (0.2, 0.2), (0.25, -0.25)] {
                let p = DVec3::new(x, 0.02, z);
                parts.push(ball(p, 0.1, "New")?);
                // A dashed link from the source: instances, not copies.
                for k in [0., 2., 4.] {
                    let (t0, t1) = (0.15 + k * 0.12, 0.15 + (k + 1.) * 0.12);
                    parts.push(tube(
                        &[source.lerp(p, t0), source.lerp(p, t1)],
                        0.018,
                        6,
                        "Ink",
                    )?);
                }
            }
            tipped(merge(parts)?, 25.)
        }
        Sample::ReplicaClone => styled(Sample::Clone, CopyStyle::Replica)?,
        Sample::CurveReplica => styled(Sample::CurveClone, CopyStyle::Replica)?,
        Sample::BezierReplica => styled(Sample::BezierClone, CopyStyle::Replica)?,
        Sample::BsplineReplica => styled(Sample::BsplineClone, CopyStyle::Replica)?,
        Sample::PenReplicate => styled(Sample::PenClone, CopyStyle::Replica)?,
        Sample::ReplicaScatter => styled(Sample::ScatterClone, CopyStyle::Replica)?,
        Sample::ReplicaArray => styled(Sample::Array, CopyStyle::Replica)?,
        Sample::ReplicaRadialArray => styled(Sample::RadialArray, CopyStyle::Replica)?,
        Sample::ReplicaMirror => styled(Sample::Mirror, CopyStyle::Replica)?,
        Sample::MeshPaintReplica => styled(Sample::MeshPaint, CopyStyle::Replica)?,
        Sample::InstanceClone => styled(Sample::Clone, CopyStyle::Instance)?,
        Sample::CurveInstance => styled(Sample::CurveClone, CopyStyle::Instance)?,
        Sample::BezierInstance => styled(Sample::BezierClone, CopyStyle::Instance)?,
        Sample::BsplineInstance => styled(Sample::BsplineClone, CopyStyle::Instance)?,
        Sample::PenInstance => styled(Sample::PenClone, CopyStyle::Instance)?,
        Sample::InstanceScatter => styled(Sample::ScatterClone, CopyStyle::Instance)?,
        Sample::InstanceArray => styled(Sample::Array, CopyStyle::Instance)?,
        Sample::InstanceRadialArray => styled(Sample::RadialArray, CopyStyle::Instance)?,
        Sample::InstanceMirror => styled(Sample::Mirror, CopyStyle::Instance)?,
        Sample::VertexNormalTools => {
            let mut parts = vec![ball(DVec3::ZERO, 0.42, CLAY)?];
            for d in [
                DVec3::new(0., 1., 0.),
                DVec3::new(1., 0.4, 0.3),
                DVec3::new(0.3, 0.4, 1.),
                DVec3::new(0.8, -0.5, 0.8),
                DVec3::new(-0.6, 0.6, 0.6),
            ] {
                let d = d.normalize();
                parts.push(arrow(d * 0.42, d * 0.85, 0.045, "New")?);
            }
            merge(parts)?
        }
        Sample::RecalculateNormals => {
            let mut parts = vec![cube_at(DVec3::new(0., -0.12, 0.), 0.62, CLAY)?];
            let c = DVec3::new(0., -0.12, 0.);
            for d in [DVec3::Y, DVec3::X, DVec3::Z] {
                parts.push(arrow(c + d * 0.31, c + d * 0.85, 0.05, "New")?);
            }
            merge(parts)?
        }
        Sample::HardenNormals => {
            let h = 0.32;
            let c = DVec3::new(-0.1, -0.1, -0.1);
            let mut parts = vec![
                cube_at(c, 0.64, CLAY)?,
                tube(
                    &[c + DVec3::new(h, -h, h), c + DVec3::new(h, h, h)],
                    0.04,
                    10,
                    "Selected",
                )?,
            ];
            // At the edge's middle, each face's own normal: split, not shared.
            let mid = c + DVec3::new(h, 0., h);
            parts.push(arrow(
                mid + DVec3::X * 0.02,
                mid + DVec3::X * 0.6,
                0.045,
                "New",
            )?);
            parts.push(arrow(
                mid + DVec3::Z * 0.02,
                mid + DVec3::Z * 0.6,
                0.045,
                "New",
            )?);
            merge(parts)?
        }
        Sample::SoftenNormals => {
            let mesh = rounded_cube(0.42, 5)?;
            let mut mesh = deformed(mesh, |v| v * 0.7 - DVec3::splat(0.08));
            for f in &mut mesh.faces {
                if f.material == "New" {
                    f.material = CLAY.into();
                }
            }
            // One shared normal across the rounded top-front edge.
            let d = DVec3::new(0., 1., 1.).normalize();
            let from = DVec3::new(0., 0.35, 0.35) * 0.7 - DVec3::splat(0.08) + d * 0.08;
            merge(vec![mesh, arrow(from, from + d * 0.62, 0.05, "New")?])?
        }
        Sample::SelectHardEdges => {
            let h = 0.505;
            let mut parts = vec![sample_mesh(Sample::Cube)?];
            for (a, b) in [
                (DVec3::new(h, -h, h), DVec3::new(h, h, h)),
                (DVec3::new(-h, h, h), DVec3::new(h, h, h)),
                (DVec3::new(h, h, -h), DVec3::new(h, h, h)),
            ] {
                parts.push(tube(&[a, b], 0.05, 10, "Selected")?);
            }
            merge(parts)?
        }
        Sample::TransferNormals => {
            let src = DVec3::new(-0.3, 0.25, -0.3);
            let mut parts = vec![ball(src, 0.28, CLAY)?, plate(0.5)?];
            for (x, z) in [(-0.15, 0.3), (0.2, 0.2), (0.3, -0.15)] {
                let p = DVec3::new(x, -0.05, z);
                let d = (p - src).normalize();
                parts.push(arrow(
                    p,
                    p + (d + DVec3::Y).normalize() * 0.45,
                    0.04,
                    "New",
                )?);
            }
            parts.push(arrow(
                src + DVec3::new(0.25, -0.05, 0.25),
                DVec3::new(0.1, 0.12, 0.1),
                0.025,
                "Ink",
            )?);
            merge(parts)?
        }
        Sample::SpinVertexIndices => {
            let mut parts = vec![box_by_normal(
                DVec3::new(-0.45, -0.12, -0.45),
                DVec3::new(0.45, -0.04, 0.45),
                |n| if n == DVec3::Y { "Selected" } else { CLAY },
            )?];
            for (x, z) in [(-0.45, -0.45), (0.45, -0.45), (0.45, 0.45), (-0.45, 0.45)] {
                parts.push(ball(DVec3::new(x, -0.04, z), 0.07, "Ink")?);
            }
            let arc: Vec<DVec3> = (0..=24)
                .map(|k| {
                    let a = std::f64::consts::TAU * 0.75 * f64::from(k) / 24.;
                    DVec3::new(0.26 * a.cos(), 0.05, 0.26 * a.sin())
                })
                .collect();
            let n = arc.len();
            parts.push(tube(&arc[..n - 2], 0.04, 10, "New")?);
            parts.push(arrow(
                arc[n - 3],
                arc[n - 1] + (arc[n - 1] - arc[n - 3]),
                0.04,
                "New",
            )?);
            tipped(merge(parts)?, 25.)
        }
        Sample::Guides => {
            let mut parts = vec![plate(0.55)?];
            for (a, b) in [
                (DVec3::new(-0.6, 0., 0.15), DVec3::new(0.6, 0., 0.15)),
                (DVec3::new(-0.2, 0., -0.6), DVec3::new(-0.2, 0., 0.6)),
            ] {
                parts.push(tube(&[a, b], 0.03, 8, "New")?);
            }
            parts.push(ball(DVec3::new(0.25, 0., 0.15), 0.08, "Selected")?);
            tipped(merge(parts)?, 25.)
        }
        Sample::TimelineClock => {
            let mut face = revolve(
                &[(0., -0.06), (0.55, -0.06), (0.55, 0.06), (0., 0.06)],
                48,
                false,
                CLAY,
            )?;
            // Turn the disc's axis (Y) out of the symbol plane (Z).
            let lay = glam::DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2);
            face = deformed(face, |v| lay * v);
            let mut hands = vec![
                bar(0., 0., 0., 0.38, 0.07, 0.04, "Ink")?,
                bar(0., 0., 0.27, -0.12, 0.07, 0.04, "Ink")?,
            ];
            for h in &mut hands {
                for v in &mut h.vertices {
                    v.z += 0.08;
                }
            }
            let mut parts = vec![face];
            parts.extend(hands);
            symbol(parts)?
        }
        Sample::FirstFrame => symbol(vec![
            bar(-0.4, -0.38, -0.4, 0.38, 0.14, 0.14, CLAY)?,
            pointer(0.08, 0., 0.7, -1., CLAY)?,
        ])?,
        Sample::LastFrame => symbol(vec![
            bar(0.4, -0.38, 0.4, 0.38, 0.14, 0.14, CLAY)?,
            pointer(-0.08, 0., 0.7, 1., CLAY)?,
        ])?,
        Sample::PreviousFrame => symbol(vec![
            frame_tile(0.33, 0., 0.16, 0.32)?,
            pointer(-0.2, 0., 0.55, -1., CLAY)?,
        ])?,
        Sample::NextFrame => symbol(vec![
            frame_tile(-0.33, 0., 0.16, 0.32)?,
            pointer(0.2, 0., 0.55, 1., CLAY)?,
        ])?,
        Sample::Play => symbol(vec![pointer(0.05, 0., 0.9, 1., CLAY)?])?,
        Sample::Stop => symbol(vec![slab(
            &[(-0.36, -0.36), (0.36, -0.36), (0.36, 0.36), (-0.36, 0.36)],
            0.14,
            CLAY,
        )?])?,
        Sample::PreviousKey => symbol(vec![
            pointer(-0.25, 0., 0.5, -1., CLAY)?,
            key(0.25, 0., 0.55)?,
        ])?,
        Sample::NextKey => symbol(vec![
            key(-0.25, 0., 0.55)?,
            pointer(0.25, 0., 0.5, 1., CLAY)?,
        ])?,
        Sample::FirstKey => symbol(vec![
            bar(-0.4, -0.36, -0.4, 0.36, 0.14, 0.14, CLAY)?,
            key(0.12, 0., 0.62)?,
        ])?,
        Sample::LastKey => symbol(vec![
            key(-0.12, 0., 0.62)?,
            bar(0.4, -0.36, 0.4, 0.36, 0.14, 0.14, CLAY)?,
        ])?,
        Sample::KeyChannels => {
            let mut parts = Vec::new();
            for y in [-0.3, 0., 0.3] {
                parts.push(bar(-0.5, y, 0.5, y, 0.07, 0.06, CLAY)?);
            }
            parts.push(key(0.1, 0., 0.5)?);
            symbol(parts)?
        }
        Sample::KeyItems => merge(vec![
            cube_at(DVec3::new(0., -0.22, 0.), 0.56, CLAY)?,
            deformed(key(0., 0., 0.5)?, |v| {
                symbol_frame() * v + DVec3::new(0., 0.36, 0.)
            }),
        ])?,
        Sample::InsertFrame => symbol(vec![
            frame_tile(0., 0., 0.38, 0.45)?,
            bar(-0.28, 0., 0.28, 0., 0.13, 0.14, "New")?,
            bar(0., -0.28, 0., 0.28, 0.13, 0.14, "New")?,
        ])?,
        Sample::RemoveFrame => symbol(vec![
            frame_tile(0., 0., 0.38, 0.45)?,
            bar(-0.28, 0., 0.28, 0., 0.13, 0.14, "Ink")?,
        ])?,
        Sample::ApplyKeys => symbol(vec![
            key(-0.2, 0.12, 0.5)?,
            bar(0.0, -0.2, 0.15, -0.38, 0.12, 0.14, "New")?,
            bar(0.13, -0.37, 0.48, 0.1, 0.12, 0.14, "New")?,
        ])?,
        Sample::DiscardKeys => symbol(vec![
            key(-0.2, 0.12, 0.5)?,
            bar(0.06, -0.42, 0.44, -0.04, 0.12, 0.14, "Ink")?,
            bar(0.06, -0.04, 0.44, -0.42, 0.12, 0.14, "Ink")?,
        ])?,
        Sample::AutoKey => {
            let arc: Vec<DVec3> = (0..=30)
                .map(|k| {
                    let a = 0.4 + std::f64::consts::TAU * 0.78 * f64::from(k) / 30.;
                    DVec3::new(0.45 * a.cos(), 0.45 * a.sin(), 0.)
                })
                .collect();
            let n = arc.len();
            symbol(vec![
                key(0., 0., 0.42)?,
                tube(&arc[..n - 2], 0.045, 10, CLAY)?,
                arrow(
                    arc[n - 3],
                    arc[n - 1] + (arc[n - 1] - arc[n - 3]),
                    0.045,
                    CLAY,
                )?,
            ])?
        }
        Sample::GraphEditor => symbol(vec![
            frame_tile(0., 0., 0.55, 0.45)?,
            graph_curve(-0.45, 0.45, s_curve, 0.04, "Ink")?,
            key(-0.45, s_curve(-0.45), 0.2)?,
            key(0., s_curve(0.), 0.2)?,
            key(0.45, s_curve(0.45), 0.2)?,
        ])?,
        Sample::KeyKeepingShape => symbol(vec![
            graph_curve(-0.55, 0.55, s_curve, 0.045, "Ink")?,
            key(-0.55, s_curve(-0.55), 0.2)?,
            key(0.55, s_curve(0.55), 0.2)?,
            deformed(key(0.18, s_curve(0.18), 0.32)?, |v| v + DVec3::Z * 0.06),
        ])?,
        Sample::BreakTangents => {
            let mut parts = vec![graph_curve(
                -0.55,
                0.55,
                |x| -0.3 * x * x * 2.,
                0.035,
                "Ink",
            )?];
            parts.extend(key_handles(0., 0., 2.4, 0.35, 0.5)?);
            symbol(parts)?
        }
        Sample::UnifyTangents => {
            let mut parts = vec![graph_curve(-0.55, 0.55, |x| 0.35 * x, 0.035, "Ink")?];
            parts.extend(key_handles(0., 0., std::f64::consts::PI + 0.3, 0.3, 0.5)?);
            symbol(parts)?
        }
        Sample::PreBehaviour | Sample::PostBehaviour => {
            // The curve between its keys, dark; its repeat outside them,
            // grey; a cyan arrow pointing the way the repeat runs.
            let post = sample == Sample::PostBehaviour;
            let side = if post { 1. } else { -1. };
            let wave = |x: f64| 0.22 * (x * 7.).sin() - 0.1;
            let (main, rep) = if post {
                ((-0.55, 0.), (0., 0.55))
            } else {
                ((0., 0.55), (-0.55, 0.))
            };
            symbol(vec![
                graph_curve(main.0, main.1, wave, 0.045, "Ink")?,
                graph_curve(rep.0, rep.1, wave, 0.03, CLAY)?,
                bar(0., -0.42, 0., 0.42, 0.04, 0.05, CLAY)?,
                arrow(
                    DVec3::new(side * 0.08, 0.38, 0.08),
                    DVec3::new(side * 0.55, 0.38, 0.08),
                    0.04,
                    "New",
                )?,
            ])?
        }
        Sample::CycleCurve => {
            let arc: Vec<DVec3> = (0..=24)
                .map(|k| {
                    let a = 0.6 + std::f64::consts::TAU * 0.75 * f64::from(k) / 24.;
                    DVec3::new(0.3 * a.cos(), 0.3 * a.sin() + 0.12, 0.08)
                })
                .collect();
            let n = arc.len();
            symbol(vec![
                graph_curve(-0.55, 0.55, |x| 0.18 * (x * 8.).sin() - 0.3, 0.04, "Ink")?,
                tube(&arc[..n - 2], 0.04, 10, "New")?,
                arrow(
                    arc[n - 3],
                    arc[n - 1] + (arc[n - 1] - arc[n - 3]),
                    0.04,
                    "New",
                )?,
            ])?
        }
        Sample::ShadowCopy => symbol(vec![
            graph_curve(-0.5, 0.5, |x| s_curve(x) - 0.18, 0.05, CLAY)?,
            graph_curve(-0.5, 0.5, |x| s_curve(x) + 0.12, 0.04, "Ink")?,
        ])?,
        Sample::ShadowSwap => symbol(vec![
            graph_curve(-0.55, 0.3, |x| s_curve(x) - 0.2, 0.05, CLAY)?,
            graph_curve(-0.55, 0.3, |x| s_curve(x) + 0.12, 0.04, "Ink")?,
            two_way(
                DVec3::new(0.45, -0.35, 0.08),
                DVec3::new(0.45, 0.4, 0.08),
                0.035,
                "New",
            )?,
        ])?,
        Sample::Normalised => symbol(vec![
            bar(-0.55, 0.35, 0.55, 0.35, 0.05, 0.05, "New")?,
            bar(-0.55, -0.35, 0.55, -0.35, 0.05, 0.05, "New")?,
            graph_curve(-0.5, 0.5, |x| 0.3 * (x * 6.).sin(), 0.04, "Ink")?,
        ])?,
        Sample::Stacked => {
            let mut parts = Vec::new();
            for y in [-0.36, 0., 0.36] {
                parts.push(graph_curve(
                    -0.5,
                    0.5,
                    move |x| y + 0.1 * (x * 6. + y * 5.).sin(),
                    0.04,
                    "Ink",
                )?);
            }
            symbol(parts)?
        }
        Sample::IsolateCurve => symbol(vec![
            graph_curve(-0.5, 0.5, |x| 0.3 * (x * 4.).sin() + 0.15, 0.025, CLAY)?,
            graph_curve(-0.5, 0.5, |x| -0.25 * (x * 3.).cos(), 0.025, CLAY)?,
            graph_curve(-0.5, 0.5, s_curve, 0.055, "New")?,
        ])?,
        Sample::Velocity => {
            let x = -0.05;
            let slope = (s_curve(x + 0.01) - s_curve(x - 0.01)) / 0.02;
            let d = DVec3::new(1., slope, 0.).normalize();
            let p = DVec3::new(x, s_curve(x), 0.1);
            symbol(vec![
                graph_curve(-0.55, 0.55, s_curve, 0.04, "Ink")?,
                arrow(p, p + d * 0.55, 0.045, "New")?,
            ])?
        }
        Sample::LinkRelated => {
            let mut parts = vec![key(-0.32, -0.12, 0.34)?, key(0.32, 0.12, 0.34)?];
            for k in [0., 2., 4.] {
                let a = DVec3::new(-0.32, -0.12, 0.08);
                let b = DVec3::new(0.32, 0.12, 0.08);
                let (t0, t1) = (0.22 + k * 0.1, 0.22 + (k + 1.) * 0.1);
                parts.push(tube(&[a.lerp(b, t0), a.lerp(b, t1)], 0.035, 8, "Ink")?);
            }
            symbol(parts)?
        }
        Sample::BoxScale => {
            let (w, h) = (0.42, 0.3);
            let mut parts = vec![
                graph_curve(-0.3, 0.3, |x| 0.18 * (x * 6.).sin(), 0.035, "Ink")?,
                key(-0.3, 0.18 * (-1.8f64).sin(), 0.18)?,
                key(0.3, 0.18 * (1.8f64).sin(), 0.18)?,
            ];
            for (a, b) in [
                ((-w, -h), (w, -h)),
                ((w, -h), (w, h)),
                ((w, h), (-w, h)),
                ((-w, h), (-w, -h)),
            ] {
                parts.push(bar(a.0, a.1, b.0, b.1, 0.035, 0.04, "Selected")?);
            }
            for (x, y) in [(-w, -h), (w, -h), (w, h), (-w, h)] {
                parts.push(slab(
                    &[
                        (x - 0.07, y - 0.07),
                        (x + 0.07, y - 0.07),
                        (x + 0.07, y + 0.07),
                        (x - 0.07, y + 0.07),
                    ],
                    0.1,
                    "Selected",
                )?);
            }
            symbol(parts)?
        }
        Sample::Retime => symbol(vec![
            graph_curve(-0.5, 0.5, |x| 0.2 * (x * 4.).sin() + 0.15, 0.035, "Ink")?,
            key(-0.5, 0.2 * (-2f64).sin() + 0.15, 0.2)?,
            key(0.5, 0.2 * (2f64).sin() + 0.15, 0.2)?,
            two_way(
                DVec3::new(-0.52, -0.3, 0.06),
                DVec3::new(0.52, -0.3, 0.06),
                0.04,
                "New",
            )?,
        ])?,
        Sample::CurveSpeed => {
            let arc: Vec<DVec3> = (0..=24)
                .map(|k| {
                    let a = std::f64::consts::PI * f64::from(k) / 24.;
                    DVec3::new(0.5 * a.cos(), 0.5 * a.sin() - 0.2, 0.)
                })
                .collect();
            let tip = DVec3::new(0.28, 0.2, 0.06);
            let hub = DVec3::new(0., -0.2, 0.06);
            symbol(vec![
                tube(&arc, 0.05, 10, CLAY)?,
                tube(&[hub, tip], 0.04, 8, "Ink")?,
                ball(tip, 0.07, "New")?,
                ball(hub, 0.08, "Ink")?,
            ])?
        }
        Sample::InSlope | Sample::OutSlope => {
            let out = sample == Sample::OutSlope;
            let wave = |x: f64| 0.12 * x - 0.25 * x * x;
            let (sel, other) = if out {
                (0.35, std::f64::consts::PI + 0.35)
            } else {
                (std::f64::consts::PI + 0.35, 0.35)
            };
            let mut parts = vec![
                graph_curve(-0.55, 0.55, wave, 0.035, "Ink")?,
                key(0., 0., 0.3)?,
            ];
            let len = 0.5;
            let s_end = DVec3::new(len * sel.cos(), len * sel.sin(), 0.06);
            parts.push(tube(
                &[DVec3::new(0., 0., 0.06), s_end],
                0.04,
                8,
                "Selected",
            )?);
            parts.push(ball(s_end, 0.08, "Selected")?);
            let o_end = DVec3::new(len * other.cos(), len * other.sin(), 0.06);
            parts.push(tube(&[DVec3::new(0., 0., 0.06), o_end], 0.025, 8, CLAY)?);
            parts.push(ball(o_end, 0.055, CLAY)?);
            symbol(parts)?
        }
        Sample::CurvePresets => {
            // A list of three presets, each a tile with its curve shape:
            // ease in, linear, ease out (the last one picked, cyan).
            let mut parts = Vec::new();
            let shapes: [fn(f64) -> f64; 3] = [|t| t * t, |t| t, |t| 1. - (1. - t) * (1. - t)];
            for (k, f) in shapes.into_iter().enumerate() {
                let cy = 0.36 - 0.36 * k as f64;
                parts.push(frame_tile(0., cy, 0.5, 0.15)?);
                parts.push(graph_curve(
                    -0.4,
                    0.4,
                    move |x| cy - 0.1 + 0.2 * f((x + 0.4) / 0.8),
                    0.035,
                    if k == 2 { "New" } else { "Ink" },
                )?);
            }
            symbol(parts)?
        }
        Sample::AnimationEditors => {
            let mut parts = vec![
                frame_tile(0., 0., 0.55, 0.45)?,
                graph_curve(-0.45, 0.45, |x| 0.12 * (x * 5.).sin() + 0.18, 0.035, "Ink")?,
                bar(-0.5, -0.08, 0.5, -0.08, 0.03, 0.04, CLAY)?,
            ];
            for x in [-0.32, 0.02, 0.3] {
                parts.push(key(x, -0.27, 0.18)?);
            }
            symbol(parts)?
        }
        Sample::Constrain => {
            let across = DVec3::new(1., 0., -1.).normalize();
            let target = across * 0.35 - DVec3::Y * 0.1;
            let from = -across * 0.4 + DVec3::Y * 0.25;
            let dir = (target - from).normalize();
            let mut cone = revolve(&[(0., -0.2), (0.17, -0.2), (0., 0.25)], 32, false, "New")?;
            let turn = glam::DQuat::from_rotation_arc(DVec3::Y, dir);
            cone = deformed(cone, |v| from + turn * v);
            let mut parts = vec![cube_at(target, 0.42, CLAY)?, cone];
            for k in [0., 2., 4.] {
                let (t0, t1) = (0.35 + k * 0.08, 0.35 + (k + 1.) * 0.08);
                parts.push(tube(
                    &[from.lerp(target, t0), from.lerp(target, t1)],
                    0.025,
                    8,
                    "Ink",
                )?);
            }
            merge(parts)?
        }
        Sample::Hierarchy => {
            let across = DVec3::new(1., 0., -1.).normalize();
            let top = DVec3::Y * 0.3;
            let kids = [
                across * -0.38 - DVec3::Y * 0.3,
                across * 0.38 - DVec3::Y * 0.3,
            ];
            let mut parts = vec![cube_at(top, 0.32, "Selected")?];
            for k in kids {
                parts.push(cube_at(k, 0.28, CLAY)?);
                parts.push(tube(
                    &[top - DVec3::Y * 0.16, k + DVec3::Y * 0.14],
                    0.03,
                    8,
                    "Ink",
                )?);
            }
            merge(parts)?
        }
        Sample::ChannelLinks => {
            let (a, b) = ((-0.15, 0.25), (0.2, -0.25));
            symbol(vec![
                bar(-0.5, 0.25, 0.5, 0.25, 0.07, 0.06, CLAY)?,
                bar(-0.5, -0.25, 0.5, -0.25, 0.07, 0.06, CLAY)?,
                ball(DVec3::new(a.0, a.1, 0.), 0.1, "Selected")?,
                ball(DVec3::new(b.0, b.1, 0.), 0.1, "Selected")?,
                tube(
                    &through(
                        &[
                            DVec3::new(a.0, a.1, 0.06),
                            DVec3::new(0.1, 0.05, 0.12),
                            DVec3::new(b.0, b.1, 0.06),
                        ],
                        10,
                    ),
                    0.035,
                    8,
                    "New",
                )?,
            ])?
        }
        Sample::Schematic => {
            let nodes = [(-0.32, 0.25), (-0.32, -0.25), (0.32, 0.)];
            let mut parts = Vec::new();
            for &(x, y) in &nodes {
                parts.push(frame_tile(x, y, 0.2, 0.13)?);
            }
            for &(x, y) in &nodes[..2] {
                parts.push(tube(
                    &through(
                        &[
                            DVec3::new(x + 0.2, y, -0.05),
                            DVec3::new(0.0, y * 0.6, -0.05),
                            DVec3::new(0.12, 0., -0.05),
                        ],
                        10,
                    ),
                    0.035,
                    8,
                    "New",
                )?);
            }
            symbol(parts)?
        }
        Sample::BakeKeys => {
            let f = |x: f64| 0.3 * (x * 4.).sin();
            let mut parts = vec![graph_curve(-0.55, 0.55, f, 0.03, "Ink")?];
            for k in 0..8 {
                let x = -0.5 + f64::from(k) / 7.;
                parts.push(key(x, f(x), 0.15)?);
            }
            symbol(parts)?
        }
        Sample::SetupPose => {
            // A T-pose seen square on: spine, arms straight out, legs down.
            let across = DVec3::new(1., 0., -1.).normalize();
            let at = |x: f64, y: f64| across * x * 1.3 + DVec3::Y * (y * 1.25 + 0.02);
            let mut parts = vec![box_by_normal(
                DVec3::new(-0.22, -0.6, -0.22),
                DVec3::new(0.22, -0.54, 0.22),
                |n| if n == DVec3::Y { "Selected" } else { CLAY },
            )?];
            parts.extend(chain(
                &[at(0., -0.05), at(0., 0.25), at(0., 0.45)],
                CLAY,
                CLAY,
            )?);
            parts.extend(chain(
                &[at(-0.48, 0.25), at(-0.22, 0.25), at(0., 0.25)],
                CLAY,
                CLAY,
            )?);
            parts.extend(chain(
                &[at(0., 0.25), at(0.22, 0.25), at(0.48, 0.25)],
                CLAY,
                CLAY,
            )?);
            parts.extend(chain(
                &[
                    at(-0.12, -0.5),
                    at(-0.12, -0.05),
                    at(0.12, -0.05),
                    at(0.12, -0.5),
                ],
                CLAY,
                CLAY,
            )?);
            merge(parts)?
        }
        Sample::SkeletonTool => {
            let across = DVec3::new(1., 0., -1.).normalize();
            let at = |x: f64, y: f64| across * x + DVec3::Y * y;
            let joints = [at(-0.45, -0.45), at(-0.15, -0.05), at(0.05, 0.3)];
            let mut parts = chain(&joints, CLAY, CLAY)?;
            let new_joint = at(0.45, 0.4);
            parts.push(bone(joints[2], new_joint, 0.09, "New")?);
            parts.push(ball(new_joint, 0.09, "New")?);
            merge(parts)?
        }
        Sample::SkinMesh => {
            let across = DVec3::new(1., 0., -1.).normalize();
            let at = |x: f64, y: f64| across * x + DVec3::Y * y;
            let joints = [at(-0.45, -0.35), at(0.05, -0.2), at(0.4, 0.35)];
            let path = through(&joints, 12);
            let toward = DVec3::ONE.normalize();
            // The mesh sits behind; the bones it is bound to just in front.
            let behind = |v: DVec3| v - toward * 0.12;
            let mut parts = vec![deformed(tube_with(&path, |_| 0.16, 24, CLAY)?, behind)];
            let front: Vec<DVec3> = joints.iter().map(|&j| j + toward * 0.3).collect();
            parts.extend(chain(&front, "New", "New")?);
            merge(parts)?
        }
        Sample::IkTwoBone => {
            let goal = flat(0.4, -0.3);
            let mut parts = thick_chain(&[flat(-0.45, -0.3), flat(-0.05, 0.38), goal], CLAY)?;
            parts.extend(ik_target(goal, 0.2)?);
            merge(parts)?
        }
        Sample::IkChain => {
            let goal = flat(0.45, 0.35);
            let mut parts = thick_chain(
                &[
                    flat(-0.5, -0.4),
                    flat(-0.25, 0.05),
                    flat(0.05, 0.2),
                    flat(0.28, 0.1),
                    goal,
                ],
                CLAY,
            )?;
            parts.extend(ik_target(goal, 0.18)?);
            merge(parts)?
        }
        Sample::IkUpVector => {
            let knee = flat(-0.1, 0.2);
            let pole = flat(-0.1, 0.55) + DVec3::ONE.normalize() * 0.15;
            let mut parts = thick_chain(&[flat(-0.5, -0.4), knee, flat(0.35, -0.4)], CLAY)?;
            parts.push(ball(pole, 0.12, "Selected")?);
            for k in [0., 2.] {
                let (t0, t1) = (0.25 + k * 0.17, 0.25 + (k + 1.) * 0.17);
                parts.push(tube(
                    &[knee.lerp(pole, t0), knee.lerp(pole, t1)],
                    0.035,
                    8,
                    "Ink",
                )?);
            }
            merge(parts)?
        }
        Sample::IkGoal => {
            let goal = flat(0.12, 0.08);
            let mut parts = ik_target(goal, 0.36)?;
            parts.push(bone(flat(-0.5, -0.45), goal, 0.13, CLAY)?);
            parts.push(ball(flat(-0.5, -0.45), 0.1, CLAY)?);
            merge(parts)?
        }
        Sample::PoseTool => {
            let root = flat(-0.45, -0.4);
            let tip = flat(0.25, 0.3);
            let mut parts = thick_chain(&[root, flat(-0.1, 0.05), tip], CLAY)?;
            // The pin: a selected pin head standing on the root joint.
            parts.push(tube(&[root, root + DVec3::Y * 0.3], 0.035, 8, "Ink")?);
            parts.push(ball(root + DVec3::Y * 0.3, 0.1, "Selected")?);
            parts.push(arrow(
                tip + flat(0.05, 0.02),
                tip + flat(0.38, 0.12),
                0.05,
                "New",
            )?);
            merge(parts)?
        }
        Sample::IkFullBody => {
            let hip = flat(0., -0.1);
            let neck = flat(0., 0.3);
            let (lh, rh) = (flat(-0.5, 0.15), flat(0.5, 0.15));
            let (lf, rf) = (flat(-0.25, -0.55), flat(0.25, -0.55));
            let mut parts = thick_chain(&[hip, neck], CLAY)?;
            parts.extend(thick_chain(
                &[lh, flat(-0.22, 0.32), neck, flat(0.22, 0.32), rh],
                CLAY,
            )?);
            parts.extend(thick_chain(
                &[lf, flat(-0.15, -0.32), hip, flat(0.15, -0.32), rf],
                CLAY,
            )?);
            parts.push(ball(neck + DVec3::Y * 0.2, 0.14, CLAY)?);
            for g in [lh, rh, lf, rf] {
                parts.extend(ik_target(g, 0.13)?);
            }
            merge(parts)?
        }
        Sample::IkFkSwitch => {
            let root = flat(-0.4, -0.35);
            let tip = flat(0.42, -0.2);
            let mut parts = thick_chain(&[root, flat(0.0, 0.3), tip], CLAY)?;
            parts.extend(ik_target(tip, 0.18)?);
            let arc: Vec<DVec3> = (0..=16)
                .map(|k| {
                    let a = 0.3 + 1.9 * f64::from(k) / 16.;
                    root + flat(0.3 * a.cos(), 0.3 * a.sin())
                })
                .collect();
            let n = arc.len();
            parts.push(tube(&arc[..n - 2], 0.045, 10, "Selected")?);
            parts.push(arrow(
                arc[n - 3],
                arc[n - 1] + (arc[n - 1] - arc[n - 3]),
                0.045,
                "Selected",
            )?);
            merge(parts)?
        }
        Sample::Unparent => {
            let top = flat(-0.4, 0.4);
            let child = flat(0.4, -0.4);
            let step = (child - top).normalize();
            merge(vec![
                cube_at(top, 0.32, CLAY)?,
                cube_at(child, 0.32, "Selected")?,
                tube(&[top + step * 0.24, top + step * 0.44], 0.05, 8, "Ink")?,
                tube(&[child - step * 0.44, child - step * 0.24], 0.05, 8, "Ink")?,
            ])?
        }
        Sample::AddParent => {
            let top = flat(-0.3, 0.3);
            let child = flat(0.3, -0.3);
            let step = (child - top).normalize();
            merge(vec![
                cube_at(top, 0.36, "New")?,
                cube_at(child, 0.36, CLAY)?,
                tube(&[top + step * 0.2, child - step * 0.2], 0.05, 8, "New")?,
            ])?
        }
        Sample::Compensation => {
            let parent = flat(-0.25, 0.25);
            let child = flat(0.25, -0.3);
            merge(vec![
                cube_at(parent, 0.34, CLAY)?,
                arrow(
                    parent + flat(-0.05, 0.25),
                    parent + flat(-0.5, 0.25),
                    0.045,
                    "New",
                )?,
                cube_at(child, 0.3, CLAY)?,
                tube(
                    &[child + DVec3::Y * 0.15, child + DVec3::Y * 0.42],
                    0.035,
                    8,
                    "Ink",
                )?,
                ball(child + DVec3::Y * 0.42, 0.1, "Selected")?,
            ])?
        }
        Sample::AddJointsToBind => {
            let path = [flat(-0.5, -0.3), flat(-0.1, -0.1), flat(0.3, -0.25)];
            let mut parts = vec![tube_with(&through(&path, 12), |_| 0.17, 24, CLAY)?];
            let j = flat(0.25, 0.32);
            parts.push(ball(j, 0.13, "New")?);
            parts.push(tube(
                &[j - flat(0.0, 0.13), path[2] + flat(0., 0.17)],
                0.035,
                8,
                "New",
            )?);
            merge(parts)?
        }
        Sample::SmoothWeights => symbol(weight_columns(&[
            (0.2, "Axis X"),
            (0.45, "Axis X"),
            (0.65, "Axis X"),
            (0.45, "Axis X"),
            (0.2, "Axis X"),
        ])?)?,
        Sample::NormalizeWeights => {
            let mut parts = Vec::new();
            for (k, h) in [0.25f64, 0.45, 0.15].into_iter().enumerate() {
                let x = -0.33 + 0.33 * k as f64;
                parts.push(slab(
                    &[
                        (x - 0.11, -0.38),
                        (x + 0.11, -0.38),
                        (x + 0.11, -0.38 + h),
                        (x - 0.11, -0.38 + h),
                    ],
                    0.16,
                    "Axis X",
                )?);
                parts.push(slab(
                    &[
                        (x - 0.11, -0.38 + h),
                        (x + 0.11, -0.38 + h),
                        (x + 0.11, 0.3),
                        (x - 0.11, 0.3),
                    ],
                    0.16,
                    CLAY,
                )?);
            }
            parts.push(bar(-0.55, 0.38, 0.55, 0.38, 0.06, 0.1, "New")?);
            parts.push(bar(-0.55, -0.42, 0.55, -0.42, 0.06, 0.08, CLAY)?);
            symbol(parts)?
        }
        Sample::MirrorWeights => {
            let mut parts = weight_columns(&[
                (0.25, "Axis X"),
                (0.6, "Axis X"),
                (0.4, "Axis X"),
                (0.4, "New"),
                (0.6, "New"),
                (0.25, "New"),
            ])?;
            parts.push(bar(0., -0.45, 0., 0.42, 0.05, 0.2, "Ink")?);
            symbol(parts)?
        }
        Sample::IsolateWeights => symbol(weight_columns(&[
            (0.3, CLAY),
            (0.45, CLAY),
            (0.7, "Axis X"),
            (0.4, CLAY),
            (0.25, CLAY),
        ])?)?,
        Sample::SplitWeights => {
            let mut parts = weight_columns(&[
                (0.35, "Axis X"),
                (0.6, "Axis X"),
                (0.45, "Axis X"),
                (0.45, "Axis Z"),
                (0.6, "Axis Z"),
                (0.35, "Axis Z"),
            ])?;
            parts.push(bar(0., -0.45, 0., 0.42, 0.06, 0.2, "Ink")?);
            symbol(parts)?
        }
        Sample::BakeWeights => {
            let mut parts = vec![slab(
                &[(-0.5, -0.5), (0.5, -0.5), (0.5, -0.38), (-0.5, -0.38)],
                0.16,
                "Selected",
            )?];
            for (k, h) in [0.25f64, 0.45, 0.3].into_iter().enumerate() {
                let x = -0.32 + 0.32 * k as f64;
                parts.push(slab(
                    &[
                        (x - 0.1, 0.05),
                        (x + 0.1, 0.05),
                        (x + 0.1, 0.05 + h),
                        (x - 0.1, 0.05 + h),
                    ],
                    0.16,
                    "Axis X",
                )?);
            }
            parts.push(arrow(
                DVec3::new(0.48, 0.3, 0.1),
                DVec3::new(0.48, -0.3, 0.1),
                0.045,
                "New",
            )?);
            symbol(parts)?
        }
        Sample::AddPositionTask => {
            let c = flat(-0.1, -0.05);
            let mut parts = ik_target(c, 0.25)?;
            parts.push(two_way(
                c + flat(-0.52, 0.),
                c + flat(0.52, 0.),
                0.04,
                "New",
            )?);
            parts.push(two_way(
                c + flat(0., -0.52),
                c + flat(0., 0.52),
                0.04,
                "New",
            )?);
            merge(parts)?
        }
        Sample::AddOrientationTask => {
            let c = flat(0., 0.);
            let mut parts = ik_target(c, 0.22)?;
            parts.extend(turn_arrow(c, 0.45, "New")?);
            merge(parts)?
        }
        Sample::IkFkSetKeys => {
            let mut parts = ik_target(flat(0.3, -0.2), 0.22)?;
            parts.push(deformed(key(0., 0., 0.6)?, |v| {
                symbol_frame() * v + flat(-0.25, 0.15)
            }));
            merge(parts)?
        }
        Sample::SelectSwitchChannels => {
            let mut parts = vec![revolve(
                &[(0., -0.5), (0.22, -0.5), (0.22, 0.5), (0., 0.5)],
                32,
                false,
                CLAY,
            )?];
            // The pill lies across the picture; its knob sits at one end.
            let lay = glam::DQuat::from_rotation_arc(DVec3::Y, DVec3::new(1., 0., -1.).normalize());
            parts[0] = deformed(parts[0].clone(), |v| lay * v);
            parts.push(ball(
                flat(0.32, 0.) + DVec3::ONE.normalize() * 0.08,
                0.24,
                "Selected",
            )?);
            merge(parts)?
        }
        Sample::SelectIkSolvers => {
            let goal = flat(0.38, -0.3);
            let mut parts = thick_chain(&[flat(-0.45, -0.3), flat(-0.05, 0.3), goal], "Selected")?;
            parts.extend(ik_target(goal, 0.18)?);
            merge(parts)?
        }
        Sample::MatchGoal => {
            let tip = flat(0.05, -0.25);
            let mut parts = thick_chain(&[flat(-0.6, -0.3), flat(-0.28, 0.3), tip], CLAY)?;
            parts.extend(ik_target(tip, 0.18)?);
            parts.push(arrow(flat(0.62, -0.25), flat(0.27, -0.25), 0.05, "New")?);
            merge(parts)?
        }
        Sample::UpdateRestPose => {
            let mut parts = Vec::new();
            parts.extend(thick_chain(&[flat(0., -0.35), flat(0., 0.25)], CLAY)?);
            parts.extend(thick_chain(
                &[flat(-0.42, 0.12), flat(0., 0.12), flat(0.42, 0.12)],
                CLAY,
            )?);
            parts.extend(turn_arrow(flat(0., 0.), 0.58, "New")?);
            merge(parts)?
        }
        Sample::DisableIk => {
            let mut parts = limb_with_goal("New")?;
            parts.push(strike(flat(-0.55, 0.45), flat(0.55, -0.45))?);
            merge(parts)?
        }
        Sample::RemoveIk => {
            let mut parts = limb_with_goal("New")?;
            parts.push(strike(flat(-0.45, 0.45), flat(0.45, -0.45))?);
            parts.push(strike(flat(-0.45, -0.45), flat(0.45, 0.45))?);
            merge(parts)?
        }
        Sample::ActionWorld => {
            let o = DVec3::new(0., -0.15, 0.);
            merge(vec![
                revolve(
                    &[(0., -0.17), (0.5, -0.17), (0.5, -0.22), (0., -0.22)],
                    40,
                    false,
                    CLAY,
                )?,
                ball(o, 0.1, CLAY)?,
                arrow(o, o + DVec3::X * 0.62, 0.055, "Axis X")?,
                arrow(o, o + DVec3::Y * 0.62, 0.055, "Axis Y")?,
                arrow(o, o + DVec3::Z * 0.62, 0.055, "Axis Z")?,
            ])?
        }
        Sample::ActionLocal => {
            let q = glam::DQuat::from_rotation_y(0.5) * glam::DQuat::from_rotation_x(0.35);
            let mut parts = vec![deformed(cube_at(DVec3::ZERO, 0.5, CLAY)?, |v| q * v)];
            for (a, tag) in [
                (DVec3::X, "Axis X"),
                (DVec3::Y, "Axis Y"),
                (DVec3::Z, "Axis Z"),
            ] {
                parts.push(arrow(q * a * 0.24, q * a * 0.62, 0.055, tag)?);
            }
            merge(parts)?
        }
        Sample::Camera => {
            let reel = |c: DVec3| -> Result<Mesh> {
                let m = revolve(
                    &[(0., -0.05), (0.15, -0.05), (0.15, 0.05), (0., 0.05)],
                    32,
                    false,
                    CLAY,
                )?;
                let turn = glam::DQuat::from_rotation_arc(DVec3::Y, DVec3::X);
                Ok(deformed(m, |v| c + turn * v))
            };
            let lens = revolve(
                &[(0., 0.), (0.1, 0.), (0.16, 0.24), (0., 0.24)],
                32,
                false,
                CLAY,
            )?;
            let glass = revolve(
                &[(0., 0.23), (0.14, 0.23), (0.14, 0.25), (0., 0.25)],
                32,
                false,
                "Ink",
            )?;
            let turn = glam::DQuat::from_rotation_arc(DVec3::Y, DVec3::Z);
            let camera = merge(vec![
                tagged_box(
                    DVec3::new(-0.25, -0.35, -0.2),
                    DVec3::new(0.25, 0.0, 0.2),
                    CLAY,
                    CLAY,
                    CLAY,
                )?,
                deformed(merge(vec![lens, glass])?, |v| {
                    DVec3::new(0., -0.17, 0.2) + turn * v
                }),
                reel(DVec3::new(0., 0.15, -0.1))?,
                reel(DVec3::new(0., 0.12, 0.13))?,
            ])?;
            deformed(camera, |v| v * 1.45 + DVec3::Y * 0.1)
        }
        Sample::SpotLight => {
            let housing = revolve(
                &[
                    (0., 0.32),
                    (0.13, 0.32),
                    (0.13, 0.12),
                    (0.3, -0.18),
                    (0., -0.18),
                ],
                32,
                false,
                CLAY,
            )?;
            let lens = revolve(
                &[(0., -0.17), (0.28, -0.17), (0., -0.21)],
                32,
                false,
                "Glow",
            )?;
            let q = glam::DQuat::from_rotation_arc(
                -DVec3::Y,
                DVec3::new(0.55, -0.35, 0.75).normalize(),
            );
            deformed(merge(vec![housing, lens])?, |v| q * v * 1.5)
        }
        Sample::AreaLight => {
            let frame = box_by_normal(
                DVec3::new(-0.5, -0.34, -0.05),
                DVec3::new(0.5, 0.34, 0.05),
                |_| CLAY,
            )?;
            let glow = block_by(
                DVec3::new(-0.4, -0.25, 0.0),
                DVec3::new(0.4, 0.25, 0.08),
                "Glow",
            )?;
            let q = glam::DQuat::from_rotation_y(std::f64::consts::FRAC_PI_4)
                * glam::DQuat::from_rotation_x(-0.2);
            deformed(merge(vec![frame, glow])?, |v| q * v)
        }
        Sample::DirectionalLight => {
            let mut parts = Vec::new();
            for x in [-0.36, 0., 0.36] {
                parts.push(arrow(
                    flat(x + 0.22, 0.5),
                    flat(x - 0.14, -0.5),
                    0.07,
                    "Glow",
                )?);
            }
            merge(parts)?
        }
        Sample::CylinderLight => {
            let (a, b) = (flat(-0.48, -0.22), flat(0.48, 0.22));
            let d = (b - a).normalize();
            merge(vec![
                tube(&[a, b], 0.16, 24, "Glow")?,
                tube(&[a - d * 0.1, a + d * 0.04], 0.19, 24, CLAY)?,
                tube(&[b - d * 0.04, b + d * 0.1], 0.19, 24, CLAY)?,
            ])?
        }
        Sample::DomeLight => {
            let mut profile: Vec<(f64, f64)> = (0..=12)
                .map(|k| {
                    let a = std::f64::consts::FRAC_PI_2 * f64::from(k) / 12.;
                    (0.55 * a.sin(), -0.12 + 0.5 * a.cos())
                })
                .collect();
            profile.push((0., -0.12));
            merge(vec![
                revolve(&profile, 40, false, "Glow")?,
                revolve(
                    &[(0., -0.1), (0.66, -0.1), (0.66, -0.2), (0., -0.2)],
                    40,
                    false,
                    CLAY,
                )?,
            ])?
        }
        Sample::PhotometricLight => {
            let housing = revolve(
                &[(0., 0.56), (0.15, 0.56), (0.15, 0.32), (0., 0.32)],
                32,
                false,
                CLAY,
            )?;
            let lobe = revolve(
                &[
                    (0., 0.32),
                    (0.24, 0.24),
                    (0.4, 0.02),
                    (0.3, -0.28),
                    (0.12, -0.48),
                    (0., -0.42),
                ],
                32,
                false,
                "Glow",
            )?;
            let q = glam::DQuat::from_rotation_x(0.25);
            deformed(merge(vec![housing, lobe])?, |v| q * v)
        }
        Sample::PortalLight => symbol(vec![
            slab(
                &[(-0.45, -0.52), (0.45, -0.52), (0.45, 0.52), (-0.45, 0.52)],
                0.04,
                "New",
            )?,
            bar(-0.5, -0.52, 0.5, -0.52, 0.12, 0.16, CLAY)?,
            bar(-0.5, 0.52, 0.5, 0.52, 0.12, 0.16, CLAY)?,
            bar(-0.45, -0.58, -0.45, 0.58, 0.12, 0.16, CLAY)?,
            bar(0.45, -0.58, 0.45, 0.58, 0.12, 0.16, CLAY)?,
            bar(0., -0.5, 0., 0.5, 0.08, 0.14, CLAY)?,
            bar(-0.45, 0., 0.45, 0., 0.08, 0.14, CLAY)?,
        ])?,
        Sample::Backdrop => {
            let plate = deformed(
                slab(
                    &[(-0.58, -0.42), (0.58, -0.42), (0.58, 0.42), (-0.58, 0.42)],
                    0.06,
                    CLAY,
                )?,
                |v| v - DVec3::Z * 0.06,
            );
            symbol(vec![
                plate,
                slab(
                    &[(-0.5, -0.34), (0.12, -0.34), (-0.2, 0.16)],
                    0.08,
                    "Axis Y",
                )?,
                slab(
                    &[(-0.05, -0.34), (0.5, -0.34), (0.26, 0.02)],
                    0.08,
                    "Axis Y",
                )?,
                ball(DVec3::new(0.3, 0.22, 0.04), 0.1, "Glow")?,
            ])?
        }
        Sample::DuplicateItem => merge(vec![
            block(flat(0.22, 0.2), 0.44, "New")?,
            cube_at(flat(-0.2, -0.2), 0.44, CLAY)?,
        ])?,
        Sample::DuplicateHierarchy => {
            let mut parts = Vec::new();
            for (x, tag, link) in [(-0.34, CLAY, "Ink"), (0.34, "New", "New")] {
                let (top, kid) = (flat(x, 0.3), flat(x, -0.3));
                let top_cube = if tag == "New" {
                    block(top, 0.3, "New")?
                } else {
                    cube_at(top, 0.3, CLAY)?
                };
                let kid_cube = if tag == "New" {
                    block(kid, 0.26, "New")?
                } else {
                    cube_at(kid, 0.26, CLAY)?
                };
                parts.push(top_cube);
                parts.push(kid_cube);
                parts.push(tube(
                    &[top - DVec3::Y * 0.15, kid + DVec3::Y * 0.13],
                    0.04,
                    8,
                    link,
                )?);
            }
            merge(parts)?
        }
        Sample::KeyPosition => symbol(vec![
            ball(DVec3::new(-0.3, 0., 0.), 0.12, CLAY)?,
            arrow(
                DVec3::new(-0.18, 0., 0.),
                DVec3::new(0.3, 0., 0.),
                0.06,
                CLAY,
            )?,
            arrow(
                DVec3::new(-0.3, 0.12, 0.),
                DVec3::new(-0.3, 0.6, 0.),
                0.06,
                CLAY,
            )?,
            key(0.32, -0.34, 0.4)?,
        ])?,
        Sample::KeyRotation => {
            let mut parts = vec![ball(DVec3::new(-0.18, 0.15, 0.), 0.13, CLAY)?];
            parts.extend(symbol_arc(-0.18, 0.15, 0.34, CLAY)?);
            parts.push(key(0.3, -0.28, 0.44)?);
            symbol(parts)?
        }
        Sample::KeyScale => symbol(vec![
            slab(
                &[(-0.52, -0.12), (-0.24, -0.12), (-0.24, 0.16), (-0.52, 0.16)],
                0.14,
                CLAY,
            )?,
            bar(-0.52, 0.42, 0.04, 0.42, 0.06, 0.1, CLAY)?,
            bar(0.04, -0.12, 0.04, 0.42, 0.06, 0.1, CLAY)?,
            arrow(
                DVec3::new(-0.24, 0.16, 0.),
                DVec3::new(-0.02, 0.38, 0.),
                0.045,
                CLAY,
            )?,
            key(0.3, -0.28, 0.44)?,
        ])?,
        Sample::KeyTransforms => symbol(vec![
            key(-0.05, -0.08, 0.42)?,
            arrow(
                DVec3::new(0.14, -0.08, 0.),
                DVec3::new(0.58, -0.08, 0.),
                0.05,
                "Axis X",
            )?,
            arrow(
                DVec3::new(-0.05, 0.11, 0.),
                DVec3::new(-0.05, 0.56, 0.),
                0.05,
                "Axis Y",
            )?,
            arrow(
                DVec3::new(-0.18, -0.21, 0.),
                DVec3::new(-0.5, -0.53, 0.),
                0.05,
                "Axis Z",
            )?,
        ])?,
        Sample::AutoKeyOff => {
            let mut parts = symbol_arc(0., 0., 0.45, CLAY)?;
            parts.push(key_tagged(0., 0., 0.42, CLAY)?);
            parts.push(bar(-0.48, -0.48, 0.48, 0.48, 0.09, 0.3, "Ink")?);
            symbol(parts)?
        }
        Sample::AutoKeyAnimated => {
            let mut parts = symbol_arc(0., 0., 0.45, CLAY)?;
            parts.push(key(0., 0.08, 0.36)?);
            parts.push(graph_curve(
                -0.22,
                0.22,
                |x| -0.22 + 0.06 * (x * 14.).sin(),
                0.035,
                "Selected",
            )?);
            symbol(parts)?
        }
        Sample::AutoKeyAll => {
            let mut parts = symbol_arc(0., 0., 0.45, CLAY)?;
            for (x, y) in [(-0.17, -0.06), (0., 0.12), (0.17, -0.06)] {
                parts.push(key(x, y, 0.22)?);
            }
            symbol(parts)?
        }
        Sample::Playblast => {
            let mut parts = vec![deformed(
                slab(
                    &[(-0.58, -0.32), (0.58, -0.32), (0.58, 0.32), (-0.58, 0.32)],
                    0.08,
                    CLAY,
                )?,
                |v| v - DVec3::Z * 0.05,
            )];
            for k in 0..6 {
                let x = -0.45 + 0.18 * f64::from(k);
                for y in [-0.24, 0.24] {
                    parts.push(slab(
                        &[
                            (x - 0.04, y - 0.035),
                            (x + 0.04, y - 0.035),
                            (x + 0.04, y + 0.035),
                            (x - 0.04, y + 0.035),
                        ],
                        0.12,
                        "Ink",
                    )?);
                }
            }
            parts.push(pointer(0.02, 0., 0.3, 1., "New")?);
            symbol(parts)?
        }
        Sample::RenderRange => {
            let mut parts = Vec::new();
            for x in [-0.38, 0., 0.38] {
                parts.push(frame_tile(x, 0.14, 0.16, 0.2)?);
            }
            parts.push(ball(DVec3::new(0., 0.14, 0.04), 0.13, CLAY)?);
            parts.push(bar(-0.42, -0.24, 0.42, -0.24, 0.08, 0.12, "Selected")?);
            parts.push(bar(-0.42, -0.34, -0.42, -0.12, 0.08, 0.12, "Selected")?);
            parts.push(bar(0.42, -0.34, 0.42, -0.12, 0.08, 0.12, "Selected")?);
            symbol(parts)?
        }
        Sample::TimeRanges => {
            let mut parts = vec![bar(-0.58, 0., 0.58, 0., 0.12, 0.08, CLAY)?];
            for k in 0..8 {
                let x = -0.49 + 0.14 * f64::from(k);
                parts.push(bar(x, -0.1, x, -0.2, 0.035, 0.08, "Ink")?);
            }
            parts.push(bar(-0.4, 0.02, 0.02, 0.02, 0.18, 0.14, "Selected")?);
            parts.push(bar(0.12, 0.02, 0.46, 0.02, 0.18, 0.14, "New")?);
            for x in [-0.4, 0.02] {
                parts.push(bar(x, -0.08, x, 0.22, 0.05, 0.16, "Selected")?);
            }
            symbol(parts)?
        }
        Sample::SnapOptions => {
            let mut parts = magnet(flat(-0.28, 0.02), 0.26)?;
            for (y, k) in [(0.34, 0.3), (0.06, 0.48), (-0.22, 0.24)] {
                parts.push(tube(&[flat(0.12, y), flat(0.62, y)], 0.04, 8, CLAY)?);
                parts.push(ball(flat(k, y) + toward(0.04), 0.08, "Selected")?);
            }
            merge(parts)?
        }
        Sample::SnapsPrecision => {
            let mut parts = magnet(flat(0., 0.22), 0.3)?;
            parts.push(tube(&[flat(-0.6, -0.42), flat(0.6, -0.42)], 0.09, 4, CLAY)?);
            for k in 0..9 {
                let x = -0.48 + 0.12 * f64::from(k);
                let h = if k % 2 == 0 { 0.13 } else { 0.07 };
                parts.push(tube(
                    &[
                        flat(x, -0.42) + toward(0.09),
                        flat(x, -0.42 + h) + toward(0.09),
                    ],
                    0.025,
                    6,
                    "Ink",
                )?);
            }
            merge(parts)?
        }
        Sample::RigInsert => {
            let (top, mid, low) = (flat(-0.45, 0.45), flat(0., 0.), flat(0.45, -0.45));
            let s = (low - top).normalize();
            merge(vec![
                cube_at(top, 0.28, CLAY)?,
                block(mid, 0.3, "New")?,
                cube_at(low, 0.28, CLAY)?,
                tube(&[top + s * 0.18, mid - s * 0.19], 0.045, 8, "Ink")?,
                tube(&[mid + s * 0.19, low - s * 0.18], 0.045, 8, "Ink")?,
            ])?
        }
        Sample::RigExtract => {
            let (top, low) = (flat(-0.42, 0.42), flat(0.42, -0.42));
            let s = (low - top).normalize();
            let out = flat(0.36, 0.36);
            merge(vec![
                cube_at(top, 0.28, CLAY)?,
                cube_at(low, 0.28, CLAY)?,
                tube(&[top + s * 0.18, low - s * 0.18], 0.045, 8, "Ink")?,
                cube_at(out, 0.3, "Selected")?,
                arrow(flat(0.02, 0.02), flat(0.2, 0.2), 0.05, "New")?,
            ])?
        }
        Sample::GroupLocator => {
            let top = flat(0., 0.36);
            let mut parts = locator(top, 0.2, "New")?;
            for x in [-0.36, 0.36] {
                let kid = flat(x, -0.32);
                parts.push(cube_at(kid, 0.28, CLAY)?);
                parts.push(tube(
                    &[top - DVec3::Y * 0.1, kid + DVec3::Y * 0.15],
                    0.04,
                    8,
                    "Ink",
                )?);
            }
            merge(parts)?
        }
        Sample::ConstrainRotation => {
            let item = flat(-0.34, -0.22);
            let mut parts = constraint_base(item, &[flat(0.36, 0.24)], true)?;
            parts.extend(turn_arrow(item, 0.3, "New")?);
            merge(parts)?
        }
        Sample::ConstrainScale => {
            let item = flat(-0.34, -0.22);
            let mut parts = constraint_base(item, &[flat(0.36, 0.24)], true)?;
            parts.push(arrow(
                item + flat(-0.17, 0.17),
                item + flat(-0.36, 0.36),
                0.05,
                "New",
            )?);
            parts.push(arrow(
                item + flat(0.17, -0.17),
                item + flat(0.36, -0.36),
                0.05,
                "New",
            )?);
            merge(parts)?
        }
        Sample::ConstrainTransform => {
            let item = flat(-0.34, -0.22);
            let mut parts = constraint_base(item, &[flat(0.36, 0.24)], true)?;
            let f = toward(0.2);
            parts.push(two_way(
                item + flat(-0.32, 0.) + f,
                item + flat(0.32, 0.) + f,
                0.045,
                "New",
            )?);
            parts.push(two_way(
                item + flat(0., -0.32) + f,
                item + flat(0., 0.32) + f,
                0.045,
                "New",
            )?);
            merge(parts)?
        }
        Sample::ConstrainDirection => {
            let (item, t) = (flat(-0.36, -0.24), flat(0.36, 0.24));
            let d = (t - item).normalize();
            let mut parts = constraint_base(item, &[t], false)?;
            parts.push(arrow(item + d * 0.22, t - d * 0.26, 0.055, "New")?);
            merge(parts)?
        }
        Sample::ConstrainDistance => {
            let (item, t) = (flat(-0.36, -0.24), flat(0.36, 0.24));
            let mut parts = constraint_base(item, &[t], false)?;
            let side = flat(-0.53, 0.85) * 0.3;
            parts.push(two_way(item + side, t + side, 0.045, "New")?);
            parts.push(tube(
                &[item + side * 0.6, item + side * 1.3],
                0.025,
                6,
                "Ink",
            )?);
            parts.push(tube(&[t + side * 0.6, t + side * 1.3], 0.025, 6, "Ink")?);
            merge(parts)?
        }
        Sample::ConstrainPath => {
            let path = constraint_path();
            merge(vec![
                tube(&path, 0.05, 10, "New")?,
                cube_at(along(&path, 0.45) + toward(0.05), 0.3, "Selected")?,
            ])?
        }
        Sample::ConstrainPathPosition => {
            let path = constraint_path();
            let f = toward(0.15);
            merge(vec![
                tube(&path, 0.045, 10, CLAY)?,
                cube_at(along(&path, 0.38) + toward(0.05), 0.3, "Selected")?,
                arrow(along(&path, 0.58) + f, along(&path, 0.85) + f, 0.055, "New")?,
            ])?
        }
        Sample::ConstrainPathNormal => {
            let path = constraint_path();
            let p = along(&path, 0.45);
            let t = (along(&path, 0.5) - along(&path, 0.4)).normalize();
            let mut n = t.cross(DVec3::ONE).normalize();
            if n.y < 0. {
                n = -n;
            }
            merge(vec![
                tube(&path, 0.045, 10, CLAY)?,
                cube_at(p + toward(0.05), 0.3, "Selected")?,
                arrow(p + n * 0.2, p + n * 0.62, 0.055, "New")?,
            ])?
        }
        Sample::ConstrainPositionMulti => {
            let item = flat(-0.36, 0.);
            let mut parts = constraint_base(item, &[flat(0.38, 0.36), flat(0.38, -0.36)], true)?;
            let f = toward(0.2);
            parts.push(two_way(
                item + flat(-0.3, 0.) + f,
                item + flat(0.3, 0.) + f,
                0.045,
                "New",
            )?);
            parts.push(two_way(
                item + flat(0., -0.3) + f,
                item + flat(0., 0.3) + f,
                0.045,
                "New",
            )?);
            merge(parts)?
        }
        Sample::ConstrainRotationMulti => {
            let item = flat(-0.36, 0.);
            let mut parts = constraint_base(item, &[flat(0.38, 0.36), flat(0.38, -0.36)], true)?;
            parts.extend(turn_arrow(item, 0.3, "New")?);
            merge(parts)?
        }
        Sample::ConstrainDirectionMulti => {
            let item = flat(-0.36, 0.);
            let targets = [flat(0.38, 0.36), flat(0.38, -0.36)];
            let mut parts = constraint_base(item, &targets, false)?;
            for t in targets {
                let d = (t - item).normalize();
                parts.push(arrow(item + d * 0.22, t - d * 0.26, 0.05, "New")?);
            }
            merge(parts)?
        }
        Sample::RemoveDynamicParent => {
            let top = flat(-0.36, 0.36);
            let child = flat(0.36, -0.36);
            let s = (child - top).normalize();
            let mid = (top + child) * 0.5;
            merge(vec![
                cube_at(top, 0.34, CLAY)?,
                cube_at(child, 0.34, CLAY)?,
                tube(&[top + s * 0.2, child - s * 0.2], 0.05, 8, "New")?,
                strike(mid + flat(-0.2, -0.2), mid + flat(0.2, 0.2))?,
                strike(mid + flat(-0.2, 0.2), mid + flat(0.2, -0.2))?,
            ])?
        }
        Sample::Unbind => {
            let mut parts = vec![tube(&[flat(-0.55, 0.0), flat(0.45, 0.42)], 0.16, 24, CLAY)?];
            parts.extend(thick_chain(
                &[flat(-0.45, -0.45), flat(0.05, -0.24), flat(0.55, -0.03)],
                CLAY,
            )?);
            let mid = flat(-0.05, 0.21);
            let down = flat(0.39, -0.92);
            parts.push(tube(
                &[mid + down * 0.17, mid + down * 0.27],
                0.05,
                8,
                "Ink",
            )?);
            parts.push(tube(
                &[mid + down * 0.36, mid + down * 0.46],
                0.05,
                8,
                "Ink",
            )?);
            merge(parts)?
        }
        Sample::BipedRig => merge(figure_skeleton("New")?)?,
        Sample::GuideFit => {
            let mut parts = figure_body()?;
            parts.extend(guide_dots(|_| "New")?);
            merge(parts)?
        }
        Sample::GuideSymmetry => {
            let mut parts = guide_dots(|x| {
                if x < -1e-9 {
                    "Selected"
                } else if x > 1e-9 {
                    "New"
                } else {
                    CLAY
                }
            })?;
            parts.push(tube(&[flat(0., -0.72), flat(0., 0.72)], 0.035, 8, "Ink")?);
            merge(parts)?
        }
        Sample::GuideMirrorLr | Sample::GuideMirrorRl => {
            let lr = sample == Sample::GuideMirrorLr;
            let mut parts = guide_dots(move |x| {
                let from = if lr { x < -1e-9 } else { x > 1e-9 };
                let to = if lr { x > 1e-9 } else { x < -1e-9 };
                if from {
                    "Selected"
                } else if to {
                    "New"
                } else {
                    CLAY
                }
            })?;
            let (a, b) = if lr {
                (flat(-0.45, 0.62), flat(0.45, 0.62))
            } else {
                (flat(0.45, 0.62), flat(-0.45, 0.62))
            };
            parts.push(arrow(a + toward(0.15), b + toward(0.15), 0.055, "New")?);
            merge(parts)?
        }
        Sample::GuideReset => {
            let mut parts = guide_dots(|_| CLAY)?;
            parts.extend(turn_arrow(flat(0., 0.), 0.7, "New")?);
            merge(parts)?
        }
        Sample::ContextGuide => merge(guide_dots(|_| "Selected")?)?,
        Sample::ContextAssemble => {
            let mut parts = Vec::new();
            for (k, c) in figure().into_iter().enumerate() {
                let push = match k {
                    1 => flat(-0.12, 0.06),
                    2 => flat(0.12, 0.06),
                    3 => flat(-0.08, -0.1),
                    4 => flat(0.08, -0.1),
                    _ => DVec3::ZERO,
                };
                let pts: Vec<DVec3> = c
                    .iter()
                    .skip(usize::from(k > 0))
                    .map(|&(x, y)| flat(x, y) + push)
                    .collect();
                parts.extend(figure_chain(&pts, if k == 2 { "Selected" } else { CLAY })?);
            }
            merge(parts)?
        }
        Sample::ContextMeshes => merge(figure_body()?)?,
        Sample::ContextForm => {
            let mut parts = figure_skeleton(CLAY)?;
            for (x, y, r) in [
                (0., -0.1, 0.22),
                (0., 0.3, 0.2),
                (-0.58, 0., 0.13),
                (0.58, 0., 0.13),
            ] {
                let ring: Vec<DVec3> = (0..=40)
                    .map(|k| {
                        let a = std::f64::consts::TAU * f64::from(k) / 40.;
                        flat(x, y) + toward(0.12) + flat(r * a.cos(), r * a.sin())
                    })
                    .collect();
                parts.push(tube(&ring, 0.04, 8, "New")?);
            }
            merge(parts)?
        }
        Sample::ContextAnimate => {
            let mut chains = figure();
            chains[2] = vec![(0., 0.3), (0.22, 0.3), (0.34, 0.5), (0.36, 0.72)];
            let mut parts = Vec::new();
            for c in chains {
                let pts: Vec<DVec3> = c.iter().map(|&(x, y)| flat(x, y)).collect();
                parts.extend(figure_chain(&pts, CLAY)?);
            }
            parts.push(deformed(key(0., 0., 0.42)?, |v| {
                symbol_frame() * v + flat(0.42, -0.42) + toward(0.2)
            }));
            merge(parts)?
        }
        Sample::BuildSkeleton => {
            let mut parts = figure_skeleton("New")?;
            parts.extend(guide_dots(|_| CLAY)?);
            merge(parts)?
        }
        Sample::MoreJoints | Sample::FewerJoints => {
            let mut parts = thick_chain(
                &[
                    flat(-0.55, -0.45),
                    flat(-0.25, -0.05),
                    flat(0.1, -0.3),
                    flat(0.4, 0.05),
                ],
                CLAY,
            )?;
            if sample == Sample::MoreJoints {
                parts.extend(plus(flat(0.3, 0.45), 0.36, "New")?);
            } else {
                parts.push(minus(flat(0.3, 0.45), 0.36, "Ink")?);
            }
            merge(parts)?
        }
        Sample::AddLevel => merge(vec![
            level_plate(-0.42, CLAY)?,
            level_plate(-0.1, CLAY)?,
            block_plate(0.22)?,
        ])?,
        Sample::LevelUp | Sample::LevelDown => {
            let up = sample == Sample::LevelUp;
            let (lo, hi) = if up {
                (CLAY, "Selected")
            } else {
                ("Selected", CLAY)
            };
            let (a, b) = if up { (-0.38, 0.42) } else { (0.32, -0.48) };
            merge(vec![
                level_plate(-0.42, lo)?,
                level_plate(-0.1, CLAY)?,
                level_plate(0.22, hi)?,
                arrow(
                    DVec3::new(0.62, a, -0.62),
                    DVec3::new(0.62, b, -0.62),
                    0.06,
                    "New",
                )?,
            ])?
        }
        Sample::DeleteHigher => {
            let c = DVec3::new(0., 0.22, 0.);
            merge(vec![
                level_plate(-0.42, CLAY)?,
                level_plate(-0.1, CLAY)?,
                level_plate(0.22, CLAY)?,
                strike(c + flat(-0.32, -0.22), c + flat(0.32, 0.22))?,
                strike(c + flat(-0.32, 0.22), c + flat(0.32, -0.22))?,
            ])?
        }
        Sample::ApplyMultires => merge(vec![
            level_plate(0.28, CLAY)?,
            level_plate(0.04, CLAY)?,
            box_by_normal(
                DVec3::new(-0.42, -0.52, -0.42),
                DVec3::new(0.42, -0.36, 0.42),
                |n| if n == DVec3::Y { "Selected" } else { CLAY },
            )?,
            arrow(
                DVec3::new(0.62, 0.3, -0.62),
                DVec3::new(0.62, -0.3, -0.62),
                0.06,
                "New",
            )?,
        ])?,
        Sample::SculptPush => merge(vec![
            heightfield(
                40,
                0.55,
                |x, z| -0.3 * bell((x * x + z * z).sqrt(), 0.27),
                |_, _| CLAY,
            )?,
            brush_ring(0., 0., 0.05, 0.3)?,
            arrow(
                DVec3::new(0., 0.62, 0.),
                DVec3::new(0., 0.02, 0.),
                0.06,
                "New",
            )?,
        ])?,
        Sample::SculptMove => merge(vec![
            heightfield(
                40,
                0.55,
                |x, z| 0.4 * bell((x * x + z * z).sqrt(), 0.22),
                |_, _| CLAY,
            )?,
            arrow(
                DVec3::new(0., 0.44, 0.),
                DVec3::new(0., 0.85, 0.),
                0.06,
                "New",
            )?,
        ])?,
        Sample::SculptInflate => {
            let dome =
                |x: f64, z: f64| 0.34 * (1. - (x * x + z * z) / 0.36_f64.powi(2)).max(0.).sqrt();
            let mut parts = vec![heightfield(48, 0.55, dome, |_, _| CLAY)?];
            for a in [0.3_f64, 2.4, 4.5] {
                let d = DVec3::new(a.cos(), 0., a.sin());
                parts.push(arrow(
                    d * 0.34 + DVec3::Y * 0.16,
                    d * 0.6 + DVec3::Y * 0.22,
                    0.05,
                    "New",
                )?);
            }
            merge(parts)?
        }
        Sample::SculptFold => heightfield(
            48,
            0.55,
            |x, _| 0.3 * (1. - x.abs() / 0.3).max(0.),
            |_, _| CLAY,
        )?,
        Sample::SculptCarve => merge(vec![
            heightfield(
                48,
                0.55,
                |x, z| -0.18 * (1. - ((x - z) / std::f64::consts::SQRT_2).abs() / 0.16).max(0.),
                |_, _| CLAY,
            )?,
            brush_ring(0.25, 0.25, 0.06, 0.18)?,
        ])?,
        Sample::SculptScar => heightfield(
            64,
            0.55,
            |x, z| {
                let s = ((x - z) / std::f64::consts::SQRT_2).abs();
                -0.2 * bell(s, 0.05) + 0.09 * bell(s - 0.12, 0.05)
            },
            |_, _| CLAY,
        )?,
        Sample::SculptClay => {
            let r = |x: f64, z: f64| (x * x + z * z).sqrt();
            merge(vec![
                heightfield(
                    48,
                    0.55,
                    |x, z| {
                        0.13 * (1. - smooth_step(0.36, 0.4, r(x, z)))
                            + 0.13 * (1. - smooth_step(0.18, 0.22, r(x, z)))
                    },
                    |_, _| CLAY,
                )?,
                brush_ring(0., 0., 0.4, 0.22)?,
            ])?
        }
        Sample::SculptSmooth => heightfield(
            48,
            0.55,
            |x, z| {
                let rough = 1. - smooth_step(-0.25, 0.2, x - z);
                0.07 * rough * (x * 18.).sin() * (z * 18.).sin()
            },
            |_, _| CLAY,
        )?,
        Sample::SculptAttenuate => merge(vec![
            heightfield(
                48,
                0.55,
                |x, z| {
                    let r = (x * x + z * z).sqrt();
                    0.06 * smooth_step(0.14, 0.34, r) * (r * 26.).sin()
                },
                |_, _| CLAY,
            )?,
            brush_ring(0., 0., 0.1, 0.26)?,
        ])?,
        Sample::SculptSmudge => {
            let u = |x: f64, z: f64| (x + z) / std::f64::consts::SQRT_2;
            let v = |x: f64, z: f64| (x - z) / std::f64::consts::SQRT_2;
            let along = DVec3::new(1., 0., 1.).normalize();
            merge(vec![
                heightfield(
                    48,
                    0.55,
                    |x, z| {
                        let t = u(x, z);
                        let tail = if t < 0. { bell(t, 0.42) } else { bell(t, 0.16) };
                        0.24 * tail * bell(v(x, z), 0.15)
                    },
                    |_, _| CLAY,
                )?,
                arrow(
                    -along * 0.3 + DVec3::Y * 0.36,
                    along * 0.36 + DVec3::Y * 0.36,
                    0.055,
                    "New",
                )?,
            ])?
        }
        Sample::SculptFlatten => merge(vec![
            heightfield(
                48,
                0.55,
                |x, z| (0.55 * bell((x * x + z * z).sqrt(), 0.36)).min(0.24),
                |_, _| CLAY,
            )?,
            brush_ring(0., 0., 0.3, 0.2)?,
        ])?,
        Sample::SculptEmboss => heightfield(
            64,
            0.55,
            |x, z| {
                let on = (x.abs() < 0.08 || z.abs() < 0.08) && x.abs() < 0.36 && z.abs() < 0.36;
                if on { 0.17 } else { 0. }
            },
            |_, _| CLAY,
        )?,
        Sample::SculptSpin => {
            let ring: Vec<DVec3> = (0..=30)
                .map(|k| {
                    let a = 0.5 + std::f64::consts::TAU * 0.75 * f64::from(k) / 30.;
                    DVec3::new(0.38 * a.cos(), 0.2, 0.38 * a.sin())
                })
                .collect();
            let n = ring.len();
            merge(vec![
                heightfield(
                    64,
                    0.55,
                    |x, z| {
                        let r = (x * x + z * z).sqrt();
                        let a = z.atan2(x);
                        0.13 * (3. * a + r * 14.).cos().max(0.) * bell(r, 0.42)
                    },
                    |_, _| CLAY,
                )?,
                tube(&ring[..n - 2], 0.045, 10, "New")?,
                arrow(
                    ring[n - 3],
                    ring[n - 1] + (ring[n - 1] - ring[n - 3]),
                    0.045,
                    "New",
                )?,
            ])?
        }
        Sample::SculptCenterPinch => {
            let mut parts = vec![heightfield(
                64,
                0.55,
                |x, z| 0.46 * (1. - (x * x + z * z).sqrt() / 0.42).max(0.).powf(1.6),
                |_, _| CLAY,
            )?];
            for a in [0.6_f64, 2.2, 3.8, 5.4] {
                let d = DVec3::new(a.cos(), 0., a.sin());
                parts.push(arrow(
                    d * 0.58 + DVec3::Y * 0.08,
                    d * 0.34 + DVec3::Y * 0.08,
                    0.045,
                    "New",
                )?);
            }
            merge(parts)?
        }
        Sample::SculptTangentPinch => {
            let across = DVec3::new(1., 0., -1.).normalize();
            merge(vec![
                heightfield(
                    64,
                    0.55,
                    |x, z| {
                        0.32 * (1. - ((x - z) / std::f64::consts::SQRT_2).abs() / 0.24)
                            .max(0.)
                            .powi(2)
                    },
                    |_, _| CLAY,
                )?,
                arrow(
                    across * 0.6 + DVec3::Y * 0.1,
                    across * 0.3 + DVec3::Y * 0.1,
                    0.05,
                    "New",
                )?,
                arrow(
                    -across * 0.6 + DVec3::Y * 0.1,
                    -across * 0.3 + DVec3::Y * 0.1,
                    0.05,
                    "New",
                )?,
            ])?
        }
        Sample::VmapPaint => merge(vec![
            heightfield(
                40,
                0.55,
                |_, _| 0.,
                |x, z| {
                    if (z - 0.22 * (x * 5.).sin()).abs() < 0.11 && x.abs() < 0.42 {
                        "Axis X"
                    } else {
                        CLAY
                    }
                },
            )?,
            brush_ring(0.38, 0.22 * (0.38_f64 * 5.).sin(), 0.08, 0.15)?,
        ])?,
        Sample::VmapSmooth => heightfield(
            64,
            0.55,
            |_, _| 0.,
            |x, z| {
                let r = (x * x + z * z).sqrt();
                let a = z.atan2(x);
                let edge = if x - z < 0. {
                    0.32 + 0.07 * (9. * a).sin().signum()
                } else {
                    0.34
                };
                if r < edge { "Axis X" } else { CLAY }
            },
        )?,
        Sample::VmapScaleDown => merge(vec![
            heightfield(
                40,
                0.55,
                |_, _| 0.,
                |x, z| {
                    if (x * x + z * z).sqrt() < 0.22 {
                        "Axis X"
                    } else {
                        CLAY
                    }
                },
            )?,
            brush_ring(0., 0., 0.04, 0.4)?,
            arrow(
                DVec3::new(0., 0.62, 0.),
                DVec3::new(0., 0.08, 0.),
                0.06,
                "New",
            )?,
        ])?,
        Sample::VmapErase => merge(vec![
            heightfield(
                48,
                0.55,
                |_, _| 0.,
                |x, z| {
                    let stroke = ((x - z) / std::f64::consts::SQRT_2).abs() < 0.08;
                    if (x * x + z * z).sqrt() < 0.4 && !stroke {
                        "Axis X"
                    } else {
                        CLAY
                    }
                },
            )?,
            brush_ring(0.25, -0.25, 0.06, 0.14)?,
        ])?,
        Sample::VmapSetValue => {
            let lift = DVec3::Y * 0.3 + toward(0.25);
            merge(vec![
                heightfield(24, 0.55, |_, _| 0., |_, _| "Axis X")?,
                tube(
                    &[flat(-0.5, 0.) + lift, flat(0.5, 0.) + lift],
                    0.05,
                    10,
                    CLAY,
                )?,
                ball(flat(0.18, 0.) + lift, 0.11, "Selected")?,
            ])?
        }
        Sample::TipSmooth => {
            let mut p: Vec<(f64, f64)> = (0..=16)
                .map(|k| {
                    let r = 0.5 * f64::from(16 - k) / 16.;
                    (r, 0.4 * bell(r, 0.22))
                })
                .collect();
            p.insert(0, (0.5, -0.02));
            brush_tip(&p)?
        }
        Sample::TipHard => brush_tip(&[(0.42, -0.02), (0.42, 0.3), (0.38, 0.34), (0., 0.34)])?,
        Sample::TipSphere => {
            let mut p: Vec<(f64, f64)> = (0..=16)
                .map(|k| {
                    let a = std::f64::consts::FRAC_PI_2 * f64::from(k) / 16.;
                    (0.4 * a.cos(), 0.4 * a.sin())
                })
                .collect();
            p.insert(0, (0.4, -0.02));
            brush_tip(&p)?
        }
        Sample::TipProcedural => {
            let mut p: Vec<(f64, f64)> = (0..=40)
                .map(|k| {
                    let r = 0.48 * f64::from(40 - k) / 40.;
                    (
                        r,
                        0.05 + 0.07 * (r * 40.).cos().max(0.) + 0.18 * bell(r, 0.16),
                    )
                })
                .collect();
            p.insert(0, (0.48, -0.02));
            brush_tip(&p)?
        }
        Sample::TipStamp => merge(vec![
            brush_tip(&[(0.5, -0.02), (0.5, 0.0), (0., 0.0)])?,
            block_by(
                DVec3::new(-0.36, 0., -0.09),
                DVec3::new(0.36, 0.2, 0.09),
                "New",
            )?,
            block_by(
                DVec3::new(-0.09, 0., -0.36),
                DVec3::new(0.09, 0.2, 0.36),
                "New",
            )?,
        ])?,
        Sample::TipText => {
            let q = glam::DQuat::from_rotation_y(-std::f64::consts::FRAC_PI_4);
            merge(vec![
                brush_tip(&[(0.5, -0.02), (0.5, 0.0), (0., 0.0)])?,
                deformed(
                    merge(vec![
                        block_by(
                            DVec3::new(-0.34, 0., 0.14),
                            DVec3::new(0.34, 0.2, 0.3),
                            "New",
                        )?,
                        block_by(
                            DVec3::new(-0.08, 0., -0.36),
                            DVec3::new(0.08, 0.2, 0.3),
                            "New",
                        )?,
                    ])?,
                    |v| q * v,
                ),
            ])?
        }
        Sample::TipTexture => {
            let mut parts = vec![brush_tip(&[(0.5, -0.02), (0.5, 0.0), (0., 0.0)])?];
            for i in -2..=2 {
                for j in -2..=2 {
                    let (x, z) = (f64::from(i) * 0.15, f64::from(j) * 0.15);
                    if x * x + z * z > 0.16 || (i + j) % 2 != 0 {
                        continue;
                    }
                    parts.push(block_by(
                        DVec3::new(x - 0.06, 0., z - 0.06),
                        DVec3::new(x + 0.06, 0.12, z + 0.06),
                        "New",
                    )?);
                }
            }
            merge(parts)?
        }
        Sample::MirrorOperation => {
            let mut parts = vec![
                cube_at(flat(-0.34, -0.05), 0.4, CLAY)?,
                block(flat(0.34, -0.05), 0.4, "New")?,
            ];
            parts.extend(dashed(flat(0., -0.55), flat(0., 0.45), 4)?);
            for k in 0..3 {
                let y = 0.36 + 0.1 * f64::from(k);
                parts.push(block_by(
                    flat(0.42, y) - DVec3::new(0.14, 0.025, 0.14),
                    flat(0.42, y) + DVec3::new(0.14, 0.025, 0.14),
                    if k == 2 { "Selected" } else { CLAY },
                )?);
            }
            merge(parts)?
        }
        Sample::VmapTransfer => {
            let low = deformed(heightfield(16, 0.55, |_, _| 0., |_, _| CLAY)?, |v| {
                v - DVec3::Y * 0.42
            });
            let high = deformed(
                heightfield(
                    16,
                    0.36,
                    |_, _| 0.,
                    |x, z| if x + z < 0.1 { "Axis X" } else { CLAY },
                )?,
                |v| v * DVec3::new(1., 0.6, 1.) + DVec3::Y * 0.22,
            );
            let mut parts = vec![low, high];
            for (x, z) in [(-0.28, 0.12), (0.12, -0.28)] {
                parts.push(arrow(
                    DVec3::new(x, -0.38, z),
                    DVec3::new(x, 0.08, z),
                    0.045,
                    "New",
                )?);
            }
            merge(parts)?
        }
        Sample::SelectSoftEdges => {
            deformed(retagged(rounded_cube(0.24, 8)?, "New", "Selected"), |v| {
                v * 0.9
            })
        }
        Sample::ConvertHardEdges => {
            let mut parts = vec![cube_at(DVec3::ZERO, 0.8, CLAY)?];
            for (a, b) in visible_cube_edges(DVec3::ZERO, 0.8) {
                parts.push(tube(&[a, b], 0.035, 8, "Selected")?);
            }
            merge(parts)?
        }
        Sample::ToggleVertexNormals => {
            let mut parts = vec![cube_at(DVec3::ZERO, 0.6, CLAY)?];
            for c in [
                DVec3::new(0.3, 0.3, 0.3),
                DVec3::new(-0.3, 0.3, 0.3),
                DVec3::new(0.3, 0.3, -0.3),
                DVec3::new(0.3, -0.3, 0.3),
            ] {
                parts.push(arrow(c, c + c.normalize() * 0.3, 0.04, "New")?);
            }
            parts.push(strike(flat(-0.55, -0.5), flat(0.55, 0.5))?);
            merge(parts)?
        }
        Sample::MorphToNormals => {
            let mut parts = vec![slab(
                &[(-0.24, -0.24), (0.24, -0.24), (0.24, 0.24), (-0.24, 0.24)],
                0.2,
                CLAY,
            )?];
            let h = 0.52;
            for (a, b) in [
                ((-h, -h), (h, -h)),
                ((h, -h), (h, h)),
                ((h, h), (-h, h)),
                ((-h, h), (-h, -h)),
            ] {
                parts.push(bar(a.0, a.1, b.0, b.1, 0.05, 0.08, "New")?);
            }
            for (dx, dy) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
                parts.push(arrow(
                    DVec3::new(dx * 0.26, dy * 0.26, 0.),
                    DVec3::new(dx * 0.48, dy * 0.48, 0.),
                    0.045,
                    "New",
                )?);
            }
            symbol(parts)?
        }
        Sample::SplitNormals => {
            let mut parts = vec![heightfield(
                24,
                0.5,
                |x, _| 0.25 * (1. - x.abs() / 0.5).max(0.),
                |_, _| CLAY,
            )?];
            let s = std::f64::consts::FRAC_1_SQRT_2;
            for z in [-0.4, 0.4] {
                let top = DVec3::new(0., 0.25, z);
                parts.push(arrow(top, top + DVec3::new(-s, s, 0.) * 0.4, 0.04, "New")?);
                parts.push(arrow(top, top + DVec3::new(s, s, 0.) * 0.4, 0.04, "New")?);
            }
            merge(parts)?
        }
        Sample::BakeCurvature => {
            let h = |x: f64, z: f64| 0.08 * (x * 9.).sin() * (z * 9.).cos();
            merge(vec![
                heightfield(
                    48,
                    0.5,
                    h,
                    move |x, z| if h(x, z) < -0.02 { "Ink" } else { CLAY },
                )?,
                deformed(
                    symbol(vec![
                        image_tile(0., 0., 0.2, "Ink")?,
                        slab(&[(-0.2, -0.2), (0.05, -0.2), (-0.2, 0.05)], 0.08, CLAY)?,
                    ])?,
                    |v| v + DVec3::new(0.42, 0.35, 0.42),
                ),
            ])?
        }
        Sample::BakeThickness => merge(vec![
            tube_with(
                &through(&[flat(-0.55, -0.3), flat(-0.15, -0.1)], 6),
                |t| 0.05 + 0.08 * t,
                16,
                "Ink",
            )?,
            tube_with(
                &through(&[flat(-0.16, -0.1), flat(0.3, 0.12)], 6),
                |t| 0.13 + 0.12 * t,
                20,
                CLAY,
            )?,
            deformed(
                symbol(vec![
                    image_tile(0., 0., 0.18, CLAY)?,
                    slab(
                        &[(-0.18, -0.18), (0., -0.18), (0., 0.18), (-0.18, 0.18)],
                        0.08,
                        "Ink",
                    )?,
                ])?,
                |v| v + flat(0.35, -0.38),
            ),
        ])?,
        Sample::PadTexture => symbol(vec![
            image_tile(0., 0., 0.55, CLAY)?,
            slab(
                &[
                    (-0.34, -0.24),
                    (0.2, -0.36),
                    (0.38, 0.12),
                    (0.0, 0.42),
                    (-0.4, 0.2),
                ],
                0.08,
                "Selected",
            )?,
            slab(
                &[
                    (-0.26, -0.17),
                    (0.16, -0.27),
                    (0.29, 0.1),
                    (0.0, 0.32),
                    (-0.31, 0.15),
                ],
                0.14,
                "New",
            )?,
        ])?,
        Sample::AddFurTexture => {
            let mut parts = vec![block_by(
                DVec3::new(-0.5, -0.4, -0.5),
                DVec3::new(0.5, -0.3, 0.5),
                "New",
            )?];
            for i in 0..5 {
                for j in 0..5 {
                    let (x, z) = (-0.4 + 0.2 * f64::from(i), -0.4 + 0.2 * f64::from(j));
                    let lean = 0.06 * ((i * 3 + j * 5) % 4) as f64;
                    parts.push(tube(
                        &through(
                            &[
                                DVec3::new(x, -0.3, z),
                                DVec3::new(x + lean * 0.4, 0.0, z),
                                DVec3::new(x + lean, 0.2, z + lean * 0.5),
                            ],
                            4,
                        ),
                        0.025,
                        6,
                        CLAY,
                    )?);
                }
            }
            merge(parts)?
        }
        Sample::GeometryToBrush => merge(vec![
            cube_at(flat(-0.38, 0.3), 0.34, CLAY)?,
            arrow(flat(-0.16, 0.08), flat(0.06, -0.14), 0.05, "New")?,
            deformed(
                brush_tip(&[(0.5, -0.02), (0.5, 0.06), (0.36, 0.2), (0., 0.24)])?,
                |v| v * 0.7 + flat(0.28, -0.32),
            ),
        ])?,
        Sample::RelaxMesh => heightfield(
            8,
            0.55,
            |x, z| {
                let rough = 1. - smooth_step(-0.2, 0.15, x - z);
                rough * 0.1 * ((x * 23.).sin() + (z * 17.).cos())
            },
            |_, _| CLAY,
        )?,
        Sample::VectorDisplacement => symbol(vec![
            image_tile(-0.32, 0.22, 0.24, CLAY)?,
            arrow(
                DVec3::new(-0.1, 0.0, 0.),
                DVec3::new(0.1, -0.2, 0.),
                0.05,
                "New",
            )?,
            slab(
                &[(0.06, -0.58), (0.22, -0.58), (0.22, -0.1), (0.06, -0.1)],
                0.1,
                "Axis X",
            )?,
            slab(
                &[(0.22, -0.58), (0.38, -0.58), (0.38, -0.1), (0.22, -0.1)],
                0.1,
                "Axis Y",
            )?,
            slab(
                &[(0.38, -0.58), (0.54, -0.58), (0.54, -0.1), (0.38, -0.1)],
                0.1,
                "Axis Z",
            )?,
            arrow(
                DVec3::new(0.3, -0.34, 0.05),
                DVec3::new(0.3, -0.34, 0.45),
                0.04,
                "New",
            )?,
        ])?,
        Sample::Remesh => {
            let mut parts = vec![image_tile(0., 0., 0.55, CLAY)?];
            parts.push(bar(0., -0.55, 0., 0.55, 0.05, 0.12, "Ink")?);
            for (x0, y0, x1, y1) in [
                (-0.55, -0.55, -0.1, 0.2),
                (-0.1, 0.2, -0.45, 0.55),
                (-0.55, 0.0, -0.1, 0.2),
                (-0.3, -0.55, -0.1, 0.2),
                (-0.3, -0.55, 0., -0.2),
            ] {
                parts.push(bar(x0, y0, x1, y1, 0.035, 0.1, "Ink")?);
            }
            for k in 1..4 {
                let t = f64::from(k) * 0.275 - 0.55;
                parts.push(bar(t + 0.55, -0.55, t + 0.55, 0.55, 0.035, 0.1, "New")?);
                parts.push(bar(0., t, 0.55, t, 0.035, 0.1, "New")?);
            }
            symbol(parts)?
        }
        Sample::EnvironmentItem => {
            let mut profile: Vec<(f64, f64)> = (0..=12)
                .map(|k| {
                    let a = std::f64::consts::FRAC_PI_2 * f64::from(k) / 12.;
                    (0.55 * a.sin(), -0.12 + 0.55 * a.cos())
                })
                .collect();
            profile.push((0., -0.12));
            merge(vec![
                revolve(&profile, 40, false, "New")?,
                revolve(
                    &[(0., -0.1), (0.66, -0.1), (0.66, -0.2), (0., -0.2)],
                    40,
                    false,
                    CLAY,
                )?,
                ball(flat(0.22, 0.18) + toward(0.45), 0.12, "Glow")?,
            ])?
        }
        Sample::SketchTool => {
            let stroke = through(
                &[
                    flat(-0.6, -0.2),
                    flat(-0.3, 0.1),
                    flat(0.0, -0.25),
                    flat(0.25, -0.05),
                ],
                10,
            );
            let tip = flat(0.25, -0.05);
            let d = flat(0.55, 0.7).normalize();
            merge(vec![
                tube(&stroke, 0.045, 10, "New")?,
                deformed(
                    revolve(&[(0., 0.), (0.09, 0.2), (0., 0.2)], 16, false, CLAY)?,
                    |v| tip + glam::DQuat::from_rotation_arc(DVec3::Y, d) * v,
                ),
                tube(&[tip + d * 0.2, tip + d * 0.62], 0.09, 6, "Selected")?,
            ])?
        }
        Sample::QuickAlignTool => merge(vec![
            cube_at(flat(0.3, 0.12), 0.42, CLAY)?,
            cube_at(flat(-0.42, -0.3), 0.3, "Selected")?,
            arrow(flat(-0.25, -0.2), flat(0.05, -0.02), 0.05, "New")?,
        ])?,
        Sample::RulerTool => {
            let along = DVec3::new(1., 0., -1.).normalize();
            let q = glam::DQuat::from_rotation_y(std::f64::consts::FRAC_PI_4);
            let mut parts = vec![deformed(
                box_by_normal(
                    DVec3::new(-0.6, -0.04, -0.14),
                    DVec3::new(0.6, 0.04, 0.14),
                    |n| {
                        if n == DVec3::Y { "Selected" } else { CLAY }
                    },
                )?,
                |v| q * v,
            )];
            for k in 0..11 {
                let t = -0.5 + 0.1 * f64::from(k);
                let len = if k % 5 == 0 { 0.16 } else { 0.08 };
                let side = q * DVec3::Z;
                let a = along * t + side * 0.13 + DVec3::Y * 0.045;
                parts.push(tube(&[a, a - side * len], 0.018, 6, "Ink")?);
            }
            merge(parts)?
        }
        Sample::ProtractorTool => {
            let arc: Vec<(f64, f64)> = (0..=16)
                .map(|k| {
                    let a = std::f64::consts::PI * f64::from(k) / 16.;
                    (0.55 * a.cos(), -0.25 + 0.55 * a.sin())
                })
                .collect();
            let mut parts = vec![slab(&arc, 0.1, CLAY)?];
            for k in 1..8 {
                let a = std::f64::consts::PI * f64::from(k) / 8.;
                let (c, s) = (a.cos(), a.sin());
                parts.push(bar(
                    0.42 * c,
                    -0.25 + 0.42 * s,
                    0.52 * c,
                    -0.25 + 0.52 * s,
                    0.03,
                    0.14,
                    "Ink",
                )?);
            }
            parts.push(bar(0., -0.25, 0.3, 0.12, 0.05, 0.16, "Selected")?);
            symbol(parts)?
        }
        Sample::DimensionsTool => {
            let c = DVec3::new(0., -0.08, 0.);
            let h = 0.3;
            let f = DVec3::new(0., 0., 0.12);
            let r = DVec3::new(0.12, 0., 0.);
            merge(vec![
                cube_at(c, 2. * h, CLAY)?,
                two_way(
                    c + DVec3::new(-h, -h, h) + f,
                    c + DVec3::new(h, -h, h) + f,
                    0.035,
                    "New",
                )?,
                two_way(
                    c + DVec3::new(h, -h, h) + r,
                    c + DVec3::new(h, -h, -h) + r,
                    0.035,
                    "New",
                )?,
                two_way(
                    c + DVec3::new(h, -h, -h) + r,
                    c + DVec3::new(h, h, -h) + r,
                    0.035,
                    "New",
                )?,
            ])?
        }
        Sample::SnappingToggle => {
            let mut parts = magnet(flat(0., 0.05), 0.34)?;
            parts.push(ball(flat(0., -0.05) + toward(0.1), 0.1, "Selected")?);
            merge(parts)?
        }
        Sample::PaintTarget => {
            let mut parts = vec![image_tile(0., 0., 0.55, CLAY)?];
            for (r, tag, z) in [
                (0.42, "Axis X", 0.0),
                (0.3, CLAY, 0.03),
                (0.18, "Axis X", 0.06),
            ] {
                let pts: Vec<(f64, f64)> = (0..24)
                    .map(|k| {
                        let a = std::f64::consts::TAU * f64::from(k) / 24.;
                        (r * a.cos(), r * a.sin())
                    })
                    .collect();
                parts.push(deformed(slab(&pts, 0.06, tag)?, move |v| v + DVec3::Z * z));
            }
            symbol(parts)?
        }
        Sample::PaintAirbrush => {
            let can = deformed(
                merge(vec![
                    revolve(
                        &[
                            (0., -0.3),
                            (0.16, -0.3),
                            (0.16, 0.2),
                            (0.1, 0.28),
                            (0., 0.28),
                        ],
                        24,
                        false,
                        CLAY,
                    )?,
                    revolve(
                        &[(0., 0.28), (0.05, 0.28), (0.05, 0.36), (0., 0.36)],
                        12,
                        false,
                        "Ink",
                    )?,
                ])?,
                |v| v + flat(-0.32, 0.12),
            );
            let mut parts = vec![can];
            for (k, (x, y)) in [
                (0.05, 0.3),
                (0.15, 0.22),
                (0.12, 0.38),
                (0.25, 0.3),
                (0.28, 0.15),
                (0.35, 0.4),
                (0.4, 0.25),
                (0.2, 0.45),
            ]
            .into_iter()
            .enumerate()
            {
                parts.push(ball(
                    flat(x, y) + toward(0.05 * k as f64 / 8.),
                    0.045,
                    "Axis X",
                )?);
            }
            parts.push(deformed(
                symbol(vec![paint_stroke(
                    &[(-0.3, -0.35), (0.0, -0.25), (0.35, -0.4)],
                    0.07,
                )?])?,
                |v| v + DVec3::Y * -0.05,
            ));
            merge(parts)?
        }
        Sample::PaintPaintbrush => {
            let d = flat(0.6, 0.75).normalize();
            let tip = flat(-0.2, -0.22);
            merge(vec![
                symbol(vec![
                    image_tile(0., -0.05, 0.5, CLAY)?,
                    paint_stroke(&[(-0.45, -0.3), (-0.2, -0.1), (0.05, -0.32)], 0.07)?,
                ])?,
                deformed(
                    revolve(
                        &[(0., 0.), (0.08, 0.06), (0.09, 0.18), (0., 0.18)],
                        16,
                        false,
                        "Axis X",
                    )?,
                    |v| tip + toward(0.3) + glam::DQuat::from_rotation_arc(DVec3::Y, d) * v,
                ),
                tube(
                    &[tip + toward(0.3) + d * 0.18, tip + toward(0.3) + d * 0.3],
                    0.085,
                    12,
                    CLAY,
                )?,
                tube(
                    &[tip + toward(0.3) + d * 0.3, tip + toward(0.3) + d * 0.85],
                    0.06,
                    12,
                    "Selected",
                )?,
            ])?
        }
        Sample::PaintEraser => {
            let mut parts = vec![symbol(vec![
                image_tile(0., 0., 0.55, CLAY)?,
                paint_stroke(&[(-0.45, -0.1), (-0.25, 0.0)], 0.08)?,
                paint_stroke(&[(0.12, 0.05), (0.45, 0.15)], 0.08)?,
            ])?];
            let q = glam::DQuat::from_rotation_y(-0.4);
            parts.push(deformed(
                merge(vec![
                    block_by(
                        DVec3::new(-0.18, 0., -0.1),
                        DVec3::new(0.18, 0.14, 0.1),
                        "Axis X",
                    )?,
                    block_by(
                        DVec3::new(-0.19, 0.14, -0.11),
                        DVec3::new(0.19, 0.3, 0.11),
                        CLAY,
                    )?,
                ])?,
                move |v| q * v + flat(-0.04, -0.05) + toward(0.3),
            ));
            merge(parts)?
        }
        Sample::PaintClone => symbol(vec![
            image_tile(0., 0., 0.55, CLAY)?,
            paint_stroke(&[(-0.42, 0.15), (-0.3, 0.32), (-0.15, 0.18)], 0.06)?,
            paint_stroke(&[(0.12, -0.3), (0.24, -0.13), (0.39, -0.27)], 0.06)?,
            arrow(
                DVec3::new(-0.2, 0.0, 0.06),
                DVec3::new(0.1, -0.12, 0.06),
                0.045,
                "New",
            )?,
            deformed(
                slab(
                    &(0..20)
                        .map(|k| {
                            let a = std::f64::consts::TAU * f64::from(k) / 20.;
                            (-0.3 + 0.07 * a.cos(), 0.22 + 0.07 * a.sin())
                        })
                        .collect::<Vec<_>>(),
                    0.04,
                    "Ink",
                )?,
                |v| v + DVec3::Z * 0.1,
            ),
        ])?,
        Sample::PaintLine => symbol(vec![
            image_tile(0., 0., 0.55, CLAY)?,
            bar(-0.4, -0.35, 0.4, 0.35, 0.09, 0.1, "Axis X")?,
            ball(DVec3::new(-0.4, -0.35, 0.05), 0.08, "Selected")?,
            ball(DVec3::new(0.4, 0.35, 0.05), 0.08, "Selected")?,
        ])?,
        Sample::PaintFill => {
            let q = glam::DQuat::from_rotation_z(-0.7);
            merge(vec![
                symbol(vec![
                    image_tile(0., -0.1, 0.45, CLAY)?,
                    slab(
                        &[(-0.38, -0.5), (0.38, -0.5), (0.38, -0.05), (-0.38, -0.05)],
                        0.07,
                        "Axis X",
                    )?,
                ])?,
                deformed(
                    revolve(
                        &[
                            (0., -0.16),
                            (0.14, -0.16),
                            (0.19, 0.16),
                            (0.15, 0.16),
                            (0.11, -0.12),
                            (0., -0.12),
                        ],
                        24,
                        false,
                        CLAY,
                    )?,
                    move |v| q * v + flat(-0.18, 0.34) + toward(0.3),
                ),
                ball(flat(0.06, 0.2) + toward(0.3), 0.06, "Axis X")?,
            ])?
        }
        Sample::PaintLinearGradient => {
            let mut parts = stripes(
                -0.55,
                -0.45,
                0.55,
                0.45,
                &["Axis X", "Selected", "Glow", CLAY],
                0.06,
            )?;
            parts.push(arrow(
                DVec3::new(-0.42, 0., 0.08),
                DVec3::new(0.45, 0., 0.08),
                0.045,
                "Ink",
            )?);
            symbol(parts)?
        }
        Sample::PaintRadialGradient => {
            let mut parts = vec![image_tile(0., 0., 0.55, CLAY)?];
            for (r, tag, z) in [
                (0.46, "Glow", 0.0),
                (0.32, "Selected", 0.02),
                (0.18, "Axis X", 0.04),
            ] {
                let pts: Vec<(f64, f64)> = (0..32)
                    .map(|k| {
                        let a = std::f64::consts::TAU * f64::from(k) / 32.;
                        (r * a.cos(), r * a.sin())
                    })
                    .collect();
                parts.push(deformed(slab(&pts, 0.05, tag)?, move |v| v + DVec3::Z * z));
            }
            symbol(parts)?
        }
        Sample::PaintSmudge => symbol(vec![
            image_tile(0., 0., 0.55, CLAY)?,
            slab(
                &[(-0.42, -0.12), (-0.18, -0.24), (0.42, 0.0), (-0.18, 0.24)],
                0.06,
                "Axis X",
            )?,
            slab(
                &[
                    (-0.4, -0.18),
                    (-0.22, -0.22),
                    (-0.16, 0.0),
                    (-0.22, 0.22),
                    (-0.4, 0.18),
                ],
                0.1,
                "Axis X",
            )?,
            arrow(
                DVec3::new(-0.2, -0.38, 0.06),
                DVec3::new(0.4, -0.38, 0.06),
                0.045,
                "New",
            )?,
        ])?,
        Sample::PaintBlur => merge(vec![
            symbol(vec![
                image_tile(0., -0.05, 0.5, CLAY)?,
                paint_stroke(&[(-0.4, -0.25), (0.0, -0.1), (0.4, -0.3)], 0.1)?,
            ])?,
            deformed(
                revolve(
                    &[
                        (0., -0.2),
                        (0.17, -0.14),
                        (0.2, 0.0),
                        (0.12, 0.14),
                        (0., 0.3),
                    ],
                    32,
                    false,
                    "New",
                )?,
                |v| v + flat(0.1, 0.25) + toward(0.3),
            ),
        ])?,
        Sample::PaintSharpen => merge(vec![
            symbol(vec![
                image_tile(0., -0.05, 0.5, CLAY)?,
                paint_stroke(&[(-0.4, -0.25), (0.0, -0.1), (0.4, -0.3)], 0.06)?,
            ])?,
            deformed(
                revolve(&[(0., -0.22), (0.18, -0.22), (0., 0.28)], 4, false, "New")?,
                |v| v + flat(0.05, 0.22) + toward(0.3),
            ),
        ])?,
        Sample::PaintLasso => {
            let loop_pts: Vec<DVec3> = (0..=40)
                .map(|k| {
                    let a = std::f64::consts::TAU * f64::from(k) / 40.;
                    let r = 0.36 + 0.06 * (3. * a).sin();
                    DVec3::new(r * a.cos(), 0.08 + r * a.sin() * 0.8, 0.06)
                })
                .collect();
            // The fill is a plain ellipse inside the loop (a slab must be convex).
            let fill: Vec<(f64, f64)> = (0..32)
                .map(|k| {
                    let a = std::f64::consts::TAU * f64::from(k) / 32.;
                    (0.3 * a.cos(), 0.08 + 0.24 * a.sin())
                })
                .collect();
            symbol(vec![
                image_tile(0., 0., 0.55, CLAY)?,
                slab(&fill, 0.04, "Selected")?,
                tube(&loop_pts, 0.035, 8, "Ink")?,
                tube(
                    &through(
                        &[
                            DVec3::new(0.3, -0.16, 0.06),
                            DVec3::new(0.38, -0.4, 0.06),
                            DVec3::new(0.5, -0.5, 0.06),
                        ],
                        6,
                    ),
                    0.035,
                    8,
                    "Ink",
                )?,
            ])?
        }
        Sample::PaintSavePreset => merge(vec![
            deformed(
                brush_tip(&[(0.5, -0.02), (0.5, 0.04), (0.3, 0.18), (0., 0.22)])?,
                |v| v * 0.6 + DVec3::Y * 0.35,
            ),
            arrow(
                DVec3::new(0., 0.28, 0.),
                DVec3::new(0., -0.12, 0.),
                0.06,
                "New",
            )?,
            box_by_normal(
                DVec3::new(-0.42, -0.5, -0.42),
                DVec3::new(0.42, -0.25, 0.42),
                |n| {
                    if n == DVec3::Y { "Ink" } else { CLAY }
                },
            )?,
        ])?,
        Sample::PaintNozzle => {
            let mut parts = vec![deformed(
                revolve(
                    &[(0., 0.24), (0.06, 0.24), (0.2, -0.04), (0., -0.04)],
                    24,
                    false,
                    CLAY,
                )?,
                |v| v + flat(-0.3, 0.3),
            )];
            for (x, y, tag) in [
                (-0.1, 0.05, "Axis X"),
                (0.15, 0.15, "Selected"),
                (0.05, -0.25, "New"),
                (0.35, -0.1, "Axis Y"),
                (0.32, -0.42, "Axis X"),
                (-0.2, -0.35, "Selected"),
            ] {
                parts.push(deformed(cube_at(DVec3::ZERO, 0.14, tag)?, move |v| {
                    glam::DQuat::from_rotation_y(x * 4.) * v + flat(x, y)
                }));
            }
            merge(parts)?
        }
        Sample::InkImage => merge(vec![
            symbol(vec![
                image_tile(0.12, 0.05, 0.42, CLAY)?,
                slab(&[(-0.25, -0.3), (0.2, -0.3), (-0.05, 0.08)], 0.06, "Axis Y")?,
                slab(&[(0.05, -0.3), (0.5, -0.3), (0.3, 0.0)], 0.06, "Axis Y")?,
                ball(DVec3::new(0.32, 0.25, 0.03), 0.07, "Glow")?,
            ])?,
            ink_drop(flat(-0.38, -0.12) + toward(0.35), 0.62)?,
        ])?,
        Sample::InkParametric => {
            let lift = toward(0.1);
            merge(vec![
                ink_drop(flat(-0.32, 0.1) + toward(0.3), 0.7)?,
                tube(
                    &[flat(0.0, 0.3) + lift, flat(0.58, 0.3) + lift],
                    0.04,
                    8,
                    CLAY,
                )?,
                ball(flat(0.4, 0.3) + lift, 0.08, "Selected")?,
                tube(
                    &[flat(0.0, 0.0) + lift, flat(0.58, 0.0) + lift],
                    0.04,
                    8,
                    CLAY,
                )?,
                ball(flat(0.15, 0.0) + lift, 0.08, "Selected")?,
                tube(
                    &[flat(0.0, -0.3) + lift, flat(0.58, -0.3) + lift],
                    0.04,
                    8,
                    CLAY,
                )?,
                ball(flat(0.3, -0.3) + lift, 0.08, "Selected")?,
            ])?
        }
        Sample::InkRandom => {
            let q = glam::DQuat::from_rotation_y(0.3);
            let mut parts = vec![
                ink_drop(flat(-0.32, 0.1) + toward(0.3), 0.7)?,
                deformed(cube_at(DVec3::ZERO, 0.42, CLAY)?, move |v| {
                    q * v + flat(0.3, -0.15)
                }),
            ];
            for p in [
                DVec3::new(0., 0.215, 0.),
                DVec3::new(0.1, 0.215, 0.1),
                DVec3::new(-0.1, 0.215, -0.1),
            ] {
                parts.push(ball(q * p + flat(0.3, -0.15), 0.045, "Ink")?);
            }
            merge(parts)?
        }
        Sample::InkProjection => {
            let d = flat(1., -0.4).normalize();
            merge(vec![
                ink_drop(flat(0.3, 0.12) + toward(0.3), 0.6)?,
                cube_at(flat(-0.45, 0.2), 0.26, CLAY)?,
                deformed(
                    revolve(&[(0., 0.), (0.26, 0.55), (0., 0.55)], 32, false, "Glow")?,
                    move |v| flat(-0.32, 0.15) + glam::DQuat::from_rotation_arc(DVec3::Y, d) * v,
                ),
            ])?
        }
        Sample::AddColorTexture => {
            let mut parts = stripes(-0.5, -0.5, 0.3, 0.3, &["Axis X", "Axis Y", "Axis Z"], 0.08)?;
            parts.push(bar(0.22, 0.4, 0.58, 0.4, 0.1, 0.16, "New")?);
            parts.push(bar(0.4, 0.22, 0.4, 0.58, 0.1, 0.16, "New")?);
            symbol(parts)?
        }
        Sample::AddDisplacementTexture => {
            let mut parts = vec![heightfield(
                32,
                0.42,
                |x, z| 0.08 * ((x * 12.).sin() * (z * 12.).sin()).max(0.),
                |_, _| CLAY,
            )?];
            parts.extend(plus(DVec3::new(0.0, 0.42, 0.0), 0.36, "New")?);
            merge(parts)?
        }
        Sample::AddMaskTexture => {
            let mut parts = stripes(-0.5, -0.5, 0.3, 0.3, &["Ink", "Glow"], 0.08)?;
            parts.push(bar(0.22, 0.4, 0.58, 0.4, 0.1, 0.16, "New")?);
            parts.push(bar(0.4, 0.22, 0.4, 0.58, 0.1, 0.16, "New")?);
            symbol(parts)?
        }
        Sample::ImageInvert => {
            let disc = |cx: f64, cy: f64| -> Vec<(f64, f64)> {
                (0..24)
                    .map(|k| {
                        let a = std::f64::consts::TAU * f64::from(k) / 24.;
                        (cx + 0.12 * a.cos(), cy + 0.12 * a.sin())
                    })
                    .collect()
            };
            symbol(vec![
                image_tile(-0.3, 0.25, 0.26, CLAY)?,
                deformed(slab(&disc(-0.3, 0.25), 0.06, "Ink")?, |v| {
                    v + DVec3::Z * 0.02
                }),
                image_tile(0.3, -0.25, 0.26, "Ink")?,
                deformed(slab(&disc(0.3, -0.25), 0.06, CLAY)?, |v| {
                    v + DVec3::Z * 0.02
                }),
                arrow(
                    DVec3::new(-0.1, 0.0, 0.05),
                    DVec3::new(0.12, -0.0, 0.05),
                    0.045,
                    "New",
                )?,
            ])?
        }
        Sample::ImageClear => symbol(vec![
            image_tile(0., 0., 0.55, CLAY)?,
            paint_stroke(&[(-0.4, -0.2), (-0.1, 0.2), (0.3, -0.1)], 0.09)?,
            bar(-0.45, -0.45, 0.45, 0.45, 0.09, 0.3, "Ink")?,
            bar(-0.45, 0.45, 0.45, -0.45, 0.09, 0.3, "Ink")?,
        ])?,
        Sample::ImageExpandSeams => {
            let mut parts = vec![
                image_tile(0., 0., 0.55, CLAY)?,
                slab(
                    &[
                        (-0.22, -0.16),
                        (0.14, -0.24),
                        (0.25, 0.08),
                        (0.0, 0.28),
                        (-0.26, 0.14),
                    ],
                    0.12,
                    "Selected",
                )?,
            ];
            for (dx, dy) in [(1., 0.2), (-1., 0.1), (0.1, 1.), (0.2, -1.)] {
                let d = DVec3::new(dx, dy, 0.).normalize();
                parts.push(arrow(
                    d * 0.26 + DVec3::Z * 0.06,
                    d * 0.5 + DVec3::Z * 0.06,
                    0.04,
                    "New",
                )?);
            }
            symbol(parts)?
        }
        Sample::ImageSetResolution => {
            let mut parts = vec![image_tile(-0.08, 0.08, 0.42, CLAY)?];
            for k in 1..4 {
                let t = -0.5 + 0.21 * f64::from(k);
                parts.push(bar(t + 0.0, -0.34, t, 0.5, 0.025, 0.1, "Ink")?);
                parts.push(bar(-0.5, t + 0.16, 0.34, t + 0.16, 0.025, 0.1, "Ink")?);
            }
            parts.push(two_way(
                DVec3::new(-0.5, -0.5, 0.05),
                DVec3::new(0.34, -0.5, 0.05),
                0.04,
                "New",
            )?);
            parts.push(two_way(
                DVec3::new(0.5, -0.34, 0.05),
                DVec3::new(0.5, 0.5, 0.05),
                0.04,
                "New",
            )?);
            symbol(parts)?
        }
        Sample::ImageFlatten => {
            let mut parts = Vec::new();
            for (k, tag) in ["Axis X", "Selected", CLAY].into_iter().enumerate() {
                let y = 0.42 - 0.1 * k as f64;
                parts.push(block_by(
                    DVec3::new(-0.3, y - 0.02, -0.3) + flat(-0.25, 0.),
                    DVec3::new(0.3, y + 0.02, 0.3) + flat(-0.25, 0.),
                    tag,
                )?);
            }
            parts.push(arrow(flat(-0.25, 0.08), flat(0.05, -0.18), 0.05, "New")?);
            parts.push(box_by_normal(
                DVec3::new(-0.3, -0.45, -0.3) + flat(0.32, 0.),
                DVec3::new(0.3, -0.37, 0.3) + flat(0.32, 0.),
                |n| if n == DVec3::Y { "Selected" } else { CLAY },
            )?);
            merge(parts)?
        }
        Sample::DuplicateTransform => {
            let mut parts = Vec::new();
            for (k, x) in [-0.42, 0.0, 0.42].into_iter().enumerate() {
                let c = flat(x, -0.1 - 0.0 * x);
                parts.push(if k == 1 {
                    cube_at(c, 0.28, "Selected")?
                } else {
                    block(c, 0.28, "New")?
                });
            }
            let c = flat(0., -0.1) + DVec3::Y * 0.16;
            parts.push(arrow(c, c + DVec3::Y * 0.42, 0.045, "Axis Y")?);
            parts.push(arrow(c, c + DVec3::X * 0.36, 0.045, "Axis X")?);
            parts.push(arrow(c, c + DVec3::Z * 0.36, 0.045, "Axis Z")?);
            merge(parts)?
        }
        Sample::TackTool => merge(vec![
            heightfield(8, 0.55, |_, _| 0., |_, _| CLAY)?,
            cube_at(DVec3::new(0., 0.14, 0.), 0.28, "Selected")?,
            tube(
                &[DVec3::new(0., 0.05, 0.), DVec3::new(0., 0.55, 0.)],
                0.025,
                8,
                "Ink",
            )?,
            ball(DVec3::new(0., 0.6, 0.), 0.1, "Axis X")?,
        ])?,
        Sample::SolidDrill | Sample::AxisDrill => {
            let mut parts = vec![
                box_by_normal(
                    DVec3::new(-0.42, -0.36, -0.42),
                    DVec3::new(0.42, -0.06, 0.42),
                    |_| CLAY,
                )?,
                deformed(
                    revolve(
                        &[(0., -0.5), (0.18, -0.5), (0.18, 0.3), (0., 0.3)],
                        6,
                        false,
                        "New",
                    )?,
                    |v| v + DVec3::new(0.05, 0., 0.05),
                ),
            ];
            if sample == Sample::AxisDrill {
                parts.push(arrow(
                    DVec3::new(0.05, 0.32, 0.05),
                    DVec3::new(0.05, 0.75, 0.05),
                    0.05,
                    "Axis Y",
                )?);
            }
            merge(parts)?
        }
        Sample::CurveBoolean => {
            let (ca, cb, r) = (flat(-0.18, 0.05), flat(0.18, -0.05), 0.34);
            let a = circle_points(ca, r, 48);
            let b = circle_points(cb, r, 48);
            let outside = |pts: &[DVec3], c: DVec3| -> Vec<Vec<DVec3>> {
                let mut runs: Vec<Vec<DVec3>> = vec![Vec::new()];
                for &p in pts {
                    if p.distance(c) > r {
                        runs.last_mut().unwrap().push(p + toward(0.05));
                    } else if !runs.last().unwrap().is_empty() {
                        runs.push(Vec::new());
                    }
                }
                runs.into_iter().filter(|r| r.len() > 1).collect()
            };
            let mut parts = vec![tube(&a, 0.03, 8, CLAY)?, tube(&b, 0.03, 8, CLAY)?];
            for run in outside(&a, cb).into_iter().chain(outside(&b, ca)) {
                parts.push(tube(&run, 0.05, 10, "Selected")?);
            }
            merge(parts)?
        }
        Sample::AutoRetopology => {
            let mut parts = vec![ball(DVec3::ZERO, 0.42, CLAY)?];
            for k in 1..5 {
                let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * f64::from(k) / 5.;
                let (y, r) = (0.44 * a.sin(), 0.44 * a.cos());
                let ring: Vec<DVec3> = (0..=16)
                    .map(|j| {
                        let t = -std::f64::consts::FRAC_PI_4
                            + std::f64::consts::PI * f64::from(j) / 16.;
                        DVec3::new(r * t.cos(), y, -r * t.sin())
                    })
                    .collect();
                parts.push(tube(&ring, 0.02, 6, "New")?);
            }
            for j in 0..5 {
                let t = -std::f64::consts::FRAC_PI_4 + std::f64::consts::PI * f64::from(j) / 4.;
                let meridian: Vec<DVec3> = (0..=16)
                    .map(|k| {
                        let a = -std::f64::consts::FRAC_PI_2
                            + std::f64::consts::PI * f64::from(k) / 16.;
                        DVec3::new(
                            0.44 * a.cos() * t.cos(),
                            0.44 * a.sin(),
                            -0.44 * a.cos() * t.sin(),
                        )
                    })
                    .collect();
                parts.push(tube(&meridian, 0.02, 6, "New")?);
            }
            merge(parts)?
        }
        Sample::RetopoSketch => {
            let path = through(
                &[
                    DVec3::new(-0.45, 0.02, 0.2),
                    DVec3::new(0., 0.02, -0.05),
                    DVec3::new(0.45, 0.02, 0.15),
                ],
                6,
            );
            let mut parts = vec![heightfield(8, 0.55, |_, _| 0., |_, _| CLAY)?];
            for w in path.windows(2).step_by(2) {
                let mid = (w[0] + w[1]) * 0.5;
                parts.push(block_by(
                    mid - DVec3::new(0.06, 0.0, 0.1),
                    mid + DVec3::new(0.06, 0.05, 0.1),
                    "New",
                )?);
            }
            parts.push(tube(
                &path
                    .iter()
                    .map(|p| *p + DVec3::Y * 0.08)
                    .collect::<Vec<_>>(),
                0.03,
                8,
                "Selected",
            )?);
            merge(parts)?
        }
        Sample::RetopoEdgeLock => {
            let mut parts = vec![
                heightfield(8, 0.55, |_, _| 0., |_, _| CLAY)?,
                tube(
                    &[DVec3::new(-0.5, 0.03, 0.3), DVec3::new(0.5, 0.03, -0.3)],
                    0.045,
                    8,
                    "Selected",
                )?,
            ];
            parts.extend(padlock(DVec3::new(0., 0.3, 0.), 0.56)?);
            merge(parts)?
        }
        Sample::RetopoEdgeFlow => {
            let ring: Vec<DVec3> = (0..=40)
                .map(|k| {
                    let a = std::f64::consts::TAU * f64::from(k) / 40.;
                    DVec3::new(0.36 * a.cos(), 0.03, 0.36 * a.sin())
                })
                .collect();
            merge(vec![
                heightfield(8, 0.55, |_, _| 0., |_, _| CLAY)?,
                tube(&ring[..34], 0.045, 8, "New")?,
                arrow(ring[32], ring[35] + (ring[35] - ring[33]), 0.05, "New")?,
            ])?
        }
        Sample::CurveFreeze => {
            let path = through(
                &[
                    flat(-0.6, -0.3),
                    flat(-0.2, 0.2),
                    flat(0.2, -0.1),
                    flat(0.6, 0.35),
                ],
                10,
            );
            let n = path.len();
            merge(vec![
                tube(&path[..n / 2 + 1], 0.05, 10, "New")?,
                ribbon(&path[n / 2..], 0.3, CLAY)?,
            ])?
        }
        Sample::CurveMakeOpen => {
            let path = through(
                &[
                    flat(-0.55, -0.3),
                    flat(-0.2, 0.25),
                    flat(0.2, -0.15),
                    flat(0.55, 0.3),
                ],
                10,
            );
            merge(vec![
                tube(&path, 0.05, 10, "New")?,
                ball(path[0], 0.1, "Selected")?,
                ball(*path.last().unwrap(), 0.1, "Selected")?,
            ])?
        }
        Sample::CurveMakeClosed => {
            let mut parts = vec![tube(
                &circle_points(DVec3::ZERO, 0.45, 48),
                0.05,
                10,
                "New",
            )?];
            for k in 0..4 {
                let a = std::f64::consts::FRAC_PI_2 * f64::from(k) + 0.4;
                parts.push(ball(flat(0.45 * a.cos(), 0.45 * a.sin()), 0.08, CLAY)?);
            }
            merge(parts)?
        }
        Sample::CurveMakeFill => {
            let pts: Vec<(f64, f64)> = (0..32)
                .map(|k| {
                    let a = std::f64::consts::TAU * f64::from(k) / 32.;
                    (0.42 * a.cos(), 0.42 * a.sin())
                })
                .collect();
            merge(vec![
                symbol(vec![slab(&pts, 0.04, "New")?])?,
                tube(&circle_points(toward(0.05), 0.47, 48), 0.045, 10, CLAY)?,
            ])?
        }
        Sample::EdgesToCurves => {
            let edges = [
                flat(-0.6, -0.1),
                flat(-0.4, 0.25),
                flat(-0.15, -0.05),
                flat(-0.0, 0.3),
            ];
            let mut parts = vec![tube(&edges, 0.04, 8, "Selected")?];
            for &e in &edges {
                parts.push(ball(e, 0.06, "Selected")?);
            }
            parts.push(arrow(flat(0.0, 0.05), flat(0.2, -0.12), 0.045, "New")?);
            parts.push(tube(
                &through(
                    &[
                        flat(0.15, -0.45),
                        flat(0.3, -0.15),
                        flat(0.45, -0.4),
                        flat(0.6, -0.05),
                    ],
                    10,
                ),
                0.05,
                10,
                "New",
            )?);
            merge(parts)?
        }
        Sample::CurveOffsetOpen | Sample::CurveOffsetTrio => {
            let base = [
                flat(-0.55, -0.4),
                flat(-0.15, 0.05),
                flat(0.2, -0.2),
                flat(0.55, 0.2),
            ];
            let mut parts = vec![tube(&through(&base, 10), 0.05, 10, CLAY)?];
            let offsets: &[f64] = if sample == Sample::CurveOffsetTrio {
                &[0.18, 0.36, 0.54]
            } else {
                &[0.25]
            };
            for &d in offsets {
                let shifted: Vec<DVec3> = base.iter().map(|p| *p + flat(-0.0, d)).collect();
                parts.push(tube(&through(&shifted, 10), 0.045, 10, "New")?);
            }
            merge(parts)?
        }
        Sample::CurveOffsetClosed => merge(vec![
            tube(&circle_points(DVec3::ZERO, 0.28, 40), 0.05, 10, CLAY)?,
            tube(&circle_points(DVec3::ZERO, 0.5, 48), 0.045, 10, "New")?,
        ])?,
        Sample::CurveConvert => {
            let path = through(
                &[
                    flat(-0.55, -0.3),
                    flat(-0.2, 0.25),
                    flat(0.2, -0.15),
                    flat(0.55, 0.3),
                ],
                10,
            );
            merge(vec![
                tube(&path, 0.045, 10, "New")?,
                ball(flat(-0.55, -0.3), 0.09, CLAY)?,
                ball(flat(-0.2, 0.25), 0.09, CLAY)?,
                cube_at(flat(0.2, -0.15), 0.17, "Selected")?,
                cube_at(flat(0.55, 0.3), 0.17, "Selected")?,
            ])?
        }
        Sample::BezierTangent => {
            let path = through(&[flat(-0.6, -0.3), flat(0., 0.1), flat(0.6, -0.25)], 12);
            let k = flat(0., 0.1);
            merge(
                curve_parts(&path, &[k], &[(k, flat(0.34, 0.12))])?
                    .into_iter()
                    .chain([
                        tube(
                            &[k + toward(0.05), k - flat(0.34, 0.12) + toward(0.05)],
                            0.03,
                            8,
                            "Selected",
                        )?,
                        ball(k - flat(0.34, 0.12), 0.07, "Selected")?,
                    ])
                    .collect(),
            )?
        }
        Sample::CurveColor => {
            let path = through(
                &[
                    flat(-0.6, 0.1),
                    flat(-0.25, 0.45),
                    flat(0.15, 0.2),
                    flat(0.5, 0.45),
                ],
                10,
            );
            let mut parts = vec![tube(&path, 0.05, 10, "New")?];
            for (k, tag) in ["Axis X", "Selected", "Axis Z"].into_iter().enumerate() {
                parts.push(cube_at(flat(-0.3 + 0.3 * k as f64, -0.3), 0.22, tag)?);
            }
            merge(parts)?
        }
        Sample::CurveWinding => {
            let mut parts = Vec::new();
            for (cx, r) in [(-0.3, 0.26), (0.3, 0.26)] {
                let pts = circle_points(flat(cx, 0.), r, 40);
                parts.push(tube(&pts[..30], 0.045, 8, "New")?);
                parts.push(arrow(pts[28], pts[31] + (pts[31] - pts[29]), 0.05, "New")?);
            }
            merge(parts)?
        }
        Sample::EditCut => {
            let mut parts = Vec::new();
            for (a, b) in visible_cube_edges(DVec3::new(0., -0.18, 0.), 0.46) {
                parts.extend(dashed(a, b, 2)?);
            }
            parts.push(cube_at(
                DVec3::new(0., -0.18, 0.) + flat(0.3, 0.42),
                0.4,
                "Selected",
            )?);
            merge(parts)?
        }
        Sample::EditPaste => {
            let board = block_by(
                DVec3::new(-0.38, -0.5, -0.06),
                DVec3::new(0.38, 0.45, 0.0),
                CLAY,
            )?;
            let q = glam::DQuat::from_rotation_y(std::f64::consts::FRAC_PI_4);
            merge(vec![
                deformed(board, move |v| q * v),
                deformed(
                    block_by(
                        DVec3::new(-0.16, 0.38, -0.08),
                        DVec3::new(0.16, 0.52, 0.04),
                        "Ink",
                    )?,
                    move |v| q * v,
                ),
                block(DVec3::new(0.0, -0.08, 0.0) + toward(0.25), 0.36, "New")?,
            ])?
        }
        Sample::PasteTool => merge(vec![
            heightfield(8, 0.55, |_, _| 0., |_, _| CLAY)?,
            block(DVec3::new(0., 0.18, 0.), 0.34, "New")?,
            arrow(
                DVec3::new(0., 0.75, 0.),
                DVec3::new(0., 0.38, 0.),
                0.05,
                "New",
            )?,
        ])?,
        Sample::DrawPatch => {
            let h = |x: f64, z: f64| 0.12 * (1. - (x * x + z * z) / 0.5);
            let mut parts = vec![heightfield(16, 0.4, h, |_, _| "New")?];
            for (a, b) in [
                ((-0.4, -0.4), (0.4, -0.4)),
                ((0.4, -0.4), (0.4, 0.4)),
                ((0.4, 0.4), (-0.4, 0.4)),
                ((-0.4, 0.4), (-0.4, -0.4)),
            ] {
                let pts: Vec<DVec3> = (0..=8)
                    .map(|k| {
                        let t = f64::from(k) / 8.;
                        let (x, z) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                        DVec3::new(x, h(x, z) + 0.02, z)
                    })
                    .collect();
                parts.push(tube(&pts, 0.04, 8, "Selected")?);
            }
            merge(parts)?
        }
        Sample::SolidSketchTool => {
            let path = through(
                &[
                    flat(-0.55, -0.35),
                    flat(-0.15, 0.2),
                    flat(0.25, -0.1),
                    flat(0.55, 0.35),
                ],
                12,
            );
            let n = path.len();
            merge(vec![
                tube_with(&path[..n * 2 / 3], |t| 0.06 + 0.1 * t, 16, CLAY)?,
                tube(&path[n * 2 / 3 - 1..], 0.04, 8, "Selected")?,
            ])?
        }
        Sample::DeformPush => {
            let mut parts = vec![cube_at(DVec3::ZERO, 0.6, CLAY)?];
            for a in [DVec3::X, DVec3::Y, DVec3::Z] {
                parts.push(arrow(a * 0.3, a * 0.62, 0.05, "New")?);
            }
            merge(parts)?
        }
        Sample::DeformSmooth => {
            let ball_mesh = ball(DVec3::ZERO, 0.45, CLAY)?;
            deformed(ball_mesh, |v| {
                let rough = 1. - smooth_step(-0.2, 0.2, v.x - v.z);
                v * (1. + rough * 0.12 * (v.x * 30.).sin() * (v.y * 30.).cos())
            })
        }
        Sample::ElementMove => merge(vec![
            soft_patch(0.0)?,
            ball(DVec3::new(0., 0.05, 0.), 0.07, "Selected")?,
            two_way(
                DVec3::new(-0.34, 0.06, 0.),
                DVec3::new(0.34, 0.06, 0.),
                0.04,
                "New",
            )?,
            two_way(
                DVec3::new(0., 0.06, -0.34),
                DVec3::new(0., 0.06, 0.34),
                0.04,
                "New",
            )?,
        ])?,
        Sample::ElementPush => merge(vec![
            soft_patch(-0.2)?,
            arrow(
                DVec3::new(0., 0.5, 0.),
                DVec3::new(0., -0.12, 0.),
                0.05,
                "New",
            )?,
        ])?,
        Sample::DeformFlex => {
            let path = through(
                &[
                    DVec3::new(0., -0.55, 0.),
                    DVec3::new(0.0, -0.2, 0.),
                    flat(0.28, 0.1),
                    DVec3::new(0., 0.4, 0.),
                    DVec3::new(0., 0.6, 0.),
                ],
                8,
            );
            merge(vec![
                tube(&path, 0.15, 20, CLAY)?,
                ball(flat(0.28, 0.1), 0.12, "Selected")?,
                arrow(
                    flat(0.42, 0.1) + toward(0.1),
                    flat(0.68, 0.1) + toward(0.1),
                    0.05,
                    "New",
                )?,
            ])?
        }
        Sample::DeformJitter => {
            let mut parts = Vec::new();
            for i in 0..3 {
                for j in 0..3 {
                    let (x, z) = (-0.36 + 0.36 * f64::from(i), -0.36 + 0.36 * f64::from(j));
                    let wob = ((i * 7 + j * 3) % 5) as f64 / 5. - 0.4;
                    let q = glam::DQuat::from_rotation_y(wob * 1.2)
                        * glam::DQuat::from_rotation_x(wob * 0.6);
                    let c = DVec3::new(x + wob * 0.08, wob * 0.12, z - wob * 0.06);
                    parts.push(deformed(
                        cube_at(
                            DVec3::ZERO,
                            0.22,
                            if i == 1 && j == 1 { "Selected" } else { CLAY },
                        )?,
                        move |v| c + q * v,
                    ));
                }
            }
            merge(parts)?
        }
        Sample::LinearAlign => {
            let mut parts = vec![tube(&[flat(-0.6, -0.3), flat(0.6, 0.3)], 0.03, 8, "New")?];
            for (t, off) in [(-0.5, 0.0), (-0.2, 0.25), (0.1, 0.0), (0.4, -0.25)] {
                let on = flat(t, t * 0.5);
                if off == 0. {
                    parts.push(ball(on, 0.09, "Selected")?);
                } else {
                    let from = on + flat(0., off);
                    parts.push(ball(from, 0.08, CLAY)?);
                    parts.push(arrow(
                        from + flat(0., -off.signum() * 0.09),
                        on + flat(0., off.signum() * 0.1),
                        0.035,
                        "New",
                    )?);
                }
            }
            merge(parts)?
        }
        Sample::RadialAlign => {
            let mut parts = vec![tube(&circle_points(DVec3::ZERO, 0.42, 48), 0.03, 8, "New")?];
            for k in 0..6 {
                let a = std::f64::consts::TAU * f64::from(k) / 6. + 0.3;
                parts.push(ball(
                    flat(0.42 * a.cos(), 0.42 * a.sin()),
                    0.09,
                    "Selected",
                )?);
            }
            merge(parts)?
        }
        Sample::DeformQuantize => heightfield(
            32,
            0.55,
            |x, z| 0.13 * ((x + z) * 2.2 + 2.).floor().clamp(0., 4.),
            |_, _| CLAY,
        )?,
        Sample::DeformSculpt => merge(vec![
            heightfield(
                40,
                0.55,
                |x, z| 0.24 * bell(((x - 0.1).powi(2) + (z + 0.1).powi(2)).sqrt(), 0.22),
                |_, _| CLAY,
            )?,
            brush_ring(0.1, -0.1, 0.27, 0.22)?,
        ])?,
        Sample::SoftDrag => merge(vec![
            soft_patch(0.28)?,
            arrow(
                DVec3::new(0., 0.32, 0.),
                DVec3::new(0.0, 0.32, 0.) + flat(0.45, 0.2),
                0.05,
                "New",
            )?,
        ])?,
        Sample::SoftMove => merge(vec![
            soft_patch(0.28)?,
            arrow(
                DVec3::new(0., 0.32, 0.),
                DVec3::new(0., 0.75, 0.),
                0.055,
                "New",
            )?,
        ])?,
        Sample::SoftSelectionMove | Sample::SoftSelectionTransform => {
            let c = DVec3::new(0., 0.3, 0.);
            let mut parts = vec![soft_patch(0.28)?];
            for (a, tag) in [
                (DVec3::X, "Axis X"),
                (DVec3::Y, "Axis Y"),
                (DVec3::Z, "Axis Z"),
            ] {
                parts.push(arrow(c, c + a * 0.42, 0.04, tag)?);
                if sample == Sample::SoftSelectionTransform {
                    parts.push(block(c + a * 0.26, 0.08, tag)?);
                }
            }
            if sample == Sample::SoftSelectionTransform {
                let ring: Vec<DVec3> = (0..=40)
                    .map(|k| {
                        let t = std::f64::consts::TAU * f64::from(k) / 40.;
                        c + DVec3::new(0.3 * t.cos(), 0., 0.3 * t.sin())
                    })
                    .collect();
                parts.push(tube(&ring, 0.025, 8, "Axis Y")?);
            }
            merge(parts)?
        }
        Sample::SoftSelectionRotate => {
            let c = DVec3::new(0., 0.3, 0.);
            let ring = |axis: DVec3, tag: &str| -> Result<Mesh> {
                let side = axis.any_orthonormal_vector();
                let up = axis.cross(side);
                let pts: Vec<DVec3> = (0..=40)
                    .map(|k| {
                        let t = std::f64::consts::TAU * f64::from(k) / 40.;
                        c + (side * t.cos() + up * t.sin()) * 0.3
                    })
                    .collect();
                tube(&pts, 0.025, 8, tag)
            };
            merge(vec![
                soft_patch(0.28)?,
                ring(DVec3::X, "Axis X")?,
                ring(DVec3::Y, "Axis Y")?,
                ring(DVec3::Z, "Axis Z")?,
            ])?
        }
        Sample::SoftSelectionScale => {
            let c = DVec3::new(0., 0.3, 0.);
            let mut parts = vec![soft_patch(0.28)?];
            for (a, tag) in [
                (DVec3::X, "Axis X"),
                (DVec3::Y, "Axis Y"),
                (DVec3::Z, "Axis Z"),
            ] {
                parts.push(tube(&[c, c + a * 0.36], 0.025, 8, tag)?);
                parts.push(block(c + a * 0.38, 0.1, tag)?);
            }
            merge(parts)?
        }
        Sample::DeformSwirl => {
            let spiral: Vec<DVec3> = (0..=60)
                .map(|k| {
                    let t = f64::from(k) / 60.;
                    let a = t * std::f64::consts::TAU * 1.6;
                    let r = 0.05 + 0.4 * t;
                    DVec3::new(r * a.cos(), 0.03, r * a.sin())
                })
                .collect();
            merge(vec![
                heightfield(8, 0.55, |_, _| 0., |_, _| CLAY)?,
                tube(&spiral, 0.045, 8, "New")?,
            ])?
        }
        Sample::DeformVortex => {
            let helix: Vec<DVec3> = (0..=80)
                .map(|k| {
                    let t = f64::from(k) / 80.;
                    let a = t * std::f64::consts::TAU * 3.;
                    let r = 0.08 + 0.4 * t;
                    DVec3::new(r * a.cos(), -0.5 + t, r * a.sin())
                })
                .collect();
            tube(&helix, 0.05, 8, "New")?
        }
        Sample::RadialSweepTool => {
            let arc: Vec<DVec3> = (0..=30)
                .map(|k| {
                    let a = 1.5 * std::f64::consts::PI * f64::from(k) / 30.;
                    DVec3::new(0.38 * a.cos(), -0.1, 0.38 * a.sin())
                })
                .collect();
            merge(vec![
                tube(&arc, 0.14, 16, CLAY)?,
                block_by(
                    DVec3::new(0.24, -0.26, -0.01),
                    DVec3::new(0.52, 0.06, 0.03),
                    "Selected",
                )?,
                tube(
                    &[DVec3::new(0., -0.5, 0.), DVec3::new(0., 0.5, 0.)],
                    0.03,
                    8,
                    "Axis Y",
                )?,
            ])?
        }
        Sample::EdgeSliceTool => {
            let h = 0.3;
            merge(vec![
                cube_at(DVec3::ZERO, 2. * h, CLAY)?,
                tube(
                    &[
                        DVec3::new(-h, h + 0.01, -0.1),
                        DVec3::new(h + 0.01, h + 0.01, 0.15),
                        DVec3::new(h + 0.01, -h, 0.0),
                    ],
                    0.035,
                    8,
                    "New",
                )?,
            ])?
        }
        Sample::PolygonSliceTool => symbol(vec![
            slab(
                &[(-0.5, -0.38), (0.45, -0.45), (0.5, 0.4), (-0.42, 0.45)],
                0.08,
                CLAY,
            )?,
            bar(-0.6, 0.3, 0.6, -0.3, 0.06, 0.14, "New")?,
        ])?,
        Sample::CurveSliceTool => {
            let h = 0.3;
            let pts: Vec<DVec3> = (0..=16)
                .map(|k| {
                    let t = f64::from(k) / 16.;
                    DVec3::new(-h + 2. * h * t, h + 0.01, 0.12 * (t * 6.).sin())
                })
                .collect();
            merge(vec![
                cube_at(DVec3::ZERO, 2. * h, CLAY)?,
                tube(&pts, 0.035, 8, "New")?,
            ])?
        }
        Sample::PenSliceTool => {
            let h = 0.3;
            let pts = [
                DVec3::new(-h, h + 0.01, 0.1),
                DVec3::new(-0.05, h + 0.01, -0.15),
                DVec3::new(0.12, h + 0.01, 0.12),
                DVec3::new(h, h + 0.01, -0.05),
            ];
            let mut parts = vec![
                cube_at(DVec3::ZERO, 2. * h, CLAY)?,
                tube(&pts, 0.035, 8, "New")?,
            ];
            for p in pts {
                parts.push(ball(p, 0.055, "Selected")?);
            }
            merge(parts)?
        }
        Sample::AxisSliceTool => merge(vec![
            cube_at(DVec3::ZERO, 0.6, CLAY)?,
            block_by(
                DVec3::new(-0.01, -0.45, -0.45),
                DVec3::new(0.01, 0.45, 0.45),
                "New",
            )?,
            arrow(
                DVec3::new(0.0, 0., 0.0),
                DVec3::new(0.65, 0., 0.0),
                0.05,
                "Axis X",
            )?,
        ])?,
        Sample::PrimitiveSliceTool => {
            let h = 0.3;
            let ring: Vec<DVec3> = (0..=40)
                .map(|k| {
                    let t = std::f64::consts::TAU * f64::from(k) / 40.;
                    DVec3::new(0.18 * t.cos(), h + 0.01, 0.18 * t.sin())
                })
                .collect();
            merge(vec![
                cube_at(DVec3::ZERO, 2. * h, CLAY)?,
                tube(&ring, 0.035, 8, "New")?,
            ])?
        }
        Sample::FreezeSubdivision => merge(vec![
            ball(flat(-0.32, 0.22), 0.24, CLAY)?,
            arrow(flat(-0.08, 0.0), flat(0.12, -0.18), 0.05, "New")?,
            faceted_ball(flat(0.32, -0.25), 0.26, 6, 4, "Selected")?,
        ])?,
        Sample::SdsSubdivide => {
            let mut parts = vec![ball(DVec3::ZERO, 0.36, CLAY)?];
            for (a, b) in visible_cube_edges(DVec3::ZERO, 0.8) {
                parts.push(tube(&[a, b], 0.025, 6, "Ink")?);
            }
            merge(parts)?
        }
        Sample::SubdivideSmooth => {
            let mut parts = vec![faceted_ball(DVec3::ZERO, 0.45, 12, 8, CLAY)?];
            for k in 1..4 {
                let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * f64::from(k) / 4.;
                let pts: Vec<DVec3> = (0..=24)
                    .map(|j| {
                        let t = std::f64::consts::TAU * f64::from(j) / 24.;
                        DVec3::new(
                            0.46 * a.cos() * t.cos(),
                            0.46 * a.sin(),
                            0.46 * a.cos() * t.sin(),
                        )
                    })
                    .collect();
                parts.push(tube(&pts, 0.025, 6, "New")?);
            }
            merge(parts)?
        }
        Sample::SubdivideFaceted => {
            let mut parts = vec![cube_at(DVec3::ZERO, 0.7, CLAY)?];
            parts.extend(cube_cross_lines(DVec3::ZERO, 0.7, "New")?);
            merge(parts)?
        }
        Sample::SubdivideOptions => {
            let mut parts = vec![cube_at(flat(-0.15, 0.1), 0.5, CLAY)?];
            parts.extend(cube_cross_lines(flat(-0.15, 0.1), 0.5, "New")?);
            for (y, k) in [(-0.3, 0.35), (-0.48, 0.5)] {
                parts.push(tube(
                    &[flat(0.0, y) + toward(0.3), flat(0.6, y) + toward(0.3)],
                    0.03,
                    8,
                    CLAY,
                )?);
                parts.push(ball(flat(k, y) + toward(0.3), 0.07, "Selected")?);
            }
            merge(parts)?
        }
        Sample::Unsubdivide => {
            let mut parts = vec![cube_at(DVec3::ZERO, 0.7, CLAY)?];
            parts.extend(cube_cross_lines(DVec3::ZERO, 0.7, "Ink")?);
            parts.push(minus(flat(0.38, 0.42), 0.3, "Ink")?);
            merge(parts)?
        }
        Sample::FlattenNgons => {
            let hex: Vec<(f64, f64)> = (0..6)
                .map(|k| {
                    let a = std::f64::consts::TAU * f64::from(k) / 6.;
                    (0.42 * a.cos(), 0.3 * a.sin())
                })
                .collect();
            symbol(vec![
                slab(&hex, 0.08, "Selected")?,
                arrow(
                    DVec3::new(0., 0.58, 0.05),
                    DVec3::new(0., 0.33, 0.05),
                    0.045,
                    "New",
                )?,
                arrow(
                    DVec3::new(0., -0.58, 0.05),
                    DVec3::new(0., -0.33, 0.05),
                    0.045,
                    "New",
                )?,
            ])?
        }
        Sample::PolyReduct => merge(vec![
            faceted_ball(flat(-0.32, 0.22), 0.25, 24, 16, CLAY)?,
            arrow(flat(-0.08, 0.0), flat(0.12, -0.18), 0.05, "New")?,
            faceted_ball(flat(0.32, -0.25), 0.25, 5, 3, CLAY)?,
        ])?,
        Sample::VertexCreate => {
            let mut parts = vec![heightfield(4, 0.5, |_, _| 0., |_, _| CLAY)?];
            parts.push(ball(DVec3::new(0., 0.14, 0.), 0.1, "New")?);
            parts.extend(plus(DVec3::new(0.3, 0.3, -0.3), 0.3, "New")?);
            merge(parts)?
        }
        Sample::TransformGizmo => {
            let mut parts = vec![ball(DVec3::ZERO, 0.1, CLAY)?];
            for (a, tag) in [
                (DVec3::X, "Axis X"),
                (DVec3::Y, "Axis Y"),
                (DVec3::Z, "Axis Z"),
            ] {
                parts.push(arrow(a * 0.1, a * 0.62, 0.045, tag)?);
                parts.push(block(a * 0.4, 0.09, tag)?);
            }
            let ring: Vec<DVec3> = (0..=40)
                .map(|k| {
                    let t = std::f64::consts::TAU * f64::from(k) / 40.;
                    DVec3::new(0.32 * t.cos(), 0., 0.32 * t.sin())
                })
                .collect();
            parts.push(tube(&ring, 0.025, 8, "Axis Y")?);
            merge(parts)?
        }
        // The transform row matches the old flat icons' layout (Jason,
        // 2026-11-24): the same cube and axis colours (X red to the right,
        // the depth axis green to the left, up blue), rendered.
        Sample::MoveTool => merge(row_axes(1.0, 1.24, false)?)?,
        Sample::ScaleTool => merge(row_axes(1.0, 1.08, true)?)?,
        Sample::TransformTool => {
            let mut parts = row_axes(0.62, 0.9, false)?;
            parts.push(tube(&circle_points(DVec3::ZERO, 0.93, 64), 0.022, 8, CLAY)?);
            merge(parts)?
        }
        Sample::RotateTool => {
            // Three curved arrows round the cube, as the old flat icon (Jason
            // picked this over 3D rings, 2026-11-24): red up the left side,
            // green down the right, blue a plain line along the bottom.
            let mut parts = vec![cube_at(DVec3::ZERO, 0.6, CLAY)?];
            for (a0, a1, rx, ry, tag) in [
                (235.0_f64, 92.0_f64, 0.64, 0.7, "Axis X"),
                (62.0, -78.0, 0.62, 0.68, "Axis Y"),
                (196.0, 345.0, 0.72, 0.4, "Axis Z"),
            ] {
                let pts: Vec<DVec3> = (0..=32)
                    .map(|k| {
                        let a = (a0 + (a1 - a0) * f64::from(k) / 32.).to_radians();
                        flat(rx * a.cos(), ry * a.sin() - 0.03) + toward(0.5)
                    })
                    .collect();
                let n = pts.len();
                if tag == "Axis Z" {
                    parts.push(tube(&pts, 0.044, 10, tag)?);
                } else {
                    parts.push(tube(&pts[..n - 2], 0.044, 10, tag)?);
                    parts.push(arrow(
                        pts[n - 3],
                        pts[n - 1] + (pts[n - 1] - pts[n - 3]),
                        0.054,
                        tag,
                    )?);
                }
            }
            merge(parts)?
        }
        Sample::ActionCenterIcon => {
            let mut parts = vec![cube_at(DVec3::ZERO, 0.6, CLAY)?];
            let c = DVec3::new(0., 0.3, 0.) + DVec3::Y * 0.01;
            parts.push(tube(
                &[c - DVec3::X * 0.42, c + DVec3::X * 0.42],
                0.025,
                8,
                "Ink",
            )?);
            parts.push(tube(
                &[c - DVec3::Z * 0.42, c + DVec3::Z * 0.42],
                0.025,
                8,
                "Ink",
            )?);
            parts.push(ball(c, 0.1, "Selected")?);
            merge(parts)?
        }
        Sample::FalloffIcon => {
            let mut parts = Vec::new();
            for k in 0..6 {
                let x = -0.5 + 0.2 * f64::from(k);
                let h = 0.85 * bell(f64::from(k) * 0.2, 0.55) + 0.05;
                parts.push(slab(
                    &[
                        (x, -0.45),
                        (x + 0.16, -0.45),
                        (x + 0.16, -0.45 + h),
                        (x, -0.45 + h),
                    ],
                    0.16,
                    if k == 0 { "Selected" } else { CLAY },
                )?);
            }
            parts.push(graph_curve(
                -0.5,
                0.65,
                |x| -0.45 + 0.85 * bell(x + 0.42, 0.55) + 0.12,
                0.035,
                "New",
            )?);
            symbol(parts)?
        }
        Sample::SymmetryIcon => {
            let mut parts = vec![block_by(
                DVec3::new(-0.01, -0.5, -0.5),
                DVec3::new(0.01, 0.5, 0.5),
                "New",
            )?];
            parts.push(cube_at(DVec3::new(-0.3, 0., 0.), 0.32, "Selected")?);
            parts.push(cube_at(DVec3::new(0.3, 0., 0.), 0.32, "Selected")?);
            merge(parts)?
        }
        Sample::WorkplaneIcon => {
            let mut parts = vec![box_by_normal(
                DVec3::new(-0.5, -0.05, -0.5),
                DVec3::new(0.5, 0.0, 0.5),
                |_| CLAY,
            )?];
            for k in 1..5 {
                let t = -0.5 + 0.2 * f64::from(k);
                parts.push(tube(
                    &[DVec3::new(t, 0.01, -0.5), DVec3::new(t, 0.01, 0.5)],
                    0.015,
                    6,
                    "Ink",
                )?);
                parts.push(tube(
                    &[DVec3::new(-0.5, 0.01, t), DVec3::new(0.5, 0.01, t)],
                    0.015,
                    6,
                    "Ink",
                )?);
            }
            parts.push(arrow(DVec3::ZERO, DVec3::Y * 0.55, 0.05, "Axis Y")?);
            merge(parts)?
        }
        Sample::ScriptActionIcon => {
            let mut parts = vec![slab(
                &[(-0.42, -0.55), (0.42, -0.55), (0.42, 0.55), (-0.42, 0.55)],
                0.08,
                CLAY,
            )?];
            for (k, w) in [0.5, 0.35, 0.55, 0.3].into_iter().enumerate() {
                let y = 0.38 - 0.18 * k as f64;
                parts.push(bar(-0.3, y, -0.3 + w, y, 0.05, 0.12, "Ink")?);
            }
            parts.push(pointer(0.15, -0.3, 0.32, 1., "New")?);
            symbol(parts)?
        }
        Sample::DragSnapIcon | Sample::DragSnapRigid => {
            let mut parts = magnet(flat(-0.3, 0.12), 0.24)?;
            if sample == Sample::DragSnapRigid {
                parts.push(cube_at(flat(0.25, 0.25), 0.22, "Selected")?);
                parts.push(cube_at(flat(0.45, -0.1), 0.22, "Selected")?);
                parts.push(tube(
                    &[flat(0.25, 0.25), flat(0.45, -0.1)],
                    0.035,
                    8,
                    "Ink",
                )?);
            } else {
                parts.push(cube_at(flat(0.35, 0.05), 0.28, "Selected")?);
            }
            parts.push(arrow(flat(0.3, -0.42), flat(-0.1, -0.42), 0.05, "New")?);
            merge(parts)?
        }
        Sample::PlanarRotateSnap | Sample::PlanarRotateSnapAxis => {
            let ring: Vec<DVec3> = (0..=40)
                .map(|k| {
                    let t = 0.3 + 5.4 * f64::from(k) / 40.;
                    DVec3::new(0.42 * t.cos(), -0.1, 0.42 * t.sin())
                })
                .collect();
            let n = ring.len();
            let mut parts = vec![
                box_by_normal(
                    DVec3::new(-0.5, -0.2, -0.5),
                    DVec3::new(0.5, -0.15, 0.5),
                    |_| CLAY,
                )?,
                tube(&ring[..n - 2], 0.04, 8, "New")?,
                arrow(
                    ring[n - 3],
                    ring[n - 1] + (ring[n - 1] - ring[n - 3]),
                    0.045,
                    "New",
                )?,
            ];
            for k in 0..8 {
                let t = std::f64::consts::TAU * f64::from(k) / 8.;
                parts.push(ball(
                    DVec3::new(0.42 * t.cos(), -0.1, 0.42 * t.sin()),
                    0.05,
                    "Selected",
                )?);
            }
            if sample == Sample::PlanarRotateSnapAxis {
                parts.push(arrow(
                    DVec3::new(0., -0.15, 0.),
                    DVec3::new(0., 0.55, 0.),
                    0.05,
                    "Axis Y",
                )?);
            }
            merge(parts)?
        }
        Sample::ScaleAbsolute => merge(vec![
            cube_at(flat(-0.1, 0.1), 0.5, CLAY)?,
            arrow(
                flat(0.15, 0.35) + toward(0.25),
                flat(0.45, 0.6) + toward(0.25),
                0.05,
                "New",
            )?,
            two_way(
                flat(-0.4, -0.38) + toward(0.3),
                flat(0.25, -0.38) + toward(0.3),
                0.04,
                "Ink",
            )?,
        ])?,
        Sample::SizeAbsolute => {
            let h = 0.3;
            merge(vec![
                cube_at(DVec3::ZERO, 2. * h, "Selected")?,
                two_way(
                    DVec3::new(-h, -h, h + 0.12),
                    DVec3::new(h, -h, h + 0.12),
                    0.04,
                    "New",
                )?,
                two_way(
                    DVec3::new(h + 0.12, -h, h),
                    DVec3::new(h + 0.12, -h, -h),
                    0.04,
                    "New",
                )?,
                two_way(
                    DVec3::new(h + 0.12, -h, -h),
                    DVec3::new(h + 0.12, h, -h),
                    0.04,
                    "New",
                )?,
            ])?
        }
        Sample::AbsoluteScaling => {
            let mut parts = vec![cube_at(flat(0.0, 0.25), 0.4, CLAY)?];
            parts.push(tube(
                &[flat(-0.6, -0.35), flat(0.6, -0.35)],
                0.09,
                4,
                "Selected",
            )?);
            for k in 0..9 {
                let x = -0.48 + 0.12 * f64::from(k);
                let l = if k % 2 == 0 { 0.13 } else { 0.07 };
                parts.push(tube(
                    &[
                        flat(x, -0.35) + toward(0.09),
                        flat(x, -0.35 + l) + toward(0.09),
                    ],
                    0.022,
                    6,
                    "Ink",
                )?);
            }
            merge(parts)?
        }
        Sample::AdvancedHandles => {
            let mut parts = gizmo(true, false, false)?;
            for (a, b, tag) in [
                (DVec3::X, DVec3::Y, "Axis Z"),
                (DVec3::Y, DVec3::Z, "Axis X"),
                (DVec3::Z, DVec3::X, "Axis Y"),
            ] {
                let c = (a + b) * 0.25;
                let n = a.cross(b);
                parts.push(block_by(
                    c - (a + b) * 0.07 - n * 0.01,
                    c + (a + b) * 0.07 + n * 0.01,
                    tag,
                )?);
            }
            merge(parts)?
        }
        Sample::BugIcon => {
            let mut parts = vec![
                deformed(ball(DVec3::ZERO, 0.3, "Axis X")?, |v| {
                    v * DVec3::new(1., 0.7, 1.3)
                }),
                ball(DVec3::new(0., 0.02, 0.42), 0.15, "Ink")?,
                tube(
                    &[DVec3::new(0., 0.22, -0.38), DVec3::new(0., 0.22, 0.3)],
                    0.02,
                    6,
                    "Ink",
                )?,
            ];
            for z in [-0.18, 0.05, 0.25] {
                for s in [-1., 1.] {
                    parts.push(tube(
                        &[
                            DVec3::new(s * 0.25, -0.05, z),
                            DVec3::new(s * 0.5, -0.2, z + 0.05),
                        ],
                        0.025,
                        6,
                        "Ink",
                    )?);
                }
            }
            merge(parts)?
        }
        Sample::RenderIcon => merge(vec![
            box_by_normal(
                DVec3::new(-0.55, -0.4, -0.55),
                DVec3::new(0.55, -0.32, 0.55),
                |_| CLAY,
            )?,
            ball(DVec3::new(0.0, -0.06, 0.0), 0.26, CLAY)?,
            ball(DVec3::new(-0.3, 0.5, -0.3), 0.13, "Glow")?,
        ])?,
        Sample::TagMaterial
        | Sample::TagPart
        | Sample::TagSmoothingGroup
        | Sample::TagSelectionSet => {
            let mut parts = tag_label(-0.12, 0.12, 0.9)?;
            let at = DVec3::new(0.32, -0.3, 0.12);
            match sample {
                Sample::TagMaterial => parts.push(ball(at, 0.2, "Axis X")?),
                Sample::TagPart => parts.push(slab(
                    &[(0.14, -0.48), (0.5, -0.48), (0.5, -0.12), (0.14, -0.12)],
                    0.3,
                    "Selected",
                )?),
                Sample::TagSmoothingGroup => parts.push(ball(at, 0.2, "New")?),
                _ => {
                    for (dx, dy) in [(-0.12, 0.0), (0.0, 0.12), (0.12, 0.0), (0.0, -0.12)] {
                        parts.push(ball(at + DVec3::new(dx, dy, 0.), 0.07, "Selected")?);
                    }
                }
            }
            symbol(parts)?
        }
        Sample::TreeOutputItem => symbol(vec![
            image_tile(-0.15, 0.05, 0.4, CLAY)?,
            arrow(
                DVec3::new(0.0, 0.05, 0.1),
                DVec3::new(0.6, 0.05, 0.1),
                0.06,
                "New",
            )?,
        ])?,
        Sample::TreeShaderItem => merge(vec![
            ball(DVec3::ZERO, 0.42, CLAY)?,
            ball(flat(-0.16, 0.18) + toward(0.38), 0.07, "Glow")?,
        ])?,
        Sample::TreeMaterialItem => merge(vec![
            ball(DVec3::ZERO, 0.42, "Axis X")?,
            ball(flat(-0.16, 0.18) + toward(0.38), 0.07, "Glow")?,
        ])?,
        Sample::TreeGroupItem => {
            let mut parts = Vec::new();
            for (k, tag) in [CLAY, "Selected", CLAY].into_iter().enumerate() {
                let y = 0.25 - 0.22 * k as f64;
                parts.push(block_by(
                    DVec3::new(-0.42, y - 0.04, -0.42),
                    DVec3::new(0.42, y + 0.04, 0.42),
                    tag,
                )?);
            }
            merge(parts)?
        }
        Sample::TreeTextureItem => {
            let mut parts = vec![image_tile(0., 0., 0.5, CLAY)?];
            for i in 0..4 {
                for j in 0..4 {
                    if (i + j) % 2 == 0 {
                        let (x, y) = (-0.5 + 0.25 * f64::from(i), -0.5 + 0.25 * f64::from(j));
                        parts.push(slab(
                            &[(x, y), (x + 0.25, y), (x + 0.25, y + 0.25), (x, y + 0.25)],
                            0.06,
                            "Ink",
                        )?);
                    }
                }
            }
            symbol(parts)?
        }
        Sample::TreeFolderItem => symbol(vec![
            slab(
                &[(-0.55, -0.4), (0.55, -0.4), (0.55, 0.3), (-0.55, 0.3)],
                0.14,
                "Selected",
            )?,
            slab(
                &[(-0.55, 0.28), (-0.1, 0.28), (-0.02, 0.42), (-0.55, 0.42)],
                0.12,
                "Selected",
            )?,
        ])?,
        Sample::TreeReferenceItem => {
            let mut parts = vec![deformed(image_tile(0., 0., 0.4, CLAY)?, |v| {
                v + DVec3::new(-0.1, 0.1, 0.)
            })];
            for (cx, cy) in [(0.12, -0.25), (0.38, -0.25)] {
                let pts: Vec<DVec3> = (0..=24)
                    .map(|k| {
                        let a = std::f64::consts::TAU * f64::from(k) / 24.;
                        DVec3::new(cx + 0.16 * a.cos(), cy + 0.1 * a.sin(), 0.12)
                    })
                    .collect();
                parts.push(tube(&pts, 0.04, 8, "New")?);
            }
            symbol(parts)?
        }
        Sample::TreeNodeMaterialItem => {
            let node = |x: f64, y: f64, tag: &str| {
                slab(
                    &[
                        (x - 0.16, y - 0.12),
                        (x + 0.16, y - 0.12),
                        (x + 0.16, y + 0.12),
                        (x - 0.16, y + 0.12),
                    ],
                    0.12,
                    tag,
                )
            };
            symbol(vec![
                node(-0.38, 0.28, CLAY)?,
                node(-0.38, -0.28, CLAY)?,
                node(0.36, 0.0, "Axis X")?,
                bar(-0.22, 0.28, 0.2, 0.04, 0.04, 0.06, "Ink")?,
                bar(-0.22, -0.28, 0.2, -0.04, 0.04, 0.06, "Ink")?,
            ])?
        }
        Sample::TreeEnvironmentItem => {
            let mut profile: Vec<(f64, f64)> = (0..=12)
                .map(|k| {
                    let a = std::f64::consts::FRAC_PI_2 * f64::from(k) / 12.;
                    (0.55 * a.sin(), -0.12 + 0.55 * a.cos())
                })
                .collect();
            profile.push((0., -0.12));
            merge(vec![
                revolve(&profile, 40, false, "New")?,
                revolve(
                    &[(0., -0.1), (0.66, -0.1), (0.66, -0.2), (0., -0.2)],
                    40,
                    false,
                    "Axis Y",
                )?,
            ])?
        }
        Sample::TreeUvMapItem => on_uv(vec![island(0., 0., 0.75, "New")?])?,
        Sample::TreeEffectItem => {
            let mut parts = Vec::new();
            for k in 0..4 {
                let a = std::f64::consts::PI * f64::from(k) / 4.;
                let l = if k % 2 == 0 { 0.55 } else { 0.32 };
                parts.push(bar(
                    -l * a.cos(),
                    -l * a.sin(),
                    l * a.cos(),
                    l * a.sin(),
                    0.12,
                    0.12,
                    "Glow",
                )?);
            }
            parts.push(ball(DVec3::ZERO, 0.14, "Selected")?);
            symbol(parts)?
        }
        Sample::PsdLayers => {
            let mut parts = Vec::new();
            for (k, tag) in ["Axis Z", "Axis Y", "Axis X"].into_iter().enumerate() {
                let o = 0.16 * k as f64;
                parts.push(deformed(
                    image_tile(-0.16 + o, 0.16 - o, 0.36, tag)?,
                    move |v| v + DVec3::Z * (0.1 * k as f64),
                ));
            }
            symbol(parts)?
        }
        Sample::AddBodyMuscles => {
            // A figure square on, with new muscles along its arms and legs.
            let across = DVec3::new(1., 0., -1.).normalize();
            let at = |x: f64, y: f64| across * x * 1.25 + DVec3::Y * (y * 1.2);
            let toward = DVec3::ONE.normalize();
            let mut parts = Vec::new();
            for (a, b) in [
                (at(0., -0.05), at(0., 0.45)),
                (at(-0.5, 0.3), at(0.5, 0.3)),
                (at(-0.12, -0.05), at(-0.16, -0.6)),
                (at(0.12, -0.05), at(0.16, -0.6)),
            ] {
                parts.push(tube(&[a, b], 0.05, 10, CLAY)?);
            }
            parts.push(ball(at(0., 0.52), 0.11, CLAY)?);
            for (a, b) in [
                (at(-0.45, 0.3), at(-0.1, 0.3)),
                (at(0.1, 0.3), at(0.45, 0.3)),
                (at(-0.13, -0.08), at(-0.16, -0.5)),
                (at(0.13, -0.08), at(0.16, -0.5)),
            ] {
                let path: Vec<DVec3> = (0..=12)
                    .map(|k| a.lerp(b, f64::from(k) / 12.) + toward * 0.05)
                    .collect();
                parts.push(tube_with(&path, |t| muscle_radius(t, 0.1), 16, "New")?);
            }
            merge(parts)?
        }
        Sample::MirrorMuscle => {
            // A muscle and its new mirrored twin either side of the mirror line.
            let mut parts = Vec::new();
            parts.push(tube(&[flat(0., -0.55), flat(0., 0.55)], 0.025, 8, "Ink")?);
            for (side, tag) in [(-1., CLAY), (1., "New")] {
                let a = flat(side * 0.12, -0.45);
                let b = flat(side * 0.5, 0.42);
                let path: Vec<DVec3> = (0..=16).map(|k| a.lerp(b, f64::from(k) / 16.)).collect();
                parts.push(tube_with(&path, |t| muscle_radius(t, 0.2), 20, tag)?);
            }
            merge(parts)?
        }
        Sample::Muscle => {
            // A muscle belly swelling between its two end locators.
            let (a, b) = (flat(-0.62, -0.5), flat(0.62, 0.5));
            let path: Vec<DVec3> = (0..=24).map(|k| a.lerp(b, f64::from(k) / 24.)).collect();
            let mut parts = vec![tube_with(&path, |t| muscle_radius(t, 0.33), 24, CLAY)?];
            parts.push(ball(a, 0.11, "Ink")?);
            parts.push(ball(b, 0.11, "Ink")?);
            merge(parts)?
        }
        Sample::AttachMuscles => {
            // A limb (the skinned mesh) behind, a new muscle laid on it.
            let joints = [flat(-0.62, -0.42), flat(0.08, -0.16), flat(0.55, 0.5)];
            let path = through(&joints, 16);
            let toward = DVec3::ONE.normalize();
            let behind = |v: DVec3| v - toward * 0.2;
            let mut parts = vec![deformed(tube_with(&path, |_| 0.22, 24, CLAY)?, behind)];
            let (a, b) = (flat(-0.56, -0.3), flat(0.16, -0.02));
            let belly: Vec<DVec3> = (0..=16)
                .map(|k| a.lerp(b, f64::from(k) / 16.) + toward * 0.15)
                .collect();
            parts.push(tube_with(&belly, |t| muscle_radius(t, 0.22), 20, "New")?);
            merge(parts)?
        }
        Sample::AddInfluence => {
            // A skinned limb with a new locator beside it, tied to the
            // skin it will pull.
            let path = [flat(-0.55, -0.35), flat(-0.1, -0.15), flat(0.35, -0.3)];
            let mut parts = vec![tube_with(&through(&path, 12), |_| 0.17, 24, CLAY)?];
            let c = flat(0.12, 0.45) + DVec3::ONE.normalize() * 0.2;
            parts.extend(locator(c, 0.32, "New")?);
            merge(parts)?
        }
        Sample::SelectAll => tile_grid(4, |_, _| "Selected")?,
        Sample::SelectInvert => {
            let mut parts = vec![tile_grid(4, |i, _| if i < 2 { "Selected" } else { CLAY })?];
            parts.push(two_way(flat(-0.35, 0.42), flat(0.35, 0.42), 0.05, "Ink")?);
            merge(parts)?
        }
        Sample::SelectConnected | Sample::SelectInvertConnected => {
            let (a, b) = if sample == Sample::SelectConnected {
                ("Selected", CLAY)
            } else {
                (CLAY, "Selected")
            };
            // Two islands of tiles with an empty column between.
            let mut cells = Vec::new();
            for (i, j) in [(0, 0), (0, 1), (0, 2), (0, 3), (1, 0), (1, 3)] {
                cells.push((i, j, a));
            }
            for (i, j) in [(3, 0), (3, 1), (3, 2), (2, 2)] {
                cells.push((i, j, b));
            }
            let mut parts = vec![tiles(4, &cells)?];
            if sample == Sample::SelectInvertConnected {
                parts.push(two_way(flat(-0.35, 0.42), flat(0.35, 0.42), 0.05, "Ink")?);
            }
            merge(parts)?
        }
        Sample::SelectGrow => tile_grid(4, |i, j| {
            if (1..3).contains(&i) && (1..3).contains(&j) {
                "Selected"
            } else {
                "New"
            }
        })?,
        Sample::SelectShrink => tile_grid(4, |i, j| {
            if (1..3).contains(&i) && (1..3).contains(&j) {
                "Selected"
            } else {
                "Ink"
            }
        })?,
        Sample::SelectLoop => sliced_cube(|band, n| {
            if band == 1 && n != DVec3::Y && n != -DVec3::Y {
                "Selected"
            } else {
                CLAY
            }
        })?,
        Sample::SelectRing => {
            let mut parts = vec![sliced_cube(|_, _| CLAY)?];
            let h = 0.505;
            for (x, z) in [(h, h), (h, -h), (-h, h), (h, 0.), (0., h)] {
                parts.push(tube(
                    &[DVec3::new(x, -0.16, z), DVec3::new(x, 0.16, z)],
                    0.045,
                    10,
                    "Selected",
                )?);
            }
            merge(parts)?
        }
        Sample::SelectNextLoop | Sample::SelectPreviousLoop => {
            let next = if sample == Sample::SelectNextLoop {
                2
            } else {
                0
            };
            sliced_cube(|band, n| {
                if n == DVec3::Y || n == -DVec3::Y {
                    CLAY
                } else if band == 1 {
                    "Selected"
                } else if band == next {
                    "New"
                } else {
                    CLAY
                }
            })?
        }
        Sample::SelectCloseLoop => sliced_cube(|band, n| {
            if band != 1 || n == DVec3::Y || n == -DVec3::Y {
                CLAY
            } else if n == DVec3::Z {
                "New"
            } else {
                "Selected"
            }
        })?,
        Sample::SelectMore | Sample::SelectLess => {
            let mut parts = vec![deformed(
                tile_grid(3, |i, j| if i + j < 3 { "Selected" } else { CLAY })?,
                |v| v * 0.85 + DVec3::new(-0.08, 0., -0.08),
            )];
            let at = flat(0.3, 0.4);
            if sample == Sample::SelectMore {
                parts.extend(plus(at, 0.38, "New")?);
            } else {
                parts.push(minus(at, 0.38, "Ink")?);
            }
            merge(parts)?
        }
        Sample::SelectBoundary => {
            let mut parts = vec![tile_grid(4, |_, _| CLAY)?];
            let (h, y) = (0.5, 0.03);
            let ring = [
                DVec3::new(-h, y, -h),
                DVec3::new(h, y, -h),
                DVec3::new(h, y, h),
                DVec3::new(-h, y, h),
                DVec3::new(-h, y, -h),
            ];
            parts.push(tube(&ring, 0.045, 10, "Selected")?);
            for &p in &ring[..4] {
                parts.push(ball(p, 0.045, "Selected")?);
            }
            merge(parts)?
        }
        Sample::SelectSymmetrical => {
            let mut parts = vec![tile_grid(4, |i, j| {
                if (i, j) == (0, 1) || (i, j) == (3, 1) {
                    "Selected"
                } else {
                    CLAY
                }
            })?];
            parts.push(tube(
                &[DVec3::new(0., 0.04, -0.55), DVec3::new(0., 0.04, 0.55)],
                0.035,
                10,
                "Axis X",
            )?);
            merge(parts)?
        }
        Sample::SelectBetween => tile_grid(4, |i, j| match (i, j) {
            (0, 1) | (3, 1) => "Selected",
            (1, 1) | (2, 1) => "New",
            _ => CLAY,
        })?,
        Sample::SelectShortestPath => tile_grid(4, |i, j| match (i, j) {
            (0, 0) | (3, 3) => "Selected",
            (1, 0) | (1, 1) | (2, 1) | (2, 2) | (3, 2) => "New",
            _ => CLAY,
        })?,
        Sample::SelectConditionalLoop | Sample::SelectConditionalLoopTool => {
            // The band selected round one face, stopping at a dark mark
            // on the corner.
            let mut parts = vec![sliced_cube(|band, n| {
                if band == 1 && n.x > 0.5 {
                    "Selected"
                } else {
                    CLAY
                }
            })?];
            parts.push(tube(
                &[DVec3::new(0.49, -0.2, 0.49), DVec3::new(0.49, 0.2, 0.49)],
                0.05,
                10,
                "Ink",
            )?);
            if sample == Sample::SelectConditionalLoopTool {
                parts.push(click_arrow()?);
            }
            merge(parts)?
        }
        Sample::ConvertToVertices => marked_cube("Selected", Some("New"), None)?,
        Sample::ConvertToEdges => marked_cube("Selected", None, Some("New"))?,
        Sample::ConvertToPolygons => marked_cube("New", Some("Selected"), None)?,
        Sample::SelectCoplanarTool | Sample::SelectCoplanarEdges => {
            let raised = [(3, 0), (3, 1), (2, 0)];
            let mut cells = Vec::new();
            for i in 0..4 {
                for j in 0..4 {
                    let up = raised.contains(&(i, j));
                    let tag = if up || sample == Sample::SelectCoplanarEdges {
                        CLAY
                    } else {
                        "Selected"
                    };
                    cells.push((i, j, tag, if up { 0.16 } else { 0. }));
                }
            }
            let mut parts = vec![lifted_tiles(4, &cells)?];
            if sample == Sample::SelectCoplanarEdges {
                // The lines between the level tiles.
                let y = 0.03;
                for k in [-0.25, 0.0, 0.25] {
                    parts.push(tube(
                        &[DVec3::new(-0.5, y, k), DVec3::new(0.0, y, k)],
                        0.03,
                        8,
                        "Selected",
                    )?);
                    parts.push(tube(
                        &[DVec3::new(k, y, -0.0), DVec3::new(k, y, 0.5)],
                        0.03,
                        8,
                        "Selected",
                    )?);
                }
            } else {
                parts.push(click_arrow()?);
            }
            merge(parts)?
        }
        Sample::SelectColinear => {
            let mut parts = vec![plate(0.5)?];
            for k in 0..4 {
                let t = -0.36 + 0.24 * f64::from(k);
                parts.push(ball(DVec3::new(t, 0.07, -t), 0.12, "Selected")?);
            }
            parts.push(ball(DVec3::new(0.2, 0.07, 0.3), 0.12, CLAY)?);
            parts.push(tube(
                &[DVec3::new(-0.46, 0.0, 0.46), DVec3::new(0.46, 0.0, -0.46)],
                0.03,
                8,
                "Ink",
            )?);
            merge(parts)?
        }
        Sample::SelectDiagonal => tile_grid(4, |i, j| if i == j { "Selected" } else { CLAY })?,
        Sample::SelectSharp => {
            // A roof: a block whose top pinches to a ridge along Z.
            let roof = deformed(
                box_by_normal(
                    DVec3::new(-0.45, -0.4, -0.45),
                    DVec3::new(0.45, 0.3, 0.45),
                    |_| CLAY,
                )?,
                |v| {
                    if v.y > 0.0 {
                        DVec3::new(v.x * 0.04, v.y, v.z)
                    } else {
                        v
                    }
                },
            );
            merge(vec![
                roof,
                tube(
                    &[DVec3::new(0.0, 0.31, -0.47), DVec3::new(0.0, 0.31, 0.47)],
                    0.045,
                    10,
                    "Selected",
                )?,
            ])?
        }
        Sample::SelectionSetAssign
        | Sample::SelectionSetGroup
        | Sample::SelectionSetUse
        | Sample::SelectionSetDelete => {
            let mut parts = vec![deformed(
                tile_grid(3, |i, j| if (i + j) % 2 == 0 { "Selected" } else { CLAY })?,
                |v| v * 0.85 + DVec3::new(-0.08, 0., -0.08),
            )];
            let at = flat(0.3, 0.4);
            match sample {
                Sample::SelectionSetAssign => parts.extend(plus(at, 0.38, "New")?),
                Sample::SelectionSetGroup => parts.push(block(at + toward(0.2), 0.3, "New")?),
                Sample::SelectionSetUse => {
                    parts.push(arrow(flat(0.3, 0.7), flat(0.05, 0.2), 0.06, "Selected")?)
                }
                _ => parts.push(strike(flat(-0.45, -0.25), flat(0.45, 0.3))?),
            }
            merge(parts)?
        }
        Sample::SelectLazy => {
            let mut parts = vec![tile_grid(4, |i, j| match (i, j) {
                (0, 3) | (1, 2) | (1, 3) | (2, 2) => "Selected",
                _ => CLAY,
            })?];
            parts.push(click_arrow()?);
            merge(parts)?
        }
        Sample::CenterX | Sample::CenterY | Sample::CenterZ | Sample::CenterAll => {
            // The selection centred on the axis line; a Clay ghost where
            // it was.
            let axes: &[(DVec3, &str)] = match sample {
                Sample::CenterX => &[(DVec3::X, "Axis X")],
                Sample::CenterY => &[(DVec3::Y, "Axis Y")],
                Sample::CenterZ => &[(DVec3::Z, "Axis Z")],
                _ => &[
                    (DVec3::X, "Axis X"),
                    (DVec3::Y, "Axis Y"),
                    (DVec3::Z, "Axis Z"),
                ],
            };
            let mut parts = vec![block(DVec3::ZERO, 0.46, "Selected")?];
            for &(d, tag) in axes {
                parts.push(tube(&[-d * 0.5, d * 0.5], 0.04, 10, tag)?);
            }
            if let [(d, _)] = axes {
                parts.push(block(*d * 0.36, 0.28, CLAY)?);
            }
            merge(parts)?
        }
        Sample::VertexDropWeld => {
            let mut parts = vec![plate(0.5)?];
            parts.push(dot(0.25, 0.25, "Selected")?);
            for (x, z) in [(-0.35, 0.2), (0.2, -0.35)] {
                parts.push(dot(x, z, CLAY)?);
                parts.push(plate_arrow(
                    (x, z),
                    (0.25 + (x - 0.25) * 0.35, 0.25 + (z - 0.25) * 0.35),
                    "Ink",
                )?);
            }
            merge(parts)?
        }
        Sample::VertexMakePolygon => {
            let s = 0.33;
            let mut parts = vec![plate(0.5)?];
            parts.push(tagged_box(
                DVec3::new(-s, -0.05, -s),
                DVec3::new(s, -0.01, s),
                "New",
                "New",
                "New",
            )?);
            for (x, z) in [(-s, -s), (s, -s), (s, s), (-s, s)] {
                parts.push(dot(x, z, "Selected")?);
            }
            merge(parts)?
        }
        Sample::VertexShow => marked_cube(CLAY, Some("Ink"), None)?,
        Sample::VertexSplit => {
            let mut parts = wire_quads(&[(0, 0)])?;
            parts.push(dot(-0.07, -0.07, "Selected")?);
            parts.push(dot(0.09, 0.09, "New")?);
            merge(parts)?
        }
        Sample::VertexSplitEdge => {
            let mut parts = vec![plate(0.5)?];
            parts.push(wire((-0.45, 0.0), (-0.1, 0.0), CLAY)?);
            parts.push(wire((0.1, 0.0), (0.45, 0.0), CLAY)?);
            parts.push(dot(-0.1, 0.0, "Selected")?);
            parts.push(dot(0.1, 0.0, "New")?);
            merge(parts)?
        }
        Sample::PolygonSplit => {
            let s = 0.36;
            let mut parts = vec![plate(0.5)?];
            for (a, b) in [
                ((-s, -s), (s, -s)),
                ((s, -s), (s, s)),
                ((s, s), (-s, s)),
                ((-s, s), (-s, -s)),
            ] {
                parts.push(wire(a, b, CLAY)?);
            }
            parts.push(wire((-s, -s), (s, s), "New")?);
            parts.push(dot(-s, -s, "Selected")?);
            parts.push(dot(s, s, "Selected")?);
            parts.push(dot(s, -s, CLAY)?);
            parts.push(dot(-s, s, CLAY)?);
            merge(parts)?
        }
        Sample::VertexSetPosition | Sample::EdgeSetPosition => {
            let mut parts = vec![plate(0.5)?];
            parts.extend(locator(DVec3::new(0.0, 0.2, 0.0), 0.42, "Ink")?);
            if sample == Sample::VertexSetPosition {
                parts.push(ball(DVec3::new(0.0, 0.2, 0.0), 0.12, "Selected")?);
            } else {
                parts.push(tube(
                    &[DVec3::new(-0.3, 0.2, 0.3), DVec3::new(0.3, 0.2, -0.3)],
                    0.06,
                    10,
                    "Selected",
                )?);
            }
            merge(parts)?
        }
        Sample::VertexAlign => {
            let mut parts = vec![plate(0.5)?, wire((-0.45, 0.0), (0.45, 0.0), "Ink")?];
            for x in [-0.33, 0.0, 0.33] {
                parts.push(dot(x, 0.0, "Selected")?);
            }
            for (x, z) in [(-0.33, 0.32), (0.33, -0.32)] {
                parts.push(dot(x, z, CLAY)?);
                parts.push(plate_arrow((x, z), (x, z * 0.3), "Ink")?);
            }
            merge(parts)?
        }
        Sample::VertexJoin => {
            let mut parts = vec![plate(0.5)?];
            parts.push(wire((-0.33, 0.25), (0.33, -0.25), "New")?);
            parts.push(dot(-0.33, 0.25, "Selected")?);
            parts.push(dot(0.33, -0.25, "Selected")?);
            merge(parts)?
        }
        Sample::VertexJoinAveraged => {
            let mut parts = vec![plate(0.5)?];
            for (x, z) in [(-0.38, 0.28), (0.38, -0.28)] {
                parts.push(dot(x, z, CLAY)?);
                parts.push(plate_arrow((x, z), (x * 0.35, z * 0.35), "Ink")?);
            }
            parts.push(dot(0.0, 0.0, "Selected")?);
            merge(parts)?
        }
        Sample::VertexCollapse | Sample::EdgeCollapse => {
            let mut parts = vec![plate(0.5)?];
            if sample == Sample::EdgeCollapse {
                parts.push(wire((-0.38, 0.0), (0.38, 0.0), "Selected")?);
                for x in [-0.38, 0.38] {
                    parts.push(plate_arrow((x, 0.12), (x * 0.3, 0.12), "Ink")?);
                }
            } else {
                for (x, z) in [(-0.38, 0.0), (0.38, 0.0), (0.0, -0.38), (0.0, 0.38)] {
                    parts.push(dot(x, z, CLAY)?);
                    parts.push(plate_arrow((x, z), (x * 0.35, z * 0.35), "Ink")?);
                }
            }
            parts.push(dot(0.0, 0.0, "New")?);
            merge(parts)?
        }
        Sample::VertexRemove => {
            let mut parts = wire_quads(&[(0, 0)])?;
            parts.push(dot(0.0, 0.0, "Selected")?);
            parts.push(strike(flat(-0.3, -0.2), flat(0.3, 0.2))?);
            merge(parts)?
        }
        Sample::VertexRemoveEdge => {
            let mut parts = vec![plate(0.5)?, wire((-0.42, 0.0), (0.42, 0.0), CLAY)?];
            parts.push(dot(-0.42, 0.0, CLAY)?);
            parts.push(dot(0.42, 0.0, CLAY)?);
            parts.push(dot(0.0, 0.0, "Selected")?);
            parts.push(strike(flat(-0.22, -0.18), flat(0.22, 0.18))?);
            merge(parts)?
        }
        Sample::VertexReorderIndex => {
            let mut parts = vec![plate(0.5)?];
            for (x, z) in [(-0.3, 0.3), (0.3, 0.3), (0.3, -0.3), (-0.3, -0.3)] {
                parts.push(dot(x, z, "Selected")?);
            }
            parts.extend(turn_arrow(DVec3::new(0.0, 0.15, 0.0), 0.22, "Ink")?);
            merge(parts)?
        }
        Sample::VertexSyncIndex => {
            let mut parts = vec![plate(0.5)?];
            for k in 0..3 {
                let x = -0.3 + 0.3 * f64::from(k);
                parts.push(dot(x, -0.3, "Selected")?);
                parts.push(dot(x, 0.3, "New")?);
                parts.push(wire((x, -0.2), (x, 0.2), "Ink")?);
            }
            merge(parts)?
        }
        Sample::EdgeGrowQuads => {
            let mut cells = Vec::new();
            for i in 0..4 {
                for j in 0..2 {
                    cells.push((i, j, CLAY, 0.));
                }
                cells.push((i, 2, "New", 0.));
            }
            merge(vec![
                lifted_tiles(4, &cells)?,
                tube(
                    &[DVec3::new(-0.5, 0.04, 0.0), DVec3::new(0.5, 0.04, 0.0)],
                    0.04,
                    10,
                    "Selected",
                )?,
            ])?
        }
        Sample::EdgeFillQuads => {
            let mut cells = Vec::new();
            for i in 0..4 {
                for j in 0..4 {
                    let inner = (1..3).contains(&i) && (1..3).contains(&j);
                    cells.push((i, j, if inner { "New" } else { CLAY }, 0.));
                }
            }
            let (h, y) = (0.25, 0.04);
            let ring = [
                DVec3::new(-h, y, -h),
                DVec3::new(h, y, -h),
                DVec3::new(h, y, h),
                DVec3::new(-h, y, h),
                DVec3::new(-h, y, -h),
            ];
            merge(vec![
                lifted_tiles(4, &cells)?,
                tube(&ring, 0.04, 10, "Selected")?,
            ])?
        }
        Sample::EdgeSplit => {
            let mut parts = vec![plate(0.5)?];
            parts.push(wire((-0.4, -0.06), (0.4, -0.06), "Selected")?);
            parts.push(wire((-0.4, 0.06), (0.4, 0.06), "New")?);
            for x in [-0.4, 0.4] {
                parts.push(dot(x, 0.0, CLAY)?);
            }
            merge(parts)?
        }
        Sample::EdgeSpin => {
            let s = 0.36;
            let mut parts = vec![plate(0.5)?];
            for (a, b) in [
                ((-s, -s), (s, -s)),
                ((s, -s), (s, s)),
                ((s, s), (-s, s)),
                ((-s, s), (-s, -s)),
            ] {
                parts.push(wire(a, b, CLAY)?);
            }
            parts.push(wire((-s, s), (s, -s), "Selected")?);
            parts.extend(turn_arrow(DVec3::new(0.0, 0.2, 0.0), 0.2, "Ink")?);
            merge(parts)?
        }
        Sample::EdgeJoin => {
            let mut parts = vec![plate(0.5)?];
            parts.push(wire((-0.4, -0.3), (0.0, 0.0), "Selected")?);
            parts.push(wire((-0.4, 0.3), (0.0, 0.0), "Selected")?);
            parts.push(wire((0.0, 0.0), (0.42, 0.0), "New")?);
            parts.push(dot(0.0, 0.0, "New")?);
            merge(parts)?
        }
        Sample::EdgeJoinAveraged => {
            let mut parts = vec![plate(0.5)?];
            parts.push(wire((-0.4, -0.32), (0.4, -0.32), CLAY)?);
            parts.push(wire((-0.4, 0.32), (0.4, 0.32), CLAY)?);
            parts.push(wire((-0.4, 0.0), (0.4, 0.0), "Selected")?);
            for z in [-0.32, 0.32] {
                parts.push(plate_arrow((0.0, z), (0.0, z * 0.4), "Ink")?);
            }
            merge(parts)?
        }
        Sample::EdgeRemove => {
            let mut parts = wire_quads(&[])?;
            parts.push(wire((0.0, -0.36), (0.0, 0.36), "Selected")?);
            parts.push(strike(flat(-0.3, -0.2), flat(0.3, 0.2))?);
            merge(parts)?
        }
        Sample::EdgeUnbevel => merge(vec![
            retagged(bevelled_cube(0.4)?, "New", "Selected"),
            tube(
                &[DVec3::new(-0.5, 0.5, 0.5), DVec3::new(0.5, 0.5, 0.5)],
                0.04,
                10,
                "New",
            )?,
        ])?,
        Sample::EdgeSubdivide => {
            let mut parts = vec![plate(0.5)?];
            parts.push(wire((-0.42, 0.0), (0.42, 0.0), "Selected")?);
            for x in [-0.42, 0.42] {
                parts.push(dot(x, 0.0, CLAY)?);
            }
            for x in [-0.14, 0.14] {
                parts.push(dot(x, 0.0, "New")?);
            }
            merge(parts)?
        }
        Sample::PolyTripleFan => {
            let s = 0.36;
            let mut parts = vec![plate(0.5)?, plate_face(0., 0., s, "Selected")?];
            for (x, z) in [(-s, -s), (s, -s), (s, s), (-s, s)] {
                parts.push(wire((0., 0.), (x, z), "New")?);
            }
            parts.push(dot(0., 0., "New")?);
            merge(parts)?
        }
        Sample::PolyFlip => merge(vec![
            plate(0.5)?,
            plate_face(0., 0., 0.36, "Selected")?,
            arrow(
                DVec3::new(0., 0.55, 0.),
                DVec3::new(0., 0.03, 0.),
                0.06,
                "New",
            )?,
        ])?,
        Sample::PolyFlipIt | Sample::PolyFlipItOrigin => {
            let mut parts = vec![
                tagged_box(
                    DVec3::new(-0.46, -0.3, -0.3),
                    DVec3::new(-0.06, 0.2, 0.3),
                    "Selected",
                    "Selected",
                    CLAY,
                )?,
                tagged_box(
                    DVec3::new(0.06, -0.3, -0.3),
                    DVec3::new(0.46, 0.2, 0.3),
                    "New",
                    "New",
                    CLAY,
                )?,
                tube(
                    &[DVec3::new(0., -0.3, 0.45), DVec3::new(0., -0.3, -0.45)],
                    0.035,
                    10,
                    "Axis X",
                )?,
            ];
            if sample == Sample::PolyFlipItOrigin {
                parts.push(ball(DVec3::new(0., -0.3, 0.), 0.1, "Ink")?);
            }
            merge(parts)?
        }
        Sample::PolyMerge => {
            let mut parts = vec![plate(0.5)?, plate_face(0., 0., 0.38, "New")?];
            parts.extend(dashed(
                DVec3::new(0., 0.02, -0.38),
                DVec3::new(0., 0.02, 0.38),
                3,
            )?);
            merge(parts)?
        }
        Sample::PolyRemove => merge(vec![
            tile_grid(3, |i, j| if (i, j) == (1, 1) { "Selected" } else { CLAY })?,
            strike(flat(-0.25, -0.15), flat(0.25, 0.2))?,
        ])?,
        Sample::PolyCollapse | Sample::PolyCollapseSelection => {
            let s = 0.36;
            let mut parts = vec![plate(0.5)?];
            if sample == Sample::PolyCollapse {
                for (a, b) in [
                    ((-s, -s), (s, -s)),
                    ((s, -s), (s, s)),
                    ((s, s), (-s, s)),
                    ((-s, s), (-s, -s)),
                ] {
                    parts.push(wire(a, b, CLAY)?);
                }
            } else {
                parts.push(plate_face(0., 0., s, "Selected")?);
            }
            for (x, z) in [(-s, -s), (s, -s), (s, s), (-s, s)] {
                parts.push(plate_arrow((x, z), (x * 0.35, z * 0.35), "Ink")?);
            }
            parts.push(dot(0., 0., "New")?);
            merge(parts)?
        }
        Sample::PolySpinQuad => {
            let mut parts = vec![plate(0.5)?];
            parts.push(plate_face(-0.2, 0., 0.18, "Selected")?);
            parts.push(plate_face(0.2, 0., 0.18, "Selected")?);
            parts.extend(turn_arrow(DVec3::new(0., 0.2, 0.), 0.2, "Ink")?);
            merge(parts)?
        }
        Sample::PolyUnify => {
            let mut parts = vec![plate(0.5)?];
            for (x, z) in [(-0.28, 0.28), (0., 0.), (0.28, -0.28)] {
                parts.push(plate_face(x, z, 0.13, CLAY)?);
                parts.push(arrow(
                    DVec3::new(x, 0.02, z),
                    DVec3::new(x, 0.42, z),
                    0.035,
                    "New",
                )?);
            }
            merge(parts)?
        }
        Sample::PolyQuadruple => merge(vec![
            plate(0.5)?,
            plate_face(0., 0., 0.38, "Selected")?,
            wire((-0.38, 0.), (0.38, 0.), "New")?,
            wire((0., -0.38), (0., 0.38), "New")?,
        ])?,
        Sample::PolyAlign => {
            let ghost = deformed(plate_face(0., 0., 0.3, CLAY)?, |v| {
                glam::DQuat::from_rotation_x(0.45) * v + DVec3::new(0., 0.4, 0.)
            });
            merge(vec![
                plate(0.5)?,
                plate_face(0., 0., 0.34, "Selected")?,
                ghost,
                arrow(
                    DVec3::new(0.3, 0.42, 0.3),
                    DVec3::new(0.3, 0.06, 0.3),
                    0.035,
                    "Ink",
                )?,
            ])?
        }
        Sample::MergeInstance => {
            let mut parts = vec![block(DVec3::new(0.2, 0., 0.2), 0.5, CLAY)?];
            for (a, b) in visible_cube_edges(DVec3::new(-0.25, 0.1, -0.25), 0.4) {
                parts.push(tube(&[a, b], 0.025, 8, "New")?);
            }
            merge(parts)?
        }
        Sample::TopologyMode => {
            let mut parts = vec![soft_patch_tagged(0.3, CLAY)?];
            for k in -2..=2 {
                let t = 0.2 * f64::from(k);
                let y = |x: f64, z: f64| 0.3 * 1.4 * bell((x * x + z * z).sqrt(), 0.3) + 0.04;
                let row: Vec<DVec3> = (0..=10)
                    .map(|i| {
                        let x = -0.45 + 0.09 * f64::from(i);
                        DVec3::new(x, y(x, t), t)
                    })
                    .collect();
                let col: Vec<DVec3> = (0..=10)
                    .map(|i| {
                        let z = -0.45 + 0.09 * f64::from(i);
                        DVec3::new(t, y(t, z), z)
                    })
                    .collect();
                parts.push(tube(&row, 0.02, 8, "New")?);
                parts.push(tube(&col, 0.02, 8, "New")?);
            }
            merge(parts)?
        }
        Sample::ConstrainBackground => {
            let mut parts = vec![ball(DVec3::new(0., -0.15, 0.), 0.4, CLAY)?];
            for (x, z) in [(-0.2, 0.15), (0.15, -0.2), (0.12, 0.18)] {
                let d = DVec3::new(x, 0.32, z).normalize();
                let on = DVec3::new(0., -0.15, 0.) + d * 0.42;
                parts.push(ball(on, 0.065, "New")?);
            }
            parts.push(arrow(
                DVec3::new(0., 0.55, 0.),
                DVec3::new(0., 0.3, 0.),
                0.04,
                "Ink",
            )?);
            merge(parts)?
        }
        Sample::SoftSelection => soft_patch(0.3)?,
        Sample::HairGuide => {
            let mut parts = vec![plate(0.5)?];
            for (x, z, lean) in [
                (-0.25, 0.2, 0.15),
                (0.05, 0.25, 0.2),
                (0.25, -0.05, 0.18),
                (-0.1, -0.2, 0.12),
            ] {
                let pts = [
                    DVec3::new(x, -0.05, z),
                    DVec3::new(x + lean * 0.3, 0.2, z),
                    DVec3::new(x + lean, 0.45, z - 0.05),
                ];
                parts.push(tube(&through(&pts, 8), 0.03, 8, "New")?);
            }
            merge(parts)?
        }
        Sample::LiveDeformers => merge(vec![
            soft_patch_tagged(0.25, CLAY)?,
            bone(
                DVec3::new(-0.35, 0.45, 0.),
                DVec3::new(0.35, 0.45, 0.),
                0.1,
                "New",
            )?,
        ])?,
        Sample::LockBorders | Sample::LockCorners => {
            let mut parts = vec![plate(0.5)?];
            let (h, y) = (0.45, -0.02);
            let ring = [
                DVec3::new(-h, y, -h),
                DVec3::new(h, y, -h),
                DVec3::new(h, y, h),
                DVec3::new(-h, y, h),
                DVec3::new(-h, y, -h),
            ];
            if sample == Sample::LockBorders {
                parts.push(tube(&ring, 0.045, 10, "Selected")?);
            } else {
                for &p in &ring[..4] {
                    parts.push(ball(p, 0.09, "Selected")?);
                }
            }
            parts.extend(padlock(DVec3::new(0., 0.2, 0.), 0.5)?);
            merge(parts)?
        }
        Sample::MaskClear => merge(vec![
            tile_grid(4, |i, _| if i < 2 { "Ink" } else { CLAY })?,
            strike(flat(-0.4, -0.15), flat(0.3, 0.3))?,
        ])?,
        Sample::MaskBakeFalloff => {
            let mut cells = Vec::new();
            for i in 0..4 {
                for j in 0..4 {
                    let tag = if i == 0 { "Ink" } else { CLAY };
                    cells.push((i, j, tag, 0.12 - 0.04 * i as f64));
                }
            }
            merge(vec![
                lifted_tiles(4, &cells)?,
                arrow(flat(0.3, 0.7), flat(0.0, 0.2), 0.05, "New")?,
            ])?
        }
        Sample::DuplicateTools => {
            let mut parts = vec![
                block(DVec3::new(-0.2, -0.1, -0.2), 0.4, CLAY)?,
                block(DVec3::new(0.2, -0.1, 0.2), 0.4, "New")?,
            ];
            parts.push(ink_drop(DVec3::new(0.2, 0.32, 0.2), 0.3)?);
            merge(parts)?
        }
        Sample::CopyToMorph => merge(vec![
            ball(DVec3::new(-0.25, 0.1, -0.25), 0.24, CLAY)?,
            deformed(ball(DVec3::ZERO, 0.24, "New")?, |v| {
                DVec3::new(v.x * 1.25, v.y * 0.6, v.z * 1.25) + DVec3::new(0.25, -0.15, 0.25)
            }),
            arrow(
                DVec3::new(-0.1, 0.25, 0.1),
                DVec3::new(0.15, 0.12, 0.35),
                0.03,
                "Ink",
            )?,
        ])?,
        Sample::ConvertMultires => merge(vec![
            block(DVec3::new(-0.25, 0.1, -0.25), 0.34, CLAY)?,
            faceted_ball(DVec3::new(0.22, -0.12, 0.22), 0.3, 10, 6, "New")?,
            arrow(
                DVec3::new(-0.15, 0.35, 0.1),
                DVec3::new(0.1, 0.2, 0.35),
                0.03,
                "Ink",
            )?,
        ])?,
        Sample::BackgroundMultires => merge(vec![
            ball(DVec3::new(-0.2, 0.05, -0.2), 0.36, CLAY)?,
            faceted_ball(DVec3::new(0.25, -0.15, 0.25), 0.26, 10, 6, "New")?,
        ])?,
        Sample::HeatWeight => {
            let path = [flat(-0.55, -0.3), flat(0., -0.1), flat(0.5, -0.3)];
            let limb = tube_with(&through(&path, 12), |_| 0.2, 24, "Axis X")?;
            merge(vec![
                limb,
                bone(
                    flat(-0.5, -0.3) + toward(0.35),
                    flat(0.45, -0.25) + toward(0.35),
                    0.08,
                    "New",
                )?,
            ])?
        }
        Sample::ExportFbx => export_page("Axis X")?,
        Sample::ExportGlb => export_page("Axis Z")?,
        Sample::ExportGltf => export_page("New")?,
        Sample::ExportObj => export_page("Ink")?,
        Sample::ExportUsdz => export_page("Selected")?,
        Sample::CageDeformer => {
            // The cage: a box of new wire with its top right corner drawn
            // out (selected); the ball inside leans after it.
            let h = 0.36;
            let pull = DVec3::new(0.16, 0.14, -0.16);
            let corner = |x: f64, y: f64, z: f64| {
                let p = DVec3::new(x, y, z) * h;
                if x > 0. && y > 0. && z < 0. {
                    p + pull
                } else {
                    p
                }
            };
            let mut parts = vec![deformed(ball(DVec3::ZERO, 0.27, CLAY)?, |v| {
                let toward = pull.normalize();
                let w = (v.dot(toward) / 0.27).max(0.0);
                v + pull * 0.6 * w * w
            })];
            let s = [-1., 1.];
            for &a in &s {
                for &b in &s {
                    parts.push(tube(
                        &[corner(-1., a, b), corner(1., a, b)],
                        0.025,
                        8,
                        "New",
                    )?);
                    parts.push(tube(
                        &[corner(a, -1., b), corner(a, 1., b)],
                        0.025,
                        8,
                        "New",
                    )?);
                    parts.push(tube(
                        &[corner(a, b, -1.), corner(a, b, 1.)],
                        0.025,
                        8,
                        "New",
                    )?);
                }
            }
            for &x in &s {
                for &y in &s {
                    for &z in &s {
                        let tag = if x > 0. && y > 0. && z < 0. {
                            "Selected"
                        } else {
                            "New"
                        };
                        let r = if tag == "Selected" { 0.07 } else { 0.045 };
                        parts.push(ball(corner(x, y, z), r, tag)?);
                    }
                }
            }
            merge(parts)?
        }
        Sample::LayoutPaint => {
            let pal: Vec<(f64, f64)> = (0..20)
                .map(|k| {
                    let a = std::f64::consts::TAU * f64::from(k) / 20.;
                    (0.52 * a.cos(), 0.4 * a.sin())
                })
                .collect();
            let mut parts = vec![slab(&pal, 0.1, CLAY)?];
            for (x, y, tag) in [
                (-0.3, 0.15, "Axis X"),
                (-0.05, 0.25, "Selected"),
                (0.22, 0.18, "Axis Z"),
                (-0.25, -0.15, "Axis Y"),
            ] {
                parts.push(deformed(ball(DVec3::new(x, y, 0.), 0.08, tag)?, |v| {
                    v + DVec3::Z * 0.05
                }));
            }
            parts.push(deformed(
                ball(DVec3::new(0.25, -0.15, 0.), 0.1, "Ink")?,
                |v| v + DVec3::Z * 0.02,
            ));
            symbol(parts)?
        }
        Sample::LoopSlice => {
            let mut parts = vec![sample_mesh(Sample::Cube)?];
            let r = 0.505;
            for x in [-0.25, 0., 0.25] {
                let square = [
                    DVec3::new(x, -r, -r),
                    DVec3::new(x, r, -r),
                    DVec3::new(x, r, r),
                    DVec3::new(x, -r, r),
                    DVec3::new(x, -r, -r),
                ];
                for w in square.windows(2) {
                    parts.push(tube(w, 0.03, 8, "New")?);
                }
            }
            merge(parts)?
        }
        Sample::BezierCurve => {
            let (a, b, c) = (
                DVec3::new(-0.55, -0.5, 0.45),
                DVec3::new(0., 0.3, 0.),
                DVec3::new(0.5, -0.45, -0.5),
            );
            let mut parts = vec![tube(&through(&[a, b, c], 24), 0.075, 12, "New")?];
            for p in [a, c] {
                parts.push(ball(p, 0.12, CLAY)?);
            }
            // The middle point's tangent handle, selected.
            let along = (c - a).normalize() * 0.42;
            let (h0, h1) = (b - along, b + along);
            parts.push(tube(&[h0, h1], 0.045, 10, "Selected")?);
            for p in [h0, h1] {
                parts.push(ball(p, 0.1, "Selected")?);
            }
            parts.push(ball(b, 0.13, CLAY)?);
            merge(parts)?
        }
        Sample::PointLight => {
            let mut bulb = tagged(
                globe_geometry(
                    DVec3::new(0., 0.12, 0.),
                    RadialParameters {
                        radius: DVec3::splat(0.38),
                        sides: 48,
                        segments: 24,
                    },
                )?,
                "Glow",
            );
            let base = tagged(
                cylinder_geometry(
                    DVec3::new(0., -0.36, 0.),
                    RadialParameters {
                        radius: DVec3::new(0.17, 0.14, 0.17),
                        sides: 32,
                        segments: 1,
                    },
                )?,
                "Ink",
            );
            operandi_core::primitive::append_geometry(&mut bulb, base)?;
            bulb
        }
        other => return Err(format!("{other:?} is drawn by a UV sample function")),
    })
}

/// UV tab samples, part 1 (from UvProject); `None` for any other sample.
fn uv_sample_mesh_1(sample: Sample) -> Result<Option<Mesh>> {
    Ok(Some(match sample {
        Sample::UvProject => merge(vec![
            cube_at(flat(-0.32, 0.25), 0.36, CLAY)?,
            arrow(flat(-0.1, 0.04), flat(0.08, -0.12), 0.05, "New")?,
            deformed(on_uv(vec![island(0., 0., 0.6, "New")?])?, |v| {
                v * 0.5 + flat(0.3, -0.3)
            }),
        ])?,
        Sample::UvProjectView => {
            let eye = flat(-0.45, 0.35) + toward(0.2);
            let mut parts = vec![deformed(on_uv(vec![island(0., 0., 0.6, "New")?])?, |v| {
                v * 0.6 + flat(0.2, -0.15)
            })];
            for c in [
                flat(-0.1, 0.18),
                flat(0.5, 0.18),
                flat(-0.1, -0.48),
                flat(0.5, -0.48),
            ] {
                parts.push(tube(&[eye, c], 0.02, 6, "Ink")?);
            }
            parts.push(ball(eye, 0.09, "Selected")?);
            merge(parts)?
        }
        Sample::UvUnwrap => {
            let cross = [
                (0., 0.),
                (-0.3, 0.),
                (0.3, 0.),
                (0.6, 0.),
                (0., 0.3),
                (0., -0.3),
            ];
            let parts = cross
                .iter()
                .map(|&(x, y)| {
                    slab(
                        &[
                            (x - 0.13, y - 0.13),
                            (x + 0.13, y - 0.13),
                            (x + 0.13, y + 0.13),
                            (x - 0.13, y + 0.13),
                        ],
                        0.08,
                        "New",
                    )
                })
                .collect::<Result<Vec<_>>>()?;
            merge(vec![
                deformed(symbol(parts)?, |v| v + flat(-0.1, -0.1)),
                cube_at(flat(-0.42, 0.42), 0.22, CLAY)?,
            ])?
        }
        Sample::UvRelax => {
            let mut parts = vec![island(0., 0., 0.9, "New")?];
            for k in 0..3 {
                let t = -0.2 + 0.2 * f64::from(k);
                parts.push(bar(
                    t - 0.05 * (k as f64 - 1.),
                    -0.35,
                    t,
                    0.35,
                    0.03,
                    0.16,
                    "Ink",
                )?);
                parts.push(bar(
                    -0.4,
                    t,
                    0.4,
                    t + 0.04 * (k as f64 - 1.),
                    0.03,
                    0.16,
                    "Ink",
                )?);
            }
            on_uv(parts)?
        }
        Sample::UvPelt => {
            let mut parts = vec![island(0., 0., 0.55, "New")?];
            for (x, y, cx, cy) in [
                (-0.25, -0.2, -0.5, -0.5),
                (0.22, -0.25, 0.5, -0.5),
                (0.25, 0.1, 0.5, 0.5),
                (-0.25, 0.12, -0.5, 0.5),
            ] {
                parts.push(bar(x, y, cx, cy, 0.03, 0.16, "Ink")?);
                parts.push(deformed(
                    ball(DVec3::new(cx, cy, 0.), 0.06, "Selected")?,
                    |v| v + DVec3::Z * 0.05,
                ));
            }
            on_uv(parts)?
        }
        Sample::UvIslandAlign => on_uv(vec![
            bar(-0.42, -0.45, -0.42, 0.45, 0.05, 0.16, "Selected")?,
            island(-0.2, 0.22, 0.4, "New")?,
            island(-0.15, -0.2, 0.5, "New")?,
        ])?,
        Sample::UvQuickAlign => on_uv(vec![
            slab(
                &[(-0.35, -0.12), (0.35, -0.12), (0.35, 0.12), (-0.35, 0.12)],
                0.1,
                "New",
            )?,
            bar(-0.45, -0.3, 0.45, -0.3, 0.04, 0.16, "Selected")?,
            uv_arrow(0.0, 0.42, 0.0, 0.2)?,
        ])?,
        Sample::UvOrient => {
            let mut parts = vec![island(0., 0., 0.6, "New")?];
            parts.extend(
                symbol_arc(0., 0., 0.42, "Ink")?
                    .into_iter()
                    .map(|m| deformed(m, |v| v + DVec3::Z * 0.1)),
            );
            on_uv(parts)?
        }
        _ => return Ok(None),
    }))
}

/// UV tab samples, part 2 (from UvToOrigin); `None` for any other sample.
fn uv_sample_mesh_2(sample: Sample) -> Result<Option<Mesh>> {
    Ok(Some(match sample {
        Sample::UvToOrigin => on_uv(vec![
            island(0.2, 0.2, 0.4, "New")?,
            uv_arrow(0.05, 0.05, -0.3, -0.3)?,
            deformed(ball(DVec3::new(-0.5, -0.5, 0.), 0.08, "Selected")?, |v| {
                v + DVec3::Z * 0.06
            }),
        ])?,
        Sample::UvTexelDensity => {
            let mut parts = vec![island(0., 0., 0.9, "New")?];
            for i in 0..4 {
                for j in 0..4 {
                    if (i + j) % 2 == 0 {
                        let (x, y) = (-0.3 + 0.15 * f64::from(i), -0.3 + 0.15 * f64::from(j));
                        parts.push(deformed(
                            slab(
                                &[(x, y), (x + 0.15, y), (x + 0.15, y + 0.15), (x, y + 0.15)],
                                0.06,
                                "Ink",
                            )?,
                            |v| v + DVec3::Z * 0.09,
                        ));
                    }
                }
            }
            on_uv(parts)?
        }
        Sample::UvSplit => on_uv(vec![
            slab(
                &[(-0.45, -0.3), (-0.06, -0.3), (-0.06, 0.3), (-0.45, 0.3)],
                0.1,
                "New",
            )?,
            slab(
                &[(0.06, -0.3), (0.45, -0.3), (0.45, 0.3), (0.06, 0.3)],
                0.1,
                "Selected",
            )?,
        ])?,
        Sample::UvSew => {
            let mut parts = vec![
                slab(
                    &[(-0.45, -0.3), (-0.02, -0.3), (-0.02, 0.3), (-0.45, 0.3)],
                    0.1,
                    "New",
                )?,
                slab(
                    &[(0.02, -0.3), (0.45, -0.3), (0.45, 0.3), (0.02, 0.3)],
                    0.1,
                    "New",
                )?,
            ];
            for k in 0..4 {
                let y = -0.22 + 0.15 * f64::from(k);
                parts.push(bar(-0.1, y - 0.05, 0.1, y + 0.05, 0.03, 0.2, "Ink")?);
            }
            on_uv(parts)?
        }
        Sample::UvMoveSew => on_uv(vec![
            slab(
                &[(-0.45, -0.3), (-0.08, -0.3), (-0.08, 0.3), (-0.45, 0.3)],
                0.1,
                "New",
            )?,
            slab(
                &[(0.18, -0.3), (0.45, -0.3), (0.45, 0.3), (0.18, 0.3)],
                0.1,
                "Selected",
            )?,
            uv_arrow(0.15, 0.0, -0.05, 0.0)?,
        ])?,
        Sample::UvSelectBorder => {
            let pts = [
                (-0.5, -0.4),
                (0.4, -0.5),
                (0.5, 0.2),
                (0.0, 0.5),
                (-0.5, 0.25),
                (-0.5, -0.4),
            ];
            let mut parts = vec![island(0., 0., 0.8, "New")?];
            for w in pts.windows(2) {
                parts.push(bar(
                    w[0].0 * 0.8,
                    w[0].1 * 0.8,
                    w[1].0 * 0.8,
                    w[1].1 * 0.8,
                    0.06,
                    0.16,
                    "Selected",
                )?);
            }
            on_uv(parts)?
        }
        Sample::UvRectangle => on_uv(vec![
            island(-0.22, 0.2, 0.36, CLAY)?,
            uv_arrow(-0.1, 0.05, 0.05, -0.08)?,
            slab(
                &[(0.0, -0.45), (0.45, -0.45), (0.45, -0.12), (0.0, -0.12)],
                0.1,
                "New",
            )?,
        ])?,
        Sample::UvPeeler => uv_peeler()?,
        Sample::UvExport => uv_export()?,
        Sample::UvAtlas => {
            let mut parts = Vec::new();
            for (x, y, s, tag) in [
                (-0.3, 0.3, 0.4, "New"),
                (0.25, 0.3, 0.35, "Selected"),
                (-0.3, -0.25, 0.35, "Axis Y"),
                (0.25, -0.25, 0.45, "Axis X"),
                (0.0, 0.02, 0.2, "Axis Z"),
            ] {
                parts.push(island(x, y, s, tag)?);
            }
            on_uv(parts)?
        }
        _ => return Ok(None),
    }))
}

/// UV tab samples, part 3 (from UvPack); `None` for any other sample.
fn uv_sample_mesh_3(sample: Sample) -> Result<Option<Mesh>> {
    Ok(Some(match sample {
        Sample::UvPack => on_uv(vec![
            island(-0.22, 0.2, 0.4, "New")?,
            island(0.22, 0.2, 0.4, "New")?,
            island(-0.22, -0.22, 0.4, "New")?,
            island(0.22, -0.22, 0.4, "New")?,
        ])?,
        Sample::UvFit => on_uv(vec![
            slab(
                &[(-0.48, -0.48), (0.48, -0.48), (0.48, 0.48), (-0.48, 0.48)],
                0.06,
                "New",
            )?,
            uv_arrow(0.1, 0.1, 0.4, 0.4)?,
            uv_arrow(-0.1, -0.1, -0.4, -0.4)?,
        ])?,
        Sample::UvFlipU | Sample::UvFlipV => {
            let u = sample == Sample::UvFlipU;
            let mut parts = vec![island(0., 0., 0.6, "New")?];
            let (a, b) = if u {
                ((-0.4, -0.38), (0.4, -0.38))
            } else {
                ((-0.38, -0.4), (-0.38, 0.4))
            };
            parts.push(two_way(
                DVec3::new(a.0, a.1, 0.1),
                DVec3::new(b.0, b.1, 0.1),
                0.045,
                "Ink",
            )?);
            on_uv(parts)?
        }
        Sample::UvMirrorU | Sample::UvMirrorV => {
            let u = sample == Sample::UvMirrorU;
            let mut parts = if u {
                uv_dashed(0., -0.5, 0., 0.5, "Ink")?
            } else {
                uv_dashed(-0.5, 0., 0.5, 0., "Ink")?
            };
            if u {
                parts.push(island(-0.25, 0., 0.35, "Selected")?);
                parts.push(deformed(island(-0.25, 0., 0.35, "New")?, |v| {
                    DVec3::new(-v.x, v.y, v.z)
                }));
            } else {
                parts.push(island(0., 0.25, 0.35, "Selected")?);
                parts.push(deformed(island(0., 0.25, 0.35, "New")?, |v| {
                    DVec3::new(v.x, -v.y, v.z)
                }));
            }
            on_uv(parts)?
        }
        Sample::UvAlignUp | Sample::UvAlignDown | Sample::UvAlignLeft | Sample::UvAlignRight => {
            let (lx0, ly0, lx1, ly1, a0, a1): (f64, f64, f64, f64, (f64, f64), (f64, f64)) =
                match sample {
                    Sample::UvAlignUp => (-0.45, 0.42, 0.45, 0.42, (0.0, 0.0), (0.0, 0.25)),
                    Sample::UvAlignDown => (-0.45, -0.42, 0.45, -0.42, (0.0, 0.0), (0.0, -0.25)),
                    Sample::UvAlignLeft => (-0.42, -0.45, -0.42, 0.45, (0.0, 0.0), (-0.25, 0.0)),
                    _ => (0.42, -0.45, 0.42, 0.45, (0.0, 0.0), (0.25, 0.0)),
                };
            let along_u = ly0 == ly1;
            let off = |k: f64| {
                if along_u {
                    (k, ly0 - 0.2 * ly0.signum())
                } else {
                    (lx0 - 0.2 * lx0.signum(), k)
                }
            };
            let (p, q) = (off(-0.22), off(0.22));
            on_uv(vec![
                bar(lx0, ly0, lx1, ly1, 0.05, 0.16, "Selected")?,
                island(p.0, p.1, 0.3, "New")?,
                island(q.0, q.1, 0.3, "New")?,
                uv_arrow(a0.0, a0.1, a1.0 * 0.6, a1.1 * 0.6)?,
            ])?
        }
        Sample::UvSeamDialog
        | Sample::UvSeamAdd
        | Sample::UvSeamClear
        | Sample::UvSeamSelect
        | Sample::UvSeamMarker => {
            let mut parts = seam_cube(flat(-0.08, 0.0), 0.62)?;
            let badge = flat(0.4, -0.4) + toward(0.35);
            match sample {
                Sample::UvSeamAdd => parts.extend(plus(badge, 0.3, "New")?),
                Sample::UvSeamClear => {
                    parts.push(strike(
                        badge + flat(-0.14, -0.14),
                        badge + flat(0.14, 0.14),
                    )?);
                    parts.push(strike(
                        badge + flat(-0.14, 0.14),
                        badge + flat(0.14, -0.14),
                    )?);
                }
                Sample::UvSeamSelect => parts.push(deformed(
                    revolve(&[(0., 0.), (0.1, -0.2), (0., -0.16)], 3, false, "Selected")?,
                    move |v| badge + v,
                )),
                Sample::UvSeamMarker => {
                    let d = flat(0.6, 0.8).normalize();
                    parts.push(tube(&[badge, badge + d * 0.4], 0.07, 10, "Selected")?);
                    parts.push(deformed(
                        revolve(&[(0., 0.), (0.07, 0.12), (0., 0.12)], 12, false, "Ink")?,
                        move |v| badge + glam::DQuat::from_rotation_arc(DVec3::Y, d) * v - d * 0.12,
                    ));
                }
                _ => {}
            }
            merge(parts)?
        }
        Sample::UvDeleteMap => {
            let mut parts = vec![island(0., 0., 0.6, "New")?];
            parts.extend(uv_cross(0., 0., 0.3)?);
            on_uv(parts)?
        }
        _ => return Ok(None),
    }))
}

/// UV tab samples, part 4 (from UvUnwrapTool); `None` for any other sample.
fn uv_sample_mesh_4(sample: Sample) -> Result<Option<Mesh>> {
    Ok(Some(match sample {
        Sample::UvUnwrapTool | Sample::UvUnwrapRelax => {
            let mut flaps = Vec::new();
            for &(x, y) in &[(0., 0.), (-0.3, 0.), (0.3, 0.), (0., 0.3), (0., -0.3)] {
                flaps.push(slab(
                    &[
                        (x - 0.13, y - 0.13),
                        (x + 0.13, y - 0.13),
                        (x + 0.13, y + 0.13),
                        (x - 0.13, y + 0.13),
                    ],
                    0.08,
                    "New",
                )?);
            }
            if sample == Sample::UvUnwrapRelax {
                for k in [-0.15, 0.0, 0.15] {
                    flaps.push(bar(k, -0.42, k, 0.42, 0.025, 0.14, "Ink")?);
                    flaps.push(bar(-0.42, k, 0.42, k, 0.025, 0.14, "Ink")?);
                }
            }
            let mut parts = vec![deformed(symbol(flaps)?, |v| v + flat(0.1, -0.12))];
            parts.extend(seam_cube(flat(-0.42, 0.42), 0.26)?);
            merge(parts)?
        }
        Sample::UvQuickU | Sample::UvQuickV => {
            let u = sample == Sample::UvQuickU;
            let parts = if u {
                vec![
                    slab(
                        &[(-0.4, -0.1), (0.4, -0.1), (0.4, 0.1), (-0.4, 0.1)],
                        0.1,
                        "New",
                    )?,
                    two_way(
                        DVec3::new(-0.45, -0.3, 0.1),
                        DVec3::new(0.45, -0.3, 0.1),
                        0.045,
                        "Ink",
                    )?,
                ]
            } else {
                vec![
                    slab(
                        &[(-0.1, -0.4), (0.1, -0.4), (0.1, 0.4), (-0.1, 0.4)],
                        0.1,
                        "New",
                    )?,
                    two_way(
                        DVec3::new(-0.3, -0.45, 0.1),
                        DVec3::new(-0.3, 0.45, 0.1),
                        0.045,
                        "Ink",
                    )?,
                ]
            };
            on_uv(parts)?
        }
        Sample::UvIslandUCenter | Sample::UvIslandUMax => {
            let x = if sample == Sample::UvIslandUCenter {
                0.0
            } else {
                0.42
            };
            let ix = if x == 0. { 0.0 } else { 0.2 };
            on_uv(vec![
                bar(x, -0.48, x, 0.48, 0.05, 0.18, "Selected")?,
                island(ix, 0.22, 0.32, "New")?,
                island(ix, -0.22, 0.32, "New")?,
            ])?
        }
        Sample::UvIslandVMin | Sample::UvIslandVCenter | Sample::UvIslandVMax => {
            let y: f64 = match sample {
                Sample::UvIslandVMin => -0.42,
                Sample::UvIslandVCenter => 0.0,
                _ => 0.42,
            };
            let iy = if y == 0. { 0.0 } else { y - 0.2 * y.signum() };
            on_uv(vec![
                bar(-0.48, y, 0.48, y, 0.05, 0.18, "Selected")?,
                island(-0.22, iy, 0.32, "New")?,
                island(0.22, iy, 0.32, "New")?,
            ])?
        }
        Sample::UvSymOff => {
            let mut parts = vec![island(0., 0., 0.6, "New")?];
            parts.extend(uv_dashed(0., -0.5, 0., 0.5, "Ink")?);
            parts.extend(uv_cross(0.32, 0.32, 0.14)?);
            on_uv(parts)?
        }
        Sample::UvSymU | Sample::UvSymV => {
            let u = sample == Sample::UvSymU;
            let mut parts = if u {
                uv_dashed(0., -0.5, 0., 0.5, "Ink")?
            } else {
                uv_dashed(-0.5, 0., 0.5, 0., "Ink")?
            };
            let (x, y) = if u { (-0.25, 0.) } else { (0., 0.25) };
            parts.push(island(x, y, 0.35, "New")?);
            parts.push(deformed(island(x, y, 0.35, "New")?, move |v| {
                if u {
                    DVec3::new(-v.x, v.y, v.z)
                } else {
                    DVec3::new(v.x, -v.y, v.z)
                }
            }));
            on_uv(parts)?
        }
        Sample::UvSymCenter => {
            let mut parts = uv_dashed(0., -0.5, 0., 0.5, "Ink")?;
            parts.extend(uv_dashed(-0.5, 0., 0.5, 0., "Ink")?);
            parts.push(deformed(ball(DVec3::ZERO, 0.1, "Selected")?, |v| {
                v + DVec3::Z * 0.1
            }));
            on_uv(parts)?
        }
        _ => return Ok(None),
    }))
}

/// UV tab samples, part 5 (from UvSymmetrize); `None` for any other sample.
fn uv_sample_mesh_5(sample: Sample) -> Result<Option<Mesh>> {
    Ok(Some(match sample {
        Sample::UvSymmetrize => {
            let mut parts = uv_dashed(0., -0.5, 0., 0.5, "Ink")?;
            parts.push(island(-0.25, 0., 0.35, "Selected")?);
            parts.push(deformed(island(-0.25, 0., 0.35, "New")?, |v| {
                DVec3::new(-v.x, v.y, v.z)
            }));
            parts.push(uv_arrow(-0.2, 0.36, 0.2, 0.36)?);
            on_uv(parts)?
        }
        Sample::UvBrush => merge(vec![
            on_uv(vec![island(0., 0., 0.8, "New")?])?,
            deformed(brush_ring(0., 0., 0., 0.26)?, |v| {
                symbol_frame() * DVec3::new(v.x, v.z, 0.12 + v.y)
            }),
        ])?,
        Sample::UvErrors => {
            let mut parts = vec![island(-0.15, -0.1, 0.6, "New")?];
            parts.push(deformed(
                slab(&[(0.05, -0.05), (0.5, -0.05), (0.275, 0.4)], 0.12, "Axis X")?,
                |v| v + DVec3::Z * 0.1,
            ));
            parts.push(deformed(
                bar(0.275, 0.08, 0.275, 0.27, 0.05, 0.1, "Ink")?,
                |v| v + DVec3::Z * 0.17,
            ));
            parts.push(deformed(
                slab(
                    &[(0.25, 0.0), (0.3, 0.0), (0.3, 0.05), (0.25, 0.05)],
                    0.1,
                    "Ink",
                )?,
                |v| v + DVec3::Z * 0.17,
            ));
            on_uv(parts)?
        }
        Sample::UvUnmapped => {
            let pts = [
                (-0.5, -0.4),
                (0.4, -0.5),
                (0.5, 0.2),
                (0.0, 0.5),
                (-0.5, 0.25),
                (-0.5, -0.4),
            ];
            let mut parts = Vec::new();
            for w in pts.windows(2) {
                let (a, b) = ((w[0].0 * 0.8, w[0].1 * 0.8), (w[1].0 * 0.8, w[1].1 * 0.8));
                parts.push(bar(
                    a.0,
                    a.1,
                    (a.0 + b.0) * 0.5,
                    (a.1 + b.1) * 0.5,
                    0.05,
                    0.14,
                    "Selected",
                )?);
            }
            on_uv(parts)?
        }
        Sample::UvCopy => on_uv(vec![
            island(-0.15, 0.15, 0.5, "Selected")?,
            island(0.18, -0.18, 0.5, "New")?,
        ])?,
        Sample::UvCut => {
            let pts = [
                (-0.5, -0.4),
                (0.4, -0.5),
                (0.5, 0.2),
                (0.0, 0.5),
                (-0.5, 0.25),
                (-0.5, -0.4),
            ];
            let mut parts = vec![island(0.22, 0.22, 0.4, "Selected")?];
            for w in pts.windows(2) {
                let (a, b) = (
                    (-0.15 + w[0].0 * 0.5, -0.15 + w[0].1 * 0.5),
                    (-0.15 + w[1].0 * 0.5, -0.15 + w[1].1 * 0.5),
                );
                parts.push(bar(
                    a.0,
                    a.1,
                    (a.0 + b.0) * 0.5,
                    (a.1 + b.1) * 0.5,
                    0.035,
                    0.12,
                    "Ink",
                )?);
            }
            on_uv(parts)?
        }
        Sample::UvPaste => on_uv(vec![
            island(0., -0.12, 0.6, "New")?,
            uv_arrow(0.0, 0.5, 0.0, 0.22)?,
        ])?,
        Sample::UvDelete => {
            let mut parts = vec![island(0., 0., 0.6, "Selected")?];
            parts.extend(uv_cross(0., 0., 0.28)?);
            on_uv(parts)?
        }
        Sample::UvSetValue => on_uv(vec![
            island(0., 0.12, 0.55, "New")?,
            bar(-0.4, -0.35, 0.4, -0.35, 0.05, 0.14, "Ink")?,
            deformed(ball(DVec3::new(0.1, -0.35, 0.), 0.08, "Selected")?, |v| {
                v + DVec3::Z * 0.1
            }),
        ])?,
        Sample::UvRotate => {
            let mut parts = vec![island(0., 0., 0.55, "New")?];
            parts.extend(
                symbol_arc(0., 0., 0.4, "New")?
                    .into_iter()
                    .map(|m| deformed(m, |v| v + DVec3::Z * 0.1)),
            );
            on_uv(parts)?
        }
        _ => return Ok(None),
    }))
}

/// UV tab samples, part 6 (from UvSelectTile); `None` for any other sample.
fn uv_sample_mesh_6(sample: Sample) -> Result<Option<Mesh>> {
    Ok(Some(match sample {
        Sample::UvSelectTile => {
            let mut parts = Vec::new();
            for (x, y, tag) in [
                (-0.28, 0.28, CLAY),
                (0.28, 0.28, "Selected"),
                (-0.28, -0.28, CLAY),
                (0.28, -0.28, CLAY),
            ] {
                parts.push(image_tile(x, y, 0.25, tag)?);
            }
            symbol(parts)?
        }
        Sample::UvTileLeft | Sample::UvTileRight | Sample::UvTileUp | Sample::UvTileDown => {
            let (dx, dy) = match sample {
                Sample::UvTileLeft => (-1., 0.),
                Sample::UvTileRight => (1., 0.),
                Sample::UvTileUp => (0., 1.),
                _ => (0., -1.),
            };
            symbol(vec![
                image_tile(-dx * 0.18, -dy * 0.18, 0.32, CLAY)?,
                island(-dx * 0.18, -dy * 0.18, 0.35, "New")?,
                arrow(
                    DVec3::new(dx * 0.1, dy * 0.1, 0.1),
                    DVec3::new(dx * 0.55, dy * 0.55, 0.1),
                    0.06,
                    "New",
                )?,
            ])?
        }
        // The Channels panel's samples are built in their own module.
        _ => return channels::sample_mesh(sample),
    }))
}

/// How far from the picture's centre a point may land, metres: two 32 px
/// pixels short of the edge, for the outline.
pub fn picture_reach() -> f64 {
    HALF_SIZE * (1. - 2. / 16.)
}

/// `mesh` shrunk about the origin, if need be, so it stays inside
/// [`picture_reach`] seen through the studio camera.
fn fit_to_picture(mesh: Mesh) -> Mesh {
    let forward = -DVec3::ONE.normalize();
    let right = forward.cross(DVec3::Y).normalize();
    let up = right.cross(forward);
    let reach = mesh
        .vertices
        .iter()
        .map(|v| v.dot(right).abs().max(v.dot(up).abs()))
        .fold(0., f64::max);
    let limit = picture_reach() * 0.99;
    if reach <= limit {
        return mesh;
    }
    deformed(mesh, |v| v * (limit / reach))
}

/// The studio with a sample's geometry added.
pub fn sample_scene(sample: Sample) -> Result<Scene> {
    let mut scene = studio_scene()?;
    let mesh = fit_to_picture(sample_mesh(sample)?);
    scene.new_mesh_named(Some(sample.slug().into()))?;
    let item = scene.items.last_mut().ok_or("no mesh item")?;
    item.mesh = mesh.into();
    Ok(scene)
}

/// Whether `item` is one of the studio's own kinds (camera, light, sky),
/// which an icon scene's copy of the studio carries but never renders.
fn studio_kind(item: &operandi_core::Item) -> bool {
    item.camera.is_some() || item.light.is_some() || item.environment.is_some()
}

/// The scene to render for `icon`: a copy of `studio` with the icon's own
/// items (everything but cameras, lights and environments) added, under
/// new ids. The studio's camera, lights, sky and materials are used as
/// they are; the icon's copies are ignored. Polygons pick materials by
/// tag, so the icon's tags must name studio materials (others render as
/// Clay).
pub fn render_scene(studio: &Scene, icon: &Scene) -> Result<Scene> {
    let mut scene = studio.clone();
    // The studio itself renders nothing but what the icon adds.
    scene.items.retain(studio_kind);
    let copied: Vec<&operandi_core::Item> = icon.items.iter().filter(|i| !studio_kind(i)).collect();
    if !copied.iter().any(|i| !i.mesh.faces.is_empty()) {
        return Err("The icon scene has no polygons to render".into());
    }
    let first = scene.next_id;
    let new_id = |old: u64| {
        copied
            .iter()
            .position(|i| i.id == old)
            .map(|k| first + k as u64)
    };
    for item in &copied {
        let mut item = (*item).clone();
        item.id = new_id(item.id).ok_or("lost an item id")?;
        // A parent that isn't copied (a camera, say) is dropped; such a
        // parent would be odd in an icon scene.
        item.parent = item.parent.and_then(new_id);
        item.instance_of = item.instance_of.and_then(new_id);
        scene.items.push(item);
    }
    scene.next_id = first + copied.len() as u64;
    scene.selection = Default::default();
    Ok(scene)
}

/// The tags in `icon` that name no studio material.
pub fn unknown_tags(icon: &Scene) -> Vec<String> {
    let mut unknown: Vec<String> = icon
        .items
        .iter()
        .flat_map(|i| i.mesh.faces.iter().map(|f| f.material.clone()))
        .filter(|t| !t.is_empty() && !MATERIALS.iter().any(|m| m.tag == t))
        .collect();
    unknown.sort();
    unknown.dedup();
    unknown
}
