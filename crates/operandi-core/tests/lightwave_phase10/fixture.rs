use glam::{DVec2, DVec3};
use operandi_core::interchange::lw_link::sync::{Channel, Side};
use operandi_core::interchange::{self, ExportFormat};
use operandi_core::shader_tree::NodeKind;
use operandi_core::{Editor, Face, Item, Material, Mesh, Scene};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const CHANNELS: &str = "geometry,uv,weights,morphs,materials";
pub const LAYERS: [&str; 2] = ["Body", "Trim"];
const UV: &str = "Unwrap seam";
const WEIGHT: &str = "Arm Weight";
const MORPH: &str = "Smile Wide";
pub const SURFACES: [&str; 2] = ["Copper", "Paint"];

fn point(x: usize, y: usize, stride: usize) -> u32 {
    (y * stride + x) as u32
}

fn grid(side: usize, z: f64) -> Mesh {
    let stride = side + 1;
    let mut mesh = Mesh::default();
    for y in 0..stride {
        for x in 0..stride {
            mesh.vertices.push(DVec3::new(x as f64, y as f64, z));
        }
    }
    let mut uv = Vec::new();
    for y in 0..side {
        for x in 0..side {
            let corners = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)];
            let vertices = corners.iter().map(|&(x, y)| point(x, y, stride)).collect();
            mesh.faces.push(Face {
                vertices,
                uv: None,
                material: SURFACES[(x + y) % 2].into(),
                smooth: false,
                part: None,
                material_label: None,
            });
            uv.push(
                corners
                    .map(|(x, y)| Some(DVec2::new(x as f64, y as f64) / side as f64))
                    .to_vec(),
            );
        }
    }
    uv[0][1] = Some(DVec2::new(0.75, 0.125));
    mesh.uv_maps.insert(UV.into(), uv);
    mesh.attributes
        .point_weights
        .insert(WEIGHT.into(), [(1, 0.25), (2, 0.75)].into());
    mesh.attributes.relative_morphs.insert(
        MORPH.into(),
        [(2, DVec3::Z * 0.125), (3, DVec3::X * 0.25)].into(),
    );
    mesh
}

fn new_layer(scene: &mut Scene, name: &str, side: usize, z: f64) -> u64 {
    scene.new_mesh_named(Some(name.into())).unwrap();
    let id = scene.selection.item.unwrap();
    scene.item_mut(id).unwrap().mesh = grid(side, z).into();
    id
}

pub fn named<'a>(scene: &'a Scene, name: &str) -> &'a Item {
    scene.items.iter().find(|item| item.name == name).unwrap()
}

pub fn author(side: usize) -> Scene {
    let mut scene = Scene::default();
    for (tag, roughness) in SURFACES.into_iter().zip([0.25, 0.75]) {
        scene
            .shader_tree
            .ensure_material(tag, &Material::default())
            .unwrap();
        let index = material(&scene, tag);
        let NodeKind::Material(values) = &mut scene.shader_tree.nodes[index].kind else {
            panic!("expected a material for {tag}");
        };
        values.roughness = roughness;
    }
    for (i, name) in LAYERS.into_iter().enumerate() {
        new_layer(
            &mut scene,
            name,
            if i == 0 { side } else { 2 },
            2.0 * i as f64,
        );
    }
    scene
}

pub fn export(scene: &Scene, path: &Path) {
    assert!(!path.exists(), "use a fresh generated object");
    let report = interchange::export(path, scene, ExportFormat::Lwo3).unwrap();
    assert_eq!(report.items, scene.items.len());
    assert_eq!(
        report.polygons,
        scene
            .items
            .iter()
            .map(|i| i.mesh.faces.len())
            .sum::<usize>()
    );
}

pub fn write(path: &Path, bytes: &[u8]) {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .unwrap()
        .write_all(bytes)
        .unwrap();
}

#[derive(Clone)]
pub struct Pair {
    pub object: PathBuf,
    pub shot: PathBuf,
}

impl Pair {
    pub fn at(dir: &Path, stem: &str) -> Self {
        Self {
            object: dir.join(format!("{stem}.lwo")),
            shot: dir.join(format!("{stem}.lws")),
        }
    }

    pub fn checkpoint(&self, number: u32) -> Self {
        Self::at(
            self.object.parent().unwrap(),
            &format!(
                "{}-checkpoint-{number:032x}",
                self.object.file_stem().unwrap().to_str().unwrap(),
            ),
        )
    }

    pub fn shot_text(&self, absolute: bool) -> String {
        let object = if absolute {
            self.object.to_str().unwrap().replace('\\', "/")
        } else {
            self.object
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .to_owned()
        };
        format!(
            concat!(
                "LWSC\r\n8\r\nFirstFrame 0\r\nLastFrame 24\r\nFramesPerSecond 24\r\n",
                "LoadObjectLayer 1 10000000 {0}\r\n",
                "ObjectMotion\r\nNumChannels 9\r\nChannel 0\r\n{{ Envelope\r\n  2\r\n  Key 0 0 3 0 0 0 0 0 0\r\n  Key 2 1 3 0 0 0 0 0 0\r\n  Behaviors 1 1\r\n}}\r\n",
                "LoadObjectLayer 2 10000001 {0}\r\n",
                "LoadObjectLayer 1 10000002 {0}\r\nParentItem 10000000\r\n",
                "LoadObjectLayer 1 10000003 Neighbor.lwo\r\n",
            ),
            object
        )
    }

