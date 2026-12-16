//! Kits' own UI, described as data (KIT-4: kits describe forms, never
//! draw pixels; docs/KITS.md, `[[menu]]` and `[[panel]]`).
//!
//! - `[[menu]]` entries of the kits that are on make the Kits menu, put
//!   before Help (UIC-10: built from data like every menu). Each runs its
//!   line through `execute`, so it shows in the Command History (UIC-224).
//!   The menu is there only while a kit that is on adds entries.
//! - `[[panel]]`s are palettes (UIC-205): listed under Layout >
//!   Windows/Palettes while their kit is on, drawn with the shared form
//!   panel (UIC-100..125). A button runs its line with the panel's values
//!   for the arguments that command takes. Values live in core's
//!   `kit_panel` table (`operandi.kit.panelGet` / `panelSet`).
use crate::app_menu::{Entry, Menu, line_action};
use crate::menu_forms::Maker;
use crate::*;
use operandi_core::kit_folder::{FoundKit, KitState};
use operandi_core::kit_manifest::{
    KITS_MENU, MenuDecl, PANEL_STATUS, PanelButton, PanelField, PythonDecl,
};
use operandi_core::kit_panel::{self, KitPanel};
use serde_json::Value;
use std::collections::HashMap;

/// The Kits menu's id.
pub(crate) const KITS_MENU_ID: &str = "menu.kits";

/// A kit panel palette's hash: `kit.<kit id>.<panel id>`.
pub(crate) fn palette_hash(panel_id: &str) -> String {
    format!("kit.{panel_id}")
}

/// The kits' UI this app shows: the Kits menu's entries and the panel
/// table's revision last drawn.
#[derive(Default)]
pub(crate) struct KitUi {
    pub(crate) widgets: super::kit_widget::Host,
    pub(crate) menus: Vec<KitMenu>,
    pub(crate) panel_revision: u64,
    /// The kits whose panels this app put in the (process-wide) panel
    /// table, so it takes out only its own.
    panel_kits: std::collections::BTreeSet<String>,
    /// The panel and file value a Browse… panel is open for.
    pub(crate) browsing: Option<(String, String)>,
    /// Panels with a changed value whose `auto` buttons run when the
    /// pointer is let go.
    auto_due: std::collections::BTreeSet<String>,
}

/// The key of the Browse… button beside file value `key`.
const BROWSE: &str = "browse:";

/// One `[[menu]]` entry of a kit that is on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct KitMenu {
    pub(crate) kit: String,
    pub(crate) decl: MenuDecl,
    /// The entry runs one of its kit's `[[python.command]]`s. Worked out
    /// when the kit's manifest is read, not while the menu is drawn: the
    /// menu is built every frame.
    pub(crate) python: bool,
}

/// Whether menu line `command` runs a `[[python.command]]` that kit
/// `kit`'s manifest declares (`<kit id>.<name>`).
fn runs_kit_python(kit: &str, python: Option<&PythonDecl>, command: &str) -> bool {
    let head = command.split_whitespace().next().unwrap_or("");
    head.split_once('.').is_some_and(|(ns, name)| {
        ns == kit && python.is_some_and(|p| p.commands.iter().any(|c| c.name == name))
    })
}

/// The kits menu's tree from `entries`: submenus by name, in the order
/// the entries come (kits by folder name, then manifest order).
pub(crate) fn kits_menu(
    entries: &[KitMenu],
    item: &dyn Fn(&KitMenu, &str) -> Entry,
) -> Option<Menu> {
    if entries.is_empty() {
        return None;
    }
    let mut root = Menu {
        id: KITS_MENU_ID.into(),
        title: KITS_MENU.into(),
        entries: Vec::new(),
    };
    for e in entries {
        let parts = e.decl.segments();
        let Some((label, submenus)) = parts.split_last() else {
            continue;
        };
        let mut menu = &mut root;
        for name in submenus {
            let at = menu
                .entries
                .iter()
                .position(|x| matches!(x, Entry::Submenu(m) if m.title == *name));
            let at = at.unwrap_or_else(|| {
                menu.entries.push(Entry::Submenu(Menu {
                    id: format!("{}.{name}", menu.id),
                    title: (*name).to_owned(),
                    entries: Vec::new(),
                }));
                menu.entries.len() - 1
            });
            let Entry::Submenu(sub) = &mut menu.entries[at] else {
                unreachable!("found or made as a submenu");
            };
            menu = sub;
        }
        if e.decl.separator_before && !menu.entries.is_empty() {
            menu.entries.push(Entry::Separator);
        }
        menu.entries.push(item(e, label));
    }
    Some(root)
}

