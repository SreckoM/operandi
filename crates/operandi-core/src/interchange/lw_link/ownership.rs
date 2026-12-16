//! Optional metadata in the existing LWO.LINK.v1 item tag. A legacy link
//! stays byte-for-byte unchanged on a query, a no-op or a failed edit.
//! On its first change each counter starts at the prior link revision.
use super::*;
use sync::{Change, Side};

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Owner {
    Shared,
    Operandi,
    Layout,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ChannelState {
    owner: Owner,
    revision: u64,
}

// A missing map is a legacy link. A present one must name every channel.
pub(super) fn read<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<BTreeMap<String, ChannelState>, D::Error> {
    let data = BTreeMap::<String, ChannelState>::deserialize(deserializer)?;
    if data.len() != CHANNELS.len() || CHANNELS.iter().any(|k| !data.contains_key(*k)) {
        return Err(serde::de::Error::custom("Incomplete channel state"));
    }
    Ok(data)
}

impl Link {
    fn state(&self, key: &str) -> ChannelState {
        self.channel_state
            .get(key)
            .copied()
            .unwrap_or(ChannelState {
                owner: Owner::Shared,
                revision: self.revision,
            })
    }

    pub(super) fn valid_revisions(&self) -> bool {
        self.revision > 0
            && self
                .channel_state
                .values()
                .all(|s| (1..=self.revision).contains(&s.revision))
    }

    pub(super) fn owner(&self, key: &str) -> Option<Side> {
        match self.state(key).owner {
            Owner::Shared => None,
            Owner::Operandi => Some(Side::Operandi),
            Owner::Layout => Some(Side::Layout),
        }
    }

    pub(super) fn change(
        &self,
        key: &str,
        local: &Hashes,
        remote: &Hashes,
        fallback: Option<Side>,
    ) -> Change {
        Change::detect(
            self.local.get(key) != local.get(key),
            self.remote.get(key) != remote.get(key),
            self.owner(key).or(fallback),
        )
    }

    /// A checkpoint moves the link without approving any channel.
    /// Transfers and policy edits advance only the changed channels.
    pub(super) fn advance(&mut self, changed: &[String]) -> Result<()> {
        let next = self
            .revision
            .checked_add(1)
            .ok_or("Link revision limit reached")?;
        if self.channel_state.is_empty() {
            self.channel_state = CHANNELS
                .into_iter()
                .map(|k| (k.to_owned(), self.state(k)))
                .collect();
        }
        for key in changed {
            let state = self
                .channel_state
                .get_mut(key)
                .ok_or("Unknown link channel")?;
            state.revision = state
                .revision
                .checked_add(1)
                .ok_or("Channel revision limit reached")?;
        }
        self.revision = next;
        Ok(())
    }

    fn owner_summary(&self) -> String {
        let mut lines = vec![format!(
            "Revision {}. {}",
            self.revision,
            self.object.display()
        )];
        for key in CHANNELS {
            let state = self.state(key);
            let owner = match state.owner {
                Owner::Shared => "Shared",
                Owner::Operandi => "Operandi",
                Owner::Layout => "Layout",
            };
            lines.push(format!("{key} — {owner}, revision {}", state.revision));
        }
        lines.join("\n")
    }
}

pub(super) fn manage(scene: &mut Scene, request: &Request<'_>) -> Result<String> {
    if request.replace || request.shot.is_some() || !request.file.as_os_str().is_empty() {
        return Err("Channel ownership applies only to the selected link".into());
    }
    let mut link = Link::selected(scene)?;
    let owner = match request.action {
        "owners" => return Ok(link.owner_summary()),
        "ownOperandi" => Owner::Operandi,
        "ownLayout" => Owner::Layout,
        "shareOwnership" => Owner::Shared,
        _ => return Err("Unknown channel owner".into()),
    };
    if request.channels.is_empty() {
        return Err("List the channels to assign".into());
    }
    let changed: Vec<_> = request
        .channels
        .iter()
        .filter(|k| link.state(k).owner != owner)
        .cloned()
        .collect();
    if !changed.is_empty() {
        link.advance(&changed)?;
        for key in &changed {
            link.channel_state
                .get_mut(key)
                .ok_or("Unknown link channel")?
                .owner = owner;
        }
        link.save(scene)?;
    }
    Ok(link.owner_summary())
}
