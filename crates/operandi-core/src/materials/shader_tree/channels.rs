//! Material and shader channel values: the numbers a layer sets.
use super::*;

/// Material channels (§6.3), Principled-style with friendly names.
/// Fractions are 0 to 1, colours linear RGB 0 to 1, distances in metres,
/// angles in degrees. Starting values are the reference Base Material's
/// (Tier 1 G-03); the four the material table has (colour, Diffuse,
/// Specular, Smoothing) match `Material::default`.
///
/// Fields added after native version 14 carry a serde default so older
/// files read; every other field must be present, so a stored value is
/// never replaced by a new default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialChannels {
    pub shading_model: ShadingModel,
    pub gl_display: bool,
    pub diffuse_color: [f64; 3],
    pub diffuse_amount: f64,
    pub diffuse_roughness: f64,
    pub specular_color: [f64; 3],
    /// An amount, not the reflectance (`material::specular_reflectance`).
    pub specular_amount: f64,
    /// Specular Fresnel.
    pub fresnel: f64,
    pub roughness: f64,
    pub anisotropy: f64,
    /// Match Specular: while on, Reflection Amount, Color and Fresnel have
    /// no render effect (translation map v0.1). New in version 17; older
    /// files load with it on.
    #[serde(default = "yes")]
    pub match_specular: bool,
    pub reflection_color: [f64; 3],
    pub reflection_amount: f64,
    /// G-02: 0 % reflects the same at every angle, 100 % reflects more at
    /// grazing angles. New in version 15; older files had none (0 %).
    #[serde(default)]
    pub reflection_fresnel: f64,
    pub clearcoat_amount: f64,
    pub clearcoat_roughness: f64,
    /// G-03: how much of the surface bump the clear coat follows. Stored
    /// only until bump renders. New in version 15 (100 % for older files).
    #[serde(default = "full")]
    pub clearcoat_bump: f64,
    pub metallic: f64,
    pub sheen: f64,
    pub sheen_tint: f64,
    pub specular_tint: f64,
    pub flatness: f64,
    pub transparent_color: [f64; 3],
    pub transparent_amount: f64,
    pub refractive_index: f64,
    pub refraction_roughness: f64,
    pub absorption_distance: f64,
    pub dissolve: f64,
    pub subsurface_color: [f64; 3],
    pub subsurface_amount: f64,
    pub subsurface_distance: f64,
    pub luminous_color: [f64; 3],
    pub luminous_intensity: f64,
    pub bump_amplitude: f64,
    pub displacement_distance: f64,
    pub smoothing: f64,
    pub smoothing_angle: f64,
    pub double_sided: bool,
    /// The rarer settings (group extras §3; new in native v22).
    #[serde(default, skip_serializing_if = "MaterialMore::is_default")]
    pub more: MaterialMore,
    /// The OpenPBR slots the older channels don't cover (OPM-02; new in
    /// native v41). Files without it read the values that render exactly
    /// as before ([`OpenPbrChannels::legacy`]); new materials start at
    /// OpenPBR's defaults (OPM-Q11, decided 2026-11-11).
    #[serde(
        default = "OpenPbrChannels::legacy",
        skip_serializing_if = "OpenPbrChannels::is_legacy"
    )]
    pub openpbr: OpenPbrChannels,
}

