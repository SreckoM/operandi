//! The 3D view header's corner buttons (BEHAVIOR-VIEWPORT-BUTTONS v1), left
//! to right at the header's right end: Pan, Rotate, Zoom, Maximise/Restore
//! and the Viewport Properties gear. At the left, after the Display menu:
//! one Transparency pop-up button (HT-1, replacing XR-1's three), a small
//! separator (HT-2) and three view toggles (HT-3): Show Locators, Make
//! Inactive Invisible, Make Inactive Same As Active.
//!
//! Maximise shows one view of a view group (the main window's views, or a
//! torn-off window's) alone in the group's frame; the layout tree is left
//! untouched, so Restore brings back the splits exactly. It is the same
//! view enlarged: its camera and display settings are never copied.
use crate::unavailable::Gate;
use crate::view_display::TransparencyMode;
use crate::*;

/// Size of one corner button (points; it was 18 in the header strip).
const BUTTON: f32 = 16.;
/// The floating header's height (points; the strip it replaced was 22)
/// and its gap from the view's top edge.
pub const HEADER_HEIGHT: f32 = 19.;
const HEADER_TOP: f32 = 3.;
/// How far the view's top-left information text moves down to clear the
/// floating header.
pub const HEADER_CLEARANCE: f32 = HEADER_TOP + HEADER_HEIGHT;
/// Space between corner buttons.
const GAP: f32 = 2.;
/// The content arrow's width at the header's right end (LAY-73).
pub const ARROW: f32 = 12.;
/// Extra space between the Transparency buttons and the navigation ones.
const GROUP_GAP: f32 = 6.;
/// The small separator after the Transparency button (HT-2): a gap, a
/// 1 pt line at 60% of the button height, a gap.
const SEPARATOR_GAP: f32 = 4.;
/// Press and hold on the Transparency button this long (seconds) opens
/// its list (HT-1; HT-Q2, 400 ms assumed).
const TRANSPARENCY_HOLD: f64 = 0.4;
/// The Transparency list's entry size.
const LIST_ENTRY: Vec2 = vec2(116., 20.);
/// A header narrower than this drops the Transparency button and the view
/// toggles (the navigation buttons and the gear always stay).
const TRANSPARENCY_MIN_HEADER: f32 = 200.;
/// The Pan button moves the view this many times the pointer's travel
/// (v1.1: "about 3x", tuned by feel).
pub const PAN_BUTTON_RATE: f32 = 3.;

/// The mouse's own movement this frame, in points (`None` when the
/// platform sent none). macOS reports it in points already; elsewhere it
/// comes in device units, taken as physical pixels (VBF-Q1, provisional).
pub(crate) fn raw_motion(ui: &Ui) -> Option<Vec2> {
    ui.input(|i| {
        let mut sum = None;
        for e in &i.events {
            if let Event::MouseMoved(d) = e {
                *sum.get_or_insert(Vec2::ZERO) += *d;
            }
        }
        if cfg!(target_os = "macos") {
            sum
        } else {
            sum.map(|d| d / i.pixels_per_point)
        }
    })
}

/// Whether a corner drag locks the pointer in place (macOS, VBF-2) rather
/// than putting it back on the icon after every move.
/// Tests use the put-back way unless they set `CornerState::lock_pointer`.
const LOCK_POINTER: bool = cfg!(target_os = "macos") && !cfg!(test);

/// A corner drag's end (release or Esc): the pointer is unlocked and comes
/// back where it was pressed.
fn end_corner_drag(ui: &Ui, drag: &HeaderDrag) {
    if drag.locked {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::CursorGrab(egui::CursorGrab::None));
    }
    if drag.moved || drag.locked {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::CursorPosition(drag.home));
    }
}

/// One corner button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Corner {
    Pan,
    Rotate,
    Zoom,
    Maximize,
    Properties,
    /// The Transparency pop-up button (HT-1): a click toggles the active
    /// meshes between Normal and the last mode, hold or right-click opens
    /// the list; Alt for the inactive meshes (UIC-27).
    Transparency,
    /// An on/off view toggle after the separator (HT-3).
    Toggle(ViewToggle),
}

