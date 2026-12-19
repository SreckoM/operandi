//! The Replicator tab in Properties (G8 RP-2): Point Source, Prototype and
//! the copies' random variation. Each change is one undo step
//! (`Command::SetReplicator`); a field drag ends as one step too. Rows use
//! the option-row layout of the other item tabs (UIC-87, UIC-100).
use crate::unavailable::Gate;
use crate::*;

pub(crate) const REPLICATOR_TAB: &str = "Instancer";

impl Operandi {
    /// G8 RP-3: `scene` (the shown scene) with Replicators' copies as wire
    /// boxes unless this view's Replicators option shades them; `None`
    /// when nothing changes.
    pub(crate) fn boxed_replicas(
        &self,
        scene: &operandi_core::Scene,
    ) -> Option<operandi_core::Scene> {
        operandi_core::replicator::boxed(scene, |rep| self.replicator_shaded(rep))
    }

    /// Whether this view shades Replicator `rep`'s copies (its Instancers
    /// option); otherwise they draw as wire boxes.
    pub(crate) fn replicator_shaded(&self, rep: u64) -> bool {
        use crate::view_display::ReplicatorDisplay as R;
        let selection = &self.editor.scene.selection;
        match self.display.settings.drawing.replicators {
            R::All => true,
            R::None => false,
            R::Selected => {
                selection.has_item(rep)
                    || self
                        .editor
                        .scene
                        .item(rep)
                        .and_then(|i| i.parent)
                        .is_some_and(|g| selection.has_item(g))
            }
        }
    }

    /// Whether evaluated item `id` is a Replicator copy this view draws as
    /// a wire box.
    pub(crate) fn replica_boxed(&self, id: u64) -> bool {
        operandi_core::replicator::copy_replicator(id).is_some_and(|r| !self.replicator_shaded(r))
    }

    pub(crate) fn replicator_properties(&mut self, ui: &mut Ui, item: &operandi_core::Item) {
        let Some(current) = item.replicator.as_deref().cloned() else {
            return;
        };
        let mut next = current.clone();
        let weighted = self.mesh_items_preferences.extended_instancer;
        let scene = &self.editor.scene;
        let left_out = operandi_core::replicator::copies_left_out(scene, item.id);
        let stable_ids = operandi_core::replicator::has_stable_ids(scene, item.id);
        let suggested = operandi_core::replicator::variants_from_prototype(scene, &current);
        let light_copies = operandi_core::replicator::light_copies(scene, item.id);
        let ReplicatorChoices {
            meshes,
            geometry,
            prototypes,
            proxies,
            cloud_hidden,
            from_generator,
        } = ReplicatorChoices::new(scene, item, &current);
        let geometry_names: Vec<_> = geometry.iter().map(|(id, n)| (*id, n.as_str())).collect();
        let mut edit_points = false;
        let mut detach = false;
        let picked: Vec<u64> = picked_copies(ui.ctx(), self.scenes.active_tab().id)
            .iter()
            .filter(|p| p.0 == item.id)
            .map(|p| p.1)
            .collect();
        let section = ui.scope(|ui| {
            crate::form::rows::section(ui, REPLICATOR_TAB, false, |ui| {
                ui.gated_ui(None, |ui| {
                    edit_points = source_rows(
                        ui,
                        &mut next,
                        &meshes,
                        &prototypes,
                        from_generator,
                        cloud_hidden,
                        left_out,
                    );
                    // Weighted variants were parked (Leo, 2026-11-30); the
                    // Mesh Items preference brings the button back. A scene
                    // that already has a list can always edit it.
                    if weighted || !next.variants.is_empty() {
                        variants_rows(ui, &mut next, &geometry_names, &suggested);
                    }
                    if weighted || next.any_item {
                        crate::option_row::check(ui, "Any Item Type", &mut next.any_item)
                            .on_hover_text(
                                "The Prototype, a group's members and variants may be lights, \
                             cameras and locators too, not only meshes",
                            );
                    }
                    if weighted || !next.time.is_default() {
                        time_rows(ui, &mut next.time);
                    }
                    if weighted || !next.lod.is_default() {
                        lod_rows(ui, &mut next.lod, &proxies);
                    }
                    if weighted || !next.overrides.is_empty() {
                        let allowed = operandi_core::replicator::copy_variant_items(
                            &self.editor.scene,
                            &next,
                        );
                        let variants = geometry_names
                            .iter()
                            .copied()
                            .filter(|(id, _)| allowed.contains(id))
                            .collect::<Vec<_>>();
                        detach = overrides_rows(ui, &mut next, &picked, &variants);
                    }
                    if light_copies > operandi_core::replicator::LIGHT_COPY_WARNING {
                        crate::form::rows::note(
                            ui,
                            &format!(
                                "{} light and camera copies: each is a real light in renders, \
                             which slows them down.",
                                operandi_core::polygon_subdivide::group_thousands(
                                    light_copies as u64
                                )
                            ),
                        );
                    }
                    crate::option_row::check(
                        ui,
                        "Use Source Transforms",
                        &mut next.use_source_transforms,
                    )
                    .on_hover_text("Each copy also takes the prototype's own rotation and scale");
                    crate::option_row::check(ui, "Hierarchy", &mut next.hierarchy)
                        .on_hover_text("Copies include the prototype's children");
                    random_rows(ui, &mut next);
                    ui.horizontal(|ui| {
                        crate::option_row::label(ui, "Seed");
                        crate::option_row::fill(ui, |ui| {
                            ui.add(crate::numeric_tab::DragValue::new(&mut next.seed).speed(1.))
                                .on_hover_text("Drives every random choice, so the copies repeat");
                        });
                    });
                    if stable_ids {
                        ui.weak("Instance ids: stable")
                            .on_hover_text("Copies keep their random values when points change");
                    } else if ui
                        .button("Assign Instance Ids")
                        .on_hover_text(
                            "Ids follow point order now: adding, deleting or reordering points \
                         reshuffles the copies. This gives every point a stable id.",
                        )
                        .clicked()
                    {
                        self.execute("Assign Instance Ids");
                    }
                });
            });
        });
        // UIC-301: the Properties rows open their command’s guide page.
        self.help_region(
            section.response.rect.intersect(ui.clip_rect()),
            "operandi.replicator.set",
        );
        // A field drag is one undo step: every change while the button is
        // held folds into the step the press started.
        if ui.input(|i| i.pointer.primary_pressed()) {
            self.fold_serial = self.fold_serial.wrapping_add(1);
        }
        if next != current && next.validate().is_ok() {
            let held = ui.input(|i| i.pointer.primary_down());
            let gesture = 0x17E6_0000_0000_0000 ^ self.fold_serial;
            let previous = if held {
                self.editor.history.undo_fold.replace(gesture)
            } else {
                self.editor.history.undo_fold
            };
            self.execute_instancer_settings("operandi.replicator.set", item.id, &next);
            self.editor.history.undo_fold = previous;
        }
        if detach {
            self.detach_picked_copies(ui.ctx(), item.id, &picked);
        }
        if edit_points {
            let cloud = current.point_source;
            if cloud_hidden {
                self.run(Command::SetItemsVisible {
                    items: vec![cloud],
                    visible: true,
                    hides_children: false,
                });
            }
            self.run(Command::SelectItem(Some(cloud)));
        }
    }

