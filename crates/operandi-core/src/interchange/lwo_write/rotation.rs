//! Layout's UV projection ignores its spatial rotation controls. An affine
//! UV transform commutes with corner interpolation. Keep the original map,
//! bake the transformed coordinates to a second map and sample it directly.
use super::{BTreeMap, BTreeSet, DVec2, Input, Principled, Result, Scene, image, surface_name};
use crate::shader_eval::Expr;

type Rows = Vec<Vec<Option<DVec2>>>;

#[derive(Clone, PartialEq)]
struct Transform {
    source: String,
    repeat: [f64; 2],
    degrees: f64,
}

struct Derived {
    transform: Transform,
    layers: BTreeSet<u64>,
}

#[derive(Default)]
pub(super) struct Plan(BTreeMap<String, Derived>);

// Rewrite each occurrence (including alpha coverage and Reset masks) to
// the same map. A mixed lookup cannot use one derived map.
fn rewrite(expr: &mut Expr, source: &str, dest: &str, found: &mut Option<Transform>) -> Option<()> {
    match expr {
        Expr::MeshUv {
            map,
            repeat,
            rotation,
        } => {
            if *rotation == 0. || !rotation.is_finite() || !repeat.iter().all(|r| r.is_finite()) {
                return None;
            }
            let t = Transform {
                source: map.clone().unwrap_or_else(|| source.to_owned()),
                repeat: *repeat,
                degrees: *rotation,
            };
            if t.source.is_empty() || found.as_ref().is_some_and(|prev| prev != &t) {
                return None;
            }
            *found = Some(t);
            *rotation = 0.;
            *repeat = [1.; 2];
            *map = Some(dest.into());
        }
        Expr::ImageColor(l) | Expr::ImageAlpha(l) => rewrite(&mut l.vector, source, dest, found)?,
        Expr::Facing(e, _)
        | Expr::Tile(e, _)
        | Expr::Inside(e, _)
        | Expr::Luma(e)
        | Expr::Gamma(e, _)
        | Expr::Channel(e, _) => rewrite(e, source, dest, found)?,
        Expr::Mix { fac, a, b, .. } => {
            rewrite(fac, source, dest, found)?;
            rewrite(a, source, dest, found)?;
            rewrite(b, source, dest, found)?;
        }
        Expr::Const(_) => {}
        _ => return None,
    }
    Some(())
}

impl Plan {
    pub(super) fn prepare(
        &mut self,
        scene: &Scene,
        source: (&Scene, u64),
        name: &str,
        p: &mut Principled,
        notes: &mut BTreeSet<String>,
    ) {
        let (images, item) = source;
        let Some(mesh) = images.item(item).map(|i| &i.mesh) else {
            return;
        };
        let fallback = if mesh.uv_maps.len() == 1 {
            mesh.uv_maps.keys().next().map(String::as_str).unwrap_or("")
        } else {
            ""
        };
        let mut convert = |input: &'static str, expr: &mut Expr| {
            if expr.constant().is_some() {
                return;
            }
            let mut candidate = expr.clone();
            let mut found = None;
            if rewrite(&mut candidate, fallback, "UV", &mut found).is_none() {
                return;
            }
            let Some(t) = found else { return };
            if image::route(images, item, input, &candidate).is_none() {
                return;
            }
            let Some(dest) = self.assign(scene, name, t) else {
                return;
            };
            let mut candidate = expr.clone();
            if rewrite(&mut candidate, fallback, &dest, &mut None).is_some() {
                *expr = candidate;
                notes.insert(format!(
                    "{name}: baked {input} UV rotation and repeat into additional map '{dest}'"
                ));
            }
        };
        for (key, expr) in &mut p.inputs {
            match key {
                Input::BaseColor => convert("Color", expr),
                Input::Metallic => convert("Metallic", expr),
                Input::Roughness => convert("Roughness", expr),
                _ => {}
            }
        }
        if let Some(expr) = &mut p.bump {
            convert("Bump", expr);
        }
        if let Some(expr) = &mut p.normal_map {
            convert("Normal", expr);
        }
    }

    fn assign(&mut self, scene: &Scene, name: &str, transform: Transform) -> Option<String> {
        // Keep the result within Mesh::validate's UV set limit on reimport.
        const MAX_MAPS: usize = 64;
        let existing = self.0.iter().find(|(_, d)| d.transform == transform);
        let mut layers = BTreeSet::new();
        for item in scene.items.iter().filter(|i| i.is_mesh()) {
            if !item
                .mesh
                .faces
                .iter()
                .any(|f| surface_name(&f.material) == name)
            {
                continue;
            }
            let rows = item.mesh.uv_maps.get(&transform.source)?;
            if !rows.iter().flatten().any(Option::is_some) {
                return None;
            }
            if existing.is_some_and(|(_, d)| d.layers.contains(&item.id)) {
                continue;
            }
            let count = self
                .0
                .values()
                .filter(|d| d.layers.contains(&item.id))
                .count();
            if item.mesh.uv_maps.len() + count >= MAX_MAPS {
                return None;
            }
            layers.insert(item.id);
        }
        let dest = if let Some((n, _)) = existing {
            n.clone()
        } else {
            (1..).map(|n| format!("Operandi UV {n}")).find(|n| {
                !self.0.contains_key(n)
                    && !scene.items.iter().any(|i| i.mesh.uv_maps.contains_key(n))
            })?
        };
        self.0
            .entry(dest.clone())
            .or_insert_with(|| Derived {
                transform,
                layers: BTreeSet::new(),
            })
            .layers
            .extend(layers);
        Some(dest)
    }

    pub(super) fn maps(&self, item: &crate::Item) -> Result<BTreeMap<String, Rows>> {
        let mut out = BTreeMap::new();
        for (name, d) in &self.0 {
            if !d.layers.contains(&item.id) {
                continue;
            }
            let t = &d.transform;
            let mut rows = item.mesh.uv_maps[&t.source].clone();
            for value in rows.iter_mut().flatten().flatten() {
                let uv =
                    crate::texture_locator::uv_transform(value.to_array(), t.repeat, t.degrees);
                if !uv.iter().all(|v| (*v as f32).is_finite()) {
                    return Err("Rotated UV exceeds the LWO3 coordinate range".into());
                }
                *value = DVec2::from_array(uv);
            }
            out.insert(name.clone(), rows);
        }
        Ok(out)
    }
}
