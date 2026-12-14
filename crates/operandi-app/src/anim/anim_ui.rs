//! The app's side of animation (BEHAVIOR-TIME-KEYS TK-60..66,
//! BEHAVIOR-TIMELINE TL-70/71): the Input Map actions for the animation
//! keys, playback each frame, the status-light requests from property
//! rows, and the jobs only the app can run: Render Frame Range with
//! Cycles and the viewport Playblast.
//!
//! Every action runs one of core's `operandi.time.*` / `operandi.key.*`
//! lines (UIC-160), so a key, a button, a menu entry and a typed line do
//! the same thing.
use crate::command_handlers::Commands;
use crate::*;
use operandi_core::animation::{self, AnimRequest, ChannelKey, PlayblastCamera, PlayblastFormat};
use operandi_core::command_registry::{self as table, Area};
use operandi_core::command_runtime::Call;
use std::time::Instant;

use super::playblast_alpha::AlphaCapture;
use crate::anim_keys::ACTIONS;

fn run_action(a: &mut Operandi, c: &Call<'_>) {
    if let Some(line) = crate::anim_keys::action_line(c.entry.name) {
        a.execute_line(line);
    }
}

const TIMELINE_ARGS: &[table::Arg] = &[table::opt(
    "open",
    table::ArgType::Choice(&["tall", "true", "false"]),
    table::Unit::None,
    None,
)];
const GRAPH_OPEN_ARGS: &[table::Arg] = &[table::opt(
    "open",
    table::ArgType::Choice(&["true", "false"]),
    table::Unit::None,
    None,
)];
const TOGGLE: table::ArgType = table::ArgType::Choice(&["toggle", "true", "false"]);
const GRAPH_VIEW_ARGS: &[table::Arg] = &[
    table::opt(
        "fit",
        table::ArgType::Choice(&["all", "selected", "time", "values", "visible"]),
        table::Unit::None,
        None,
    ),
    table::opt("normalise", TOGGLE, table::Unit::None, None),
    table::opt("stacked", TOGGLE, table::Unit::None, None),
    table::opt("isolate", TOGGLE, table::Unit::None, None),
    table::opt("velocity", TOGGLE, table::Unit::None, None),
    table::opt("shadow", TOGGLE, table::Unit::None, None),
    table::opt("animatedOnly", TOGGLE, table::Unit::None, None),
    table::opt("lock", TOGGLE, table::Unit::None, None),
    table::opt("link", TOGGLE, table::Unit::None, None),
    table::opt("boxScale", TOGGLE, table::Unit::None, None),
    table::opt("retime", TOGGLE, table::Unit::None, None),
    table::opt("speed", TOGGLE, table::Unit::None, None),
    table::opt("rows", table::ArgType::Int, table::Unit::None, None),
    table::opt("rowOffset", table::ArgType::Int, table::Unit::None, None),
];
const DIALOG_ARGS: &[table::Arg] = &[table::opt(
    "kind",
    table::ArgType::Choice(&["ranges", "settings", "render", "playblast"]),
    table::Unit::None,
    None,
)];

