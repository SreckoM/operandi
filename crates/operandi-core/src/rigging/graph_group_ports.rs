//! A group's kept ports (node graph plan 1.3, #1385; NG-54, NG-56,
//! NG-128a, NG-217): ports the user made, named, reordered or gave an own
//! value. They are graph data on the group (NG-58); the rig's wires stay
//! as they are, and the Schematic adds or removes the rig wires a gesture
//! needs in the same undo step.
//!
//! `operandi.graph.groupPortAdd` makes one, `groupPortSet` renames,
//! reorders or rewires it (a worked-out port becomes kept the first time),
//! `groupPortRemove` removes it.

use super::graph_groups::{
    GroupPort, end_node, group, group_arg, group_mut, inside, name_ok, ports, text,
};
use crate::Editor;
use crate::rig_schematic;
use serde_json::{Map, Value};

type Args = Map<String, Value>;

/// `side:input|output` (input by default).
fn side_arg(a: &Args) -> Result<bool, String> {
    match text(a, "side")?.unwrap_or("input") {
        "input" | "in" => Ok(true),
        "output" | "out" => Ok(false),
        s => Err(format!("side is input or output, not {s}")),
    }
}

/// A `node|channel` end of a rig node, checked against the level.
fn end_arg(model: &rig_schematic::Schematic, end: &str) -> Result<String, String> {
    let (node, channel) = end
        .split_once('|')
        .ok_or(format!("{end} is not node|channel"))?;
    if !model.nodes.iter().any(|n| n.key == node) || channel.is_empty() {
        return Err(format!("No {end} on the rig level"));
    }
    Ok(end.to_owned())
}

/// `feeds:{a|x,b|y}`: member inputs of group `id`; `targets:{…}`:
/// inputs outside it (`within` false).
fn ends_arg(
    e: &Editor,
    model: &rig_schematic::Schematic,
    a: &Args,
    (id, name, within): (u64, &str, bool),
) -> Result<Option<Vec<String>>, String> {
    let Some(list) = text(a, name)? else {
        return Ok(None);
    };
    let mut out = vec![];
    for f in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let f = end_arg(model, f)?;
        if inside(&e.scene, end_node(&f), id) != within {
            let place = if within { "not inside" } else { "inside" };
            return Err(format!("{f} is {place} the group"));
        }
        if !out.contains(&f) {
            out.push(f);
        }
    }
    Ok(Some(out))
}

/// `source:`: for an input, an output outside the group; for an output,
/// a member's output. Empty clears it.
fn source_arg(
    e: &Editor,
    model: &rig_schematic::Schematic,
    a: &Args,
    (id, input): (u64, bool),
) -> Result<Option<Option<String>>, String> {
    match text(a, "source")? {
        None => Ok(None),
        Some("") => Ok(Some(None)),
        Some(s) => {
            let s = end_arg(model, s)?;
            let within = inside(&e.scene, end_node(&s), id);
            if input && within {
                return Err(format!("{s} is inside the group: wire it to a member"));
            }
            if !input && !within {
                return Err(format!("{s} is not inside the group"));
            }
            Ok(Some(Some(s)))
        }
    }
}

/// A port's name: empty (named after what it's wired to, NG-127e) or a
/// valid name.
fn port_name_ok(name: &str) -> Result<(), String> {
    if name.is_empty() {
        Ok(())
    } else {
        name_ok(name)
    }
}

/// `operandi.graph.groupPortAdd`, `groupPortSet`, `groupPortRemove`.
pub fn run(e: &mut Editor, name: &str, a: &Args) -> Result<Option<crate::Command>, String> {
    match name {
        "operandi.graph.groupPortAdd" => add(e, a)?,
        "operandi.graph.groupPortSet" => set(e, a)?,
        "operandi.graph.groupPortRemove" => {
            let id = group_arg(e, a)?;
            let key = text(a, "port")?.ok_or("Give port (#<id>)")?;
            let pid = kept_id(e, id, key)?;
            e.anim_step("Remove Group Port", |e| {
                group_mut(&mut e.scene, id).ports.retain(|p| p.id != pid);
                Ok(true)
            })?;
        }
        _ => return Err(format!("Unknown command {name}")),
    }
    Ok(None)
}

