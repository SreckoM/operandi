//! The VDB Volume tab in Properties (volume.rs in the core): the file and
//! how it is read, then the look (quality, smoke, light, fire). Each change
//! is one undo step (`Command::EditVolume`). Rows use the option-row layout
//! of the other item tabs (UIC-87, UIC-100). Also the glue that hands the
//! viewport each shown volume whose voxels are read (volume_cache.rs,
//! volume_gpu.rs), bent by its deformers (volume_stack.rs in the core,
//! volume_deform_cache.rs).
use crate::volume_cache::{VolumeCache, VolumeState};
use crate::*;
use operandi_core::volume::{AxisOrder, Volume};

pub(crate) const VOLUME_TAB: &str = "VDB Volume";

/// Points in a new proxy (provisional, VDB-Q2), as for splats.
const PROXY_POINTS: usize = 20_000;

/// What to draw for every shown VDB Volume in `scene` whose voxels are
/// read; starts reading the others. `document` and `runtime` give each
/// item's deformers and proxy (`volume_stack::drive`); `scene` is the
/// shown scene.
pub(crate) fn volume_draws<'a>(
    cache: &mut VolumeCache,
    scene: &operandi_core::Scene,
    document: &operandi_core::Scene,
    runtime: &operandi_core::mesh_stack::Runtime,
    items: impl Iterator<Item = &'a operandi_core::Item>,
) -> Vec<crate::item_kinds_gpu::KindDraw> {
    let mut out = Vec::new();
    let frame = scene.time.current_frame();
    let mut keep = 0usize;
    for item in items {
        let Some(volume) = item.volume.as_deref() else {
            continue;
        };
        if !scene.drawn_in_viewport(item.id, true) {
            continue;
        }
        if volume.plays_sequence() {
            keep += volume.cache_frames as usize;
        }
        let state = if scene
            .smoke_files
            .get(item.id)
            .is_some_and(|file| file == std::path::Path::new(&volume.file))
        {
            cache.shown_simulated(volume)
        } else {
            cache.shown(volume, frame)
        };
        let Some(VolumeState::Ready(bricks)) = state else {
            continue;
        };
        // Its proxy and deformer steps (VDB-Q2), worked out in the
        // background; the voxels stay as read.
        let drive = operandi_core::volume_stack::drive(document, scene, runtime, item.id, false);
        let field = cache.deforms.field(item.id, &bricks, volume, drive);
        let hot_range = cache.hot_range(volume);
        let Ok(world) = scene.world_matrix(item.id) else {
            continue;
        };
        out.push(crate::item_kinds_gpu::KindDraw {
            kind: crate::volume_gpu::KIND,
            item: item.id,
            world,
            selected: scene.selection.has_item(item.id),
            payload: std::sync::Arc::new(crate::volume_gpu::Payload {
                volume: volume.clone(),
                bricks,
                field,
                hot_range,
            }),
        });
    }
    cache.keep_for(keep);
    out
}

/// The box to outline for volume `item`: its deformed box while its
/// deformers move it, else its read voxels' box, else the one saved with
/// it (from the file's header), in the item's space.
pub(crate) fn volume_box(
    cache: &VolumeCache,
    item: u64,
    volume: &Volume,
    frame: i64,
) -> Option<[DVec3; 2]> {
    match cache.peek_shown(volume, frame) {
        Some(VolumeState::Ready(b)) => Some(
            cache
                .deforms
                .shown(item)
                .map_or_else(|| volume.placed_bounds(b.file_bounds), |f| f.item_bounds()),
        ),
        _ => volume.bounds,
    }
}

