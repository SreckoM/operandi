//! Falloffs in the Mesh Stack (MSF-02..23, GitHub #43; core in
//! meshop_tool_chain.rs). Each op that takes one has a **Tool Chain** row
//! under it, holding its falloff and a dimmed **(Add Tool Chain)** row that
//! opens the Add browser with New and Existing falloffs (AB-01, MSF-21).
//! With the op selected, Properties shows one tab per falloff, named after
//! it, beside the op's own tab (MSF-04); a falloff item picked in the
//! Items list shows the same rows on its Falloff tab.
//!
//! Several falloffs per op (GitHub #118): the Falloffs row lists every
//! falloff linked into the op, top to bottom as they stack (the bottom
//! one is evaluated first), then (Add Falloff), which adds a row on top.
//! Each row has its own Enable (the eye, as op rows), Invert and Blend,
//! shown on the falloff's tab in Properties; rows drag to reorder. The
//! slot is typed (MSF-06): only ops whose type declares a Falloffs slot
//! show it, and it takes falloff items only.
use crate::tree_list::{Cell, RowIcon, TreeRow};
use crate::unavailable::Gate;
use crate::window_layout::falloff_curve_ui;
use crate::*;
use operandi_core::mesh_stack_editor::OpRef;
use operandi_core::meshop_tool_chain::{ChainLink, FalloffBlend, FalloffEdit, FalloffKind};

/// Why a row's Blend is greyed (F-4): the bottom row that's on starts the
/// weight. Shared with the list's tooltip.
const BLEND_UNUSED: &str = "Unused: this is the bottom falloff that's on, so it starts the weight \
                            and its Blend changes nothing";
/// Why a row's Invert and Blend are greyed while it's off.
const ROW_OFF: &str = "Turn Enable on to use this falloff row";

/// Whether `row` is the bottom row that's on (its Blend is unused, F-4).
fn starts_weight(rows: &[ChainLink], row: &ChainLink) -> bool {
    row.enable
        && rows
            .iter()
            .find(|l| l.enable)
            .is_some_and(|l| l.falloff == row.falloff)
}

/// A row's tooltip summary: "Add", "Subtract, inverted", "Off".
fn row_summary(rows: &[ChainLink], row: &ChainLink) -> String {
    if !row.enable {
        return "Off: skipped".into();
    }
    let blend = if starts_weight(rows, row) {
        "Starts the weight"
    } else {
        row.blend.label()
    };
    if row.invert {
        format!("{blend}, inverted")
    } else {
        blend.to_owned()
    }
}

/// The Add browser for an op's Tool Chain.
pub(crate) const ADD_FALLOFF: &str = "add-falloff";
/// The Properties tab of a selected falloff item.
pub(crate) const FALLOFF_TAB: &str = "Falloff";
/// The Falloffs slot row's name (MSF-06, MSF-Q4).
pub(crate) const TOOL_CHAIN: &str = "Falloffs";
/// The row that opens the Add browser.
pub(crate) const ADD_TOOL_CHAIN: &str = "(Add Falloff)";
/// What a falloff group's tab says where a falloff's values would be.
const GROUP_NOTE: &str = "A falloff group: its rows are under it in the Mesh Stack list. They \
                          blend into one weight first, then this row blends it in.";

/// The Add browser's contents: New falloffs of each kind, and the scene's
/// falloff items under Existing (MSF-21). Ids are `new:<kind>` and
/// `existing:<item id>`.
pub(crate) fn falloff_catalog(scene: &operandi_core::Scene) -> crate::add_browser::Catalog {
    let mut entries: Vec<crate::add_browser::Entry> = FalloffKind::ALL
        .into_iter()
        .map(|k| crate::add_browser::Entry {
            id: format!("new:{}", k.word()),
            label: format!("{} Falloff", k.label()),
            folder: vec!["New".into()],
            icon: Some(crate::icons::Icon::Falloff),
        })
        .collect();
    // MSS-80: a group, after the falloff types.
    entries.push(crate::add_browser::Entry {
        id: crate::items::mesh_stack_falloff_groups_ui::NEW_GROUP_ID.into(),
        label: operandi_core::meshop_tool_chain::FALLOFF_GROUP_LABEL.into(),
        folder: vec!["New".into()],
        icon: Some(crate::icons::Icon::TreeGroup),
    });
    entries.extend(scene.items.iter().filter(|i| i.is_falloff()).map(|i| {
        crate::add_browser::Entry {
            id: format!("existing:{}", i.id),
            label: i.name.clone(),
            folder: vec!["Existing".into()],
            icon: Some(crate::icons::Icon::Falloff),
        }
    }));
    crate::add_browser::Catalog {
        roots: vec!["New".into(), "Existing".into()],
        entries,
        plain: false,
    }
}

