//! Independent native and disk baselines. The tag carries no filename,
//! command or opaque content and is optional on older native documents.
use super::*;
use crate::interchange::lws::morph::Control;

const INVALID: &str = "Incomplete shot channel history. Reopen the original LWSC 8 scene";
const NO_TRACKS: &str = "This item has no supported motion records or uses source controllers";
const MORPH: usize = 9;
const TRANSLATION: u16 = 0b111;

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Tracks {
    pub(super) joint: bool,
    pub(super) morph: bool,
    setup: bool,
    transforms: bool,
    keyed: u16,
}

impl Tracks {
    pub(super) fn channel(self, axis: usize) -> usize {
        if self.keyed & (1 << axis) != 0 {
            ANIMATION
        } else if self.joint || axis == MORPH {
            RIG
        } else {
            TRANSFORMS
        }
    }

    pub(super) fn supports(self, index: usize) -> bool {
        match index {
            TRANSFORMS => self.transforms,
            RIG => self.setup,
            _ => self.keyed != 0,
        }
    }

    pub(super) fn guard_motion(
        self,
        a: &Motion<'_>,
        b: &Motion<'_>,
        slots: &Slots,
        axes: &Axes,
    ) -> Result<()> {
        if a.folded || b.folded || a.pivot != b.pivot && self.keyed & TRANSLATION != 0 {
            return Err("Keep pivot orientation and the pivot of a keyed position unchanged for shot review".into());
        }
        if a.pivot != b.pivot && slots.pivot.is_none() {
            return Err("The source has no pivot position for this item".into());
        }
        // Do not offer either side of a conflict if taking the source's
        // default value could erase an edit to an absent motion channel.
        for axis in 0..9 {
            if !slots.envelopes.contains_key(&axis)
                && a.channel(axes, axis)? != b.channel(axes, axis)?
            {
                return Err(format!(
                    "The source has no envelope for motion channel {axis}. Keep that component unchanged"
                ));
            }
        }
        Ok(())
    }
}

pub(super) struct ValuesAt {
    pub(super) local: [String; 3],
    pub(super) tracks: Tracks,
}

impl ValuesAt {
    pub(super) fn read(motion: &Motion<'_>, slots: &Slots, axes: &Axes) -> Result<Self> {
        if slots.driven
            || slots.envelopes.is_empty() && slots.morph.is_none() && slots.pivot.is_none()
        {
            return Err(NO_TRACKS.into());
        }
        let mut tracks = Tracks {
            joint: motion.item.is_joint(),
            morph: slots.morph.is_some(),
            setup: motion.item.is_joint() || matches!(slots.morph, Some(Control::Target { .. })),
            transforms: slots.pivot.is_some() && !motion.item.is_joint(),
            keyed: 0,
        };
        // Native frame scrubbing changes live fields, never the authored
        // keys. One fixed FK pose may also be a single setup-relative key.
        let mut groups: [Vec<(usize, Values)>; 3] = Default::default();
        for axis in 0..9 {
            let value = motion.channel(axes, axis)?;
            if matches!(value, Values::Animated(_)) {
                tracks.keyed |= 1 << axis;
            } else if !tracks.joint && slots.envelopes.contains_key(&axis) {
                tracks.transforms = true;
            }
            groups[tracks.channel(axis)].push((axis, value));
        }
        let rest = tracks.joint.then(|| rig::rest(motion, axes)).transpose()?;
        if let Some(control) = &slots.morph {
            let (setup, value) = rig::strength(motion)?;
            if matches!(control, Control::Target { .. }) {
                groups[RIG].push((MORPH, Values::Fixed(setup)));
            } else if setup != 0. {
                return Err("Morph Mixer has no separate setup amount".into());
            }
            if matches!(value, Values::Animated(_)) {
                tracks.keyed |= 1 << MORPH;
                groups[ANIMATION].push((MORPH, value));
            }
        }
        let [transforms, rig, animation] = groups;
        Ok(Self {
            local: [
                hash(&(transforms, motion.pivot))?,
                hash(&(rig, rest))?,
                hash(&animation)?,
            ],
            tracks,
        })
    }
}