    fn detach_picked_copies(&mut self, ctx: &egui::Context, item: u64, picked: &[u64]) {
        if !picked.is_empty()
            && self
                .execute_reporting(
                    self.history.ui_source,
                    &format!(
                        "operandi.replicator.detach item:{} ids:{{{picked:?}}}",
                        item
                    ),
                )
                .is_ok()
        {
            remember_picked_copy(ctx, self.scenes.active_tab().id, None, false);
        }
    }

    /// The Instancer a selected Instancer group holds (its Properties show
    /// that Instancer's settings).
    pub(crate) fn group_replicator(&self, group: u64) -> Option<operandi_core::Item> {
        self.editor
            .scene
            .items
            .iter()
            .find(|i| i.parent == Some(group) && i.replicator.is_some())
            .cloned()
    }

    /// Item mode: a click whose nearest surface is one of an Instancer's
    /// copies selects that Instancer (copies aren't items). A mesh in front
    /// of the copies wins, one behind them doesn't.
    /// Returns the Instancer and the copy's instance id (`None` for a
    /// child copy of the prototype's hierarchy).
    pub(crate) fn pick_replica_copy(
        &self,
        p: egui::Pos2,
        r: egui::Rect,
    ) -> Option<(u64, Option<u64>)> {
        if self.editor.scene.selection.mode != operandi_core::Mode::Item
            || !self
                .editor
                .scene
                .items
                .iter()
                .any(|i| i.replicator.is_some())
        {
            return None;
        }
        let purpose = operandi_core::evaluate::Purpose::Display { base_edit: None };
        let shown = self.editor.evaluated(purpose);
        let surface = self.surface_cache.get(&shown, &self.subdivision_cache);
        let (id, _, _) = surface.pick(&self.camera, p, r)?;
        let rep = operandi_core::replicator::copy_replicator(id).filter(|rep| {
            self.editor
                .scene
                .item(*rep)
                .is_some_and(|i| i.is_viewport_selectable())
        })?;
        let instance = operandi_core::replicator::copy_instance(&shown, id, true);
        Some((rep, instance))
    }
}

/// The Instancer copies a click in the view picked (Instancer, instance
/// id), for single-copy overrides and Detach Selected
/// (instance_override.rs). Kept in egui's memory, like the orbit throw's
/// samples.
struct ReplicatorChoices {
    meshes: Vec<(u64, String)>,
    geometry: Vec<(u64, String)>,
    prototypes: Vec<(u64, String)>,
    proxies: Vec<(u64, String)>,
    cloud_hidden: bool,
    from_generator: bool,
}

impl ReplicatorChoices {
    fn new(
        scene: &operandi_core::Scene,
        item: &operandi_core::Item,
        current: &operandi_core::replicator::Replicator,
    ) -> Self {
        // Point clouds of any Instancer: Point Source candidates, never
        // something to copy.
        let clouds: std::collections::BTreeSet<u64> = scene
            .items
            .iter()
            .filter_map(|i| i.replicator.as_ref().map(|r| r.point_source))
            .collect();
        // Real geometry: meshes that aren't an Instancer, an environment or
        // a point cloud.
        let plain = |i: &operandi_core::Item| {
            i.is_mesh() && i.replicator.is_none() && i.environment.is_none()
        };
        // Any Item Type: lights, cameras and plain locators may be copied.
        let any_item = |i: &operandi_core::Item| {
            current.any_item && operandi_core::replicator::instanceable(i, true)
        };
        // Point Source: any mesh item or Surface Generator. Prototype: a
        // mesh item or a group. "(none)" (id 0) first, for an Instancer made
        // empty from Add Item (issue #134).
        let none = || std::iter::once((0, "(none)".to_string()));
        let meshes: Vec<(u64, String)> = none()
            .chain(
                scene
                    .items
                    .iter()
                    .filter(|i| plain(i) || i.makes_points())
                    .map(|i| (i.id, i.name.clone())),
            )
            .collect();
        let geometry: Vec<(u64, String)> = scene
            .items
            .iter()
            .filter(|i| (plain(i) || any_item(i)) && !clouds.contains(&i.id))
            .map(|i| (i.id, i.name.clone()))
            .collect();
        // The Instancer's own groups would copy the Instancer into itself.
        let mut own_groups = Vec::new();
        let mut up = item.parent;
        while let Some(g) = up.filter(|g| !own_groups.contains(g)) {
            own_groups.push(g);
            up = scene.item(g).and_then(|i| i.parent);
        }
        let prototypes: Vec<(u64, String)> = none()
            .chain(
                scene
                    .items
                    .iter()
                    .filter(|i| {
                        (((plain(i) || any_item(i)) && !clouds.contains(&i.id))
                            || i.is_group_locator())
                            && i.id != item.id
                            && !own_groups.contains(&i.id)
                    })
                    .map(|i| (i.id, i.name.clone())),
            )
            .collect();
        let cloud_hidden = scene.item(current.point_source).is_some_and(|c| !c.visible);
        let from_generator = scene
            .item(current.point_source)
            .is_some_and(|c| c.makes_points());
        // Proxy candidates: plain meshes other than the point cloud.
        let proxies: Vec<(u64, String)> = scene
            .items
            .iter()
            .filter(|i| plain(i) && i.id != current.point_source)
            .map(|i| (i.id, i.name.clone()))
            .collect();
        Self {
            meshes,
            geometry,
            prototypes,
            proxies,
            cloud_hidden,
            from_generator,
        }
    }
}

