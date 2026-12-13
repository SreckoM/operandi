//! Python Mesh Op (`python.meshop.item`): a mesh operation whose result a
//! Python script computes.
//!
//! The op's values are the script's source (`code`), its user channels
//! (`channels`: name, type, value, shown as fields in Properties) and an
//! approval token (`trust`). The script defines `run(mesh, channels)`; it
//! gets the mesh below as points, polygons and polygon materials, and
//! returns the new mesh (or edits the one it got and returns `None`).
//!
//! Core has no Python. The interpreter lives in `operandi-python`, which
//! installs itself as this module's [`ScriptEngine`] when the build has
//! Python; without one the op loads, saves and shows its values, and
//! fails with "Python isn't in this build" (passing its input through,
//! SAFE-04).
//!
//! Trust gate: a script runs only once it is approved on this computer.
//! Approval is a token, a keyed hash of the code with this installation's
//! secret ([`use_trust_key_file`]), stored in the op's `trust` value. It is
//! an ordinary value edit, so it is one undo step and re-runs the op, and a
//! scene saved here opens approved here. A scene from someone else carries
//! a token made with another key, so its scripts wait for approval (the
//! Properties button, or the bridge's `pymeshop_set_code`). Changing the
//! code without a new token un-approves it.
//!
//! The sandbox (restricted builtins, an import allow list) is the
//! engine's; see `operandi-python/src/meshop_runtime.py`. Neither it nor
//! the trust gate is a security boundary against a determined attacker:
//! together they keep a hallucinated `open()` or a scene that "phones
//! home" from running unasked.
use crate::meshop_types::InputScope;
use crate::meshop_types::{Field, FieldKind, OpContext, OpDef, OpNote};
use crate::{Face, Mesh, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::sync::{Arc, LazyLock, RwLock};

/// The op's saved type id.
pub const PYTHON_MESHOP: &str = "python.meshop.item";

/// Longest script accepted (1 MB).
const MAX_CODE: usize = 1 << 20;
/// Most user channels on one op.
const MAX_CHANNELS: usize = 64;
/// Most printed text kept with the op's row.
const MAX_PRINTED: usize = 4000;

// ---- user channels ----

/// A user channel's type: how its field shows and what its value holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChannelKind {
    /// A plain number.
    Float,
    /// A whole number.
    Integer,
    Boolean,
    String,
    /// Metres.
    Distance,
    /// Radians (shown in degrees).
    Angle,
    /// A fraction, 1.0 = 100% (shown as a percentage).
    Percent,
    /// Three numbers (metres), e.g. an offset.
    Xyz,
    /// A linear RGB colour, 0-1 each.
    Rgb,
}

