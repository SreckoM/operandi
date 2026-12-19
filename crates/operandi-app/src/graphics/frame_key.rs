//! Telling whether a view's picture would come out the same as the one it
//! already holds (GitHub #510).
//!
//! egui repaints the whole window on every pointer move, and each 3D view
//! then drew its whole picture again (shadows, fills, wire, 4× samples)
//! even when the pointer was over another panel and nothing in the view
//! had changed: about half an M4's graphics card for moving the mouse.
//!
//! `ViewportGpu::draw` asks for a [`frame_key`] first: one number worked
//! out from everything the draw is given. When it equals the key of the
//! picture the view's target already holds, that picture is shown again
//! and nothing is sent to the card.
//!
//! The rule that keeps this safe: **everything a draw reads goes into the
//! key.** Each struct a draw is given is taken apart here field by field
//! with no `..`, so a new field doesn't compile until the key accounts for
//! it. Big lists kept on the card are named by their generation
//! (gpu_scene.rs `fresh_generation`: app-wide, never reused), this frame's
//! own small lists by their contents. What the key can't see into makes it
//! `None`, and the view draws as before: Storm's picture and item kinds
//! (volumes, splats), whose data is their renderers' own.
use crate::backdrop_gpu;
use crate::environment_gpu::SkyDraw;
use crate::gpu::{Look, Vertex, WorldDraw};
use crate::gpu_scene::{EdgeVertex, ItemGeometry, WorldVertex};
use crate::grid::PlaneGrid;
use operandi_core::fxhash::FxHasher;
use std::hash::Hasher;

/// Everything one `ViewportGpu::draw` is given.
pub(crate) struct FrameInputs<'a> {
    pub size: [u32; 2],
    pub triangles: &'a [Vertex],
    pub edges: &'a [Vertex],
    pub grids: &'a [PlaneGrid],
    pub backdrops: &'a backdrop_gpu::Frame,
    pub sky: Option<&'a SkyDraw>,
    pub world: Option<&'a WorldDraw>,
    /// The view shows Storm's picture this frame.
    pub storm: bool,
}

/// The key of the picture `inputs` would draw, or `None` when the picture
/// can't be vouched for and must be drawn. `card` is what the draw reads
/// besides its inputs (`ViewportGpu::card_state`).
pub(crate) fn frame_key(inputs: &FrameInputs, card: u64) -> Option<u64> {
    let FrameInputs {
        size,
        triangles,
        edges,
        grids,
        backdrops,
        sky,
        world,
        storm,
    } = inputs;
    if *storm {
        return None;
    }
    let mut key = Key::default();
    key.word(card);
    key.words(size);
    key.vertices(triangles);
    key.vertices(edges);
    key.count(grids.len());
    for PlaneGrid { data } in *grids {
        key.count(data.len());
        key.floats(data);
    }
    key.backdrops(backdrops);
    key.flag(sky.is_some());
    if let Some(sky) = sky {
        key.sky(sky);
    }
    key.flag(world.is_some());
    if let Some(world) = world {
        key.world(world)?;
    }
    Some(key.0.finish())
}

/// The running key. FxHash's multiply-rotate mix: a changed word always
/// changes the key, and it costs about a nanosecond a word, which matters
/// for a frame's own lists (a big scene's stand-in boxes are over a
/// hundred thousand corners).
#[derive(Default)]
struct Key(FxHasher);

