//! A 3D view's projected path: geometry the graphics card doesn't hold
//! (no GPU, a numeric tool's preview, the item a primitive tool is
//! drawing) is projected here into screen triangles and outline edges.
//! Was the middle of `view_ui` (untangle batch 7).
use super::*;
pub(super) use crate::items::meshblend_strip_pick::StripMarks;

/// Which items the projected path draws, and with what.
#[derive(Clone, Copy)]
pub(super) struct ProjectedItems<'a> {
    /// The scene as drawn (a tool's preview or a Mesh Stack's result).
    pub display_scene: &'a operandi_core::Scene,
    pub orbit_items: &'a super::orbit_items::OrbitItems,
    pub r: Rect,
    /// The picking surface, built on first use.
    pub surface_cell: &'a std::cell::OnceCell<std::sync::Arc<picking::Surface>>,
    /// Items the graphics card draws; they are left out here.
    pub resident: &'a std::collections::BTreeSet<u64>,
    /// Items whose Display Visible hides them (CP-D01).
    pub display_hidden: &'a std::collections::BTreeSet<u64>,
    /// Items that draw with the active look.
    pub active_now: &'a operandi_core::fxhash::FxHashSet<u64>,
    /// The item a primitive tool is drawing.
    pub live_item: Option<u64>,
}

/// What the frame highlights: the selection's and the pointer's marks.
#[derive(Clone, Copy)]
pub(super) struct Highlights<'a> {
    /// The polygon under the pointer: item, polygon, depth.
    pub hover: Option<(u64, u32, f64)>,
    /// The polygons a dragged material would land on (PB-110).
    pub drop_flags: &'a Option<(u64, Vec<bool>)>,
    pub polygon_rollovers: bool,
    /// The symmetry half of the selected polygons, drawn dimmer.
    pub mirror_faces: &'a std::collections::BTreeSet<u32>,
    /// Item Highlight is a Style, not Outline (UIC-316).
    pub item_style: bool,
    /// Every selected item (N09).
    pub item_picked: &'a std::collections::HashSet<u64>,
    /// Item mode: the item under the pointer.
    pub whole_rollover: Option<u64>,
    /// MeshBlend strips (#114): selected, and the hovered one.
    pub strips: &'a StripMarks,
}

/// One front-facing polygon, projected to the screen.
pub(super) struct ProjectedFace<'a> {
    item: u64,
    face: usize,
    points: Vec<(Pos2, f64)>,
    normal: DVec3,
    indices: &'a [u32],
    tessellation: &'a [[u32; 3]],
    smooth: bool,
    wireframe: bool,
    style: view_display::Style,
    center: DVec3,
    plain: bool,
    /// Its unselected colour: its material's, as the graphics card
    /// draws it (#1125).
    base: Color32,
}

/// How one frame shades a projected face: the display styles' colours
/// and the camera, which every style's light is fixed to.
struct FaceShading {
    style_colors: crate::display_shading::StyleColors,
    view_basis: crate::display_shading::ViewBasis,
    eye: DVec3,
    forward: DVec3,
    perspective: bool,
}

impl FaceShading {
    /// The direction to the eye from a face's center, in double precision.
    fn toward_eye(&self, center: DVec3) -> DVec3 {
        if self.perspective {
            self.eye - center
        } else {
            -self.forward
        }
    }

    /// The direction to the eye from a face's center.
    fn to_eye(&self, center: DVec3) -> glam::Vec3 {
        self.toward_eye(center).as_vec3()
    }

    /// The face is turned away from the eye (or edge-on).
    fn faces_away(&self, normal: DVec3, center: DVec3) -> bool {
        normal.dot(self.toward_eye(center)) <= 0.
    }
}

/// An outline edge's priority where edges share a line: selected over
/// pre-highlighted over plain.
fn outline_priority(selected: bool, pre: bool) -> u8 {
    if selected { 2 } else { u8::from(pre) }
}

/// A polygon's unit normal and the average of its corners.
fn face_normal_and_center(world: &[DVec3], v: &[u32]) -> (DVec3, DVec3) {
    let n = v.len();
    let mut normal = DVec3::ZERO;
    let mut center = DVec3::ZERO;
    let p0 = world[v[0] as usize];
    for i in 0..n {
        let p = world[v[i] as usize];
        normal += (p - p0).cross(world[v[(i + 1) % n] as usize] - p0);
        center += p;
    }
    (normal.normalize_or_zero(), center / n as f64)
}

