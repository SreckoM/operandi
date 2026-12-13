//! Rig Clay commands in the Rig tab, with hover and click using the
//! viewport's posed polygon picking (UIC-160, UIC-243).
use crate::items::meshblend_strip_pick::StripMarks;
use crate::unavailable::Gate;
use crate::*;
use operandi_core::character_rig_commands::acs3_rig_clay as clay;

const MODE_COMMAND: &str = "operandi.acs.clayMode";
const NEED_ANIMATE: &str = "Switch an Auto Rig to Animate Context";
const NEED_RIG: &str = "Build an Auto Rig with controllers first";
const SOURCES: [(&str, &str); 4] = [
    ("Bind Weights and Attachments", "default"),
    ("Bind Weights", "weights"),
    ("Attached Meshes", "attachments"),
    ("Polygon Selection Sets", "selectionSets"),
];
const SYMMETRIES: [(&str, &str); 3] = [
    ("None", "none"),
    ("Axis", "axis"),
    ("Topological", "topological"),
];

pub(crate) fn answers(r: &mut crate::command_handlers::Commands) {
    use operandi_core::command_runtime::CommandState;
    r.answer(MODE_COMMAND, |a, _| {
        if a.editor.session.rig_clay {
            CommandState::lit(true)
        } else {
            CommandState::unless(
                (!a.editor.scene.character_rigs().iter().any(clay::animate))
                    .then_some(NEED_ANIMATE),
            )
        }
    })
    .expect("Rig Clay mode is registered");
}

impl Operandi {
    fn clay_picking(&self) -> bool {
        self.editor.session.rig_clay
            && !self.editor.session.has_active_task()
            && !self.editor.i2_active()
            && !self.strip_pick.picking
            && !self.playblasting()
            && !self.advanced_widgets_hidden()
            && !self.cycles_hides_overlays()
    }

    fn clay_at<'a>(
        &'a self,
        display: &Scene,
        pos: Pos2,
        rect: Rect,
    ) -> Option<(u64, clay::Hit<'a>)> {
        let surface = self.surface_cache.get(display, &self.subdivision_cache);
        let (mesh, face, _) = surface.pick(&self.camera, pos, rect)?;
        let shown = display.item(mesh)?;
        if self.show_meshes_hides(shown) || self.gpu_memory.unloaded(mesh) {
            return None;
        }
        let hit = clay::hit(&self.editor.scene, mesh, &shown.mesh, face)?;
        display
            .drawn_in_viewport(hit.controller, self.display.settings.drawing.locators)
            .then_some((mesh, hit))
    }

    pub(crate) fn rig_clay_press(&mut self, pos: Pos2, rect: Rect, modifiers: Modifiers) -> bool {
        if !self.clay_picking()
            || modifiers.alt
            || modifiers.ctrl
            || modifiers.command
            || modifiers.mac_cmd
            || self
                .input_preferences
                .navigation
                .navigation(PointerButton::Primary, modifiers)
                .is_some()
        {
            return false;
        }
        let evaluated = self.editor.evaluated_display();
        let display = evaluated.as_ref().unwrap_or(&self.editor.scene);
        let Some((_, hit)) = self.clay_at(display, pos, rect) else {
            return false;
        };
        let controller = hit.controller;
        let how = if modifiers.shift { "add" } else { "set" };
        if self.editor.scene.selection.mode != Mode::Item {
            self.run_command_line("Items");
        }
        self.run_command_line(&format!("select.item item:{controller} mode:{how}"));
        true
    }

    pub(crate) fn view_clay_marks(
        &self,
        display: &Scene,
        pos: Option<Pos2>,
        rect: Rect,
    ) -> Option<StripMarks> {
        if !self.clay_picking()
            || self.navigation.is_some()
            || self.drop_drag.is_some()
            || self.preset_browser.drag.is_some()
            || !self.surface_cache.settled(display)
            || self.surface_cache.hover_waits(&self.editor.scene)
        {
            return None;
        }
        let (_, hit) = self.clay_at(display, pos?, rect)?;
        let surface = self.surface_cache.get(display, &self.subdivision_cache);
        let clay = hit
            .meshes()
            .filter_map(|mesh| {
                let item = display.item(mesh)?;
                if !display.drawn_in_viewport(mesh, true)
                    || self.show_meshes_hides(item)
                    || self.gpu_memory.unloaded(mesh)
                {
                    return None;
                }
                let faces: std::collections::HashMap<_, _> = hit
                    .faces(mesh, &item.mesh)
                    .filter(|&face| surface.visible_corners(mesh, face as usize).is_some())
                    .map(|face| (face as usize, theme::viewport::rollover()))
                    .collect();
                (!faces.is_empty()).then_some((mesh, faces))
            })
            .collect();
        Some(StripMarks {
            clay,
            ..Default::default()
        })
    }

    /// The Rig tab's small menus (UIC-03, UIC-04, UIC-162). Picking the
    /// final symmetry choice runs the same registry command as scripting.
    pub(crate) fn rig_clay_controls(&mut self, ui: &mut Ui) {
        let scene = &self.editor.scene;
        let rig = clay::selected_rig(scene).filter(|r| r.is_acs3() && !r.controllers.is_empty());
        let mut command = None;
        ui.gated_ui(rig.is_none().then_some(NEED_RIG), |ui| {
            ui.menu_button("Auto Setup Rig Clay…", |ui| {
                for (label, source) in SOURCES {
                    ui.menu_button(label, |ui| {
                        if let Some(symmetry) = choose_symmetry(ui) {
                            command = Some(format!(
                                "operandi.acs.clayAutoSetup rig:{} source:{source} symmetry:{symmetry}",
                                rig.expect("enabled Rig Clay menu").root
                            ));
                        }
                    });
                }
            }).response.on_hover_text("Build regions from weights, attachments or polygon selection sets");
            if let Some(rig) = rig {
                let has_faces = scene.selection.mode == Mode::Polygon
                    && scene.selection.tag.is_none()
                    && scene.selected_items().iter().any(|&id| !scene.selection.faces_of(id).is_empty());
                ui.gated_ui((!has_faces).then_some("Select polygons on a rig mesh"), |ui| {
                    command = region_menu(ui, rig, "Assign Polygon Region…", "clayAssign").or(command.take());
                });
                command = region_menu(ui, rig, "Clear Polygon Region…", "clayClear").or(command.take());
            } else {
                ui.button("Assign Polygon Region…").on_hover_text("Assign the selected polygons");
                ui.button("Clear Polygon Region…").on_hover_text("Clear a module or controller region");
            }
        });
        if let Some(line) = command {
            self.run_command_line(&line);
        }
    }
}

