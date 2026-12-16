//! Compare the connected and unused nodes of each assigned surface.
//! Copy only validated NODS and SMAN. The destination keeps its surface
//! shaders, clip table, headers and editor-independent settings.
use super::super::lwo::lwo3::preserve::validate;
use super::{BTreeMap, BTreeSet, Chunk, INVALID, Result, digest, form, put, read, string};

#[derive(Default)]
pub(super) struct Surfaces<'a> {
    pub(super) used: BTreeSet<&'a [u8]>,
    table: BTreeMap<&'a [u8], (usize, Vec<Chunk<'a>>)>,
    clips: Vec<&'a [u8]>,
    dependent: bool,
}

impl<'a> Surfaces<'a> {
    pub(super) fn add(&mut self, i: usize, c: Chunk<'a>) -> Result<()> {
        if c.data.starts_with(b"CLIP") {
            self.clips.push(c.raw);
        } else if let Some(body) = c.data.strip_prefix(b"SURF") {
            let fields = read(body)?;
            let mut src = field(&fields, b"    ")?;
            let name = string(&mut src)?;
            if name.is_empty() || self.table.insert(name, (i, fields)).is_some() {
                return Err(INVALID.into());
            }
            if !string(&mut src)?.is_empty() || !src.is_empty() {
                self.dependent = true;
            }
        } else {
            self.dependent = true;
        }
        Ok(())
    }

    pub(super) fn fingerprint(&self) -> Result<String> {
        let mut out = Vec::new();
        for clip in &self.clips {
            put(&mut out, clip);
        }
        for &name in &self.used {
            put(&mut out, name);
            if let Some((_, fields)) = self.table.get(name) {
                for f in fields {
                    if &f.id == b"SMAN" {
                        put(&mut out, f.raw);
                    }
                    if &f.id == b"FORM"
                        && let Some(nodes) = f.data.strip_prefix(b"NODS")
                    {
                        let graph = canonical(nodes).unwrap_or_else(|_| nodes.to_vec());
                        put(&mut out, &graph);
                    }
                }
            }
        }
        Ok(digest(&out))
    }

    pub(super) fn update(&self, source: &Self) -> Result<BTreeMap<usize, Vec<u8>>> {
        if self.dependent || source.dependent || self.clips != source.clips {
            return Err("Linked material dependencies or clips changed".into());
        }
        let mut changes = BTreeMap::new();
        for name in &self.used {
            let (i, fields) = self.table.get(name).ok_or(INVALID)?;
            let (_, other) = source.table.get(name).ok_or(INVALID)?;
            let graph = network(fields)?;
            let next = network(other)?;
            let angle = field(other, b"SMAN")?;
            let current = field(fields, b"SMAN")?;
            if current == angle && (graph == next || canonical(graph)? == canonical(next)?) {
                continue;
            }
            if angle.len() != 4 || super::values(angle).is_err() {
                return Err(INVALID.into());
            }
            validate(graph)?;
            validate(next)?;
            // A new inline path must also have a numbered clip in the
            // destination. This phase only moves existing image bindings.
            let paths = |graph: &[u8]| -> Result<BTreeSet<_>> {
                Ok(super::super::lwo::lwo3::routing::paths(graph)?
                    .into_iter()
                    .collect())
            };
            if !paths(next)?.is_subset(&paths(graph)?) {
                return Err("Linked image paths or colour settings changed".into());
            }
            let mut body = Vec::new();
            for f in fields {
                if &f.id == b"FORM" && f.data.starts_with(b"NODS") {
                    body.extend(form(b"NODS", next)?);
                } else if &f.id == b"SMAN" {
                    body.extend(b"SMAN\0\0\0\x04");
                    body.extend(angle);
                } else {
                    body.extend(f.raw);
                }
            }
            changes.insert(*i, form(b"SURF", &body)?);
        }
        Ok(changes)
    }
}

