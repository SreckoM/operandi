//! Live previews of the deform, UV and point tools: one function per tool, called from
//! `Editor::preview_one` (preview.rs).

use super::*;

impl Editor {
    /// Push and Smooth.
    pub(super) fn preview_push_or_smooth(
        &self,
        scene: &mut Scene,
        live: &Live,
        p: &Parameters,
    ) -> Result<()> {
        let points = crate::transform_vertices(scene)?;
        let item = scene.active().ok_or("Select a mesh")?;
        let weights = self.falloff_weights(scene, item.id)?;
        let mesh = if live.tool == Tool::Push {
            // Distance is a world length; the mesh is local (uniform
            // scale assumed, as for Vertex Extrude).
            let scale = crate::scene::uniform_scale(scene.world_matrix(item.id)?);
            let faces =
                (scene.selection.mode == Mode::Polygon).then_some(scene.selection.faces.as_slice());
            // Element Push (hands-on 2026-11-17): with an Element
            // falloff the picked element's normal is the one
            // direction, so a polygon moves as one flat piece and
            // its Range neighbours follow it.
            let element = self
                .falloff_element
                .filter(|g| g.item == item.id)
                .filter(|_| self.has_element_falloff())
                .map(|g| crate::deform::element_normal(&item.mesh, g.element));
            match element {
                Some(dir) => crate::deform::push_along(
                    &item.mesh,
                    &points,
                    dir,
                    p.shift / scale,
                    weights.as_deref(),
                )?,
                None => crate::deform::push_geometry(
                    &item.mesh,
                    &points,
                    p.shift / scale,
                    p.push_normals,
                    faces,
                    weights.as_deref(),
                )?,
            }
        } else {
            crate::deform::smooth_geometry(&item.mesh, &points, &p.smooth, weights.as_deref())?
        };
        scene.active_mut().unwrap().mesh = mesh.into();
        Ok(())
    }

    /// UV Box Transform.
    // UVT-43: on the UV proxy (the pipe swapped it in); selected UV
    // positions move by the box's edit, weighted by the falloff.
    pub(super) fn preview_uv_box_transform(&self, scene: &mut Scene, p: &Parameters) -> Result<()> {
        if p.uv.is_none() {
            return Err("Box Transform works in a UV view".into());
        }
        p.uv_box.validate()?;
        let item = scene.active().ok_or("Select a mesh")?;
        let id = item.id;
        let weights = self.falloff_weights(scene, id)?;
        let points = crate::transform_vertices(scene)?;
        let (lo, hi) = crate::uv_box::bounds(&item.mesh.vertices, points.iter().copied())
            .ok_or("Box Transform: no UVs selected")?;
        let mut mesh: crate::Mesh = (*item.mesh).clone();
        for &v in &points {
            let q = mesh.vertices[v as usize];
            let to = p.uv_box.apply(q.truncate(), lo, hi);
            let w = weights
                .as_ref()
                .map_or(1., |w| w.get(v as usize).copied().unwrap_or(0.));
            let moved = q.truncate().lerp(to, w);
            mesh.vertices[v as usize] = DVec3::new(moved.x, moved.y, q.z);
        }
        scene.active_mut().unwrap().mesh = mesh.into();
        Ok(())
    }

    /// Jitter, Quantize, Radial Align and Linear Align.
    pub(super) fn preview_point_arrange(
        &self,
        scene: &mut Scene,
        live: &Live,
        p: &Parameters,
    ) -> Result<()> {
        let item = scene.active().ok_or("Select a mesh")?;
        let weights = self.falloff_weights(scene, item.id)?;
        let mesh = crate::deform_finish::tool_geometry(live.tool, scene, p, weights.as_deref())?;
        // Symmetry: the primary side's result, mirrored (SYM3-12).
        let mut mesh = mesh;
        let symmetry = self.active_symmetry();
        let primary = self.symmetry_primary(scene);
        let base = &scene.active().unwrap().mesh;
        symmetry.mirror_moved(base, &mut mesh, primary);
        scene.active_mut().unwrap().mesh = mesh.into();
        Ok(())
    }

    /// Bend.
    pub(super) fn preview_bend(&self, scene: &mut Scene, p: &Parameters) -> Result<()> {
        let points = crate::transform_vertices(scene)?;
        let item = scene.active().ok_or("Select a mesh")?;
        let weights = self.falloff_weights(scene, item.id)?;
        let world = scene.world_matrix(item.id)?;
        let axes = self.bend_axes(scene);
        let direction = p.bend.direction(axes);
        // BN-45 (BH-Q12, provisional): an axis along the spine can't
        // turn it; the mesh stays as it was (see `bend_notice`).
        let bend = if p.bend.axis_along_spine(axes) {
            crate::BendOptions {
                angle: 0.,
                ..p.bend
            }
        } else {
            p.bend
        };
        // SYM3-12: the side the user works on bends as entered, the
        // other side with the mirrored base, spine and lean; seam
        // points stay on the plane (SYM3-13).
        let symmetry = self.active_symmetry();
        let primary = self.symmetry_primary(scene);
        let list: Vec<u32> = points.iter().copied().collect();
        let split = crate::symmetry_sides::split_points(&item.mesh, symmetry, &list, primary);
        let mirror = crate::symmetry_sides::WorldMirror::new(symmetry, world);
        let mesh = match mirror.filter(|_| split.is_two_sided()) {
            None => crate::bend::bend_geometry(
                &item.mesh,
                &points,
                world,
                &bend,
                direction,
                weights.as_deref(),
            )?,
            Some(m) => {
                let first: std::collections::BTreeSet<u32> =
                    split.primary.iter().copied().collect();
                let second: std::collections::BTreeSet<u32> = split.other.iter().copied().collect();
                let mut mesh = crate::bend::bend_geometry(
                    &item.mesh,
                    &first,
                    world,
                    &bend,
                    direction,
                    weights.as_deref(),
                )?;
                let mirrored = crate::BendOptions {
                    base: m.point(bend.base),
                    spine: m.vector(bend.spine),
                    ..bend
                };
                mesh = crate::bend::bend_geometry(
                    &mesh,
                    &second,
                    world,
                    &mirrored,
                    m.vector(direction),
                    weights.as_deref(),
                )?;
                let tolerance = crate::symmetry::match_tolerance(&item.mesh);
                for &v in &first {
                    if symmetry.side(item.mesh.vertices[v as usize], tolerance)
                        == Some(crate::Side::Plane)
                    {
                        let q = &mut mesh.vertices[v as usize];
                        *q = symmetry.onto_plane(*q);
                    }
                }
                mesh
            }
        };
        scene.active_mut().unwrap().mesh = mesh.into();
        Ok(())
    }

