//! What a canvas tells its level each frame. The canvas changes nothing
//! but its view: moves, wiring, deleting and menus are the level's to do
//! (as commands, so undo works as it does today, NE-15/16).
use super::geometry::Hits;
use super::marking::SelectOp;
use super::model::{BoxId, PortRef};
use eframe::egui::Pos2;

/// Why a gesture ended without finishing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CancelReason {
    /// The user pressed Escape (only with style `escape_cancels`).
    Escape,
    /// The canvas lost the pointer mid-drag (it wasn't drawn for a frame,
    /// or another widget took the drag).
    LostCapture,
    /// What the gesture was acting on left the model.
    ModelChanged,
    /// The level asked (`CanvasState::cancel`).
    Caller,
}

/// Where a wire being drawn was let go.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum WireDrop {
    /// On a port the level's `accepts` allows (NE-08).
    Compatible {
        to: PortRef,
    },
    /// On a port `accepts` refuses; the level may say why.
    Incompatible {
        to: PortRef,
    },
    /// On no port. For a lifted wire this means "disconnect" (SC-41).
    Empty,
    /// Back on the port it came from: nothing to do.
    Unchanged,
    Cancelled(CancelReason),
}

/// How a box move ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MoveEnd {
    Finished,
    /// The level puts the box back at `from`.
    Cancelled(CancelReason),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum CanvasEvent {
    /// A drag began on a movable box at page position `from` (its
    /// top-left corner).
    MoveStarted {
        id: BoxId,
        from: [f32; 2],
    },
    /// The dragged box's top-left corner is now at `to`; sent only when it
    /// changed.
    BoxMoved {
        id: BoxId,
        to: [f32; 2],
    },
    /// The move is over. Every `MoveStarted` gets exactly one.
    MoveEnded {
        id: BoxId,
        from: [f32; 2],
        to: [f32; 2],
        end: MoveEnd,
    },
    /// A wire drag ended. `from` is the fixed end; `lifted` is the port a
    /// picked-up wire was taken from (SC-30).
    WireDropped {
        from: PortRef,
        lifted: Option<PortRef>,
        drop: WireDrop,
    },
    /// A primary click (no drag) and everything under it.
    Clicked(Hits),
    /// A primary click on an unwired removable port's ✕ (NG-128b),
    /// reported instead of `Clicked`.
    RemovePort(PortRef),
    DoubleClicked(Hits),
    /// A double-click on the go-in mark of a box that opens a level
    /// (NG-81, NG-153), reported instead of `DoubleClicked`.
    OpenLevel(BoxId),
    /// A secondary click: the level opens its menu at `screen`.
    ContextMenu {
        hits: Hits,
        page: Pos2,
        screen: Pos2,
    },
    /// Delete or Backspace reached the canvas (style `keys`).
    DeleteKey {
        backspace: bool,
    },
    /// A drag started on a port that refuses it (NE-05); the message is
    /// the port's.
    Refused(String),
    /// A selection drag ended (NG-162): the boxes it reached and the wires
    /// between them, to combine with the selection by `op`. Only with a
    /// selection `tool`.
    Marked {
        boxes: Vec<BoxId>,
        wires: Vec<String>,
        op: SelectOp,
    },
    /// A cut line ended (NG-184a): the wires it crossed, maybe none. Sent
    /// for every cut drag, so the level can put its tool back.
    Cut {
        wires: Vec<String>,
    },
    /// The boxes that moved along with the dragged one (style
    /// `group_moves`): `(id, from, to)` each, sent once, just before the
    /// dragged box's `MoveEnded`, with the same `end`.
    MovedWith {
        boxes: Vec<(BoxId, [f32; 2], [f32; 2])>,
        end: MoveEnd,
    },
}
