//! Which noise a Noise falloff (FO-50) reads (Jason 2026-12-14: "select
//! from the different noise types we have available"). Smooth is the
//! falloff's own gradient noise and stays the default, so older scenes
//! keep their shape. The others reuse the noises the textures already
//! have: the Shader Tree procedurals (procedural.rs) and the node graph's
//! Noise Texture types (cycles_noise.rs), each at its own starting
//! settings. Every type gives a weight in 0..1 at `position / Scale`.
use crate::materials::cycles_noise::{self, Fractal, NoiseKind};
use crate::meshops::procedural::{Pattern, Procedural, ProceduralKind};
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// The noise a Noise falloff reads. The order is the menu's; files store
/// the variant's name, so reordering is safe but renaming is not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NoiseFalloffType {
    /// The falloff's original single gradient noise.
    #[default]
    Smooth,
    /// Shader Tree Noise, Fractal type (4 octaves).
    Fractal,
    /// Shader Tree Noise, Turbulence type (billowy, creased).
    Turbulence,
    /// Shader Tree Cellular (Angular): small cells weigh 0 in a web that
    /// weighs 1.
    Cellular,
    /// Shader Tree Poisson Cells, flipped: evenly spaced cells weigh 1,
    /// the thin gaps between them 0.
    PoissonCells,
    /// Shader Tree Gabor Noise: stripy, directional noise.
    Gabor,
    /// Node graph Noise Texture types.
    Fbm,
    Multifractal,
    HybridMultifractal,
    RidgedMultifractal,
    HeteroTerrain,
}

impl NoiseFalloffType {
    pub const ALL: [Self; 11] = [
        Self::Smooth,
        Self::Fractal,
        Self::Turbulence,
        Self::Cellular,
        Self::PoissonCells,
        Self::Gabor,
        Self::Fbm,
        Self::Multifractal,
        Self::HybridMultifractal,
        Self::RidgedMultifractal,
        Self::HeteroTerrain,
    ];

    /// The menu text.
    pub fn label(self) -> &'static str {
        match self {
            Self::Smooth => "Smooth",
            Self::Fractal => "Fractal",
            Self::Turbulence => "Turbulence",
            Self::Cellular => "Cellular",
            Self::PoissonCells => "Poisson Cells",
            Self::Gabor => "Gabor Noise",
            Self::Fbm => "fBM",
            Self::Multifractal => "Multifractal",
            Self::HybridMultifractal => "Hybrid Multifractal",
            Self::RidgedMultifractal => "Ridged Multifractal",
            Self::HeteroTerrain => "Hetero Terrain",
        }
    }

    /// The name scripts use (`tool.set falloff.noise ... type:<name>`).
    pub fn name(self) -> &'static str {
        match self {
            Self::Smooth => "smooth",
            Self::Fractal => "fractal",
            Self::Turbulence => "turbulence",
            Self::Cellular => "cellular",
            Self::PoissonCells => "poissonCells",
            Self::Gabor => "gabor",
            Self::Fbm => "fbm",
            Self::Multifractal => "multifractal",
            Self::HybridMultifractal => "hybridMultifractal",
            Self::RidgedMultifractal => "ridgedMultifractal",
            Self::HeteroTerrain => "heteroTerrain",
        }
    }

    /// From a script name or a menu label, any case, spaces ignored.
    pub fn from_name(s: &str) -> Option<Self> {
        let squash = |t: &str| t.replace(' ', "").to_ascii_lowercase();
        let s = squash(s);
        Self::ALL
            .into_iter()
            .find(|k| squash(k.name()) == s || squash(k.label()) == s)
    }

    /// The weight, 0..1, at `p` (already divided by Scale).
    pub fn weight(self, p: DVec3) -> f64 {
        let w = match self {
            Self::Smooth => 0.5 + 0.5 * super::falloff_pattern::gradient_noise(p),
            Self::Fractal => texture_pattern(ProceduralKind::Noise, p),
            Self::Turbulence => {
                let mut pattern = Procedural::new(ProceduralKind::Noise).pattern;
                if let Pattern::Noise(n) = &mut pattern {
                    n.kind = crate::meshops::procedural::NoiseType::Turbulence;
                }
                pattern.value(GABOR_AXIS, p.to_array())
            }
            Self::Cellular => texture_pattern(ProceduralKind::Cellular, p),
            // The texture's cells are zone 1 (0) and fill most of the
            // space; flipped, the cells carry the weight and the thin
            // gaps between them stay put.
            Self::PoissonCells => 1. - texture_pattern(ProceduralKind::PoissonCells, p),
            Self::Gabor => gabor(p),
            Self::Fbm => node_noise(NoiseKind::Fbm, p),
            Self::Multifractal => node_noise(NoiseKind::MultiFractal, p),
            Self::HybridMultifractal => node_noise(NoiseKind::HybridMultiFractal, p),
            Self::RidgedMultifractal => node_noise(NoiseKind::RidgedMultiFractal, p),
            Self::HeteroTerrain => node_noise(NoiseKind::HeteroTerrain, p),
        };
        w.clamp(0., 1.)
    }
}

