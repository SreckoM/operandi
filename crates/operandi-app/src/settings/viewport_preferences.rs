//! Application display preferences, separate from scene data and modeling history.
pub use crate::graphics::gpu_memory::ItemsOverMemory;
use crate::prefs_file::PrefsFile;
use serde::{Deserialize, Serialize};

pub const FLATNESS_RANGE: std::ops::RangeInclusive<u8> = 0..=100;
pub const MAX_GL_RANGE: std::ops::RangeInclusive<u64> = 0..=1_000_000_000;

/// Bounding Box Threshold: which items draw as boxes while the view is
/// navigated once the graphics card nears its memory budget
/// (gpu_memory.rs; it used to be Max GL Polygon Count).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoxThreshold {
    /// Provisional default: never (the drawing so far).
    #[default]
    None,
    AllSurfaceItems,
    OnlyInactiveSurfaceItems,
}
impl BoxThreshold {
    pub const ALL: [Self; 3] = [
        Self::None,
        Self::AllSurfaceItems,
        Self::OnlyInactiveSurfaceItems,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::AllSurfaceItems => "All Surface Items",
            Self::OnlyInactiveSurfaceItems => "Only Inactive Surface Items",
        }
    }
}
/// Ghosted Mesh Drawing's Drawing Style (MSS-104): how a Mesh Stack's
/// full result draws over the picked lower level. The Mesh Operations
/// list's Hide button is the same switch: on is Hide, off is Shade.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GhostStyle {
    /// See-through polygons in the ghost colour.
    Shade,
    /// The result's edges in the ghost colour.
    Wireframe,
    /// Not drawn (the default, MSS-102).
    #[default]
    Hide,
}
impl GhostStyle {
    pub const ALL: [Self; 3] = [Self::Shade, Self::Wireframe, Self::Hide];
    pub fn label(self) -> &'static str {
        match self {
            Self::Shade => "Shade",
            Self::Wireframe => "Wireframe",
            Self::Hide => "Hide",
        }
    }
}
/// MSS-104: the ghost's measured default opacity, 0.14, in percent.
pub const GHOST_OPACITY: u8 = 14;
fn ghost_opacity() -> u8 {
    GHOST_OPACITY
}