impl Operandi {
    /// VDB File > Browse…: the native panel, or the status line when there
    /// is none.
    pub(crate) fn request_volume_file(&mut self, item: u64) {
        let folder = self
            .editor
            .scene
            .item(item)
            .and_then(|i| i.volume.as_deref())
            .and_then(|v| {
                std::path::Path::new(v.file.trim())
                    .parent()
                    .map(|p| p.to_path_buf())
            })
            .filter(|p| p.is_dir())
            .or_else(crate::backdrop_ui::dirs_home)
            .unwrap_or_default();
        if !self.choose(
            crate::file_chooser::Choose::VolumeFile { folder },
            crate::file_chooser::Purpose::VolumeFile(item),
        ) {
            self.status = "No file panel is available to choose a VDB file".into();
        }
    }

    /// The file at `path` becomes volume `item`'s file (one undo step). It
    /// is not copied into the project: caches are often gigabytes.
    pub(crate) fn volume_file_chosen(&mut self, item: u64, path: std::path::PathBuf) {
        let Some(mut next) = self
            .editor
            .scene
            .item(item)
            .and_then(|i| i.volume.as_deref())
            .cloned()
        else {
            return;
        };
        next.file = path.to_string_lossy().into_owned();
        self.run(Command::EditVolume {
            item,
            volume: Box::new(next),
        });
    }