/// A panel row for field `f` at JSON value `v`.
fn field_row(f: &PanelField) -> form::Row {
    use form::{Row, Unit};
    let number = |unit| Row::number(&f.key, &f.label, unit, 0.);
    let row = match f.kind.as_str() {
        "distance" => number(Unit::Distance),
        "angle" => number(Unit::Angle),
        "percent" => number(Unit::Percent),
        "count" => number(Unit::Count).range(
            f64::from(f.min.unwrap_or(0)),
            f64::from(f.max.unwrap_or(1000)),
        ),
        "choice" => {
            let names: Vec<&str> = f.choices.iter().map(String::as_str).collect();
            Row::choice(&f.key, &f.label, &names, 0)
        }
        "check" => Row::check(&f.key, &f.label, false),
        "text" | "file" => Row::text(&f.key, &f.label, ""),
        _ => number(Unit::Scalar),
    };
    row.not_channel()
}

/// A form value from a panel's JSON value.
fn form_value(f: &PanelField, v: &Value) -> form::Value {
    match f.kind.as_str() {
        "check" => form::Value::Bool(v.as_bool().unwrap_or(false)),
        "choice" => form::Value::Choice(v.as_u64().unwrap_or(0) as usize),
        "text" | "file" => form::Value::Text(v.as_str().unwrap_or("").to_owned()),
        _ => form::Value::Number(v.as_f64().unwrap_or(0.)),
    }
}

/// A panel's JSON value from a form value.
fn json_value(f: &PanelField, v: &form::Value) -> Value {
    match (f.kind.as_str(), v) {
        (_, form::Value::Bool(b)) => Value::Bool(*b),
        (_, form::Value::Choice(i)) => serde_json::json!(i),
        (_, form::Value::Text(t)) => Value::String(t.clone()),
        ("count", form::Value::Number(x)) => serde_json::json!(x.round().max(0.) as u64),
        (_, form::Value::Number(x)) => serde_json::json!(x),
        _ => Value::Null,
    }
}

/// A built-in icon by the name the icon grid shows (its studio slug,
/// UIC-314), or by its older flat icon's name.
pub(crate) fn built_in_icon(slug: &str) -> Option<crate::icons::Icon> {
    crate::rendered_icons::RENDERED
        .iter()
        .find(|(_, s)| *s == slug)
        .map(|(icon, _)| *icon)
        .or_else(|| crate::icons::Icon::from_slug(slug))
}

/// The rows and values a kit panel shows now, top to bottom.
#[cfg(test)]
pub(crate) fn panel_form(p: &KitPanel) -> (Vec<form::Row>, form::Values) {
    let (sections, values) = panel_sections(p);
    (sections.into_iter().flat_map(|s| s.rows).collect(), values)
}

