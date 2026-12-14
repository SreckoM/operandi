//! A normal output's Normal Space (native v133): World, Camera, Image
//! Generation.
use operandi_core::render_outputs::{NormalSpace, OutputSettings};
use operandi_core::shader_tree::{NewLayer, OutputEffect, ShaderTreeEdit};
use operandi_core::{Command, Editor, persistence};

fn version(e: &Editor) -> u64 {
    let bytes = persistence::encode(&e.scene).unwrap();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    v["version"].as_u64().unwrap()
}

#[test]
fn normal_space_takes_version_133_only_when_set() {
    let mut e = Editor::default();
    e.dispatch(Command::ShaderTree(ShaderTreeEdit::Add {
        layer: NewLayer::RenderOutput(OutputEffect::ShadingNormal),
        selected: None,
    }))
    .unwrap();
    let id = e.scene.shader_tree.next_id - 1;
    assert!(
        version(&e) < 133,
        "World, the default, keeps the older number"
    );
    let s = OutputSettings {
        normal_space: NormalSpace::ImageGeneration,
        ..Default::default()
    };
    assert!(s.needs_v133() && !OutputSettings::default().needs_v133());
    e.scene.shader_tree.outputs.insert(id, s);
    assert_eq!(version(&e), 133);
    let back = persistence::decode(&persistence::encode(&e.scene).unwrap()).unwrap();
    let space = back.shader_tree.output_settings(id).normal_space;
    assert_eq!(space, NormalSpace::ImageGeneration);
    // Older versions refuse the file cleanly.
    let text = String::from_utf8(persistence::encode(&e.scene).unwrap()).unwrap();
    let older = text.replacen("\"version\": 133", "\"version\": 132", 1);
    assert!(persistence::decode(older.as_bytes()).is_err());
}

#[test]
fn older_settings_load_in_world_space() {
    let old: OutputSettings = serde_json::from_str("{\"gamma\": 2.0}").unwrap();
    assert_eq!(old.normal_space, NormalSpace::World);
    let labels: Vec<&str> = NormalSpace::ALL.iter().map(|n| n.label()).collect();
    assert_eq!(labels, ["World", "Camera", "Image Generation"]);
}