    pub(crate) fn volume_properties(&mut self, ui: &mut Ui, item: &operandi_core::Item) {
        let Some(current) = item.volume.as_deref().cloned() else {
            return;
        };
        let mut next = current.clone();
        let frame = self.editor.scene.time.current_frame();
        let state = self.volumes.shown(&current, frame);
        let range = self.volumes.sequence_range(&current);
        let shown_file = self.volumes.source_at(&current, frame).file;
        let numbered = operandi_core::volume_sequence::SequenceName::split(&current.file).is_some();
        let grids: Vec<String> = match &state {
            Some(VolumeState::Ready(b)) => b.grids.clone(),
            _ => Vec::new(),
        };
        let mut browse = false;
        let mut reload = false;
        crate::form::rows::section(ui, "File", true, |ui| {
            crate::option_row::field_row(ui, "VDB File", |ui| {
                // A typed path is a draft until the field is left, so the
                // file isn't read once per keystroke.
                let draft_id = ui.make_persistent_id(("vdb-file-draft", item.id));
                let mut draft: String = ui
                    .data(|d| d.get_temp(draft_id))
                    .unwrap_or_else(|| current.file.clone());
                let r = ui.add(TextEdit::singleline(&mut draft).hint_text("a .vdb file"));
                crate::numeric_tab::register(ui, &r, Some(draft.as_str()));
                self.text_editors.insert(r.id);
                if r.has_focus() {
                    ui.data_mut(|d| d.insert_temp(draft_id, draft));
                } else {
                    if r.lost_focus() {
                        next.file = draft;
                    }
                    ui.data_mut(|d| d.remove::<String>(draft_id));
                }
                r.on_hover_text("The OpenVDB file to show (it stays where it is)")
            });
            if crate::option_row::button(ui, "Browse...")
                .on_hover_text("Pick a .vdb file")
                .clicked()
            {
                browse = true;
            }
            match &state {
                None => crate::form::rows::note(ui, "No file yet: pick one with Browse."),
                Some(VolumeState::Loading) => crate::form::rows::note(ui, "Reading the file..."),
                Some(VolumeState::Failed(e)) => crate::form::rows::note(ui, e),
                Some(VolumeState::Ready(b)) => crate::form::rows::note(ui, &b.summary()),
            }
            if state.is_some()
                && crate::option_row::button(ui, "Reload File")
                    .on_hover_text("Read the file again, after it changed on disk")
                    .clicked()
            {
                reload = true;
            }
            crate::option_row::check(ui, "Sequence", &mut next.sequence).on_hover_text(
                "The file is one frame of a numbered cache (smoke.0042.vdb): show the frame at the current frame plus Frame Offset",
            );
            if next.sequence {
                if !numbered {
                    crate::form::rows::note(ui, "The file name has no frame number.");
                } else {
                    let note = match range {
                        Some((a, b)) => {
                            let name = std::path::Path::new(&shown_file)
                                .file_name()
                                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                            format!("Frames {a}-{b} on disk; showing {name}")
                        }
                        None => "The picked frame isn't on disk.".to_owned(),
                    };
                    crate::form::rows::note(ui, &note);
                }
                ui.horizontal(|ui| {
                    crate::option_row::label(ui, "Frame Offset");
                    crate::option_row::fill(ui, |ui| {
                        ui.add(
                            crate::numeric_tab::DragValue::new(&mut next.frame_offset)
                                .range(-1_000_000..=1_000_000)
                                .speed(0.2),
                        )
                        .on_hover_text("Added to the current frame to pick the cache's frame");
                    });
                });
                if let Some((first, _)) = range
                    && crate::option_row::button(ui, "Start at Current Frame")
                        .on_hover_text("Set Frame Offset so the cache's first frame shows now")
                        .clicked()
                {
                    next.frame_offset = first - frame;
                }
                ui.horizontal(|ui| {
                    crate::option_row::label(ui, "Cache Frames");
                    crate::option_row::fill(ui, |ui| {
                        ui.add(
                            crate::numeric_tab::DragValue::new(&mut next.cache_frames)
                                .range(0..=operandi_core::volume::MAX_CACHE_FRAMES)
                                .speed(0.2),
                        )
                        .on_hover_text("Frames kept read beside the shown one, so playing back doesn't read them again (each takes up to Max Memory)");
                    });
                });
            }
            let grid_row = |ui: &mut Ui, id: &str, label: &str, value: &mut String, hint: &str| {
                let shown = if value.is_empty() {
                    "(automatic)".to_owned()
                } else {
                    value.clone()
                };
                crate::option_row::dropdown(ui, id, label, &shown, |ui| {
                    if ui
                        .selectable_label(value.is_empty(), "(automatic)")
                        .clicked()
                    {
                        value.clear();
                    }
                    for g in &grids {
                        if ui.selectable_label(value == g, g).clicked() {
                            *value = g.clone();
                        }
                    }
                })
                .response
                .on_hover_text(hint);
            };
            grid_row(
                ui,
                "vdb-density-grid",
                "Density Grid",
                &mut next.density_grid,
                "Automatic: density, smoke or d, else the first float grid",
            );
            grid_row(
                ui,
                "vdb-temperature-grid",
                "Temperature Grid",
                &mut next.temperature_grid,
                "Automatic: temperature, flames, flame, heat, fire or temp",
            );
            number(
                ui,
                "Density Cutoff",
                &mut next.cutoff,
                0.0..=10.0,
                0.0005,
                "",
                4,
                "Bricks with no voxel above this density are left out: higher uses less memory but loses thin wisps",
            );
            ui.horizontal(|ui| {
                crate::option_row::label(ui, "Max Memory");
                crate::option_row::fill(ui, |ui| {
                    ui.add(
                        crate::numeric_tab::DragValue::new(&mut next.max_memory)
                            .range(16..=65536)
                            .speed(8.)
                            .suffix(" MiB"),
                    )
                    .on_hover_text("Most graphics memory this volume may take; a bigger one is read at every 2nd (3rd...) voxel");
                });
            });
        });
        crate::form::rows::section(ui, "Placement", true, |ui| {
            number(
                ui,
                "Unit Scale",
                &mut next.unit_scale,
                1e-6..=1e6,
                0.01,
                "",
                4,
                "Multiplies the file's own size: 0.01 turns centimetres into metres",
            );
            crate::option_row::check(ui, "Center", &mut next.center)
                .on_hover_text("Put the volume's centre at the item's origin");
            let orders: Vec<(AxisOrder, &str)> = AxisOrder::ALL
                .iter()
                .zip(AxisOrder::NAMES)
                .map(|(a, n)| (*a, *n))
                .collect();
            crate::option_row::choice(
                ui,
                "vdb-axis-order",
                "Axis Order",
                &mut next.axis_order,
                &orders,
            )
            .response
            .on_hover_text(
                "Which file axis becomes the item's X, Y and Z (exporters disagree about up)",
            );
        });
        crate::form::rows::section(ui, "Quality", true, |ui| {
            ui.horizontal(|ui| {
                crate::option_row::label(ui, "Ray Steps");
                crate::option_row::fill(ui, |ui| {
                    ui.add(
                        crate::numeric_tab::DragValue::new(&mut next.steps)
                            .range(8..=operandi_core::volume::MAX_STEPS)
                            .speed(2.),
                    )
                    .on_hover_text(
                        "Most samples along a ray: 192 is a good start, 96 for fluid scrubbing",
                    );
                });
            });
            number(
                ui,
                "Step Scale",
                &mut next.step_scale,
                0.05..=100.0,
                0.01,
                " vox",
                2,
                "Sample spacing in voxels: larger is faster and coarser",
            );
            crate::option_row::check(ui, "Jitter", &mut next.jitter)
                .on_hover_text("Offset each ray's start a little, which hides banding");
        });
        crate::form::rows::section(ui, "Smoke", true, |ui| {
            number(
                ui,
                "Density Scale",
                &mut next.density,
                0.0..=1e4,
                0.01,
                "",
                3,
                "The first control for smoke that is too thin or too solid",
            );
            percent(
                ui,
                "Opacity",
                &mut next.opacity,
                "How much of what is behind the volume it hides",
            );
            colour(ui, "Smoke Color", &mut next.smoke_color);
            number(
                ui,
                "Self Shadow",
                &mut next.shadow,
                0.0..=100.0,
                0.01,
                "",
                2,
                "Self-shadowing strength; 0 turns the shadow rays off",
            );
            ui.horizontal(|ui| {
                crate::option_row::label(ui, "Shadow Steps");
                crate::option_row::fill(ui, |ui| {
                    ui.add(
                        crate::numeric_tab::DragValue::new(&mut next.shadow_steps)
                            .range(0..=operandi_core::volume::MAX_SHADOW_STEPS)
                            .speed(0.2),
                    )
                    .on_hover_text("Samples along each shadow ray");
                });
            });
            number(
                ui,
                "Shadow Reach",
                &mut next.shadow_reach,
                0.0..=1e4,
                0.1,
                " vox",
                1,
                "How far a shadow ray reaches, in voxels: larger is softer",
            );
        });
        crate::form::rows::section(ui, "Light", true, |ui| {
            let mut dir = DVec3::from_array(next.light_dir);
            crate::option_row::vector(
                ui,
                "Light Direction",
                &["X", "Y", "Z"],
                "Toward the light, in the item's own space",
                |ui, k| {
                    ui.add(
                        crate::numeric_tab::DragValue::new(&mut dir[k])
                            .speed(0.01)
                            .range(-1.0..=1.0),
                    );
                },
            );
            next.light_dir = dir.to_array();
            colour(ui, "Light Color", &mut next.light_color);
            percent(
                ui,
                "Ambient",
                &mut next.ambient,
                "Light every voxel gets, shadowed or not",
            );
        });
        crate::form::rows::section(ui, "Fire", true, |ui| {
            number(
                ui,
                "Emission",
                &mut next.emission,
                0.0..=1e4,
                0.01,
                "",
                3,
                "Fire brightness; needs a temperature grid",
            );
            percent(
                ui,
                "Temp Min",
                &mut next.temp_min,
                "Where in the file's hot range fire starts: usually the control that makes fire look right",
            );
            percent(
                ui,
                "Temp Max",
                &mut next.temp_max,
                "Where in the file's hot range fire is hottest",
            );
            percent(
                ui,
                "Blackbody",
                &mut next.blackbody,
                "0 % a flat flame colour, 100 % the blackbody ramp",
            );
        });
        let mut make_proxy = false;
        crate::form::rows::section(ui, "Deform", true, |ui| {
            crate::form::rows::note(
                ui,
                "Add deformers (Bend, Twist, Lattice ...) to this item in the Mesh Stack panel. \
                 For Skin or Wrap, make a proxy and put them on it: the volume follows it.",
            );
            let proxy_name = (current.proxy != 0).then(|| {
                self.editor
                    .scene
                    .item(current.proxy)
                    .map_or_else(|| "(missing)".to_owned(), |i| i.name.clone())
            });
            ui.horizontal(|ui| {
                crate::option_row::label(ui, "Proxy");
                crate::option_row::fill(ui, |ui| {
                    ui.label(proxy_name.as_deref().unwrap_or("(none)"));
                });
            });
            if crate::option_row::button(ui, "Make Proxy")
                .on_hover_text(format!(
                    "Add a mesh of up to {PROXY_POINTS} points through the smoke under this item and let the volume follow it"
                ))
                .clicked()
            {
                make_proxy = true;
            }
            if current.proxy != 0
                && crate::option_row::button(ui, "Clear Proxy")
                    .on_hover_text("Stop following the proxy (the proxy mesh stays)")
                    .clicked()
            {
                next.proxy = 0;
            }
            if let Some(problem) = self.volumes.deforms.problem(item.id) {
                crate::form::rows::note(ui, &problem);
            } else if self.volumes.deforms.deforming(item.id) {
                crate::form::rows::note(ui, "Deforming the volume...");
            }
        });
        crate::form::rows::section(ui, "Output", true, |ui| {
            number(
                ui,
                "Exposure",
                &mut next.exposure,
                0.0..=100.0,
                0.01,
                "",
                2,
                "Brightens or darkens the volume's light",
            );
            number(
                ui,
                "Gamma",
                &mut next.gamma,
                0.1..=10.0,
                0.01,
                "",
                2,
                "Above 1 lifts the dim parts of the volume, below 1 deepens them",
            );
        });
        if browse {
            self.request_volume_file(item.id);
        }
        if reload {
            self.volumes.reload(&current);
        }
        if make_proxy {
            match &state {
                Some(VolumeState::Ready(b)) => {
                    let points =
                        operandi_core::volume_stack::proxy_points(&current, b, PROXY_POINTS);
                    self.run(Command::MakeSplatProxy {
                        item: item.id,
                        points,
                    });
                }
                _ => self.status = "Make Proxy: wait until the volume is read".into(),
            }
        }
        if next != current && next.validate().is_ok() {
            self.run(Command::EditVolume {
                item: item.id,
                volume: Box::new(next),
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn number(
    ui: &mut Ui,
    label: &str,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    speed: f64,
    suffix: &str,
    decimals: usize,
    hint: &str,
) {
    ui.horizontal(|ui| {
        crate::option_row::label(ui, label);
        crate::option_row::fill(ui, |ui| {
            ui.add(
                crate::numeric_tab::DragValue::new(value)
                    .range(range)
                    .speed(speed)
                    .max_decimals(decimals)
                    .suffix(suffix),
            )
            .on_hover_text(hint);
        });
    });
}

/// A 0–1 value shown as a percent.
fn percent(ui: &mut Ui, label: &str, value: &mut f64, hint: &str) {
    let mut shown = *value * 100.0;
    number(ui, label, &mut shown, 0.0..=100.0, 0.5, " %", 1, hint);
    if (shown / 100.0 - *value).abs() > 1e-9 {
        *value = shown / 100.0;
    }
}

fn colour(ui: &mut Ui, label: &str, value: &mut [f64; 3]) {
    ui.horizontal(|ui| {
        crate::option_row::label(ui, label);
        crate::option_row::fill(ui, |ui| {
            crate::colour_field::show(ui, value, crate::colour_field::Options::ui());
        });
    });
}
