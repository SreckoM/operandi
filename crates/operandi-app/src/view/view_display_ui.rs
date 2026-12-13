//! The view header's Display menu and the viewport preset dialogs
//! (view_display.rs holds the settings and their rules).
use crate::unavailable::Gate;
use crate::*;
use view_display::{Group, Include, ShowVertices, Style};

/// Save Viewport Preset… or Delete Preset…, in the shared form dialog
/// (UIC-80..99).
pub(crate) struct PresetDialog {
    save: bool,
    /// Delete: the saved presets listed when it opened.
    names: Vec<String>,
    form: form::Dialog,
}
fn save_rows() -> Vec<form::Row> {
    use form::Row;
    vec![
        Row::text("name", "Name", "")
            .fresh()
            .tip("The preset's name; an existing name is replaced"),
        Row::check("drawing", "Drawing", true).tip("Include the drawing toggles and overrides"),
        Row::check("active", "Active Meshes", true).tip("Include the active meshes' look"),
        Row::check("inactive", "Inactive Meshes", true).tip("Include the inactive meshes' look"),
    ]
}

impl Operandi {
    /// Save Viewport Preset… (the viewport menu and Viewport Properties'
    /// Presets menu).
    pub(crate) fn open_save_viewport_preset(&mut self) {
        self.preset_dialog = Some(PresetDialog {
            save: true,
            names: Vec::new(),
            form: self
                .form_dialog("Save Viewport Preset", save_rows())
                .focus("name"),
        });
    }
    /// The look the view draws an item with (its group, with the view's
    /// overrides); `None` when the view hides it.
    #[cfg(test)]
    pub(crate) fn item_look(&self, id: u64) -> Option<Group> {
        let item = self.editor.scene.item(id)?;
        let active = self.editor.scene.is_active_mesh(id);
        self.projected_looks()[usize::from(active)].filter(|_| !self.show_meshes_hides(item))
    }

    /// The projected path's inactive and active groups after the view's
    /// overrides (VP-04/05). Both paths read activeness from the document.
    pub(crate) fn projected_looks(&self) -> [Option<Group>; 2] {
        [false, true].map(|active| {
            self.display
                .group(active)
                .map(|g| self.display.effective(g, self.editor.scene.selection.mode))
        })
    }

    /// Show Meshes off: no mesh item draws (cameras, lights and backdrops
    /// have their own switches). Both drawing paths ask (#57: the
    /// graphics-card path didn't, so the switch did nothing there).
    pub(crate) fn show_meshes_hides(&self, item: &operandi_core::Item) -> bool {
        !self.display.settings.drawing.meshes
            && item.camera.is_none()
            && item.light.is_none()
            && item.backdrop.is_none()
    }

    /// An item's plain wire colour on the CPU drawing paths, as the GPU
    /// path's Look picks it (ViewDisplay::plain_wire_color), else the
    /// theme's Wireframe.
    pub(crate) fn plain_wire_as(&self, active: bool) -> Color32 {
        self.display
            .plain_wire_color(active)
            .unwrap_or_else(theme::viewport::wireframe)
    }

    /// The view's active meshes draw as Wireframe (wider wire, lasso
    /// selects through).
    pub(crate) fn wireframe_view(&self) -> bool {
        self.display.settings.active.style == Style::Wireframe
    }

