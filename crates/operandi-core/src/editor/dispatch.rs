//! `Editor::dispatch_inner`: runs one `Command` on the editor.
use super::*;

impl Editor {
    pub(crate) fn dispatch_inner(
        &mut self,
        cmd: Command,
        report: &mut Option<crate::history_completion::HistoryReport>,
    ) -> Result<()> {
        // Selecting on a Mesh Stack's result (MSS-30, mesh_stack_selection.rs).
        if let Some(done) = self.stack_select(&cmd) {
            return done;
        }
        // Tool context: works with any tool open, a Pen draft too.
        if let Command::BackgroundConstraint(c) = cmd {
            return self.set_background_constraint(c);
        }
        // Symmetry too, Solid Sketch and every other session included: the
        // open tool follows the change (tool chain, Jason 2026-11-14).
        match cmd {
            Command::ToggleSymmetry => return self.toggle_symmetry(),
            Command::Symmetry(symmetry) => return self.set_symmetry(symmetry),
            _ => {}
        }
        // Several active meshes: the command runs on each (multi_tools.rs).
        if let Some(targets) = self.command_mesh_targets(&cmd) {
            return self.command_on_meshes(&targets, &cmd);
        }
        // Selection inference for the point and edge commands that take it
        // (selection_inference.rs): run on the converted set, mode kept.
        if let Some(target) = Self::command_takes(&cmd)
            && matches!(
                self.scene.selection.mode,
                Mode::Vertex | Mode::Edge | Mode::Polygon
            )
            && self.scene.selection.mode != target
        {
            return self.dispatch_inferred(target, cmd, report);
        }
        if let Command::CleanupFloating(target) = &cmd {
            return self.cleanup_floating(target.clone());
        }
        if let Command::MeshCleanup { flags, target } = &cmd {
            return self.mesh_cleanup(*flags, target.clone());
        }
        if matches!(&cmd, Command::QuadruplePolygon) {
            return self.quadruple_polygon();
        }
        if let Command::UnifyPolygons(request) = &cmd {
            return self.unify_polygons(request.clone());
        }
        if matches!(&cmd, Command::SpinQuads) {
            return self.spin_quads();
        }
        if matches!(&cmd, Command::AlignPolygons) {
            return self.align_polygons();
        }
        // Like Align, Flatten Ngons is idle-only; its own preflight refuses
        // drafts, live stages and sessions instead of consuming them.
        if matches!(&cmd, Command::FlattenNgons) {
            return self.flatten_ngons();
        }
        if matches!(&cmd, Command::SplitPolygon) {
            return self.split_polygon();
        }
        if matches!(&cmd, Command::MergeItems) {
            return self.merge_items();
        }
        if let Command::SetCurve(edit) = cmd {
            return self.set_curve(*edit);
        }
        if let Command::AddGeometry(add) = cmd {
            return self.add_geometry(*add);
        }
        if matches!(&cmd, Command::UnmergeItem) {
            return self.unmerge_item();
        }
        if matches!(&cmd, Command::MergeInstance) {
            return self.merge_instance();
        }
        // Instancers and what feeds them.
        let cmd = match self.replicator_command(cmd) {
            Ok(done) => return done,
            Err(cmd) => *cmd,
        };
        if let Command::MeshOpFalloff(edit) = cmd {
            return self.meshop_falloff(*edit);
        }
        if let Command::VertexNormals(c) = cmd {
            return self.vertex_normals(*c);
        }
        if let Command::SetGuides(g) = cmd {
            return self.set_guides(*g);
        }
        if let Command::Reference(edit) = cmd {
            return self.reference_edit(edit);
        }
        if let Command::UsdVariant(switch) = cmd {
            return self.switch_variant(*switch);
        }
        if let Command::MeshPaint(stroke) = cmd {
            return self.mesh_paint(*stroke);
        }
        if matches!(&cmd, Command::DiagonalRedirect) {
            return self.diagonal_redirect();
        }
        if matches!(&cmd, Command::EdgeZip) {
            return self.edge_zip();
        }
        if matches!(&cmd, Command::FixBlackDots) {
            return self.fix_black_dots();
        }
        if matches!(&cmd, Command::TripleFan) {
            return self.triple_fan();
        }
        if let Command::TopologyDuplicate { item, a, b, offset } = cmd {
            return self.topology_duplicate(item, a, b, offset);
        }
        if matches!(&cmd, Command::CollapseSelection) {
            return self.collapse_selection();
        }
        if let Command::TopologyPen(edit) = cmd {
            return self.topology_pen(*edit);
        }
        if let Command::SelectTool(request) = cmd {
            return self.select_tool(request);
        }
        if let Command::RelaxMesh(options) = cmd {
            return self.relax_mesh(options);
        }
        if let Command::HeatWeight(options) = cmd {
            return self.heat_weight(options);
        }
        if let Command::AutoPart(options) = cmd {
            return self.auto_part(options).map(|_| ());
        }
        if let Command::Skeleton(options) = cmd {
            return self.straight_skeleton(options);
        }
        if let Command::Tack(t) = cmd {
            return self.tack(t);
        }
        if let Command::GroundAlign(options) = cmd {
            return self.ground_align(options);
        }
        if let Command::QuickAlign(q) = cmd {
            return self.quick_align(q);
        }
        if matches!(&cmd, Command::CutSelection) {
            return self.cut_selection();
        }
        if matches!(&cmd, Command::PasteSelection) {
            return self.paste(None);
        }
        if let Command::PasteAt(placement) = cmd {
            return self.paste(Some(placement));
        }
        // MK-C03: idle-only like Align; its own preflight refuses a Pen draft,
        // live stage, session or selection gesture instead of consuming it.
        if matches!(&cmd, Command::MakePolygon) {
            return self.make_polygon(crate::MakeType::Auto, false);
        }
        if let Command::MakePolygonAs { kind, close } = cmd {
            return self.make_polygon(kind, close);
        }
        if let Command::MakeCurve { closed } = cmd {
            return self.make_curve_command(closed);
        }
        if matches!(&cmd, Command::MakeCurveFill) {
            return self.make_curve_fill_command();
        }
        if let Command::AlignWinding(options) = cmd {
            return self.align_winding_command(options);
        }
        if let Command::Dicer(o) = cmd {
            return self.cut_pieces("Dicer", |m| crate::dicer::dicer(m, &o));
        }
        if let Command::CurveBoolean(o) = cmd {
            return self.curve_boolean_command(o);
        }
        if let Command::ConvertCurves { from, to } = cmd {
            return self.convert_curves_command(from, to);
        }
        if let Command::OffsetCurves {
            closed,
            offset,
            trio,
        } = cmd
        {
            return self.offset_curves_command(closed, offset, trio);
        }
        if let Command::BezierTangent(o) = cmd {
            return self.bezier_tangent_command(o);
        }
        if let Command::UvRectangle(options) = cmd {
            return self.uv_rectangle_command(options);
        }
        if let Command::TransferVertexMap {
            map,
            kind,
            world,
            sampling,
        } = cmd
        {
            return self.transfer_vertex_map_command(map, kind, world, sampling);
        }
        if let Command::AddEdgePoint { a, b, t } = cmd {
            return self.add_edge_point(a, b, t, &Default::default());
        }
        if let Command::AddEdgePointWith { a, b, t, options } = &cmd {
            return self.add_edge_point(*a, *b, *t, options);
        }
        if let Command::AddEdgeLoopWith { a, b, t, options } = &cmd {
            return self.add_edge_loop(*a, *b, *t, options);
        }
        if let Command::EdgeCommand(command) = cmd {
            return self.edge_command(command);
        }
        if let Command::SubdivideEdges { count, percent } = cmd {
            return self.subdivide_edges(count, percent);
        }
        if let Command::SubdividePolygons { options, times } = cmd {
            return self.subdivide_polygons(options, times);
        }
        if let Command::UnsubdividePolygons(options) = cmd {
            return self.unsubdivide(options);
        }
        if let Command::Detriangulate(options) = cmd {
            return self.detriangulate(options);
        }
        if let Command::UvUnwrap(options) = cmd {
            return self.uv_unwrap(options);
        }
        if let Command::UvAtlas(options) = cmd {
            return self.uv_atlas(options);
        }
        if let Command::UvRelax(options) = cmd {
            return self.uv_relax_once(options);
        }
        if let Command::PackUvs(options) = cmd {
            return self.pack_uvs(options);
        }
        if let Command::Remesh(op) = cmd {
            return self.remesh(op);
        }
        if let Command::SelectUvIslands(map) = cmd {
            return self.select_uv_islands(map);
        }
        if let Command::Boolean(options) = cmd {
            return self.boolean(options);
        }
        if let Command::SolidDrill(options) = cmd {
            return self.drill(crate::DrillKind::Solid, options);
        }
        if let Command::AxisDrill(options) = cmd {
            return self.drill(crate::DrillKind::Axis, options);
        }
        match cmd {
            Command::MeshOpCreate(t) => self.meshop_create(&t),
            Command::MeshBlend(c) => self.meshblend(c),
            Command::MeshOpDelete(ops) => self.meshop_delete(&ops),
            Command::MeshOpMove { op, position } => self.meshop_move(op, position),
            Command::MeshOpEnable { op, on } => self.meshop_enable(op, on),
            Command::MeshOpSet { op, values } => self.meshop_set(op, &values),
            Command::MeshOpSelect(row) => self.meshop_select(row),
            Command::MeshOpIndex { op, edit } => self.meshop_index(op, edit),
            Command::MeshOpSelOp { op, edit } => self.meshop_selop(op, edit),
            Command::MeshOpFreeze { op, duplicate } => self.meshop_freeze(op, duplicate),
            Command::MeshOpFreezeAll => self.meshop_freeze_all(),
            Command::MeshOpEditBase { item, on } => self.meshop_edit_base(item, on),
            cmd => self.dispatch_after_mesh_stack(cmd, report),
        }
    }
    pub(super) fn dispatch_after_mesh_stack(
        &mut self,
        cmd: Command,
        report: &mut Option<crate::history_completion::HistoryReport>,
    ) -> Result<()> {
        if let Command::KitEdit(plan) = cmd {
            return self.apply_kit_edit(plan);
        }
        if let Command::MeshOpRename { target, name } = cmd {
            return self.rename_operation(target, &name);
        }
        // NG-288a: it changes a step, never the Base Mesh, so like Rename
        // it isn't one of the stack commands the identity check lists.
        if let Command::MeshOpStash { op, stored } = cmd {
            return self.meshop_stash(op, stored);
        }
        // NG-459, NG-462: layout and the chain, never the Base Mesh.
        if let Command::MeshStackPlace {
            item,
            place,
            forget,
        } = cmd
        {
            return self.mesh_stack_place(item, place, forget);
        }
        if let Command::MeshStackUnplug { op, on } = cmd {
            return self.meshop_unplug(op, on);
        }
        if let Command::Physics(c) = cmd {
            return self.physics(c);
        }
        if let Command::Triangulate(options) = cmd {
            return self.cdt_triangulate(options);
        }
        if let Command::EdgesToCurves { kind, new_mesh } = cmd {
            return self.edges_to_curves_command(kind, new_mesh);
        }
        let Some(cmd) = self.route_direct_edits(cmd)? else {
            return Ok(());
        };
        let Some(cmd) = self.route_tool_switches(cmd)? else {
            return Ok(());
        };
        let Some(cmd) = self.route_modes_and_drafts(cmd, report)? else {
            return Ok(());
        };
        let Some(cmd) = self.route_uv_and_scene_settings(cmd)? else {
            return Ok(());
        };
        if self.i2_dispatch(&cmd, report)? {
            self.revision = self.revision.wrapping_add(1);
            return Ok(());
        }
        self.refuse_while_a_session_owns_input(&cmd)?;
        // Retargeting resolves the current surface stage through the existing
        // atomic Drop contract before selection can own it.
        if self
            .session
            .live
            .as_ref()
            .is_some_and(|l| l.tool.is_smooth_shift())
            && matches!(
                &cmd,
                Command::SelectItem(_)
                    | Command::Select { .. }
                    | Command::ClearSelection
                    | Command::Selection(_)
                    | Command::SelectionFill { .. }
                    | Command::SelectEdgeLoop { .. }
                    | Command::SelectConnectedPolygons { .. }
                    | Command::NewMesh
                    | Command::NewMeshBeside
                    | Command::NewNamedMesh(_)
                    | Command::AddItem(_)
                    | Command::AddItemUnder { .. }
                    | Command::AddKitItem(_)
                    | Command::ItemPattern { .. }
            )
        {
            let mut staged = self.clone();
            staged.dispatch(Command::Drop)?;
            staged.dispatch(cmd)?;
            *self = staged;
            return Ok(());
        }
        self.run_tool_session_command(cmd, report)
    }

    /// The Instancer's commands (duplication/replicator.rs and its
    /// neighbours); `Err` gives back any other command (boxed: `Command`
    /// is large).
    fn replicator_command(
        &mut self,
        cmd: Command,
    ) -> std::result::Result<Result<()>, Box<Command>> {
        Ok(match cmd {
            Command::FreezeReplicator => self.freeze_replicator(),
            Command::ConvertToReplicator => self.convert_to_replicator(),
            Command::AssignReplicaIds => self.assign_replica_ids(),
            Command::SetReplicator { item, settings } => self.set_replicator(item, *settings),
            Command::SetGenerator { item, settings } => self.set_generator(item, *settings),
            Command::DetachInstances { item, ids } => self.detach_instances(item, ids),
            Command::SetPushApart { item, settings } => self.set_push_apart(item, *settings),
            other => return Err(Box::new(other)),
        })
    }
}
