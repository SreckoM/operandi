//! Stage a Layout 2025 shot without reserializing its animation, rig or
//! plug-in state. Only replace the filename spans of top-level object loads.
//! The caller writes the copy next to the original to preserve relative paths.
use crate::Result;
use std::collections::BTreeSet;
use std::ops::Range;
use std::path::{Component, Path, PathBuf};

#[cfg(test)]
mod tests;

const MALFORMED: &str = "Expected a saved Layout 2025 scene with explicit object IDs";
// LAYR uses zero-based u16 indices, while LoadObjectLayer starts at one.
const MAX_LAYER: u32 = u16::MAX as u32 + 1;
const BAD_PATH: &str = "Unsafe or ambiguous object path in Layout scene";

struct Reference {
    key: String,
    span: Range<usize>,
    path: PathBuf,
    mac: bool,
}

pub(super) fn targets(scene: &[u8], old: &Path, scene_dir: &Path) -> Result<Vec<String>> {
    let selected = select(scene, old, scene_dir, None)?;
    let mut keys: Vec<_> = selected.into_iter().map(|r| r.key).collect();
    keys.sort();
    Ok(keys)
}

pub(super) fn stage(scene: &[u8], old: &Path, new: &Path, scene_dir: &Path) -> Result<Vec<u8>> {
    let name = absolute_object(new)?.replace('\\', "/");
    let selected = select(scene, old, scene_dir, Some(new))?;
    let mut out = Vec::with_capacity(scene.len());
    let mut start = 0;
    for reference in selected {
        out.extend_from_slice(&scene[start..reference.span.start]);
        if reference.mac && name.starts_with('/') {
            out.push(b':');
            out.extend_from_slice(&name.as_bytes()[1..]);
        } else {
            out.extend_from_slice(name.as_bytes());
        }
        start = reference.span.end;
    }
    out.extend_from_slice(&scene[start..]);
    Ok(out)
}

fn absolute_object(path: &Path) -> Result<&str> {
    let name = path.to_str().ok_or(BAD_PATH)?;
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("lwo"))
        || path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
        || !safe(name)
    {
        return Err(BAD_PATH.into());
    }
    Ok(name)
}

fn safe(name: &str) -> bool {
    let suffix = if cfg!(windows) && name.as_bytes().get(1) == Some(&b':') {
        &name[2..]
    } else {
        name
    };
    !name.is_empty()
        && name.trim() == name
        && !name.starts_with("//")
        && !name.starts_with("\\\\")
        && (cfg!(windows) || !name.contains('\\'))
        && !suffix.contains(['"', ':'])
        && !name.chars().any(char::is_control)
}

fn same(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(x),Ok(y)) if x == y)
}

fn select(scene: &[u8], old: &Path, dir: &Path, new: Option<&Path>) -> Result<Vec<Reference>> {
    absolute_object(old)?;
    if !old.is_file() || !dir.is_absolute() || !dir.is_dir() {
        return Err("Missing linked Layout object or scene directory".into());
    }
    // Only LF and CRLF are recognized. Embedded terminators can hide
    // another load or give Layout a different name from the one checked.
    if scene.contains(&0) || scene.windows(2).any(|w| w[0] == b'\r' && w[1] != b'\n') {
        return Err(MALFORMED.into());
    }
    let mut lines = scene.split_inclusive(|&c| c == b'\n');
    for header in [b"LWSC".as_slice(), b"8"] {
        if lines.next().map(<[u8]>::trim_ascii) != Some(header) {
            return Err(MALFORMED.into());
        }
    }
    let mut scope = Scope::default();
    let mut ids = BTreeSet::new();
    let mut selected = Vec::new();
    for line in lines {
        let text = line.trim_ascii();
        let mut rest = text;
        let command = token(&mut rest);
        if !scope.top_level(command)? {
            continue;
        }
        match command {
            b"AddNullObject" => {
                item_id(&mut rest, &mut ids)?;
            }
            b"LoadObjectLayer" => {
                let layer = std::str::from_utf8(token(&mut rest))
                    .ok()
                    .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
                    .and_then(|s| s.parse::<u32>().ok())
                    .filter(|&n| (1..=MAX_LAYER).contains(&n))
                    .ok_or(MALFORMED)?;
                let id = item_id(&mut rest, &mut ids)?;
                let reference = reference(scene, dir, rest, format!("{id:08x}:{layer}"))?;
                if new.is_some_and(|path| same(path, &reference.path)) {
                    return Err("Layout already references the proposed destination".into());
                }
                if same(old, &reference.path) {
                    selected.push(reference);
                }
            }
            other if other.starts_with(b"LoadObject") => return Err(MALFORMED.into()),
            _ => {}
        }
    }
    if scope.plugin || scope.depth != 0 {
        return Err(MALFORMED.into());
    }
    if selected.is_empty() {
        return Err("Layout scene does not reference this object".into());
    }
    Ok(selected)
}

