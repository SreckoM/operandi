//! Nodegraph ports in the rig Schematic (node graph plan 1.4, #1386;
//! NG-64..66, NG-127c, NG-188). A wire from an output dropped on empty
//! background asks for the new port's name and scope (local or global;
//! Sylvain, 2026-12-15); Create makes the port with its receiving instance
//! where the wire was dropped, in one undo step.
//!
//! An instance is drawn as its dot, ringed with a dashed circle, and the
//! port's name (NG-127c); a global port's ring is wider. It moves like a
//! node. Delete on a giving instance removes it; on the receiving one it
//! leaves the port unbound (NG-69): the other instances stay, hollow and
//! dim, until an output's wire is let go on the background and *Bind* is
//! picked. Hovering an instance lights the port's other instances and its
//! source, and a selected instance shows the port's properties.

use crate::controls::unavailable::Gate;
use crate::node_canvas::canvas::BoxFrame;
use crate::node_canvas::dots::Orientation;
use crate::node_canvas::model::{
    BoxId, BoxLook, CanvasBox, Display, Port, PortDrag, PortRef, Side, Wire,
};
use crate::node_canvas::view::Transform;
use crate::*;
use operandi_core::rigging::graph_ports::{self, GraphPort};
use operandi_core::schematic_pages::{PageId, PageView};
use std::collections::BTreeMap;

/// A port being named, before Create.
#[derive(Clone, Debug)]
pub(crate) struct PortDraft {
    /// The output it is made from.
    pub(crate) from: PortRef,
    /// Where the wire was dropped, on the page and on screen.
    pub(crate) at: [f32; 2],
    pub(crate) screen: Pos2,
    pub(crate) name: String,
    pub(crate) global: bool,
}

/// An input looking for a nodegraph port to use (NG-189): the list of
/// ports, opened where its wire was let go.
#[derive(Clone, Debug)]
pub(crate) struct PortChoice {
    /// The input to feed.
    pub(crate) to: PortRef,
    pub(crate) at: [f32; 2],
    pub(crate) screen: Pos2,
    pub(crate) search: String,
}

/// The instance's port name on its box: a receiving one's input, a
/// giving one's output.
const IN_PORT: &str = "in";
const OUT_PORT: &str = "out";
/// The instance's height in a horizontal flow, in page units.
const BOX_H: f32 = 20.;
/// The name's text size, and the room between the ring and the name, in
/// page units.
const LABEL_SIZE: f32 = 12.;
const LABEL_GAP: f32 = 4.;
/// Average width of a name character, in page units, to size the pin.
const CHAR_W: f32 = 7.;
/// The dashed ring around the instance's dot: radius, dash and gap, in
/// page units, and how much wider a global port's ring is (NG-127c).
const RING_RADIUS: f32 = 8.;
const RING_DASH: f32 = 2.5;
const RING_GAP: f32 = 2.;
const RING_GLOBAL: f32 = 2.5;
const RING_STROKE: f32 = 1.2;
/// The dialog's width, in points.
const DIALOG_W: f32 = 180.;
/// The port properties box's width, and its room from the canvas's
/// edges, in points.
const PROPS_W: f32 = 200.;
const PROPS_MARGIN: f32 = 8.;

/// One instance's box: a receiving one takes the source on its left, a
/// giving one feeds inputs from its right (NG-65, NG-127c).
fn instance_box(
    ui: &Ui,
    p: &GraphPort,
    n: usize,
    colour: Color32,
    selected: bool,
    (orientation, bound): (Orientation, bool),
) -> CanvasBox {
    let i = &p.instances[n];
    let [x, y] = orientation.orient_position([i.x, i.y]);
    let [w, h] = pin_size(&p.name, orientation == Orientation::Vertical);
    let visuals = ui.visuals();
    let (name, side, drag) = if i.receiving {
        (IN_PORT, Side::Input, PortDrag::None)
    } else {
        (OUT_PORT, Side::Output, PortDrag::StartWire)
    };
    CanvasBox {
        display: Display::Pin,
        raised: false,
        banks: None,
        id: BoxId::new(graph_ports::instance_key(p.id, n)),
        rect: [x, y, w, h],
        ports: vec![Port {
            shape: Default::default(),
            name: name.to_owned(),
            side,
            y: h / 2.,
            label: None,
            label_colour: None,
            colour,
            drag,
            drops_ignored: true,
            removable: false,
            declared: true,
            button: false,
        }],
        hidden: false,
        title: p.name.clone(),
        header_h: h,
        look: BoxLook {
            strip: None,
            fill: visuals.extreme_bg_color,
            header: None,
            outline: visuals.widgets.noninteractive.bg_stroke.color,
            // NG-127c: an unbound instance's name is dim.
            text: if bound {
                visuals.text_color()
            } else {
                visuals.weak_text_color()
            },
            locked: false,
        },
        selected,
        movable: true,
        opens: false,
    }
}

