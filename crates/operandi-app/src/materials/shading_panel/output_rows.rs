//! A Render Output's Properties rows (render outputs v1 §2), split out of
//! `properties.rs` (split when touched): each change is one undo step (a
//! drag one step).
use super::*;
use operandi_core::render_outputs::OutputSettings;

impl Operandi {
    /// A Render Output's settings on one tab, in RS-T03's ten groups split
    /// by untitled divider lines. Rows that don't apply to the Effect are
    /// hidden; rows that need another row turned on are greyed (RS-T05,
    /// UIC-117). Settings nothing renders are not shown (Jason 2026-12-12).
    pub(super) fn output_properties(&mut self, ui: &mut Ui, id: NodeId) {
        let before = self.editor.scene.shader_tree.output_settings(id);
        let mut s = before.clone();
        let effect = self.output_effect(id);
        ui.add_space(4.);
        ui.strong("Output");
        // 1: file, switches, the effect's own rows.
        output_file_rows(ui, &mut s);
        let heat_map = effect == Some(OutputEffect::ShadedAaSamples);
        let mut continuing = named_rows(ui, &mut s, GROUP_SWITCHES, heat_map);
        if effect == Some(OutputEffect::Cryptomatte) {
            continuing |= cryptomatte_rows(ui, &mut s);
        }
        if effect == Some(OutputEffect::LightPathExpressions) {
            self.lpe_rows(ui, effect, &mut s);
        }
        // 2: Denoising, which only Final Color has (the render's switch).
        if effect == Some(OutputEffect::FinalColor) {
            ui.separator();
            if self.output_denoise_row(ui) {
                return;
            }
        }
        // 3-8: image processing.
        ui.separator();
        continuing |= exposure_rows(ui, &mut s);
        for group in [
            GROUP_INPUT,
            GROUP_TONE,
            GROUP_COLOUR,
            GROUP_OUTPUT,
            GROUP_VIGNETTE,
        ] {
            ui.separator();
            if group == GROUP_TONE {
                tone_map_row(ui, &mut s);
            }
            continuing |= named_rows(ui, &mut s, group, false);
        }
        // 9: the numbers written.
        ui.separator();
        continuing |= output_data_rows(ui, effect, &mut s);
        self.commit_output(id, &before, s, continuing);
    }

    /// The output's Effect, if `id` is a Render Output.
    fn output_effect(&self, id: NodeId) -> Option<OutputEffect> {
        self.editor
            .scene
            .shader_tree
            .get(id)
            .and_then(|n| match n.kind {
                NodeKind::RenderOutput(e) => Some(e),
                _ => None,
            })
    }

    /// Final Color's Denoising. Returns true when it changed the render
    /// settings (the panel then stops for this frame).
    fn output_denoise_row(&mut self, ui: &mut Ui) -> bool {
        use operandi_core::render_outputs::Denoiser;
        // RI-Q05 (provisional RI-B03): Final Color's Denoising is the
        // render's one denoise switch, Open Image Denoise or none.
        let on = self.editor.scene.render.denoise;
        let mut d = if on { Denoiser::Oidn } else { Denoiser::None };
        crate::option_row::field_row(ui, "Denoising", |ui| {
            enum_combo(
                ui,
                "output-denoiser",
                &[Denoiser::None, Denoiser::Oidn],
                &mut d,
                |d| d.label(),
            );
        })
        .response
        .on_hover_text("Clean up the finished render's noise (every Final Color output)");
        if (d != Denoiser::None) == on {
            return false;
        }
        let mut r = self.editor.scene.render.clone();
        r.denoise = !on;
        self.run(Command::SetRenderSettings(r));
        true
    }

    /// Records the edit: `item.channel layer:<id>` for a one-setting
    /// change (UIC-164/165), core's SetOutput otherwise.
    fn commit_output(
        &mut self,
        id: NodeId,
        before: &OutputSettings,
        s: OutputSettings,
        continuing: bool,
    ) {
        if s == *before {
            return;
        }
        // Core's SetOutput is used only when it is exactly this change.
        if let Some(line) = output_edit_line(id, &before.channel_json(), &s.channel_json())
            && let Some(Ok(Some(Command::ShaderTree(ShaderTreeEdit::SetOutput {
                settings: built,
                ..
            })))) = operandi_core::command_line::command_for_line(&mut self.editor, &line)
            && *built == s
        {
            #[cfg(test)]
            crate::ui_inventory::note_command(&line);
            self.run(Command::ShaderTree(ShaderTreeEdit::SetOutput {
                node: id,
                settings: built,
                continuing,
            }));
            return;
        }
        self.run(Command::ShaderTree(ShaderTreeEdit::SetOutput {
            node: id,
            settings: Box::new(s),
            continuing,
        }));
    }
}

