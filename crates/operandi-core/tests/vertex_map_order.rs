//! Vertex map order (vertex_map_order.rs, VMO-01..05): maps keep the
//! order a file or a person gave them through moves, undo, renames,
//! deletes, saving and the FBX and LXO round trips.
use glam::{DVec2, DVec3};
use operandi_core::interchange::{self, ExportFormat};
use operandi_core::statistics::MapKind;
use operandi_core::vertex_map_order::{
    move_map, ordered, ordered_map_names, ordered_uv_maps, record_file_order,
};
use operandi_core::*;
use std::path::PathBuf;

/// A cube's corners as one UV map, offset by `shift` so maps differ.
fn uv_rows(mesh: &Mesh, shift: f64) -> Vec<Vec<Option<DVec2>>> {
    mesh.faces
        .iter()
        .enumerate()
        .map(|(f, face)| {
            (0..face.vertices.len())
                .map(|c| Some(DVec2::new(c as f64 * 0.25 + shift, f as f64 * 0.1)))
                .collect()
        })
        .collect()
}

/// A cube with UV maps Zeta, Middle and Alpha (name order: Alpha,
/// Middle, Zeta) and weight maps Zed and Ann.
fn cube() -> Mesh {
    let mut m = cube_geometry(DVec3::ZERO, DVec3::ONE).unwrap();
    m.uv_maps.clear();
    for (i, name) in ["Zeta", "Middle", "Alpha"].into_iter().enumerate() {
        let rows = uv_rows(&m, i as f64);
        m.uv_maps.insert(name.into(), rows);
    }
    for name in ["Zed", "Ann"] {
        let weights = (0..m.vertices.len() as u32).map(|v| (v, 0.5)).collect();
        m.attributes.point_weights.insert(name.into(), weights);
    }
    m
}

fn editor(mesh: Mesh) -> Editor {
    let mut e = Editor::default();
    e.scene.new_mesh().unwrap();
    e.scene.active_mut().unwrap().mesh = mesh.into();
    e.synchronize_identities().unwrap();
    e
}

fn run(e: &mut Editor, line: &str) {
    match command_line::run_line(e, line) {
        Some(Ok(_)) => {}
        Some(Err(err)) => panic!("{line}: {err}"),
        None => panic!("{line}: not a headless command"),
    }
}

