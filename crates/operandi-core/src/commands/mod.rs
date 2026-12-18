//! The `commands` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

pub(crate) mod block_file;
pub mod clipboard;
pub mod command_args;
pub mod command_exec;
pub mod command_line;
pub mod command_names;
pub mod command_record;
pub mod command_runtime;
pub(crate) mod document_state;
pub(crate) mod history_completion;
pub(crate) mod history_policy;
pub(crate) mod history_settings;
pub mod journal_parts;
pub(crate) mod kit_plan_command;
pub mod persistence;
pub(crate) mod select_item_mode;
pub(crate) mod session_ownership;
pub(crate) mod tool_ready;
pub(crate) mod undo_history;
pub(crate) mod undo_memory;
pub mod user_defaults;
