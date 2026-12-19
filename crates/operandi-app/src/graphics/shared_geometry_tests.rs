//! A big mesh's drawing lists are built once, in the mesh's own space, and
//! every item showing the mesh draws them through its own placement
//! (gpu_scene.rs `OWN_SPACE_POLYGONS`; forum report, 2026-12-02: a
//! 486k-quad model cost 0.3 s and 500 MB of graphics memory per Mesh
//! Instance, and as long again each time one was let go after a drag).
//! The cache's rules run without a graphics card; the frames and pictures
//! on a real (headless) one.
use crate::gpu_scene::{MaterialLooks, OWN_SPACE_POLYGONS, Resident, WorldVertex};
use crate::*;
use glam::DMat4;
use operandi_core::shading::SmoothingSettings;
use operandi_core::{Item, Mesh};
use std::sync::Arc;

/// A wavy grid of just over `OWN_SPACE_POLYGONS` quads.
fn big_mesh() -> Mesh {
    let mesh = wavy_grid((OWN_SPACE_POLYGONS as f64).sqrt().ceil() as u32 + 1);
    assert!(mesh.faces.len() >= OWN_SPACE_POLYGONS);
    mesh
}

/// A wavy grid of `n` by `n` quads.
pub(super) fn wavy_grid(n: u32) -> Mesh {
    let mut mesh = Mesh::default();
    for j in 0..=n {
        for i in 0..=n {
            let (x, y) = (i as f64 / n as f64 - 0.5, j as f64 / n as f64 - 0.5);
            mesh.vertices
                .push(DVec3::new(x, y, 0.15 * (x * 9.).sin() * (y * 7.).cos()));
        }
    }
    for j in 0..n {
        for i in 0..n {
            let a = j * (n + 1) + i;
            mesh.faces.push(Face {
                vertices: vec![a, a + 1, a + n + 2, a + n + 1],
                uv: None,
                material: String::new(),
                smooth: true,
                part: None,
                material_label: None,
            });
        }
    }
    mesh
}

/// A scene of one big mesh and a Mesh Instance of it (the next id up).
fn source_and_instance() -> (operandi_core::Scene, Item, Item) {
    let mut scene = operandi_core::Scene::default();
    scene.new_mesh().unwrap();
    scene.items[0].mesh = big_mesh().into();
    let source = scene.items[0].clone();
    let mut instance = source.clone();
    instance.id = source.id + 1;
    instance.instance_of = Some(source.id);
    scene.items.push(instance.clone());
    (scene, source, instance)
}

/// `item` showing `mesh`.
fn showing(item: &Item, mesh: &operandi_core::MeshSlot) -> Item {
    let mut item = item.clone();
    item.mesh = mesh.clone();
    item
}

/// `mesh` with its first point moved.
fn nudged(mesh: &operandi_core::MeshSlot) -> operandi_core::MeshSlot {
    let mut mesh = (**mesh).clone();
    mesh.vertices[0] += DVec3::new(0.01, 0.02, 0.03);
    mesh.into()
}

/// Tells the cache which mesh each item shows this frame, both instances
/// of `source`, and which items are being edited.
fn begin(resident: &mut Resident, items: &[&Item], source: u64, active: &[u64]) {
    resident.begin_items(
        items.iter().map(|i| (i.id, i.mesh.shared().addr(), source)),
        active.iter().copied(),
        true,
    );
}

fn aside() -> DMat4 {
    DMat4::from_scale_rotation_translation(
        DVec3::new(1.5, 0.5, 2.),
        glam::DQuat::from_rotation_y(0.7),
        DVec3::new(-2., 3., 0.5),
    )
}

/// A plain build of `item` at its own origin, by a cache of its own.
fn fresh(item: &Item) -> Vec<WorldVertex> {
    let s = SmoothingSettings::default();
    let (g, ..) = Resident::default().item(item, DMat4::IDENTITY, None, None, &s);
    g.fill.clone()
}

#[test]
fn instances_draw_one_build_through_their_own_placements() {
    let (_, source, instance) = source_and_instance();
    let s = SmoothingSettings::default();
    let mut resident = Resident::default();
    let at = DMat4::from_translation(DVec3::new(3., 0., 0.));
    // Turned, moved and scaled evenly. (Scaled unevenly, smooth normals
    // are the mesh's own through the placement's inverse transpose, as a
    // drag has always drawn them, not averaged again in the world.)
    let turned = DMat4::from_scale_rotation_translation(
        DVec3::splat(1.5),
        glam::DQuat::from_rotation_y(0.7),
        DVec3::new(-2., 3., 0.5),
    );
    let (a, first, _, da) = resident.item_placed(&source, at, None, None, &s, false);
    let (b, second, patch, db) = resident.item_placed(&instance, turned, None, None, &s, false);
    assert_eq!((resident.builds(), resident.sharing()), (1, (1, 0)));
    assert!(Arc::ptr_eq(&a, &b) && first == second && patch.is_none());
    assert!(a.shared && a.built == DMat4::IDENTITY);
    assert_eq!((da, db), (at.as_mat4(), turned.as_mat4()));
    // One copy of the lists, however many items draw them.
    assert_eq!(resident.bytes(), a.bytes());
    // Drawn through its placement, each is where a build at its place
    // puts it (the reference drawing builds every item at its place).
    crate::gpu_scene::set_reference_drawing(true);
    let placed = Resident::default()
        .item(&instance, turned, None, None, &s)
        .0;
    crate::gpu_scene::set_reference_drawing(false);
    assert!(!placed.shared);
    assert_eq!(placed.fill.len(), b.fill.len());
    let normal = glam::Mat3::from_mat4(db).inverse().transpose();
    for (own, world) in b.fill.iter().zip(&placed.fill) {
        let p = db.transform_point3(glam::Vec3::from(own.position));
        assert!((p - glam::Vec3::from(world.position)).length() < 1e-4);
        let n = (normal * glam::Vec3::from(own.normal)).normalize_or_zero();
        assert!((n - glam::Vec3::from(world.normal)).length() < 1e-4);
        assert_eq!(own.color, world.color);
    }
}

#[test]
fn moving_a_big_mesh_rebuilds_nothing_even_when_the_drag_is_over() {
    let (_, source, _) = source_and_instance();
    let s = SmoothingSettings::default();
    let mut resident = Resident::default();
    resident.begin_frame(1);
    let (built, generation, ..) =
        resident.item_placed(&source, DMat4::IDENTITY, None, None, &s, false);
    for (live, pass) in [(true, 2), (false, 3), (false, 4)] {
        resident.begin_frame(pass);
        let (again, same, patch, d) = resident.item_placed(&source, aside(), None, None, &s, live);
        assert!(Arc::ptr_eq(&built, &again) && same == generation && patch.is_none());
        assert_eq!(d, aside().as_mat4());
        assert!(!resident.deferred());
    }
    assert_eq!(resident.builds(), 1);
}

#[test]
fn mirrored_and_small_meshes_are_still_built_at_their_places() {
    let (_, source, instance) = source_and_instance();
    let s = SmoothingSettings::default();
    let mut resident = Resident::default();
    resident.item_placed(&source, DMat4::IDENTITY, None, None, &s, false);
    // A mirrored instance: its triangles are wound the other way.
    let mirror = DMat4::from_scale(DVec3::new(-1., 1., 1.));
    let (g, _, _, d) = resident.item_placed(&instance, mirror, None, None, &s, false);
    assert!(!g.shared && g.built == mirror && d == glam::Mat4::IDENTITY);
    assert_eq!((resident.builds(), resident.sharing()), (2, (0, 0)));
    // A small mesh: as before.
    let mut small = source.clone();
    small.id += 10;
    small.mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 2).unwrap().into();
    let (g, _, _, d) = resident.item_placed(&small, aside(), None, None, &s, false);
    assert!(!g.shared && g.built == aside() && d == glam::Mat4::IDENTITY);
}

#[test]
fn an_edit_every_instance_shows_patches_the_one_build() {
    let (_, source, instance) = source_and_instance();
    let s = SmoothingSettings::default();
    let mut resident = Resident::default();
    begin(
        &mut resident,
        &[&source, &instance],
        source.id,
        &[source.id],
    );
    resident.item_placed(&source, DMat4::IDENTITY, None, None, &s, false);
    let (_, before, ..) = resident.item_placed(&instance, aside(), None, None, &s, false);
    // The edit is recorded: the source and its instance show the new mesh.
    let mesh = nudged(&source.mesh);
    let (source, instance) = (showing(&source, &mesh), showing(&instance, &mesh));
    begin(
        &mut resident,
        &[&source, &instance],
        source.id,
        &[source.id],
    );
    let (a, generation, patch, _) =
        resident.item_placed(&source, DMat4::IDENTITY, None, None, &s, false);
    assert!(patch.is_some_and(|p| p.from == before) && generation != before);
    let (b, same, patch, _) = resident.item_placed(&instance, aside(), None, None, &s, false);
    assert!(Arc::ptr_eq(&a, &b) && same == generation && patch.is_none());
    assert_eq!((resident.builds(), resident.patches()), (1, 1));
    assert_eq!(resident.sharing(), (1, 0));
    assert!(a.fill == fresh(&source));
}

#[test]
fn a_drag_on_one_instance_leaves_the_others_as_they_were() {
    let (_, source, instance) = source_and_instance();
    let s = SmoothingSettings::default();
    let place = DMat4::IDENTITY;
    let mut resident = Resident::default();
    begin(
        &mut resident,
        &[&source, &instance],
        source.id,
        &[source.id],
    );
    let (shared, first, ..) = resident.item_placed(&source, place, None, None, &s, false);
    resident.item_placed(&instance, aside(), None, None, &s, false);
    // A drag moves a point of the source: only the source shows it yet.
    let dragged = showing(&source, &nudged(&source.mesh));
    begin(
        &mut resident,
        &[&dragged, &instance],
        source.id,
        &[source.id],
    );
    let (own, second, patch, _) = resident.item_placed(&dragged, place, None, None, &s, true);
    // A copy of its own, sent whole: the card's lists are the instance's.
    assert!(patch.is_none() && second != first && !Arc::ptr_eq(&own, &shared));
    assert_eq!((resident.builds(), resident.sharing()), (1, (1, 1)));
    assert!(own.fill == fresh(&dragged));
    let (other, same, patch, _) = resident.item_placed(&instance, aside(), None, None, &s, true);
    assert!(Arc::ptr_eq(&other, &shared) && same == first && patch.is_none());
    assert!(other.fill == fresh(&instance));
    drop((shared, own, other));
    // The drag goes on: its own copy is patched in place.
    let dragged = showing(&dragged, &nudged(&dragged.mesh));
    begin(
        &mut resident,
        &[&dragged, &instance],
        source.id,
        &[source.id],
    );
    let (_, third, patch, _) = resident.item_placed(&dragged, place, None, None, &s, true);
    assert!(patch.is_some_and(|p| p.from == second));
    // Let go: the instance shows the edit too, by a patch of its lists.
    let instance = showing(&instance, &dragged.mesh);
    begin(
        &mut resident,
        &[&dragged, &instance],
        source.id,
        &[source.id],
    );
    let (a, still, patch, _) = resident.item_placed(&dragged, place, None, None, &s, false);
    assert!(still == third && patch.is_none());
    let (b, fourth, patch, _) = resident.item_placed(&instance, aside(), None, None, &s, false);
    assert!(patch.is_some_and(|p| p.from == first) && fourth != third);
    assert!(b.fill == fresh(&instance) && a.fill == b.fill);
    // While it is being edited the source keeps its copy (the next drag
    // copies nothing)...
    assert!(!Arc::ptr_eq(&a, &b));
    assert_eq!((resident.builds(), resident.sharing()), (1, (1, 1)));
    drop((a, b));
    // ...and takes the instance's lists again once it isn't.
    begin(&mut resident, &[&dragged, &instance], source.id, &[]);
    let (a, generation, patch, _) = resident.item_placed(&dragged, place, None, None, &s, false);
    assert!(generation == fourth && patch.is_none());
    assert_eq!((resident.builds(), resident.sharing()), (1, (2, 1)));
    assert_eq!(resident.bytes(), a.bytes());
}

