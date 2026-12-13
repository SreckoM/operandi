//! Old-vs-new check for the Auto Rig Biped: builds the ACS3 Biped with a
//! few option sets and compares every item it makes and the rig's part
//! roles with a snapshot taken from the code before a refactor
//! (`tests/fixtures/acs3-biped-snapshot.txt`).
//!
//! Each item line holds its id, name and parent, a fingerprint of its
//! data with the numbers taken out, the numbers themselves and its world
//! matrix. Text must match exactly; numbers match within `TOLERANCE`,
//! because the platforms' maths libraries (macOS, Windows, Linux) round
//! trig results differently in the last bits. Item rotation channels are
//! left to the world matrix, since an angle can come out as 180 on one
//! machine and -180 on another.
//!
//! A refactor of the Biped's build (the module system, split-when-touched
//! splits) must leave this test passing untouched. A change that means to
//! change the built Biped regenerates the snapshot with
//! `OPERANDI_SNAPSHOT_WRITE=1` and says so in its pull request.
use operandi_core::*;
use serde_json::Value;
use std::fmt::Write as _;
use std::hash::{Hash, Hasher};

/// Option sets built on top of `operandi.acs.rigAdd`; empty = defaults.
const CASES: [&str; 4] = [
    "",
    "spine:5 neck:3 upperArmTwist:0 forearmTwist:4 thighTwist:1 shinTwist:0",
    "spine:2 neck:1 upperArmTwist:15 forearmTwist:0 thighTwist:0 shinTwist:15",
    "spine:15 neck:4",
];

/// How far two numbers may differ and still match: far below anything a
/// refactor could hide, far above last-bit maths differences.
const TOLERANCE: f64 = 1e-6;

/// Marks where a number was in an item's data.
const NUMBER: &str = "#";

fn ok(e: &mut Editor, text: &str) {
    if let Err(err) = command_line::run_line(e, text).expect("headless") {
        panic!("{text}: {err}");
    }
}

/// A stable fingerprint of `text` (FNV-1a, so it does not change between
/// Rust versions as `DefaultHasher` may).
fn fingerprint(text: &str) -> String {
    struct Fnv(u64);
    impl Hasher for Fnv {
        fn finish(&self) -> u64 {
            self.0
        }
        fn write(&mut self, bytes: &[u8]) {
            for b in bytes {
                self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3);
            }
        }
    }
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    text.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// `value` with every float moved out into `numbers` (in order) and
/// replaced by a marker.
fn take_numbers(value: Value, numbers: &mut Vec<f64>) -> Value {
    match value {
        Value::Number(n) if n.is_f64() => {
            numbers.push(n.as_f64().unwrap_or(0.0));
            Value::String(NUMBER.into())
        }
        Value::Array(a) => Value::Array(a.into_iter().map(|v| take_numbers(v, numbers)).collect()),
        Value::Object(o) => Value::Object(
            o.into_iter()
                .map(|(k, v)| (k, take_numbers(v, numbers)))
                .collect(),
        ),
        v => v,
    }
}

fn list(numbers: &[f64]) -> String {
    let text: Vec<String> = numbers
        .iter()
        .map(|n| {
            let n = if n.abs() < TOLERANCE { 0.0 } else { *n };
            format!("{n:.9}")
        })
        .collect();
    text.join(",")
}

fn snapshot_of(case: &str) -> String {
    let mut e = Editor::default();
    ok(&mut e, "operandi.acs.rigAdd height:2");
    if !case.is_empty() {
        ok(&mut e, &format!("operandi.acs.options {case}"));
    }
    ok(&mut e, "operandi.acs.build");
    let mut out = format!("== case: {case}\n");
    for item in e.scene.items.iter() {
        let mut data = serde_json::to_value(&**item).expect("item json");
        if let Some(t) = data.get_mut("transform").and_then(Value::as_object_mut) {
            t.remove("rotation");
        }
        let mut numbers = Vec::new();
        let shape = take_numbers(data, &mut numbers).to_string();
        let world = e
            .scene
            .world_matrix(item.id)
            .expect("world")
            .to_cols_array();
        let parent = item.parent.map_or("-".into(), |p| p.to_string());
        writeln!(
            out,
            "{} {} parent:{parent} {} | {} | {}",
            item.id,
            item.name,
            fingerprint(&shape),
            list(&numbers),
            list(&world)
        )
        .unwrap();
    }
    let rig = e.scene.character_rigs().last().expect("a rig");
    for (what, parts) in [
        ("guide", &rig.guides),
        ("joint", &rig.joints),
        ("controller", &rig.controllers),
        ("spineRig", &rig.spine_rig),
    ] {
        for p in parts {
            writeln!(out, "{what} {} {}", p.role, p.item).unwrap();
        }
    }
    writeln!(out, "options {:?}", rig.options).unwrap();
    out
}

/// Whether two snapshot lines match: text exactly, numbers within
/// `TOLERANCE`.
fn same(was: &str, now: &str) -> bool {
    let (wp, np): (Vec<&str>, Vec<&str>) = (was.split(" | ").collect(), now.split(" | ").collect());
    if wp.len() != np.len() || wp[0] != np[0] {
        return false;
    }
    wp[1..].iter().zip(&np[1..]).all(|(a, b)| {
        let (a, b): (Vec<&str>, Vec<&str>) = (a.split(',').collect(), b.split(',').collect());
        a.len() == b.len()
            && a.iter()
                .zip(&b)
                .all(|(x, y)| match (x.parse::<f64>(), y.parse::<f64>()) {
                    (Ok(x), Ok(y)) => (x - y).abs() <= TOLERANCE,
                    _ => x == y,
                })
    })
}

#[test]
fn the_built_biped_matches_the_snapshot() {
    let now: String = CASES.iter().map(|c| snapshot_of(c)).collect();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/acs3-biped-snapshot.txt");
    if std::env::var_os("OPERANDI_SNAPSHOT_WRITE").is_some() {
        std::fs::write(&path, &now).expect("write snapshot");
        return;
    }
    let was = std::fs::read_to_string(&path).expect("snapshot file");
    let (wl, nl): (Vec<&str>, Vec<&str>) = (was.lines().collect(), now.lines().collect());
    let differs = |i: usize| match (wl.get(i), nl.get(i)) {
        (Some(a), Some(b)) => !same(a, b),
        _ => true,
    };
    if let Some(i) = (0..wl.len().max(nl.len())).find(|&i| differs(i)) {
        panic!(
            "the built Biped changed; first difference at line {}:\n was: {:?}\n now: {:?}",
            i + 1,
            wl.get(i),
            nl.get(i)
        );
    }
}
