use super::*;
use std::fs;

fn fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("Body one.lwo");
    let new = dir.path().join("Edited object.lwo");
    fs::write(&old, []).unwrap();
    (dir, old, new)
}

#[test]
fn all_instances_retarget_only_filename_bytes() {
    let (dir, old, new) = fixture();
    let path = old.to_str().unwrap();
    let copy = new.to_str().unwrap().replace('\\', "/");
    let shot = |first: &str, second: &str| {
        format!("LWSC\r\n8\r\nLoadObjectLayer 2 1000000A \"{first}\"\r\nAddBone 40000000\r\n{{ Envelope\r\n  Key 1 0.5\r\n}}\r\nPlugin Custom 1 X\r\nLoadObjectLayer 1 1000000A {path}\r\nEndPlugin\r\nLoadObjectLayer 1 10000001 other.lwo\r\nLoadObjectLayer 1  10000002  {second}  ").into_bytes()
    };
    let input = shot(path, "Body one.lwo");
    assert_eq!(
        targets(&input, &old, dir.path()).unwrap(),
        ["10000002:1", "1000000a:2"]
    );
    assert_eq!(
        stage(&input, &old, &new, dir.path()).unwrap(),
        shot(&copy, &copy)
    );
}

#[cfg(unix)]
#[test]
fn mac_root_and_opaque_bytes_are_preserved() {
    let (dir, old, new) = fixture();
    let shot = |path: &Path| {
        let mut bytes = b"LWSC\n8\nPlugin Example\n\xff\xfe\nEndPlugin\n".to_vec();
        bytes.extend(
            format!(
                "LoadObjectLayer 1 10000000 :{}\n",
                path.strip_prefix("/").unwrap().display()
            )
            .as_bytes(),
        );
        bytes
    };
    assert_eq!(
        stage(&shot(&old), &old, &new, dir.path()).unwrap(),
        shot(&new)
    );
}

#[test]
fn reject_missing_targets_and_ambiguous_identity() {
    let (dir, old, new) = fixture();
    let valid = "LoadObjectLayer 1 10000000 Body one.lwo";
    for bad in [
        "LoadObject Body one.lwo",
        "LoadObjectLayer 1 Body one.lwo",
        "LoadObjectLayer 0 10000000 Body one.lwo",
        "LoadObjectLayer 1 10000001 ../Body one.lwo",
        "AddNullObject 10000000 Duplicate",
        "LoadObjectLayer 1 10000000 Another.lwo",
        "LoadObjectLayer 1 10000001 Edited object.lwo",
        "Plugin Unclosed",
        "{ Envelope",
    ] {
        let scene = format!("LWSC\n8\n{valid}\n{bad}\n");
        assert!(
            stage(scene.as_bytes(), &old, &new, dir.path()).is_err(),
            "{bad}"
        );
    }
    let unlinked = b"LWSC\n8\nLoadObjectLayer 1 10000000 different.lwo\n";
    assert!(targets(unlinked, &old, dir.path()).is_err());
    let scene = format!("LWSC\n8\n{valid}\n");
    let injected = dir.path().join("new\nAddNullObject X.lwo");
    assert!(stage(scene.as_bytes(), &old, &injected, dir.path()).is_err());
    fs::remove_file(&old).unwrap();
    assert!(targets(scene.as_bytes(), &old, dir.path()).is_err());
}

#[test]
fn ambiguous_relative_reference_is_rejected() {
    let (dir, old, _) = fixture();
    let scenes = dir.path().join("Scenes");
    fs::create_dir(&scenes).unwrap();
    fs::write(scenes.join("Body one.lwo"), []).unwrap();
    let shot = b"LWSC\n8\nLoadObjectLayer 1 10000000 Body one.lwo\n";
    assert!(targets(shot, &old, &scenes).is_err());
}

#[test]
#[ignore = "Set OPERANDI_LW_STAGE_FIXTURE to the generated 2025 Combined.lws fixture directory"]
fn layout_2025_rig_staging_probe() {
    let dir = PathBuf::from(std::env::var_os("OPERANDI_LW_STAGE_FIXTURE").unwrap());
    let shot = fs::read(dir.join("Combined.lws")).unwrap();
    let old = dir.join("Wired.lwo");
    // Reverse staging validates that its source exists. Reserve a real
    // sibling without depending on an Offset.lwo left by earlier QA.
    let copy = tempfile::Builder::new()
        .suffix(".lwo")
        .tempfile_in(&dir)
        .unwrap();
    let new = copy.path().to_owned();
    assert_eq!(targets(&shot, &old, &dir).unwrap(), ["10000000:1"]);
    let staged = stage(&shot, &old, &new, &dir).unwrap();
    assert_eq!(targets(&staged, &new, &dir).unwrap(), ["10000000:1"]);
    assert_eq!(stage(&staged, &new, &old, &dir).unwrap(), shot);
}
