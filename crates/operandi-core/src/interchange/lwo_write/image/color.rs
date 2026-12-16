//! Layout 2025 can override the project RGB and alpha defaults separately.
//! Scene colour management does not live in an object. Never follow LUTs.
use super::W;
use crate::Result;
use crate::shader_eval::Expr;

#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord,
)]
pub(in crate::interchange) enum Space {
    Linear,
    Srgb,
}

#[derive(
    serde::Serialize,
    serde::Deserialize,
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
)]
pub(in crate::interchange) struct Color {
    pub rgb: Option<Space>,
    pub alpha: Option<Space>,
}

// Match the MaterialX layer builder's approximation for the inverse
// transforms. Other powers cannot safely be reinterpreted as colour spaces.
const SRGB_GAMMA: f64 = 2.2;

pub(super) fn unwrap<'a>(expr: &'a Expr, input: &str) -> Option<(&'a Expr, Color)> {
    let Expr::Gamma(inner, power) = expr else {
        return Some((expr, Color::default()));
    };
    let rgb = match input {
        "Color" if *power == 1. / SRGB_GAMMA => Space::Linear,
        "Color" | "Roughness" | "Metallic" | "Bump" if *power == SRGB_GAMMA => Space::Srgb,
        _ => return None,
    };
    let color = if matches!(**inner, Expr::ImageAlpha(_)) {
        Color {
            rgb: None,
            alpha: Some(rgb),
        }
    } else {
        Color {
            rgb: Some(rgb),
            alpha: None,
        }
    };
    Some((inner, color))
}

impl Color {
    pub(in crate::interchange) fn picture_space(
        self,
        input: &str,
        output: &str,
        path: &std::path::Path,
    ) -> &'static str {
        if input == "Color" && output == "Color" && self.rgb.is_none() && is_float(path) {
            return "lin_rec709";
        }
        self.space(input, output)
    }

    pub(in crate::interchange) fn space(self, input: &str, output: &str) -> &'static str {
        match if output == "Alpha" {
            self.alpha
        } else {
            self.rgb
        } {
            Some(Space::Srgb) => "srgb_texture",
            Some(Space::Linear) => "raw",
            None if input == "Color" => "srgb_texture",
            None => "raw",
        }
    }
}

impl Color {
    pub(in crate::interchange) fn read(rgb: Option<&[u8]>, alpha: Option<&[u8]>) -> Result<Self> {
        fn space(bytes: Option<&[u8]>) -> Result<Option<Space>> {
            match bytes {
                None => Ok(None),
                Some([0, 0, 0, 0]) => Ok(Some(Space::Linear)),
                Some([0, 0, 0, 1]) => Ok(Some(Space::Srgb)),
                _ => Err("Unsupported LWO3 clip colour profile".into()),
            }
        }
        Ok(Self {
            rgb: space(rgb)?,
            alpha: space(alpha)?,
        })
    }

    pub(super) fn write(self, clip: &mut W) {
        for (id, space) in [(b"CLRS", self.rgb), (b"CLRA", self.alpha)] {
            if let Some(value) = space {
                // No external LUT, followed by the SDK colour enum.
                clip.integer(id, u32::from(value == Space::Srgb));
            }
        }
    }
}

impl Color {
    pub(super) fn inherit(&mut self, source: Self, input: &str, output: &str, path: &str) {
        if output == "Alpha" {
            // This route never sampled RGB, including on a data socket.
            self.rgb = source.rgb;
            if self.alpha.is_none() {
                // An uncorrected alpha replaces a previous gamma edit.
                // Keep an absent override absent for an unedited picture.
                self.alpha = source.alpha.map(|_| Space::Linear);
            }
        } else {
            if self.rgb.is_none() {
                // Gamma 1 means the sampler's native file interpretation.
                // When the user removed an explicit correction, carrying
                // over the old override would reapply it on the next open.
                self.rgb = source.rgb.map(|old| match input {
                    "Normal" => old,
                    "Color" if !is_float(std::path::Path::new(path)) => Space::Srgb,
                    _ => Space::Linear,
                });
            }
            if self.alpha.is_none() || (self.alpha == Some(Space::Linear) && source.alpha.is_none())
            {
                self.alpha = source.alpha;
            }
        }
    }
}

