//! Viewport side of the shared drag layer ("drag controls", hauls in code;
//! loop-slice-2026-11-15/BEHAVIOR-DRAG-LAYER.md, BIBLE UIC-76). The table
//! and the axis lock live in `operandi_core::haul`; this file starts a haul
//! from a press and, each frame, writes the new value through the tool's
//! own Tool Properties field, so a haul is checked, clamped and previewed
//! exactly like typing in that field.
//!
//! Where it sits (DL-01): presses on a tool's handles, its on-screen
//! controls (Loop Slice's bar) and the falloff layer's own right-drag are
//! taken before this; a button the tool's row doesn't list falls through to
//! the tool's own drag (DL-09). The whole press-to-release is one undo
//! tweak of the session (the press holds the pointer).
//!
//! FreeHaul stage 2 (UIC-76, UIC-326): what each button and direction
//! drives is the factory row with the user's own choices on top
//! (`haul::overrides`, set on the fields' haul icons). One direction may
//! drive several values; each frame writes them all and publishes once.
//! A button the user gave a value beats the tool's built-in drag for it
//! (`begin_user_haul`), never its handles or navigation, and a click
//! without a drag still does the old click's job.
use crate::form::{Kind, Unit};
use crate::tool_form::{Bind, ToolFields};
use crate::*;
use operandi_core::haul::{self, Axis, Button, Rate, Slot, Tracker, feel};

/// DT-22 (measured): Ctrl slows a right drag to a tenth, the same
/// factor as Ctrl on a left drag off the handles (DT-09, the viewport's
/// `FINE_HAUL_SPEED`); kept here so the view area needn't reach into the
/// viewport.
const CTRL_RIGHT_HAUL_SPEED: f32 = 0.1;

/// What a press that never moved does instead of hauling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum HaulClick {
    Nothing,
    /// Loop Slice: the click picks a ring (LS-03), as before hauls.
    LoopSliceRing(Modifiers),
    /// Smooth Shift: a middle click clones the shift, as before hauls.
    CloneSmoothShift,
    /// Edge Bevel and Edge Chamfer: a middle click repeats the step
    /// (MR-01); a middle drag changes Depth on this step (DT-05).
    Repeat,
    /// A transform tool whose left or right button the user gave a value
    /// (UIC-318, 320 amendments): the click still places the Action Center.
    PlaceCenter(Tool),
    /// A transform tool whose middle button the user gave a value: the
    /// click still repeats the last drag's amounts (HM-04).
    RepeatTransform,
}

/// The value a haul has locked onto.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Locked {
    key: String,
    label: String,
    start: f64,
    rate: Rate,
    /// The last value the tool took (the field may clamp).
    shown: f64,
    /// A percentage: Ctrl and Shift snap it instead of slowing it (PF-12).
    percent: bool,
}

impl Locked {
    /// The value after `distance` pixels of pointer travel, `speed` of
    /// which count; a percentage with a snap `step` lands on it (PF-12)
    /// and takes the whole travel, as Ctrl snaps it instead of slowing it.
    fn target(&self, distance: f32, speed: f32, step: Option<f64>) -> f64 {
        if self.percent
            && let Some(step) = step
        {
            let value = self.start + haul::change(distance, self.rate);
            return crate::controls::percent_snap::snap(value, step);
        }
        self.start + haul::change(distance * speed, self.rate)
    }
}

/// One pointer move of a haul: the distance along the locked axis, the
/// share of it that counts (Ctrl's slow-down) and the percent snap step.
#[derive(Clone, Copy)]
struct Travel {
    distance: f32,
    speed: f32,
    percent_step: Option<f64>,
}

impl Travel {
    fn value(self, locked: &Locked) -> f64 {
        locked.target(self.distance, self.speed, self.percent_step)
    }
}