/// The header's view toggles (HT-3), left to right. Each runs its existing
/// Viewport Properties command (UIC-165) and lights from its `?` answer
/// (UIC-223).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ViewToggle {
    /// HT-5 Show Weightmaps.
    Weights,
    /// HT-6 Show UV Distortion.
    Distortion,
    Locators,
    InactiveInvisible,
    SameAsActive,
}

impl ViewToggle {
    pub const ALL: [ViewToggle; 5] = [
        ViewToggle::Weights,
        ViewToggle::Distortion,
        ViewToggle::Locators,
        ViewToggle::InactiveInvisible,
        ViewToggle::SameAsActive,
    ];
    /// The command it runs (`<command> true|false`).
    pub fn command(self) -> &'static str {
        match self {
            ViewToggle::Weights => "view3d.showweights",
            ViewToggle::Distortion => "view3d.showDistortion",
            ViewToggle::Locators => "view3d.showLocators",
            ViewToggle::InactiveInvisible => "view3d.inactiveInvisible",
            ViewToggle::SameAsActive => "view3d.sameAsActive",
        }
    }
    fn tip(self) -> &'static str {
        match self {
            ViewToggle::Weights => "Show Weightmaps: colour meshes by the selected weight map",
            ViewToggle::Distortion => {
                "Show UV Distortion: colour polygons by UV stretch in the selected UV map"
            }
            ViewToggle::Locators => "Show Locators: draw group locators in this view",
            ViewToggle::InactiveInvisible => {
                "Make Inactive Invisible: hide meshes that aren't active"
            }
            ViewToggle::SameAsActive => {
                "Make Inactive Same As Active: draw inactive meshes like active ones"
            }
        }
    }
    /// The Viewport Properties row it shares (the same setting, so the
    /// two always agree), for the tooltip's key hint.
    fn label(self) -> &'static str {
        match self {
            ViewToggle::Weights => "Show Weightmaps",
            ViewToggle::Distortion => "Show UV Distortion",
            ViewToggle::Locators => "Show Locators",
            ViewToggle::InactiveInvisible => "Make Inactive Invisible",
            ViewToggle::SameAsActive => "Make Inactive Same As Active",
        }
    }
    fn glyph(self) -> Glyph {
        match self {
            ViewToggle::Weights => Glyph::Weights,
            ViewToggle::Distortion => Glyph::Distortion,
            ViewToggle::Locators => Glyph::Locators,
            ViewToggle::InactiveInvisible => Glyph::InactiveInvisible,
            ViewToggle::SameAsActive => Glyph::SameAsActive,
        }
    }
    /// Why the toggle is greyed, if it is: the two tints colour fills, so
    /// not with the Wireframe style (like the Transparency button).
    pub fn unavailable(self, settings: &view_display::Settings) -> Option<&'static str> {
        match self {
            ViewToggle::Weights | ViewToggle::Distortion => {
                transparency_unavailable(settings, false)
            }
            _ => None,
        }
    }
}

/// The Transparency button's open list (HT-1).
#[derive(Clone, Debug)]
pub struct TransparencyList {
    pub view: u32,
    /// Opened by holding the button: letting go over an entry picks it.
    by_hold: bool,
    /// Each entry's rect last frame (tests, hold-slide-release).
    pub entries: Vec<(TransparencyMode, Rect)>,
    /// The whole list last frame.
    pub rect: Option<Rect>,
}

/// A press on the Transparency button, while it is down.
#[derive(Clone, Copy, Debug)]
struct TransparencyPress {
    view: u32,
    start: f64,
    /// The press opened (or closed) the list, so its release isn't a
    /// quick click.
    handled: bool,
}

impl Corner {
    /// The in-view gesture a drag button stands for.
    fn navigation(self) -> Option<input::NavigationKind> {
        match self {
            Corner::Pan => Some(input::NavigationKind::Pan),
            Corner::Rotate => Some(input::NavigationKind::Orbit),
            Corner::Zoom => Some(input::NavigationKind::Zoom),
            Corner::Maximize | Corner::Properties | Corner::Transparency | Corner::Toggle(_) => {
                None
            }
        }
    }
}

