//! Transform, Move, Rotate and Scale: the live preview.

use super::*;

/// An item's scale factor may not come closer to zero than this: a zero
/// item scale has no inverse (IT-04).
const MIN_ITEM_SCALE: f64 = 1e-8;
/// A component scale factor at or below this counts as a collapse to 0 %
/// (GitHub #24): the flattened polygons are marked as deliberate.
const COLLAPSE_SCALE: f64 = 1e-12;

impl Editor {
    pub(super) fn preview_transform(
        &self,
        scene: &mut Scene,
        live: &Live,
        p: &mut Parameters,
    ) -> Result<()> {
        // UIC-76: the ordinary tools drive Center and Pivot, sharing
        // their handles, action frame, snapping and live undo.
        if scene.selection.mode.edits_item_frame() {
            p.transform_parts.check_preview(live.tool, p)?;
            let pivots = self.live_pivots().ok_or("Missing action frame")??;
            return crate::item_pivots::transform_frames(
                scene,
                &live.base,
                &pivots.item_targets,
                live.tool,
                p,
            );
        }
        let item_mode = scene.selection.mode == Mode::Item;
        // TX-03: a switched-off Rotate or Scale refuses values; a move with
        // Translate off is an off-handle haul and goes through (TX-Q6).
        p.transform_parts.check_preview(live.tool, p)?;
        // TX-04: on meshes, Negative Scale off clamps a factor at 0 (the
        // field then reads back 0 %); on, the points mirror.
        if !item_mode {
            use crate::transforms::transform_options::clamp_mesh_scale;
            match live.tool {
                Tool::Transform => {
                    p.scale_delta = clamp_mesh_scale(p.scale_delta, p.negative_scale)
                }
                Tool::Scale => p.delta = clamp_mesh_scale(p.delta, p.negative_scale),
                _ => {}
            }
        }
        let p = &*p;
        check_transform_values(live.tool, item_mode, p)?;
        if item_mode {
            self.preview_item_transform(scene, live, p)
        } else {
            self.preview_component_transform(scene, live, p)
        }
    }

    /// Item mode: the values are applied once per selected item about its
    /// own frame.
    fn preview_item_transform(&self, scene: &mut Scene, live: &Live, p: &Parameters) -> Result<()> {
        if live.base.item_transform_targets().is_none() {
            let item = scene
                .active()
                .ok_or("Select an item; empty selection does not target all items")?;
            // CP-A02: a locked item refuses item transforms.
            if item.is_locked() {
                return Err(format!("{} is locked (Assembly > Lock)", item.name));
            }
            // ENVIRONMENT-PLACEMENT §2: an environment has no
            // transform; its sky turns on its layers' locators.
            if item.environment.is_some() {
                return Err(crate::environment::NO_TRANSFORM.into());
            }
        }
        // The pivot service resolved the drag's base once into
        // one frame per item (AC-RULES v6 section 4,
        // item_pivots.rs): the values are applied once per
        // item about its frame. Several selected items move
        // together; locked ones and children of selected
        // parents are left out.
        let pivots = self.live_pivots().ok_or("Missing action frame")??;
        crate::item_pivots::transform_items(scene, &live.base, &pivots.item_targets, live.tool, p)?;
        // Planar spec: a Texture Locator's Size stops at 1 mm.
        scene.clamp_locator_sizes();
        Ok(())
    }