pub const PIXEL_SIZE_RANGE: std::ops::RangeInclusive<f64> = 1e-6..=1000.;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ViewportPreferences {
    version: u8,
    pub workplane_opacity: u8,
    /// Show Work Plane: draw the work plane's own grid, apart from the
    /// ground grid (Jason, 2026-11-23). Off by default; each view's Show
    /// Work Plane row (Viewport Properties > Visibility) then decides
    /// when it draws there.
    pub workplane_display: bool,
    /// Grid Visibility: whether new 3D views show the ground grid.
    /// Measured: on.
    pub grid_visibility: bool,
    /// Flatness of Perspective, percent: higher is flatter (a longer lens).
    /// Measured: 60, which keeps Operandi's lens so far.
    pub flatness: u8,
    /// Item Drawing: Default Size for New Scenes (the current scene's is
    /// kept in the scene). Provisional: 1×.
    pub item_draw_size: f64,
    /// Backdrop Item: Include Backdrops in Viewport Fitting. Provisional:
    /// on (BD-42, the behaviour so far).
    pub backdrop_fitting: bool,
    /// Display Backdrops in Uniform Size: new Backdrops size from their
    /// item's scale instead of Pixel Size. Provisional: off (BD-02).
    pub backdrop_uniform_size: bool,
    /// Pixel Size: metres per image pixel for new Backdrops. Measured:
    /// 10 mm.
    pub backdrop_pixel_size: f64,
    /// Retired Max GL Polygon Count (Jason, 2026-11-20): graphics memory
    /// is watched instead (gpu_memory.rs). Still read so older files load
    /// (the struct denies unknown fields); never written.
    #[serde(skip_serializing)]
    pub max_gl_polygons: u64,
    pub box_threshold: BoxThreshold,
    pub items_over_card_memory: ItemsOverMemory,
    /// None uses Auto. Some(0) keeps the driver budget with no extra cap.
    pub limit_card_memory_gb: Option<u32>,
    /// Fade Wireframe on Small Polygons: where polygons are only a few
    /// points across on screen, their plain wire fades out (gpu.rs
    /// WIRE_FADE_*). On by default (Jason, 2026-11-13).
    pub fade_small_wire: bool,
    /// Show Material Transparency: in the Advanced style (Jason,
    /// 2026-11-14), surfaces with Transparent Amount let what is behind them show
    /// through, tinted by Transparent Color (gpu.rs, viewport transparency
    /// spec VT-01..05). On by default (provisional, VT-Q05).
    pub material_transparency: bool,
    /// Show Asymmetries (N22, Jason 2026-11-17): with Symmetry on, points
    /// that have no mirror partner show as small yellow squares. On by
    /// default; also in the Symmetry menu.
    pub show_asymmetries: bool,
    /// Retired MT8 Topology Offset (Jason, 2026-11-21: dropped, no effect
    /// while the foreground draws on top). Still read so files saved with
    /// it load (the struct denies unknown fields); never written.
    #[serde(default, skip_serializing)]
    topology_offset: f64,
    /// MT9 Foreground Opacity, percent: Topology Mode's face opacity.
    #[serde(default = "topology_opacity")]
    pub topology_opacity: u8,
    /// MT7-03 Hide back-facing topology points (costs speed). Default on.
    #[serde(default = "shown")]
    pub topology_hide_back_points: bool,
    /// Ghosted Mesh Drawing (MSS-104): how a Mesh Stack's full result
    /// draws while a lower row is picked. Its colour is the theme's Ghosted
    /// Mesh.
    #[serde(default)]
    pub ghost_style: GhostStyle,
    /// Ghosted Mesh Drawing's Opacity, percent.
    #[serde(default = "ghost_opacity")]
    pub ghost_opacity: u8,
    /// Kit Surfaces at Half Resolution While Moving: ray marched kit items
    /// (kit_raymarch_gpu.rs) march every other pixel while the view is
    /// navigated or their values change, and sharpen once it rests. On by
    /// default, as in the qkSDF kit for Modo.
    #[serde(default = "shown")]
    pub kit_half_res_moving: bool,
}
fn topology_opacity() -> u8 {
    50
}
fn shown() -> bool {
    true
}
impl Default for ViewportPreferences {
    fn default() -> Self {
        Self {
            version: 2,
            workplane_opacity: 25,
            workplane_display: false,
            grid_visibility: true,
            flatness: 60,
            item_draw_size: 1.,
            backdrop_fitting: true,
            backdrop_uniform_size: false,
            backdrop_pixel_size: operandi_core::backdrop::DEFAULT_PIXEL_SIZE,
            max_gl_polygons: 5_000_000,
            box_threshold: BoxThreshold::None,
            items_over_card_memory: ItemsOverMemory::ShowAsBoxes,
            limit_card_memory_gb: None,
            fade_small_wire: true,
            material_transparency: true,
            show_asymmetries: true,
            topology_offset: 0.,
            topology_opacity: topology_opacity(),
            topology_hide_back_points: true,
            ghost_style: GhostStyle::Hide,
            ghost_opacity: GHOST_OPACITY,
            kit_half_res_moving: true,
        }
    }
}
impl crate::prefs_file::PrefsFile for ViewportPreferences {
    const INVALID: &'static str = "Invalid viewport display preference";
    fn valid(&self) -> bool {
        matches!(self.version, 1 | 2)
            && self.workplane_opacity <= 100
            && FLATNESS_RANGE.contains(&self.flatness)
            && operandi_core::scene::ITEM_DRAW_SIZE_RANGE.contains(&self.item_draw_size)
            && PIXEL_SIZE_RANGE.contains(&self.backdrop_pixel_size)
            && MAX_GL_RANGE.contains(&self.max_gl_polygons)
            && self.topology_opacity <= 100
            && self.ghost_opacity <= 100
    }

    fn upgrade(mut self) -> Self {
        if self.version == 1 {
            // Version 1 wrote 0 even when the user never edited the cap.
            self.limit_card_memory_gb = self.limit_card_memory_gb.filter(|&gb| gb > 0);
            self.version = 2;
        }
        self
    }
}