/// Whose values a haul drives: the live editor tool, or a create tool
/// that runs its own numeric session (Cone, Ellipsoid, Torus, Capsule, Arc,
/// Tube; GitHub #13).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Owner {
    Tool(Tool),
    Session(haul::Session),
    /// The selected Mesh Stack primitive op, with no tool on (GitHub #26):
    /// its values change through the op, one undo step per drag.
    Op {
        op: operandi_core::mesh_stack_editor::OpRef,
        row: &'static haul::Row,
        gesture: u64,
    },
}
impl Owner {
    /// The factory row, if the table has one.
    pub(crate) fn row(self) -> Option<&'static haul::Row> {
        match self {
            Owner::Tool(t) => haul::row(t),
            Owner::Session(s) => haul::session_row(s),
            Owner::Op { row, .. } => Some(row),
        }
    }
    /// The owner's stable id for the user's hauls (`haul::overrides`):
    /// `Tool:Bevel`, `Session:Cone`, `Op:prim.cylinder.item`.
    pub(crate) fn id(self) -> String {
        match self {
            Owner::Tool(t) => format!("Tool:{t:?}"),
            Owner::Session(s) => format!("Session:{s:?}"),
            Owner::Op { row, .. } => format!("Op:{}", row.tool),
        }
    }
}

/// One haul in progress.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HaulDrag {
    pub(crate) owner: Owner,
    pub(crate) button: Button,
    pub(crate) tracker: Tracker,
    pub(crate) click: HaulClick,
    /// The values the drag drives, once its direction is clear; empty when
    /// it drives none (each refused or greyed).
    locked: Option<Vec<Locked>>,
    /// Metres per screen pixel at the press, for distance values: the same
    /// view scale as the drag anywhere (`update_off_handle`).
    metres_per_pixel: f64,
    /// The axis has locked and the drag has begun changing a value: the
    /// release does no click.
    started: bool,
    /// How much of the pointer's travel counts: Ctrl (held at the press)
    /// makes a right drag ten times finer (DT-22).
    speed: f32,
    /// The step percentages snap to: Ctrl (1 %) or Shift (10 %) held at the
    /// press (PF-12, `percent_snap.rs`).
    percent_step: Option<f64>,
}

/// A field's number, unit and greying, as the haul needs them.
struct FieldInfo {
    value: f64,
    unit: Unit,
    label: String,
    greyed: Option<String>,
}

/// Mac stand-ins for the buttons a trackpad lacks (DL-Q04, provisional):
/// Cmd+left-drag hauls like a middle drag, Cmd+Shift+left-drag like a
/// right drag. Ctrl is left alone: on a Mac a Ctrl+click is the real Ctrl
/// and never a right-click (BIBLE "Keys", FLAGS F1), and Ctrl already
/// constrains drags. Cmd and Cmd+Shift mean nothing to a live tool off its
/// handles (the Cmd menu and Cmd+Shift Fill only run with no tool).
pub(crate) fn trackpad_button(mods: Modifiers) -> Option<Button> {
    if !mods.mac_cmd || mods.alt || mods.ctrl {
        return None;
    }
    Some(if mods.shift {
        Button::Right
    } else {
        Button::Middle
    })
}

pub(crate) fn button_of(button: PointerButton) -> Option<Button> {
    match button {
        PointerButton::Primary => Some(Button::Left),
        PointerButton::Middle => Some(Button::Middle),
        PointerButton::Secondary => Some(Button::Right),
        _ => None,
    }
}

/// Which panel serves the owner's fields (`ToolFields::HAUL_PANEL`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Panel {
    Live,
    Primitive,
    Surface,
    Cone,
    Ellipsoid,
    Shape,
}
pub(crate) fn panel(owner: Owner) -> Panel {
    let tool = match owner {
        Owner::Tool(tool) => tool,
        Owner::Session(haul::Session::Cone) => return Panel::Cone,
        Owner::Session(haul::Session::Ellipsoid) => return Panel::Ellipsoid,
        Owner::Session(_) => return Panel::Shape,
        // Served by `op_field` / `op_set` before the panels.
        Owner::Op { .. } => return Panel::Live,
    };
    if tool.is_primitive() {
        Panel::Primitive
    } else if tool.is_smooth_shift() {
        Panel::Surface
    } else {
        Panel::Live
    }
}

