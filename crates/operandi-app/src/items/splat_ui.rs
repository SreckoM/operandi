//! The Gaussian Splats tab in Properties (splat_item.rs in the core): the
//! file and how it is read, how the splats look, and the display-only
//! cleanup with Bake Cleanup to PLY. Each change is one undo step
//! (`Command::EditSplats`). Rows use the option-row layout of the other
//! item tabs (UIC-87, UIC-100). Also the glue that hands the viewport each
//! shown item whose splats are read (splat_cache.rs, splat_gpu.rs).
use crate::splat_cache::{SplatCache, SplatState};
use crate::*;
use operandi_core::splat_item::SplatItem;

pub(crate) const SPLATS_TAB: &str = "Gaussian Splats";

/// Points in a new proxy (provisional, GS-Q2): enough to follow a skin's
/// bones and a Wrap cage closely, few enough to bind in a moment.
const PROXY_POINTS: usize = 20_000;

/// What to draw for every shown Gaussian Splats item in `scene` whose
/// splats are read; starts reading the others.
/// `document` and `runtime` give each item's deformers and proxy
/// (`splat_item::drive`); `scene` is the shown scene.
pub(crate) fn splat_draws<'a>(
    cache: &mut SplatCache,
    scene: &operandi_core::Scene,
    document: &operandi_core::Scene,
    runtime: &operandi_core::mesh_stack::Runtime,
    items: impl Iterator<Item = &'a operandi_core::Item>,
) -> Vec<crate::item_kinds_gpu::KindDraw> {
    let mut out = Vec::new();
    for item in items {
        let Some(splats) = item.splats.as_deref() else {
            continue;
        };
        if !scene.drawn_in_viewport(item.id, true) {
            continue;
        }
        let source = splats.source_key();
        let Some(SplatState::Ready(data)) = cache.get(&source) else {
            continue;
        };
        // Its proxy and deformer steps (GS-Q2), worked out in the
        // background; the splats keep their order, so the floater
        // distances of the read cloud still fit.
        let drive = operandi_core::splat_item::drive(document, scene, runtime, item.id, false);
        let data = cache.deformed(item.id, &data, drive);
        let isolation = if splats.filters().needs_isolation() {
            cache.isolation(&source)
        } else {
            None
        };
        let Ok(world) = scene.world_matrix(item.id) else {
            continue;
        };
        out.push(crate::item_kinds_gpu::KindDraw {
            kind: crate::splat_gpu::KIND,
            item: item.id,
            world,
            selected: scene.selection.has_item(item.id),
            payload: std::sync::Arc::new(crate::splat_gpu::Payload {
                splats: splats.clone(),
                data,
                isolation,
            }),
        });
    }
    out
}

/// The box to outline for a splats item: its read splats' box, else the
/// one saved with it, in the item's space.
pub(crate) fn splat_box(cache: &SplatCache, splats: &SplatItem) -> Option<[DVec3; 2]> {
    match cache.peek(&splats.source_key()) {
        Some(SplatState::Ready(d)) => operandi_core::splat_item::cloud_bounds(&d.cloud),
        _ => splats.bounds,
    }
}

impl Operandi {
    fn splats_of(&self, item: u64) -> Option<SplatItem> {
        self.editor
            .scene
            .item(item)
            .and_then(|i| i.splats.as_deref())
            .cloned()
    }

    /// The folder of item `item`'s splat file, else home.
    fn splat_folder(&self, item: u64) -> PathBuf {
        self.splats_of(item)
            .and_then(|s| {
                std::path::Path::new(s.file.trim())
                    .parent()
                    .map(|p| p.to_path_buf())
            })
            .filter(|p| p.is_dir())
            .or_else(crate::backdrop_ui::dirs_home)
            .unwrap_or_default()
    }

    /// Splat File > Browse…: the native panel, or the status line when
    /// there is none.
    pub(crate) fn request_splat_file(&mut self, item: u64) {
        let folder = self.splat_folder(item);
        if !self.choose(
            crate::file_chooser::Choose::SplatFile { folder },
            crate::file_chooser::Purpose::SplatFile(item),
        ) {
            self.status = "No file panel is available to choose a splat file".into();
        }
    }

    /// The file at `path` becomes item `item`'s splat file (one undo step).
    /// It is not copied into the project: captures are often gigabytes.
    pub(crate) fn splat_file_chosen(&mut self, item: u64, path: PathBuf) {
        let Some(mut next) = self.splats_of(item) else {
            return;
        };
        next.file = path.to_string_lossy().into_owned();
        self.run(Command::EditSplats {
            item,
            splats: Box::new(next),
        });
    }