impl crate::Operandi {
    /// A view that has no display settings yet starts from these: Grid
    /// Visibility decides its ground grid.
    /// A saved "Default for 3D Viewport" (Viewport Properties > All Tabs)
    /// wins over both.
    pub(crate) fn new_view_display(&self) -> crate::view_display::ViewDisplay {
        let mut display = crate::view_display::ViewDisplay::default();
        display.settings.drawing.grid = self.viewport_preferences.grid_visibility;
        if let Some(saved) = self.corner.properties.presets.default {
            display.settings = saved;
        }
        display
    }
    /// Hand what core reads (new names, Backdrop sizing) and the new-view
    /// lens to their owners, at launch and whenever a preference changes.
    pub(crate) fn apply_user_defaults(&self) {
        let d = &self.defaults_preferences;
        let v = &self.viewport_preferences;
        let mut defaults = operandi_core::user_defaults::UserDefaults {
            index_style: d.index_style,
            material: d.default_material.clone(),
            texture_map: d.texture_map.clone(),
            backdrop_uniform_size: v.backdrop_uniform_size,
            backdrop_pixel_size: v.backdrop_pixel_size,
            ..Default::default()
        };
        self.mesh_items_preferences.fill(&mut defaults);
        defaults.ocio_config = self.render_preferences.default_ocio_config.clone();
        operandi_core::user_defaults::set_current(defaults);
        crate::camera::set_flatness(v.flatness);
        crate::os_color::set_enabled(d.os_color_picker);
    }
    /// Flatness of Perspective changed from `before` percent: every view's
    /// lens follows (see `Camera::reflatten`).
    pub(crate) fn reflatten_views(&mut self, before: u8) {
        let ratio = crate::camera::flatness_scale(self.viewport_preferences.flatness)
            / crate::camera::flatness_scale(before);
        self.camera.reflatten(ratio);
        for camera in self.cameras.values_mut() {
            camera.reflatten(ratio);
        }
        crate::camera::set_flatness(self.viewport_preferences.flatness);
    }
    /// Bounding Box Threshold: whether `item` draws as its box now (only
    /// while the view is navigated and the scene is over the cap).
    pub(crate) fn draws_as_box(&self, item: u64, over_cap: bool) -> bool {
        use BoxThreshold::*;
        over_cap
            && matches!(
                self.navigation.as_ref().map(|g| &g.kind),
                Some(crate::input::GestureKind::Navigate(_))
            )
            && match self.viewport_preferences.box_threshold {
                None => false,
                AllSurfaceItems => true,
                OnlyInactiveSurfaceItems => self.editor.scene.selection.item != Some(item),
            }
    }

