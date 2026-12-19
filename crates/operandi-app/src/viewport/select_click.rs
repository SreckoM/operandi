//! Selecting with clicks: a click, Shift/Ctrl click, fill press, double
//! clicks for connected polygons and edge loops, Mouse Regions, and the
//! selection status line.
use super::*;

impl Operandi {
    /// Mouse Regions Trigger Selections: a right-click on a point, edge or
    /// polygon switches to that element's mode and selects it. False (and
    /// nothing happens) when the preference is off or nothing is there.
    pub(crate) fn mouse_region_click(&mut self, p: Pos2, r: Rect) -> bool {
        if !self.selection_preferences.mouse_regions {
            return false;
        }
        let Some((item, hit)) = self.pick_closest(p, r) else {
            return false;
        };
        let mode = match hit {
            Component::Vertex(_) => Mode::Vertex,
            Component::Edge(..) => Mode::Edge,
            Component::Polygon(_) => Mode::Polygon,
            _ => return false,
        };
        if self.editor.scene.selection.mode != mode {
            self.run(Command::Mode(mode));
        }
        self.click_select(Click {
            hit: Some((item, hit)),
            how: ClickHow::Replace,
            over_skipped_mesh: false,
        });
        true
    }
    /// Polygon Selection Fill: Shift+Cmd click (Shift+Ctrl off macOS) on a
    /// polygon inside a selected perimeter (Jason decision 2026-11-01,
    /// SEL-Q-M3); on any other polygon, the row between it and the last pick
    /// (SEL-PHY-03). Returns the gesture when the press belongs to Fill; other
    /// presses, including plain Shift+click, fall through to ordinary picking.
    pub(crate) fn fill_press(
        &mut self,
        pos: Pos2,
        r: Rect,
        mods: Modifiers,
    ) -> Option<input::GestureKind> {
        // `command` is Cmd on macOS and Ctrl elsewhere (synthetic events may
        // carry only `mac_cmd`).
        if self.editor.scene.selection.mode != Mode::Polygon
            || !mods.shift
            || !(mods.command || mods.mac_cmd)
            || mods.alt
        {
            return None;
        }
        match self.pick_component(pos, r) {
            Some((item, Component::Polygon(face))) => {
                // The clicked mesh's polygons (any active mesh).
                let before = self.editor.scene.selection.faces_of(item).to_vec();
                if !before.contains(&face) {
                    self.run(Command::SelectionFill { item, face });
                }
                let after = self.editor.scene.selection.faces_of(item).len();
                if after > before.len() + 1 {
                    self.status = format!("Selection Fill: {after} polygons selected");
                } else if !before.is_empty() && !before.contains(&face) {
                    // SEL-PHY-03: outside a selected perimeter (Fill found
                    // nothing but the polygon itself), the click picks the
                    // polygon and selects the row between it and the last
                    // pick.
                    if after == before.len() {
                        self.click_select(Click {
                            hit: Some((item, Component::Polygon(face))),
                            how: ClickHow::Add,
                            over_skipped_mesh: false,
                        });
                    }
                    self.execute("Select Between");
                    self.status = format!(
                        "Select Between: {} polygons selected",
                        self.editor.scene.selection.faces.len()
                    );
                }
            }
            _ => {
                self.status =
                    "Selection Fill: Shift+Cmd click a polygon inside the selected perimeter".into()
            }
        }
        Some(input::GestureKind::Blocked)
    }
    /// A single click still replaces the selection immediately. Remember
    /// the previous polygon seeds in case that click starts a double-click.
    pub(crate) fn remember_polygon_click_seeds(&mut self) {
        let selection = &self.editor.scene.selection;
        self.polygon_click_seeds = (selection.mode == Mode::Polygon
            && selection.component_count() > 1)
            .then(|| crate::PolygonClickSeeds {
                selection: Box::new(selection.clone()),
                view: self.active_view,
                tab: self.scenes.active_tab().id,
                revision: self.editor.revision,
            });
    }

    pub(crate) fn finish_polygon_click(&mut self) {
        if let Some(seeds) = &mut self.polygon_click_seeds {
            seeds.revision = self.editor.revision;
        }
    }

    pub(crate) fn take_polygon_click_seeds(
        &mut self,
        item: u64,
        face: u32,
    ) -> Option<Box<operandi_core::Selection>> {
        let seeds = self.polygon_click_seeds.take()?;
        (seeds.view == self.active_view
            && seeds.tab == self.scenes.active_tab().id
            && seeds.revision == self.editor.revision
            && seeds.selection.faces_of(item).contains(&face)
            && self.editor.scene.selection.faces_of(item).contains(&face))
        .then_some(seeds.selection)
    }

