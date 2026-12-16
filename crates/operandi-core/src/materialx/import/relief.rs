//! A luminance height map optionally layered over a tangent normal.
//! Anything outside this exact shape stays in the graph renderer.
use super::{Document, Element, NodeKind, Param, Path, Scene, Scope, Surface, TextureEffect, luma};
use crate::texture_locator::Tiling;

pub(super) struct Height {
    scale: f64,
    pub tiling: [Tiling; 2],
}

impl Height {
    pub fn restore(self, scene: &mut Scene, name: &str) {
        let mut installed = false;
        for n in &mut scene.shader_tree.nodes {
            if let NodeKind::Texture(layer) = &mut n.kind
                && layer.effect == TextureEffect::Displacement
            {
                layer.effect = TextureEffect::Bump;
                n.name = format!("{name} Bump");
                installed = true;
            }
        }
        if installed {
            for n in &mut scene.shader_tree.nodes {
                if let NodeKind::Material(channels) = &mut n.kind {
                    channels.bump_amplitude = self.scale;
                    channels.displacement_distance = 0.;
                }
            }
        }
    }
}

fn driver<'a>(doc: &'a Document, node: &Element, socket: &str, kind: &str) -> Option<&'a Element> {
    luma::source(doc, node.input(socket)?).filter(|n| n.category == kind)
}

pub(super) fn split(
    doc: &Document,
    material: Option<&str>,
    folder: &Path,
) -> Option<(String, Surface, Height)> {
    let mat = doc
        .all("surfacematerial")
        .find(|m| material.is_none_or(|name| m.name == name))?;
    if mat.input("displacementshader").is_some() {
        return None;
    }
    let shader = driver(doc, mat, "surfaceshader", "open_pbr_surface")?;
    let socket = Param::GeometryNormal.name();
    let bump = driver(doc, shader, socket, "bump")?;
    if bump
        .inputs
        .iter()
        .any(|i| !matches!(i.name.as_str(), "height" | "scale" | "normal"))
    {
        return None;
    }
    let scale = luma::float(bump, "scale")?;
    if !(0. ..=1e6).contains(&scale) {
        return None;
    }
    let extract = driver(doc, bump, "height", "extract")?;
    let image = luma::image(doc, extract)?;
    let mut base = doc.clone();
    let target = base.elements.iter_mut().find(|n| n.name == shader.name)?;
    target.inputs.retain(|p| p.name != socket);
    if let Some(normal) = bump.input("normal") {
        driver(doc, bump, "normal", "normalmap")?;
        let mut port = normal.clone();
        port.name = socket.into();
        target.inputs.push(port);
    }
    let (name, mut surface) = super::surface(&base, material, folder).ok()?;
    let src = Scope {
        doc,
        graph: None,
        interface: None,
        folder,
        notes: &mut surface.notes,
        depth: 0,
        constants: Default::default(),
    }
    .image(image, None)
    .ok()?;
    src.single()?.uv_map.as_ref()?;
    // The common preset builder has a separate scalar height slot. It
    // becomes Bump immediately afterwards and never displaces geometry.
    surface.displacement = Some((src, 0.));
    surface.notes.push(format!(
        "{}: luminance height approximated as a Bump layer in metres",
        bump.name
    ));
    Some((
        name,
        surface,
        Height {
            scale,
            tiling: super::address_modes(image),
        },
    ))
}