/// The ring's outer radius at zoom 1, global or not.
fn ring_radius(global: bool) -> f32 {
    RING_RADIUS + if global { RING_GLOBAL } else { 0. }
}

/// A pin's page size: the ring beside its name in a horizontal flow, above
/// or below it in a vertical one, so the name never crosses the ring.
fn pin_size(name: &str, vertical: bool) -> [f32; 2] {
    let text = CHAR_W * name.chars().count() as f32;
    let ring = RING_RADIUS + RING_GLOBAL;
    if vertical {
        // The dashed link starts at the label end of the box. Leave room
        // for the font's line height and a gap before that edge.
        [text.max(2. * ring), ring + LABEL_SIZE + 2. * LABEL_GAP]
    } else {
        [ring + LABEL_GAP + text, BOX_H]
    }
}

/// A feed's node and channel.
fn split_feed(f: &str) -> Option<(&str, &str)> {
    f.split_once('|')
}

/// Adds the page's port instances: a receiving one wired from its source,
/// giving ones wired to the inputs they feed. The rig wires they stand for
/// (source to each fed input) aren't drawn (NG-67).
pub(super) fn add_instances(
    ui: &Ui,
    look: &super::schematic_display::NodeLook,
    view: &PageView,
    page: PageId,
    selected: &std::collections::BTreeSet<String>,
    (orientation, links, hovered): (Orientation, bool, Option<u64>),
    built: &mut super::schematic_canvas::RigModel,
) {
    let PageId::Saved(ws) = page else {
        return;
    };
    let shown = |k: &str| view.positions.contains_key(k);
    for p in graph_ports::ports(look.scene) {
        let bound = p.is_bound(&view.schematic);
        let source = view
            .schematic
            .nodes
            .iter()
            .find(|n| bound && n.key == p.node);
        let colour = source.map_or(ui.visuals().weak_text_color(), |n| {
            crate::node_canvas::port_looks::wire_colour(&look.port_type(n, &p.channel, true))
        });
        // NG-127c: hovering an instance lights its source too.
        if hovered == Some(p.id)
            && let Some(b) = built.model.boxes.iter_mut().find(|b| b.id.0 == p.node)
        {
            b.look.outline = ui.visuals().selection.bg_fill;
        }
        // NG-127d: the receiving instance's link to each giving one here.
        let receiving = p
            .instances
            .iter()
            .position(|i| i.receiving && i.workspace == ws);
        if let (true, Some(r)) = (links, receiving) {
            for (n, _) in p
                .instances
                .iter()
                .enumerate()
                .filter(|(_, i)| i.workspace == ws && !i.receiving)
            {
                built.model.links.push((
                    BoxId::new(graph_ports::instance_key(p.id, r)),
                    BoxId::new(graph_ports::instance_key(p.id, n)),
                ));
            }
        }
        for (n, i) in p.instances.iter().enumerate() {
            if i.workspace != ws {
                continue;
            }
            let key = graph_ports::instance_key(p.id, n);
            let picked = selected.contains(&key);
            built
                .model
                .boxes
                .push(instance_box(ui, p, n, colour, picked, (orientation, bound)));
            let mut drawn: Vec<(String, PortRef, PortRef)> = vec![];
            let mut wire = |id: String, from: PortRef, to: PortRef| drawn.push((id, from, to));
            if i.receiving && source.is_some() && shown(&p.node) {
                wire(
                    key.clone(),
                    PortRef::new(&p.node, &p.channel, Side::Output),
                    PortRef::new(&key, IN_PORT, Side::Input),
                );
            }
            // An unbound instance feeds nothing: its inputs are back on
            // their own values (NG-69).
            for (k, f) in i.feeds.iter().enumerate().filter(|_| bound) {
                let Some((node, channel)) = split_feed(f) else {
                    continue;
                };
                // The direct wire is drawn through the instance instead.
                built.model.wires.retain(|w| {
                    !(w.from.node.0 == p.node
                        && w.from.port == p.channel
                        && w.to.node.0 == node
                        && w.to.port == channel)
                });
                if shown(node) {
                    wire(
                        format!("{key}>{k}"),
                        PortRef::new(&key, OUT_PORT, Side::Output),
                        PortRef::new(node, channel, Side::Input),
                    );
                }
            }
            for (id, from, to) in drawn {
                built.push_display_wire(Wire {
                    id,
                    from,
                    to,
                    colour,
                    selected: false,
                    ignores_pointer: true,
                });
            }
        }
    }
}

