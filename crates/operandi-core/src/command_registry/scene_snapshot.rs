//! `operandi.scene.snapshot` (kit API 2): the evaluated scene as plain
//! JSON for bridges to outside renderers (KIT-2: they read the scene the
//! renderers read; KIT-3: they hand it to their own process).
//!
//! The answer is small by default: render size, the render camera, every
//! shown mesh with its world matrix and `revision`, the materials by tag
//! and the environment. Geometry (points, polygons, material tag per
//! polygon, UVs and shading normals per polygon corner) comes only for the
//! meshes named in `geometry:` (ids, or `all`), so a bridge that polls asks
//! again only for meshes whose `revision` changed. Replicator copies come
//! the same way: each scatter always has its `count` and `revision`, and
//! its `matrices` unless `matrices:` leaves them out (a fluid's 200,000
//! copies are about 18 MB of rows; sending them on every poll of a still
//! scene took most of a second).
use crate::camera_light::Projection;
use crate::shader_eval::{Context, Expr, Input, Principled};
use glam::DMat4;
use serde::Serialize;
use serde_json::{Map, Value, json, value::RawValue};
use std::collections::{BTreeMap, HashSet};

/// The handler behind the registry entry: a query changes nothing.
pub fn run(
    _: &mut crate::Editor,
    _: &str,
    _: &Map<String, Value>,
) -> Result<Option<crate::Command>, String> {
    Ok(None)
}

/// Which meshes the answer carries geometry for.
enum Geometry {
    None,
    All,
    Some(HashSet<u64>),
}

fn geometry_arg(a: &Map<String, Value>) -> Result<Geometry, String> {
    let Some(v) = a.get("geometry") else {
        return Ok(Geometry::None);
    };
    let text = match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Array(list) => list
            .iter()
            .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
            .collect::<Vec<_>>()
            .join(","),
        other => return Err(format!("geometry: {other} isn't a list of item ids")),
    };
    let text = text.trim();
    if text.eq_ignore_ascii_case("all") {
        return Ok(Geometry::All);
    }
    if text.is_empty() {
        return Ok(Geometry::None);
    }
    text.split(',')
        .map(|s| {
            s.trim()
                .parse::<u64>()
                .map_err(|_| format!("geometry: {s:?} isn't an item id"))
        })
        .collect::<Result<HashSet<u64>, String>>()
        .map(Geometry::Some)
}

/// `operandi.scene.snapshot [geometry:<ids>|all] [time:<s>] [lxo:true]
/// [matrices:all|none|<ids>] [transforms:true]`.
pub fn answer(
    e: &crate::Editor,
    name: &str,
    a: &Map<String, Value>,
) -> Option<Result<String, String>> {
    if name != "operandi.scene.snapshot" {
        return None;
    }
    // `transforms:true`: only where things are, read from the document
    // without evaluating it, cheap enough to ask on every tick of a live
    // link while a light or the camera is dragged.
    match flag(a.get("transforms")) {
        Some(true) => return Some(Ok(transforms(&e.scene).to_string())),
        Some(false) => {}
        None => {
            return Some(Err(format!(
                "transforms: {} isn't true or false",
                a["transforms"]
            )));
        }
    }
    // What renders read: mesh stacks, deformers and animation at the
    // current time, Replicators with their copies.
    // `time:<seconds>` reads another moment (motion blur samples, an
    // animation export) without touching the document.
    let time = match a.get("time") {
        None | Some(Value::Null) => None,
        Some(v) => match v
            .as_f64()
            .or_else(|| v.as_str().and_then(|t| t.trim().parse().ok()))
        {
            Some(t) if t.is_finite() => Some(crate::time_tick::Tick::from_seconds(t)),
            _ => return Some(Err(format!("time: {v} isn't a number of seconds"))),
        },
    };
    let posed = time
        .filter(|t| *t != e.scene.time.current)
        .map(|t| (t, crate::animation::evaluate_at(&e.scene, t)));
    let scene = match &posed {
        Some((t, p)) => crate::evaluate::evaluate(
            p,
            &e.mesh_stack,
            &e.eval,
            *t,
            crate::evaluate::Purpose::Final,
        ),
        None => e.evaluated(crate::evaluate::Purpose::Final),
    };
    let lxo = match flag(a.get("lxo")) {
        Some(on) => on,
        None => return Some(Err(format!("lxo: {} isn't true or false", a["lxo"]))),
    };
    let rows_wanted = match scatter_arg(a) {
        Ok(w) => w,
        Err(err) => return Some(Err(err)),
    };
    Some(geometry_arg(a).and_then(|g| {
        let scatters = scatter_memo(&scene);
        let mut answer = snapshot(&scene, &g);
        // Always a short summary, so a kit polling the scene knows when to
        // ask for the records themselves (a new file opened).
        if !e.scene.lxo_kept.is_empty() {
            answer.insert(
                "lxo_kept".into(),
                json!({
                    "source": e.scene.lxo_kept.source,
                    "items": e.scene.lxo_kept.items.len(),
                }),
            );
        }
        // The imported LXO's kept records (lxo/kept.rs), as imported: the
        // document's, not the evaluated scene's.
        if lxo {
            answer.insert(
                "lxo".into(),
                serde_json::to_value(&e.scene.lxo_kept).unwrap_or(Value::Null),
            );
        }
        let scatters = scatters
            .iter()
            .map(|scatter| ScatterJson {
                id: &scatter.id,
                replicator: scatter.replicator,
                source: scatter.source,
                count: scatter.count,
                revision: &scatter.revision,
                matrices: rows_wanted
                    .wants(&scatter.id)
                    .then_some(scatter.rows.as_ref()),
            })
            .collect();
        serde_json::to_string(&SnapshotJson {
            fields: answer,
            scatters,
        })
        .map_err(|err| err.to_string())
    }))
}