/// The edit an Add browser pick makes for `op`.
pub(crate) fn picked_edit(id: &str, op: OpRef) -> Option<FalloffEdit> {
    if id == crate::items::mesh_stack_falloff_groups_ui::NEW_GROUP_ID {
        return Some(FalloffEdit::AddGroup { op });
    }
    if let Some(word) = id.strip_prefix("new:") {
        return Some(FalloffEdit::Add {
            op,
            kind: FalloffKind::parse(word)?,
        });
    }
    let falloff = id.strip_prefix("existing:")?.parse().ok()?;
    Some(FalloffEdit::Link { op, falloff })
}

fn pick_falloff_type(ui: &mut egui::Ui, first: &operandi_core::Falloff) -> Option<FalloffKind> {
    use crate::form::rows;
    let now = FalloffKind::of(first);
    let mut pick = now;
    let options: Vec<(Option<FalloffKind>, &str)> = FalloffKind::ALL
        .into_iter()
        .map(|k| (Some(k), k.label()))
        .chain(now.is_none().then_some((None, "(other)")))
        .collect();
    rows::choice_d(
        ui,
        "Falloff Type",
        &mut pick,
        &Some(FalloffKind::Linear),
        &options,
        "What kind of falloff this is; a new type starts fitted to the operation",
    );
    pick.filter(|_| pick != now)
}

/// A falloff's rows: its type, then that type's values. Changing the type
/// starts a new falloff fitted to `fit` (an op's values, MSF-20, Operandi's
/// own). Returns the changed layers, if any. `light` gives the next row
/// the key light of the falloff channels it shows
/// (falloff_channels.rs, UIC-112).
pub(crate) fn falloff_layer_rows(
    ui: &mut egui::Ui,
    kept: &operandi_core::ShapeWeights,
    fit: &serde_json::Value,
    light: &dyn Fn(&str),
) -> Option<operandi_core::ShapeWeights> {
    use crate::form::{Unit, rows};
    use operandi_core::{Falloff, FalloffShape, FalloffSymmetric};
    if let Some(kind) = pick_falloff_type(ui, &kept.first) {
        return Some(operandi_core::ShapeWeights {
            first: kind.fitted(fit),
            added: kept.added.clone(),
        });
    }
    let mut first = kept.first;
    let shapes = [
        FalloffShape::Linear,
        FalloffShape::EaseIn,
        FalloffShape::EaseOut,
        FalloffShape::Smooth,
        FalloffShape::Curve(Default::default()),
    ];
    let choices: Vec<_> = shapes
        .iter()
        .enumerate()
        .map(|(i, shape)| (Some(i), shape.label()))
        .collect();
    // `channel`: the channels' stem (`start` → startX, startY, startZ).
    let vector = |ui: &mut egui::Ui, label: &str, channel: &str, v: &mut glam::DVec3, tip: &str| {
        let first = format!("{label} X");
        for (a, l) in [(0, first.as_str()), (1, "Y"), (2, "Z")] {
            light(&format!("{channel}{}", ["X", "Y", "Z"][a]));
            rows::number_d(ui, l, &mut v[a], 0., Unit::Distance, -1e9..=1e9, tip);
        }
    };
    // Solid Core (GitHub #214), shown as a percentage of the radius.
    let core_row = |ui: &mut egui::Ui, core: &mut f64| {
        let mut shown = *core * 100.;
        light("solidCore");
        rows::number_d(
            ui,
            "Solid Core",
            &mut shown,
            0.,
            Unit::Percent,
            0. ..=100.,
            "How much of the radius stays at full weight; Shape eases over the rest",
        );
        *core = (shown / 100.).clamp(0., 1.);
    };
    let shape_row = |ui: &mut egui::Ui, s: &mut FalloffShape| {
        let previous = shapes.iter().position(|shape| shape.label() == s.label());
        let mut pick = previous;
        light("shape");
        rows::choice_d(
            ui,
            "Shape",
            &mut pick,
            &Some(0),
            &choices,
            "How the weight fades",
        );
        if pick != previous
            && let Some(i) = pick
        {
            *s = shapes[i];
        }
    };
    match &mut first {
        Falloff::Linear(f) => {
            vector(
                ui,
                "Start",
                "start",
                &mut f.start,
                "Where the weight is full",
            );
            vector(ui, "End", "end", &mut f.end, "Where the weight is none");
            // FAL-L-04, UIC-88/113: the same choices as the Linear Falloff tool.
            light("symmetric");
            rows::choice_d(
                ui,
                "Symmetric",
                &mut f.symmetric,
                &FalloffSymmetric::None,
                &[
                    (FalloffSymmetric::None, "None"),
                    (FalloffSymmetric::Start, "Start"),
                    (FalloffSymmetric::End, "End"),
                ],
                "Start mirrors the ramp beyond End. End mirrors it before Start.",
            );
            shape_row(ui, &mut f.shape);
        }
        Falloff::Radial(f) => {
            vector(
                ui,
                "Center",
                "cen",
                &mut f.center,
                "Where the weight is full",
            );
            vector(
                ui,
                "Size",
                "size",
                &mut f.size,
                "How far it reaches along X, Y and Z",
            );
            shape_row(ui, &mut f.shape);
            core_row(ui, &mut f.solid_core);
        }
        Falloff::Cylinder(f) => {
            vector(
                ui,
                "Center",
                "cen",
                &mut f.center,
                "A point on the tube's axis",
            );
            vector(ui, "Size", "size", &mut f.size, "The tube's radii");
            light("axis");
            rows::choice_d(
                ui,
                "Axis",
                &mut f.axis,
                &1,
                &[(0, "X"), (1, "Y"), (2, "Z")],
                "The tube's axis",
            );
            shape_row(ui, &mut f.shape);
            core_row(ui, &mut f.solid_core);
        }
        Falloff::Noise(f) => noise_rows(ui, f, light),
        _ => {}
    }
    (first != kept.first && first.validate().is_ok()).then(|| operandi_core::ShapeWeights {
        first,
        added: kept.added.clone(),
    })
}