/// How an instance's ring and name are drawn (NG-127c).
#[derive(Clone, Copy, Debug)]
pub(super) struct RingLook {
    pub(super) global: bool,
    pub(super) receiving: bool,
    /// Its port is under the pointer.
    pub(super) lit: bool,
    pub(super) bound: bool,
}

/// Which instance boxes get a ring, and how, by box key.
pub(super) fn rings(
    scene: &operandi_core::Scene,
    model: &operandi_core::rig_schematic::Schematic,
    hovered: Option<u64>,
) -> BTreeMap<String, RingLook> {
    let mut out = BTreeMap::new();
    for p in graph_ports::ports(scene) {
        let bound = p.is_bound(model);
        for (n, i) in p.instances.iter().enumerate() {
            let look = RingLook {
                global: p.global,
                receiving: i.receiving,
                lit: hovered == Some(p.id),
                bound,
            };
            out.insert(graph_ports::instance_key(p.id, n), look);
        }
    }
    out
}

/// An instance's dashed ring and name (NG-127c), drawn with its box so
/// they follow a drag. The ring sits round the dot; the name beside it in
/// a horizontal flow (centred on the dot), under it for a receiving
/// instance and over it for a giving one in a vertical flow. A global
/// port's ring is wider.
pub(super) fn paint_ring(f: &BoxFrame, ring: RingLook, vertical: bool) {
    let RingLook {
        global,
        receiving,
        lit,
        bound,
    } = ring;
    let zoom = f.transform.zoom;
    let r = f.rect;
    let off = (RING_RADIUS + RING_GLOBAL + LABEL_GAP) * zoom;
    let (centre, label, align) = match (vertical, receiving) {
        (false, true) => (
            r.left_center(),
            pos2(r.left() + off, r.center().y),
            Align2::LEFT_CENTER,
        ),
        (false, false) => (
            r.right_center(),
            pos2(r.right() - off, r.center().y),
            Align2::RIGHT_CENTER,
        ),
        (true, true) => (
            r.center_top(),
            pos2(r.center().x, r.top() + off),
            Align2::CENTER_TOP,
        ),
        (true, false) => (
            r.center_bottom(),
            pos2(r.center().x, r.bottom() - off),
            Align2::CENTER_BOTTOM,
        ),
    };
    let radius = ring_radius(global) * zoom;
    let step = (RING_DASH + RING_GAP) * zoom;
    let dashes = (std::f32::consts::TAU * radius / step).floor().max(4.) as usize;
    let slice = std::f32::consts::TAU / dashes as f32;
    let dash = slice * RING_DASH / (RING_DASH + RING_GAP);
    let accent = f.painter.ctx().style().visuals.selection.bg_fill;
    let text = if lit { accent } else { f.canvas_box.look.text };
    let colour = if lit {
        accent
    } else {
        text.gamma_multiply(if bound { 0.7 } else { 0.4 })
    };
    for d in 0..dashes {
        let a = d as f32 * slice;
        let at = |a: f32| centre + radius * vec2(a.cos(), a.sin());
        f.painter
            .line_segment([at(a), at(a + dash)], Stroke::new(RING_STROKE, colour));
    }
    f.painter.text(
        label,
        align,
        &f.canvas_box.title,
        FontId::proportional(LABEL_SIZE * zoom),
        text,
    );
}

/// What the new port's dialog was closed with.
enum DraftPick {
    None,
    Close,
    Create,
    /// Another instance of the port this output already feeds (NG-188).
    Another(u64),
    /// Bind this unbound port to the output (NG-69).
    Bind(u64),
}