    /// Preferences > Display > OpenGL (and Work Plane Opacity).
    pub(crate) fn display_page(&mut self, ui: &mut eframe::egui::Ui) {
        let before = self.viewport_preferences;
        let draw_size_before = self.editor.scene.item_draw_size;
        let auto_limit = self.gpu_memory.auto_limit_bytes;
        let v = &mut self.viewport_preferences;
        let d = ViewportPreferences::default();
        use crate::form::{Unit, rows};
        let scene_size = &mut self.editor.scene.item_draw_size;
        rows::section(ui, "Display", false, |ui| {
            rows::check_d(
                ui,
                "Show Work Plane",
                &mut v.workplane_display,
                d.workplane_display,
                "Draw the work plane's own grid, apart from the ground grid",
            );
            rows::number_d(
                ui,
                "Work Plane Opacity",
                &mut v.workplane_opacity,
                d.workplane_opacity,
                Unit::Percent,
                0..=100,
                "How strongly the work plane grid draws",
            );
            rows::check_d(
                ui,
                "Grid Visibility",
                &mut v.grid_visibility,
                d.grid_visibility,
                "Whether new 3D views show the ground grid",
            );
            rows::number_d(
                ui,
                "Flatness of Perspective",
                &mut v.flatness,
                d.flatness,
                Unit::Percent,
                FLATNESS_RANGE,
                "Higher is flatter, like a longer lens",
            );
            rows::number_d(
                ui,
                "Item Drawing: Default Size for New Scenes",
                &mut v.item_draw_size,
                d.item_draw_size,
                Unit::Suffix("×"),
                operandi_core::scene::ITEM_DRAW_SIZE_RANGE,
                "How large cameras and lights draw in new scenes",
            );
            rows::number_d(
                ui,
                "Item Drawing: Current Scene",
                scene_size,
                v.item_draw_size,
                Unit::Suffix("×"),
                operandi_core::scene::ITEM_DRAW_SIZE_RANGE,
                "How large cameras and lights draw in this scene",
            );
            rows::check_d(
                ui,
                "Fade Wireframe on Small Polygons",
                &mut v.fade_small_wire,
                d.fade_small_wire,
                "Where polygons are only a few points across, their wire fades out, \
                 so dense meshes stay readable and draw faster",
            );
            kit_rows(ui, v, &d);
            rows::check_d(
                ui,
                "Show Asymmetries",
                &mut v.show_asymmetries,
                d.show_asymmetries,
                "With Symmetry on, points with no mirror partner show as small yellow squares",
            );
            rows::check_d(
                ui,
                "Show Material Transparency",
                &mut v.material_transparency,
                d.material_transparency,
                "Glass, liquids and other transparent materials let what is behind them \
                 show through in the Advanced style",
            );
            card_memory_rows(ui, v);
            rows::check_d(
                ui,
                "Include Backdrops in Viewport Fitting",
                &mut v.backdrop_fitting,
                d.backdrop_fitting,
                "Fit and Frame also take Backdrop items into account",
            );
            rows::check_d(
                ui,
                "Display Backdrops in Uniform Size",
                &mut v.backdrop_uniform_size,
                d.backdrop_uniform_size,
                "New Backdrops size from their item's scale",
            );
            // Topology Mode (missing-tools-g3 MT7-03, MT9).
            rows::number_d(
                ui,
                "Foreground Opacity",
                &mut v.topology_opacity,
                d.topology_opacity,
                Unit::Percent,
                0..=100,
                "How solid the active meshes' faces draw in Topology Mode",
            );
            rows::check_d(
                ui,
                "Hide Back-Facing Topology Points",
                &mut v.topology_hide_back_points,
                d.topology_hide_back_points,
                "In Topology Mode, points on polygons facing away don't draw (costs speed)",
            );
            rows::number_d(
                ui,
                "Backdrop Pixel Size",
                &mut v.backdrop_pixel_size,
                d.backdrop_pixel_size,
                Unit::Distance,
                0.000_001..=1_000.,
                "Real size of one image pixel for new Backdrops",
            );
        });
        rows::section(ui, "Ghosted Mesh Drawing", false, |ui| {
            ghost_rows(ui, v, &d)
        });
        // UIC-105/106: keep the rarely used override in a folded section.
        rows::section(ui, "Advanced", true, |ui| {
            card_memory_limit_rows(ui, &mut v.limit_card_memory_gb, auto_limit);
        });
        if self.editor.scene.item_draw_size != draw_size_before {
            ui.ctx().request_repaint();
        }
        if self.viewport_preferences == before {
            return;
        }
        if self.viewport_preferences.flatness != before.flatness {
            self.reflatten_views(before.flatness);
        }
        self.apply_user_defaults();
        if let Err(error) = self
            .viewport_preferences
            .save(&self.environment.paths().viewport_display())
        {
            self.status = format!("Preference changed; could not save it: {error}");
        }
    }
}

fn card_memory_rows(ui: &mut eframe::egui::Ui, v: &mut ViewportPreferences) {
    use crate::form::rows;
    use ItemsOverMemory::{DontShow, ShowAsBoxes};
    rows::choice_d(
        ui,
        "Items Over Card Memory",
        &mut v.items_over_card_memory,
        &ShowAsBoxes,
        &[(ShowAsBoxes, "Show as Boxes"), (DontShow, "Don't Show")],
        "How to draw items while their meshes do not fit on the graphics card",
    );
    let thresholds: Vec<_> = BoxThreshold::ALL.iter().map(|&t| (t, t.label())).collect();
    rows::choice_d(
        ui,
        "Bounding Box Threshold",
        &mut v.box_threshold,
        &BoxThreshold::None,
        &thresholds,
        "Near the graphics card's memory budget, these items draw as boxes while navigating",
    );
}

pub(crate) const CARD_MEMORY_RANGE: std::ops::RangeInclusive<u32> = 0..=u32::MAX;