/// The plane Gabor's 2D stripes lie in: across Y (the floor plane), so
/// the stripes run over the ground and stand up the walls.
const GABOR_AXIS: u8 = 1;

/// A Shader Tree procedural's pattern value at its starting settings.
fn texture_pattern(kind: ProceduralKind, p: DVec3) -> f64 {
    Procedural::new(kind)
        .pattern
        .value(GABOR_AXIS, p.to_array())
}

/// Gabor's starting Frequency (1/16) draws stripes far larger than one
/// Scale; this many times as fine gives about one stripe per Scale, like
/// the other types' blobs.
const GABOR_FREQUENCY_GAIN: f64 = 16.;

/// Gabor noise as an even 0..1 weight: its signed value about 0.5, not the
/// texture's speckle (which is almost all one zone).
fn gabor(p: DVec3) -> f64 {
    let Pattern::Gabor {
        orientation,
        frequency,
        bandwidth,
        random_offset,
        ..
    } = Procedural::new(ProceduralKind::GaborNoise).pattern
    else {
        return 0.5;
    };
    let [u, v] = crate::meshops::procedural::in_plane(GABOR_AXIS, p.to_array());
    let g = crate::meshops::procedural::gabor(
        u,
        v,
        orientation,
        frequency * GABOR_FREQUENCY_GAIN,
        bandwidth * GABOR_FREQUENCY_GAIN,
        random_offset,
    );
    0.5 + 0.5 * g
}

/// The node graph Noise Texture's starting settings (Detail 2, Roughness
/// 0.5, Lacunarity 2, Offset 0, Gain 1, Normalize on), 3D.
const NODE_FRACTAL: Fractal = Fractal {
    detail: 2.,
    roughness: 0.5,
    lacunarity: 2.,
    offset: 0.,
    gain: 1.,
};

/// Each node noise type's usual raw spread at [`NODE_FRACTAL`]: its 2nd
/// and 98th percentile over 4096 points (measured 2026-12-14), stretched
/// to 0..1 so every type moves a tool about as much. Only fBM is already
/// 0..1; the others centre on 0 or 1, or run past 1.
fn node_range(kind: NoiseKind) -> (f64, f64) {
    match kind {
        NoiseKind::Fbm => (0., 1.),
        NoiseKind::MultiFractal => (0.45, 1.77),
        NoiseKind::HybridMultiFractal => (-0.5, 0.6),
        NoiseKind::RidgedMultiFractal => (0., 0.35),
        NoiseKind::HeteroTerrain => (-0.54, 0.6),
    }
}

fn node_noise(kind: NoiseKind, p: DVec3) -> f64 {
    let v = p.as_vec3().to_array();
    let raw = cycles_noise::noise_texture(3, kind, true, false, v, 0., 1., NODE_FRACTAL, 0.)[0];
    let (lo, hi) = node_range(kind);
    (f64::from(raw) - lo) / (hi - lo)
}

/// Whether a falloff item in `scene` reads a noise other than Smooth
/// (native version 131; older builds would read Smooth instead).
pub(crate) fn scene_has_noise_types(scene: &crate::Scene) -> bool {
    let picked = |f: &crate::Falloff| matches!(f, crate::Falloff::Noise(n) if n.kind != NoiseFalloffType::Smooth);
    scene
        .items
        .iter()
        .filter_map(|item| item.falloff.as_deref())
        .any(|item| picked(&item.layers.first) || item.layers.added.iter().any(|(f, _)| picked(f)))
}