/// One flag per polygon of `item`: selected in Polygon mode (not a tag
/// selection). A per-frame lookup, so the face loop does no searching.
fn picked_polygons(selection: &operandi_core::Selection, item: &operandi_core::Item) -> Vec<bool> {
    let mut picked = vec![false; item.mesh.faces.len()];
    if selection.mode == Mode::Polygon && selection.tag.is_none() {
        for &f in selection.faces_of(item.id) {
            if let Some(p) = picked.get_mut(f as usize) {
                *p = true;
            }
        }
    }
    picked
}

/// MSS-103: the Mesh Stack ghost draws at most this many edges.
const GHOST_EDGE_BUDGET: usize = 200_000;
/// The sides of a flat Ellipsoid's or Cylinder's preview disc.
const FLAT_RADIAL_SIDES: usize = 64;
/// Sampled curves' outline keys start here, so they never merge with real
/// edges (point numbers).
const FIRST_SYNTHETIC_KEY: u32 = 0x8000_0000;

impl Operandi {
    /// The polygon under the pointer, when this frame pre-highlights one:
    /// item, polygon, depth.
    pub(super) fn view_hover(
        &self,
        hover_pos: Option<Pos2>,
        items: &ProjectedItems,
    ) -> Option<(u64, u32, f64)> {
        let ProjectedItems {
            display_scene,
            r,
            surface_cell,
            ..
        } = *items;

        let surface_cache = &self.surface_cache;
        let subdivision_cache = &self.subdivision_cache;
        let surface = || {
            surface_cell
                .get_or_init(|| surface_cache.get(display_scene, subdivision_cache))
                .clone()
        };
        hover_pos
            .filter(|_| {
                self.navigation.is_none()
                    && self.preset_browser.drag.is_none()
                    && (self.rollovers_on() || self.drop_drag.is_some())
                    && surface_cache.settled(display_scene)
                    && !surface_cache.hover_waits(&self.editor.scene)
            })
            .and_then(|p| {
                // A drop drag targets any item; selection rollovers
                // see what a click would pick.
                let only = if self.drop_drag.is_none() {
                    self.pick_only()
                } else {
                    Vec::new()
                };
                if self.drop_drag.is_some() {
                    return surface().pick_in(&self.camera, p, r, crate::picking::limit(&only));
                }
                // A rollover shows only what a click would pick (Astra
                // P6-005; Jason 2026-11-22): the click's own surface,
                // and only where the drawn mesh is that same mesh, so
                // faces that exist only on screen (Replicator copies,
                // Mesh Stack output) don't pre-highlight.
                let pick = self.pick_surface();
                let pick_scene = self
                    .editor
                    .evaluated(operandi_core::evaluate::Purpose::Pick);
                let hit = pick
                    .pick_in(&self.camera, p, r, crate::picking::limit(&only))
                    .filter(
                        |(id, _, _)| match (display_scene.item(*id), pick_scene.item(*id)) {
                            (Some(d), Some(k)) => operandi_core::MeshSlot::same(&d.mesh, &k.mesh),
                            _ => false,
                        },
                    );
                // Closest rollovers: the polygon pre-highlights only
                // when no point or edge is nearer.
                if self.closest_rollovers() {
                    return hit.filter(|_| {
                        matches!(
                            self.pick_closest_on(p, r, &pick),
                            Some((_, Component::Polygon(_)))
                        )
                    });
                }
                hit
            })
            // DA-6: a drop drag pre-highlights the target, never the
            // source.
            .filter(|(id, _, _)| self.drop_drag.is_none_or(|d| d.source != *id))
    }