fn field<'a>(fields: &[Chunk<'a>], id: &super::Id) -> Result<&'a [u8]> {
    let mut it = fields.iter().filter(|f| &f.id == id);
    let item = it.next().ok_or(INVALID)?;
    if it.next().is_some() {
        return Err(INVALID.into());
    }
    Ok(item.data)
}

fn network<'a>(fields: &[Chunk<'a>]) -> Result<&'a [u8]> {
    let mut nodes = fields
        .iter()
        .filter(|f| &f.id == b"FORM")
        .filter_map(|f| f.data.strip_prefix(b"NODS"));
    let graph = nodes.next().ok_or(INVALID)?;
    if nodes.next().is_some() {
        return Err(INVALID.into());
    }
    Ok(graph)
}

fn nested<'a>(src: &'a [u8], id: &super::Id) -> Result<&'a [u8]> {
    read(src)?
        .into_iter()
        .filter(|f| &f.id == b"FORM")
        .find_map(|f| f.data.strip_prefix(id))
        .ok_or_else(|| INVALID.into())
}

// Layout adds preview chunks and expands default Principled attributes
// on first save. Ignore these only for a verified static graph.
fn canonical(graph: &[u8]) -> Result<Vec<u8>> {
    validate(graph)?;
    let mut out = Vec::new();
    let mut principled = false;
    for f in read(nested(graph, b"NNDS")?)? {
        if &f.id == b"NSRV" {
            principled = string(&mut &f.data[..])? == b"Principled BSDF";
            put(&mut out, f.data);
        } else {
            let node = f.data.strip_prefix(b"NTAG").ok_or(INVALID)?;
            let fields = read(node)?;
            for id in [b"NNME", b"NRNM", b"NCRD", b"NMOD"] {
                put(&mut out, field(&fields, id)?);
            }
            let data = nested(node, b"NDTA")?;
            if principled {
                put(&mut out, &attributes(data)?);
            } else {
                put(&mut out, data);
            }
        }
    }
    put(&mut out, nested(graph, b"NCON")?);
    Ok(out)
}

fn attributes(data: &[u8]) -> Result<Vec<u8>> {
    let mut attrs = BTreeMap::new();
    let entries = nested(nested(nested(data, b"ATTR")?, b"META")?, b"ADAT")?;
    for f in read(entries)? {
        let entry = f.data.strip_prefix(b"ENTR").ok_or(INVALID)?;
        let name = string(&mut field(&read(entry)?, b"NAME")?)?;
        let value = nested(entry, b"VALU")?;
        if !default_value(name, value) {
            attrs.insert(name, value);
        }
    }
    let mut out = Vec::new();
    for (name, value) in attrs {
        put(&mut out, name);
        put(&mut out, value);
    }
    Ok(out)
}

// Additional attributes supplied by Layout 2025.0.5 for a new
// Principled material with the eight fields written by modern.rs.
fn default_value(name: &[u8], value: &[u8]) -> bool {
    let expected: &[f64] = match name {
        b"Thin" => return value == b"    \0\0\0\x08int\0\0\0\0\0",
        b"Sheen" | b"Sheen Tint" | b"Specular Tint" | b"Translucency" | b"Flatness"
        | b"Subsurface" | b"Asymmetry" | b"Anisotropic" | b"Rotation" | b"Clearcoat" => &[0.],
        b"Clearcoat Gloss" | b"Transmittance Distance" | b"Bump Height" => &[1.],
        b"Subsurface Scattering" => &[1.; 3],
        b"Distance" => &[0.1],
        b"Transmittance" => &[0.502; 3],
        _ => return false,
    };
    let Ok(v) = nested(value, b"VALU").and_then(|data| field(&read(data)?, b"    ")) else {
        return false;
    };
    v.len() == 4 + 8 * expected.len()
        && v[4..]
            .as_chunks::<8>()
            .0
            .iter()
            .zip(expected)
            .all(|(a, b)| *a == b.to_be_bytes())
}