/// A drag on Pan, Rotate or Zoom: it runs from press to release, anywhere
/// on screen, and Esc puts the view back as it was at the press and ends it.
pub struct HeaderDrag {
    pub view: u32,
    pub button: Corner,
    /// The view's camera at the press.
    before: Camera,
    /// Where the pointer goes back to on release.
    home: Pos2,
    /// Whether the pointer moved (so it was hidden).
    moved: bool,
    /// Whether the platform sends the mouse's own movement (raw motion,
    /// `Event::MouseMoved`). Once it has, the drag reads only that: it is
    /// not upset by the pointer being put back on the icon.
    raw: bool,
    /// Whether the pointer is locked in place for the drag (`LOCK_POINTER`).
    locked: bool,
}

/// Something a corner button asks for once every view has drawn (so no
/// view's state is swapped while another draws).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Request {
    ToggleMaximize(u32),
}

/// The corner buttons' state across frames.
#[derive(Default)]
pub struct CornerState {
    /// Each main-window view's whole pane this frame (header included), for
    /// shortcuts that act on the view under the pointer.
    pub areas: BTreeMap<u32, Rect>,
    /// The main window's inner top-left in screen points, its native and
    /// egui pixels per point, this frame: places the system mouse position
    /// in `areas` when another of our windows has the keyboard.
    pub root_window: Option<(Pos2, f32, f32)>,
    /// Each drawn corner button, by view (tests and popover anchors).
    pub rects: BTreeMap<(u32, Corner), Rect>,
    /// The open Viewport Properties popover's rect last frame.
    pub popover_rect: Option<Rect>,
    /// Each view's place in its group, taken before the views draw (the
    /// layout's trees are out of `views` while they draw): whether it shares
    /// its group, and whether it is the group's maximised view.
    pub groups: BTreeMap<u32, (bool, bool)>,
    /// The view a shortcut acts on (the one under the pointer when it was
    /// pressed).
    pub target: Option<u32>,
    /// Where the pointer was over that view when the shortcut was pressed
    /// (Viewport Properties opens near it).
    pub target_pointer: Option<Pos2>,
    requests: Vec<Request>,
    /// Each view's floating header buttons this frame (presses there
    /// don't reach the view).
    pub header_hits: BTreeMap<u32, Vec<Rect>>,
    /// The Pan, Rotate or Zoom drag in progress.
    pub drag: Option<HeaderDrag>,
    /// Lock the pointer during a drag instead of putting it back after each
    /// move; `None` takes the platform's way (`LOCK_POINTER`). Tests set it.
    pub lock_pointer: Option<bool>,
    /// Views whose size Maximise/Restore just changed, with their height
    /// before it (`keep_world_scale`).
    pub rescale: BTreeMap<u32, f32>,
    /// The Viewport Properties popover (viewport_properties.rs).
    pub properties: viewport_properties::Popover,
    /// The Transparency button's list, while open (HT-1).
    pub transparency_list: Option<TransparencyList>,
    transparency_press: Option<TransparencyPress>,
    /// Each view's last non-Normal mode, active then inactive meshes: what
    /// a quick click on the Transparency button goes back to (X-Ray until
    /// one is used).
    pub last_transparency: BTreeMap<u32, [TransparencyMode; 2]>,
}

impl Operandi {
    /// The buttons this view's header shows, left to right.
    fn corner_buttons(&self) -> Vec<Corner> {
        // Show Viewport Controls and Information off: no corner buttons.
        if !self.display.settings.drawing.controls {
            return Vec::new();
        }
        // The Transparency button and the view toggles sit at the left,
        // after the Display menu (N17, Jason 2026-11-16; HT-1..3).
        let mut buttons: Vec<Corner> = vec![Corner::Pan];
        // Rotate only where the view can orbit: not the six axis views.
        if self.camera.through || matches!(self.camera.view, View::Perspective | View::Orthographic)
        {
            buttons.push(Corner::Rotate);
        }
        buttons.push(Corner::Zoom);
        // Always shown (Jason, 2026-11-06, answering VB-Q1).
        buttons.push(Corner::Maximize);
        buttons.push(Corner::Properties);
        buttons
    }