impl ChannelKind {
    pub const ALL: [ChannelKind; 9] = [
        Self::Float,
        Self::Integer,
        Self::Boolean,
        Self::String,
        Self::Distance,
        Self::Angle,
        Self::Percent,
        Self::Xyz,
        Self::Rgb,
    ];
    /// The type's saved and scripted name.
    pub fn word(self) -> &'static str {
        match self {
            Self::Float => "float",
            Self::Integer => "integer",
            Self::Boolean => "boolean",
            Self::String => "string",
            Self::Distance => "distance",
            Self::Angle => "angle",
            Self::Percent => "percent",
            Self::Xyz => "xyz",
            Self::Rgb => "rgb",
        }
    }
    /// The type a word names; `int`, `bool`, `str` and `color` too.
    pub fn parse(word: &str) -> Option<Self> {
        let w = word.trim().to_ascii_lowercase();
        Some(match w.as_str() {
            "float" | "number" => Self::Float,
            "integer" | "int" => Self::Integer,
            "boolean" | "bool" => Self::Boolean,
            "string" | "str" | "text" => Self::String,
            "distance" => Self::Distance,
            "angle" => Self::Angle,
            "percent" => Self::Percent,
            "xyz" | "vector" => Self::Xyz,
            "rgb" | "color" | "colour" => Self::Rgb,
            _ => return None,
        })
    }
    /// A new channel's value.
    pub fn zero(self) -> Value {
        match self {
            Self::Integer => json!(0),
            Self::Boolean => json!(false),
            Self::String => json!(""),
            Self::Xyz => json!([0.0, 0.0, 0.0]),
            Self::Rgb => json!([1.0, 1.0, 1.0]),
            _ => json!(0.0),
        }
    }
    /// `value` as this type holds it (an integer given as 2.0 is 2, a
    /// number for a vector fills all three), or why it doesn't fit.
    pub fn coerce(self, value: &Value) -> Result<Value> {
        let what = self.word();
        let number = |v: &Value| {
            v.as_f64()
                .filter(|x| x.is_finite())
                .ok_or_else(|| format!("a {what} channel holds a number, not {v}"))
        };
        Ok(match self {
            Self::Integer => {
                let x = number(value)?;
                if x.fract() != 0.0 || x.abs() > 2f64.powi(53) {
                    return Err(format!("an integer channel holds a whole number, not {x}"));
                }
                json!(x as i64)
            }
            Self::Boolean => match value {
                Value::Bool(b) => json!(b),
                Value::Number(n) => json!(n.as_f64().unwrap_or(0.0) != 0.0),
                _ => {
                    return Err(format!(
                        "a boolean channel holds true or false, not {value}"
                    ));
                }
            },
            Self::String => match value {
                Value::String(s) => json!(s),
                _ => return Err(format!("a string channel holds text, not {value}")),
            },
            Self::Xyz | Self::Rgb => match value {
                Value::Array(a) if a.len() == 3 => {
                    json!([number(&a[0])?, number(&a[1])?, number(&a[2])?])
                }
                Value::Number(_) => {
                    let x = number(value)?;
                    json!([x, x, x])
                }
                _ => return Err(format!("a {what} channel holds three numbers, not {value}")),
            },
            _ => json!(number(value)?),
        })
    }
}

/// One user channel: a named value the script reads as
/// `channels["name"]` and Properties shows as a field.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Channel {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: ChannelKind,
    pub value: Value,
    /// The field's label; the name when empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
}

impl Channel {
    pub fn new(name: &str, kind: ChannelKind, value: Value) -> Result<Self> {
        check_name(name)?;
        Ok(Self {
            name: name.into(),
            kind,
            value: kind.coerce(&value).map_err(|e| format!("{name}: {e}"))?,
            label: String::new(),
        })
    }
    /// What Properties shows it as.
    pub fn shown_label(&self) -> &str {
        if self.label.is_empty() {
            &self.name
        } else {
            &self.label
        }
    }
}

/// A channel name: a Python identifier (letters, digits, `_`, not
/// starting with a digit), at most 64 characters.
pub fn check_name(name: &str) -> Result<()> {
    let ok = !name.is_empty()
        && name.len() <= 64
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if ok {
        Ok(())
    } else {
        Err(format!(
            "“{name}” isn't a channel name: use letters, digits and _ (not starting with a digit)"
        ))
    }
}

// ---- the op's values ----

/// The op's values, as saved.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PyOpValues {
    /// The script's Python source.
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub channels: Vec<Channel>,
    /// The approval token for `code` ([`trust_token`]); empty = not
    /// approved.
    #[serde(default)]
    pub trust: String,
    /// Other mesh items the script reads (`inputs`), by id (SAFE-07..09).
    #[serde(default)]
    pub sources: Vec<u64>,
}

