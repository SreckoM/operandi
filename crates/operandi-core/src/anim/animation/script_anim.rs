//! Kit Python's view of one item's animation (`operandi.anim_get` /
//! `operandi.anim_set`): its channels' keys and setup values, its
//! transform and pivot, the scene's clock, and the rig pieces that drive
//! it, in the shapes the scene file saves. A kit that reads another
//! application's files turns them into these values itself.
use super::{self as animation, AnimChannel, ChannelKey, TRANSFORM_CHANNELS};
use crate::{Editor, Result, Scene};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const NO_ITEM: &str = "No such item";

/// The item's animation: `{"item", "joint", "transform", "pivot",
/// "channels": {name: {"curve", "rest"}}, "rig": [pieces],
/// "time": {"rate": [num, den], "start", "end", "current",
/// "ticks_per_second"}}`. Times are whole ticks.
pub fn anim_data(scene: &Scene, id: u64) -> Result<Value> {
    let item = scene.item(id).ok_or(NO_ITEM)?;
    let channels: BTreeMap<_, _> = scene
        .animation
        .channels
        .iter()
        .filter(|(key, _)| key.item == id)
        .map(|(key, channel)| (key.channel.clone(), channel))
        .collect();
    let rig: Vec<_> = scene
        .animation
        .rig
        .pieces
        .iter()
        .filter(|p| p.item == id)
        .collect();
    let time = &scene.time;
    let to_json = |v: serde_json::Result<Value>| v.map_err(|e| e.to_string());
    Ok(json!({
        "item": id,
        "joint": item.is_joint(),
        "transform": to_json(serde_json::to_value(&item.transform))?,
        "pivot": to_json(serde_json::to_value(
            scene.animation.rig.pivots.get(&id).copied().unwrap_or_default()
        ))?,
        "channels": to_json(serde_json::to_value(channels))?,
        "rig": to_json(serde_json::to_value(rig))?,
        "time": {
            "rate": [time.rate.num, time.rate.den],
            "start": time.start.0,
            "end": time.end.0,
            "current": time.current.0,
            "ticks_per_second": crate::time_tick::TICKS_PER_SECOND,
        },
    }))
}

/// Keys sorted by time, no two at one time, finite numbers only.
fn checked(c: &AnimChannel) -> Result<()> {
    let keys = &c.curve.keys;
    if keys.windows(2).any(|w| w[0].time >= w[1].time) {
        return Err("keys must be in time order, one per time".into());
    }
    let finite = |k: &crate::anim_curve::Key| {
        [
            k.value,
            k.manual_in,
            k.manual_out,
            k.weight_in,
            k.weight_out,
        ]
        .iter()
        .all(|v| v.is_finite())
    };
    if !c.rest.is_finite() || !keys.iter().all(finite) {
        return Err("values must be finite".into());
    }
    Ok(())
}

/// What `set_anim_data` writes: whole channels (`null` removes one), rig
/// pieces of this item to remove (with their own channels), and the
/// item's static transform and pivot in `anim_data`'s shapes. Animated
/// channels still pose the item afterwards.
struct Change {
    channels: Vec<(String, Option<AnimChannel>)>,
    remove_rig: Vec<u64>,
    transform: Option<crate::Transform>,
    pivot: Option<crate::rigging::rig::Pivot>,
}

fn parsed<T: serde::de::DeserializeOwned>(
    map: &serde_json::Map<String, Value>,
    key: &str,
) -> Result<Option<T>> {
    map.get(key)
        .map(|v| serde_json::from_value(v.clone()).map_err(|e| format!("{key}: {e}")))
        .transpose()
}