    /// Bake Cleanup to PLY…: asks where, next to the source file.
    pub(crate) fn request_bake_splats(&mut self, item: u64) {
        let Some(splats) = self.splats_of(item) else {
            return;
        };
        let stem = std::path::Path::new(splats.file.trim())
            .file_stem()
            .map_or_else(|| "splats".into(), |s| s.to_string_lossy().into_owned());
        let folder = self.splat_folder(item);
        if !self.choose(
            crate::file_chooser::Choose::SaveSplats {
                folder,
                name: format!("{stem}_clean.ply"),
            },
            crate::file_chooser::Purpose::BakeSplats(item),
        ) {
            self.status = "No file panel is available to choose where to bake".into();
        }
    }

    /// Writes item `item`'s shown splats (every record its cleanup keeps,
    /// at full resolution) to `path`, then points the item at the new file
    /// with the cleanup off: one undo step. The source file is untouched.
    pub(crate) fn bake_splats_to(&mut self, item: u64, path: PathBuf) {
        let Some(splats) = self.splats_of(item) else {
            return;
        };
        if std::path::Path::new(splats.file.trim()) == path.as_path() {
            self.status = "Bake to a new file: the source capture stays as it is".into();
            return;
        }
        // Where the splats show: the proxy and deformers, evaluated now.
        let shown = self
            .editor
            .evaluated(operandi_core::evaluate::Purpose::Final)
            .into_owned();
        let drive = operandi_core::splat_item::drive(
            &self.editor.scene,
            &shown,
            &self.editor.mesh_stack,
            item,
            true,
        )
        .map(Option::unwrap_or_default);
        let deformed = drive.as_ref().is_ok_and(|d| !d.is_empty());
        let written = drive
            .and_then(|drive| operandi_core::splat_item::bake(&splats, &drive))
            .and_then(|(bytes, kept)| {
                std::fs::write(&path, bytes)
                    .map(|_| kept)
                    .map_err(|e| format!("Can't write {}: {e}", path.display()))
            });
        match written {
            Ok(kept) if deformed => {
                // The new file holds the splats where they show; the item
                // keeps its source and deformers, so it isn't moved twice.
                self.status = format!(
                    "Baked {kept} deformed splats to {} (the item still shows its source)",
                    path.display()
                );
            }
            Ok(kept) => {
                let mut next = splats.without_cleanup();
                next.file = path.to_string_lossy().into_owned();
                self.run(Command::EditSplats {
                    item,
                    splats: Box::new(next),
                });
                self.status = format!("Baked {kept} splats to {}", path.display());
            }
            Err(e) => self.status = format!("Bake Cleanup: {e}"),
        }
    }

    /// The frames Bake Deform Sequence writes: the scene's time range.
    fn splat_sequence_range(&self) -> (i64, i64) {
        let t = &self.editor.scene.time;
        (t.rate.frame_at(t.start), t.rate.frame_at(t.end))
    }

    /// Bake Deform Sequence…: asks for the base name, next to the source.
    pub(crate) fn request_bake_splat_sequence(&mut self, item: u64) {
        let Some(splats) = self.splats_of(item) else {
            return;
        };
        let stem = std::path::Path::new(splats.file.trim())
            .file_stem()
            .map_or_else(|| "splats".into(), |s| s.to_string_lossy().into_owned());
        let folder = self.splat_folder(item);
        if !self.choose(
            crate::file_chooser::Choose::SaveSplats {
                folder,
                name: format!("{stem}_deformed.ply"),
            },
            crate::file_chooser::Purpose::BakeSplatSequence(item),
        ) {
            self.status = "No file panel is available to choose where to bake".into();
        }
    }

    /// Writes item `item` deformed at every frame of the time range as
    /// `<name>.0000.ply`, `<name>.0001.ply` ... next to `path`. The scene
    /// doesn't change (no undo step).
    pub(crate) fn bake_splat_sequence_to(&mut self, item: u64, path: PathBuf) {
        let (first, last) = self.splat_sequence_range();
        let written = operandi_core::splat_bake_sequence::bake_sequence(
            &self.editor,
            item,
            first,
            last,
            &path,
            |_| true,
        );
        self.status = match written {
            Ok(frames) if frames.is_empty() => "Bake Deform Sequence: no frames".into(),
            Ok(frames) => {
                let folder = path
                    .parent()
                    .map_or_else(String::new, |p| p.display().to_string());
                format!(
                    "Baked {} frames ({first}-{last}, {} splats each) to {folder}",
                    frames.len(),
                    frames[0].kept
                )
            }
            Err(e) => format!("Bake Deform Sequence: {e}"),
        };
    }

