//! A visible, paired panel may look for a single publication. No worker
//! owns the app, the editor or the review. Only the Check button reviews.
use super::*;
use operandi_core::{SharedList, interchange::lw_link::sync::CheckpointNotice};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, TryRecvError, sync_channel},
};
use std::time::{Duration, Instant};

const PERIOD: Duration = Duration::from_secs(1);
const FRESH: Duration = Duration::from_millis(1500);
type Reading = Result<Option<CheckpointNotice>>;
type Input = (u64, Option<u64>, SharedList<u64>);

#[derive(Default)]
pub(super) struct PanelNotice {
    started: Option<Instant>,
    receiver: Option<Receiver<Reading>>,
    input: Option<Input>,
    frame: u64,
    displayed: Option<(Instant, String)>,
    // Pin the first publication, including both hashes, through Check.
    // A new pairing starts a new PanelNotice.
    pub(super) announced: Option<CheckpointNotice>,
}

impl PanelNotice {
    pub(super) fn hide(&mut self) {
        self.displayed = None;
        // A pending worker still occupies the slot. Discard its result.
        self.input = None;
    }

    #[cfg(test)]
    pub(super) fn message(&self) -> Option<&str> {
        self.displayed.as_ref().map(|(_, text)| text.as_str())
    }

    fn report(&mut self, response: Reading) -> Option<String> {
        match response {
            Ok(Some(note)) if self.announced.as_ref().is_none_or(|old| old == &note) => {
                let count = note.events();
                self.announced = Some(note);
                Some(format!(
                    "Layout shared a checkpoint after {count} callbacks. Click Check for Updates to review it."
                ))
            }
            Ok(None) if self.announced.is_none() => None,
            _ => Some("Observation stopped or changed. Check for Updates or use Stop Sync.".into()),
        }
    }

    fn tick(
        &mut self,
        now: Instant,
        frame: u64,
        input: Input,
        submit: impl FnOnce() -> Option<Receiver<Reading>>,
    ) -> Duration {
        if frame.saturating_sub(self.frame) > 1 || self.input.as_ref() != Some(&input) {
            self.hide();
        }
        self.frame = frame;
        if let Some(rx) = &self.receiver {
            let result = match rx.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err("Observation interrupted".into())),
            };
            if let Some(result) = result {
                self.receiver = None;
                if self.input.is_some()
                    && let Some(started) = self.started
                    && now.duration_since(started) < FRESH
                {
                    self.displayed = self.report(result).map(|text| (started, text));
                }
            }
        }
        if self
            .displayed
            .as_ref()
            .is_some_and(|(at, _)| now.duration_since(*at) >= FRESH)
        {
            self.displayed = None;
        }
        let elapsed = self.started.map_or(PERIOD, |at| now.duration_since(at));
        if self.receiver.is_none() && elapsed >= PERIOD {
            self.started = Some(now);
            self.receiver = submit();
            if self.receiver.is_some() {
                self.input = Some(input);
            } else {
                self.hide();
            }
        }
        if self.receiver.is_some() {
            if self
                .started
                .is_some_and(|at| now.duration_since(at) >= PERIOD)
            {
                PERIOD
            } else {
                Duration::from_millis(100)
            }
        } else {
            PERIOD.saturating_sub(now.duration_since(self.started.unwrap_or(now)))
        }
    }
}

// A slow filesystem must not grow a queue, even across Stop and re-pair.
fn submit(probe: impl FnOnce() -> Reading + Send + 'static) -> Option<Receiver<Reading>> {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Ordering::AcqRel) {
        return None;
    }
    let (tx, rx) = sync_channel(1);
    rayon::spawn(move || {
        let result = probe();
        BUSY.store(false, Ordering::Release);
        let _ = tx.send(result);
    });
    Some(rx)
}

impl Operandi {
    pub(crate) fn lwo_notice_ui(&mut self, ui: &mut egui::Ui, file: &str) {
        let Some(observer) = self.lwo_observer.as_mut() else {
            return;
        };
        let path = Path::new(file);
        if !ui.is_visible()
            || self.scenes.active_tab().id != observer.tab
            || observer.document != self.editor.identities.document_token()
            || !observer.pair.waiting_for(path)
        {
            observer.notice.hide();
            return;
        }
        let scene = &self.editor.scene;
        let input = (
            scene.items.stamp(),
            scene.selection.item,
            scene.selection.also.clone(),
        );
        let repaint = observer.notice.tick(
            Instant::now(),
            ui.ctx().cumulative_frame_nr(),
            input,
            || submit(observer.pair.notice_probe(&self.editor, path)?),
        );
        ui.ctx().request_repaint_after(repaint);
        if let Some((_, text)) = &observer.notice.displayed {
            crate::form::rows::note(ui, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(id: u64) -> Input {
        (11, Some(id), SharedList::default())
    }

    #[test]
    fn redraws_and_hidden_or_changed_inputs_cannot_flood_or_revive_a_reply() {
        let mut panel = PanelNotice::default();
        let start = Instant::now();
        let (tx, rx) = sync_channel(1);
        panel.tick(start, 0, input(1), || Some(rx));
        for i in 1..=10_000 {
            panel.tick(start + Duration::from_micros(i), i, input(1), || panic!());
        }
        panel.hide();
        tx.send(Err("late".into())).unwrap();
        panel.tick(start + PERIOD / 2, 10_001, input(1), || panic!());
        assert!(panel.message().is_none());
        let (tx, rx) = sync_channel(1);
        panel.tick(start + PERIOD, 10_002, input(1), || Some(rx));
        tx.send(Err("stale selection".into())).unwrap();
        panel.tick(start + PERIOD, 10_003, input(2), || panic!());
        assert!(panel.message().is_none());
        let (tx, rx) = sync_channel(1);
        panel.tick(start + PERIOD * 2, 10_004, input(2), || Some(rx));
        tx.send(Err("hidden".into())).unwrap();
        panel.tick(start + PERIOD * 2, 10_008, input(2), || panic!());
        assert!(panel.message().is_none());
    }

    #[test]
    fn a_stuck_worker_expires_the_message_and_holds_one_slot_until_completion() {
        let mut panel = PanelNotice::default();
        let now = Instant::now();
        let (tx, rx) = sync_channel(1);
        panel.tick(now, 1, input(1), || Some(rx));
        tx.send(Err("cancelled".into())).unwrap();
        panel.tick(now, 2, input(1), || panic!());
        assert!(panel.message().unwrap().contains("stopped"));
        let (tx, rx) = sync_channel(1);
        panel.tick(now + PERIOD, 3, input(1), || Some(rx));
        for frame in 4..1000 {
            panel.tick(now + PERIOD * frame as u32, frame, input(1), || panic!());
            assert!(panel.message().is_none());
        }
        tx.send(Err("expired".into())).unwrap();
        let (tx2, rx2) = sync_channel(1);
        panel.tick(now + PERIOD * 1000, 1000, input(1), || Some(rx2));
        assert!(panel.message().is_none());
        drop(panel);
        assert!(tx2.send(Ok(None)).is_err());
    }
}
