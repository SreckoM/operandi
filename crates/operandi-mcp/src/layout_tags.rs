//! Layouts kept in the scene: the manager's blocking items, tagged with
//! the part they stand for, are the layout's proxies.
//!
//! Tags (Item tags, `item.channel name:"tag:<kind>"`, saved with the
//! scene):
//! - `layout.part`: the part's name. The item's world bounds become one
//!   of the part's proxies, named after the item.
//! - `layout.shape`: `box` (default) or `cylinder` (upright: radius from
//!   the wider of X and Z, height from Y).
//! - `layout.contacts`: the part's contacts, `;`-separated, each a kind
//!   and `key=value` numbers: `floor`, `floor y=0.1`, `wall z=-1.35`,
//!   `top y=0.55`, `on y=0.55 x=0.85 z=0.12 r=0.03`.
//! - `layout.allow`: other parts this part may reach into,
//!   comma-separated.
//!
//! `layout_get` turns them into the JSON `layout_check` takes (and can
//! write it for headless workers, whose own scenes hold no proxies);
//! `layout_check` without `layout` or `layout_file` reads them from the
//! session and leaves the proxy items out of the part's geometry.
use crate::layout_check::{Contact, Layout, Part, Shape};
use glam::DVec3;
use operandi_core::{Editor, Result};
use serde_json::{Map, Value, json};

pub const PART: &str = "layout.part";
pub const SHAPE: &str = "layout.shape";
pub const CONTACTS: &str = "layout.contacts";
pub const ALLOW: &str = "layout.allow";

fn tag<'a>(item: &'a operandi_core::Item, kind: &str) -> Option<&'a str> {
    item.common
        .extras
        .tags
        .iter()
        .find(|t| t.kind == kind)
        .map(|t| t.value.trim())
        .filter(|v| !v.is_empty())
}

/// Whether `item` is a layout proxy (tagged with its part).
pub fn is_proxy(item: &operandi_core::Item) -> bool {
    tag(item, PART).is_some()
}

/// One `layout.contacts` entry, in `layout_check`'s JSON form.
fn contact_json(entry: &str, what: &str) -> Result<Value> {
    let mut words = entry.split_whitespace();
    let kind = words
        .next()
        .ok_or_else(|| format!("{what}: empty contact"))?;
    let mut c = Map::new();
    c.insert("kind".into(), json!(kind));
    let (mut x, mut z) = (None, None);
    for word in words {
        let (key, value) = word
            .split_once('=')
            .ok_or_else(|| format!("{what}: {word} is not key=number"))?;
        let value: f64 = value
            .parse()
            .map_err(|_| format!("{what}: {word} is not key=number"))?;
        match (kind, key) {
            ("on", "x") => x = Some(value),
            ("on", "z") => z = Some(value),
            ("on", "r") => drop(c.insert("radius".into(), json!(value))),
            (_, "y" | "z") => drop(c.insert(key.into(), json!(value))),
            _ => return Err(format!("{what}: {kind} takes no {key}")),
        }
    }
    if kind == "on" {
        let (Some(x), Some(z)) = (x, z) else {
            return Err(format!("{what}: on needs x= and z= (where it stands)"));
        };
        c.insert("point".into(), json!([x, z]));
    }
    Ok(Value::Object(c))
}

/// A tagged item's world bounds, as the view picks it.
fn bounds(
    scene: &operandi_core::Scene,
    item: &operandi_core::Item,
) -> Result<Option<(DVec3, DVec3)>> {
    let points = crate::layout_check::world_points(scene, item)?;
    Ok(points.first().map(|&first| {
        points
            .iter()
            .fold((first, first), |(lo, hi), &p| (lo.min(p), hi.max(p)))
    }))
}

fn proxy_shape(item: &operandi_core::Item, lo: DVec3, hi: DVec3) -> Result<Shape> {
    match tag(item, SHAPE).unwrap_or("box") {
        "box" => Ok(Shape::Box { min: lo, max: hi }),
        "cylinder" => {
            let size = hi - lo;
            Ok(Shape::Cylinder {
                centre: (lo + hi) / 2.0,
                radius: size.x.max(size.z) / 2.0,
                height: size.y,
            })
        }
        other => Err(format!(
            "{}: {SHAPE} is box or cylinder, not {other}",
            item.name
        )),
    }
}