fn card_memory_limit_rows(ui: &mut eframe::egui::Ui, limit: &mut Option<u32>, auto: Option<u64>) {
    use crate::form::{Unit, rows};
    use crate::graphics::gpu_memory::GIB;

    let mut manual = limit.is_some();
    let auto_tip = match auto {
        Some(bytes) => format!(
            "Auto limits GPU memory to {:.1} GB.",
            bytes as f64 / GIB as f64
        ),
        None => "Auto uses the driver budget when available.".into(),
    };
    rows::choice_d(
        ui,
        "Limit Card Memory",
        &mut manual,
        &false,
        &[(false, "Auto"), (true, "Manual")],
        &auto_tip,
    );
    if manual {
        let gb = limit.get_or_insert(0);
        rows::number_d(
            ui,
            "Card Memory Limit",
            gb,
            0,
            Unit::Suffix(" GB"),
            CARD_MEMORY_RANGE,
            "Cap GPU memory in GB. Set to 0 to use the driver budget.",
        );
    } else {
        *limit = None;
    }
}

/// Preferences > Display > Ghosted Mesh Drawing (MSS-104): how a Mesh
/// Stack's full result draws over a picked lower row. The reference keeps
/// these under its procedural modelling defaults; here they sit with the
/// other drawing preferences (*provisional*, MSS-Q16).
fn kit_rows(ui: &mut eframe::egui::Ui, v: &mut ViewportPreferences, d: &ViewportPreferences) {
    crate::form::rows::check_d(
        ui,
        "Kit Surfaces at Half Resolution While Moving",
        &mut v.kit_half_res_moving,
        d.kit_half_res_moving,
        "Ray marched kit items draw every other pixel while you navigate or change \
         them, and sharpen once the view rests",
    );
}