    /// Display: styles (the active meshes'), toggles, then presets.
    /// Returns the Display button's rect.
    pub(crate) fn display_menu(&mut self, ui: &mut Ui) -> Rect {
        let presets = self.view_presets.all();
        // The button names this view's active-mesh style and is as wide as
        // the longest style name, so it doesn't jump when the style changes.
        let font = egui::TextStyle::Button.resolve(ui.style());
        let widest = Style::ALL
            .iter()
            .map(|s| {
                ui.fonts_mut(|f| {
                    f.layout_no_wrap(s.short_label().into(), font.clone(), Color32::WHITE)
                        .size()
                        .x
                })
            })
            .fold(0., f32::max);
        let padding = ui.spacing().button_padding.x * 2.;
        // UIC-24/25: the Display button names the selected style or renderer.
        let storm_label = crate::storm_view::available()
            .as_ref()
            .map(crate::storm_view::short_label);
        let storm_on = self.storm_on(self.drawing_view);
        let cycles = self
            .commands
            .state(self, crate::render::cycles_view::COMMAND)
            .filter(|state| state.unavailable.is_none())
            .map(|_| self.cycles_on(self.drawing_view));
        let renderer = if cycles == Some(true) {
            Some("Cycles")
        } else {
            storm_label.as_deref().filter(|_| storm_on)
        };
        let shown = renderer.unwrap_or_else(|| self.display.menu_label());
        let button = Button::new(shown).min_size(vec2(widest + padding, 0.));
        let tip = renderer.map_or_else(
            || format!(
                "Shading style for this view's active meshes: {} (inactive meshes: Viewport Properties)",
                self.display.settings.active.style.label()
            ),
            |name| format!("This view renders live with {name}. Pick a shading style to return."),
        );
        let response = egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
            ui.set_min_width(240.);
            self.display_shading_choices(ui, storm_label.as_deref(), storm_on, cycles);
            let d = &mut self.display.settings.drawing;
            ui.separator();
            ui.checkbox(&mut d.grid, "Show Grid");
            ui.checkbox(&mut d.backdrops, "Show Backdrop")
                .on_hover_text("Off hides every Backdrop in this view only");
            ui.checkbox(&mut d.cameras, "Show Cameras")
                .on_hover_text("Draw cameras in this view (off by default)");
            ui.checkbox(&mut d.lights, "Show Lights")
                .on_hover_text("Draw lights in this view (off by default)");
            ui.checkbox(&mut d.locators, "Show Locators")
                .on_hover_text("Draw Group Locators in this view");
            ui.checkbox(&mut d.symmetry_plane, "Show Symmetry Plane").on_hover_text(
                "With Symmetry on, outline the mirror plane across the active mesh. Off hides only the outline; Symmetry stays on",
            );
            ui.checkbox(&mut d.item_mode_wireframe, "Show Wireframe in Item Mode");
            ui.checkbox(&mut d.show_verts, "Show Verts")
                .on_hover_text("On: every point, in every mode. Off: Show Vertices decides.");
            ui.menu_button(
                format!("Show Vertices: {}", d.show_vertices.label()),
                |ui| {
                    for mode in ShowVertices::ALL {
                        ui.radio_value(&mut d.show_vertices, mode, mode.label());
                    }
                },
            );
            ui.checkbox(&mut d.uv_seams, "Show UV Seam")
                .on_hover_text("Edges where the first UV map's islands break");
            ui.checkbox(&mut d.checker, "Checker").on_hover_text(
                "Show a numbered grey and white check through the selected UV map: stretched UVs show as stretched squares",
            );
            ui.checkbox(&mut d.smoothing, "Smoothing")
                .on_hover_text("Off: every polygon faceted");
            // MT7-05 (missing-tools-g3): Topology Mode, view.topologyMode.
            ui.checkbox(&mut d.topology, "Topology Mode").on_hover_text(
                "Draw the active meshes over the background meshes, see-through, for retopology",
            );
            ui.separator();
            ui.label(egui::RichText::new("Advanced").small().weak());
            ui.checkbox(&mut d.shadows, "Show Shadows").on_hover_text(
                "Advanced style: shadows from the scene's lights (the view light when there are none)",
            );
            ui.separator();
            let modified = self.display.modified(&presets);
            for preset in &presets {
                let checked = self.display.applied_name() == Some(preset.name.as_str());
                let text = format!(
                    "{} {}{}",
                    if checked { "✔" } else { "   " },
                    preset.name,
                    if checked && modified { " *" } else { "" }
                );
                if ui
                    .add(Button::new(text).frame(false))
                    .on_hover_text("Choose again to restore the settings from before it")
                    .clicked()
                {
                    self.stop_cycles_view(self.active_view);
                    self.display.choose(preset);
                    self.status = match self.display.applied_name() {
                        Some(name) => format!("Viewport preset: {name}"),
                        None => "Viewport preset off; settings restored".into(),
                    };
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("Save Viewport Preset…").clicked() {
                self.open_save_viewport_preset();
                ui.close();
            }
            let any = !self.view_presets.user.is_empty();
            if ui
                .gated(crate::unavailable::unless(any, "No saved presets; built-ins can't be deleted"), Button::new("Delete Preset…"))
                .clicked()
            {
                let names: Vec<String> =
                    self.view_presets.user.iter().map(|p| p.name.clone()).collect();
                let list: Vec<&str> = names.iter().map(String::as_str).collect();
                let rows = vec![
                    form::Row::choice("preset", "Preset", &list, 0)
                        .fresh()
                        .tip("The saved preset to delete; built-ins can't be deleted"),
                ];
                self.preset_dialog = Some(PresetDialog {
                    save: false,
                    form: self.form_dialog("Delete Preset", rows),
                    names,
                });
                ui.close();
            }
        });
        let rect = response.0.rect;
        response.0.on_hover_text(tip);
        if response.1.is_some() {
            self.menu_owned_input = true;
        }
        rect
    }