// Alpha does not read RGB. Packed RGB can also read profiled coverage.
// Only copy an override onto a dormant field when the active users of
// that component agree. Leave competing interpretations to the clip report.
pub(in crate::interchange) fn share_profiles(routes: &mut [super::Route]) {
    for i in 0..routes.len() {
        let target = &routes[i];
        let alpha = target.output == "Alpha";
        let packed = |r: &super::Route| {
            matches!(r.output, "Red" | "Green" | "Blue") && r.pic.color.alpha.is_some()
        };
        if packed(target) {
            continue;
        }
        let mut active = routes
            .iter()
            .filter(|r| {
                r.pic.path == target.pic.path
                    && if alpha {
                        r.output != "Alpha"
                    } else {
                        r.output == "Alpha" || packed(r)
                    }
            })
            .map(|r| {
                if alpha {
                    r.pic.color.rgb
                } else {
                    r.pic.color.alpha
                }
            });
        let Some(first) = active.next() else { continue };
        if active.all(|space| space == first) {
            if alpha {
                routes[i].pic.color.rgb = first;
            } else {
                routes[i].pic.color.alpha = first;
            }
        }
    }
}

// The 2025 renderer consults the numbered CLIP before the inline
// reference. A path can only have one image-wide colour interpretation.
pub(in crate::interchange) fn write_clips(
    out: &mut W,
    pictures: std::collections::BTreeSet<(String, Color)>,
    notes: &mut std::collections::BTreeSet<String>,
) {
    let mut unique = std::collections::BTreeMap::new();
    for (path, color) in pictures {
        let previous = unique.entry(path.clone()).or_insert(color);
        // RGB and alpha have separate overrides. Keep every component
        // on which the picture's consumers still agree.
        for (label, stored, request) in [
            ("RGB", &mut previous.rgb, color.rgb),
            ("alpha", &mut previous.alpha, color.alpha),
        ] {
            if *stored != request {
                *stored = None;
                notes.insert(format!(
                    "Conflicting colour spaces for '{path}'. Using the project default for {label}"
                ));
            }
        }
    }
    for (i, (path, color)) in unique.into_iter().enumerate() {
        out.form(b"CLIP", super::clip(&path, Some(i as u32 + 1), color));
    }
}

impl Color {
    pub(in crate::interchange) fn note(
        self,
        input: &str,
        output: &str,
        path: &std::path::Path,
    ) -> Option<&'static str> {
        match (input, output, self.rgb, self.alpha) {
            ("Color", _, None, _) => Some(
                "project defaults assumed for colour pictures (sRGB for standard images, linear for HDR)",
            ),
            ("Color", _, Some(Space::Srgb), _) if is_float(path) => Some(
                "sRGB floating-point colour approximated with gamma 2.2 after filtering. MaterialX decodes sRGB before filtering",
            ),
            ("Normal", _, Some(Space::Srgb), _) => Some("sRGB normal map treated as raw data"),
            (_, "Alpha", _, Some(Space::Srgb)) => Some("sRGB alpha approximated with gamma 2.2"),
            (_, "Alpha", _, Some(Space::Linear)) => None,
            (_, "Alpha", _, None) | (_, _, None, _) => {
                Some("no clip override, assumed linear data")
            }
            ("Roughness" | "Metallic", _, Some(Space::Srgb), _) => Some(
                "the image layer applies gamma 2.2 after filtering. MaterialX decodes sRGB before filtering, so transitions can differ",
            ),
            _ => None,
        }
    }
}