    /// The view header: its buttons float along the top edge of the view,
    /// over the 3D drawing, each the background colour with a thin edge
    /// (no strip). The corner buttons sit at the right and keep their room;
    /// the view type and Display menus sit at the left and drop out when
    /// there isn't room. Frame All, Frame Selection, Split View and the
    /// navigation help are in the View menu. Each button's rect
    /// is kept so presses on it don't reach the view (`header_hits`);
    /// presses in the gaps do. Show Viewport Controls and Information off
    /// hides them all.
    pub(crate) fn view_header(&mut self, ui: &mut Ui, r: Rect) {
        let view = self.drawing_view;
        self.corner.rects.retain(|(v, _), _| *v != view);
        self.corner.header_hits.remove(&view);
        if !self.display.settings.drawing.controls {
            return;
        }
        let mut hits = Vec::new();
        let header = Rect::from_min_size(
            r.min + vec2(4., HEADER_TOP),
            vec2((r.width() - 8.).max(0.), HEADER_HEIGHT),
        );
        let buttons = self.corner_buttons();
        // The content arrow keeps the far right (layouts stage 2, LAY-73):
        // what this slot shows.
        let arrow = Rect::from_center_size(
            pos2(header.right() - ARROW / 2., header.center().y),
            vec2(ARROW, BUTTON),
        );
        hits.push(arrow);
        self.content_arrow(ui, view, arrow);
        let width = buttons.len() as f32 * (BUTTON + GAP) + ARROW + GAP;
        let mut x = header.right() - width;
        for button in buttons {
            let rect = Rect::from_center_size(
                pos2(x + (BUTTON + GAP) / 2., header.center().y),
                Vec2::splat(BUTTON),
            );
            self.corner.rects.insert((view, button), rect);
            hits.push(rect);
            self.corner_button(ui, view, button, rect);
            x += BUTTON + GAP;
        }
        let left = Rect::from_min_max(
            header.min + vec2(panel_dot::VIEW_DOT_SLOT, 0.),
            pos2(
                (header.right() - width - 6.).max(header.left()),
                header.bottom(),
            ),
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(left)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.set_clip_rect(left.intersect(ui.clip_rect()));
                header_style(ui);
                let fits = |ui: &Ui, width: f32| ui.available_width() >= width;
                if fits(ui, 110.) {
                    let combo = ComboBox::from_id_salt("viewport-view")
                        .width(100.)
                        .selected_text(self.view_title())
                        .show_ui(ui, |ui| {
                            for view in [
                                View::Perspective,
                                View::Orthographic,
                                View::Top,
                                View::Bottom,
                                View::Front,
                                View::Back,
                                View::Right,
                                View::Left,
                            ] {
                                if ui
                                    .selectable_label(
                                        !self.camera.looks_through() && self.camera.view == view,
                                        format!("{view:?}"),
                                    )
                                    .clicked()
                                {
                                    self.choose_view_type(Some(view));
                                }
                            }
                            // CL-1 / #1011: look through a camera, picked
                            // in a sub-menu as lights are.
                            self.camera_view_menu(ui);
                            self.light_view_menu(ui);
                        });
                    hits.push(combo.response.rect);
                }
                if fits(ui, 90.) {
                    hits.push(self.display_menu(ui));
                }
                // N17/HT-1..3: the Transparency button, a small separator
                // and the three view toggles, right after the Display menu
                // and a little apart from it; they drop out together, before
                // the menus, when there isn't room.
                let group = (1 + ViewToggle::ALL.len()) as f32 * (BUTTON + GAP)
                    + GROUP_GAP
                    + SEPARATOR_GAP * 2.
                    + 1.;
                let mut drawn = false;
                if header.width() >= TRANSPARENCY_MIN_HEADER && fits(ui, group) {
                    drawn = true;
                    // The group's own spacing is GAP, like the corner
                    // buttons'.
                    let spacing = ui.spacing().item_spacing.x;
                    ui.spacing_mut().item_spacing.x = 0.;
                    ui.add_space(GROUP_GAP);
                    let rect = header_slot(ui);
                    self.corner.rects.insert((view, Corner::Transparency), rect);
                    hits.push(rect);
                    self.transparency_button(ui, view, rect, &mut hits);
                    // HT-2: gap, a thin line, gap.
                    ui.add_space(SEPARATOR_GAP - GAP);
                    let (line, _) = ui.allocate_exact_size(vec2(1., BUTTON), Sense::hover());
                    ui.painter().rect_filled(
                        Rect::from_center_size(line.center(), vec2(1., BUTTON * 0.6)),
                        0.,
                        theme::viewport::header_border(),
                    );
                    ui.add_space(SEPARATOR_GAP);
                    for toggle in ViewToggle::ALL {
                        let rect = header_slot(ui);
                        let button = Corner::Toggle(toggle);
                        self.corner.rects.insert((view, button), rect);
                        hits.push(rect);
                        self.toggle_button(ui, toggle, rect);
                    }
                    ui.spacing_mut().item_spacing.x = spacing;
                }
                if !drawn
                    && self
                        .corner
                        .transparency_list
                        .as_ref()
                        .is_some_and(|l| l.view == view)
                {
                    self.corner.transparency_list = None;
                }
            },
        );
        self.corner.header_hits.insert(view, hits);
    }

    /// The view menu's Light sub-menu (UIC-10): (Current Selection), then
    /// every light by name. Picking one looks through it; navigating then
    /// moves it, as Camera view moves its camera. Entries act at once, so
    /// no "…" (UIC-03); the light shown is marked (UIC-01) and named in the
    /// header; a long list gets
    /// a filter field (UIC-42).
    fn light_view_menu(&mut self, ui: &mut Ui) {
        let lights: Vec<(u64, String)> = self
            .editor
            .scene
            .items
            .iter()
            .filter(|i| i.light.is_some())
            .map(|i| (i.id, i.name.clone()))
            .collect();
        let shown = self.camera.light;
        let gate = crate::unavailable::unless(!lights.is_empty(), "The scene has no lights");
        ui.gated_ui(gate, |ui| {
            let menu = ui.menu_button("Light", |ui| {
                let selected = camera_light_ui::selected_light(&self.editor.scene);
                let follows = shown.is_some_and(|v| v.follow_selection);
                let current = ui.gated(
                    crate::unavailable::unless(selected.is_some(), "Select a light"),
                    egui::Button::selectable(follows, "(Current Selection)"),
                );
                self.toolbox_rects
                    .insert("Light view: (Current Selection)".into(), current.rect);
                if current.clicked() {
                    self.enter_light_view(None);
                    ui.close();
                }
                let filter_id = ui.id().with("light-view-filter");
                let on = |id| shown.is_some_and(|v| !v.follow_selection && v.item == id);
                if let Some(id) = self.item_view_list(ui, filter_id, "Light view", &lights, on) {
                    self.enter_light_view(Some(id));
                    ui.close();
                }
            });
            self.toolbox_rects
                .insert("View menu: Light".into(), menu.response.rect);
        });
    }

    fn corner_button(&mut self, ui: &mut Ui, view: u32, button: Corner, rect: Rect) {
        let id = ui.id().with(("corner", button));
        let sense = if button.navigation().is_some() {
            Sense::drag()
        } else {
            Sense::click()
        };
        let response = ui.interact(rect, id, sense);
        if let Some(kind) = button.navigation() {
            self.corner_drag(ui, view, button, kind, rect, &response);
            // NC-31: hovering a navigation icon shows its pointer.
            if response.hovered() && self.corner.drag.is_none() {
                crate::input_devices::nav_pointer::show(ui.ctx(), kind, CursorIcon::Default);
            }
        }
        let lit = match button {
            // Orange whenever one view fills the frame: maximised in its
            // group, or alone in its layout.
            Corner::Maximize => self
                .corner
                .groups
                .get(&view)
                .is_none_or(|&(in_group, maximized)| maximized || !in_group),
            Corner::Properties => self.corner.properties.view == Some(view),
            _ => self
                .corner
                .drag
                .as_ref()
                .is_some_and(|d| d.view == view && d.button == button),
        };
        let (glyph, tip) = match button {
            Corner::Pan => (Glyph::Pan, "Pan view (drag)".into()),
            Corner::Rotate => (Glyph::Rotate, "Rotate view (drag)".into()),
            Corner::Zoom => (Glyph::Zoom, "Zoom view (drag)".into()),
            Corner::Maximize if lit => (
                Glyph::Restore,
                format!("Restore viewport layout{}", self.maximize_shortcut_hint()),
            ),
            Corner::Properties => (
                Glyph::Gear,
                format!(
                    "Viewport properties{}",
                    hint(&self.bindings, &[viewport_properties::ACTION])
                ),
            ),
            Corner::Maximize => (
                Glyph::Maximize,
                format!("Maximise viewport{}", self.maximize_shortcut_hint()),
            ),
            Corner::Transparency | Corner::Toggle(_) => {
                unreachable!("drawn by transparency_button and toggle_button")
            }
        };
        paint_button(ui, rect, glyph, &response, lit, true);
        let response = response.on_hover_text(tip);
        if response.clicked() {
            match button {
                Corner::Maximize => self.request_toggle_maximized(view),
                Corner::Properties => self.toggle_view_properties(view, None),
                // VB-Q2: a plain click on a drag button does nothing.
                Corner::Pan
                | Corner::Rotate
                | Corner::Zoom
                | Corner::Transparency
                | Corner::Toggle(_) => {}
            }
        }
    }
}

