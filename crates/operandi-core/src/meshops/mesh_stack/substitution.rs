//! The evaluated item list keeps its content stamp across orbit frames. Other
//! scene fields, including the active selection, always come from this call.
use super::*;
use crate::Scene;
use crate::scene_items::stamped_items::StampedItems;

pub(super) struct Substitution {
    pub(super) document: u64,
    base_edit: Option<u64>,
    items: Option<StampedItems>,
    rows: Vec<Row>,
}

struct Row {
    index: usize,
    mesh: Option<Shared<Mesh>>,
    skin: bool,
}

impl Substitution {
    pub fn build(runtime: &Runtime, scene: &Scene, base_edit: Option<u64>, want: Want) -> Self {
        runtime.retain(scene);
        let mut items = None;
        let mut rows = Vec::new();
        let mut request = Request::default();
        for (index, item) in scene.items.iter().enumerate() {
            let Some(stack) = &item.mesh_stack else {
                continue;
            };
            if Some(item.id) == base_edit {
                continue;
            }
            let mesh = runtime
                .request(scene, item, want, &mut request)
                .map(|e| e.mesh);
            let shown = items.get_or_insert_with(|| scene.items.clone());
            let changed = &mut shown[index];
            changed.mesh = mesh.clone().map(Into::into).unwrap_or_default();
            changed.elements = Default::default();
            rows.push(Row {
                index,
                mesh,
                skin: crate::skin::only_skin(stack),
            });
        }
        Self {
            document: scene.items.stamp(),
            base_edit,
            items,
            rows,
        }
    }

    pub fn matches(&self, scene: &Scene, base_edit: Option<u64>, state: &State) -> bool {
        self.document == scene.items.stamp()
            && self.base_edit == base_edit
            && self.rows.iter().all(|row| {
                let item = &scene.items[row.index];
                state.chains.get(&item.id).is_some_and(|chain| {
                    row.mesh
                        .as_ref()
                        .is_some_and(|mesh| Shared::same(mesh, &chain.shown))
                        && chain
                            .stamp
                            .as_ref()
                            .is_some_and(|stamp| stamp.matches(scene, item))
                })
            })
    }

    pub fn apply(&self, scene: &Scene) -> Option<Scene> {
        let items = self.items.as_ref()?;
        let mut out = scene.clone();
        out.items = items.clone();
        for row in &self.rows {
            let item = &scene.items[row.index];
            if row.skin {
                out.animation
                    .rig
                    .skin_bases
                    .insert(item.id, item.mesh.clone());
            }
            if out.selection.item == Some(item.id) {
                if !out.selection.vertices.is_empty() {
                    out.selection.vertices = Default::default();
                }
                if !out.selection.edges.is_empty() {
                    out.selection.edges = Default::default();
                }
                if !out.selection.faces.is_empty() {
                    out.selection.faces = Default::default();
                }
            }
            out.selection.others.remove(&item.id);
        }
        Some(out)
    }
}
