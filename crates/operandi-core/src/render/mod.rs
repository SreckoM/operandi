//! The `render` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

pub mod backdrop;
pub mod camera_light;
pub mod camera_light_defaults;
pub mod camera_props;
pub mod cycles_extras;
pub mod environment;
pub(crate) mod environment_channels;
pub mod global_illumination;
pub mod image_colorspace;
pub mod light_path_expressions;
pub mod locator;
pub mod locator_shape;
pub(crate) mod locator_shape_channels;
pub mod motion_blur;
pub(crate) mod motion_blur_channels;
pub mod ocio_config;
pub mod per_light_outputs;
pub mod photometry;
pub mod physical_sun;
pub mod post_effects;
pub mod render_outputs;
pub mod render_passes;
pub mod render_settings;