/// A kit panel's rows in its sections: the status line and the values and
/// buttons with no section first (no bar), then each named section in the
/// panel's `sections` order (or the order the kit first names them), its
/// values above its buttons (UIC-105, UIC-116).
pub(crate) fn panel_sections(p: &KitPanel) -> (Vec<form::panel::Section>, form::Values) {
    let mut plain = Vec::new();
    // A status of several lines (a compositor's layer list) shows one row
    // per line.
    if let Some(status) = &p.status {
        for (i, line) in status.lines().enumerate() {
            let text = if i == 0 {
                format!("Status: {line}")
            } else {
                line.to_owned()
            };
            plain.push(form::Row::message(&text));
        }
    }
    let mut named: Vec<(String, Vec<form::Row>)> = p
        .decl
        .sections
        .iter()
        .map(|name| (name.clone(), Vec::new()))
        .collect();
    let mut put = |section: &Option<String>, row: form::Row| match section {
        None => plain.push(row),
        Some(name) => match named.iter_mut().find(|(n, _)| n == name) {
            Some((_, rows)) => rows.push(row),
            None => named.push((name.clone(), vec![row])),
        },
    };
    for f in p.decl.fields.iter().filter(|f| !p.hidden.contains(&f.key)) {
        put(&f.section, field_row(f));
        if f.kind == "file" {
            put(
                &f.section,
                form::Row::button(&format!("{BROWSE}{}", f.key), "Browse…"),
            );
        }
    }
    for (i, b) in p.decl.buttons.iter().enumerate() {
        if b.auto {
            continue;
        }
        put(
            &b.section,
            form::Row::button(&format!("button{i}"), &b.label)
                .icon(b.icon.as_deref().and_then(built_in_icon))
                .tip(b.command.clone()),
        );
    }
    let mut sections = vec![form::panel::Section::plain(plain)];
    sections.extend(
        named
            .into_iter()
            .filter(|(_, rows)| !rows.is_empty())
            .map(|(name, rows)| form::panel::Section::new(&name, rows)),
    );
    let all: Vec<form::Row> = sections.iter().flat_map(|s| s.rows.clone()).collect();
    let mut values = form::Values::defaults(&all);
    for f in &p.decl.fields {
        if let Some(v) = p.values.get(&f.key) {
            values.set(&f.key, form_value(f, v));
        }
    }
    (sections, values)
}

/// The line a panel button runs: its own line, plus the panel's values
/// for the arguments that command takes and the line doesn't give.
pub(crate) fn button_line(p: &KitPanel, index: usize, takes: &[String]) -> Option<String> {
    let b = p.decl.buttons.get(index)?;
    let mut line = b.command.trim().to_owned();
    let given: Vec<String> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|w| w.split_once(':').map(|(k, _)| k.to_owned()))
        .collect();
    for f in &p.decl.fields {
        if !takes.contains(&f.key) || given.contains(&f.key) {
            continue;
        }
        let text = match p.values.get(&f.key) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Null) | None => String::new(),
            Some(v) => v.to_string(),
        };
        line.push_str(&format!(" {}:{{{text}}}", f.key));
    }
    Some(line)
}

impl Operandi {
    /// The kits that are on: their menu entries and panels, after the Kits
    /// folder was read (KIT-4).
    pub(crate) fn sync_kit_ui(&mut self, found: &[FoundKit], state: &KitState) {
        let mut menus = Vec::new();
        let mut on = std::collections::BTreeSet::new();
        for kit in found {
            let Ok(m) = &kit.manifest else {
                continue;
            };
            if !state.enabled.contains(&m.kit.id) {
                continue;
            }
            on.insert(m.kit.id.clone());
            menus.extend(m.menus.iter().map(|d| KitMenu {
                kit: m.kit.id.clone(),
                decl: d.clone(),
                python: runs_kit_python(&m.kit.id, m.python.as_ref(), &d.command),
            }));
            // Button icons as files on this computer (the manifest holds
            // them relative to the kit folder).
            let panels = m.panels.clone();
            let mut views = m.views.clone();
            for v in &mut views {
                resolve_icons(&kit.dir, &mut v.buttons);
            }
            kit_panel::set_kit_panels(&m.kit.id, &m.kit.name, &panels);
            kit_panel::set_kit_views(&m.kit.id, &m.kit.name, &views);
        }
        for kit in self.kit_ui.panel_kits.difference(&on) {
            kit_panel::forget_kit(kit);
            kit_panel::forget_kit_views(kit);
            self.kit_ui
                .auto_due
                .retain(|panel| !panel.split_once('.').is_some_and(|(owner, _)| owner == kit));
        }
        self.kit_ui.panel_kits = on;
        self.kit_ui.menus = menus;
        self.sync_kit_palettes();
        self.kit_manager.stale();
    }

