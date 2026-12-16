# `files/`: open, save, import, scenes and reports (app)

Everything that touches files from the app: File menu commands, native
file panels, import and export dialogs (interchange, USD, kit importers),
several open scenes, projects, recent scenes, crash recovery, the update
check, the Image Viewer (the Render window's history) and bug, idea and
crash reports.

## Start here

- `file_commands.rs`: `scene.*` File commands (New, Save, Save As,
  Export, Close, Import).
- `lwo_link.rs` routes kit and typed commands through the core
  `interchange::lw_link::command::Invocation` and reports status to
  the matching link, source material or texture bake panel.
  `lwo_link/progress.rs` runs a background bake on an immutable
  snapshot. Cancel and final publication share one lock.
  `lwo_link/shot.rs` binds a one-use shot review to its original tab.
  Recheck the chosen shot after editing, changing owners or reopening.
- `scenes.rs`: several open scenes as root rows of the Items list.
- `import.rs`, `import_into.rs`, `interchange_ui.rs`,
  `usd_import_dialog.rs`, `kit_import_ui.rs`, `kit_structure_ui.rs`:
  importing. Loading happens away from the `Editor`; only
  `commit_import` publishes the result.
- `file_chooser.rs`: native Open/Save panels (through `rfd`).
- `open_documents.rs`: files the OS asks us to open (double-click, Dock).
- `project_ui.rs`, `project_files.rs`: projects in the app.
- `image_viewer.rs`, `image_viewer_ui.rs`: the Image Viewer.
- `bug_report.rs`, `bug_report_capture.rs`, `report_bug_dialog.rs`:
  reports. Everything is user-initiated; the app never sends anything by
  itself.
- `system_open.rs`: opens a link or file with the default app. Use it
  rather than `cmd /C start`, which breaks links with `&` on Windows.
- `update_check.rs` (+ `_ui.rs`): notify-only update check.
- `app_environment.rs`: launch inputs and paths (data folder, dev data).
- `recent_scenes.rs`, `image_decode.rs`, `resource_write.rs`, `about.rs`.

## Testing

`scenes_tests.rs`, `file_chooser_tests.rs`, `file_error_tests.rs`,
`drop_files_tests.rs`, `import_transaction_tests.rs`, `journal_tests.rs`,
`bridge_recovery_save_tests.rs`.

## Gotchas

- Every file write goes through the safe writer in
  [`operandi-files`](../../../operandi-files/README.md) (temp file, sync,
  rename).
- A failed Save or Open is loud: a dialog with the reason, and the scene
  stays dirty.
- The crash-recovery journal forces each write to disk, so it must not
  write every frame (`journal_tests.rs`).
- Never run tests or QA builds over a real user data folder; use
  `OPERANDI_DEV_DATA`.