    pub(crate) fn splat_properties(&mut self, ui: &mut Ui, item: &operandi_core::Item) {
        let Some(current) = item.splats.as_deref().cloned() else {
            return;
        };
        let mut next = current.clone();
        let source = current.source_key();
        let state = self.splat_clouds.get(&source);
        let mut browse = false;
        let mut reload = false;
        let mut bake = false;
        crate::form::rows::section(ui, "File", true, |ui| {
            crate::option_row::field_row(ui, "Splat File", |ui| {
                // A typed path is a draft until the field is left, so the
                // file isn't read once per keystroke.
                let draft_id = ui.make_persistent_id(("splat-file-draft", item.id));
                let mut draft: String = ui
                    .data(|d| d.get_temp(draft_id))
                    .unwrap_or_else(|| current.file.clone());
                let r = ui.add(TextEdit::singleline(&mut draft).hint_text("a 3DGS .ply file"));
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
                r.on_hover_text("The Gaussian Splatting capture to show (it stays where it is)")
            });
            if crate::option_row::button(ui, "Browse...")
                .on_hover_text("Pick a 3DGS .ply file")
                .clicked()
            {
                browse = true;
            }
            match &state {
                None => crate::form::rows::note(ui, "No file yet: pick one with Browse."),
                Some(SplatState::Loading) => crate::form::rows::note(ui, "Reading the file..."),
                Some(SplatState::Failed(e)) => crate::form::rows::note(ui, e),
                Some(SplatState::Ready(d)) => crate::form::rows::note(ui, &d.summary()),
            }
            if state.is_some()
                && crate::option_row::button(ui, "Reload File")
                    .on_hover_text("Read the file again, after it changed on disk")
                    .clicked()
            {
                reload = true;
            }
            ui.horizontal(|ui| {
                crate::option_row::label(ui, "Max Points");
                crate::option_row::fill(ui, |ui| {
                    ui.add(
                        crate::numeric_tab::DragValue::new(&mut next.max_points)
                            .range(0..=100_000_000)
                            .speed(1000.),
                    )
                    .on_hover_text("Most splats shown (every n-th of the file); 0 shows all. Bake always uses every splat");
                });
            });
            crate::option_row::check(ui, "Flip Axes", &mut next.flip_axes).on_hover_text(
                "Turn the capture's COLMAP axes (Y down) into Y up, as most trainers need",
            );
        });
        crate::form::rows::section(ui, "Look", true, |ui| {
            number(
                ui,
                "Size",
                &mut next.size,
                0.01..=100.0,
                0.01,
                "",
                2,
                "Multiplies every splat's size",
            );
            number(
                ui,
                "Softness",
                &mut next.softness,
                0.0..=100.0,
                0.05,
                "",
                2,
                "How fast a splat fades toward its edge: higher is crisper and smaller",
            );
            percent(
                ui,
                "Opacity",
                &mut next.opacity,
                "Multiplies every splat's opacity",
            );
            crate::option_row::check(ui, "View-Dependent Color", &mut next.use_sh)
                .on_hover_text("Shade with the file's first spherical-harmonic band, so highlights move with the view");
            number(
                ui,
                "Smooth Pixels",
                &mut next.smooth_pixels,
                0.0..=16.0,
                0.05,
                " px",
                2,
                "Widen splats smaller than this on screen, fading them to match: smooth surfaces instead of grainy dots",
            );
        });
        crate::form::rows::section(ui, "Grading", false, |ui| {
            number(
                ui,
                "Exposure",
                &mut next.exposure,
                0.0..=100.0,
                0.01,
                "",
                2,
                "Brightens or darkens the splats",
            );
            number(
                ui,
                "Gamma",
                &mut next.gamma,
                0.01..=10.0,
                0.01,
                "",
                2,
                "Above 1 darkens the mid tones, below 1 lifts them",
            );
            number(
                ui,
                "Saturation",
                &mut next.saturation,
                0.0..=10.0,
                0.01,
                "",
                2,
                "0 is grey, 1 the capture's colour",
            );
            colour(ui, "Tint", &mut next.tint);
        });
        crate::form::rows::section(ui, "Cleanup", true, |ui| {
            crate::form::rows::note(
                ui,
                "Hides splats in the viewport only; Bake writes what is shown to a new file.",
            );
            percent(
                ui,
                "Hide Below Opacity",
                &mut next.alpha_min,
                "Hide faint splats (most floaters are)",
            );
            number(
                ui,
                "Hide Above Size",
                &mut next.scale_max,
                0.0..=1e4,
                0.001,
                " m",
                3,
                "Hide splats larger than this (blurry background blobs); 0 is off",
            );
            number(
                ui,
                "Hide Floaters",
                &mut next.outlier_max,
                0.0..=1e4,
                0.001,
                " m",
                3,
                "Hide splats whose nearest neighbours are farther than this on average; 0 is off",
            );
            range(
                ui,
                "Luma",
                &mut next.luma_min,
                &mut next.luma_max,
                "Show only splats with brightness in this range",
            );
            range(
                ui,
                "Saturation Range",
                &mut next.sat_min,
                &mut next.sat_max,
                "Show only splats with saturation in this range",
            );
            crate::option_row::check(ui, "Color Key", &mut next.key)
                .on_hover_text("Hide splats near a colour (a green screen, a sky)");
            if next.key {
                colour(ui, "Key Color", &mut next.key_color);
                number(
                    ui,
                    "Key Tolerance",
                    &mut next.key_tolerance,
                    0.0..=2.0,
                    0.005,
                    "",
                    3,
                    "How near the key colour a splat must be",
                );
                crate::option_row::check(ui, "Keep Only Key", &mut next.key_keep_only)
                    .on_hover_text("Keep only splats near the key colour instead of hiding them");
            }
            crate::option_row::check(ui, "Crop Volume", &mut next.crop).on_hover_text(
                "Show only the splats inside a box or sphere, in the item's own space",
            );
            if next.crop {
                crate::option_row::check(ui, "Sphere", &mut next.crop_sphere)
                    .on_hover_text("The largest sphere inside the box instead of the box");
                vector(ui, "Crop Min", &mut next.crop_min);
                vector(ui, "Crop Max", &mut next.crop_max);
                crate::option_row::check(ui, "Invert Crop", &mut next.crop_invert)
                    .on_hover_text("Show what is outside instead");
                if let Some([lo, hi]) = current.bounds
                    && crate::option_row::button(ui, "Fit to Splats")
                        .on_hover_text("Set the crop box to the splats' box")
                        .clicked()
                {
                    next.crop_min = lo.to_array();
                    next.crop_max = hi.to_array();
                }
            }
            if crate::option_row::button(ui, "Bake Cleanup to PLY...")
                .on_hover_text("Write every splat the cleanup shows, with all its data, to a new file, and show that file")
                .clicked()
            {
                bake = true;
            }
        });
        let mut make_proxy = false;
        let mut bake_sequence = false;
        crate::form::rows::section(ui, "Deform", true, |ui| {
            crate::form::rows::note(
                ui,
                "Add deformers (Bend, Twist, Lattice ...) to this item in the Mesh Stack panel. \
                 For Skin or Wrap, make a proxy and put them on it: the splats follow it.",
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
                    "Add a mesh of {PROXY_POINTS} splat centres under this item and let the splats follow it"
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
            let (first, last) = self.splat_sequence_range();
            if crate::option_row::button(ui, "Bake Deform Sequence...")
                .on_hover_text(format!(
                    "Write the deformed splats as one PLY per frame, frames {first} to {last} (the current range)"
                ))
                .clicked()
            {
                bake_sequence = true;
            }
            if let Some(problem) = self.splat_clouds.deform_problem(item.id) {
                crate::form::rows::note(ui, &problem);
            } else if self.splat_clouds.deforming(item.id) {
                crate::form::rows::note(ui, "Deforming the splats...");
            }
        });
        crate::form::rows::section(ui, "Speed", false, |ui| {
            crate::option_row::check(ui, "Frustum Cull", &mut next.frustum_cull)
                .on_hover_text("Skip splats outside the view while sorting");
            number(
                ui,
                "Min Pixels",
                &mut next.min_pixels,
                0.0..=64.0,
                0.05,
                " px",
                2,
                "Skip splats smaller than this on screen (a level of detail); 0 is off",
            );
        });
        if browse {
            self.request_splat_file(item.id);
        }
        if reload {
            self.splat_clouds.reload(&source);
        }
        if bake {
            self.request_bake_splats(item.id);
        }
        if bake_sequence {
            self.request_bake_splat_sequence(item.id);
        }
        if make_proxy {
            match &state {
                Some(SplatState::Ready(d)) => {
                    let points =
                        operandi_core::splat_stack::proxy_points(&d.cloud.splats, PROXY_POINTS);
                    self.run(Command::MakeSplatProxy {
                        item: item.id,
                        points,
                    });
                }
                _ => self.status = "Make Proxy: wait until the splats are read".into(),
            }
        }
        if next != current && next.validate().is_ok() {
            self.run(Command::EditSplats {
                item: item.id,
                splats: Box::new(next),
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

/// A 0–1 range as two percents; the low end never passes the high one.
fn range(ui: &mut Ui, label: &str, lo: &mut f64, hi: &mut f64, hint: &str) {
    percent(ui, &format!("{label} Min"), lo, hint);
    percent(ui, &format!("{label} Max"), hi, hint);
    if *lo > *hi {
        *lo = *hi;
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

fn vector(ui: &mut Ui, label: &str, value: &mut [f64; 3]) {
    crate::option_row::vector(
        ui,
        label,
        &["X", "Y", "Z"],
        "In the item's own space",
        |ui, k| {
            ui.add(
                crate::numeric_tab::DragValue::new(&mut value[k])
                    .speed(0.01)
                    .suffix(" m"),
            );
        },
    );
}
