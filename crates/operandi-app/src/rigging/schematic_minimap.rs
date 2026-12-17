//! The Schematic's minimap (node graph 1.8, NG-135a, NG-152a): a small
//! map over a corner of the canvas showing the whole page and the visible
//! area. A click in it centres the view there, a drag slides the view; its
//! title strip moves it, its bottom-right corner resizes it, its ✕ hides
//! it. Where it is, its size and whether it shows are user preferences,
//! never saved in the scene and never an undo step.

use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Id, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2,
    pos2, vec2,
};
use operandi_core::rigging::graph_groups;
use operandi_core::rigging::schematic_pages::PageId;

use crate::node_canvas::canvas::CanvasOutput;
use crate::node_canvas::model::CanvasModel;
use crate::*;

/// The minimap's size when the user hasn't resized it, in points.
const DEFAULT_SIZE: Vec2 = vec2(180., 120.);
/// The smallest size a resize leaves, in points.
const MIN_SIZE: Vec2 = vec2(90., 60.);
/// Its distance from the canvas's edges by default, in points.
const MARGIN: f32 = 8.;
/// The title strip's height, in points: the handle that moves it.
const STRIP_H: f32 = 14.;
/// The resize corner's size, in points.
const CORNER: f32 = 10.;
/// Room left round the page inside the map's body, in points.
const INSET: f32 = 4.;
/// How opaque the map's fill is (out of 255): the graph shows through.
const FILL_ALPHA: u8 = 210;
/// Dash and gap of an open group's outline, in points.
const DASH: f32 = 3.;

/// A saved place whose x is this has a size but no place yet: the bottom
/// right corner.
const CORNER_PLACE: i32 = i32::MIN;

/// Where the minimap sits in `canvas`: the saved place, or the bottom
/// right corner; always inside the canvas and never smaller than
/// [`MIN_SIZE`] (or the canvas, when that's smaller still).
pub(crate) fn placed(canvas: Rect, saved: Option<[i32; 4]>) -> Rect {
    let size = saved
        .map(|[_, _, w, h]| vec2(w as f32, h as f32))
        .unwrap_or(DEFAULT_SIZE)
        .max(MIN_SIZE)
        .min(canvas.size());
    let min = match saved {
        Some([x, y, _, _]) if x != CORNER_PLACE => canvas.min + vec2(x as f32, y as f32),
        _ => canvas.max - size - Vec2::splat(MARGIN),
    };
    let max_min = canvas.max - size;
    Rect::from_min_size(min.clamp(canvas.min, max_min.max(canvas.min)), size)
}

/// Page to map: the scale and offset that fit `region` (page units) in
/// `body` (points), centred.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MapFit {
    pub scale: f32,
    pub offset: Vec2,
}

impl MapFit {
    /// Fits `region` in `body` less [`INSET`] on every side.
    pub(crate) fn new(region: Rect, body: Rect) -> Self {
        let room = body.shrink(INSET);
        let size = region.size().max(Vec2::splat(1.));
        let scale = (room.width() / size.x)
            .min(room.height() / size.y)
            .max(1e-6);
        let offset = room.center().to_vec2() - region.center().to_vec2() * scale;
        Self { scale, offset }
    }
    pub(crate) fn to_map(self, page: Pos2) -> Pos2 {
        (page.to_vec2() * self.scale + self.offset).to_pos2()
    }
    pub(crate) fn to_page(self, map: Pos2) -> Pos2 {
        ((map.to_vec2() - self.offset) / self.scale).to_pos2()
    }
}

/// The page area of every box drawn, or `None` on an empty page.
fn page_bounds(model: &CanvasModel) -> Option<Rect> {
    let mut all = Rect::NOTHING;
    for b in model.boxes.iter().filter(|b| !b.hidden) {
        let [x, y, w, h] = b.rect;
        all = all.union(Rect::from_min_size(pos2(x, y), vec2(w, h)));
    }
    all.is_positive().then_some(all)
}

/// What the map fits: the page and the visible area together, so it zooms
/// out when the view moves away from the nodes (NG-135a).
pub(crate) fn map_region(model: &CanvasModel, visible: Rect) -> Rect {
    page_bounds(model).map_or(visible, |b| b.union(visible))
}

/// A rectangle's outline in dashes.
fn dashed_rect(painter: &egui::Painter, r: Rect, stroke: Stroke) {
    let points = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    painter.extend(Shape::dashed_line(&points, stroke, DASH, DASH));
}