    /// The second press selects the clicked piece or expands the polygon
    /// selection when the double-click lands on one of its seeds.
    pub(crate) fn polygon_connected_double_click(
        &mut self,
        pos: Pos2,
        r: Rect,
        mods: Modifiers,
        now: f64,
        delay: f64,
    ) -> Option<input::GestureKind> {
        if self.editor.scene.selection.mode != Mode::Polygon {
            return None;
        }
        // Taken, not peeked: after a double-click, a third press starts over.
        let (first_time, first_pos) = self.last_component_press.take()?;
        if mods.ctrl
            || mods.alt
            || mods.command
            || mods.mac_cmd
            || now - first_time > delay
            || first_pos.distance(pos) > EDGE_DOUBLE_CLICK_DISTANCE
        {
            return None;
        }
        // Picked only on the second press, so an ordinary click on a big
        // mesh still costs one pick.
        let Some((item, Component::Polygon(face))) = self.pick_component(pos, r) else {
            return None;
        };
        // UIC-160: report the result of the same command the gesture dispatches.
        let command = match self.take_polygon_click_seeds(item, face) {
            Some(seeds) => Command::SelectPolygonIslands {
                seeds,
                uv_map: None,
            },
            None => Command::SelectConnectedPolygons {
                item,
                face,
                add: mods.shift,
            },
        };
        if self.run_ok(command) {
            let total = self.editor.scene.selection.component_count();
            self.status = format!("Select Connected: {total} selected Polygons");
        }
        Some(input::GestureKind::Blocked)
    }
    /// Edge mode: the second press of a double-click on an edge selects
    /// that edge's loop. With Shift, every selected edge expands into its
    /// loop. The first press was an ordinary click and picked its edge as its own
    /// undo step; the loop is one more "Select Loop" step. Returns the
    /// gesture when the press is that second press; any other press falls
    /// through to ordinary picking (and the caller remembers it as a
    /// possible first press).
    pub(crate) fn edge_loop_double_click(
        &mut self,
        pos: Pos2,
        r: Rect,
        mods: Modifiers,
        now: f64,
        delay: f64,
    ) -> Option<input::GestureKind> {
        // Taken, not peeked: after a double-click, a third press starts over.
        let (first_time, first_pos) = self.last_component_press.take()?;
        if self.editor.scene.selection.mode != Mode::Edge
            || mods.ctrl
            || mods.alt
            || mods.command
            || mods.mac_cmd
            || now - first_time > delay
            || first_pos.distance(pos) > EDGE_DOUBLE_CLICK_DISTANCE
        {
            return None;
        }
        // Picked only on the second press, so an ordinary click on a big
        // mesh still costs one pick.
        let Some((item, Component::Edge(a, b))) = self.pick_component(pos, r) else {
            return None;
        };
        let selection = &self.editor.scene.selection;
        let before = selection.component_count();
        if mods.shift && before > 1 && selection.edges_of(item).contains(&(a.min(b), a.max(b))) {
            self.run(Command::Selection(SelectionOperation::Loop));
        } else {
            self.run(Command::SelectEdgeLoop {
                item,
                a,
                b,
                add: mods.shift,
            });
        }
        let after = self.editor.scene.selection.component_count();
        // With Shift the first press already added the clicked edge.
        let grew = if mods.shift {
            after > before
        } else {
            after > 1
        };
        self.status = if grew {
            format!("Select Loop: {after} selected Edge")
        } else {
            format!("Edge loop stops here; {after} selected Edge")
        };
        Some(input::GestureKind::Blocked)
    }
    /// Whether painting `hit` (adding it, or removing it with `remove`)
    /// would change the selection, counting its Symmetry counterpart.
    pub(super) fn paint_changes(&self, item: u64, hit: Component, remove: bool) -> bool {
        let scene = &self.editor.scene;
        let s = &scene.selection;
        // A component of any active mesh paints into that mesh's selection;
        // Shift/Ctrl item paints add and remove items.
        if hit != Component::Item
            && s.item != Some(item)
            && !scene.shown_active_meshes().contains(&item)
        {
            return true;
        }
        // UIC-161: paint uses the selection commands at the displayed stack level.
        if hit != Component::Item
            && s.item == Some(item)
            && let Some(level) = self.editor.stack_level(item)
        {
            let stack = s
                .on_stack
                .as_deref()
                .filter(|st| st.item == item && st.level == level);
            let selected = stack.is_some_and(|st| match hit {
                Component::Vertex(v) => st.vertices.contains(&v),
                Component::Edge(a, b) => st.edges.contains(&(a.min(b), a.max(b))),
                Component::Polygon(f) => st.faces.contains(&f),
                Component::Item => false,
            });
            return selected == remove;
        }
        let selected = |c: Component| match c {
            Component::Vertex(v) => s.vertices_of(item).contains(&v),
            Component::Edge(a, b) => s.edges_of(item).contains(&(a.min(b), a.max(b))),
            Component::Polygon(f) => s.faces_of(item).contains(&f),
            Component::Item => s.item == Some(item) || s.also.contains(&item),
        };
        let mirror = scene.symmetric_counterpart(item, hit, self.editor.active_symmetry());
        [Some(hit), mirror]
            .into_iter()
            .flatten()
            .any(|c| selected(c) == remove)
    }
    /// Picks at `p` and applies the click; true when it hit a component.
    pub(crate) fn select_at(&mut self, p: Pos2, r: Rect, mods: Modifiers) -> bool {
        self.click_at(None, p, r, mods)
    }
    /// `select_at` for a click in a view: it also keeps the Instancer copy
    /// it hit for the Picked Copies rows (in `ctx`'s memory).
    pub(crate) fn click_at(
        &mut self,
        ctx: Option<&egui::Context>,
        p: Pos2,
        r: Rect,
        mods: Modifiers,
    ) -> bool {
        // A copy in front of the meshes wins the click; a glyph, drawn over
        // everything, still wins over the copy.
        let copy_hit = self
            .glyph_at(p, r)
            .is_none()
            .then(|| self.pick_replica_copy(p, r))
            .flatten();
        let hit = copy_hit
            .map(|(rep, _)| (rep, Component::Item))
            .or_else(|| self.pick_component(p, r))
            .or_else(|| {
                self.pick_reference_member(p, r)
                    .map(|id| (id, Component::Item))
            })
            // UIC-243: Backdrops go through the same click selection service.
            .or_else(|| self.pick_backdrop(p, r).map(|id| (id, Component::Item)));
        if let Some(ctx) = ctx {
            let copy = copy_hit.and_then(|(rep, i)| i.map(|i| (rep, i)));
            crate::items::replicator_ui::remember_picked_copy(
                ctx,
                self.scenes.active_tab().id,
                copy,
                mods.shift,
            );
        }
        let how = ClickHow::from_keys(mods.shift, mods.ctrl);
        // Only a plain click on nothing needs to know what it missed.
        let over_skipped_mesh =
            hit.is_none() && how == ClickHow::Replace && self.on_other_mesh(p, r);
        if !self.click_select(Click {
            hit,
            how,
            over_skipped_mesh,
        }) {
            return hit.is_some();
        }
        if hit.is_some() {
            // SL-03: Shortest Path Mode adds the path to a Shift+clicked element.
            self.shortest_path_after_click(mods.shift, mods.ctrl);
        }
        self.selection_status();
        // #150: a plain click on a curve opens its Draw tool on it.
        if how == ClickHow::Replace && matches!(hit, Some((_, Component::Polygon(_)))) {
            self.open_curve_tool_on_selection();
        }
        hit.is_some()
    }
    /// Every viewport selection click ends here (AR-23): the hit becomes
    /// a selection change in `click_select::resolve`, so a later selection
    /// style changes one place. False when only the active mesh picks
    /// here (the status line says so).
    pub(crate) fn click_select(&mut self, click: Click) -> bool {
        match click_select::resolve(&self.editor.scene, click) {
            click_select::Outcome::Run(command) => self.run(*command),
            click_select::Outcome::Nothing => {}
            click_select::Outcome::OnlyActiveMeshPicks => {
                self.status =
                    "Only the active mesh picks here (Preferences > Selection: Pick Other \
                     Meshes in Component Modes)"
                        .into();
                return false;
            }
        }
        true
    }
    /// Whether `p` is over a mesh that limited picking (`pick_only`) skips.
    pub(super) fn on_other_mesh(&self, p: Pos2, r: Rect) -> bool {
        let only = self.pick_only();
        !only.is_empty()
            && self
                .pick_surface()
                .pick(&self.camera, p, r)
                .is_some_and(|(id, _, _)| !only.contains(&id))
    }
    /// "N selected <mode>" in the status line.
    pub(super) fn selection_status(&mut self) {
        let s = &self.editor.scene.selection;
        // Components count over every active mesh.
        self.status = format!(
            "{} selected {:?}",
            match s.mode {
                // Picks on a Mesh Stack's result (MSS-30) count too.
                Mode::Vertex | Mode::Edge | Mode::Polygon => {
                    s.component_count()
                        + self.editor.stack_selection().map_or(0, |st| match s.mode {
                            Mode::Vertex => st.vertices.len(),
                            Mode::Edge => st.edges.len(),
                            _ => st.faces.len(),
                        })
                }
                Mode::Item | Mode::Center | Mode::Pivot => usize::from(s.item.is_some()),
            },
            s.mode
        );
    }
}
