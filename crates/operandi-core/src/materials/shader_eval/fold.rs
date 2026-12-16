//! Folding the shader tree, bottom to top, into one value per channel.
use super::*;

/// The folded channels plus the shader that won (§8).
#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    pub channels: Vec<Expr>,
    pub shader: ShaderChannels,
    /// An enabled Curvature occlusion layer reaches this polygon context.
    pub viewport_curvature: bool,
    /// A Layer Mask sitting directly under the winning Shader (§8 item 4):
    /// it masks the whole surface.
    pub shader_mask: Option<Expr>,
    /// The topmost applied Material's settings that aren't channels
    /// (provisional: a material layer's shading model and Match Specular
    /// replace the ones below it, whatever its opacity).
    pub shading_model: ShadingModel,
    pub match_specular: bool,
    /// The topmost applied Material's Use Refractive Index (group extras §3).
    pub use_refractive_index: bool,
    /// The topmost applied Material's Thin Walled and Subsurface Uses
    /// Diffuse Color (OpenPBR switches, native v41).
    pub thin_walled: bool,
    pub subsurface_uses_diffuse: bool,
    /// The enclosing groups' Scale factors while folding (group extras
    /// §1), in [`ScaleOf`] order; 1 outside any scaled group. Only the UV
    /// and Size factors are read (texture placement); the distances are
    /// scaled on the group's result.
    pub scale: [f64; 6],
    /// The Node Material reaching this context (NM-11), if any.
    pub node: Option<NodeUse>,
}

/// A Node Material over the folded surface (NM-11..13, NM-31): the
/// renderer mixes the graph's surface over the principled one by
/// `coverage`.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeUse {
    /// The Node Material layer.
    pub layer: NodeId,
    /// Its graph (`ShaderTree::node_graphs`).
    pub graph: u64,
    /// Opacity × the masks and groups around it (NM-12).
    pub coverage: Expr,
    /// Exposed input values: the layer's overrides, else the graph's
    /// defaults (NM-04).
    pub values: std::collections::BTreeMap<String, Vec<f64>>,
    /// Exposed inputs texture layers above drive (NM-13), by name.
    pub drivers: Vec<(String, Expr)>,
}
impl NodeUse {
    pub fn driver(&self, name: &str) -> Option<&Expr> {
        self.drivers.iter().find(|(n, _)| n == name).map(|(_, e)| e)
    }
}

/// What a group's Scale resizes, as indices into `Surface::scale`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScaleOf {
    Uv,
    Size,
    BumpAmplitude,
    AbsorptionDistance,
    DisplacementDistance,
    SubsurfaceDistance,
}
impl Surface {
    pub fn get(&self, ch: Ch) -> &Expr {
        &self.channels[ch as usize]
    }
    fn start() -> Self {
        let m = MaterialChannels::default();
        Self {
            channels: Ch::ALL
                .iter()
                .map(|c| Expr::Const(material_value(&m, *c)))
                .collect(),
            shader: ShaderChannels::default(),
            viewport_curvature: false,
            shader_mask: None,
            shading_model: m.shading_model,
            match_specular: m.match_specular,
            use_refractive_index: m.more.use_refractive_index,
            thin_walled: m.openpbr.thin_walled,
            subsurface_uses_diffuse: m.openpbr.subsurface_uses_diffuse,
            scale: [1.; 6],
            node: None,
        }
    }
}

pub(crate) fn mask_matches(mask: &GroupMask, ctx: &Context) -> bool {
    if mask.scope == Scope::Fur {
        return false;
    }
    let item = match mask.item {
        ItemMask::All => true,
        ItemMask::Item(id) => id == ctx.item,
        ItemMask::ItemGroup(id) => id == ctx.item || ctx.ancestors.contains(&id),
    };
    let tag = match &mask.tag {
        TagMask::All => true,
        TagMask::None => false,
        TagMask::Name(name) => match mask.tag_type {
            TagType::Material => {
                name == ctx.material
                    || (crate::material::is_default_name(name)
                        && crate::material::is_default_name(ctx.material))
            }
            TagType::Part => ctx.part.unwrap_or(crate::material::DEFAULT_MATERIAL) == name,
            // A polygon may be in any number of sets; each group tests its
            // own (G-01).
            TagType::SelectionSet => ctx.sets.contains(&name.as_str()),
        },
    };
    item && tag
}

/// A texture's value and alpha for a channel kind, placed by its locator.
/// One texture layer's fold, kept for a Process layer directly above.
struct Folded {
    ch: Ch,
    below: Expr,
    value: Expr,
    coverage: Expr,
    blend: BlendMode,
}

/// What a Gradient may read from the layers below it (GQ-3): the folded
/// surface so far and the channel of the layer's own effect, if any.
#[derive(Clone, Copy)]
struct Below<'a> {
    state: &'a Surface,
    own: Option<Ch>,
    /// The layer's settings free nodes drive (node editing, NE-03), by
    /// `node_view_settings` key.
    drives: &'a [(&'static str, Expr)],
}

impl Below<'_> {
    fn drive(&self, key: &str) -> Option<Expr> {
        self.drives
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, e)| e.clone())
    }
}

impl ShaderTree {
    /// What free nodes drive among texture layer `node`'s settings
    /// (node editing, NE-03); empty for most layers.
    fn texture_drives(&self, node: &crate::shader_tree::Node) -> Vec<(&'static str, Expr)> {
        let NodeKind::Texture(t) = &node.kind else {
            return Vec::new();
        };
        if self.node_views.is_empty() {
            return Vec::new();
        }
        crate::node_view_settings::settings(t)
            .into_iter()
            .filter_map(|(key, _, _, _)| Some((key, self.driven_setting(node.id, key)?)))
            .collect()
    }
}

