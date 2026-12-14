//! Kit reach (docs/KITS.md "Kit reach"): which kinds of thing a kit can
//! add, so kits keep up with what Operandi offers.
//!
//! The list below and the doc's table must agree. Every table `kit.toml`
//! accepts must be listed as something kits can add, and every row's code
//! anchor must still exist, so the table can't quietly go stale when a
//! kit table lands or code moves. A new kind of thing (a new list of
//! tools, ops, file types, nodes ...) needs a row here and in the doc; the
//! pull request template asks for it.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Can {
    Yes,
    Planned,
    No,
}

impl Can {
    fn word(self) -> &'static str {
        match self {
            Can::Yes => "Yes",
            Can::Planned => "Planned",
            Can::No => "No",
        }
    }
}

struct Reach {
    /// The kind of thing, as the doc's first column says it.
    thing: &'static str,
    can: Can,
    /// The `kit.toml` table that adds it, as the doc writes it
    /// (`[[importer]]`), or "" when there is none.
    table: &'static str,
    /// Where the kind's list lives: a file from the repository root and a
    /// piece of text in it.
    anchor: (&'static str, &'static str),
}

const fn r(
    thing: &'static str,
    can: Can,
    table: &'static str,
    anchor: (&'static str, &'static str),
) -> Reach {
    Reach {
        thing,
        can,
        table,
        anchor,
    }
}

/// Every kind of thing, in the doc's order.
fn reach() -> Vec<Reach> {
    use Can::*;
    vec![
        r(
            "File importers",
            Yes,
            "[[importer]]",
            (
                "crates/operandi-core/src/kits/kit_import.rs",
                "pub struct KitImporter",
            ),
        ),
        r(
            "Commands made of command lines",
            Yes,
            "[[command]]",
            (
                "crates/operandi-core/src/kits/kit_commands.rs",
                "pub struct CommandDecl",
            ),
        ),
        r(
            "A Python part: commands and timers",
            Yes,
            "[python]",
            (
                "crates/operandi-core/src/kits/kit_manifest.rs",
                "pub struct PythonDecl",
            ),
        ),
        r(
            "Mesh operations",
            Yes,
            "[[meshop]]",
            (
                "crates/operandi-core/src/meshops/meshop_types.rs",
                "pub fn register(",
            ),
        ),
        r(
            "Entries in the Kits menu",
            Yes,
            "[[menu]]",
            (
                "crates/operandi-core/src/kits/kit_manifest.rs",
                "pub struct MenuDecl",
            ),
        ),
        r(
            "Panels",
            Yes,
            "[[panel]]",
            (
                "crates/operandi-core/src/kits/kit_manifest.rs",
                "pub struct PanelDecl",
            ),
        ),
        r(
            "Views",
            Yes,
            "[[view]]",
            (
                "crates/operandi-core/src/kits/kit_manifest.rs",
                "pub struct ViewDecl",
            ),
        ),
        r(
            "Outside renderers",
            Yes,
            "[[renderer]]",
            (
                "crates/operandi-core/src/kits/kit_render.rs",
                "pub struct KitRenderer",
            ),
        ),
        r(
            "Hydra render-delegate plug-ins",
            Yes,
            "[hydra]",
            (
                "crates/operandi-core/src/kits/kit_hydra.rs",
                "pub struct HydraDecl",
            ),
        ),
        r(
            "Item kinds",
            Yes,
            "[[item]]",
            (
                "crates/operandi-core/src/kits/kit_items.rs",
                "pub struct KitItemKind",
            ),
        ),
        r(
            "Shader Tree materials",
            Yes,
            "[[material]]",
            (
                "crates/operandi-core/src/kits/kit_materials.rs",
                "pub struct KitMaterialKind",
            ),
        ),
        include!("kit_reach/worker_runtime.rs"),
        include!("kit_reach/channel_driver.rs"),
        r(
            "API 4 worker callbacks",
            Planned,
            "",
            (
                "crates/operandi-core/src/kits/kit_contract.rs",
                "pub struct KitContract",
            ),
        ),
        r(
            "File exporters",
            Planned,
            "",
            (
                "crates/operandi-core/src/interchange/mod.rs",
                "pub enum ExportFormat",
            ),
        ),
        r(
            "Entries in Operandi's own menus, pies and toolbars",
            Planned,
            "",
            (
                "crates/operandi-app/src/window_layout/form/command_form.rs",
                "struct FormStore",
            ),
        ),
        r(
            "Key bindings",
            Planned,
            "",
            (
                "crates/operandi-app/src/window_layout/layout_keys.rs",
                "fn layered",
            ),
        ),
        r(
            "Preferences of its own",
            No,
            "",
            (
                "crates/operandi-app/src/settings/prefs_commands.rs",
                "static PREFS",
            ),
        ),
        r(
            "Interactive tools",
            No,
            "",
            (
                "crates/operandi-core/src/command_registry/tool_ids.rs",
                "pub const TOOL_IDS",
            ),
        ),
        r(
            "Falloff kinds",
            No,
            "",
            (
                "crates/operandi-core/src/deformers/falloff.rs",
                "pub enum Falloff ",
            ),
        ),
        r(
            "Other Shader Tree layer kinds",
            No,
            "",
            (
                "crates/operandi-core/src/materials/shader_tree/layers.rs",
                "pub enum NodeKind",
            ),
        ),
        r(
            "Paint inks",
            No,
            "",
            (
                "crates/operandi-core/src/painting/paint_inks.rs",
                "pub enum InkKind",
            ),
        ),
        r(
            "Sculpt brushes",
            No,
            "",
            (
                "crates/operandi-core/src/sculpting/sculpt.rs",
                "pub enum BrushKind",
            ),
        ),
    ]
}

