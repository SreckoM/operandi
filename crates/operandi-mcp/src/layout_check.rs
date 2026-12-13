//! `layout_check`: checks one part of a multi-agent build against its
//! layout, in millimetres, without changing anything.
//!
//! A layout (JSON, given inline or as a file) names each part's proxy
//! shapes (the hull it must stay inside), its contacts (stands on the
//! floor, flush with a wall, its top at a height, sits on something at a
//! point) and the pairs of parts allowed to touch or overlap. The part's
//! geometry is the session's shown meshes (or the given items) in world
//! space, as the view picks them, references' files included. Three
//! checks, each with how far off it is:
//!
//! - hull: every point inside at least one of the part's own shapes;
//! - contacts: each contact met within `tolerance_contact`;
//! - collisions: no point of the part inside another part's shape deeper
//!   than `tolerance_hull`, except for allowed pairs. Points are the
//!   vertices and polygon centres, so a long diagonal piece is tested
//!   along its length, not by its bounding box.
//!
//! Renders with Storm show no shadows on the Mac, so a floating part can
//! look fine in a picture; this check measures it instead.
use glam::DVec3;
use operandi_core::{Editor, Result};
use serde_json::{Map, Value, json};

/// Tolerances when the layout doesn't give them: 5 mm, what the
/// multi-agent test used for both.
pub const DEFAULT_TOLERANCE: f64 = 0.005;
/// Metres to millimetres in answers.
const MM: f64 = 1000.0;

/// One proxy shape, metres in world space.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Box {
        min: DVec3,
        max: DVec3,
    },
    /// Upright (along Y): `centre` is the middle of the cylinder.
    Cylinder {
        centre: DVec3,
        radius: f64,
        height: f64,
    },
}

impl Shape {
    /// How far `p` is outside the shape; 0 inside.
    pub fn outside(&self, p: DVec3) -> f64 {
        match self {
            Shape::Box { min, max } => (*min - p).max(p - *max).max(DVec3::ZERO).length(),
            Shape::Cylinder {
                centre,
                radius,
                height,
            } => {
                let r = ((p.x - centre.x).hypot(p.z - centre.z) - radius).max(0.0);
                let h = height / 2.0;
                let y = (centre.y - h - p.y).max(p.y - centre.y - h).max(0.0);
                r.hypot(y)
            }
        }
    }

    /// How deep `p` is inside the shape (distance to its surface); 0
    /// outside.
    pub fn depth(&self, p: DVec3) -> f64 {
        match self {
            Shape::Box { min, max } => (p - *min).min(*max - p).min_element().max(0.0),
            Shape::Cylinder {
                centre,
                radius,
                height,
            } => {
                let r = radius - (p.x - centre.x).hypot(p.z - centre.z);
                let h = height / 2.0 - (p.y - centre.y).abs();
                r.min(h).max(0.0)
            }
        }
    }
}

/// A part's contact.
#[derive(Clone, Debug, PartialEq)]
pub enum Contact {
    /// Lowest point at `y` (the floor, default 0).
    Floor { y: f64 },
    /// Lowest Z at `z` (back flush with a wall facing +Z).
    Wall { z: f64 },
    /// Highest point at `y` (a tabletop something stands on).
    Top { y: f64 },
    /// Lowest point at `y`, footprint centre within `radius` of
    /// `point` (x, z): sits on something there.
    On {
        y: f64,
        point: [f64; 2],
        radius: f64,
    },
}

/// One part of a layout.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub name: String,
    pub proxies: Vec<(String, Shape)>,
    pub contacts: Vec<Contact>,
}

/// A layout: parts, allowed pairs and tolerances.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub parts: Vec<Part>,
    pub allowed: Vec<[String; 2]>,
    pub tolerance_hull: f64,
    pub tolerance_contact: f64,
}

impl Layout {
    fn allows(&self, a: &str, b: &str) -> bool {
        self.allowed
            .iter()
            .any(|[x, y]| (x == a && y == b) || (x == b && y == a))
    }
}