/// The Noise falloff's rows: its Type (falloff_noise_type.rs; a dropdown,
/// UIC-88) and Scale.
fn noise_rows(ui: &mut egui::Ui, f: &mut operandi_core::NoiseFalloff, light: &dyn Fn(&str)) {
    use crate::form::{Unit, rows};
    use operandi_core::deformers::falloff_noise_type::NoiseFalloffType;
    let types: Vec<(NoiseFalloffType, &str)> = NoiseFalloffType::ALL
        .into_iter()
        .map(|t| (t, t.label()))
        .collect();
    // UIC-88: a dropdown; Smooth is the original noise.
    rows::choice_d(
        ui,
        "Noise Type",
        &mut f.kind,
        &NoiseFalloffType::Smooth,
        &types,
        "Which noise sets the weights: Smooth is the original; the others are the texture noises",
    );
    light("noiseScale");
    rows::number_d(
        ui,
        "Noise Scale",
        &mut f.scale,
        1.,
        Unit::Distance,
        -1e9..=1e9,
        "Size of the noise blobs",
    );
}

fn edit_falloff_row(
    ui: &mut egui::Ui,
    op: OpRef,
    link: ChainLink,
    chain: &[ChainLink],
) -> Option<FalloffEdit> {
    use crate::form::rows;
    let mut row_edit = None;
    rows::section(ui, "Falloff Row", false, |ui| {
        let (mut enable, mut invert, mut blend) = (link.enable, link.invert, link.blend);
        rows::check_d(
            ui,
            "Enable",
            &mut enable,
            true,
            "Use this falloff in this operation; off skips it (the eye in the list)",
        );
        let off = crate::unavailable::unless(link.enable, ROW_OFF);
        ui.gated_ui(off, |ui| {
            rows::check_d(
                ui,
                "Invert",
                &mut invert,
                false,
                "Use 1 minus this falloff's weight, in this operation only",
            );
        });
        // UIC-92/117: greyed in place, never hidden, with its reason.
        let unused = crate::unavailable::first([
            off,
            crate::unavailable::unless(!starts_weight(chain, &link), BLEND_UNUSED),
        ]);
        ui.gated_ui(unused, |ui| {
            let options: Vec<(FalloffBlend, &str)> =
                FalloffBlend::ALL.map(|b| (b, b.label())).to_vec();
            rows::choice_d(
                ui,
                "Blend",
                &mut blend,
                &FalloffBlend::Add,
                &options,
                "How this falloff combines with the ones below it: Override uses only \
                 this one; Add, Subtract, Multiply, Min and Max combine, kept to 0-100 %",
            );
        });
        if (enable, invert, blend) != (link.enable, link.invert, link.blend) {
            row_edit = Some(FalloffEdit::SetRow {
                op,
                falloff: link.falloff,
                enable: (enable != link.enable).then_some(enable),
                invert: (invert != link.invert).then_some(invert),
                blend: (blend != link.blend).then_some(blend),
            });
        }
    });
    row_edit
}