/// The output already feeds a port: offer another instance of it.
fn another_form(ui: &mut Ui, id: u64, name: &str) -> DraftPick {
    ui.strong("Nodegraph port");
    let label = format!("Place another instance of \"{name}\"");
    if ui.button(label).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        return DraftPick::Another(id);
    }
    if ui.button("Cancel").clicked() {
        return DraftPick::Close;
    }
    DraftPick::None
}

/// A new port's name and scope, then the unbound ports it could bind.
fn new_port_form(ui: &mut Ui, draft: &mut PortDraft, unbound: &[(u64, String)]) -> DraftPick {
    let mut pick = DraftPick::None;
    ui.strong("New nodegraph port");
    let field = ui.add(
        crate::controls::field_edit::singleline(&mut draft.name)
            .hint_text("Name")
            .desired_width(f32::INFINITY),
    );
    crate::controls::numeric_tab::register(ui, &field, Some(&draft.name));
    field.request_focus();
    ui.horizontal(|ui| {
        ui.radio_value(&mut draft.global, false, "Local")
            .on_hover_text("Usable on this level only");
        ui.radio_value(&mut draft.global, true, "Global")
            .on_hover_text("Also usable inside the groups on this level");
    });
    let empty = draft.name.trim().is_empty();
    ui.horizontal(|ui| {
        let ok = ui.gated(
            empty.then_some("Give the port a name"),
            egui::Button::new("Create"),
        );
        if ok.clicked() {
            pick = DraftPick::Create;
        }
        if ui.button("Cancel").clicked() {
            pick = DraftPick::Close;
        }
    });
    if !empty && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        pick = DraftPick::Create;
    }
    if !unbound.is_empty() {
        ui.separator();
        ui.weak("Or bind an unbound port");
        for (id, name) in unbound {
            if ui.button(format!("Bind \"{name}\"")).clicked() {
                pick = DraftPick::Bind(*id);
            }
        }
    }
    pick
}

/// The line mapping a channel dragged out of the "+" menu as an output
/// when it isn't on the node yet.
fn map_first(view: &PageView, from: &PortRef) -> Vec<String> {
    let shown = view
        .schematic
        .nodes
        .iter()
        .any(|n| n.key == from.node.0 && n.outputs.contains(&from.port));
    if shown {
        return vec![];
    }
    vec![format!(
        "operandi.graph.map node:{} channel:{{{}}} as:output",
        from.node.0, from.port
    )]
}

impl Operandi {
    /// A wire from an output let go on empty background: ask for the new
    /// port's name and scope (NG-188).
    pub(super) fn schematic_port_draft(&mut self, from: &PortRef, screen: Pos2, t: Transform) {
        if from.side != Side::Output {
            return;
        }
        let at = t.to_page(screen);
        let name = graph_ports::default_name(&self.editor.scene, &from.node.0, &from.port);
        self.schematic.port_draft = Some(PortDraft {
            from: from.clone(),
            at: self
                .schematic_orientation()
                .orient_position([at.x.round(), (at.y - BOX_H / 2.).round()]),
            screen,
            name,
            global: false,
        });
    }

