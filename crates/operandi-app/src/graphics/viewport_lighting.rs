//! Direct lights for the resident Advanced viewport.
use crate::view::advanced_view::Lighting;
use glam::{DMat4, DVec3, Vec3};
use operandi_core::Scene;
use operandi_core::camera_light::{AreaShape, LightFalloff, LightKind, LightSettings, ShadowType};

/// WGSL light record: position/type, facing/falloff, radiance/cone,
/// emitter half axes/cone or shape, and diffuse/specular/shadow indices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Light {
    pub rows: [[f32; 4]; 6],
    pub casts: bool,
}

impl Light {
    pub(super) fn kind(self) -> Kind {
        match self.rows[0][3] as u32 {
            0 => Kind::Directional,
            2 => Kind::Spot,
            _ => Kind::Local,
        }
    }

    pub(super) fn origin(self) -> Vec3 {
        Vec3::from_array(self.rows[0][..3].try_into().unwrap())
    }

    pub(super) fn facing(self) -> Vec3 {
        Vec3::from_array(self.rows[1][..3].try_into().unwrap())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Directional,
    Local,
    Spot,
}

fn row(v: Vec3, extra: f32) -> [f32; 4] {
    [v.x, v.y, v.z, extra]
}

fn headlight(toward: Vec3, casts: bool) -> Light {
    let strength = crate::display_shading::advanced_key();
    Light {
        rows: [
            [0.; 4],
            row(-toward, 0.),
            [strength, strength, strength, 0.],
            [0.; 4],
            [0.; 4],
            [1., 1., 0., 0.],
        ],
        casts,
    }
}

fn scene_light(light: &LightSettings, world: DMat4) -> Option<Light> {
    let kind = match light.kind {
        LightKind::Directional => 0.,
        LightKind::Point | LightKind::Mesh | LightKind::Photometric => 1.,
        LightKind::Spot => 2.,
        LightKind::Area => 3.,
        LightKind::Cylinder => 4.,
        LightKind::Dome | LightKind::Portal => return None,
    };
    let origin = world.transform_point3(DVec3::ZERO).as_vec3();
    let facing = world
        .transform_vector3(-DVec3::Z)
        .as_vec3()
        .normalize_or_zero();
    if !origin.is_finite()
        || (facing == Vec3::ZERO
            && matches!(
                light.kind,
                LightKind::Directional | LightKind::Spot | LightKind::Area
            ))
    {
        return None;
    }
    let falloff = match light.falloff {
        LightFalloff::None => 0.,
        LightFalloff::InverseDistance => 1.,
        LightFalloff::InverseDistanceSquared => 2.,
    };
    // The two half-axes the shader reads: Area is Width along X and Height
    // along Y; a Cylinder's tube runs along Z with its diameter along Y.
    let (width, height) = match light.kind {
        LightKind::Area => (light.width, light.height),
        LightKind::Cylinder => (light.length, 2. * light.radius),
        _ => (0., 0.),
    };
    let length_axis = if light.kind == LightKind::Cylinder {
        DVec3::Z
    } else {
        DVec3::X
    };
    let half_axis = |axis: DVec3, size: f64| world.transform_vector3(axis * (size * 0.5)).as_vec3();
    let half_cone = light.cone_angle * 0.5;
    let outer = half_cone.cos() as f32;
    let inner = light.spot_full_angle().cos() as f32;
    // Scene lights use linear intensity and the stored linear light colour.
    let energy = light.intensity * (1. - light.dissolve);
    let radiance = Vec3::from_array(light.color.map(|c| (c * energy) as f32));
    (radiance.max_element() > 0. && radiance.is_finite()).then_some(Light {
        rows: [
            row(origin, kind),
            row(facing, falloff),
            row(radiance, outer),
            row(half_axis(length_axis, width), inner),
            row(
                half_axis(DVec3::Y, height),
                if light.shape == AreaShape::Elliptical {
                    1.
                } else {
                    0.
                },
            ),
            [
                light.affect_diffuse as f32,
                light.affect_specular as f32,
                0.,
                0.,
            ],
        ],
        casts: light.shadow != ShadowType::None,
    })
}

/// Legacy layouts use scene lighting with a headlight fallback. Explicit
/// source settings make the scene, built-in light and IBL independent.
#[cfg(test)]
pub(crate) fn lights(
    scene: &Scene,
    source: Option<Lighting>,
    legacy_scene: bool,
    head: Vec3,
) -> Vec<Light> {
    lights_with_scene(source, legacy_scene, head, || scene_lights(scene))
}

pub(crate) fn scene_lights(scene: &Scene) -> Vec<Light> {
    scene
        .items
        .iter()
        .filter_map(|item| {
            let light = item.light.as_ref()?;
            if !light.renders(scene.shows(item)) {
                return None;
            }
            scene_light(light, scene.world_matrix(item.id).ok()?)
        })
        .collect()
}

pub(crate) fn lights_with_scene(
    source: Option<Lighting>,
    legacy_scene: bool,
    head: Vec3,
    scene: impl FnOnce() -> Vec<Light>,
) -> Vec<Light> {
    let mut lights = if source.map_or(legacy_scene, Lighting::scene) {
        scene()
    } else {
        Vec::new()
    };
    let builtin = match source {
        Some(Lighting::DefaultViewport | Lighting::DefaultEnvironment) => true,
        Some(_) => false,
        None => lights.is_empty(),
    };
    if builtin {
        lights.push(headlight(head, lights.is_empty()));
    }
    lights
}