fn field_info<T: ToolFields>(app: &Operandi, key: &str) -> Option<FieldInfo> {
    let p = T::params(app)?;
    let form = T::form(app, &p);
    let field = form.fields().into_iter().find(|f| f.row.key == key)?;
    let (Bind::Number { get, .. }, Kind::Number { unit, .. }) = (&field.bind, &field.row.kind)
    else {
        return None;
    };
    Some(FieldInfo {
        value: get(&p),
        unit: *unit,
        label: field.row.label.clone(),
        greyed: field.disabled_tip.clone(),
    })
}

/// Write `value` through field `key`'s own setter and publish it. Returns
/// the value the tool then shows.
fn field_set<T: ToolFields>(app: &mut Operandi, key: &str, value: f64) -> Result<f64> {
    let p = T::params(app).ok_or("The tool isn't active")?;
    let form = T::form(app, &p);
    let field = form
        .fields()
        .into_iter()
        .find(|f| f.row.key == key)
        .ok_or_else(|| format!("{key} isn't on this tool's panel"))?;
    let Bind::Number { get, set } = &field.bind else {
        return Err(format!("{key} isn't a number"));
    };
    let mut q = p.clone();
    set(&mut q, value)?;
    T::publish(app, q)?;
    T::published(app);
    let p = T::params(app).ok_or("The tool isn't active")?;
    Ok(get(&p))
}

/// Write several values through their fields' own setters on one copy of
/// the tool's values, then publish once (FreeHaul: one update per frame).
/// A setter that refuses leaves that value as it was. Returns what each
/// field then shows, in order.
fn fields_set<T: ToolFields>(app: &mut Operandi, values: &[(String, f64)]) -> Result<Vec<f64>> {
    let p = T::params(app).ok_or("The tool isn't active")?;
    let form = T::form(app, &p);
    let fields = form.fields();
    let number = |key: &str| {
        fields.iter().find_map(|f| match &f.bind {
            Bind::Number { get, set } if f.row.key == key => Some((get.clone(), set.clone())),
            _ => None,
        })
    };
    let binds: Vec<_> = values.iter().map(|(key, _)| number(key)).collect();
    let mut q = p.clone();
    for ((_, value), bind) in values.iter().zip(&binds) {
        if let Some((_, set)) = bind {
            let _ = set(&mut q, *value);
        }
    }
    T::publish(app, q)?;
    T::published(app);
    let p = T::params(app).ok_or("The tool isn't active")?;
    Ok(values
        .iter()
        .zip(&binds)
        .map(|((_, value), bind)| bind.as_ref().map_or(*value, |(get, _)| get(&p)))
        .collect())
}

impl Operandi {
    fn haul_field(&self, owner: Owner, key: &str) -> Option<FieldInfo> {
        if let Owner::Op { op, .. } = owner {
            return self.op_haul_field(op, key);
        }
        match panel(owner) {
            Panel::Live => field_info::<crate::live_fields::LiveFields>(self, key),
            Panel::Primitive => field_info::<crate::primitive_panel::PrimitiveFields>(self, key),
            Panel::Surface => field_info::<crate::smooth_shift_panel::SurfaceFields>(self, key),
            Panel::Cone => field_info::<crate::cone_panel::ConeFields>(self, key),
            Panel::Ellipsoid => field_info::<crate::ellipsoid_panel::EllipsoidFields>(self, key),
            Panel::Shape => field_info::<crate::shape_panel::ShapeFields>(self, key),
        }
    }
    fn haul_set(&mut self, owner: Owner, key: &str, value: f64) -> Result<f64> {
        if let Owner::Op { op, gesture, .. } = owner {
            return self.op_haul_set(op, gesture, key, value);
        }
        match panel(owner) {
            Panel::Cone => field_set::<crate::cone_panel::ConeFields>(self, key, value),
            Panel::Ellipsoid => {
                field_set::<crate::ellipsoid_panel::EllipsoidFields>(self, key, value)
            }
            Panel::Shape => field_set::<crate::shape_panel::ShapeFields>(self, key, value),
            Panel::Live => field_set::<crate::live_fields::LiveFields>(self, key, value),
            Panel::Primitive => {
                field_set::<crate::primitive_panel::PrimitiveFields>(self, key, value)
            }
            Panel::Surface => {
                field_set::<crate::smooth_shift_panel::SurfaceFields>(self, key, value)
            }
        }
    }