/// A Gradient's input at the shading point (gradient family §1).
fn gradient_input(
    g: &crate::gradient::Gradient,
    t: &TextureLayer,
    below: Below,
    ctx: &Context,
) -> Expr {
    use crate::gradient::GradientInput as I;
    let ch = |c: Ch| below.state.get(c).clone();
    let scalar = |e: Expr| match e {
        Expr::Const(c) => Expr::scalar(c[0]),
        e => e,
    };
    match g.input {
        I::DiffuseAmount => ch(Ch::DiffuseAmount),
        I::DiffuseRoughness => ch(Ch::DiffuseRoughness),
        I::SpecularAmount => ch(Ch::SpecularAmount),
        I::SpecularFresnel => ch(Ch::Fresnel),
        I::ReflectionAmount => ch(Ch::ReflectionAmount),
        I::ReflectionFresnel => ch(Ch::ReflectionFresnel),
        I::Roughness => ch(Ch::Roughness),
        I::ClearcoatAmount => ch(Ch::ClearcoatAmount),
        I::TransparentAmount => ch(Ch::TransparentAmount),
        I::RefractionRoughness => ch(Ch::RefractionRoughness),
        I::SubsurfaceAmount => ch(Ch::SubsurfaceAmount),
        I::LuminousAmount => ch(Ch::LuminousIntensity),
        I::Dissolve => ch(Ch::Dissolve),
        I::Stencil => ch(Ch::Stencil),
        I::DriverA => ch(Ch::DriverA),
        I::DriverB => ch(Ch::DriverB),
        I::DriverC => ch(Ch::DriverC),
        I::DriverD => ch(Ch::DriverD),
        // The folded value of this layer's own channel below it; colour
        // channels by brightness (GQ-4).
        I::TextureValue => match below.own {
            Some(c) if c.is_color() => Expr::luma(ch(c)),
            Some(c) => scalar(ch(c)),
            None => Expr::scalar(0.),
        },
        I::BumpHeight => Expr::times(ch(Ch::Bump), ch(Ch::BumpAmplitude)),
        I::DisplacementHeight => Expr::times(ch(Ch::Displacement), ch(Ch::DisplacementDistance)),
        I::Incidence => Expr::Geometry(GeometryInput::Incidence),
        I::Slope => Expr::Geometry(GeometryInput::Slope),
        I::DistanceToCamera => Expr::Geometry(GeometryInput::CameraDistance),
        I::BackFacing => Expr::Geometry(GeometryInput::BackFacing),
        I::ScreenX => Expr::Geometry(GeometryInput::ScreenX),
        I::ScreenY => Expr::Geometry(GeometryInput::ScreenY),
        I::ScreenR => Expr::Geometry(GeometryInput::ScreenR),
        // Renders don't put the bump into the normal a Gradient reads, so
        // Bumpless Incident is Incidence (GR-Q10, provisional).
        I::BumplessIncident => Expr::Geometry(GeometryInput::Incidence),
        I::LocatorIncidence => Expr::LocatorIncidence(locator_origin(t, ctx)),
        // The largest of |x|, |y|, |z| in the locator's own space (its Size
        // scales it): a box-shaped distance (GR-Q10, provisional).
        I::XyzDistanceToLocator => {
            let l = t
                .locator
                .and_then(|id| ctx.locators.iter().find(|f| f.id == id))
                .map_or(
                    Expr::Locator(Box::new([1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.])),
                    |f| Expr::Locator(Box::new(rows3x4(&f.world_to_locator))),
                );
            let abs = |k: u8| {
                Expr::mix(
                    Mix::Difference,
                    Expr::scalar(1.),
                    Expr::channel(l.clone(), k),
                    Expr::scalar(0.),
                )
            };
            let max = |a, b| Expr::mix(Mix::Lighten, Expr::scalar(1.), a, b);
            max(max(abs(0), abs(1)), abs(2))
        }
        // Metres of material behind the point, up to 1 m: 1 m × the share of
        // rays fired into the surface that leave it within 1 m (GR-Q10,
        // provisional; the viewport reads 1 m).
        I::Thickness => Expr::times(
            Expr::Occlusion {
                rays: 16,
                distance: 1.,
                same_surface: true,
                inside: true,
                toward: AoToward::Normal,
            },
            Expr::scalar(1.),
        ),
        I::DistanceToLocator => Expr::DistanceTo(locator_origin(t, ctx)),
        // The UVs 0 → 1 (no repeat or rotation): the map the layer's UV Map
        // projection names, else the mesh's first map (GR-Q04). A mesh
        // without UVs reads 0, and the render notes say so.
        I::TextureU | I::TextureV => {
            let map = t
                .locator
                .and_then(|id| ctx.locators.iter().find(|f| f.id == id))
                .map(|f| &f.settings)
                .filter(|l| l.rendered_projection() == crate::shader_tree::Projection::UvMap)
                .and_then(|l| l.uv_map.clone());
            let k = if g.input == I::TextureU { 0 } else { 1 };
            Expr::channel(Expr::mesh_uv(map, [1., 1.], 0.), k)
        }
        // Stored only: a constant 0 until built (GR-Q02).
        _ => Expr::scalar(0.),
    }
}

/// A layer's locator origin in world space; the world origin without one.
fn locator_origin(t: &TextureLayer, ctx: &Context) -> [f64; 3] {
    t.locator
        .and_then(|id| ctx.locators.iter().find(|f| f.id == id))
        .map(|f| {
            f.world_to_locator
                .inverse()
                .transform_point3(glam::DVec3::ZERO)
                .to_array()
        })
        .filter(|p| p.iter().all(|v| v.is_finite()))
        .unwrap_or([0.; 3])
}

/// A Gradient's value and alpha: the Value curve for scalar effects, the
/// Color curve and its alpha for colour effects.
fn gradient_value(
    g: &crate::gradient::Gradient,
    t: &TextureLayer,
    color: bool,
    below: Below,
    ctx: &Context,
) -> (Expr, Expr) {
    // NE-03: a wired Input is the number the curves look up.
    let input = below
        .drive("texture.gradient_input")
        .map(|e| Expr::channel(e, 0))
        .unwrap_or_else(|| gradient_input(g, t, below, ctx));
    curve_value(input, &g.value, &g.color, color)
}

/// An attribute's colour or alpha.
fn attribute(name: String, alpha: bool) -> Expr {
    Expr::Attribute { name, alpha }
}

