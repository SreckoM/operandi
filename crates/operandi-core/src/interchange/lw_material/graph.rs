//! UIC-244. Lower a stored node material through the same graph as the
//! viewport. A viewport placeholder is never a successful file bake.
use super::{Canvas, Mesh, Report, Result};
use crate::graph_view::{self, GraphSpace};
use crate::materialx::{cycles, import};
use crate::node_graph::{FlatGraph, FlatValue};
use crate::shader_eval::{Context, Surface};
use crate::shader_tree::{NodeKind, ShaderTree};
use glam::{DMat4, DVec3};
use std::collections::BTreeMap;
use std::path::Path;

type Samples = BTreeMap<usize, import::NamedSample>;

pub(in crate::interchange) fn check_inputs(tree: &ShaderTree, context: &Context<'_>) -> Result<()> {
    for node in &tree.nodes {
        let NodeKind::NodeMaterial(material) = &node.kind else {
            continue;
        };
        let Some(id) = material.graph else {
            continue;
        };
        if !tree.layer_applies(node.id, context) {
            continue;
        }
        let active = std::iter::successors(Some(node), |n| n.parent.and_then(|id| tree.get(id)))
            .take(tree.nodes.len())
            .all(|n| n.layer.enable && n.layer.opacity > 0.);
        if !active {
            continue;
        }
        let graph = tree
            .node_graphs
            .get(id)
            .ok_or("Missing Node Material graph")?;
        if let Some((name, kind)) = graph.unsupported().first() {
            return Err(format!("Unsupported node {name} ({kind})"));
        }
    }
    Ok(())
}

impl Report {
    pub(super) fn note(&mut self, note: &str) {
        if !self.notes.iter().any(|s| s == note) {
            self.notes.push(note.to_owned());
        }
    }
}

impl Canvas {
    pub(super) fn graph_surface(
        &mut self,
        mut surface: Surface,
        tree: &ShaderTree,
        mesh: &Mesh,
        world: DMat4,
    ) -> Result<Surface> {
        let Some(node) = surface.node.take() else {
            return Ok(surface);
        };
        let graph = tree
            .node_graphs
            .get(node.graph)
            .ok_or("Missing Node Material")?;
        let (values, drivers) = graph_view::exposed(&node);
        let mut samples = Samples::new();
        let mut flat = if let Some(mx) = &graph.materialx {
            let doc = mx.document()?;
            let (tx, sources) =
                cycles::translate_with_images(&doc, Some(&mx.material), Path::new(&mx.folder))
                    .map_err(|error| format!("{}: {error}", mx.material))?;
            for (id, image) in sources {
                if let Some(sample) = import::named_uv_sample(&doc, image)? {
                    samples.insert(id, sample);
                }
            }
            for note in &tx.notes {
                self.report.note(&format!("Graph renderer: {note}"));
            }
            tx.graph
        } else {
            graph.flatten(&values)?
        };
        if world != DMat4::IDENTITY
            && flat.links.iter().any(|l| {
                flat.nodes[l.from].cycles == "texture_coordinate"
                    && matches!(l.from_socket.as_str(), "Object" | "Normal")
            })
        {
            return Err("A transformed object-space Node Material needs a renderer bake".into());
        }
        self.graph_pictures(&mut flat, samples)?;
        let space = coordinates(mesh, world);
        let view = graph_view::surface(&flat, &drivers, &space, &mut |name| {
            name.parse::<u64>()
                .ok()
                .filter(|id| self.pictures.graph.contains_key(id))
        })
        .ok_or("Cannot evaluate this Node Material surface for a bake")?;
        if !view.missing.is_empty() {
            return Err(format!(
                "Incomplete graph evaluation: {}",
                view.missing.join(", ")
            ));
        }
        Ok(graph_view::apply(surface, &node.coverage, &view))
    }

    // The viewport assumes every picture was decoded as sRGB and uses
    // an extra transfer function to recover data. Decode by input instead,
    // including when one file supplies both colour and raw channels.
    fn graph_pictures(&mut self, flat: &mut FlatGraph, mut samples: Samples) -> Result<()> {
        for (index, node) in flat
            .nodes
            .iter_mut()
            .enumerate()
            .filter(|(_, n)| n.cycles == "image_texture")
        {
            let mut srgb = true;
            for (name, value) in &mut node.values {
                let FlatValue::Text(text) = value else {
                    continue;
                };
                match name.as_str() {
                    "Colorspace" => {
                        srgb = match text.as_str() {
                            "data" | "scene_linear" => false,
                            "__builtin_srgb" => true,
                            _ => {
                                return Err(format!("Unsupported graph image colour space {text}"));
                            }
                        };
                        *text = "__builtin_srgb".into();
                    }
                    "Interpolation" if text == "cubic" => {
                        self.report
                            .note("Bicubic images approximated with bilinear filtering");
                    }
                    _ => {}
                }
            }
            let Some((_, FlatValue::Text(path))) =
                node.values.iter_mut().find(|(k, _)| k == "Filename")
            else {
                return Err("Node Material picture has no file".into());
            };
            let named = samples.remove(&index);
            let id = graph_view::image_id(&format!("{srgb}/{named:?}/{path}"));
            let key = super::images::GraphImage {
                path: path.clone(),
                srgb,
                named,
            };
            if self.pictures.graph.get(&id).is_some_and(|old| *old != key) {
                return Err("Two graph pictures have the same lookup ID".into());
            }
            self.pictures.graph.insert(id, key);
            *path = id.to_string();
        }
        Ok(())
    }
}

// A bake samples world-space points. Geometry Position and Normal already
// have the correct space. Generated coordinates need the inverse item
// transform followed by the local bounding-box fit.
fn coordinates(mesh: &Mesh, world: DMat4) -> GraphSpace {
    let (mut lo, mut hi) = (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN));
    for p in &mesh.vertices {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    let fit = GraphSpace::generated_for(lo.to_array(), hi.to_array());
    let mut space = GraphSpace::default();
    let inverse = world.inverse();
    for i in 0..3 {
        let mut row = inverse.row(i) * fit[i * 4 + i];
        row.w += fit[i * 4 + 3];
        space.generated[4 * i..4 * i + 4].copy_from_slice(&row.to_array());
    }
    space
}