    fn display_shading_choices(
        &mut self,
        ui: &mut Ui,
        storm_label: Option<&str>,
        storm_on: bool,
        cycles: Option<bool>,
    ) {
        // VP-30..34: only the display styles, no active/inactive split;
        // a pick sets Active Meshes > Shading Style for this view (the
        // inactive look is set only in Viewport Properties).
        let active = self.display.settings.active.style;
        for style in Style::ALL {
            let text = format!(
                "{} {}",
                if style == active && !storm_on && cycles != Some(true) {
                    "✔"
                } else {
                    "   "
                },
                style.label()
            );
            if ui
                .add(Button::new(text).frame(false))
                .on_hover_text("This view's active meshes")
                .clicked()
            {
                self.set_storm(false);
                self.stop_cycles_view(self.active_view);
                self.display.set_style(style, false);
                self.status = format!("Shading style: {}", style.label());
                ui.close();
            }
        }
        // Hydra H4: Storm draws the whole view, so it sits after the
        // styles, one more choice of the same group (UIC-24: the
        // ticked entry is the view's look). Left out where the Hydra
        // kit is off or can't run (UIC-117's exception for what isn't
        // built for this computer).
        if storm_label.is_some() || cycles.is_some() {
            ui.separator();
        }
        if let Some(name) = storm_label {
            let text = format!("{} {name}", if storm_on { "✔" } else { "   " });
            if ui
                .add(Button::new(text).frame(false))
                .on_hover_text(format!(
                    "Draw this view live with {name}, the Hydra kit's renderer: real materials and the environment's light, Operandi's grid, selection and handles on top. Shadows and bounced light: use Cycles"
                ))
                .clicked()
            {
                self.set_storm(true);
                ui.close();
            }
        }
        // UIC-04/24/117: a tooltip, a checked choice, and hidden in non-Cycles builds.
        if let Some(cycles_on) = cycles {
            let text = format!("{} Cycles", if cycles_on { "✔" } else { "   " });
            let response = ui.add(Button::new(text).frame(false)).on_hover_text(
                "Ray-trace this Perspective view with Cycles. Modelling overlays stay visible.",
            );
            self.help_region(response.rect, crate::render::cycles_view::COMMAND);
            if response.clicked() {
                self.execute("operandi.view.cycles on:true");
                ui.close();
            }
        }
    }

    pub(crate) fn preset_dialog_window(&mut self, ctx: &Context) {
        let Some(mut dialog) = self.preset_dialog.take() else {
            return;
        };
        if dialog.save {
            let blank = dialog.form.values.text("name").trim().is_empty();
            dialog
                .form
                .block_ok(blank.then(|| "Type a name first".to_owned()));
        }
        match self.show_form(ctx, &mut dialog.form) {
            form::Outcome::Cancel => {
                self.status = "Viewport preset unchanged".into();
                return;
            }
            form::Outcome::Ok => {}
            _ => {
                self.preset_dialog = Some(dialog);
                return;
            }
        }
        let v = &dialog.form.values;
        let message = if dialog.save {
            let name = v.text("name").to_owned();
            let include = Include {
                drawing: v.bool("drawing"),
                active: v.bool("active"),
                inactive: v.bool("inactive"),
            };
            match self
                .view_presets
                .save(&name, &self.display.settings, include)
            {
                Ok(()) => {
                    self.remember_form(&dialog.form);
                    // The saved preset is the view's look now: check it.
                    self.display.applied = Some(view_display::Applied {
                        name: name.trim().to_string(),
                        before: self.display.settings,
                    });
                    format!("Saved viewport preset “{}”", name.trim())
                }
                Err(e) => {
                    self.status = e.clone();
                    dialog.form.error = Some(e);
                    self.preset_dialog = Some(dialog);
                    return;
                }
            }
        } else {
            let name = dialog
                .names
                .get(v.choice("preset"))
                .cloned()
                .unwrap_or_default();
            self.view_presets.delete(&name);
            // Every view that had it applied keeps its settings.
            for display in self.displays.values_mut().chain([&mut self.display]) {
                if display.applied_name() == Some(name.as_str()) {
                    display.applied = None;
                }
            }
            format!("Deleted viewport preset “{name}”")
        };
        self.status = match self
            .view_presets
            .save_to(&self.environment.paths().viewport_presets())
        {
            Ok(()) => message,
            Err(e) => format!("{message}; not saved to disk: {e}"),
        };
    }
}