    /// The new port's dialog: name, Local or Global, Create or Cancel;
    /// Enter creates, Esc cancels. An output that already feeds a port
    /// offers another instance of it instead (NG-188), and unbound ports
    /// can be bound to it (NG-69).
    pub(super) fn schematic_port_dialog(
        &mut self,
        ui: &Ui,
        view: &PageView,
        page: Option<PageId>,
        lines: &mut Vec<String>,
    ) {
        let (Some(mut draft), Some(page)) = (self.schematic.port_draft.take(), page) else {
            return;
        };
        let scene = &self.editor.scene;
        let from = (&draft.from.node.0, &draft.from.port);
        let existing =
            graph_ports::port_from(scene, from.0, from.1).map(|p| (p.id, p.name.clone()));
        let unbound: Vec<(u64, String)> = graph_ports::ports(scene)
            .iter()
            .filter(|p| !p.is_bound(&view.schematic))
            .map(|p| (p.id, p.name.clone()))
            .collect();
        let mut pick = DraftPick::None;
        egui::Area::new(egui::Id::new("schematic-ng-port"))
            .fixed_pos(draft.screen)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                super::schematic_menu_list::menu_frame(ui).show(ui, |ui| {
                    ui.set_width(DIALOG_W);
                    pick = match &existing {
                        Some((id, name)) => another_form(ui, *id, name),
                        None => new_port_form(ui, &mut draft, &unbound),
                    };
                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        pick = DraftPick::Close;
                    }
                });
            });
        let out = match pick {
            DraftPick::None => {
                self.schematic.port_draft = Some(draft);
                return;
            }
            DraftPick::Close => return,
            DraftPick::Create => self.schematic_port_create_lines(page, view, &draft),
            DraftPick::Another(id) => {
                let mut out = vec![];
                let line = format!(
                    "operandi.graph.ngPortPlace port:{id} workspace:{{ws}} at:{}/{}",
                    draft.at[0], draft.at[1]
                );
                self.schematic_on_page(page, view, line, &mut out);
                out
            }
            DraftPick::Bind(id) => self.schematic_port_bind_lines(page, view, id, &draft),
        };
        lines.extend(out);
    }

    /// Create: the port, with its source mapped as an output first when
    /// it came from the "+" menu and isn't on the node yet. One undo step.
    fn schematic_port_create_lines(
        &mut self,
        page: PageId,
        view: &PageView,
        draft: &PortDraft,
    ) -> Vec<String> {
        let line = format!(
            "operandi.graph.ngPortAdd workspace:{{ws}} node:{} channel:{{{}}} name:{{{}}} scope:{} at:{}/{}",
            draft.from.node.0,
            draft.from.port,
            draft.name.trim(),
            if draft.global { "global" } else { "local" },
            draft.at[0],
            draft.at[1],
        );
        let mut out = map_first(view, &draft.from);
        self.schematic_on_page(page, view, line, &mut out);
        super::schematic_select::folded("New Nodegraph Port", out)
    }

    /// Bind: the unbound port takes this output as its source, with its
    /// receiving instance at the drop, and the source is wired again to
    /// every input its giving instances fed (NG-67, NG-69). One undo step.
    fn schematic_port_bind_lines(
        &mut self,
        page: PageId,
        view: &PageView,
        id: u64,
        draft: &PortDraft,
    ) -> Vec<String> {
        let Some(p) = graph_ports::ports(&self.editor.scene)
            .iter()
            .find(|p| p.id == id)
        else {
            return vec![];
        };
        let (node, channel) = (&draft.from.node.0, &draft.from.port);
        let feeds: Vec<String> = p
            .instances
            .iter()
            .flat_map(|i| i.feeds.iter().cloned())
            .collect();
        let mut out = map_first(view, &draft.from);
        let line = format!(
            "operandi.graph.ngPortBind port:{id} workspace:{{ws}} node:{node} channel:{{{channel}}} at:{}/{}",
            draft.at[0], draft.at[1]
        );
        self.schematic_on_page(page, view, line, &mut out);
        for f in &feeds {
            let Some((to, port)) = split_feed(f) else {
                continue;
            };
            match super::schematic_ui::connect_line(&view.schematic, node, channel, to, port) {
                Ok(line) => out.push(line),
                Err(e) => self.status = e,
            }
        }
        super::schematic_select::folded("Bind Nodegraph Port", out)
    }

    /// The lines that move port instances; the other places are left in
    /// `places` for the page.
    pub(super) fn schematic_port_moves(
        page: PageId,
        places: &mut Vec<(String, [f32; 2])>,
        lines: &mut Vec<String>,
    ) {
        if !matches!(page, PageId::Saved(_)) {
            return;
        }
        places.retain(|(key, at)| {
            let Some((id, n)) = graph_ports::parse_key(key) else {
                return true;
            };
            lines.push(format!(
                "operandi.graph.ngPortMove port:{id} instance:{n} at:{}/{}",
                at[0].round(),
                at[1].round()
            ));
            false
        });
    }

    /// An input's wire let go on empty background: list the ports it can
    /// use (NG-173, NG-189).
    pub(super) fn schematic_port_choice_open(&mut self, to: &PortRef, screen: Pos2, t: Transform) {
        if to.side != Side::Input || graph_ports::ports(&self.editor.scene).is_empty() {
            return;
        }
        let at = t.to_page(screen);
        self.schematic.port_choice = Some(PortChoice {
            to: to.clone(),
            at: self
                .schematic_orientation()
                .orient_position([at.x.round(), (at.y - BOX_H / 2.).round()]),
            screen,
            search: String::new(),
        });
    }

    /// The lines that feed `to` from port `id`: the rig wire from the
    /// port's source (NG-67), then a new giving instance at `at`, or one
    /// more input for `instance`. One undo step.
    pub(super) fn schematic_port_feed_lines(
        &mut self,
        page: PageId,
        view: &PageView,
        id: u64,
        instance: Option<usize>,
        to: &PortRef,
        at: [f32; 2],
    ) -> Vec<String> {
        let Some(p) = graph_ports::ports(&self.editor.scene)
            .iter()
            .find(|p| p.id == id)
        else {
            return vec![];
        };
        let (node, channel) = (p.node.clone(), p.channel.clone());
        let mut out = vec![];
        // An unbound port only records the input, wired when it is bound
        // again (NG-69).
        if p.is_bound(&view.schematic) {
            match super::schematic_ui::connect_line(
                &view.schematic,
                &node,
                &channel,
                &to.node.0,
                &to.port,
            ) {
                Ok(line) => out.push(line),
                Err(e) => {
                    self.status = e;
                    return vec![];
                }
            }
        }
        let feeds = graph_ports::feed(&to.node.0, &to.port);
        match instance {
            Some(n) => out.push(format!(
                "operandi.graph.ngPortFeed port:{id} instance:{n} feeds:{{{feeds}}}"
            )),
            None => self.schematic_on_page(
                page,
                view,
                format!(
                    "operandi.graph.ngPortPlace port:{id} workspace:{{ws}} at:{}/{} feeds:{{{feeds}}}",
                    at[0], at[1]
                ),
                &mut out,
            ),
        }
        super::schematic_select::folded("Use Nodegraph Port", out)
    }

    /// The list of ports for an input: search, then the ports by name,
    /// greyed with the reason when they can't feed it. Picking one places
    /// a giving instance where the wire was let go.
    pub(super) fn schematic_port_choice(
        &mut self,
        ui: &Ui,
        view: &PageView,
        page: Option<PageId>,
        lines: &mut Vec<String>,
    ) {
        use super::schematic_channel_pick::PickRow;
        use super::schematic_menu_list::{MENU_W, RowLook, menu_frame, menu_row, scrolled_rows};
        let (Some(mut choice), Some(page)) = (self.schematic.port_choice.take(), page) else {
            return;
        };
        let needle = choice.search.to_lowercase();
        let rows: Vec<(u64, PickRow, Color32)> = graph_ports::ports(&self.editor.scene)
            .iter()
            .filter(|p| p.name.to_lowercase().contains(&needle))
            .map(|p| {
                let refused = (p.node == choice.to.node.0)
                    .then(|| "It comes from this node: it would read itself back".to_owned());
                let colour = view
                    .schematic
                    .nodes
                    .iter()
                    .find(|n| n.key == p.node)
                    .map_or(ui.visuals().weak_text_color(), |n| {
                        let look = super::schematic_display::NodeLook {
                            scene: &self.editor.scene,
                            compact: false,
                            expanded: None,
                            metrics: &Default::default(),
                        };
                        crate::node_canvas::port_looks::wire_colour(
                            &look.port_type(n, &p.channel, true),
                        )
                    });
                (
                    p.id,
                    PickRow {
                        name: p.name.clone(),
                        refused,
                    },
                    colour,
                )
            })
            .collect();
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let mut chosen = None;
        let shown = egui::Area::new(egui::Id::new("schematic-ng-port-choice"))
            .fixed_pos(choice.screen)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                menu_frame(ui).show(ui, |ui| {
                    ui.set_width(MENU_W);
                    let field = ui.add(
                        crate::controls::field_edit::singleline(&mut choice.search)
                            .hint_text("Search ports")
                            .frame(false)
                            .desired_width(f32::INFINITY),
                    );
                    crate::controls::numeric_tab::register(ui, &field, Some(&choice.search));
                    field.request_focus();
                    ui.separator();
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        chosen = rows.iter().find(|r| r.1.refused.is_none()).map(|r| r.0);
                    }
                    scrolled_rows(ui, rows.len(), |ui| {
                        ui.spacing_mut().item_spacing.y = 0.;
                        if rows.is_empty() {
                            ui.weak("No nodegraph ports");
                        }
                        for (id, row, colour) in &rows {
                            let look = RowLook {
                                input: false,
                                held: false,
                                pointer,
                                dot: Some(*colour),
                            };
                            if menu_row(ui, row, &look).clicked {
                                chosen = Some(*id);
                            }
                        }
                    });
                });
            });
        let menu = shown.response.rect;
        if let Some(id) = chosen {
            let out = self.schematic_port_feed_lines(page, view, id, None, &choice.to, choice.at);
            lines.extend(out);
            return;
        }
        let cancel = ui.input(|i| {
            i.key_pressed(egui::Key::Escape)
                || (i.pointer.any_pressed()
                    && i.pointer.press_origin().is_some_and(|p| !menu.contains(p)))
        });
        if !cancel {
            self.schematic.port_choice = Some(choice);
        }
    }

    /// A wire from a giving instance let go on an input: one more input
    /// fed from that instance (NG-189). True when `from` is an instance.
    pub(super) fn schematic_port_dropped(
        &mut self,
        page: PageId,
        view: &PageView,
        from: &PortRef,
        to: &PortRef,
        lines: &mut Vec<String>,
    ) -> bool {
        let Some((id, n)) = graph_ports::parse_key(&from.node.0) else {
            return false;
        };
        let out = self.schematic_port_feed_lines(page, view, id, Some(n), to, [0., 0.]);
        lines.extend(out);
        true
    }

    /// Delete on selected instances: a giving one goes with the wires it
    /// stands for; the receiving one leaves the port unbound, its giving
    /// instances in place and the source's wires to their inputs removed
    /// (NG-69).
    pub(super) fn schematic_port_delete_lines(
        &self,
        view: &PageView,
        keys: &[String],
    ) -> Vec<String> {
        let mut picked: Vec<(u64, usize)> = keys
            .iter()
            .filter_map(|k| graph_ports::parse_key(k))
            .collect();
        // Highest instance first, so the indices still hold.
        picked.sort_by(|a, b| b.cmp(a));
        picked.dedup();
        let mut out = vec![];
        for p in graph_ports::ports(&self.editor.scene) {
            let mine: Vec<usize> = picked
                .iter()
                .filter(|(id, _)| *id == p.id)
                .map(|(_, n)| *n)
                .collect();
            let unbinds = mine
                .iter()
                .any(|n| p.instances.get(*n).is_some_and(|i| i.receiving));
            for (n, i) in p.instances.iter().enumerate() {
                if unbinds || mine.contains(&n) {
                    out.extend(i.feeds.iter().filter_map(|f| unwire(view, p, f)));
                }
            }
            for n in &mine {
                if p.instances.get(*n).is_some_and(|i| !i.receiving) {
                    out.push(format!(
                        "operandi.graph.ngPortUnplace port:{} instance:{n}",
                        p.id
                    ));
                }
            }
            if unbinds {
                out.push(format!("operandi.graph.ngPortUnbind port:{}", p.id));
            }
        }
        out
    }

    /// *Delete port*: the port, all its instances and the wires they stood
    /// for, in one undo step (NG-69).
    fn schematic_port_remove_lines(&self, view: &PageView, id: u64) -> Vec<String> {
        let Some(p) = graph_ports::ports(&self.editor.scene)
            .iter()
            .find(|p| p.id == id)
        else {
            return vec![];
        };
        let mut out: Vec<String> = p
            .instances
            .iter()
            .flat_map(|i| i.feeds.iter())
            .filter_map(|f| unwire(view, p, f))
            .collect();
        out.push(format!("operandi.graph.ngPortRemove port:{id}"));
        super::schematic_select::folded("Delete Nodegraph Port", out)
    }

    /// A selected instance's port, in a box at the canvas's top right
    /// (NG-189): its name and scope to edit, its type, source, instances
    /// and inputs fed, and *Delete port*.
    pub(super) fn schematic_port_properties(
        &mut self,
        ui: &mut Ui,
        canvas: Rect,
        view: &PageView,
        lines: &mut Vec<String>,
    ) {
        let mut keys = self
            .schematic
            .selected_nodes
            .iter()
            .filter_map(|k| graph_ports::parse_key(k));
        let (Some((id, _)), None) = (keys.next(), keys.next()) else {
            self.schematic.port_name = None;
            return;
        };
        let scene = &self.editor.scene;
        let Some(p) = graph_ports::ports(scene).iter().find(|p| p.id == id) else {
            return;
        };
        let facts = port_facts(scene, view, p);
        let (name, global) = (p.name.clone(), p.global);
        if self
            .schematic
            .port_name
            .as_ref()
            .is_none_or(|(i, _)| *i != id)
        {
            self.schematic.port_name = Some((id, name.clone()));
        }
        let area = Rect::from_min_size(
            pos2(
                canvas.right() - PROPS_W - PROPS_MARGIN,
                canvas.top() + PROPS_MARGIN,
            ),
            vec2(PROPS_W, canvas.height() - 2. * PROPS_MARGIN),
        );
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        let mut out = vec![];
        let mut remove = false;
        super::schematic_menu_list::menu_frame(&child).show(&mut child, |ui| {
            ui.set_width(PROPS_W - 2. * super::schematic_menu_list::MENU_MARGIN);
            ui.strong("Nodegraph port");
            let typed = &mut self.schematic.port_name.as_mut().expect("set above").1;
            let field =
                ui.add(crate::controls::field_edit::singleline(typed).desired_width(f32::INFINITY));
            crate::controls::numeric_tab::register(ui, &field, Some(typed));
            let done = field.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter));
            let trimmed = typed.trim().to_owned();
            if done && !trimmed.is_empty() && trimmed != name {
                out.push(format!(
                    "operandi.graph.ngPortSet port:{id} name:{{{trimmed}}}"
                ));
            }
            let mut g = global;
            ui.horizontal(|ui| {
                ui.radio_value(&mut g, false, "Local")
                    .on_hover_text("Usable on this level only");
                ui.radio_value(&mut g, true, "Global")
                    .on_hover_text("Also usable inside the groups on this level");
            });
            if g != global {
                let scope = if g { "global" } else { "local" };
                out.push(format!("operandi.graph.ngPortSet port:{id} scope:{scope}"));
            }
            for line in &facts {
                ui.label(line);
            }
            remove = ui.button("Delete port").clicked();
        });
        if remove {
            out = self.schematic_port_remove_lines(view, id);
            self.schematic.selected_nodes.clear();
        }
        lines.extend(out);
    }
}