fn hash(value: &impl Serialize) -> Result<String> {
    Ok(digest(
        &serde_json::to_vec(value).map_err(|e| e.to_string())?,
    ))
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Policy {
    Shared,
    Operandi,
    Layout,
}

impl Policy {
    pub(super) fn side(self) -> Option<Side> {
        match self {
            Self::Shared => None,
            Self::Operandi => Some(Side::Operandi),
            Self::Layout => Some(Side::Layout),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Baseline {
    pub(super) revision: u64,
    pub(super) policy: Policy,
    pub(super) local: String,
    pub(super) remote: String,
}

impl Baseline {
    pub(super) fn advance(&mut self) -> Result<()> {
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or("Shot channel revision limit reached")?;
        Ok(())
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct State {
    pub(super) origin: Owner,
    structure: String,
    pub(super) tracks: Tracks,
    pub(super) animation: String,
    pub(super) channels: [Baseline; 3],
}

fn valid_hash(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

impl State {
    pub(super) fn read(item: &Item) -> Result<Option<Self>> {
        let mut tags = item.common.extras.tags.iter().filter(|tag| tag.kind == TAG);
        let Some(tag) = tags.next() else {
            return Ok(None);
        };
        let state: State = serde_json::from_str(&tag.value).map_err(|_| INVALID)?;
        if tags.next().is_some()
            || owner(item).as_ref() != Some(&state.origin)
            || !valid_hash(&state.origin.revision)
            || !valid_hash(&state.structure)
            || !valid_hash(&state.animation)
            || state
                .channels
                .iter()
                .any(|b| b.revision == 0 || !valid_hash(&b.local) || !valid_hash(&b.remote))
        {
            return Err(INVALID.into());
        }
        Ok(Some(state))
    }

    pub(super) fn remote(shot: &LayoutShot<'_>, id: u64) -> Result<Self> {
        Self::read(shot.scene.item(id).ok_or(STALE)?)?.ok_or_else(|| NO_TRACKS.into())
    }

    pub(super) fn compatible(&self, remote: &Self, local: &ValuesAt) -> Result<()> {
        if self.origin.native != remote.origin.native
            || self.origin.layout != remote.origin.layout
            || self.origin.up != remote.origin.up
            || self.structure != remote.structure
        {
            return Err(STALE.into());
        }
        self.check_tracks(remote.tracks)?;
        self.check_tracks(local.tracks)
    }

    pub(super) fn check_tracks(&self, tracks: Tracks) -> Result<()> {
        if self.tracks != tracks {
            return Err("Adding or removing a keyed track requires a separate scene copy. Reopen that shot to review its keys".into());
        }
        Ok(())
    }

    pub(super) fn save(&self, scene: &mut Scene) -> Result<()> {
        let value = serde_json::to_string(self).map_err(|e| e.to_string())?;
        let item = scene.item_mut(self.origin.native).ok_or(OWNER)?;
        crate::item_extras::set_tag(&mut item.common.extras.tags, TAG, &value)
    }
}

pub(super) fn remember(shot: &mut LayoutShot<'_>, turn: DMat3, volatile: &[usize]) -> Result<()> {
    let mut proof = proof::Proof::new(shot.source, volatile);
    let axes = Axes::new(turn);
    let mut states = Vec::new();
    for (&layout, &id) in &shot.items {
        let slots = &shot.slots[&layout];
        // Import also serves inspection and archival copies. Unsupported
        // motion remains available there, without authority for sync.
        let Ok(motion) = Motion::new(&shot.scene, id) else {
            continue;
        };
        let Ok(values) = ValuesAt::read(&motion, slots, &axes) else {
            continue;
        };
        let Ok((raw, animation)) = proof.item(slots, values.tracks, &motion, &axes) else {
            continue;
        };
        let channels = std::array::from_fn(|i| {
            let local = values.local[i].clone();
            let remote = digest(format!("{local}{}", digest(&raw[i])).as_bytes());
            Baseline {
                local,
                remote,
                policy: Policy::Shared,
                revision: 1,
            }
        });
        states.push(State {
            origin: owner(motion.item).ok_or(OWNER)?,
            structure: String::new(),
            tracks: values.tracks,
            animation,
            channels,
        });
    }
    let structure = proof.finish(shot);
    for mut state in states {
        state.structure.clone_from(&structure);
        state.save(&mut shot.scene)?;
    }
    Ok(())
}