/// The layout the session's tagged items describe.
pub fn from_scene(editor: &Editor) -> Result<Layout> {
    let picked = editor.evaluated(operandi_core::evaluate::Purpose::Pick);
    let mut parts: Vec<Part> = Vec::new();
    let mut allowed = Vec::new();
    for item in picked.items.iter().filter(|i| is_proxy(i)) {
        let name = tag(item, PART).unwrap_or_default().to_owned();
        let Some((lo, hi)) = bounds(&picked, item)? else {
            return Err(format!("{}: a {PART} item needs geometry", item.name));
        };
        let at = match parts.iter().position(|p| p.name == name) {
            Some(at) => at,
            None => {
                parts.push(Part {
                    name: name.clone(),
                    ..Part::default()
                });
                parts.len() - 1
            }
        };
        let part = &mut parts[at];
        part.proxies
            .push((item.name.clone(), proxy_shape(item, lo, hi)?));
        if let Some(text) = tag(item, CONTACTS) {
            let what = format!("{} {CONTACTS}", item.name);
            for entry in text.split(';').map(str::trim).filter(|e| !e.is_empty()) {
                let c = crate::layout_check::parse_contact(&contact_json(entry, &what)?, &what)?;
                if !part.contacts.contains(&c) {
                    part.contacts.push(c);
                }
            }
        }
        for other in tag(item, ALLOW)
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
        {
            let pair = [name.clone(), other.to_owned()];
            if !other.is_empty() && !allowed.contains(&pair) {
                allowed.push(pair);
            }
        }
    }
    if parts.is_empty() {
        return Err(format!(
            "No layout in the scene: tag the blocking items with {PART} (item.channel name:\"tag:{PART}\" value:<part>)"
        ));
    }
    Ok(Layout {
        parts,
        allowed,
        tolerance_hull: crate::layout_check::DEFAULT_TOLERANCE,
        tolerance_contact: crate::layout_check::DEFAULT_TOLERANCE,
    })
}

/// Metres to the micrometre, dropping float noise from bounds.
fn round(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

fn v3(p: DVec3) -> Value {
    json!([round(p.x), round(p.y), round(p.z)])
}

fn contact_to_json(c: &Contact) -> Value {
    match c {
        Contact::Floor { y } => json!({"kind": "floor", "y": y}),
        Contact::Wall { z } => json!({"kind": "wall", "z": z}),
        Contact::Top { y } => json!({"kind": "top", "y": y}),
        Contact::On { y, point, radius } => {
            json!({"kind": "on", "y": y, "point": point, "radius": radius})
        }
    }
}

/// `layout` as the JSON `layout_check` reads.
pub fn to_json(layout: &Layout) -> Value {
    let parts: Map<String, Value> = layout
        .parts
        .iter()
        .map(|p| {
            let proxies: Vec<Value> = p
                .proxies
                .iter()
                .map(|(name, s)| match s {
                    Shape::Box { min, max } => {
                        json!({"name": name, "shape": "box", "min": v3(*min), "max": v3(*max)})
                    }
                    Shape::Cylinder { centre, radius, height } => json!({"name": name,
                        "shape": "cylinder", "centre": v3(*centre), "radius": round(*radius), "height": round(*height)}),
                })
                .collect();
            let contacts: Vec<Value> = p.contacts.iter().map(contact_to_json).collect();
            (p.name.clone(), json!({"proxies": proxies, "contacts": contacts}))
        })
        .collect();
    json!({
        "parts": parts,
        "allowed_overlaps": layout.allowed,
        "tolerance_hull": layout.tolerance_hull,
        "tolerance_contact": layout.tolerance_contact,
    })
}

/// The `layout_get` tool: the session's tagged layout, written to `path`
/// when given.
pub fn layout_get(editor: &Editor, args: &Map<String, Value>) -> Result<Value> {
    crate::commands::check_keys("layout_get", args, &["path"])?;
    let layout = to_json(&from_scene(editor)?);
    match args.get("path") {
        None | Some(Value::Null) => Ok(json!({"layout": layout})),
        Some(Value::String(path)) => {
            let text = serde_json::to_string_pretty(&layout).map_err(|e| e.to_string())?;
            std::fs::write(path, text).map_err(|e| format!("{path}: {e}"))?;
            Ok(json!({"layout": layout, "path": path}))
        }
        Some(_) => Err("path is a file path".into()),
    }
}

/// `layout_get`'s tool definition.
pub fn definition() -> Value {
    json!({
        "name": "layout_get",
        "description": "The layout the session's blocking describes, as the JSON layout_check takes; with path, also written there for headless workers. Mesh items tagged layout.part (item.channel name:\"tag:layout.part\" value:<part>) are proxies of that part: their world bounds as a box, or with layout.shape \"cylinder\" an upright cylinder (radius from the wider of X and Z). layout.contacts gives the part's contacts, ';'-separated: \"floor\", \"floor y=0.1\", \"wall z=-1.35\", \"top y=0.55\", \"on y=0.55 x=0.85 z=0.12 r=0.03\". layout.allow names other parts it may reach into, comma-separated. Tags are saved with the scene. layout_check without layout or layout_file reads the same tags and leaves the proxy items out of the part.",
        "inputSchema": {"type": "object", "properties": {
            "path": {"type": "string", "description": "A JSON file to write the layout to."}
        }, "additionalProperties": false}
    })
}