#[test]
fn selecting_polygons_on_one_instance_colours_only_that_one() {
    let (_, source, instance) = source_and_instance();
    let s = SmoothingSettings::default();
    let mut resident = Resident::default();
    begin(
        &mut resident,
        &[&source, &instance],
        source.id,
        &[source.id, instance.id],
    );
    resident.item_placed(&source, DMat4::IDENTITY, None, None, &s, false);
    let (shared, first, ..) = resident.item_placed(&instance, aside(), None, None, &s, false);
    let picked = Some((false, [3u32].into(), Default::default()));
    let (own, second, patch, _) = resident.item_placed(&instance, aside(), picked, None, &s, false);
    assert!(patch.is_none() && second != first && !Arc::ptr_eq(&own, &shared));
    // (A big mesh: its highlight is one record per stroke, as its wire.)
    assert!(own.fill != shared.fill && !own.highlight_strokes.is_empty());
    let (other, same, ..) = resident.item_placed(&source, DMat4::IDENTITY, None, None, &s, false);
    assert!(Arc::ptr_eq(&other, &shared) && same == first);
    assert!(other.highlight.is_empty() && other.highlight_strokes.is_empty());
    assert_eq!((resident.builds(), resident.sharing()), (1, (1, 1)));
}

#[test]
fn an_item_masked_group_keeps_instances_apart() {
    use operandi_core::shader_tree::{
        GroupMask, ItemMask, NewLayer, NodeKind, TagMask, TextureEffect, TextureSource,
    };
    let (mut scene, source, instance) = source_and_instance();
    let s = SmoothingSettings::default();
    let tree = &mut scene.shader_tree;
    let base = tree.material_for_tag("Default").unwrap();
    let group = tree.add(NewLayer::Group, Some(base)).unwrap();
    let constant = tree.add(NewLayer::Constant, Some(group)).unwrap();
    let mut blue = tree.get(constant).unwrap().clone();
    if let NodeKind::Texture(t) = &mut blue.kind {
        t.effect = TextureEffect::DiffuseColor;
        t.source = TextureSource::Constant {
            color: [0., 0., 1.],
            value: 1.,
        };
    }
    tree.replace(blue).unwrap();
    let mask = |scene: &mut operandi_core::Scene, item: ItemMask| {
        let mut node = scene.shader_tree.get(group).unwrap().clone();
        node.kind = NodeKind::Group(GroupMask {
            item,
            tag: TagMask::All,
            ..Default::default()
        });
        scene.shader_tree.replace(node).unwrap();
    };
    // Blue on the instance alone: lists of its own.
    mask(&mut scene, ItemMask::Item(instance.id));
    let mut resident = Resident::default();
    resident.set_materials(MaterialLooks::of(&scene));
    let (a, ..) = resident.item_placed(&source, DMat4::IDENTITY, None, None, &s, false);
    let (b, ..) = resident.item_placed(&instance, aside(), None, None, &s, false);
    assert_eq!((resident.builds(), resident.sharing()), (2, (0, 0)));
    assert!(a.fill[0].color != b.fill[0].color);
    // Blue on every item: one build again.
    mask(&mut scene, ItemMask::All);
    let mut resident = Resident::default();
    resident.set_materials(MaterialLooks::of(&scene));
    let (a, ..) = resident.item_placed(&source, DMat4::IDENTITY, None, None, &s, false);
    let (b, ..) = resident.item_placed(&instance, aside(), None, None, &s, false);
    assert_eq!((resident.builds(), resident.sharing()), (1, (1, 0)));
    assert!(Arc::ptr_eq(&a, &b));
}

#[test]
fn lists_given_back_are_drawn_by_a_new_instance_only_from_the_card() {
    let (_, source, instance) = source_and_instance();
    let s = SmoothingSettings::default();
    let none = std::collections::HashSet::new();
    let given_back = || {
        let mut resident = Resident::default();
        let (_, generation, ..) =
            resident.item_placed(&source, DMat4::IDENTITY, None, None, &s, false);
        resident.release(|_, _| true, &none, u64::MAX);
        assert!(resident.geometry(source.id).is_some_and(|g| g.released));
        (resident, generation)
    };
    // The card holds them: the instance draws them, nothing is built.
    let (mut resident, generation) = given_back();
    let (g, same, patch, _) = resident
        .item_patched(&instance, aside(), None, None, None, &s, false, &|held| {
            held == generation
        })
        .unwrap();
    assert!(g.released && same == generation && patch.is_none());
    assert_eq!((resident.builds(), resident.sharing()), (1, (1, 0)));
    // It doesn't: built, as an item whose own lists the card lost is.
    let (mut resident, generation) = given_back();
    let (g, other, ..) = resident.item_placed(&instance, aside(), None, None, &s, false);
    assert!(!g.released && other != generation);
    assert_eq!(resident.builds(), 2);
}

#[test]
fn an_edited_items_instances_keep_their_lists_for_the_patch() {
    let (_, source, instance) = source_and_instance();
    let s = SmoothingSettings::default();
    let active = std::collections::HashSet::from([source.id]);
    let mut resident = Resident::default();
    begin(
        &mut resident,
        &[&source, &instance],
        source.id,
        &[source.id],
    );
    resident.item_placed(&source, DMat4::IDENTITY, None, None, &s, false);
    resident.item_placed(&instance, aside(), None, None, &s, false);
    // Another big mesh nobody edits gives its lists back.
    let mut other = instance.clone();
    other.id += 1;
    other.instance_of = None;
    other.mesh = big_mesh().into();
    resident.item_placed(&other, aside(), None, None, &s, false);
    // A drag sets the source apart with lists of its own...
    let dragged = showing(&source, &nudged(&source.mesh));
    begin(
        &mut resident,
        &[&dragged, &instance],
        source.id,
        &[source.id],
    );
    resident.item_placed(&dragged, DMat4::IDENTITY, None, None, &s, true);
    resident.item_placed(&instance, aside(), None, None, &s, true);
    assert_eq!(resident.sharing(), (1, 1));
    // ...and its instance's stay too, for the patch when it is let go.
    resident.release(|_, _| true, &active, u64::MAX);
    let released = |id| resident.geometry(id).is_some_and(|g| g.released);
    assert_eq!(
        (
            released(source.id),
            released(instance.id),
            released(other.id)
        ),
        (false, false, true)
    );
}

#[test]
fn the_memory_watch_counts_shared_lists_once() {
    let (_, source, instance) = source_and_instance();
    let s = SmoothingSettings::default();
    let mut resident = Resident::default();
    let triangles = 2 * source.mesh.faces.len() as u64;
    // Before anything is built: the two will share.
    assert_eq!(
        resident.weight(&source, false, false, 2),
        (triangles / 2, false)
    );
    resident.item_placed(&source, DMat4::IDENTITY, None, None, &s, false);
    assert_eq!(resident.weight(&source, false, false, 2), (triangles, true));
    resident.item_placed(&instance, aside(), None, None, &s, false);
    for item in [&source, &instance] {
        assert_eq!(
            resident.weight(item, false, false, 2),
            (triangles / 2, true)
        );
    }
}

/// A view with a real (headless) card, the big mesh and `instances` Mesh
/// Instances of it turned and moved aside; `None` without a card.
fn app(instances: usize) -> Option<(Operandi, Context, u64, Vec<u64>)> {
    let state = crate::performance_tests::headless_gpu()?;
    let ctx = Context::default();
    theme::install(&ctx);
    let mut a = Operandi::empty();
    a.viewport_gpu = Some(gpu::ViewportGpu::new(state));
    a.run(Command::NewMesh);
    let source = a.editor.scene.active_mut().unwrap();
    source.mesh = big_mesh().into();
    let source = source.id;
    a.run(Command::Mode(Mode::Item));
    a.camera.view = crate::camera::View::Perspective;
    a.frame(false);
    a.camera.yaw += 0.4;
    a.camera.pitch -= 0.3;
    let made = (0..instances)
        .map(|k| instance_of(&mut a, source, k))
        .collect();
    a.editor.scene.select_item(None);
    Some((a, ctx, source, made))
}

/// One more Mesh Instance of `source`, the `k`th, turned and moved aside.
fn instance_of(a: &mut Operandi, source: u64, k: usize) -> u64 {
    let known: std::collections::BTreeSet<u64> =
        a.editor.scene.items.iter().map(|i| i.id).collect();
    a.editor.scene.select_item(Some(source));
    a.run(Command::InstanceItems);
    let new = a
        .editor
        .scene
        .items
        .iter_mut()
        .find(|i| !known.contains(&i.id))
        .expect("an instance");
    assert_eq!(new.instance_of, Some(source));
    new.transform.translation = DVec3::new(0.7 * (k as f64 + 1.), 0.2, -0.3 * k as f64);
    new.transform.rotation.y = 0.5 * (k as f64 + 1.);
    new.transform.scale = DVec3::new(0.8, 1.1, 0.6);
    new.id
}

fn picture(a: &mut Operandi, ctx: &Context) -> Vec<u8> {
    crate::tests::draw(a, ctx, vec2(900., 600.), vec![]);
    a.viewport_gpu.as_ref().unwrap().read_views().remove(0).2
}

/// Pixels that differ by more than a rounding step in some channel.
fn differing(p: &[u8], q: &[u8]) -> usize {
    let (p, q) = (p.as_chunks::<4>().0, q.as_chunks::<4>().0);
    p.iter()
        .zip(q)
        .filter(|(p, q)| p.iter().zip(*q).any(|(a, b)| a.abs_diff(*b) > 2))
        .count()
}