    /// The front-facing polygons of the items the graphics card doesn't
    /// hold, each projected once.
    pub(super) fn projected_faces<'a>(&self, items: &ProjectedItems<'a>) -> Vec<ProjectedFace<'a>> {
        let ProjectedItems {
            display_scene,
            r,
            surface_cell,
            resident,
            display_hidden,
            live_item,
            ..
        } = *items;
        let surface_cache = &self.surface_cache;
        let subdivision_cache = &self.subdivision_cache;
        let shown = |i: &operandi_core::Item| {
            i.visible && !display_hidden.contains(&i.id) && !self.show_meshes_hides(i)
        };
        let (eye, _, _, forward) = self.camera.basis();
        let mut faces = Vec::new();
        let mut looks = self.resident_cache.face_looks();
        for item in display_scene
            .items
            .iter()
            .filter(|i| shown(i) && !resident.contains(&i.id) && !self.gpu_memory.unloaded(i.id))
        {
            // This view's look for the item (view_display.rs); the
            // projected path colours each face the way the shader would
            // (display_shading.rs).
            let Some(look) = items.orbit_items.look(item.id) else {
                continue;
            };
            let wireframe = look.style == view_display::Style::Wireframe;
            // The plain wire follows the overlay as on the GPU path
            // (Show Wireframe in Item Mode off: none, VS-6).
            let plain = look.draws_wire();
            // Scene and transforms are immutable during this preparation pass.
            // Preserve world_point's NaN fallback for invalid hierarchies.
            let world_matrix = items.orbit_items.matrix(display_scene, item.id);
            // Each point is transformed and projected once per frame, not
            // once per polygon corner.
            let projector = self.camera.projector(r);
            let world_points: Vec<DVec3> = item
                .mesh
                .vertices
                .iter()
                .map(|&v| world_matrix.map_or(DVec3::NAN, |m| m.transform_point3(v)))
                .collect();
            let screen_points: Vec<Option<(Pos2, f64)>> =
                world_points.iter().map(|&p| projector.project(p)).collect();
            for (fi, f) in item.mesh.faces.iter().enumerate() {
                if item.mesh.is_polyline(fi) {
                    continue;
                }
                let world: Vec<_> = f
                    .vertices
                    .iter()
                    .map(|&v| world_points[v as usize])
                    .collect();
                let normal = world
                    .iter()
                    .enumerate()
                    .map(|(i, &p)| (p - world[0]).cross(world[(i + 1) % world.len()] - world[0]))
                    .sum::<DVec3>()
                    .normalize_or_zero();
                let center = world.iter().copied().sum::<DVec3>() / world.len() as f64;
                let flat_preview = self.editor.session.live.as_ref().is_some_and(|live| {
                    live.tool == Tool::Box
                        && live_item == Some(item.id)
                        && live
                            .params
                            .size
                            .to_array()
                            .iter()
                            .filter(|&&s| s == 0.)
                            .count()
                            == 1
                        && live
                            .base
                            .active()
                            .is_some_and(|base| base.id == item.id && fi >= base.mesh.faces.len())
                });
                if !wireframe
                    && !flat_preview
                    && normal.dot(if self.camera.view == View::Perspective {
                        eye - center
                    } else {
                        -forward
                    }) <= 0.
                {
                    continue;
                }
                let projected: Option<Vec<_>> = f
                    .vertices
                    .iter()
                    .map(|&v| screen_points[v as usize])
                    .collect();
                if let Some(points) = projected {
                    // HID-03: picking's corner list only includes shown polygons.
                    let Some(tessellation) = surface_cell
                        .get_or_init(|| surface_cache.get(display_scene, subdivision_cache))
                        .visible_corners(item.id, fi)
                    else {
                        continue;
                    };
                    let smooth = operandi_core::subdivision::is_smooth_polygon(&item.mesh, fi);
                    faces.push(ProjectedFace {
                        item: item.id,
                        face: fi,
                        points,
                        normal,
                        indices: &f.vertices,
                        tessellation,
                        smooth,
                        wireframe,
                        style: look.style,
                        center,
                        plain,
                        base: looks.base(item, fi),
                    });
                }
            }
        }
        faces
    }

    /// The projected path's triangles and outline edges for this frame.
    pub(super) fn projected_geometry(
        &self,
        items: &ProjectedItems,
        faces: &[ProjectedFace],
        marks: &Highlights,
    ) -> (Vec<crate::gpu::Vertex>, outline::Outlines) {
        let mut triangles = Vec::new();
        // Shared edges: about half the visible corners.
        let mut outlines = outline::Outlines::with_capacity(
            faces.iter().map(|f| f.points.len()).sum::<usize>() / 2 + 16,
        );
        self.flat_faces(items, faces, marks, &mut triangles, &mut outlines);
        self.smooth_faces(items, marks, &mut triangles, &mut outlines);
        self.line_elements(items, marks, &mut outlines);
        self.projected_memory_boxes(items, &mut outlines);
        self.flat_radial_preview(items.r, &mut triangles);
        self.base_mesh_ghost(items.display_scene, items.r, &mut outlines);
        if crate::view::advanced_view::display_override(&self.display.settings)
            != crate::view::advanced_view::DisplayOverride::None
        {
            outlines = outline::Outlines::with_capacity(0);
        }
        (triangles, outlines)
    }

    /// Tool previews can temporarily use projected geometry instead of the
    /// resident draw path. Apply the same memory policy to those meshes.
    fn projected_memory_boxes(&self, items: &ProjectedItems, outlines: &mut outline::Outlines) {
        let watch = &self.gpu_memory;
        let automatic_boxes = self.viewport_preferences.items_over_card_memory
            == crate::viewport_preferences::ItemsOverMemory::ShowAsBoxes;
        let ids = watch
            .manual_unloads
            .iter()
            .chain(watch.stand_ins.iter().filter(|_| automatic_boxes));
        for &id in ids {
            let Some(item) = items.display_scene.item(id) else {
                continue;
            };
            if items.resident.contains(&id)
                || items.display_hidden.contains(&id)
                || !item.visible
                || self.show_meshes_hides(item)
                || crate::gpu_scene::hidden_whole(item)
            {
                continue;
            }
            let (Some(bounds), Some(matrix)) = (
                item.mesh.bounds(),
                items.orbit_items.matrix(items.display_scene, id),
            ) else {
                continue;
            };
            let color = box_colour(self.plain_wire_as(items.active_now.contains(&id)));
            let projector = self.camera.projector(items.r);
            for (i, [a, b]) in super::dense_box::box_edges(bounds, matrix)
                .into_iter()
                .enumerate()
            {
                if let (Some(a), Some(b)) = (projector.project(a), projector.project(b)) {
                    outlines.insert(
                        id,
                        i as u32 * 2,
                        i as u32 * 2 + 1,
                        outline::Edge {
                            ends: [a, b],
                            gradient: Vec2::ZERO,
                            color,
                            priority: 0,
                        },
                    );
                }
            }
        }
    }

    /// This frame's shading for projected faces.
    fn face_shading(&self) -> FaceShading {
        let (eye, right, up, forward) = self.camera.basis();
        FaceShading {
            // The display styles' colours, read once per frame.
            style_colors: crate::display_shading::StyleColors {
                matcap: self.display.settings.drawing.matcap,
                ..crate::display_shading::StyleColors::live()
            },
            view_basis: crate::display_shading::ViewBasis::new(
                right.as_vec3(),
                up.as_vec3(),
                forward.as_vec3(),
            ),
            eye,
            forward,
            perspective: self.camera.view == View::Perspective,
        }
    }

    /// Flat polygons: their fill and their edges.
    fn flat_faces(
        &self,
        items: &ProjectedItems,
        faces: &[ProjectedFace],
        marks: &Highlights,
        triangles: &mut Vec<crate::gpu::Vertex>,
        outlines: &mut outline::Outlines,
    ) {
        let ProjectedItems {
            display_scene,
            r,
            active_now,
            live_item,
            ..
        } = *items;
        let Highlights {
            hover,
            drop_flags,
            polygon_rollovers,
            mirror_faces,
            item_style,
            item_picked,
            whole_rollover,
            strips,
        } = *marks;
        let shading = self.face_shading();
        // N09: every selected item shows selected in Item mode, not
        // only the primary (a set: one lookup per face).
        for ProjectedFace {
            item: id,
            face: fi,
            points,
            normal,
            indices,
            tessellation,
            smooth,
            wireframe,
            style,
            center,
            plain,
            base: unselected,
        } in faces
        {
            // Every active mesh shows its own selected polygons
            // (multi_active.rs); Item mode highlights every selected
            // item (N09).
            let s = &display_scene.selection;
            let selected = (s.mode == Mode::Item && item_style && item_picked.contains(id))
                || (s.mode == Mode::Polygon
                    && s.tag.is_none()
                    && s.faces_of(*id).contains(&(*fi as u32)));
            let pre = (hover.is_some_and(|(i, f, _)| i == *id && f == *fi as u32)
                && self.editor.session.live.is_none()
                && polygon_rollovers)
                || (item_style && whole_rollover == Some(*id))
                || drop_flags
                    .as_ref()
                    .is_some_and(|(i, flags)| i == id && flags.get(*fi).copied() == Some(true));
            let mirror = selected
                && display_scene.selection.item == Some(*id)
                && mirror_faces.contains(&(*fi as u32));
            let pre_color = if pre {
                display_scene.item(*id).map_or_else(palette::rollover, |i| {
                    palette::polygon_rollover(&i.mesh, *fi)
                })
            } else {
                palette::rollover()
            };
            // Selection Fill Opacity / Wires Only (gpu_scene.rs
            // `Source::filled`).
            let fill_on = palette::selection_fill_strength() > 0.;
            let base = if mirror && fill_on {
                palette::selection_fill_over(palette::mirror_selection(), *unselected)
            } else if selected && fill_on {
                palette::selection_fill_over(palette::selection_fill(), *unselected)
            } else if pre {
                pre_color
            } else {
                *unselected
            };
            let strip_mark = strips.of(*id, *fi);
            let base = strip_mark.unwrap_or(base);
            // Faces are flat on this path; the center stands for the face.
            let fill = crate::display_shading::face_color(
                *style,
                base,
                normal.as_vec3(),
                shading.to_eye(*center),
                &shading.view_basis,
                &shading.style_colors,
                // A strip mark shows like a rollover, whatever the
                // Selection Fill setting (#114).
                ((mirror || selected) && fill_on) || pre || strip_mark.is_some(),
            );
            let color = if live_item == Some(*id)
                && self.editor.session.live.as_ref().is_some_and(|l| {
                    l.tool.is_primitive()
                        && l.base
                            .active()
                            .is_some_and(|i| i.id == *id && *fi >= i.mesh.faces.len())
                }) {
                palette::handles()[1]
            } else if selected {
                palette::selection()
            } else if pre {
                pre_color
            } else {
                self.plain_wire_as(active_now.contains(id))
            };
            let vertex =
                |point: &(Pos2, f64), color| outline::vertex(&self.camera, r, *point, color);
            // A smooth polygon fills with its evaluated surface and traces
            // its wire over it, below.
            if *smooth {
                continue;
            }
            if !*wireframe {
                for triangle in *tessellation {
                    for &j in triangle {
                        triangles.push(vertex(&points[j as usize], fill));
                    }
                }
            }
            let gradient = depth_gradient(&self.camera, r, points);
            // Plain edges only where the overlay draws them; highlighted
            // ones always.
            let edges = if *plain || selected || pre {
                points.len()
            } else {
                0
            };
            for i in 0..edges {
                let a = &points[i];
                let b = &points[(i + 1) % points.len()];
                outlines.insert(
                    *id,
                    indices[i],
                    indices[(i + 1) % indices.len()],
                    outline::Edge {
                        ends: [*a, *b],
                        gradient,
                        color,
                        priority: outline_priority(selected, pre),
                    },
                );
            }
        }
    }

    /// Subdivision surfaces (SDV-04/12): smooth polygons fill with their
    /// display-level surface; selection and rollover follow the cage
    /// polygon each piece comes from.
    fn smooth_faces(
        &self,
        items: &ProjectedItems,
        marks: &Highlights,
        triangles: &mut Vec<crate::gpu::Vertex>,
        outlines: &mut outline::Outlines,
    ) {
        let ProjectedItems {
            display_scene,
            r,
            surface_cell,
            resident,
            display_hidden,
            active_now,
            ..
        } = *items;
        let Highlights {
            hover,
            polygon_rollovers,
            item_style,
            item_picked,
            whole_rollover,
            ..
        } = *marks;
        let surface_cache = &self.surface_cache;
        let subdivision_cache = &self.subdivision_cache;
        let shown = |i: &operandi_core::Item| {
            i.visible && !display_hidden.contains(&i.id) && !self.show_meshes_hides(i)
        };
        let shading = self.face_shading();
        let mut looks = self.resident_cache.face_looks();
        // N09: every selected item shows selected in Item mode, not
        // only the primary (a set: one lookup per face).
        for item in display_scene.items.iter().filter(|i| {
            shown(i)
                && !resident.contains(&i.id)
                && !self.gpu_memory.unloaded(i.id)
                && operandi_core::subdivision::slot_has_smooth(&i.mesh)
        }) {
            let Some(look) = items.orbit_items.look(item.id) else {
                continue;
            };
            let wireframe = look.style == view_display::Style::Wireframe;
            let plain = look.draws_wire();
            let Some(surface) = self.subdivision_cache.get(item) else {
                continue;
            };
            let Some(matrix) = items.orbit_items.matrix(display_scene, item.id) else {
                continue;
            };
            let (mesh, sources) = (&surface.mesh, &surface.sources);
            let projector = self.camera.projector(r);
            let world: Vec<DVec3> = mesh
                .vertices
                .iter()
                .map(|&v| matrix.transform_point3(v))
                .collect();
            let screen: Vec<Option<(Pos2, f64)>> =
                world.iter().map(|&p| projector.project(p)).collect();
            // Refined point numbers are their own outline key space.
            let trace_owner = item.id | (1 << 63);
            let selection = &display_scene.selection;
            // Per-frame lookups, so the loop below does no searching
            // or allocating for the (many) interior pieces.
            let picked = picked_polygons(selection, item);
            let whole =
                item_style && selection.mode == Mode::Item && item_picked.contains(&item.id);
            let ndc: Vec<Option<[f32; 3]>> = screen
                .iter()
                .map(|p| p.map(|p| outline::vertex(&self.camera, r, p, Color32::WHITE).position))
                .collect();
            let visibility = (!item.elements.hidden.is_empty()).then(|| {
                surface_cell.get_or_init(|| surface_cache.get(display_scene, subdivision_cache))
            });
            for (sf, face) in mesh.faces.iter().enumerate() {
                let source = sources[sf];
                if !operandi_core::subdivision::is_smooth_polygon(&item.mesh, source)
                    || visibility
                        .is_some_and(|surface| surface.visible_corners(item.id, source).is_none())
                {
                    continue;
                }
                let v = &face.vertices;
                let n = v.len();
                let (normal, center) = face_normal_and_center(&world, v);
                if !wireframe && shading.faces_away(normal, center) {
                    continue;
                }
                if v.iter().any(|&i| ndc[i as usize].is_none()) {
                    continue;
                }
                let selected = whole || picked[source];
                let pre = (hover.is_some_and(|(i, f, _)| i == item.id && f == source as u32)
                    && self.editor.session.live.is_none()
                    && polygon_rollovers)
                    || (item_style && whole_rollover == Some(item.id));
                if !wireframe {
                    let fill_on = palette::selection_fill_strength() > 0.;
                    let base = marks.strips.of(item.id, source).unwrap_or_else(|| {
                        smooth_base(&mut looks, item, source, selected && fill_on, pre)
                    });
                    let fill = crate::display_shading::face_color(
                        look.style,
                        base,
                        normal.as_vec3(),
                        shading.to_eye(center),
                        &shading.view_basis,
                        &shading.style_colors,
                        (selected && fill_on) || pre,
                    );
                    for i in 1..n.saturating_sub(1) {
                        for j in [0, i, i + 1] {
                            let position = ndc[v[j] as usize].expect("checked above");
                            triangles.push(crate::gpu::Vertex {
                                position,
                                color: fill,
                            });
                        }
                    }
                }
                // The cage's edges, traced over the surface (plain
                // ones only where the overlay draws them).
                if !surface.traced[sf].iter().any(|&t| t) || !(plain || selected || pre) {
                    continue;
                }
                let points: Vec<_> = v
                    .iter()
                    .map(|&i| screen[i as usize].expect("checked above"))
                    .collect();
                let color = if selected {
                    palette::selection()
                } else if pre {
                    palette::polygon_rollover(&item.mesh, source)
                } else {
                    self.plain_wire_as(active_now.contains(&item.id))
                };
                let gradient = depth_gradient(&self.camera, r, &points);
                for i in (0..n).filter(|&i| surface.traced[sf][i]) {
                    outlines.insert(
                        trace_owner,
                        v[i],
                        v[(i + 1) % n],
                        outline::Edge {
                            ends: [points[i], points[(i + 1) % n]],
                            gradient,
                            color,
                            priority: outline_priority(selected, pre),
                        },
                    );
                }
            }
        }
    }

    /// Line elements and curves, which never enter the filled-face
    /// tessellator.
    fn line_elements(
        &self,
        items: &ProjectedItems,
        marks: &Highlights,
        outlines: &mut outline::Outlines,
    ) {
        let ProjectedItems {
            display_scene,
            r,
            display_hidden,
            active_now,
            ..
        } = *items;
        let hover = marks.hover;
        let shown = |i: &operandi_core::Item| {
            i.visible && !display_hidden.contains(&i.id) && !self.show_meshes_hides(i)
        };
        // Straight line elements never enter the filled-face tessellator.
        let mut synthetic: u32 = FIRST_SYNTHETIC_KEY;
        let projector = self.camera.projector(r);
        for (index, lines) in &items.orbit_items.lines {
            let item = &display_scene.items[*index];
            if !shown(item)
                || self.gpu_memory.unloaded(item.id)
                || items.orbit_items.look(item.id).is_none()
            {
                continue;
            }
            let Some(matrix) = items.orbit_items.matrix(display_scene, item.id) else {
                continue;
            };
            let point = |v: u32| matrix.transform_point3(item.mesh.vertices[v as usize]);
            for &fi in lines {
                let s = &display_scene.selection;
                let selected = (s.item == Some(item.id) && s.mode == Mode::Item)
                    || (s.mode == Mode::Polygon && s.faces_of(item.id).contains(&(fi as u32)));
                let pre = hover.is_some_and(|(id, f, _)| id == item.id && f == fi as u32);
                let color = if selected {
                    palette::selection()
                } else if pre {
                    palette::rollover()
                } else {
                    // Set Curves Color (CC-30) overrides the plain wire.
                    self.curve_override()
                        .unwrap_or_else(|| self.plain_wire_as(active_now.contains(&item.id)))
                };
                // Smooth curves draw their sampled shape; the keys are
                // made up so samples never merge with real edges.
                if let Some(operandi_core::PolygonRepresentation::Polyline { closed, curve }) =
                    item.mesh.attributes.representations.get(fi).copied()
                    && !curve.is_line()
                {
                    let control: Vec<DVec3> = item.mesh.faces[fi]
                        .vertices
                        .iter()
                        .map(|&v| point(v))
                        .collect();
                    let mut samples = operandi_core::curves::sample(
                        &control,
                        curve,
                        closed,
                        operandi_core::curves::FREEZE_STEPS,
                    );
                    if closed && let Some(&first) = samples.first() {
                        samples.push(first);
                    }
                    let projected: Vec<_> = samples.iter().map(|p| projector.project(*p)).collect();
                    for pair in projected.windows(2) {
                        if let [Some(qa), Some(qb)] = pair {
                            synthetic = synthetic.wrapping_add(2);
                            outlines.insert(
                                item.id,
                                synthetic,
                                synthetic + 1,
                                outline::Edge {
                                    ends: [*qa, *qb],
                                    gradient: Vec2::ZERO,
                                    color,
                                    priority: outline_priority(selected, pre),
                                },
                            );
                        }
                    }
                    continue;
                }
                for (a, b) in item.mesh.element_spans(fi) {
                    if let (Some(qa), Some(qb)) =
                        (projector.project(point(a)), projector.project(point(b)))
                    {
                        outlines.insert(
                            item.id,
                            a,
                            b,
                            outline::Edge {
                                ends: [qa, qb],
                                gradient: Vec2::ZERO,
                                color,
                                priority: outline_priority(selected, pre),
                            },
                        );
                    }
                }
            }
        }
    }

    /// A flat Ellipsoid or Cylinder being drawn shows as a filled disc.
    fn flat_radial_preview(&self, r: Rect, triangles: &mut Vec<crate::gpu::Vertex>) {
        // Approved temporary flat drawing display, separate from scene
        // topology/history/persistence. Exact reference flat mesh is open.
        if let Some(live) = &self.editor.session.live
            && let Some(radial) = live.params.radial
            && let Some(normal) = (0..3).find(|&axis| radial.radius[axis] == 0.)
        {
            let u = (normal + 1) % 3;
            let v = (normal + 2) % 3;
            let ring: Option<Vec<_>> = (0..FLAT_RADIAL_SIDES)
                .map(|i| {
                    let angle = std::f64::consts::TAU * i as f64 / FLAT_RADIAL_SIDES as f64;
                    let mut point = live.params.position;
                    point[u] += radial.radius[u] * angle.cos();
                    point[v] += radial.radius[v] * angle.sin();
                    self.camera.project(point, r)
                })
                .collect();
            if let (Some(ring), Some(center)) = (ring, self.camera.project(live.params.position, r))
            {
                for i in 0..ring.len() {
                    for point in [center, ring[i], ring[(i + 1) % ring.len()]] {
                        triangles.push(outline::vertex(
                            &self.camera,
                            r,
                            point,
                            palette::selection(),
                        ));
                    }
                }
            }
        }
    }

    /// MSS-103/108 with Drawing Style Wireframe (MSS-104): while the
    /// active mesh shows a level below its Mesh Stack's full result (a
    /// lower row picked, or Edit Base Mesh), the full result's edges
    /// drawn as a ghost over it. Shade draws in `draw_stack_ghost`.
    fn base_mesh_ghost(
        &self,
        display_scene: &operandi_core::Scene,
        r: Rect,
        outlines: &mut outline::Outlines,
    ) {
        use crate::viewport_preferences::GhostStyle;
        if self.viewport_preferences.ghost_style != GhostStyle::Wireframe {
            return;
        }
        let Some((base, result)) = self.stack_ghost_mesh() else {
            return;
        };
        if !display_scene
            .item(base)
            .is_some_and(|i| display_scene.shows(i))
        {
            return;
        }
        let ghost = u64::MAX - base;
        let color = crate::mesh_stack_ui::ghost_color(self.viewport_preferences.ghost_opacity);
        let edges = result.edges();
        for &(a, b) in edges.iter().take(GHOST_EDGE_BUDGET) {
            let world = |v: u32| display_scene.world_point(base, result.vertices[v as usize]);
            if let (Some(qa), Some(qb)) = (
                self.camera.project(world(a), r),
                self.camera.project(world(b), r),
            ) {
                outlines.insert(
                    ghost,
                    a,
                    b,
                    outline::Edge {
                        ends: [qa, qb],
                        gradient: Vec2::ZERO,
                        color,
                        priority: 0,
                    },
                );
            }
        }
    }
}

