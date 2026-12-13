use operandi_core::{Editor, Scene, command_line, persistence};
use serde_json::json;

fn biped() -> Editor {
    let mut editor = Editor::default();
    for command in ["operandi.acs.rigAdd", "operandi.acs.build"] {
        command_line::run_line(&mut editor, command)
            .expect("headless command")
            .unwrap();
    }
    editor
}

#[test]
fn standardized_copy_preserves_rig_items_and_leaves_source_unchanged() {
    let editor = biped();
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("character.opscene");
    persistence::save(&source, &editor.scene).unwrap();
    let original_bytes = std::fs::read(&source).unwrap();
    let original_scene = editor.scene.clone();
    let rig = &editor.scene.character_rigs()[0];
    let line = format!("{} rig:{}", Scene::STANDARDIZE_AUTO_RIG, rig.root);
    let path = editor
        .scene
        .standardize_auto_rig_line(Some(&source), &line)
        .unwrap();
    assert_eq!(path, dir.path().join("character_std.opscene"));
    let copy = persistence::load(&path).unwrap();
    assert!(copy.character_rigs().is_empty());
    assert!(!copy.animation.setup);
    assert!(!rig.joints.is_empty());
    assert!(!rig.controllers.is_empty());
    for item in editor.scene.items.iter() {
        if item.id == rig.guides_group || rig.guides.iter().any(|guide| guide.item == item.id) {
            assert!(copy.item(item.id).is_none());
        } else {
            assert_eq!(copy.item(item.id).unwrap().name, item.name);
        }
    }
    assert_eq!(
        copy.animation.rig.pieces,
        original_scene.animation.rig.pieces
    );
    assert_eq!(
        copy.animation.rig.ik_tasks,
        original_scene.animation.rig.ik_tasks
    );
    assert_eq!(editor.scene, original_scene);
    assert_eq!(std::fs::read(source).unwrap(), original_bytes);
}

#[test]
fn standardized_copy_can_keep_guides_and_use_a_custom_suffix() {
    let editor = biped();
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("character.opscene");
    persistence::save(&source, &editor.scene).unwrap();
    let rig = &editor.scene.character_rigs()[0];
    let args = json!({"suffix": "_portable", "delGuide": false});

    let path = editor
        .scene
        .standardize_auto_rig(Some(&source), args.as_object().unwrap())
        .unwrap();
    assert_eq!(path, dir.path().join("character_portable.opscene"));
    let copy = persistence::load(&path).unwrap();
    assert!(copy.character_rigs().is_empty());
    assert!(copy.item(rig.guides_group).is_some());
    for guide in &rig.guides {
        assert!(copy.item(guide.item).is_some());
    }
}

#[test]
fn standardize_requires_a_saved_scene() {
    let mut editor = biped();
    assert_eq!(
        command_line::run_line(&mut editor, Scene::STANDARDIZE_AUTO_RIG)
            .unwrap()
            .unwrap_err(),
        "Save the scene first"
    );
}
