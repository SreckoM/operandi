//! The `files` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

pub(crate) mod about;
pub(crate) mod app_environment;
pub(crate) mod background_drop;
pub(crate) mod background_import;
#[cfg(test)]
pub(crate) mod bridge_recovery_save_tests;
pub(crate) mod bug_report;
pub(crate) mod bug_report_capture;
#[cfg(test)]
pub(crate) mod cone_new_document_retention_tests;
#[cfg(test)]
pub(crate) mod drop_files_tests;
pub(crate) mod file_chooser;
#[cfg(test)]
pub(crate) mod file_chooser_tests;
pub(crate) mod file_commands;
#[cfg(test)]
pub(crate) mod file_error_tests;
pub(crate) mod image_decode;
pub(crate) mod image_viewer;
pub(crate) mod image_viewer_ui;
pub(crate) mod import;
pub(crate) mod import_into;
pub(crate) mod import_memory;
pub(crate) mod interchange_ui;
pub(crate) mod journal_gate;
#[cfg(test)]
pub(crate) mod journal_tests;
pub(crate) mod kit_import_ui;
pub(crate) mod kit_structure_ui;
pub(crate) mod lwo_link;
pub(crate) mod mdd_ui;
pub(crate) mod native_crash;
#[cfg(test)]
pub(crate) mod new_scene_empty_mesh_tests;
pub(crate) mod obj_import_dialog;
pub(crate) mod open_documents;
pub(crate) mod out_of_memory;
pub(crate) mod project_files;
pub(crate) mod project_ui;
pub(crate) mod recent_scenes;
pub(crate) mod recovery_owner;
pub(crate) mod recovery_read;
pub(crate) mod reference_ui;
pub(crate) mod report_bug_dialog;
pub(crate) mod resource_write;
pub(crate) mod scenes;
#[cfg(test)]
pub(crate) mod scenes_tests;
pub(crate) mod system_open;
pub(crate) mod update_check;
pub(crate) mod update_check_ui;
pub(crate) mod usd_import_dialog;
pub(crate) mod usd_overrides_ui;
pub(crate) mod usd_payloads_ui;
pub(crate) mod usd_variants_ui;
pub(crate) mod windows_console;