    pub fn stage(&self, scene: &Scene) {
        export(scene, &self.object);
        write(&self.shot, self.shot_text(false).as_bytes());
    }

    pub fn read(&self) -> [Vec<u8>; 2] {
        [
            fs::read(&self.object).unwrap(),
            fs::read(&self.shot).unwrap(),
        ]
    }
}

pub fn start(dir: &Path, side: usize) -> (Scene, Editor, Pair, u64) {
    let source = author(side);
    let pair = Pair::at(dir, "Shot");
    pair.stage(&source);
    let mut control = Scene::default();
    new_layer(&mut control, "Neighbor", 2, 10.0);
    export(&control, &dir.join("Neighbor.lwo"));
    let mut editor = Editor::default();
    let untouched = new_layer(&mut editor.scene, "Native Only", 2, 20.0);
    for face in editor
        .scene
        .item_mut(untouched)
        .unwrap()
        .mesh
        .faces
        .iter_mut()
    {
        face.material = "NativeOnly".into();
    }
    editor
        .lwo_link("import", &pair.object, Some(&pair.shot), CHANNELS, false)
        .unwrap();
    let id = named(&editor.scene, "Body").id;
    editor.scene.select_item(Some(id));
    assert_eq!(editor.scene.items.len(), LAYERS.len() + 1);
    (source, editor, pair, untouched)
}

fn material(scene: &Scene, tag: &str) -> usize {
    let id = scene.shader_tree.material_for_tag(tag).unwrap();
    scene
        .shader_tree
        .nodes
        .iter()
        .position(|node| node.id == id)
        .unwrap()
}

fn material_value(scene: &Scene, tag: &str) -> (f64, f64) {
    let NodeKind::Material(m) = &scene.shader_tree.nodes[material(scene, tag)].kind else {
        panic!("expected a material for {tag}");
    };
    (m.roughness, m.metallic)
}

pub fn edit(scene: &mut Scene, channel: Channel, step: u32) {
    let val = (step as f64 + 1.) / 64.;
    if channel == Channel::Materials {
        let index = material(scene, "Copper");
        let NodeKind::Material(m) = &mut scene.shader_tree.nodes[index].kind else {
            panic!("expected Copper material");
        };
        m.roughness = val;
        m.metallic = 1.0 - val;
        return;
    }
    for (i, name) in LAYERS.into_iter().enumerate() {
        let id = named(scene, name).id;
        let mesh = &mut scene.item_mut(id).unwrap().mesh;
        match channel {
            Channel::Geometry => mesh.vertices[0].z = i as f64 * 2.0 + val,
            Channel::Uv => mesh.uv_maps.get_mut(UV).unwrap()[0][1] = Some(DVec2::new(val, 0.875)),
            Channel::Weights => {
                *mesh
                    .attributes
                    .point_weights
                    .get_mut(WEIGHT)
                    .unwrap()
                    .get_mut(&1)
                    .unwrap() = val
            }
            Channel::Morphs => {
                *mesh
                    .attributes
                    .relative_morphs
                    .get_mut(MORPH)
                    .unwrap()
                    .get_mut(&2)
                    .unwrap() = DVec3::Z * val
            }
            Channel::Materials => unreachable!(),
        }
    }
}

pub fn direction(channel: Channel, step: u32) -> Side {
    match channel {
        Channel::Geometry | Channel::Weights | Channel::Materials if step.is_multiple_of(2) => {
            Side::Operandi
        }
        Channel::Uv | Channel::Morphs if !step.is_multiple_of(2) => Side::Operandi,
        _ => Side::Layout,
    }
}

pub fn compare(actual: &Scene, expected: &Scene) {
    for name in LAYERS {
        let actual = &named(actual, name).mesh;
        let expected = &named(expected, name).mesh;
        assert_eq!(
            actual.vertices.len(),
            expected.vertices.len(),
            "{name} points"
        );
        for (actual, expected) in actual.vertices.iter().zip(&expected.vertices) {
            assert_eq!(actual, expected, "{name} ordered positions");
        }
        assert_eq!(actual.faces.len(), expected.faces.len(), "{name} faces");
        for (actual, expected) in actual.faces.iter().zip(expected.faces.iter()) {
            assert_eq!(actual.vertices, expected.vertices, "{name} corner indices");
            assert_eq!(actual.material, expected.material, "{name} surface tag");
            assert_eq!(actual.smooth, expected.smooth, "{name} smoothing");
        }
        assert_eq!(
            *actual.uv_maps, *expected.uv_maps,
            "{name} named corner UVs"
        );
        let uv = &actual.uv_maps[UV];
        assert_eq!(actual.faces[0].vertices[1], actual.faces[1].vertices[0]);
        assert_ne!(uv[0][1], uv[1][0], "{name} UV seam at shared point");
        assert_eq!(
            actual.attributes.point_weights, expected.attributes.point_weights,
            "{name} sparse weights"
        );
        assert_eq!(
            actual.attributes.relative_morphs, expected.attributes.relative_morphs,
            "{name} sparse morphs"
        );
    }
    for tag in SURFACES {
        assert_eq!(
            material_value(actual, tag),
            material_value(expected, tag),
            "{tag} material"
        );
    }
}