/// The minimap as placed this frame.
struct Map {
    id: Id,
    canvas: Rect,
    rect: Rect,
    parts: Parts,
    fit: MapFit,
    /// The visible area, in page units.
    visible: Rect,
}

/// The parts of the map, in points.
struct Parts {
    strip: Rect,
    close: Rect,
    body: Rect,
    corner: Rect,
}

fn parts(rect: Rect) -> Parts {
    // The strip stops short of the ✕, so a click on the ✕ isn't a drag.
    let strip = Rect::from_min_size(rect.min, vec2(rect.width() - STRIP_H, STRIP_H));
    Parts {
        strip,
        close: Rect::from_min_size(
            pos2(rect.right() - STRIP_H, rect.top()),
            Vec2::splat(STRIP_H),
        ),
        body: Rect::from_min_max(pos2(rect.left(), rect.top() + STRIP_H), rect.max),
        corner: Rect::from_min_size(rect.max - Vec2::splat(CORNER), Vec2::splat(CORNER)),
    }
}

/// The map's picture: fill, border, title, boxes and the visible area.
fn paint(ui: &Ui, rect: Rect, p: &Parts, model: &CanvasModel, fit: MapFit, visible: Rect) {
    let painter = ui.painter_at(rect);
    let v = ui.visuals();
    let fill = v.extreme_bg_color;
    let fill = Color32::from_rgba_unmultiplied(fill.r(), fill.g(), fill.b(), FILL_ALPHA);
    let accent = crate::theme::orange();
    let text = v.weak_text_color();
    painter.rect_filled(rect, 3., fill);
    painter.rect_stroke(
        rect,
        3.,
        v.widgets.noninteractive.bg_stroke,
        egui::StrokeKind::Inside,
    );
    painter.text(
        p.strip.left_center() + vec2(4., 0.),
        Align2::LEFT_CENTER,
        "Minimap",
        FontId::proportional(10.),
        text,
    );
    painter.text(
        p.close.center(),
        Align2::CENTER_CENTER,
        "✕",
        FontId::proportional(10.),
        text,
    );
    let body = ui.painter_at(p.body);
    for b in model.boxes.iter().filter(|b| !b.hidden) {
        let [x, y, w, h] = b.rect;
        let r = Rect::from_min_max(fit.to_map(pos2(x, y)), fit.to_map(pos2(x + w, y + h)));
        let colour = if b.selected { accent } else { text };
        if b.banks.is_some() {
            // An open group: a dashed outline round its members.
            dashed_rect(&body, r, Stroke::new(1_f32, colour));
        } else if graph_groups::parse_key(&b.id.0).is_some() {
            body.rect_filled(r, 1., colour.gamma_multiply(0.8));
        } else {
            body.rect_filled(r.expand(0.5), 1., colour.gamma_multiply(0.6));
        }
    }
    let seen = Rect::from_min_max(fit.to_map(visible.min), fit.to_map(visible.max));
    body.rect_stroke(
        seen,
        0.,
        Stroke::new(1.5_f32, accent),
        egui::StrokeKind::Middle,
    );
    painter.text(
        p.corner.center(),
        Align2::CENTER_CENTER,
        "◢",
        FontId::proportional(8.),
        text,
    );
}

impl Operandi {
    /// `operandi.graph.minimap on:true|false|toggle at:x,y size:wxh`
    /// (NG-135a): shown or not, where and how big; a user preference.
    pub(crate) fn graph_minimap_command(&mut self, rest: &str) {
        match minimap_args(rest, self.ui_preferences.graph_minimap) {
            Ok(MinimapArgs { on, at, size }) => {
                let prefs = &mut self.ui_preferences;
                let [mut x, mut y, mut w, mut h] = prefs.graph_minimap_rect.unwrap_or([
                    CORNER_PLACE,
                    CORNER_PLACE,
                    DEFAULT_SIZE.x as i32,
                    DEFAULT_SIZE.y as i32,
                ]);
                if let Some([ax, ay]) = at {
                    (x, y) = (ax, ay);
                }
                if let Some([sw, sh]) = size {
                    (w, h) = (sw, sh);
                }
                if at.is_some() || size.is_some() {
                    // A size alone keeps the bottom right corner.
                    prefs.graph_minimap_rect = Some([x, y, w, h]);
                }
                if let Some(on) = on {
                    prefs.graph_minimap = on;
                }
                self.save_ui_preferences();
                self.status = format!(
                    "Minimap {}",
                    if self.ui_preferences.graph_minimap {
                        "shown"
                    } else {
                        "hidden"
                    }
                );
            }
            Err(why) => {
                self.status = format!("operandi.graph.minimap: {why}");
                self.last_failure = Some(self.status.clone());
            }
        }
    }

