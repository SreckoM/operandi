use super::*;
use crate::interchange::{ExportReport, import, lwo_write};

fn chunk(id: &Id, data: &[u8]) -> Vec<u8> {
    let mut out = id.to_vec();
    out.extend((data.len() as u32).to_be_bytes());
    out.extend(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
    out
}

fn object(value: f32, swapped: bool, reverse: bool) -> Vec<u8> {
    let mut body = chunk(b"LAYR", &[0; 18]);
    let mut points = vec![0; 36];
    points[..4].copy_from_slice(&value.to_be_bytes());
    body.extend(chunk(b"PNTS", &points));
    body.extend(chunk(b"TEXT", b"unrelated"));
    let mut weight = b"WGHT\0\x01A\0".to_vec();
    let mut indices = [1u16, 2];
    if swapped {
        indices.reverse();
    }
    for point in indices {
        weight.extend(point.to_be_bytes());
        weight.extend(value.to_be_bytes());
    }
    body.extend(chunk(b"VMPA", &[0; 8]));
    body.extend(chunk(b"VMAP", &weight));
    body.extend(chunk(
        b"POLS",
        if reverse {
            b"FACE\0\x03\0\0\0\x02\0\x01"
        } else {
            b"FACE\0\x03\0\0\0\x01\0\x02"
        },
    ));
    form(b"LWO3", &body).unwrap()
}

#[test]
fn lwo_selective_merge_preserves_raw_channels() {
    let base = object(0.25, false, false);
    let incoming = object(0.5, true, false);
    let out = merge(&base, &incoming, &["weights".into()]).unwrap();
    let before = inspect(&base).unwrap();
    let after = inspect(&out).unwrap();
    assert_eq!(before["geometry"], after["geometry"]);
    assert_ne!(before["weights"], after["weights"]);
    assert_eq!(inspect(&incoming).unwrap()["weights"], after["weights"]);
    assert!(out.windows(9).any(|w| w == b"unrelated"));
    assert_eq!(merge(&out, &incoming, &["weights".into()]).unwrap(), out);
}

#[test]
fn map_edits_retain_modeler_attributes_by_name_even_when_reordered() {
    let make = |maps: &[(u8, u8)], value: f32| {
        let mut body = chunk(b"LAYR", &[0; 18]);
        body.extend(chunk(b"PNTS", &[0; 36]));
        for &(name, attr) in maps {
            if attr != 0 {
                body.extend(chunk(b"VMPA", &[0, 0, 0, 0, 0, 0, 0, attr]));
            }
            let mut data = b"TXUV\0\x02".to_vec();
            data.extend([name, 0, 0, 0]);
            data.extend(value.to_be_bytes());
            data.extend([0; 4]);
            body.extend(chunk(b"VMAP", &data));
        }
        body.extend(chunk(b"POLS", b"FACE\0\x03\0\0\0\x01\0\x02"));
        form(b"LWO3", &body).unwrap()
    };
    let base = make(&[(b'A', 6), (b'B', 3)], 0.5);
    let edit = make(&[(b'B', 0), (b'A', 0)], 0.25);
    let updated = merge(&base, &edit, &["uv".into()]).unwrap();
    let chunks = read(&updated[12..]).unwrap();
    let mut pairs = chunks
        .windows(2)
        .filter(|w| &w[0].id == b"VMPA" && &w[1].id == b"VMAP")
        .map(|w| (w[1].data[6], w[0].data[7]))
        .collect::<Vec<_>>();
    pairs.sort_unstable();
    assert_eq!(pairs, [(b'A', 6), (b'B', 3)]);
    assert_eq!(inspect(&updated).unwrap(), inspect(&edit).unwrap());
}

#[test]
fn map_edits_refuse_conflicting_attributes_on_split_records() {
    let incoming = object(0.75, false, false);
    let mut body = Vec::new();
    for c in read(&incoming[12..]).unwrap() {
        match &c.id {
            b"VMPA" => {}
            b"VMAP" => {
                let (header, values) = c.data.split_at(8);
                let (entries, remainder) = values.as_chunks::<6>();
                assert!(remainder.is_empty());
                assert_eq!(entries.len(), 2);
                for (attr, entry) in [3, 6].into_iter().zip(entries) {
                    body.extend(chunk(b"VMPA", &[0, 0, 0, 0, 0, 0, 0, attr]));
                    body.extend(chunk(b"VMAP", &[header, entry].concat()));
                }
            }
            _ => body.extend(c.raw),
        }
    }
    let split = form(b"LWO3", &body).unwrap();
    let edit = object(0.5, false, false);
    let error = merge(&split, &edit, &["weights".into()]).unwrap_err();
    assert!(error.contains("Conflicting attributes"), "{error}");
    assert!(merge(&split, &edit, &["geometry".into()]).is_ok());
}

#[test]
fn lwo_map_order_is_not_a_change_but_winding_is_a_conflict() {
    let base = object(0.25, false, false);
    let same = object(0.25, true, false);
    assert_eq!(inspect(&base).unwrap(), inspect(&same).unwrap());
    assert!(merge(&base, &object(0.25, true, true), &["geometry".into()]).is_err());
    assert!(merge(&base, &same, &["animation".into()]).is_err());
    for n in 0..base.len() {
        assert!(inspect(&base[..n]).is_err());
    }
    assert!(inspect(&object(f32::NAN, true, false)).is_err());
}

#[test]
#[ignore = "Set OPERANDI_LW_WIRED to a generated Layout 2025 object. Optional OPERANDI_LW_MERGED must not exist."]
fn lw_object_wired_probe() {
    let path = std::path::PathBuf::from(std::env::var_os("OPERANDI_LW_WIRED").unwrap());
    let data = std::fs::read(&path).unwrap();
    let mut scene = import(&path).unwrap().scene;
    let item = scene.items.iter_mut().find(|item| item.is_mesh()).unwrap();
    item.mesh.vertices[0].x += 0.125;
    let local = lwo_write::write(
        &scene,
        &mut ExportReport::default(),
        lwo_write::Places::World,
        true,
    )
    .unwrap();
    let old = inspect(&data).unwrap();
    let updated = inspect(&local).unwrap();
    for k in old.keys() {
        eprintln!("{k} unchanged: {}", old[k] == updated[k]);
    }
    let result = merge(&data, &local, &["geometry".into()]).unwrap();
    assert_ne!(result, data);
    let hashes = inspect(&result).unwrap();
    assert_eq!(old["materials"], hashes["materials"]);
    if let Some(dest) = std::env::var_os("OPERANDI_LW_MERGED") {
        use std::io::Write;
        std::fs::File::create_new(dest)
            .unwrap()
            .write_all(&result)
            .unwrap();
    }
}

fn mapped(seam: Option<u16>, value: f32) -> Vec<u8> {
    let src = object(0.25, false, false);
    let mut body = Vec::new();
    for c in read(&src[12..]).unwrap() {
        if &c.id == b"POLS" {
            let mut morph = b"MORF\0\x03Smile\0\0\0".to_vec();
            morph.extend(value.to_be_bytes());
            morph.extend([0; 8]);
            body.extend(chunk(b"VMAP", &morph));
            let mut uv = b"TXUV\0\x02A\0\0\0".to_vec();
            uv.extend([0; 8]);
            body.extend(chunk(b"VMAP", &uv));
        }
        body.extend(c.raw);
    }
    if let Some(point) = seam {
        let mut corner = b"TXUV\0\x02A\0".to_vec();
        corner.extend(point.to_be_bytes());
        corner.extend([0; 2]);
        corner.extend(value.to_be_bytes());
        corner.extend([0; 4]);
        body.extend(chunk(b"VMAD", &corner));
    }
    form(b"LWO3", &body).unwrap()
}

#[test]
fn lwo_seam_add_remove_and_morph_transfer_are_independent() {
    let a = mapped(None, 0.5);
    let b = mapped(Some(0), 0.75);
    let c = merge(&a, &b, &["uv".into()]).unwrap();
    let hashes = inspect(&c).unwrap();
    assert_eq!(hashes["morphs"], inspect(&a).unwrap()["morphs"]);
    assert_eq!(hashes["uv"], inspect(&b).unwrap()["uv"]);
    let d = merge(&c, &b, &["morphs".into()]).unwrap();
    assert_eq!(inspect(&d).unwrap(), inspect(&b).unwrap());
    let undo = merge(&c, &a, &["uv".into()]).unwrap();
    assert_eq!(inspect(&undo).unwrap(), inspect(&a).unwrap());
    assert!(merge(&a, &mapped(Some(3), 1.), &["uv".into()]).is_err());
    let mut renamed = b;
    let i = renamed.windows(5).position(|w| w == b"Smile").unwrap();
    renamed[i] = b'P';
    assert!(merge(&a, &renamed, &["morphs".into()]).is_err());
}
