//! One item's render meshes: its polygons grouped by shader tree surface
//! (split out of `scene_meshes_of`, 2026-12-03, no behaviour change).
use super::*;
use operandi_core::shader_tree::ShaderTree;
use std::collections::HashMap;

/// A surface (`None`: the studio clay) and the mesh of its polygons.
pub(crate) type SurfaceGroup = (Option<Principled>, RenderMesh);

/// Per surface polygon, per corner: an attribute's RGBA.
type CornerValues = Vec<Vec<[f32; 4]>>;

/// What every item's surfaces share in one export.
pub(crate) struct SurfaceExport<'a> {
    pub scene: &'a Scene,
    pub tree: std::borrow::Cow<'a, ShaderTree>,
    /// Surfaces that render as the studio clay (ST-Q11).
    pub clay: Vec<Principled>,
    /// Material-value outputs (material_values.rs), read once.
    pub wanted_values: Vec<MaterialValue>,
    /// The material values go into every surface.
    pub material_values: Vec<MaterialValue>,
    /// dPdu/dPdv outputs need the mesh's UVs.
    pub uv_tangents: bool,
    /// A UV Coordinates output needs every mesh's UVs, not only those of
    /// surfaces that read images.
    pub uv_output: bool,
    pub render_level: bool,
}

/// One item's polygons as the export reads them.
struct ItemCage<'a> {
    item: &'a operandi_core::Item,
    /// The item's own world matrix.
    world: DMat4,
    surface: RenderSurface<'a>,
    has_uvs: bool,
    /// Per cage polygon: its connected island (variation by part).
    islands: Vec<u32>,
    /// Cryptomatte Asset: the top-level ancestor (RO-Q16).
    asset_name: String,
    /// Per vertex map attribute, made on first use: its values on every
    /// surface polygon's corners, carried through subdivision (#446).
    carried: std::cell::RefCell<HashMap<String, Option<CornerValues>>>,
}

impl ItemCage<'_> {
    /// Attribute `name` at `corner` of surface polygon `index`. A cage
    /// polygon reads the map directly; a subdivided piece reads the cage
    /// polygon's corner values, linearly subdivided as UVs are (#446,
    /// VM-Q02 v2). Variation numbers come from the cage polygon.
    fn attribute(&self, name: &str, index: usize, corner: usize) -> [f32; 4] {
        let surface = &self.surface;
        let cage_face = surface.source(index).unwrap_or(index);
        if !surface.subdivided[index] || name.starts_with("operandi:") {
            return self.cage_value(name, cage_face, corner).map(|c| c as f32);
        }
        let mut carried = self.carried.borrow_mut();
        let values = carried
            .entry(name.to_owned())
            .or_insert_with(|| self.carry(name));
        values
            .as_ref()
            .and_then(|v| v.get(index))
            .and_then(|c| c.get(corner))
            .copied()
            .unwrap_or([0.0; 4])
    }

    /// The renderer's value of attribute `name` at a cage corner.
    fn cage_value(&self, name: &str, face: usize, corner: usize) -> [f64; 4] {
        operandi_core::vertex_map_texture::corner_value(
            name,
            self.item.id,
            &self.item.mesh,
            face,
            corner,
            Some(&self.islands),
        )
    }

    /// Attribute `name` on every surface polygon's corners.
    fn carry(&self, name: &str) -> Option<CornerValues> {
        let surface = &self.surface;
        let (settings, sources) = (surface.settings.as_ref()?, surface.sources.as_ref()?);
        let cage = &self.item.mesh;
        let values =
            operandi_core::subdivision::carry_corner_values(cage, settings, sources, |f| {
                (0..cage.faces[f].vertices.len())
                    .map(|c| glam::DVec4::from_array(self.cage_value(name, f, c)))
                    .collect()
            })?;
        Some(
            values
                .into_iter()
                .map(|p| p.into_iter().map(|v| v.as_vec4().to_array()).collect())
                .collect(),
        )
    }
}

