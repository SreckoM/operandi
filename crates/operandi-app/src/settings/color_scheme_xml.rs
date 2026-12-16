//! Colour scheme files in XML, for saving and trading schemes
//! (Preferences > Display > Colors > Import… / Export…).
//!
//! Operandi's own format, version 1:
//!
//! ```xml
//! <?xml version="1.0" encoding="UTF-8"?>
//! <OperandiColorScheme version="1" name="Steel">
//!   <color id="interface.panel" value="#2e333b"/>
//! </OperandiColorScheme>
//! ```
//!
//! `id` is a colour's stable key (theme.rs `colors!`), `value` an sRGB
//! hex triple. Reading is forgiving so schemes trade across versions:
//! unknown ids (from a newer Operandi, or another app's colours mapped in
//! later) are skipped and counted, and a colour the file leaves out keeps
//! its default, so a swatch that follows another (Curves follows the wire
//! colour, Accent followers) keeps following it.
use crate::settings::color_theme::{Overrides, hex, parse_hex};
use crate::theme::{self, COLORS, ColorId};
use std::fmt::Write as _;
use std::{io, path::Path};

/// The root element's name.
const ROOT: &str = "OperandiColorScheme";
/// The version this build writes. Files with a higher version still load
/// what this build understands.
pub const VERSION: u32 = 1;

/// What one scheme file holds.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct XmlScheme {
    /// The name the file carries, if any.
    pub name: Option<String>,
    /// The colours whose id this build knows and whose value parses.
    pub colors: Overrides,
    /// `<color>` entries skipped: unknown ids or unreadable values.
    pub skipped: usize,
}

/// True when `bytes` look like XML rather than the older JSON scheme files.
pub fn looks_like_xml(bytes: &[u8]) -> bool {
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    text.iter()
        .find(|b| !b.is_ascii_whitespace())
        .is_some_and(|&b| b == b'<')
}

/// The current colours as a scheme document. A swatch that follows another
/// colour and has no override of its own is left out, so it keeps
/// following on import.
pub fn document(name: Option<&str>) -> String {
    let colors: Overrides = COLORS
        .iter()
        .filter(|e| !e.id.follows_another_by_default() || theme::override_of(e.id).is_some())
        .map(|e| (e.id, theme::color(e.id)))
        .collect();
    write_document(name, &colors)
}

/// `colors` as a scheme document, in the order of the Colors page.
pub fn write_document(name: Option<&str>, colors: &Overrides) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<!-- Operandi color scheme. Colors left out keep Operandi's defaults. -->\n");
    let _ = write!(out, "<{ROOT} version=\"{VERSION}\"");
    if let Some(name) = name {
        let _ = write!(out, " name=\"{}\"", escape(name));
    }
    out.push_str(">\n");
    for entry in COLORS {
        if let Some(color) = colors.get(&entry.id) {
            let _ = writeln!(
                out,
                "  <color id=\"{}\" value=\"{}\"/>",
                escape(entry.key),
                hex(*color)
            );
        }
    }
    let _ = writeln!(out, "</{ROOT}>");
    out
}

/// Writes the current colours to `path`.
pub fn export(path: &Path, name: Option<&str>) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension(format!("xml.tmp-{}", std::process::id()));
    crate::files::resource_write::write_bytes(path, &temp, document(name).as_bytes())
}

/// Reads a scheme document. Errors are for a file that isn't one at all.
pub fn parse(text: &str) -> Result<XmlScheme, String> {
    let doc = roxmltree::Document::parse(text).map_err(|e| format!("Invalid XML: {e}"))?;
    let root = doc.root_element();
    if root.tag_name().name() != ROOT {
        return Err(format!(
            "Not an Operandi color scheme (expected <{ROOT}>, found <{}>)",
            root.tag_name().name()
        ));
    }
    let version = root.attribute("version").unwrap_or("1");
    if version.trim().parse::<u32>().is_err() {
        return Err(format!("Unreadable scheme version \"{version}\""));
    }
    let mut scheme = XmlScheme {
        name: root.attribute("name").map(str::to_owned),
        ..Default::default()
    };
    for node in root.children().filter(|n| n.has_tag_name("color")) {
        let id = node.attribute("id").and_then(ColorId::from_key);
        let value = node.attribute("value").and_then(|v| parse_hex(v.trim()));
        match (id, value) {
            (Some(id), Some(value)) => {
                scheme.colors.insert(id, value);
            }
            _ => scheme.skipped += 1,
        }
    }
    Ok(scheme)
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;

    #[test]
    fn every_colour_round_trips_through_a_document() {
        let colors: Overrides = COLORS
            .iter()
            .enumerate()
            .map(|(i, e)| (e.id, Color32::from_rgb(i as u8, 255 - i as u8, 7)))
            .collect();
        let text = write_document(Some("Tom & \"Jerry\" <1>"), &colors);
        let scheme = parse(&text).unwrap();
        assert_eq!(scheme.name.as_deref(), Some("Tom & \"Jerry\" <1>"));
        assert_eq!(scheme.colors, colors);
        assert_eq!(scheme.skipped, 0);
        assert!(looks_like_xml(text.as_bytes()));
    }

    #[test]
    fn unknown_ids_and_bad_values_are_skipped_and_missing_ids_left_out() {
        let text = r##"<?xml version="1.0"?>
            <OperandiColorScheme version="7">
              <color id="viewport.grid" value=" #091827 "/>
              <color id="from.the.future" value="#ffffff"/>
              <color id="interface.panel" value="#+10000"/>
              <color value="#ffffff"/>
              <somethingElse id="viewport.grid" value="#000000"/>
            </OperandiColorScheme>"##;
        let scheme = parse(text).unwrap();
        assert_eq!(scheme.name, None);
        assert_eq!(
            scheme.colors,
            Overrides::from([(ColorId::Grid, Color32::from_rgb(9, 24, 39))])
        );
        assert_eq!(scheme.skipped, 3);
    }

    #[test]
    fn files_that_are_not_schemes_are_refused() {
        for bad in [
            "",
            "<OperandiColorScheme>",
            "<html><body/></html>",
            r#"<OperandiColorScheme version="new"/>"#,
        ] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
        assert!(looks_like_xml(b"\xEF\xBB\xBF  \n<x/>"));
        assert!(!looks_like_xml(br#"{"version":1}"#));
    }

    #[test]
    fn followers_without_their_own_colour_are_left_out_so_they_keep_following() {
        theme::set_overrides(&Overrides::new());
        let scheme = parse(&document(None)).unwrap();
        assert!(!scheme.colors.contains_key(&ColorId::Curve));
        assert!(scheme.colors.contains_key(&ColorId::Grid));
        let pinned = Color32::from_rgb(1, 2, 3);
        theme::set_overrides(&Overrides::from([(ColorId::Curve, pinned)]));
        let scheme = parse(&document(Some("Pinned"))).unwrap();
        assert_eq!(scheme.colors.get(&ColorId::Curve), Some(&pinned));
        theme::set_overrides(&Overrides::new());
    }
}