/// A Vertex Map Texture (gradient family §3): a weight through the
/// two-zone block (Invert flips the weight), or a colour map's own colour
/// with its alpha. A mesh without the map exports alpha 0: no effect.
fn vertex_map_value(
    map: &crate::vertex_map_texture::VertexMapRef,
    zones: &crate::shader_tree::TwoZone,
    color: bool,
    invert: bool,
    below: &Below,
) -> (Expr, Expr) {
    use crate::gradient::RAMP_SAMPLES;
    use crate::vertex_map_texture::{VertexMapKind, attribute_name};
    let name = attribute_name(map);
    let present = attribute(name.clone(), true);
    match map.kind {
        VertexMapKind::Color => {
            let c = attribute(name, false);
            let v = if color { c } else { Expr::luma(c) };
            let v = if invert { Expr::one_minus(v) } else { v };
            (v, present)
        }
        VertexMapKind::Weight => {
            let mut w = Expr::channel(attribute(name, false), 0);
            if invert {
                w = Expr::one_minus(w);
            }
            let stops: Vec<[f64; 4]> = (0..RAMP_SAMPLES)
                .map(|k| {
                    let (v, c, a) = zones.sample(k as f64 / (RAMP_SAMPLES - 1) as f64);
                    if color {
                        [c[0], c[1], c[2], a]
                    } else {
                        [v, v, v, a]
                    }
                })
                .collect();
            let alpha_varies = stops.iter().any(|s| s[3] != stops[0][3]);
            let stops = std::sync::Arc::new(stops);
            let ramp = |alpha: bool| Expr::Ramp {
                input: Box::new(w.clone()),
                lo: 0.,
                hi: 1.,
                stops: stops.clone(),
                alpha,
            };
            let zone_alpha = if alpha_varies {
                ramp(true)
            } else {
                Expr::scalar(stops[0][3])
            };
            let value = driven_zones(&w, zones, color, below).unwrap_or_else(|| ramp(false));
            (value, Expr::times(present, zone_alpha))
        }
    }
}

/// NE-03: a two-zone block whose zone colours or values free nodes drive
/// (a weight Vertex Map Texture, an Occlusion): the zone blend of `signal`
/// as a factor ramp, mixing the wired or own zone values. `None` with no
/// wire, so the unwired ramp stays exactly as it was. The zone values are
/// linear in the factor, so this matches the colour ramp when the wired
/// values equal the own ones.
fn driven_zones(
    signal: &Expr,
    zones: &crate::shader_tree::TwoZone,
    color: bool,
    below: &Below,
) -> Option<Expr> {
    use crate::gradient::RAMP_SAMPLES;
    let (k1, k2, own1, own2) = if color {
        (
            "texture.zone1_color",
            "texture.zone2_color",
            zones.zone1_color,
            zones.zone2_color,
        )
    } else {
        (
            "texture.zone1_value",
            "texture.zone2_value",
            [zones.zone1_value; 3],
            [zones.zone2_value; 3],
        )
    };
    let (d1, d2) = (below.drive(k1), below.drive(k2));
    if d1.is_none() && d2.is_none() {
        return None;
    }
    // The factor 0..1 between Zone 1 and Zone 2 after bias and gain.
    let factor = crate::shader_tree::TwoZone {
        zone1_value: 0.,
        zone2_value: 1.,
        ..zones.clone()
    };
    let stops: Vec<[f64; 4]> = (0..RAMP_SAMPLES)
        .map(|k| {
            let (w, _, _) = factor.sample(k as f64 / (RAMP_SAMPLES - 1) as f64);
            [w, w, w, 1.]
        })
        .collect();
    let ramp = Expr::Ramp {
        input: Box::new(signal.clone()),
        lo: 0.,
        hi: 1.,
        stops: std::sync::Arc::new(stops),
        alpha: false,
    };
    Some(Expr::mix(
        Mix::Blend,
        ramp,
        d1.unwrap_or(Expr::Const(own1)),
        d2.unwrap_or(Expr::Const(own2)),
    ))
}

/// A Variation Texture (§4): each element's random number on the curves.
fn variation_value(v: &crate::vertex_map_texture::Variation, color: bool) -> (Expr, Expr) {
    let input = match crate::vertex_map_texture::variation_attribute(v.source) {
        Some(name) => Expr::channel(attribute(name.into(), false), 0),
        // Particle: each Instancer copy's own random number (RP2-Q12).
        None if v.source == crate::vertex_map_texture::VariationSource::Particle => {
            Expr::Geometry(GeometryInput::ObjectRandom)
        }
        // Texture Particle: r = 0 (Operandi has no texture particles).
        None => Expr::scalar(0.),
    };
    curve_value(input, &v.value, &v.color, color)
}

/// `input` looked up on the Value curve (scalar effects) or the Color
/// curve and its alpha (colour effects).
fn curve_value(
    input: Expr,
    value: &crate::gradient::Curve<f64>,
    color_curve: &crate::gradient::Curve<[f64; 4]>,
    color: bool,
) -> (Expr, Expr) {
    use crate::gradient::RAMP_SAMPLES;
    let g = (value, color_curve);
    if let Some(x) = input.constant() {
        return if color {
            let c = g.1.sample(x[0]);
            (Expr::Const([c[0], c[1], c[2]]), Expr::scalar(c[3]))
        } else {
            (Expr::scalar(g.0.sample(x[0])), Expr::scalar(1.))
        };
    }
    let ramp = |stops: Vec<[f64; 4]>, lo: f64, hi: f64, alpha: bool| {
        // A curve without span is flat: no ramp.
        if hi <= lo {
            let v = stops[0];
            return if alpha {
                Expr::scalar(v[3])
            } else {
                Expr::Const([v[0], v[1], v[2]])
            };
        }
        Expr::Ramp {
            input: Box::new(input.clone()),
            lo,
            hi,
            stops: std::sync::Arc::new(stops),
            alpha,
        }
    };
    if color {
        let (lo, hi) = g.1.span().unwrap_or((0., 0.));
        let stops = g.1.table(lo, hi, RAMP_SAMPLES);
        let alpha = if stops.iter().all(|s| s[3] == stops[0][3]) {
            Expr::scalar(stops[0][3])
        } else {
            ramp(stops.clone(), lo, hi, true)
        };
        (ramp(stops, lo, hi, false), alpha)
    } else {
        let (lo, hi) = g.0.span().unwrap_or((0., 0.));
        let stops =
            g.0.table(lo, hi, RAMP_SAMPLES)
                .into_iter()
                .map(|v| [v, v, v, 1.])
                .collect();
        (ramp(stops, lo, hi, false), Expr::scalar(1.))
    }
}