fn region_menu(
    ui: &mut Ui,
    rig: &operandi_core::character_rig::CharacterRig,
    label: &str,
    verb: &str,
) -> Option<String> {
    let mut command = None;
    ui.menu_button(label, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            for module in clay::module_choices(rig) {
                ui.menu_button(&module, |ui| {
                    if let Some(sym) = choose_symmetry(ui) {
                        command = Some(region_line(rig.root, verb, "module", &module, sym));
                    }
                });
            }
            ui.menu_button("Controllers", |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for part in &rig.controllers {
                        ui.menu_button(&part.role, |ui| {
                            if let Some(sym) = choose_symmetry(ui) {
                                command = Some(region_line(
                                    rig.root,
                                    verb,
                                    "controller",
                                    &part.role,
                                    sym,
                                ));
                            }
                        });
                    }
                });
            });
        });
    })
    .response
    .on_hover_text(if verb == "clayAssign" {
        "Assign the selected polygons to a module or controller"
    } else {
        "Clear a module or controller region from the rig meshes"
    });
    command
}

fn region_line(root: u64, verb: &str, kind: &str, target: &str, symmetry: &str) -> String {
    let target = operandi_core::command_record::quote_text(target);
    format!("operandi.acs.{verb} rig:{root} {kind}:{target} symmetry:{symmetry}")
}

fn choose_symmetry(ui: &mut Ui) -> Option<&'static str> {
    SYMMETRIES.into_iter().find_map(|(label, value)| {
        if ui.button(label).clicked() {
            ui.close_kind(egui::UiKind::Menu);
            Some(value)
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rig_clay_hover_and_shift_press_pick_controllers_on_two_meshes() {
        let mut a = crate::tests::box_app();
        a.camera.view = crate::camera::View::Front;
        let left = a.editor.scene.items[0].id;
        a.editor
            .scene
            .item_mut(left)
            .unwrap()
            .transform
            .translation
            .x = -1.5;
        a.editor.scene.new_mesh().unwrap();
        let right = a.editor.scene.selection.item.unwrap();
        let geometry = a.editor.scene.item(left).unwrap().mesh.clone();
        let item = a.editor.scene.item_mut(right).unwrap();
        item.mesh = geometry;
        item.transform.translation.x = 1.5;
        a.execute("operandi.acs.rigAdd height:2");
        a.execute("operandi.acs.build");
        a.execute(&format!("operandi.acs.meshAssign items:{left},{right}"));
        a.execute("operandi.acs.context context:animate");
        a.execute("operandi.acs.clayMode enabled:true");
        assert!(a.editor.session.rig_clay, "{}", a.status);
        let r = Rect::from_min_size(Pos2::ZERO, vec2(800., 600.));
        let screen = |x| a.camera.project(DVec3::new(x, 0., 0.), r).unwrap().0;
        let (l, p) = (screen(-1.5), screen(1.5));
        let rig = &a.editor.scene.character_rigs()[0];
        let head = rig.controller("head.C.base").unwrap();
        let hips = rig.controller("spine.C.root").unwrap();
        let (li, lf, _) = a.pick_face(l, r).unwrap();
        let (ri, rf, _) = a.pick_face(p, r).unwrap();
        assert_eq!((li, ri), (left, right));
        a.execute(&format!(
            "operandi.acs.clayAssign mesh:{left} polygons:[{lf}] controller:head.C.base"
        ));
        a.execute(&format!(
            "operandi.acs.clayAssign mesh:{right} polygons:[{rf}] controller:spine.C.root"
        ));

        let before = a.editor.scene.selection.clone();
        let display = a.editor.evaluated_display();
        let display = display.as_ref().unwrap_or(&a.editor.scene);
        let _ = a.surface_cache.get(display, &a.subdivision_cache);
        let marks = a
            .view_clay_marks(display, Some(l), r)
            .expect("highlight a region");
        assert_eq!(
            marks.of(left, lf as usize),
            Some(theme::viewport::rollover())
        );
        assert_eq!(marks.of(right, rf as usize), None);
        assert_eq!(a.editor.scene.selection, before);
        assert!(a.rig_clay_press(l, r, Modifiers::NONE));
        assert_eq!(a.editor.scene.selected_items(), vec![head]);
        assert_eq!(a.editor.scene.selection.mode, Mode::Item);
        assert!(a.rig_clay_press(p, r, Modifiers::SHIFT));
        assert_eq!(a.editor.scene.selected_items(), vec![hips, head]);
        a.execute("operandi.acs.context context:guide");
        assert!(!a.rig_clay_press(p, r, Modifiers::NONE));
    }
}
