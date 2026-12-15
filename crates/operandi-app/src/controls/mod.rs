//! The `controls` area (docs/CODEMAP.md). Its files used to be included
//! from the crate root with `#[path]`; the root re-exports them, so
//! `crate::<module>` paths still work.

pub(crate) mod branding;
pub(crate) mod collapse_line;
pub(crate) mod colour_field;
pub(crate) mod colour_picker;
pub(crate) mod detents;
pub(crate) mod icons;
pub(crate) mod log_ring;
#[cfg(test)]
pub(crate) mod number_field_tests;
pub(crate) mod numeric_tab;
#[cfg(test)]
pub(crate) mod numeric_tab_tests;
pub(crate) mod original_compatible;
pub(crate) mod os_color;
pub(crate) mod os_mouse;
pub(crate) mod percent_snap;
pub(crate) mod popup_title;
pub(crate) mod press_hold;
pub(crate) mod range_labels;
pub(crate) mod rendered_icons;
pub(crate) mod scrub;
#[cfg(test)]
pub(crate) mod scrub_tests;
pub(crate) mod tree_list;
pub(crate) mod tree_list_keys;
#[cfg(test)]
pub(crate) mod tree_list_tests;
pub(crate) mod typography;
pub(crate) mod typography_fallback;
pub(crate) mod ui_text;
pub(crate) mod unavailable;
pub(crate) mod value_display;