    /// The palettes of kit panels match the panels shown: new ones are
    /// listed, those of kits that went off close and leave the list.
    pub(crate) fn sync_kit_palettes(&mut self) {
        // Only this app's kits: the table is one per process (tests run
        // several apps at once).
        let panels: Vec<KitPanel> = kit_panel::panels()
            .into_iter()
            .filter(|p| {
                self.kit_ui.panel_kits.contains(&p.kit)
                    || self.kit_pythons.workers.has_widget(&p.kit)
            })
            .collect();
        let wanted: Vec<crate::palettes::Palette> = panels
            .iter()
            .map(|p| crate::palettes::Palette {
                hash: palette_hash(&p.id()),
                name: p.decl.label.clone(),
                order: 100,
                size: [320., 360.],
                content: crate::palettes::Content::KitPanel(p.id()),
            })
            .collect();
        let gone: Vec<String> = self
            .palettes
            .list
            .iter()
            .filter(|p| matches!(p.content, crate::palettes::Content::KitPanel(_)))
            .filter(|p| !wanted.iter().any(|w| w.hash == p.hash))
            .map(|p| p.hash.clone())
            .collect();
        for hash in &gone {
            self.palettes.open.remove(hash);
        }
        self.palettes
            .list
            .retain(|p| !matches!(p.content, crate::palettes::Content::KitPanel(_)));
        self.palettes.list.extend(wanted);
        self.palettes
            .list
            .sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.name.cmp(&b.name)));
    }

    /// Adds the Kits menu before Help when kits that are on add entries.
    pub(crate) fn kit_menus(&self, menus: &mut Vec<Menu>, item: Maker<'_>) {
        let make = |e: &KitMenu, label: &str| {
            // Kit commands are in the app's registry while their kit is on
            // (kit_command_run.rs), so one answer covers both kinds. A
            // `[[python.command]]` runs only while the kit's Python does.
            let line = e.decl.command.trim();
            let why = if e.python {
                (!self.kit_pythons.running.contains_key(&e.kit)).then(|| {
                    format!(
                        "Kit {} isn't running (its Python part hasn't started)",
                        e.kit
                    )
                })
            } else {
                match self.line_state(line) {
                    Some(s) => s.unavailable,
                    None => Some(format!("{line} isn't a command")),
                }
            };
            item(
                line_action(line),
                label.to_owned(),
                why,
                false,
                String::new(),
            )
        };
        if let Some(menu) = kits_menu(&self.kit_ui.menus, &make) {
            let at = menus
                .iter()
                .position(|m| m.id == "menu.help")
                .unwrap_or(menus.len());
            menus.insert(at, menu);
        }
    }

    /// A kit panel's window contents.
    pub(crate) fn kit_panel_ui(&mut self, ui: &mut egui::Ui, panel_id: &str) {
        let Some(p) = kit_panel::panel(panel_id) else {
            crate::form::rows::note(ui, "This kit is off.");
            return;
        };
        if kit_panel::revision() != self.kit_ui.panel_revision {
            // The kit set a value: show it without waiting for the pointer.
            self.kit_ui.panel_revision = kit_panel::revision();
            ui.ctx().request_repaint();
        }
        if panel_id == "lwo_link.sync" {
            self.lwo_notice_ui(
                ui,
                p.values.get("file").and_then(Value::as_str).unwrap_or(""),
            );
        }
        self.kit_widget_ui(ui, super::kit_widget::Surface::Panel, panel_id);
        let (sections, mut values) = panel_sections(&p);
        let tabs = vec![form::panel::Tab::new(&p.decl.label, sections)];
        // Folded sections stay folded across restarts (UIC-106).
        let memory_key = format!("Kit Panel: {panel_id}");
        let mut state = self.dialog_memory.panel(&memory_key);
        let changes = form::panel::show(
            ui,
            panel_id,
            &tabs,
            &mut state,
            &mut values,
            &Default::default(),
        );
        self.text_editors.extend(changes.text_ids.iter().copied());
        if changes.state {
            self.dialog_memory.set_panel(&memory_key, state);
            if let Err(error) = self
                .dialog_memory
                .save(&self.environment.paths().dialog_values())
            {
                self.status = format!("Could not keep the panel's folds: {error}");
            }
        }
        for img in &p.decl.images {
            panel_image(ui, img);
        }
        for key in changes.keys {
            if let Some(i) = key.strip_prefix("button").and_then(|i| i.parse().ok()) {
                self.press_kit_panel_button(panel_id, i);
            } else if let Some(field) = key.strip_prefix(BROWSE) {
                self.browse_kit_panel_file(&p, field);
            } else if let Some(f) = p.decl.fields.iter().find(|f| f.key == key)
                && let Some(v) = values.get(&key)
            {
                match kit_panel::set(panel_id, &key, &json_value(f, v)) {
                    Err(e) => self.status = e,
                    Ok(()) if p.decl.buttons.iter().any(|button| button.auto) => {
                        self.kit_ui.auto_due.insert(panel_id.to_owned());
                    }
                    Ok(()) => {}
                }
            }
        }
        if !ui.input(|i| i.pointer.any_down()) && self.kit_ui.auto_due.remove(panel_id) {
            self.apply_kit_panel(&p, panel_id);
        }
    }

    fn apply_kit_panel(&mut self, panel: &KitPanel, panel_id: &str) {
        for (i, button) in panel.decl.buttons.iter().enumerate() {
            if button.auto {
                self.press_kit_panel_button(panel_id, i);
            }
        }
    }

    /// Panel button `index` of `panel_id` runs its line.
    pub(crate) fn press_kit_panel_button(&mut self, panel_id: &str, index: usize) {
        let Some(p) = kit_panel::panel(panel_id) else {
            return;
        };
        let head = p
            .decl
            .buttons
            .get(index)
            .and_then(|b| b.command.split_whitespace().next())
            .unwrap_or("")
            .to_owned();
        // The arguments it takes: a kit `[[command]]`'s `[[command.arg]]`s,
        // a `[[python.command]]`'s `args`, else the Operandi command's own.
        let python_args = head.split_once('.').and_then(|(ns, name)| {
            self.kit_pythons
                .running
                .get(ns)
                .and_then(|k| k.commands.iter().find(|c| c.name == name))
                .map(|c| c.args.clone())
        });
        let takes: Vec<String> = match self
            .kits
            .commands
            .iter()
            .find(|c| c.decl.name.eq_ignore_ascii_case(&head))
        {
            Some(c) => c.decl.args.iter().map(|a| a.name.clone()).collect(),
            None => python_args.unwrap_or_else(|| {
                operandi_core::command_registry::find(&head)
                    .map(|e| e.args.iter().map(|a| a.name.to_owned()).collect())
                    .unwrap_or_default()
            }),
        };
        if let Some(line) = button_line(&p, index, &takes) {
            self.execute(&line);
        }
    }

    /// Browse… beside file value `key` of panel `p`: a file panel that
    /// starts where the value points.
    pub(crate) fn browse_kit_panel_file(&mut self, p: &KitPanel, key: &str) {
        let Some(f) = p.decl.fields.iter().find(|f| f.key == key) else {
            return;
        };
        let current = p.values.get(key).and_then(Value::as_str).unwrap_or("");
        // A kit's default may start at the home folder ("~/Documents/…").
        let current = match (current.strip_prefix("~/"), crate::backdrop_ui::dirs_home()) {
            (Some(rest), Some(home)) => home.join(rest).to_string_lossy().into_owned(),
            _ => current.to_owned(),
        };
        let (folder, name) = crate::file_chooser::split(&current);
        let folder = Some(folder)
            .filter(|f| f.is_dir())
            .or_else(crate::backdrop_ui::dirs_home)
            .unwrap_or_default();
        let request = crate::file_chooser::Choose::KitFile {
            folder,
            name,
            title: f.label.clone(),
            extensions: f.extensions.clone(),
            save: f.save,
            pick_folder: f.folder,
        };
        self.kit_ui.browsing = Some((p.id(), key.to_owned()));
        if !self.choose(request, crate::file_chooser::Purpose::KitPanelFile) {
            self.kit_ui.browsing = None;
            self.status = format!("No file panel here: type the path into {}", f.label);
        }
    }

    /// The path chosen with Browse… goes into its file value.
    pub(crate) fn kit_panel_file_chosen(&mut self, path: &std::path::Path) {
        let Some((panel, key)) = self.kit_ui.browsing.take() else {
            return;
        };
        let text = Value::String(path.to_string_lossy().into_owned());
        if kit_panel::get(&panel, &key)
            .as_ref()
            .is_ok_and(|value| *value == text)
        {
            return;
        }
        match kit_panel::set(&panel, &key, &text) {
            Err(e) => self.status = e,
            Ok(()) => {
                if let Some(snapshot) = kit_panel::panel(&panel) {
                    self.kit_ui.auto_due.remove(&panel);
                    self.apply_kit_panel(&snapshot, &panel);
                }
            }
        }
    }

    /// `operandi.kit.panelSet panel: key: value:`.
    pub(crate) fn kit_panel_set(&mut self, panel: &str, key: &str, value: &str) -> Result<String> {
        kit_panel::set(panel, key, &Value::String(value.to_owned()))?;
        if key == PANEL_STATUS {
            Ok(value.to_owned())
        } else {
            Ok(format!("{panel} {key} = {value}"))
        }
    }
}