/// RO-Q04 v2: where a saved render puts this output, and how.
fn output_file_rows(ui: &mut Ui, s: &mut OutputSettings) {
    crate::option_row::field_row(ui, "Output Filename", |ui| {
        let response = ui
            .add(
                egui::TextEdit::singleline(&mut s.filename)
                    .hint_text("Render N (output name)")
                    .desired_width(160.),
            )
            .on_hover_text(
                "Saved with the render, relative to its folder; empty uses the render's name",
            );
        crate::numeric_tab::register(ui, &response, Some(s.filename.as_str()));
    });
    crate::option_row::field_row(ui, "Format", |ui| {
        let shown = if s.format.is_empty() {
            "(as the render)".to_owned()
        } else {
            s.format.clone()
        };
        ComboBox::from_id_salt("output-format")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut s.format, String::new(), "(as the render)");
                // OpenEXR Multilayer is the whole render, saved from
                // the render window (RO-Q17).
                for f in crate::image_viewer::SaveFormat::per_output() {
                    ui.selectable_value(&mut s.format, f.label().to_owned(), f.label());
                }
            });
    });
}

/// Cryptomatte Type and Levels (only a Cryptomatte output shows them).
/// Returns whether a drag continues.
fn cryptomatte_rows(ui: &mut Ui, s: &mut OutputSettings) -> bool {
    use operandi_core::render_outputs::CryptomatteType;
    let mut continuing = false;
    crate::option_row::field_row(ui, "Cryptomatte Type", |ui| {
        enum_combo(
            ui,
            "output-cryptomatte-type",
            CryptomatteType::ALL,
            &mut s.cryptomatte_type,
            |t| t.label(),
        );
    })
    .response
    .on_hover_text("Which ids the matte ranks: objects, materials or assets");
    crate::option_row::field_row(ui, "Cryptomatte Levels", |ui| {
        let r = ui.add(
            crate::numeric_tab::DragValue::new(&mut s.cryptomatte_levels)
                .range(2..=16)
                .speed(0.1),
        );
        continuing |= r.dragged() && !r.drag_started();
    })
    .response
    .on_hover_text("Ids ranked per pixel: 2 to 16, even numbers");
    // Cycles ranks two levels per pass: keep it even.
    s.cryptomatte_levels = (s.cryptomatte_levels.div_ceil(2) * 2).clamp(2, 16);
    continuing
}

// RS-T03's groups of plain channel rows, by `OutputSettings::channels`
// name, in the order shown.
const GROUP_SWITCHES: &[&str] = &["Antialiasing", "Image Processing"];
const GROUP_INPUT: &[&str] = &[
    "Input Black Level",
    "Input Gray Level",
    "Input White Level",
    "Clamp Colors",
    "Clamp Threshold",
];
const GROUP_TONE: &[&str] = &["Tone Map Amount"];
const GROUP_COLOUR: &[&str] = &["Hue Offset", "Saturation", "Colorization", "Target Color"];
const GROUP_OUTPUT: &[&str] = &[
    "Output Black Level",
    "Output White Level",
    "Unpremultiply Colors",
];
const GROUP_VIGNETTE: &[&str] = &["Vignette Amount"];

/// Group 5's Tone Map Type (its Amount is a channel row).
fn tone_map_row(ui: &mut Ui, s: &mut OutputSettings) {
    use operandi_core::render_outputs::ToneMap;
    crate::option_row::field_row(ui, "Tone Map Type", |ui| {
        enum_combo(ui, "output-tone-map", ToneMap::ALL, &mut s.tone_map, |t| {
            t.label()
        });
    });
}

/// Group 3: Exposure Control and the one number it uses; the other is
/// greyed (UIC-117). Returns whether a drag continues.
fn exposure_rows(ui: &mut Ui, s: &mut OutputSettings) -> bool {
    use operandi_core::render_outputs::ExposureControl;
    crate::option_row::field_row(ui, "Exposure Control", |ui| {
        enum_combo(
            ui,
            "output-exposure",
            ExposureControl::ALL,
            &mut s.exposure,
            |e| e.label(),
        );
    });
    let photographic = s.exposure == ExposureControl::Photographic;
    let mut continuing = false;
    for (name, uses) in [
        ("White Level", !photographic),
        ("Film Speed (ISO)", photographic),
    ] {
        let why = crate::unavailable::unless(uses, "Exposure Control doesn't use it");
        ui.gated_ui(why, |ui| continuing |= named_rows(ui, s, &[name], false));
    }
    continuing
}

