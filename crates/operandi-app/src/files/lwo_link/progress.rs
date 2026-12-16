//! UIC-85, UIC-96, UIC-225. The worker only sees a snapshot. Cancel
//! and publication contend for the same gate, so exactly one wins.
use crate::Operandi;
use crate::unavailable::Gate;
use eframe::egui::{self, Context, Id};
use operandi_core::interchange::lw_link::command::PendingBake;
use operandi_core::interchange::lw_material::Stage;
use std::sync::{Arc, Mutex, mpsc};

struct Watch(Mutex<Option<Stage>>);

impl Watch {
    fn new() -> Self {
        Self(Mutex::new(Some(Stage::Prepare)))
    }

    fn proceed(&self, stage: Stage) -> bool {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if state.is_none() {
            return false;
        }
        *state = Some(stage);
        true
    }

    fn cancel(&self) {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if *state != Some(Stage::Publish) {
            *state = None;
        }
    }

    fn stage(&self) -> Option<Stage> {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub(crate) struct BakeJob {
    watch: Arc<Watch>,
    result: mpsc::Receiver<String>,
}

impl Drop for BakeJob {
    fn drop(&mut self) {
        self.watch.cancel();
    }
}

impl BakeJob {
    pub(super) fn start(task: PendingBake) -> Result<Self, String> {
        let watch = Arc::new(Watch::new());
        let worker = watch.clone();
        let (send, result) = mpsc::channel();
        std::thread::Builder::new()
            .name("LWO material bake".into())
            .spawn(move || {
                let outcome = task.run(&mut |stage| worker.proceed(stage));
                let _ = send.send(outcome.unwrap_or_else(|e| e));
            })
            .map_err(|e| format!("Could not start material bake: {e}"))?;
        Ok(Self { watch, result })
    }
}

impl Operandi {
    pub(super) fn poll_lwo_bake(&mut self) {
        let Some(job) = &self.lwo_bake_job else {
            return;
        };
        let status = match job.result.try_recv() {
            Ok(status) => status,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => "Material bake stopped unexpectedly".into(),
        };
        self.lwo_bake_job = None;
        let _ =
            operandi_core::kit_panel::set("lwo_link.bake", "status", &serde_json::json!(status));
        self.status = status;
    }

    pub(crate) fn lwo_bake_progress(&mut self, ctx: &Context) {
        self.poll_lwo_bake();
        let Some(job) = &self.lwo_bake_job else {
            return;
        };
        let watch = job.watch.clone();
        let stage = watch.stage();
        self.modal_owned_input = true;
        self.editor_owned_input = true;
        crate::dialog_place::modal(ctx, Id::new("LWO material bake")).show(ctx, |ui| {
            ui.set_max_width(360.);
            ui.strong("Bake Material Channel");
            ui.add(egui::ProgressBar::new(0.).animate(true));
            ui.label(match stage {
                Some(Stage::Prepare) => "Preparing the selected material…",
                Some(Stage::Sample) => "Sampling the UV map…",
                Some(Stage::Pad) => "Padding UV islands…",
                Some(Stage::Encode) => "Encoding the texture…",
                Some(Stage::Publish) => "Publishing the new PNG…",
                None => "Canceling…",
            });
            let why = match stage {
                Some(Stage::Publish) => Some("The texture is being published"),
                None => Some("The bake is already stopping"),
                _ => None,
            };
            let cancel = ui
                .gated(why, egui::Button::new("Cancel"))
                .on_hover_text("Cancel (Esc)");
            if cancel.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                watch.cancel();
            }
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

#[test]
fn lwo_link_command_cancel_and_publish_cannot_both_win() {
    let first = Watch::new();
    assert!(first.proceed(Stage::Encode));
    first.cancel();
    assert!(!first.proceed(Stage::Publish));
    let second = Watch::new();
    assert!(second.proceed(Stage::Publish));
    second.cancel();
    assert_eq!(second.stage(), Some(Stage::Publish));
}
