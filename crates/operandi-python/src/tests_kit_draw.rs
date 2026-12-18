//! `operandi.kit_draw` from a kit's Python: a kit item's ray marched
//! drawing (kits/kit_drawings.rs) set, changed, refused and cleared.
use super::*;

const MANIFEST: &str = r#"
[kit]
id = "toy_draw"
name = "Toy Draw"
version = "0.1.0"
api_version = 3
licence = "MIT"

[[item]]
name = "blob"
label = "Blob"
"#;

const CODE: &str = r#"import operandi
SHADER = "fn kit_map(p: vec3<f32>) -> vec4<f32> { return vec4<f32>(length(p) - kit_params[0].x, 1.0, 0.0, 0.0); }\nfn kit_dist(p: vec3<f32>) -> f32 { return kit_map(p).x; }"
def show(item, radius=0.5):
    operandi.kit_draw(int(item), SHADER, [float(radius), 0, 0, 0], ((-1, -1, -1), (1, 1, 1)), hide_box=True)
def grow(item, radius=0.8):
    operandi.kit_draw(int(item), params=[float(radius), 0, 0, 0])
def hide(item):
    operandi.kit_draw(int(item))
def odd(item):
    operandi.kit_draw(int(item), params=[1.0, 2.0])
"#;

fn call(e: &mut Editor, name: &str, item: u64) -> Vec<Outcome> {
    let mut args = serde_json::Map::new();
    args.insert("item".into(), item.to_string().into());
    kit_jobs::push(kit_jobs::command_job("toy_draw", name, name, &args));
    run_kit_jobs(e)
}

#[test]
fn a_kit_draws_its_item_changes_the_numbers_and_clears_it() {
    let _kits = KITS.lock().unwrap_or_else(|p| p.into_inner());
    let dir = std::env::temp_dir().join(format!("operandi-kit-draw-{}", std::process::id()));
    let pkg = dir.join("python").join("toy_draw");
    std::fs::create_dir_all(&pkg).unwrap();
    std::fs::write(pkg.join("__init__.py"), CODE).unwrap();
    let m = operandi_core::kits::kit_manifest::KitManifest::parse(MANIFEST).unwrap();
    let kind =
        operandi_core::kits::kit_items::KitItemKind::new("toy_draw", "Toy Draw", &m.items[0]);
    let mut e = Editor::default();
    let item = e.scene.add_kit_item(&kind).unwrap();
    let mesh = {
        e.scene.new_mesh().unwrap();
        e.scene.items.last().unwrap().id
    };
    kit_jobs::push(kit_jobs::start_job(
        "toy_draw",
        "Toy Draw",
        &dir.to_string_lossy(),
        &dir.join("python").to_string_lossy(),
    ));
    assert!(run_kit_jobs(&mut e).iter().all(|o| o.ok));
    let undo = e.history.undo.len();
    let outs = call(&mut e, "show", item);
    assert!(outs.iter().all(|o| o.ok), "{outs:?}");
    let d = e.scene.kit_drawings.get(item).expect("drawn").clone();
    assert_eq!(*d.params, vec![0.5, 0.0, 0.0, 0.0]);
    assert!(d.hide_box);
    assert_eq!(e.history.undo.len(), undo, "a drawing is no undo step");
    // New numbers keep the shader and count as a change.
    assert!(call(&mut e, "grow", item).iter().all(|o| o.ok));
    let g = e.scene.kit_drawings.get(item).unwrap();
    assert_eq!(*g.params, vec![0.8, 0.0, 0.0, 0.0]);
    assert_eq!(g.shader, d.shader);
    assert!(g.revision > d.revision);
    // Not a multiple of 4, and not a kit item: refused with a reason.
    let odd = call(&mut e, "odd", item);
    assert!(
        !odd[0].ok
            && odd[0]
                .error
                .as_deref()
                .is_some_and(|m| m.contains("multiple of 4")),
        "{odd:?}"
    );
    let not_kit = call(&mut e, "show", mesh);
    assert!(!not_kit[0].ok, "{not_kit:?}");
    // Nothing clears it.
    assert!(call(&mut e, "hide", item).iter().all(|o| o.ok));
    assert!(e.scene.kit_drawings.get(item).is_none());
    kit_jobs::push(kit_jobs::stop_job("toy_draw", "Toy Draw"));
    run_kit_jobs(&mut e);
    let _ = std::fs::remove_dir_all(&dir);
}