#[test]
fn an_instance_sends_nothing_to_the_card_and_moving_it_builds_nothing() {
    let Some((mut a, ctx, source, _)) = app(0) else {
        println!("no graphics device");
        return;
    };
    picture(&mut a, &ctx);
    let before = a.rebuild_totals();
    assert_eq!(before.gpu_meshes, 1);
    let made: Vec<u64> = (0..3).map(|k| instance_of(&mut a, source, k)).collect();
    picture(&mut a, &ctx);
    let with = a.rebuild_totals();
    assert_eq!(
        (with.gpu_meshes, with.uploaded),
        (before.gpu_meshes, before.uploaded),
        "three instances built or uploaded something"
    );
    // Moved (no drag running, so nothing draws through a drag's matrix).
    a.editor
        .scene
        .item_mut(made[1])
        .unwrap()
        .transform
        .translation
        .z += 0.4;
    let moved = picture(&mut a, &ctx);
    let after = a.rebuild_totals();
    assert_eq!(
        (after.gpu_meshes, after.uploaded),
        (before.gpu_meshes, before.uploaded)
    );
    // And every one of them is in the picture: hiding one changes it.
    a.editor.scene.item_mut(made[1]).unwrap().visible = false;
    let hidden = picture(&mut a, &ctx);
    assert!(
        differing(&moved, &hidden) > 2_000,
        "the instance wasn't drawn: {} pixels",
        differing(&moved, &hidden)
    );
    // The source hidden: its instances still draw from the card's lists.
    a.editor.scene.item_mut(made[1]).unwrap().visible = true;
    a.editor.scene.item_mut(source).unwrap().visible = false;
    picture(&mut a, &ctx);
    a.editor.scene.item_mut(source).unwrap().visible = true;
    let back = picture(&mut a, &ctx);
    assert!(
        differing(&moved, &back) < 50,
        "{}",
        differing(&moved, &back)
    );
    let again = a.rebuild_totals();
    assert_eq!(
        (again.gpu_meshes, again.uploaded),
        (before.gpu_meshes, before.uploaded),
        "the source shown again was built or uploaded again"
    );
}

#[test]
fn shared_lists_make_the_picture_of_items_built_at_their_places() {
    let draw = |reference: bool| {
        crate::gpu_scene::set_reference_drawing(reference);
        let made = app(3).map(|(mut a, ctx, ..)| {
            for _ in 0..2 {
                picture(&mut a, &ctx);
            }
            (picture(&mut a, &ctx), a.rebuild_totals().gpu_meshes)
        });
        crate::gpu_scene::set_reference_drawing(false);
        made
    };
    let (Some((shared, one)), Some((placed, four))) = (draw(false), draw(true)) else {
        println!("no graphics device");
        return;
    };
    assert_eq!((one, four), (1, 4));
    // The same surfaces; where a polygon's edge crosses a pixel centre,
    // single-precision placement on the card may round the other way.
    let pixels = shared.len() / 4;
    assert!(
        differing(&shared, &placed) < pixels / 200,
        "{} of {pixels} pixels differ",
        differing(&shared, &placed)
    );
}

/// A big mesh wholly outside the view is kept on the card but not drawn
/// (viewport/out_of_view.rs): the picture is the one drawing everything
/// makes, and it draws again as soon as it is back in view.
#[test]
fn a_big_mesh_out_of_view_is_not_drawn_and_the_picture_is_the_same() {
    let draw = |reference: bool| {
        crate::gpu_scene::set_reference_drawing(reference);
        let made = app(3).map(|(mut a, ctx, _, made)| {
            // Two instances far off to the sides. The third, 1.4 to the
            // right of the source, is just past the view's right edge too:
            // the 3D view is taller than wide here (460 x 528 since the
            // top row went, 2026-12-17) and the camera keeps its vertical
            // field of view, so the horizontal one is narrower.
            a.editor
                .scene
                .item_mut(made[0])
                .unwrap()
                .transform
                .translation
                .x = 400.;
            a.editor
                .scene
                .item_mut(made[2])
                .unwrap()
                .transform
                .translation
                .y = -300.;
            let before = crate::viewport::out_of_view::left_out();
            picture(&mut a, &ctx);
            let far = picture(&mut a, &ctx);
            let left_out = crate::viewport::out_of_view::left_out() - before;
            // One of them comes back beside the source.
            a.editor
                .scene
                .item_mut(made[0])
                .unwrap()
                .transform
                .translation
                .x = 0.7;
            (far, picture(&mut a, &ctx), left_out)
        });
        crate::gpu_scene::set_reference_drawing(false);
        made
    };
    let (Some(culled), Some(all)) = (draw(false), draw(true)) else {
        println!("no graphics device");
        return;
    };
    assert_eq!((culled.2, all.2), (6, 0), "three items, two frames");
    let pixels = culled.0.len() / 4;
    for (ours, theirs) in [(&culled.0, &all.0), (&culled.1, &all.1)] {
        assert!(
            differing(ours, theirs) < pixels / 200,
            "{} of {pixels} pixels differ",
            differing(ours, theirs)
        );
    }
    assert!(
        differing(&culled.0, &culled.1) > 2_000,
        "the instance back in view is drawn"
    );
}

/// An unselected item shrunk under a point across is kept on the card but
/// not drawn (viewport/out_of_view.rs `too_small`, O9): the picture is
/// the one drawing everything makes, a selected one stays drawn, and it
/// draws again once it grows back.
#[test]
fn a_tiny_unselected_item_is_not_drawn_and_the_picture_is_the_same() {
    let draw = |reference: bool| {
        crate::gpu_scene::set_reference_drawing(reference);
        let made = app(3).map(|(mut a, ctx, _, made)| {
            // A wire built this tiny has no lengths left to tell crowded
            // strokes by (wire_crowd.rs), and keeps that until it is next
            // built: not what this compares.
            a.viewport_preferences.fade_small_wire = false;
            let tiny = DVec3::splat(1e-6);
            for &id in &made[..2] {
                a.editor.scene.item_mut(id).unwrap().transform.scale = tiny;
            }
            // Selected items are always drawn, however small.
            a.editor.scene.select_item(Some(made[1]));
            // (A frame may take more than one pass, so items left out are
            // counted only as some or none. Only the too-small count is
            // read: an instance moved aside can also be out of view.)
            let before = crate::viewport::out_of_view::tiny_left_out();
            picture(&mut a, &ctx);
            let small = picture(&mut a, &ctx);
            let left_small = crate::viewport::out_of_view::tiny_left_out() - before;
            // Only the selected one is tiny now: nothing is left out.
            a.editor.scene.item_mut(made[0]).unwrap().transform.scale = DVec3::ONE;
            let before = crate::viewport::out_of_view::tiny_left_out();
            let grown = picture(&mut a, &ctx);
            let left_grown = crate::viewport::out_of_view::tiny_left_out() - before;
            (small, grown, (left_small, left_grown))
        });
        crate::gpu_scene::set_reference_drawing(false);
        made
    };
    let (Some(culled), Some(all)) = (draw(false), draw(true)) else {
        println!("no graphics device");
        return;
    };
    assert!(culled.2.0 > 0, "the tiny unselected item is left out");
    assert_eq!(culled.2.1, 0, "a tiny selected item is drawn");
    assert_eq!(all.2, (0, 0), "the reference drawing draws everything");
    let pixels = culled.0.len() / 4;
    for (ours, theirs) in [(&culled.0, &all.0), (&culled.1, &all.1)] {
        assert!(
            differing(ours, theirs) < pixels / 200,
            "{} of {pixels} pixels differ",
            differing(ours, theirs)
        );
    }
    assert!(
        differing(&culled.0, &culled.1) > 2_000,
        "the item grown back is drawn"
    );
}

/// A closed sphere big enough to be clustered (gpu_scene.rs `FillCull`).
fn big_sphere() -> Mesh {
    let mesh = operandi_core::preset::matcap::sphere(200, 130, "Default").unwrap();
    assert!(mesh.faces.len() >= OWN_SPACE_POLYGONS);
    mesh
}

/// Where the shader's `project` puts `p` (clip x, y and w).
fn clip(camera: &[f32; 24], p: DVec3) -> (f64, f64, f64) {
    let v = |i: usize| DVec3::new(camera[i].into(), camera[i + 1].into(), camera[i + 2].into());
    let d = p - v(0);
    let z = d.dot(v(12));
    let (x, y) = (
        d.dot(v(4)) * f64::from(camera[16]),
        d.dot(v(8)) * f64::from(camera[17]),
    );
    if camera[18] > 0.5 {
        (x, y, z)
    } else {
        (x, y, 1.)
    }
}

/// Leaving out clusters facing away (O8, gpu_scene.rs `FillCull`, with
/// `backs`) never leaves out a triangle the fill pipeline would draw: one
/// in front of the eye, wound counter-clockwise on screen, with a corner
/// in view. On a closed sphere seen from outside about half the fill is
/// left out; from inside, none of what faces in.
#[test]
fn clusters_facing_away_hold_no_triangle_the_card_would_draw() {
    let s = SmoothingSettings::default();
    let r = Rect::from_min_size(Pos2::ZERO, vec2(900., 600.));
    let turned = DMat4::from_scale_rotation_translation(
        DVec3::splat(1.5),
        glam::DQuat::from_rotation_y(0.7),
        DVec3::new(0.2, -0.1, 0.3),
    );
    let mut most_left = 0f64;
    for mesh in [big_sphere(), big_mesh()] {
        let mut item = source_and_instance().1;
        item.mesh = mesh.into();
        let (g, ..) = Resident::default().item(&item, DMat4::IDENTITY, None, None, &s);
        let cull = g
            .fill_cull
            .as_ref()
            .expect("a big mesh's fill is clustered");
        let corners = g.fill_corners();
        let plain: Vec<[f32; 3]> = if g.indices.is_empty() {
            g.fill.iter().map(|v| v.position).collect()
        } else {
            g.indices
                .iter()
                .map(|&i| g.fill[i as usize].position)
                .collect()
        };
        for view in [View::Perspective, View::Front, View::Top, View::Back] {
            for (distance, placement) in [(3., DMat4::IDENTITY), (0.3, turned), (40., turned)] {
                let mut camera = Camera {
                    view,
                    ..Default::default()
                };
                camera.distance = distance;
                camera.yaw += 0.4;
                camera.pitch -= 0.3;
                let uniform = crate::gpu_scene::camera_uniform(&camera, r, false);
                let ranges = cull
                    .visible(&uniform, placement.as_mat4(), true)
                    .expect("an even placement");
                let mut sent = vec![false; corners];
                for range in &ranges {
                    sent[range.start as usize..range.end as usize].fill(true);
                }
                let left = sent.iter().filter(|&&n| !n).count();
                most_left = most_left.max(left as f64 / corners as f64);
                for (t, tri) in plain.chunks(3).enumerate() {
                    let world =
                        |k: usize| placement.transform_point3(glam::Vec3::from(tri[k]).as_dvec3());
                    let c: Vec<_> = (0..3).map(|k| clip(&uniform, world(k))).collect();
                    if c.iter().any(|&(_, _, w)| w <= 1e-6) {
                        continue;
                    }
                    let q: Vec<_> = c.iter().map(|&(x, y, w)| (x / w, y / w)).collect();
                    let area = (q[1].0 - q[0].0) * (q[2].1 - q[0].1)
                        - (q[2].0 - q[0].0) * (q[1].1 - q[0].1);
                    let on_screen = q.iter().any(|&(x, y)| x.abs() <= 1. && y.abs() <= 1.);
                    if area > 1e-9 && on_screen {
                        assert!(
                            sent[3 * t],
                            "{view:?} at {distance}: triangle {t} faces the view, not sent"
                        );
                    }
                }
            }
        }
    }
    assert!(
        most_left > 0.4,
        "a sphere's far side is left out: {most_left}"
    );
}

