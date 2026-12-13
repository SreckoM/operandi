//! Old-vs-new check for the Auto Rig Biped: builds the ACS3 Biped with a
//! few option sets and compares every item it makes (id, name, parent and
//! a fingerprint of all its data, numbers to a millionth) and the rig's part roles with a
//! snapshot taken from the code before a refactor
//! (`tests/fixtures/acs3-biped-snapshot.txt`).
//!
//! A refactor of the Biped's build (the module system, split-when-touched
//! splits) must leave this test passing untouched. A change that means to
//! change the built Biped regenerates the snapshot with
//! `OPERANDI_SNAPSHOT_WRITE=1` and says so in its pull request.
use operandi_core::*;
use std::fmt::Write as _;
use std::hash::{Hash, Hasher};

/// Option sets built on top of `operandi.acs.rigAdd`; empty = defaults.
const CASES: [&str; 4] = [
    "",
    "spine:5 neck:3 upperArmTwist:0 forearmTwist:4 thighTwist:1 shinTwist:0",
    "spine:2 neck:1 upperArmTwist:15 forearmTwist:0 thighTwist:0 shinTwist:15",
    "spine:15 neck:4",
];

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

/// Decimal places kept of every number before fingerprinting. Trig in
/// the joint alignment differs between platforms' maths libraries in the
/// last bits (macOS vs Linux), so exact values would not match across
/// machines; a millionth is far below anything a refactor could hide.
const PLACES: i32 = 6;

/// `value` with every number rounded to `PLACES` (and -0 as 0).
fn rounded(value: serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match value {
        Value::Number(n) if n.is_f64() => {
            let scale = 10f64.powi(PLACES);
            let r = (n.as_f64().unwrap_or(0.0) * scale).round() / scale;
            serde_json::json!(if r == 0.0 { 0.0 } else { r })
        }
        Value::Array(a) => Value::Array(a.into_iter().map(rounded).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, rounded(v))).collect()),
        v => v,
    }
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
        let data = rounded(serde_json::to_value(&**item).expect("item json")).to_string();
        let parent = item.parent.map_or("-".into(), |p| p.to_string());
        writeln!(
            out,
            "{} {} parent:{parent} {}",
            item.id,
            item.name,
            fingerprint(&data)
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
    if was != now {
        let first = was
            .lines()
            .zip(now.lines())
            .position(|(a, b)| a != b)
            .unwrap_or(was.lines().count().min(now.lines().count()));
        panic!(
            "the built Biped changed; first difference at line {}:\n was: {:?}\n now: {:?}",
            first + 1,
            was.lines().nth(first),
            now.lines().nth(first)
        );
    }
}