impl PyOpValues {
    /// Reads and checks saved values (SAFE-10): known keys, channel names
    /// unique and valid, values of their type.
    pub fn read(values: &Value) -> Result<Self> {
        let mut v: PyOpValues =
            serde_json::from_value(values.clone()).map_err(|e| e.to_string())?;
        if v.code.len() > MAX_CODE {
            return Err("A Python Mesh Op's script is at most 1 MB".into());
        }
        if v.channels.len() > MAX_CHANNELS {
            return Err(format!(
                "A Python Mesh Op has at most {MAX_CHANNELS} channels"
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        for c in &mut v.channels {
            check_name(&c.name)?;
            if !seen.insert(c.name.clone()) {
                return Err(format!("Two channels are named “{}”", c.name));
            }
            c.value = c
                .kind
                .coerce(&c.value)
                .map_err(|e| format!("{}: {e}", c.name))?;
        }
        Ok(v)
    }
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
    /// Whether the code is approved on this computer.
    pub fn approved(&self) -> bool {
        !self.trust.is_empty() && self.trust == trust_token(&self.code)
    }
    pub fn channel(&self, name: &str) -> Option<&Channel> {
        self.channels.iter().find(|c| c.name == name)
    }
    /// The channels as the script reads them: name → value.
    pub fn channel_map(&self) -> Map<String, Value> {
        self.channels
            .iter()
            .map(|c| (c.name.clone(), c.value.clone()))
            .collect()
    }
}

// ---- the trust gate ----

/// This installation's secret: four 64-bit keys.
static TRUST_KEY: LazyLock<RwLock<[u64; 4]>> = LazyLock::new(|| RwLock::new(random_key()));

/// A fresh random key (a process that never reads a key file approves
/// for itself only).
fn random_key() -> [u64; 4] {
    use std::hash::{BuildHasher, Hasher};
    std::array::from_fn(|i| {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_usize(i);
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos()),
        );
        h.finish()
    })
}

/// Uses the installation key in `path`, making it the first time. A key
/// that can't be read or written leaves this process's own random key
/// (approvals then last until Operandi quits) and says why.
pub fn use_trust_key_file(path: &std::path::Path) -> Result<()> {
    let parse = |text: &str| -> Option<[u64; 4]> {
        let words: Vec<u64> = text
            .split_whitespace()
            .filter_map(|w| u64::from_str_radix(w, 16).ok())
            .collect();
        <[u64; 4]>::try_from(words).ok()
    };
    let key = match std::fs::read_to_string(path) {
        Ok(text) => parse(&text).ok_or_else(|| format!("{} isn't a key file", path.display()))?,
        Err(_) => {
            let key = random_key();
            let text = key.map(|k| format!("{k:016x}")).join(" ");
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            std::fs::write(path, text + "\n").map_err(|e| e.to_string())?;
            key
        }
    };
    *TRUST_KEY.write().unwrap_or_else(|e| e.into_inner()) = key;
    Ok(())
}

/// The approval token for `code` on this installation: a keyed hash
/// (SipHash, 128 bits) of the code with line ends normalised.
pub fn trust_token(code: &str) -> String {
    #[allow(deprecated)] // SipHasher is deprecated only for hash maps; it is a keyed PRF.
    use std::hash::{Hasher, SipHasher};
    let key = *TRUST_KEY.read().unwrap_or_else(|e| e.into_inner());
    let text = code.replace("\r\n", "\n");
    let half = |k0, k1| {
        #[allow(deprecated)]
        let mut h = SipHasher::new_with_keys(k0, k1);
        h.write(text.as_bytes());
        h.finish()
    };
    format!("{:016x}{:016x}", half(key[0], key[1]), half(key[2], key[3]))
}

// ---- the engine ----

/// What a script gets.
#[derive(Clone, Debug, Default)]
pub struct ScriptInput {
    pub points: Vec<[f64; 3]>,
    pub polygons: Vec<Vec<u32>>,
    /// One material tag per polygon.
    pub materials: Vec<String>,
    /// Channel name → value.
    pub channels: Map<String, Value>,
    /// The scene time in seconds.
    pub time: f64,
    /// Maps, edge weights, parts, kinds, the selection, falloff weights
    /// and input items (meshop_python_data.rs).
    pub extra: Value,
}

/// What a script made.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScriptMesh {
    pub points: Vec<[f64; 3]>,
    pub polygons: Vec<Vec<u32>>,
    pub materials: Vec<String>,
    /// Maps, edge weights, parts and kinds (meshop_python_data.rs).
    pub extra: Value,
}