    /// Several values at once, one publish (`fields_set`); a Mesh Stack op
    /// takes them one by one inside the drag's one undo step.
    fn haul_set_many(&mut self, owner: Owner, values: &[(String, f64)]) -> Result<Vec<f64>> {
        if let Owner::Op { op, gesture, .. } = owner {
            return Ok(values
                .iter()
                .map(|(key, v)| self.op_haul_set(op, gesture, key, *v).unwrap_or(*v))
                .collect());
        }
        match panel(owner) {
            Panel::Cone => fields_set::<crate::cone_panel::ConeFields>(self, values),
            Panel::Ellipsoid => fields_set::<crate::ellipsoid_panel::EllipsoidFields>(self, values),
            Panel::Shape => fields_set::<crate::shape_panel::ShapeFields>(self, values),
            Panel::Live => fields_set::<crate::live_fields::LiveFields>(self, values),
            Panel::Primitive => fields_set::<crate::primitive_panel::PrimitiveFields>(self, values),
            Panel::Surface => fields_set::<crate::smooth_shift_panel::SurfaceFields>(self, values),
        }
    }

    /// What `slot` drives for `owner`: the factory row with the user's
    /// own choices on top (UIC-326).
    pub(crate) fn haul_targets(&self, owner: Owner, slot: Slot) -> Vec<String> {
        self.haul_overrides.targets(&owner.id(), owner.row(), slot)
    }

    /// Field `key`'s label on `owner`'s panel, else the key itself.
    pub(crate) fn haul_label(&self, owner: Owner, key: &str) -> String {
        self.haul_field(owner, key)
            .map_or_else(|| key.to_owned(), |f| f.label)
    }

    /// Whether a drag with `button` drives anything for `owner`.
    fn haul_claims(&self, owner: Owner, button: Button) -> bool {
        self.haul_overrides.claims(&owner.id(), owner.row(), button)
    }

    #[cfg(test)]
    pub(crate) fn haul_field_exists(&self, tool: Tool, key: &str) -> bool {
        self.haul_field(Owner::Tool(tool), key).is_some()
    }
    /// The armed create session's field `key`, as a haul reads it.
    #[cfg(test)]
    pub(crate) fn haul_session_value(&self, key: &str) -> Option<f64> {
        let session = self.haul_session(Button::Right)?;
        self.haul_field(Owner::Session(session), key)
            .map(|f| f.value)
    }

    /// The live tool, when the layer claims `button` for it.
    pub(crate) fn haul_tool(&self, button: Button) -> Option<Tool> {
        let tool = self.editor.session.live.as_ref()?.tool;
        self.haul_claims(Owner::Tool(tool), button).then_some(tool)
    }

    /// The create session whose row claims `button`, when no editor tool
    /// is live (GitHub #13).
    fn haul_session(&self, button: Button) -> Option<haul::Session> {
        self.haul_session_any()
            .filter(|s| self.haul_claims(Owner::Session(*s), button))
    }

    /// The tool whose Tool Properties a haul icon belongs to (UIC-326):
    /// the live tool, else the armed create session, whatever its hauls.
    pub(crate) fn haul_panel_owner(&self) -> Option<Owner> {
        match self.editor.session.live.as_ref() {
            Some(live) => Some(Owner::Tool(live.tool)),
            None => self.haul_session_any().map(Owner::Session),
        }
    }

    /// The armed create session, when no editor tool is live.
    fn haul_session_any(&self) -> Option<haul::Session> {
        use haul::Session;
        if self.editor.session.live.is_some() {
            return None;
        }
        let session = if self.editor.session.cone.is_some() {
            Session::Cone
        } else if self.editor.session.ellipsoid.is_some() {
            Session::Ellipsoid
        } else {
            match self.editor.session.shape.as_ref()?.kind() {
                ShapeKind::Torus => Session::Torus,
                ShapeKind::Capsule => Session::Capsule,
                ShapeKind::Arc => Session::Arc,
                ShapeKind::Tube => Session::Tube,
                ShapeKind::Text | ShapeKind::Teapot => return None,
            }
        };
        Some(session)
    }