    /// `operandi.graph.centerView center:x,y` (NG-150, NG-152a): centres the
    /// view of the Schematic last used on that page point. Never an undo
    /// step.
    pub(crate) fn graph_center_view_command(&mut self, rest: &str) {
        let value = rest.trim().trim_start_matches("center:").trim();
        match two_numbers::<f32>(value, ',') {
            Some([x, y]) if x.is_finite() && y.is_finite() => {
                self.schematic.view_center = Some([x, y]);
            }
            _ => {
                self.status = format!(
                    "operandi.graph.centerView: center is two numbers, x,y, not \"{value}\""
                );
                self.last_failure = Some(self.status.clone());
            }
        }
    }

    /// Once the canvas is drawn: keeps its transform, centres the view
    /// where `graph.centerView` asked, and draws the minimap over it.
    pub(super) fn schematic_after_view(
        &mut self,
        ui: &Ui,
        shown: &CanvasOutput,
        model: &CanvasModel,
        page: PageId,
        lines: &mut Vec<String>,
    ) {
        self.schematic.transform = Some(shown.transform);
        self.schematic_apply_view_center(ui, shown, page);
        self.schematic_minimap(ui, shown, model, lines);
    }

    /// Centres the view on the point `graph.centerView` asked for, now that the
    /// canvas's size is known.
    fn schematic_apply_view_center(&mut self, ui: &Ui, shown: &CanvasOutput, page: PageId) {
        let Some([x, y]) = self.schematic.view_center.take() else {
            return;
        };
        let t = shown.transform;
        let pan = shown.response.rect.center().to_vec2() - t.origin - vec2(x, y) * t.zoom;
        self.schematic.set_view(page, pan, t.zoom);
        ui.ctx().request_repaint();
    }

    /// The minimap over the canvas (NG-135a), and its gestures (NG-152a).
    fn schematic_minimap(
        &mut self,
        ui: &Ui,
        shown: &CanvasOutput,
        model: &CanvasModel,
        lines: &mut Vec<String>,
    ) {
        self.schematic.minimap_rect = None;
        if !self.ui_preferences.graph_minimap {
            return;
        }
        let canvas = shown.response.rect;
        let rect = placed(canvas, self.ui_preferences.graph_minimap_rect);
        self.schematic.minimap_rect = Some(rect);
        let t = shown.transform;
        let visible = Rect::from_min_max(t.to_page(canvas.min), t.to_page(canvas.max));
        let p = parts(rect);
        // While a press is held the map keeps its fit (NG-152a): fitting
        // again as the view moves would slide the page under the pointer.
        let fit = match self.schematic.minimap_hold {
            Some((held, _)) => held,
            None => MapFit::new(map_region(model, visible), p.body),
        };
        let id = ui.id().with("schematic_minimap");
        egui::Area::new(id)
            .fixed_pos(rect.min)
            .constrain(false)
            .order(egui::Order::Middle)
            .show(ui.ctx(), |ui| {
                ui.allocate_exact_size(rect.size(), Sense::hover());
                paint(ui, rect, &p, model, fit, visible);
                let map = Map {
                    id,
                    canvas,
                    rect,
                    parts: p,
                    fit,
                    visible,
                };
                self.minimap_gestures(ui, &map, lines);
            });
    }