/// A screen position (system points) in a window's egui points, given the
/// window's inner top-left in egui points and its native and egui pixels
/// per point (they differ when the UI is zoomed).
pub(crate) fn screen_to_window(screen: [f32; 2], inner: Pos2, native: f32, ppp: f32) -> Pos2 {
    Pos2::new(
        (screen[0] * native - inner.x * ppp) / ppp,
        (screen[1] * native - inner.y * ppp) / ppp,
    )
}

/// The floating header's widget look: each button the view's background
/// colour (nearly opaque, so it reads over geometry) with a thin border,
/// white text, a little shorter than the panels' buttons.
fn header_style(ui: &mut Ui) {
    let backing = theme::viewport::header_button();
    let edge = Stroke::new(1_f32, theme::viewport::header_border());
    let style = ui.style_mut();
    style.spacing.interact_size.y = HEADER_HEIGHT;
    style.spacing.button_padding.y = 1.;
    for widget in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.noninteractive,
    ] {
        widget.bg_fill = backing;
        widget.weak_bg_fill = backing;
        widget.bg_stroke = edge;
        widget.fg_stroke.color = theme::viewport::header_text();
    }
    for widget in [
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.open,
    ] {
        widget.bg_stroke = edge;
    }
    style.visuals.override_text_color = Some(theme::viewport::header_text());
}