/// `kit.toml` tables that describe the kit rather than add something.
const HOUSEKEEPING: &[&str] = &["kit", "permissions"];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(repo().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The doc's "Kit reach" rows: (thing, can, table).
fn doc_rows() -> Vec<(String, String, String)> {
    let doc = read("docs/KITS.md");
    let start = doc
        .find("\n## Kit reach\n")
        .expect("docs/KITS.md has a \"## Kit reach\" section");
    let section = &doc[start + 1..];
    let section = &section[..section[3..].find("\n## ").map_or(section.len(), |e| e + 3)];
    section
        .lines()
        .filter(|l| l.starts_with('|'))
        .skip(2) // header and |---|
        .map(|l| {
            let cells: Vec<String> = l
                .trim_matches('|')
                .split('|')
                .map(|c| c.trim().trim_matches('`').to_owned())
                .collect();
            assert!(cells.len() >= 3, "a Kit reach row needs 3 cells: {l}");
            (cells[0].clone(), cells[1].clone(), cells[2].clone())
        })
        .collect()
}

#[test]
fn the_doc_table_matches_the_list() {
    let want: Vec<(String, String, String)> = reach()
        .iter()
        .map(|r| {
            let table = if r.table.is_empty() { "-" } else { r.table };
            (
                r.thing.to_owned(),
                r.can.word().to_owned(),
                table.to_owned(),
            )
        })
        .collect();
    assert_eq!(
        doc_rows(),
        want,
        "docs/KITS.md \"Kit reach\" and tests/kit_reach.rs disagree: change both"
    );
}

#[test]
fn every_kit_toml_table_is_in_the_list() {
    // KitManifest denies unknown fields, so its fields are every table a
    // kit.toml may have.
    let src = read("crates/operandi-core/src/kits/kit_manifest.rs");
    let start = src.find("pub struct KitManifest {").expect("KitManifest");
    let body = &src[start..start + src[start..].find("\n}").expect("end of KitManifest")];
    let mut rename = None;
    let mut keys = BTreeSet::new();
    for line in body.lines().skip(1).map(str::trim) {
        if let Some(at) = line.find("rename = \"") {
            let rest = &line[at + 10..];
            rename = Some(rest[..rest.find('"').unwrap()].to_owned());
        } else if let Some(field) = line.strip_prefix("pub ") {
            let name = field[..field.find(':').unwrap()].to_owned();
            keys.insert(rename.take().unwrap_or(name));
        }
    }
    assert!(
        keys.contains("importer") && keys.contains("renderer"),
        "{keys:?}"
    );
    let listed: BTreeSet<String> = reach()
        .iter()
        .filter(|r| r.can == Can::Yes)
        .map(|r| r.table.trim_matches(['[', ']']).to_owned())
        .collect();
    for key in keys {
        assert!(
            HOUSEKEEPING.contains(&key.as_str()) || listed.contains(&key),
            "kit.toml has a `{key}` table, but no Yes row in tests/kit_reach.rs and \
             docs/KITS.md \"Kit reach\" names it: add the row to both"
        );
    }
}

#[test]
fn every_row_points_at_code_that_exists() {
    for r in reach() {
        let (file, text) = r.anchor;
        assert!(
            read(file).contains(text),
            "\"{}\": {file} no longer has `{text}`. Point the row at where that list lives now \
             (and check whether kits can add to it)",
            r.thing
        );
    }
}