fn source_rows(
    ui: &mut Ui,
    next: &mut operandi_core::replicator::Replicator,
    meshes: &[(u64, String)],
    prototypes: &[(u64, String)],
    from_generator: bool,
    cloud_hidden: bool,
    left_out: usize,
) -> bool {
    let mut edit_points = false;
    let source: Vec<(u64, &str)> = meshes.iter().map(|(id, n)| (*id, n.as_str())).collect();
    crate::option_row::choice(
        ui,
        "replicator-point-source",
        "Point Source",
        &mut next.point_source,
        &source,
    )
    .response
    .on_hover_text(
        "The mesh whose points place the copies, a Surface or Curve \
         Generator, or a Push Apart that keeps copies from overlapping",
    );
    if from_generator {
        if ui
            .button("Select Generator")
            .on_hover_text("Select the generator or Push Apart to change its points")
            .clicked()
        {
            edit_points = true;
        }
    } else if ui
        .button(if cloud_hidden {
            "Show and Edit Points"
        } else {
            "Edit Points"
        })
        .on_hover_text(
            "Select the Point Source (showing it if hidden) to move, add or \
             delete points; each point is one copy",
        )
        .clicked()
    {
        edit_points = true;
    }
    if left_out > 0 {
        // Never a silent cut (hidden-limits A4).
        crate::form::rows::note(
            ui,
            &format!(
                "Shows the first {} copies; {} points of the Point Source get none.",
                operandi_core::polygon_subdivide::group_thousands(
                    operandi_core::replicator::MAX_COPIES as u64
                ),
                operandi_core::polygon_subdivide::group_thousands(left_out as u64)
            ),
        );
    }
    let protos: Vec<(u64, &str)> = prototypes.iter().map(|(id, n)| (*id, n.as_str())).collect();
    crate::option_row::choice(
        ui,
        "replicator-prototype",
        "Prototype",
        &mut next.prototype,
        &protos,
    )
    .response
    .on_hover_text("The item copied; with a group, each point picks one of its meshes at random");
    edit_points
}

fn picked_copies(ctx: &egui::Context, tab: u64) -> Vec<(u64, u64)> {
    ctx.data(|d| d.get_temp::<(u64, Vec<(u64, u64)>)>(picked_copies_id()))
        .filter(|(owner, _)| *owner == tab)
        .map(|(_, copies)| copies)
        .unwrap_or_default()
}

fn picked_copies_id() -> egui::Id {
    egui::Id::new("operandi-picked-instancer-copies")
}

/// Keeps the copies a click picked (`copy`: Instancer and instance id):
/// Shift adds to the copies of the same Instancer; any other click
/// starts over.
pub(crate) fn remember_picked_copy(
    ctx: &egui::Context,
    tab: u64,
    copy: Option<(u64, u64)>,
    add: bool,
) {
    let mut picked = picked_copies(ctx, tab);
    match copy {
        Some(c) if add && picked.first().is_some_and(|p| p.0 == c.0) => {
            if let Some(at) = picked.iter().position(|p| *p == c) {
                picked.remove(at);
            } else {
                picked.push(c);
            }
        }
        Some(c) => picked = vec![c],
        None => picked.clear(),
    }
    ctx.data_mut(|d| d.insert_temp(picked_copies_id(), (tab, picked)));
}

/// The random placement rows (Random Position, Rotation and Scale,
/// Uniform Scale, Base Scale, Snap Rotation) and the two densities.
fn random_rows(ui: &mut Ui, next: &mut operandi_core::duplication::replicator::Replicator) {
    let vector = |ui: &mut Ui, label: &str, v: &mut DVec3, suffix: &str, hint: &str| {
        for (axis, value) in [("X", &mut v.x), ("Y", &mut v.y), ("Z", &mut v.z)] {
            ui.horizontal(|ui| {
                crate::option_row::label(ui, &format!("{label} {axis}"));
                crate::option_row::fill(ui, |ui| {
                    ui.add(
                        crate::numeric_tab::DragValue::new(value)
                            .speed(0.1)
                            .suffix(suffix),
                    )
                    .on_hover_text(hint);
                });
            });
        }
    };
    vector(
        ui,
        "Random Position",
        &mut next.random_position,
        " m",
        "Each copy moves by up to this much either way",
    );
    vector(
        ui,
        "Random Rotation",
        &mut next.random_rotation,
        "°",
        "Each copy turns by up to this much either way",
    );
    vector(
        ui,
        "Random Scale",
        &mut next.random_scale,
        " %",
        "Each copy's size varies by up to this much either way",
    );
    crate::option_row::check(ui, "Uniform Scale", &mut next.uniform_scale)
        .on_hover_text("One random scale for all three axes");
    let number = |ui: &mut Ui,
                  label: &str,
                  v: &mut f64,
                  range: std::ops::RangeInclusive<f64>,
                  hint: &str| {
        ui.horizontal(|ui| {
            crate::option_row::label(ui, label);
            crate::option_row::fill(ui, |ui| {
                ui.add(
                    crate::numeric_tab::DragValue::new(v)
                        .range(range)
                        .speed(0.5)
                        .suffix(" %"),
                )
                .on_hover_text(hint);
            });
        });
    };
    number(
        ui,
        "Base Scale",
        &mut next.base_scale,
        0.0..=10_000.,
        "Every copy's size",
    );
    crate::option_row::check(ui, "Snap Rotation", &mut next.snap_rotation)
        .on_hover_text("Random rotation snaps to whole 90° steps (provisional, RP-Q1)");
    number(
        ui,
        "Density",
        &mut next.density,
        0.0..=100.,
        "Share of points that get a copy in renders and exports",
    );
    number(
        ui,
        "Display Density",
        &mut next.display_density,
        0.0..=100.,
        "Share of the copies drawn in the viewport",
    );
}

