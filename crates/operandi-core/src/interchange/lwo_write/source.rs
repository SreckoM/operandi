//! UIC-244. An active Node Material replaces the lower shader at full
//! coverage. Never replay an unrelated archive attached to a lower layer.
use super::{BTreeSet, Context, Principled, Result, Scene, image, rotation};
use crate::materialx::doc::Document;
use crate::shader_eval::NodeUse;
use crate::shader_tree::ShaderTree;
use std::path::Path;

pub(super) enum Origin {
    Layers,
    MaterialX(Document, String),
    Fallback,
}

pub(super) struct Inputs {
    pub p: Principled,
    pub maps: Vec<image::Route>,
    pub origin: Origin,
}

pub(super) fn evaluate(
    scene: &Scene,
    tree: &ShaderTree,
    ctx: &Context<'_>,
    name: &str,
    rotations: &mut rotation::Plan,
    notes: &mut BTreeSet<String>,
) -> Inputs {
    let surface = tree.evaluate(ctx);
    let origin = if let Err(reason) = super::super::lw_material::check_inputs(tree, ctx) {
        notes.insert(format!(
            "{name}: {reason}. Omitted the unsupported graph and used underlying layers"
        ));
        Origin::Fallback
    } else if let Some(node) = &surface.node {
        match convert(scene, tree, ctx, node, name, rotations, notes) {
            Ok(converted) => return converted,
            Err(reason) => {
                notes.insert(format!("{name}: Node Material omitted ({reason}). Using underlying layers. Bake supported channels first"));
                Origin::Fallback
            }
        }
    } else {
        Origin::Layers
    };
    let mut p = surface.principled();
    rotations.prepare(scene, (scene, ctx.item), name, &mut p, notes);
    let maps = image::routes(scene, ctx.item, &p, notes, name);
    Inputs { p, maps, origin }
}

fn convert(
    scene: &Scene,
    tree: &ShaderTree,
    ctx: &Context<'_>,
    node: &NodeUse,
    name: &str,
    rotations: &mut rotation::Plan,
    notes: &mut BTreeSet<String>,
) -> Result<Inputs> {
    if node.coverage.constant() != Some([1.; 3])
        || !node.drivers.is_empty()
        || !node.values.is_empty()
    {
        return Err("masked, mixed or externally driven graph".into());
    }
    let source = tree
        .node_graphs
        .get(node.graph)
        .and_then(|graph| graph.materialx.as_ref())
        .ok_or("no stored MaterialX document")?;
    let doc = source.document()?;
    let folder = Path::new(&source.folder);
    // The layer importer only needs dimensions to allocate a picture
    // record. A UV lookup is independent of aspect ratio. Use unit
    // dimensions in this transient scene to avoid opening remote files.
    let (preset, report) =
        crate::materialx::import::layers_preset(&doc, Some(&source.material), folder, &|_| {
            Some((1, 1))
        })?;
    let mut temporary = preset.scene;
    let mesh = &scene.item(ctx.item).ok_or("missing surface item")?.mesh;
    temporary.new_mesh_named(None)?;
    let item = temporary.selected_items()[0];
    temporary.item_mut(item).ok_or("no material host")?.mesh = mesh.clone();
    let mut p = temporary
        .shading_tree()
        .evaluate(&Context {
            item,
            ancestors: &temporary.item_ancestors(item),
            material: ctx.material,
            part: ctx.part,
            sets: ctx.sets,
            locators: &temporary.locator_frames(item),
        })
        .principled();
    notes.extend(report.iter().map(|note| format!("{name}: {note}")));
    rotations.prepare(scene, (&temporary, item), name, &mut p, notes);
    let maps = image::routes(&temporary, item, &p, notes, name);
    Ok(Inputs {
        p,
        maps,
        origin: Origin::MaterialX(doc, source.material.clone()),
    })
}