impl SurfaceExport<'_> {
    /// `item`'s polygons, one mesh per shader tree surface, shaded as
    /// `shade_id` (a replica shades as its prototype) and placed by `world`.
    pub(crate) fn item_surfaces(
        &self,
        item: &operandi_core::Item,
        world: DMat4,
        shade_id: u64,
    ) -> Vec<SurfaceGroup> {
        let scene = self.scene;
        let surface = render_surface(item, &scene.smoothing, self.render_level);
        // Faces grouped by surface, in first-use order: each polygon context
        // (material and part tag) is evaluated through the shader tree, and
        // contexts that come out the same share one mesh. Polygons the tree
        // leaves at its defaults keep the studio clay.
        let ancestors = scene.item_ancestors(shade_id);
        let asset_name = ancestors
            .last()
            .and_then(|&a| scene.item(a))
            .map_or_else(|| item.name.clone(), |a| a.name.clone());
        // Texture Locators as this item sees them.
        let locators = scene.locator_frames(item.id);
        // A normal map needs UVs; on a mesh without any it does nothing
        // (G-07). UVs are the polygons' own (legacy) or a named map's:
        // imported USD meshes keep theirs in maps, and looking only at the
        // polygons' own dropped every imported normal map.
        let mesh = &surface.mesh;
        let has_uvs = mesh.faces.iter().any(|f| f.uv.is_some())
            || mesh
                .uv_maps
                .values()
                .flatten()
                .flatten()
                .any(Option::is_some);
        let cage = ItemCage {
            item,
            world,
            has_uvs,
            islands: operandi_core::vertex_map_texture::islands(&item.mesh),
            asset_name,
            surface,
            carried: Default::default(),
        };
        // Selection sets per cage polygon (G-01); a subdivided piece takes
        // its cage polygon's sets.
        let mut cage_sets: Vec<Vec<&str>> = vec![Vec::new(); item.mesh.faces.len()];
        for (name, faces) in &item.mesh.attributes.polygon_sets {
            for &f in faces {
                if let Some(list) = cage_sets.get_mut(f as usize) {
                    list.push(name.as_str());
                }
            }
        }
        let mut groups: Vec<SurfaceGroup> = Vec::new();
        type Key<'k> = (&'k str, Option<&'k str>, &'k [&'k str]);
        let mut contexts: HashMap<Key, usize> = HashMap::new();
        // Per group: render point of each item point it uses.
        let mut splits: Vec<HashMap<u32, u32>> = Vec::new();
        let mesh = &cage.surface.mesh;
        for (index, face) in mesh.faces.iter().enumerate() {
            let Ok(tris) = mesh.surface_triangles(index) else {
                continue;
            };
            let sets: &[&str] = cage
                .surface
                .source(index)
                .and_then(|f| cage_sets.get(f))
                .map_or(&[], Vec::as_slice);
            let key = (face.material.as_str(), face.part.as_deref(), sets);
            let g = match contexts.get(&key) {
                Some(&g) => g,
                None => {
                    let ctx = Context {
                        item: shade_id,
                        ancestors: &ancestors,
                        material: key.0,
                        part: key.1,
                        sets: key.2,
                        locators: &locators,
                    };
                    let g = self.group_for(&ctx, &cage, &mut groups);
                    if g == splits.len() {
                        splits.push(Default::default());
                    }
                    contexts.insert(key, g);
                    g
                }
            };
            let (_, r) = &mut groups[g];
            self.push_face(&cage, index, &tris, r, &mut splits[g]);
        }
        groups
    }

    /// The group polygons of `ctx` go into: an existing one with the same
    /// surface and grouped outputs, or a new one at the end of `groups`.
    fn group_for(&self, ctx: &Context, cage: &ItemCage, groups: &mut Vec<SurfaceGroup>) -> usize {
        let scene = self.scene;
        let item = cage.item;
        // The saved graph where one is pinned (materials stage 4).
        let mut surface = operandi_core::materialx::saved::surface(
            scene,
            ctx,
            self.tree
                .evaluate(ctx)
                .principled_with_values(&self.material_values),
        );
        if !cage.has_uvs {
            surface = surface.without_uvs();
        }
        // RO-Q03 v2: which grouped outputs this context fills.
        let bits = self.tree.output_group_bits(ctx);
        // MV-Q07: with material-value outputs no surface is
        // swapped for the clay, whose shader writes no values.
        let principled = (!self.clay.contains(&surface.normalized())
            || bits != 0
            || !self.wanted_values.is_empty())
        .then_some(surface);
        if let Some(g) = groups.iter().position(|(p, r)| {
            *p == principled && r.shader.as_ref().map_or(0, |s| s.output_groups) == bits
        }) {
            return g;
        }
        let shader = principled.as_ref().map(|p| {
            let mut shader = RenderShader::compile_through_graph(p, scene);
            shader.output_groups = bits;
            shader
        });
        let kept = principled.clone().map(std::sync::Arc::new);
        groups.push((
            principled,
            RenderMesh {
                shader,
                item_id: item.id,
                principled: kept,
                transform: Some(transform_rows(cage.world)),
                name: item.name.clone(),
                asset_name: cage.asset_name.clone(),
                material_name: ctx.material.to_owned(),
                segment_color: operandi_core::render_outputs::segment_color(item.id, ctx.material),
                ..Default::default()
            },
        ));
        groups.len() - 1
    }

    /// Appends the triangles `tris` of surface polygon `index` to `r`, with
    /// their normals, UVs and the attributes the shader reads; `split` maps
    /// the item's points to `r`'s.
    fn push_face(
        &self,
        cage: &ItemCage,
        index: usize,
        tris: &[[usize; 3]],
        r: &mut RenderMesh,
        split: &mut HashMap<u32, u32>,
    ) {
        let surface = &cage.surface;
        let mesh = &surface.mesh;
        let face = &mesh.faces[index];
        // Each triangle corner carries the viewport's shading normal (the
        // angle rule SS-02 and the Smoothing amount), as Blender's sync
        // hands Cycles its corner normals; points stay shared. Points are
        // in the item's own space and the item's world matrix places them,
        // so moving an item leaves its points as they were.
        let normals = &surface.normals;
        let smooth = !self.scene.smoothing.is_flat();
        let stored = self.scene.material(&face.material);
        let wants_uvs = self.uv_output
            || r.shader.as_ref().is_some_and(RenderShader::needs_uvs)
            || (self.uv_tangents && cage.has_uvs);
        // The UV map the surface reads: a named one, else the polygon's
        // own (legacy, imported) UVs, else the first map. Primitives
        // keep theirs in a map ("Texture"), so without this fallback
        // they rendered with every UV at 0.
        let legacy = face.uv.is_some();
        let wanted = r.shader.as_ref().and_then(|s| s.uv_map.as_deref());
        let implicit = wanted == Some(operandi_core::texture_locator::IMPLICIT_UV_MAP);
        let named = match wanted {
            // Implicit UV is filled from the polygon itself (TL-Q32).
            Some(_) if implicit => None,
            Some(name) => mesh.uv_maps.get(name),
            None if legacy => None,
            None => operandi_core::vertex_map_order::first_uv_map_name(mesh)
                .and_then(|n| mesh.uv_maps.get(n)),
        }
        .and_then(|faces| faces.get(index));
        let face_smooth = smooth && stored.is_none_or(|m| m.smoothing);
        for &t in tris {
            let corners = t.map(|corner| {
                let point = face.vertices[corner];
                let uv = match named {
                    _ if implicit => Some(operandi_core::texture_locator::implicit_uv(
                        face.vertices.len(),
                        corner,
                    )),
                    Some(corners) => corners.get(corner).copied().flatten(),
                    None => face.uv.as_ref().and_then(|uv| uv.get(corner)).copied(),
                }
                .unwrap_or_default();
                let at = *split.entry(point).or_insert_with(|| {
                    r.positions
                        .push(mesh.vertices[point as usize].as_vec3().to_array());
                    (r.positions.len() - 1) as u32
                });
                (at, uv.as_vec2().to_array())
            });
            r.triangles.push(corners.map(|(at, _)| at));
            r.normals
                .extend(t.map(|corner| normals[index][corner].as_vec3().to_array()));
            if wants_uvs {
                r.uvs.extend(corners.map(|(_, uv)| uv));
            }
            // Vertex maps and variation numbers (gradient family §3-4).
            if let Some(names) = r.shader.as_ref().map(|s| &s.attributes)
                && !names.is_empty()
            {
                for corner in t {
                    for name in names {
                        r.attributes.push(cage.attribute(name, index, corner));
                    }
                }
            }
            r.smooth
                .push((face_smooth || surface.subdivided[index]) as u8);
        }
    }
}