    /// The selected primitive op, when its row claims `button` (GitHub
    /// #26). `selected_primitive_op` already needs no tool and no task.
    fn haul_op(&self, button: Button) -> Option<Owner> {
        let (op, _) = self.selected_primitive_op()?;
        let item = self.editor.scene.item(op.item)?;
        let stack = item.mesh_stack.as_ref()?;
        let kind = &stack.ops.iter().find(|o| o.id == op.op)?.kind;
        let row = haul::meshop_row(kind.type_id())?;
        let owner = Owner::Op {
            op,
            row,
            gesture: crate::colour_field::next_gesture(),
        };
        self.haul_claims(owner, button).then_some(owner)
    }

    /// Whose values a drag with `button` drives, if the layer claims it.
    pub(crate) fn haul_owner(&self, button: Button) -> Option<Owner> {
        self.haul_tool(button)
            .map(Owner::Tool)
            .or_else(|| self.haul_session(button).map(Owner::Session))
            .or_else(|| self.haul_op(button))
    }

    /// The owner, when the user (not the factory table) gave `button` a
    /// value: then the drag beats the tool's built-in drag for that button
    /// (UIC-76, 318, 320, 326).
    pub(crate) fn haul_user_owner(&self, button: Button) -> Option<Owner> {
        self.haul_owner(button)
            .filter(|o| self.haul_overrides.user_claims(&o.id(), button))
    }

    /// A press with `button` that the user's own hauls take ahead of the
    /// tool's built-in drag; a click still does the old job
    /// (`user_haul_click`). `None` leaves the press to the usual order.
    pub(crate) fn begin_user_haul(
        &mut self,
        button: Button,
        pos: Pos2,
        r: Rect,
        mods: Modifiers,
    ) -> Option<input::GestureKind> {
        self.haul_user_owner(button)?;
        let click = self.user_haul_click(button, mods);
        self.begin_haul(button, pos, r, click)
    }

    /// What a still click does when the user's hauls took the press: the
    /// job the press had before (UIC-76).
    fn user_haul_click(&self, button: Button, mods: Modifiers) -> HaulClick {
        let tool = self.editor.session.live.as_ref().map(|l| l.tool);
        let transform = tool.filter(|t| t.transforms_items());
        match (button, transform) {
            // UIC-318, 320: the click places the Action Center.
            (Button::Left | Button::Right, Some(t)) => HaulClick::PlaceCenter(t),
            // HM-04: the click repeats the last drag's amounts.
            (Button::Middle, Some(_)) if mods.is_none() => HaulClick::RepeatTransform,
            // MR-01: the click keeps the step and repeats it.
            (Button::Middle, _) if self.creation_repeat_applies(PointerButton::Middle, mods) => {
                HaulClick::Repeat
            }
            _ => self.haul_click(button, mods),
        }
    }

    /// Op value `key` as a haul reads it: a whole number, labelled from
    /// the op's own field.
    fn op_haul_field(
        &self,
        op: operandi_core::mesh_stack_editor::OpRef,
        key: &str,
    ) -> Option<FieldInfo> {
        let item = self.editor.scene.item(op.item)?;
        let kind = &item
            .mesh_stack
            .as_ref()?
            .ops
            .iter()
            .find(|o| o.id == op.op)?
            .kind;
        let value = kind.values().get(key)?.as_f64()?;
        let label = kind
            .def()
            .and_then(|d| {
                d.fields()
                    .iter()
                    .find(|f| f.key == key)
                    .map(|f| f.label.to_string())
            })
            .unwrap_or_else(|| key.to_owned());
        Some(FieldInfo {
            value,
            unit: Unit::Count,
            label,
            greyed: None,
        })
    }