/// Clusters facing away left out (O8) change no pixel: a closed sphere
/// and a wavy sheet seen from both sides draw the picture drawing
/// everything makes.
#[test]
fn clusters_facing_away_change_no_pixel() {
    let draw = |reference: bool, mesh: fn() -> Mesh| {
        crate::gpu_scene::set_reference_drawing(reference);
        let made = app(0).map(|(mut a, ctx, source, _)| {
            a.editor.scene.item_mut(source).unwrap().mesh = mesh().into();
            let mut pictures = Vec::new();
            for pitch in [0., 2.4] {
                a.camera.pitch = -0.3 + pitch;
                picture(&mut a, &ctx);
                pictures.push(picture(&mut a, &ctx));
            }
            pictures
        });
        crate::gpu_scene::set_reference_drawing(false);
        made
    };
    for mesh in [big_sphere as fn() -> Mesh, big_mesh] {
        let (Some(culled), Some(all)) = (draw(false, mesh), draw(true, mesh)) else {
            println!("no graphics device");
            return;
        };
        for (ours, theirs) in culled.iter().zip(&all) {
            let pixels = ours.len() / 4;
            assert!(
                differing(ours, theirs) < pixels / 2000,
                "{} of {pixels} pixels differ",
                differing(ours, theirs)
            );
        }
    }
}

/// Under Fade Wireframe on Small Polygons a big mesh sends the card only
/// the wire the fade leaves (gpu_scene.rs `WireCull`): every stroke that
/// can show in the view is sent, once, whatever the camera and placement.
#[test]
fn a_faded_big_mesh_sends_every_stroke_that_can_show_once() {
    use crate::gpu_scene::{STROKE_CORNERS, WireRun};
    let (_, mut source, _) = source_and_instance();
    // An open border all round, and a sharp fold along one row.
    let mut mesh = (*source.mesh).clone();
    let row = (mesh.vertices.len() as f64).sqrt() as usize;
    for v in mesh.vertices.iter_mut().take(row * 40) {
        v.z += 0.4;
    }
    source.mesh = mesh.into();
    let s = SmoothingSettings::default();
    // (Six corners a stroke, the form these runs are counted in; the
    // app's big meshes keep one record a stroke, clustered the same way.)
    crate::gpu_scene::set_per_stroke_from(Some(usize::MAX));
    let (g, ..) = Resident::default().item(&source, DMat4::IDENTITY, None, None, &s);
    crate::gpu_scene::set_per_stroke_from(None);
    let cull = g.wire.as_ref().expect("a big mesh's wire is clustered");
    let strokes = g.edges.len() / STROKE_CORNERS;
    assert_eq!(g.edges.len() % STROKE_CORNERS, 0);
    assert!(!cull.features.is_empty() && cull.features.len() < strokes / 10);
    let r = Rect::from_min_size(Pos2::ZERO, vec2(900., 600.));
    let gone = crate::gpu::WIRE_FADE_GONE;
    let sharp = crate::gpu::WIRE_FADE_SHARP.to_radians().cos();
    let turned = DMat4::from_scale_rotation_translation(
        DVec3::splat(1.5),
        glam::DQuat::from_rotation_y(0.7),
        DVec3::new(0.2, -0.1, 0.3),
    );
    let mut skipped_somewhere = false;
    for view in [View::Perspective, View::Front, View::Top] {
        for (distance, placement) in [(3., DMat4::IDENTITY), (0.3, turned), (40., turned)] {
            let mut camera = Camera {
                view,
                ..Default::default()
            };
            camera.distance = distance;
            camera.yaw += 0.4;
            camera.pitch -= 0.3;
            let uniform = crate::gpu_scene::camera_uniform(&camera, r, false);
            let runs = cull
                .runs(&uniform, placement.as_mat4(), strokes as u32, gone)
                .expect("an even placement");
            // How many times each stroke is sent.
            let mut sent = vec![0u8; strokes];
            for run in &runs {
                match run {
                    WireRun::Strokes(range) => {
                        for k in range.clone() {
                            sent[k as usize] += 1;
                        }
                    }
                    WireRun::Features(range) => {
                        for &k in &cull.features[range.start as usize..range.end as usize] {
                            sent[k as usize] += 1;
                        }
                    }
                }
            }
            assert!(sent.iter().all(|&n| n <= 1), "a stroke sent twice");
            skipped_somewhere |= sent.iter().filter(|&&n| n == 0).count() > strokes / 2;
            for (k, e) in g.edges.iter().step_by(STROKE_CORNERS).enumerate() {
                let [n1, n2] = e.sides.map(glam::Vec3::from);
                let feature = e.always
                    || e.width != 0.
                    || n1.length_squared() < 0.25
                    || n2.length_squared() < 0.25
                    || n1.normalize().dot(n2.normalize()) < sharp;
                let end = |p: [f32; 3]| {
                    let world = placement.transform_point3(glam::Vec3::from(p).as_dvec3());
                    camera.project(world, r).map(|(q, _)| q)
                };
                let (Some(a), Some(b)) = (end(e.a), end(e.b)) else {
                    continue;
                };
                if !(r.contains(a) || r.contains(b)) {
                    continue;
                }
                // On screen: the shader draws it unless it fades away.
                let shows = feature || (b - a).length() > gone;
                assert!(
                    !shows || sent[k] == 1,
                    "{view:?} at {distance}: stroke {k} shows but was not sent"
                );
            }
        }
    }
    assert!(
        skipped_somewhere,
        "seen from far, most of the wire is not sent"
    );
    // Scaled unevenly, the fade's sharp edges are other ones: all is sent.
    let uneven = DMat4::from_scale(DVec3::new(1., 2., 1.)).as_mat4();
    let camera = crate::gpu_scene::camera_uniform(&Camera::default(), r, false);
    assert!(cull.runs(&camera, uneven, strokes as u32, gone).is_none());
    // An edit that moves points keeps the wire's clusters, measured
    // again where it moved them (gpu_scene.rs `keep_clusters`).
    let mut resident = Resident::default();
    resident.item(&source, DMat4::IDENTITY, None, None, &s);
    let moved = showing(&source, &nudged(&source.mesh));
    let (g, _, patch) = resident.item(&moved, DMat4::IDENTITY, None, None, &s);
    let (fresh, ..) = Resident::default().item(&moved, DMat4::IDENTITY, None, None, &s);
    assert!(patch.is_some() && g.wire.is_some() && g.wire == fresh.wire);
}

/// A big mesh's fill is sent in clusters (gpu_scene.rs `FillCull`): every
/// triangle with a corner on screen is sent, whatever the camera and
/// placement, and zoomed in on a corner most of the mesh is left out.
#[test]
fn a_big_mesh_sends_every_triangle_on_screen() {
    use crate::gpu_scene::FILL_CLUSTER;
    let (_, source, _) = source_and_instance();
    let s = SmoothingSettings::default();
    let (g, ..) = Resident::default().item(&source, DMat4::IDENTITY, None, None, &s);
    let cull = g
        .fill_cull
        .as_ref()
        .expect("a big mesh's fill is clustered");
    let corners = g.fill_corners();
    assert_eq!(cull.corners as usize, corners);
    assert_eq!(cull.clusters.len(), corners.div_ceil(FILL_CLUSTER));
    // The fill as plain corners, by corner number.
    let plain: Vec<[f32; 3]> = if g.indices.is_empty() {
        g.fill.iter().map(|v| v.position).collect()
    } else {
        g.indices
            .iter()
            .map(|&i| g.fill[i as usize].position)
            .collect()
    };
    let r = Rect::from_min_size(Pos2::ZERO, vec2(900., 600.));
    let turned = DMat4::from_scale_rotation_translation(
        DVec3::splat(1.5),
        glam::DQuat::from_rotation_y(0.7),
        DVec3::new(0.2, -0.1, 0.3),
    );
    let mut left_out_somewhere = false;
    for view in [View::Perspective, View::Front, View::Top] {
        for (distance, placement) in [
            (3., DMat4::IDENTITY),
            (0.02, turned),
            (0.02, DMat4::IDENTITY),
            (40., turned),
        ] {
            let mut camera = Camera {
                view,
                ..Default::default()
            };
            camera.distance = distance;
            camera.yaw += 0.4;
            camera.pitch -= 0.3;
            let uniform = crate::gpu_scene::camera_uniform(&camera, r, false);
            let ranges = cull
                .visible(&uniform, placement.as_mat4(), false)
                .expect("an even placement");
            let mut sent = vec![false; corners];
            for range in &ranges {
                assert!(range.end as usize <= corners);
                for k in range.clone() {
                    sent[k as usize] = true;
                }
            }
            let left = sent.iter().filter(|&&n| !n).count();
            left_out_somewhere |= left > corners / 2;
            for (k, p) in plain.iter().enumerate() {
                let world = placement.transform_point3(glam::Vec3::from(*p).as_dvec3());
                if camera.project(world, r).is_some_and(|(q, _)| r.contains(q)) {
                    assert!(
                        sent[k],
                        "{view:?} at {distance}: corner {k} on screen not sent"
                    );
                }
            }
        }
    }
    assert!(
        left_out_somewhere,
        "zoomed in, most of the fill is not sent"
    );
    // Scaled unevenly: all of it is sent.
    let uneven = DMat4::from_scale(DVec3::new(1., 2., 1.)).as_mat4();
    let camera = crate::gpu_scene::camera_uniform(&Camera::default(), r, false);
    assert!(cull.visible(&camera, uneven, true).is_none());
    // An edit that moves points keeps the clusters, measured again
    // where it moved them (gpu_scene.rs `keep_clusters`).
    let mut resident = Resident::default();
    resident.item(&source, DMat4::IDENTITY, None, None, &s);
    let moved = showing(&source, &nudged(&source.mesh));
    let (g, _, patch) = resident.item(&moved, DMat4::IDENTITY, None, None, &s);
    let (fresh, ..) = Resident::default().item(&moved, DMat4::IDENTITY, None, None, &s);
    assert!(patch.is_some() && g.fill_cull.is_some() && g.fill_cull == fresh.fill_cull);
}

/// The faded wire of big meshes makes the picture drawing every stroke
/// makes, near (some strokes long enough to show) and far (only sharp
/// edges and borders left).
#[test]
fn faded_wire_sent_in_part_makes_the_same_picture() {
    let draw = |reference: bool| {
        crate::gpu_scene::set_reference_drawing(reference);
        let made = app(3).map(|(mut a, ctx, ..)| {
            assert!(a.viewport_preferences.fade_small_wire);
            picture(&mut a, &ctx);
            let near = picture(&mut a, &ctx);
            a.camera.distance *= 6.;
            picture(&mut a, &ctx);
            (near, picture(&mut a, &ctx))
        });
        crate::gpu_scene::set_reference_drawing(false);
        made
    };
    let (Some(culled), Some(all)) = (draw(false), draw(true)) else {
        println!("no graphics device");
        return;
    };
    let pixels = culled.0.len() / 4;
    for (ours, theirs, what) in [(&culled.0, &all.0, "near"), (&culled.1, &all.1, "far")] {
        assert!(
            differing(ours, theirs) < pixels / 200,
            "{what}: {} of {pixels} pixels differ",
            differing(ours, theirs)
        );
    }
}