/// How often a shown panel picture looks at its file again: a renderer's
/// live picture changes several times a second while something is dragged
/// (Leo, 2026-12-10: 300 ms made the Octane view jerky); a look is one
/// file stat.
pub(crate) const IMAGE_CHECK: std::time::Duration = std::time::Duration::from_millis(100);

/// A panel picture as last loaded: the file's modification time and its
/// texture (`None` while the file is missing or unreadable).
struct LoadedImage {
    modified: Option<std::time::SystemTime>,
    checked: std::time::Instant,
    texture: Option<egui::TextureHandle>,
    problem: Option<String>,
}

thread_local! {
    static PANEL_IMAGES: std::cell::RefCell<std::collections::HashMap<std::path::PathBuf, LoadedImage>> =
        Default::default();
}

fn load_picture(ctx: &egui::Context, path: &std::path::Path) -> Result<egui::TextureHandle> {
    let picture = image::open(path)
        .map_err(|e| format!("Can't read {}: {e}", path.display()))?
        .to_rgba8();
    // Over the graphics card's biggest texture it would take the app down
    // (#239): scale it down to fit, keeping its shape.
    let max_side = ctx.input(|i| i.max_texture_side);
    let picture = crate::kits::kit_picture::fit_texture_limit(picture, max_side);
    let size = [picture.width() as usize, picture.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, picture.as_raw());
    Ok(ctx.load_texture(
        format!("kit-panel-image:{}", path.display()),
        color,
        egui::TextureOptions::LINEAR,
    ))
}