fn uvs(e: &Editor) -> Vec<String> {
    ordered_uv_maps(&e.scene.active().unwrap().mesh)
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("operandi-vmo-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn maps_list_by_name_until_an_order_is_kept() {
    // VMO-01.
    let mut m = cube();
    assert_eq!(ordered_uv_maps(&m), names(&["Alpha", "Middle", "Zeta"]));
    assert_eq!(ordered(&m, MapKind::Weight), names(&["Ann", "Zed"]));
    record_file_order(&mut m, MapKind::Uv, &names(&["Zeta", "Gone", "Alpha"]));
    // Kept names first (a missing one skipped), the rest after by name.
    assert_eq!(ordered_uv_maps(&m), names(&["Zeta", "Alpha", "Middle"]));
    // Kinds keep their own orders; the list is kind by kind.
    let all = ordered_map_names(&m);
    assert_eq!(all[0], (MapKind::Weight, "Ann".into()));
    assert_eq!(all[2], (MapKind::Uv, "Zeta".into()));
}

#[test]
fn a_file_order_in_name_order_stores_nothing() {
    // VMO-02: such meshes save as they did before.
    let mut m = cube();
    record_file_order(&mut m, MapKind::Uv, &names(&["Alpha", "Middle", "Zeta"]));
    assert!(m.attributes.map_order.is_empty());
    assert!(!move_map(&mut m, MapKind::Uv, "Nope", 0));
}

#[test]
fn move_is_one_undo_step_and_rename_and_delete_keep_the_rest() {
    // VMO-03, VMO-04.
    let mut e = editor(cube());
    let undo = e.history.undo.len();
    run(
        &mut e,
        "operandi.statistics.move row:vertices.map:uv:Zeta index:0",
    );
    assert_eq!(uvs(&e), names(&["Zeta", "Alpha", "Middle"]));
    assert_eq!(e.history.undo.len(), undo + 1);
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(uvs(&e), names(&["Alpha", "Middle", "Zeta"]));
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(uvs(&e), names(&["Zeta", "Alpha", "Middle"]));
    // An index past the end means last.
    run(
        &mut e,
        "operandi.statistics.move row:vertices.map:uv:Alpha index:9",
    );
    assert_eq!(uvs(&e), names(&["Zeta", "Middle", "Alpha"]));
    // A renamed map keeps its place (it would sort first by name).
    run(
        &mut e,
        "operandi.statistics.rename row:vertices.map:uv:Alpha name:Aardvark",
    );
    assert_eq!(uvs(&e), names(&["Zeta", "Middle", "Aardvark"]));
    // The UV Maps panel's rename does the same.
    e.dispatch(Command::UvMap(uv_maps::UvMapEdit::Rename {
        from: "Middle".into(),
        to: "Abacus".into(),
    }))
    .unwrap();
    assert_eq!(uvs(&e), names(&["Zeta", "Abacus", "Aardvark"]));
    run(
        &mut e,
        "operandi.statistics.delete row:vertices.map:uv:Zeta",
    );
    assert_eq!(uvs(&e), names(&["Abacus", "Aardvark"]));
    // Weight maps move the same way.
    run(
        &mut e,
        "operandi.statistics.move row:vertices.map:weight:Zed index:0",
    );
    let mesh = &e.scene.active().unwrap().mesh;
    assert_eq!(ordered(mesh, MapKind::Weight), names(&["Zed", "Ann"]));
}

#[test]
fn moving_a_missing_map_or_to_its_own_place_is_refused() {
    let mut e = editor(cube());
    let line = "operandi.statistics.move row:vertices.map:uv:Nope index:0";
    assert!(matches!(command_line::run_line(&mut e, line), Some(Err(_))));
    // Alpha is already first: nothing changes, no undo step.
    let undo = e.history.undo.len();
    let line = "operandi.statistics.move row:vertices.map:uv:Alpha index:0";
    assert!(matches!(command_line::run_line(&mut e, line), Some(Err(_))));
    assert_eq!(e.history.undo.len(), undo);
}

#[test]
fn the_first_map_in_order_is_the_fallback_uv_map() {
    // VMO-05.
    let mut m = cube();
    assert_eq!(uv_tools::target_uv_map(&m, None), "Alpha");
    move_map(&mut m, MapKind::Uv, "Zeta", 0);
    assert_eq!(uv_tools::target_uv_map(&m, None), "Zeta");
}

#[test]
fn the_order_survives_save_and_reopen() {
    let mut e = editor(cube());
    run(
        &mut e,
        "operandi.statistics.move row:vertices.map:uv:Zeta index:0",
    );
    let path = scratch("save").join("order.opscene");
    persistence::save(&path, &e.scene).unwrap();
    let back = persistence::load(&path).unwrap();
    let mesh = &back.active().unwrap().mesh;
    assert_eq!(ordered_uv_maps(mesh), names(&["Zeta", "Alpha", "Middle"]));
}

/// Export `mesh` (alone in a scene) as `format` and import it again.
fn round_trip(mesh: Mesh, format: ExportFormat, file: &str) -> Mesh {
    let mut e = editor(mesh);
    e.scene.active_mut().unwrap().name = "Box".into();
    let path = scratch(file).join(file);
    interchange::export(&path, &e.scene, format).unwrap();
    let back = interchange::import(&path).unwrap();
    let item = back
        .scene
        .items
        .iter()
        .find(|i| !i.mesh.faces.is_empty())
        .unwrap();
    (*item.mesh).clone()
}

fn kept_cube() -> Mesh {
    let mut m = cube();
    move_map(&mut m, MapKind::Uv, "Zeta", 0);
    m
}

#[test]
fn fbx_keeps_every_uv_set_by_name_in_order() {
    // VMO-02: FBX used to read only the first UV set.
    let original = kept_cube();
    let back = round_trip(original.clone(), ExportFormat::Fbx, "order.fbx");
    assert_eq!(ordered_uv_maps(&back), names(&["Zeta", "Alpha", "Middle"]));
    for name in ["Zeta", "Alpha", "Middle"] {
        let a = back.uv_maps[name].iter().flatten();
        let b = original.uv_maps[name].iter().flatten();
        for (p, q) in a.zip(b) {
            assert!(p.unwrap().distance(q.unwrap()) < 1e-5, "{name}");
        }
    }
}

#[test]
fn lxo_keeps_uv_map_order() {
    // LXO opens as a scene, not through Import.
    let e = editor(kept_cube());
    let bytes = lxo::export::write(&e.scene, &mut Vec::new()).unwrap();
    let reopened = lxo::parse(&bytes, &mut lxo::Control::new(&mut |_| true)).unwrap();
    let item = (reopened.scene.items.iter())
        .find(|i| !i.mesh.faces.is_empty())
        .unwrap();
    let back = &item.mesh;
    let order = ordered_uv_maps(back);
    let file: Vec<&String> = order.iter().filter(|n| *n != "Texture").collect();
    assert_eq!(file, ["Zeta", "Alpha", "Middle"]);
}