fn texture_value(
    t: &TextureLayer,
    color: bool,
    invert: bool,
    ctx: &Context,
    below: Below,
) -> Option<(Expr, Expr)> {
    // Group Scale (group extras §1): the layer's locator as if its Size
    // were × Scale (or, for UV Map, its repeat counts ÷ Scale).
    let scaled: Option<Vec<crate::texture_locator::LocatorFrame>> = (!t.ignore_scale_group)
        .then(|| {
            let id = t.locator?;
            let frame = ctx.locators.iter().find(|f| f.id == id)?;
            let uv = frame.settings.reads_uvs();
            let k = below.state.scale[if uv { ScaleOf::Uv } else { ScaleOf::Size } as usize];
            if k == 1. || k <= 0. || !k.is_finite() {
                return None;
            }
            let mut f = frame.clone();
            if uv {
                f.settings.repeat = f.settings.repeat.map(|r| r / k);
            } else {
                f.world_to_locator =
                    glam::DMat4::from_scale(glam::DVec3::splat(1. / k)) * f.world_to_locator;
            }
            Some(vec![f])
        })
        .flatten();
    let placement = match &scaled {
        Some(frames) => Placement::of(
            t,
            &Context {
                locators: frames,
                ..ctx.clone()
            },
        ),
        None => Placement::of(t, ctx),
    };
    let (value, alpha) = match &t.source {
        TextureSource::Gradient(g) => gradient_value(g, t, color, below, ctx),
        TextureSource::VertexMap { map: None, .. } => return None,
        // Invert is part of the weight lookup here.
        TextureSource::VertexMap {
            map: Some(map),
            zones,
        } => return Some(vertex_map_value(map, zones, color, invert, &below)),
        TextureSource::Variation(v) => variation_value(v, color),
        TextureSource::Occlusion(o) => {
            let (v, a) = o.value(color);
            let v = driven_zones(&o.signal(), &o.zones, color, &below).unwrap_or(v);
            (v, a)
        }
        // Folded with the layer below it, not as a texture of its own.
        TextureSource::Process(_) => return None,
        TextureSource::Constant { color: c, value } => {
            // Reset tiles clip a Constant too.
            let coverage = placement.image_lookups().map(|lookups| {
                weighted_sum(
                    lookups
                        .into_iter()
                        .map(|(_, _, w, reset)| (w, reset.unwrap_or(Expr::scalar(1.))))
                        .collect(),
                )
            });
            let own = Expr::Const(if color { *c } else { [*value; 3] });
            let key = if color {
                "texture.color"
            } else {
                "texture.value"
            };
            (
                below.drive(key).unwrap_or(own),
                coverage.unwrap_or(Expr::scalar(1.)),
            )
        }
        TextureSource::ImageMap {
            image: Some(id),
            settings,
        } => {
            // Solid: an image has no 3D form; the layer is transparent.
            let lookups = placement.image_lookups()?;
            let mut values = Vec::new();
            let mut alphas = Vec::new();
            for (vector, extension, weight, reset) in lookups {
                let (v, a) = image_value(
                    ImageLookup {
                        image: *id,
                        filtering: settings.filtering,
                        vector,
                        extension,
                    },
                    settings,
                    color,
                    &below,
                );
                // Reset: outside the tile the layer is fully transparent.
                let a = match reset {
                    Some(mask) => Expr::times(a, mask),
                    None => a,
                };
                values.push((weight.clone(), v));
                alphas.push((weight, a));
            }
            (weighted_sum(values), weighted_sum(alphas))
        }
        TextureSource::ImageMap { image: None, .. } => return None,
        TextureSource::Procedural(p) => {
            let raw = weighted_sum(
                placement
                    .procedural_coords()
                    .into_iter()
                    .map(|(vector, axis, weight)| {
                        (
                            weight,
                            Expr::Pattern(Box::new(PatternLookup {
                                pattern: p.pattern.clone(),
                                axis,
                                vector,
                            })),
                        )
                    })
                    .collect(),
            );
            let z = &p.zones;
            let t = if let Some((brightness, contrast)) = p.brightness_contrast() {
                // Gabor and Poisson: (t − ½)(1 + contrast) + ½ + brightness,
                // clamped (provisional, PT-Q21).
                if brightness == 0. && contrast == 0. {
                    raw
                } else {
                    let centred = Expr::plus(raw, Expr::scalar(-0.5));
                    let shaped = Expr::plus(
                        Expr::times(centred, Expr::scalar(1. + contrast)),
                        Expr::scalar(0.5 + brightness),
                    );
                    let low = Expr::mix(Mix::Lighten, Expr::scalar(1.), shaped, Expr::scalar(0.));
                    Expr::mix(Mix::Darken, Expr::scalar(1.), low, Expr::scalar(1.))
                }
            } else if z.bias == 0.5 && z.gain == 0.5 {
                raw
            } else {
                Expr::BiasGain(Box::new(raw), z.bias, z.gain)
            };
            let zone = |a: [f64; 3], b: [f64; 3]| {
                Expr::mix(Mix::Blend, t.clone(), Expr::Const(a), Expr::Const(b))
            };
            // NE-03: wired zone colours or values replace their own.
            let driven = |key: &str, own: [f64; 3]| below.drive(key).unwrap_or(Expr::Const(own));
            let mut value = if color {
                Expr::mix(
                    Mix::Blend,
                    t.clone(),
                    driven("texture.zone1_color", z.zone1_color),
                    driven("texture.zone2_color", z.zone2_color),
                )
            } else {
                Expr::mix(
                    Mix::Blend,
                    t.clone(),
                    driven("texture.zone1_value", [z.zone1_value; 3]),
                    driven("texture.zone2_value", [z.zone2_value; 3]),
                )
            };
            // Tiling doesn't apply to procedurals.
            let mut alpha = zone([z.zone1_alpha; 3], [z.zone2_alpha; 3]);
            // Per-cell variations: brightness, hue and saturation for colour
            // effects; alpha for any.
            if let Some(var) = p.variation() {
                let amounts = [var.value, var.hue, var.saturation];
                let random = || {
                    weighted_sum(
                        placement
                            .procedural_coords()
                            .into_iter()
                            .map(|(vector, axis, weight)| {
                                (
                                    weight,
                                    Expr::CellRandom(Box::new(PatternLookup {
                                        pattern: p.pattern.clone(),
                                        axis,
                                        vector,
                                    })),
                                )
                            })
                            .collect(),
                    )
                };
                if color && amounts.iter().any(|&a| a > 0.) {
                    value = Expr::HsvVary {
                        color: Box::new(value),
                        random: Box::new(random()),
                        amounts,
                    };
                }
                if var.alpha > 0. {
                    // Provisional (PT-Q15): the brightness number drives it.
                    let fade = Expr::one_minus(Expr::times(
                        Expr::scalar(var.alpha),
                        Expr::channel(random(), 0),
                    ));
                    alpha = Expr::times(alpha, fade);
                }
            }
            (value, alpha)
        }
    };
    let alpha = match locator_mask(t, ctx) {
        Some(mask) => Expr::times(alpha, mask),
        None => alpha,
    };
    let value = if invert {
        Expr::one_minus(value)
    } else {
        value
    };
    Some((value, alpha))
}