    /// Component modes: every point the tool drives moves by its falloff
    /// weight's share of the transform, mirrored where Symmetry says so.
    fn preview_component_transform(
        &self,
        scene: &mut Scene,
        live: &Live,
        p: &Parameters,
    ) -> Result<()> {
        // The pivot service resolved the drag's base once into
        // groups (pivot_service.rs): every mesh the tool moves,
        // its pivots, the points each drives and each point's
        // Symmetry role. The values are applied once per group;
        // nothing here works out targets, clusters, mirror
        // roles or frames.
        let pivots = self.live_pivots().ok_or("Missing action frame")??;
        let angles = if live.tool == Tool::Transform {
            p.rotation_delta
        } else {
            p.delta
        };
        let rotation = glam::DQuat::from_euler(
            glam::EulerRot::XYZ,
            angles.x.to_radians(),
            angles.y.to_radians(),
            angles.z.to_radians(),
        );
        // FAL-M-02 / FAL-B2-02/03, AC-RULES v6 section 6: with a
        // falloff each point moves to p + w·(T(p) − p), its
        // weight's share of the full transform T of the pivot
        // that drives it; the pivot itself is never weighted.
        // With Symmetry the weight is read on the falloff's
        // side of the plane (`MirrorMap::falloff_side`).
        let falloff = self.active_falloff();
        // TW-Q1: Twist and Swirl turn each point by weight ×
        // Angle instead of blending positions (deform.rs).
        let angle_weighted = live.tool == Tool::Rotate
            && self
                .session
                .preset
                .as_ref()
                .is_some_and(|p| p.angle_by_weight);
        // #24: a scale reaching 0 flattens polygons on
        // purpose; they are marked as deliberate degenerate
        // polygons, as Inset 0 and Poly Haul do.
        let factors = match live.tool {
            Tool::Scale => Some(p.delta),
            Tool::Transform => Some(p.scale_delta),
            _ => None,
        };
        let collapses = factors.is_some_and(|f| f.min_element() <= COLLAPSE_SCALE);
        let point_edit = PointEdit {
            tool: live.tool,
            angles,
            rotation,
            angle_weighted,
            delta: p.delta,
            scale_delta: p.scale_delta,
            world_turn: pivots.world_turn,
        };
        for target_item in &pivots.items {
            let item_id = target_item.item;
            // The mirror rules (S-03..S-06): selected points on
            // the primary side take the values as entered (typed
            // or dragged alike), the other side's are mirrored,
            // edited and mirrored back, and seam points go back
            // onto the plane.
            let map = &target_item.map;
            let world = map.world;
            // VMF-03: a Vertex Map falloff reads the point's own
            // value (copied out, the mesh is edited below).
            // The selection-driven falloffs read the drag's
            // starting mesh and selection (once per drag).
            let prepared = match falloff.as_ref() {
                Some(f) => f.prepare(&live.base, item_id)?,
                None => Default::default(),
            };
            let item = scene.item_mut(item_id).ok_or("Select a mesh")?;
            let mut collapsed: Vec<u32> = Vec::new();
            for group in &target_item.groups {
                for target in &group.targets {
                    let i = target.point;
                    let stored = &mut item.mesh.vertices[i as usize];
                    // A point from the other side is edited in
                    // its group's twin frame once it has been
                    // mirrored over (S-04, S-09).
                    let (frame, turn) = match target.role {
                        crate::pivot_service::Role::Other => (group.twin, group.twin_turn),
                        _ => (group.frame, group.turn),
                    };
                    // Section 6 (ACS-13): a point across the
                    // plane from the falloff's side takes its
                    // weight at its mirror position, and a
                    // vertex map's value from its mirror
                    // partner (its own without one, ACR-Q42).
                    let sample = map.falloff_sample_on(target.side, *stored);
                    let w = falloff.as_ref().map_or(1., |f| {
                        f.weight_at_mirrored(
                            world.transform_point3(sample),
                            crate::falloff::own_space(world).transform_point3(sample),
                            i,
                            target.partner.unwrap_or(i),
                            prepared.inputs(),
                        )
                    });
                    let edit = |start: DVec3| point_edit.moved(start, frame, turn, w);
                    *stored = map.apply_as(target.role, *stored, edit);
                    if collapses {
                        collapsed.push(i);
                    }
                }
            }
            if collapses {
                super::preview::mark_collapsed(&mut item.mesh, &collapsed);
            }
        }
        Ok(())
    }
}

