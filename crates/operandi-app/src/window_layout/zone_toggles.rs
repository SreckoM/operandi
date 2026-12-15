//! The zone toggles at the top bar's right end (#809): one button each for
//! the Left, Lower and Right Viewport (window_pie.rs), always there while
//! the bar shows, also with every zone hidden, so a zone comes back with
//! one click.
//!
//! A click runs the zone's own line (`operandi.layout.zone zone:<word>`,
//! UIC-220), so the buttons, the Windows pie and scripts share one path.
//! A button is lit in the accent colour while its zone is open (UIC-23,
//! a toggle: UIC-24) and its tooltip names the zone and its key (UIC-04).
//!
//! The buttons are pop-up buttons (UIC-25, #1454): the corner triangle,
//! a right-click or press-and-hold opens the list of what the zone can
//! show (zone_menu.rs), so its content can be picked from outside it.
//!
//! The glyphs are drawn here: a window outline with the zone's side filled
//! in. Placeholder icons until the icon studio has rendered ones.
use crate::window_pie::{ZONE, Zone};
use crate::*;

/// The order the buttons sit in, left to right: as the zones lie around
/// the views.
pub(crate) const ORDER: [Zone; 3] = [Zone::Left, Zone::Lower, Zone::Right];
/// A button's size, as the zone strips' buttons (window_pie.rs).
const BUTTON: f32 = 20.;
/// The glyph's window outline inside a button.
const GLYPH: Vec2 = vec2(14., 11.);
/// How much of the glyph's window the zone's side takes.
const SIDE_SHARE: f32 = 0.34;

impl Operandi {
    /// The three toggles, drawn right to left so they end at the bar's
    /// right edge; `ui` is a right-to-left layout.
    pub(crate) fn zone_toggles(&mut self, ui: &mut Ui) {
        for zone in ORDER.into_iter().rev() {
            self.zone_toggle(ui, zone);
        }
    }

    fn zone_toggle(&mut self, ui: &mut Ui, zone: Zone) {
        let line = zone.line();
        let open = self.line_state(&line).is_some_and(|state| state.on);
        let (rect, response) = ui.allocate_exact_size(vec2(BUTTON, BUTTON), Sense::click());
        // UIC-06: F1 and a click open the viewport zones guide topic.
        self.help_region(response.interact_rect, ZONE);
        #[cfg(test)]
        self.window_pie.toggles.insert(zone, rect);
        if open {
            ui.painter()
                .rect_filled(rect, 3., ui.visuals().selection.bg_fill);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, 3., theme::hover());
        }
        paint_glyph(ui, rect, zone, open);
        paint_corner(ui, rect, open);
        // UIC-25 (#1454): right-click or press-and-hold opens the list of
        // what the zone can show; a plain click toggles it.
        let list =
            response.secondary_clicked() || crate::controls::press_hold::hold_opens(ui, &response);
        let response = response.on_hover_text(self.zone_toggle_tip(zone, &line));
        if response.clicked() {
            self.execute(&line);
        }
        let lit = match self.zone_pane(zone) {
            Some(pane) => Self::pane_content(&self.views, pane),
            None => Some(self.zone_saved(zone).content),
        };
        let chosen = egui::Popup::menu(&response)
            .id(Id::new(("zone-toggle-list", zone.word())))
            .open_memory(list.then_some(egui::SetOpenCommand::Bool(true)))
            .show(|ui| self.zone_content_list(ui, zone, lit))
            .and_then(|r| r.inner);
        if let Some(content) = chosen {
            self.execute(&crate::window_layout::zone_menu::show_line(zone, content));
        }
    }

    fn zone_toggle_tip(&self, zone: Zone, line: &str) -> String {
        // UIC-04: command lines with arguments can be mapped as extra keys.
        let mut title = format!("{}{}", zone.title(), self.shortcut(line));
        for binding in &self.global_keys.extras {
            if binding.command == line && !binding.chord.is_empty() {
                title.push_str(&format!("  [{}]", input::display_chord(&binding.chord)));
            }
        }
        format!("{title}\nShows or hides it.\nRight-click or hold: choose what it shows")
    }
}

/// UIC-25: the pop-up button's small triangle in its lower-right corner.
fn paint_corner(ui: &Ui, button: Rect, open: bool) {
    let colour = if open {
        ui.visuals().selection.stroke.color
    } else {
        theme::text()
    };
    let c = button.right_bottom() - vec2(1., 1.);
    ui.painter().add(Shape::convex_polygon(
        vec![c, c - vec2(0., 4.), c - vec2(4., 0.)],
        colour,
        Stroke::NONE,
    ));
}

/// A window outline with `zone`'s side filled.
fn paint_glyph(ui: &Ui, button: Rect, zone: Zone, open: bool) {
    let colour = if open {
        ui.visuals().selection.stroke.color
    } else {
        theme::text()
    };
    let frame = Rect::from_center_size(button.center(), GLYPH);
    let side = match zone {
        Zone::Left => {
            Rect::from_min_size(frame.min, vec2(frame.width() * SIDE_SHARE, frame.height()))
        }
        Zone::Right => Rect::from_min_max(
            pos2(frame.right() - frame.width() * SIDE_SHARE, frame.top()),
            frame.max,
        ),
        Zone::Lower => Rect::from_min_max(
            pos2(frame.left(), frame.bottom() - frame.height() * SIDE_SHARE),
            frame.max,
        ),
    };
    let painter = ui.painter();
    painter.rect_filled(side, 0., colour);
    painter.rect_stroke(
        frame,
        1.,
        Stroke::new(1_f32, colour),
        egui::StrokeKind::Inside,
    );
}
