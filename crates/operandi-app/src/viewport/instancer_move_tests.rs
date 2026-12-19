//! An Instancer in the view: its own transform carries the copies without
//! rebuilding them, and Item mode marks a selected or hovered one
//! (Leo, 2026-12-18). Compared as pictures read back from the card, for
//! copies drawn as boxes and shaded.
use crate::selection_preferences::ItemHighlight;
use crate::tests::draw;
use crate::view_display::ReplicatorDisplay;
use crate::*;
use operandi_core::item_list::AddItemKind;
use operandi_core::replicator::Replicator;

const SIZE: egui::Vec2 = vec2(900., 600.);

struct View {
    app: Operandi,
    ctx: Context,
    rep: u64,
}

impl View {
    /// Three copies of a cube, 2 m apart; `None` without a graphics card.
    fn new(copies: ReplicatorDisplay) -> Option<Self> {
        let Some(state) = crate::performance_tests::headless_gpu() else {
            println!("no graphics device");
            return None;
        };
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let mut app = Operandi::empty();
        app.viewport_gpu = Some(crate::gpu::ViewportGpu::new(state));
        app.run(Command::NewMesh);
        let cube = app.editor.scene.active_mut().unwrap();
        cube.mesh = operandi_core::cube_geometry(DVec3::ZERO, DVec3::splat(0.5))
            .unwrap()
            .into();
        let cube = cube.id;
        app.run(Command::NewMesh);
        let cloud = app.editor.scene.active_mut().unwrap();
        cloud.mesh = operandi_core::Mesh {
            vertices: (-1..2)
                .map(|k| DVec3::new(f64::from(k) * 2., 0., 0.))
                .collect(),
            ..Default::default()
        }
        .into();
        let cloud = cloud.id;
        app.run(Command::AddItem(AddItemKind::Replicator));
        let rep = app.editor.scene.selection.item.unwrap();
        app.run(Command::SetReplicator {
            item: rep,
            settings: Box::new(Replicator {
                point_source: cloud,
                prototype: cube,
                ..Default::default()
            }),
        });
        app.editor.scene.item_mut(cube).unwrap().visible = false;
        app.run(Command::Mode(Mode::Item));
        app.run(Command::SelectItem(None));
        app.display.settings.drawing.replicators = copies;
        app.camera.view = crate::camera::View::Perspective;
        app.camera.target = DVec3::ZERO;
        app.camera.distance = 12.;
        Some(Self { app, ctx, rep })
    }

    fn picture(&mut self) -> Vec<u8> {
        self.picture_with(vec![])
    }

    fn picture_with(&mut self, events: Vec<egui::Event>) -> Vec<u8> {
        for _ in 0..4 {
            let _ = draw(&mut self.app, &self.ctx, SIZE, events.clone());
        }
        let gpu = self.app.viewport_gpu.as_ref().unwrap();
        gpu.read_views().remove(0).2
    }

    fn transform(&mut self) -> &mut operandi_core::Transform {
        let rep = self.rep;
        &mut self.app.editor.scene.item_mut(rep).unwrap().transform
    }
}

/// The pixels that differ clearly.
fn differing(a: &[u8], b: &[u8]) -> Vec<usize> {
    assert_eq!(a.len(), b.len());
    a.chunks(4)
        .zip(b.chunks(4))
        .enumerate()
        .filter(|(_, (a, b))| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 12))
        .map(|(i, _)| i)
        .collect()
}

/// Moved, turned and scaled a step at a time, the carried copies draw as
/// the same scene drawn by a fresh view does.
#[test]
fn a_carried_instancer_draws_as_one_made_there() {
    for copies in [ReplicatorDisplay::None, ReplicatorDisplay::All] {
        let Some(mut view) = View::new(copies) else {
            return;
        };
        let still = view.picture();
        for step in 1..=3 {
            let t = view.transform();
            t.translation = DVec3::new(0., f64::from(step) * 0.5, 0.3);
            t.rotation.y = f64::from(step) * 0.2;
            t.scale = DVec3::splat(1.2);
            let _ = view.picture();
        }
        let carried = view.picture();
        assert!(differing(&still, &carried).len() > 500, "the copies moved");
        let mut fresh = View::new(copies).unwrap();
        *fresh.transform() = view.transform().clone();
        let off = differing(&carried, &fresh.picture());
        assert!(off.len() < 40, "{copies:?}: {} pixels differ", off.len());
    }
}

/// So does a visible mesh moved beside the copies, which keeps them.
#[test]
fn a_mesh_moved_beside_copies_draws_where_it_is() {
    let scene = || {
        let mut view = View::new(ReplicatorDisplay::None)?;
        view.app.run(Command::NewMesh);
        let cube = view.app.editor.scene.active_mut().unwrap();
        cube.mesh = operandi_core::cube_geometry(DVec3::ZERO, DVec3::splat(0.5))
            .unwrap()
            .into();
        let id = cube.id;
        view.app.run(Command::Mode(Mode::Item));
        view.app.run(Command::SelectItem(Some(id)));
        Some((view, id))
    };
    let Some((mut view, id)) = scene() else {
        return;
    };
    let _ = view.picture();
    let place = |view: &mut View, id: u64, x: f64| {
        let t = &mut view.app.editor.scene.item_mut(id).unwrap().transform;
        t.translation = DVec3::new(x, 1.5, 0.);
        t.rotation.y = x;
    };
    for step in 1..=3 {
        place(&mut view, id, f64::from(step) * 0.5);
        let _ = view.picture();
    }
    let purpose = operandi_core::evaluate::Purpose::Display { base_edit: None };
    // (The kept copies are one per process: a test beside this one can
    // take the place, so it gets a few tries.)
    let kept = (4..20).any(|step| {
        let _ = view.app.editor.evaluated(purpose);
        place(&mut view, id, f64::from(step));
        !view.app.editor.evaluated(purpose).carried.is_empty()
    });
    assert!(kept, "the copies were kept");
    place(&mut view, id, 1.5);
    let carried = view.picture();
    let (mut fresh, id) = scene().unwrap();
    place(&mut fresh, id, 1.5);
    let off = differing(&carried, &fresh.picture());
    assert!(off.len() < 40, "{} pixels differ", off.len());
}

