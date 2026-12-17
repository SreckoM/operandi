//! Going into a group as its own level (NG-216): the go-in mark on a
//! group's title band (NG-81) or `operandi.graph.openLevel
//! level:group:<id>` goes in; a breadcrumb part or the go-out key
//! (NG-153) comes back out. Inside, only the group's nodes show, and its
//! ports are drawn as bars along the canvas's edges (NG-126): the
//! group's frame, stretched over the visible canvas, so its banks stay at
//! the edges while panning. The level you leave keeps its view (NG-82).

use crate::nodes::schematic_path::{Crumb, GROUP, LevelAddress};
use crate::*;
use operandi_core::rigging::graph_groups;

/// The inside bars' distance from the canvas's edges, in points.
const BAR_INSET: f32 = 4.;

impl Operandi {
    /// The breadcrumb's parts below Scene while inside a group: the
    /// groups round it, outermost first, then the group.
    pub(crate) fn schematic_group_crumbs(&self) -> Vec<Crumb> {
        let Some(id) = self.schematic.inside else {
            return Vec::new();
        };
        let scene = &self.editor.scene;
        let key = graph_groups::group_key(id);
        let mut chain = graph_groups::ancestors(scene, &key);
        chain.reverse();
        chain.push(id);
        chain
            .into_iter()
            .filter_map(|g| graph_groups::group(scene, g))
            .map(|g| Crumb {
                address: LevelAddress::of(GROUP, g.id),
                label: g.name.clone(),
            })
            .collect()
    }

    /// Shows the inside of group `target` (none: the top of the level).
    /// Going in keeps the view left behind and fits the group's nodes;
    /// coming out brings back the view the level had (NG-82).
    pub(crate) fn schematic_go_to_group(&mut self, target: Option<u64>) {
        let scene = &self.editor.scene;
        let depth = |g: Option<u64>| {
            g.map_or(0, |id| {
                graph_groups::ancestors(scene, &graph_groups::group_key(id)).len() + 1
            })
        };
        let (now, next) = (depth(self.schematic.inside), depth(target));
        if self.schematic.inside == target {
            return;
        }
        let page = self.schematic.page;
        let view = page.map(|p| self.schematic.view(p));
        if next > now {
            if let Some(v) = view {
                for _ in now..next {
                    self.schematic.outer_views.push(v);
                }
            }
            self.schematic.fit = Some(false);
        } else {
            let mut back = None;
            for _ in next..now {
                back = self.schematic.outer_views.pop().or(back);
            }
            match (page, back) {
                (Some(p), Some((pan, zoom))) if next < now => self.schematic.set_view(p, pan, zoom),
                _ => self.schematic.fit = Some(false),
            }
        }
        self.schematic.inside = target;
        self.schematic.selected_nodes.clear();
        self.schematic.selected_wires.clear();
    }

    /// The group gone into was ungrouped or undone away: back to the top.
    pub(super) fn schematic_inside_check(&mut self) {
        if let Some(id) = self.schematic.inside
            && graph_groups::group(&self.editor.scene, id).is_none()
        {
            self.schematic.inside = None;
            self.schematic.outer_views.clear();
        }
    }
}

/// The page area the inside bars frame: the visible canvas, a little in
/// from its edges, for the group gone into.
pub(super) fn inside_frame(
    inside: Option<u64>,
    panel: Rect,
    t: crate::node_canvas::view::Transform,
) -> Option<(u64, Rect)> {
    let id = inside?;
    let r = panel.shrink(BAR_INSET);
    Some((id, Rect::from_min_max(t.to_page(r.min), t.to_page(r.max))))
}
