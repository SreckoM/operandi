//! `render` in the headless sidecar (render.rs): argument checks, the
//! picture it returns, and the framing view without a camera. The render
//! itself needs a build with Cycles; without one the tool says so.
use operandi_mcp::render::{framing_view, request, shrunk_png};
use operandi_mcp::{Bridge, protocol};
use serde_json::{Map, Value, json};

fn args(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap()
}

#[test]
fn render_is_no_longer_app_only() {
    assert!(!operandi_mcp::bridge::APP_TOOLS.contains(&"render"));
    assert!(operandi_mcp::bridge::APP_TOOLS.contains(&"render_status"));
}

#[test]
fn render_arguments_are_checked_like_the_apps() {
    let r = request(&args(
        json!({"path": "/tmp/a.png", "width": 64, "height": 32,
        "samples": 4, "camera": 7, "renderer": "hydra.storm", "include_image": false}),
    ))
    .unwrap();
    assert_eq!(r.path, std::path::PathBuf::from("/tmp/a.png"));
    assert_eq!(r.size, Some([64, 32]));
    assert_eq!(r.samples, Some(4));
    assert_eq!(r.camera, Some(7));
    assert_eq!(r.renderer.as_deref(), Some("hydra.storm"));
    assert_eq!(r.image, None);
    // Defaults: a new .png in the temporary folder, the picture returned.
    let d = request(&Map::new()).unwrap();
    assert!(d.path.starts_with(std::env::temp_dir()), "{:?}", d.path);
    assert_eq!(d.path.extension().unwrap(), "png");
    assert_eq!(d.image, Some(1024));
    assert_ne!(request(&Map::new()).unwrap().path, d.path);
    for (bad, says) in [
        (json!({"width": 10}), "both width and height"),
        (json!({"width": 0, "height": 5}), "whole number"),
        (json!({"path": "/tmp/a.jpg"}), ".png"),
        (json!({"wait": false}), "always waits"),
        (json!({"timeout": -1}), "timeout"),
        (json!({"max_size": 8}), "max_size"),
        (json!({"camera": "x"}), "camera"),
        (json!({"renderer": 3}), "renderer"),
        (json!({"colour": 1}), "colour"),
    ] {
        let e = request(&args(bad.clone())).unwrap_err();
        assert!(e.contains(says), "{bad}: {e}");
    }
    // wait: true and a timeout are accepted (the headless render waits).
    assert!(request(&args(json!({"wait": true, "timeout": 30}))).is_ok());
}

#[test]
fn a_build_without_cycles_says_how_to_get_one() {
    if operandi_cycles::available() {
        return;
    }
    let mut b = Bridge::new();
    let e = b.call("render", &json!({})).unwrap_err();
    assert!(
        e.contains("--features cycles") && e.contains("hydra.storm"),
        "{e}"
    );
    // Bad arguments are reported before that.
    let e = b.call("render", &json!({"width": 3})).unwrap_err();
    assert!(e.contains("both width and height"), "{e}");
    let answer = protocol::handle_line(
        &mut b,
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"render","arguments":{}}}"#,
    )
    .unwrap();
    assert_eq!(answer["result"]["isError"], true, "{answer}");
}

#[test]
fn the_returned_picture_is_shrunk_to_max_size() {
    let (w, h) = (40u32, 20u32);
    let rgba: Vec<u8> = (0..w * h)
        .flat_map(|i| [(i % 256) as u8, 10, 200, 255])
        .collect();
    let size = |png: &[u8]| {
        let decoder = png::Decoder::new(std::io::Cursor::new(png));
        let reader = decoder.read_info().unwrap();
        (reader.info().width, reader.info().height)
    };
    assert_eq!(size(&shrunk_png(&rgba, w, h, 16).unwrap()), (16, 8));
    // Never scaled up.
    assert_eq!(size(&shrunk_png(&rgba, w, h, 1024).unwrap()), (40, 20));
}

#[test]
fn without_a_camera_the_view_frames_every_mesh() {
    let mesh = operandi_cycles::RenderMesh {
        positions: vec![[-1.0, 0.0, -1.0], [3.0, 2.0, 1.0]],
        ..Default::default()
    };
    let view = framing_view(&[mesh]);
    let target = glam::DVec3::new(1.0, 1.0, 0.0);
    let to_target = (target - view.position).normalize();
    assert!(to_target.dot(view.forward) > 0.999, "{view:?}");
    // Far enough back that the whole box fits the height.
    let radius = (glam::DVec3::new(4.0, 2.0, 2.0)).length() * 0.5;
    assert!((target - view.position).length() > radius / view.half_height_tan);
    // An empty scene still gets a usable view.
    assert!(framing_view(&[]).position.is_finite());
}