/// Decode a separately profiled coverage channel, leaving RGB alone.
/// Build ordinary shader operations so the CPU and renderer agree.
pub(crate) fn srgb_coverage(alpha: Expr) -> Expr {
    // Facing is the tree's exact >0 test on a component. Keep the
    // comparison as a tree operation so it survives MaterialX storage.
    let offset = Expr::mix(
        Mix::Subtract,
        Expr::scalar(1.),
        alpha.clone(),
        Expr::scalar(0.04045),
    );
    let upper = Expr::Facing(Box::new(offset), 0);
    let low = Expr::times(alpha.clone(), Expr::scalar(1. / 12.92));
    let scaled = Expr::times(
        Expr::plus(alpha, Expr::scalar(0.055)),
        Expr::scalar(1. / 1.055),
    );
    Expr::mix(Mix::Blend, upper, low, Expr::gamma(scaled, 2.4))
}

/// An Image Map's value and coverage after its adjustments (G-05), in
/// this order (provisional, ST-Q14): swizzle, alpha mode, per-channel
/// invert, gamma, brightness, contrast, clamp; then, for scalar effects,
/// the luminance mapped from Low (black) to High (white).
fn image_value(lookup: ImageLookup, s: &ImageSettings, color: bool, below: &Below) -> (Expr, Expr) {
    let rgb = Expr::ImageColor(Box::new(lookup.clone()));
    let image_alpha = Expr::ImageAlpha(Box::new(lookup));
    let mut c = match s.swizzle {
        Swizzle::Rgba | Swizzle::Rgb => rgb,
        Swizzle::Alpha => image_alpha.clone(),
        Swizzle::Red => Expr::channel(rgb, 0),
        Swizzle::Green => Expr::channel(rgb, 1),
        Swizzle::Blue => Expr::channel(rgb, 2),
    };
    let alpha = match s.alpha {
        // RGB swizzling leaves the image's alpha out.
        ImageAlpha::Use if s.swizzle == Swizzle::Rgb => Expr::scalar(1.),
        ImageAlpha::Use => image_alpha,
        ImageAlpha::Ignore => Expr::scalar(1.),
        ImageAlpha::PackedLinear | ImageAlpha::PackedSrgb => match s.swizzle {
            Swizzle::Red | Swizzle::Green | Swizzle::Blue => {
                if s.alpha == ImageAlpha::PackedSrgb {
                    srgb_coverage(image_alpha)
                } else {
                    image_alpha
                }
            }
            _ => Expr::scalar(1.),
        },
        // The alpha becomes the layer's value; the layer covers fully.
        ImageAlpha::AlphaOnly => {
            c = image_alpha;
            Expr::scalar(1.)
        }
    };
    let flips = [s.invert_red, s.invert_green, s.invert_blue];
    if flips.iter().all(|&f| f) {
        c = Expr::one_minus(c);
    } else if flips.iter().any(|&f| f) {
        // c + m (1 - 2c), m = 1 on the inverted channels.
        let m = Expr::Const(flips.map(|f| if f { 1. } else { 0. }));
        let away = Expr::mix(
            Mix::Subtract,
            Expr::scalar(1.),
            Expr::one_minus(c.clone()),
            c.clone(),
        );
        c = Expr::plus(c, Expr::times(m, away));
    }
    // NE-03: Gamma, Brightness and Contrast may come from free nodes.
    let gamma = below.drive("texture.gamma");
    let brightness = below.drive("texture.brightness");
    let contrast = below.drive("texture.contrast");
    // Gamma brightens above 1, as a display gamma does.
    if let Some(g) = gamma {
        use crate::shader_func::{Func, MathOp};
        let math = |op| Func::Math { op, clamp: false };
        let power = Expr::func(
            math(MathOp::Divide),
            vec![Expr::scalar(1.), Expr::channel(g, 0), Expr::scalar(0.)],
        );
        c = Expr::func(Func::Gamma, vec![c, power]);
    } else if s.gamma > 0. {
        c = Expr::gamma(c, 1. / s.gamma);
    }
    if let Some(b) = brightness {
        c = Expr::times(c, b);
    } else if s.brightness != 1. {
        c = Expr::times(c, Expr::scalar(s.brightness));
    }
    if contrast.is_some() || s.contrast != 1. {
        let k = contrast.unwrap_or(Expr::scalar(s.contrast));
        let centred = Expr::mix(Mix::Subtract, Expr::scalar(1.), c, Expr::scalar(0.5));
        c = Expr::plus(Expr::times(centred, k), Expr::scalar(0.5));
    }
    if s.clamp {
        let low = Expr::mix(Mix::Lighten, Expr::scalar(1.), c, Expr::scalar(0.));
        c = Expr::mix(Mix::Darken, Expr::scalar(1.), low, Expr::scalar(1.));
    }
    if color {
        return (c, alpha);
    }
    let mut v = Expr::luma(c);
    let low = below.drive("texture.low_value");
    let high = below.drive("texture.high_value");
    if low.is_some() || high.is_some() {
        // NE-03: black maps to the wired or own Low, white to High.
        let low = low.unwrap_or(Expr::scalar(s.low_value));
        let high = high.unwrap_or(Expr::scalar(s.high_value));
        let span = Expr::mix(Mix::Subtract, Expr::scalar(1.), high, low.clone());
        v = Expr::plus(Expr::times(v, span), low);
    } else if s.low_value != 0. || s.high_value != 1. {
        v = Expr::plus(
            Expr::times(v, Expr::scalar(s.high_value - s.low_value)),
            Expr::scalar(s.low_value),
        );
    }
    (v, alpha)
}