fn vec3(v: &Value, what: &str) -> Result<DVec3> {
    let a = v
        .as_array()
        .filter(|a| a.len() == 3)
        .ok_or_else(|| format!("{what} is [x, y, z]"))?;
    let n = |k: usize| a[k].as_f64().ok_or_else(|| format!("{what} is [x, y, z]"));
    Ok(DVec3::new(n(0)?, n(1)?, n(2)?))
}

fn number(v: &Value, key: &str, what: &str) -> Result<f64> {
    v.get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("{what} needs a number {key}"))
}

fn shape(v: &Value, what: &str) -> Result<Shape> {
    match v.get("shape").and_then(Value::as_str) {
        Some("box") => {
            let min = vec3(v.get("min").unwrap_or(&Value::Null), &format!("{what} min"))?;
            let max = vec3(v.get("max").unwrap_or(&Value::Null), &format!("{what} max"))?;
            if min.cmpgt(max).any() {
                return Err(format!("{what}: min is above max"));
            }
            Ok(Shape::Box { min, max })
        }
        Some("cylinder") => Ok(Shape::Cylinder {
            centre: vec3(
                v.get("centre").unwrap_or(&Value::Null),
                &format!("{what} centre"),
            )?,
            radius: number(v, "radius", what)?,
            height: number(v, "height", what)?,
        }),
        _ => Err(format!("{what}: shape is \"box\" or \"cylinder\"")),
    }
}

/// One contact in the layout's JSON form.
pub fn parse_contact(v: &Value, what: &str) -> Result<Contact> {
    let y = |default: Option<f64>| match v.get("y").and_then(Value::as_f64).or(default) {
        Some(y) => Ok(y),
        None => Err(format!("{what} needs a number y")),
    };
    match v.get("kind").and_then(Value::as_str) {
        Some("floor") => Ok(Contact::Floor { y: y(Some(0.0))? }),
        Some("wall") => Ok(Contact::Wall {
            z: number(v, "z", what)?,
        }),
        Some("top") => Ok(Contact::Top { y: y(None)? }),
        Some("on") => {
            let p = v
                .get("point")
                .and_then(Value::as_array)
                .filter(|a| a.len() == 2)
                .and_then(|a| Some([a[0].as_f64()?, a[1].as_f64()?]))
                .ok_or_else(|| format!("{what}: point is [x, z]"))?;
            Ok(Contact::On {
                y: y(None)?,
                point: p,
                radius: number(v, "radius", what)?,
            })
        }
        _ => Err(format!("{what}: kind is floor, wall, top or on")),
    }
}

fn part(name: &str, v: &Value) -> Result<Part> {
    let proxies = v
        .get("proxies")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| format!("part {name} needs proxies"))?
        .iter()
        .enumerate()
        .map(|(k, s)| {
            let label = s
                .get("name")
                .and_then(Value::as_str)
                .map_or_else(|| format!("{name} proxy {}", k + 1), str::to_owned);
            Ok((label.clone(), shape(s, &label)?))
        })
        .collect::<Result<Vec<_>>>()?;
    let contacts = match v.get("contacts") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => a
            .iter()
            .map(|c| parse_contact(c, &format!("part {name} contact")))
            .collect::<Result<_>>()?,
        Some(_) => return Err(format!("part {name}: contacts is a list")),
    };
    Ok(Part {
        name: name.to_owned(),
        proxies,
        contacts,
    })
}

/// Reads a layout in the JSON form the tool takes.
pub fn parse_layout(v: &Value) -> Result<Layout> {
    let parts = v
        .get("parts")
        .and_then(Value::as_object)
        .ok_or("layout needs parts: {name: {proxies, contacts}}")?
        .iter()
        .map(|(name, p)| part(name, p))
        .collect::<Result<Vec<_>>>()?;
    let allowed = match v.get("allowed_overlaps") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => a
            .iter()
            .map(|pair| {
                let pair = pair.as_array().filter(|p| p.len() == 2);
                let name = |k: usize| pair.and_then(|p| p[k].as_str()).map(str::to_owned);
                match (name(0), name(1)) {
                    (Some(a), Some(b)) => Ok([a, b]),
                    _ => Err("allowed_overlaps is a list of [part, part]".to_string()),
                }
            })
            .collect::<Result<_>>()?,
        Some(_) => return Err("allowed_overlaps is a list of [part, part]".into()),
    };
    let tolerance = |key: &str| {
        v.get(key)
            .and_then(Value::as_f64)
            .unwrap_or(DEFAULT_TOLERANCE)
    };
    Ok(Layout {
        parts,
        allowed,
        tolerance_hull: tolerance("tolerance_hull"),
        tolerance_contact: tolerance("tolerance_contact"),
    })
}