/// Weighted variants (Replicators 2.0): the list of meshes with their
/// weights and the pick mode, or a button that starts the list from the
/// current Prototype.
fn variants_rows(
    ui: &mut Ui,
    next: &mut operandi_core::replicator::Replicator,
    meshes: &[(u64, &str)],
    suggested: &[operandi_core::replicator::Variant],
) {
    use operandi_core::replicator::{Variant, VariantPick};
    if next.variants.is_empty() {
        if ui
            .button("Use Weighted Variants")
            .on_hover_text(
                "List the meshes the copies pick from, each with a weight \
                 (starts with the Prototype's meshes at weight 1)",
            )
            .clicked()
        {
            next.variants = suggested.to_vec();
            if next.variants.is_empty() {
                next.variants.push(Variant {
                    item: meshes.first().map_or(0, |m| m.0),
                    ..Default::default()
                });
            }
            if !next.members.is_empty() {
                // Mesh Paint Replica's strokes say which mesh each point shows.
                next.pick = VariantPick::PointMap;
            }
        }
        return;
    }
    let picks: Vec<(VariantPick, &str)> =
        VariantPick::ALL.iter().map(|p| (*p, p.label())).collect();
    crate::option_row::choice(ui, "replicator-pick", "Pick", &mut next.pick, &picks)
        .response
        .on_hover_text(
            "Random: in proportion to the weights. Point Map: the point cloud's \
             Replica Member map names the row. Sequential: in turn by instance id.",
        );
    let mut remove = None;
    for (n, v) in next.variants.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.checkbox(&mut v.enabled, "")
                .on_hover_text("Off: no copy shows this variant");
            let name = meshes
                .iter()
                .find(|m| m.0 == v.item)
                .map_or("(gone)", |m| m.1);
            ComboBox::from_id_salt(("replicator-variant", n))
                .selected_text(name)
                .width(120.)
                .show_ui(ui, |ui| {
                    for (id, label) in meshes {
                        ui.selectable_value(&mut v.item, *id, *label);
                    }
                });
            ui.add(
                crate::numeric_tab::DragValue::new(&mut v.weight)
                    .speed(0.05)
                    .range(0.0..=1_000_000.),
            )
            .on_hover_text("Weight: 2 shows twice as often as 1");
            if ui
                .small_button("✕")
                .on_hover_text("Remove this variant")
                .clicked()
            {
                remove = Some(n);
            }
        });
    }
    if let Some(n) = remove {
        next.variants.remove(n);
    }
    ui.horizontal(|ui| {
        if ui.button("Add Variant").clicked() {
            let unused = meshes
                .iter()
                .find(|m| !next.variants.iter().any(|v| v.item == m.0))
                .or(meshes.first());
            next.variants.push(Variant {
                item: unused.map_or(0, |m| m.0),
                ..Default::default()
            });
        }
        if ui
            .button("Use Prototype")
            .on_hover_text("Drop the list; the copies show the Prototype again")
            .clicked()
        {
            next.variants.clear();
            next.pick = VariantPick::default();
        }
    });
}

/// Per-instance time (instance_time.rs, RP2-Q09): each copy plays the
/// prototype's animation at its own time.
fn time_rows(ui: &mut Ui, time: &mut operandi_core::duplication::instance_time::InstanceTime) {
    use operandi_core::duplication::instance_time::TimeLoop;
    let number = |ui: &mut Ui, label: &str, v: &mut f64, suffix: &str, min: f64, hint: &str| {
        ui.horizontal(|ui| {
            crate::option_row::label(ui, label);
            crate::option_row::fill(ui, |ui| {
                ui.add(
                    crate::numeric_tab::DragValue::new(v)
                        .range(min..=1e6)
                        .speed(0.05)
                        .suffix(suffix),
                )
                .on_hover_text(hint);
            });
        });
    };
    number(
        ui,
        "Time Offset",
        &mut time.offset,
        " s",
        -1e6,
        "Every copy runs this far behind the scene",
    );
    number(
        ui,
        "Random Time Offset",
        &mut time.random_offset,
        " s",
        0.,
        "Each copy runs up to this much further behind, at random",
    );
    number(
        ui,
        "Speed",
        &mut time.speed,
        " %",
        0.,
        "How fast copies play their animation",
    );
    number(
        ui,
        "Random Speed",
        &mut time.random_speed,
        " %",
        0.,
        "Each copy plays up to this much faster or slower, at random",
    );
    let loops: Vec<(TimeLoop, &str)> = TimeLoop::ALL.iter().map(|l| (*l, l.label())).collect();
    crate::option_row::choice(
        ui,
        "replicator-time-loop",
        "Time Loop",
        &mut time.looping,
        &loops,
    )
    .response
    .on_hover_text("Past the scene's range: hold the last pose, loop, or play back and forth");
}