/// A big mesh nobody is editing stores its fill by corner numbers
/// (gpu_scene.rs `index_fill`): the same triangles from a fraction of the
/// corners. The first edit builds it as plain triangles, which the edits
/// after it patch.
#[test]
fn a_big_mesh_nobody_edits_stores_its_fill_by_corner_numbers() {
    let (_, source, instance) = source_and_instance();
    let s = SmoothingSettings::default();
    let plain = fresh(&source);
    // Item mode: the selected mesh too.
    let mut resident = Resident::default();
    resident.begin_items(std::iter::empty(), [source.id].into_iter(), false);
    let (g, first, ..) = resident.item_placed(&source, DMat4::IDENTITY, None, None, &s, false);
    assert_eq!(g.indices.len(), plain.len());
    assert!(g.fill.len() < plain.len() / 5, "{} corners", g.fill.len());
    assert!(g.fill_ranges.is_empty());
    assert_eq!(g.index_pieces.len(), 1);
    assert!(
        g.drawn_fill() == plain,
        "the triangles the plain fill draws"
    );
    assert_eq!(
        resident.drawn_triangles(&source),
        Some(plain.len() as u64 / 3)
    );
    // Its instance draws the same lists.
    let (other, same, ..) = resident.item_placed(&instance, aside(), None, None, &s, false);
    assert!(Arc::ptr_eq(&g, &other) && same == first);
    // The first edit builds it again, as plain triangles...
    let moved = showing(&source, &nudged(&source.mesh));
    let (g, _, patch, _) = resident.item_placed(&moved, DMat4::IDENTITY, None, None, &s, true);
    assert!(patch.is_none() && g.indices.is_empty() && g.fill == fresh(&moved));
    assert_eq!(resident.builds(), 2);
    // ...which the next one patches.
    let again = showing(&moved, &nudged(&moved.mesh));
    let (_, _, patch, _) = resident.item_placed(&again, DMat4::IDENTITY, None, None, &s, true);
    assert!(patch.is_some());
    assert_eq!(resident.builds(), 2);

    // In a component mode the active mesh is built ready to patch; the
    // others still by corner numbers.
    let mut resident = Resident::default();
    resident.begin_items(std::iter::empty(), [source.id].into_iter(), true);
    let (g, ..) = resident.item_placed(&source, DMat4::IDENTITY, None, None, &s, false);
    assert!(g.indices.is_empty() && g.fill == plain);
    let mut other = source.clone();
    other.id += 7;
    other.mesh = big_mesh().into();
    let (g, ..) = resident.item_placed(&other, aside(), None, None, &s, false);
    assert!(!g.indices.is_empty());
    // A small mesh nobody is editing too (its corners and numbers go
    // into the shared buffers, gpu_arena.rs `Store::SharedIndexed`)...
    let mut small = source.clone();
    small.id += 9;
    small.mesh = wavy_grid(60).into();
    let plain = fresh(&small);
    let (g, ..) = resident.item_placed(&small, DMat4::IDENTITY, None, None, &s, false);
    assert_eq!(g.indices.len(), plain.len());
    assert!(g.fill.len() < plain.len() / 5, "{} corners", g.fill.len());
    assert!(g.drawn_fill() == plain);
    // ...until its first edit, which builds it as plain triangles for
    // the next to patch.
    let moved = showing(&small, &nudged(&small.mesh));
    let (g, _, patch, _) = resident.item_placed(&moved, DMat4::IDENTITY, None, None, &s, true);
    assert!(patch.is_none() && g.indices.is_empty() && g.fill == fresh(&moved));
    let again = showing(&moved, &nudged(&moved.mesh));
    let (_, _, patch, _) = resident.item_placed(&again, DMat4::IDENTITY, None, None, &s, true);
    assert!(patch.is_some());
    // The active small mesh in a component mode is plain from the start.
    small.id += 1;
    let (g, ..) = resident.item_placed(&small, DMat4::IDENTITY, None, None, &s, false);
    assert!(!g.indices.is_empty());
    resident.begin_items(std::iter::empty(), [small.id + 1].into_iter(), true);
    small.id += 1;
    let (g, ..) = resident.item_placed(&small, DMat4::IDENTITY, None, None, &s, false);
    assert!(g.indices.is_empty() && !g.fill_ranges.is_empty());
}

/// A view with a real (headless) card and `count` small meshes side by
/// side, none selected; `None` without a card.
fn small_parts(count: usize) -> Option<(Operandi, Context)> {
    let state = crate::performance_tests::headless_gpu()?;
    let ctx = Context::default();
    theme::install(&ctx);
    let mut a = Operandi::empty();
    a.viewport_gpu = Some(gpu::ViewportGpu::new(state));
    for k in 0..count {
        a.run(Command::NewMesh);
        let item = a.editor.scene.active_mut().unwrap();
        item.mesh = if k % 2 == 0 {
            wavy_grid(40 + k as u32)
        } else {
            Mesh::box_mesh(DVec3::ZERO, DVec3::splat(0.4), 1).unwrap()
        }
        .into();
        item.transform.translation = DVec3::new(0.6 * k as f64 - 1.2, 0.1 * k as f64, 0.);
        item.transform.rotation.y = 0.3 * k as f64;
    }
    a.run(Command::Mode(Mode::Item));
    a.camera.view = crate::camera::View::Perspective;
    a.frame(false);
    a.camera.yaw += 0.4;
    a.camera.pitch -= 0.3;
    a.editor.scene.select_item(None);
    Some((a, ctx))
}

/// Small meshes nobody is editing send each distinct corner once, with
/// corner numbers, into the shared buffers: far fewer bytes than three
/// corners a triangle, and the same picture, pixel for pixel (the same
/// triangles in the same order). A 47-million-triangle model of 1,856
/// parts sent 4.9 GB of its 5.4 GB fill as small parts' plain triangles
/// (2026-12-04).
#[test]
fn small_meshes_send_each_corner_once_and_make_the_same_picture() {
    let draw = |plain: bool| {
        crate::gpu_scene::set_plain_fills(plain);
        let made = small_parts(5).map(|(mut a, ctx)| {
            let made = picture(&mut a, &ctx);
            let [(_, fill), (_, numbers), ..] = a.viewport_gpu.as_ref().unwrap().sent_lists();
            (made, fill, numbers)
        });
        crate::gpu_scene::set_plain_fills(false);
        made
    };
    let (Some((indexed, fill, numbers)), Some((plain, all, none))) = (draw(false), draw(true))
    else {
        println!("no graphics device");
        return;
    };
    assert_eq!(none, 0);
    assert!(
        numbers > 0 && fill + numbers < all / 2,
        "{fill} + {numbers} of {all}"
    );
    assert_eq!(differing(&indexed, &plain), 0);
    assert!(plain.chunks(4).any(|p| p[3] > 0), "nothing drawn");
}

/// A mesh nobody is editing keeps its wire one record per stroke
/// (gpu_scene.rs `LIGHT_WIRE_POLYGONS`), a sixth of the bytes of six
/// corners (forced here with `set_per_stroke_from`): the same strokes, in
/// order. Editing a big one keeps the records, and a mesh too small to
/// matter keeps six corners in the shared buffers.
#[test]
fn meshes_nobody_edits_keep_one_record_per_stroke() {
    let (_, source, _) = source_and_instance();
    assert!(source.mesh.faces.len() >= crate::gpu_scene::LIGHT_WIRE_POLYGONS);
    let s = SmoothingSettings::default();
    let build = |item: &Item, short: bool, edited: bool| {
        // Not `short`: six corners whatever the size.
        crate::gpu_scene::set_per_stroke_from((!short).then_some(usize::MAX));
        let mut resident = Resident::default();
        resident.begin_items(std::iter::empty(), [item.id].into_iter(), false);
        let (g, ..) = resident.item_placed(item, DMat4::IDENTITY, None, None, &s, false);
        let g = if edited {
            let moved = showing(item, &nudged(&item.mesh));
            resident
                .item_placed(&moved, DMat4::IDENTITY, None, None, &s, true)
                .0
        } else {
            g
        };
        crate::gpu_scene::set_per_stroke_from(None);
        g
    };
    let (roomy, short) = (build(&source, false, false), build(&source, true, false));
    assert!(roomy.strokes.is_empty() && !roomy.edges.is_empty());
    assert!(short.edges.is_empty());
    let corners = crate::gpu_scene::STROKE_CORNERS;
    assert_eq!(short.strokes.len() * corners, roomy.edges.len());
    assert!(short.strokes.iter().eq(roomy.edges.iter().step_by(corners)));
    assert!(short.drawn_fill() == roomy.drawn_fill());
    // A mid-sized mesh too, and with clusters, so a view that fades the
    // wire sends only what shows of it (with six corners it has none: it
    // draws from the shared buffers).
    let mut middling = source.clone();
    middling.mesh = wavy_grid(48).into();
    let polygons = middling.mesh.faces.len();
    assert!((crate::gpu_scene::LIGHT_WIRE_POLYGONS..OWN_SPACE_POLYGONS).contains(&polygons));
    let (roomy, short) = (
        build(&middling, false, false),
        build(&middling, true, false),
    );
    assert!(roomy.strokes.is_empty() && roomy.wire.is_none());
    assert_eq!(short.strokes.len() * corners, roomy.edges.len());
    assert!(short.wire.as_ref().is_some_and(|w| !w.clusters.is_empty()));
    // Edited: still one record per stroke, now with each polygon's block
    // of them, which the next edit rewrites (the test below).
    let edited = build(&source, true, true);
    assert!(edited.edges.is_empty() && !edited.strokes.is_empty());
    assert_eq!(edited.edge_ranges.len(), source.mesh.faces.len());
    assert_eq!(
        edited.edge_ranges.last().map(|r| r.end),
        Some(edited.strokes.len())
    );
    // Too small to matter.
    let mut small = source.clone();
    small.mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 2).unwrap().into();
    let small = build(&small, true, false);
    assert!(small.strokes.is_empty() && !small.edges.is_empty());
}

/// An edit of a big mesh rewrites the moved polygons' stroke records in
/// place (gpu_scene.rs `ItemGeometry::edge_ranges`): nothing is built
/// again, the wire is the one a fresh build of the moved mesh makes, and
/// so is the highlight when a selected polygon moved. Six corners a stroke
/// were 4.8 of the 5.7 GB a 20-million-triangle mesh sent the card at its
/// first edit (2026-12-06).
#[test]
fn an_edit_of_a_big_mesh_rewrites_its_stroke_records() {
    let (_, source, _) = source_and_instance();
    let s = SmoothingSettings::default();
    let picked = || Some((false, [0u32, 7].into(), Default::default()));
    for selection in [None, picked()] {
        let mut resident = Resident::default();
        begin(&mut resident, &[&source], source.id, &[source.id]);
        let (built, first, ..) =
            resident.item_placed(&source, DMat4::IDENTITY, selection.clone(), None, &s, false);
        assert!(built.edges.is_empty() && !built.strokes.is_empty());
        let moved = showing(&source, &nudged(&source.mesh));
        begin(&mut resident, &[&moved], moved.id, &[moved.id]);
        let (patched, _, patch, _) =
            resident.item_placed(&moved, DMat4::IDENTITY, selection.clone(), None, &s, true);
        let patch = patch.expect("an edit patches a big mesh's records");
        assert_eq!(patch.from, first);
        assert!(
            !patch.edges.is_empty() && patch.edges.iter().all(|r| r.end <= patched.strokes.len())
        );
        assert_eq!((resident.builds(), resident.patches()), (1, 1));
        // A fresh build of the moved mesh, by a cache of its own.
        let mut other = Resident::default();
        begin(&mut other, &[&moved], moved.id, &[moved.id]);
        let (fresh, ..) =
            other.item_placed(&moved, DMat4::IDENTITY, selection.clone(), None, &s, false);
        assert!(patched.strokes == fresh.strokes && patched.fill == fresh.fill);
        assert!(patched.edge_ranges == fresh.edge_ranges);
        // Its clusters were kept, and are the fresh build's: the edited
        // mesh is still drawn only where it shows. (The moved point is on
        // the open border, whose strokes never fade: the card's copies of
        // those are rewritten too.)
        assert!(patched.fill_cull.is_some() && patched.fill_cull == fresh.fill_cull);
        assert!(patched.wire.is_some() && patched.wire == fresh.wire);
        // (Lifting the corner makes two more edges sharp: the list of
        // strokes that never fade is made again.)
        assert_eq!(patch.features, crate::gpu_scene::WireFeatures::Remade);
        // (Polygon 0 is selected and has the moved point.)
        assert_eq!(patch.highlight, selection.is_some());
        assert!(patched.highlight_strokes == fresh.highlight_strokes);
        assert_eq!(patched.highlight_strokes.is_empty(), selection.is_none());
    }
}