/// A true-or-false argument: absent is false, None when it is neither.
fn flag(v: Option<&Value>) -> Option<bool> {
    match v {
        None | Some(Value::Null) => Some(false),
        Some(Value::Bool(b)) => Some(*b),
        Some(Value::String(s)) => match s.trim() {
            "true" | "1" | "on" | "yes" => Some(true),
            "false" | "0" | "off" | "no" | "" => Some(false),
            _ => None,
        },
        Some(Value::Number(n)) => n.as_f64().map(|n| n != 0.),
        Some(_) => None,
    }
}

/// The render camera, the lights and every mesh's world matrix and
/// visibility, as the snapshot gives them, from the document as it is
/// (no mesh stacks, deformers or animation evaluated).
fn transforms(scene: &crate::Scene) -> Value {
    let frame = scene.render.frame;
    let camera_id = scene.render_camera();
    let size = camera_id
        .and_then(|id| scene.item(id))
        .and_then(|i| i.camera.as_ref())
        .map_or(frame, |c| c.render_size(frame));
    let meshes: Vec<Value> = scene
        .items
        .iter()
        .filter(|i| i.is_mesh() && crate::replicator::copy_replicator(i.id).is_none())
        .filter_map(|item| {
            let world = scene.world_matrix(item.id).ok()?;
            Some(json!({"id": item.id, "visible": scene.shows(item), "world": rows(world)}))
        })
        .collect();
    json!({
        "camera": camera_id.and_then(|id| camera(scene, id, size)),
        "lights": lights(scene),
        "meshes": meshes,
    })
}

/// Which scatters' `matrices` the answer carries (`matrices:`, like
/// `geometry:`): all (the default), none, or scatter ids.
enum Rows {
    All,
    None,
    Some(HashSet<String>),
}

impl Rows {
    fn wants(&self, id: &str) -> bool {
        match self {
            Rows::All => true,
            Rows::None => false,
            Rows::Some(ids) => ids.contains(id),
        }
    }
}

fn scatter_arg(a: &Map<String, Value>) -> Result<Rows, String> {
    let text = match a.get("matrices") {
        None | Some(Value::Null) => return Ok(Rows::All),
        Some(Value::Bool(b)) => return Ok(if *b { Rows::All } else { Rows::None }),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(list)) => list
            .iter()
            .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
            .collect::<Vec<_>>()
            .join(","),
        Some(other) => return Err(format!("matrices: {other} isn't all, none or scatter ids")),
    };
    let text = text.trim();
    if text.eq_ignore_ascii_case("all") || text.eq_ignore_ascii_case("true") {
        return Ok(Rows::All);
    }
    if text.is_empty() || text.eq_ignore_ascii_case("none") || text.eq_ignore_ascii_case("false") {
        return Ok(Rows::None);
    }
    Ok(Rows::Some(
        text.split(',').map(|s| s.trim().to_owned()).collect(),
    ))
}

/// One scatter as the answer gives it, its rows already written as JSON.
struct Scatter {
    id: String,
    replicator: u64,
    source: u64,
    count: usize,
    revision: String,
    rows: Box<RawValue>,
}

/// The scatters of the last evaluated scene asked about, by its items'
/// stamp (equal stamps, equal items: the same copies). A still scene
/// polled by a bridge gets them without placing a copy again.
type Scatters = std::sync::Arc<Vec<Scatter>>;

static SCATTER_MEMO: std::sync::Mutex<Option<(u64, crate::physics_items::PhysicsPoses, Scatters)>> =
    std::sync::Mutex::new(None);

fn scatter_memo(scene: &crate::Scene) -> Scatters {
    let stamp = scene.items.stamp();
    if let Ok(memo) = SCATTER_MEMO.lock()
        && let Some((s, physics, made)) = memo.as_ref()
        && *s == stamp
        && physics.same_snapshot(&scene.physics_poses)
    {
        return made.clone();
    }
    let made = Scatters::new(scatters(scene));
    if let Ok(mut memo) = SCATTER_MEMO.lock() {
        *memo = Some((stamp, scene.physics_poses.clone(), made.clone()));
    }
    made
}

/// Serialize memoized rows verbatim alongside the other snapshot fields.
#[derive(Serialize)]
struct SnapshotJson<'a> {
    #[serde(flatten)]
    fields: Map<String, Value>,
    scatters: Vec<ScatterJson<'a>>,
}

#[derive(Serialize)]
struct ScatterJson<'a> {
    id: &'a str,
    replicator: u64,
    source: u64,
    count: usize,
    revision: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    matrices: Option<&'a RawValue>,
}

/// Rows 0-2 the axes, row 3 the position (row-vector convention).
fn rows(m: DMat4) -> Value {
    let c = m.to_cols_array_2d();
    json!([c[0], c[1], c[2], c[3]])
}

/// What changes the evaluated shape: the mesh's content stamp, its
/// subdivision settings and the scene's smoothing (the normals).
fn revision(scene: &crate::Scene, item: &crate::Item) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(&item.subdivision)
        .unwrap_or_default()
        .hash(&mut h);
    format!("{:?}", scene.smoothing).hash(&mut h);
    format!("{:x}-{:x}", item.mesh.stamp(), h.finish())
}

