//! The live tool's preview: `preview` and the per-tool geometry arm
//! `preview_one`.
use super::*;

impl Editor {
    pub(crate) fn preview(&mut self, p: Parameters, apply: bool) -> Result<()> {
        // Bend's centre is the action centre: the frame follows `bend.base`
        // however it changed (panel fields, a click, undo inside the tool).
        let bend_center = (self
            .session
            .live
            .as_ref()
            .is_some_and(|l| l.tool == Tool::Bend))
        .then_some(p.bend.base);
        let result = self.preview_tool(p, apply);
        if result.is_ok()
            && let Some(center) = bend_center
            && let Some(frame) = self
                .session
                .live
                .as_mut()
                .and_then(|l| l.action_frame.as_mut())
        {
            frame.center = center;
        }
        // Back to the mode the selection was made in, with that selection
        // (SI-05/06), whether or not the preview worked.
        self.keep_inferred_source();
        result?;
        // Constrain to Background acts after the tool's own change.
        self.constrain_preview()?;
        self.slip_preview_uvs();
        Ok(())
    }
    /// Slip UVs (spec transform-parity-2026-12-03 TX-01): on a tool that
    /// offers it, in a component mode, every moved point takes the UVs of
    /// the drag's base surface where it now sits. Runs on the finished
    /// preview, so falloff, Symmetry and Constrain are all in the move.
    fn slip_preview_uvs(&mut self) {
        let Some(live) = self.session.live.as_ref() else {
            return;
        };
        let p = &live.params;
        if !p.slip_uvs
            || p.uv.is_some()
            || self.scene.selection.mode.is_item_selection()
            || !crate::transforms::transform_options::slips_uvs(live.tool)
        {
            return;
        }
        for item in self.scene.items.iter_mut() {
            if let Some(before) = live.base.item(item.id)
                && !crate::Shared::same(before.mesh.shared(), item.mesh.shared())
            {
                crate::uv::slip_uvs::slip_moved_points(&before.mesh, &mut item.mesh);
            }
        }
    }
    pub(super) fn preview_tool(&mut self, p: Parameters, apply: bool) -> Result<()> {
        let live = self.session.live.as_ref().ok_or("No active tool")?;
        if live.tool == Tool::UvRelax {
            return self.preview_relax(p);
        }
        // Started from a UV view: the pipe runs on the map's UVs (UVT-130,
        // uv_pipe.rs).
        if p.uv.is_some() && crate::uv_pipe::runs_on_uvs(live.tool) {
            return self.preview_uv(p, apply);
        }
        // Several active meshes: the tool runs on each (multi_tools.rs).
        if let Some(targets) = Self::tool_mesh_targets(live.tool, &live.base) {
            return self.preview_on_meshes(&targets, p, apply);
        }
        // Tweak grabs an element of any active mesh and edits that mesh.
        if live.tool == Tool::Tweak
            && let Some(grab) = p.tweak
            && live.base.is_other_active_mesh(grab.item)
        {
            return self.preview_on_meshes(&[grab.item], p, apply);
        }
        self.preview_one(p, apply)
    }
    /// One live tool preview on the primary mesh.
    pub(crate) fn preview_one(&mut self, mut p: Parameters, apply: bool) -> Result<()> {
        let inferred = self.inferred_mode();
        let live = self.session.live.as_ref().ok_or("No active tool")?;
        let mut scene = live.base.clone();
        // An inferred start: the tool and every layer see its own mode.
        if let Some(mode) = inferred {
            scene.selection.mode = mode;
        }
        // Twist Bevel's note about a group across the symmetry plane.
        let mut twist_note: Option<String> = None;
        match live.tool {
            Tool::Sphere | Tool::Cylinder => self.preview_radial_primitive(&mut scene, live, &p)?,
            Tool::Box => {
                if !apply && !live.applied && p.cube_shape() == live.params.cube_shape() {
                    self.session
                        .live
                        .as_mut()
                        .ok_or("No active primitive")?
                        .params = p;
                    return Ok(());
                }
                self.preview_box(&mut scene, &p)?;
            }
            Tool::EdgeExtend
                if self.active_symmetry().axis.is_some()
                    && (p.rotation_delta != DVec3::ZERO || p.scale_delta != DVec3::ONE) =>
            {
                self.preview_edge_extend_mirrored(&mut scene, live, &p)?
            }
            Tool::EdgeExtend => self.preview_edge_extend(&mut scene, live, &p)?,
            Tool::EdgeCrease => self.preview_edge_crease(&mut scene, &p)?,
            Tool::EdgeSlide => self.preview_edge_slide(&mut scene, &p)?,
            Tool::EdgeExtrude => self.preview_edge_extrude(&mut scene, &p)?,
            Tool::EdgeBevel | Tool::EdgeChamfer => self.preview_edge_bevel(&mut scene, live, &p)?,
            Tool::VertexCreate => self.preview_vertex_create(&mut scene, &p)?,
            Tool::VertexBevel | Tool::VertexExtrude | Tool::VertexMerge | Tool::VertexTear => {
                self.preview_vertex_tool(&mut scene, live, &p)?
            }
            Tool::LoopSlice
            | Tool::EdgeSlice
            | Tool::PolygonSlice
            | Tool::CurveSlice
            | Tool::PenSlice
            | Tool::PrimitiveSlice
            | Tool::AxisSlice => {
                crate::slice::preview(live.tool, &mut scene, &p.slice, self.active_symmetry())?
            }
            Tool::Contour => crate::contour::preview(&mut scene, &p.contour)?,
            Tool::Mirror
            | Tool::Lathe
            | Tool::Clone
            | Tool::Array
            | Tool::RadialArray
            | Tool::CurveExtrude
            | Tool::CurveClone
            | Tool::ScatterClone
            | Tool::Symmetrize => crate::duplicate::preview(
                live.tool,
                &mut scene,
                &p.duplicate,
                self.next_item_id,
                self.active_symmetry(),
            )?,
            Tool::VertexSlide => self.preview_vertex_slide(&mut scene, &p)?,
            Tool::Push | Tool::Smooth => self.preview_push_or_smooth(&mut scene, live, &p)?,
            Tool::UvProject
            | Tool::UvViewProject
            | Tool::UvUnwrap
            | Tool::UvRelax
            | Tool::UvPelt
            | Tool::UvPeeler => {
                let item = scene.active().ok_or("Select a mesh")?;
                let weights = self.falloff_weights(&scene, item.id)?;
                if let Some(mesh) =
                    crate::uv_relax::uv_tool_geometry(live.tool, &scene, &p, weights.as_deref())?
                {
                    scene.active_mut().unwrap().mesh = mesh.into();
                }
            }
            Tool::UvBoxTransform => self.preview_uv_box_transform(&mut scene, &p)?,
            Tool::Jitter | Tool::Quantize | Tool::RadialAlign | Tool::LinearAlign => {
                self.preview_point_arrange(&mut scene, live, &p)?
            }
            Tool::SymmetryTool => {
                self.symmetry_unpaired = self.preview_symmetry_fix(&mut scene, &p)?;
            }
            Tool::Bend => self.preview_bend(&mut scene, &p)?,
            Tool::EdgeRelax => {
                let edges = scene.selection.edges.clone();
                let item = scene.active().ok_or("Select a mesh for Edge Relax")?;
                let mut mesh =
                    crate::edge_relax::edge_relax_with(&item.mesh, &edges, p.shift, &p.edge_relax)?;
                // FOM-09: a falloff weighs only Offset, point by point: the
                // relax without Offset, plus each point's weighted share of
                // what Offset adds.
                if let Some(w) = self.falloff_weights(&scene, item.id)? {
                    let relaxed =
                        crate::edge_relax::edge_relax_with(&item.mesh, &edges, 0., &p.edge_relax)?;
                    for (v, q) in mesh.vertices.iter_mut().enumerate() {
                        *q = relaxed.vertices[v] + (*q - relaxed.vertices[v]) * w[v];
                    }
                }
                scene.active_mut().unwrap().mesh = mesh.into();
            }
            Tool::Chamfer => self.preview_chamfer(&mut scene, &p)?,
            Tool::Inset | Tool::Shift => self.preview_inset_or_shift(&mut scene, live, &p)?,
            Tool::SmartInset => self.preview_smart_inset(&mut scene, &p)?,
            Tool::PolyHaul => self.preview_poly_haul(&mut scene, &p)?,
            Tool::SketchExtrude => self.preview_sketch_extrude(&mut scene, &p)?,
            Tool::SmoothShift | Tool::Thicken => {
                self.preview_smooth_shift_or_thicken(&mut scene, live, &p)?
            }
            Tool::Extrude => return self.preview_extrude(scene, p, apply),
            Tool::TwistBevel => twist_note = self.preview_twist_bevel(&mut scene, live, &p)?,
            Tool::Bevel => self.preview_bevel(&mut scene, &p, apply)?,
            Tool::Tweak => self.preview_tweak(&mut scene, live, &mut p)?,
            Tool::Transform | Tool::Move | Tool::Rotate | Tool::Scale => {
                self.preview_transform(&mut scene, live, &mut p)?
            }
        }
        self.finish_preview(scene, p, twist_note)
    }

