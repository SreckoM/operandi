//! A layer belongs to the original item ID, never to its editable name.
//! Duplicating a tagged item does not transfer ownership of the link.
use super::*;
use crate::item_extras::{remove_tag, set_tag};
use std::hash::{BuildHasher, RandomState};

const TAG: &str = "LWO.LINK.v1";
const MISSING: &str = "Select an original linked mesh";
const INVALID: &str = "Incomplete or mismatched LWO link. Restore the original items or detach";

pub(super) fn unique() -> String {
    let random = RandomState::new();
    format!(
        "{:016x}{:016x}",
        random.hash_one(0_u8),
        random.hash_one(1_u8)
    )
}

fn tag(i: &crate::Item) -> Option<&str> {
    i.common
        .extras
        .tags
        .iter()
        .find(|t| t.kind == TAG)
        .map(|t| t.value.as_str())
}

impl Link {
    pub(super) fn new(scene: &Scene, ids: Vec<u64>, object: PathBuf, create: bool) -> Result<Self> {
        if ids.is_empty() {
            return Err("Select the meshes to link".into());
        }
        let mut pivots = Vec::new();
        for &id in &ids {
            let i = scene.item(id).ok_or(MISSING)?;
            if tag(i).is_some() {
                return Err("Already linked. Detach first".into());
            }
            pivots.push(if create {
                glam::DVec3::ZERO
            } else {
                scene.world_matrix(id)?.w_axis.truncate()
            });
        }
        Ok(Self {
            token: unique(),
            native_materials: String::new(),
            ids,
            pivots,
            object,
            shot: None,
            targets: Vec::new(),
            local: Hashes::new(),
            remote: Hashes::new(),
            revision: 1,
            channel_state: BTreeMap::new(),
            axis: super::super::io_options().up_axis,
        })
    }

    pub(super) fn selected(scene: &Scene) -> Result<Self> {
        let selected = scene.selected_items();
        let value = selected
            .first()
            .and_then(|&i| scene.item(i))
            .and_then(tag)
            .ok_or(MISSING)?;
        let link: Self = serde_json::from_str(value).map_err(|_| INVALID)?;
        let members: BTreeSet<_> = link.ids.iter().copied().collect();
        if !link.valid_revisions()
            || members.len() != link.ids.len()
            || link.pivots.len() != members.len()
            || !selected.iter().all(|id| members.contains(id))
            || link
                .ids
                .iter()
                .any(|&id| scene.item(id).and_then(tag) != Some(value))
            || link.token.len() != 32
            || !link.token.bytes().all(|c| c.is_ascii_hexdigit())
            || link.axis != super::super::io_options().up_axis
        {
            return Err(INVALID.into());
        }
        Ok(link)
    }

    pub(super) fn save(&self, scene: &mut Scene) -> Result<()> {
        let value = serde_json::to_string(self).map_err(|e| e.to_string())?;
        for &id in &self.ids {
            set_tag(
                &mut scene.item_mut(id).ok_or(MISSING)?.common.extras.tags,
                TAG,
                &value,
            )?;
        }
        Ok(())
    }
}

// A duplicate inherits the tag but not the ID. Detach it alone. If one
// layer was deleted, allow the surviving originals to unlink together.
pub(super) fn detach(scene: &mut Scene) -> Result<String> {
    let selected = scene.selected_items();
    let value = selected
        .first()
        .and_then(|&i| scene.item(i))
        .and_then(tag)
        .ok_or(MISSING)?
        .to_owned();
    let link: Link = serde_json::from_str(&value).map_err(|_| INVALID)?;
    let owner = link.ids.contains(&selected[0]);
    if selected
        .iter()
        .any(|id| link.ids.contains(id) != owner || scene.item(*id).and_then(tag) != Some(&value))
    {
        return Err(INVALID.into());
    }
    for id in if owner { link.ids } else { selected } {
        if let Some(item) = scene.item_mut(id)
            && tag(item) == Some(&value)
        {
            remove_tag(&mut item.common.extras.tags, TAG)?;
        }
    }
    Ok("Detached. Files kept".into())
}