fn ghost_rows(ui: &mut eframe::egui::Ui, v: &mut ViewportPreferences, d: &ViewportPreferences) {
    use crate::form::{Unit, rows};
    let styles: Vec<_> = GhostStyle::ALL.iter().map(|&s| (s, s.label())).collect();
    rows::choice_d(
        ui,
        "Drawing Style",
        &mut v.ghost_style,
        &d.ghost_style,
        &styles,
        "How a Mesh Stack's full result draws while a lower row is picked (the Mesh \
         Operations list's Hide button is the same switch); its colour is Ghosted Mesh \
         under Colors",
    );
    rows::number_d(
        ui,
        "Opacity",
        &mut v.ghost_opacity,
        d.ghost_opacity,
        Unit::Percent,
        0..=100,
        "How solid the ghosted result draws",
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// N22: Show Asymmetries is on by default and set or read with
    /// `pref.value` like any preference.
    #[test]
    fn show_asymmetries_is_on_by_default_and_scriptable() {
        let mut a = crate::Operandi::empty();
        assert!(a.viewport_preferences.show_asymmetries);
        a.execute("pref.value display.show_asymmetries false");
        assert!(!a.viewport_preferences.show_asymmetries, "{}", a.status);
        a.execute("pref.value display.show_asymmetries ?");
        assert_eq!(a.status, "false");
    }
    #[test]
    fn kit_half_resolution_is_on_by_default_and_scriptable() {
        let mut a = crate::Operandi::empty();
        assert!(a.viewport_preferences.kit_half_res_moving);
        a.execute("pref.value display.kit_half_res_moving false");
        assert!(!a.viewport_preferences.kit_half_res_moving, "{}", a.status);
        // A file from before the preference loads with it on.
        let old: ViewportPreferences =
            serde_json::from_str(r#"{"version":2,"workplane_opacity":40}"#).unwrap();
        assert!(old.kit_half_res_moving);
    }
    #[test]
    fn work_plane_display_is_off_by_default_and_saved() {
        // Jason, 2026-11-23: the work plane has its own display switch,
        // apart from the ground grid, and it starts off.
        assert!(!ViewportPreferences::default().workplane_display);
        let root =
            std::env::temp_dir().join(format!("operandi-workplane-display-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("viewport-display.json");
        // A file saved before the switch existed loads with it off.
        fs::write(&path, r#"{"version":1,"workplane_opacity":40}"#).unwrap();
        let old = ViewportPreferences::load(&path);
        assert_eq!(old.workplane_opacity, 40);
        assert!(!old.workplane_display);
        let on = ViewportPreferences {
            workplane_display: true,
            ..Default::default()
        };
        on.save(&path).unwrap();
        assert!(ViewportPreferences::load(&path).workplane_display);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn card_memory_preferences_roundtrip_and_old_files_keep_the_default() {
        let dir = std::env::temp_dir().join(format!("operandi-card-prefs-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("viewport-display.json");
        fs::write(&path, r#"{"version":1}"#).unwrap();
        let mut prefs = ViewportPreferences::load(&path);
        assert_eq!(prefs.items_over_card_memory, ItemsOverMemory::ShowAsBoxes);
        assert_eq!(prefs.limit_card_memory_gb, None);
        fs::write(&path, r#"{"version":1,"limit_card_memory_gb":0}"#).unwrap();
        assert_eq!(ViewportPreferences::load(&path).limit_card_memory_gb, None);
        fs::write(&path, r#"{"version":1,"limit_card_memory_gb":12}"#).unwrap();
        prefs = ViewportPreferences::load(&path);
        assert_eq!(prefs.limit_card_memory_gb, Some(12));
        assert_eq!(prefs.version, 2);
        prefs.items_over_card_memory = ItemsOverMemory::DontShow;
        for gb in [Some(12), Some(0), None] {
            prefs.limit_card_memory_gb = gb;
            prefs.save(&path).unwrap();
            assert_eq!(ViewportPreferences::load(&path), prefs);
        }
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn card_memory_mode_and_manual_cap_are_scriptable() {
        let mut app = crate::Operandi::empty();
        for (value, expected) in [("12.0", Some(12)), ("0", Some(0)), ("null", None)] {
            app.execute(&format!("pref.value display.limit_card_memory_gb {value}"));
            assert_eq!(app.viewport_preferences.limit_card_memory_gb, expected);
            app.execute("pref.value display.limit_card_memory_gb ?");
            assert_eq!(app.status, value.trim_end_matches(".0"));
        }
    }

    #[test]
    fn manual_card_memory_row_only_appears_in_advanced() {
        use crate::form::rows;
        use eframe::egui::{self, epaint::Shape};

        fn collect_text(shape: &Shape, labels: &mut Vec<String>) {
            match shape {
                Shape::Text(text) => labels.push(text.galley.text().into()),
                Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect_text(shape, labels)),
                _ => {}
            }
        }

        let mut app = crate::Operandi::empty();
        let ctx = egui::Context::default();
        let saved = rows::folds();
        for (open, limit) in [(false, Some(12)), (true, None), (true, Some(12))] {
            rows::set_folds(open.then(|| "Advanced".to_owned()).into_iter().collect());
            app.viewport_preferences.limit_card_memory_gb = limit;
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(900., 720.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.display_page(ui));
                },
            );
            let mut labels = Vec::new();
            for shape in output.shapes {
                collect_text(&shape.shape, &mut labels);
            }
            let index = |label: &str| labels.iter().position(|text| text == label);
            let advanced = index("Advanced").unwrap();
            assert!(index("Items Over Card Memory").unwrap() < advanced);
            assert_eq!(index("Limit Card Memory").is_some(), open);
            let number = index("Card Memory Limit");
            assert_eq!(number.is_some(), open && limit.is_some());
            if let Some(number) = number {
                assert!(number > advanced);
            }
        }
        rows::set_folds(saved);
    }

    use std::fs;
    #[test]
    fn opacity_roundtrip_rejects_invalid_preferences_and_preserves_files_on_failure() {
        let root = std::env::temp_dir().join(format!(
            "operandi-opacity-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let path = root.join("viewport-display.json");
        assert_eq!(ViewportPreferences::load(&path).workplane_opacity, 25);
        for opacity in [0, 25, 50, 100] {
            let p = ViewportPreferences {
                workplane_opacity: opacity,
                ..Default::default()
            };
            p.save(&path).unwrap();
            assert_eq!(ViewportPreferences::load(&path), p);
        }
        let original = fs::read(&path).unwrap();
        assert!(
            ViewportPreferences {
                workplane_opacity: 101,
                ..Default::default()
            }
            .save(&path)
            .is_err()
        );
        assert_eq!(fs::read(&path).unwrap(), original);
        let temp = path.with_extension(format!("json.tmp-{}", std::process::id()));
        fs::write(&temp, b"preexisting").unwrap();
        assert!(ViewportPreferences::default().save(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::read(&temp).unwrap(), b"preexisting");
        for invalid in [
            r#"{"version":2,"workplane_opacity":25}"#,
            r#"{"version":1,"workplane_opacity":200}"#,
            "invalid",
        ] {
            fs::write(&path, invalid).unwrap();
            assert_eq!(
                ViewportPreferences::load(&path),
                ViewportPreferences::default()
            );
        }
        fs::remove_dir_all(root).unwrap();
    }
}