/// An item's vertices and polygon centres in world space.
pub fn world_points(
    scene: &operandi_core::Scene,
    item: &operandi_core::Item,
) -> Result<Vec<DVec3>> {
    let world = scene.world_matrix(item.id)?;
    let v = &item.mesh.vertices;
    let mut out: Vec<DVec3> = v.iter().map(|p| world.transform_point3(*p)).collect();
    for face in item.mesh.faces.iter() {
        let corners = &face.vertices;
        if corners.len() > 2 {
            let sum: DVec3 = corners.iter().map(|&k| v[k as usize]).sum();
            out.push(world.transform_point3(sum / corners.len() as f64));
        }
    }
    Ok(out)
}

/// The points checked: vertices and polygon centres of the given items
/// (or every shown mesh but the layout's proxies), world space, as the
/// view picks them.
fn points(editor: &Editor, items: Option<&[u64]>) -> Result<Vec<DVec3>> {
    let picked = editor.evaluated(operandi_core::evaluate::Purpose::Pick);
    let expanded = operandi_core::reference_item::expand(&picked);
    let scene = expanded.as_ref().unwrap_or(&picked);
    let wanted = |item: &operandi_core::Item| {
        let owner = operandi_core::reference_item::member_reference(item.id).unwrap_or(item.id);
        match items {
            // The item, a Reference item's file, or anything under them.
            Some(ids) => {
                let mut at = Some(owner);
                while let Some(id) = at {
                    if ids.contains(&id) {
                        return true;
                    }
                    at = scene.item(id).and_then(|i| i.parent);
                }
                false
            }
            None => !crate::layout_tags::is_proxy(item),
        }
    };
    let mut out = Vec::new();
    for item in &scene.items {
        if item.mesh.vertices.is_empty() || !wanted(item) || !scene.shows(item) {
            continue;
        }
        out.extend(world_points(scene, item)?);
    }
    if out.is_empty() {
        return Err("Nothing to check: no shown mesh with points".into());
    }
    Ok(out)
}

fn round_mm(m: f64) -> f64 {
    (m * MM * 10.0).round() / 10.0
}

fn v3(p: DVec3) -> Value {
    let r = |x: f64| (x * 1e4).round() / 1e4;
    json!([r(p.x), r(p.y), r(p.z)])
}

/// The hull check: the worst point outside the part's own shapes.
fn hull(part: &Part, points: &[DVec3], tolerance: f64) -> Value {
    let (worst, at) = points
        .iter()
        .map(|&p| {
            let d = part
                .proxies
                .iter()
                .map(|(_, s)| s.outside(p))
                .fold(f64::MAX, f64::min);
            (d, p)
        })
        .fold(
            (0.0, None),
            |(w, at), (d, p)| if d > w { (d, Some(p)) } else { (w, at) },
        );
    // Float noise on a point lying on a proxy's face is not outside.
    let at = at.filter(|_| round_mm(worst) > 0.0);
    json!({
        "pass": worst <= tolerance,
        "worst_outside_mm": round_mm(worst),
        "at": at.map(v3),
    })
}