/// Input-map actions (input.rs ACTIONS). Two keys toggle Maximise: numpad 0,
/// and Alt+0 for keyboards without a keypad.
pub const MAXIMIZE: &str = "Maximise Viewport";
pub const MAXIMIZE_ALT: &str = "Maximise Viewport (Alternate)";

/// Whether an action is one of the Maximise keys.
pub fn is_maximize(action: &str) -> bool {
    matches!(action, MAXIMIZE | MAXIMIZE_ALT)
}

/// Whether an action only runs with the pointer over a view (it has no
/// sensible target otherwise).
pub fn pointer_view_action(action: &str) -> bool {
    matches!(
        action,
        MAXIMIZE
            | MAXIMIZE_ALT
            | viewport_properties::ACTION
            | "Align Work Plane to Geometry"
            | "Offset Work Plane to Surface"
    )
}

/// Whether an action changes one view (its camera, display or layout).
/// Pressed with the pointer over a view, it acts on that view, which
/// becomes the active one: no click first (UIC-70, Jason 2026-11-08). With
/// the pointer elsewhere the ones not gated by `pointer_view_action` or
/// the " View" rule act on the active view, as before.
/// Viewport Properties is the exception: its popover edits the hovered
/// view's own settings and leaves the active view alone.
pub fn hovered_view_action(action: &str) -> bool {
    matches!(action, MAXIMIZE | MAXIMIZE_ALT)
        || action.ends_with(" View")
        || matches!(
            action,
            "Frame All"
                | "Align Work Plane to Geometry"
                | "Align Work Plane to View"
                | "Offset Work Plane to Surface"
                | "Walk Work Plane Out"
                | "Walk Work Plane In"
                | "Rotate Work Plane X"
                | "Rotate Work Plane Z"
                | "Frame Selection"
                | "Zoom In"
                | "Zoom Out"
                | crate::input::RECENTRE
                | "Turn"
                | "Turn Upright"
                | "Align Selected"
                | "Fit and Align Selected"
                | "Wireframe Overlay None"
                | "Wireframe Overlay Uniform"
                | "Wireframe Overlay Colored"
        )
        || transparency_for_action(action).is_some()
        || action.eq_ignore_ascii_case(TOGGLE_XRAY)
}