/// App commands: the key actions above, the Animate menu's dialogs.
pub(crate) fn register(r: &mut Commands) {
    let names: Vec<&str> = ACTIONS.iter().map(|(name, _, _)| *name).collect();
    crate::command_handlers::on_words(r, &names, run_action);
    r.add_host_command(
        table::script(
            "operandi.anim.timeline",
            Area::View,
            "Shows or hides the timeline strip (TK-70); open:tall shows it tall with markers and tracks, as the Animate layout does (TL-01).",
        )
        .args(TIMELINE_ARGS)
        .operandi()
        .ui(),
        |a, c| match c.rest.trim() {
            "open:tall" => a.timeline.open_tall(),
            "open:true" => a.timeline.open = true,
            "open:false" => a.timeline.open = false,
            _ => a.timeline.open = !a.timeline.open,
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    r.add_host_command(
        table::script(
            "operandi.graph.open",
            Area::View,
            "Opens or closes the Graph Editor (GE-01).",
        )
        .args(GRAPH_OPEN_ARGS)
        .operandi()
        .ui(),
        |a, c| {
            a.graph.open = match c.rest.trim() {
                "open:true" => true,
                "open:false" => false,
                _ => !a.graph.open,
            }
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    r.add_host_command(
        table::script(
            "operandi.anim.editors",
            Area::View,
            "Animation Editors: opens the tall timeline (track rows) and the Graph Editor (with its channel list) together (GE-01).",
        )
        .operandi()
        .ui(),
        |a, _| {
            a.timeline.open_tall();
            a.graph.open = true;
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    r.add_host_command(
        table::script(
            "operandi.graph.view",
            Area::View,
            "The Graph Editor's view: fit (all, selected, time, values, visible; GE-21), Normalised, Stacked (GE-82), Isolate (GE-X6), Velocity (GE-81), Shadow, Animated Only and Lock (GE-11).",
        )
        .args(GRAPH_VIEW_ARGS)
        .operandi()
        .ui(),
        |a, c| a.graph_view(c.rest),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    r.add_host_command(
        table::script(
            "operandi.anim.dialog",
            Area::View,
            "Opens an Animate menu dialog: kind:ranges (Time Ranges…), settings, render (Render Frame Range…) or playblast (Playblast…); OK runs one command (UIC-80, UIC-162).",
        )
        .args(DIALOG_ARGS)
        .operandi()
        .ui(),
        |a, c| {
            let kind = c.rest.trim().trim_start_matches("kind:");
            a.open_anim_dialog(kind);
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
}

/// An Animate menu dialog (UIC-80..97): its rows, and how OK builds its
/// one command line.
pub(crate) struct AnimDialog {
    kind: String,
    title: &'static str,
    /// The command's arguments, in the order the rows show them.
    args: Vec<String>,
    /// A dropdown's argument values, by its row key, in its options' order
    /// (#705: Camera, Size and Format are chosen, not typed).
    choices: Vec<(&'static str, Vec<String>)>,
    /// The shared command dialog showing the rows (#50: these were plain
    /// windows, against UIC-81..85). Time Settings has none: its rows
    /// apply as they change, so it keeps its own window.
    pub(crate) form: Option<form::Dialog>,
}

impl AnimDialog {
    /// The one command OK runs: the dialog's command and each non-empty
    /// row as `arg:value` (braced when it has spaces). A dropdown gives
    /// its option's argument value, a checkbox true or false.
    pub(crate) fn command_line(&self) -> String {
        let command = match self.kind.as_str() {
            "ranges" => "operandi.time.settings",
            "render" => "operandi.render.frameRange",
            _ => "operandi.view.playblast",
        };
        let mut line = command.to_owned();
        let Some(form) = &self.form else {
            return line;
        };
        for arg in &self.args {
            // UIC-92: greyed options don't apply to the submitted command.
            if form
                .rows
                .iter()
                .any(|r| r.key == *arg && !r.when.holds(&form.values))
            {
                continue;
            }
            let v = match form.values.get(arg) {
                Some(form::Value::Text(t)) => t.trim().to_owned(),
                Some(form::Value::Bool(b)) => b.to_string(),
                Some(form::Value::Number(n)) => format!("{n}"),
                Some(form::Value::Choice(i)) => self
                    .choices
                    .iter()
                    .find(|(key, _)| key == arg)
                    .and_then(|(_, values)| values.get(*i))
                    .cloned()
                    .unwrap_or_default(),
                _ => String::new(),
            };
            if v.is_empty() {
                continue;
            }
            if v.contains(' ') {
                line.push_str(&format!(" {arg}:{{{v}}}"));
            } else {
                line.push_str(&format!(" {arg}:{v}"));
            }
        }
        line
    }
}

/// Playblast's Size choices (#705): label and multiplier.
const PLAYBLAST_SIZES: &[(&str, &str)] = &[
    ("25 %", "0.25"),
    ("50 %", "0.5"),
    ("100 %", "1"),
    ("150 %", "1.5"),
    ("200 %", "2"),
];
/// Playblast's Format choices (#705): label and `format` value.
const PLAYBLAST_FORMATS: &[(&str, &str)] = &[
    ("MP4 Movie (H.264)", "mp4"),
    ("MOV Movie (ProRes)", "mov"),
    ("PNG Image Sequence", "images"),
];

/// A running frame render or playblast.
pub(crate) struct Job {
    playblast: bool,
    pub(crate) frames: Vec<i64>,
    next: usize,
    pub(crate) folder: PathBuf,
    name: String,
    /// Render: what `render.finished` was when this frame's render began.
    started: Option<u64>,
    /// Playblast: the frame whose screenshot is on its way.
    shot: Option<i64>,
    scale: f32,
    open: bool,
    samples: Option<u32>,
    size: Option<[u32; 2]>,
    camera: Option<u64>,
    /// The time to go back to afterwards.
    restore: operandi_core::time_tick::Tick,
    written: Vec<PathBuf>,
    /// Playblast: the movie the frames become (TL-71), the frames then
    /// going in a hidden folder beside it (or `<name>_frames` to keep).
    movie: Option<PathBuf>,
    pub(crate) fps: f64,
    /// Playblast: frames numbered 0, 1, 2.. for the encoder (any start
    /// frame, negative too), not by their frame number.
    sequential: bool,
    /// Playblast: crop the view to this picture shape (width ÷ height),
    /// as the Camera view's render frame sits in it.
    pub(crate) aspect: Option<f32>,
    /// Playblast: the exact picture size written (before nothing else).
    pub(crate) target: Option<[u32; 2]>,
    /// Playblast: the view's camera to put back when the job ends.
    restore_camera: Option<crate::camera::Camera>,
    /// Playblast: keep the frames beside the movie.
    keep: bool,
    /// Playblast: the first frame's size, for the encoder's bitrate.
    shot_size: Option<[u32; 2]>,
    /// Playblast: every `step`th frame is recorded (Playblast+).
    pub(crate) step: u32,
    /// Playblast: burn the frame numbers into the movie (Playblast+).
    pub(crate) burn_in: bool,
    /// Playblast: a transparent background (#807): each frame is the
    /// view's own picture, read from the graphics card
    /// (playblast_alpha.rs).
    pub(super) alpha: Option<AlphaCapture>,
}

impl Job {
    /// Where frame number `frame` (the `index`th of the job) is written.
    fn path(&self, index: usize, frame: i64) -> PathBuf {
        if self.sequential {
            self.folder.join(format!("{}_{index:05}.png", self.name))
        } else {
            frame_path(&self.folder, &self.name, frame)
        }
    }
}

/// A playblast screenshot's tag.
struct PlayblastShot(i64);

/// A movie encode on its own thread: the movie and the encoder used.
type Encoding = std::thread::JoinHandle<std::result::Result<(PathBuf, String), String>>;

/// Per-app animation UI state.
#[derive(Default)]
pub(crate) struct AnimUi {
    /// When playback steps the scene (TK-61, playback_clock.rs).
    clock: crate::anim::playback_clock::PlaybackClock,
    pub(crate) job: Option<Job>,
    pub(crate) dialog: Option<AnimDialog>,
    /// The scene time last frame, and whether it differs this frame (a
    /// scrub): the viewport then draws moved items through a matrix.
    seen_time: Option<operandi_core::time_tick::Tick>,
    pub(crate) time_moved: bool,
    /// A playblast movie being encoded (the movie and the encoder used),
    /// and whether to open it.
    encoding: Option<(Encoding, bool)>,
}

/// `name_0000.png` in `folder`.
pub(crate) fn frame_path(folder: &std::path::Path, name: &str, frame: i64) -> PathBuf {
    let sign = if frame < 0 { "-" } else { "" };
    folder.join(format!("{name}_{sign}{:04}.png", frame.abs()))
}

impl Operandi {
    fn open_anim_dialog(&mut self, kind: &str) {
        use form::{Row, Unit, When};
        let s = &self.editor.scene;
        let rate = s.time.rate;
        let f = |t: operandi_core::time_tick::Tick| {
            format!("{}", animation::frames(rate, t).round() as i64)
        };
        let (r0, r1) = animation::current_range(s);
        let folder = self
            .job_folder(None)
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        // UIC-116: Browse… sits right under the Folder field, when this
        // app has a folder panel.
        let has_panel = self.chooser.is_some() || self.native_panels;
        let browse = || {
            Row::button("browse", "Browse…")
                .when(if has_panel { When::Always } else { When::Never })
                .tip("Pick the folder in a folder panel")
        };
        let text = |arg: &str, label: &str, value: String| Row::text(arg, label, &value).fresh();
        // Frame numbers are whole-number fields, so they drag like every
        // other number (they were text boxes the arrows couldn't move;
        // field sweep, 2026-12-14). The command reads them as before.
        let frame = |arg: &str, label: &str, value: String| {
            Row::number(arg, label, Unit::Count, value.parse().unwrap_or(0.)).fresh()
        };
        let mut choices = Vec::new();
        let (title, rows) = match kind {
            "ranges" => (
                "Time Ranges",
                vec![
                    frame("start", "Scene Start", f(s.time.start)),
                    frame("end", "Scene End", f(s.time.end)),
                    frame("rangeStart", "Current Start", f(r0)),
                    frame("rangeEnd", "Current End", f(r1)),
                ],
            ),
            "settings" => ("Time Settings", Vec::new()),
            "render" => (
                "Render Frame Range",
                vec![
                    frame("start", "First Frame", f(r0)),
                    frame("end", "Last Frame", f(r1)),
                    text("folder", "Folder", folder),
                    browse(),
                    text("name", "File Name", "Render".into()),
                ],
            ),
            "playblast" => {
                // #705: Camera lists the view, the render camera and every
                // camera in the scene; it starts at the view each time, as
                // the cameras differ between scenes.
                let mut cameras = vec![("Active View".to_owned(), "view".to_owned())];
                if let Some(id) = s.render_camera() {
                    let name = s.item(id).map_or("", |i| i.name.as_str());
                    cameras.push((format!("Render Camera ({name})"), "render".into()));
                }
                cameras.extend(
                    s.items
                        .iter()
                        .filter(|i| i.camera.is_some())
                        .map(|i| (i.name.clone(), i.id.to_string())),
                );
                let labels: Vec<&str> = cameras.iter().map(|(l, _)| l.as_str()).collect();
                let camera = Row::choice("camera", "Camera", &labels, 0).fresh().tip(
                    "Record the 3D view as it is, or look through a camera at its render size",
                );
                choices.push(("camera", cameras.iter().map(|(_, v)| v.clone()).collect()));
                let pair = |list: &'static [(&'static str, &'static str)]| -> (Vec<&'static str>, Vec<String>) {
                    list.iter().map(|(l, v)| (*l, v.to_string())).unzip()
                };
                let (size_labels, sizes) = pair(PLAYBLAST_SIZES);
                choices.push(("scale", sizes));
                let (format_labels, formats) = pair(PLAYBLAST_FORMATS);
                // UIC-92/93: only MOV and PNG carry alpha. Use the same
                // choices as command submission so reordering stays safe.
                let alpha_formats = formats
                    .iter()
                    .enumerate()
                    .filter_map(|(i, format)| (format != "mp4").then_some(i))
                    .collect();
                choices.push(("format", formats));
                (
                    "Playblast",
                    vec![
                        frame("start", "First Frame", f(r0)),
                        frame("end", "Last Frame", f(r1)),
                        camera,
                        Row::choice("scale", "Size", &size_labels, 2)
                            .tip("The picture's size: the view's, or the camera's render size, times this"),
                        Row::choice("format", "Format", &format_labels, 0)
                            .tip("A movie needs ffmpeg; without it the PNG images are kept"),
                        // UIC-87: the shared form lays out the checkbox.
                        Row::check("alpha", "Transparent Background", false)
                            .when(When::ChoiceIn("format", alpha_formats))
                            .tip("Leave out the background and the grid: the frames carry alpha, for laying the playblast over other footage. MOV or PNG only"),
                        Row::number("step", "Frame Step", Unit::Count, 1.)
                            .range(1., 100.)
                            .tip("Record every nth frame"),
                        Row::check("burnIn", "Frame Numbers", false)
                            .tip("Burn each frame's number into the movie"),
                        text("folder", "Folder", folder),
                        browse(),
                        text(
                            "name",
                            "File Name",
                            crate::playblast_output::DEFAULT_TEMPLATE.into(),
                        )
                        .tip("Tokens: <scene> <camera> <date> <time> <v> (the next free version)"),
                    ],
                )
            }
            other => {
                self.status = format!("No animation dialog {other}");
                return;
            }
        };
        let args = rows
            .iter()
            .filter(|r| r.key != "browse")
            .map(|r| r.key.clone())
            .collect();
        let form = (kind != "settings").then(|| self.form_dialog(title, rows));
        self.anim_ui.dialog = Some(AnimDialog {
            kind: kind.to_owned(),
            title,
            args,
            choices,
            form,
        });
    }

    /// The folder panel's answer for the open Render Frame Range or
    /// Playblast dialog (#705).
    pub(crate) fn anim_dialog_folder(&mut self, folder: &std::path::Path) {
        if let Some(form) = self.anim_ui.dialog.as_mut().and_then(|d| d.form.as_mut()) {
            form.values
                .set("folder", form::Value::Text(folder.display().to_string()));
        }
    }

    fn anim_dialog(&mut self, ctx: &Context) {
        let Some(mut d) = self.anim_ui.dialog.take() else {
            return;
        };
        let done = if let Some(mut form) = d.form.take() {
            // UIC-81..85: the shared dialog, as every other command's.
            let outcome = self.show_form(ctx, &mut form);
            d.form = Some(form);
            match outcome {
                form::Outcome::Ok => Some(true),
                form::Outcome::Cancel => Some(false),
                _ => None,
            }
        } else {
            // Time Settings: its rows apply as they change.
            let mut open = true;
            egui::Window::new(d.title)
                .collapsible(false)
                .resizable(false)
                .open(&mut open)
                .show(ctx, |ui| self.time_settings(ui));
            (!open).then_some(false)
        };
        let browse = d.form.as_mut().is_some_and(|f| f.take_clicked("browse"));
        match done {
            Some(true) => {
                let line = d.command_line();
                self.execute(&line);
            }
            Some(false) => {}
            None => self.anim_ui.dialog = Some(d),
        }
        // After the dialog is back in place, so the answer can fill it in.
        if browse && self.anim_ui.dialog.is_some() {
            let start = self
                .anim_ui
                .dialog
                .as_ref()
                .and_then(|d| d.form.as_ref())
                .map(|f| PathBuf::from(f.values.text("folder").trim()))
                .unwrap_or_default();
            self.choose(
                crate::file_chooser::Choose::Folder {
                    folder: start,
                    title: "Choose the output folder",
                },
                crate::file_chooser::Purpose::AnimFolder,
            );
        }
    }

    /// Once a frame, before drawing: playback, row-light requests, jobs.
    pub(crate) fn anim_frame(&mut self, ctx: &Context) {
        for request in crate::form::rows::take_anim_requests() {
            self.execute(&request);
        }
        // RG-24's one-off hint, and Compensation kept in the preferences.
        if let Some(note) = self.editor.anim.note.take() {
            self.status = note;
        }
        if self.editor.rig_compensation != self.undo_autosave.rig_compensation {
            self.undo_autosave.rig_compensation = self.editor.rig_compensation;
            self.save_undo_autosave();
        }
        self.tick_playback(ctx);
        self.physics_tick(ctx);
        self.prebuild_surfaces(ctx);
        let requests = std::mem::take(&mut self.editor.anim.requests);
        for r in requests {
            self.start_job(r);
        }
        self.run_job(ctx);
        // Pass batch renders (render_passes_ui.rs).
        self.pass_frame();
        self.poll_encoding();
        self.anim_dialog(ctx);
        // The timeline's and graph editor's one-value dialogs.
        self.timeline_dialog(ctx);
        self.graph_editor_window(ctx);
        self.channel_links_window(ctx);
        self.setup_outline(ctx);
        self.schematic_window(ctx);
        self.skeleton_window(ctx);
    }

    /// SK-01: in Setup mode every 3D view gets a yellow outline.
    fn setup_outline(&self, ctx: &Context) {
        if !self.editor.scene.animation.setup || !crate::anim_switch::enabled() {
            return;
        }
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("setup-outline"),
        ));
        let yellow = crate::form::status::edited_yellow();
        for r in self
            .view_rects
            .values()
            .chain(std::iter::once(&self.viewport_rect))
        {
            if r.is_positive() {
                painter.rect_stroke(
                    r.shrink(1.),
                    0.,
                    egui::Stroke::new(2.0f32, yellow),
                    egui::StrokeKind::Inside,
                );
            }
        }
    }

    /// TK-60/61/64: advance playback; no undo steps, and only the final
    /// time goes into the history when it stops.
    fn tick_playback(&mut self, ctx: &Context) {
        let t = self.editor.scene.time.current;
        // #706: a playblast poses a frame, then waits a frame for its
        // screenshot. Counted as a scrub, the waiting frames drew the
        // moved items through the scrub path while the posed (recorded)
        // frames drew them exactly, so the view flipped between the two
        // every frame and shook, though the movie was smooth. While a
        // playblast runs every frame draws the way the recorded ones do.
        let moved = self
            .anim_ui
            .seen_time
            .replace(t)
            .is_some_and(|seen| seen != t);
        self.anim_ui.time_moved = moved && !self.playblasting();
        let Some(backwards) = self.editor.anim.playing else {
            if self.anim_ui.clock.stop() {
                let frame = self.editor.scene.time.current_frame();
                self.execute(&format!("operandi.time.set frame:{frame}"));
            }
            return;
        };
        // #768: a heavy scene doesn't step on every frame, so the UI and
        // navigation keep drawing in between (playback_clock.rs).
        let s = &self.editor.scene;
        let pace = crate::anim::playback_clock::Pace {
            fps: s.time.rate.as_f64(),
            real_time: s.animation.settings.real_time,
            snap: s.animation.settings.snap,
            input: self.navigation.is_some()
                || ctx.input(|i| i.pointer.any_down() || !i.events.is_empty()),
        };
        let step = self.anim_ui.clock.tick(Instant::now(), pace);
        if step > 0. {
            let s = &self.editor.scene;
            let start = self.editor.anim.play_start.unwrap_or(s.time.current);
            let (t, stop) = animation::playback_step(s, s.time.current, start, step, backwards);
            let frame = s.time.rate.frame_at(t);
            // Simulations step on a worker; play waits for their frames.
            if backwards || !self.physics_hold_playback(ctx, frame) {
                let _ = self.editor.set_current_time(t, true);
                if stop {
                    self.editor.anim.playing = None;
                }
            }
        }
        if self.editor.anim.playing.is_some() {
            ctx.request_repaint();
        }
    }

    fn job_folder(&self, folder: Option<String>) -> std::result::Result<PathBuf, String> {
        if let Some(f) = folder {
            return Ok(PathBuf::from(f));
        }
        if let Some(f) = self.project_folder(crate::project_files::RENDERS) {
            return Ok(f);
        }
        crate::render_ui::render_folder()
    }

    fn start_job(&mut self, request: AnimRequest) {
        let (playblast, start, end, folder, name) = match &request {
            AnimRequest::Cancel => {
                if let Some(mut job) = self.anim_ui.job.take() {
                    self.restore_job_view(&mut job);
                    self.status = format!("Stopped after {} frames", job.next);
                }
                return;
            }
            AnimRequest::RenderRange {
                start,
                end,
                folder,
                name,
                ..
            } => (false, *start, *end, folder.clone(), name.clone()),
            AnimRequest::Playblast {
                start,
                end,
                folder,
                name,
                ..
            } => (true, *start, *end, folder.clone(), name.clone()),
        };
        if self.anim_ui.job.is_some() {
            self.status = "A frame render or playblast is already running".into();
            return;
        }
        if !playblast && self.render.busy() {
            self.status = "A render is already running".into();
            return;
        }
        if matches!(request, AnimRequest::Playblast { alpha: true, .. })
            && let Err(e) = self.alpha_view_gpu(self.active_view)
        {
            self.status = format!("Playblast: {e}");
            return;
        }
        let folder = match self.job_folder(folder) {
            Ok(f) => f,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        if let Err(e) = std::fs::create_dir_all(&folder) {
            self.status = format!("{}: {e}", folder.display());
            return;
        }
        let fps = self.editor.scene.time.rate.as_f64();
        let mut job = Job {
            playblast,
            frames: (start..=end).collect(),
            next: 0,
            folder: folder.clone(),
            name,
            started: None,
            shot: None,
            scale: 1.,
            open: false,
            samples: None,
            size: None,
            camera: None,
            restore: self.editor.scene.time.current,
            written: Vec::new(),
            movie: None,
            fps,
            sequential: false,
            aspect: None,
            target: None,
            restore_camera: None,
            keep: false,
            shot_size: None,
            step: 1,
            burn_in: false,
            alpha: None,
        };
        match request {
            AnimRequest::RenderRange {
                samples,
                size,
                camera,
                ..
            } => {
                job.samples = samples;
                job.size = size;
                job.camera = camera;
            }
            AnimRequest::Playblast {
                scale,
                open,
                format,
                camera,
                size,
                keep,
                step,
                burn_in,
                alpha,
                ..
            } => {
                job.frames = (start..=end).step_by(step.max(1) as usize).collect();
                job.fps = fps / f64::from(step.max(1));
                job.step = step.max(1);
                job.burn_in = burn_in;
                job.alpha = alpha.then_some(AlphaCapture {
                    view: self.active_view,
                    drawn: None,
                });
                job.scale = scale;
                job.open = open;
                job.keep = keep;
                if let Err(e) = self.prepare_playblast(&mut job, format, camera, size) {
                    self.restore_job_view(&mut job);
                    self.status = format!("Playblast: {e}");
                    return;
                }
            }
            AnimRequest::Cancel => unreachable!(),
        }
        self.editor.anim.playing = None;
        self.editor.anim.progress = Some((0, job.frames.len(), job.folder.display().to_string()));
        self.anim_ui.job = Some(job);
    }

    /// TL-71 with Playblast+'s output: look through the camera, settle the
    /// picture's shape and size, name the result (never overwriting one)
    /// and make its frames folder.
    fn prepare_playblast(
        &mut self,
        job: &mut Job,
        format: PlayblastFormat,
        camera: Option<PlayblastCamera>,
        size: Option<[u32; 2]>,
    ) -> std::result::Result<(), String> {
        let scene = &self.editor.scene;
        let camera = match camera {
            None => None,
            Some(PlayblastCamera::Render) => Some(
                scene
                    .render_camera()
                    .ok_or("the scene has no render camera")?,
            ),
            Some(PlayblastCamera::Item(id)) => Some(id),
        };
        if let Some(id) = camera {
            let before = self.camera.clone();
            self.look_through(id)?;
            job.restore_camera = Some(before);
        }
        let scene = &self.editor.scene;
        // The camera the view looks through now, if any: its render frame
        // is the picture (the dimmed band around it is left out).
        let through = self.camera.through.then(|| self.through_camera()).flatten();
        let camera_name = match through {
            Some(id) => scene
                .item(id)
                .map_or_else(|| "camera".to_owned(), |i| i.name.clone()),
            None if self.through_light().is_some() => "light".into(),
            None => format!("{:?}", self.camera.view).to_lowercase(),
        };
        let render_size = through.map(|id| crate::camera_light_ui::camera_render_size(scene, id));
        let picture = size.or(if camera.is_some() { render_size } else { None });
        job.aspect = picture
            .or(render_size)
            .map(|[w, h]| w as f32 / h.max(1) as f32);
        job.target = picture.map(|[w, h]| {
            let s = |v: u32| ((v as f32 * job.scale).round() as u32).max(16);
            [s(w), s(h)]
        });
        let scene_name = self.path.as_ref().and_then(|p| p.file_stem()).map_or_else(
            || "untitled".to_owned(),
            |s| s.to_string_lossy().into_owned(),
        );
        let base = crate::playblast_output::resolve_name(
            &job.folder,
            &job.name,
            &scene_name,
            &camera_name,
        );
        let container = match format {
            PlayblastFormat::Mp4 => Some(crate::playblast_output::Container::Mp4),
            PlayblastFormat::Mov => Some(crate::playblast_output::Container::Mov),
            PlayblastFormat::Images => None,
        };
        // TL-71: a movie, when asked for and ffmpeg is here; its frames go
        // in a hidden folder that goes once the movie is written.
        job.movie = match container {
            Some(c) if ffmpeg().is_some() => {
                Some(job.folder.join(format!("{base}.{}", c.extension())))
            }
            Some(_) => {
                self.status = "No ffmpeg found: the playblast is a PNG sequence instead".into();
                None
            }
            None => None,
        };
        job.sequential = job.movie.is_some();
        let frames = if job.movie.is_some() && !job.keep {
            job.folder.join(format!(".{base}-frames"))
        } else {
            job.folder.join(format!("{base}_frames"))
        };
        std::fs::create_dir(&frames).map_err(|e| format!("{}: {e}", frames.display()))?;
        job.folder = frames;
        job.name = base;
        Ok(())
    }

    /// TL-70/71: one step of the running job each frame.
    fn run_job(&mut self, ctx: &Context) {
        let Some(mut job) = self.anim_ui.job.take() else {
            return;
        };
        ctx.request_repaint();
        if job.playblast {
            if let Err(e) = self.playblast_step(ctx, &mut job) {
                self.restore_job_view(&mut job);
                self.status = format!("Playblast: {e}");
                return;
            }
        } else {
            self.render_step(&mut job);
        }
        self.editor.anim.progress =
            Some((job.next, job.frames.len(), job.folder.display().to_string()));
        if job.next >= job.frames.len() {
            self.restore_job_view(&mut job);
            self.status = format!(
                "{} {} frames to {}",
                if job.playblast {
                    "Playblast:"
                } else {
                    "Rendered"
                },
                job.written.len(),
                job.folder.display()
            );
            if let (true, Some(movie), Some(ffmpeg)) = (job.playblast, job.movie.clone(), ffmpeg())
                && !job.written.is_empty()
            {
                // Encode off the UI thread, then open (TL-71).
                let (folder, name, fps) = (job.folder.clone(), job.name.clone(), job.fps);
                let options = crate::playblast_output::EncodeOptions {
                    size: job.shot_size.unwrap_or([1920, 1080]),
                    keep: job.keep,
                    burn_in: job.burn_in.then(|| crate::playblast_output::BurnIn {
                        first: job.frames.first().copied().unwrap_or_default(),
                        step: job.step,
                    }),
                    alpha: job.alpha.is_some(),
                };
                self.status = format!("Playblast: writing {}…", movie.display());
                self.anim_ui.encoding = Some((
                    std::thread::spawn(move || {
                        crate::playblast_output::encode(
                            &ffmpeg, &folder, &name, fps, &movie, options,
                        )
                    }),
                    job.open,
                ));
                return;
            }
            if job.playblast
                && job.open
                && let Some(first) = job.written.first()
            {
                open_in_system(first);
            }
            return;
        }
        self.anim_ui.job = Some(job);
    }

    fn restore_job_view(&mut self, job: &mut Job) {
        let _ = self.editor.set_current_time(job.restore, false);
        if let Some(camera) = job.restore_camera.take() {
            match &job.alpha {
                Some(capture) if capture.view != self.active_view => {
                    if let Some(saved) = self.cameras.get_mut(&capture.view) {
                        *saved = camera;
                    }
                }
                _ => self.camera = camera,
            }
        }
        self.editor.anim.progress = None;
    }

    /// TL-71: a playblast is drawing its frames (the view hides its
    /// overlays meanwhile).
    pub(crate) fn playblasting(&self) -> bool {
        self.anim_ui.job.as_ref().is_some_and(|j| j.playblast)
    }

    /// The movie encode finished: report it and open it.
    fn poll_encoding(&mut self) {
        let done = self
            .anim_ui
            .encoding
            .as_ref()
            .is_some_and(|(h, _)| h.is_finished());
        if !done {
            return;
        }
        let Some((handle, open)) = self.anim_ui.encoding.take() else {
            return;
        };
        match handle.join() {
            Ok(Ok((movie, codec))) => {
                self.status = format!("Playblast: {} ({codec})", movie.display());
                if open {
                    open_in_system(&movie);
                }
            }
            Ok(Err(e)) => self.status = format!("Playblast: {e}"),
            Err(_) => self.status = "Playblast: the movie encoder stopped".into(),
        }
    }

    fn render_step(&mut self, job: &mut Job) {
        if self.render.busy() {
            return;
        }
        if let Some(started) = job.started.take() {
            if self.render.finished > started {
                if let Some(Err(e)) = &self.render.last {
                    self.status = format!("Frame {}: {e}", job.frames[job.next]);
                    job.next = job.frames.len();
                    return;
                }
                job.written
                    .push(frame_path(&job.folder, &job.name, job.frames[job.next]));
                job.next += 1;
            }
            if job.next >= job.frames.len() {
                return;
            }
        }
        let frame = job.frames[job.next];
        let t = self.editor.scene.time.rate.tick_of(frame);
        let _ = self.editor.set_current_time(t, true);
        self.render.overrides = Some(crate::render_ui::RenderOverrides {
            size: job.size,
            samples: job.samples,
            path: Some(frame_path(&job.folder, &job.name, frame)),
            camera: job.camera,
            pass: None,
        });
        let before = self.render.finished;
        self.begin_render(self.render.pixels_per_point, false);
        self.render.overrides = None;
        if !self.render.busy() {
            self.status = format!("Frame {frame}: {}", self.status);
            job.next = job.frames.len();
            return;
        }
        job.started = Some(before);
    }

    fn playblast_step(&mut self, ctx: &Context, job: &mut Job) -> std::result::Result<(), String> {
        if let Some(frame) = job.shot {
            let picture = if let Some(capture) = &mut job.alpha {
                let (image, rect, ppp) = self.playblast_view_picture(capture)?;
                Some((std::sync::Arc::new(image), rect, ppp))
            } else {
                playblast_screenshot(ctx, frame)
                    .map(|image| (image, self.viewport_rect, ctx.pixels_per_point()))
            };
            if let Some((image, view, ppp)) = picture {
                let path = job.path(job.next, frame);
                let rect = job.aspect.map_or(view, |aspect| {
                    let picture = self.camera_view_picture(view).unwrap_or(view);
                    crate::camera_props_ui::frame_rect_for(picture, aspect)
                });
                let size = save_view(
                    &image,
                    job.alpha.is_some(),
                    rect,
                    ppp,
                    job.scale,
                    job.target,
                    &path,
                )?;
                job.shot_size.get_or_insert(size);
                job.written.push(path);
                job.shot = None;
                job.next += 1;
            }
            return Ok(());
        }
        let Some(&frame) = job.frames.get(job.next) else {
            return Ok(());
        };
        // Pose this frame for the next viewport draw.
        let t = self.editor.scene.time.rate.tick_of(frame);
        self.editor.set_current_time(t, true)?;
        job.shot = Some(frame);
        if let Some(capture) = &mut job.alpha {
            capture.drawn = None;
        } else {
            ctx.send_viewport_cmd_to(
                egui::ViewportId::ROOT,
                ViewportCommand::Screenshot(egui::UserData::new(PlayblastShot(frame))),
            );
        }
        Ok(())
    }

    /// Gives the next property row the status light of `channel` on the
    /// selected items (UIC-112) and makes it keyable (TK-20/24). With no
    /// keys anywhere, the plain None/Constant light by `non_default`.
    pub(crate) fn anim_row(&self, channel: &str, non_default: bool) {
        self.anim_row_names(&[channel.to_owned()], non_default);
    }

    /// UIC-112 for any property row, from the edit it makes (`command` at
    /// the shown value): every panel's shared row helpers call this, so a
    /// keyable row (light, camera, item, environment channels) gets its
    /// light, its key click and its key menu. Rows that aren't keyable are
    /// left as they are.
    pub(crate) fn anim_row_for(&self, command: &Command, non_default: bool) {
        let Some((owner, names)) = animation::channel_of_command(&self.editor.scene, command)
        else {
            return;
        };
        if operandi_core::layer_channels::layer_of(owner).is_some() {
            // An environment material's channel: that one layer's.
            let keys: Vec<ChannelKey> = names.iter().map(|n| ChannelKey::new(owner, n)).collect();
            self.anim_row_keys(&keys, non_default);
        } else {
            self.anim_row_names(&names, non_default);
        }
    }

    /// [`Self::anim_row`] for a row that is several channels (a colour's
    /// components).
    pub(crate) fn anim_row_names(&self, names: &[String], non_default: bool) {
        // The animation switch: no keying on the rows while off (a panel
        // preset still reads which channels the rows are).
        if !crate::anim_switch::enabled() && !crate::form::rows::capturing() {
            return;
        }
        let keys: Vec<ChannelKey> = names.iter().flat_map(|n| self.row_channels(n)).collect();
        self.anim_row_keys(&keys, non_default);
    }

    /// The status light and keying of the next row for exactly `keys`
    /// (the channel panel's rows, CP-50).
    pub(crate) fn anim_row_keys(&self, keys: &[ChannelKey], non_default: bool) {
        if let Some(light) = self.row_light(keys) {
            light.apply(non_default);
        }
    }

    /// The light a row for `keys` shows (UIC-112), worked out ahead of the
    /// row for panels that build rows inside a borrow of `self` (the
    /// material rows). `None` while the animation switch is off.
    pub(crate) fn row_light(&self, keys: &[ChannelKey]) -> Option<RowLight> {
        use crate::form::status::ChannelStatus;
        use operandi_core::channel_state::{self, ChannelState};
        if !crate::anim_switch::enabled() && !crate::form::rows::capturing() {
            return None;
        }
        let s = &self.editor.scene;
        let at = self.editor.key_time();
        let state = |k: &ChannelKey| match channel_state::state(s, k, at) {
            ChannelState::Driven => Some(ChannelStatus::Driven),
            ChannelState::Edited => Some(ChannelStatus::Edited),
            ChannelState::Key => Some(ChannelStatus::Key),
            ChannelState::Animated => Some(ChannelStatus::Animated),
            ChannelState::Driver => Some(ChannelStatus::Driver),
            // None or Constant, by the row's default.
            ChannelState::Static => None,
        };
        let states: Vec<Option<ChannelStatus>> = keys.iter().map(state).collect();
        let status = match states.first() {
            None => None,
            Some(first) if states.iter().all(|x| x == first) => Some(*first),
            Some(_) => Some(Some(ChannelStatus::Mixed)),
        };
        Some(RowLight {
            status: status.flatten(),
            row: crate::form::rows::AnimRow {
                selected: keys
                    .iter()
                    .any(|k| self.editor.anim.selected_channels.contains(k)),
                channels: keys.iter().map(ChannelKey::text).collect(),
                haul: self.row_haul(
                    keys,
                    keys.iter()
                        .any(|k| self.editor.anim.selected_channels.contains(k)),
                ),
            },
        })
    }

    /// The light of a shader layer's settings row labelled `label`
    /// (GitHub #41): its channel (a colour's three) when it can hold keys.
    pub(crate) fn layer_row_light(
        &self,
        layer: operandi_core::shader_tree::NodeId,
        label: &str,
        colour: bool,
    ) -> Option<RowLight> {
        let s = &self.editor.scene;
        let keys: Vec<ChannelKey> = operandi_core::layer_channels::row_names(label, colour)
            .iter()
            .map(|n| ChannelKey::layer(layer, n))
            .collect();
        keys.iter()
            .all(|k| animation::keyable(s, k.item, &k.channel))
            .then(|| self.row_light(&keys))
            .flatten()
    }

    /// The channels a property row's status light stands for: `channel` of
    /// every selected item that has it (UIC-112, several items selected).
    pub(crate) fn row_channels(&self, channel: &str) -> Vec<ChannelKey> {
        self.editor
            .scene
            .selected_items()
            .into_iter()
            .map(|id| ChannelKey::new(id, channel))
            .filter(|k| animation::read(&self.editor.scene, k).is_some())
            .collect()
    }
}

/// A keyable row's status light and keying, ready to give the next row
/// (UIC-112).
#[derive(Clone, Debug)]
pub(crate) struct RowLight {
    /// Its light, or `None` for the row's own None/Constant by its default.
    status: Option<crate::form::status::ChannelStatus>,
    row: crate::form::rows::AnimRow,
}

impl RowLight {
    /// Its light: `None` for a static channel (the row's own None or
    /// Constant by its default).
    pub(crate) fn status(&self) -> Option<crate::form::status::ChannelStatus> {
        self.status
    }

    /// Gives the next row this light (None/Constant by `non_default` when
    /// the channel is static) and makes it keyable.
    pub(crate) fn apply(&self, non_default: bool) {
        use crate::form::status::ChannelStatus;
        crate::form::rows::set_status(
            self.status
                .unwrap_or_else(|| ChannelStatus::from_non_default(non_default)),
        );
        crate::form::rows::anim_channel(self.row.clone());
    }
}

fn playblast_screenshot(ctx: &Context, frame: i64) -> Option<std::sync::Arc<egui::ColorImage>> {
    ctx.input(|i| {
        i.raw.events.iter().find_map(|e| match e {
            Event::Screenshot {
                user_data, image, ..
            } => user_data
                .data
                .as_ref()
                .and_then(|data| data.downcast_ref::<PlayblastShot>())
                .filter(|shot| shot.0 == frame)
                .map(|_| image.clone()),
            _ => None,
        })
    })
}

/// The view's pixels from a window screenshot, scaled, as a PNG. With
/// `alpha`, `image` is the view's own picture (premultiplied) and the PNG
/// keeps its alpha (#807, playblast_alpha.rs).
pub(crate) fn save_view(
    image: &egui::ColorImage,
    alpha: bool,
    rect: Rect,
    ppp: f32,
    scale: f32,
    target: Option<[u32; 2]>,
    path: &std::path::Path,
) -> std::result::Result<[u32; 2], String> {
    let [iw, ih] = image.size;
    let x0 = ((rect.min.x * ppp).round().max(0.) as usize).min(iw);
    let y0 = ((rect.min.y * ppp).round().max(0.) as usize).min(ih);
    let x1 = ((rect.max.x * ppp).round().max(0.) as usize).min(iw);
    let y1 = ((rect.max.y * ppp).round().max(0.) as usize).min(ih);
    let (w, h) = (x1.saturating_sub(x0), y1.saturating_sub(y0));
    if w < 2 || h < 2 {
        return Err("The view has no visible area".into());
    }
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in y0..y1 {
        for p in &image.pixels[y * iw + x0..y * iw + x1] {
            let a = if alpha { p.a() } else { 255 };
            rgba.extend_from_slice(&[p.r(), p.g(), p.b(), a]);
        }
    }
    let picture = image::RgbaImage::from_raw(w as u32, h as u32, rgba).ok_or("Wrong size")?;
    // Playblast+: the exact size asked for (the crop already has its
    // shape), else the view's size times `scale`.
    let [sw, sh] = target.unwrap_or([
        ((w as f32 * scale).round() as u32).max(1),
        ((h as f32 * scale).round() as u32).max(1),
    ]);
    let picture = if [sw, sh] != [w as u32, h as u32] {
        let filter = if sw as usize > w {
            image::imageops::FilterType::CatmullRom
        } else {
            image::imageops::FilterType::Triangle
        };
        image::imageops::resize(&picture, sw, sh, filter)
    } else {
        picture
    };
    // Scaled while premultiplied, so no dark fringe creeps in from the
    // empty pixels around an edge.
    let mut picture = picture;
    if alpha {
        crate::anim::playblast_alpha::unpremultiply(&mut picture);
    }
    picture
        .save_with_format(path, image::ImageFormat::Png)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok([sw, sh])
}

/// ffmpeg, if installed (an outside program: Operandi doesn't link it).
/// `OPERANDI_FFMPEG` names one to use instead of the one on the path
/// (a build with more encoders, or one in an unusual place).
pub(crate) fn ffmpeg() -> Option<PathBuf> {
    if let Some(chosen) = std::env::var_os("OPERANDI_FFMPEG").map(PathBuf::from)
        && chosen.is_file()
    {
        return Some(chosen);
    }
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(PathBuf::from));
    let exe = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    dirs.into_iter().map(|d| d.join(exe)).find(|p| p.is_file())
}

/// TL-71: the system player opens the result.
fn open_in_system(path: &std::path::Path) {
    let _ = crate::system_open::open(path.as_os_str());
}