impl Operandi {
    /// The Properties tabs while an op is selected: the op's own, then one
    /// per selection row (MSS-03) and one per falloff in its Tool Chain,
    /// named after them (MSF-04).
    pub(crate) fn mesh_op_tabs(&self) -> Vec<String> {
        // MSS-95: a selection row picked on its own shows only its tab.
        if let Some((op, n)) = self.picked_row_alone() {
            return self.row_tab_name(op, n).into_iter().collect();
        }
        let mut out = vec![crate::mesh_stack_ui::MESH_OP_TAB.to_owned()];
        out.extend(self.op_selection_tabs().into_iter().map(|(name, _)| name));
        out.extend(self.op_falloff_tabs().into_iter().map(|(name, _)| name));
        out
    }

    /// The selected op's falloff tabs, as (tab name, falloff item).
    pub(crate) fn op_falloff_tabs(&self) -> Vec<(String, u64)> {
        let Some((item, op)) = self.selected_mesh_op() else {
            return Vec::new();
        };
        let scene = &self.editor.scene;
        item.mesh_stack
            .iter()
            .flat_map(|s| &s.ops)
            .filter(|o| o.id == op)
            .flat_map(|o| &o.falloffs)
            .filter_map(|l| {
                let f = scene.item(l.falloff)?;
                Some((f.name.clone(), f.id))
            })
            .collect()
    }

    /// Adds the Tool Chain rows under op `op` of mesh `item` (MSF-02).
    pub(crate) fn tool_chain_rows(
        &self,
        item: u64,
        op: &operandi_core::mesh_stack::MeshOp,
        rows: &mut Vec<TreeRow<crate::mesh_stack_ui::OpKey>>,
    ) {
        use crate::mesh_stack_ui::OpKey;
        let mut chain = TreeRow::new(OpKey::Chain(item, op.id), 1, TOOL_CHAIN, 2);
        chain.icon = RowIcon::Icon(crate::icons::Icon::Falloff);
        chain.fixed = true;
        chain.tip = Some(
            "The falloffs that shape this operation, stacked: the bottom one starts the weight \
             and each one above blends in. Drag a falloff to reorder"
                .into(),
        );
        rows.push(chain);
        // Top to bottom as they stack: the last row is evaluated first.
        for link in op.falloffs.iter().rev() {
            let name = self
                .editor
                .scene
                .item(link.falloff)
                .filter(|i| i.is_falloff())
                .map_or_else(|| "(missing falloff)".to_owned(), |i| i.name.clone());
            let mut row = TreeRow::new(OpKey::Falloff(item, op.id, link.falloff), 2, name, 2);
            let group = self.editor.scene.falloff_group(link.falloff).is_some();
            row.icon = RowIcon::Icon(if group {
                crate::icons::Icon::TreeGroup
            } else {
                crate::icons::Icon::Falloff
            });
            let closed = &self.mesh_stack_toggled.closed_falloff_groups;
            row.disclosure = group.then(|| !closed.contains(&link.falloff));
            row.fixed = true;
            // F-8: drag within the op's Falloffs to reorder.
            row.draggable = true;
            // F-2: the row's Enable, as an op row's (UIC-01 eye).
            row.cells[0] = Cell::Toggle {
                on: link.enable,
                tip: "On or off · off skips this falloff".into(),
                dimmed: false,
            };
            row.style.dimmed = !link.enable;
            let picked = self.mesh_stack_falloff == Some((OpRef { item, op: op.id }, link.falloff))
                && self.editor.meshop_row
                    == Some(operandi_core::mesh_stack_editor::OpRow {
                        item,
                        op: Some(op.id),
                    });
            row.selected = if picked {
                tree_list::Selected::Primary
            } else {
                tree_list::Selected::No
            };
            let users = self.editor.scene.falloff_users(link.falloff).len();
            let summary = row_summary(&op.falloffs, link);
            row.tip = Some(if users > 1 {
                format!("{summary} · Shared: shapes {users} operations")
            } else {
                format!("{summary} · Its settings are on its own tab in Properties")
            });
            rows.push(row);
            let r = OpRef { item, op: op.id };
            self.falloff_group_rows(r, link.falloff, 3, rows);
        }
        let mut add = TreeRow::new(OpKey::AddFalloff(item, op.id), 2, ADD_TOOL_CHAIN, 2);
        add.style.dimmed = true;
        add.fixed = true;
        add.tip = Some(if op.falloffs.is_empty() {
            "Add a falloff: a new one fitted to this operation, or one already in the scene".into()
        } else {
            "Add another falloff on top: a new one fitted to this operation, or one already in \
             the scene"
                .into()
        });
        rows.push(add);
    }