fn snapshot(scene: &crate::Scene, geometry: &Geometry) -> Map<String, Value> {
    let frame = scene.render.frame;
    let camera_id = scene.render_camera();
    let size = camera_id
        .and_then(|id| scene.item(id))
        .and_then(|i| i.camera.as_ref())
        .map_or(frame, |c| c.render_size(frame));
    let tree = scene.shading_tree();
    let mut materials: BTreeMap<String, Value> = BTreeMap::new();
    let mut meshes = Vec::new();
    // A Replicator's copies come as scatters (one per Replicator and
    // source mesh), not as one mesh each.
    for item in scene
        .items
        .iter()
        .filter(|i| i.is_mesh() && crate::replicator::copy_replicator(i.id).is_none())
    {
        let visible = scene.shows(item);
        let Ok(world) = scene.world_matrix(item.id) else {
            continue;
        };
        let mut m = json!({
            "id": item.id,
            "name": item.name,
            "parent": item.parent,
            "visible": visible,
            "world": rows(world),
            "revision": revision(scene, item),
        });
        if let Some(source) = scene.instance_source(item.id)
            && let Value::Object(o) = &mut m
        {
            o.insert("instance_of".into(), json!(source));
        }
        // Visible to camera and Cast Shadows, from the shader over its
        // first polygon (the Octane object layer is per object).
        if visible
            && let Some(face) = item.mesh.faces.iter().next()
            && let Value::Object(o) = &mut m
        {
            let ancestors = scene.item_ancestors(item.id);
            let locators = scene.locator_frames(item.id);
            let ctx = Context {
                item: item.id,
                ancestors: &ancestors,
                material: &face.material,
                part: face.part.as_deref(),
                sets: &[],
                locators: &locators,
            };
            let sh = tree.evaluate(&ctx).shader;
            o.insert(
                "render".into(),
                json!({
                    "camera": sh.visible_to_camera,
                    "shadows": sh.cast_shadows,
                    "reflection": sh.visible_to_reflection,
                    "refraction": sh.visible_to_refraction,
                }),
            );
        }
        // Each tag's surface, as the first item that uses it sees it.
        if visible {
            let ancestors = scene.item_ancestors(item.id);
            let locators = scene.locator_frames(item.id);
            for face in item.mesh.faces.iter() {
                if materials.contains_key(&face.material) {
                    continue;
                }
                let ctx = Context {
                    item: item.id,
                    ancestors: &ancestors,
                    material: &face.material,
                    part: face.part.as_deref(),
                    sets: &[],
                    locators: &locators,
                };
                let p = tree.evaluate(&ctx).principled();
                let mut m = material(scene, &p);
                // The kit material that shades the tag (kit_materials.rs).
                if let Some(id) = tree.kit_material_at(&ctx)
                    && let Value::Object(o) = &mut m
                {
                    o.insert("kit_layer".into(), json!(id));
                }
                materials.insert(face.material.clone(), m);
            }
        }
        let wanted = match geometry {
            Geometry::None => false,
            Geometry::All => visible,
            Geometry::Some(ids) => ids.contains(&item.id),
        };
        if wanted && let Value::Object(o) = &mut m {
            for (k, v) in mesh_geometry(scene, item) {
                o.insert(k, v);
            }
        }
        meshes.push(m);
    }
    let t = &scene.time;
    let Value::Object(fields) = json!({
        "time": {
            "current": t.current.seconds(),
            "fps": t.rate.as_f64(),
            "start": t.start.seconds(),
            "end": t.end.seconds(),
        },
        "render": {"width": size[0], "height": size[1], "samples": scene.render.samples},
        "camera": camera_id.and_then(|id| camera(scene, id, size)),
        "materials": materials,
        "environment": environment(scene),
        "lights": lights(scene),
        "kit_items": scene.kit_items_snapshot(rows),
        "kit_layers": tree.kit_layers_snapshot(),
        "outputs": outputs(&tree),
        "meshes": meshes,
    }) else {
        unreachable!("snapshot is an object");
    };
    fields
}

/// The enabled Render Outputs in panel order: the type as the Shader
/// Tree names it and the settings a renderer's passes take.
fn outputs(tree: &crate::shader_tree::ShaderTree) -> Value {
    Value::Array(
        tree.render_outputs()
            .into_iter()
            .map(|o| {
                json!({
                    "id": o.id,
                    "name": o.name,
                    "effect": o.effect.label(),
                    "max_depth": o.settings.max_depth,
                    "occlusion_range": o.settings.occlusion_range,
                    "cryptomatte": o.settings.cryptomatte_type.label(),
                    "filename": o.settings.filename,
                    "format": o.settings.format,
                })
            })
            .collect(),
    )
}

/// Group visible copies by Instancer and source, and keep their world rows
/// as raw JSON so repeated polls can reuse them without rebuilding values.
fn scatters(scene: &crate::Scene) -> Vec<Scatter> {
    use std::hash::Hasher;
    let mut out = Vec::new();
    for rep in scene.items.iter().filter(|i| i.replicator.is_some()) {
        if !scene.shows(rep) {
            continue;
        }
        let mut by_source: BTreeMap<u64, Vec<DMat4>> = BTreeMap::new();
        for copy in crate::replicator::copies(scene, rep.id, false) {
            by_source.entry(copy.source).or_default().push(copy.world);
        }
        for (source, matrices) in by_source {
            let mut h = crate::fxhash::FxHasher::default();
            let mut rows: Vec<u8> = Vec::with_capacity(matrices.len() * 200 + 2);
            rows.push(b'[');
            for (k, m) in matrices.iter().enumerate() {
                for v in m.to_cols_array() {
                    h.write_u64(v.to_bits());
                }
                if k > 0 {
                    rows.push(b',');
                }
                write_rows(&mut rows, m);
            }
            rows.push(b']');
            out.push(Scatter {
                id: format!("{}|{}", rep.id, source),
                replicator: rep.id,
                source,
                count: matrices.len(),
                revision: format!("{:x}-{:x}", h.finish(), matrices.len()),
                rows: RawValue::from_string(String::from_utf8(rows).expect("JSON is UTF-8"))
                    .expect("the matrix writer makes valid JSON"),
            });
        }
    }
    out
}