impl Key {
    fn word(&mut self, word: u64) {
        self.0.write_u64(word);
    }
    fn words(&mut self, words: &[u32]) {
        for word in words {
            self.0.write_u32(*word);
        }
    }
    fn count(&mut self, count: usize) {
        self.0.write_u64(count as u64);
    }
    fn flag(&mut self, flag: bool) {
        self.0.write_u32(u32::from(flag));
    }
    /// Floats by their bits: equal keys mean the same bits were drawn.
    fn floats(&mut self, floats: &[f32]) {
        for f in floats {
            self.0.write_u32(f.to_bits());
        }
    }
    fn doubles(&mut self, doubles: &[f64]) {
        for d in doubles {
            self.0.write_u64(d.to_bits());
        }
    }
    fn bytes4(&mut self, bytes: [u8; 4]) {
        self.0.write_u32(u32::from_le_bytes(bytes));
    }
    fn matrix(&mut self, matrix: &glam::Mat4) {
        self.floats(&matrix.to_cols_array());
    }
    fn ids(&mut self, ids: &std::collections::BTreeSet<u64>) {
        self.count(ids.len());
        for id in ids {
            self.word(*id);
        }
    }
    /// A small struct through its `Debug` text, which shows every field
    /// (and floats exactly), so a field added later is in the key the day
    /// it is added.
    fn shown(&mut self, value: &impl std::fmt::Debug) {
        let text = format!("{value:?}");
        self.count(text.len());
        for chunk in text.as_bytes().chunks(8) {
            let mut word = [0; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.word(u64::from_le_bytes(word));
        }
    }
    fn vertices(&mut self, vertices: &[Vertex]) {
        self.count(vertices.len());
        for Vertex { position, color } in vertices {
            self.floats(position);
            self.bytes4(color.to_array());
        }
    }
    fn fill(&mut self, fill: &[WorldVertex]) {
        self.count(fill.len());
        for v in fill {
            let WorldVertex {
                position,
                normal,
                color,
                map,
                uv,
                program,
                tint,
            } = v;
            let crate::gpu_scene::Tint { weight, distortion } = tint;
            self.floats(position);
            self.floats(normal);
            self.bytes4(color.to_array());
            self.bytes4(map.to_array());
            self.floats(uv);
            self.0.write_u32(*program);
            self.bytes4(*weight);
            self.bytes4(*distortion);
        }
    }
    fn strokes(&mut self, strokes: &[EdgeVertex]) {
        self.count(strokes.len());
        for v in strokes {
            let EdgeVertex {
                a,
                b,
                end,
                side,
                width,
                color,
                uses,
                sides,
                always,
                crowded,
            } = v;
            self.floats(a);
            self.floats(b);
            self.floats(&[*end, *side, *width, *uses]);
            self.bytes4(color.to_array());
            self.floats(&sides[0]);
            self.floats(&sides[1]);
            self.flag(*always);
            self.flag(*crowded);
        }
    }
    fn backdrops(&mut self, frame: &backdrop_gpu::Frame) {
        let backdrop_gpu::Frame {
            camera,
            items,
            over_meshes,
            overlay,
        } = frame;
        self.floats(camera);
        self.flag(*over_meshes);
        self.flag(*overlay);
        self.count(items.len());
        for item in items {
            let backdrop_gpu::Draw {
                corners,
                pixels,
                flip,
                invert,
                blend,
                contrast,
                brightness,
                transparency,
            } = item;
            for corner in corners {
                self.doubles(&corner.to_array());
            }
            // Unique per decode (backdrop_gpu.rs `Pixels`).
            self.word(pixels.key);
            self.flag(*flip);
            self.flag(*invert);
            self.flag(*blend);
            self.floats(&[*contrast, *brightness, *transparency]);
        }
    }
    fn sky(&mut self, sky: &SkyDraw) {
        let SkyDraw {
            picture,
            to_image,
            intensity,
            opacity,
            invert,
        } = sky;
        // Unique per decode (environment_gpu.rs `SkyPicture`).
        self.word(picture.key);
        self.floats(to_image);
        self.floats(&[*intensity, *opacity]);
        self.flag(*invert);
    }
    /// The meshes kept on the card and this frame's overlay. `None` for
    /// item kinds, whose payload only their renderer can read.
    fn world(&mut self, world: &WorldDraw) -> Option<()> {
        let WorldDraw {
            camera,
            progressive,
            raster_samples,
            looks,
            items,
            overlay,
            polygon_hover,
            overlay_look,
            dots,
            replica_boxes,
            instances,
            seams,
            lights,
            shadows,
            display_override,
            xray_items,
            xray_edges,
            outline,
            whole_selected,
            whole_rollover,
            outlined,
            outlined_rollover,
            outline_width,
            materials,
            env_picture,
            topology,
            kinds,
        } = world;
        if !kinds.is_empty() {
            return None;
        }
        self.floats(camera);
        self.flag(progressive.is_some());
        if let Some(sampling) = progressive {
            self.count(sampling.frames as usize);
            self.flag(sampling.subpixel);
            self.flag(sampling.aperture.is_some());
            if let Some(aperture) = sampling.aperture {
                self.floats(&aperture.key());
            }
        }
        self.word(u64::from(raster_samples.unwrap_or_default()));
        for look in looks {
            let _: &Look = look;
            self.shown(look);
        }
        self.count(items.len());
        // The geometry is the generation's; a patch only ever comes with
        // a new generation.
        for (id, generation, _geometry, patch, group, matrix) in items {
            self.word(*id);
            self.word(*generation);
            self.flag(patch.is_some());
            self.0.write_u32(*group as u32);
            self.matrix(matrix);
        }
        self.overlay(overlay);
        self.flag(polygon_hover.is_some());
        if let Some(face) = polygon_hover {
            self.shown(face);
        }
        self.0.write_u32(*overlay_look as u32);
        self.count(dots.len());
        for (id, generation, _dots, matrix, first_selected) in dots {
            self.word(*id);
            self.word(*generation);
            self.matrix(matrix);
            self.0.write_u32(*first_selected);
        }
        self.count(replica_boxes.len());
        for list in replica_boxes {
            let crate::viewport::replica_boxes::BoxList {
                id,
                generation,
                strokes: _,
                rep: _,
                matrix,
                mark,
            } = list;
            self.word(*id);
            self.word(*generation);
            self.matrix(matrix);
            self.0.write_u32(*mark as u32);
        }
        self.count(instances.len());
        for list in instances {
            self.word(list.id);
            self.word(list.key);
        }
        self.count(seams.len());
        for (id, generation, _strokes, matrix) in seams {
            self.word(*id);
            self.word(*generation);
            self.matrix(matrix);
        }
        self.count(lights.len());
        for light in lights {
            self.flag(light.casts);
            for row in light.rows {
                self.floats(&row);
            }
        }
        self.flag(*shadows);
        self.count(display_override.index());
        self.count(xray_items.len());
        for id in xray_items {
            self.word(*id);
        }
        self.strokes(xray_edges);
        self.flag(*outline);
        self.ids(whole_selected);
        self.ids(whole_rollover);
        self.ids(outlined);
        self.ids(outlined_rollover);
        self.floats(&[*outline_width]);
        // "Changes whenever anything below does" (gpu_scene.rs).
        self.word(materials.as_ref().map_or(0, |m| m.generation));
        self.word(env_picture.as_ref().map_or(0, |p| p.key));
        self.flag(*topology);
        Some(())
    }
    /// The rollover overlay: the draw sends its fill and its edges
    /// (`ViewportGpu::overlay_buffers`), nothing else of it.
    fn overlay(&mut self, overlay: &ItemGeometry) {
        self.fill(&overlay.fill);
        self.strokes(&overlay.edges);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;

    fn world() -> WorldDraw {
        let look = Look::of(crate::view_display::Group::default());
        WorldDraw {
            progressive: None,
            raster_samples: None,
            camera: [0.5; 24],
            looks: [look, look],
            items: vec![(
                7,
                100,
                std::sync::Arc::new(ItemGeometry::default()),
                None,
                crate::gpu::LookGroup::Active,
                glam::Mat4::IDENTITY,
            )],
            overlay: ItemGeometry::default(),
            overlay_look: crate::gpu::LookGroup::Active,
            polygon_hover: None,
            dots: Vec::new(),
            replica_boxes: Vec::new(),
            instances: Vec::new(),
            seams: Vec::new(),
            lights: Vec::new(),
            shadows: false,
            display_override: crate::view::advanced_view::DisplayOverride::None,
            xray_items: Vec::new(),
            xray_edges: Vec::new(),
            outline: false,
            whole_selected: Default::default(),
            whole_rollover: Default::default(),
            outlined: Default::default(),
            outlined_rollover: Default::default(),
            outline_width: 2.,
            materials: None,
            env_picture: None,
            topology: false,
            kinds: Vec::new(),
        }
    }

    /// The key of `world` in a 640 × 480 view with one triangle corner of
    /// `colour` in this frame's own list.
    fn key_with(world: &WorldDraw, colour: Color32, size: [u32; 2], card: u64) -> Option<u64> {
        let triangles = [Vertex {
            position: [0., 1., 2.],
            color: colour,
        }];
        frame_key(
            &FrameInputs {
                size,
                triangles: &triangles,
                edges: &[],
                grids: &[],
                backdrops: &backdrop_gpu::Frame::default(),
                sky: None,
                world: Some(world),
                storm: false,
            },
            card,
        )
    }
    fn key(world: &WorldDraw) -> Option<u64> {
        key_with(world, Color32::WHITE, [640, 480], 0)
    }

    #[test]
    fn the_same_frame_has_the_same_key() {
        let base = key(&world());
        assert!(base.is_some());
        assert_eq!(base, key(&world()));
    }

    #[test]
    fn anything_a_draw_reads_changes_the_key() {
        let base = key(&world());
        let changed = |name: &str, change: &dyn Fn(&mut WorldDraw)| {
            let mut w = world();
            change(&mut w);
            assert_ne!(key(&w), base, "{name}");
        };
        changed("the camera", &|w| w.camera[3] = 0.75);
        changed("a look", &|w| w.looks[1].opacity = 0.25);
        changed("a look's style", &|w| {
            w.looks[0].style = crate::view_display::Style::Wireframe;
        });
        changed("an item's geometry", &|w| w.items[0].1 = 101);
        changed("an item's place", &|w| {
            w.items[0].5 = glam::Mat4::from_translation(glam::Vec3::X);
        });
        changed("an item's group", &|w| {
            w.items[0].4 = crate::gpu::LookGroup::Inactive;
        });
        changed("an item gone", &|w| w.items.clear());
        changed("the rollover", &|w| {
            w.overlay.edges.push(EdgeVertex {
                a: [0.; 3],
                b: [1.; 3],
                end: 0.,
                side: 1.,
                width: 1.,
                color: Color32::RED,
                uses: 1.,
                sides: [[0.; 3]; 2],
                always: false,
                crowded: false,
            });
        });
        changed("the light", &|w| {
            w.lights = crate::graphics::viewport_lighting::lights(
                &operandi_core::Scene::default(),
                None,
                false,
                glam::Vec3::Y,
            )
        });
        changed("shadows", &|w| w.shadows = true);
        changed("the selected item", &|w| {
            w.whole_selected.insert(7);
        });
        changed("the item rolled over", &|w| {
            w.whole_rollover.insert(7);
        });
        changed("an outlined item", &|w| {
            w.outlined.insert(7);
        });
        changed("the x-ray", &|w| w.xray_items.push(7));
        changed("the outline", &|w| w.outline = true);
        changed("topology mode", &|w| w.topology = true);
        // Outside the world: this frame's own lists, the view's size and
        // what the card itself holds.
        let w = world();
        assert_ne!(key_with(&w, Color32::RED, [640, 480], 0), base, "a colour");
        assert_ne!(key_with(&w, Color32::WHITE, [641, 480], 0), base, "size");
        assert_ne!(key_with(&w, Color32::WHITE, [640, 480], 1), base, "card");
    }

    #[test]
    fn the_same_ids_in_different_sets_have_different_keys() {
        // Selected and rolled over mustn't fold to the same key.
        let mut selected = world();
        selected.whole_selected.insert(7);
        let mut rolled = world();
        rolled.whole_rollover.insert(7);
        assert_ne!(key(&selected), key(&rolled));
    }

    #[test]
    fn storm_and_item_kinds_always_draw() {
        let mut w = world();
        w.kinds.push(crate::item_kinds_gpu::KindDraw {
            kind: "volume",
            item: 9,
            world: glam::DMat4::IDENTITY,
            selected: false,
            payload: std::sync::Arc::new(()),
        });
        assert_eq!(key(&w), None, "an item kind's data is its renderer's");
        let storm = frame_key(
            &FrameInputs {
                size: [640, 480],
                triangles: &[],
                edges: &[],
                grids: &[],
                backdrops: &backdrop_gpu::Frame::default(),
                sky: None,
                world: None,
                storm: true,
            },
            0,
        );
        assert_eq!(storm, None, "Storm's picture is its own");
    }
}