/// Material channels for OpenPBR Surface 1.1.2 slots with no older
/// Operandi channel (OPM-02, see `openpbr.rs`). New materials start at
/// OpenPBR's defaults (OPM-Q11, Jason 2026-11-11: coat IOR 1.6, the
/// subsurface colour its own 0.8 grey). Lengths are in metres except the
/// thin film, which is in micrometres as OpenPBR has it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OpenPbrChannels {
    /// coat_color: the coat's absorption tint (Cycles Coat Tint).
    pub coat_color: [f64; 3],
    /// coat_ior (Cycles Coat IOR).
    pub coat_ior: f64,
    /// coat_darkening. Stored: Cycles always darkens (OPM-Q10).
    pub coat_darkening: f64,
    /// coat_roughness_anisotropy. Stored: Cycles' coat is isotropic.
    pub coat_roughness_anisotropy: f64,
    /// fuzz_color (Cycles Sheen Tint); the weight is Sheen.
    pub fuzz_color: [f64; 3],
    /// fuzz_roughness (Cycles Sheen Roughness).
    pub fuzz_roughness: f64,
    pub thin_film_weight: f64,
    /// Micrometres (Cycles takes nanometres).
    pub thin_film_thickness: f64,
    pub thin_film_ior: f64,
    /// transmission_dispersion_abbe_number; the scale is Dispersion.
    pub dispersion_abbe_number: f64,
    /// transmission_scatter: the inside's scattering, as a multiple of
    /// 1 / Absorption Distance.
    pub transmission_scatter: [f64; 3],
    pub transmission_scatter_anisotropy: f64,
    /// geometry_thin_walled (Cycles Thin Wall).
    pub thin_walled: bool,
    /// subsurface_color: what the scattering reflects, used when
    /// [`Self::subsurface_uses_diffuse`] is off.
    pub subsurface_albedo: [f64; 3],
    pub subsurface_uses_diffuse: bool,
}
impl Default for OpenPbrChannels {
    fn default() -> Self {
        Self {
            coat_color: [1.; 3],
            coat_ior: 1.6,
            coat_darkening: 1.,
            coat_roughness_anisotropy: 0.,
            fuzz_color: [1.; 3],
            fuzz_roughness: 0.5,
            thin_film_weight: 0.,
            thin_film_thickness: 0.5,
            thin_film_ior: 1.4,
            dispersion_abbe_number: 20.,
            transmission_scatter: [0.; 3],
            transmission_scatter_anisotropy: 0.,
            thin_walled: false,
            subsurface_albedo: [0.8; 3],
            subsurface_uses_diffuse: false,
        }
    }
}
impl ShaderTree {
    /// Every Material without the OpenPBR values, as files before native
    /// v41 have them (for tests and tools that write older versions).
    pub fn legacy_openpbr(&mut self) {
        for node in &mut self.nodes {
            if let NodeKind::Material(m) = &mut node.kind {
                m.openpbr = OpenPbrChannels::legacy();
            }
        }
    }
}
impl OpenPbrChannels {
    /// What materials saved before native v41 had: OpenPBR's defaults
    /// except the two that would change their render, Coat IOR (Cycles
    /// used 1.5) and the subsurface colour (Cycles used Diffuse Color).
    pub fn legacy() -> Self {
        Self {
            coat_ior: 1.5,
            subsurface_uses_diffuse: true,
            ..Self::default()
        }
    }
    pub fn is_legacy(&self) -> bool {
        *self == Self::legacy()
    }
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

labelled_enum! {
    /// Material Reflection Type (stored only).
    ReflectionType {
        FullScene => "Full Scene",
        EnvironmentOnly => "Environment Only",
    }
}

/// Material settings added by group extras v1 §3, with the Base
/// Material's starting values. What renders: Use Refractive Index,
/// Subsurface Phase, Rounded Edge Width; the rest is stored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaterialMore {
    pub exit_color: [f64; 3],
    pub dispersion: f64,
    pub subsurface_depth: f64,
    /// Raw 0..1; 0.5 scatters evenly (XQ-4).
    pub subsurface_phase: f64,
    /// Metres.
    pub rounded_edge_width: f64,
    pub rounded_edge_angle: f64,
    pub round_same_surface_only: bool,
    pub clip_enable: bool,
    pub matte: bool,
    pub matte_color: [f64; 3],
    pub clip_value: f64,
    pub importance: f64,
    pub reflection_rays: f64,
    pub refraction_rays: f64,
    pub subsurface_samples: f64,
    pub reflection_type: ReflectionType,
    pub blurry_reflection: bool,
    /// On: the reflections come from Refractive Index, not Specular Amount.
    pub use_refractive_index: bool,
    pub same_surface: bool,
    pub gl_color_override: bool,
    pub gl_color: [f64; 3],
    pub volume_scatter: f64,
    pub volume_absorb: f64,
    pub volume_density: f64,
    pub volume_level: f64,
    pub volume_luminous: f64,
}
impl Default for MaterialMore {
    fn default() -> Self {
        Self {
            exit_color: [0.; 3],
            dispersion: 0.,
            subsurface_depth: 1.,
            subsurface_phase: 0.5,
            rounded_edge_width: 0.,
            rounded_edge_angle: 40.,
            round_same_surface_only: false,
            clip_enable: true,
            matte: false,
            matte_color: [0.; 3],
            clip_value: 1.,
            importance: 1.,
            reflection_rays: 64.,
            refraction_rays: 64.,
            subsurface_samples: 64.,
            reflection_type: ReflectionType::FullScene,
            blurry_reflection: true,
            use_refractive_index: false,
            same_surface: false,
            gl_color_override: false,
            gl_color: [1.; 3],
            volume_scatter: 1.,
            volume_absorb: 1.,
            volume_density: 1.,
            volume_level: 0.,
            volume_luminous: 0.,
        }
    }
}
impl MaterialMore {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
impl Default for MaterialChannels {
    fn default() -> Self {
        let m = crate::Material::default();
        Self {
            shading_model: ShadingModel::Principled,
            gl_display: true,
            diffuse_color: m.color,
            diffuse_amount: m.diffuse,
            diffuse_roughness: 0.,
            specular_color: [1.; 3],
            specular_amount: m.specular,
            fresnel: 1.,
            roughness: 0.4,
            anisotropy: 0.,
            match_specular: true,
            reflection_color: [1.; 3],
            reflection_amount: 0.,
            reflection_fresnel: 0.,
            clearcoat_amount: 0.,
            clearcoat_roughness: 0.,
            clearcoat_bump: 1.,
            metallic: 0.,
            sheen: 0.,
            sheen_tint: 0.,
            specular_tint: 0.,
            flatness: 0.,
            transparent_color: [1.; 3],
            transparent_amount: 0.,
            refractive_index: 1.,
            refraction_roughness: 0.,
            absorption_distance: 0.,
            dissolve: 0.,
            subsurface_color: [0.8; 3],
            subsurface_amount: 0.,
            subsurface_distance: 0.005,
            luminous_color: [1.; 3],
            luminous_intensity: 0.,
            bump_amplitude: 0.005,
            displacement_distance: 0.02,
            smoothing: if m.smoothing { 1. } else { 0. },
            smoothing_angle: 40.,
            double_sided: false,
            more: MaterialMore::default(),
            openpbr: OpenPbrChannels::default(),
        }
    }
}

impl MaterialChannels {
    /// The starting values before Tier 1 G-03 (version 14 and earlier),
    /// Specular already converted to an amount. Older files that never
    /// changed them keep rendering as the studio clay.
    pub fn before_tier1() -> Self {
        Self {
            diffuse_color: [0.8; 3],
            specular_amount: crate::material::specular_amount_for_reflectance(0.04),
            fresnel: 0.,
            refractive_index: 1.5,
            subsurface_color: [1.; 3],
            subsurface_distance: 0.01,
            openpbr: OpenPbrChannels::legacy(),
            ..Self::default()
        }
    }
}

fn full() -> f64 {
    1.
}

fn yes() -> bool {
    true
}

/// One editable channel, for the Properties panel and validation.
pub enum Channel<'a> {
    /// 0 to 1, shown as percent.
    Percent(&'a mut f64),
    /// A fraction shown as percent, in its own range (e.g. Brightness may
    /// go past 100 %).
    PercentIn(&'a mut f64, f64, f64),
    Color(&'a mut [f64; 3]),
    /// Metres, 0 or more.
    Distance(&'a mut f64),
    /// Degrees, 0 to 180.
    Angle(&'a mut f64),
    /// A plain number in a range.
    Number(&'a mut f64, f64, f64),
    Bool(&'a mut bool),
}
impl Channel<'_> {
    pub(crate) fn valid(&self) -> bool {
        let unit = |v: f64| v.is_finite() && (0.0..=1.0).contains(&v);
        match self {
            Channel::Percent(v) => unit(**v),
            Channel::PercentIn(v, lo, hi) => v.is_finite() && (*lo..=*hi).contains(*v),
            Channel::Color(c) => c.iter().all(|&v| unit(v)),
            Channel::Distance(v) => v.is_finite() && (0.0..=1e6).contains(*v),
            Channel::Angle(v) => v.is_finite() && (0.0..=180.0).contains(*v),
            Channel::Number(v, lo, hi) => v.is_finite() && (*lo..=*hi).contains(*v),
            Channel::Bool(_) => true,
        }
    }
    /// Brings an out-of-range value into range (NaN to the low end), for
    /// importers; whether it changed.
    pub(crate) fn clamp_into_range(&mut self) -> bool {
        if self.valid() {
            return false;
        }
        let fix = |v: &mut f64, lo: f64, hi: f64| {
            *v = if v.is_nan() { lo } else { v.clamp(lo, hi) };
        };
        match self {
            Channel::Percent(v) => fix(v, 0., 1.),
            Channel::PercentIn(v, lo, hi) => fix(v, *lo, *hi),
            Channel::Color(c) => c.iter_mut().for_each(|v| fix(v, 0., 1.)),
            Channel::Distance(v) => fix(v, 0., 1e6),
            Channel::Angle(v) => fix(v, 0., 180.),
            Channel::Number(v, lo, hi) => fix(v, *lo, *hi),
            Channel::Bool(_) => {}
        }
        true
    }
}

impl MaterialChannels {
    /// Every channel with its panel name, in panel order.
    pub fn channels(&mut self) -> Vec<(&'static str, Channel<'_>)> {
        use Channel::*;
        vec![
            ("GL Display", Bool(&mut self.gl_display)),
            ("Diffuse Color", Color(&mut self.diffuse_color)),
            ("Diffuse Amount", Percent(&mut self.diffuse_amount)),
            ("Diffuse Roughness", Percent(&mut self.diffuse_roughness)),
            ("Specular Color", Color(&mut self.specular_color)),
            ("Specular Amount", Percent(&mut self.specular_amount)),
            ("Specular Fresnel", Percent(&mut self.fresnel)),
            ("Roughness", Percent(&mut self.roughness)),
            ("Anisotropy", Percent(&mut self.anisotropy)),
            ("Match Specular", Bool(&mut self.match_specular)),
            ("Reflection Color", Color(&mut self.reflection_color)),
            ("Reflection Amount", Percent(&mut self.reflection_amount)),
            ("Reflection Fresnel", Percent(&mut self.reflection_fresnel)),
            ("Clearcoat Amount", Percent(&mut self.clearcoat_amount)),
            (
                "Clearcoat Roughness",
                Percent(&mut self.clearcoat_roughness),
            ),
            ("Clearcoat Bump", Percent(&mut self.clearcoat_bump)),
            ("Coat Color", Color(&mut self.openpbr.coat_color)),
            ("Coat IOR", Number(&mut self.openpbr.coat_ior, 1., 10.)),
            ("Coat Darkening", Percent(&mut self.openpbr.coat_darkening)),
            (
                "Coat Anisotropy",
                Percent(&mut self.openpbr.coat_roughness_anisotropy),
            ),
            ("Metallic", Percent(&mut self.metallic)),
            ("Sheen", Percent(&mut self.sheen)),
            ("Sheen Tint", Percent(&mut self.sheen_tint)),
            ("Sheen Color", Color(&mut self.openpbr.fuzz_color)),
            ("Sheen Roughness", Percent(&mut self.openpbr.fuzz_roughness)),
            ("Specular Tint", Percent(&mut self.specular_tint)),
            ("Flatness", Percent(&mut self.flatness)),
            ("Thin Film", Percent(&mut self.openpbr.thin_film_weight)),
            (
                "Thin Film Thickness",
                Number(&mut self.openpbr.thin_film_thickness, 0., 100.),
            ),
            (
                "Thin Film IOR",
                Number(&mut self.openpbr.thin_film_ior, 1., 10.),
            ),
            ("Transparent Color", Color(&mut self.transparent_color)),
            ("Transparent Amount", Percent(&mut self.transparent_amount)),
            (
                "Refractive Index",
                Number(&mut self.refractive_index, 1., 10.),
            ),
            (
                "Refraction Roughness",
                Percent(&mut self.refraction_roughness),
            ),
            (
                "Absorption Distance",
                Distance(&mut self.absorption_distance),
            ),
            (
                "Transmission Scatter",
                Color(&mut self.openpbr.transmission_scatter),
            ),
            (
                "Scatter Anisotropy",
                Number(&mut self.openpbr.transmission_scatter_anisotropy, -1., 1.),
            ),
            ("Thin Walled", Bool(&mut self.openpbr.thin_walled)),
            ("Dissolve", Percent(&mut self.dissolve)),
            ("Subsurface Color", Color(&mut self.subsurface_color)),
            ("Subsurface Amount", Percent(&mut self.subsurface_amount)),
            (
                "Subsurface Distance",
                Distance(&mut self.subsurface_distance),
            ),
            (
                "Albedo from Diffuse",
                Bool(&mut self.openpbr.subsurface_uses_diffuse),
            ),
            (
                "Subsurface Albedo",
                Color(&mut self.openpbr.subsurface_albedo),
            ),
            ("Luminous Color", Color(&mut self.luminous_color)),
            (
                "Luminous Intensity",
                Number(&mut self.luminous_intensity, 0., 1e6),
            ),
            ("Bump Amplitude", Distance(&mut self.bump_amplitude)),
            (
                "Displacement Distance",
                Distance(&mut self.displacement_distance),
            ),
            ("Smoothing", Percent(&mut self.smoothing)),
            ("Smoothing Angle", Angle(&mut self.smoothing_angle)),
            ("Double Sided", Bool(&mut self.double_sided)),
            (
                "Use Refractive Index",
                Bool(&mut self.more.use_refractive_index),
            ),
            ("Exit Color", Color(&mut self.more.exit_color)),
            ("Dispersion", Percent(&mut self.more.dispersion)),
            (
                "Abbe Number",
                Number(&mut self.openpbr.dispersion_abbe_number, 1., 1000.),
            ),
            (
                "Subsurface Depth",
                Number(&mut self.more.subsurface_depth, 0., 1e3),
            ),
            ("Subsurface Phase", Percent(&mut self.more.subsurface_phase)),
            (
                "Rounded Edge Width",
                Distance(&mut self.more.rounded_edge_width),
            ),
            (
                "Rounded Edge Angle",
                Angle(&mut self.more.rounded_edge_angle),
            ),
            (
                "Round Same Surface Only",
                Bool(&mut self.more.round_same_surface_only),
            ),
            ("Clip Enable", Bool(&mut self.more.clip_enable)),
            ("Matte", Bool(&mut self.more.matte)),
            ("Matte Color", Color(&mut self.more.matte_color)),
            ("Clip Value", Percent(&mut self.more.clip_value)),
            ("Importance", PercentIn(&mut self.more.importance, 0., 100.)),
            (
                "Reflection Rays",
                Number(&mut self.more.reflection_rays, 1., 1e4),
            ),
            (
                "Refraction Rays",
                Number(&mut self.more.refraction_rays, 1., 1e4),
            ),
            (
                "Subsurface Samples",
                Number(&mut self.more.subsurface_samples, 1., 1e4),
            ),
            ("Blurry Reflection", Bool(&mut self.more.blurry_reflection)),
            ("Same Surface", Bool(&mut self.more.same_surface)),
            ("GL Color Override", Bool(&mut self.more.gl_color_override)),
            ("GL Color", Color(&mut self.more.gl_color)),
            (
                "Volume Scattering",
                Number(&mut self.more.volume_scatter, 0., 1e6),
            ),
            (
                "Volume Absorption",
                Number(&mut self.more.volume_absorb, 0., 1e6),
            ),
            (
                "Volume Density",
                Number(&mut self.more.volume_density, 0., 1e6),
            ),
            ("Volume Level", Number(&mut self.more.volume_level, 0., 1e6)),
            (
                "Volume Luminous",
                Number(&mut self.more.volume_luminous, 0., 1e6),
            ),
        ]
    }
    /// Copy the settings the material table has (material.rs).
    pub fn copy_from(&mut self, m: &crate::Material) {
        self.diffuse_color = m.color;
        self.diffuse_amount = m.diffuse;
        self.specular_amount = m.specular;
        self.smoothing = if m.smoothing { 1. } else { 0. };
    }
}

labelled_enum! {
    /// Shader Fog Type (shader item §8).
    FogType {
        None => "None",
        Linear => "Linear",
        Exponential => "Exponential",
        Layered => "Layered",
        Underwater => "Underwater",
    }
}

labelled_enum! {
    /// Shader Indirect Illum Type (shader item §1). Stored only: Cycles
    /// always path traces. Only the starting value is specified, so it is
    /// the one entry (provisional, SR-Q01).
    IndirectIllumType {
        IrradianceCaching => "Irradiance Caching",
    }
}

/// Shader channels (§6.4 and shader item v1, 2026-11-07). The fields up
/// to `alpha_value` are the first slice's; the rest live in `more` so
/// files without them read, and a shader that leaves them at their
/// starting values saves as before.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShaderChannels {
    pub effect: ShaderEffect,
    pub gl_display: bool,
    pub cast_shadows: bool,
    pub receive_shadows: bool,
    pub visible_to_camera: bool,
    pub visible_to_indirect: bool,
    pub visible_to_reflection: bool,
    pub visible_to_refraction: bool,
    pub alpha_type: AlphaType,
    pub alpha_value: f64,
    #[serde(default, skip_serializing_if = "ShaderMore::is_default")]
    pub more: ShaderMore,
}
impl Default for ShaderChannels {
    fn default() -> Self {
        Self {
            effect: ShaderEffect::FullShading,
            gl_display: true,
            cast_shadows: true,
            receive_shadows: true,
            visible_to_camera: true,
            visible_to_indirect: true,
            visible_to_reflection: true,
            visible_to_refraction: true,
            alpha_type: AlphaType::Opacity,
            alpha_value: 1.,
            more: ShaderMore::default(),
        }
    }
}

/// The Shader settings added by the shader item spec v1 (§1), with their
/// starting values. Fractions are 0 to 1 (shown as percent), distances in
/// metres.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShaderMore {
    /// The five control switches (§3): off takes that section from the
    /// next applicable shader below (SH-1).
    pub compute_shading: bool,
    pub control_quality: bool,
    pub control_visibility: bool,
    pub control_light_linking: bool,
    pub control_fog: bool,
    /// Stored only.
    pub shading_rate: f64,
    /// §4: scales light arriving straight from lights.
    pub direct_multiplier: f64,
    /// §4: bounced light. Stored only (no per-surface Cycles control).
    pub indirect_multiplier: f64,
    /// Stored only.
    pub incoming_indirect_saturation: f64,
    pub outgoing_indirect_saturation: f64,
    pub indirect_type: IndirectIllumType,
    /// Stored only until the Occlusion texture and AO output exist.
    pub visible_to_occlusion: bool,
    /// §7: an item group of lights; `None` = no linking.
    pub light_group: Option<u64>,
    pub link_mode: crate::camera_light::LinkMode,
    /// §8.
    pub fog_type: FogType,
    pub fog_use_environment: bool,
    pub fog_color: [f64; 3],
    pub fog_start: f64,
    pub fog_end: f64,
    pub fog_density: f64,
}
impl Default for ShaderMore {
    fn default() -> Self {
        Self {
            compute_shading: true,
            control_quality: true,
            control_visibility: true,
            control_light_linking: true,
            control_fog: true,
            shading_rate: 1.,
            direct_multiplier: 1.,
            indirect_multiplier: 1.,
            incoming_indirect_saturation: 1.,
            outgoing_indirect_saturation: 1.,
            indirect_type: IndirectIllumType::IrradianceCaching,
            visible_to_occlusion: true,
            light_group: None,
            link_mode: crate::camera_light::LinkMode::Exclude,
            fog_type: FogType::None,
            fog_use_environment: false,
            fog_color: [0.5; 3],
            fog_start: 0.,
            fog_end: 10.,
            fog_density: 0.1,
        }
    }
}
impl ShaderMore {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl ShaderChannels {
    /// Every number and switch with its panel name, by panel section (the
    /// menus are drawn by the panel).
    pub fn sections(&mut self) -> Vec<(&'static str, Vec<(&'static str, Channel<'_>)>)> {
        use Channel::*;
        let m = &mut self.more;
        vec![
            (
                "Shading",
                vec![
                    ("GL Display", Bool(&mut self.gl_display)),
                    ("Compute Shading", Bool(&mut m.compute_shading)),
                ],
            ),
            (
                "Quality",
                vec![
                    ("Control Quality", Bool(&mut m.control_quality)),
                    ("Shading Rate", Number(&mut m.shading_rate, 0.01, 100.)),
                    (
                        "Direct Illum Multiplier",
                        PercentIn(&mut m.direct_multiplier, 0., 100.),
                    ),
                    (
                        "Indirect Illum Multiplier",
                        PercentIn(&mut m.indirect_multiplier, 0., 100.),
                    ),
                    (
                        "Incoming Indirect Saturation",
                        PercentIn(&mut m.incoming_indirect_saturation, 0., 100.),
                    ),
                    (
                        "Outgoing Indirect Saturation",
                        PercentIn(&mut m.outgoing_indirect_saturation, 0., 100.),
                    ),
                ],
            ),
            (
                "Visibility",
                vec![
                    ("Control Visibility", Bool(&mut m.control_visibility)),
                    ("Cast Shadows", Bool(&mut self.cast_shadows)),
                    ("Receive Shadows", Bool(&mut self.receive_shadows)),
                    ("Visible to Camera", Bool(&mut self.visible_to_camera)),
                    (
                        "Visible to Indirect Rays",
                        Bool(&mut self.visible_to_indirect),
                    ),
                    (
                        "Visible to Reflection Rays",
                        Bool(&mut self.visible_to_reflection),
                    ),
                    (
                        "Visible to Refraction Rays",
                        Bool(&mut self.visible_to_refraction),
                    ),
                    (
                        "Visible to Occlusion Rays",
                        Bool(&mut m.visible_to_occlusion),
                    ),
                    ("Alpha Value", Percent(&mut self.alpha_value)),
                ],
            ),
            (
                "Light Linking",
                vec![("Control Light Linking", Bool(&mut m.control_light_linking))],
            ),
            (
                "Fog",
                vec![
                    ("Control Fog", Bool(&mut m.control_fog)),
                    ("Use Environment Color", Bool(&mut m.fog_use_environment)),
                    ("Fog Color", Color(&mut m.fog_color)),
                    ("Fog Start Distance", Distance(&mut m.fog_start)),
                    ("Fog End Distance", Distance(&mut m.fog_end)),
                    ("Fog Density", PercentIn(&mut m.fog_density, 0., 100.)),
                ],
            ),
        ]
    }
    pub fn channels(&mut self) -> Vec<(&'static str, Channel<'_>)> {
        self.sections().into_iter().flat_map(|(_, c)| c).collect()
    }

    /// This shader laid over the one below it (SH-1): each section whose
    /// control switch is off comes from `below` instead. GL Display has no
    /// switch and is always this shader's.
    pub fn over(&self, below: &ShaderChannels) -> ShaderChannels {
        let mut out = self.clone();
        let m = &self.more;
        if !m.compute_shading {
            out.effect = below.effect;
        }
        if !m.control_quality {
            out.more.shading_rate = below.more.shading_rate;
            out.more.direct_multiplier = below.more.direct_multiplier;
            out.more.indirect_multiplier = below.more.indirect_multiplier;
            out.more.incoming_indirect_saturation = below.more.incoming_indirect_saturation;
            out.more.outgoing_indirect_saturation = below.more.outgoing_indirect_saturation;
            out.more.indirect_type = below.more.indirect_type;
        }
        if !m.control_visibility {
            out.cast_shadows = below.cast_shadows;
            out.receive_shadows = below.receive_shadows;
            out.visible_to_camera = below.visible_to_camera;
            out.visible_to_indirect = below.visible_to_indirect;
            out.visible_to_reflection = below.visible_to_reflection;
            out.visible_to_refraction = below.visible_to_refraction;
            out.more.visible_to_occlusion = below.more.visible_to_occlusion;
            out.alpha_type = below.alpha_type;
            out.alpha_value = below.alpha_value;
        }
        if !m.control_light_linking {
            out.more.light_group = below.more.light_group;
            out.more.link_mode = below.more.link_mode;
        }
        if !m.control_fog {
            out.more.fog_type = below.more.fog_type;
            out.more.fog_use_environment = below.more.fog_use_environment;
            out.more.fog_color = below.more.fog_color;
            out.more.fog_start = below.more.fog_start;
            out.more.fog_end = below.more.fog_end;
            out.more.fog_density = below.more.fog_density;
        }
        out
    }

    /// The fog blend factor at `d` metres from the camera and `height`
    /// metres above Y 0 (§8, SH-4, SH-5): 0 keeps the surface, 1 is all
    /// fog colour.
    pub fn fog_factor(&self, d: f64, height: f64) -> f64 {
        let m = &self.more;
        let exponential = |density: f64| 1. - (-density * d.max(0.)).exp();
        match m.fog_type {
            FogType::None => 0.,
            FogType::Linear => {
                let span = m.fog_end - m.fog_start;
                if span <= 0. {
                    if d >= m.fog_end { 1. } else { 0. }
                } else {
                    ((d - m.fog_start) / span).clamp(0., 1.)
                }
            }
            FogType::Exponential | FogType::Underwater => exponential(m.fog_density),
            FogType::Layered => exponential(m.fog_density * (-height.max(0.)).exp()),
        }
    }
}

labelled_enum! {
    /// Image Map Swizzling (Tier 1 G-05): which image channels make the
    /// layer's colour. RGBA is "off".
    Swizzle {
        Rgba => "RGBA",
        Rgb => "RGB",
        Alpha => "Alpha",
        Red => "Red",
        Green => "Green",
        Blue => "Blue",
    }
}

labelled_enum! {
    /// Image Map Alpha (G-05): use the image's alpha as coverage, ignore it,
    /// or use only the alpha, as the layer's value. Packed modes apply
    /// coverage only to the Red, Green and Blue component swizzles.
    ImageAlpha {
        Use => "Use",
        Ignore => "Ignore",
        AlphaOnly => "Alpha Only",
        PackedLinear => "RGB Channel (Linear Alpha)",
        PackedSrgb => "RGB Channel (sRGB Alpha)",
    }
}

labelled_enum! {
    /// Image Map Filtering (G-05), Cycles' image interpolation.
    Filtering {
        Nearest => "Nearest",
        Bilinear => "Bilinear",
        Bicubic => "Bicubic",
    }
}