/// Pies whose entries change one view: opened by key over a view, they
/// act on that view.
pub fn hovered_view_pie(pie: &str) -> bool {
    // The Windows pie too: its 3D View and UV View slots act on the view;
    // and the Inactive Meshes pie, which sets the view's inactive drawing.
    matches!(
        pie,
        crate::pie_menu::VIEW
            | crate::pie_menu::SHADING
            | crate::pie_menu::INACTIVE
            | crate::pie_menu::VIEWPORT_RESTORE
            | crate::window_pie::PIE
    )
}

/// The Input Map actions that set a Transparency Mode (XR-2): the active
/// meshes', or with `inactive` the inactive meshes'.
pub const TRANSPARENCY_ACTIONS: [&str; 6] = [
    "Transparency Normal",
    "Transparency Ghost",
    "Transparency X-Ray",
    "Inactive Transparency Normal",
    "Inactive Transparency Ghost",
    "Inactive Transparency X-Ray",
];
/// XR-2: the one-key toggle between Normal and X-Ray (no default key, Q1).
pub const TOGGLE_XRAY: &str = "Toggle X-Ray";

/// The mode and group an action in `TRANSPARENCY_ACTIONS` sets.
pub fn transparency_for_action(action: &str) -> Option<(TransparencyMode, bool)> {
    let i = TRANSPARENCY_ACTIONS
        .iter()
        .position(|a| a.eq_ignore_ascii_case(action.trim()))?;
    Some((TransparencyMode::ALL[i % 3], i >= 3))
}

/// What a mode does, for its button's tooltip (UIC-04).
fn transparency_tip(mode: TransparencyMode) -> &'static str {
    match mode {
        TransparencyMode::Normal => "active meshes drawn solid, as their style sets",
        TransparencyMode::Ghost => {
            "active meshes' polygons facing you see-through and tinted, those facing away solid"
        }
        TransparencyMode::XRay => {
            "active meshes' polygons facing you clear, only those facing away show"
        }
    }
}

/// Why a group can't be see-through in this view, if it can't (XR-1,
/// VP-80): the Wireframe style; for the inactive group also Make Inactive
/// Same as Active (it follows the active group) or Make Inactive Invisible.
pub fn transparency_unavailable(
    settings: &view_display::Settings,
    inactive: bool,
) -> Option<&'static str> {
    if !inactive {
        return (settings.active.style == view_display::Style::Wireframe)
            .then_some("Not with the Wireframe style");
    }
    if settings.drawing.inactive_same_as_active {
        Some("Inactive meshes draw like the active ones (Make Inactive Same as Active)")
    } else if settings.drawing.inactive_invisible {
        Some("Inactive meshes are hidden in this view (Make Inactive Invisible)")
    } else if settings.inactive.style == view_display::Style::Wireframe {
        Some("Not with the inactive meshes' Wireframe style")
    } else {
        None
    }
}

/// " (Numpad0, Alt+0)": an action's keys from the input map, for a tooltip.
fn hint(bindings: &BTreeMap<String, String>, actions: &[&str]) -> String {
    let keys: Vec<String> = actions
        .iter()
        .filter_map(|a| bindings.get(*a).filter(|b| !b.is_empty()).cloned())
        .collect();
    if keys.is_empty() {
        String::new()
    } else {
        format!(" ({})", keys.join(", "))
    }
}

#[path = "viewport_buttons/transparency.rs"]
mod transparency;

#[path = "viewport_buttons/corners.rs"]
mod corners;

#[path = "viewport_buttons/glyphs.rs"]
mod glyphs;
use glyphs::*;

#[cfg(test)]
#[path = "viewport_buttons/tests.rs"]
mod tests;
