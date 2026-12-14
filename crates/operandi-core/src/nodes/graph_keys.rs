//! Node keys and channel addresses of the node graph model
//! (docs/design/node-graph, page 02, NG-10, NG-13, NG-14, NG-14a).
//!
//! A key is a stable text id, `<kind of thing>:<id>`: `item:12`,
//! `piece:40`, `free:Noise2`. When a target has more than one node on a
//! level, the extra nodes add a number: `item:5#2` (NG-14a). Keys are never
//! reused for something else in the same scene (NG-13); the domain that
//! hands out instance numbers keeps that promise.

use std::fmt;

/// What a node stands for, as the domain addresses it (NG-14): `item:3`,
/// `piece:7`, `free:Noise2`, or the level itself for locked nodes.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TargetRef {
    /// The kind of thing (`item`, `piece`, `step`, `layer`, `free`, `level`).
    pub kind: String,
    /// Its id within that kind (`3`, `17/4`, `Noise2`).
    pub id: String,
}

/// A node's key (NG-10, NG-13): its target plus, for the second and later
/// nodes of the same target on a level, an instance number (NG-14a).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeKey {
    /// The target the key is built from.
    pub target: TargetRef,
    /// 1 for the first node of the target (written without a number), 2 and
    /// up for the others (`#2`).
    pub instance: u32,
}

/// Why a key or address couldn't be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyError(pub String);

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for KeyError {}

/// The first instance number, written without a `#` suffix (NG-14a).
const FIRST_INSTANCE: u32 = 1;

impl TargetRef {
    /// A target from its kind and id.
    pub fn new(kind: impl Into<String>, id: impl Into<String>) -> Self {
        TargetRef {
            kind: kind.into(),
            id: id.into(),
        }
    }

    /// Reads `kind:id`. The kind is letters, digits and `_`; the id is
    /// anything that is not empty and has no `#` (that marks an instance).
    pub fn parse(text: &str) -> Result<Self, KeyError> {
        let (kind, id) = text
            .split_once(':')
            .ok_or_else(|| KeyError(format!("\"{text}\" isn't a key: expected kind:id")))?;
        let kind_ok =
            !kind.is_empty() && kind.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !kind_ok {
            return Err(KeyError(format!("\"{kind}\" isn't a key kind")));
        }
        if id.is_empty() || id.contains('#') {
            return Err(KeyError(format!("\"{text}\" has no usable id")));
        }
        Ok(TargetRef::new(kind, id))
    }
}

impl fmt::Display for TargetRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.kind, self.id)
    }
}

impl NodeKey {
    /// The key of the first node of a target (`item:5`).
    pub fn first(target: TargetRef) -> Self {
        NodeKey {
            target,
            instance: FIRST_INSTANCE,
        }
    }

    /// The key of a later node of the same target (`item:5#2`, NG-14a).
    /// Instance 1 is the first node's key.
    pub fn instance(target: TargetRef, instance: u32) -> Self {
        NodeKey {
            target,
            instance: instance.max(FIRST_INSTANCE),
        }
    }

    /// Reads `kind:id` or `kind:id#n` (n of 2 or more).
    pub fn parse(text: &str) -> Result<Self, KeyError> {
        match text.rsplit_once('#') {
            None => Ok(NodeKey::first(TargetRef::parse(text)?)),
            Some((base, n)) => {
                let instance: u32 =
                    n.parse()
                        .ok()
                        .filter(|n| *n > FIRST_INSTANCE)
                        .ok_or_else(|| {
                            KeyError(format!("\"#{n}\" isn't an instance number (2 or more)"))
                        })?;
                Ok(NodeKey::instance(TargetRef::parse(base)?, instance))
            }
        }
    }
}

impl fmt::Display for NodeKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.instance == FIRST_INSTANCE {
            write!(f, "{}", self.target)
        } else {
            write!(f, "{}#{}", self.target, self.instance)
        }
    }
}

/// Whether two channel names overlap: the same channel, or one is a
/// composed group holding the other (`pos` and `pos.X`, NG-17d). Matching
/// ignores case, as channel components are written `pos.X` on items and
/// `pos.x` in port addresses (NG-27).
pub fn channels_overlap(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_ascii_lowercase(), b.to_ascii_lowercase());
    a == b || is_part_of(&a, &b) || is_part_of(&b, &a)
}

fn is_part_of(part: &str, whole: &str) -> bool {
    part.len() > whole.len() && part.starts_with(whole) && part.as_bytes()[whole.len()] == b'.'
}
