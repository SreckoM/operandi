//! The Brushes pie (spec PIE-15, engine gap PIE-E2): B opens it while a
//! sculpt or paint brush is the active tool; otherwise B keeps its normal
//! meaning (Bevel, Edge Bevel, Vertex Bevel by selection mode).
//!
//! Its key is tool-scoped: the binding's scope names the brush tools
//! (`keymap::Scope::of_action`), which makes it more specific than the
//! Bevel keys, so the Input Map shows no clash; the pie opener only takes
//! the key while a brush is active (`Operandi::pie_chord`).
//!
//! Its slots pick the active brush's tip, the sculpt brushes' while a
//! sculpt brush is on and no paint tool (`Operandi::sculpt_context`), the
//! paint tools' otherwise, as the toolbox's tip row does:
//! `operandi.paint.activeTip kind:<tip>`.
use crate::command_handlers::Commands;
use crate::painting::word;
use crate::*;
use operandi_core::command_registry::{self as table, Area};
use operandi_core::command_runtime::CommandState;
use operandi_core::paint_tips::TipChoice;

/// The pie's id and the Input Map line that opens it.
#[cfg(test)]
pub const PIE: &str = "pie.brushes";
pub const PIE_LINE: &str = "operandi.pie.open pie.brushes";
/// What its key's scope names as the tools it needs: any sculpt or paint
/// brush (a group, not one tool's label).
pub const SCOPE_TOOL: &str = "Sculpt or Paint Brush";
/// The command its slots run.
pub(crate) const ACTIVE_TIP: &str = "operandi.paint.activeTip";

/// Whether `action` is a tool-scoped pie line: only the Brushes pie's.
pub fn tool_scoped(action: &str) -> bool {
    action == PIE_LINE
}

impl Operandi {
    /// A sculpt or paint brush is the active tool.
    pub(crate) fn brush_active(&self) -> bool {
        self.painting.brush.tool.is_some() || self.sculpt.brush.is_some()
    }

    /// The active brush's tip now.
    fn active_tip(&self) -> TipChoice {
        self.active_tips().choice
    }
}

const TIP_ARGS: &[table::Arg] = &[table::arg(
    "kind",
    table::ArgType::Choice(&[
        "smooth",
        "hard",
        "procedural",
        "sphere",
        "image",
        "stamp",
        "text",
    ]),
    table::Unit::None,
)];

/// `operandi.paint.activeTip` and its answer (lit on the current tip,
/// greyed with no brush active).
pub(crate) fn register(r: &mut Commands) {
    r.add_host_command(
        table::script(
            ACTIVE_TIP,
            Area::Tools,
            "The active brush's tip: the sculpt brushes' while a sculpt brush is on and no paint tool (as operandi.paint.sculptTip), else the paint tools' (as operandi.paint.tip). The Brushes pie's slots (B with a brush active).",
        )
        .args(TIP_ARGS)
        .example("operandi.paint.activeTip kind:sphere")
        .operandi()
        .ui(),
        |a, c| {
            let Some(kind) = word(c.rest, "kind", 0).filter(|k| TipChoice::named(k).is_some())
            else {
                a.status = "Usage: operandi.paint.activeTip kind:<smooth|hard|procedural|sphere|image|stamp|text>".into();
                return;
            };
            let verb = if a.sculpt_context() {
                "operandi.paint.sculptTip"
            } else {
                "operandi.paint.tip"
            };
            a.execute(&format!("{verb} kind:{kind}"));
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    r.answer(ACTIVE_TIP, |a, c| {
        if !a.brush_active() {
            return CommandState::unless(Some("Start a sculpt or paint brush first"));
        }
        let want = word(c.rest, "kind", 0).and_then(|k| TipChoice::named(&k));
        CommandState::lit(want == Some(a.active_tip()))
    })
    .unwrap_or_else(|e| panic!("{e}"));
}