    /// Clicks and drags on the minimap's parts.
    fn minimap_gestures(&mut self, ui: &Ui, map: &Map, lines: &mut Vec<String>) {
        let Map {
            id,
            canvas,
            rect,
            parts: p,
            fit,
            ..
        } = map;
        let (id, canvas, rect, fit) = (*id, *canvas, *rect, *fit);
        // Added last wins: the body under the corner, the strip and the ✕.
        let body = ui.interact(p.body, id.with("body"), Sense::click_and_drag());
        let strip = ui
            .interact(p.strip, id.with("strip"), Sense::drag())
            .on_hover_cursor(CursorIcon::Grab);
        let corner = ui
            .interact(p.corner, id.with("corner"), Sense::drag())
            .on_hover_cursor(CursorIcon::ResizeNwSe);
        let close = ui.interact(p.close, id.with("close"), Sense::click());
        if close
            .on_hover_text("Hide the minimap\noperandi.graph.minimap on:false")
            .clicked()
        {
            lines.push("operandi.graph.minimap on:false".into());
            return;
        }
        let at = |r: Rect| {
            let min = r.min - canvas.min;
            [
                min.x.round() as i32,
                min.y.round() as i32,
                r.width() as i32,
                r.height() as i32,
            ]
        };
        if corner.dragged() {
            let size = (rect.size() + corner.drag_delta()).max(MIN_SIZE);
            self.ui_preferences.graph_minimap_rect = Some(at(placed(
                canvas,
                Some(at(Rect::from_min_size(rect.min, size))),
            )));
        } else if strip.dragged() {
            let moved = rect.translate(strip.drag_delta());
            self.ui_preferences.graph_minimap_rect = Some(at(placed(canvas, Some(at(moved)))));
        }
        if corner.drag_started() || strip.drag_started() {
            self.schematic.minimap_start = Some(self.ui_preferences.graph_minimap_rect);
        }
        // A press that didn't move records nothing.
        if corner.drag_stopped() || strip.drag_stopped() {
            let start = self.schematic.minimap_start.take();
            if start != Some(self.ui_preferences.graph_minimap_rect) {
                let [x, y, w, h] = at(rect);
                if corner.drag_stopped() {
                    lines.push(format!("operandi.graph.minimap size:{w}x{h}"));
                }
                lines.push(format!("operandi.graph.minimap at:{x},{y}"));
            }
        }
        let held = body.is_pointer_button_down_on();
        let released = body.clicked() || body.drag_stopped();
        let pointer = body.interact_pointer_pos().filter(|_| held || released);
        if let Some(pos) = pointer {
            // Grabbing the visible area moves it by the grabbed point;
            // a press elsewhere centres the view on the pointer.
            let (fit, grab) = *self.schematic.minimap_hold.get_or_insert_with(|| {
                let at = fit.to_page(pos);
                let grab = if map.visible.contains(at) {
                    at - map.visible.center()
                } else {
                    Vec2::ZERO
                };
                (fit, grab)
            });
            let page = fit.to_page(pos) - grab;
            self.schematic.view_center = Some([page.x, page.y]);
            ui.ctx().request_repaint();
        }
        if !held {
            self.schematic.minimap_hold = None;
        }
        if let Some([x, y]) = self
            .schematic
            .view_center
            .filter(|_| pointer.is_some() && released)
        {
            let page = pos2(x, y);
            lines.push(format!(
                "operandi.graph.centerView center:{:.1},{:.1}",
                page.x, page.y
            ));
        }
        body.on_hover_text("Click to centre the view here; drag to slide it");
    }
}

/// `operandi.graph.minimap`'s arguments.
#[derive(Debug, PartialEq)]
pub(crate) struct MinimapArgs {
    pub on: Option<bool>,
    pub at: Option<[i32; 2]>,
    pub size: Option<[i32; 2]>,
}

/// Reads `on:… at:x,y size:wxh`; `shown` is the minimap's state for
/// `on:toggle`.
pub(crate) fn minimap_args(rest: &str, shown: bool) -> std::result::Result<MinimapArgs, String> {
    let mut args = MinimapArgs {
        on: None,
        at: None,
        size: None,
    };
    for word in rest.split_whitespace() {
        if let Some(v) = word.strip_prefix("on:") {
            args.on = Some(match v {
                "true" | "on" => true,
                "false" | "off" => false,
                "toggle" => !shown,
                other => return Err(format!("on is true, false or toggle, not \"{other}\"")),
            });
        } else if let Some(v) = word.strip_prefix("at:") {
            args.at = Some(two_numbers(v, ',').ok_or(format!("at is x,y, not \"{v}\""))?);
        } else if let Some(v) = word.strip_prefix("size:") {
            let v2 = v.replace('×', "x");
            let [w, h] = two_numbers::<i32>(&v2, 'x').ok_or(format!("size is wxh, not \"{v}\""))?;
            if w <= 0 || h <= 0 {
                return Err(format!("size is wxh, not \"{v}\""));
            }
            args.size = Some([w, h]);
        } else {
            return Err(format!("unknown argument \"{word}\""));
        }
    }
    if args
        == (MinimapArgs {
            on: None,
            at: None,
            size: None,
        })
    {
        args.on = Some(!shown);
    }
    Ok(args)
}

fn two_numbers<T: std::str::FromStr>(v: &str, sep: char) -> Option<[T; 2]> {
    let (a, b) = v.split_once(sep)?;
    Some([a.trim().parse().ok()?, b.trim().parse().ok()?])
}