/// Viewport level of detail rows (RP2-Q11, provisional).
fn lod_rows(
    ui: &mut Ui,
    lod: &mut operandi_core::duplication::instance_lod::InstanceLod,
    meshes: &[(u64, String)],
) {
    use operandi_core::duplication::instance_lod::LodStyle;
    let styles: Vec<(LodStyle, &str)> = LodStyle::ALL.iter().map(|s| (*s, s.label())).collect();
    crate::option_row::choice(
        ui,
        "replicator-lod-style",
        "Viewport Detail",
        &mut lod.style,
        &styles,
    )
    .response
    .on_hover_text(
        "How copies draw in the viewport past the Detail Distance; renders always use the full copies",
    );
    if lod.style == LodStyle::Full {
        return;
    }
    ui.horizontal(|ui| {
        crate::option_row::label(ui, "Detail Distance");
        crate::option_row::fill(ui, |ui| {
            ui.add(
                crate::numeric_tab::DragValue::new(&mut lod.distance)
                    .range(0.0..=1e6)
                    .speed(0.1)
                    .suffix(" m"),
            )
            .on_hover_text("Copies nearer the view than this draw in full; 0: none do");
        });
    });
    if lod.style == LodStyle::Proxy {
        let mut options: Vec<(u64, &str)> = vec![(0, "(none)")];
        options.extend(meshes.iter().map(|(id, name)| (*id, name.as_str())));
        crate::option_row::choice(
            ui,
            "replicator-lod-proxy",
            "Proxy",
            &mut lod.proxy,
            &options,
        )
        .response
        .on_hover_text("A lighter mesh drawn in place of each far copy, placed like it");
    }
}

/// Picked Copies (RP2-Q10, provisional): overrides for the copies a click
/// in the viewport picked. Returns true when Detach Selected was pressed.
fn overrides_rows(
    ui: &mut Ui,
    next: &mut operandi_core::replicator::Replicator,
    picked: &[u64],
    meshes: &[(u64, &str)],
) -> bool {
    let mut detach = false;
    ui.separator();
    if picked.is_empty() {
        ui.weak("Click a copy in the viewport (Shift adds) to change it on its own");
    } else {
        ui.weak(format!("Picked copies: {}", picked.len()));
    }
    if picked.len() == 1 {
        let id = picked[0];
        let mut o = next.overrides.get(&id).cloned().unwrap_or_default();
        copy_vector_rows(ui, "Copy Offset", &mut o.offset, " m", 0.01);
        copy_vector_rows(ui, "Copy Rotation", &mut o.rotation, "°", 0.5);
        copy_vector_rows(ui, "Copy Scale", &mut o.scale, "", 0.01);
        if meshes.len() > 1 {
            let mut options: Vec<(Option<u64>, &str)> = vec![(None, "As Picked")];
            options.extend(meshes.iter().map(|(id, name)| (Some(*id), *name)));
            crate::option_row::choice(
                ui,
                "replicator-copy-variant",
                "Copy Variant",
                &mut o.variant,
                &options,
            )
            .response
            .on_hover_text("Show this prototype item for the copy instead of its normal pick");
        }
        if o.is_default() {
            next.overrides.remove(&id);
        } else if o.validate().is_ok() {
            next.overrides.insert(id, o);
        }
    }
    // UIC-116/117: stack the actions in the field column and keep their
    // disabled reasons available before the user picks a copy.
    let reason = picked
        .is_empty()
        .then_some("Pick copies in the viewport first");
    ui.gated_ui(reason, |ui| {
        if crate::form::rows::button(ui, "Hide Copies")
            .on_hover_text("Hide the picked copies")
            .clicked()
        {
            for id in picked {
                next.overrides.entry(*id).or_default().hidden = true;
            }
        }
        if crate::form::rows::button(ui, "Reset Copies")
            .on_hover_text("Remove overrides from the picked copies")
            .clicked()
        {
            for id in picked {
                next.overrides.remove(id);
            }
        }
        detach = crate::form::rows::button(ui, "Detach Selected")
            .on_hover_text("Turn the picked copies into real items")
            .clicked();
    });
    let count = next.overrides.len();
    ui.gated_ui(
        (count == 0).then_some("There are no overrides to clear"),
        |ui| {
            if crate::form::rows::button(ui, &format!("Clear Overrides ({count})"))
                .on_hover_text("Remove overrides from every copy")
                .clicked()
            {
                next.overrides.clear();
            }
        },
    );
    detach
}

// UIC-114: share the field column and give each component its own row.
fn copy_vector_rows(ui: &mut Ui, label: &str, value: &mut DVec3, suffix: &str, speed: f64) {
    let x_label = format!("{label} X");
    for (label, component) in [
        (x_label.as_str(), &mut value.x),
        ("Y", &mut value.y),
        ("Z", &mut value.z),
    ] {
        ui.horizontal(|ui| {
            crate::option_row::label(ui, label);
            crate::option_row::fill(ui, |ui| {
                ui.add(
                    crate::numeric_tab::DragValue::new(component)
                        .speed(speed)
                        .suffix(suffix),
                );
            });
        });
    }
}

impl Operandi {
    /// UIC-224: record the same settings line that scripts can replay.
    pub(crate) fn execute_instancer_settings(
        &mut self,
        command: &str,
        item: u64,
        settings: &impl serde::Serialize,
    ) {
        let json = match serde_json::to_string(settings) {
            Ok(json) => json,
            Err(err) => {
                self.status = format!("Could not read item settings: {err}");
                return;
            }
        };
        let prefix = format!("{command} item:{item} settings:");
        self.execute_instancer_edit(&prefix, &format!("{prefix}{{{json}}}"));
    }
}