/// Selecting the Instancer marks its copies in the selection colour, as
/// boxes and shaded, for every Item Highlight; deselecting clears it.
#[test]
fn a_selected_instancer_is_marked() {
    for copies in [ReplicatorDisplay::None, ReplicatorDisplay::All] {
        let Some(mut view) = View::new(copies) else {
            return;
        };
        for highlight in [
            ItemHighlight::Outline,
            ItemHighlight::Style,
            ItemHighlight::OutlineAndStyle,
        ] {
            view.app.selection_preferences.item_highlight = highlight;
            let plain = view.picture();
            view.app.editor.scene.select_item(Some(view.rep));
            let marked = view.picture();
            let ring = differing(&plain, &marked);
            assert!(ring.len() > 150, "{copies:?} {highlight:?}: {}", ring.len());
            let accent = crate::theme::viewport::selection().to_array();
            let distance = |px: &[u8]| -> u32 {
                let parts = px[..3].iter().zip(&accent[..3]);
                parts.map(|(a, b)| u32::from(a.abs_diff(*b))).sum()
            };
            let toward = ring
                .iter()
                .filter(|&&i| {
                    let at = i * 4..i * 4 + 4;
                    distance(&marked[at.clone()]) < distance(&plain[at])
                })
                .count();
            // (A shaded copy's fill takes the selection fill, another colour.)
            let tinted = highlight.style() && copies == ReplicatorDisplay::All;
            assert!(
                toward * 10 >= ring.len() * if tinted { 4 } else { 8 },
                "{copies:?} {highlight:?}: {toward} of {} toward the colour",
                ring.len()
            );
            view.app.editor.scene.select_item(None);
            assert!(differing(&plain, &view.picture()).is_empty(), "cleared");
        }
    }
}

/// Selecting rebuilds neither the boxes nor the batches.
#[test]
fn marking_sends_no_geometry() {
    let Some(mut view) = View::new(ReplicatorDisplay::None) else {
        return;
    };
    // (The kept copies are one per process: a test beside this one can
    // make them anew, so it gets a few tries.)
    let quiet = (0..8).any(|_| {
        view.app.editor.scene.select_item(None);
        let _ = view.picture();
        let sent = view.app.viewport_gpu.as_ref().unwrap().uploaded_bytes();
        view.app.editor.scene.select_item(Some(view.rep));
        let _ = view.picture();
        view.app.viewport_gpu.as_ref().unwrap().uploaded_bytes() == sent
    });
    assert!(quiet, "selecting sent geometry every time");
}

/// The pointer over a copy pre-highlights the whole Instancer; a locked
/// (not selectable) one doesn't.
#[test]
fn a_hovered_copy_marks_its_instancer() {
    for copies in [ReplicatorDisplay::None, ReplicatorDisplay::All] {
        let Some(mut view) = View::new(copies) else {
            return;
        };
        let plain = view.picture();
        let r = view.app.viewport_rect;
        let at = view.app.camera.project(DVec3::ZERO, r).unwrap().0;
        assert_eq!(
            view.app.pick_replica_copy(at, r).map(|p| p.0),
            Some(view.rep)
        );
        // More than the copy under the pointer: the others light up too.
        // (Hovering waits while the copies, kept once per process, are made
        // anew for a test beside this one.)
        let marked = (0..20).any(|_| {
            let over = view.picture_with(vec![egui::Event::PointerMoved(at)]);
            differing(&plain, &over).len() > 150
        });
        assert!(marked, "{copies:?}");
    }
}

/// The first pointer move after the Instancer moved builds no picking
/// part again: the copies' kept ones go along, and a click finds each copy
/// where it is now (Leo, 2026-12-18: navigating right after a move hung).
#[test]
fn picking_after_a_move_keeps_the_copies_parts() {
    let Some(mut view) = View::new(ReplicatorDisplay::None) else {
        return;
    };
    let _ = view.picture();
    let r = view.app.viewport_rect;
    let up = DVec3::new(0., 2.5, 0.);
    let [old, new] = [DVec3::ZERO, up].map(|p| view.app.camera.project(p, r).unwrap().0);
    let under = |view: &View, at| view.app.pick_replica_copy(at, r).map(|p| p.0);
    // (The kept copies are one per process: a test beside this one can
    // make them anew, so it gets a few tries.)
    let quiet = (0..8).any(|_| {
        view.transform().translation = DVec3::ZERO;
        assert_eq!(under(&view, old), Some(view.rep));
        assert_eq!(under(&view, new), None);
        let before = view.app.surface_cache.part_builds();
        view.transform().translation = up;
        assert_eq!(under(&view, new), Some(view.rep), "where it is now");
        assert_eq!(under(&view, old), None, "not where it was");
        // A pointer move, then an orbit starts with no search at all.
        let _ = view.picture_with(vec![egui::Event::PointerMoved(new)]);
        view.app.surface_cache.part_builds() == before
    });
    assert!(quiet, "each move built the copies' picking parts again");
}