fn change(scene: &Scene, id: u64, data: &Value) -> Result<Change> {
    let map = data.as_object().ok_or("Animation data is an object")?;
    if let Some(key) = map.keys().find(|k| {
        !matches!(
            k.as_str(),
            "channels" | "remove_rig" | "transform" | "pivot"
        )
    }) {
        return Err(format!("Unknown animation field \"{key}\""));
    }
    let mut channels = Vec::new();
    if let Some(given) = map.get("channels") {
        let given = given.as_object().ok_or("channels is an object")?;
        for (name, value) in given {
            let known = TRANSFORM_CHANNELS.contains(&name.as_str())
                || scene
                    .animation
                    .channels
                    .contains_key(&ChannelKey::new(id, name));
            if !known {
                return Err(format!("The item has no channel {name} to animate"));
            }
            let channel = match value {
                Value::Null => None,
                v => Some(
                    serde_json::from_value::<AnimChannel>(v.clone())
                        .map_err(|e| format!("Channel {name}: {e}"))?,
                ),
            };
            if let Some(c) = &channel {
                checked(c).map_err(|e| format!("Channel {name}: {e}"))?;
            }
            channels.push((name.clone(), channel));
        }
    }
    let mut remove_rig = Vec::new();
    if let Some(ids) = map.get("remove_rig") {
        let ids: Vec<u64> = serde_json::from_value(ids.clone())
            .map_err(|_| "remove_rig is a list of rig piece ids")?;
        for piece in ids {
            if !scene
                .animation
                .rig
                .pieces
                .iter()
                .any(|p| p.id == piece && p.item == id)
            {
                return Err(format!("Rig piece {piece} doesn't drive this item"));
            }
            remove_rig.push(piece);
        }
    }
    let transform: Option<crate::Transform> = parsed(map, "transform")?;
    let pivot: Option<crate::rigging::rig::Pivot> = parsed(map, "pivot")?;
    let finite = |v: glam::DVec3| v.is_finite();
    if transform.as_ref().is_some_and(|t| {
        !(finite(t.translation) && finite(t.rotation) && finite(t.scale) && finite(t.shear))
    }) || pivot.is_some_and(|p| !(finite(p.position) && finite(p.rotation)))
    {
        return Err("Transform and pivot values must be finite".into());
    }
    Ok(Change {
        channels,
        remove_rig,
        transform,
        pivot,
    })
}

impl Editor {
    /// Writes `data` (see `change`) to item `id` as one undo step, then
    /// poses the scene at the current time. Checked whole first: a refusal
    /// changes nothing.
    pub fn set_anim_data(&mut self, id: u64, data: &Value) -> Result<()> {
        self.scene.item(id).ok_or(NO_ITEM)?;
        let change = change(&self.scene, id, data)?;
        self.anim_step("Set Animation", move |e| {
            let anim = &mut e.scene.animation;
            for (name, channel) in change.channels {
                let key = ChannelKey::new(id, &name);
                match channel {
                    Some(c) => {
                        anim.channels.insert(key, c);
                    }
                    None => {
                        anim.channels.remove(&key);
                    }
                }
            }
            if let Some(p) = change.pivot {
                if p == Default::default() {
                    anim.rig.pivots.remove(&id);
                } else {
                    anim.rig.pivots.insert(id, p);
                }
            }
            anim.rig
                .pieces
                .retain(|p| !change.remove_rig.contains(&p.id));
            // A piece's own settings are channels keyed by its id.
            anim.channels
                .retain(|key, _| !change.remove_rig.contains(&key.item));
            if let Some(t) = change.transform {
                e.scene.item_mut(id).expect("checked").transform = t;
            }
            animation::repose(&mut e.scene);
            Ok(true)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_reads_back_a_curve() {
        let mut e = Editor::default();
        e.scene.new_mesh().unwrap();
        let id = e.scene.selected_items()[0];
        let tick = |s: i64| s * crate::time_tick::TICKS_PER_SECOND;
        let data = json!({"channels": {"pos.X": {"rest": 0.0, "curve": {"keys": [
            {"time": tick(0), "value": 0.0}, {"time": tick(1), "value": 2.0}]}}}});
        e.set_anim_data(id, &data).unwrap();
        let back = anim_data(&e.scene, id).unwrap();
        assert_eq!(back["channels"]["pos.X"]["curve"]["keys"][1]["value"], 2.0);
        e.set_anim_data(id, &json!({"channels": {"pos.X": null}}))
            .unwrap();
        assert!(
            anim_data(&e.scene, id).unwrap()["channels"]
                .as_object()
                .unwrap()
                .is_empty()
        );
        e.dispatch(crate::Command::Undo).unwrap();
        assert_eq!(
            anim_data(&e.scene, id).unwrap()["channels"]["pos.X"]["curve"]["keys"][1]["value"],
            2.0
        );
    }

    #[test]
    fn refuses_unknown_channels_and_others_rig() {
        let mut e = Editor::default();
        e.scene.new_mesh().unwrap();
        let id = e.scene.selected_items()[0];
        let before = e.scene.clone();
        let bad = json!({"channels": {"nonsense": null}});
        assert!(e.set_anim_data(id, &bad).is_err());
        assert!(e.set_anim_data(id, &json!({"remove_rig": [99]})).is_err());
        assert!(e.set_anim_data(id, &json!({"keys": 1})).is_err());
        assert!(e.scene == before);
    }
}
