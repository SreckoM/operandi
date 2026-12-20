//! Select Through (Jason, 2026-12-19, from Greg's Discord ask): a global
//! switch. While it is on and Move, Rotate, Scale or Transform is live, a
//! plain left press on an item (Item mode) or a point, edge or polygon
//! (component modes) that isn't selected selects it, and the same drag
//! moves it with the tool. The tool never has to be dropped to pick
//! something else.
//!
//! What stays as it was: a handle under the pointer still wins; a press
//! on something already selected drags the whole selection; a press on
//! empty space drags the tool and keeps the selection (a live tool never
//! clears it there). Shift or Ctrl on an element adds or removes it
//! (Jason, 2026-12-20); in empty space they keep their tool jobs.
//!
//! This deliberately differs from the reference, where a press on empty
//! space drops the tool in component modes (Jason, 2026-12-19: "lets
//! build it the way he wants").
use super::pointer_press::Press;
use super::*;

impl Operandi {
    /// The Select Through press, when it applies: a plain press selects
    /// the unselected thing under the pointer, brings the tool back on it
    /// and starts the tool's drag; Shift or Ctrl on an element adds or
    /// removes it (Jason, 2026-12-20). None leaves the press to the tool.
    pub(super) fn select_through_press(
        &mut self,
        l: &operandi_core::Live,
        press: Press,
        continues: bool,
        screen_rule: bool,
    ) -> Option<input::GestureKind> {
        let m = press.modifiers;
        let add_or_remove = !m.alt && !m.mac_cmd && (m.shift != m.ctrl);
        if !self.selection_preferences.select_through
            || !(m.is_none() || add_or_remove)
            || !l.tool.transforms_items()
            || self.handle_hit(press.pos, press.r).is_some()
        {
            return None;
        }
        let (item, hit) = self.pick_component(press.pos, press.r)?;
        if add_or_remove {
            // Over an element only; in empty space Shift and Ctrl keep
            // their drag jobs (continue, constrain).
            self.select_through_pick(l.tool, press, m);
            return Some(input::GestureKind::Blocked);
        }
        if continues || self.hit_is_selected(item, hit) {
            return None;
        }
        if !self.select_through_pick(l.tool, press, egui::Modifiers::NONE) {
            // Only the active mesh picks here; the status line says why.
            return Some(input::GestureKind::Blocked);
        }
        let live = self.editor.session.live.clone()?;
        Some(self.live_transform_press(&live, press, false, screen_rule))
    }

    /// The step made so far is kept, as a Drop keeps it; the click (with
    /// `mods`: replace, Shift adds, Ctrl removes) is its own undo step,
    /// then `tool` starts again on the new selection. True when it picked.
    fn select_through_pick(&mut self, tool: Tool, press: Press, mods: egui::Modifiers) -> bool {
        self.run(Command::Drop);
        self.run(Command::BeginSelection);
        let picked = self.click_at(None, press.pos, press.r, mods);
        self.run(Command::EndSelection { cancel: false });
        self.activate(tool);
        picked
    }

    /// Whether `hit` on `item` is already part of the selection.
    fn hit_is_selected(&self, item: u64, hit: Component) -> bool {
        let s = &self.editor.scene.selection;
        match hit {
            Component::Item => s.item == Some(item) || s.also.contains(&item),
            Component::Vertex(v) => s.vertices_of(item).contains(&v),
            Component::Edge(a, b) => s.edges_of(item).contains(&(a.min(b), a.max(b))),
            Component::Polygon(f) => s.faces_of(item).contains(&f),
        }
    }

    /// The `Select Through` command: turns the switch on or off and saves
    /// it with the selection preferences.
    pub(crate) fn toggle_select_through(&mut self) {
        let p = &mut self.selection_preferences;
        p.select_through = !p.select_through;
        let on = p.select_through;
        self.status = format!("Select Through {}", if on { "on" } else { "off" });
        if let Err(error) = self
            .selection_preferences
            .save(&self.environment.paths().selection_preferences())
        {
            self.status = format!("Select Through changed; could not save it: {error}");
        }
    }
}