/// A `[[panel.image]]`: the file's picture, as wide as the panel, loaded
/// again whenever the file changes (a renderer writing its frame).
pub(crate) fn panel_image(ui: &mut egui::Ui, img: &operandi_core::kit_manifest::PanelImage) {
    if let Some(label) = &img.label {
        crate::form::rows::note(ui, label);
    }
    let Some(path) = operandi_core::kit_manifest::expand_folder(&img.path) else {
        crate::form::rows::note(ui, &format!("{} isn't a folder on this computer", img.path));
        return;
    };
    let (texture, problem) = picture(ui.ctx(), &path);
    match texture {
        Some(t) => {
            let [w, h] = t.size();
            let width = ui.available_width().max(16.0);
            let height = width * h as f32 / (w.max(1) as f32);
            ui.add(egui::Image::new((t.id(), egui::vec2(width, height))));
        }
        None => crate::form::rows::note(
            ui,
            problem
                .as_deref()
                .unwrap_or("No picture yet (the file isn't there)."),
        ),
    }
}

/// The picture in `path` as a texture, loaded again when the file changed
/// (looked at every [`IMAGE_CHECK`]; asks for a repaint then). `None` while
/// the file is missing; the problem when it can't be read (a file being
/// written keeps the last picture).
pub(crate) fn picture(
    ctx: &egui::Context,
    path: &std::path::Path,
) -> (Option<egui::TextureHandle>, Option<String>) {
    ctx.request_repaint_after(IMAGE_CHECK);
    let pass = ctx.cumulative_pass_nr();
    crate::kits::kit_picture::settle(pass);
    PANEL_IMAGES.with(|cell| {
        let mut images = cell.borrow_mut();
        let entry = images
            .entry(path.to_path_buf())
            .or_insert_with(|| LoadedImage {
                modified: None,
                checked: std::time::Instant::now() - IMAGE_CHECK,
                texture: None,
                problem: None,
            });
        if entry.checked.elapsed() >= IMAGE_CHECK {
            entry.checked = std::time::Instant::now();
            let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
            if modified.is_none() {
                entry.texture = None;
                entry.modified = None;
                entry.problem = None;
            } else if let Some(why) = crate::kits::kit_picture::blocked(path, modified) {
                // It took the app down last time (#239): wait for a new file.
                entry.texture = None;
                entry.problem = Some(why);
            } else if modified != entry.modified {
                entry.modified = modified;
                crate::kits::kit_picture::loading(path, modified, pass);
                match load_picture(ctx, path) {
                    Ok(t) => {
                        entry.texture = Some(t);
                        entry.problem = None;
                    }
                    Err(e) => {
                        entry.modified = None;
                        entry.problem = Some(e);
                    }
                }
            }
        }
        (entry.texture.clone(), entry.problem.clone())
    })
}