/// Each contact: whether it is met and how far off it is.
fn contacts(part: &Part, lo: DVec3, hi: DVec3, tolerance: f64) -> Vec<Value> {
    part.contacts
        .iter()
        .map(|c| {
            let (kind, error, about) = match c {
                Contact::Floor { y } => ("floor", (lo.y - y).abs(), format!("lowest point y {:.4} (want {y})", lo.y)),
                Contact::Wall { z } => ("wall", (lo.z - z).abs(), format!("lowest z {:.4} (want {z})", lo.z)),
                Contact::Top { y } => ("top", (hi.y - y).abs(), format!("highest point y {:.4} (want {y})", hi.y)),
                Contact::On { y, point, radius } => {
                    let mid = [(lo.x + hi.x) / 2.0, (lo.z + hi.z) / 2.0];
                    let off = (mid[0] - point[0]).hypot(mid[1] - point[1]);
                    let error = (lo.y - y).abs().max(if off <= *radius { 0.0 } else { off });
                    let about = format!(
                        "lowest point y {:.4} (want {y}); footprint centre [{:.3}, {:.3}] is {:.0} mm from [{}, {}]",
                        lo.y, mid[0], mid[1], off * MM, point[0], point[1]
                    );
                    ("on", error, about)
                }
            };
            json!({"kind": kind, "pass": error <= tolerance, "off_mm": round_mm(error), "about": about})
        })
        .collect()
}

/// Every other part's shape the part reaches into, deepest first.
fn collisions(layout: &Layout, part: &Part, points: &[DVec3]) -> Value {
    let mut hits = Vec::new();
    for other in layout.parts.iter().filter(|o| o.name != part.name) {
        let allowed = layout.allows(&part.name, &other.name);
        for (name, s) in &other.proxies {
            let depth = points.iter().map(|&p| s.depth(p)).fold(0.0, f64::max);
            if depth > layout.tolerance_hull {
                hits.push((
                    depth,
                    json!({"part": other.name, "proxy": name,
                    "depth_mm": round_mm(depth), "allowed": allowed}),
                ));
            }
        }
    }
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    let pass = hits.iter().all(|(_, h)| h["allowed"] == true);
    json!({"pass": pass, "hits": hits.into_iter().map(|(_, h)| h).collect::<Vec<_>>()})
}

/// Checks `part_name`'s geometry in `editor` against `layout`.
pub fn check(
    editor: &Editor,
    layout: &Layout,
    part_name: &str,
    items: Option<&[u64]>,
) -> Result<Value> {
    let part = layout
        .parts
        .iter()
        .find(|p| p.name == part_name)
        .ok_or_else(|| {
            let names: Vec<&str> = layout.parts.iter().map(|p| p.name.as_str()).collect();
            format!(
                "No part {part_name} in the layout; parts: {}",
                names.join(", ")
            )
        })?;
    let points = points(editor, items)?;
    let lo = points
        .iter()
        .copied()
        .fold(DVec3::splat(f64::MAX), DVec3::min);
    let hi = points
        .iter()
        .copied()
        .fold(DVec3::splat(f64::MIN), DVec3::max);
    let hull = hull(part, &points, layout.tolerance_hull);
    let contacts = contacts(part, lo, hi, layout.tolerance_contact);
    let collisions = collisions(layout, part, &points);
    let pass = hull["pass"] == true
        && contacts.iter().all(|c| c["pass"] == true)
        && collisions["pass"] == true;
    Ok(json!({
        "part": part.name,
        "pass": pass,
        "bounds": {"min": v3(lo), "max": v3(hi)},
        "hull": hull,
        "contacts": contacts,
        "collisions": collisions,
        "tolerance_mm": {"hull": round_mm(layout.tolerance_hull), "contact": round_mm(layout.tolerance_contact)},
    }))
}

