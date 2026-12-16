//! UIC-96, UIC-160, UIC-162. An explicit selection and a single-use,
//! tab-bound review serve both typed commands and the optional kit.
use super::*;
use operandi_core::interchange::{lw_link::command::ShotAction, lws::ShotReview};

const PANEL: &str = "lwo_link.shot";

#[cfg(test)]
mod tests;

pub(crate) struct ReviewedShot {
    tab: u64,
    review: ShotReview,
}

impl Operandi {
    pub(super) fn lwo_shot_command(&mut self, request: &Invocation<'_>) -> Result<String> {
        let previous = self.lwo_shot.take();
        let tab = self.scenes.active_tab().id;
        let (path, action) = request.shot()?;
        // Never reuse choices across reviews, including after a failed
        // source read, selection change, ownership edit or conflict.
        for field in ["send", "receive", "channels"] {
            let _ = operandi_core::kit_panel::set(PANEL, field, &serde_json::json!(""));
        }
        if matches!(action, ShotAction::Check) {
            let review = ShotReview::check(&self.editor, path)?;
            let summary = review.summary();
            self.lwo_shot = Some(Box::new(ReviewedShot { tab, review }));
            return Ok(summary);
        }
        let previous = previous
            .filter(|s| s.tab == tab)
            .ok_or("Check Shot Changes in this scene first")?;
        match action {
            ShotAction::Transfer {
                send,
                receive,
                resolve,
            } => previous
                .review
                .apply(&mut self.editor, path, send, receive, resolve),
            ShotAction::Assign { channels, owner } => {
                previous
                    .review
                    .assign(&mut self.editor, path, channels, owner)
            }
            ShotAction::Check => unreachable!(),
        }
    }
}