    /// Tweak: the grabbed element follows the pointer.
    pub(super) fn preview_tweak(
        &self,
        scene: &mut Scene,
        live: &Live,
        p: &mut Parameters,
    ) -> Result<()> {
        // The grabbed element's points move by the world offset
        // `delta`, nearby points by their falloff weight;
        // selection, topology and IDs stay as they were (TWK-22).
        if !p.delta.is_finite() {
            return Err("Tweak offset must be finite".into());
        }
        if let Some(grab) = p.tweak {
            let item = scene.active().ok_or("Select a mesh")?;
            if item.id != grab.item {
                return Err("Tweak edits the active mesh only".into());
            }
            let world = live.base.world_matrix(grab.item)?;
            let offset = world.inverse().transform_vector3(p.delta);
            // TWK-12/15/16 and TWK-20 (provisional Symmetry): which
            // points move and by how much comes from the press-time
            // mesh, worked out once per drag.
            let symmetry = self.active_symmetry();
            let base_mesh = &live.base.active().ok_or("Select a mesh")?.mesh;
            // In a UV view (UVT-131) Range may be in screen pixels
            // (UVT-Q11) and connectivity read from the 3D mesh
            // (UVT-Q12); see uv_pipe.rs.
            let uv_space = p.uv.as_ref();
            let mut options = p.tweak_options;
            if let Some(space) = uv_space
                && crate::uv_pipe::RANGE_UNITS == crate::uv_pipe::RangeUnits::Pixels
                && space.pixels_per_uv > 0.
            {
                options.range /= space.pixels_per_uv;
            }
            let uv_proxy = uv_space.and_then(|s| s.proxy.as_deref());
            let mesh_connectivity = uv_proxy
                .filter(|_| crate::uv_pipe::CONNECTIVITY == crate::uv_pipe::UvConnectivity::Mesh);
            let pieces = |seeds: &[u32]| mesh_connectivity.expect("checked").connected_in_3d(seeds);
            // The plan rides on the live parameters from frame to frame.
            let tear_off = uv_space.is_some_and(|space| space.tear_off);
            let same_tear_off = tear_off == live.params.uv.as_ref().is_some_and(|s| s.tear_off);
            let plan = match p.tweak_plan.take().or_else(|| {
                same_tear_off
                    .then(|| live.params.tweak_plan.clone())
                    .flatten()
            }) {
                Some(plan)
                    if plan.grab == grab
                        && plan.options == options
                        && plan.symmetry == symmetry =>
                {
                    plan
                }
                _ => {
                    // UVT-313: a selected piece uses all of its split
                    // corners as drag seeds. Without a selection, the
                    // picked element still drives Element Move.
                    if uv_proxy.is_some_and(|proxy| !proxy.allows_tweak(grab.element)) {
                        return Err("Element Move: press on a selected UV component".into());
                    }
                    let selected = uv_proxy.and_then(|proxy| proxy.selected_points.as_ref());
                    let seeds = selected
                        .filter(|_| tear_off)
                        .map(|points| points.iter().copied().collect());
                    let mut plan = crate::tweak::tweak_plan_with(
                        base_mesh,
                        world,
                        grab,
                        options,
                        symmetry,
                        mesh_connectivity
                            .is_some()
                            .then_some(&pieces as crate::tweak::PieceFinder<'_>),
                        seeds,
                    )?;
                    // Range and connectivity may find points outside the UV selection.
                    if let Some(points) = selected {
                        plan.moves.retain(|(v, _)| points.contains(v));
                    }
                    plan
                }
            };
            let item = scene.active_mut().ok_or("Select a mesh")?;
            crate::tweak_apply(&mut item.mesh, base_mesh, &plan, offset)?;
            p.tweak_plan = Some(plan);
        } else if p.delta != DVec3::ZERO {
            return Err("Tweak: press on a vertex, edge or polygon and drag".into());
        }
        Ok(())
    }

    /// Symmetry Tool: the active mesh made symmetric. Returns the points it
    /// could not pair.
    pub(super) fn preview_symmetry_fix(
        &self,
        scene: &mut Scene,
        p: &Parameters,
    ) -> Result<Vec<u32>> {
        let item = scene
            .active()
            .ok_or("Select a mesh for the Symmetry Tool")?;
        // Threshold is a world distance; the mesh is local (uniform
        // scale assumed, as for the other tools).
        let scale = scene
            .world_matrix(item.id)?
            .transform_vector3(DVec3::X)
            .length()
            .max(1e-12);
        let o = p.symmetry_fix;
        let fixed = crate::symmetry_fix::symmetry_fix(
            &item.mesh,
            self.active_symmetry(),
            o.threshold / scale,
            o.topology,
            o.reverse,
        )?;
        scene.active_mut().unwrap().mesh = fixed.mesh.into();
        Ok(fixed.unpaired)
    }
}