    /// The shared end of every preview: the edited scene becomes the
    /// editor's scene and the live tool remembers the values that made it.
    pub(crate) fn finish_preview(
        &mut self,
        mut scene: Scene,
        p: Parameters,
        twist_note: Option<String>,
    ) -> Result<()> {
        // A drag that only moves points skips re-checking every polygon.
        if let Some(live) = &self.session.live {
            // (A packed mesh, a Static Mesh, answers `validate` from the
            // slot without being opened: nothing to prove, and opening
            // it here unpacked it on every frame of a drag.)
            for item in scene.items.iter().filter(|i| !i.mesh.has_packed()) {
                if let Some(before) = live.base.item(item.id) {
                    item.mesh.shared().prove_points_moved(before.mesh.shared());
                }
            }
        }
        // ACS-31: a dragged guide's twin follows in the preview too.
        if let Some(live) = &self.session.live {
            crate::character_rig::sync(&mut scene, &live.base);
        }
        scene.validate()?;
        // Item-mode copies take new ids (DS-12).
        self.next_item_id = self.next_item_id.max(scene.next_id);
        self.scene = scene;
        if twist_note.is_some() {
            self.symmetry_note = twist_note;
        }
        let l = self.session.live.as_mut().ok_or("No tool")?;
        l.params = p;
        l.preview_error = None;
        l.applied = true;
        Ok(())
    }