/// The same on the card: a big mesh being edited has a corner of it
/// lifted. The card's stroke records and fill are rewritten in place
/// (nothing is built again, and far less is sent than the mesh), and the
/// picture is the one a view that only ever saw the lifted mesh makes.
#[test]
fn an_edit_of_a_big_mesh_makes_the_picture_of_a_fresh_build() {
    // The big mesh active in a component mode, its first `lifted` points
    // raised.
    let lift = |a: &mut Operandi, source: u64, lifted: usize| {
        let item = a.editor.scene.item_mut(source).unwrap();
        let mut mesh = (*item.mesh).clone();
        for v in mesh.vertices.iter_mut().take(lifted) {
            v.y += 0.3;
        }
        item.mesh = mesh.into();
    };
    let start = |lifted: usize| {
        let (mut a, ctx, source, _) = app(0)?;
        a.editor.scene.select_item(Some(source));
        a.run(Command::Mode(Mode::Polygon));
        lift(&mut a, source, lifted);
        let first = picture(&mut a, &ctx);
        Some((a, ctx, source, first))
    };
    const LIFTED: usize = 600;
    let (Some((mut a, ctx, source, flat)), Some((.., fresh))) = (start(0), start(LIFTED)) else {
        println!("no graphics device");
        return;
    };
    let before = a.rebuild_totals();
    lift(&mut a, source, LIFTED);
    let edited = picture(&mut a, &ctx);
    let after = a.rebuild_totals();
    assert_eq!(
        after.gpu_meshes, before.gpu_meshes,
        "the edit built the mesh again"
    );
    assert!(after.patched_polygons > before.patched_polygons);
    let sent = after.uploaded - before.uploaded;
    assert!(
        sent > 0 && sent < before.uploaded / 4,
        "{sent} of {}",
        before.uploaded
    );
    assert!(differing(&flat, &edited) > 500, "the lift doesn't show");
    assert!(
        differing(&edited, &fresh) < 50,
        "{} pixels differ from a fresh build's",
        differing(&edited, &fresh)
    );
}