/// The size of the picture last loaded from `path` (tests).
#[cfg(test)]
pub(crate) fn panel_image_size(path: &std::path::Path) -> Option<[usize; 2]> {
    PANEL_IMAGES.with(|cell| {
        cell.borrow()
            .get(path)
            .and_then(|e| e.texture.as_ref())
            .map(|t| t.size())
    })
}

/// The kit folder's icon paths of `buttons` as absolute paths.
pub(crate) fn resolve_icons(dir: &std::path::Path, buttons: &mut [PanelButton]) {
    for b in buttons {
        if let Some(icon) = &b.icon {
            b.icon = Some(dir.join(icon).to_string_lossy().into_owned());
        }
    }
}

thread_local! {
    static ICONS: std::cell::RefCell<HashMap<String, Option<egui::TextureHandle>>> =
        std::cell::RefCell::default();
}

/// A kit button's icon (an absolute `.svg` or `.png` path), drawn once.
pub(crate) fn kit_icon(ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
    ICONS.with(|cell| {
        cell.borrow_mut()
            .entry(path.to_owned())
            .or_insert_with(|| {
                let picture = crate::workbench::custom_icon_picture(std::path::Path::new(path))?;
                Some(ctx.load_texture(
                    format!("kit-icon:{path}"),
                    picture,
                    egui::TextureOptions::LINEAR,
                ))
            })
            .clone()
    })
}

/// A kit button: its icon and label (or with `icon_only`, the icon with
/// the label as tooltip); `selected` draws it pressed.
pub(crate) fn kit_button(
    ui: &mut egui::Ui,
    b: &PanelButton,
    icon_only: bool,
    selected: bool,
) -> egui::Response {
    let icon = b.icon.as_deref().and_then(|p| kit_icon(ui.ctx(), p));
    match icon {
        Some(tex) => {
            let image = egui::Image::new(egui::load::SizedTexture::new(
                tex.id(),
                egui::vec2(18., 18.),
            ));
            let button = if icon_only {
                egui::Button::image(image)
            } else {
                egui::Button::image_and_text(image, &b.label)
            };
            let r = ui.add(button.selected(selected));
            if icon_only {
                r.on_hover_text(&b.label)
            } else {
                r.on_hover_text(&b.command)
            }
        }
        None => ui
            .add(egui::Button::new(&b.label).selected(selected))
            .on_hover_text(&b.command),
    }
}