    /// The Add Tool Chain browser while it's open; runs what was picked.
    pub(crate) fn add_falloff_browser(&mut self, ctx: &egui::Context) {
        let catalog = falloff_catalog(&self.editor.scene);
        if let Some(id) = self.show_add_browser(ctx, ADD_FALLOFF, "Add Falloff", catalog)
            && let Some(op) = self.add_falloff_target
            && let Some(edit) = picked_edit(&id, op)
        {
            if let Some(group) = self.mesh_stack_toggled.add_falloff_in_group {
                self.add_to_falloff_group(op, group, edit);
                return;
            }
            self.run(Command::MeshOpFalloff(Box::new(edit)));
            // The new falloff's tab comes up: it's the new top row.
            if let Some(f) = self
                .editor
                .scene
                .item(op.item)
                .and_then(|i| i.mesh_stack.as_ref())
                .and_then(|s| s.index_of(op.op).map(|n| &s.ops[n]))
                .and_then(|o| o.falloffs.last())
                .map(|l| l.falloff)
            {
                self.pick_op_falloff(op, f);
            }
        }
    }

    /// Opens the Add Tool Chain browser for `op` at `rect`.
    pub(crate) fn open_add_falloff(&mut self, op: OpRef, rect: egui::Rect) {
        self.add_falloff_target = Some(op);
        self.mesh_stack_toggled.add_falloff_in_group = None;
        let entry = self
            .add_browsers
            .entry(ADD_FALLOFF)
            .or_insert_with(|| (Default::default(), egui::Rect::NOTHING));
        entry.0.open = true;
        entry.1 = rect;
    }

    /// Selects op `op` with its falloff `falloff`'s tab in front.
    pub(crate) fn pick_op_falloff(&mut self, op: OpRef, falloff: u64) {
        self.run(Command::MeshOpSelect(Some(
            operandi_core::mesh_stack_editor::OpRow {
                item: op.item,
                op: Some(op.op),
            },
        )));
        self.mesh_stack_falloff = Some((op, falloff));
        self.mesh_stack_toggled.falloff_group_row = None;
        if let Some(name) = self.editor.scene.item(falloff).map(|i| i.name.clone()) {
            self.properties_tab = name;
        }
    }

    fn apply_falloff_layers(
        &mut self,
        ui: &egui::Ui,
        falloff: u64,
        previous: &operandi_core::ShapeWeights,
        layers: operandi_core::ShapeWeights,
    ) {
        use operandi_core::Falloff;
        // Record the Symmetric menu choice with the ramp it applies to.
        if let (Falloff::Linear(before), Falloff::Linear(after)) = (previous.first, layers.first)
            && before.symmetric != after.symmetric
        {
            let values = serde_json::json!(layers);
            self.execute(&format!(
                "meshop.falloffSet falloff:{falloff} layers:{{{values}}}"
            ));
            return;
        }
        // One undo step per drag (SAFE-13), as the op's own fields.
        let dragging = ui.input(|i| i.pointer.any_down());
        let gesture = match self.mesh_stack_gesture {
            Some(g) if dragging => g,
            _ => crate::colour_field::next_gesture(),
        };
        self.mesh_stack_gesture = dragging.then_some(gesture);
        let previous = self.editor.history.undo_fold.replace(gesture);
        self.run(Command::MeshOpFalloff(Box::new(FalloffEdit::Set {
            falloff,
            layers,
        })));
        self.editor.history.undo_fold = previous;
    }