/// Frames of `resident` showing `item`, being edited, until one has
/// geometry to draw and no build is running behind them.
fn frames_until_built(resident: &mut Resident, item: &Item) -> crate::gpu_scene::Drawn {
    let s = SmoothingSettings::default();
    for _ in 0..20_000 {
        begin(resident, &[item], item.id, &[item.id]);
        let drawn =
            resident.item_patched(item, DMat4::IDENTITY, None, None, None, &s, false, &|_| {
                false
            });
        if let Some(drawn) = drawn.filter(|_| !resident.building_behind()) {
            return drawn;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("the build behind the frames never arrived");
}

/// A material edit that changes what a big part shows builds the part
/// again behind the frames, whatever its size past the small ones built
/// ahead, and shows it in its old colours meanwhile; an edit that leaves
/// its surfaces alone builds nothing (gpu_scene.rs `carry_looks`,
/// `builds_behind`). A many-part model froze for seconds on every colour
/// change (2026-12-06).
#[test]
fn a_material_edit_builds_a_big_part_behind_the_frames() {
    use operandi_core::shader_tree::NodeKind;
    let (mut scene, ..) = source_and_instance();
    let s = SmoothingSettings::default();
    let recolour = |scene: &mut operandi_core::Scene, tag: &str, colour: [f64; 3]| {
        let grey = operandi_core::Material::default();
        let id = scene.shader_tree.ensure_material(tag, &grey).unwrap();
        let mut node = scene.shader_tree.get(id).unwrap().clone();
        if let NodeKind::Material(m) = &mut node.kind {
            m.diffuse_color = colour;
            m.diffuse_amount = 1.;
        }
        scene.shader_tree.replace(node).unwrap();
    };
    let mut mesh = (*scene.items[0].mesh).clone();
    for face in mesh.faces.iter_mut() {
        face.material = "Red".into();
    }
    scene.items[0].mesh = mesh.into();
    let source = scene.items[0].clone();
    recolour(&mut scene, "Red", [1., 0., 0.]);
    recolour(&mut scene, "Other", [0., 0., 1.]);
    let mut resident = Resident::default();
    resident.set_behind(true);
    resident.set_materials(MaterialLooks::of(&scene));
    let (built, generation, ..) = frames_until_built(&mut resident, &source);
    assert_eq!(resident.builds(), 1);
    let red = built.fill[0].color;

    // A material the part doesn't show: kept as it is.
    recolour(&mut scene, "Other", [0., 1., 1.]);
    resident.set_materials(MaterialLooks::of(&scene));
    let (kept, same, ..) = frames_until_built(&mut resident, &source);
    assert!(Arc::ptr_eq(&kept, &built) && same == generation);
    assert!(!resident.building_behind());
    assert_eq!(resident.builds(), 1);

    // Its own material: the frame shows what it had, then the new build.
    recolour(&mut scene, "Red", [0., 1., 0.]);
    resident.set_materials(MaterialLooks::of(&scene));
    begin(&mut resident, &[&source], source.id, &[source.id]);
    let (old, same, ..) = resident
        .item_patched(
            &source,
            DMat4::IDENTITY,
            None,
            None,
            None,
            &s,
            false,
            &|_| false,
        )
        .expect("what it had, meanwhile");
    assert!(Arc::ptr_eq(&old, &built) && same == generation);
    assert!(resident.building_behind());
    let (rebuilt, ..) = frames_until_built(&mut resident, &source);
    assert_eq!(resident.builds(), 2);
    assert_ne!(rebuilt.fill[0].color, red);
}

/// A giant mesh is built behind the frames (build_behind.rs; any big
/// mesh here): the frame that first meets it has nothing to draw and
/// goes on, a later one takes the build, which is the one a frame would
/// have made. A change that can't be patched shows the mesh as it was
/// until its new build is there.
#[test]
fn a_giant_mesh_is_built_behind_the_frames() {
    let (_, source, _) = source_and_instance();
    let s = SmoothingSettings::default();
    let in_frame = |item: &Item| {
        let mut resident = Resident::default();
        begin(&mut resident, &[item], item.id, &[item.id]);
        resident
            .item_placed(item, DMat4::IDENTITY, None, None, &s, false)
            .0
    };
    crate::gpu_scene::set_behind_from(Some(OWN_SPACE_POLYGONS));
    let mut resident = Resident::default();
    resident.set_behind(true);
    begin(&mut resident, &[&source], source.id, &[source.id]);
    let first = resident.item_patched(
        &source,
        DMat4::IDENTITY,
        None,
        None,
        None,
        &s,
        false,
        &|_| false,
    );
    assert!(first.is_none() && resident.building_behind());
    let (built, generation, ..) = frames_until_built(&mut resident, &source);
    assert_eq!(resident.builds(), 1);
    let fresh = in_frame(&source);
    assert!(built.fill == fresh.fill && built.strokes == fresh.strokes);
    // A polygon fewer: no patch can follow that. The frame shows what it
    // had, then the new build.
    let mut fewer = (*source.mesh).clone();
    fewer.faces.pop();
    let fewer = showing(&source, &fewer.into());
    begin(&mut resident, &[&fewer], fewer.id, &[fewer.id]);
    let (old, same, patch, _) = resident
        .item_patched(
            &fewer,
            DMat4::IDENTITY,
            None,
            None,
            None,
            &s,
            false,
            &|_| false,
        )
        .expect("what it had, meanwhile");
    assert!(Arc::ptr_eq(&old, &built) && same == generation && patch.is_none());
    assert!(resident.building_behind());
    let (rebuilt, ..) = frames_until_built(&mut resident, &fewer);
    crate::gpu_scene::set_behind_from(None);
    assert_eq!(resident.builds(), 2);
    assert!(rebuilt.fill == in_frame(&fewer).fill);
}

/// A material edit that changes what many small parts show builds a
/// frame's share of them again (gpu_scene.rs `RELOOK_POLYGONS`); the
/// rest show their old colours and are built in the frames after it. A
/// frame that must show everything builds them all. A new Base Material
/// colour on a many-part model was 3 seconds of nothing (2026-12-06).
#[test]
fn a_material_edit_builds_small_parts_a_share_per_frame() {
    use operandi_core::shader_tree::NodeKind;
    let mut scene = operandi_core::Scene::default();
    for _ in 0..3 {
        let mut mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap();
        for face in mesh.faces.iter_mut() {
            face.material = "Red".into();
        }
        scene.new_mesh().unwrap();
        let last = scene.items.len() - 1;
        scene.items[last].mesh = mesh.into();
    }
    let recolour = |scene: &mut operandi_core::Scene, colour: [f64; 3]| {
        let grey = operandi_core::Material::default();
        let id = scene.shader_tree.ensure_material("Red", &grey).unwrap();
        let mut node = scene.shader_tree.get(id).unwrap().clone();
        if let NodeKind::Material(m) = &mut node.kind {
            m.diffuse_color = colour;
            m.diffuse_amount = 1.;
        }
        scene.shader_tree.replace(node).unwrap();
    };
    let s = SmoothingSettings::default();
    // One frame: every item drawn; their colours.
    let frame =
        |resident: &mut Resident, scene: &operandi_core::Scene| -> Vec<eframe::egui::Color32> {
            resident.set_materials(MaterialLooks::of(scene));
            let items: Vec<&Item> = scene.items.iter().collect();
            begin(resident, &items, 0, &[]);
            items
                .iter()
                .map(|item| {
                    let drawn = resident
                        .item_patched(item, DMat4::IDENTITY, None, None, None, &s, false, &|_| {
                            false
                        })
                        .expect("something to draw");
                    drawn.0.fill[0].color
                })
                .collect()
        };
    recolour(&mut scene, [1., 0., 0.]);
    let mut resident = Resident::default();
    resident.set_behind(true);
    // (A first picture is no material edit: all built at once.)
    crate::gpu_scene::set_relook_most(Some(1));
    let red = frame(&mut resident, &scene)[0];
    assert_eq!(resident.builds(), 3);
    assert!(!resident.building_behind());

    recolour(&mut scene, [0., 1., 0.]);
    let first = frame(&mut resident, &scene);
    assert_eq!(resident.builds(), 4, "more than a frame's share was built");
    assert!(first[0] != red && first[1] == red && first[2] == red);
    assert!(resident.building_behind(), "no frame follows for the rest");
    let second = frame(&mut resident, &scene);
    assert!(second[1] == first[0] && second[2] == red);
    assert!(resident.building_behind());
    let third = frame(&mut resident, &scene);
    assert!(third.iter().all(|c| *c == first[0]));
    assert_eq!(resident.builds(), 6);
    // (The frame that built the last one saw nothing left waiting.)
    assert!(!resident.building_behind());

    // A frame that must show everything (a picture capture).
    recolour(&mut scene, [0., 0., 1.]);
    resident.set_behind(false);
    let all = frame(&mut resident, &scene);
    crate::gpu_scene::set_relook_most(None);
    assert!(all.iter().all(|c| *c != first[0]) && resident.builds() == 9);
}

/// A build behind the frames whose mesh stops asking for it (it draws as
/// a box to save memory, or was built another way meanwhile) doesn't keep
/// the other giant meshes waiting for good: it is let go, and theirs run.
#[test]
fn a_build_nobody_takes_does_not_hold_up_the_other_meshes() {
    let (_, first, _) = source_and_instance();
    let mut second = showing(&first, &nudged(&first.mesh));
    second.id = first.id + 7;
    let s = SmoothingSettings::default();
    crate::gpu_scene::set_behind_from(Some(OWN_SPACE_POLYGONS));
    let mut resident = Resident::default();
    resident.set_behind(true);
    let frame = |resident: &mut Resident, drawn: &Item| {
        resident.begin_items(
            [&first, &second]
                .into_iter()
                .map(|i| (i.id, i.mesh.shared().addr(), i.id)),
            [first.id].into_iter(),
            true,
        );
        resident.item_patched(drawn, DMat4::IDENTITY, None, None, None, &s, false, &|_| {
            false
        })
    };
    assert!(frame(&mut resident, &first).is_none() && resident.building_behind());
    // From here on only the second mesh is drawn.
    let started = std::time::Instant::now();
    let mut built = None;
    while built.is_none() && started.elapsed() < std::time::Duration::from_secs(30) {
        built = frame(&mut resident, &second);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    crate::gpu_scene::set_behind_from(None);
    assert!(built.is_some(), "the second mesh waited for good");
    assert!(resident.holds(second.id) && !resident.holds(first.id));
}

/// The first point move on a giant mesh in the light form (nobody was
/// editing it) is built in its frame and shows at once; the moves after
/// it are patches. Built behind the frames, a drag showed nothing move
/// for as long as it lasted.
#[test]
fn the_first_move_on_a_giant_mesh_shows_in_its_frame() {
    let (_, source, _) = source_and_instance();
    let s = SmoothingSettings::default();
    crate::gpu_scene::set_behind_from(Some(OWN_SPACE_POLYGONS));
    let mut resident = Resident::default();
    resident.set_behind(true);
    let frame = |resident: &mut Resident, item: &Item, editing: bool| {
        resident.begin_items(
            [(item.id, item.mesh.shared().addr(), item.id)].into_iter(),
            [item.id].into_iter(),
            editing,
        );
        resident.item_patched(item, DMat4::IDENTITY, None, None, None, &s, false, &|_| {
            false
        })
    };
    // Item mode: the light form, built behind the frames.
    let mut light = None;
    for _ in 0..20_000 {
        light = frame(&mut resident, &source, false);
        if light.is_some() && !resident.building_behind() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let (light, ..) = light.expect("the light form");
    assert!(!light.indices.is_empty(), "not the light form");
    // A point moves: this frame shows it.
    let moved = showing(&source, &nudged(&source.mesh));
    let (drawn, _, patch, _) = frame(&mut resident, &moved, true).expect("the move, at once");
    crate::gpu_scene::set_behind_from(None);
    assert!(patch.is_none() && !resident.building_behind());
    assert_eq!(resident.builds(), 2);
    let mut other = Resident::default();
    begin(&mut other, &[&moved], moved.id, &[moved.id]);
    let (fresh, ..) = other.item_placed(&moved, DMat4::IDENTITY, None, None, &s, false);
    assert!(drawn.fill == fresh.fill && drawn.strokes == fresh.strokes);
    // The next move is a patch.
    let again = showing(&moved, &nudged(&moved.mesh));
    let (_, _, patch, _) = frame(&mut resident, &again, true).expect("the next move");
    assert!(patch.is_some());
    assert_eq!((resident.builds(), resident.patches()), (2, 1));
}

/// An edit made while a giant mesh is still being built behind the
/// frames isn't lost and doesn't start over: the build is taken as it
/// was started, and the edit patched into it.
#[test]
fn an_edit_during_a_build_behind_the_frames_is_patched_into_it() {
    let (_, source, _) = source_and_instance();
    let s = SmoothingSettings::default();
    crate::gpu_scene::set_behind_from(Some(OWN_SPACE_POLYGONS));
    let mut resident = Resident::default();
    resident.set_behind(true);
    begin(&mut resident, &[&source], source.id, &[source.id]);
    let first = resident.item_patched(
        &source,
        DMat4::IDENTITY,
        None,
        None,
        None,
        &s,
        false,
        &|_| false,
    );
    assert!(first.is_none());
    let moved = showing(&source, &nudged(&source.mesh));
    let (drawn, ..) = frames_until_built(&mut resident, &moved);
    crate::gpu_scene::set_behind_from(None);
    assert_eq!((resident.builds(), resident.patches()), (1, 1));
    let mut other = Resident::default();
    begin(&mut other, &[&moved], moved.id, &[moved.id]);
    let (fresh, ..) = other.item_placed(&moved, DMat4::IDENTITY, None, None, &s, false);
    assert!(drawn.fill == fresh.fill && drawn.strokes == fresh.strokes);
}

/// A giant mesh built in the light form (nobody was editing) is made
/// ready when the selection goes to a component mode: the form edits
/// patch is built behind the frames, once, the frames showing the light
/// form meanwhile, so the first edit is a patch and not a build.
#[test]
fn a_giant_mesh_is_made_ready_to_edit_behind_the_frames() {
    let (_, source, _) = source_and_instance();
    let s = SmoothingSettings::default();
    crate::gpu_scene::set_behind_from(Some(OWN_SPACE_POLYGONS));
    let mut resident = Resident::default();
    resident.set_behind(true);
    let frame = |resident: &mut Resident, item: &Item, editing: bool| {
        resident.begin_items(
            [(item.id, item.mesh.shared().addr(), item.id)].into_iter(),
            [item.id].into_iter(),
            editing,
        );
        resident.item_patched(item, DMat4::IDENTITY, None, None, None, &s, false, &|_| {
            false
        })
    };
    // Item mode: the light form, and it stays.
    let mut light = None;
    for _ in 0..20_000 {
        light = frame(&mut resident, &source, false);
        if light.is_some() && !resident.building_behind() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let (light, light_generation, ..) = light.expect("the light form");
    assert!(!light.patchable(), "built to be edited with nobody editing");
    assert!(frame(&mut resident, &source, false).is_some() && !resident.building_behind());
    // A component mode: the frame still shows the light form, and the
    // editable one is on its way.
    let (shown, same, ..) = frame(&mut resident, &source, true).expect("the light form");
    assert!(Arc::ptr_eq(&shown, &light) && same == light_generation);
    assert!(resident.building_behind());
    let (ready, generation, ..) = frames_until_built(&mut resident, &source);
    assert!(ready.patchable() && generation != light_generation);
    assert_eq!((resident.builds(), resident.made_ready_count()), (2, 1));
    // The first edit patches it.
    let moved = showing(&source, &nudged(&source.mesh));
    let (drawn, _, patch, _) = frame(&mut resident, &moved, true).expect("the edit");
    assert!(patch.is_some() && !resident.building_behind());
    assert_eq!((resident.builds(), resident.patches()), (2, 1));
    let mut other = Resident::default();
    begin(&mut other, &[&moved], moved.id, &[moved.id]);
    let (fresh, ..) = other.item_placed(&moved, DMat4::IDENTITY, None, None, &s, false);
    assert!(drawn.fill == fresh.fill && drawn.strokes == fresh.strokes);
    crate::gpu_scene::set_behind_from(None);
}

/// In a view: the first frames show the giant mesh as a box and stay
/// short; once the build is there, the picture is the one a view that
/// builds everything in its first frame makes.
#[test]
fn a_view_shows_a_giant_mesh_once_it_is_built_behind_the_frames() {
    let Some((mut whole, whole_ctx, ..)) = app(0) else {
        println!("no graphics device");
        return;
    };
    let in_frame = picture(&mut whole, &whole_ctx);
    let (mut a, ctx, ..) = app(0).unwrap();
    crate::gpu_scene::set_behind_from(Some(OWN_SPACE_POLYGONS));
    // (As the app's views: they may leave items to later frames.)
    a.gpu_memory.fill.time = Some(std::time::Duration::from_secs(1));
    let boxed = picture(&mut a, &ctx);
    assert_eq!(a.rebuild_totals().gpu_meshes, 0, "the first frame built it");
    assert!(
        differing(&boxed, &in_frame) > 2_000,
        "the mesh was drawn at once"
    );
    let mut built = boxed;
    for _ in 0..20_000 {
        built = picture(&mut a, &ctx);
        if a.rebuild_totals().gpu_meshes == 1 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    crate::gpu_scene::set_behind_from(None);
    assert!(
        differing(&built, &in_frame) < 50,
        "{} pixels differ from a view that built it in a frame",
        differing(&built, &in_frame)
    );
}

/// A mesh whose fill needs more corners than one buffer holds keeps it in
/// pieces (gpu_scene.rs `index_pieces`): each piece's numbers name only
/// its own corners, the triangles are the plain fill's in order, and the
/// picture is the one the plain fill makes.
#[test]
fn a_fill_indexed_in_pieces_draws_the_same_triangles_and_picture() {
    const PIECE: usize = 1_000;
    let (_, source, _) = source_and_instance();
    let s = SmoothingSettings::default();
    let plain = fresh(&source);
    crate::gpu_scene::set_indexed_piece(Some(PIECE));
    let mut resident = Resident::default();
    resident.begin_items(std::iter::empty(), [source.id].into_iter(), false);
    let (g, ..) = resident.item_placed(&source, DMat4::IDENTITY, None, None, &s, false);
    crate::gpu_scene::set_indexed_piece(None);
    assert!(g.index_pieces.len() > 10, "{} pieces", g.index_pieces.len());
    let (mut corners, mut numbers) = (0, 0);
    for piece in &g.index_pieces {
        assert_eq!(
            (piece.corners.start, piece.indices.start),
            (corners, numbers)
        );
        let size = piece.corners.end - piece.corners.start;
        assert!(size as usize <= PIECE);
        let own = &g.indices[piece.indices.start as usize..piece.indices.end as usize];
        assert!(own.iter().all(|&i| i < size) && own.len() % 3 == 0);
        (corners, numbers) = (piece.corners.end, piece.indices.end);
    }
    assert_eq!(
        (corners as usize, numbers as usize),
        (g.fill.len(), g.indices.len())
    );
    assert!(
        g.drawn_fill() == plain,
        "the triangles the plain fill draws"
    );

    let draw = |piece: Option<usize>| {
        crate::gpu_scene::set_indexed_piece(piece);
        let made = app(1).map(|(mut a, ctx, ..)| picture(&mut a, &ctx));
        crate::gpu_scene::set_indexed_piece(None);
        made
    };
    let (Some(pieces), Some(whole)) = (draw(Some(PIECE)), draw(None)) else {
        println!("no graphics device");
        return;
    };
    assert_eq!(differing(&pieces, &whole), 0);
    assert!(whole.chunks(4).any(|p| p[3] > 0), "nothing drawn");
}

/// Small items built ahead on every core (gpu_scene.rs `prebuild`) are
/// taken by the item walk, and are the geometry building each there would
/// have made; one whose key changed in between is built again.
#[test]
fn items_built_ahead_are_the_ones_built_in_turn() {
    let mut scene = operandi_core::Scene::default();
    scene.new_mesh().unwrap();
    let mut first = scene.items[0].clone();
    let mut mesh = big_mesh();
    mesh.faces.truncate(400);
    first.mesh = mesh.into();
    let mut second = first.clone();
    second.id = first.id + 1;
    let mut third = first.clone();
    third.id = first.id + 2;
    let s = SmoothingSettings::default();
    let placed = DMat4::from_translation(DVec3::new(1., 2., 3.));
    let mut ahead = Resident::default();
    ahead.prebuild(
        &[
            (&first, placed),
            (&second, placed),
            (&third, DMat4::IDENTITY),
        ],
        &s,
    );
    assert_eq!(ahead.prebuilt_waiting(), 3);
    for item in [&first, &second] {
        let (taken, ..) = ahead.item(item, placed, None, None, &s);
        let (built, ..) = Resident::default().item(item, placed, None, None, &s);
        assert_eq!(format!("{:?}", taken.fill), format!("{:?}", built.fill));
        assert_eq!(format!("{:?}", taken.edges), format!("{:?}", built.edges));
        assert_eq!(taken.fill_ranges, built.fill_ranges);
        assert_eq!(taken.edge_ranges, built.edge_ranges);
    }
    assert_eq!(ahead.prebuilt_waiting(), 1);
    // Asked for at another place: built there instead.
    let (taken, ..) = ahead.item(&third, placed, None, None, &s);
    let (built, ..) = Resident::default().item(&third, placed, None, None, &s);
    assert_eq!(format!("{:?}", taken.fill), format!("{:?}", built.fill));
    assert_eq!(ahead.prebuilt_waiting(), 0);
}

/// The Mesh Instances of a mesh an edit changed are built ahead on every
/// core too, in the form an edited item is built in turn (plain triangles
/// and six-corner wire, for the next edit to patch): the walk takes them
/// and they are the geometry it would have built. Built one at a time,
/// 5,000 instances took 4 to 10 seconds when a one-point drag was dropped
/// (huge-scene baseline, 2026-12-06).
#[test]
fn instances_of_an_edited_mesh_are_built_ahead() {
    let mut scene = operandi_core::Scene::default();
    scene.new_mesh().unwrap();
    let mut first = scene.items[0].clone();
    first.mesh = wavy_grid(12).into();
    let mut second = first.clone();
    second.id = first.id + 1;
    let s = SmoothingSettings::default();
    let at = DMat4::from_translation(DVec3::new(1., 2., 3.));
    // Both shown and built, nobody editing them.
    let shown = |r: &mut Resident, items: [&Item; 2]| {
        begin(r, &items, first.id, &[]);
        for item in items {
            r.item(item, at, None, None, &s);
        }
    };
    let (mut ahead, mut in_turn) = (Resident::default(), Resident::default());
    shown(&mut ahead, [&first, &second]);
    shown(&mut in_turn, [&first, &second]);
    // Nothing changed: nothing to build ahead.
    assert!(!ahead.mesh_changed(&first));
    ahead.prebuild(&[(&first, at), (&second, at)], &s);
    assert_eq!(ahead.prebuilt_waiting(), 0);
    // An edit reaches both (one point moved; the instances share the mesh).
    let mut mesh: Mesh = (**first.mesh.shared()).clone();
    mesh.vertices[5].z += 0.25;
    let edited: operandi_core::MeshSlot = mesh.into();
    let (mut a, mut b) = (first.clone(), second.clone());
    a.mesh = edited.clone();
    b.mesh = edited;
    assert!(ahead.mesh_changed(&a) && ahead.mesh_changed(&b));
    begin(&mut ahead, &[&a, &b], first.id, &[]);
    begin(&mut in_turn, &[&a, &b], first.id, &[]);
    ahead.prebuild(&[(&a, at), (&b, at)], &s);
    assert_eq!(ahead.prebuilt_waiting(), 2);
    for item in [&a, &b] {
        let (taken, ..) = ahead.item(item, at, None, None, &s);
        let (built, ..) = in_turn.item(item, at, None, None, &s);
        assert_eq!(format!("{:?}", taken.fill), format!("{:?}", built.fill));
        assert_eq!(format!("{:?}", taken.edges), format!("{:?}", built.edges));
        assert_eq!(taken.indices, built.indices);
        assert_eq!(taken.strokes.len(), built.strokes.len());
        assert_eq!(taken.fill_ranges, built.fill_ranges);
        assert_eq!(taken.edge_ranges, built.edge_ranges);
    }
    assert_eq!(ahead.taken_ahead(), 2, "both taken, neither built in turn");
    assert_eq!(ahead.prebuilt_waiting(), 0);
    // Built for the next edit to patch: that edit builds nothing ahead
    // (an undo once built every instance ahead only to patch it anyway,
    // 2.8 GB more at its peak on 5,000 instances).
    let mut mesh: Mesh = (**a.mesh.shared()).clone();
    mesh.vertices[5].z -= 0.25;
    let back: operandi_core::MeshSlot = mesh.into();
    let (mut c, mut d) = (a.clone(), b.clone());
    c.mesh = back.clone();
    d.mesh = back;
    assert!(!ahead.mesh_changed(&c) && !ahead.mesh_changed(&d));
    ahead.prebuild(&[(&c, at), (&d, at)], &s);
    assert_eq!(ahead.prebuilt_waiting(), 0);
}

#[test]
fn an_idle_edited_mesh_changes_wire_only_when_the_budget_changes_its_format() {
    let mut scene = operandi_core::Scene::default();
    scene.new_mesh().unwrap();
    let item = scene.active_mut().unwrap();
    item.mesh = wavy_grid(64).into();
    let mut cache = Resident::default();
    begin(&mut cache, &[item], item.id, &[item.id]);
    let draw = |r: &mut Resident| {
        r.item(item, DMat4::IDENTITY, None, None, &Default::default())
            .0
    };
    let full = draw(&mut cache);
    assert!(!full.edges.is_empty());
    cache.set_card_budget(2 << 20);
    let small = draw(&mut cache);
    assert!(cache.budget_limits_wire());
    assert_eq!(small.strokes.len() * 6, full.edges.len());
    cache.set_card_budget(12 << 30);
    let back = draw(&mut cache);
    assert!(!cache.budget_limits_wire());
    assert_eq!(back.edges, full.edges);
    assert_eq!(back.fill, full.fill);
}

/// Items built ahead take the light wire, as the ones built in turn do
/// (they once were built with six corners whatever the memory watch said:
/// 2 GB more on a 12 GB card, 2026-12-04).
#[test]
fn items_built_ahead_take_the_light_wire() {
    let mut scene = operandi_core::Scene::default();
    scene.new_mesh().unwrap();
    let mut first = scene.items[0].clone();
    first.mesh = wavy_grid(40).into();
    assert!(first.mesh.faces.len() >= crate::gpu_scene::LIGHT_WIRE_POLYGONS);
    let mut second = first.clone();
    second.id = first.id + 1;
    let s = SmoothingSettings::default();
    let at = DMat4::IDENTITY;
    let built = |short: bool| {
        // Not `short`: six corners whatever the size.
        crate::gpu_scene::set_per_stroke_from((!short).then_some(usize::MAX));
        let mut ahead = Resident::default();
        begin(&mut ahead, &[&first, &second], first.id, &[]);
        ahead.prebuild(&[(&first, at), (&second, at)], &s);
        assert_eq!(ahead.prebuilt_waiting(), 2);
        let (taken, ..) = ahead.item(&first, at, None, None, &s);
        assert_eq!(ahead.prebuilt_waiting(), 1, "taken, not built again");
        crate::gpu_scene::set_per_stroke_from(None);
        taken
    };
    let (roomy, short) = (built(false), built(true));
    assert!(roomy.strokes.is_empty() && !roomy.edges.is_empty());
    assert!(short.edges.is_empty());
    assert_eq!(short.strokes.len() * 6, roomy.edges.len());
}

/// A mesh whose every polygon has UVs of its own (a CAD export: no two
/// polygons share a UV corner) still stores each corner once while no view
/// shows the Checker, the only reader of those UVs on a mesh no material
/// program draws. With the Checker on they are different corners.
#[test]
fn uvs_nobody_reads_dont_keep_corners_apart() {
    let mut mesh = wavy_grid(60);
    let rows = (0..mesh.faces.len())
        .map(|f| {
            let at = |c: usize| Some(glam::DVec2::new(f as f64 * 1e-4, c as f64 * 0.1));
            (0..4).map(at).collect()
        })
        .collect();
    mesh.uv_maps.insert("Texture".into(), rows);
    let (_, mut item, _) = source_and_instance();
    item.mesh = mesh.into();
    let s = SmoothingSettings::default();
    let corners = |checker: bool| {
        crate::gpu_scene::set_tints(crate::gpu_scene::Tints {
            checker,
            ..Default::default()
        });
        let mut resident = Resident::default();
        resident.begin_items(std::iter::empty(), std::iter::empty(), false);
        let (g, ..) = resident.item_placed(&item, DMat4::IDENTITY, None, None, &s, false);
        crate::gpu_scene::set_tints(Default::default());
        (g.fill.len(), g.fill_corners())
    };
    let (kept, all) = corners(false);
    assert!(kept < all / 5, "{kept} of {all} corners");
    let (kept, all) = corners(true);
    assert!(kept > all / 2, "{kept} of {all} corners");
}

/// Runs of a fill close together go in one draw call, and a mesh's fill
/// never takes more than a few dozen calls however its clusters alternate
/// (a 47-million-triangle scene's fill was 34,000 calls a frame).
#[test]
fn fill_runs_close_together_are_joined() {
    let mut near = vec![0..4, 10..12, 200..210];
    crate::gpu_scene::join_fill_runs(&mut near);
    assert_eq!(near, vec![0..12, 200..210]);
    // Every other cluster of 100,000, far apart: still a bounded count,
    // in order, covering every run given.
    let mut many: Vec<std::ops::Range<usize>> = (0..1000).map(|k| k * 100..k * 100 + 1).collect();
    crate::gpu_scene::join_fill_runs(&mut many);
    assert!(many.len() <= 64, "{} runs", many.len());
    assert_eq!(many.first().map(|r| r.start), Some(0));
    assert_eq!(many.last().map(|r| r.end), Some(99_901));
    assert!(many.windows(2).all(|w| w[0].end < w[1].start));
}