/// `m` as [`rows`] writes it, straight into `out` (serde_json's own
/// number writing; null for a non-finite value).
fn write_rows(out: &mut Vec<u8>, m: &DMat4) {
    let _ = serde_json::to_writer(out, &m.to_cols_array_2d());
}

/// Every light that takes part in a render: its kind (lower case, as the
/// Create Light menu names it), world rows (lights shine down their local
/// −Z), intensity (dimmed by Dissolve), colour and the sizes its kind
/// uses; angles in degrees. Mesh and Dome lights are listed with their
/// kind only so a bridge can say it skips them.
fn lights(scene: &crate::Scene) -> Value {
    use crate::camera_light::{AreaShape, LightKind, ShadowType};
    let mut out = Vec::new();
    for item in &scene.items {
        let Some(l) = item.light.as_ref() else {
            continue;
        };
        if !l.renders(scene.shows(item)) {
            continue;
        }
        let Ok(world) = scene.world_matrix(item.id) else {
            continue;
        };
        let kind = match l.kind {
            LightKind::Directional => "directional",
            LightKind::Point => "point",
            LightKind::Spot => "spot",
            LightKind::Area => "area",
            LightKind::Portal => "portal",
            LightKind::Cylinder => "cylinder",
            LightKind::Mesh => "mesh",
            LightKind::Photometric => "photometric",
            LightKind::Dome => "dome",
        };
        let mut v = json!({
            "id": item.id,
            "name": item.name,
            "kind": kind,
            "world": rows(world),
            "intensity": l.intensity * (1.0 - l.dissolve),
            "color": l.color,
            "shadows": l.shadow != ShadowType::None,
            "visible_to_camera": l.visible_to_camera,
            "radius": l.radius,
            "spread_angle": l.spread_angle.to_degrees(),
            "cone_angle": l.cone_angle.to_degrees(),
            "soft_edge": l.soft_edge.to_degrees(),
            "width": l.width,
            "height": l.height,
            "ellipse": l.shape == AreaShape::Elliptical,
            "length": l.length,
        });
        if !l.photometry_file.is_empty()
            && let Value::Object(o) = &mut v
        {
            o.insert("ies".into(), json!(l.photometry_file));
        }
        out.push(v);
    }
    Value::Array(out)
}

/// The evaluated shape: subdivision at its render level, shading normals
/// as the viewport (and Cycles) shade it, the polygon's UVs from its named
/// first map, else its own.
fn mesh_geometry(scene: &crate::Scene, item: &crate::Item) -> Map<String, Value> {
    use crate::subdivision;
    let cage: &crate::Mesh = &item.mesh;
    let evaluated = subdivision::has_smooth(cage)
        .then(|| {
            let mut settings = item.subdivision.clone().unwrap_or_default();
            settings.subdivision_level = settings.subdivision_render_level;
            settings.catmull_clark_level = settings.catmull_clark_render_level;
            subdivision::display_surface(cage, &settings).ok()
        })
        .flatten();
    let owned;
    let mesh: &crate::Mesh = match evaluated {
        Some((m, _)) => {
            owned = m;
            &owned
        }
        None => cage,
    };
    let normals = crate::shading::mesh_corner_normals(mesh, &scene.smoothing);
    let first_map = crate::scene_items::vertex_map_order::first_uv_map_name(mesh)
        .and_then(|n| mesh.uv_maps.get(n));
    let has_uvs = first_map.is_some() || mesh.faces.iter().any(|f| f.uv.is_some());
    let mut uvs: Vec<[f64; 2]> = Vec::new();
    let mut corner_normals: Vec<[f64; 3]> = Vec::new();
    let mut polygons = Vec::with_capacity(mesh.faces.len());
    let mut tags = Vec::with_capacity(mesh.faces.len());
    for (f, face) in mesh.faces.iter().enumerate() {
        polygons.push(face.vertices.clone());
        tags.push(face.material.clone());
        for c in 0..face.vertices.len() {
            if has_uvs {
                let uv = face
                    .uv
                    .as_ref()
                    .and_then(|u| u.get(c).copied())
                    .or_else(|| first_map.and_then(|m| m.get(f)?.get(c).copied().flatten()))
                    .unwrap_or_default();
                uvs.push([uv.x, uv.y]);
            }
            let n = normals
                .get(f)
                .and_then(|n| n.get(c))
                .copied()
                .unwrap_or_default();
            corner_normals.push(n.to_array());
        }
    }
    let points: Vec<[f64; 3]> = mesh.vertices.iter().map(|v| v.to_array()).collect();
    let mut out = Map::new();
    out.insert("points".into(), json!(points));
    out.insert("polygons".into(), json!(polygons));
    out.insert("tags".into(), json!(tags));
    out.insert("normals".into(), json!(corner_normals));
    if has_uvs {
        out.insert("uvs".into(), json!(uvs));
    }
    out
}

/// The first image an input reads, as a file path.
fn image_of(scene: &crate::Scene, e: &Expr) -> Option<String> {
    let mut ids = Vec::new();
    e.images(&mut ids);
    ids.into_iter()
        .filter_map(|id| scene.image(id))
        .map(|i| i.path.clone())
        .find(|p| !p.is_empty())
}