/// A run: its mesh or its error (a traceback), and what it printed.
#[derive(Clone, Debug)]
pub struct ScriptRun {
    pub result: std::result::Result<ScriptMesh, String>,
    pub printed: String,
}

/// A problem a check found.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Issue {
    /// "error" (the script won't run) or "warning".
    pub severity: String,
    /// 1-based script line, when it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    pub message: String,
}
impl Issue {
    pub fn error(line: Option<u32>, message: impl Into<String>) -> Self {
        Self {
            severity: "error".into(),
            line,
            message: message.into(),
        }
    }
    pub fn warning(line: Option<u32>, message: impl Into<String>) -> Self {
        Self {
            severity: "warning".into(),
            line,
            message: message.into(),
        }
    }
    pub fn is_error(&self) -> bool {
        self.severity == "error"
    }
}

/// What a static check of a script found.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct CheckReport {
    pub issues: Vec<Issue>,
    /// Channel names the script reads (`channels["x"]`, `channels.get("x")`).
    pub channels_used: Vec<String>,
}

/// Runs scripts (operandi-python's embedded interpreter).
pub trait ScriptEngine: Send + Sync {
    /// Runs `code`'s `run(mesh, channels)` on `input` in the sandbox.
    fn run(&self, code: &str, input: &ScriptInput) -> ScriptRun;
    /// Syntax and sandbox rules, without running anything.
    fn check(&self, code: &str) -> Result<CheckReport>;
}

static ENGINE: LazyLock<RwLock<Option<Arc<dyn ScriptEngine>>>> =
    LazyLock::new(|| RwLock::new(None));

/// Why there is no engine.
pub const NO_PYTHON: &str = "Python isn't in this build (feature `python`)";

/// Makes `engine` the one Python Mesh Ops run on.
pub fn install_engine(engine: Arc<dyn ScriptEngine>) {
    *ENGINE.write().unwrap_or_else(|e| e.into_inner()) = Some(engine);
}