fn token<'a>(rest: &mut &'a [u8]) -> &'a [u8] {
    let end = rest
        .iter()
        .position(u8::is_ascii_whitespace)
        .unwrap_or(rest.len());
    let (first, tail) = rest.split_at(end);
    *rest = tail.trim_ascii_start();
    first
}

fn item_id(rest: &mut &[u8], ids: &mut BTreeSet<u32>) -> Result<u32> {
    let id = std::str::from_utf8(token(rest))
        .ok()
        .filter(|s| s.len() == 8 && s.starts_with('1'))
        .and_then(|s| u32::from_str_radix(s, 16).ok())
        .ok_or(MALFORMED)?;
    if !ids.insert(id) {
        return Err("Duplicate Layout object ID".into());
    }
    Ok(id)
}

fn reference(scene: &[u8], dir: &Path, rest: &[u8], key: String) -> Result<Reference> {
    let raw = std::str::from_utf8(rest).map_err(|_| BAD_PATH)?;
    let raw = raw
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(raw);
    let start = raw.as_ptr() as usize - scene.as_ptr() as usize;
    let path = resolve_object_path(dir, raw)?;
    Ok(Reference {
        key,
        span: start..start + raw.len(),
        path,
        mac: raw.starts_with(':'),
    })
}

/// Shared by staging and read-only Layout checkpoint imports. A missing
/// reference must never silently bind to a file with the same basename.
pub(super) fn resolve_object_path(dir: &Path, raw: &str) -> Result<PathBuf> {
    let mac = raw.starts_with(':');
    let name = raw.replacen(':', "/", usize::from(mac));
    if !safe(&name) {
        return Err(BAD_PATH.into());
    }
    let mut path = PathBuf::from(&name);
    if path
        .components()
        .any(|part| matches!(part, Component::ParentDir))
    {
        return Err(BAD_PATH.into());
    }
    if path.is_relative() {
        // Layout can search both the scene directory and content root.
        // Never infer identity from the basename alone.
        if path
            .components()
            .any(|part| matches!(part, Component::Prefix(_) | Component::RootDir))
        {
            return Err(BAD_PATH.into());
        }
        let sibling = dir.join(&path);
        let content = dir.parent().map(|p| p.join(&path)).filter(|p| p.is_file());
        path = match (sibling.is_file(), content) {
            (true, Some(other)) if !same(&sibling, &other) => return Err(BAD_PATH.into()),
            (false, Some(other)) => other,
            _ => sibling,
        };
    }
    Ok(path)
}

#[derive(Default)]
struct Scope {
    depth: usize,
    plugin: bool,
}

impl Scope {
    fn top_level(&mut self, word: &[u8]) -> Result<bool> {
        match word {
            b"EndPlugin" if self.plugin => self.plugin = false,
            _ if self.plugin => {}
            b"{" => self.depth += 1,
            b"}" => self.depth = self.depth.checked_sub(1).ok_or(MALFORMED)?,
            _ if self.depth > 0 => {}
            b"Plugin" => self.plugin = true,
            b"EndPlugin" => return Err(MALFORMED.into()),
            _ => return Ok(true),
        }
        Ok(false)
    }
}