/// The `layout_check` tool: `part`, `layout` or `layout_file`, `items`.
pub fn layout_check(editor: &Editor, args: &Map<String, Value>) -> Result<Value> {
    crate::commands::check_keys(
        "layout_check",
        args,
        &["part", "layout", "layout_file", "items"],
    )?;
    let part = args
        .get("part")
        .and_then(Value::as_str)
        .ok_or("part is required: the part's name in the layout")?;
    let mut from_scene = false;
    let layout = match (
        args.get("layout"),
        args.get("layout_file").and_then(Value::as_str),
    ) {
        (Some(v), None) if v.is_object() => parse_layout(v)?,
        (None, Some(file)) => {
            let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
            let v: Value = serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?;
            parse_layout(&v)?
        }
        (None, None) => {
            from_scene = true;
            crate::layout_tags::from_scene(editor)?
        }
        _ => return Err("Give layout (an object) or layout_file (a path), not both; neither reads the scene's layout.part tags".into()),
    };
    let items = match args.get("items") {
        None | Some(Value::Null) => None,
        Some(Value::Array(a)) => Some(
            a.iter()
                .map(|v| v.as_u64().ok_or("items is a list of item ids".to_string()))
                .collect::<Result<Vec<u64>>>()?,
        ),
        Some(_) => return Err("items is a list of item ids".into()),
    };
    let items = match items {
        Some(items) => Some(items),
        None => {
            let named = items_named(editor, part);
            if named.is_empty() && from_scene {
                return Err(format!(
                    "Which items are {part}? Give items, or name an item (or a Reference item's file) {part}: the scene holds the whole layout"
                ));
            }
            Some(named).filter(|n| !n.is_empty())
        }
    };
    check(editor, &layout, part, items.as_deref())
}

/// Items standing for `part` by name: an item called `part`, or a
/// Reference item whose file is `<part>.<ext>` (case ignored); tagged
/// proxies never.
fn items_named(editor: &Editor, part: &str) -> Vec<u64> {
    let stem = |file: &str| {
        std::path::Path::new(file)
            .file_stem()
            .and_then(|s| s.to_str())
            .map(str::to_owned)
    };
    editor
        .scene
        .items
        .iter()
        .filter(|i| !crate::layout_tags::is_proxy(i))
        .filter(|i| {
            i.name.eq_ignore_ascii_case(part)
                || i.reference
                    .as_ref()
                    .and_then(|r| stem(&r.file))
                    .is_some_and(|s| s.eq_ignore_ascii_case(part))
        })
        .map(|i| i.id)
        .collect()
}

/// `layout_check`'s tool definition.
pub fn definition() -> Value {
    json!({
        "name": "layout_check",
        "description": "Check a part of a multi-agent build against its layout, in millimetres; changes nothing. The layout (inline, a JSON file, or neither: the session's blocking items tagged layout.part, see layout_get) gives each part its proxies (the hull it must stay inside: boxes {shape:\"box\", min, max} and upright cylinders {shape:\"cylinder\", centre (the middle), radius, height}, metres, world space, Y up), its contacts ({kind:\"floor\", y (default 0)}: lowest point there; {kind:\"wall\", z}: lowest Z there; {kind:\"top\", y}: highest point there; {kind:\"on\", y, point:[x, z], radius}: lowest point at y with the footprint centred within radius of point), allowed_overlaps ([[part, part], ...]) and tolerance_hull / tolerance_contact (metres, default 0.005). The part's geometry is items if given; else the items named like the part (an item called <part>, or a Reference item whose file is <part>.opscene) with their children; else, when a layout or layout_file is given (a worker's own scene), every shown mesh but tagged proxies. Reading the layout from the scene's tags needs items or a named item, since that scene holds every part. Geometry is taken as the view shows it, references' files included. Answers pass, bounds, hull (worst point outside the part's proxies), each contact (off_mm) and collisions (other parts' proxies its vertices or polygon centres reach into, deepest first, allowed or not; depth_mm is how far the deepest point is from that proxy's nearest face, so it is at most half a thin proxy's thickness). A part that is moved fails both its contact and its hull: both are reported. Storm pictures have no shadows on the Mac, so a floating part can look right; this measures it.",
        "inputSchema": {"type": "object", "properties": {
            "part": {"type": "string", "description": "The part's name in the layout."},
            "layout": {"type": "object", "description": "The layout: {parts: {name: {proxies, contacts}}, allowed_overlaps, tolerance_hull, tolerance_contact}."},
            "layout_file": {"type": "string", "description": "A JSON file holding the layout, instead of layout."},
            "items": {"type": "array", "items": {"type": "integer"}, "description": "Item ids to check (a Reference item covers its file); default every shown mesh."}
        }, "required": ["part"], "additionalProperties": false}
    })
}