pub(in crate::interchange) fn is_float(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("exr") || s.eq_ignore_ascii_case("hdr"))
}

// The file stores one interpretation per picture, not per connection.
// Newly built materials can request linear data explicitly. Retained graphs
// keep an absent override absent, leaving that choice to the source project.
pub(in crate::interchange) fn defaults(routes: &[super::Route]) -> Vec<super::Route> {
    let mut mapped = routes.to_vec();
    for route in &mut mapped {
        let float = is_float(std::path::Path::new(&route.pic.path));
        let mut rgb = std::collections::BTreeSet::new();
        let mut alpha = std::collections::BTreeSet::new();
        for read in routes.iter().filter(|r| r.pic.path == route.pic.path) {
            if read.output == "Alpha" {
                alpha.insert(read.pic.color.alpha.unwrap_or(Space::Linear));
            } else {
                if let Some(space) = read.pic.color.alpha {
                    alpha.insert(space);
                }
                let default = if read.input == "Color" && !float {
                    Space::Srgb
                } else {
                    Space::Linear
                };
                rgb.insert(read.pic.color.rgb.unwrap_or(default));
            }
        }
        // A linear colour read and an implicit data read agree. Carry
        // their common setting onto *all* uses, including alpha-only
        // consumers, so a numbered clip cannot discard the override.
        if rgb.len() <= 1 {
            route.pic.color.rgb = Some(rgb.first().copied().unwrap_or(Space::Linear));
        }
        if alpha.len() == 1 {
            route.pic.color.alpha = alpha.first().copied();
        }
    }
    mapped
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_builtin_profiles_are_supported() {
        let color = Color::read(Some(&[0, 0, 0, 0]), Some(&[0, 0, 0, 1])).unwrap();
        assert_eq!(color.space("Color", "Color"), "raw");
        assert_eq!(color.space("Roughness", "Alpha"), "srgb_texture");
        assert!(Color::read(Some(&[0, 1, 0, 0]), None).is_err());
        assert!(Color::read(Some(&[0, 0, 0, 9]), None).is_err());
        assert!(Color::read(None, Some(&[0, 0])).is_err());
    }

    #[test]
    fn disagreement_on_one_component_does_not_reset_both() {
        for rgb_differs in [true, false] {
            let common = Some(Space::Srgb);
            let pictures = [None, Some(Space::Linear), Some(Space::Srgb)]
                .map(|other| {
                    let (rgb, alpha) = if rgb_differs {
                        (other, common)
                    } else {
                        (common, other)
                    };
                    ("masks.png".into(), Color { rgb, alpha })
                })
                .into();
            let mut out = W::default();
            let mut notes = std::collections::BTreeSet::new();
            write_clips(&mut out, pictures, &mut notes);
            assert_eq!(notes.len(), 1);
            let expected = if rgb_differs {
                Color {
                    rgb: None,
                    alpha: common,
                }
            } else {
                Color {
                    rgb: common,
                    alpha: None,
                }
            };
            let mut clip = W::default();
            clip.form(b"CLIP", super::super::clip("masks.png", Some(1), expected));
            assert_eq!(out.0, clip.0);
        }
    }

    #[test]
    fn conflicting_profiles_warn_and_emit_a_single_numbered_clip() {
        let spaces = [Space::Linear, Space::Srgb];
        let pictures = spaces
            .map(|space| {
                (
                    "a.png".to_owned(),
                    Color {
                        rgb: Some(space),
                        alpha: None,
                    },
                )
            })
            .into();
        let mut out = W::default();
        let mut notes = std::collections::BTreeSet::new();
        write_clips(&mut out, pictures, &mut notes);
        assert_eq!(notes.len(), 1);
        assert_eq!(out.0.windows(4).filter(|w| *w == b"CLIP").count(), 1);
        assert!(!out.0.windows(4).any(|w| w == b"CLRS"));
    }
}