/// The installed engine, if any.
pub fn engine() -> Option<Arc<dyn ScriptEngine>> {
    ENGINE.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Checks `code` without running it: the channel header here, syntax
/// and sandbox rules in the engine. Fails only without an engine.
pub fn check(code: &str) -> Result<CheckReport> {
    let (_, mut header) = declared_channels(code);
    let mut report = engine().ok_or(NO_PYTHON)?.check(code)?;
    header.append(&mut report.issues);
    report.issues = header;
    Ok(report)
}

// ---- the channel header ----

/// The channels a script declares in a comment block, so they can be
/// made for it (pymeshop_set_code, Apply in Properties):
///
/// ```text
/// # channels:
/// #   size: distance = 1.0  "Size"
/// #   count: integer = 3
/// #   tint: rgb = (1.0, 0.5, 0.0)
/// ```
///
/// One `name: type = value` per line, an optional quoted label after it.
/// The block ends at the first line that isn't an indented comment.
/// Lines that don't read come back as warnings.
pub fn declared_channels(code: &str) -> (Vec<Channel>, Vec<Issue>) {
    let mut out: Vec<Channel> = Vec::new();
    let mut issues = Vec::new();
    let mut inside = false;
    for (n, line) in code.lines().enumerate() {
        let line_no = Some(n as u32 + 1);
        let t = line.trim();
        if !inside {
            if t.trim_start_matches('#')
                .trim()
                .eq_ignore_ascii_case("channels:")
                && t.starts_with('#')
            {
                inside = true;
            }
            continue;
        }
        let Some(body) = t.strip_prefix('#') else {
            break;
        };
        // A declaration is indented under the header; a bare comment ends it.
        if !body.starts_with(char::is_whitespace) || body.trim().is_empty() {
            break;
        }
        match parse_declaration(body.trim()) {
            Ok(c) if out.iter().any(|o| o.name == c.name) => {
                issues.push(Issue::warning(
                    line_no,
                    format!("channel “{}” is declared twice", c.name),
                ));
            }
            Ok(c) => out.push(c),
            Err(e) => issues.push(Issue::warning(line_no, format!("channel header: {e}"))),
        }
    }
    (out, issues)
}

fn parse_declaration(text: &str) -> Result<Channel> {
    let (name, rest) = text.split_once(':').ok_or("write name: type = value")?;
    let name = name.trim();
    let (kind_word, rest) = match rest.split_once('=') {
        Some((k, r)) => (k.trim(), Some(r.trim())),
        None => (rest.trim(), None),
    };
    let kind = ChannelKind::parse(kind_word).ok_or_else(|| {
        format!(
            "“{kind_word}” isn't a channel type ({})",
            ChannelKind::ALL.map(ChannelKind::word).join(", ")
        )
    })?;
    // The value, then an optional "label": a quoted text at the end with
    // a value before it (a quoted text alone is a string value).
    let (value_text, label) = match rest {
        None => ("", String::new()),
        Some(r) => {
            let quoted = r
                .strip_suffix('"')
                .and_then(|body| body.rfind('"').map(|q| (r[..q].trim(), &body[q + 1..])));
            match quoted {
                Some((value, label)) if !value.is_empty() => (value, label.to_string()),
                _ => (r, String::new()),
            }
        }
    };
    let value = if value_text.is_empty() {
        kind.zero()
    } else {
        literal(value_text)?
    };
    let mut c = Channel::new(name, kind, value)?;
    c.label = label;
    Ok(c)
}

/// A Python literal as JSON: a number, True/False, a quoted string or a
/// tuple/list of numbers.
fn literal(text: &str) -> Result<Value> {
    let t = text.trim();
    match t {
        "True" | "true" => return Ok(json!(true)),
        "False" | "false" => return Ok(json!(false)),
        _ => {}
    }
    if let Some(inner) = t
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .or_else(|| t.strip_prefix('[').and_then(|s| s.strip_suffix(']')))
    {
        let items: Result<Vec<Value>> = inner
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(literal)
            .collect();
        return Ok(Value::Array(items?));
    }
    for q in ['\'', '"'] {
        if let Some(s) = t.strip_prefix(q).and_then(|s| s.strip_suffix(q)) {
            return Ok(json!(s));
        }
    }
    t.parse::<i64>()
        .map(|i| json!(i))
        .or_else(|_| t.parse::<f64>().map(|x| json!(x)))
        .map_err(|_| format!("“{t}” isn't a value (a number, True/False, \"text\" or (x, y, z))"))
}

/// `values` with the channels `code` declares added (existing ones keep
/// their values; a declared type that differs replaces the channel).
/// Returns the names added or replaced.
pub fn add_declared(values: &mut PyOpValues, code: &str) -> Vec<String> {
    let mut changed = Vec::new();
    for d in declared_channels(code).0 {
        let full = values.channels.len() >= MAX_CHANNELS;
        match values.channels.iter_mut().find(|c| c.name == d.name) {
            Some(c) if c.kind == d.kind => {
                if c.label.is_empty() {
                    c.label = d.label;
                }
            }
            Some(c) => {
                *c = d;
                changed.push(c.name.clone());
            }
            None if !full => {
                changed.push(d.name.clone());
                values.channels.push(d);
            }
            None => {}
        }
    }
    changed
}

// ---- presets ----

/// An example script that ships with Operandi.
#[derive(Clone, Debug)]
pub struct Preset {
    pub name: &'static str,
    pub description: &'static str,
    pub code: &'static str,
}

/// The shipped examples, written for Operandi's API.
pub fn presets() -> Vec<Preset> {
    vec![
        Preset {
            name: "Color Gradient",
            description: "An RGB vertex map that blends between two colours along an axis.",
            code: include_str!("python_presets/color_gradient.py"),
        },
        Preset {
            name: "Curve Deform",
            description: "Bends the mesh along a curve linked under Inputs.",
            code: include_str!("python_presets/curve_deform.py"),
        },
        Preset {
            name: "Falloff Weight",
            description: "Writes the op's falloff into a weight vertex map.",
            code: include_str!("python_presets/falloff_weight.py"),
        },
        Preset {
            name: "Fish Scales",
            description: "Staggered rows of scales on every quad of the mesh below.",
            code: include_str!("python_presets/fish_scales.py"),
        },
        Preset {
            name: "Flip Poly",
            description: "Turns the selected polygons round (all when nothing is picked).",
            code: include_str!("python_presets/flip_poly.py"),
        },
        Preset {
            name: "Jitter",
            description: "Moves every point by a random offset (a deformer: maps and UVs stay).",
            code: include_str!("python_presets/jitter.py"),
        },
        Preset {
            name: "Matrix",
            description: "Moves, turns and scales the selected polygons' points about their centre.",
            code: include_str!("python_presets/matrix.py"),
        },
        Preset {
            name: "Pyramid",
            description: "A pyramid with any number of sides; replaces the mesh below.",
            code: include_str!("python_presets/pyramid.py"),
        },
        Preset {
            name: "Rail Curve",
            description: "Copies of the mesh below spaced along a rail linked under Inputs, optionally running along it over time.",
            code: include_str!("python_presets/rail_curve.py"),
        },
        Preset {
            name: "Replicator Merge",
            description: "A copy of a mesh linked under Inputs on every point, standing along the normal, merged into one mesh.",
            code: include_str!("python_presets/replicator_merge.py"),
        },
        Preset {
            name: "Spikes",
            description: "Pokes every polygon into a spike of triangles.",
            code: include_str!("python_presets/spikes.py"),
        },
        Preset {
            name: "Triangle",
            description: "One triangle; the smallest generator to start from.",
            code: include_str!("python_presets/triangle.py"),
        },
        Preset {
            name: "Vertex Maps",
            description: "Writes a weight, RGB, UV and morph map and edge weights, one of each kind.",
            code: include_str!("python_presets/vertex_maps.py"),
        },
        Preset {
            name: "Wave",
            description: "An animated sine wave along X (reads scene_time).",
            code: include_str!("python_presets/wave.py"),
        },
    ]
}

/// The preset named `name` (case and spaces ignored).
pub fn preset(name: &str) -> Option<Preset> {
    let norm = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
            .to_lowercase()
    };
    presets().into_iter().find(|p| norm(p.name) == norm(name))
}