/// Group 9: Gamma, Colorspace (greyed for data outputs), and the rows of
/// the Effects that use them: Remap Pixel Values, Maximum Depth and
/// Normalize (Depth), Occlusion Range (Ambient Occlusion), Normalize and
/// Normal Space (normals). Returns whether a drag continues.
fn output_data_rows(ui: &mut Ui, effect: Option<OutputEffect>, s: &mut OutputSettings) -> bool {
    use crate::unavailable::unless;
    use operandi_core::render_outputs::OutputColorspace;
    let crypto = effect == Some(OutputEffect::Cryptomatte);
    let heat_map = effect == Some(OutputEffect::ShadedAaSamples);
    let mut continuing = named_rows(ui, s, &["Gamma"], false);
    ui.gated_ui(
        unless(
            !crypto && !heat_map,
            if heat_map {
                "The heat map's colours are written as they are (a data output)"
            } else {
                "Cryptomatte's ids and coverage are always linear numbers"
            },
        ),
        |ui| {
            crate::option_row::field_row(ui, "Colorspace", |ui| {
                enum_combo(
                    ui,
                    "output-colorspace",
                    OutputColorspace::ALL,
                    &mut s.colorspace,
                    |c| c.label(),
                );
            })
            .response
            .on_hover_text(
                "Default: beauty outputs are sRGB in 8/16-bit files and linear in \
                 float files; data outputs are always linear. Linear or sRGB forces \
                 the numbers written and how the render window shows them.",
            );
        },
    );
    match effect {
        Some(OutputEffect::Depth) => {
            continuing |= named_rows(ui, s, &["Remap Pixel Values"], false);
            let why = unless(s.remap, "Turn on Remap Pixel Values first");
            ui.gated_ui(why, |ui| {
                // Normalize: the picture's nearest to farthest surface
                // instead of Maximum Depth.
                continuing |= named_rows(ui, s, &["Normalize"], false);
                let why = unless(!s.normalize, "Normalize sets the range from the picture");
                ui.gated_ui(why, |ui| {
                    continuing |= named_rows(ui, s, &["Maximum Depth"], false);
                });
            });
        }
        Some(OutputEffect::AmbientOcclusion) => {
            continuing |= named_rows(ui, s, &["Occlusion Range"], false);
        }
        Some(OutputEffect::ShadingNormal | OutputEffect::GeometricNormal) => {
            continuing |= named_rows(ui, s, &["Normalize"], false);
            normal_space_row(ui, s);
        }
        _ => {}
    }
    continuing
}

/// A normal output's Normal Space.
fn normal_space_row(ui: &mut Ui, s: &mut OutputSettings) {
    use operandi_core::render_outputs::NormalSpace;
    crate::option_row::field_row(ui, "Normal Space", |ui| {
        enum_combo(
            ui,
            "output-normal-space",
            NormalSpace::ALL,
            &mut s.normal_space,
            |n| n.label(),
        );
    })
    .response
    .on_hover_text(
        "World: the normal as it is. Camera: seen from the render camera. \
         Image Generation: the camera's view as the colours normal-map image \
         generators read (blue faces the camera, red left, green up)",
    );
}

/// The channel rows named in `names`, in that order. Clamp Threshold is
/// greyed while Clamp Colors is off; the heat map's Image Processing is
/// shown off and greyed (RO-Q29). Returns whether a drag continues.
fn named_rows(ui: &mut Ui, s: &mut OutputSettings, names: &[&str], heat_map: bool) -> bool {
    let clamp = s.clamp;
    let mut continuing = false;
    let mut channels = s.channels();
    for want in names {
        let Some(k) = channels.iter().position(|(name, _)| name == want) else {
            continue;
        };
        let (name, channel) = channels.swap_remove(k);
        if heat_map && name == "Image Processing" {
            let why = crate::unavailable::unless(
                false,
                "Shaded AA Samples is a diagnostic picture: it is never processed",
            );
            ui.gated_ui(why, |ui| {
                crate::option_row::check(ui, name, &mut false);
            });
            continue;
        }
        let why = crate::unavailable::unless(
            clamp || name != "Clamp Threshold",
            "Turn on Clamp Colors first",
        );
        ui.gated_ui(why, |ui| {
            if let Channel::Bool(b) = channel {
                crate::option_row::check(ui, name, b);
            } else {
                crate::option_row::field_row(ui, name, |ui| {
                    continuing |= channel_widget(ui, channel);
                });
            }
        });
    }
    continuing
}