/// An input that changes across a surface (a procedural pattern, a blend,
/// an image through a Texture Locator) as an OSL texture shader
/// (`shader_osl`), for renderers that compile OSL.
fn osl_of(scene: &crate::Scene, e: &Expr) -> Option<String> {
    if !crate::shader_osl::worth_a_shader(e) {
        return None;
    }
    let image = |id: u64| scene.image(id).map(|i| i.path.clone());
    crate::shader_osl::translate(e, &image).map(|s| s.code)
}

/// A surface's main values; an input that reads an image gives its file,
/// one that changes across the surface also an OSL shader (`*_osl`).
fn material(scene: &crate::Scene, p: &Principled) -> Value {
    let input = |which: Input| p.inputs.iter().find(|(i, _)| *i == which).map(|(_, e)| e);
    let mut m = Map::new();
    let scalar = |e: &Expr| e.constant().map(|c| c[0]);
    if let Some(e) = input(Input::BaseColor) {
        if let Some(c) = e.constant() {
            m.insert("albedo".into(), json!(c));
        }
        if let Some(path) = image_of(scene, e) {
            m.insert("albedo_tex".into(), json!(path));
        }
        if let Some(code) = osl_of(scene, e) {
            m.insert("albedo_osl".into(), json!(code));
        }
    }
    if let Some(e) = input(Input::Roughness) {
        if let Some(v) = scalar(e) {
            m.insert("roughness".into(), json!(v));
        }
        if let Some(path) = image_of(scene, e) {
            m.insert("roughness_tex".into(), json!(path));
        }
        if let Some(code) = osl_of(scene, e) {
            m.insert("roughness_osl".into(), json!(code));
        }
    }
    // Texture layers on these feed them as on Roughness: an image file,
    // or the whole stack (masks, blend modes, opacity) as OSL.
    for (which, key) in [
        (Input::Metallic, "metallic"),
        (Input::SpecularIorLevel, "specular"),
        (Input::Alpha, "opacity"),
    ] {
        let Some(e) = input(which) else { continue };
        if let Some(v) = scalar(e) {
            m.insert(key.into(), json!(v));
        }
        // A Dissolve image, cutout or mask must be evaluated to get opacity.
        if (which != Input::Alpha || !crate::shader_osl::worth_a_shader(e))
            && let Some(path) = image_of(scene, e)
        {
            m.insert(format!("{key}_tex"), json!(path));
        }
        if let Some(code) = osl_of(scene, e) {
            m.insert(format!("{key}_osl"), json!(code));
        }
    }
    if let Some(e) = p.bump.as_ref() {
        if let Some(path) = image_of(scene, e) {
            m.insert("bump_tex".into(), json!(path));
        }
        if let Some(code) = osl_of(scene, e) {
            m.insert("bump_osl".into(), json!(code));
        }
    }
    if let Some(path) = p.normal_map.as_ref().and_then(|e| image_of(scene, e)) {
        m.insert("normal_tex".into(), json!(path));
    }
    Value::Object(m)
}

/// The render camera: its frame as rows (row 2 the camera's back, so −row 2
/// looks into the scene), the horizontal field of view the picture gets
/// after the Film Fit, the film offset as a fraction of the picture, and
/// depth of field.
fn camera(scene: &crate::Scene, id: u64, size: [u32; 2]) -> Option<Value> {
    let item = scene.item(id)?;
    let cam = item.camera.as_ref()?;
    let frame = crate::camera_light::item_frame(scene, id)?;
    let aspect = f64::from(size[0]) / f64::from(size[1].max(1));
    let (half_w, _) = cam.half_tangents(aspect);
    let shift = cam.film_shift(aspect);
    let back = -frame.forward;
    let p = frame.position;
    let ortho = cam.projection == Projection::Orthographic;
    let mut c = json!({
        "id": id,
        "world": [
            [frame.right.x, frame.right.y, frame.right.z, 0.0],
            [frame.up.x, frame.up.y, frame.up.z, 0.0],
            [back.x, back.y, back.z, 0.0],
            [p.x, p.y, p.z, 1.0],
        ],
        "fov": (2.0 * half_w.atan()).to_degrees(),
        "projection": if ortho { "orthographic" } else { "perspective" },
        "lens_shift": [shift[0] / 2.0, shift[1] / 2.0],
        "focus_distance": scene.camera_focus_distance(id).unwrap_or(cam.focus_distance),
        "dof": cam.dof.enable,
        "aperture_radius": cam.dof.aperture_radius(cam.focal_length),
    });
    if ortho && let Value::Object(o) = &mut c {
        o.insert(
            "ortho_width".into(),
            json!(2.0 * cam.orthographic_half_size(aspect).0),
        );
    }
    Some(c)
}

