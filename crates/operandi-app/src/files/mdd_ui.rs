//! File panels for attaching, locating, replacing and exporting MDD caches.
use crate::Operandi;
use crate::file_chooser::{Choose, Purpose, split};
use operandi_core::meshop_mdd::{self, CacheCoordinates, CacheSpace};
use operandi_core::{DocumentToken, command_line};
use serde_json::{Map, Value, json};
use std::path::PathBuf;

const ATTACH: &str = "operandi.mdd.attach";
const RELINK: &str = "operandi.mdd.relink";
const EXPORT: &str = "operandi.mdd.export";

pub(crate) const COMMANDS: [&str; 3] = [ATTACH, RELINK, EXPORT];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Attach {
        offset: f64,
        coords: CacheCoordinates,
    },
    Relink {
        replace: bool,
        row: u64,
    },
    Export {
        first: Option<i64>,
        last: Option<i64>,
        coords: CacheCoordinates,
    },
}

impl Action {
    fn title(self) -> &'static str {
        match self {
            Self::Attach { coords, .. } if coords.space == CacheSpace::LayoutWorld => {
                "Attach Layout World MDD Cache"
            }
            Self::Attach { .. } => "Attach MDD Point Cache",
            Self::Relink { replace: false, .. } => "Locate MDD Point Cache",
            Self::Relink { replace: true, .. } => "Replace MDD Point Cache",
            Self::Export { .. } => "Export MDD Point Cache",
        }
    }

    fn command(self, item: u64, filename: &str) -> (&'static str, Map<String, Value>) {
        let (name, args) = match self {
            Self::Attach { offset, coords } => (
                ATTACH,
                json!({
                    "filename": filename, "item": item, "offset": offset,
                    "space": coords.space, "pivot": coords.pivot,
                }),
            ),
            Self::Relink { replace, .. } => (
                RELINK,
                json!({"filename": filename, "item": item, "replace": replace}),
            ),
            Self::Export {
                first,
                last,
                coords,
            } => (
                EXPORT,
                json!({
                    "filename": filename, "item": item, "first": first, "last": last,
                    "space": coords.space, "pivot": coords.pivot,
                }),
            ),
        };
        (
            name,
            args.as_object().expect("MDD arguments are objects").clone(),
        )
    }
}

/// The panel must finish on the document and mesh that opened it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Request {
    document: DocumentToken,
    item: u64,
    action: Action,
}

impl Operandi {
    /// Route typed and bare MDD lines before the headless fallback. In the
    /// app, a line can specify options while leaving the file to a picker.
    pub(super) fn mdd_canonical(&mut self, name: &str, words: &[String]) -> bool {
        let name = match name {
            ATTACH => ATTACH,
            RELINK => RELINK,
            EXPORT => EXPORT,
            _ => return false,
        };
        if let Err(error) = self.mdd_command(name, words) {
            self.last_failure = Some(error.clone());
            self.status = error;
        }
        true
    }

    fn mdd_command(&mut self, name: &str, words: &[String]) -> Result<(), String> {
        let args = command_line::json_args(name, words)?;
        let item = args
            .get("item")
            .and_then(Value::as_u64)
            .or(self.editor.scene.selection.item)
            .ok_or("Select a mesh for MDD")?;
        let target = self
            .editor
            .scene
            .item(item)
            .filter(|i| i.is_mesh())
            .ok_or("Select a mesh for MDD")?;
        let action = match name {
            ATTACH => Action::Attach {
                coords: CacheCoordinates::from_args(&args)?,
                offset: meshop_mdd::mdd_offset(&args)?,
            },
            RELINK => Action::Relink {
                replace: args
                    .get("replace")
                    .and_then(Value::as_bool)
                    .unwrap_or_default(),
                row: meshop_mdd::playback_row(target)?.id,
            },
            EXPORT => Action::Export {
                first: args.get("first").and_then(Value::as_i64),
                last: args.get("last").and_then(Value::as_i64),
                coords: CacheCoordinates::from_args(&args)?,
            },
            _ => unreachable!("only MDD commands are registered here"),
        };
        let request = Request {
            document: self.editor.identities.document_token(),
            item,
            action,
        };
        if let Some(path) = args.get("filename").and_then(Value::as_str) {
            return self.run_mdd(request, PathBuf::from(path));
        }
        if let Some(refusal) = self.mcp_refusal("command_run", &Value::Null) {
            return Err(refusal);
        }
        let (folder, _) = split(&self.open_dialog_default());
        let name = matches!(action, Action::Export { .. }).then(|| "deformation.mdd".into());
        if !self.choose(
            Choose::MddFile {
                folder,
                title: action.title(),
                name,
            },
            Purpose::Mdd(request),
        ) {
            return Err("No MDD file panel is available. Supply filename: to the command".into());
        }
        Ok(())
    }

