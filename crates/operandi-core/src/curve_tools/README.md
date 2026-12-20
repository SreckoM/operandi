# `curve_tools/`: curves, patches, pens, sketches and text (core)

Curve elements (Curve, B-Spline, Bezier) and the tools that make and edit
them: the Draw tools, Sketch, curve commands and conversions, Curve
Boolean, patches (including live Coons patches), the path tools (Sweep,
Clone), Contour, the Polygon Pen, Topology Pen, the Text primitive and
the Solid Sketch tool session.

## Start here

- `curves.rs`: curve elements. A curve is a line element
  (`PolygonRepresentation::Polyline`) whose points are control points.
- `curve_edit.rs`: one undoable edit of a drawn curve (each Draw click or
  drag ends in one).
- `curve_commands.rs`, `curve_convert.rs`: Make Open/Closed Curve, Curve
  Fill, Align Winding, type conversions and offsets.
- `curve_boolean.rs`, `curve_fit.rs`, `curve_ops.rs` (curve ops in the
  Mesh Stack).
- `edges_to_curves.rs`: Edges To Curves (edges become Polyline, Spline,
  Bezier or B-Spline curves), shared by the command and its Mesh Stack op.
- `patch.rs`, `patch_live.rs`: Draw Patch, and live patches that store
  only their corners.
- `path_tools.rs`: one path generator feeding Sweep or Clone.
- `pen.rs`, `pen_interactive.rs`: the Polygon Pen (numeric and
  interactive).
- `topology_pen.rs`: Topology Pen's modes and edits; `contour.rs`.
- `sketch.rs`, `sketch_extrude.rs`: free strokes and Sketch Extrude.
- `text.rs`: the Text primitive (flat lettering from a font).
- `solid_sketch_editor.rs`, `solid_sketch_store.rs`,
  `solid_sketch_symmetry.rs`: Solid Sketch's session; the surface maths is
  in `../solid_sketch.rs`.

## Testing

`tests/curve_*.rs`, `edges_to_curves.rs`, `patch_live.rs`, `path_tools.rs`, `pen_*.rs`,
`topology_pen.rs`, `contour_spec.rs`, `solid_sketch_*.rs`,
`meshop_curve_*.rs`.

## Gotchas

- Rebuilds and resampling depend on how a curve turns, not its length, so
  scaling a curve never changes the result (RS-03).
- Solid Sketch data rides on the mesh as an attribute and must never reach
  exported files as stray lines.