    /// A falloff item's rows (its own tab, or the op's tab for it):
    /// type and values, who uses it, and for an op Remove from Tool Chain.
    pub(crate) fn falloff_item_rows(&mut self, ui: &mut egui::Ui, falloff: u64, op: Option<OpRef>) {
        use crate::form::rows;
        let scene = &self.editor.scene;
        let Some(item) = scene.item(falloff).filter(|i| i.is_falloff()).cloned() else {
            rows::note(ui, "This falloff is gone.");
            return;
        };
        let users = scene.falloff_users(falloff);
        // A new type is fitted to the op it's shown for, else its first user.
        let fit_op = op.or_else(|| users.first().copied());
        let fit = fit_op
            .and_then(|r| {
                let s = scene.item(r.item)?.mesh_stack.as_ref()?;
                Some(s.ops[s.index_of(r.op)?].kind.values())
            })
            .unwrap_or_default();
        let layers = item.falloff.as_ref().expect("checked").layers.clone();
        // F-2: this falloff's row under the op it's shown for.
        let chain: Vec<ChainLink> = op
            .and_then(|r| {
                let s = scene.item(r.item)?.mesh_stack.as_ref()?;
                Some(s.ops[s.index_of(r.op)?].falloffs.clone())
            })
            .unwrap_or_default();
        let link = chain.iter().find(|l| l.falloff == falloff).copied();
        let row_edit = op
            .zip(link)
            .and_then(|(op, link)| edit_falloff_row(ui, op, link, &chain));
        let mut next = None;
        let mut curve_edit = None;
        let mut unlink = false;
        let mut select = false;
        rows::section(ui, "Falloff", false, |ui| {
            if op.is_some() {
                rows::value(ui, "Falloff", &item.name);
            }
            // MSS-80: a group has rows, not values.
            if item.falloff.as_ref().is_some_and(|f| f.is_group()) {
                rows::note(ui, GROUP_NOTE);
            } else {
                // Each value row's key light (UIC-112): the falloff item's
                // own channels, whichever item is selected.
                let light = |channel: &str| {
                    let keys = [operandi_core::animation::ChannelKey::new(falloff, channel)];
                    if let Some(light) = self.row_light(&keys) {
                        light.apply(false);
                    }
                };
                next = falloff_layer_rows(ui, &layers, &fit, &light);
                if let Some(operandi_core::FalloffShape::Curve(curve)) = layers.first.shape() {
                    ui.push_id(falloff, |ui| {
                        curve_edit = falloff_curve_ui::edit(ui, "falloff-item-curve", curve);
                    });
                }
            }
            rows::value(
                ui,
                "Used By",
                &match users.len() {
                    0 => "No operation".to_owned(),
                    1 => "1 operation".to_owned(),
                    n => format!("{n} operations"),
                },
            );
            if op.is_some() {
                if rows::button(ui, "Remove Falloff")
                    .on_hover_text("Unlink this falloff; the falloff item stays in the scene")
                    .clicked()
                {
                    unlink = true;
                }
                if rows::button(ui, "Select Falloff Item")
                    .on_hover_text("Select the falloff item to move, turn or scale it")
                    .clicked()
                {
                    select = true;
                }
            }
            rows::note(
                ui,
                "Read in the falloff item's own space: move, rotate or scale the item to place it. \
                 Steps that move points move them by its weight; primitives are shaped through \
                 their Falloff Scale rows. Drag its points in the view while the operation is \
                 selected.",
            );
        });
        if let Some(next) = next {
            self.apply_falloff_layers(ui, falloff, &layers, next);
        }
        if let Some(edit) = curve_edit {
            self.edit_mesh_falloff_curve(ui, falloff, edit);
        }
        if let Some(edit) = row_edit {
            self.run(Command::MeshOpFalloff(Box::new(edit)));
        }
        if unlink && let Some(op) = op {
            self.run(Command::MeshOpFalloff(Box::new(FalloffEdit::Unlink {
                op,
                falloff,
            })));
            self.mesh_stack_falloff = None;
            self.properties_tab = crate::mesh_stack_ui::MESH_OP_TAB.to_owned();
        }
        if select {
            self.run(Command::SelectItem(Some(falloff)));
        }
        if let Some(op) = op {
            self.falloff_group_row_section(ui, op, falloff);
        }
    }
}