    /// Sets op value `key` (at least 1) as one undo step per drag
    /// (SAFE-13, as the op's handles do); an op that refuses the value
    /// keeps the last one it took.
    fn op_haul_set(
        &mut self,
        op: operandi_core::mesh_stack_editor::OpRef,
        gesture: u64,
        key: &str,
        value: f64,
    ) -> Result<f64> {
        let n = value.round().max(1.) as u64;
        let mut values = serde_json::Map::new();
        values.insert(key.to_owned(), n.into());
        let previous = self.editor.history.undo_fold.replace(gesture);
        let ok = self.run_ok(Command::MeshOpSet { op, values });
        self.editor.history.undo_fold = previous;
        if !ok {
            return Err(self.status.clone());
        }
        self.op_haul_field(op, key)
            .map(|f| f.value)
            .ok_or_else(|| format!("{key} isn't on this operation"))
    }

    /// Start a haul with `button` at `pos`, or `None` when the live tool's
    /// row doesn't list that button (DL-09).
    pub(crate) fn begin_haul(
        &mut self,
        button: Button,
        pos: Pos2,
        r: Rect,
        click: HaulClick,
    ) -> Option<input::GestureKind> {
        let owner = self.haul_owner(button)?;
        let first = |axis| {
            self.haul_targets(owner, Slot { button, axis })
                .into_iter()
                .next()
        };
        let pair = haul::Pair {
            sideways: first(Axis::Sideways),
            up: first(Axis::Up),
        };
        // DT-22 (measured): Ctrl slows a right drag to a tenth, as it does
        // the left drag off the handles (DT-09); a middle drag ignores it.
        let fine = match button {
            Button::Right => true,
            // DT-09's Ctrl on a left drag off the handles, when the user's
            // left haul took that drag (UIC-318 amendment).
            Button::Left => self.haul_overrides.user_claims(&owner.id(), button),
            Button::Middle => false,
        };
        let speed = if fine && self.handle_constrain {
            CTRL_RIGHT_HAUL_SPEED
        } else {
            1.
        };
        Some(input::GestureKind::Haul(Box::new(HaulDrag {
            owner,
            button,
            tracker: Tracker::new([pos.x, pos.y], &pair),
            click,
            locked: None,
            metres_per_pixel: self.camera.distance / (r.height() as f64 * 0.9),
            started: false,
            speed,
            percent_step: crate::controls::percent_snap::step(
                self.handle_constrain,
                self.handle_coarse,
            ),
        })))
    }

    /// What a press with `button` that never moves does.
    pub(crate) fn haul_click(&self, button: Button, _mods: Modifiers) -> HaulClick {
        let tool = self.editor.session.live.as_ref().map(|l| l.tool);
        match (tool, button) {
            (Some(t), Button::Middle) if t.is_smooth_shift() => HaulClick::CloneSmoothShift,
            _ => HaulClick::Nothing,
        }
    }

    /// Whether `pos` is on the live tool's own on-screen control, which
    /// takes the press before the drag layer (DL-01).
    pub(crate) fn haul_on_tool_control(&self, pos: Pos2, r: Rect) -> bool {
        match self.editor.session.live.as_ref() {
            Some(l) if l.tool == Tool::LoopSlice => self.loop_slice_bar_hit(&l.params, pos, r),
            _ => false,
        }
    }

    /// How fast field `key` changes per pixel (provisional; `haul::feel`).
    fn haul_rate(&self, key: &str, unit: Unit, mpp: f64) -> Rate {
        if key == "loop_slice_position" {
            // LS-Q02: one bar pixel per screen pixel; the field is percent.
            let length = self
                .editor
                .session
                .live
                .as_ref()
                .map_or(200., |l| l.params.slice.loop_slice.length.max(1.));
            return Rate::PerPixel(100. / length * feel::LOOP_SLICE_BAR_PX_PER_PX);
        }
        if key == "chamfer_depth" {
            // DT-05 (measured on Edge Bevel; Edge Chamfer and Chamfer
            // share the value and its feel): +32 % per 100 px.
            return Rate::PerPixel(feel::DEPTH_PERCENT_PER_PX);
        }
        match unit {
            Unit::Count => Rate::Whole,
            Unit::Distance => Rate::PerPixel(mpp),
            Unit::Angle => Rate::PerPixel(feel::DEGREES_PER_PX),
            Unit::Percent => Rate::PerPixel(feel::PERCENT_PER_PX),
            Unit::Factor | Unit::Scalar | Unit::Suffix(_) => Rate::PerPixel(feel::SCALAR_PER_PX),
        }
    }