impl ShaderTree {
    /// Folds the whole tree for one polygon context (§8).
    pub fn evaluate(&self, ctx: &Context) -> Surface {
        let above = self.above_winning_shader(ctx);
        self.fold(None, Surface::start(), ctx, &above)
    }

    /// Fold viewport material values and resolve the Curvature layer opt-in.
    pub fn evaluate_for_viewport(&self, ctx: &Context) -> Surface {
        let above = self.above_winning_shader(ctx);
        let mut surface = self.fold(None, Surface::start(), ctx, &above);
        surface.viewport_curvature = self.nodes.iter().any(|node| {
            matches!(
                &node.kind,
                NodeKind::Texture(TextureLayer { source: TextureSource::Occlusion(o), .. })
                    if o.kind == crate::process_occlusion::OcclusionType::Curvature
            ) && !above.contains(&node.id)
                && self.curvature_layer_applies(node.id, ctx)
        });
        surface
    }

    fn curvature_layer_applies(&self, id: NodeId, ctx: &Context) -> bool {
        let mut at = Some(id);
        for _ in 0..=self.nodes.len() {
            let Some(node) = at.and_then(|id| self.get(id)) else {
                return true;
            };
            if !node.layer.enable || node.layer.opacity <= 0. {
                return false;
            }
            if let NodeKind::Group(group) = &node.kind
                && (!mask_matches(group, ctx)
                    || (group.apply_to_sub_group
                        && group.is_untagged()
                        && !self.tagged_group_inside_matches(node.id, ctx)))
            {
                return false;
            }
            at = node.parent;
        }
        false
    }

    /// Whether layer `id` reaches a polygon: every Material Group around
    /// it matches the context (Auto Size uses this).
    pub fn layer_applies(&self, id: NodeId, ctx: &Context) -> bool {
        let mut at = self.get(id).and_then(|n| n.parent);
        for _ in 0..=self.nodes.len() {
            let Some(node) = at.and_then(|a| self.get(a)) else {
                return true;
            };
            if let NodeKind::Group(g) = &node.kind
                && !mask_matches(g, ctx)
            {
                return false;
            }
            at = node.parent;
        }
        false
    }

    /// Tier 1 G-19: Material and texture layers above the topmost
    /// applicable Shader (in panel order) don't surface the polygon; only
    /// layers below it count. Masks keep working wherever they sit, and
    /// Groups/Folders still blend what they hold below the shader.
    fn above_winning_shader(&self, ctx: &Context) -> std::collections::HashSet<NodeId> {
        let rows = self.rows(&|_| false);
        // A shader applies when it and every layer around it are enabled
        // and every Material Group around it matches.
        let applies = |id: NodeId| {
            let mut at = Some(id);
            for _ in 0..=self.nodes.len() {
                let Some(node) = at.and_then(|a| self.get(a)) else {
                    return true;
                };
                if !node.layer.enable {
                    return false;
                }
                if let NodeKind::Group(g) = &node.kind
                    && !mask_matches(g, ctx)
                {
                    return false;
                }
                at = node.parent;
            }
            false
        };
        let Some(top) = rows
            .iter()
            .position(|(n, _)| matches!(n.kind, NodeKind::Shader(_)) && applies(n.id))
        else {
            return Default::default();
        };
        rows[..top]
            .iter()
            .filter(|(n, _)| match &n.kind {
                NodeKind::Material(_) | NodeKind::NodeMaterial(_) => true,
                NodeKind::Texture(t) => !matches!(
                    t.effect,
                    TextureEffect::LayerMask | TextureEffect::GroupMask
                ),
                _ => false,
            })
            .map(|(n, _)| n.id)
            .collect()
    }