/// The first shown environment's first image layer; else its Environment
/// Material (kind, colours and the gradient's exponents, the sun's
/// direction and light, the daylight's settings); `null` with none.
fn environment(scene: &crate::Scene) -> Value {
    use crate::environment::EnvironmentType;
    let Some(item) = scene.environments().find(|i| i.visible) else {
        return Value::Null;
    };
    let Some(env) = item.environment.as_ref() else {
        return Value::Null;
    };
    if let Some(sky) = scene.environment_sky_for_item(item) {
        return json!({"image": sky.path, "intensity": env.intensity});
    }
    let m = &env.material.settings;
    let kind = match m.kind {
        EnvironmentType::Constant => "constant",
        EnvironmentType::TwoColor => "two_color",
        EnvironmentType::FourColor => "four_color",
        EnvironmentType::Overcast => "overcast",
        EnvironmentType::Physical => "physical",
    };
    // Toward the sun: against the direction its light shines.
    let sun = m
        .daylight
        .sun_light
        .and_then(|id| crate::camera_light::item_frame(scene, id))
        .map(|f| {
            let d = -f.forward;
            [d.x, d.y, d.z]
        });
    json!({
        "kind": kind,
        "intensity": env.intensity,
        "zenith": m.zenith,
        "sky": m.sky,
        "ground": m.ground,
        "nadir": m.nadir,
        "horizon": m.color_at_height(0.0),
        "sun": sun,
        "sun_light": m.daylight.sun_light,
        "haze": m.daylight.haze,
        "clamp_sky_brightness": m.daylight.clamp_sky_brightness,
        "disc_size": m.daylight.disc_size,
        "disc_in_scatter": m.daylight.disc_in_scatter,
        "disc_color": m.daylight.disc_color,
        "sky_gamma": m.daylight.sky_gamma,
        "ground_albedo": m.daylight.ground_albedo,
        "sky_exponent": m.sky_exponent,
        "ground_exponent": m.ground_exponent,
        "visible_to_camera": env.visible_to_camera,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add_cube(e: &mut crate::Editor, name: &str) -> u64 {
        crate::command_line::run_line(e, &format!("mesh.new name:{name}"))
            .expect("a command")
            .expect("mesh.new");
        let id = e.scene.selection.item.expect("the new mesh");
        let item = e.scene.item_mut(id).expect("item");
        item.mesh = crate::Mesh::box_mesh(glam::DVec3::ZERO, glam::DVec3::ONE, 0)
            .expect("box")
            .into();
        id
    }

    fn editor_with_cube() -> crate::Editor {
        let mut e = crate::Editor::default();
        add_cube(&mut e, "Cube");
        e
    }

    fn ask(e: &crate::Editor, args: Value) -> Value {
        let Value::Object(a) = args else {
            unreachable!()
        };
        let text = answer(e, "operandi.scene.snapshot", &a)
            .expect("answers")
            .expect("ok");
        serde_json::from_str(&text).expect("json")
    }

    #[test]
    fn the_snapshot_lists_meshes_without_geometry_by_default() {
        let e = editor_with_cube();
        let s = ask(&e, json!({}));
        let meshes = s["meshes"].as_array().expect("meshes");
        assert_eq!(meshes.len(), 1);
        assert!(meshes[0].get("points").is_none());
        assert!(meshes[0]["revision"].as_str().is_some());
        assert_eq!(s["render"]["width"], json!(e.scene.render.frame[0]));
        assert!(s["materials"].as_object().is_some_and(|m| !m.is_empty()));
    }

    /// A procedural base colour comes as an OSL shader beside the plain
    /// values; a constant one doesn't.
    #[test]
    fn a_procedural_input_comes_as_osl() {
        let e = editor_with_cube();
        let item = &e.scene.items[0];
        let face = item.mesh.faces.iter().next().expect("a face");
        let ancestors = e.scene.item_ancestors(item.id);
        let locators = e.scene.locator_frames(item.id);
        let ctx = Context {
            item: item.id,
            ancestors: &ancestors,
            material: &face.material,
            part: face.part.as_deref(),
            sets: &[],
            locators: &locators,
        };
        let tree = e.scene.shading_tree();
        let mut p = tree.evaluate(&ctx).principled();
        assert!(material(&e.scene, &p).get("albedo_osl").is_none());
        let checker = Expr::Pattern(Box::new(crate::shader_eval::PatternLookup {
            pattern: crate::procedural::Procedural::new(crate::procedural::ProceduralKind::Checker)
                .pattern,
            axis: 1,
            vector: Expr::mesh_uv(None, [4., 4.], 0.),
        }));
        p.inputs.retain(|(i, _)| *i != Input::BaseColor);
        p.inputs.push((Input::BaseColor, checker));
        let m = material(&e.scene, &p);
        let code = m["albedo_osl"].as_str().expect("osl");
        assert!(code.contains("shader OperandiTexture(") && code.contains("op_pat(0,"));
    }

    #[test]
    fn geometry_comes_per_corner() {
        let e = editor_with_cube();
        let s = ask(&e, json!({"geometry": "all"}));
        let m = &s["meshes"][0];
        let polygons = m["polygons"].as_array().expect("polygons");
        let corners: usize = polygons.iter().map(|p| p.as_array().unwrap().len()).sum();
        assert_eq!(m["normals"].as_array().unwrap().len(), corners);
        assert_eq!(m["tags"].as_array().unwrap().len(), polygons.len());
        assert_eq!(m["points"].as_array().unwrap().len(), 8);
    }

    #[test]
    fn a_changed_mesh_gets_a_new_revision() {
        let mut e = editor_with_cube();
        let before = ask(&e, json!({}))["meshes"][0]["revision"].clone();
        add_cube(&mut e, "Second");
        let after = ask(&e, json!({}));
        assert_eq!(
            after["meshes"][0]["revision"], before,
            "the first cube is unchanged"
        );
        assert_ne!(
            after["meshes"][1]["revision"], before,
            "a new mesh, a new stamp"
        );
    }

    #[test]
    fn a_bad_id_is_refused() {
        let e = editor_with_cube();
        let Value::Object(a) = json!({"geometry": "x"}) else {
            unreachable!()
        };
        assert!(answer(&e, "operandi.scene.snapshot", &a).unwrap().is_err());
    }

    #[test]
    fn render_outputs_are_listed() {
        let e = editor_with_cube();
        let s = ask(&e, json!({}));
        let outputs = s["outputs"].as_array().expect("outputs");
        let tree = e.scene.shading_tree();
        assert_eq!(outputs.len(), tree.render_outputs().len());
        if let Some(o) = outputs.first() {
            assert!(o["effect"].as_str().is_some());
        }
    }

    #[test]
    fn transforms_only_give_where_things_are() {
        let mut e = editor_with_cube();
        let light = e
            .scene
            .add_light(
                crate::camera_light::LightSettings::new(crate::camera_light::LightKind::Point),
                Default::default(),
            )
            .expect("a light");
        let s = ask(&e, json!({"transforms": true}));
        let meshes = s["meshes"].as_array().expect("meshes");
        assert_eq!(meshes.len(), 1);
        assert_eq!(meshes[0]["world"].as_array().unwrap().len(), 4);
        assert!(
            meshes[0].get("revision").is_none(),
            "no shape, only the place"
        );
        assert_eq!(s["lights"][0]["id"], json!(light));
        assert!(s.get("materials").is_none());
        let full = ask(&e, json!({"transforms": "false"}));
        assert!(full.get("materials").is_some());
        let bad = answer(&e, "operandi.scene.snapshot", &{
            let Value::Object(a) = json!({"lxo": "maybe"}) else {
                unreachable!()
            };
            a
        });
        assert!(bad.expect("answers").is_err());
    }

    #[test]
    fn lights_come_with_kind_frame_and_values() {
        use crate::camera_light::{LightKind, LightSettings};
        let mut e = editor_with_cube();
        let mut area = LightSettings::new(LightKind::Area);
        area.intensity = 4.0;
        area.dissolve = 0.25;
        area.width = 2.0;
        let id = e
            .scene
            .add_light(area, Default::default())
            .expect("a light");
        let s = ask(&e, json!({}));
        let lights = s["lights"].as_array().expect("lights");
        let l = lights
            .iter()
            .find(|l| l["id"] == json!(id))
            .expect("listed");
        assert_eq!(l["kind"], "area");
        assert_eq!(l["intensity"], json!(3.0), "Dissolve dims it");
        assert_eq!(l["width"], json!(2.0));
        assert_eq!(l["world"].as_array().unwrap().len(), 4);
    }

    #[test]
    fn an_environment_without_an_image_gives_its_material() {
        let mut e = editor_with_cube();
        if e.scene.environments().next().is_none() {
            e.scene.add_environment().expect("an environment");
        }
        let s = ask(&e, json!({}));
        let env = &s["environment"];
        assert!(env.get("image").is_none());
        assert!(env["kind"].as_str().is_some());
        assert_eq!(env["horizon"].as_array().unwrap().len(), 3);
        // the gradient's shape and the daylight's settings come along
        assert!(env["sky_exponent"].as_f64().is_some());
        assert!(env["ground_exponent"].as_f64().is_some());
        assert!(env["disc_size"].as_f64().is_some());
        assert_eq!(env["ground_albedo"].as_array().unwrap().len(), 3);
        assert!(env.get("sun_light").is_some());
    }

    #[test]
    fn a_newer_daylight_takes_precedence_over_an_older_environment_image() {
        use crate::camera_light::{LightKind, LightSettings};
        use crate::environment::{EnvironmentEdit, EnvironmentType};
        let mut e = editor_with_cube();
        e.dispatch(crate::Command::SetEnvironmentImage {
            item: None,
            path: "/hdri/studio.exr".into(),
            width: 64,
            height: 32,
        })
        .unwrap();
        let image = ask(&e, json!({}))["environment"].clone();
        assert_eq!(image["image"], "/hdri/studio.exr");
        let id = e.scene.add_environment().unwrap();
        let sun = e
            .scene
            .add_light(
                LightSettings::new(LightKind::Directional),
                Default::default(),
            )
            .unwrap();
        for edit in [
            EnvironmentEdit::Kind(EnvironmentType::Physical),
            EnvironmentEdit::SunLight(Some(sun)),
            EnvironmentEdit::SkyExponent(1.2),
            EnvironmentEdit::GroundExponent(2.4),
            EnvironmentEdit::Haze(3.1),
            EnvironmentEdit::DiscSize(1.5),
            EnvironmentEdit::DiscColor([0.8, 0.6, 0.4]),
            EnvironmentEdit::SkyGamma(1.7),
            EnvironmentEdit::GroundAlbedo([0.2, 0.3, 0.4]),
            EnvironmentEdit::ClampSkyBrightness(false),
            EnvironmentEdit::DiscInScatter(0.3),
        ] {
            e.dispatch(crate::Command::EditEnvironment { item: id, edit })
                .unwrap();
        }
        let sky = &ask(&e, json!({}))["environment"];
        assert!(sky.get("image").is_none());
        for (key, value) in json!({
            "kind": "physical", "sun_light": sun, "sky_exponent": 1.2, "ground_exponent": 2.4,
            "haze": 3.1, "disc_size": 1.5, "disc_color": [0.8,0.6,0.4], "sky_gamma": 1.7,
            "ground_albedo": [0.2,0.3,0.4], "clamp_sky_brightness": false, "disc_in_scatter": 0.3,
        })
        .as_object()
        .unwrap()
        {
            assert_eq!(&sky[key], value, "{key}");
        }
        e.dispatch(crate::Command::Undo).unwrap();
        assert_eq!(ask(&e, json!({}))["environment"]["disc_in_scatter"], 0.0);
        e.dispatch(crate::Command::Redo).unwrap();
        assert_eq!(ask(&e, json!({}))["environment"], *sky);
        let bytes = crate::persistence::encode(&e.scene).unwrap();
        let reopened = crate::persistence::decode(&bytes).unwrap();
        assert_eq!(environment(&reopened), *sky);
        e.scene.item_mut(id).unwrap().visible = false;
        assert_eq!(ask(&e, json!({}))["environment"], image);
    }

    /// A cube copied onto `n` points in a row by an Instancer; its id.
    fn editor_with_copies(n: usize) -> (crate::Editor, u64) {
        let mut e = editor_with_cube();
        let proto = e.scene.selection.item.expect("cube");
        let cloud = add_cube(&mut e, "Points");
        e.scene.item_mut(cloud).expect("cloud").mesh = crate::Mesh {
            vertices: (0..n).map(|k| glam::DVec3::new(k as f64, 0., 0.)).collect(),
            ..Default::default()
        }
        .into();
        let rep = e.scene.add_replicator().expect("instancer");
        let settings = e
            .scene
            .item_mut(rep)
            .expect("rep")
            .replicator
            .as_mut()
            .expect("settings");
        settings.point_source = cloud;
        settings.prototype = proto;
        (e, rep)
    }

    #[test]
    fn scatters_have_a_count_and_a_revision_and_rows_on_request() {
        let (mut e, rep) = editor_with_copies(5);
        let all = ask(&e, json!({}));
        let scatter = &all["scatters"][0];
        let id = scatter["id"].as_str().expect("id").to_owned();
        assert!(id.starts_with(&format!("{rep}|")));
        assert_eq!(scatter["count"], 5);
        let rows = scatter["matrices"].as_array().expect("rows by default");
        assert_eq!(rows.len(), 5);
        // The rows are what `rows` writes for each copy.
        let copies =
            crate::replicator::copies(&e.evaluated(crate::evaluate::Purpose::Final), rep, false);
        assert_eq!(rows[3], super::rows(copies[3].world));
        // Left out on request, by none or by naming another scatter.
        let none = ask(&e, json!({"matrices": "none"}));
        assert!(none["scatters"][0].get("matrices").is_none());
        assert_eq!(none["scatters"][0]["revision"], scatter["revision"]);
        let other = ask(&e, json!({"matrices": ["1|2"]}));
        assert!(other["scatters"][0].get("matrices").is_none());
        let named = ask(&e, json!({"matrices": id}));
        assert_eq!(
            named["scatters"][0]["matrices"].as_array().map(Vec::len),
            Some(5)
        );
        // A moved point: a new revision.
        let cloud = e
            .scene
            .item(rep)
            .and_then(|i| i.replicator.as_ref())
            .expect("rep")
            .point_source;
        let mut mesh = (*e.scene.item(cloud).expect("cloud").mesh.shared()).clone();
        mesh.vertices[2].y = 1.;
        e.scene.item_mut(cloud).expect("cloud").mesh = mesh.into();
        let moved = ask(&e, json!({"matrices": "none"}));
        assert_ne!(moved["scatters"][0]["revision"], scatter["revision"]);
        assert_eq!(moved["scatters"][0]["count"], 5);
    }

    #[test]
    fn selected_scatter_rows_are_kept_separate_from_other_snapshot_data() {
        let (mut e, first) = editor_with_copies(2);
        let mut settings = e.scene.item(first).unwrap().replicator.clone();
        settings.as_mut().unwrap().random_position.x = 1.;
        let second = e.scene.add_replicator().unwrap();
        e.scene.item_mut(second).unwrap().replicator = settings;
        let full = ask(&e, json!({}));
        let previous = full["scatters"].as_array().unwrap();
        assert_eq!(previous.len(), 2);
        let request = ask(
            &e,
            json!({"matrices": [previous[1]["id"]], "geometry": "all"}),
        );
        assert!(request["scatters"][0].get("matrices").is_none());
        assert_eq!(request["scatters"][0]["revision"], previous[0]["revision"]);
        assert_eq!(request["scatters"][1], previous[1]);
        assert!(request["meshes"][0]["points"].is_array());

        let transforms = ask(
            &e,
            json!({"transforms": true, "matrices": "all", "geometry": "all"}),
        );
        assert!(transforms.get("scatters").is_none());
        assert!(transforms["meshes"][0].get("points").is_none());
    }

    #[test]
    fn a_bad_matrices_value_is_refused() {
        let e = editor_with_cube();
        let Value::Object(a) = json!({"matrices": 3}) else {
            unreachable!()
        };
        assert!(
            answer(&e, "operandi.scene.snapshot", &a)
                .expect("answers")
                .is_err()
        );
    }

    #[test]
    fn many_copies_come_whole_and_in_order() {
        // Past PARALLEL_COPIES, so the copies are made side by side.
        let (e, rep) = editor_with_copies(5000);
        let s = ask(&e, json!({}));
        let rows = s["scatters"][0]["matrices"].as_array().expect("rows");
        assert_eq!(rows.len(), 5000);
        for (k, row) in rows.iter().enumerate().step_by(997) {
            assert_eq!(row[3][0], json!(k as f64), "copy {k} sits on point {k}");
        }
        let shown = e.evaluated(crate::evaluate::Purpose::Final);
        let copies: Vec<&crate::Item> = shown
            .items
            .iter()
            .filter(|i| crate::replicator::copy_replicator(i.id) == Some(rep))
            .collect();
        assert_eq!(copies.len(), 5000);
        assert_eq!(shown.items.replica_count(), 5000);
        for (k, c) in copies.iter().enumerate().step_by(613) {
            assert_eq!(
                crate::replicator::copy_instance(&shown, c.id, false),
                Some(k as u64)
            );
            assert!((c.transform.translation.x - k as f64).abs() < 1e-9);
        }
    }
}