/// A polygon's screen-depth gradient, so widened edge strokes stay on top of
/// their own surface at every pixel. Taken from the polygon's best-shaped fan
/// triangle: a sliver (nearly collinear corners, common in imported n-gons
/// and thin polygons) gives a huge, wrong gradient that pushed strokes in
/// front of other surfaces as stray segments. Below one square pixel there
/// is no usable plane; use none.
/// A smooth polygon's fill before shading: the selection fill over its
/// material colour, the rollover colour, or its material colour (#1125).
fn smooth_base<'a>(
    looks: &mut crate::gpu_scene::FaceLooks<'_, 'a>,
    item: &'a operandi_core::Item,
    source: usize,
    selected_fill: bool,
    pre: bool,
) -> Color32 {
    if selected_fill {
        palette::selection_fill_over(palette::selection_fill(), looks.base(item, source))
    } else if pre {
        palette::polygon_rollover(&item.mesh, source)
    } else {
        looks.base(item, source)
    }
}

fn depth_gradient(camera: &crate::Camera, r: Rect, points: &[(Pos2, f64)]) -> Vec2 {
    let (mut best, mut j, mut k) = (0f32, 1, 2);
    for i in 1..points.len().saturating_sub(1) {
        let d1 = points[i].0 - points[0].0;
        let d2 = points[i + 1].0 - points[0].0;
        let det = (d1.x * d2.y - d1.y * d2.x).abs();
        if det > best {
            (best, j, k) = (det, i, i + 1);
        }
    }
    if best < 1.0 {
        return Vec2::ZERO;
    }
    let depth = |p: &(Pos2, f64)| outline::vertex(camera, r, *p, Color32::WHITE).position[2];
    let d1 = points[j].0 - points[0].0;
    let d2 = points[k].0 - points[0].0;
    let determinant = d1.x * d2.y - d1.y * d2.x;
    let (z0, z1, z2) = (depth(&points[0]), depth(&points[j]), depth(&points[k]));
    let (z1, z2) = (z1 - z0, z2 - z0);
    vec2(
        (z1 * d2.y - z2 * d1.y) / determinant,
        (d1.x * z2 - d2.x * z1) / determinant,
    )
}
