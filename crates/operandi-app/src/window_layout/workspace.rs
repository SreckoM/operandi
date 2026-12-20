//! Scoped workspace controls. UI layout/configuration never owns modeling data.
use crate::prefs_file::PrefsFile;
use crate::unavailable::Gate;
use crate::*;
use theme::workspace as palette;

/// GL-13: a Group Locator's own Properties tab.
pub(crate) const GROUP_LOCATOR_TAB: &str = "Group Locator";
use operandi_core::locator::PARENT_TO_GROUP_LOCATOR;
pub(crate) fn number_text(value: f64, unit: &str) -> String {
    // Distances show in the user's Distance Units.
    if unit == " m" {
        return operandi_core::units::format_distance(value);
    }
    if value.abs() < 1e-12 {
        return format!("0{unit}");
    }
    if value != 0. && value.abs() < 0.00001 {
        let text = format!("{value:.12}");
        return format!("{}{unit}", text.trim_end_matches('0').trim_end_matches('.'));
    }
    let text = format!("{value:.5}");
    format!("{}{unit}", text.trim_end_matches('0').trim_end_matches('.'))
}

impl Operandi {
    /// A component-mode button. Its width comes from the base label so a
    /// held modifier never reflows the bar; label, lit state and shortcut
    /// hint come from whatever the button resolves to (button_variants.rs).
    pub(crate) fn component_button(
        &mut self,
        ui: &mut Ui,
        button: button_variants::ButtonId,
    ) -> Response {
        // Wide enough for the base and every variant, so a held key never
        // reflows the bar (MB: the button keeps its width).
        let font = FontId::proportional(icons::MODE_BAR_LABEL_SIZE);
        // The label alone: no "[1]" key hint on the mode buttons (Jason,
        // 2026-12-14; the tooltip still names the key, button_variants.rs).
        let label_text = |_: &Self, shown: &button_variants::Shown| shown.label.to_string();
        let text_width = std::iter::once(button_variants::Mods::NONE)
            .chain(button_variants::variants(button).iter().map(|v| v.mods))
            .map(|mods| {
                let text = label_text(self, &button_variants::resolve(button, mods));
                ui.painter()
                    .layout_no_wrap(text, font.clone(), theme::text())
                    .size()
                    .x
            })
            .fold(0., f32::max);
        let (rect, response) = ui.allocate_exact_size(vec2(text_width + 30., 22.), Sense::click());
        let shown = self.shown(button);
        let text = label_text(self, &shown);
        let active = self.action_active(shown.action);
        let enabled = self.action_enabled(shown.action);
        ui.painter()
            .rect_filled(rect, 2., theme::chrome::button_fill(&response, active));
        let mode = match button.base() {
            button_variants::ButtonAction::Mode(mode) => mode,
            _ => Mode::Polygon,
        };
        // UIC-22, UIC-23. Keep the same icon slot for every mode and
        // leave the active colour to the button background.
        let icon = match mode {
            Mode::Vertex => icons::Icon::Vertex,
            Mode::Edge => icons::Icon::Edge,
            Mode::Item => icons::Icon::SelectItem,
            _ => icons::Icon::Polygon,
        };
        icons::paint(
            ui,
            Rect::from_min_size(rect.min + vec2(2., 1.), vec2(20., 20.)),
            icon,
        );
        ui.painter().text(
            rect.left_center() + vec2(25., 0.),
            Align2::LEFT_CENTER,
            &text,
            font,
            if !enabled {
                theme::disabled_text()
            } else if active {
                theme::chrome::active_text()
            } else {
                theme::text()
            },
        );
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::SelectableLabel, enabled, active, &text)
        });
        theme::chrome::own_activation(ui, &response);
        theme::chrome::focus(ui, rect, &response);
        let tooltip = self.variant_tooltip(button);
        let why = self.action_unavailable(shown.action);
        crate::unavailable::explain(response, why).on_hover_text(tooltip)
    }
    pub(crate) fn right_sidebar(&mut self, ctx: &Context) {
        let items = !self.is_floating(floating::Panel::Items);
        let properties = !self.is_floating(floating::Panel::Properties);
        if !items && !properties {
            // Both float: the command line keeps a strip of its own.
            self.command_history_strip(ctx);
            return;
        }
        if self.layouts.right_collapsed {
            self.collapsed_side(ctx, collapse_line::Bar::Right);
            return;
        }
        // Drawn after the toolbox, so the available width already leaves it out.
        let max_right = layout::right_max(ctx.available_rect().width(), 0.);
        // MN-08: a maximised Items or Properties group fills the column.
        use operandi_layout::Pane;
        let (items, properties) = match self.panel_maximized {
            Some(Pane::Items) if items && properties => (true, false),
            Some(Pane::Properties) if items && properties => (false, true),
            _ => (items, properties),
        };
        self.side_panel_rects.remove(&Pane::Items);
        self.side_panel_rects.remove(&Pane::Properties);
        SidePanel::right("scene")
            .resizable(false)
            .default_width(layout::RIGHT_DEFAULT)
            .width_range(layout::RIGHT_MIN..=max_right)
            .frame(Frame::side_top_panel(&ctx.style()).inner_margin(4.))
            .show(ctx, |ui| {
                // The Command History dock: the entry line, plus its tabs
                // when dragged open (HIS-01).
                let reserved = self.command_history_reserved();
                let total = (ui.available_height() - reserved).max(200.);
                if !(items && properties) {
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), total), Sense::hover());
                    if items {
                        self.side_panel_rects.insert(Pane::Items, rect);
                        self.items_section(ui, rect);
                    } else {
                        self.side_panel_rects.insert(Pane::Properties, rect);
                        self.properties_section(ui, rect);
                    }
                    self.command_history_dock(ui);
                    return;
                }
                let height = (total * self.scene_fraction).clamp(80., total - 80.);
                let (upper, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
                self.side_panel_rects.insert(Pane::Items, upper);
                self.items_section(ui, upper);
                let (divider, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 4.), Sense::hover());
                self.scene_divider_rect = divider;
                self.scene_available_height = total;
                ui.painter().hline(
                    divider.x_range(),
                    divider.center().y,
                    Stroke::new(1.0f32, theme::border()),
                );
                if response.hovered() {
                    ctx.set_cursor_icon(CursorIcon::ResizeVertical);
                }
                let height = (ui.available_height() - reserved).max(40.);
                let (lower, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
                self.side_panel_rects.insert(Pane::Properties, lower);
                self.properties_section(ui, lower);
                self.command_history_dock(ui);
            });
    }
    pub(crate) fn command_history_strip(&mut self, ctx: &Context) {
        TopBottomPanel::bottom("command-entry")
            .frame(Frame::side_top_panel(&ctx.style()).inner_margin(4.))
            .show(ctx, |ui| self.command_history_dock(ui));
    }

    /// True while a group shows the Shader Tree in front (its Properties
    /// then show the selected layer).
    pub(crate) fn shading_tab(&self) -> bool {
        self.front_panel(panel_registry::PanelKind::ShaderTree)
    }
    /// The front Shader Tree supplies Properties, except lights use item rows.
    pub(crate) fn shader_properties_active(&self) -> bool {
        self.shading_tab() && !self.shading_light_selected()
    }
    /// Whether Properties shows the selected Mesh Stack operation (MO-10, MO-19).
    pub(crate) fn mesh_op_tab(&self) -> bool {
        // UIC-101, #1287: both panels can be in front in different groups.
        // The tabs must follow the same Shader Tree context as the rows.
        if self.shader_properties_active() {
            return false;
        }
        // MFP-16: a selected effector shows its own rows, with its step
        // still marked in the stack.
        if self.editor.scene.active().is_some_and(|i| i.is_effector()) {
            return false;
        }
        if self.selected_mesh_op().is_none() {
            // MSS-95: a selection row picked on its own shows its tab.
            return self.picked_row_alone().is_some()
                && self.front_panel(panel_registry::PanelKind::MeshStack);
        }
        self.front_panel(panel_registry::PanelKind::MeshStack)
    }
    /// Is `kind` the front tab of either panel group?
    pub(crate) fn front_panel(&self, kind: panel_registry::PanelKind) -> bool {
        [
            (floating::Panel::Items, &self.upper_frame),
            (floating::Panel::Properties, &self.lower_frame),
        ]
        .into_iter()
        .any(|(panel, group)| {
            group.front() == Some(kind)
                && (!self.layouts.mixed_dock || self.dock_group_visible(panel))
        }) || self.dock_tab_visible(kind)
    }
    pub(crate) fn focus_scene_list(&mut self, ui: &Ui, kind: panel_registry::PanelKind) {
        self.scene_focus_tab = Some(kind);
        ui.memory_mut(|m| m.request_focus(Id::new("scene-list-focus")));
    }
    /// Does scene list `kind` have the keyboard focus (its last click was
    /// in it)?
    pub(crate) fn scene_list_focused(&self, ui: &Ui, kind: panel_registry::PanelKind) -> bool {
        self.scene_focus_tab == Some(kind)
            && ui.memory(|m| m.has_focus(Id::new("scene-list-focus")))
    }
    /// The upper panel group (Items, Shader Tree, Groups by default).
    pub(crate) fn items_section(&mut self, ui: &mut Ui, upper: Rect) {
        self.group_section(ui, upper, upper, false);
    }
    /// The lower panel group (Properties by default).
    pub(crate) fn properties_section(&mut self, ui: &mut Ui, lower: Rect) {
        self.group_section(ui, lower, lower, true);
    }
    pub(crate) fn sidebar_group(&self, panel: floating::Panel) -> &panel_registry::PanelGroup {
        match panel {
            floating::Panel::Items => &self.upper_frame,
            floating::Panel::Properties => &self.lower_frame,
            floating::Panel::Toolbox => unreachable!("Toolbox has no sidebar group"),
        }
    }

    pub(crate) fn sidebar_group_mut(
        &mut self,
        panel: floating::Panel,
    ) -> &mut panel_registry::PanelGroup {
        match panel {
            floating::Panel::Items => &mut self.upper_frame,
            floating::Panel::Properties => &mut self.lower_frame,
            floating::Panel::Toolbox => unreachable!("Toolbox has no sidebar group"),
        }
    }

    /// One panel group: its tabs and "+" (UIC-155/156), its corner dot,
    /// then the front panel, drawn through the registry (UIC-157).
    pub(crate) fn group_section(&mut self, ui: &mut Ui, area: Rect, dock_rect: Rect, lower: bool) {
        use panel_registry::{PanelKind, TabAction};
        let float = if lower {
            floating::Panel::Properties
        } else {
            floating::Panel::Items
        };
        // A child Ui the caller has already made room for: nothing drawn
        // inside can widen the side panel.
        let mut child = ui.new_child(UiBuilder::new().max_rect(area));
        self.panel_dot(ui, crate::panel_dot::Dot::Side(float), dock_rect, None);
        let ui = &mut child;
        {
            ui.set_clip_rect(area.intersect(ui.clip_rect()));
            // The header strip takes the right-click menu; the tabs sit on
            // top of it (registered later) so they still get clicks, and
            // carry the same menu plus Float Tab and Close Tab.
            let header = Rect::from_min_size(area.min, vec2(area.width(), 22.));
            let response = ui.interact(
                header,
                Id::new((float.label(), "group-header")),
                Sense::click(),
            );
            self.panel_header_menu(&response, float, None);
            let other: Vec<PanelKind> = if lower {
                self.upper_frame.tabs.clone()
            } else {
                self.lower_frame.tabs.clone()
            };
            let detached: Vec<_> = self
                .views
                .dock_tabs
                .values()
                .filter_map(|slot| layouts::kind_named(&slot.kind))
                .collect();
            let group = if lower {
                &mut self.lower_frame
            } else {
                &mut self.upper_frame
            };
            let (tabs, mut action) = Operandi::group_tabs(group, ui, &other, &detached);
            self.dock_panel_tab_row(ui, float, header);
            for (kind, tab) in tabs {
                self.track_tab_drag(
                    &tab,
                    crate::panel_dot::TabSource::Panel(float, kind),
                    header,
                    area.size(),
                );
                if let Some(close) = self.panel_header_menu(&tab, float, Some(kind)) {
                    action = TabAction::Close(close);
                }
            }
            match action {
                TabAction::None => {}
                TabAction::Add(kind) => {
                    // A kind lives in one group: adding it here moves it,
                    // unless it is the other group's only tab.
                    let (here, there) = if lower {
                        (&mut self.lower_frame, &mut self.upper_frame)
                    } else {
                        (&mut self.upper_frame, &mut self.lower_frame)
                    };
                    if !there.contains(kind) || there.tabs.len() > 1 {
                        there.remove(kind);
                        here.add(kind);
                    } else {
                        self.status = format!(
                            "{} is the other group's only tab",
                            panel_registry::panel_type(kind).name
                        );
                    }
                }
                TabAction::Close(kind) => {
                    let group = if lower {
                        &mut self.lower_frame
                    } else {
                        &mut self.upper_frame
                    };
                    if group.tabs.len() > 1 {
                        group.remove(kind);
                    }
                }
            }
            let front = if lower {
                self.lower_frame.front()
            } else {
                self.upper_frame.front()
            };
            let body = Rect::from_min_max(pos2(area.left(), ui.cursor().top()), area.max);
            if !lower || self.upper_frame.tabs.is_empty() {
                self.scene_rect = area;
            }
            if let Some(kind) = front {
                let name = self.sidebar_group(float).name(kind);
                self.registry_panel_body(ui, area, body, kind, &name);
            }
        }
    }

    pub(crate) fn registry_panel_body(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        body: Rect,
        kind: panel_registry::PanelKind,
        name: &str,
    ) {
        use panel_registry::PanelKind;
        self.help_region(area, crate::help_mode::panel_help_id(kind));
        // UIC-20 / D-12: only a drawn list may take scene-list focus.
        if kind != PanelKind::Properties && !matches!(kind, PanelKind::Missing(_)) {
            let first_list = self.visible_scene_lists.is_empty();
            self.visible_scene_lists.insert(kind, area);
            if first_list {
                ui.interact(
                    area,
                    Id::new("scene-list-focus"),
                    Sense::focusable_noninteractive(),
                );
            }
        }
        if matches!(kind, PanelKind::Missing(_)) {
            ui.painter().text(
                body.center(),
                Align2::CENTER_CENTER,
                format!("{name}\n(not in this version)"),
                crate::typography::standard_font(),
                theme::disabled_text(),
            );
        } else if kind == PanelKind::Properties
            || !self.docked_while_popped(ui, body, crate::panel_popover::PopPanel::Kind(kind))
        {
            let mut inner = ui.new_child(UiBuilder::new().max_rect(body));
            (panel_registry::panel_type(kind).draw)(self, &mut inner, body);
        }
    }

    /// Selected-item Properties: category tabs down the right edge, one per
    /// kind of property the selection has, and the rows beside them.
    /// `tabs_id` keeps two copies (the panel and Mini Properties) apart.
    pub(crate) fn properties_body(&mut self, ui: &mut Ui, body: Rect, tabs_id: &str) {
        // A selected op adds one tab per falloff, named after it (MSF-04).
        let owned: Vec<String> = if self.mesh_op_tab() {
            self.mesh_op_tabs()
        } else {
            self.property_tabs()
                .into_iter()
                .map(str::to_owned)
                .collect()
        };
        let tabs: Vec<&str> = owned.iter().map(String::as_str).collect();
        // #140: a texture layer's Layer / Texture Locator choice is the
        // Shader Tree's (its locator row opens the Texture Locator tab), so
        // the strip shows and sets that.
        // Tabs after those two (User Channels, Tags; RS-T10) are ordinary.
        let locator_tabs = self.shader_properties_active()
            && tabs.get(1) == Some(&crate::shading_panel::LOCATOR_TAB);
        let later = tabs
            .iter()
            .skip(2)
            .position(|t| *t == self.properties_tab)
            .map(|k| k + 2);
        let active = if locator_tabs {
            later.unwrap_or(usize::from(
                self.shading.layer_tab == crate::shading_panel::LayerTab::TextureLocator,
            ))
        } else {
            tabs.iter()
                .position(|t| *t == self.properties_tab)
                .unwrap_or(0)
        };
        let tab = tabs.get(active).copied().unwrap_or("");
        let content = if tabs.is_empty() {
            self.properties_tab_rects.clear();
            body
        } else {
            let strip = Rect::from_min_max(
                pos2(body.right() - crate::side_tabs::WIDTH, body.top()),
                body.max,
            );
            if let Some(index) = crate::side_tabs::show(
                ui,
                tabs_id,
                strip,
                &tabs,
                active,
                &mut self.properties_tab_rects,
            ) {
                self.properties_tab = tabs[index].to_owned();
                if locator_tabs {
                    self.shading.layer_tab = if index == 1 {
                        crate::shading_panel::LayerTab::TextureLocator
                    } else {
                        crate::shading_panel::LayerTab::Layer
                    };
                }
            }
            Rect::from_min_max(body.min, pos2(strip.left() - 2., body.bottom()))
        };
        // Presets ⏷ / One Tab ⏷ / All Tabs ⏷ (panel_presets.rs) over the
        // rows; what their menus asked for runs here, with the panel's rows.
        let content = if tabs.is_empty() || self.panel_preset_kind().is_none() {
            content
        } else {
            let header = Rect::from_min_size(
                content.min,
                vec2(content.width(), crate::panel_presets::HEADER),
            );
            // Its right edge lines up with the rows', which stop short of
            // the scroll bar.
            let room = crate::form::layout::scroll_bar_room(ui);
            let menus =
                Rect::from_min_max(header.min, pos2(header.right() - room, header.bottom()));
            ui.scope_builder(UiBuilder::new().max_rect(menus), |ui| {
                self.panel_preset_header(ui, tab, &owned);
            });
            self.run_panel_preset(ui, &owned);
            Rect::from_min_max(pos2(content.left(), header.bottom()), content.max)
        };
        ui.scope_builder(UiBuilder::new().max_rect(content), |ui| {
            ScrollArea::vertical()
                .id_salt("item-properties")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // Rows stop short of the scroll bar (it floats over
                    // the content otherwise).
                    let room = crate::form::layout::scroll_bar_room(ui);
                    ui.set_max_width((ui.available_width() - room).max(0.));
                    // One tab's rows share one label edge (UIC-111).
                    crate::form::rows::scope(ui, &format!("properties/{tab}"), |ui| {
                        self.properties_tab_rows(ui, tab);
                    });
                });
        });
    }
    /// One Properties tab's rows.
    pub(crate) fn properties_tab_rows(&mut self, ui: &mut Ui, tab: &str) {
        if self.shader_properties_active() {
            self.shading_properties(ui);
        } else if self.mesh_op_tab() {
            self.mesh_op_properties_panel(ui, tab);
        } else {
            self.item_properties(ui, tab);
        }
    }
    /// The Properties panel's categories for what is selected now.
    pub(crate) fn property_tabs(&self) -> Vec<&'static str> {
        use operandi_core::shader_tree::NodeKind;
        if self.mesh_op_tab() {
            return vec![crate::mesh_stack_ui::MESH_OP_TAB];
        }
        // #279: a light picked in the Shader Tree shows its own tabs.
        if self.shader_properties_active() {
            use crate::environment_ui::{
                ENVIRONMENT_MATERIAL_TAB, ENVIRONMENT_TAB, EnvironmentRow,
            };
            match self.shading.environment {
                // RS-T10: it ends with User Channels and Tags like every
                // item (the generic item tabs: it is a scene item).
                Some(EnvironmentRow::Item(_)) => {
                    use crate::item_extras_ui::{CHANNELS_TAB, TAGS_TAB};
                    return vec![ENVIRONMENT_TAB, CHANNELS_TAB, TAGS_TAB];
                }
                Some(EnvironmentRow::Material(_)) => return vec![ENVIRONMENT_MATERIAL_TAB],
                Some(EnvironmentRow::Layer(item, layer)) => {
                    // #140: a texture layer adds its Texture Locator tab.
                    let texture = self
                        .environment_layer(item, layer)
                        .is_some_and(|n| matches!(n.kind, NodeKind::Texture(_)));
                    return if texture {
                        vec![
                            crate::environment_ui::ENVIRONMENT_LAYER_TAB,
                            crate::shading_panel::LOCATOR_TAB,
                        ]
                    } else {
                        vec![crate::environment_ui::ENVIRONMENT_LAYER_TAB]
                    };
                }
                None => {}
            }
            if self.render_item_selected() {
                return crate::render_item_ui::TABS.to_vec();
            }
            let tree = &self.editor.scene.shader_tree;
            let Some(node) = self.shading.selected.last().and_then(|&id| tree.get(id)) else {
                return Vec::new();
            };
            // Material editing item 4: a Material's rows sit in tabs.
            if matches!(node.kind, NodeKind::Material(_)) {
                return crate::material_layout::TABS.to_vec();
            }
            // Every layer ends with User Channels and Tags (RS-T10; a
            // Material lists them in TABS).
            use crate::material_layout::{TAGS_TAB, USER_CHANNELS_TAB};
            // #140: a texture layer's Texture Locator is its second tab.
            if matches!(node.kind, NodeKind::Texture(_)) {
                return vec![
                    "Texture",
                    crate::shading_panel::LOCATOR_TAB,
                    USER_CHANNELS_TAB,
                    TAGS_TAB,
                ];
            }
            let own = match node.kind {
                NodeKind::RenderOutput(_) => "Render Output",
                NodeKind::Material(_) => crate::material_layout::MATERIAL_REF_TAB,
                NodeKind::Shader(_) => "Shader",
                NodeKind::Group(_) => "Group",
                NodeKind::Folder => "Folder",
                NodeKind::Texture(_) => "Texture",
                NodeKind::NodeMaterial(_) => "Node Material",
            };
            return vec![own, USER_CHANNELS_TAB, TAGS_TAB];
        }
        // Display and Assembly come with every item kind (shared tabs,
        // item_common_ui.rs); a light's own tab is named after its kind
        // (LP-01).
        use crate::item_common_ui::{ASSEMBLY_TAB, DISPLAY_TAB};
        use crate::item_extras_ui::{CHANNELS_TAB, TAGS_TAB};
        let shared = [DISPLAY_TAB, ASSEMBLY_TAB, CHANNELS_TAB, TAGS_TAB];
        let mut tabs = match self.editor.scene.active() {
            None => return Vec::new(),
            Some(i) if i.backdrop.is_some() => vec!["Backdrop"],
            // CP-01: Camera View and Camera Effects; Camera Overlay while
            // Display > Show Camera Overlay is on (CP-D12).
            Some(i) if i.camera.is_some() => {
                use crate::camera_props_ui::{EFFECTS_TAB, OVERLAY_TAB, VIEW_TAB};
                let mut tabs = vec![VIEW_TAB, EFFECTS_TAB];
                if i.camera.as_ref().is_some_and(|c| c.overlay.is_some()) {
                    tabs.push(OVERLAY_TAB);
                }
                tabs
            }
            Some(i) if i.texture_locator().is_some() => vec!["Texture Locator"],
            Some(i) if i.texture.is_some() => vec!["Group"],
            // GL-13: its own tab first, then the shared ones.
            Some(i) if i.is_group_locator() => vec![GROUP_LOCATOR_TAB],
            Some(i) if i.is_plain_locator() => vec![crate::render::locator_shape_ui::LOCATOR_TAB],
            Some(i) if i.is_dynamics_solver() => vec![crate::physics_ui::SOLVER_TAB],
            Some(i) if i.is_physics_constraint() => {
                vec![crate::physics_constraint_ui::CONSTRAINT_TAB]
            }
            Some(i) if i.is_physics_force() => vec![crate::physics_force_ui::FORCE_TAB],
            Some(i) if i.is_particle_emitter() => vec![crate::physics_particle_ui::EMITTER_TAB],
            Some(i) if i.is_particles() => vec![crate::physics_particle_ui::PARTICLES_TAB],
            Some(i) if i.replicator.is_some() => vec![crate::replicator_ui::REPLICATOR_TAB],
            Some(i) if i.generator.is_some() => i.generator.iter().map(|g| g.kind.name()).collect(),
            Some(i) if i.push_apart.is_some() => vec![crate::items::push_apart_ui::PUSH_APART_TAB],
            Some(i) if i.volume.is_some() => vec![crate::volume_ui::VOLUME_TAB],
            Some(i) if i.splats.is_some() => vec![crate::splat_ui::SPLATS_TAB],
            Some(i) if i.kit.is_some() => vec![crate::items::kit_item_ui::KIT_ITEM_TAB],
            Some(i) if i.is_falloff() => vec![crate::mesh_stack_falloff_ui::FALLOFF_TAB],
            // ENVIRONMENT-PLACEMENT §2: its own tab (Intensity, the
            // Visible to … switches and the LPE label); no Transform, no
            // Display or Assembly. RS-T10: User Channels and Tags last.
            Some(i) if i.environment.is_some() => {
                use crate::item_extras_ui::{CHANNELS_TAB, TAGS_TAB};
                return vec![
                    crate::environment_ui::ENVIRONMENT_TAB,
                    CHANNELS_TAB,
                    TAGS_TAB,
                ];
            }
            Some(i) => match &i.light {
                Some(l) => vec![l.kind.tab_name()],
                None => vec!["Mesh", "Surface"],
            },
        };
        // Physics: a body's own tab, after the kind's (physics_ui.rs). Only
        // on bodies: Animate > Dynamics makes an item one (Leo, 2026-12-06).
        if let Some(i) = self.editor.scene.active()
            && i.physics_body().is_some()
        {
            tabs.push(crate::physics_ui::PHYSICS_TAB);
        }
        if self.editor.scene.active().is_some_and(|i| i.is_cloth()) {
            tabs.push(crate::physics_cloth_ui::CLOTH_TAB);
        }
        if self.editor.scene.active().is_some_and(|i| i.is_continuum()) {
            tabs.push(crate::physics_continua_ui::MATERIAL_TAB);
        }
        if self
            .editor
            .scene
            .active()
            .is_some_and(|i| i.is_particle_surface())
        {
            tabs.push(crate::items::physics_surface_ui::SURFACE_TAB);
        }
        if let Some(i) = self.editor.scene.active() {
            if i.smoke_domain().is_some() {
                tabs.push(crate::physics_smoke_ui::DOMAIN_TAB);
            }
            if i.smoke_source().is_some() {
                tabs.push(crate::physics_smoke_ui::SOURCE_TAB);
            }
        }
        tabs.extend(shared);
        tabs
    }
    /// The active item's properties for one category tab: a mesh's Surface
    /// tab holds smoothing, its Mesh tab everything else.
    /// UIC-104: item properties start with a Name row, the same on every
    /// tab. Enter renames (one undo step); Escape puts the name back.
    fn item_name_row(&mut self, ui: &mut Ui) {
        let Some(name) = self.editor.scene.active().map(|i| i.name.clone()) else {
            return;
        };
        let edit = crate::form::rows::row(ui, "Name", |ui| {
            ui.add_sized(
                [ui.available_width(), crate::option_row::ROW_HEIGHT],
                crate::controls::field_edit::singleline(&mut self.name)
                    .horizontal_align(Align::LEFT)
                    .background_color(palette::list())
                    .text_color(palette::field_text()),
            )
        })
        .inner
        .on_hover_text("The item's name; Enter renames it");
        self.text_editors.insert(edit.id);
        crate::numeric_tab::register(ui, &edit, Some(&self.name));
        if self.editor_input_allowed(ui.ctx())
            && (edit.has_focus() || edit.lost_focus())
            && ui.input(|i| i.key_pressed(Key::Enter))
        {
            let name = self.name.clone();
            self.rename_active(name);
            edit.surrender_focus();
        }
        if edit.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.name = name;
            edit.surrender_focus();
        }
    }
    /// The selected items Item Transform edits: the primary first, then the
    /// others (UIC-56/57).
    pub(crate) fn transform_targets(&self) -> Vec<operandi_core::Item> {
        self.common_targets()
            .iter()
            .filter_map(|id| self.editor.scene.item(*id))
            .cloned()
            .collect()
    }

    /// Writes `value` (shown units) to one transform channel of every
    /// selected, unlocked item as one undo step under `gesture`. `starts`
    /// adds it to each item's own start values instead (an arrow drag).
    /// `mode` spreads the edit over the group's other axes (UIC-56/57).
    pub(crate) fn set_transform_channel(
        &mut self,
        prefix: &str,
        axis: usize,
        value: f64,
        starts: Option<&[(u64, [f64; 3])]>,
        mode: crate::link_mode::LinkMode,
        gesture: u64,
    ) -> std::result::Result<(), String> {
        let targets: Vec<operandi_core::Item> = self
            .transform_targets()
            .into_iter()
            .filter(|i| !i.is_locked())
            .collect();
        let previous = self.editor.history.undo_fold.replace(gesture);
        let mut result = Ok(());
        for target in targets {
            let now = [0, 1, 2].map(|a| channel(&target.transform, prefix, a));
            let (old, shown) = match starts {
                Some(starts) => match starts.iter().find(|(id, _)| *id == target.id) {
                    Some((_, start)) => (*start, start[axis] + value),
                    None => continue,
                },
                None => (now, value),
            };
            let new = mode.apply(old, axis, shown);
            if (0..3).all(|a| (now[a] - new[a]).abs() <= 1e-12) {
                continue;
            }
            let mut transform = target.transform.clone();
            for (a, v) in new.into_iter().enumerate() {
                match prefix {
                    "translation" => transform.translation[a] = v,
                    "rotation" => transform.rotation[a] = v.to_radians(),
                    "shear" => transform.shear[a] = v,
                    _ => transform.scale[a] = v,
                }
            }
            if let Err(error) = self.editor.dispatch(Command::ItemTransform {
                item: target.id,
                transform,
            }) {
                result = Err(error);
                break;
            }
        }
        self.editor.history.undo_fold = previous;
        self.item_field_owner = None;
        result
    }

    /// Position, Rotation, Scale Factor and Shear rows over every selected
    /// item (the `groups` asked for). The Shear rows (item_shear.rs) are
    /// vector rows like the rest (UIC-114), always shown (UIC-117), a plain
    /// number: how far one axis leans toward another per unit (provisional,
    /// SHEAR-Q02). Mini Properties keeps to Position, Rotation and Scale
    /// (MP-03).
    fn item_transform_rows(
        &mut self,
        ui: &mut Ui,
        item: &operandi_core::Item,
        driven_rotation: bool,
        groups: &[&str],
    ) {
        let selected = self.transform_targets();
        for (prefix, label, quantity) in [
            ("translation", "Position", numeric::Quantity::Distance),
            ("rotation", "Rotation", numeric::Quantity::Angle),
            ("scale", "Scale Factor", numeric::Quantity::Scalar),
            ("shear", "Shear", numeric::Quantity::Scalar),
        ] {
            if !groups.contains(&prefix) {
                continue;
            }
            // A target or Physical Sun drives the rotation (LP-04, LP-SUN):
            // its fields grey.
            let driven = prefix == "rotation" && driven_rotation;
            for axis in 0..3 {
                let row = TransformRow {
                    prefix,
                    label,
                    quantity,
                    axis,
                };
                self.item_transform_row(ui, item, &selected, row, driven);
            }
        }
    }

    /// One Item Transform row: one channel of one group, its label, the
    /// group's link button on the first row, the mini-slider arrows and
    /// the typed field.
    fn item_transform_row(
        &mut self,
        ui: &mut Ui,
        item: &operandi_core::Item,
        selected: &[operandi_core::Item],
        row: TransformRow,
        driven: bool,
    ) {
        let TransformRow { prefix, axis, .. } = row;
        let key = row.key();
        // RG-04: a channel a rig piece drives greys, naming the piece.
        let rig_driver =
            operandi_core::rig::driven_by(&self.editor.scene, item.id, &channel_name(prefix, axis))
                .map(|p| format!("Driven by {}", operandi_core::rig::label(&p.kind)));
        let current = channel(&item.transform, prefix, axis);
        ui.gated_ui(
            crate::unavailable::unless(
                !driven,
                "Rotation follows the target or Physical Sun; turn that off to type it",
            )
            .or(rig_driver.as_deref()),
            |ui| {
                // #119: rows 1 and 2 are labelled just "Y" and "Z" in
                // all three groups, so each row gets its own ID scope
                // from its channel key; otherwise the labels' IDs clash.
                ui.push_id(&key, |ui| {
                    // UIC-112: keys show red, and the light keys
                    // (TK-20). Jason 2026-11-23: no
                    // changed-from-default fill on transform rows;
                    // animation lights cover it.
                    self.anim_row(&channel_name(prefix, axis), false);
                    // #445, UIC-319: the shared row layout, so in a narrow
                    // panel a label the column would cut off ("Scale
                    // Factor X") goes on its own line above its field,
                    // which then spans the row; short labels ("Y") keep
                    // the three columns (UIC-110/111). The field always
                    // fits the panel instead of running past its edge.
                    let (rects, _) = crate::form::rows::frame(ui, Some(&row.shown_label()), "");
                    self.item_transform_cells(ui, item, selected, row, rects.field, current);
                })
            },
        );
    }

    /// The field part of an Item Transform row, inside `cell`: the link
    /// button (first row), the mini-slider arrows and the typed field.
    fn item_transform_cells(
        &mut self,
        ui: &mut Ui,
        item: &operandi_core::Item,
        selected: &[operandi_core::Item],
        row: TransformRow,
        cell: Rect,
        current: f64,
    ) {
        let TransformRow { prefix, axis, .. } = row;
        let key = row.key();
        let (arrows, text_rect) = crate::scrub::split(cell);
        // UIC-56/114: the group's link button sits before
        // the first row's mini-slider; the other rows keep
        // the same field width.
        let (link_rect, text_rect) = crate::link_mode::LinkMode::split(text_rect);
        let mode = self.link_modes.get(prefix).copied().unwrap_or_default();
        if axis == 0 {
            let link = crate::link_mode::button(ui, link_rect, mode);
            self.field_rects
                .insert(format!("item-{prefix}-link"), link.rect);
            if link.clicked() {
                self.link_modes.insert(prefix.into(), mode.next());
            }
        }
        let response = ui.put(
            text_rect,
            crate::controls::field_edit::singleline(
                self.item_fields.entry(key.clone()).or_default(),
            )
            .id_salt(("item", &key))
            .horizontal_align(Align::LEFT)
            .background_color(palette::list())
            .text_color(palette::field_text()),
        );
        self.note_item_field(&key, &response);
        // Dragging the value itself scrubs too; a still click types.
        let shown = self.item_fields.get(&key).cloned().unwrap_or_default();
        let body = crate::scrub::body(ui, &response, &shown);
        self.item_transform_scrub(ui, selected, row, (arrows, body.as_ref()), mode, current);
        crate::numeric_tab::register(
            ui,
            &response,
            self.item_fields.get(&key).map(String::as_str),
        );
        // Typing into "(mixed)" starts from empty.
        if response.gained_focus()
            && self.item_fields.get(&key).map(String::as_str) == Some(crate::form::rows::MIXED)
        {
            self.item_fields.insert(key.clone(), String::new());
        }
        if self.field_errors.contains_key(&format!("item-{key}")) {
            ui.painter().rect_stroke(
                response.rect,
                1.,
                Stroke::new(1.0f32, theme::error()),
                StrokeKind::Inside,
            );
        }
        if !self.editor_input_allowed(ui.ctx()) {
            return;
        }
        self.item_transform_typed(ui, &response, item, selected, row, mode);
    }

    /// UIC-53: an Item Transform row's mini-slider arrows. Each selected
    /// item moves from its own value; one drag is one undo step.
    fn item_transform_scrub(
        &mut self,
        ui: &mut Ui,
        selected: &[operandi_core::Item],
        row: TransformRow,
        (arrows, body): (Rect, Option<&Response>),
        mode: crate::link_mode::LinkMode,
        current: f64,
    ) {
        let TransformRow { prefix, axis, .. } = row;
        let key = row.key();
        let drag = crate::scrub::handle(ui, arrows, &format!("item-{key}"), false);
        let drag = crate::scrub::driver(drag, body);
        self.field_rects
            .insert(format!("item-{key}-arrows"), arrows);
        let start_id = Id::new(("item-scrub-start", &key));
        type Starts = (Vec<(u64, [f64; 3])>, crate::scrub::Scrub, u64);
        let kind = match prefix {
            "translation" => crate::scrub::Kind::Distance,
            "rotation" => crate::scrub::Kind::Angle,
            _ => crate::scrub::Kind::Scalar,
        };
        let starts = || -> Vec<(u64, [f64; 3])> {
            selected
                .iter()
                .map(|i| (i.id, [0, 1, 2].map(|a| channel(&i.transform, prefix, a))))
                .collect()
        };
        // UIC-53: a click on the right arrow steps the value up, on the
        // left arrow down (10 cm, 5°, 0.1; ten times that with Shift), as
        // one undo step. Each selected item steps from its own value, as
        // a drag moves them.
        if let Some(step) = crate::scrub::click_step(&drag, kind, ui.input(|i| i.modifiers)) {
            self.fold_serial = self.fold_serial.wrapping_add(1);
            let gesture = 0x17E6_0000_0000_0000 ^ self.fold_serial;
            if let Err(error) =
                self.set_transform_channel(prefix, axis, step, Some(&starts()), mode, gesture)
            {
                self.status = error;
            }
            return;
        }
        if drag.drag_started() {
            self.fold_serial = self.fold_serial.wrapping_add(1);
            let gesture = 0x17E4_0000_0000_0000 ^ self.fold_serial;
            let starts = starts();
            // UIC-54: detents follow the primary item's value.
            let scrub = crate::scrub::Scrub::new(&key, kind, current, String::new());
            ui.data_mut(|d| d.insert_temp::<Starts>(start_id, (starts, scrub, gesture)));
        }
        if drag.dragged()
            && let Some((starts, mut scrub, gesture)) = ui.data(|d| d.get_temp::<Starts>(start_id))
        {
            // Shift is coarser; Option or Ctrl finer, as before.
            let mut m = ui.input(|i| i.modifiers);
            m.alt |= m.ctrl;
            let delta = scrub.advance(drag.drag_delta().x, m);
            ui.data_mut(|d| d.insert_temp::<Starts>(start_id, (starts.clone(), scrub, gesture)));
            if let Err(error) =
                self.set_transform_channel(prefix, axis, delta, Some(&starts), mode, gesture)
            {
                self.status = error;
            }
        }
        if drag.drag_stopped() {
            ui.data_mut(|d| d.remove::<Starts>(start_id));
        }
    }

    /// Writes what was typed into an Item Transform field, if anything
    /// this frame (UIC-51), and shows a value that doesn't parse as an
    /// error that keeps the field.
    fn item_transform_typed(
        &mut self,
        ui: &Ui,
        response: &egui::Response,
        item: &operandi_core::Item,
        selected: &[operandi_core::Item],
        row: TransformRow,
        mode: crate::link_mode::LinkMode,
    ) {
        let TransformRow {
            prefix,
            axis,
            quantity,
            ..
        } = row;
        let key = row.key();
        let shown = item_field_text(selected, item, prefix, axis);
        let Some(text) = self.item_field_entry(ui, response, &key, &shown) else {
            return;
        };
        self.fold_serial = self.fold_serial.wrapping_add(1);
        let gesture = 0x17E5_0000_0000_0000 ^ self.fold_serial;
        // UIC-57: how Enter is pressed picks the link
        // mode for this one entry.
        let entry_mode = crate::link_mode::LinkMode::for_enter(ui.input(|i| i.modifiers), mode);
        let result = numeric::parse_quantity(&text, quantity).and_then(|value| {
            self.set_transform_channel(prefix, axis, value, None, entry_mode, gesture)
        });
        match result {
            Ok(()) => {
                self.field_errors.remove(&format!("item-{key}"));
                self.status = "Item transform updated".into();
                response.surrender_focus();
            }
            Err(error) => {
                self.field_errors
                    .insert(format!("item-{key}"), error.clone());
                self.status = error;
                // A typed value that doesn't parse
                // keeps the field, even after Tab.
                response.request_focus();
            }
        }
    }

    /// What a focused Item Transform field writes this frame, if anything
    /// (UIC-51). Esc puts the old value back. Enter writes; so do Tab (it
    /// moves focus to the next field) and a click elsewhere (#159), but
    /// only when the text was changed from `shown`, so tabbing through
    /// doesn't round the values. An untouched "(mixed)" or an emptied
    /// field writes nothing.
    fn item_field_entry(
        &mut self,
        ui: &Ui,
        response: &egui::Response,
        key: &str,
        shown: &str,
    ) -> Option<String> {
        let active = response.has_focus() || response.lost_focus();
        if active && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.item_field_owner = None;
            self.field_errors.remove(&format!("item-{key}"));
            response.surrender_focus();
            return None;
        }
        let enter = active && ui.input(|i| i.key_pressed(Key::Enter));
        let left_edited = crate::numeric_tab::accepted(response)
            && self.item_fields.get(key).map(String::as_str) != Some(shown);
        if !enter && !left_edited {
            return None;
        }
        let text = self.item_fields[key].clone();
        if text == crate::form::rows::MIXED || text.trim().is_empty() {
            self.item_field_owner = None;
            response.surrender_focus();
            return None;
        }
        Some(text)
    }

    /// #159, UIC-51: a press anywhere outside the focused Item Transform
    /// field accepts its typed value before the press acts. A press that
    /// changes the selection (on empty space in a 3D view, on a row of the
    /// Items list) would otherwise hide the field before it sees its focus
    /// go, and the typing would be lost. Start of a frame, before anything
    /// draws; a value that doesn't parse is left to the field, which keeps
    /// it and shows the error if it is still drawn.
    pub(crate) fn accept_item_field_on_press(&mut self, ctx: &Context) {
        let Some(key) = ctx
            .memory(|m| m.focused())
            .and_then(|id| ctx.data(|d| d.get_temp::<String>(item_field_key_id(id))))
        else {
            return;
        };
        let Some(&rect) = self.field_rects.get(&format!("item-{key}")) else {
            return;
        };
        let pressed_away = ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(e, Event::PointerButton { pos, pressed: true, .. } if !rect.contains(*pos))
            })
        });
        let Some((prefix, axis)) = item_field_channel(&key).filter(|_| pressed_away) else {
            return;
        };
        let Some(item) = self.editor.scene.active().cloned() else {
            return;
        };
        let shown = item_field_text(&self.transform_targets(), &item, prefix, axis);
        let Some(text) = self
            .item_fields
            .get(&key)
            .cloned()
            .filter(|t| *t != shown && t != crate::form::rows::MIXED && !t.trim().is_empty())
        else {
            return;
        };
        let Ok(value) = numeric::parse_quantity(&text, item_field_quantity(prefix)) else {
            return;
        };
        self.fold_serial = self.fold_serial.wrapping_add(1);
        let gesture = 0x17E5_0000_0000_0000 ^ self.fold_serial;
        let mode = self.link_modes.get(prefix).copied().unwrap_or_default();
        match self.set_transform_channel(prefix, axis, value, None, mode, gesture) {
            Ok(()) => {
                self.field_errors.remove(&format!("item-{key}"));
                self.status = "Item transform updated".into();
            }
            Err(error) => self.status = error,
        }
    }

    /// Records a drawn Item Transform field: its place (presses, tests),
    /// that it takes typing, and which field its widget is (#159).
    fn note_item_field(&mut self, key: &str, response: &egui::Response) {
        self.field_rects
            .insert(format!("item-{key}"), response.rect);
        self.text_editors.insert(response.id);
        let id = item_field_key_id(response.id);
        response.ctx.data_mut(|d| d.insert_temp(id, key.to_owned()));
    }

    fn item_properties(&mut self, ui: &mut Ui, tab: &str) {
        self.item_properties_view(ui, tab, false);
    }

    /// MP-03: the selected item's short view for Mini Properties: Name and
    /// the Item Transform (Position, Rotation, Scale).
    pub(crate) fn item_mini_properties(&mut self, ui: &mut Ui) {
        self.item_properties_view(ui, "", true);
    }

    fn item_properties_view(&mut self, ui: &mut Ui, tab: &str, short: bool) {
        self.item_name_row(ui);
        if tab == "Surface" {
            self.smoothing_properties(ui);
            return;
        }
        if tab == crate::item_common_ui::DISPLAY_TAB {
            self.display_properties(ui);
            self.display_extra_rows(ui);
            self.camera_display_rows(ui);
            return;
        }
        if tab == crate::camera_props_ui::EFFECTS_TAB {
            self.camera_effects_tab(ui);
            return;
        }
        if tab == crate::camera_props_ui::OVERLAY_TAB {
            self.camera_overlay_tab(ui);
            return;
        }
        if tab == crate::item_common_ui::ASSEMBLY_TAB {
            self.assembly_properties(ui);
            self.assembly_extra_rows(ui);
            return;
        }
        if tab == crate::item_extras_ui::CHANNELS_TAB {
            self.user_channels_tab(ui);
            return;
        }
        if tab == crate::item_extras_ui::TAGS_TAB {
            self.tags_tab(ui);
            return;
        }
        if tab == crate::physics_ui::PHYSICS_TAB {
            self.physics_body_tab(ui);
            return;
        }
        if tab == crate::physics_cloth_ui::CLOTH_TAB {
            self.physics_cloth_tab(ui);
            return;
        }
        if tab == crate::physics_continua_ui::MATERIAL_TAB {
            self.physics_continuum_tab(ui);
            return;
        }
        if tab == crate::items::physics_surface_ui::SURFACE_TAB {
            self.particle_surface_tab(ui);
            return;
        }
        if tab == crate::physics_smoke_ui::DOMAIN_TAB {
            self.smoke_domain_tab(ui);
            return;
        }
        if tab == crate::physics_smoke_ui::SOURCE_TAB {
            self.smoke_source_tab(ui);
            return;
        }
        if tab == crate::physics_ui::SOLVER_TAB {
            self.dynamics_solver_tab(ui);
            return;
        }
        if tab == crate::physics_constraint_ui::CONSTRAINT_TAB {
            self.physics_constraint_tab(ui);
            return;
        }
        if tab == crate::physics_force_ui::FORCE_TAB {
            self.physics_force_tab(ui);
            return;
        }
        if tab == crate::physics_particle_ui::PARTICLES_TAB {
            self.physics_particles_tab(ui);
            return;
        }
        if tab == crate::physics_particle_ui::EMITTER_TAB {
            self.physics_emitter_tab(ui);
            return;
        }
        let Some(item) = self.editor.scene.active().cloned() else {
            ui.weak("Select a mesh");
            self.item_field_owner = None;
            return;
        };
        // USD_DIRECTION.md step 3: where an imported item came from, as a
        // read-only line (like a shader instance's "Instance of", UIC-117).
        if let Some(origin) = item.usd_origin.as_deref().filter(|_| !short) {
            ui.weak(origin.describe()).on_hover_text(&origin.file);
        }
        // USD roadmap step 6: its prim's variant sets, as pickers.
        if item.usd_origin.is_some() && !short {
            self.usd_origin_rows(ui, item.id);
        }
        // USD roadmap step 4: a Reference item's file, state and buttons.
        if item.reference.is_some() && !short {
            self.reference_rows(ui, item.id);
        }
        // ENVIRONMENT-PLACEMENT §2: an environment has no Item Transform.
        if item.environment.is_some() {
            self.item_field_owner = None;
            self.environment_item_rows(ui, item.id);
            return;
        }
        self.refresh_item_fields(ui, &item);
        crate::form::rows::section(ui, "Item Transform", false, |ui| {
            // IT-PHY-01: changing the order keeps the angles as typed.
            let mut order = item.transform.rotation_order();
            // CP-A02: a locked item's transform fields are greyed.
            let not_editable =
                crate::unavailable::unless(!item.is_locked(), crate::unavailable::LOCKED);
            let driven_rotation = self.editor.scene.rotation_driven(item.id);
            // #132: Rotation Order sits with the rotation angles, between
            // the Rotation and Scale Factor rows.
            ui.gated_ui(not_editable, |ui| {
                ui.spacing_mut().item_spacing.y = crate::form::layout::panel::ROW_GAP;
                self.item_transform_rows(ui, &item, driven_rotation, &["translation", "rotation"]);
                crate::option_row::choice(
                    ui,
                    "item-rotation-order",
                    "Rotation Order",
                    &mut order,
                    &operandi_core::scene::RotationOrder::ALL.map(|o| (o, o.label())),
                );
                // Mini Properties (MP-03) leaves the Shear rows out.
                let rest: &[&str] = if short {
                    &["scale"]
                } else {
                    &["scale", "shear"]
                };
                self.item_transform_rows(ui, &item, driven_rotation, rest);
            });
            // The row runs item.channel rotOrder (UIC-164/165).
            if order != item.transform.rotation_order() {
                self.run_command_line(&format!(
                    "item.channel rotOrder {} item:{}",
                    order.label(),
                    item.id
                ));
            }
            // Spec freeze-transforms section 1: Reset and Freeze directly
            // under the transform rows (gated on their own).
            self.transform_action_rows(ui, &item);
        });
        if short {
            return;
        }
        self.item_kind_rows(ui, &item);
    }

    /// The rows of the active item's own kind under its Item Transform
    /// (backdrop, camera, light, volume ...; a mesh's subdivision).
    fn item_kind_rows(&mut self, ui: &mut Ui, item: &operandi_core::Item) {
        if item.backdrop.is_some() {
            self.backdrop_properties(ui, item);
        } else if item.camera.is_some() {
            self.camera_view_tab(ui, item);
        } else if item.light.is_some() {
            self.light_properties(ui, item);
        } else if item.texture_locator().is_some() {
            // Its projection settings sit with the layers that use it.
            ui.weak(
                "Texture Locator: its projection settings are on the Texture Locator \
                 tab of a texture layer that uses it (Shading).",
            );
        } else if item.texture.is_some() {
            ui.weak("Holds the scene's Texture Locators.");
        } else if item.is_group_locator() {
            if let Some(rep) = self.group_replicator(item.id) {
                // An Instancer's group shows its settings.
                self.replicator_properties(ui, &rep);
            } else {
                ui.weak("Moves, rotates and scales the items parented under it.");
                // LS-02: Group Locators share the Locator's shape rows.
                self.locator_shape_properties(ui, item);
            }
        } else if item.is_plain_locator() {
            // MFP-05: an effector is a Locator with its own rows first.
            self.effector_properties(ui, item);
            self.locator_shape_properties(ui, item);
        } else if item.replicator.is_some() {
            self.replicator_properties(ui, item);
        } else if item.generator.is_some() {
            self.generator_properties(ui, item);
        } else if item.push_apart.is_some() {
            self.push_apart_properties(ui, item);
        } else if item.volume.is_some() {
            self.volume_properties(ui, item);
        } else if item.splats.is_some() {
            self.splat_properties(ui, item);
        } else if item.kit.is_some() {
            self.kit_item_properties(ui, item);
        } else if item.is_falloff() {
            self.falloff_item_rows(ui, item.id, None);
        } else if operandi_core::muscle::is_muscle(item) {
            // A muscle's shape is its Muscle step; subdivision isn't for it.
            self.muscle_item_properties(ui, item);
        } else {
            self.subdivision_properties(ui, item);
            // CP-27, CP-28: the mesh's own render rows (camera_motion_ui.rs).
            self.mesh_render_rows(ui, item);
        }
    }

    /// Refill the Item Transform fields' texts when the active item, the
    /// selection or a transform changed.
    fn refresh_item_fields(&mut self, ui: &mut Ui, item: &operandi_core::Item) {
        // UIC-56/57/118: the fields show every selected item; "(mixed)"
        // where they differ. Refreshed when any of their transforms change.
        let selected = self.transform_targets();
        let signature: Vec<(u64, operandi_core::scene::Transform)> = selected
            .iter()
            .map(|i| (i.id, i.transform.clone()))
            .collect();
        let signature_id = Id::new("item-fields-selection");
        let same_selection = ui.data(|d| {
            d.get_temp::<Vec<(u64, operandi_core::scene::Transform)>>(signature_id)
                .is_some_and(|s| s == signature)
        });
        if self.item_field_owner.as_ref() != Some(&(item.id, item.transform.clone()))
            || !same_selection
        {
            self.item_fields.clear();
            for prefix in ["translation", "rotation", "scale", "shear"] {
                for axis in 0..3 {
                    let text = item_field_text(&selected, item, prefix, axis);
                    self.item_fields.insert(format!("{prefix}{axis}"), text);
                }
            }
            self.item_field_owner = Some((item.id, item.transform.clone()));
            ui.data_mut(|d| d.insert_temp(signature_id, signature));
        }
        // RG-04: a field a rig piece drives shows the evaluated value
        // (greyed below), not the hidden own value.
        let driven: Vec<(&str, usize)> = ["translation", "rotation", "scale"]
            .into_iter()
            .flat_map(|prefix| (0..3).map(move |axis| (prefix, axis)))
            .filter(|(prefix, axis)| {
                let group = match *prefix {
                    "translation" => "pos",
                    "rotation" => "rot",
                    _ => "scl",
                };
                operandi_core::rig::driven_by(
                    &self.editor.scene,
                    item.id,
                    &format!("{group}.{}", ["X", "Y", "Z"][*axis]),
                )
                .is_some()
            })
            .collect();
        if !driven.is_empty() {
            let baked = operandi_core::rig_eval::baked_scene(&self.editor.scene);
            if let Some(t) = baked.item(item.id).map(|i| i.transform.clone()) {
                for (prefix, axis) in driven {
                    self.item_fields.insert(
                        format!("{prefix}{axis}"),
                        number_text(channel(&t, prefix, axis), channel_unit(prefix)),
                    );
                }
            }
        }
    }
    /// SS-01 smoothing of the scene's default material, which shades every
    /// mesh. A field drag is one undo step.
    fn smoothing_properties(&mut self, ui: &mut Ui) {
        use operandi_core::shading::{
            SMOOTHING_AMOUNT_RANGE, SMOOTHING_ANGLE_RANGE, SmoothingGroups,
        };
        crate::form::rows::section(ui, "Smoothing", true, |ui| {
            let current = self.editor.scene.smoothing.clone();
            let mut next = current.clone();
            let mut continuing = false;
            ui.scope(|ui| {
                    ui.weak("Default material: applies to every mesh");
                    ui.horizontal(|ui| {
                        crate::option_row::label(ui, "Smoothing");
                        crate::option_row::fill(ui, |ui| {
                            let r = ui
                                .add(
                                    crate::numeric_tab::DragValue::new(&mut next.amount)
                                        .range(SMOOTHING_AMOUNT_RANGE)
                                        .speed(0.5)
                                        .suffix(" %"),
                                )
                                .on_hover_text(
                                    "0 % flat, 100 % fully smooth; above overshoots (provisional)",
                                );
                            continuing |= r.dragged() && !r.drag_started();
                        })
                    });
                    ui.horizontal(|ui| {
                        crate::option_row::label(ui, "Smoothing Angle");
                        crate::option_row::fill(ui, |ui| {
                            let r = ui
                                .add(
                                    crate::numeric_tab::DragValue::new(&mut next.angle)
                                        .range(SMOOTHING_ANGLE_RANGE)
                                        .speed(0.25)
                                        .suffix("°"),
                                )
                                .on_hover_text(
                                    "Neighbouring polygons within this angle blend; sharper edges stay hard",
                                );
                            continuing |= r.dragged() && !r.drag_started();
                        })
                    });
                    crate::option_row::check(ui, "Crease by Smoothing Angle", &mut next.crease_by_angle)
                        .on_hover_text("Off: every connected polygon blends, except across smoothing groups");
                    crate::option_row::choice(
                        ui,
                        "smoothing-groups",
                        "Smoothing Groups",
                        &mut next.groups,
                        &[
                            (SmoothingGroups::Off, "Off"),
                            (SmoothingGroups::Crease, "Crease"),
                            (SmoothingGroups::Force, "Force"),
                        ],
                    );
                });
            if next != current {
                self.run(Command::SetSmoothing {
                    settings: next,
                    continuing,
                });
            }
        });
    }
    /// SDV-03 per-mesh subdivision settings. Each change is one undo step.
    fn subdivision_properties(&mut self, ui: &mut Ui, item: &operandi_core::Item) {
        use operandi_core::subdivision::{BoundaryRule, HARD_MAX_LEVEL};
        crate::form::rows::section(ui, "Subdivision", true, |ui| {
            let current = item.subdivision.clone().unwrap_or_default();
            let mut next = current.clone();
            ui.scope(|ui| {
                    for (label, level, hint) in [
                        (
                            "Subdivision Level",
                            &mut next.subdivision_level,
                            "Subdivision polygons. Above level 1 the surface is provisional (SDV-Q01).",
                        ),
                        (
                            "Catmull-Clark Level",
                            &mut next.catmull_clark_level,
                            "Catmull-Clark polygons",
                        ),
                        (
                            "Subdivision Render Level",
                            &mut next.subdivision_render_level,
                            "Subdivision polygons in Cycles renders",
                        ),
                        (
                            "Catmull-Clark Render Level",
                            &mut next.catmull_clark_render_level,
                            "Catmull-Clark polygons in Cycles renders",
                        ),
                    ] {
                        ui.horizontal(|ui| {
                            crate::option_row::label(ui, label);
                            crate::option_row::fill(ui, |ui| {
                                ui.add(
                                    crate::numeric_tab::DragValue::new(level)
                                        .range(0..=HARD_MAX_LEVEL)
                                        .speed(0.05),
                                )
                                .on_hover_text(hint);
                            })
                        });
                    }
                    // G7 PC-7: cells along each side of a live patch.
                    ui.horizontal(|ui| {
                        crate::option_row::label(ui, "Patch Subdivisions");
                        crate::option_row::fill(ui, |ui| {
                            ui.add(
                                crate::numeric_tab::DragValue::new(&mut next.patch_subdivisions)
                                    .range(1..=operandi_core::patch_live::MAX_CELLS)
                                    .speed(0.1),
                            )
                            .on_hover_text("Cells along each side of a live patch, drawn, rendered and frozen");
                        })
                    });
                    crate::option_row::choice(
                        ui,
                        "subdivision-boundary-rule",
                        "Boundary Rule",
                        &mut next.boundary_rule,
                        &[
                            (BoundaryRule::Crease, "Crease"),
                            (BoundaryRule::Smooth, "Smooth"),
                            (BoundaryRule::CreaseEdges, "Crease Edges"),
                        ],
                    );
                    // SUV-05: corners of UV borders on Catmull-Clark
                    // polygons; SUV-07: Linear UVs skips the smoothing.
                    crate::option_row::choice(
                        ui,
                        "subdivision-uv-boundary-rule",
                        "UV Boundary Rule",
                        &mut next.uv_boundary_rule,
                        &[
                            (BoundaryRule::Crease, "Crease"),
                            (BoundaryRule::Smooth, "Smooth"),
                            (BoundaryRule::CreaseEdges, "Crease Edges"),
                        ],
                    );
                    crate::option_row::check(ui, "Linear UVs", &mut next.linear_uvs).on_hover_text(
                        "Split the UVs straight on the smooth surface instead of smoothing them with it",
                    );
                    let can_freeze = operandi_core::subdivision::slot_has_smooth(&item.mesh)
                        || operandi_core::patch_live::has_patches(&item.mesh);
                    if ui
                        .gated(
                            crate::unavailable::unless(
                                can_freeze,
                                "The mesh has no subdivision surface polygons or live patches to freeze",
                            ),
                            Button::new("Freeze"),
                        )
                        .on_hover_text(
                            "Freeze curves and smooth polygons into plain geometry, with the last Freeze settings",
                        )
                        .clicked()
                    {
                        self.run(Command::Freeze(self.subdivide_ui.freeze_options.core()));
                    }
                },
            );
            if next != current {
                self.run(Command::SetSubdivision(next));
            }
        });
    }
    pub(crate) fn command_entry(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label("Command");
            let response = ui.add(
                crate::controls::field_edit::singleline(&mut self.command)
                    .id(Id::new("command-entry"))
                    .font(FontId::proportional(11.))
                    .desired_width(ui.available_width())
                    .hint_text("Tool, Undo, Redo, pen {…}…"),
            );
            self.text_editors.insert(response.id);
            crate::numeric_tab::register(ui, &response, Some(&self.command));
            if response.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                response.surrender_focus();
            }
            // HIS-61: Up/Down step through earlier typed lines.
            if response.has_focus() {
                if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
                    self.recall(true);
                } else if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
                    self.recall(false);
                }
            }
            if self.editor_input_allowed(ui.ctx())
                && (response.has_focus() || response.lost_focus())
                && ui.input(|i| i.key_pressed(Key::Enter))
            {
                let command = std::mem::take(&mut self.command);
                if command.trim().starts_with("pen ")
                    || command::canonical_pen_payload(&command).is_some()
                {
                    self.command = command.clone();
                }
                if self.arcade.launch(&command) {
                    response.surrender_focus();
                    ui.ctx().request_repaint();
                    return;
                }
                // HIS-60: the line joins the history (and the undo list
                // when undoable) as typed.
                self.remember_typed(&command);
                self.execute_from(operandi_core::Source::Typed, &command);
                response.surrender_focus();
            }
        });
    }
    pub(crate) fn action_context_choice(
        &mut self,
        ui: &mut Ui,
        button: Button<'_>,
        context: ActionContext,
    ) -> Response {
        let error = if self.field_errors.is_empty() {
            self.editor.validate_action_context(context).err()
        } else {
            Some("Correct or revert invalid numeric fields before changing Action Center".into())
        };
        let response = ui.gated(error.as_deref(), button);
        if response.clicked() {
            self.choose_action_context(context);
        }
        response
    }
    /// An Action Center chosen by name (the menu, a pie). A Snaps and
    /// Precision preset still waiting for its centre click stops waiting:
    /// the choice is the centre now, and a later press mustn't replace it.
    pub(crate) fn choose_action_context(&mut self, context: ActionContext) {
        self.preset_center_click = false;
        self.run(Command::ActionContext(context));
    }
    /// The mode bar's Action Center button and menu
    /// (mode_bar_overflow.rs).
    pub(crate) fn action_center_button(&mut self, ui: &mut Ui) {
        // N31 (Jason, 2026-11-17): the button names the action centre in use
        // and is lit (UIC-01) whenever it isn't None. Jason 2026-12-20: one
        // word, at a fixed width (UIC-330); the menu is core's one table of
        // modes with the full names (`action_center_menu.rs`).
        let set = self.editor.action_context != ActionContext::default();
        let label = self.action_center_label();
        let words = crate::view::action_center_menu::action_center_words();
        egui::containers::menu::MenuButton::from_button(
            icons::steady_mode_bar_button(ui, icons::Icon::ActionCenter, label, &words)
                .selected(set),
        )
        .ui(ui, |ui| self.action_center_menu(ui));
    }

    /// The mode bar's Falloff button and menu.
    pub(crate) fn falloff_button(&mut self, ui: &mut Ui) {
        use crate::deformers::falloff_panel::falloff_word;
        // Jason 2026-12-20: one word for the type, "Falloff" when off, at a
        // fixed width (UIC-330); the menu keeps the full names.
        let label = falloff_word(self.editor.spatial_falloff);
        let mut words: Vec<_> = self
            .falloff_types()
            .into_iter()
            .map(|(kind, _)| falloff_word(Some(kind)))
            .collect();
        words.extend([falloff_word(None), "Invert"]);
        let response = ui.add(icons::steady_mode_bar_button(
            ui,
            icons::Icon::Falloff,
            label,
            &words,
        ));
        #[cfg(test)]
        self.layouts
            .mode_bar_rects
            .insert("Falloff".into(), response.rect);
        Popup::menu(&response).show(|ui| self.falloff_menu(ui));
    }

    /// The mode bar's Snapping switch.
    pub(crate) fn snapping_button(&mut self, ui: &mut Ui) {
        // SN-01: the snapping switch. Holding Option turns it into an
        // Options button for Snapping Options (Jason's QA); right-click
        // opens them too.
        let options = ui.input(|i| i.modifiers.alt);
        // Jason (2026-11-14): the label stays "Snapping" so the toolbar
        // doesn't grow; on/off is the button's accent colour (UIC-23), and
        // Option swaps it to Options (UIC-27), at the same width (UIC-330).
        const SNAPPING_LABELS: [&str; 2] = ["Snapping", "Options"];
        let label = SNAPPING_LABELS[usize::from(options)];
        // UIC-04: name and shortcut, the usage hint and the Option
        // alternate, then the active targets one per line.
        let active = self.snapping.active(self.editor.scene.selection.mode);
        let targets: Vec<&str> = crate::snap_kinds::Kind::ALL
            .iter()
            .filter(|&&k| active.get(k))
            .map(|k| k.label())
            .collect();
        let state = if self.snapping.enabled { "on" } else { "off" };
        let list = if targets.is_empty() {
            "  (none ticked)".to_owned()
        } else {
            targets
                .iter()
                .map(|t| format!("  {t}"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let tip = format!(
            "Snapping{} · {state}\nTurn snapping on or off · hold Option and click for Snapping \
             Options{}\n\nSnap targets:\n{list}",
            self.shortcut("Snapping Toggle"),
            self.shortcut("Snapping Options")
        );
        let snapping = ui
            .add(
                icons::steady_mode_bar_button(ui, icons::Icon::Snapping, label, &SNAPPING_LABELS)
                    .selected(self.snapping.enabled && !options),
            )
            .on_hover_text(tip);
        if snapping.clicked() {
            if options {
                // Below the button, like a popover.
                self.snapping_options = Some(snapping.rect.left_bottom() + vec2(0., 4.));
                self.snapping_entered = false;
                self.snapping_opening = true;
            } else {
                self.toggle_snapping();
            }
        }
        if snapping.secondary_clicked() {
            self.open_snapping_options();
        }
    }

    /// The mode bar's Work Plane button (WP-10..15): a two-state toggle,
    /// lit while the plane is fixed (UIC-23). A click aligns a grey plane
    /// to the selection or resets a lit one, and shows the plane;
    /// Option-click or right-click opens Work Plane Settings.
    pub(crate) fn work_plane_button(&mut self, ui: &mut Ui) {
        let settings = ui.input(|i| i.modifiers.alt);
        let fixed = self.editor.scene.workplane.fixed;
        let workplane = icons::mode_bar_button(ui, icons::Icon::Workplane, "Work Plane")
            .selected(fixed && !settings);
        let tip = if fixed {
            "Work plane fixed · click: back to automatic (follows the view)"
        } else {
            "Work plane automatic · click: align it to the selection"
        };
        let workplane = ui.add(workplane).on_hover_text(format!(
            "{tip}\nOption-click or right-click: Work Plane Settings"
        ));
        if workplane.clicked() {
            if settings {
                self.show_plane = true;
            } else {
                self.toggle_workplane();
            }
        }
        if workplane.secondary_clicked() {
            self.show_plane = !self.show_plane;
        }
    }
    /// SEL-IT-01..03: Parent To and Unparent, each with or without keeping
    /// the item's world position. #447: they act on every selected item
    /// when the clicked one is selected (as Lock and Editor Color do),
    /// else just the clicked one; one undo step.
    pub(crate) fn parent_menu(&mut self, ui: &mut Ui, item: u64) {
        let targets = self.menu_targets(item);
        let others: Vec<(u64, String)> = self
            .editor
            .scene
            .items
            .iter()
            // ENVIRONMENT-PLACEMENT §1: environments aren't parents.
            .filter(|i| !targets.contains(&i.id) && i.in_item_list())
            .map(|i| (i.id, i.name.clone()))
            .collect();
        let any_parented = targets.iter().any(|id| {
            self.editor
                .scene
                .item(*id)
                .is_some_and(|i| i.parent.is_some())
        });
        for (title, keep_position) in [("Parent To", false), ("Parent To, Keep Position", true)] {
            ui.gated_ui(
                crate::unavailable::unless(
                    !others.is_empty(),
                    "The scene has no other item to parent to",
                ),
                |ui| {
                    ui.menu_button(title, |ui| {
                        for (id, name) in &others {
                            if ui.button(name).clicked() {
                                self.run(Command::SetParents {
                                    items: targets.clone(),
                                    parent: Some(*id),
                                    keep_position,
                                });
                                ui.close();
                            }
                        }
                    });
                },
            );
        }
        for (title, keep_position) in [("Unparent", false), ("Unparent, Keep Position", true)] {
            if ui
                .gated(
                    crate::unavailable::unless(any_parented, "The item has no parent"),
                    Button::new(title),
                )
                .clicked()
            {
                // Only the items that have a parent: the others are
                // already at the top level.
                let items: Vec<u64> = targets
                    .iter()
                    .copied()
                    .filter(|id| {
                        self.editor
                            .scene
                            .item(*id)
                            .is_some_and(|i| i.parent.is_some())
                    })
                    .collect();
                self.run(Command::SetParents {
                    items,
                    parent: None,
                    keep_position,
                });
                ui.close();
            }
        }
        // GL-04: the selection (this row joins it if it isn't in it).
        if ui
            .button(PARENT_TO_GROUP_LOCATOR)
            .on_hover_text("Put the selected items under a new Group Locator")
            .clicked()
        {
            if !self.editor.scene.selected_items().contains(&item) {
                self.run(Command::SelectItem(Some(item)));
            }
            self.run(Command::ParentToGroupLocator);
            ui.close();
        }
    }
    /// Why a Symmetry menu action row can't run now, if it can't. A live
    /// tool is no reason (UIC-307): Symmetrize and Select Symmetrical
    /// settle its work and it starts again, and Symmetry Tool takes over
    /// like any tool. Another open task (a bridge, a pen draft ...) still
    /// waits, as it does for the selection commands.
    pub(crate) fn symmetry_row_why(&self, needs_components: bool) -> Option<&'static str> {
        let session = &self.editor.session;
        let other_task = session.has_active_task() && session.live.is_none();
        let on = self.editor.symmetry.axis.is_some();
        let components = self.editor.scene.selection.mode != Mode::Item;
        crate::unavailable::first([
            crate::unavailable::unless(!other_task, crate::unavailable::TOOL_ACTIVE),
            crate::unavailable::unless(on, "Turn Symmetry on (X, Y or Z) first"),
            crate::unavailable::unless(
                components || !needs_components,
                "Switch to a component mode first",
            ),
        ])
    }

    /// Symmetry setting (SYM-ST-01) and its commands. Arbitrary axis,
    /// Work Plane, Topology and UV symmetry are not built (SYM-Q05/06/11,
    /// SYM-SEL-06).
    pub(crate) fn symmetry_menu(&mut self, ui: &mut Ui) {
        let current = self.editor.symmetry;
        let label = format!("Symmetry: {}", current.label());
        // UIC-01/UIC-23: lit in the accent colour while Symmetry is on, like
        // the Snapping button (Jason, 2026-11-14).
        egui::containers::menu::MenuButton::from_button(
            icons::mode_bar_button(ui, icons::Icon::Symmetry, &label).selected(current.axis.is_some()),
        )
        .ui(ui, |ui| {
            self.menu_owned_input = true;
            ui.horizontal(|ui| {
                for axis in [None, Some(0), Some(1), Some(2), Some(3)] {
                    let choice = operandi_core::Symmetry { axis, ..current };
                    if ui
                        .selectable_label(current.axis == axis, choice.label())
                        .clicked()
                    {
                        self.run(Command::Symmetry(choice));
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label("Offset");
                let mut offset = current.offset;
                let response = ui
                    .add(crate::numeric_tab::DragValue::new(&mut offset).speed(0.01).suffix(" m"))
                    .on_hover_text(
                        "Moves the mirror plane along its axis, in the mesh's own coordinates",
                    );
                if response.changed() && offset != current.offset {
                    self.run(Command::Symmetry(operandi_core::Symmetry {
                        offset,
                        ..current
                    }));
                }
            });
            if current.axis == Some(3) {
                ui.horizontal(|ui| {
                    ui.label("Axis vector");
                    let mut vector = current.vector;
                    let mut changed = false;
                    for k in 0..3 {
                        changed |= ui.add(crate::numeric_tab::DragValue::new(&mut vector[k]).speed(0.01)).changed();
                    }
                    if changed && vector.length() > 1e-9 {
                        self.run(Command::Symmetry(operandi_core::Symmetry { vector, ..current }));
                    }
                });
            }
            let mut work_plane = current.work_plane;
            if ui
                .checkbox(&mut work_plane, "Work Plane")
                .on_hover_text("The mirror plane passes through the work plane centre")
                .changed()
            {
                self.run(Command::Symmetry(operandi_core::Symmetry { work_plane, ..current }));
            }
            let mut topology = current.topology;
            if ui
                .checkbox(&mut topology, "Topology")
                .on_hover_text("Find mirror partners through the mesh's connectivity, so slightly moved points still match")
                .changed()
            {
                self.run(Command::Symmetry(operandi_core::Symmetry { topology, ..current }));
            }
            // N22: the unpaired-point markers on or off (a display
            // preference, also on Preferences > Display).
            let mut shown = self.viewport_preferences.show_asymmetries;
            if ui
                .checkbox(&mut shown, "Show Asymmetries")
                .on_hover_text("Mark points with no mirror partner with small yellow squares")
                .changed()
            {
                self.viewport_preferences.show_asymmetries = shown;
                if let Err(error) = self
                    .viewport_preferences
                    .save(&self.environment.paths().viewport_display())
                {
                    self.status = format!("Preference changed; could not save it: {error}");
                }
            }
            let toggle = format!("Toggle Symmetry{}", self.shortcut("Toggle Symmetry"));
            if ui
                .button(toggle)
                .on_hover_text("Turn Symmetry off, or back on with the last axis")
                .clicked()
            {
                self.run(Command::ToggleSymmetry);
            }
            ui.separator();
            // The last entry of each row: whether it needs a component mode.
            for (name, command, needs_components) in [
                (
                    "Select Symmetrical",
                    Command::SelectSymmetrical,
                    true,
                ),
                (
                    "Symmetrize Positive",
                    Command::Symmetrize(operandi_core::SymmetrizeSide::Positive),
                    false,
                ),
                (
                    "Symmetrize Negative",
                    Command::Symmetrize(operandi_core::SymmetrizeSide::Negative),
                    false,
                ),
                // Section 9: rebuild one half as the mirror of the other.
                (
                    "Symmetrize Polygons Positive",
                    Command::SymmetrizePolygons {
                        side: operandi_core::SymmetrizeSide::Positive,
                        merge: true,
                    },
                    false,
                ),
                (
                    "Symmetrize Polygons Negative",
                    Command::SymmetrizePolygons {
                        side: operandi_core::SymmetrizeSide::Negative,
                        merge: true,
                    },
                    false,
                ),
                // Section 9: drag a Threshold to snap near pairs together.
                (
                    "Symmetry Tool",
                    Command::Activate(Tool::SymmetryTool),
                    true,
                ),
            ] {
                let text = format!("{name}{}", self.shortcut(name));
                let why = self.symmetry_row_why(needs_components);
                let response = ui.gated(why, Button::new(text));
                if response.clicked() {
                    self.run(command);
                    ui.close();
                }
            }
        });
    }
    pub(crate) fn workspace_dialogs(&mut self, ctx: &Context) {
        let mut open = self.show_plane;
        if open {
            let (still_open, _) = self.palette_window(ctx, "work-plane", "Work Plane Settings", [330., 420.], None, |app, ui| {
                    use crate::form::{Unit, rows};
                    ui.set_width(300.);
                    rows::scope(ui, "work-plane-settings", |ui| {
                        let mut plane = app.editor.scene.workplane.clone();
                        rows::status(plane.fixed);
                        rows::check(ui, "Fixed", &mut plane.fixed)
                            .on_hover_text("Keep the work plane where it is instead of following the view");
                        // UIC-113: a choice is a dropdown here; picking a
                        // plane fixes it.
                        let mut axis = if plane.fixed {
                            plane.plane
                        } else {
                            app.actual_plane()
                        };
                        let shown = axis;
                        rows::choice_d(
                            ui,
                            "Plane",
                            &mut axis,
                            &shown,
                            &[(0, "XZ"), (1, "YZ"), (2, "XY")],
                            "The major plane the work plane lies in",
                        );
                        if axis != shown {
                            plane.plane = axis;
                            plane.fixed = true;
                            plane.rotation = None;
                        }
                        // UIC-04/160: the tooltips use the editable shortcuts,
                        // and the buttons run the same commands as those keys.
                        let align = rows::button(ui, "Align to Selection")
                            .on_hover_text(format!(
                                "Align to Selection{}\nFits the selection or visible polygons",
                                app.shortcut("Align Work Plane to Selection"),
                            ))
                            .clicked();
                        let reset = rows::button(ui, "Reset / Automatic")
                            .on_hover_text(format!(
                                "Reset / Automatic{}\nRestores the view-following plane",
                                app.shortcut("Reset Work Plane"),
                            ))
                            .clicked();
                        if reset || (!plane.fixed && app.editor.scene.workplane.fixed) {
                            app.execute("operandi.workPlane.reset");
                        } else if align {
                            app.execute(operandi_core::workplane_fit::ALIGN_TO_SELECTION);
                        } else if plane != app.editor.scene.workplane {
                            app.set_workplane(plane, "Work plane set");
                        }
                        app.work_plane_settings_rows(ui);
                        rows::section(ui, "Display", false, |ui| {
                            rows::check(ui, "Ground Grid", &mut app.display.settings.drawing.grid)
                                .on_hover_text("Draw the ground grid in this view");
                            rows::check(ui, "Ground X/Z Axes", &mut app.ground_axes)
                                .on_hover_text("World X and Z axes, fading toward the viewport edges. Independent of workplane opacity.");
                            if rows::check(
                                ui,
                                "Show Work Plane",
                                &mut app.viewport_preferences.workplane_display,
                            )
                            .on_hover_text("Draw the work plane's own grid, apart from the ground grid")
                            .changed()
                                && let Err(error) = app
                                    .viewport_preferences
                                    .save(&app.environment.paths().viewport_display())
                            {
                                app.status = format!(
                                    "Work plane display changed; could not save display preference: {error}"
                                );
                            }
                            let d = crate::viewport_preferences::ViewportPreferences::default();
                            if rows::number_d(
                                ui,
                                "Work Plane Opacity",
                                &mut app.viewport_preferences.workplane_opacity,
                                d.workplane_opacity,
                                Unit::Percent,
                                0..=100,
                                "Workplane grid opacity. Ground grid and tool handles are unaffected.",
                            )
                            .changed()
                                && let Err(error) = app
                                    .viewport_preferences
                                    .save(&app.environment.paths().viewport_display())
                            {
                                app.status = format!(
                                    "Opacity changed; could not save display preference: {error}"
                                );
                            }
                            rows::check(ui, "Work Plane Axes", &mut app.axes)
                                .on_hover_text("Draw the work plane's own axes");
                            rows::check(ui, "Actual Plane Badge", &mut app.plane_widget)
                                .on_hover_text("Show which plane the work plane is on");
                        });
                    });
                });
            open = open && still_open;
        }
        self.show_plane = open;
        self.diagnostics_window(ctx);
    }
    pub(crate) fn load_layout(&mut self, ctx: &Context) {
        let path = self.environment.paths().layout();
        self.load_layout_from(ctx, &path);
    }
    /// Apply panel widths and the Scenes/Properties split from a layout file.
    pub(crate) fn load_layout_from(&mut self, ctx: &Context, path: &std::path::Path) {
        if let Ok(bytes) = std::fs::read(path)
            && let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes)
        {
            self.scene_fraction = value["split"].as_f64().unwrap_or(0.5).clamp(0.25, 0.65) as f32;
            self.tool_split = tool_split::restored(value["tool_split"].as_f64());
            // IL-06: the Items list filter is saved with the layout.
            self.item_list.filter =
                serde_json::from_value(value["item_filter"].clone()).unwrap_or_default();
            for (key, group) in [
                ("upper", &mut self.upper_frame),
                ("lower", &mut self.lower_frame),
            ] {
                if let Ok(saved) = serde_json::from_value::<panel_registry::PanelGroup>(
                    value["panel_groups"][key].clone(),
                ) {
                    group.restore(&saved);
                }
            }
            // A kind saved in both groups stays in the upper one.
            for k in self.upper_frame.tabs.clone() {
                if self.lower_frame.contains(k) && self.lower_frame.tabs.len() > 1 {
                    self.lower_frame.remove(k);
                }
            }
            for (id, key, default, min, max) in [
                (
                    "tools",
                    "left",
                    layout::LEFT_DEFAULT,
                    layout::LEFT_MIN,
                    layout::LEFT_MAX,
                ),
                (
                    "scene",
                    "right",
                    layout::RIGHT_DEFAULT,
                    layout::RIGHT_MIN,
                    layout::RIGHT_MAX,
                ),
            ] {
                let width = value[key]
                    .as_f64()
                    .map_or(default, |w| (w as f32).clamp(min, max));
                ctx.data_mut(|d| {
                    d.insert_persisted(
                        Id::new(id),
                        egui::containers::panel::PanelState {
                            rect: Rect::from_min_size(Pos2::ZERO, vec2(width, 600.)),
                        },
                    )
                });
            }
        }
    }
    /// The side panels in the old layout.json format: File > Project
    /// Presets' Layout preset, and the migration's source (layouts.rs).
    pub(crate) fn layout_json(&self, ctx: &Context) -> String {
        let width = |id, default| {
            egui::containers::panel::PanelState::load(ctx, Id::new(id))
                .map_or(default, |s| s.rect.width())
        };
        serde_json::json!({
            "version": 1,
            "split": self.scene_fraction,
            "tool_split": self.tool_split,
            "left": width("tools", layout::LEFT_DEFAULT),
            "right": width("scene", layout::RIGHT_DEFAULT),
            "item_filter": self.item_list.filter,
            // UIC-156: the groups' tabs are saved with the layout.
            "panel_groups": {"upper": self.upper_frame, "lower": self.lower_frame},
        })
        .to_string()
    }
}

/// One Item Transform channel in the units its field shows (degrees for
/// rotation).
/// One Item Transform row: which group (`prefix`, its `label` and how its
/// typed values parse) and which of its three channels.
#[derive(Clone, Copy)]
struct TransformRow {
    prefix: &'static str,
    label: &'static str,
    quantity: numeric::Quantity,
    axis: usize,
}

impl TransformRow {
    /// The row's field key, e.g. "translation0".
    fn key(&self) -> String {
        format!("{}{}", self.prefix, self.axis)
    }

    /// UIC-114: "Position X", then "Y", "Z" (Shear: "Shear XY", then
    /// "XZ", "YZ").
    fn shown_label(&self) -> String {
        let axes = if self.prefix == "shear" {
            ["XY", "XZ", "YZ"]
        } else {
            ["X", "Y", "Z"]
        };
        if self.axis == 0 {
            format!("{} {}", self.label, axes[0])
        } else {
            axes[self.axis].to_owned()
        }
    }
}

fn channel(t: &operandi_core::scene::Transform, prefix: &str, axis: usize) -> f64 {
    match prefix {
        "translation" => t.translation[axis],
        "rotation" => t.rotation[axis].to_degrees(),
        "shear" => t.shear[axis],
        _ => t.scale[axis],
    }
}

/// The channel an Item Transform row edits: "pos.X" ... "scl.Z", or a
/// shear channel ("shearXY").
fn channel_name(prefix: &str, axis: usize) -> String {
    let group = match prefix {
        "translation" => "pos",
        "rotation" => "rot",
        "shear" => return operandi_core::item_shear::CHANNELS[axis].to_owned(),
        _ => "scl",
    };
    format!("{group}.{}", ["X", "Y", "Z"][axis])
}

/// Where egui's memory keeps which Item Transform field (its key) the
/// text widget `id` is.
fn item_field_key_id(id: Id) -> Id {
    Id::new("item-field-key").with(id)
}

/// An Item Transform field key's group and axis (`translation0` is
/// Position X).
fn item_field_channel(key: &str) -> Option<(&'static str, usize)> {
    let (prefix, axis) = key.split_at(key.len().checked_sub(1)?);
    let prefix = ["translation", "rotation", "scale", "shear"]
        .into_iter()
        .find(|p| *p == prefix)?;
    Some((prefix, axis.parse::<usize>().ok().filter(|a| *a < 3)?))
}

/// The kind of number an Item Transform group's fields take.
fn item_field_quantity(prefix: &str) -> numeric::Quantity {
    match prefix {
        "translation" => numeric::Quantity::Distance,
        "rotation" => numeric::Quantity::Angle,
        _ => numeric::Quantity::Scalar,
    }
}

/// What an Item Transform field shows for the selected items: the primary
/// item's value, or "(mixed)" where the selection differs (UIC-118).
fn item_field_text(
    selected: &[operandi_core::Item],
    item: &operandi_core::Item,
    prefix: &str,
    axis: usize,
) -> String {
    let first = channel(&item.transform, prefix, axis);
    if selected
        .iter()
        .any(|i| (channel(&i.transform, prefix, axis) - first).abs() > 1e-12)
    {
        crate::form::rows::MIXED.to_owned()
    } else {
        number_text(first, channel_unit(prefix))
    }
}

/// The unit an Item Transform channel's text carries.
fn channel_unit(prefix: &str) -> &'static str {
    match prefix {
        "translation" => " m",
        "rotation" => "°",
        _ => "",
    }
}