/// The port's type, source, instances and inputs fed, one line each, for
/// its tooltip and properties (NG-127c, NG-189).
fn port_facts(scene: &operandi_core::Scene, view: &PageView, p: &GraphPort) -> Vec<String> {
    let model = &view.schematic;
    let source = model
        .nodes
        .iter()
        .find(|n| p.is_bound(model) && n.key == p.node);
    let (kind, from) = match source {
        Some(n) => {
            let look = super::schematic_display::NodeLook {
                scene,
                compact: false,
                expanded: None,
                metrics: &Default::default(),
            };
            (
                look.port_type(n, &p.channel, true).name().to_owned(),
                format!("\u{2190} {} \u{b7} {}", n.label, p.channel),
            )
        }
        None => ("\u{2014}".to_owned(), "Unbound".to_owned()),
    };
    let fed: usize = p.instances.iter().map(|i| i.feeds.len()).sum();
    vec![
        format!("Type: {kind}"),
        format!("Source: {from}"),
        format!("Instances: {}", p.instances.len()),
        format!("Inputs fed: {fed}"),
    ]
}

/// The tooltip of a hovered instance (NG-127c): name, type, scope,
/// source and inputs fed.
pub(super) fn port_tip(scene: &operandi_core::Scene, view: &PageView, key: &str) -> Option<String> {
    let (id, _) = graph_ports::parse_key(key)?;
    let p = graph_ports::ports(scene).iter().find(|p| p.id == id)?;
    let scope = if p.global { "Global" } else { "Local" };
    let mut tip = format!("{}\n{scope}", p.name);
    for line in port_facts(scene, view, p) {
        tip.push('\n');
        tip.push_str(&line);
    }
    Some(tip)
}

/// The line removing the rig wire from the source to the fed input `f`.
fn unwire(view: &PageView, p: &GraphPort, f: &str) -> Option<String> {
    let (node, channel) = (p.node.as_str(), p.channel.as_str());
    let (to, port) = split_feed(f)?;
    let w =
        view.schematic.wires.iter().find(|w| {
            w.from == node && w.from_port == channel && w.to == to && w.to_port == port
        })?;
    let port = if w.from.starts_with("piece:") {
        "out".to_owned()
    } else {
        w.to_port.clone()
    };
    Some(format!(
        "operandi.rig.unwire piece:{} port:{{{port}}}",
        w.piece
    ))
}