// ---- the op type ----

struct PythonMeshOp {
    fields: Vec<Field>,
}

/// The op's table entry.
pub fn entries() -> Vec<Arc<dyn OpDef>> {
    vec![Arc::new(PythonMeshOp {
        // Drawn by the app's own section (code editor, channel fields,
        // Approve), not the generic form.
        fields: vec![
            Field::new("code", "Script", FieldKind::Hidden),
            Field::new("channels", "Channels", FieldKind::Hidden),
            Field::new("trust", "Approval", FieldKind::Hidden),
            Field::new("sources", "Inputs", FieldKind::Items),
        ],
    })]
}

/// Why a script isn't approved, for the op's red row.
pub const NOT_APPROVED: &str = "Not approved on this computer yet: read the script, then press \
     Approve in Properties (or pymeshop_set_code with approve true)";

impl OpDef for PythonMeshOp {
    fn input_scope(&self, _values: &serde_json::Value, _scene: &crate::Scene) -> InputScope {
        InputScope::Values
    }

    fn id(&self) -> &str {
        PYTHON_MESHOP
    }
    fn label(&self) -> &str {
        "Python Mesh Op"
    }
    fn folder(&self) -> &str {
        "Python"
    }
    fn takes_selection(&self) -> bool {
        // The script gets the picked polygons as mesh.selected (None =
        // the whole mesh) and decides what to do with them.
        true
    }
    fn runs_without_polygons(&self) -> bool {
        // A generator starts from an empty mesh.
        true
    }
    fn takes_falloffs(&self) -> bool {
        // Moved points are weighed after the run like a deformer's; the
        // script also reads the weights as mesh.falloff.
        true
    }
    fn fields(&self) -> &[Field] {
        &self.fields
    }
    fn defaults(&self) -> Value {
        PyOpValues::default().to_value()
    }
    fn read(&self, version: u32, values: &Value) -> Result<Value> {
        if version != self.version() {
            return Err(format!(
                "Saved by a newer Operandi (version {version} of this operation)"
            ));
        }
        Ok(PyOpValues::read(values)?.to_value())
    }
    fn uses_time_with(&self, values: &Value) -> bool {
        values["code"]
            .as_str()
            .is_some_and(|c| c.contains("scene_time"))
    }
    fn run(&self, ctx: &OpContext, values: &Value) -> Result<Mesh> {
        let v = PyOpValues::read(values)?;
        if v.code.trim().is_empty() {
            ctx.note(OpNote {
                item: 0,
                text: "No script yet: write one in Properties (or load a preset)".into(),
                problem: false,
            });
            return Ok(ctx.input.clone());
        }
        if !v.approved() {
            return Err(NOT_APPROVED.into());
        }
        let engine = engine().ok_or(NO_PYTHON)?;
        let input = ctx.input;
        let run = engine.run(
            &v.code,
            &ScriptInput {
                points: input.vertices.iter().map(|p| p.to_array()).collect(),
                polygons: input.faces.iter().map(|f| f.vertices.clone()).collect(),
                materials: input.faces.iter().map(|f| f.material.clone()).collect(),
                channels: v.channel_map(),
                time: ctx.time.seconds(),
                extra: crate::meshop_python_data::input_extra(ctx),
            },
        );
        if !run.printed.trim().is_empty() {
            let mut text: String = run.printed.trim_end().chars().take(MAX_PRINTED).collect();
            if text.len() < run.printed.trim_end().len() {
                text.push_str(" …");
            }
            ctx.note(OpNote {
                item: 0,
                text: format!("Printed: {text}"),
                problem: false,
            });
        }
        to_mesh(input, run.result?)
    }
}

