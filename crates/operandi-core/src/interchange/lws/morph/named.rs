//! Layout's single relative map Morph Mixer. The opaque mixer UI state is
//! never generated. Only a scoped, existing KeyedMorph envelope is editable.
use super::{BTreeSet, Control, Lines, Result, Source, motion};

const UNSUPPORTED: &str = "Unsupported Layout Morph Mixer";

fn take(lines: &mut Lines<'_>, expected: &str) -> Result<()> {
    if lines.nonempty() != Some(expected) {
        return Err(UNSUPPORTED.into());
    }
    Ok(())
}

fn label(lines: &mut Lines<'_>) -> Result<String> {
    lines
        .nonempty()
        .and_then(|s| s.strip_prefix('"'))
        .and_then(|s| s.strip_suffix('"'))
        .filter(|s| !s.is_empty() && !s.contains(['"', '\\']) && !s.chars().any(char::is_control))
        .map(str::to_owned)
        .ok_or_else(|| UNSUPPORTED.into())
}

pub(super) fn source(
    lines: &mut Lines<'_>,
    notes: &mut BTreeSet<String>,
    after_bones: bool,
) -> Result<Source> {
    for line in ["\"NEW\"", "-100", "100", "100", "1"] {
        take(lines, line)?;
    }
    // Display name may be stale after a rename. The containing object,
    // exact map name and loaded layer establish ownership.
    label(lines)?;
    take(lines, "-1")?;
    take(lines, "1")?;
    let name = label(lines)?;
    if label(lines)? != name {
        return Err(UNSUPPORTED.into());
    }
    for line in ["0", "1", "{ KeyedMorph"] {
        take(lines, line)?;
    }
    if label(lines)? != name {
        return Err(UNSUPPORTED.into());
    }
    lines.skip_empty();
    let start = lines.at;
    let curve = motion::envelope(lines, 8, notes)?;
    if curve.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    let span = start..lines.at;
    take(lines, "}")?;
    take(lines, "EndPlugin")?;
    Ok(Source {
        control: Control::Named { name, after_bones },
        amount: 0.,
        envelope: Some((span, curve)),
    })
}