    /// Twist Bevel on the active mesh (twist-bevel-2026-11-15): the shared
    /// pipe's falloff (one weight per tube, read at its base centre),
    /// symmetry (mirror-image tubes) and the action axis (Rotation Axis =
    /// Action Axis) go to `twist_bevel_geometry`. Returns the symmetry
    /// note, if any.
    pub(super) fn preview_twist_bevel(
        &self,
        scene: &mut Scene,
        live: &Live,
        p: &Parameters,
    ) -> Result<Option<String>> {
        // PB-O-01 as Bevel: nothing selected works on every polygon and
        // leaves nothing selected.
        let everything = scene.selection.faces.is_empty();
        let item = scene.active().ok_or("Select an item")?;
        let selected: Vec<u32> = if everything {
            (0..item.mesh.faces.len() as u32).collect()
        } else {
            scene.selection.faces.to_vec()
        };
        let world = scene.world_matrix(item.id)?;
        // Distances are entered in world units on the item's own scale
        // (uniform scale assumed, as for Inset and Shift).
        let scale = crate::scene::uniform_scale(world);
        let options = crate::TwistBevelOptions {
            shift: p.twist_bevel.shift / scale,
            inset: p.twist_bevel.inset / scale,
            ..p.twist_bevel
        };
        // FAL (spec section 5, TB-Q05): a position falloff is read at each
        // tube's base centre; one that reads points (a weight map, the
        // selection) gives the mean of the tube's point weights.
        let field = self.active_falloff();
        let point_weights = match &field {
            Some(f) if f.reads_map() || f.reads_selection() => Some(f.weights(scene, item.id)?),
            _ => None,
        };
        let weight = |centre: DVec3, points: &[u32]| -> f64 {
            let Some(field) = &field else { return 1. };
            match &point_weights {
                Some(w) => {
                    points.iter().map(|&v| w[v as usize]).sum::<f64>() / points.len().max(1) as f64
                }
                None => field.weight_at_local(
                    world.transform_point3(centre),
                    crate::falloff::own_space(world).transform_point3(centre),
                    0,
                    Default::default(),
                ),
            }
        };
        let symmetry = self.active_symmetry();
        let primary = self.symmetry_primary(scene);
        // World axes in the mesh's coordinates: the action axis falls back
        // to world Y and the side axis is world X on a rotated item too.
        let to_local = world.inverse();
        let world_axes = glam::DMat3::from_cols(
            to_local.transform_vector3(DVec3::X),
            to_local.transform_vector3(DVec3::Y),
            to_local.transform_vector3(DVec3::Z),
        );
        let action_axis = live
            .action_frame
            .map(|f| to_local.transform_vector3(self.action_axis(f)))
            .unwrap_or(world_axes.y_axis);
        let pipe = crate::TwistBevelPipe {
            weight: field
                .is_some()
                .then_some(&weight as &dyn Fn(DVec3, &[u32]) -> f64),
            symmetry: symmetry.axis.map(|_| (symmetry, primary)),
            action_axis,
            world_axes,
        };
        let result = crate::twist_bevel_geometry(&item.mesh, &selected, &options, &pipe)?;
        let topology_changed = result.mesh != *item.mesh;
        scene.active_mut().unwrap().mesh = result.mesh.into();
        scene.selection.faces = if everything {
            Default::default()
        } else {
            result.selected.into()
        };
        if topology_changed {
            scene.selection.vertices.clear();
            scene.selection.edges.clear();
        }
        Ok(result.note)
    }
}