const EDIT_COMMANDS: &[&str] = &[
    "operandi.generator.set",
    "operandi.pushApart.set",
    "operandi.replicator.detach",
    "operandi.replicator.set",
];

pub(crate) fn register(commands: &mut crate::command_handlers::Commands) {
    use operandi_core::command_line::command_for_line;
    crate::command_handlers::on_words(commands, EDIT_COMMANDS, |app, call| match command_for_line(
        &mut app.editor,
        call.line,
    ) {
        Some(Ok(Some(command))) => app.run(command),
        Some(Err(err)) => {
            app.last_failure = Some(err.clone());
            app.status = err;
        }
        _ => unreachable!("registered Instancer commands build one editor command"),
    });
}

/// A bridge command uses the same named arguments as a Properties edit (UIC-224).
pub(crate) fn instancer_bridge_line(command: &str, args: &serde_json::Value) -> Option<String> {
    let command = EDIT_COMMANDS
        .iter()
        .find(|name| name.eq_ignore_ascii_case(command))?;
    let args = args.as_object()?;
    let mut line = command.to_string();
    for (name, value) in args {
        let text = value
            .as_str()
            .map_or_else(|| value.to_string(), str::to_owned);
        let grouped = match name.as_str() {
            "settings" | "ids" => format!("{{{text}}}"),
            _ => operandi_core::command_record::quote(&text),
        };
        line.push_str(&format!(" {name}:{grouped}"));
    }
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view_display::ReplicatorDisplay;
    use operandi_core::evaluate::Purpose;

    #[test]
    fn copy_vector_fields_use_three_rows_in_a_narrow_panel() {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(180., 240.))),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let start = ui.next_widget_position().y;
                let mut rotation = DVec3::ZERO;
                copy_vector_rows(ui, "Copy Rotation", &mut rotation, "°", 0.5);
                assert!(ui.next_widget_position().y - start >= 3. * ui.spacing().interact_size.y);
            });
        });
    }

    #[test]
    fn picked_copies_are_scoped_to_the_document_tab() {
        let ctx = egui::Context::default();
        remember_picked_copy(&ctx, 1, Some((4, 7)), false);
        assert!(picked_copies(&ctx, 2).is_empty());
        remember_picked_copy(&ctx, 2, Some((4, 5)), true);
        assert_eq!(picked_copies(&ctx, 2), [(4, 5)]);
        assert!(picked_copies(&ctx, 1).is_empty());
    }

    /// Spec test 6: Replicators None draws boxes; All draws shaded copies.
    #[test]
    fn replicators_draw_as_boxes_until_the_view_shades_them() {
        let mut a = crate::tests::box_app();
        a.run(Command::Mode(operandi_core::Mode::Item));
        a.activate(operandi_core::Tool::Array);
        let mut p = a.editor.session.live.as_ref().unwrap().params.clone();
        p.duplicate.copier = Some(operandi_core::duplicate_copier::Copier::Replica);
        p.duplicate.array.count = [3, 1, 1];
        p.duplicate.placed = true;
        a.run(Command::Preview(p));
        a.run(Command::Drop);
        let shown = a
            .editor
            .evaluated(Purpose::Display { base_edit: None })
            .into_owned();
        let copies = |s: &operandi_core::Scene| -> Vec<usize> {
            s.items
                .iter()
                .filter(|i| operandi_core::replicator::copy_replicator(i.id).is_some())
                .map(|i| i.mesh.faces.len())
                .collect()
        };
        let boxed = a.boxed_replicas(&shown).expect("None boxes the copies");
        assert_eq!(
            copies(&boxed),
            vec![12, 12],
            "two copies, twelve lines each"
        );
        assert!(
            boxed
                .items
                .iter()
                .filter(|i| copies(&boxed).len() == 2 && i.mesh.faces.len() == 12)
                .all(|i| (0..12).all(|f| i.mesh.is_polyline(f)))
        );
        a.display.settings.drawing.replicators = ReplicatorDisplay::All;
        assert!(a.boxed_replicas(&shown).is_none(), "All shades every copy");
        let shaded = copies(&shown);
        assert_eq!(shaded, vec![6, 6], "the box prototype's six polygons");
        // Selected: shaded only while the Replicator (or its group) is.
        a.display.settings.drawing.replicators = ReplicatorDisplay::Selected;
        assert!(a.boxed_replicas(&shown).is_some());
        let rep = a
            .editor
            .scene
            .items
            .iter()
            .find(|i| i.replicator.is_some())
            .unwrap()
            .id;
        a.editor.scene.select_item(Some(rep));
        assert!(a.boxed_replicas(&shown).is_none());
    }

    /// Copies the view doesn't shade go to the wire-box strokes: their
    /// box-line mesh has no triangles for the shaded pass, so without
    /// this they drew nothing at all (Leo's QA, 2026-11-30).
    #[test]
    fn unshaded_copies_take_the_box_strokes() {
        let mut a = crate::tests::box_app();
        a.run(Command::Mode(operandi_core::Mode::Item));
        a.activate(operandi_core::Tool::Clone);
        let mut p = a.editor.session.live.as_ref().unwrap().params.clone();
        p.duplicate.copier = Some(operandi_core::duplicate_copier::Copier::Replica);
        p.duplicate.clone.count = 2;
        p.duplicate.clone.offset = glam::DVec3::new(2., 0., 0.);
        p.duplicate.placed = true;
        a.run(Command::Preview(p));
        a.run(Command::Drop);
        let shown = a
            .editor
            .evaluated(Purpose::Display { base_edit: None })
            .into_owned();
        let copy_ids: Vec<u64> = shown
            .items
            .iter()
            .map(|i| i.id)
            .filter(|id| operandi_core::replicator::copy_replicator(*id).is_some())
            .collect();
        assert_eq!(copy_ids.len(), 2);
        a.display.settings.drawing.replicators = ReplicatorDisplay::None;
        assert!(copy_ids.iter().all(|id| a.replica_boxed(*id)));
        let source = a.editor.scene.items[0].id;
        assert!(!a.replica_boxed(source), "document items never");
        a.display.settings.drawing.replicators = ReplicatorDisplay::All;
        assert!(copy_ids.iter().all(|id| !a.replica_boxed(*id)));
    }

    /// Freeze Instancer sits in the Instancer row's right-click menu (and
    /// its group's), not as a panel button (Leo, 2026-11-30).
    #[test]
    fn freeze_instancer_is_in_the_row_menu() {
        use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
        let click = |pos: Pos2, button: PointerButton| {
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
                Event::PointerButton {
                    pos,
                    button,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ]
        };
        let size = vec2(1440., 900.);
        let mut a = crate::tests::box_app();
        a.run(Command::Mode(operandi_core::Mode::Item));
        a.activate(operandi_core::Tool::Clone);
        let mut p = a.editor.session.live.as_ref().unwrap().params.clone();
        p.duplicate.copier = Some(operandi_core::duplicate_copier::Copier::Replica);
        p.duplicate.clone.count = 2;
        p.duplicate.clone.offset = glam::DVec3::new(2., 0., 0.);
        p.duplicate.placed = true;
        a.run(Command::Preview(p));
        a.run(Command::Drop);
        let rep = a
            .editor
            .scene
            .items
            .iter()
            .find(|i| i.replicator.is_some())
            .unwrap()
            .id;
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::tests::draw(&mut a, &ctx, size, vec![]);
        let entry = |a: &mut Operandi, id: u64| {
            let row = a.scene_rows[&id];
            crate::tests::draw(a, &ctx, size, click(row.center(), PointerButton::Secondary));
            let out = crate::tests::draw(a, &ctx, size, vec![]);
            let nodes = out.platform_output.accesskit_update.unwrap().nodes;
            nodes
                .iter()
                .map(|(_, n)| n)
                .find(|n| {
                    n.role() == accesskit::Role::Button && n.label() == Some("Freeze Instancer")
                })
                .and_then(|n| n.bounds())
                .map(|b| egui::pos2(((b.x0 + b.x1) / 2.) as f32, ((b.y0 + b.y1) / 2.) as f32))
        };
        let at =
            entry(&mut a, rep).expect("no Freeze Instancer in the Instancer's right-click menu");
        let undo = a.editor.history.undo.len();
        crate::tests::draw(&mut a, &ctx, size, vec![Event::PointerMoved(at)]);
        crate::tests::draw(&mut a, &ctx, size, click(at, PointerButton::Primary));
        crate::tests::draw(&mut a, &ctx, size, vec![]);
        assert!(
            a.editor.scene.items.iter().all(|i| i.replicator.is_none()),
            "{}",
            a.status
        );
        assert_eq!(a.editor.history.undo.len(), undo + 1);
    }

    /// A click on a copy selects its Instancer (copies aren't items); a
    /// click on the source still selects the source.
    #[test]
    fn clicking_a_copy_selects_its_instancer() {
        use egui::{Modifiers, Pos2, Rect, vec2};
        let mut a = crate::tests::box_app();
        a.run(Command::Mode(operandi_core::Mode::Item));
        a.activate(operandi_core::Tool::Clone);
        let mut p = a.editor.session.live.as_ref().unwrap().params.clone();
        p.duplicate.copier = Some(operandi_core::duplicate_copier::Copier::Replica);
        p.duplicate.clone.count = 1;
        p.duplicate.clone.offset = glam::DVec3::new(4., 0., 0.);
        p.duplicate.placed = true;
        a.run(Command::Preview(p));
        a.run(Command::Drop);
        a.run(Command::Mode(operandi_core::Mode::Item));
        let source = a.editor.scene.items[0].id;
        let rep = a
            .editor
            .scene
            .items
            .iter()
            .find(|i| i.replicator.is_some())
            .unwrap()
            .id;
        let centre = |id: u64| {
            let s = a
                .editor
                .evaluated(Purpose::Display { base_edit: None })
                .into_owned();
            let w = s.world_matrix(id).unwrap();
            let m = &s.item(id).unwrap().mesh;
            let c = m.vertices.iter().copied().sum::<glam::DVec3>() / m.vertices.len() as f64;
            w.transform_point3(c)
        };
        let copy = operandi_core::replicator::copy_id(rep, 0);
        let (on_copy, on_source) = (centre(copy), centre(source));
        a.camera.view = crate::View::Front;
        a.camera.distance = 8.;
        a.camera.target = (on_copy + on_source) / 2.;
        let r = Rect::from_min_size(Pos2::ZERO, vec2(800., 800.));
        let at = |a: &Operandi, w: glam::DVec3| a.camera.project(w, r).unwrap().0;
        a.run(Command::SelectItem(None));
        let p = at(&a, on_copy);
        let ctx = egui::Context::default();
        a.click_at(Some(&ctx), p, r, Modifiers::NONE);
        assert_eq!(a.editor.scene.selection.item, Some(rep));
        // The click also picked that copy, for the Picked Copies rows.
        assert_eq!(
            super::picked_copies(&ctx, a.scenes.active_tab().id),
            [(rep, 0)]
        );
        // Off the centre: the Instancer's group locator sits at the
        // origin, where the source's centre is, and takes that click.
        let p = at(&a, on_source + glam::DVec3::new(-0.4, 0.4, 0.));
        a.select_at(p, r, Modifiers::NONE);
        assert_eq!(a.editor.scene.selection.item, Some(source));
    }

    /// A copy in front of a mesh takes the click, and the mesh behind it
    /// doesn't light up under the pointer. A mesh in front of the copy
    /// still takes it. (Leo, 2026-12-18: clicks on a street's Instancers
    /// picked the ground and walls behind them.)
    #[test]
    fn the_nearest_of_copy_and_mesh_takes_the_click() {
        use egui::{Modifiers, Pos2, Rect, vec2};
        let mut a = crate::tests::box_app();
        a.run(Command::Mode(operandi_core::Mode::Item));
        a.activate(operandi_core::Tool::Clone);
        let mut p = a.editor.session.live.as_ref().unwrap().params.clone();
        p.duplicate.copier = Some(operandi_core::duplicate_copier::Copier::Replica);
        p.duplicate.clone.count = 1;
        p.duplicate.clone.offset = glam::DVec3::new(0., 0., 4.);
        p.duplicate.placed = true;
        a.run(Command::Preview(p));
        a.run(Command::Drop);
        a.run(Command::Mode(operandi_core::Mode::Item));
        let source = a.editor.scene.items[0].id;
        let rep = a
            .editor
            .scene
            .items
            .iter()
            .find(|i| i.replicator.is_some())
            .unwrap()
            .id;
        a.camera.distance = 8.;
        a.camera.target = glam::DVec3::new(0., 0., 2.);
        let r = Rect::from_min_size(Pos2::ZERO, vec2(800., 800.));
        // Off the centre, past the Instancer's group locator.
        let spot = glam::DVec3::new(-0.4, 0.4, 2.);
        for (view, nearest) in [(crate::View::Front, rep), (crate::View::Back, source)] {
            a.camera.view = view;
            let at = a.camera.project(spot, r).unwrap().0;
            assert_eq!(a.pick_component(at, r).map(|(id, _)| id), Some(source));
            a.run(Command::SelectItem(None));
            a.select_at(at, r, Modifiers::NONE);
            assert_eq!(a.editor.scene.selection.item, Some(nearest), "{view:?}");
            assert_eq!(
                a.pick_replica_copy(at, r).is_some(),
                nearest == rep,
                "{view:?}: what `view_hover` asks before lighting the mesh"
            );
        }
    }

    /// RP-6: every Replica button starts its placement tool with the
    /// Replica copier, sits in the Duplicate tab and shows the Replica
    /// section.
    #[test]
    fn replica_buttons_start_their_tools_with_the_replica_copier() {
        use operandi_core::duplicate_copier::Copier;
        for (button, tool) in [
            ("Instancer Clone", operandi_core::Tool::Clone),
            ("Instancer Array", operandi_core::Tool::Array),
            ("Instancer Radial Array", operandi_core::Tool::RadialArray),
            ("Instancer Mirror", operandi_core::Tool::Mirror),
            ("Instancer Scatter", operandi_core::Tool::ScatterClone),
            ("Curve Instancer", operandi_core::Tool::CurveClone),
            ("Bezier Instancer", operandi_core::Tool::CurveClone),
            ("B-Spline Instancer", operandi_core::Tool::CurveClone),
            ("Pen Instancer", operandi_core::Tool::CurveClone),
        ] {
            let mut a = crate::tests::box_app();
            a.run(Command::Mode(operandi_core::Mode::Item));
            a.execute(button);
            let live = a
                .editor
                .session
                .live
                .as_ref()
                .unwrap_or_else(|| panic!("{button}: {}", a.status));
            assert_eq!(live.tool, tool, "{button}");
            assert_eq!(
                live.params.duplicate.copier,
                Some(Copier::Replica),
                "{button}"
            );
            let form = a.forms.get("toolbox.duplicate").unwrap();
            let text = serde_json::to_string(&form.controls).unwrap();
            assert!(
                text.contains(&format!("\"command\":\"{button}\"")),
                "{button} in the tab"
            );
        }
    }

    /// The Instancer names replaced Replica / Replicator on 2026-11-23; the
    /// old phrases still start the same tools and commands.
    #[test]
    fn old_replica_phrases_still_work() {
        use operandi_core::duplicate_copier::Copier;
        for (old, tool) in [
            ("Replica Clone", operandi_core::Tool::Clone),
            ("Replica Array", operandi_core::Tool::Array),
            ("Replica Radial Array", operandi_core::Tool::RadialArray),
            ("Replica Mirror", operandi_core::Tool::Mirror),
            ("Replica Scatter", operandi_core::Tool::ScatterClone),
            ("Curve Replica", operandi_core::Tool::CurveClone),
            ("Bezier Replica", operandi_core::Tool::CurveClone),
            ("B-Spline Replica", operandi_core::Tool::CurveClone),
            ("Pen Replicate", operandi_core::Tool::CurveClone),
        ] {
            let mut a = crate::tests::box_app();
            a.run(Command::Mode(operandi_core::Mode::Item));
            a.execute(old);
            let live = a
                .editor
                .session
                .live
                .as_ref()
                .unwrap_or_else(|| panic!("{old}: {}", a.status));
            assert_eq!(live.tool, tool, "{old}");
            assert_eq!(live.params.duplicate.copier, Some(Copier::Replica), "{old}");
        }
        // Freeze Replicator with nothing to freeze says so, as Freeze
        // Instancer does; Replicators steps the view option.
        let mut a = crate::tests::box_app();
        a.execute("Freeze Replicator");
        assert!(a.status.contains("Instancer"), "{}", a.status);
        a.execute("Replicators");
        assert_eq!(
            a.display.settings.drawing.replicators,
            crate::view_display::ReplicatorDisplay::Selected
        );
        assert!(a.status.starts_with("Instancers"), "{}", a.status);
        // Mesh Paint Replica turns on Mesh Paint making Instancers.
        for phrase in ["Mesh Paint Replica", "Mesh Paint Instancer"] {
            let mut a = crate::tests::box_app();
            a.execute(phrase);
            assert_eq!(
                a.utility.map(|u| u.label()),
                Some("Mesh Paint Instancer"),
                "{phrase}: {}",
                a.status
            );
        }
    }
}