/// Refuse values no transform can use: non-finite ones, and scales that
/// are negative or zero where that isn't allowed.
fn check_transform_values(tool: Tool, item_mode: bool, p: &Parameters) -> Result<()> {
    if !p.delta.is_finite() || !p.rotation_delta.is_finite() || !p.scale_delta.is_finite() {
        return Err("Transform must be finite".into());
    }
    let factors = if tool == Tool::Transform {
        Some(p.scale_delta)
    } else {
        (tool == Tool::Scale).then_some(p.delta)
    };
    // IT-04: with Negative Scale on, an item scale may flip sign
    // (never zero: a zero item scale has no inverse). Components
    // may reach 0 %, collapsing onto the centre (GitHub #24),
    // but never go negative.
    let negative_ok = p.negative_scale && item_mode;
    if let Some(f) = factors {
        // TX-04: below 0 % on meshes only with Negative Scale (the preview
        // clamps it to 0 % otherwise).
        if !item_mode && !p.negative_scale && f.min_element() < 0. {
            return Err("Scale can't be below 0 %; turn on Negative Scale".into());
        }
        if item_mode
            && (f.abs().min_element() <= MIN_ITEM_SCALE
                || (!negative_ok && f.min_element() <= MIN_ITEM_SCALE))
        {
            return Err(if negative_ok {
                "Scale can't be zero".into()
            } else {
                "Scale must be positive; turn on Negative Scale for items".into()
            });
        }
    }
    Ok(())
}

/// One drag step's values, applied to a point at a time.
struct PointEdit {
    tool: Tool,
    /// The step's rotation in degrees (X, Y, Z).
    angles: DVec3,
    /// `angles` as a rotation.
    rotation: glam::DQuat,
    /// TW-Q1: turn each point by weight x angle instead of blending
    /// positions.
    angle_weighted: bool,
    delta: DVec3,
    scale_delta: DVec3,
    /// AFS-01: Transform's rotation turns about world axes through the
    /// frame's centre (under Local with several pieces, the piece's turn,
    /// AFS-12); its move and scale still follow the frame (Rotate's own
    /// groups already carry the turn, `Resolved::world_turn`).
    world_turn: bool,
}

impl PointEdit {
    /// Where the point at `start` goes: the transform about `frame`, taken
    /// by the falloff weight `w`. `turn` is the axes Transform's rotation
    /// turns about with `world_turn` (`Group::turn`).
    fn moved(&self, start: DVec3, frame: crate::ActionFrame, turn: glam::DMat3, w: f64) -> DVec3 {
        let v = start;
        let moved = match self.tool {
            Tool::Transform if self.world_turn => {
                let local = frame.basis.transpose() * (v - frame.center);
                frame.center
                    + turn
                        * (self.rotation
                            * (turn.transpose() * (frame.basis * (local * self.scale_delta))))
                    + frame.basis * self.delta
            }
            Tool::Transform => {
                frame.center
                    + frame.basis
                        * (self.rotation
                            * ((frame.basis.transpose() * (v - frame.center)) * self.scale_delta)
                            + self.delta)
            }
            Tool::Move => v + frame.basis * self.delta,
            Tool::Rotate if self.angle_weighted => {
                let turned = self.angles * w;
                let rotation = glam::DQuat::from_euler(
                    glam::EulerRot::XYZ,
                    turned.x.to_radians(),
                    turned.y.to_radians(),
                    turned.z.to_radians(),
                );
                frame.center
                    + frame.basis * (rotation * (frame.basis.transpose() * (v - frame.center)))
            }
            Tool::Rotate => {
                frame.center
                    + frame.basis * (self.rotation * (frame.basis.transpose() * (v - frame.center)))
            }
            Tool::Scale => {
                frame.center
                    + frame.basis * ((frame.basis.transpose() * (v - frame.center)) * self.delta)
            }
            _ => v,
        };
        if self.angle_weighted {
            moved
        } else {
            start + (moved - start) * w
        }
    }
}