/// Re-mark the polygons using `moved` points after a component transform
/// (AFS-06, GitHub #24). A transform that squashes polygons flat (a scale
/// to 0, or a falloff folding a ring onto its neighbour) keeps them, marked
/// as deliberate degenerate polygons, rather than refusing the edit. A
/// marked polygon the transform gives its area back loses the mark (so
/// tools and exports treat it as ordinary again), unless it repeats a
/// point, which always needs it. Only point moves are excused: repeated
/// points and non-finite coordinates are still refused by `validate`.
pub(super) fn mark_flat_polygons(mesh: &mut crate::Mesh, moved: &[u32]) {
    let changes = flat_mark_changes(mesh, moved);
    for (f, flat) in changes {
        if flat {
            mesh.attributes.degenerate_faces.insert(f);
        } else {
            mesh.attributes.degenerate_faces.remove(&f);
        }
    }
}

/// The polygons around `moved` whose flat mark `mark_flat_polygons` must
/// change, each with whether it is now flat.
fn flat_mark_changes(mesh: &crate::Mesh, moved: &[u32]) -> Vec<(u32, bool)> {
    let marked = &mesh.attributes.degenerate_faces;
    let change = |f: u32| -> Option<(u32, bool)> {
        let fi = f as usize;
        if mesh.is_polyline(fi) {
            return None;
        }
        let flat = mesh.normal(fi) == glam::DVec3::ZERO;
        let is_marked = marked.contains(&f);
        if flat && !is_marked {
            Some((f, true))
        } else if !flat && is_marked && !crate::geometry::mesh::repeats(&mesh.faces[fi].vertices) {
            Some((f, false))
        } else {
            None
        }
    };
    // As `prove_points_moved`: when most points move, test each polygon
    // once instead of going round every point's polygons.
    if moved.len() * 2 >= mesh.vertices.len() {
        return (0..mesh.faces.len() as u32).filter_map(change).collect();
    }
    let around = mesh.point_faces();
    let mut faces: Vec<u32> = moved
        .iter()
        .flat_map(|&v| around.of(v).iter().copied())
        .collect();
    faces.sort_unstable();
    faces.dedup();
    faces.into_iter().filter_map(change).collect()
}
