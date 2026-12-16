//! Publish complete sibling copies, object first and shot last. A
//! no-clobber hard link makes each name visible only after sync. An
//! interruption can leave an unreferenced copy, never a broken original.
use super::*;
use std::fs;

#[derive(Default)]
pub(in crate::interchange) struct Batch {
    inputs: BTreeMap<PathBuf, String>,
    outputs: Vec<(PathBuf, Vec<u8>)>,
}

fn parent(p: &Path) -> Result<&Path> {
    p.parent().ok_or_else(|| "Expected a file path".into())
}

pub(in crate::interchange) fn path(p: &Path, ext: &str) -> Result<PathBuf> {
    if !p.is_absolute()
        || !p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext))
        || p.to_str().is_none_or(|s| s.chars().any(char::is_control))
        || p.is_symlink()
    {
        return Err(format!(
            "Choose an absolute .{ext} file path without symbolic links"
        ));
    }
    Ok(p.to_owned())
}

fn read(p: &Path) -> Result<Vec<u8>> {
    if !p.is_file() || p.is_symlink() {
        return Err(format!("Missing linked file {}", p.display()));
    }
    operandi_files::read_whole(p, crate::MAX_IMPORT_BYTES)
}

impl Batch {
    pub(super) fn matches(&self, p: &Path, expected: &str) -> bool {
        self.inputs.get(p).is_some_and(|digest| digest == expected)
    }

    pub(super) fn control(&mut self, p: &Path) -> Result<Vec<u8>> {
        if !p.is_file() || p.is_symlink() {
            return Err("Missing local observation record".into());
        }
        let bytes = operandi_files::read_whole(p, 4096)?;
        self.remember(p, bytes)
    }

    pub(in crate::interchange) fn read(&mut self, p: &Path) -> Result<Vec<u8>> {
        self.remember(p, read(p)?)
    }

    fn remember(&mut self, p: &Path, data: Vec<u8>) -> Result<Vec<u8>> {
        self.watch(p, digest(&data))?;
        Ok(data)
    }

    /// A caller that already read a dependency can pin its contents for
    /// the last check immediately before publishing the staged sibling.
    pub(in crate::interchange) fn watch(&mut self, p: &Path, now: String) -> Result<()> {
        if self
            .inputs
            .insert(p.into(), now.clone())
            .is_some_and(|prev| prev != now)
        {
            return Err("Source changed during transfer".into());
        }
        Ok(())
    }

    pub(in crate::interchange) fn add(&mut self, p: PathBuf, data: Vec<u8>) -> Result<()> {
        if p.try_exists().map_err(|e| e.to_string())? || p.is_symlink() {
            return Err(format!("Choose a new file. {} exists", p.display()));
        }
        self.outputs.push((p, data));
        Ok(())
    }

    pub(in crate::interchange) fn publish(self) -> Result<()> {
        let mut temps = Temps::default();
        for (p, data) in &self.outputs {
            let tmp = parent(p)?.join(format!(".link-{}", identity::unique()));
            operandi_files::write_atomic(&tmp, data)?;
            temps.0.push(tmp);
        }
        for (p, expected) in self.inputs {
            if digest(&read(&p)?) != expected {
                return Err(format!("{} changed during transfer", p.display()));
            }
        }
        for ((p, _), tmp) in self.outputs.iter().zip(&temps.0) {
            fs::hard_link(tmp, p).map_err(|e| {
                format!(
                    "Cannot publish {}. {e}. Earlier copies may remain",
                    p.display()
                )
            })?;
        }
        Ok(())
    }
}

#[derive(Default)]
struct Temps(Vec<PathBuf>);
impl Drop for Temps {
    fn drop(&mut self) {
        for p in &self.0 {
            let _ = fs::remove_file(p);
        }
    }
}

pub(in crate::interchange) fn shot_sibling(p: &Path) -> Result<PathBuf> {
    path(&sibling(p, &identity::unique(), "lws")?, "lws")
}

fn sibling(p: &Path, suffix: &str, ext: &str) -> Result<PathBuf> {
    let stem = p
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("Missing file name")?;
    // Alternate checkpoints and sends without growing the filename.
    let mut base = stem;
    while let Some((short, token)) = base
        .rsplit_once("-checkpoint-")
        .filter(|(_, t)| t.len() == 32)
        .or_else(|| base.rsplit_once("-op-"))
        && token.len() == 32
        && token.bytes().all(|c| c.is_ascii_hexdigit())
    {
        base = short;
    }
    Ok(parent(p)?.join(format!("{base}-op-{suffix}.{ext}")))
}

impl Link {
    pub(super) fn attach(&mut self, p: &Path, batch: &mut Batch) -> Result<()> {
        let p = path(p, "lws")?;
        let data = batch.read(&p)?;
        let targets = lw_stage::targets(&data, &self.object, parent(&p)?)?;
        if !self.targets.is_empty() && self.targets != targets {
            return Err("Layout item IDs, instances or layer references changed".into());
        }
        if targets.iter().any(|key| {
            key.split_once(':')
                .and_then(|(_, n)| n.parse::<usize>().ok())
                .is_none_or(|n| n == 0 || n > self.ids.len())
        }) {
            return Err("Shot references a missing object layer".into());
        }
        self.shot = Some(p);
        self.targets = targets;
        Ok(())
    }

    pub(super) fn stage(&mut self, data: Vec<u8>, batch: &mut Batch) -> Result<()> {
        let suffix = identity::unique();
        let object = sibling(&self.object, &suffix, "lwo")?;
        batch.add(object.clone(), data)?;
        if let Some(p) = &self.shot {
            let copy = lw_stage::stage(&batch.read(p)?, &self.object, &object, parent(p)?)?;
            let shot = sibling(p, &suffix, "lws")?;
            batch.add(shot.clone(), copy)?;
            self.shot = Some(shot);
        }
        self.object = object;
        Ok(())
    }
}

// Adopt an explicit snapshot of this object and shot without acknowledging
// any of its channel changes. A later Receive chooses which edits to take.
impl Link {
    pub(super) fn checkpoint(
        &mut self,
        file: &Path,
        shot: Option<&Path>,
        batch: &mut Batch,
    ) -> Result<()> {
        let invalid = "Choose a matching checkpoint pair made from the current linked files";
        let old = self.shot.as_ref().ok_or("Attach the original shot first")?;
        let shot = shot.ok_or(invalid)?;
        let suffix = |p: &Path, base: &Path| -> Result<String> {
            let start = base.file_stem().and_then(|s| s.to_str()).ok_or(invalid)?;
            let key = p
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| s.strip_prefix(start))
                .and_then(|s| s.strip_prefix("-checkpoint-"))
                .ok_or(invalid)?;
            if p.parent() != base.parent()
                || key.len() != 32
                || !key.bytes().all(|c| c.is_ascii_hexdigit())
            {
                return Err(invalid.into());
            }
            Ok(key.to_owned())
        };
        if suffix(file, &self.object)? != suffix(shot, old)? {
            return Err(invalid.into());
        }
        if lw_object::inspect(&batch.read(&self.object)?)? != self.remote {
            return Err(
                "The original object has pending edits. Receive them before switching copies"
                    .into(),
            );
        }
        self.object = file.into();
        self.attach(shot, batch)?;
        self.advance(&[])
    }
}
