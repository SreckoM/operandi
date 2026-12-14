//! An opt-in key log for keys that act differently on one machine than in
//! tests (Ctrl+number on the maintainer's Mac, 2026-12-14). Start the app
//! with `OPERANDI_KEY_TRACE=<file>` and every key press, the native layer's
//! digit reports and what the pie opener and the input map did with them
//! are appended to that file. Off (and free) without the variable.
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

/// The environment variable that names the log file.
const VARIABLE: &str = "OPERANDI_KEY_TRACE";

fn path() -> Option<&'static PathBuf> {
    static PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
    PATH.get_or_init(|| std::env::var_os(VARIABLE).map(PathBuf::from))
        .as_ref()
}

/// Whether the log is on.
pub fn on() -> bool {
    path().is_some()
}

/// Appends one line (built only when the log is on).
pub fn log(line: impl FnOnce() -> String) {
    let Some(path) = path() else {
        return;
    };
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "{}", line());
    }
}

/// Whether `events` hold a key press or typed text worth logging.
pub fn has_keys(events: &[eframe::egui::Event]) -> bool {
    events.iter().any(|e| {
        matches!(
            e,
            eframe::egui::Event::Key { .. } | eframe::egui::Event::Text(_)
        )
    })
}

impl crate::Operandi {
    /// Logs this frame's raw key events (as the window sent them) and the
    /// native layer's digit reports, for the viewport being read.
    pub(crate) fn trace_raw_keys(
        &self,
        ctx: &eframe::egui::Context,
        input: &eframe::egui::RawInput,
    ) {
        if !on() || !has_keys(&input.events) {
            return;
        }
        log(|| {
            let keys: Vec<String> = input
                .events
                .iter()
                .filter_map(|e| match e {
                    eframe::egui::Event::Key { .. } | eframe::egui::Event::Text(_) => {
                        Some(format!("{e:?}"))
                    }
                    _ => None,
                })
                .collect();
            let numbers: Vec<String> = self
                .native_numbers
                .iter()
                .map(|n| {
                    format!(
                        "{}{}{}",
                        n.digit,
                        if n.keypad { "k" } else { "" },
                        if n.pressed { "v" } else { "^" }
                    )
                })
                .collect();
            format!(
                "raw [{:?}] held {:?}: {} | native digits {numbers:?}",
                ctx.viewport_id(),
                input.modifiers,
                keys.join(", ")
            )
        });
    }

    /// Logs what can keep the pie opener from looking at this frame's keys.
    pub(crate) fn trace_pie_gate(&self, ctx: &eframe::egui::Context) {
        if !on() || !ctx.input(|i| has_keys(&i.events)) {
            return;
        }
        log(|| {
            format!(
                "pie gate [{:?}]: modal {} text field {} menu {} pending {} input map {} pointer down {} pie open {} mode {:?} brush {}",
                ctx.viewport_id(),
                self.has_modal(),
                self.text_editor_focused(ctx),
                crate::native_menu::tracking(),
                self.pending.is_some(),
                self.show_bindings,
                ctx.input(|i| i.pointer.any_down()),
                self.pie.is_some(),
                self.editor.scene.selection.mode,
                self.brush_active(),
            )
        });
    }

    /// Logs the pie opener's pick: the pie line and whether its key clashed.
    pub(crate) fn trace_pie_opener(&self, found: Option<(&String, bool)>) {
        log(|| format!("pie opener: {found:?}"));
    }
}