    /// Folds `parent`'s children bottom to top onto `state`, leaving out
    /// the layers in `skip`.
    fn fold(
        &self,
        parent: Option<NodeId>,
        mut state: Surface,
        ctx: &Context,
        skip: &std::collections::HashSet<NodeId>,
    ) -> Surface {
        let children: Vec<_> = self.children(parent).collect();
        // A Layer Mask waiting for the layer directly above it.
        let mut pending: Option<Expr> = None;
        // The texture layer just folded, for a Process layer above it.
        let mut last: Option<Folded> = None;
        for node in children.into_iter().rev() {
            if !node.layer.enable {
                continue;
            }
            let below_layer = last.take();
            let drives = self.texture_drives(node);
            let layer = &node.layer;
            let mask = pending.take();
            if skip.contains(&node.id) {
                continue;
            }
            let coverage = |extra: Expr| {
                let c = Expr::times(Expr::scalar(layer.opacity), extra);
                match &mask {
                    Some(m) => Expr::times(c, m.clone()),
                    None => c,
                }
            };
            match &node.kind {
                NodeKind::RenderOutput(_) => {}
                // Process (process / occlusion §1): redo the texture layer
                // directly below with its value adjusted, then blend that
                // over the unadjusted result with the Process layer's own
                // mode, opacity and invert. Nothing below: nothing (PQ-3).
                NodeKind::Texture(TextureLayer {
                    source: TextureSource::Process(p),
                    effect,
                    ..
                }) => {
                    let (Some(prev), Some(ch)) = (below_layer, Ch::of_effect(*effect)) else {
                        continue;
                    };
                    if prev.ch != ch {
                        continue;
                    }
                    let adjusted = blend(prev.blend, prev.below, p.expr(prev.value), prev.coverage);
                    let adjusted = if layer.invert {
                        Expr::one_minus(adjusted)
                    } else {
                        adjusted
                    };
                    let i = ch as usize;
                    let unadjusted = std::mem::replace(&mut state.channels[i], Expr::scalar(0.));
                    state.channels[i] = blend(
                        layer.blend,
                        unadjusted,
                        adjusted,
                        coverage(Expr::scalar(1.)),
                    );
                }
                // NM-13: a texture layer driving a Node Material's exposed
                // input below it; nothing below with that input: nothing.
                NodeKind::Texture(t) if t.node_input.is_some() => {
                    let name = t.node_input.as_deref().map_or("", String::as_str);
                    let Some(kind) = state.node.as_ref().and_then(|n| {
                        self.node_graphs
                            .get(n.graph)
                            .and_then(|g| g.exposed(name))
                            .map(|e| e.value_kind())
                    }) else {
                        continue;
                    };
                    let color = kind != crate::node_graph::ValueKind::Float;
                    let below = Below {
                        state: &state,
                        own: None,
                        drives: &drives,
                    };
                    let Some((v, a)) = texture_value(t, color, layer.invert, ctx, below) else {
                        continue;
                    };
                    let cov = coverage(a);
                    let node = state.node.as_mut().expect("checked");
                    let under = node.driver(name).cloned().unwrap_or_else(|| {
                        let v = kind.fit(node.values.get(name).map_or(&[][..], |v| v));
                        if color {
                            Expr::Const([v[0], v[1], v[2]])
                        } else {
                            Expr::scalar(v[0])
                        }
                    });
                    let value = blend(layer.blend, under, v, cov);
                    node.drivers.retain(|(n, _)| n != name);
                    node.drivers.push((name.to_string(), value));
                }
                NodeKind::NodeMaterial(m) => {
                    let Some(g) = m.graph.and_then(|g| self.node_graphs.get(g)) else {
                        continue;
                    };
                    // Unknown nodes (NM-03) don't render: the layers below show.
                    if !g.unsupported().is_empty() {
                        continue;
                    }
                    // Only the topmost Node Material in a context renders
                    // (provisional, NM-Q05).
                    state.node = Some(NodeUse {
                        layer: node.id,
                        graph: g.id,
                        coverage: coverage(Expr::scalar(1.)),
                        values: g
                            .material
                            .exposed
                            .iter()
                            .map(|e| (e.name.clone(), ShaderTree::exposed_value(m, e)))
                            .collect(),
                        drivers: Vec::new(),
                    });
                }
                NodeKind::Texture(t) => match t.effect {
                    TextureEffect::LayerMask => {
                        let below = Below {
                            state: &state,
                            own: None,
                            drives: &drives,
                        };
                        if let Some((v, a)) = texture_value(t, false, layer.invert, ctx, below) {
                            // The mask's own opacity fades it toward "no mask" (Q-11).
                            let fade = Expr::times(Expr::scalar(layer.opacity), a);
                            pending = Some(Expr::mix(Mix::Blend, fade, Expr::scalar(1.), v));
                        }
                    }
                    // Folded by the enclosing group (§8 item 6).
                    TextureEffect::GroupMask => {}
                    // Cut-out effects v1: Diffuse Color from the layer's
                    // colour, as a Diffuse Color layer would fold it, and a
                    // hard cut where its alpha is below 50 % (SQ-1).
                    TextureEffect::Rgba => {
                        let below = Below {
                            state: &state,
                            own: Some(Ch::DiffuseColor),
                            drives: &drives,
                        };
                        let Some((v, a)) = texture_value(t, true, layer.invert, ctx, below) else {
                            continue;
                        };
                        let i = Ch::DiffuseColor as usize;
                        let below = std::mem::replace(&mut state.channels[i], Expr::scalar(0.));
                        state.channels[i] = blend(layer.blend, below, v, coverage(a.clone()));
                        let i = Ch::RgbaCut as usize;
                        let below = std::mem::replace(&mut state.channels[i], Expr::scalar(0.));
                        state.channels[i] = blend(
                            BlendMode::Normal,
                            below,
                            Expr::step_below(a, 0.5),
                            coverage(Expr::scalar(1.)),
                        );
                    }
                    effect => {
                        let Some(ch) = Ch::of_effect(effect) else {
                            continue;
                        };
                        let below = Below {
                            state: &state,
                            own: Some(ch),
                            drives: &drives,
                        };
                        let Some((v, a)) =
                            texture_value(t, ch.is_color(), layer.invert, ctx, below)
                        else {
                            continue;
                        };
                        let i = ch as usize;
                        let below = std::mem::replace(&mut state.channels[i], Expr::scalar(0.));
                        let cov = coverage(a);
                        last = Some(Folded {
                            ch,
                            below: below.clone(),
                            value: v.clone(),
                            coverage: cov.clone(),
                            blend: layer.blend,
                        });
                        state.channels[i] = blend(layer.blend, below, v, cov);
                    }
                },
                NodeKind::Material(m) => {
                    let c = coverage(Expr::scalar(1.));
                    for ch in Ch::ALL {
                        if ch.is_texture_only() {
                            continue;
                        }
                        let i = ch as usize;
                        let below = std::mem::replace(&mut state.channels[i], Expr::scalar(0.));
                        // NE-03: a wire from a free node drives the channel;
                        // the layer's own value stays stored.
                        let value = self
                            .driven_value(node.id, ch)
                            .unwrap_or_else(|| Expr::Const(material_value(m, ch)));
                        state.channels[i] = blend(layer.blend, below, value, c.clone());
                    }
                    state.shading_model = m.shading_model;
                    state.match_specular = m.match_specular;
                    state.use_refractive_index = m.more.use_refractive_index;
                    state.thin_walled = m.openpbr.thin_walled;
                    state.subsurface_uses_diffuse = m.openpbr.subsurface_uses_diffuse;
                }
                NodeKind::Shader(s) => {
                    // Topmost applicable shader wins (§8 item 8), section
                    // by section: a switched-off section comes from the
                    // shader below (SH-1).
                    state.shader = s.over(&state.shader);
                    state.shader_mask = mask;
                }
                NodeKind::Group(_) | NodeKind::Folder => {
                    if let NodeKind::Group(g) = &node.kind
                        && !mask_matches(g, ctx)
                    {
                        continue;
                    }
                    // Apply to Sub-Group (group extras §2): an untagged group
                    // applies only where a tagged group inside it matches.
                    if let NodeKind::Group(g) = &node.kind
                        && g.apply_to_sub_group
                        && g.is_untagged()
                        && !self.tagged_group_inside_matches(node.id, ctx)
                    {
                        continue;
                    }
                    let group_mask = self.group_mask(node.id, ctx, &state);
                    let mut start = state.clone();
                    if let NodeKind::Group(g) = &node.kind {
                        // Nested Scales multiply (XQ-2).
                        let sc = &g.scale;
                        let on = [
                            sc.uv,
                            sc.size,
                            sc.bump_amplitude,
                            sc.absorption_distance,
                            sc.displacement_distance,
                            sc.subsurface_distance,
                        ];
                        for (k, on) in on.into_iter().enumerate() {
                            if on {
                                start.scale[k] *= sc.scale;
                            }
                        }
                    }
                    let mut inner = self.fold(Some(node.id), start, ctx, skip);
                    // The material distances of the surfaces in the group
                    // (group extras §1), wherever their material sits.
                    if let NodeKind::Group(g) = &node.kind
                        && g.scale.scale != 1.
                    {
                        let sc = &g.scale;
                        for (on, ch) in [
                            (sc.bump_amplitude, Ch::BumpAmplitude),
                            (sc.absorption_distance, Ch::AbsorptionDistance),
                            (sc.displacement_distance, Ch::DisplacementDistance),
                            (sc.subsurface_distance, Ch::SubsurfaceDistance),
                        ] {
                            if on {
                                let i = ch as usize;
                                let v = std::mem::replace(&mut inner.channels[i], Expr::scalar(0.));
                                inner.channels[i] = Expr::times(v, Expr::scalar(sc.scale));
                            }
                        }
                    }
                    // The group acts as one layer over every channel (§8 item 7).
                    let c = coverage(group_mask);
                    for (i, value) in inner.channels.into_iter().enumerate() {
                        let below = std::mem::replace(&mut state.channels[i], Expr::scalar(0.));
                        state.channels[i] = blend(layer.blend, below, value, c.clone());
                    }
                    if inner.shader != state.shader || inner.shader_mask != state.shader_mask {
                        state.shader = inner.shader;
                        state.shader_mask = inner.shader_mask;
                    }
                    // A Node Material inside the group is covered by the
                    // group like any channel; drivers of one from below the
                    // group blend by it too.
                    match (inner.node, &mut state.node) {
                        (Some(mut n), Some(outer)) if n.layer == outer.layer => {
                            for (name, e) in n.drivers.drain(..) {
                                let under = outer.driver(&name).cloned();
                                let under = under.unwrap_or_else(|| {
                                    let v = outer.values.get(&name).cloned().unwrap_or_default();
                                    if v.len() >= 3 {
                                        Expr::Const([v[0], v[1], v[2]])
                                    } else {
                                        Expr::scalar(v.first().copied().unwrap_or(0.))
                                    }
                                });
                                let value = blend(BlendMode::Normal, under, e, c.clone());
                                outer.drivers.retain(|(x, _)| *x != name);
                                outer.drivers.push((name, value));
                            }
                        }
                        (Some(mut n), _) => {
                            n.coverage = Expr::times(n.coverage, c.clone());
                            state.node = Some(n);
                        }
                        (None, _) => {}
                    }
                    state.shading_model = inner.shading_model;
                    state.match_specular = inner.match_specular;
                    state.use_refractive_index = inner.use_refractive_index;
                    state.thin_walled = inner.thin_walled;
                    state.subsurface_uses_diffuse = inner.subsurface_uses_diffuse;
                }
            }
        }
        state
    }