/// The script's mesh. Same polygons as the input: only the points move,
/// and UVs, maps and materials stay. Otherwise a new mesh; polygons take
/// their given materials, or the input's first one.
pub fn to_mesh(input: &Mesh, out: ScriptMesh) -> Result<Mesh> {
    let ScriptMesh {
        points,
        polygons,
        materials,
        extra,
    } = out;
    if let Some(n) = points.iter().position(|p| p.iter().any(|x| !x.is_finite())) {
        return Err(format!("point {n} isn't a finite (x, y, z)"));
    }
    for (n, poly) in polygons.iter().enumerate() {
        if let Some(&bad) = poly.iter().find(|&&i| i as usize >= points.len()) {
            return Err(format!(
                "polygon {n} names point {bad}, but there are only {} points",
                points.len()
            ));
        }
    }
    let points: Vec<glam::DVec3> = points.into_iter().map(glam::DVec3::from_array).collect();
    let same_polygons = points.len() == input.vertices.len()
        && polygons.len() == input.faces.len()
        && polygons
            .iter()
            .zip(input.faces.iter())
            .all(|(a, f)| *a == f.vertices)
        && materials
            .iter()
            .zip(input.faces.iter())
            .all(|(m, f)| *m == f.material);
    if same_polygons {
        let mut mesh = Mesh {
            vertices: points,
            ..input.clone()
        };
        crate::meshop_python_data::apply_extra(input, &mut mesh, &extra, true)?;
        return Ok(mesh);
    }
    let fallback = input
        .faces
        .first()
        .map_or(crate::material::DEFAULT_MATERIAL.to_owned(), |f| {
            f.material.clone()
        });
    let faces: Vec<Face> = polygons
        .into_iter()
        .enumerate()
        .map(|(n, vertices)| Face {
            vertices,
            uv: None,
            material: materials
                .get(n)
                .filter(|m| !m.is_empty())
                .cloned()
                .unwrap_or_else(|| fallback.clone()),
            smooth: true,
            part: None,
            material_label: None,
        })
        .collect();
    let mut mesh = Mesh {
        vertices: points,
        faces: crate::Shared::new(faces),
        ..Default::default()
    };
    crate::meshop_python_data::apply_extra(input, &mut mesh, &extra, false)?;
    Ok(mesh)
}
