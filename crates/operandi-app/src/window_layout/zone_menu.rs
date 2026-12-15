//! What a viewport zone can show (#1454): any panel, as a normal viewport,
//! picked from one list that two places open.
//!
//! - **The zone's own panel menu**: the ⏷ button at the right end of the
//!   zone's content strip (window_pie.rs). While the zone shows a panel
//!   that isn't one of the strip's quick icons, its name sits beside the
//!   button.
//! - **The zone's toggle**: the top bar's zone buttons (zone_toggles.rs)
//!   sit outside the zone, so they also work while it is shut. They are
//!   pop-up buttons (UIC-25): a click still opens and closes the zone;
//!   the corner triangle, a right-click or press-and-hold opens the list.
//!
//! The list: the strip's quick contents first (the zone's presets, with
//! their icons, to get back to a usual content fast), then All Panels with
//! every registered panel by the "+" menu's categories (UIC-156). The
//! content on show (or, for a shut zone, the one it opens with) is lit. A
//! pick runs the zone's line, `operandi.layout.zone zone:<word>
//! show:{<name>}`, so it opens the zone with that content.
//!
//! Provisional: Modo-style Custom presets (a user's own saved zone
//! contents) and kit views are not offered yet.
use crate::panel_registry::{Category, REGISTRY};
use crate::window_pie::{CONTENTS, Content, STRIP, ZONE, Zone};
use crate::*;
use operandi_layout::Pane;

/// The strip's panel menu button's width.
const MENU_BUTTON: f32 = 18.;
/// Room kept between a shown panel's name and the menu button.
const NAME_GAP: f32 = 4.;

/// The zone line that shows `content` in `zone` (and opens it).
pub(crate) fn show_line(zone: Zone, content: Content) -> String {
    format!("{ZONE} zone:{} show:{{{}}}", zone.word(), content.name())
}

/// Every panel the list offers under All Panels, by category: (category,
/// contents). The 3D and UV View sit under 3D Views, as in the "+" menu.
pub(crate) fn all_panels() -> Vec<(Category, Vec<Content>)> {
    Category::ALL
        .iter()
        .map(|&c| {
            let mut contents: Vec<Content> = if c == Category::Views3d {
                vec![Content::View3d, Content::Uv]
            } else {
                Vec::new()
            };
            contents.extend(
                REGISTRY
                    .iter()
                    .filter(|t| t.category == c)
                    .map(|t| Content::Panel(t.kind)),
            );
            (c, contents)
        })
        .filter(|(_, contents)| !contents.is_empty())
        .collect()
}

impl Operandi {
    /// The list of contents for `zone`, `lit` marked; returns the one
    /// picked this frame.
    pub(crate) fn zone_content_list(
        &mut self,
        ui: &mut Ui,
        zone: Zone,
        lit: Option<Content>,
    ) -> Option<Content> {
        self.menu_owned_input = true;
        let mut chosen = None;
        ui.label(RichText::new(zone.title()).strong());
        for (content, name, slug) in CONTENTS {
            if !content.offered_in(Some(zone)) {
                continue;
            }
            let on = lit == Some(content);
            let button = match crate::icons::Icon::from_slug(slug) {
                Some(icon) => crate::icons::button(ui, icon, name).selected(on),
                None => Button::selectable(on, name),
            };
            if ui.add(button).clicked() {
                chosen = Some(content);
            }
        }
        ui.separator();
        ui.menu_button("All Panels", |ui| {
            for (category, contents) in all_panels() {
                ui.menu_button(category.label(), |ui| {
                    for content in contents {
                        let on = lit == Some(content);
                        if ui.add(Button::selectable(on, content.name())).clicked() {
                            chosen = Some(content);
                        }
                    }
                });
            }
        });
        if chosen.is_some() {
            ui.close();
        }
        chosen
    }

    /// The panel menu at the right end of `zone`'s strip (and the name of
    /// a panel the quick icons don't have); returns where the quick icons
    /// must end.
    pub(crate) fn zone_strip_menu(
        &mut self,
        ui: &mut Ui,
        pane: Pane,
        zone: Zone,
        strip: Rect,
        current: Option<Content>,
    ) -> f32 {
        let button = Rect::from_min_size(
            pos2(strip.right() - MENU_BUTTON - 4., strip.top() + 2.),
            vec2(MENU_BUTTON, STRIP - 4.),
        );
        let id = Id::new(("zone-strip-menu", pane));
        let response = ui
            .interact(button, id, Sense::click())
            .on_hover_text(format!("{}: show any panel", zone.title()));
        if response.hovered() {
            ui.painter().rect_filled(button, 3., theme::hover());
        }
        paint_down_triangle(ui, button.center());
        #[cfg(test)]
        self.window_pie.menus.insert(zone, button);
        let mut end = button.left() - NAME_GAP;
        if let Some(content) = current.filter(|c| !c.quick()) {
            let galley = ui.painter().layout_no_wrap(
                content.name().to_owned(),
                crate::typography::standard_font(),
                ui.visuals().selection.stroke.color,
            );
            let at = pos2(
                end - galley.size().x,
                strip.center().y - galley.size().y / 2.,
            );
            end = at.x - NAME_GAP;
            ui.painter()
                .galley(at, galley, ui.visuals().selection.stroke.color);
        }
        let chosen = egui::Popup::menu(&response)
            .id(id.with("popup"))
            .show(|ui| self.zone_content_list(ui, zone, current))
            .and_then(|r| r.inner);
        if let Some(content) = chosen.filter(|c| Some(*c) != current) {
            self.window_pie.queue(show_line(zone, content));
        }
        end
    }
}

/// A small ▾ centred on `at`.
pub(crate) fn paint_down_triangle(ui: &Ui, at: Pos2) {
    ui.painter().add(Shape::convex_polygon(
        vec![
            at + vec2(-3.5, -2.),
            at + vec2(3.5, -2.),
            at + vec2(0., 2.5),
        ],
        theme::text(),
        Stroke::NONE,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_panels_holds_every_registered_panel_and_the_views_once() {
        let all: Vec<Content> = all_panels().into_iter().flat_map(|(_, c)| c).collect();
        for t in REGISTRY {
            let n = all.iter().filter(|&&c| c == Content::Panel(t.kind)).count();
            assert_eq!(n, 1, "{}", t.name);
        }
        assert!(all.contains(&Content::View3d) && all.contains(&Content::Uv));
        assert_eq!(all.len(), REGISTRY.len() + 2);
    }

    #[test]
    fn every_panel_is_named_back_to_itself() {
        for (_, contents) in all_panels() {
            for content in contents {
                assert_eq!(Content::named(content.name()), Some(content));
                let line = show_line(Zone::Lower, content);
                assert!(
                    line.ends_with(&format!("show:{{{}}}", content.name())),
                    "{line}"
                );
            }
        }
    }
}
