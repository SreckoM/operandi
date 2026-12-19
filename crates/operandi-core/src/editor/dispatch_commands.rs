//! The tool, selection and polygon commands, in groups; each group hands
//! a command it doesn't know to the next. Were one `match` in
//! `dispatch_after_mesh_stack` (split-the-giants, 2026-12-01). The order
//! of the groups and of the arms inside them is the order of that match:
//! an arm with a guard comes before the plain arm for the same command.
use super::*;
use crate::Falloff;

impl Editor {
    /// The tool sessions' commands: Extrude's start, Smooth Shift, Bridge,
    /// Spike, Reduction, the numeric primitives, the action context.
    /// A command that isn't one of these goes on to the next group.
    pub(super) fn run_tool_session_command(
        &mut self,
        cmd: Command,
        report: &mut Option<crate::history_completion::HistoryReport>,
    ) -> Result<()> {
        match cmd {
            Command::FlipPolygons | Command::FlipIt { .. } => {
                unreachable!("Flip is handled before session routing")
            }
            Command::UvToolSpace(_)
            | Command::UvMap(_)
            | Command::UvIsland(_)
            | Command::UvOp(_)
            | Command::UvTexel(_)
            | Command::UvSeam(_)
            | Command::UvSymmetry(_)
            | Command::UvTearOff(_)
            | Command::UvSymmetryCenter
            | Command::UvSymmetrize(_)
            | Command::UvToMesh
            | Command::UvTransfer
            | Command::UvIslandPreset { .. } => {
                unreachable!("UV edits are handled before session routing")
            }
            Command::ToggleSubdivision(_)
            | Command::SetSubdivision(_)
            | Command::Freeze(_)
            | Command::SetSmoothing { .. }
            | Command::SetRenderSettings(_)
            | Command::SetSceneTime(_) => {
                unreachable!("Subdivision and smoothing are handled before session routing")
            }
            Command::Pen(_)
            | Command::PenStart
            | Command::PenCapture(_)
            | Command::PenCaptureEnd(_)
            | Command::PenSelect(_)
            | Command::PenRefine(_) => unreachable!("Pen is handled before session routing"),
            Command::SolidSketchStart { .. }
            | Command::SolidSketch { .. }
            | Command::SolidSketchStrip => {
                unreachable!("Solid Sketch is handled before session routing")
            }
            Command::BeginExtrude => unreachable!("handled by I2 boundary"),
            Command::StartExtrude => {
                let live = self
                    .session
                    .live
                    .as_ref()
                    .filter(|l| l.tool == Tool::Extrude && !l.applied)
                    .ok_or("Activate Extrude first")?;
                let mut p = live.params.clone();
                p.extent = DVec3::ZERO;
                self.preview(p, true)?;
            }
            cmd @ (Command::ConfigureSmoothShift(_)
            | Command::ResetSmoothShift
            | Command::CloneSmoothShift
            | Command::SurfaceStateSave(_)
            | Command::SurfaceStateRecall(_)
            | Command::SurfaceStateRename(_)
            | Command::SurfaceStateDelete) => self.dispatch_surface(cmd)?,
            Command::ArmBridge => self.arm_bridge()?,
            Command::ConfigureBridge(p) => self.configure_bridge(p)?,
            Command::ResetBridge => self.configure_bridge(Default::default())?,
            Command::ArmSpike => self.arm_spike()?,
            Command::ConfigureSpike(s) => self.configure_spike(s)?,
            Command::ResetSpike => self.configure_spike(0.)?,
            Command::ResetPrimitive => self.reset_primitive()?,
            Command::PrimitiveUvs(on) => {
                let live = self
                    .session
                    .live
                    .as_ref()
                    .filter(|l| l.tool.is_primitive())
                    .ok_or("Make UVs needs a live Cube, Sphere or Cylinder")?;
                let params = Parameters {
                    make_uvs: on,
                    ..live.params.clone()
                };
                self.set_primitive_params(params)?;
            }
            Command::ArmReduction => self.arm_reduction()?,
            Command::ArmChannelHaul => self.arm_channel_haul()?,
            Command::InitializeReduction => self.initialize_reduction()?,
            Command::ConfigureReduction(p) => self.configure_reduction(p)?,
            Command::ArmEllipsoid => self.arm_ellipsoid()?,
            Command::ConfigureEllipsoid(p) => self.configure_ellipsoid(p)?,
            Command::ResetEllipsoid => {
                if self.session.live.is_some() || self.session.cone.is_some() {
                    return Err("Drop or Cancel the other tool before Ellipsoid Reset".into());
                }
                let mut staged = self.clone();
                staged.presets.forget::<crate::EllipsoidPreset>();
                if staged.session.ellipsoid.is_none() {
                    staged.arm_ellipsoid()?;
                }
                staged.configure_ellipsoid(Default::default())?;
                *self = staged;
            }
            Command::InsertEllipsoidUnit(destination) => self.insert_ellipsoid_unit(destination)?,
            Command::InsertShapeUnit(shape, destination) => {
                self.insert_shape_unit(shape, destination)?
            }
            Command::ArmShape(kind) => {
                if self.session.shape.is_some() {
                    return self.dispatch(Command::Drop);
                }
                if self.session.live.is_some()
                    || self.session.cone.is_some()
                    || self.session.ellipsoid.is_some()
                {
                    let mut staged = self.clone();
                    staged.dispatch(Command::Drop)?;
                    staged.dispatch(Command::ArmShape(kind))?;
                    *self = staged;
                    return Ok(());
                }
                self.arm_shape(kind)?;
            }
            Command::ConfigureShape(p) => self.configure_shape(p)?,
            Command::ResetShape => self.reset_shape()?,
            Command::ArmCone => self.arm_cone()?,
            Command::ConfigureCone(p) => self.configure_cone(p)?,
            Command::InsertUnit { tool, destination } => self.insert_unit(tool, destination)?,
            Command::ActionContext(context) => self.handle_action_context(context)?,
            Command::SetActionCenter(point)
                if self
                    .session
                    .live
                    .as_ref()
                    .is_some_and(|l| l.tool == Tool::Bend) =>
            {
                self.set_bend_center(point, None)?;
            }
            Command::ToolClick { point, plane } => {
                if plane > 2 {
                    return Err("The work plane must be 0, 1 or 2".into());
                }
                match self.session.live.as_ref().map(|l| l.tool) {
                    Some(Tool::Bend) => self.set_bend_center(point, Some(plane))?,
                    Some(_) => return Err("This tool has no click setup".into()),
                    None => return Err("No active tool".into()),
                }
            }
            cmd => return self.run_tool_step_command(cmd, report),
        }
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    /// The action centre, transform steps and the one-shot and configure
    /// commands of Chamfer, Poly Haul, Bevel and the falloffs.
    /// A command that isn't one of these goes on to the next group.
    pub(super) fn run_tool_step_command(
        &mut self,
        cmd: Command,
        report: &mut Option<crate::history_completion::HistoryReport>,
    ) -> Result<()> {
        match cmd {
            Command::SetActionCenter(point) => {
                let live = self
                    .session
                    .live
                    .as_mut()
                    .ok_or("No active transform tool")?;
                // ACS-07: any tool that pivots through the pivot service
                // takes a placed centre (the transforms, and Smooth Shift
                // and Thicken, ACS-20; the polygon stage's side, ACS-21).
                if live.action_frame.is_none() {
                    return Err("This tool has no center to move".into());
                }
                if live.applied {
                    return Err("Drop the current transform before moving its center".into());
                }
                if !point.is_finite() || point.abs().max_element() > 1e9 {
                    return Err("The center must be a finite point".into());
                }
                let frame = live.action_frame.ok_or("Missing action frame")?;
                // Selection axes under Symmetry follow the side the centre
                // was placed on (S-02), so centre, axes and the side that
                // drives the edit agree; other axes stay as they are.
                let basis = match &self.session.live {
                    Some(live)
                        if self.action_context.axis == crate::AxisOrientation::Selection
                            && live.params.uv.is_none() =>
                    {
                        let base = self.component_pivot_scene(&live.base, live.tool);
                        crate::pivot_service::PivotRequest {
                            placed: Some(point),
                            ..self.pivot_request(&base, live.tool)
                        }
                        .frame()
                        .map_or(frame.basis, |f| f.basis)
                    }
                    _ => frame.basis,
                };
                let live = self
                    .session
                    .live
                    .as_mut()
                    .ok_or("No active transform tool")?;
                live.action_frame = Some(crate::ActionFrame {
                    center: point,
                    basis,
                });
                live.placed_centre = Some(point);
            }
            Command::SetActionMainAxis(axis) => self.set_main_axis(axis)?,
            Command::SetActionAxis(axis) => self.set_action_axis(axis)?,
            Command::ActionAxisHandle(handle) => self.set_action_axis_handle(handle)?,
            Command::TurnActionAxis(frame) => self.turn_action_axis(frame)?,
            Command::ResetActionCenter => {
                let live = self
                    .session
                    .live
                    .as_ref()
                    .ok_or("No active transform tool")?;
                let frame = live.action_frame.ok_or("This tool has no center to move")?;
                // Resolved against the tool's base, so after a drag the
                // handle (center + delta) still sits on the moved selection.
                let own = self.pivot_frame(&live.base, live.tool)?;
                // Selection axes go back with the centre (S-02, see
                // `SetActionCenter`).
                let basis = if self.action_context.axis == crate::AxisOrientation::Selection
                    && live.params.uv.is_none()
                {
                    own.basis
                } else {
                    frame.basis
                };
                if let Some(live) = &mut self.session.live {
                    live.action_frame = Some(crate::ActionFrame {
                        center: own.center,
                        basis,
                    });
                    live.placed_centre = None;
                    live.main_axis = None;
                }
            }
            Command::CommitTransformStep => self.commit_transform_step()?,
            Command::CommitViewportTransformStep => self.finish_transform_step(false, true)?,
            Command::ContinueTransformStep => self.continue_transform_step()?,
            Command::DuplicateSelectedPolygons => {
                self.require_idle()?;
                let (scene, label) = self.component_copy_scene()?;
                let before = std::mem::replace(&mut self.scene, scene);
                self.record(label.into(), before);
            }
            Command::BeginPointCopyDrag => self.begin_point_copy_drag()?,
            Command::ConfigureChamfer(parameters) => {
                let live = self
                    .session
                    .live
                    .as_ref()
                    .filter(|l| l.tool == Tool::Chamfer)
                    .ok_or("Activate Chamfer Edit first")?;
                let mut p = live.params.clone();
                p.chamfer = parameters;
                self.preview(p, false)?;
                *self.presets.get_mut::<crate::ChamferPreset>() = parameters;
            }
            Command::ChamferOnce(parameters) => {
                if self.session.live.is_some() {
                    return Err("Finish or Cancel the active tool first".into());
                }
                let mut staged = self.clone();
                staged.dispatch(Command::Activate(Tool::Chamfer))?;
                staged.dispatch(Command::ConfigureChamfer(parameters))?;
                staged.dispatch(Command::Drop)?;
                *self = staged;
            }
            Command::PolyHaulOnce(offset) => {
                if self.session.live.is_some() {
                    return Err("Finish or Cancel the active tool first".into());
                }
                let mut staged = self.clone();
                staged.dispatch(Command::Activate(Tool::PolyHaul))?;
                let mut params = staged.session.live.as_ref().unwrap().params.clone();
                params.poly_haul_offset = offset;
                staged.dispatch(Command::Preview(params))?;
                staged.dispatch(Command::Drop)?;
                *self = staged;
            }
            Command::SketchExtrudeOnce(path) => self.handle_sketch_extrude_once(path)?,
            cmd @ (Command::ConfigureBevel(_)
            | Command::ResetBevel
            | Command::BevelStateSave(_)
            | Command::BevelStateRecall(_)
            | Command::BevelStateRename(_)
            | Command::BevelStateDelete
            | Command::ResetBevelState
            | Command::BevelProfile(_)) => {
                self.dispatch_bevel(cmd)?;
            }
            cmd @ (Command::SpatialFalloff(_)
            | Command::AddedFalloffs(_)
            | Command::SpatialFalloffMix(_)
            | Command::FalloffElementPick(_)
            | Command::FalloffStamps(_)
            | Command::FalloffPath(_)) => {
                self.dispatch_falloff_edit(cmd)?;
            }
            cmd => return self.run_tool_lifecycle_command(cmd, report),
        }
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub(super) fn falloff_edit_changes_weights(&self, cmd: &Command) -> bool {
        // Screen-space options take effect through their stamps. A screen
        // handle drag updates the options and then submits the new weights.
        let same_stamp_kind = |a: Falloff, b: Falloff| {
            a.stamped() && std::mem::discriminant(&a) == std::mem::discriminant(&b)
        };
        match cmd {
            Command::SpatialFalloff(field) => {
                self.spatial_falloff != *field
                    && !matches!((self.spatial_falloff, field), (Some(a), Some(b))
                        if same_stamp_kind(a, *b))
            }
            Command::AddedFalloffs(added) => {
                if self.added_falloffs.len() != added.len() {
                    return true;
                }
                let mut edits = self
                    .added_falloffs
                    .iter()
                    .zip(added)
                    .filter(|(a, b)| a != b);
                // An in-place edit to one stamped layer keeps its stamps
                // (remap_falloff_stamps). Other stack changes can remap them.
                edits.next().is_some_and(|(&(a, a_mix), &(b, b_mix))| {
                    a_mix != b_mix || !same_stamp_kind(a, b) || edits.next().is_some()
                })
            }
            Command::FalloffElementPick(pick) => self.falloff_element != *pick,
            Command::FalloffPath(points) => self.falloff_path != *points,
            Command::FalloffStamps(stamps) => self
                .falloff_stamps
                .iter()
                .map(|(key, weights)| (key, weights.as_ref()))
                .ne(stamps.iter()),
            // FO-32: the first layer's Mix Mode has no effect.
            _ => false,
        }
    }

    /// A tool's life: reset, activate, preview, apply, drop, cancel, and
    /// undo and redo.
    /// A command that isn't one of these goes on to the next group.
    pub(super) fn run_tool_lifecycle_command(
        &mut self,
        cmd: Command,
        report: &mut Option<crate::history_completion::HistoryReport>,
    ) -> Result<()> {
        let adjusting = matches!(cmd, Command::AdjustTransformStep(_));
        match cmd {
            Command::ConfigureExtrude(p) => self.handle_configure_extrude(p)?,
            Command::ResetPolyHaul => {
                let live = self
                    .session
                    .live
                    .as_ref()
                    .filter(|l| l.tool == Tool::PolyHaul)
                    .ok_or("Activate Poly Haul first")?;
                let mut p = live.params.clone();
                p.poly_haul_offset = 0.;
                self.dispatch(Command::Preview(p))?;
            }
            Command::ResetSketchExtrude => {
                let live = self
                    .session
                    .live
                    .as_ref()
                    .filter(|l| l.tool == Tool::SketchExtrude)
                    .ok_or("Activate Sketch Extrude first")?;
                let mut p = live.params.clone();
                p.sketch_precision = 30.;
                self.dispatch(Command::Preview(p))?;
            }
            Command::ResetBend => {
                let live = self
                    .session
                    .live
                    .as_ref()
                    .filter(|l| l.tool == Tool::Bend)
                    .ok_or("Activate Bend first")?;
                let mut p = live.params.clone();
                p.bend = crate::bend::reset(p.bend, self.bend_axes(&self.scene));
                self.dispatch(Command::Preview(p))?;
            }
            Command::ResetVertexMerge => {
                let live = self
                    .session
                    .live
                    .as_ref()
                    .filter(|l| l.tool == Tool::VertexMerge)
                    .ok_or("Activate the Merge Tool first")?;
                let mut p = live.params.clone();
                p.shift = MERGE_TOOL_DISTANCE;
                self.dispatch(Command::Preview(p))?;
            }
            Command::ResetExtrude => {
                let mut p = Parameters::default();
                if let Some(l) = &self.session.live {
                    p.extrude_uv_map = l.params.extrude_uv_map.clone();
                    p.extrude_uv_selected = l.params.extrude_uv_selected;
                }
                // Reset is atomic and can restore U while setters are unavailable.
                let mut staged = self.clone();
                if let Some(l) = &mut staged.session.live {
                    l.params.extrude_uvs = p.extrude_uvs;
                }
                staged.dispatch(Command::ConfigureExtrude(p))?;
                *self = staged;
            }
            // BN-01 / G3: every way of starting Bend (button, Ctrl+E, the
            // command line, scripts) goes through its tool-presets row, so
            // Automatic centre and Auto axis are in place for the life of
            // the tool and go back on drop (TP-12).
            Command::Activate(Tool::Bend)
                if !self
                    .session
                    .preset
                    .as_ref()
                    .is_some_and(|p| p.tool == Tool::Bend) =>
            {
                self.activate_preset(crate::tool_preset::BEND_ROW)?;
                // BN-47: a remembered Angle shows on the mesh at once, so
                // the panel and the preview agree.
                if let Some(l) = self.session.live.as_ref().filter(|l| l.tool == Tool::Bend)
                    && l.params.bend.angle != 0.
                {
                    let p = l.params.clone();
                    self.dispatch(Command::Preview(p))?;
                }
            }
            Command::Activate(t) => {
                self.close_copier_row_for(t);
                let after = self.handle_activate(t)?;
                // Section 8: warn when the points the tool edits lack
                // mirror partners.
                self.note_unpaired_points();
                if let AfterCommand::Done = after {
                    return Ok(());
                }
            }
            Command::ActivateDeform(preset) => self.activate_preset(preset.id())?,
            Command::ActivatePreset(name) => self.activate_preset(&name)?,
            Command::Preview(p) | Command::AdjustTransformStep(p) => {
                if adjusting {
                    self.resume_editable_transform_step()?;
                }
                // #184: the transform tools' Duplicate Mode sticks for the
                // session (transform_duplicate.rs).
                if self
                    .session
                    .live
                    .as_ref()
                    .is_some_and(|l| l.tool.transforms_items())
                {
                    *self
                        .presets
                        .get_mut::<crate::transform_duplicate::TransformDuplicatePreset>() =
                        p.transform_duplicate;
                }
                if let Err(error) = self.preview(p, false) {
                    if let Some(live) = self.session.live.as_mut()
                        && (matches!(live.tool, Tool::Bevel | Tool::TwistBevel | Tool::Extrude)
                            || live.tool.is_smooth_shift())
                    {
                        live.preview_error = Some(error.clone());
                    }
                    return Err(error);
                }
                if adjusting {
                    self.finish_transform_step(true, true)?;
                }
            }
            Command::ToolItemChannel { item, edit } => self.tool_item_channel(item, &edit)?,
            Command::Continue => self.handle_continue()?,
            Command::Apply => {
                if let AfterCommand::Done = self.handle_apply()? {
                    return Ok(());
                }
            }
            Command::Drop => {
                if let AfterCommand::Done = self.handle_drop()? {
                    return Ok(());
                }
            }
            Command::Cancel => self.handle_cancel(report)?,
            Command::Undo => self.handle_undo(report)?,
            Command::Redo => self.handle_redo(report)?,
            Command::Mode(_) => unreachable!("handled by Mode route"),
            cmd => return self.run_selection_set_or_polygon_command(cmd),
        }
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    /// Selection gestures and sets, parts, and the polygon commands.
    /// A command that isn't one of these goes on to the next group.
    pub(super) fn run_selection_set_or_polygon_command(&mut self, cmd: Command) -> Result<()> {
        match cmd {
            Command::BeginSelection => {
                self.require_idle()?;
                if self.selection_start.is_none() {
                    self.selection_start = Some(Box::new(self.scene.clone()));
                }
            }
            Command::EndSelection { cancel } => {
                let partners = std::mem::take(&mut self.session.gesture_partners);
                if !cancel {
                    self.scene.partners_last(&partners);
                }
                if let Some(before) = self.selection_start.take() {
                    if cancel {
                        self.scene.selection = before.selection;
                    } else if self.scene != *before {
                        self.record_selection("Selection".into(), *before);
                    }
                }
            }
            Command::Select {
                item,
                hit,
                replace,
                remove,
            } => self.select_with_symmetry(item, hit, replace, remove)?,
            Command::SelectPolygonSet(name) => self.handle_select_polygon_set(name)?,
            Command::AssignSelectionSet(name) => self.assign_selection_set(name)?,
            Command::UseSelectionSet { name, mode } => self.use_selection_set(name, mode)?,
            Command::DeleteSelectionSet(name) => self.delete_selection_set(name)?,
            Command::CreateSelectionSetGroup { name, sets } => {
                self.create_selection_set_group(name, sets)?
            }
            Command::DeleteSelectionSetGroup(name) => self.delete_selection_set_group(name)?,
            Command::SetPart(assignment) => self.set_part(assignment)?,
            Command::QuadruplePolygon => unreachable!("Quadruple is handled before task routing"),
            Command::SpinQuads => unreachable!("Spin Quad is handled before task routing"),
            Command::AlignPolygons => unreachable!("Align is handled before task routing"),
            Command::MakePolygon | Command::MakePolygonAs { .. } => {
                unreachable!("Make is handled before task routing")
            }
            Command::MakeCurve { .. }
            | Command::MakeCurveFill
            | Command::AlignWinding(_)
            | Command::UvRectangle(_)
            | Command::ConvertCurves { .. }
            | Command::CurveBoolean(_)
            | Command::OffsetCurves { .. }
            | Command::BezierTangent(_)
            | Command::Dicer(_)
            | Command::TransferVertexMap { .. } => {
                unreachable!("curve commands are handled before task routing")
            }
            Command::AddEdgePoint { .. }
            | Command::AddEdgeLoop { .. }
            | Command::AddEdgePointWith { .. }
            | Command::AddEdgeLoopWith { .. }
            | Command::EdgeCommand(_)
            | Command::SubdivideEdges { .. }
            | Command::SubdividePolygons { .. }
            | Command::UnsubdividePolygons(_)
            | Command::Detriangulate(_)
            | Command::UvUnwrap(_)
            | Command::UvAtlas(_)
            | Command::UvRelax(_)
            | Command::PackUvs(_)
            | Command::Remesh(_)
            | Command::SelectUvIslands(_)
            | Command::Boolean(_)
            | Command::MeshOpCreate(_)
            | Command::MeshBlend(_)
            | Command::Physics(_)
            | Command::MeshOpDelete(_)
            | Command::MeshOpMove { .. }
            | Command::MeshOpEnable { .. }
            | Command::MeshOpSet { .. }
            | Command::MeshOpRename { .. }
            | Command::MeshOpSelect(_)
            | Command::MeshOpIndex { .. }
            | Command::MeshOpSelOp { .. }
            | Command::MeshOpFreeze { .. }
            | Command::MeshOpFreezeAll
            | Command::MeshOpStash { .. }
            | Command::MeshStackPlace { .. }
            | Command::MeshStackUnplug { .. }
            | Command::MeshOpEditBase { .. }
            | Command::SolidDrill(_)
            | Command::AxisDrill(_)
            | Command::CenterSelection(_) => {
                unreachable!("Edge commands are handled before task routing")
            }
            Command::FlattenNgons => unreachable!("Flatten Ngons is handled before task routing"),
            Command::CleanupFloating(_) | Command::MeshCleanup { .. } => {
                unreachable!("Mesh Cleanup is handled before task routing")
            }
            Command::UnifyPolygons(_) => unreachable!("Unify is handled before task routing"),
            Command::SplitPolygon => unreachable!("Split is handled before task routing"),
            Command::SetPosition(_) => unreachable!("Set Position is handled before task routing"),
            Command::AbsoluteScale(_) => {
                unreachable!("Absolute Scaling is handled before task routing")
            }
            Command::ScaleOffsetPolygon(_) | Command::ScaleOffsetDetach(_) => {
                unreachable!("Scale Offset is handled before task routing")
            }
            Command::SetMaterial(_) => unreachable!("Set Material is handled before task routing"),
            Command::ShaderTree(_) => {
                unreachable!("Shader tree edits are handled before task routing")
            }
            Command::LoadPreset { .. }
            | Command::ImportScene { .. }
            | Command::InsertMaterialPreset { .. } => {
                unreachable!("Preset loads are handled before task routing")
            }
            Command::SetEnvironmentImage { .. } | Command::ApplyEnvironmentPreset { .. } => {
                unreachable!("Environment images and presets are set before task routing")
            }
            Command::ApplyMaterialPreset { .. } => {
                unreachable!("Material drops are handled before task routing")
            }
            Command::Triple => self.triple()?,
            Command::RemovePolygons => self.remove_polygons()?,
            Command::DeleteComponents => self.delete_components()?,
            Command::MergePolygons => self.merge_polygons()?,
            Command::CollapsePolygon => self.collapse_polygon()?,
            cmd => return self.run_selection_command(cmd),
        }
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    /// One component pick (`Command::Select`), with its mirror when
    /// Symmetry is on. Records an undo step unless a gesture is open.
    fn select_with_symmetry(
        &mut self,
        item: u64,
        hit: crate::Component,
        replace: bool,
        remove: bool,
    ) -> Result<()> {
        self.require_idle()?;
        let before = self.selection_start.is_none().then(|| self.scene.clone());
        let copies = self.scene.selection.take_uv_copies();
        self.scene.select_component(item, hit, replace, remove)?;
        // SYM-B2-10: with Symmetry on, a pick also selects the mirror
        // counterpart (measured for polygons; points and edges, and
        // removing, follow the same rule provisionally).
        if let Some(mirror) = self
            .scene
            .symmetric_counterpart(item, hit, self.active_symmetry())
            && mirror != hit
        {
            self.scene.select_component(item, mirror, false, remove)?;
            if self.selection_start.is_some() && !remove {
                self.session.gesture_partners.push((item, mirror));
            }
        }
        self.scene.selection.carry_uv_copies(copies, hit);
        if let Some(before) = before
            && self.scene != before
        {
            self.record_selection("Selection".into(), before);
        }
        Ok(())
    }

    /// Selection operations, symmetry, and selecting items.
    /// A command that isn't one of these goes on to the next group.
    pub(super) fn run_selection_command(&mut self, cmd: Command) -> Result<()> {
        match cmd {
            Command::Selection(operation) => {
                self.require_idle()?;
                let before = self.scene.clone();
                // SYM-LOOP-01..04: with Symmetry on, seed-reading commands
                // count only the picked side, then add the mirror side.
                let symmetry = self.active_symmetry();
                self.scene
                    .on_active_meshes(|s| s.selection_operation_symmetric(operation, symmetry))?;
                if self.scene != before {
                    self.record_selection(operation.label().into(), before);
                }
            }
            Command::SelectUvCopy(click) => self.select_uv_copy(click)?,
            Command::RememberUvEdgePicks {
                map,
                previous,
                remove,
                hits,
            } => {
                self.remember_uv_edge_picks(map, previous, remove, hits)?;
            }
            Command::ToggleSymmetry => self.toggle_symmetry()?,
            Command::Symmetry(symmetry) => self.set_symmetry(symmetry)?,
            Command::SelectSymmetrical => {
                self.require_idle()?;
                let before = self.scene.clone();
                self.scene.select_symmetrical(self.active_symmetry())?;
                if self.scene != before {
                    self.record_selection("Select Symmetrical".into(), before);
                }
            }
            Command::SymmetrizePolygons { side, merge } => {
                self.require_idle()?;
                let before = self.scene.clone();
                self.scene
                    .symmetrize_polygons(self.active_symmetry(), side, merge)?;
                if self.scene != before {
                    self.record("Symmetrize".into(), before);
                }
            }
            Command::Symmetrize(side) => {
                self.require_idle()?;
                let before = self.scene.clone();
                self.scene.symmetrize(self.active_symmetry(), side)?;
                if self.scene != before {
                    self.record("Symmetrize".into(), before);
                }
            }
            Command::SelectionFill { item, face } => {
                self.require_idle()?;
                let before = self.scene.clone();
                self.scene.fill_polygon_selection(item, face)?;
                // SYM3-30: the mirror region is filled too.
                if let Some(crate::Component::Polygon(g)) =
                    self.mirror_pick(item, crate::Component::Polygon(face))
                    && !self.scene.selection.faces_of(item).contains(&g)
                {
                    self.scene.fill_polygon_selection(item, g)?;
                }
                if self.scene != before {
                    self.record_selection("Selection Fill".into(), before);
                }
            }
            Command::SelectEdgeLoop { item, a, b, add } => {
                self.require_idle()?;
                let before = self.scene.clone();
                self.scene.select_edge_loop(item, (a, b), add)?;
                // SYM3-30: the mirror loop is added too.
                if let Some(crate::Component::Edge(x, y)) =
                    self.mirror_pick(item, crate::Component::Edge(a, b))
                    && !self
                        .scene
                        .selection
                        .edges_of(item)
                        .iter()
                        .any(|&(p, q)| (p.min(q), p.max(q)) == (x.min(y), x.max(y)))
                {
                    self.scene.select_edge_loop(item, (x, y), true)?;
                }
                if self.scene != before {
                    self.record_selection("Select Loop".into(), before);
                }
            }
            Command::SelectConnectedPolygons { item, face, add } => {
                self.require_idle()?;
                let before = self.scene.clone();
                self.scene.select_connected_polygons(item, face, add)?;
                // SYM3-30: the mirror piece is added too.
                if let Some(crate::Component::Polygon(g)) =
                    self.mirror_pick(item, crate::Component::Polygon(face))
                    && !self.scene.selection.faces_of(item).contains(&g)
                {
                    self.scene.select_connected_polygons(item, g, true)?;
                }
                if self.scene != before {
                    self.record_selection("Select Connected".into(), before);
                }
            }
            Command::SelectPolygonIslands { seeds, uv_map } => {
                self.select_polygon_islands(&seeds, uv_map)?;
            }
            Command::ClearSelection => {
                self.require_idle()?;
                let before = self.scene.clone();
                self.scene.clear_components();
                if self.selection_start.is_none() && self.scene != before {
                    self.record_selection("Clear Selection".into(), before);
                }
            }
            Command::Workplane(plane) => {
                self.require_idle()?;
                if !plane.is_valid() {
                    return Err("Invalid construction plane".into());
                }
                // A change is an undo step (Jason, 2026-12-06: "workplane
                // changes are undo steps"); the same plane records nothing.
                if plane != self.scene.workplane {
                    let before = self.scene.clone();
                    self.scene.workplane = plane;
                    self.record("Work Plane".into(), before);
                }
            }
            Command::SelectItem(id) => self.handle_select_item(id)?,
            Command::SelectGroup(group) => {
                self.require_idle()?;
                let members = self.scene.group_members(group);
                if self.scene.group(group).is_none() {
                    return Err("Missing group".into());
                }
                self.scene.select_item(members.first().copied());
                self.scene.selection.also = members.iter().skip(1).copied().collect();
            }
            Command::SelectItems(ids) => {
                self.require_idle()?;
                if ids.iter().any(|id| !self.scene.item(*id).is_some()) {
                    return Err("Missing item".into());
                }
                let mut ids = ids;
                let mut seen = std::collections::HashSet::new();
                ids.retain(|id| seen.insert(*id));
                self.scene.select_item(ids.first().copied());
                self.scene.selection.also = ids.into_iter().skip(1).collect();
            }
            Command::ToggleItemSelection(id) => {
                self.require_idle()?;
                if !self.scene.item(id).is_some() {
                    return Err("Missing item".into());
                }
                self.scene.toggle_item(id);
            }
            cmd => return self.run_item_command(cmd),
        }
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    fn select_polygon_islands(
        &mut self,
        seeds: &crate::Selection,
        uv_map: Option<String>,
    ) -> Result<()> {
        self.require_idle()?;
        if self.scene.selection.mode != crate::Mode::Polygon {
            return Err("Select Connected needs Polygons mode".into());
        }
        if let Some(map) = uv_map {
            let id = self.scene.active().ok_or("Select a mesh")?.id;
            return self.select_uv_islands_from(Some(map), seeds.faces_of(id));
        }
        let mut scene = self.scene.clone();
        scene.on_active_meshes(|s| {
            let id = s.active().ok_or("Select a visible mesh")?.id;
            let mut faces: std::collections::BTreeSet<_> =
                seeds.faces_of(id).iter().copied().collect();
            faces.extend(s.selection.faces.iter().copied());
            if faces.is_empty() {
                return Ok(());
            }
            s.selection.faces = faces.into_iter().collect();
            s.selection_operation(crate::SelectionOperation::Connected)
        })?;
        if scene != self.scene {
            let before = std::mem::replace(&mut self.scene, scene);
            self.record_selection("Select Connected".into(), before);
        }
        Ok(())
    }
}
