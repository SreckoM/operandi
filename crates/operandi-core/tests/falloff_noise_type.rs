//! The Noise falloff's Type (falloff_noise_type.rs): Smooth stays the
//! original noise, every other type gives usable 0..1 weights, and the
//! choice survives saving. Original test data.
use glam::DVec3;
use operandi_core::deformers::falloff_noise_type::NoiseFalloffType;
use operandi_core::falloff_pattern::gradient_noise;
use operandi_core::*;

/// Points spread through a few Scales, off the lattice.
fn samples() -> impl Iterator<Item = DVec3> {
    (0..4096).map(|i| {
        let i = i as f64;
        DVec3::new(i * 0.0173 + 0.011, i * 0.0071 - 0.37, i * 0.0029 + 0.53)
    })
}

/// (lowest, highest, mean) weight over [`samples`].
fn stats(kind: NoiseFalloffType) -> (f64, f64, f64) {
    let n = NoiseFalloff {
        kind,
        ..Default::default()
    };
    let (mut lo, mut hi, mut sum, mut count) = (1f64, 0f64, 0., 0.);
    for p in samples() {
        let w = n.weight(p);
        assert!((0. ..=1.).contains(&w), "{kind:?} at {p}: {w}");
        assert_eq!(w, n.weight(p), "{kind:?} repeats");
        lo = lo.min(w);
        hi = hi.max(w);
        sum += w;
        count += 1.;
    }
    (lo, hi, sum / count)
}

#[test]
fn smooth_is_the_default_and_the_original_noise() {
    let n = NoiseFalloff::default();
    assert_eq!(n.kind, NoiseFalloffType::Smooth);
    for p in samples().take(200) {
        let old = (0.5 + 0.5 * gradient_noise(p)).clamp(0., 1.);
        assert_eq!(n.weight(p), old);
    }
}

/// Each type spreads its weights over a good part of 0..1 (so it
/// visibly shapes a tool), and the types differ from one another.
#[test]
fn every_type_fills_the_range() {
    let p = DVec3::new(0.37, 1.21, -2.6);
    let mut seen = Vec::new();
    for kind in NoiseFalloffType::ALL {
        let (lo, hi, mean) = stats(kind);
        assert!(hi - lo > 0.4, "{kind:?} spreads {lo}..{hi}");
        assert!((0.1..=0.95).contains(&mean), "{kind:?} mean {mean}");
        let w = NoiseFalloff {
            kind,
            ..Default::default()
        }
        .weight(p);
        seen.push(w);
    }
    seen.sort_by(f64::total_cmp);
    seen.dedup();
    assert!(seen.len() > 8, "types differ: {seen:?}");
}

/// Scale stretches every type the same way.
#[test]
fn scale_stretches_every_type() {
    let p = DVec3::new(0.37, 1.21, -2.6);
    for kind in NoiseFalloffType::ALL {
        let one = NoiseFalloff {
            kind,
            ..Default::default()
        };
        let two = NoiseFalloff { scale: 2., ..one };
        assert!(
            (two.weight(p * 2.) - one.weight(p)).abs() < 1e-5,
            "{kind:?}"
        );
    }
}

#[test]
fn names_and_labels_find_their_type() {
    for kind in NoiseFalloffType::ALL {
        assert_eq!(NoiseFalloffType::from_name(kind.name()), Some(kind));
        assert_eq!(NoiseFalloffType::from_name(kind.label()), Some(kind));
    }
    assert_eq!(
        NoiseFalloffType::from_name("Ridged Multifractal"),
        Some(NoiseFalloffType::RidgedMultifractal)
    );
    assert_eq!(NoiseFalloffType::from_name("perlin"), None);
}

/// Settings saved before the Type existed read as Smooth; a chosen type
/// is written and read back.
#[test]
fn type_reads_as_smooth_when_missing_and_round_trips() {
    let old: NoiseFalloff = serde_json::from_str(r#"{"scale":2.0,"world":true}"#).unwrap();
    assert_eq!(old.kind, NoiseFalloffType::Smooth);
    assert_eq!((old.scale, old.world), (2., true));
    for kind in NoiseFalloffType::ALL {
        let n = NoiseFalloff {
            kind,
            ..Default::default()
        };
        let text = serde_json::to_string(&n).unwrap();
        assert_eq!(serde_json::from_str::<NoiseFalloff>(&text).unwrap(), n);
    }
}

fn scene_with(kind: NoiseFalloffType) -> Scene {
    let mut scene = Scene::default();
    let noise = Falloff::Noise(NoiseFalloff {
        kind,
        scale: 0.5,
        ..Default::default()
    });
    scene
        .add_falloff_item(None, ShapeWeights::new(noise, Vec::new()).unwrap())
        .unwrap();
    scene
}

fn saved_noise(scene: &Scene) -> NoiseFalloff {
    let item = scene
        .items
        .iter()
        .find_map(|i| i.falloff.as_deref())
        .unwrap();
    match item.layers.first {
        Falloff::Noise(n) => n,
        other => panic!("a Noise falloff: {other:?}"),
    }
}

fn version(bytes: &[u8]) -> u64 {
    let doc: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    doc["version"].as_u64().unwrap()
}

/// A falloff item keeps its Type through save and reopen. Only a type
/// other than Smooth needs version 131, so Smooth scenes still open in
/// older builds, and an older file claiming a type is refused rather than
/// silently read as Smooth.
#[test]
fn falloff_item_type_survives_save_and_reopen() {
    let bytes = persistence::encode(&scene_with(NoiseFalloffType::Cellular)).unwrap();
    assert_eq!(version(&bytes), 131);
    let again = persistence::decode(&bytes).unwrap();
    assert_eq!(saved_noise(&again).kind, NoiseFalloffType::Cellular);
    assert_eq!(saved_noise(&again).scale, 0.5);

    let smooth = persistence::encode(&scene_with(NoiseFalloffType::Smooth)).unwrap();
    assert!(version(&smooth) < 131);
    let again = persistence::decode(&smooth).unwrap();
    assert_eq!(saved_noise(&again).kind, NoiseFalloffType::Smooth);

    let text = String::from_utf8(bytes).unwrap();
    let older = text.replacen("\"version\": 131", "\"version\": 130", 1);
    assert_ne!(older, text);
    let err = persistence::decode(older.as_bytes()).unwrap_err();
    assert!(err.contains("131"), "{err}");
}