    /// Whether a group with a tag (item or polygon tag) somewhere inside
    /// `group` matches this context.
    fn tagged_group_inside_matches(&self, group: NodeId, ctx: &Context) -> bool {
        self.nodes.iter().any(|n| {
            n.id != group
                && self.is_within(n.id, group)
                && matches!(&n.kind, NodeKind::Group(g) if !g.is_untagged() && mask_matches(g, ctx))
        })
    }

    /// A group's Group Mask layers folded with their own blend modes,
    /// starting from full coverage (§8 item 6).
    fn group_mask(&self, group: NodeId, ctx: &Context, state: &Surface) -> Expr {
        let mut m = Expr::scalar(1.);
        let masks: Vec<_> = self.children(Some(group)).collect();
        for node in masks.into_iter().rev() {
            let NodeKind::Texture(t) = &node.kind else {
                continue;
            };
            if !node.layer.enable || t.effect != TextureEffect::GroupMask {
                continue;
            }
            let drives = self.texture_drives(node);
            let below = Below {
                state,
                own: None,
                drives: &drives,
            };
            if let Some((v, a)) = texture_value(t, false, node.layer.invert, ctx, below) {
                let c = Expr::times(Expr::scalar(node.layer.opacity), a);
                m = blend(node.layer.blend, m, v, c);
            }
        }
        m
    }
}
