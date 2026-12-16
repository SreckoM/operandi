//! UIC-160, UIC-162. Kit buttons and typed commands use the same path.
use crate::*;
use operandi_core::command_args;
use std::path::Path;

impl Operandi {
    pub(super) fn lwo_link_command(&mut self, args: &[String]) -> std::result::Result<(), String> {
        let a = command_args::bind(
            "operandi.lwoLink",
            args,
            &["action", "file", "shot", "channels", "replace"],
        )?;
        let replace = command_args::boolean("replace", a[4].unwrap_or("false"))?;
        let result = self.editor.lwo_link(
            a[0].unwrap_or("status"),
            Path::new(a[1].unwrap_or_default()),
            a[2].filter(|p| !p.is_empty()).map(Path::new),
            a[3].unwrap_or("geometry"),
            replace,
        );
        let panel = match a[0] {
            Some("create") => "create",
            Some("import" | "checkpoint" | "reconnect") => "connect",
            _ => "transfer",
        };
        let message = match &result {
            Ok(s) | Err(s) => s,
        };
        let _ = operandi_core::kit_panel::set(
            &format!("lwo_link.{panel}"),
            "status",
            &serde_json::json!(message),
        );
        self.status = result?;
        Ok(())
    }
}

#[test]
fn lwo_link_command_handles_paths_and_rejects_overwrite() {
    let _turn = crate::render_kit_tests::TABLE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let root = std::env::temp_dir().join(format!("LWO Link {}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let mut app = Operandi::empty_at(root.join("data"));
    let kit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kits/lwo_link");
    app.execute(&format!("operandi.kit.install path:{{{}}}", kit.display()));
    assert!(
        app.status.contains("Installed kit lwo_link"),
        "{}",
        app.status
    );
    app.execute("operandi.kit.enable id:lwo_link");
    app.editor.scene.new_mesh().unwrap();
    let id = app.editor.scene.selected_items()[0];
    app.editor.scene.item_mut(id).unwrap().mesh =
        operandi_core::Mesh::box_mesh(glam::DVec3::ZERO, glam::DVec3::ONE, 1)
            .unwrap()
            .into();
    let file = root.join("Two Words.lwo");
    operandi_core::kit_panel::set("lwo_link.create", "file", &serde_json::json!(file)).unwrap();
    app.press_kit_panel_button("lwo_link.create", 0);
    assert!(file.is_file(), "{}", app.status);
    app.press_kit_panel_button("lwo_link.transfer", 0);
    assert!(app.status.contains("up to date"), "{}", app.status);
    app.execute("operandi.lwoLink action:detach");
    app.execute(&format!(
        "operandi.lwoLink action:create file:{{{}}}",
        file.display()
    ));
    assert!(app.status.contains("exists"), "{}", app.status);
    app.execute("operandi.kit.disable id:lwo_link");
    std::fs::remove_dir_all(root).unwrap();
}