    /// Whether a haul may change field `key` although its panel row is
    /// greyed. DT-05 (drag-tool parity v0.1, measured): Edge Bevel's middle
    /// drag changes Depth at any Segments, so a Round (or profiled) bevel's
    /// Depth, greyed only because Segments 1 has no middle points to move,
    /// still takes the drag and keeps the value for when Segments goes up.
    /// Square and Sharp still refuse: they ignore Depth at every Segments.
    /// The row stays greyed (UIC-117): it still does nothing to the shape.
    fn haul_past_greying(&self, owner: Owner, key: &str) -> bool {
        let Some(live) = self.editor.session.live.as_ref() else {
            return false;
        };
        let p = &live.params;
        owner == Owner::Tool(Tool::EdgeBevel)
            && live.tool == Tool::EdgeBevel
            && key == "chamfer_depth"
            && (p.edge_bevel.profile.active()
                || p.edge_bevel.shape == operandi_core::EdgeBevelShape::Round)
    }

    /// The values a drag with `drag.button` along `axis` drives, each with
    /// its start; values that are missing or greyed are left out, and when
    /// none is left the status line says why.
    fn haul_lock(&mut self, drag: &HaulDrag, axis: Axis) -> Vec<Locked> {
        let owner = drag.owner;
        let keys = self.haul_targets(
            owner,
            Slot {
                button: drag.button,
                axis,
            },
        );
        let mut locked = Vec::new();
        let mut refusal = None;
        for key in keys {
            let Some(info) = self.haul_field(owner, &key) else {
                refusal.get_or_insert(format!("Drag control {key} isn't on this tool's panel"));
                continue;
            };
            if let Some(why) = info.greyed.filter(|_| !self.haul_past_greying(owner, &key)) {
                refusal.get_or_insert(format!("{}: {why}", info.label));
                continue;
            }
            locked.push(Locked {
                percent: info.unit == Unit::Percent || key == "loop_slice_position",
                rate: self.haul_rate(&key, info.unit, drag.metres_per_pixel),
                key,
                label: info.label,
                start: info.value,
                shown: info.value,
            });
        }
        if locked.is_empty()
            && let Some(why) = refusal
        {
            self.status = why;
        }
        locked
    }

    /// The pointer moved to `pos` during a haul.
    pub(crate) fn haul_move(&mut self, drag: &mut HaulDrag, pos: Pos2) {
        let Some((axis, distance)) = drag.tracker.update([pos.x, pos.y]) else {
            return;
        };
        drag.started = true;
        if drag.locked.is_none() {
            // Lock once: the rest of the drag drives these (or nothing).
            drag.locked = Some(self.haul_lock(drag, axis));
        }
        let owner = drag.owner;
        let travel = Travel {
            distance,
            speed: drag.speed,
            percent_step: drag.percent_step,
        };
        let Some(locked) = drag.locked.as_mut() else {
            return;
        };
        match locked.as_mut_slice() {
            [] => {}
            [one] => self.haul_one(owner, one, travel),
            many => self.haul_many(owner, many, travel),
        }
    }

    /// One value: written alone, so a value past the field's limit can
    /// step back to the limit.
    fn haul_one(&mut self, owner: Owner, locked: &mut Locked, travel: Travel) {
        let value = travel.value(locked);
        if (value - locked.shown).abs() < 1e-12 {
            return;
        }
        let (key, label) = (locked.key.clone(), locked.label.clone());
        let mut result = self.haul_set(owner, &key, value);
        // A whole number dragged fast past its limit (say below Segments 0
        // in one mouse move) steps back toward the last value taken until
        // one is, so it lands on the limit instead of short of it.
        if result.is_err() && locked.rate == Rate::Whole {
            let dir = (locked.shown - value).signum();
            let mut v = value + dir;
            while (locked.shown - v) * dir > 0.5 {
                if let Ok(shown) = self.haul_set(owner, &key, v) {
                    result = Ok(shown);
                    break;
                }
                v += dir;
            }
        }
        match result {
            Ok(shown) => {
                locked.shown = shown;
                self.clear_fields();
                self.status = format!("{label}: {}", haul_text(shown));
            }
            // A value the tool refuses (past a limit) stops at the last
            // one it took, like the mini-slider scrub.
            Err(e) => self.status = format!("{label}: {e}"),
        }
    }