/// A kept port's id from `#<id>`.
fn kept_id(e: &Editor, id: u64, key: &str) -> Result<u64, String> {
    let pid = key
        .trim_start_matches('#')
        .parse::<u64>()
        .map_err(|_| format!("No kept port {key}"))?;
    let g = group(&e.scene, id).expect("checked");
    if g.ports.iter().any(|p| p.id == pid) {
        Ok(pid)
    } else {
        Err(format!("No port {key} on {}", g.name))
    }
}

fn add(e: &mut Editor, a: &Args) -> Result<(), String> {
    let id = group_arg(e, a)?;
    let input = side_arg(a)?;
    let model = rig_schematic::build_with_drivers(&e.scene, &e.eval.driver_catalog());
    let source = source_arg(e, &model, a, (id, input))?.flatten();
    let feeds = if input {
        ends_arg(e, &model, a, (id, "feeds", true))?.unwrap_or_default()
    } else {
        vec![]
    };
    let targets = if input {
        vec![]
    } else {
        ends_arg(e, &model, a, (id, "targets", false))?.unwrap_or_default()
    };
    // No name: it shows the name of what it's wired to, `none` until then.
    let label = text(a, "name")?.unwrap_or_default().trim().to_owned();
    port_name_ok(&label)?;
    e.anim_step("Add Group Port", |e| {
        let g = group_mut(&mut e.scene, id);
        let pid = g.ports.iter().map(|p| p.id).max().map_or(1, |m| m + 1);
        g.ports.push(GroupPort {
            id: pid,
            name: label,
            input,
            source,
            feeds,
            targets,
        });
        Ok(true)
    })
    .map(|_| ())
}

/// `groupPortSet group: port:#<id>|<source> [name:] [source:] [feeds:] [targets:]
/// [index:]`: a worked-out port (named by its source) becomes kept.
fn set(e: &mut Editor, a: &Args) -> Result<(), String> {
    let id = group_arg(e, a)?;
    let key = text(a, "port")?.ok_or("Give port (#<id> or its source)")?;
    let model = rig_schematic::build_with_drivers(&e.scene, &e.eval.driver_catalog());
    let view = ports(&e.scene, &model, id)
        .by_key(key)
        .cloned()
        .ok_or(format!("No port {key}"))?;
    let source = source_arg(e, &model, a, (id, view.input))?;
    let feeds = ends_arg(e, &model, a, (id, "feeds", true))?;
    let targets = ends_arg(e, &model, a, (id, "targets", false))?;
    // An empty name goes back to the name of what it's wired to.
    let label = text(a, "name")?.map(|n| n.trim().to_owned());
    if let Some(n) = &label {
        port_name_ok(n)?;
    }
    let index = match a.get("index") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_u64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
                .ok_or("index is a number")? as usize,
        ),
    };
    e.anim_step("Set Group Port", |e| {
        let g = group_mut(&mut e.scene, id);
        let before = g.ports.clone();
        let i = match view.kept {
            Some(pid) => g.ports.iter().position(|p| p.id == pid).expect("checked"),
            None => {
                let pid = g.ports.iter().map(|p| p.id).max().map_or(1, |m| m + 1);
                g.ports.push(GroupPort {
                    id: pid,
                    name: String::new(),
                    input: view.input,
                    source: view.source.clone(),
                    feeds: vec![],
                    targets: vec![],
                });
                g.ports.len() - 1
            }
        };
        let p = &mut g.ports[i];
        if let Some(n) = label {
            p.name = n;
        }
        if let Some(s) = source {
            p.source = s;
        }
        if let Some(f) = feeds {
            p.feeds = f;
        }
        if let Some(t) = targets {
            p.targets = t;
        }
        if let Some(to) = index {
            // Among the ports on the same side.
            let side: Vec<usize> = (0..g.ports.len())
                .filter(|&j| g.ports[j].input == view.input)
                .collect();
            let to = side[to.min(side.len() - 1)];
            let moved = g.ports.remove(i);
            g.ports.insert(to, moved);
        }
        Ok(g.ports != before)
    })
    .map(|_| ())
}