    fn run_mdd(&mut self, request: Request, path: PathBuf) -> Result<(), String> {
        if self.editor.identities.document_token() != request.document {
            return Err("The active scene changed while choosing an MDD file".into());
        }
        if let Some(refusal) = self.mcp_refusal("command_run", &Value::Null) {
            return Err(refusal);
        }
        if let Action::Relink { row, .. } = request.action {
            let current = self
                .editor
                .scene
                .item(request.item)
                .and_then(|item| meshop_mdd::playback_row(item).ok());
            if current.is_none_or(|op| op.id != row) {
                return Err("The MDD Playback row changed while choosing a cache".into());
            }
        }
        let filename = path
            .to_str()
            .ok_or("The MDD file path must be valid Unicode")?;
        let (command, args) = request.action.command(request.item, filename);
        operandi_core::command_exec::run(&mut self.editor, command, &args)?;
        self.clear_fields();
        self.status = match request.action {
            Action::Attach { .. } => format!("Attached MDD cache {}", path.display()),
            Action::Relink { .. } => format!("Relinked MDD cache {}", path.display()),
            Action::Export { .. } => format!("Exported MDD cache {}", path.display()),
        };
        Ok(())
    }

    pub(crate) fn mdd_file_chosen(&mut self, request: Request, mut path: PathBuf) {
        if matches!(request.action, Action::Export { .. }) && path.extension().is_none() {
            path.set_extension("mdd");
        }
        if let Err(error) = self.run_mdd(request, path) {
            self.last_failure = Some(error.clone());
            self.status = error;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file_chooser::HeldAnswer;
    use glam::DVec3;
    use operandi_core::{
        Mesh,
        interchange::mdd::{MddClip, MddWriter},
    };
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn app_with_cache() -> (Operandi, u64, PathBuf) {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let base = std::env::temp_dir().join(format!(
            "operandi-mdd-ui-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&base).unwrap();
        let mut app = Operandi::empty_at(base.join("data"));
        app.editor.scene.new_mesh().unwrap();
        let item = app.editor.scene.selection.item.unwrap();
        let mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap();
        let mut cache = MddWriter::new(&[-0.5, 1.], mesh.vertices.len()).unwrap();
        for offset in [0., 1.] {
            cache
                .push_frame(
                    mesh.vertices
                        .iter()
                        .map(|v| DVec3::new(v.x + offset, v.y, -v.z)),
                )
                .unwrap();
        }
        app.editor.scene.item_mut(item).unwrap().mesh = mesh.into();
        let path = base.join("motion reference.mdd");
        fs::write(&path, cache.finish().unwrap()).unwrap();
        (app, item, path)
    }

    fn hold(app: &mut Operandi) -> HeldAnswer {
        let answer = HeldAnswer::default();
        app.held_panel = Some(answer.clone());
        answer
    }

    fn reply(app: &mut Operandi, reply: &HeldAnswer, path: Option<PathBuf>) {
        *reply.borrow_mut() = Some(path);
        app.poll_choice(&eframe::egui::Context::default());
        assert!(app.choosing.is_none());
    }

    #[test]
    fn mdd_native_panel_cancel_attach_relink_and_bake() {
        let (mut app, item, source) = app_with_cache();
        let answer = hold(&mut app);
        let scene = app.editor.scene.clone();
        app.execute(ATTACH);
        assert!(matches!(
            app.choosing.as_ref().map(|c| &c.purpose),
            Some(Purpose::Mdd(_))
        ));
        reply(&mut app, &answer, None);
        assert_eq!(app.editor.scene, scene);

        app.execute("operandi.mdd.attach offset:0.25");
        assert!(app.choosing.is_some(), "{}", app.status);
        reply(&mut app, &answer, Some(source.clone()));
        assert!(
            app.status.starts_with("Attached MDD cache"),
            "{}",
            app.status
        );
        let row = meshop_mdd::playback_row(app.editor.scene.item(item).unwrap()).unwrap();
        assert_eq!(row.kind.values()["offsetSeconds"], 0.25);
        let row_id = row.id;
        let moved = source.with_file_name("moved.mdd");
        fs::rename(&source, &moved).unwrap();
        app.execute(RELINK);
        reply(&mut app, &answer, Some(moved));
        assert!(
            app.status.starts_with("Relinked MDD cache"),
            "{}",
            app.status
        );
        assert_eq!(
            meshop_mdd::playback_row(app.editor.scene.item(item).unwrap())
                .unwrap()
                .id,
            row_id
        );

        let destination = source.with_file_name("baked");
        app.execute("operandi.mdd.export first:-1 last:1");
        reply(&mut app, &answer, Some(destination.clone()));
        let clip =
            MddClip::from_bytes(fs::read(destination.with_extension("mdd")).unwrap()).unwrap();
        assert_eq!(clip.frame_count(), 3);
        assert!(clip.times().next().unwrap() < 0.);
        assert!(
            app.status.starts_with("Exported MDD cache"),
            "{}",
            app.status
        );
    }

    #[test]
    fn mdd_native_panel_keeps_its_mesh_and_refuses_another_document() {
        let (mut app, item, source) = app_with_cache();
        let answer = hold(&mut app);
        app.execute(ATTACH);
        app.editor.scene.new_mesh().unwrap();
        let other = app.editor.scene.selection.item.unwrap();
        assert_ne!(item, other);
        reply(&mut app, &answer, Some(source.clone()));
        assert!(app.editor.scene.item(item).unwrap().mesh_stack.is_some());
        assert!(app.editor.scene.item(other).unwrap().mesh_stack.is_none());

        app.editor.scene.selection.item = Some(item);
        app.execute(RELINK);
        app.new_scene_tab();
        let untouched = app.editor.scene.clone();
        reply(&mut app, &answer, Some(source));
        assert_eq!(app.editor.scene, untouched);
        assert!(
            app.status.contains("active scene changed"),
            "{}",
            app.status
        );
    }
    #[test]
    fn mdd_native_panel_refuses_a_replacement_of_the_same_tab() {
        let (mut app, item, source) = app_with_cache();
        let answer = hold(&mut app);
        let tab = app.scenes.active_tab().id;
        app.execute(ATTACH);
        assert!(app.choosing.is_some(), "{}", app.status);
        let before = app.editor.scene.clone();
        app.editor = operandi_core::Editor::default();
        app.editor.scene = before.clone();
        assert_eq!(app.scenes.active_tab().id, tab);
        reply(&mut app, &answer, Some(source));
        assert_eq!(app.editor.scene, before);
        assert!(app.editor.scene.item(item).unwrap().mesh_stack.is_none());
        assert!(
            app.status.contains("active scene changed"),
            "{}",
            app.status
        );
    }
}

#[cfg(test)]
#[path = "mdd_pivot_qa.rs"]
mod pivot_qa;