    /// Several values (UIC-326): all written on one copy of the tool's
    /// values and published once. A field that clamps or refuses keeps
    /// its last value; a combined result the tool refuses drops the frame.
    fn haul_many(&mut self, owner: Owner, locked: &mut [Locked], travel: Travel) {
        let values: Vec<(String, f64)> = locked
            .iter()
            .map(|l| (l.key.clone(), travel.value(l)))
            .collect();
        if values
            .iter()
            .zip(locked.iter())
            .all(|((_, v), l)| (v - l.shown).abs() < 1e-12)
        {
            return;
        }
        match self.haul_set_many(owner, &values) {
            Ok(shown) => {
                for (l, v) in locked.iter_mut().zip(shown) {
                    l.shown = v;
                }
                self.clear_fields();
                self.status = locked
                    .iter()
                    .map(|l| format!("{}: {}", l.label, haul_text(l.shown)))
                    .collect::<Vec<_>>()
                    .join(" · ");
            }
            Err(e) => self.status = e,
        }
    }

    /// The button came up at `pos`. A press that never moved does its
    /// click instead.
    pub(crate) fn haul_release(&mut self, drag: &HaulDrag, pos: Pos2, r: Rect) {
        if drag.started || drag.tracker.moved([pos.x, pos.y]) {
            return;
        }
        match drag.click {
            HaulClick::Nothing => {}
            HaulClick::LoopSliceRing(mods) => {
                if let Some(p) = self.slice_params() {
                    self.loop_slice_pick_ring(p, drag.tracker.start_pos(), r, mods);
                }
            }
            HaulClick::CloneSmoothShift => {
                self.run(Command::CloneSmoothShift);
                self.clear_fields();
            }
            HaulClick::Repeat => {
                self.creation_repeat_click();
                self.clear_fields();
            }
            HaulClick::PlaceCenter(tool) => {
                self.right_place_center(tool, drag.tracker.start_pos(), r);
                self.clear_fields();
            }
            HaulClick::RepeatTransform => self.repeat_transform_click(),
        }
    }
}

impl Operandi {
    /// HM-04's middle click, when the user's middle haul took the press:
    /// a typed amount still showing is kept as its own step, then the last
    /// drag's amounts are applied again.
    fn repeat_transform_click(&mut self) {
        if self.editor.transform_change_pending() {
            self.run(Command::CommitTransformStep);
        }
        match self.editor.repeat_transform_params() {
            Ok(params) => {
                self.run(Command::Preview(params));
            }
            Err(e) => self.status = e,
        }
        self.clear_fields();
    }
}

/// A value for the status line: whole numbers without decimals.
fn haul_text(v: f64) -> String {
    if v.fract() == 0. {
        format!("{v:.0}")
    } else {
        format!("{v:.3}")
    }
}

trait StartPos {
    fn start_pos(&self) -> Pos2;
}
impl StartPos for Tracker {
    fn start_pos(&self) -> Pos2 {
        pos2(self.start[0], self.start[1])
    }
}

#[cfg(test)]
mod percent_snap_tests {
    use super::*;

    fn locked(percent: bool) -> Locked {
        Locked {
            key: "k".into(),
            label: "K".into(),
            start: 37.4,
            rate: Rate::PerPixel(0.5),
            shown: 37.4,
            percent,
        }
    }

    /// PF-12 (Jason 2026-12-14): Ctrl snaps a percentage to whole percents
    /// and Shift to tens, at full speed; a distance keeps Ctrl's slow-down.
    #[test]
    fn percent_hauls_snap_and_distances_slow() {
        let fine = Some(1.);
        assert_eq!(locked(true).target(10., 0.1, fine), 42.);
        assert_eq!(locked(true).target(10., 1., Some(10.)), 40.);
        assert!((locked(true).target(10., 1., None) - 42.4).abs() < 1e-9);
        assert!((locked(false).target(10., 0.1, fine) - 37.9).abs() < 1e-9);
    }
}
