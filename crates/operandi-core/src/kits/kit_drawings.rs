//! What kit items draw in the 3D view besides their box: a surface the
//! kit describes as WGSL distance functions, ray marched per pixel by the
//! app (`graphics/kit_raymarch_gpu.rs`). Set from a kit's Python part
//! (`operandi.kit_draw`); see docs/guide/src/kits/drawing.md.
//!
//! Display state, like `Scene::smoke_files`: never saved, never compared
//! and never undone. Setting it is no undo step and doesn't change the
//! document; after an undo the kit sees its items change and sends new
//! drawings.
use crate::Result;
use std::collections::BTreeMap;

pub use crate::scene_items::kit_drawing::{KitDrawing, KitDrawings, PARAMS_MOST, SHADER_MOST};

/// One `operandi.kit_draw` call (operandi-python).
#[derive(Clone, Debug)]
pub enum DrawUpdate {
    /// A whole drawing.
    Set(KitDrawing),
    /// New params, keeping the shader and bounds.
    Params(Vec<f32>),
    /// Stop drawing.
    Clear,
    /// Only read its shader's compile problem.
    Status,
}

/// Applies `update` to kit item `item`, which must be an item of kit
/// `kit` (a kit draws only its own items). Answers the drawing's shader
/// problem, if the app found one.
pub fn apply(
    scene: &mut crate::Scene,
    kit: &str,
    item: u64,
    update: DrawUpdate,
) -> Result<Option<String>> {
    let data = scene
        .item(item)
        .ok_or_else(|| format!("No item {item}"))?
        .kit
        .as_deref()
        .ok_or_else(|| format!("Item {item} is not a kit item"))?;
    if data.kit != kit {
        return Err(format!(
            "Item {item} belongs to kit {}, not {kit}",
            data.kit
        ));
    }
    match update {
        DrawUpdate::Set(d) => scene.kit_drawings.set(item, Some(d)),
        DrawUpdate::Params(p) => scene.kit_drawings.set_params(item, p)?,
        DrawUpdate::Clear => scene.kit_drawings.set(item, None),
        DrawUpdate::Status => {}
    }
    Ok(scene
        .kit_drawings
        .get(item)
        .and_then(|d| problem(&d.shader)))
}

/// Shader compile problems the app found, by shader text, for
/// `operandi.kit_draw_status`. Process-wide: the app writes, scripts read.
static PROBLEMS: std::sync::Mutex<BTreeMap<u64, String>> = std::sync::Mutex::new(BTreeMap::new());

/// A key for a shader text (the app's pipeline cache uses the same).
pub fn shader_key(shader: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    shader.hash(&mut h);
    h.finish()
}

/// Records (Some) or clears (None) the compile problem of a shader text.
pub fn set_problem(shader: &str, problem: Option<String>) {
    let mut p = PROBLEMS.lock().unwrap_or_else(|e| e.into_inner());
    match problem {
        Some(text) => {
            p.insert(shader_key(shader), text);
        }
        None => {
            p.remove(&shader_key(shader));
        }
    }
}

/// The compile problem of a shader text, if the app found one.
pub fn problem(shader: &str) -> Option<String> {
    PROBLEMS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&shader_key(shader))
        .cloned()
}
