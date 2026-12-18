# Specification questions and deferred combinations

- **Advanced viewport §§1–2, light sampling and variants.** With an HDR image and one area light, change Environment Sampling and Area Light Samples. What do they change, and what sample counts are offered? Operandi keeps its existing environment sampling and provisionally allows 1–64 samples per area or cylinder light. Confirm dome, physical sun, mesh and photometric behaviour with one light at a time. Mesh and photometric lights provisionally keep a punctual approximation.
- **Advanced viewport §3, per-light shadows and softness.** With two visible light items, change each light’s Shadow Type independently, then increase the point radius or area dimensions. Which viewport shadows change? Operandi provisionally uses Shadow Type to enable the map and filters its edges. Area and cylinder shadows use the emitter centre. Light size affects lighting, with penumbra behaviour still open.
- **Advanced viewport §5, screen-space reflection coverage.** In an Advanced view with opaque objects above a mirror floor, orbit until an object crosses the viewport edge and switch between Fast and Blurry. What hit range, edge fade and roughness response are expected, and can transparent objects reflect or appear in reflections? Provisional: trace the visible opaque mesh depth over a bounded screen distance, fade near the edge, soften accepted hits by material roughness, and keep the existing environment response on misses.
- **Advanced viewport §5, depth peeling.** In a fresh Advanced view, switch from Fast to Correct and then select Shallow. Which depth mode and layer count are preselected? With more than that many visible surfaces, what happens to deeper layers? Does the Simplified Modelling preset display Correct transparency in Basic materials, or does it store that setting for Full materials? Provisional defaults are Full and four Shallow layers. Shallow displays the nearest layers over the opaque picture. Operandi applies material transparency in Full materials.
- **Advanced viewport §5, transparency combinations.** Intersect two tinted meshes, then apply Ghost or X-ray to just one. How do material transparency, culling, front/back colours, wires and overlay mode combine? How do index of refraction and coincident surfaces affect Correct? Operandi currently keeps Ghost and X-ray on the existing group-override path. Correct sorts resident material glass with straight-through transmission. Equal stored depths share one layer. Other geometry paths such as instanced copies and GPU subdivision patches keep their existing material handling.
- **Kit API 4 §5, Schematic driver ports.** Put two drivers on one channel, then drag the earlier driver's output to another node. Should that wire carry the earlier output or the final stack value? The Schematic provisionally accepts a wire from the final writer and samples the composed channel. An earlier output needs a saved node and port address.

- **Advanced viewport §4, AO defaults.** In a fresh Advanced viewport, switch Ambient Occlusion from Off to Hybrid. What values and units do Radius, Intensity and Blur Radius show before any edits? Provisional values are 0.35 m, 65% and 3 px.

- **#884, Mesh Stack geometric selection space.** Open an older scene with a transformed host and a geometric selection row. The previous evaluator measured local points. **World (Legacy)** provisionally keeps those picks, while explicit **World** measures transformed points. Should older rows instead be labeled **Model**?
- **#903, UIC-39.** Double-click a Mesh Stack or selection operation row to open inline rename, as requested. UIC-39 reserves double-click for a distinct action and uses a paused second click to rename. Both triggers work on these rows. *Decided (Jason, 2026-12-09): keep double-click rename on these rows; UIC-39 notes the exception.*
- **#1301, SEL-017/018.** Select two vertices, switch to Edge mode, and select an edge. Should the remembered vertices highlight alongside the edge? Provisional: the viewport highlights only the current component mode's selection and restores each mode's highlight when you switch back. The tool inference highlight (SI-B01) still applies.

Open questions and product decisions, oldest first. Entries from before
2026-11-05 that quoted specs since removed were taken
out on 2026-11-20; the tools they covered were re-checked against the clean
specs in `specifications/`. Route behaviour questions to the separate research
side and ask for observable setup, actions and results only.

## M1.5 selection continuation and fill — 2026-10-30 (provisional)

- SEL-Q-M1: Select Between with two equally short routes (e.g. opposite faces of
  a cube, or opposite sides of a closed ring) currently selects every shortest
  route. Guide shows only the single-row and rectangle cases. Decision needed:
  pick one route, refuse, or keep the union.
- SEL-Q-M2: Polygon Selection Fill refuses an area that reaches an open mesh
  border, and on a closed mesh refuses a selection that doesn't split the
  unselected polygons. Decision needed if Modo fills such areas anyway.
- SEL-Q-M3: To make the Cmd+Shift double-click reach Fill on macOS, a single
  Cmd+Shift click in Polygon mode no longer adds to the selection (Ctrl+Shift
  click is unchanged). Decision needed on the macOS modifier for Fill (SEL-U01).

## Point lasso visibility — 2026-10-31 (Jason decision, provisional vs. reference)

SEL-040..044 / SEL-U03: right-drag lasso in Vertex mode on an open box viewed so
every polygon at a corner faces away. Facing-only skipped the unobstructed
corner. Jason chose: points are eligible unless a surface hides them (click
test). Edges/polygons still facing-only. Research: confirm reference lasso
visibility for points, edges and polygons.

## Jason decisions — 2026-11-01 (product policy, provisional vs. reference)

Interview answers from Jason. These are Operandi product decisions; they do not
claim reference behavior. Items marked "Research:" still need a spec.

| ID | Decision | Code today |
|---|---|---|
| PM-Q01 / BOX-Q07 | Ctrl before drawing: Cube is a perfect cube; Cylinder has equal X/Y/Z proportions (diameter = height) along the tool's Axis; Sphere unchanged. | Already implemented (`initial_draw_bounds`). |
| PM-Q02 | Ctrl (or other modifiers) pressed or released mid-drag is ignored; only the state at press counts. | Done 2026-11-01. |
| BOX-Q04 | No Cube corner handles for now; Show Corner stays unavailable. | Matches. |
| BOX-Q09 / SP-Q08 / CYL-Q11 | Revised by Jason the same day: primitives keep their last settings like Modo (the Cone spec CA-CON-003 records retention), with Reset Tool Attributes to restore the starting values. | Done 2026-11-01 for Cube/Sphere/Cylinder segment settings; Cone and Ellipsoid already kept theirs. |
| BOX-Q05 | With a primitive live, Shift-drag off its handles finishes the current one and starts a new one with the same settings. | Done 2026-11-01. |
| SEL-Q-M1 | Select Between with tied shortest routes keeps the union (selects every shortest route). | Matches. |
| SEL-Q-M2 | Fill keeps refusing open-border / non-splitting areas for now. Research: confirm reference behavior. | Matches. |
| SEL-Q-M3 / SEL-U01 | Shift+click adds to the selection in every component mode. A single Shift+Cmd click is Fill (no double-click). Cmd+click opens a pop-up menu of modeling operations at the cursor. Research: the menu's contents per mode. | Shift+click and single-click Fill done 2026-11-01 (Shift+Ctrl off macOS). Cmd+click menu not started. |
| SEL-040..044 / SEL-U03 | Lasso visibility for edges and polygons works like points: eligible unless a surface hides them. | Done 2026-11-01 (edges tested at their midpoint, polygons at their center). |
| SQ-005 / SQ-M11-001 | Ship Modo's default shortcuts for all tools. Research: map the full default key set (macOS). Tools stay unassigned until that spec arrives. | Matches the interim. |
| PM-Q04 (Mac) | "Ctrl" in primitive gestures is the physical Control key on macOS. | Matches (`Modifiers::ctrl`). |
| SQ-004 / SQ-M11-005 | Positive scale factors only; no negative/mirror scale or percent entry for now. | Matches. |
| SQ-007 / SQ-008 | Wanted soon: Symmetry, Snapping, Item hierarchy (parenting, groups, reorder, multi-item). Falloff later. Research: specs for each. | Not started. |
| SP-Q13 / CYL-Q16 | New primitives generate a basic default UV map, provisional original layout. Research: confirm the reference layout. | Done 2026-11-01: on by default, "Texture" map, Make UVs kept between uses. Sphere/Cylinder record counts match R16/R17-SP-01 and CY-01; layouts provisional. Edge Bevel/Chamfer/Extrude and Vertex Bevel/Extrude now carry UV maps (SQ-UV-01 below). |

## Row selection by click — 2026-11-01

- SEL-Q-M4: Jason selected one polygon on a sphere, then Shift+Cmd clicked
  another polygon several faces along the same row, expecting the whole row
  between them to be selected (as he remembers it). Operandi's Shift+Cmd click
  is Polygon Selection Fill, which only fills an area enclosed by the
  selection, so it refused. The row is available today as Select Between
  (Shift+G) after picking both ends. Research: what does the reference do
  for a Shift+Cmd (or other modified) click on a second polygon: fill, a row
  between picks, or something else; and which gesture selects a row/loop
  between two picks? No change until answered.

## UVs on new points — 2026-11-01 (provisional)

- SQ-UV-01 (ME-T01/T02/T07, MV-T02/T03): a UV-mapped mesh (e.g. a new Cube),
  then Edge Bevel/Chamfer/Extrude or Vertex Bevel/Extrude. The specs don't say
  what UVs new points get. Provisional: inside each polygon, a new point's UV
  is interpolated from that polygon's own corner UVs as far along as the point
  was cut (seams stay intact); bevel/chamfer strips blend between the two
  neighbours' UVs; Edge Extrude walls map onto the strip each neighbour gave
  up and its raised points reuse the edge ends' UVs; Vertex Bevel caps and
  Vertex Extrude triangles reuse the cut corners. Added the same day: Grow
  Quads continues UVs outward by one row's step; Fill Quads takes the border
  points' UVs from the polygons facing like the fill (completing a
  parallelogram where a corner has none); Edge Bridge blends from one
  border's UVs to the other's; Chamfer Edit keeps existing corners and blends
  new profile points along their edge. Corner weights, colors,
  normals and typed corner maps are still refused. Research: what the
  reference does with UVs (and other corner maps) for these tools.

## Symmetry — 2026-11-02 (provisional readings)

Built from specifications/symmetry-2026-11-01. Open items the spec already
lists (SYM-Q01..Q11) are not repeated; these are the readings Operandi chose.

- SYM-Q04 (tolerance measure): matching uses 1.5×10⁻⁶ of the bounding-box
  diagonal (6.2×10⁻⁶ m on F1, between the measured 5 and 8×10⁻⁶ m). Points
  closer than that to the plane count as on it for transforms too.
- SYM-SEL-01 (order): counterparts are appended walking the selection from the
  most recent pick back, which reproduces 9, 8 → 9, 8, 6, 5 and 9, 7 → 9, 7, 5.
  Research: confirm with three picks, e.g. 9, 8, 6 (expect 9, 8, 6, 5?).
- SYM-TR-04 for Rotate/Scale: a point on the plane is transformed, then put
  back on the plane (only Move was measured).
- SYM-Q09 (Symmetrize): partners are mutual nearest mirrored points within 1%
  of the bounding-box diagonal; points on the plane stay; unmatched points
  stay.
- SYM-PR-01 beyond Cube: Sphere and Cylinder are doubled by the same rule.
  Ellipsoid and Cone don't follow the shared setting yet. The Ellipsoid's own
  older Numeric Symmetry (EA-011) reverses every corner ([a,b,c,d] →
  [d',c',b',a']), while SYM-PR-02 keeps the first corner; Research: does the
  Ellipsoid use the Cube's order?
- Primitives that straddle the plane are still doubled (copies overlap);
  Research: what happens to a Cube centred on the plane?
- Not built: Topology matching (SYM-SEL-06), Arbitrary axis, Work Plane
  option, hidden counterparts, UV symmetry, the Symmetry Tool.

## Falloff — 2026-11-02 (provisional readings)

Built from specifications/falloff-2026-11-01; its own open list is
FAL-Q01..Q09. Operandi's readings:

- **#841, FAL-L-04 (provisional display).** Set a Linear falloff's
  Symmetric mode to Start or End. The weights specify which endpoint is
  reflected. Should the reflected endpoint also have a draggable handle?
  Operandi draws its outline and keeps the two original handles for editing.
- **#920, FAL-M-04/06 and FO-04 (provisional fit).** With Symmetry on,
  Auto Size in component mode fits the positive-side sample positions
  used by the falloff (ACR-Q41). Auto Size under Symmetry was not measured.
- **#921, FAL-L-03/04 (provisional display).** The Linear outline faces
  the view, with nominal width derived from the world-space span and a
  minimum screen width for readability.
- FAL-M-02 for Rotate/Scale: only Move was measured. Rotate scales its
  angles by the weight; Scale moves its factor toward 1 by the weight.
- With Symmetry on, a point's weight is taken at its own position before
  mirroring.
- Radial with a zero Size axis: only points on that axis's plane through
  Center get a weight.
- Extrude (FAL-T-04, FAL-Q04) and Smooth Shift/Thicken (FAL-Q06) refuse an
  active falloff until the topology rule is known. Every other tool except
  Move/Rotate/Scale/Transform, Bevel, Edge Bevel/Chamfer and Vertex Bevel
  refuses it too (unmeasured). *Superseded 2026-12-02 by
  falloff-more-tools-2026-12-02, below.*
- FAL-O-09 and FAL-O-10 bevel border points/edges, which Operandi's Edge
  Bevel and Vertex Bevel don't support yet (edge-bevel-chamfer topic). The
  weight rule is tested on a closed box edge and an interior point instead.
- **#741, falloff-2026-11-01 (provisional, maintainer's call).** After
  dragging an open component transform, edit the falloff in the viewport
  or Tool Properties. Reapply the current transform with the new weights
  from the same starting mesh. For successive drags, reapply the latest
  drag from its own starting mesh. The spec does not cover edits after
  releasing the transform handle.

- **#742, falloff-2026-11-01 (provisional, maintainer's call).** With an
  active tool falloff, drag a viewport handle, commit a field or scrub, or
  change the stack. Each finished edit is one Undo step. The spec is silent
  on how these edits enter history. With a component transform open, Undo
  and Redo restore the falloff together with the mesh preview computed from
  that drag's base. Drop keeps the session as one step, as for transform
  tweaks. Tool falloffs are session settings.

- **FAL-L-03, provisional drawing.** With a Linear falloff visible, change Shape to Ease-In, Ease-Out, Smooth or Custom. The profile's width now follows the specified weight function along its axis, including mirrored ramps. The spec defines the weight. It leaves open the exact viewport profile drawing.

## Falloff on more tools — 2026-12-02 (falloff-more-tools-2026-12-02)

Extrude, Smooth Shift, Thicken, Inset, Shift, Extend, Edge Extrude, Edge
Relax and Vertex Slide now take the falloff (FOM-01..09, FAL-B3-01).
Readings and open points:

- FOM-Q01. *Answered (research, spec v1.1 FOM-10).* Extend's Shift moves
  the new edges outward in the source polygon's plane and Inset moves them
  against its normal. Operandi had the two the other way round (from the
  guide-based EXT-RS reading); fixed, including the Local handles' arrows.
  Haul Local still maps a horizontal drag to Inset, vertical to Shift.
- FOM-Q02. *Answered (FOM-10).* Vertex Slide keeps merging under a
  falloff: a point merges when its weighted slide lands on its neighbour.
- FOM-Q03. *Answered (spec v1.2).* The d1-off cases were really Merge on
  (Radial mode refuses Merge off) and are gone. The d2 cases (Distance 2,
  Loop Slide on, Stop off) overshoot to -1 and fold the end polygon in
  the reference (ES-05: no clamp with Stop off). Operandi's Loop Slide
  refuses a Distance longer than the edge instead. That's a Slide
  deviation with or without a falloff, so it's left for its own fix; the
  d2 cases stay out of this branch's tests.
- Edge Extrude, an edge with one zero-weight end: unmeasured inside the
  mesh; its new points at that end sit on the original, as Extend's do
  (provisional). The reference leaves unused points where left-out edges
  were; Operandi makes none.
- Edge Relax: only bevel strips are relaxed (as before), so the zig-zag
  cases can't run; Offset's weighted share is tested on a bevel strip.
- Merge's weighted distance rule isn't derived (FOM-08), so Merge still
  refuses a falloff, with Smart Inset, Chamfer Edit, Poly Haul and Tear.

- **PF-01, falloff tints only where the tool acts (provisional for edges).** With components selected, View > Show Falloffs tints only the points the tool moves: the selection's points plus those a reaching layer (Soft Selection, Coplanar, Element) gives weight. No selection, or Item mode: every point, as before. Edge tints follow the same rule (an edge shows only when both its points are tinted). Is that the reference's edge rule too?

- **PF-07, Falloff menu Invert.** The Falloff menu's types end with Coplanar; then a divider, Invert (stacks an Invert layer on the falloff in use, greyed with none), a divider, Add and Clear Falloffs. Add's list still offers Invert too (FO-21). Decided by the tester review (2026-12-14).

## Selection — 2026-11-02 (provisional readings)

Built from specifications/selection-2026-11-02.

- SEL-Q-M1 is answered and Operandi now follows it: a tie selects one route,
  replacing the earlier "keep the union" decision (Jason's standing rule for
  this round: follow the measured behaviour, log the change). The route is a
  breadth-first search from the second pick with neighbours in winding /
  index order; it reproduces all nine measured ties, but the rule behind it
  is inferred (SEL-Q-B2).
- Rectangle (SEL-BT-02): picks first, then the rest; the reference's order of
  the rest isn't reproduced (it changes with pick order, no rule yet).
- Previous/Next Loop (SEL-LP-02..04) not built: from the x = 1 edge loop both
  Next and Previous gave the border, so the side rule isn't clear. Research:
  Previous/Next from a loop with an interior loop on both sides (e.g. x = 2 on
  Grid4).
- Multi-item component editing (SEL-IT-04/05) not built: Operandi selects one
  item at a time. Building it means multi-item selection first; Jason to
  decide when.
- Parent menu: no default for Keep Position was measured, so the item's
  right-click menu offers both "Parent To" and "Parent To, Keep Position".
  A parent with shear (non-uniform scale under rotation) refuses Keep
  Position.

## Polygon Bevel — 2026-11-02

Built from specifications/polygon-bevel-2026-11-02. 20 measured cases; the
geometry of every grouped and ungrouped case already matched.

Now following the reference:
- PB-O-01: with nothing selected Bevel works on every polygon and leaves
  nothing selected (it used to refuse).
- PB-C-02/03: with Auto Weld, a cap whose corners weld into one point or a
  line is removed, leaving triangles and quads around it.

Deliberate departures, for Jason to confirm or reverse:
- M17-Q04: insets past the polygon's center without Auto Weld (zero-size
  or inverted caps, self-crossing L) are still refused, as Jason chose
  earlier. Following the reference would mean allowing self-intersecting
  polygons in Operandi meshes.
- PB-O-04: Shift 0 and Inset 0 leave the mesh unchanged; the reference
  builds zero-size walls.
- Index order: Operandi keeps each cap in its own polygon's slot (live
  identity tracking relies on it), numbers a lone polygon's new points by
  point index and orders walls polygon by polygon. The reference reverses
  multi-face cap slots, uses corner order and walks the border. Same
  geometry. PB-Q06: is the cap reversal driven by selection order or index
  order? Re-run box faces 1 + 3 picked as 3 then 1.

## Polygon Extrude — 2026-11-02

Built against specifications/polygon-extrude-2026-11-02 (21 measured cases).
15 already give the reference's geometry, including Auto/Thick/Shift,
non-planar polygons, polygons touching at a point or facing different ways,
segments, zero shift and the world-space shift on a rotated item.

Departures, for Jason:
- Index order: the reference lists walls first and caps last; Operandi keeps
  the source polygons in their slots (live identity tracking relies on it).
  Same geometry.
- PE-O-02 built (BF-Q1, Jason 2026-12-03: "yes, merge", then "match
  modo"): new points that land on the selection's own points merge into
  them (`extrude_weld.rs`, after the kernel). Every polygon stays, as in the
  reference: a wall through a point twice loses the repeated corner (a flat
  triangle, recorded degenerate), a wall on another polygon stays on it.
  PE-O-E1-nonplanar-shiftX matches; PE-O-E5-moved-item differs only in the
  winding of its two flat triangles (no rule found that gives both cases).
  Mesh Stack Extrude and Poly Haul call the kernel and don't merge yet
  (provisional).
- PE-N-01/02: Operandi refuses meshes with an edge shared by three
  polygons, so these cases can't be loaded.
- PE-O-03: with nothing selected the reference extrudes every polygon; the
  core operation does, but the app still asks for a selection (the live
  Extrude routing is keyed to the selection). Not built yet.

## Edge Bevel / Edge Chamfer — 2026-11-02

Built against specifications/edge-bevel-chamfer-2026-11-02 (21 cases; 7
single-edge cases now match).

Now following the reference:
- EBC-P-01: profile rows sit at equal angles on the arc (they were equal
  steps of a rational curve, which bunches them).
- EBC-P-03: Depth scales a row's distance from the chord and keeps its
  position along it.
- Round Level L now gives 2^L segments (was L + 1); provisional beyond the
  measured levels 0 and 2, capped at level 6 (64 segments).

Not built yet (each is a real piece of geometry work, for Jason to order):
- Junctions: edges sharing a point (EBC-J-02), three edges at a corner
  (EBC-J-03, J-05), closed loops (EBC-J-04).
- Square and Sharp shapes (EBC-P-02).
- Width mode (EBC-P-04): the measured 90° case can't tell 1/sin from 1/cos
  of the half angle, so EBC-Q02 should come first.
- Edges whose ends lie on an open border (seen while testing the falloff
  case FAL-O-09).

## Add Loop / Edge Slide — 2026-11-02

Built from specifications/add-loop-edge-slide-2026-11-02 (v2). Edge Slide:
all 15 measured cases pass (ES-01..08).

Now following the reference:
- ES-03: a Distance interpolation beside Percent.
- ES-04: sliding all the way merges the points with their neighbours (the
  polygons between are removed and the loop stays selected).
- ES-05: no clamping; values past ±1 (or past the rail length) are allowed
  and fold the mesh, with no message. Operandi used to stop at ±100%.
- ES-06: a border point with no rail on the chosen side uses its other
  side (it used to stay put).

Still open: ES-Q01 (which side is positive in general; Operandi uses the
left of each oriented chain, which matches the measured loops), ES-Q02..Q04.
Add Loop has no measured cases yet (AL-Q01), so nothing changed there.

## Primitives — 2026-11-02 (checked, not yet built)

Checked against specifications/primitives-2026-11-02 (32 cases). The 8
cases using options Operandi already has (default and segmented Cube, flat
and negative-size Cube, 8×4 Globe, 8-sided Cylinder and Cone, 8×4
Ellipsoid) give the reference's geometry; only the Ellipsoid also matches
point and polygon order. Operandi's own order and UV layouts differ.

Not built (each is new primitive work, for Jason to order):
- Cube: rounding (Radius, Radius Segments, Sharp, Axis), Bulge, UV Gaps and
  Compensation, the reference's cross UV layout (PRIM-C-02..07).
- Sphere: Axis, Quad Ball and Tessellated modes (PRIM-S-02).
- Cylinder: Axis, caps None/Quads/Radial (PRIM-Y-01); Edge Weight refusal
  with Face polygons (PRIM-Y-02).
- Cone: Quads caps on odd sides (PRIM-K-02); zero/negative height outside
  the one tested setup (PRIM-K-03).
- Ellipsoid: compensated UVs at zero/negative size (PRIM-E-01).
- Index order and UV layouts matching the reference (would renumber every
  primitive; worth deciding once, for all tools).

## UVs on new points — 2026-11-02 (checked)

Checked against specifications/new-point-uvs-2026-11-02 (18 cases).
SQ-UV-01's provisional rule holds where the geometry matches: Grow Quads,
Vertex Bevel and Vertex Extrude give the reference's UVs corner for corner
on the continuous map, and Vertex Extrude on the seam too.

Found while checking (for Jason; not changed yet):
- **Continuous point UVs aren't carried.** When a map stores one UV per
  point (as imported scenes and the reference do) rather than per corner,
  new points copy the old point's UV (Vertex Bevel) or get none (Grow
  Quads) instead of being interpolated. Operandi's own primitives store
  per-corner UVs, so this only shows on imported meshes. Worth fixing early.
- Geometry differs before UVs can be compared: Edge Bevel/Chamfer ends at
  interior points (the reference slides the point along the edge beyond and
  makes an end triangle; Operandi's cap is degenerate and refused), Edge
  Extrude (13 vs 15 polygons), Fill Quads, Bridge Segments (the reference's
  Segments 2 makes 2 polygons, Operandi's 3), and Chamfer Edit on a flat
  strip (refused as a degenerate profile).
- Seam choices: the reference's Vertex Bevel cap takes the left frame on a
  shared edge and the original point's continuous UV inside the seam
  polygon; its Grow Quads keeps the border points' continuous values. Not
  matched yet.

## Mesh commands — 2026-11-02

Checked against specifications/mesh-commands-2026-11-02 (34 cases); 27
now match, run through the same editor commands as the panel.

Now following the reference:
- CMD-V-04 Vertex Remove drops the points from their polygons (quads become
  triangles) instead of deleting those polygons.
- CMD-E-02 Edge Remove on border edges removes their points the same way
  (it used to refuse).
- CMD-V-01 Vertex Merge with nothing selected works on every point and puts
  each group at its average.
- CMD-V-06 Vertex Align keeps each point's place along the line's dominant
  axis (it used to project onto the line).

Not matching (logged): duplicate or mixed-winding polygons can't be loaded
(Operandi refuses non-manifold meshes, so Unify and Align cases can't run);
Merge refuses a region with a hole (the reference makes a keyhole polygon
that touches itself); aligning every point of a polygon onto a line is
refused as degenerate; Vertex Collapse (CMD-Q07) and Subdivide Percent
(CMD-Q04) follow other readings.

## Decisions — 2026-11-02 (Jason)

Deliberate departures from the reference, confirmed by Jason:
- **Numbering.** Where Operandi gives the same geometry as the reference but
  numbers points and polygons differently (Bevel caps and walls, Extrude
  walls and caps, primitives), Operandi keeps its own numbering: live
  identity tracking and attribute correspondence rely on it.
- **Bevel insets past the centre without Auto Weld** (M17-Q04, PB-C-01/04)
  stay refused rather than building inverted or self-crossing caps.
- Next build: Edge Bevel junctions (EBC-J-02..05).

## Edge Bevel junctions — 2026-11-02

Built: edges sharing points (EBC-J-02), three edges at a corner (J-03, a
triangle), closed loops (J-04) and two-row corners (J-05, quads around one
centre point) now match all 9 measured junction cases, and an edge ending
at an interior point slides the point along the edges beyond and closes
with an end triangle (UVN-T-01; its UVs match too). Edge Bevel selects the
strips' edges afterwards, Edge Chamfer nothing (EBC-J-01).

Provisional:
- The two-row corner centre is 2·mean(row points) − mean(corner points),
  which reproduces EBC-J-05's (0.460948, …); three or more rows at such a
  corner close with one polygon instead of a patch.
- A corner between two selected edges in Inset mode sits Inset along both
  edges (only 90° corners were measured).
- New centre points get no UV yet.

## Batch 2 corrections — 2026-11-02

From the v2 specs (source ad7a553), replacing earlier provisional readings:
- SYM-B2-02: Symmetry's matching tolerance follows the largest absolute
  coordinate (just under 3×10⁻⁶ of it, equality not accepted), not the
  bounding-box diagonal. All 58 measured offsets match.
- FAL-B2-02/03: a weighted transform moves each point to p + w·(T(p) − p);
  for Rotate that blends positions instead of scaling the angle. Scale and
  Move were already equivalent.
- FAL-B2-04: with X Symmetry, a point's falloff weight is read at its
  positive-side position.
- FAL-B2-05: a Radial Size of zero on an axis ignores that axis.
- SYM-B2-05: a Cube centred on the symmetry plane is made once.

The rest of batch 2 (Topology matching, Work Plane symmetry, Ellipsoid/Cone
mirroring, Extrude under falloff, Selection, new-point UVs, Add Loop and the
new Edge Slide cases) is committed as specs and not built yet.
- SYM-B2-10: with Symmetry on, a viewport pick also selects its mirror
  counterpart (measured for polygons; points, edges and deselection follow
  the same rule, provisional). A move of a one-sided selection still leaves
  the partner alone, as measured; picking normally selects both, which is
  the everyday mirrored workflow Jason expects.

## Batch 3 corrections — 2026-11-03

From the batch 3 specs (source a4880b2), replacing earlier readings:
- EBC-B3-02: Round Level L gives 2·L segments (0 → 1, 1–4 → 2, 4, 6, 8),
  not 2^L. Levels above 4 follow the same rule (provisional), up to 32.
- CMD-B3-01: Edge Subdivide Count n makes n intervals (n − 1 points), at
  least two; Count 1 with a Percent puts one point that far along. The panel
  row is Count 2; other counts are on the command line
  (`edge subdivide <count> [percent]`) until the panel gets a field.
- CMD-B3-02: Vertex Collapse merges the point and its edge neighbours at
  their mean (it used to dissolve the point's fan into one polygon).
- FAL-B3-02/04: Vertex Extrude and Edge Slide now work with a falloff
  (weights scale each point; weight 0 leaves a point unextruded).

Matching now: EBC-B3-03 (non-90° corners), the two-row corner UV case's
geometry, all of CMD-B3-01/02/03 and the gap-0 closed-loop Split.

Not built yet:
- CMD-B3-04 Align repairing a flipped polygon in a strip: Operandi refuses a
  mesh whose windings disagree, so the input can't be loaded.
- CMD-B3-05 Edge Split with a Gap or Caps on a closed loop.
- EBC-B3-01 Width mode, EBC-B3-04 corner patches past two rows, EBC-B3-05
  centre UVs, EBC-B3-06 edges ending on a border, EBC-B3-07 Edge End, and
  EBC-B3-08 Square/Sharp.
- FAL-B3-01/03/06/07 Edge Extrude, Spike, Bridge and Push under a falloff.
- The Polygon Bevel and Primitives batch 3 cases.

## Batch 2 Symmetry options and Jason's item-list requests — 2026-11-03

Built from symmetry v2: the Arbitrary axis (SYM-B2-09), Work Plane
(SYM-B2-08) and Topology (SYM-B2-07) options, and mirrored Ellipsoid and
Cone (SYM-B2-04). Provisional: with Work Plane on, typed values apply as
entered on the positive side, which fits the single measured Move but isn't
a rule the spec states; Topology's matching walk is Operandi's own.

Jason-specified, provisional until measured (questions for research):
- Cone and Ellipsoid draw in the viewport: press sets the centre on the
  construction plane, the drag sets the radius; the Ellipsoid is round and
  the Cone stands on the plane 1.5 radii tall (EA-Q01 and the Cone's own
  handles remain open). PRIM-Q04: how does the reference draw these, and
  with which handles afterwards?
- ITEM-Q01: drag an item row onto another to parent it (keeping its world
  position), onto empty list space to unparent. Does the reference keep the
  position by default, and does a modifier switch it? Can rows be reordered
  by dropping between them?
- ITEM-Q02: Ctrl-click on an item's eye gives its descendants the same
  visibility. Does the reference hide children with a hidden parent (in
  the view, or only the eyes), and how is that chosen?
- ITEM-Q03 (2026-11-03): the scene is the Items list's root row, named
  after its file ("Untitled" before saving), with every item under it;
  dropping an item on it unparents the item. Several open scenes aren't
  built: Operandi holds one document at a time, so that waits for the
  workspace layout work. The scene row has no icon yet (one would come from
  the icon generator).

## Pass 1 specs and what's still deferred — 2026-11-03

Built:
- KEY-01/02: B is Polygon Bevel in Polygon mode and Edge Bevel in Edge
  mode; Y is Transform; Edge Chamfer has no default key. Stored bindings
  that still hold the old defaults are moved over once. KEY-03/04/05 (S,
  L, [ ], Q) already matched.
- IT-01/03/04/05/06/07: typed item Move, Rotate and Scale on main, parent
  and child items. Negative Scale (Item mode, Scale and Transform) allows
  a mirrored item; off, a negative entry is refused with a message.
- ACT-AUTO-01/02: Automatic centres on the bounding box of what the tool
  moves (the whole mesh with nothing selected).
- ES-B2-01..03 and AL-01..12 geometry: 9 of 14 slide cases and every Add
  Loop case except Split give the reference's points and polygons.

Not built, or departing on purpose:
- ES-Q01: fixed 2026-12-02 (see "Slide fixes" below): positive slide
  now goes to the side nearer the mesh's origin, and all 16 ES2 cases
  pass. The general rule is still provisional.
- AL-Q02: how a click or drag becomes Add Loop's percent. The measured
  values round to 0.5% or 1% inconsistently; Operandi uses the exact
  fraction. Split (AL-04) isn't built.
- ACT-LOCAL-01 (Local, separate centres per island), item handle drags
  (IT-02/08/09) and the handle gains (HND-*: e.g. a 100 px drag giving
  0.435 m against 0.4329 m projected) are deferred; handle drags keep
  Operandi's projected distance.
- Snapping (SNP-*): Operandi has no snapping yet. Typed values are never
  snapped (SNP-ST-03), which holds trivially.
- Falloff on Edge Extrude, Bridge and Push (FAL-B3-01/06/07): Push doesn't
  exist, and how Bridge and Edge Extrude split topology under a weight
  isn't in the specs.
- CMD-B3-04: Align repairing a flipped strip. Operandi refuses to load a
  mesh whose windings disagree, so this stays a departure (logged earlier).

## Primitive options — 2026-11-03

Built from specifications/primitives-2026-11-02: Cylinder caps None,
Single, Quads and Radial per end and Axis X/Y/Z (PRIM-Y-01); Edge Weight
stays unavailable for Face polygons (PRIM-Y-02); Cone Quads cap on odd
sides (PRIM-K-02); Sphere Axis and the Tessellated mode, Level 0–6
(PRIM-S-02). 18 of 32 measured cases match by geometry.

Provisional: Quads caps on odd sides other than 5 fan their quads from the
last inner point; Tessellated UVs are a spherical projection (no UVs were
measured); the Cylinder's inner ring is at half radius for every side count.

Not built yet: rounded and bulged Cube (PRIM-C-02..07, PRIM-B3-02), Quad
Ball (PRIM-B3-01: the measured cage is 1.309182 × Size, and no rule for
other levels), Cube UV Gaps and Compensation, compensated Ellipsoid UVs,
and the zero/negative-height Cone cap cases (PRIM-B3-03/04).

## Hands-on specs (source 30eee87) — 2026-11-03

Built:
- POP-PHY-01…10: Command-click opens Modeling Operations (Polygon, Vertex,
  Edge) or Item Operations (Items) in the measured order, with separators.
  Entries run the same actions as their rows; Triple, Split Vertex, Edge
  Collapse and Duplicate give the measured results. Departure: the other
  root entries (materials, shaders, selection sets, lasso style, recording)
  are left out, and operations Operandi lacks are listed disabled. Edge
  Weight runs Edge Crease (provisional match).
- POP-PHY-10: Duplicate makes a coincident copy named "Name (2)", alone
  selected; one undo step.
- IT-PHY-01: changing the rotation order (Properties) keeps the angles, so
  the item turns. Only XYZ and ZXY exist in Operandi.
- IT-PHY-04: Ctrl+Shift dragging an item handle moves a copy and leaves the
  original. The transform tools' Duplicate Mode (#184, TDM-Q01..Q03) picks
  an ordinary copy (default) or a Mesh Instance.
- SEL-PHY-03: Shift+Cmd on a polygon outside a selected perimeter selects
  the row between it and the last pick; inside a perimeter it still fills.
- AL-PHY-02…04: Add Loop Shift-click is an ordinary click, Ctrl-click the
  middle, Command-click does nothing and opens no menu. Clicks and slides
  land on 0.5% steps (AL-Q02 provisional).
- Cone Quads cap on odd sides now follows the older 9-sided case
  (CA-O-BATCH-QUAD_CAP_S9) and PRIM-K-02 together: the grid for one more
  side with one corner cut to a triangle.

Not built:
- SEL-PHY-01/02 item-list Shift ranges: Operandi selects one item at a time.
- KEY-PHY-01…03 Shift+C Polygon Slice, Option+C Loop Slice, Ctrl+E Bend:
  those tools don't exist yet. Command+E stays unbound (KEY-PHY-04).
- IT-PHY-02/03 handle drag distances and the middle-button clone: no change.

## Free transform handles — 2026-11-03 (Jason-specified, provisional)

- HND-Q03: Move, Rotate and Transform now have a center square. Dragging it
  moves the selection freely in the view plane (Move, Transform), or turns it
  about the frame axes nearest the view's up (left/right drag) and right
  (up/down drag) at half a degree per pixel (Rotate). Scale's center already
  scaled uniformly. How do the reference's center handles map pointer motion?
- VAC-Q02: with Move, Rotate, Scale or Transform live, a press on empty
  viewport space keeps what was done so far, puts the tool's center there
  (at the current center's depth) and drags from it like the center handle.
  A press on the model (within 12 px of a point in Vertex mode, on an edge
  or polygon in those modes) now drags freely too, keeping the center where
  it is (Jason, 2026-11-03). A press on a selected element puts a moved
  center back where the Action Center puts it for the selection (Jason,
  2026-11-15). Does the reference also relocate on the model, and onto
  which depth or surface?
- HND-Q04: each Move/Rotate/Scale/Transform drag is its own undo step
  ("Move", "Rotate", ...). Cmd+Z and Redo keep the tool live; it restarts
  on the restored scene with its center from the restored selection (a
  center placed by clicking away is not remembered). After each drag the
  tool's fields restart at zero. A typed value not yet followed by a drag
  is recorded as a step when Undo is pressed. Cancel discards only the
  change since the last drag. If Undo leaves nothing to transform (e.g. it
  removes the mesh), the tool drops. Do the reference's fields restart or
  accumulate after each drag, and does Cancel revert the earlier drags?

## Jason-specified (QA, 2026-11-02), provisional until measured

- Symmetry handle: after a pick, the transform handle sits on the picked
  side's points, and a handle drag moves them the way it's dragged, the
  mirror side following mirrored. Typed values keep SYM-TR-02 (as entered on
  the negative side). The mirror half of the selection draws in a dimmer
  selection colour.
- Falloff handles: Linear shows its Start/End handles and line, Radial its
  Center and per-axis Size handles with outlines; points of the active mesh
  are tinted by weight. Dragging a handle moves it in the view plane. How
  the reference's falloff handles behave wasn't measured.
- Add Loop / Add Point: after the click that places it, holding the button
  slides the new loop along the clicked edge with a live percent beside the
  pointer; releasing keeps it. One undo step. (AL-Q01 is still open for
  the reference's own pointer behaviour.)

## Preferences and navigation (Jason-specified, 2026-11-02), provisional

- NAV-Q01: the Operandi (native) mouse preset keeps the chords already built
  (Alt + left drag orbit, + Shift pan, + Ctrl zoom; wheel zooms; middle and
  right buttons lasso). The reference's full native mouse map (Alt with the
  middle/right buttons, trackpad gestures, zoom direction and speed) isn't
  specified. The Blender and Maya presets follow those apps' widely known
  defaults, as Jason asked.
- PREF-Q01: Undo/Redo use Cmd+Z / Shift+Cmd+Z and Preferences Cmd+, (macOS
  standard, Jason's request; undo is outside the default-shortcuts spec).
  Which Preferences sections and options the reference offers is open.

## LXO export (lxo-export-2026-11-03), provisional

- LXE-IMP-Q01: answered by spec v2 (BEHAVIOR-IMPORT-PROFILE.md). The
  importer admits the LXE profile; the exporter stays minimal. Built.
- LXE-Q04 handling: empty meshes are left out (refused if they parent other
  items), polylines and zero-area polygons are left out, subdivision
  polygons are written as FACE, unused points are dropped. All with notes.
- XYZ-rotation items are converted to the same rotation in ZXY angles,
  since only order "zxy" is verified (LXE-12, LXE-Q03).
- UV corners with no value on a point that has one take the point's value in
  LXO: VMAP/VMAD can't say "unmapped corner".

## LXO legacy import (lxo-legacy-import-2026-11-03), provisional

- LEG-IMPL-Q01: answered by v3 (LEG-13): only `visible` is read from a
  4.x mesh item; curve gradients and their envelopes are skipped silently.
- LEG-04, 20-byte rest: "0004 in place of either middle 0002" is read as
  0004 in any one of the three 0002 positions.
- **LEG-Q05** (owner, 2026-12-09). Import the base cage and omit sculpt and
  multiresolution levels with a report warning. Full sculpt import is
  deferred until after the freeze (#959).
- Unknown item kinds in 4.x files are omitted with a note. A non-modelling
  item linking to a mesh or its transforms (other than as a parent target)
  refuses that mesh (LEG-10/12).
- LEG-IMPL-Q02: answered by v3 (LEG-14): a 4.x mesh with non-manifold
  edges, zero-area polygons or repeated corners is refused on its own, with
  counts; the rest of the file imports.
- LEG-06 is applied to the Modo 16/17 profile as well (Jason's decision):
  the M16/M17 subd, psub and crease corpus cases now import as cages with a
  note instead of refusing.

## Subdivision (subdivision-2026-11-03), provisional

- SDV-Q01: answered by spec v2 and built (all non-weight SubD oracles pass).
- SDV-Q02: answered by the edge-weights hand-off (EW-05, Operandi choice);
  built, see below.
- SDV-Q07: Face/smooth mixes follow SDV-13 (v3). Subdivision/Catmull-Clark
  mixes follow SDV-14's Operandi choice: a connected smooth region (joined
  by shared edges) that holds both kinds is subdivided as all Catmull-Clark
  at the Catmull-Clark level, so it stays closed. Regions of one kind keep
  their own rule and level. Not tested against SDV-O-MIX-subd3-psub3-L1.
- SDV-Q06: answered by spec subd-uv-colour-edgew-2026-12-15 (SUV-01..07)
  and built: the display surface, its patches and Freeze smooth UVs on the
  UV mesh (seams cut it), UV corners pin per SUV-04/05, Linear UVs and UV
  Boundary Rule are mesh settings. Provisional: SUV-Q1 (extraordinary
  points and n-gons on the UV mesh use the kind's own rule), SUV-Q2 (no
  edge weights on the UV mesh). Freeze drops weights on frozen edges; Face
  polygons' edges keep theirs (EW-10).

- **SDV-02, active mesh scope.** The maintainer clarified that with no selection, Tab toggles every polygon of the active mesh only. Both subdivision shortcuts use the same scope. Empty meshes, line elements and stack results outside Edit Base Mesh are skipped.
- **PF-10, Tab is Catmull-Clark (approved departure, Jason 2026-12-14).** The factory keys are swapped: Tab toggles Catmull-Clark and Shift+Tab toggles Subdivision, the reverse of the reference. Only the factory map changed; a key the user set themselves still wins. *Decided; not a research question.*

## Edge weights (edge-weights-2026-11-05), provisional

- EW-05 patch stage, beyond the spec's wording: a patch corner on exactly
  two still-sharp edges uses the average of their midpoints (as written); a
  corner on one sharp edge keeps the normal control; a corner on three or
  more stays where the Catmull-Clark step put it. Each blends by the
  edges' carried sharpness (capped at 1). Questions for Research only if
  someone sees a bad shape.
- EW-06 (replaced by edge weights v2, Jason 2026-11-05): negative weights
  do nothing on Catmull-Clark but soften Subdivision (Tab) polygons by
  EW2-04's interim rule: the step-1 edge point and the patch edge controls
  blend by the weight itself (−1..0) away from the edge. Edge mode draws
  them like positive weights of the same size. Values beyond ±100 % are
  stored as typed and act as ±100 % (EW2-01). Additive (EW2-05) adds to
  each edge's weight; the field then starts at 0.
- EW-07: Operandi's Edge Crease tool is now the Edge Weight tool (input-map
  name "Edge Weight"; the command id stays edge.crease). An empty selection
  refuses with "Select edges to weight", like the other edge tools.
- EW-09: Bridge and the other tools that make new edges give them no
  weight; Add Loop and Edge Insert split a weighted edge into two weighted
  halves. Extrude, Bevel and Smooth Shift keep weights on the moved copies
  of weighted edges (their earlier specs); only their new side edges start
  at 0 %.
- LXO: Modo's Subdivision weight map is still not read (LEG-06 note).

## Vertex tool options (vertex-tool-options-2026-11-03), provisional

Built: Use Material / Material Name on Vertex Bevel and Vertex Extrude, and
Vertex Slide's Interpolation (Percent/Distance) and Merge Vertices. Every
other option in OPTIONS-TOOLS.md is shown greyed at its recorded default
(or "not recorded") with a hover note naming its open question.

- VTO-T02 Use Material on Vertex Bevel is guide-only (G); built the same way
  as Polygon Bevel's measured rule (BV-R16): the new cap gets the name as
  typed, empty included. Confirm with the VTO-Q01 settings dump.
- VTO-T07 Distance: **answered 2026-12-02 (FOM-Q03).** Same as Edge Slide
  (ES-05): with Stop off a Distance longer than the edge carries the point
  past its neighbour (it may fold the end polygon) and nothing merges;
  Stop on halts it at the neighbour, where Merge welds it.
- VTO-T07 Merge Vertices: a point at exactly ±100 % (or the full edge
  length) merges with the neighbour it reached, as Edge Slide does (ES-04).
  Two selected neighbours sliding onto each other don't merge. Unmeasured
  on points (VTO-Q07).
- VTO-Q03: Width 0 still builds nothing; Width 0 with a non-zero Extrude is
  refused with a message until Modo's result is measured.
- VTO-Q04: unchanged. Merge (and the Merge Tool) put a group at the most
  recently selected point when points are selected, and at the midpoint
  only when nothing is selected, which is the case CMD-V-01 measured. The
  three-point selection-order check would settle both.
- VTO-C07 Set Position (World Space / Work Plane) and VTO-C02 Make Polygon
  Type are shared with the Polygon panel and weren't touched here.

## Polygon tool options (2026-11-03)

Tool options that have no measured behavior are shown greyed out at a fixed value with a
tooltip, not guessed: Pen Merge, Make Quads, Wall Mode/Offset/Inset/Segments,
Show Angles/Handles/Numbers, Make UVs, Project To, other Types and Tool
States; Chamfer Edit Mode (other than Inset), Absolute Size, Swap Editing
Side, Reverse Direction/Depth, Profiles; Sketch Extrude Move by Path,
Uniform, Align to Path, Scale, Spin, Make UVs, U/V Repeat, U Rotate,
Profiles; Bridge and Polygon Reduction Tool States.

- PEN-Q-I01 (interactive Pen, Type/Select New): Type Polygon/Vertices/Polyline,
  Flip and Close now work in the interactive Pen with the numeric Pen's
  measured meanings (PEN-N02/N03). Not measured for mouse drawing: the
  selection after Drop with Select New on (Operandi selects the new polygon
  or line; for Vertices, the new points), and the fewest points the
  reference accepts for Polyline (Operandi: 2) and Vertices (1). Setup: empty
  mesh, Polygon mode, Pen Type X, click N points, Drop. Wanted: element
  counts, representation and selection per type and N.
- BRI-Q-CH01 (Bridge Continuous / Close Bridges, BRI-R10): the twelve
  S-chain oracles don't follow one corner-matching rule for the spans after
  the first. Checked with S-chain_012_1_0 (sections 0,1,2): span 1→2 pairs
  4↔8, 5↔11, 6↔10, 7↔9 (polygon order, no reversal) although reversing
  section 2 gives smaller distances and a zero shape mismatch; with order
  0,2,1 the same pair of sections is matched reversed; with 2,1,0 span 1→0
  pairs [4,5,6,7]↔[2,1,0,3], neither the nearest nor the stored order.
  Rules tried and rejected: nearest corners (raw or centroid-relative),
  reverse iff normals oppose, stored polygon order. Also, the first span of
  S-chain_012 (two same-facing parallel caps) is matched without reversal,
  while Operandi's two-section Bridge always reverses the second loop: an
  unmeasured two-section case that may differ today. Wanted: the rule (or
  more cases) for how each later span picks its direction and starting
  corner, and a two-section case with same-facing caps. Continuous and
  Close stay greyed until then.

## Identity on moves — 2026-11-03 (Jason decision)

Position-only changes (Move/Rotate/Scale of components, any edit that keeps
the same points, polygons and element kinds) keep every point, polygon,
corner and edge identity instead of issuing new ones; topology changes still
do. This amends the I2 gap plan's frozen `otherMove*` states (see its
README). It is an Operandi design decision, not a reference observation.
## Tweak — 2026-11-03 (provisional readings, slice TWK-1)

Built from specifications/tweak-2026-11-03 (v0, guide-only: nothing in it is
measured yet). The spec's own questions TWK-Q01..Q15 aren't repeated; these
are the readings Operandi chose for TWK-1. Each is easy to change once the
hands-on checks are in.

- TWK-Q02 (Auto priority): a point within 12 px of the pointer wins, else an
  edge within 12 px, else the polygon under the pointer (the selection
  pre-highlight's radius). Hidden points and edges don't count. A press over
  empty space does nothing.
- TWK-Q04 (drag plane): the grab point (the point itself, the nearest point on
  the edge, or where the pointer meets the polygon) moves in the plane facing
  the camera through it, so it stays under the pointer at its own depth.
- Only the active mesh can be tweaked; elements of other meshes aren't picked.
  Research: can Tweak grab an element of a mesh that isn't the active one, and
  does that change the selection?
- TWK-Q05/Q06: a click without moving does nothing (no handle yet, TWK-3) and
  records nothing.
- TWK-Q13 (Symmetry, built 2026-11-03 on Jason's report): the grabbed
  points' counterparts (matched like Select Symmetrical, found once per drag)
  move by the mirrored offset; points on the plane stay on it; the side the
  element's centre is on moves as dragged (an element centred on the plane
  counts as the positive side). Hover shows the counterpart in the mirror
  colour. Research: confirm against TWK-Q13's check.
- TWK-Q15: Esc during a drag isn't special-cased (as for Move); the drag
  still ends on release and can be undone.
- A Falloff from the context bar refuses Tweak (TWK-17 Mix Mode not built).
- No tool.set ID is in the spec; Operandi uses `tweak`. No toolbox button yet
  (T, Tools > Tweak and the command line start it): the toolbox layout and a
  Tweak icon are Jason's call.
- Not built: Always Raycast, Mix Mode, Slip UVs, the handle, Position X/Y/Z,
  snapping (TWK-3). Right-drag Range is built (Tweak part 3). The panel shows the options greyed.

## Tweak part 2 — 2026-11-04 (TWK-2, spec v1)

Mode, Range with the shape presets and Connected Elements are built from
specifications/tweak-2026-11-03 v1 and pass its 13 movement oracles
(relative weights). Provisional readings:

- TWK-Q16 (3D vs screen distance): falloff distance is the straight 3D world
  distance to the nearest point of what's grabbed, and only the frontmost
  element is grabbed. In the C2 oracles both overlapping corners got weight
  1; Operandi's tests reproduce that by grabbing both (spec reading a). A
  single corner grabbed in Operandi gives its hidden twin 1 − 1/Range, not 1.
- Range is measured in world metres (a scaled item's points are measured
  after its scale).
- TWK-Q11 (Edge Loops): the loop runs straight through each point (the next
  edge is the one there sharing no polygon with the last) and stops where
  that isn't unique (poles, triangles, cube corners) or at its start. With
  Range > 0 the falloff is measured from every point of the loop (spec: treat
  it as Ignore plus the loop for now). Vertex and polygon picks move only
  their own points.
- Use Connectivity and Rigid count pieces joined through polygons. With
  Symmetry on, the counterpart's piece takes part too.
- Symmetry with Range: the falloff spreads from the grab and from its
  counterpart; each point takes the mirrored offset on the far side and stays
  on the plane when it's on it.
- Ease-In, Ease-Out and Custom use the falloff spec's curves (TWK-Q09).
- Center modes put the grab point (and so the drag plane) at the element's
  center; falloff is still measured from the element's points (TWK-12).
- The range sphere showed on hover and during a drag; Tweak part 3
  (TWR-12) replaces that: it shows only during a right-drag. Shape is greyed
  with Rigid too, like Range.
- Options last while Tweak stays active and reset to the defaults (Auto,
  0 m, Ignore, Linear) when it's chosen again, like the other tools.
## Tweak part 3: right-drag Range — 2026-11-04 (Tweak Range spec v1)

Built from the Tweak Range spec v1 (TWR-06..14). Provisional readings:

- TWR-Q01 (rate): Range changes by 2 screen points of sphere radius per
  point of horizontal travel, using the view's scale at the sphere centre
  at the press. At the default view in an 800-point-high viewport, 100
  points of travel give about 1.9 m (spec target ~2 m per inch).
- TWR-Q02 (centre): the surface point under the pointer (any visible
  mesh), else the work plane under it, else the camera target's depth.
- TWR-08: the change adds up move by move, so after Range hits 0 reversing
  grows it straight away (no dead zone back to where 0 was reached).
- TWR-10 vs navigation: Shift, Ctrl and Cmd change nothing; Alt + right-drag
  stays the navigation zoom of the Operandi preset (and other presets' right
  buttons stay theirs). Research: does the reference let Alt + right-drag
  resize Range, or zoom?
- Rigid greys Range (TWK-15), so a right-drag with Rigid does nothing and
  says so. Research: does the reference still resize Range with Rigid?
- TWR-Q03 (smallest non-zero Range): not limited; any positive value the
  drag reaches is kept.
- Range field units (TWR-02: 500 mm, 100 µm) are not part of this piece; the
  field shows metres as before.

## Edge Bevel / Edge Chamfer options — 2026-11-03

Built from specifications/edge-bevel-chamfer-2026-11-02: all 21 first-batch
cases and 20 of 31 batch-3 cases match (tests/edge_bevel_measured.rs); the
options have their own tests (tests/edge_bevel_options.rs).

Now following the reference: Width mode (EBC-B3-01), Square and Sharp
(EBC-P-02, B3-08), edges ending on an open border (B3-06), corner patches
past two rows (B3-04: the face layouts and the even centre match), the
even centre's UV (B3-05), Edge End Triangle Fan (B3-07, geometry of the
ends) and Edge Chamfer keeping an interior end point (B3-06).

Provisional, for Jason to take back:
- EBC-Q02: Edge Chamfer Width uses Width·sin(θ/2), which fits the 90° and
  135° samples but not the capped 60° prism (0.136819 measured, 0.1 here).
- EBC-Q08: inner corner-patch points for 3+ rows are Operandi's own rule
  (grids with straight far sides; odd rows' central polygon 1/n the corner
  size); measured inner points differ by up to about 0.1 of the width, and
  odd-row UVs don't match. Junctions other than three edges, and the planar
  T's inner points, are open.
- EBC-B3-06 / B3-07 departure: where Edge Chamfer keeps an interior end
  point, the reference makes zero-area end polygons (two coincident
  triangles on G3; a pentagon and triangles on the T). Operandi refuses
  zero-area polygons, so their points join the strip's end polygon instead
  (10 polygons instead of 12; 25 instead of 33).
- EBC-Q10 (new): Stop At Edge, Auto Weld, Parallel off and Use Material
  aren't measured. Operandi's readings: Stop At Edge stops a side point at
  the far end of its edge, but only with Auto Weld on, which merges it
  there; without Auto Weld (or for a corner point) a width that long is
  refused, since the polygons would fold (off: it runs past, like Edge
  Slide's ES-05); Square strips meeting at a corner keep the original
  corner point;
  Auto Weld merges new points that land on another point; Parallel off
  moves the Offset along the side edges; Use Material names the new
  polygons. Options and Segments/Round Level/Depth are kept between uses of
  each tool; the width starts at zero (superseded 2026-12-14 by TLM-01/02,
  #1424: the width is kept too). Square/Sharp and Width at junctions
  follow the single-edge rules.
- EBC-Q11 (new, Jason 2026-11-03): on a 2×2-segment cube, Edge Bevel of
  an edge from a face centre to an edge midpoint is refused by the
  reference rather than sliding the midpoint along the cube's edge into a
  triangle. Operandi now refuses an end slide where the polygons around
  the end point bend more than 20° (provisional threshold; gentle curves
  still work);
  the measured flat-grid ends (UVN-T-01, EBC-B3-06) still work. Edge
  Chamfer with Profile keeps the point, so it isn't affected; Triangle Fan
  is refused the same way. Open: the reference's actual threshold.
- EBC-Q12 answered (v1, measured 2026-11-10; project file
  edge-bevel-shape-2026-11-10/EBC-Q12.md, rules EBS-01..05): Square and
  Sharp keep the original edge at every Level (Level 0 too) and ignore
  Level, Segments and Depth; Depth blends Round's middle points linearly
  from flat to the arc and does nothing at Level 0. Built. Still open:
  EBS-05, Square vs Sharp on a non-90° edge (identical at 90°).
- EBC-Q03 still open: Mitering, Coplanar, Flatness, Sharp, Sharp Corner,
  Boundary Extend, Boundary Coplanar and Reverse X/Y are shown greyed out at
  their Reset values. Each needs at least one measured case where it
  changes the result.
- EBC-Q13 (new, forum report 2026-11-22): Edge Bevel / Edge Chamfer on a
  mesh with a vertex normal map (any mesh with hard edges has one) used to
  refuse every edge. *Provisional:* it now carries the map: a rebuilt
  polygon's corners keep the normal of the corner they came from, the new
  strip and end polygons' corners stay unassigned (as Add Loop leaves its
  new corners). HardEdges entries for edges the bevel removes or splits are
  dropped on Drop, so a later Recalculate treats the strip as soft. What
  does the reference do with the normal map and with HardEdges on a
  bevelled hard edge?
- EBC-Q14 (new, forum report 2026-11-22): Edge Bevel of a border edge (an
  edge with one polygon, e.g. a seam of unwelded points) is refused ("supports
  edges between two polygons"); EBC-B3-06 covers edges that *end* on a
  border, not border edges themselves. What does the reference make when a
  selected edge is a border edge (strip on one side only? refused?)?

## Undo and Auto-Save preferences — 2026-11-04 (provisional readings)

Spec: specifications/preferences-undo-autosave-2026-11-04/UNDO-AUTOSAVE.md.
Max Undo Level 100 is measured; every other default below is provisional.

- Defaults: Group Selection Commands off, Max Sub-Commands Recorded 100,
  Auto-Save off, Time Interval 10 minutes, Backup Directory `autosave` in
  Operandi's data folder, Number of Revisions 5 (AS-Q1). Ranges: undo levels
  and sub-commands 1–10,000, interval 1–1,440 minutes, revisions 1–100.
- UND-Q1: a group ends at any other recorded step, Undo, Redo, or any scene
  change that wasn't a selection click; a pause doesn't end it. Turning
  grouping on lets the selection step just made keep growing.
- UND-Q2: lowering Max Undo Level trims on the next recorded step, so
  nothing is lost just by changing the number.
- PREF-Q2: no Apply/OK or reset-to-defaults; settings save as they change,
  like the other pages.
- AS-Q2: the countdown is a small panel at the top centre of the 3D view. An
  unchanged scene (matching its file or the last backup) gets no countdown
  and no backup. A countdown that ends while a tool is open waits and backs
  up once the tool is dropped (an armed Move/Rotate/Scale with nothing
  pending doesn't hold it up).
- AS-Q3: backups are named `<scene>.autosave-0001.opscene` (`Untitled` for a
  new scene), counting up per scene name; the lowest number is removed past
  the revision count. On quit only files named like that and older than 31
  days are deleted; nothing else in the folder is touched.

## Navigation preferences — 2026-11-04 (provisional readings)

Spec: specifications/preferences-2026-11-04/NAVIGATION.md. Built on
Preferences > Input > Remapping: Tooltip Delay (0.8 s, measured), Mouse
Wheel Acceleration (100 %), Wheel Zoom at Mouse Cursor (on), Invert Mouse
Wheel Zoom (off), Zoom Drag Axis (Bottom to Top) and Invert Mouse Wheel
Scrolling (off, lists and panels only). Those defaults keep Operandi's
earlier behaviour and are provisional (NAV-P-Q1).

- Not built: Input Device (tablet), Allow Modifier Chording, Numeric Enter
  as Tab (egui doesn't tell keypad Enter apart), Open Dialogs under Mouse,
  Reverse Pan Widget Direction (no pan widget), Trackball Rotation and its
  options (the camera has no roll yet), Invert Drag Scrolling.

## Selection and tool handle preferences — 2026-11-04 (provisional readings)

Specs: specifications/preferences-2026-11-04/SELECTION.md and
HANDLES-SNAPPING.md. Every default except OpenGL Point Size 3 keeps
Operandi's earlier behaviour and is provisional (SEL-P-Q1, HND-P-Q1).

- Input > Selection: Initial Selection Type (Polygons; applies to the new
  scene at launch), Selection Rollovers None/Manual (Manual), OpenGL Point
  Size (3), Selected Point Size (1.6×), Selection Hit Size (12 px; a bigger
  drawn point is clickable across its size), Polygon Selection (Frontface &
  Wireframe), Lasso: Ignore Shading Style (off), Lasso: Allow Partial
  Element Selection (off; it's the same switch as the lasso's Partial
  toggle, now remembered).
- SEL-P-Q4 (new): what "3 px" means on a Retina screen. Operandi maps 3 to
  its earlier 2.5-point dot radius and scales from there. Polygon Selection
  applies to the lasso only; click and paint picking still never pick hidden
  elements. Frontface only and Always Raycast behave the same, as do
  Frontface & Backface and No Raycast; the middle-button lasso reverses
  only the default mode.
- Display > Tool Handles: Handle Line Width (2.5), Handle Line Hit Width
  (10), Handle Points Hit Size (14, one size for all handle points), Handle
  Scale: Standard (1× = the earlier 72-point arrows), Selected Tool Handles
  (Basic; Basic and Advanced look the same because Operandi's tools have one
  level of handles; Invisible hides them).
- Not built: Closest rollovers, Mouse Regions Trigger Selections, Selection
  and Handle transparency, Double-Sided Selection, Point Selection Priority
  (type unknown, SEL-P-Q2), separate Large/Small points, Small and Plane
  handle scales, Unselected Tool Handles, the -/= keys, snapping ranges and
  Rotation Snap Angle (Operandi has no snapping or Ctrl-constrained
  rotation yet).

## Multiple open scenes — 2026-11-04 (provisional readings)

Spec: MULTI-SCENE.md v0.1 (settled: File > Current, "Untitled (2)" names,
New/Open add a scene, Close Scene prompts, last close leaves a blank scene,
Close All confirms, undo/auto-save preferences app-wide). Open items and
what Operandi does meanwhile (scenes.rs):

- MS-Q1/Q9 Items list (v0.2): every open scene is a root row; the current
  one is bold; each scene is a parent with its own items under it (Jason:
  a scene is the one object that cannot be parented), and
  a click on one makes it current. "(new scene)" is the last row. Right-click
  offers Save, Save As…, Export As, Close Scene. Order is opening order (a
  new scene goes after the current one). Unsaved scenes show " •" in File >
  Current only. Not built: scene rows' visibility/edit/reference columns and
  scene settings in Properties.
- MS-Q2 Per scene: geometry, selection and mode, undo/redo, path, saved
  state, view cameras, collapsed Items rows, active tool with its unconfirmed
  fields. Shared: tool presets, symmetry, falloff, action center, layout,
  display settings.
- MS-Q3 Switching mid-tool: the tool stays live in its scene and is there on
  return; switching is refused mid-drag or mid-selection gesture.
- MS-Q4 Open fills an untouched new scene (never saved, unchanged, no
  history; settled in v0.3); opening a file that is already open switches to it. Import still
  replaces into a new scene like Open (the spec's "append into the current
  scene" is not built).
- MS-Q5 Prompt "Save <name> before closing it?" Save/Discard/Cancel; Cancel
  leaves that scene current. The next tab to the right (else left) becomes
  current. A clean scene closes silently. Cancelling the Save As panel
  cancels the close.
- MS-Q6 Quit asks one scene at a time in tab order; Cancel on any prompt
  aborts the quit and keeps every scene's changes (Discard is only applied
  when the app actually quits).
- MS-Q7 Max Undo Level limits each scene's history separately. Auto-save
  backs up each changed scene under its own name ("Untitled (2)"), and
  switching away from a changed scene backs it up then. Each open scene has
  its own recovery journal (recovery.opscene, recovery-2.opscene, …); Recover
  restores all of them into tabs.
- MS-Q8 Settled in v0.3 (measured): one more than the highest open
  Untitled number; gaps are never reused.
- MS-Q10 Dragging items between scenes (v0.3: allowed, materials go along;
  the rest open): a plain drop moves the item and its children; Option
  (Alt) while dropping copies them (Jason confirmed, 2026-11-04;
  `scenes::DRAG_COPIES`).
  The copy keeps its world position, lands under the row it's dropped on
  (the scene row: top level), gets a free name, and the receiving scene
  becomes current. Undo is per scene: the receiving scene gets "Insert
  Items"; a move also leaves "Move Items Out" in the scene it left.

## Units and grid preferences — 2026-11-04 (provisional readings)

Spec: specifications/preferences-2026-11-04/UNITS-GRID.md. Measured: Inch
Scale Cutoff 36, Viewport Fit Factor 1.5. Provisional (UNI-Q1): Unit System
SI, Default Unit m, Meters per Game Unit 1, Grid Type Dynamic, fixed Size 1 m.

- Distance Units: every distance field and the command line show and read
  the chosen units; scenes stay in metres. SI, Metric and Game Units show
  values in the Default Unit (the reference may pick a unit by size; to
  check). English shows inches up to the cutoff, then feet and inches
  (3' 6"), and reads ', ", in, ft, yd, mi, mil. A number typed with no unit
  anywhere is in the Default Unit; once a term has a unit, plain numbers are
  factors (1 m/4 = 25 cm). Unitless: 1 = 1 m. Game units read as gu.
- Grid: a Fixed grid keeps its size until its lines would be closer than
  the dynamic grid's, then spaces dynamically (GRD-Q2: it doesn't drive
  rounding; Operandi has no coordinate rounding yet).
- Fit Factor: Fit frames the bounding sphere so that at 1 it touches the
  view's shorter side; Operandi's earlier framing was about 2.
- Not built: Input As Current Unit, Color Unit System, Factor or Range,
  Coordinate Rounding / Fixed Increment, Up Axis, dynamics and light units,
  Preferred Plane / Bias / Lock / Offset, Plane and Grid Increments,
  Flatness of Perspective, a Grid Visibility default for new views, the
  grid-size readout in the view's corner.

## Tool defaults, overlays and file info — 2026-11-04 (provisional readings)

Specs: specifications/preferences-2026-11-04/MESH-TOOL-DEFAULTS.md and
OVERLAYS-UI.md. Measured: Author and Copyright empty. Provisional (MTD-Q1,
OUI-Q1): Default Action Center None and Axis World in both component and
item modes (Operandi's start-up context so far). Overlays: Current
Selection, OpenGL Polygon Count and Grid Size on by default, the rest off
(provisional, Jason 2026-11-06); a preferences file saved under the old
all-off defaults is upgraded once.

- Operandi has one action context, not one per mode: the component or item
  default is applied at launch and for each new scene, by the scene's
  starting mode. "Last Selected" isn't offered yet.
- 3D Information Overlays: Current Selection, OpenGL Polygon Count (reads
  "GL: n", the triangles drawn for visible items, subdivision included:
  quad 2, n-gon n-2; Jason 2026-11-13),
  Grid Size, Polygon Type (face, Catmull-Clark or mixed, from the
  polygons' subdivision flag) and Current Tool (with falloff, action centre
  and axis), at the lower right of each 3D view (the lower left overlapped
  the axis gizmo and view labels).
- Current Selection reads "X Polygons", or "All Polygons" when nothing is
  selected (likewise Vertices, Edges); in Item mode the item's name, "N
  Items" or "No Items". Drawn in the selection colour. No totals (Jason
  2026-11-06: "n of N" was unwieldy on big meshes).
- Author and Copyright go into glTF/GLB exports (asset.copyright, and
  asset.extras.author since glTF has no author field). Other formats have
  nowhere standard to put them.
- Not built: all Mesh Items rows (item transforms, child hiding, UV map,
  vertex-map selection, new subdivision levels, primitive polygon type,
  symmetric primitives, flatness limit, copy/paste selection rules), Names
  (Default Material, Texture Map, Item Index Style), Auto Activate, Select
  Through, Snapping State overlay, the UI rows (Tidy Layouts, popups,
  proficiency, icon size, tool properties layout), Use OS Color Picker,
  Reset "In the future…" Messages, Text Encoding, Sync Display Refresh, Max
  GL Polygon Count.

## Backdrop items — 2026-11-04 (provisional readings)

Spec: specifications/backdrop-2026-11-04 (BD-01..BD-52). The spec's own open
questions BD-Q01..Q17 are built with these defaults, each easy to change:

- BD-Q01 (updated for #1455): in Item mode, a viewport click that misses
  the other items can select a visible Backdrop.
- BD-Q03 (answered v2): Auto Fit for Back, Bottom and Left uses the smallest Z, Y, X face.
- BD-Q04: Auto Fit resets the out-of-plane scale to 1 (answered v2,
  BD-33). Box (BD-61, 2026-11-09, provisional): the combined box of the
  active mesh items, meaning every selected mesh, hidden ones included;
  with a Backdrop selected on its own, the mesh that stays active (VP-04;
  hiding that one stops it being active, so it no longer counts). The
  "every visible mesh" stand-in is gone.
- BD-Q06: (2026-11-09, BD-12 built) a Camera Backdrop draws only in a view
  looking through a camera, filling that camera's render frame exactly
  (stretched to its shape); its position, scale and Pixel Size don't
  apply. Provisional: Flip and the colour options apply; the camera is the
  one being looked through; it draws over the grid like other Backdrops
  (the reference draws the grid over it); with no picture it shows no
  placeholder.
- BD-Q07: new Backdrops take Use Uniform Size and Pixel Size from the
  Display preferences (factory: off, 10 mm); still unconfirmed in the
  reference.
- BD-Q08: Backdrop Size uses Width and Height fields on the panel and turns
  Keep Aspect off to hit both exactly; Backdrop Size Keep Aspect uses Width
  and turns Keep Aspect on.
- BD-Q09: the Image list offers (none), the scene's loaded pictures and
  Load Image… (PNG, JPEG, TIFF, OpenEXR, HDR, TGA or BMP). Pictures stay in
  the scene's list after no Backdrop uses them; there's no way to delete an
  entry yet.
- BD-Q12: every change is one undo step; a number-field drag is one step.
- BD-Q13: a missing file opens silently in the scene, draws nothing, and the
  panel and status bar say "Backdrop picture not found".
- BD-Q14 (v2, one sample): where Backdrops overlap in one view, the first
  created is on top (BD-11b).
- BD-Q15 / BD-11a (decided, Jason 2026-11-04): the reference draws the
  picture over meshes in Perspective (BD-O-60); Operandi deliberately keeps
  meshes on top there, as in the orthographic views.
- BD-Q16 (answered v2, BD-27): a PNG's alpha mixes linearly with what is
  behind.
- BD-Q10, BD-Q11: Gamma/Blur values are kept if a file has them, never shown;
  the older per-view Background Imagery isn't built.

New questions:

- **BD-Q18** Operandi's free-rotating Orthographic view: does it show
  Backdrops like Perspective (Show In Perspective) or like the fixed views
  (only when looking straight along the projection)? Built: like Perspective.
- **BD-Q19** Command names for Create Backdrop, picking the image, the
  options, Auto Fit and the two size buttons. The spec gives none, so they
  follow Operandi's `<domain>.<verb>` style: `backdrop.create`, `.image`,
  `.attr <name> <value>`, `.autoFit`, `.size <w> [<h>]`. Research: please
  record the reference command names and arguments so we can match them.
- **BD-Q20** (answered v2) An image entry is named after its file without
  the extension ("front.png" becomes "front"); the same file again reuses
  its entry; another file with a taken name gets " (2)", " (3)".
- **BD-Q19** (answered 2026-11-04) Command names are Operandi's own choice;
  built as `backdrop.*` to match poly.*, edge.*, prim.*.

### Backdrop gaps BD-60..62 — 2026-11-09 (provisional readings)

- **BD-Q21** (BD-60) A picture dropped into a view makes a Backdrop facing
  that view: Front/Back/Top/Bottom/Left/Right give their own projection;
  Perspective, the free Orthographic view and a camera view give Front. The
  drop (image entry + Backdrop) is one undo step. Only the main window's
  views count as 3D views; a drop on a torn-off view, a panel or the
  toolbar only loads the image entry. Still pictures are recognised by
  extension (png, jpg/jpeg, tif/tiff, exr, hdr, bmp, tga). Scripted with
  the map's names (UIC-165): `backdrop.add image:<path> project:<view>`
  (project defaults to Front, BD-02) and `clip.addStill filename:<path>`.
- **BD-Q22** (BD-62) Pen Make UVs (Project To: Backdrop Item) uses the
  Backdrop drawn in the axis view the points are drawn in (its projection
  is that view's); if several, the topmost (first created, BD-11b). Hidden
  Backdrops, Backdrops with no picture, and views with Show Backdrop off
  don't count. Flip mirrors U (u → 1 − u). Perspective, the free
  Orthographic view and camera views keep world X/Y even when they show a
  Backdrop. The view is the one of the most recent captured point.

### Backdrop Overlay BD-70..78 — 2026-12-14 (provisional readings)

Spec: backdrop-overlay-2026-12-14 (#1415). Its open questions reuse the
numbers BD-Q12..15; they are listed here as BD-Q12o..15o.

- **BD-Q12o** The view's own background-imagery settings: not built; only
  the Backdrop item's Transparency mixes an overlaid picture (as proposed).
- **BD-Q13o** Clicking through an overlaid picture still picks the mesh
  under it: the picture is display only.
- **BD-Q14o** Perspective with Overlay on: pictures on top, as in the
  axis views.
- **BD-Q15o** Selection highlights (this frame's components, rollover,
  dots) draw over an overlaid picture; cached wireframes go under it.
- **BD-Q16o** The reference's command for the switch isn't in the name
  map, so it is `operandi.view3d.backdropOverlay` for now.

## New primitives: Torus, Capsule, Arc, Tube — 2026-11-04 (provisional readings)

Spec: specifications/new-primitives-2026-11-03 (NPR). All 36 oracles pass
(NPR-O-TUB-05 within 6 mm, see below). Readings built where the spec is open:

- NPR-Q03 Torus Bulge: Ellipsoid's superellipse (exponent 2/(2+bulge)),
  Bulge Side around the axis, Bulge Top on the cross-section. Bulge Side
  matches TOR-05 exactly; Bulge Top's oracle has only cardinal rows, so it
  doesn't test the formula.
- NPR-Q04 Capsule Quad Grid: Sides a multiple of 4 get an (S/4)×(S/4) grid
  patch inside the last end ring, interior points by a Coons patch lifted
  onto the rounded end (exactly the 8-side oracle). Other Sides counts use
  Polar ends. With more End Segments the end rings stay and the grid sits
  inside the innermost one.
- NPR-Q05 Capsule Bulge: the same superellipse around the axis (matches
  CAP-04-bulge0.5 exactly).
- NPR-Q06 Arc links: moving Center keeps the plane through the new Center
  and the old Start/End, points Start from the new Center toward the old
  Start, keeps Radius and Angle (matches ARC-05 when Center is entered as
  one vector). Entering Start keeps End's direction and sets Radius;
  entering End keeps Start and Radius and sets the plane and Angle. The
  panel enters one component at a time, so typing End 0,0,-1 field by field
  passes through End = Center (ignored). Question: are Center/Start/End
  entered as whole vectors or per component?
- NPR-Q08 Tube curve: cubic Hermite per span; tangent at a point =
  (|out|·in + |in|·out)/(|in|+|out|) of its two chords; open ends
  extrapolate a parabola through the end three points (P−1 = 3P0−3P1+P2).
  Exact for TUB-02/03/04. First ring's reference direction (ty², −tx·ty,
  −tx) fits all planar oracles; for tangents with a Z component it is a
  guess. Rings follow rotation-minimizing frames. By Length: even arc-length
  spacing; the reference spacing differs by up to 5 mm in TUB-05, so the
  reference's length estimate is something else. Twist: ring k turns
  Twist·k/(rings−1) (closed: k/rings).
- NPR-Q09 Capsule with End Size equal to the half-length: the body collapses
  to one ring (matches CAP-04-axisX).
- NPR-Q02: Make UVs for Torus and Capsule Polar match the default oracles;
  Capsule Quad Grid ends and Tube caps get no UVs (sparse corners); Tube
  walls are unrolled (U around, V along). Polygon Type, Flip, Distortion
  Compensation and Gaps aren't offered.
- NPR-Q01: no viewport drawing or handles; values come from the panel or
  MCP. Arming previews straight away (Ellipsoid waits for a value) so Drop
  alone makes the shape. Tube waits for two points.
- NPR-Q11: the target mesh must have no transform (as Ellipsoid).
- Clean-room note (2026-11-04): build thread was shown a reference-app
  screenshot of panel layout (section grouping only); no other details used.
  The attachment was relayed to this thread but not opened; only Jason's
  words ("Tube and Arc belong … under Draw") were used.

## Undo while a tool is active — 2026-11-04 (provisional readings)

Jason asked for Cmd+Z to work mid-tool, primitives first (Cube, Sphere,
Cylinder, Ellipsoid, Cone, Torus, Capsule, Arc, Tube). No spec yet; these
readings are built and marked provisional (`history_policy.rs`,
`primitive_session`).

- MTU-Q1: with a preview that isn't a step yet, one Cmd+Z throws the preview
  away and keeps the tool active; it uses no history step and Redo doesn't
  bring it back. Does the reference discard it, record-then-undo it (as
  Operandi's transform tools do, HND-Q04), close the tool, or do nothing?
- MTU-Q2: after that Undo a drawn Cube/Sphere/Cylinder restarts empty, as
  after activation; numeric tools keep the values typed in their panels.
- MTU-Q3: each further Cmd+Z removes one applied shape with the tool still
  active; numeric panel values stay as they are (Cone still puts back the
  values stored with its own steps, as before).
- MTU-Q4: Cmd+Z keeps going past the tool's own steps to earlier work, with
  the tool still active.
- MTU-Q5: Redo works mid-tool, but is refused while a preview shows.
- MTU-Q6: when Undo/Redo removes the tool's mesh (or makes it unusable,
  e.g. a transform), the tool closes.
- MTU-Q7: Cmd+Z during a drag is not blocked: it discards the preview and
  the drag draws it again.
- MTU-Q8: the Edit menu shows "Undo <tool name>" while a preview shows.
- MTU-Q9: other tools (surface, edge, vertex) still refuse Undo while
  active; next in line. Do they follow the same answers?
- MTU-Q10: Cancel after mid-tool Undos only closes the tool.

### Mid-tool undo spec v1 (2026-11-04) — built and still open

Jason decided (2026-11-04) that inside a tool each tweak is its own undo
step and the dropped tool is one step. That replaces the spec's separate
document steps for Move drags (U7) and Cone value changes (U2: after
Apply, Sides 12, Apply, the second Undo now removes the first cone with
Sides 8 back, instead of only reverting Sides). Built from the spec:
activation is an undo step (MU-MID-02/03), Escape/Q clear Redo (MU-MID-04).

- MTU-Q11: once a numeric primitive Applies, its earlier tweaks belong to
  that Apply step; Undo past it doesn't revisit them. Provisional.
- MTU-Q12: does activating a tool clear Redo (activation being a step)?
  Built: no.
- MTU-Q13: Shift-drag a second Cube (U5b): the first cube's step is undone
  with the tool closed, not reactivated.
- MTU-Q14: Undo of "Drop Cone" re-arms Cone; from there Undo keeps going
  past Cone's steps with Cone armed (its activation point isn't known).
- MU-MID-05 (plain "Undo"/"Redo" menu labels) is not applied: Operandi's
  menu still names the step (MTU-Q8). Jason's call whether to switch.

## Smooth shading (smooth-shading v0, 2026-11-03)

Built readings, all *provisional* until they are observed:

- SS-Q03 Each neighbour is compared with the corner's own polygon directly
  (no chains), weight 1, angle measured between world-space normals; an
  exact 40° step blends.
- SS-Q04 Amount is a linear blend from the flat normal toward the smooth
  one, then normalized; the field accepts -100 % to 200 % (Operandi
  budget). Cycles renders get the angle rule but not the amount.
- SS-Q05 Material boundaries: there is only one default material, so
  polygons with different material tags still blend.
- SS-Q07 Two untagged polygons blend by angle; an untagged and a tagged one
  never blend (Crease and Force).
- SS-Q09 The subdivision preview keeps its fully smooth normals; the angle
  rule only applies to cage polygons.
- SS-Q-OP01 (Operandi) Polygons carry an older per-polygon `smooth` flag (from
  OBJ `s` groups and glTF import). It no longer changes shading, since the
  material settings apply to every polygon. Should OBJ `s` groups become
  smoothing group labels on import?

## Drag anywhere (Jason's rule, 2026-11-04)

Jason: a click-drag anywhere in the viewport drives the live tool, not only
a drag on its handle; up/down acts like the move arrow, left/right like the
scale widget. Dragging a handle still edits only that handle. Each
press-to-release is one undo step; the tool stays active. Built readings,
all *provisional* until the reference's off-handle rules are specified:

- DRAG-Q01 Which value each tool's drag anywhere drives:
  - Bevel: up = Shift, right = bigger cap (less Inset, like dragging the
    Inset square out).
  - Smooth Shift / Thicken: up = Offset, right = Scale.
  - Edge Extrude, Vertex Extrude: up = Extrude, right = Width.
  - One size-like value from left/right: Chamfer, Edge Bevel, Edge Chamfer
    (Offset/Inset), Edge Relax (Offset), Edge Crease, Vertex Merge
    (Distance).
  - Edge Slide, Vertex Slide: as if the rail handle were dragged.
  - Edge Extend, Vertex Tear: free move in the view plane.
  - Poly Haul: up/down hauls from anywhere (was: only over a selected
    polygon).
  - Sphere, Cylinder after drawing: the nearest side handle, as the Cube
    already does (BOX-Q02).
  - Spike: right = longer spikes (Strength, 0.01 per pixel; up/down does
    nothing). A fresh drag applies, no click first (Jason, 2026-12-14;
    was up/down after a click). Rate still provisional (SA-Q01).
  - Bridge: right adds a Segment per 12 px, left removes (drag stops at 64).
  - Polygon Reduction: the press initializes; left lowers Number, right
    raises it (0.5 % of the source per pixel, up to the source count).
  - Torus, Capsule, Arc, Tube: drawn from the press on the construction
    plane like Cone and Ellipsoid (size from the drag, proportions kept;
    Tube: each click adds the next control point and a drag places it;
    changed 2026-11-04, Jason: a click used to restart a two-point tube).
    Replaces NPR-Q01's "no viewport
    drawing", and the "dragging isn't available" refusals of BRI-Q05,
    SA-Q01 and RED-002.
  Unchanged: Move/Rotate/Scale/Transform, Extrude, Vertex Bevel, Tweak,
  Sketch Extrude, Cube, Cone, Ellipsoid already drove from anywhere; Create
  places points by clicking. Modified drags off the handles stay blocked.

## Oracle replay fixes — 2026-11-04

From the spec-side replay of 2026-11-03 (behaviour note), rerun in
`crates/operandi-mcp/tests/oracle_replay.rs`. Open items, for Jason:
- ORQ-01 Polygons the mesh rules refuse. The reference builds an inverted
  or self-intersecting inner polygon when Bevel's Inset passes the centre
  (PB-C-01/04: PB-O-B4-square-inset0.5/0.6, rect-inset0.6, B5-L-inset0.6),
  a keyhole polygon that repeats two points when merging a ring with a
  hole (CMD-P-05; since 2026-11-29 two ordinary polygons, CMD-Q-HOLE),
  and two coincident zero-area triangles at a chamfered
  edge's interior end (EBC-B3-06). Operandi refuses all three because its
  meshes don't allow self-intersecting polygons, repeated corners or
  duplicate faces. Allowing them touches validation, triangulation and
  every tool. **Decided (Jason, 2026-11-04): no, keep refusing them for
  now; revisit if it breaks compatibility with LXO files.** The oracle
  replay keeps these cases pinned as known departures.
- ORQ-02 answered (BF-Q1, Jason 2026-12-03): sideways Extrude merges the
  points it lands on and keeps the folded walls; PE-O-E1-nonplanar-shiftX
  matches, PE-O-E5-moved-item differs only in its flat triangles' winding.
- ORQ-03 Order only: Select Between with three picks and Symmetry picks
  (mirrored elements after the picked ones) give the right elements in a
  different list order.
- ORQ-04 Provisional: Merge now selects the merged polygon (newer oracles)
  where the basic Merge spec of 2026-10-28 cleared it.
- ORQ-05 Provisional: Edge Bevel with more than one row keeps selecting
  every strip edge; the oracles select only the strips' outer sides
  (EBC-O-E3-02/04), not yet replayed through the bridge (Round Level).
- ORQ-06 Provisional: opening a native scene whose meshes have mixed winding
  or three-polygon edges records them as the importers do. Tools that
  refuse such edges still refuse them (Align and Quadruple work).

## Extrude starting Width (2026-11-04)

- EXW-Q01 Edge Extrude (ME-T02) and Vertex Extrude (MV-T03): what Width does
  a fresh tool start at? Start: a cube, one edge (or point) selected, tool
  just activated. Action: drag only the Extrude arrow. Width 0 refuses any
  Extrude, so the tool did nothing. *Provisional*: Width starts at a tenth
  of the shortest edge touching the selection (`START_WIDTH_SHARE`). Is the
  reference's start a fixed value, the last-used Width, or something else?
  **Answered (leftovers-parity LO-05, 2026-12-03):** 0 after a reset. The
  start Width is gone and both tools start at 0. LO-Q1 (open, Jason): the
  start Width was Jason's fix of 2026-11-04, so this is its own branch
  (extrude-width-zero) to keep or drop.
- EXW-Q02 Edge Extend (ME-T03) on interior edges. Jason: it works with more
  than one neighbouring polygon. *Provisional*: the new strip is a fin wound
  like the first neighbour, and the edge ends up shared by three polygons.
  Which way should the fin face, and is the source edge kept shared?
- EXW-Q03 Edge Extrude end caps. Jason's correction: on a cube edge the
  old corner points go away, each end polygon runs straight between the two
  slid points, and the cap is one triangle. Built where an end has exactly
  one other polygon holding both side edges. Elsewhere (more polygons
  around the end, or a border) the old corner stays with a quad cap
  (*provisional*). What does the reference do there?

## Selection Sets (2026-11-04, provisional readings)

Built:
Assign, Use (Replace/Select/Deselect), Delete (one or all of the mode),
Create Selection Set Group and Delete Group on the active mesh, for vertex,
edge and polygon sets. Start for every question: a cube in the matching
selection mode with some components selected.

- SET-Q01 Assign Selection Set with a name that already exists for this
  mode. *Provisional*: the selection is added to the set; nothing is
  removed. Does Assign add, replace the set's members, or refuse?
- SET-Q02 What does the Assign dialog offer by default: an empty name, a
  generated name, or the last name used? *Provisional*: empty; OK stays
  greyed until a name is typed. Are names trimmed, case-sensitive, limited?
  (*Provisional*: trimmed, case-sensitive, at most 256 characters.)
- SET-Q03 Use Selection Set in Replace: does it also clear the other
  modes' selections or switch mode? *Provisional*: it only replaces the
  current mode's list and keeps the mode (the older `select set <name>`
  route still switches to Polygon mode).
- SET-Q04 Hidden or locked components that belong to a set: does Use
  select them? *Provisional*: yes (component hide/lock is not built).
- SET-Q05 Create Selection Set Group: which sets go in? *Provisional*: the
  ticked sets of the current mode, or all of that mode's sets when none
  are ticked; an existing group name gains the sets. Can one group mix
  vertex, edge and polygon sets, and can a set be in two groups?
  (*Provisional*: one mode per command, a set may be in several groups.)
  What can you do with a group afterwards (use it, collapse it in a list)?
- SET-Q06 Deleting a group's last set leaves the empty group.
  *Provisional*. Should the group go too?
- SET-Q07 Edits that change topology. *Provisional*: an edge that an edit
  removes leaves its edge sets; points renumbered by Cleanup, Collapse,
  Smooth Shift and Reduction carry their edge sets; new edges never join a
  set. Polygon Reduction refuses a mesh with a non-empty edge set. Extrude,
  Spike and Polygon Bevel still refuse any mesh that has a selection set
  (audit X2); what should new geometry from those tools inherit?
- SET-Q08 Item selection sets (SEL-081 lists items) and Convert to Group
  (SEL-083) are not built. Is the Select tab meant to cover items too?

## Modifier-key button variants (2026-11-04, provisional readings)

From specifications/modifier-buttons-2026-11-04.

- MB-Q8 Primitive buttons. The older PM spec routes Ctrl-click to a unit
  primitive in the existing mesh and Shift-click to one in a new mesh, takes
  the keys at mouse *release*, and does nothing while a text field has
  focus. The MB spec says Shift → "{Name} Item", Ctrl → "Unit {Name}", keys
  fixed at mouse *press*, swaps while typing. *Provisional*: primitives keep
  the PM behaviour. Move them onto the MB table (and which Shift meaning)?
  **Decided (Jason, 2026-11-05): yes.** Shift "{Name} Item" = 1 m primitive
  as a new mesh item; Ctrl "Unit {Name}" = 1 m primitive in the current
  mesh; MB rules apply (keys at press, swap while typing).
- MB-Q9 Edges button: Shift → "Bounds" and Ctrl → "Boundary" are both
  described as boundary selects with no stated difference. Start: a cube in
  Polygon mode with two adjacent polygons selected; hold Shift, click Edges;
  then Ctrl. *Provisional*: both select the border edges of the selected
  polygons (Operandi's Boundary). What does each select?
  **Decided (Jason, 2026-11-05, option A):** Bounds replaces the selection
  with the border edges; Boundary adds them to the existing edge selection.
  Both switch to Edges.
## Set Material dialog (2026-11-04, Jason's description)

Built from Jason's description of the dialog (no research spec yet).
Fields: Name (editable, with a list of the scene's materials), Type
(Default Material only), Color (linear RGB 0–1, swatch opens the macOS
color picker), Diffuse 80 %, Specular 4 %, Smoothing on, Make Default off,
Add to Library off. OK assigns the tag and stores the settings in one undo
step; an existing material of that name is updated.

- MAT-Q01 Make Default and Add to Library are stored with the material and
  saved, but do nothing yet. What should each do: Make Default (does it
  change the Default material, or the dialog's starting values, or the
  material new polygons get?) and Add to Library (where is the library,
  and what is saved there)?
- MAT-Q02 *Provisional*: "Default" is the default material. Assigning it
  clears the polygons' tag (empty), and its settings are stored only when
  they differ from the factory values, so untouched scenes keep the theme's
  viewport colour. Is that right, or should Default be an ordinary tag?
- MAT-Q03 *Provisional*: the Color numbers are linear (render) values and
  the macOS picker shows them converted to sRGB. Are the reference's
  numbers linear or display values?
- MAT-Q04 *Provisional*: Cycles uses base colour = Color × Diffuse, and
  Specular as the straight-on reflectance (4 % is IOR 1.5). Roughness stays
  at the render's default 0.5. The viewport shows Color alone. What does
  Diffuse do to the viewport colour in the reference?
- MAT-Q05 *Provisional*: Smoothing off shades the material's polygons flat
  (viewport and Cycles). The angle and amount still come from the scene's
  smoothing settings. Does the reference keep smoothing angle and amount per
  material?
- MAT-Q06 LXO saves material tags (as before) but not the material's colour,
  diffuse, specular or smoothing: the LXO export spec covers no material
  items, and LXE-00 says not to improvise items Modo hasn't been checked to
  read. Research needed: the material item/mask layout and channels Modo
  17.1 writes for a basic material, for both export and import.
  Update (#764): LSS-05/LSS-07 now cover static material import in newer
  scenes. LXO export still writes tags only. The importer supplies native
  defaults for missing base layers and outputs in a partial Render tree.
- MAT-Q07 *Provisional*: OBJ keeps tag names (usemtl) only; no .mtl file is
  written or read yet. glTF saves the colour (× Diffuse) and Specular (as
  KHR_materials_ior), with Operandi's exact settings in `extras` for a
  round trip. STL, SVG and GEO have no materials.
- MAT-Q08 *Provisional*: the name-only command `poly.setMaterial {Name}`
  assigns the tag and keeps any stored settings; it no longer refuses
  "Default", which now returns polygons to the default material.
- MAT-Q09 *Provisional*: Solid, Gooch, Cel and Reflection display styles
  also use the material colour, since they all tint the same fill colour.
  Should any of them stay neutral?

## Cameras and lights (CL-1, spec v0, 2026-11-04)

Built from the docs-only v0 spec. Every value below lives in
`crates/operandi-core/src/render/camera_light_defaults.rs`; change it there.

- CL-Q01 New-scene contents. Every *new* scene gets "Mesh 1", then
  "Camera", then "Directional Light"; the mesh stays selected. Opened and
  imported files are left as they are. *Provisional guesses*: the camera
  sits 4 m from the origin, tilted down 15° (at (0, 1.04, 3.86)), aimed at
  the origin with no roll; the light sits at (2, 3, 2) rotated (−50°, 35°, 0°)
  XYZ, so it shines down and away from the default view. What are the
  reference's camera height/pitch and light rotation (and its position)?
- CL-Q02 Defaults. Focal Length 50 mm is a guess. Film 36 × 24 mm, offset 0,
  Target Distance 4 m, Clipping off are from the spec. Near/Far Clip when
  Clipping is on (0.01 m / 1000 m) are guesses. Orthographic size:
  *provisional*, the frame a perspective camera with the same lens sees at
  the Target Distance. Render frame: Cycles renders from the scene camera
  at the 720 × 480 film-back frame (the viewport camera keeps the viewport
  size); whether the render item uses that frame is unknown.
- CL-Q04 Intensity. Directional Intensity defaults to 3 W/m² (guess).
- CL-Q07 Film Fit defaults to Horizontal (guess). Fill matches widths when
  the picture is wider than the film, else heights; Overscan the opposite.
- CL-Q08 Axis. Cameras look and lights shine down local −Z with +Y up, as
  in Cycles. Is that the reference's convention?
- CL-Q09 Shapes. Camera: a box body behind the lens and a frustum out to
  the film frame with a small "up" triangle (0.3 m scale). Directional light:
  a disc with a 1 m arrow and four short rays along its direction. White,
  selection colour when selected (theme colour "Cameras and Lights").
  In Item mode a click within 6 points of a shape's line selects it
  (#130, 2026-11-29); shapes win over meshes behind them, as they draw on
  top (provisional). Items rows show placeholder line glyphs until generated icons exist.
- CL-Q11 Camera view / undo. The view menu's "Camera" looks through the
  render camera (the one chosen with Make Render Camera, else the first
  camera). Orbit, pan and dolly use the normal mappings and move the camera
  item; each press-to-release is one undo step written on release (each
  wheel step is its own step). Dolly also changes Target Distance so the
  orbit point stays put. Roll and focal-length drags are not handled; the
  view is always upright (a rolled camera loses its roll when navigated).
  Film Offset is not shown in the viewport (Cycles uses it).
- CL-Q14 Brightness. Cycles sun strength = Intensity × 1 (W/m²), × colour,
  × (1 − Dissolve). Spread Angle → sun angle. Shadow Type None → shadows
  off. Render Off, or Render Default on a hidden item, skips the light.
  Partial Affect Diffuse/Specular are not passed on (0 % turns that ray type
  off). A scene with light items no longer gets the studio sun; one without
  keeps it.
- CL-Q16 Which views show them. Every view (each has Show Cameras / Show
  Lights in its Display menu, on by default); the camera a Camera view looks
  through isn't drawn there. The spec suggests perspective views only.
- Deferred: the light's colour and Affect Diffuse/Specular are plain light
  settings until a shader tree exists. LXO import/export of cameras and
  lights is CL-3 (export leaves them out; import adds none).

## Point, Spot and Area lights (CL-2, spec v0, 2026-11-04)

Values in `camera_light_defaults.rs`.

- CL-Q03 Creation. Item > Create Camera and Item > Create Light >
  Directional / Point / Spot / Area (also under Add Item): the new item sits
  at the origin with an identity transform, is the only selected item, and
  is one undo step. Names "Point Light", "Spot Light", "Area Light"
  (" (2)" and so on when taken). All guesses.
- CL-Q04 Intensity defaults (guesses): Point and Spot 10 W/sr (Radiant
  Intensity), Area 10 W/sr/m² (Radiance). Point/Spot Radius 0 (a true
  point). Area 1 × 1 m Rectangular; the item's scale multiplies Width and
  Height.
- CL-Q05 Spot cone. Cone Angle is the *full* cone (default 40°); Soft Edge
  (default 10°) lies inside it: a 40° cone with a 10° edge is fully lit
  within a 20° inner cone and fades over the outer 10° on each side. Spots
  shine down local −Z (CL-Q08).
- CL-Q14 Cycles conversions (guesses): point W = I·4π, radius as is; spot
  the same, spot size = full cone, blend = clamp(edge / (cone/2), 0, 1);
  area W = L · area · π (area = w·h, or π/4·w·h for an ellipse), as a Cycles
  rectangle or ellipse. Falloff None / Inverse Distance render as inverse
  square; the render's status line says so.
- CL-Q15 Affect Diffuse/Specular between 0 % and 100 % render as 100 % (0 %
  turns that ray type off), with a status note. Shadow Color is not built.
- CL-Q09 shapes (CL-2): point = three-axis star with a diagonal cross, plus
  three Radius circles when Radius > 0; spot = cone lines to a ring 1 m out
  with the inner full-strength ring; area = its rectangle or ellipse with a
  short normal along −Z. Each light also shows a dot in its own colour.

## Cameras and lights: observed defaults (spec v1, 2026-11-04)

Spec v1 observed these; they replace the CL-1/CL-2 guesses above and are now
the values in `camera_light_defaults.rs`:

- New scene: Mesh, Camera, Directional Light in that list order. Camera at
  (0, 0.75, 4), rotation X −5°; Directional Light at (−2, 2, 2), rotation
  X −30°, Y −45°, order ZXY (was CL-Q01).
- Camera: Perspective, Focal Length 50 mm, Film 36 × 24 mm, Film Offset 0,
  Film Fit **Fill** (was Horizontal, CL-Q07), Target Distance 4 m, Clipping
  off with Clipping Distance 4 m, Lens Squeeze 1, Film Roll 0, Display Size
  0, Overscan 100 %. Angle of View checked at 35/50/85 mm (54.432223°,
  39.597753°, 23.913168°).
- Render resolution 1920 × 1080 (was 720 × 480). Fill at that frame matches
  the gate's width so the 3:2 gate covers the 16:9 frame.
- All lights: Intensity 3.0 (was 10 for point/spot/area, CL-Q04), Falloff
  Inverse Distance Squared, Visible to Camera / Reflection / Refraction off,
  Samples 64, Importance 100 %, Display Size 1, directional Shadow Map Size
  2 m, Point and Spot Radius 0. Light material: colour white, Shadow Color
  black, Affect Diffuse/Specular/Caustics/Subsurface 100 %, enabled, opacity
  100 %. The material's channels are stored on the light, so it belongs to
  its light and goes when the light is deleted.
- Spot: Cone Angle 45°, Soft Edge 5° (were 40°/10°, CL-Q05). Area 1 × 1 m
  Rectangular.
- Create Camera / Create Light: at the origin, identity transform, only
  selected item (CL-Q03).

Built but not used yet (stored, shown read-only under "Not used yet"):
Lens Squeeze, Film Roll, camera Display Size, Overscan, Visible to
Reflection/Refraction, Samples, Importance, light Display Size, Shadow Map
Size, Shadow Color, Affect Caustics/Subsurface, material Enabled, Opacity.
Clipping Distance is used as the near clip plane when Clipping is on (far
1e5 m), a provisional reading.

Still guesses (as logged above): one undo step per creation (CL-Q03), the
intensity unit labels (CL-Q04), Cone Angle as the full cone and Soft Edge
inside it, spread angle as a full angle (CL-Q05), Film Fit details for
Fill/Overscan (CL-Q07), the −Z facing for cameras and every light (CL-Q08;
spec v1 infers one shared −Z convention, needs an eye check), viewport
shapes, handles and icons (CL-Q09), which camera Camera view uses and the
frame region (CL-Q11), Cycles brightness conversions (CL-Q14, Q15), and
whether every view shows cameras and lights (CL-Q16).

- CL-Q16 decided (Jason, 2026-11-05): modeling views don't draw cameras or
  lights by default, even the selected one. Each view's Display menu has
  Show Cameras / Show Lights to turn them on for that view
  (`SHOW_CAMERAS`, `SHOW_LIGHTS` in camera_light_defaults.rs). Camera view
  never draws the camera it looks through. This replaces the earlier
  provisional "every view shows them".

## Cameras and lights: spec v2 answers (observed, 2026-11-05)

- CL-Q08 answered: cameras and every light face local −Z at identity, as
  in Cycles; the export uses no axis flip or negative scale. (The mirrored
  renders fixed in 075692a were a wrongly rebuilt right axis, not a
  convention difference.)
- CL-Q05 answered: Cone Angle and directional Spread Angle are full angles
  (Cycles spot size = cone, sun angle = spread). Soft Edge is an angle
  inside the cone, measured in from the edge; strength is a smoothstep in
  cos(angle) from cos(h) (zero) to cos(h − e) (full), h = cone/2. Cycles'
  own spot falloff is that smoothstep with blend = (cos(h − e) − cos h) /
  (1 − cos h), now used (`LightSettings::spot_blend`). Check values for a
  40° cone, 10° edge: 1.0 at 10°, 0.62 at 15° (observed 0.60), 0.16 at 18°
  (observed 0.14), 0 at 20°; no blend matches the observed pair more
  closely while keeping full to 10° and zero at 20°.
- CL-Q07 answered: Film Fit as observed (36 × 24 film, 1920×1080 /
  1080×1920 cover 36 × 20.25 / 13.5 × 24 Fill, 36 × 20.25 / 36 × 64
  Horizontal, 42.7 × 24 / 13.5 × 24 Vertical, 42.7 × 24 / 36 × 64
  Overscan). The existing rules already gave these; tests now pin them.
  Camera view and Cycles share the rule.
- CL-Q02 (clipping) answered: Clipping Distance is the near plane → Cycles
  clip start.
- CL-Q14 answered for point, spot and sun: pixel = albedo/π · irradiance,
  irradiance I/d² (point/spot, W/sr) or I (sun, W/m²). Cycles render test
  (albedo 0.6 plane, I = 3 at 2 m, linear): point and spot 0.1434 (target
  0.1426), sun 0.5735 (target 0.5703), both within 0.6 %, with the existing
  conversions (point/spot power I·4π, sun 1:1). Falloff None / Inverse
  Distance (targets 0.5703 / 0.2852) still render as inverse square, with
  the status note. Area brightness (L·area·π) is still unmeasured.
- CL-Q16 answered: the model perspective view shows no cameras or lights by
  default, matching Jason's decision.

## Set Part upgrade (specifications/set-part-2026-11-04)

Built on the spec's provisional answers unless noted.

- SP-Q01 Nothing selected names every surface polygon of the active mesh,
  in one undo step. Line polygons are left out of that case until curve
  tagging (SP-07) is built.
- SP-Q03 *Decided by Jason (2026-11-04)*: the Name field opens with the
  part the target polygons already share, otherwise the Default Part
  preference. This is a deliberate Operandi choice.
- SP-06 Operandi has one active mesh at a time, so "several active meshes"
  reduces to that mesh. Revisit when multi-item selection exists.
- SP-14 Set Part now sits directly above Set Material. Both still sit
  between Collapse and Spin Quad, not after Align as the spec says;
  moving the pair waits until the toolbox layout work settles.
- SP-15 Geometry > Polygon > Set Part... is added after Bridge; Assign
  Material Group... and Set Smoothing Group... don't exist yet.
- SP-16, SP-20 Not built in this slice: part export to OBJ/FBX, and the
  Select tab's Polygon Tag dropdown. The shared helpers it needs are in
  `operandi-core/src/polygons/polygon_tags.rs` (`PolygonTagKind`,
  `Scene::polygon_tag_names`, `faces_with_tag`, `tag_target_faces`).
- Set Material still refuses an empty selection (MAT-001); applying the
  shared "nothing selected = whole mesh" rule to it is a follow-up once
  both branches are in main.

## Create panel v2 (create-panel-2026-11-04, draw-tools-2026-11-05)

Built from the behaviour hand-off. Jason decided (2026-11-05) to take the
sane option over the reference's quirks: Paste Tool in a moved item uses
the world Center, and Merge keeps a deleted mesh's children where they are
in the world. Everything below is an Operandi guess unless it says
otherwise; the draw-tools supplement's **choice** items are research's
guesses, not Jason's, so they are listed here too.

- Units: Ctrl-click (this mesh) and Shift-click (new mesh) on Ellipsoid,
  Cone, Torus and Capsule now make a unit shape, like Cube/Sphere/Cylinder.
  Sizes are guesses: Cone fills a 1 m box; Torus ring 0.375 m, cross
  section 0.125 m; Capsule 0.5 m wide, 1 m tall, end size 0.25 m. Each
  keeps the last Sides/Segments used.
- Tube: each click adds a point at the end of the path; pressing within
  8 px of a point drags it. No insert-after-current, delete or close yet.
- Text: fonts are Ubuntu Light (default) and Hack (both bundled), then the
  fonts installed on the Mac. Letters with holes (o, e, B…) become several
  hole-free polygons, because an Operandi polygon can't have a hole. Not
  built: editing the text again after Drop, and viewport handles for size
  and tracking. Make UVs is off by default.
- Copy is not an undo step; Cut and Paste are one each. Paste goes into the
  active mesh, or a new mesh when there is none, and selects what it
  pasted. Copied lone edges paste as two-point lines.
- Paste Tool: each click centres the clipboard's bounding box on the
  construction plane under the pointer, scaled by Size, plus Bias.
- Merge needs several meshes selected: Ctrl-, Shift- or Cmd-click rows in
  the Scenes list (the first one selected survives). With fewer than two,
  the Merge button shows a hint in the status bar, where the spec (MRG-09)
  shows nothing. Unmerge names new meshes "<name> (2)", "(3)"…
- Ground Align (supplement choices): Connected Geometry always on unless By
  Selection; Rotate To Ground turns by the shortest arc about the piece's
  centre, uses the average normal for vertex/edge selections, and does not
  drop (GAL-03 vs GAL-09). Right-click is Rotate To Ground.
- Quick Align (supplement choices): releasing away from every arrow does
  nothing but a status hint; the arrow pointing out of the target face
  means same facing (QAL-07); no Adjust after an apply (QAL-08); Target
  Mode Local Axis / Origin, Rotate Before Flatten and Tear Off UVs are not
  built. Arrows are 5 % of the view distance long. One undo step per
  release. Shortcut Shift+R.
- Ruler: starts 200 mm long along X at the middle of the view; ends snap to
  mesh points within 10 px; Angle Snap rounds the direction to 15°.
  Measurements live only while the tool is on and are not saved.
- Dimensions: Orient lines the box up with the selection's main
  directions (principal axes) instead of the world axes.
- The Edit, Merge, Align and Measure groups start folded, so the Tool
  Properties panel keeps room on smaller screens. The Cone panel test
  window is now 1100 px tall because the extra headers pushed its Apply
  button below 1000 px.
- Draw tools (supplement choices, built as written unless noted): new
  points land on the construction plane (DRW-13); Ctrl-drag picks the world
  axis with the larger motion after 4 px (CRV-05); one undo step per click
  or drag for Curve/B-Spline (DRW-Q07), and a curve's first point waits in
  the tool (no undo step) until the second; Drop removes a curve with too
  few points (Curve 2, B-Spline 4, Bezier 2 anchors; DRW-Q08); Start/End
  Control hidden for B-Spline; B-Spline Weight not built.
- Curve shape: Operandi uses uniform Catmull-Rom with a "natural" end
  tangent. The hands-on oracle's span-1 midpoint is (0.5, 0.702254, 0); ours
  is (0.5, 0.6875, 0), so the reference's end rule is something else. Not
  copied exactly; tell me if it matters.
- Curves are line elements (they select, save and copy like polylines) and
  draw smooth in the viewport. LXO export writes them as their straight
  control cage for now (not as CURV/BEZR/BSPL polygons). Filled and Make
  UVs (Curve/Bezier) are not built. Picking a curve uses its control cage.
- Bezier: plain click = sharp anchor; press-drag pulls both handles, the
  handle end following the pointer on the plane (BEZ-07); Tangent Handle
  Keep Tangent / Uniform Length / Break; Shift while dragging a handle
  re-links. Not built: Insert mode, Break and Smooth options (BEZ-Q02),
  reversing with F (BEZ-Q03).
- **BEZ-Q899 (provisional).** For an open Bezier, drag out the first
  point and add a second, then extend the curve or overlap two grips in Edit.
  The first drag survives until the second point. The stored cubic uses one
  handle at each open end. Appending a span mirrors the former endpoint's
  stored handle for its new side. Overlapping grips are spaced on screen
  while their world positions stay coincident. Research to confirm the
  reference's open-end and overlap editing behavior.
- Sketch: spacing = Precision pixels at the stroke's start (SKT-Q01);
  Curve type fits with Douglas-Peucker within half a spacing; Bezier and
  B-Spline types use the same fitted points (B-Spline adds midpoints up to
  4). Changing any option rebuilds the last stroke while it's still the
  last undo step. Not built: right-drag Width/Precision (SKT-05), stroke
  handles, Uniform Spans, Curve Interpolation, Connect, Flip, Make UVs, the
  Start/End/Axis fields (SKT-Q02).
- Draw Patch: ends within 0.1 mm count as shared, because Operandi's drawn
  curves have their own end points (the reference needs merged points).
  The surface is a Coons patch spaced by arc length (PCH spacing choice),
  faces the viewer when built (PCH-05), and is always frozen into quads;
  there is no live spline patch, so editing a boundary curve afterwards
  doesn't rebuild it. Not built: modes other than Define Patch, Knots,
  Save Boundaries off, 3-curve patches (PCH-Q01/Q02).
- Pen: Shift-click ends the polygon and starts the next (seen). Drop with
  too few points: a two-point polygon leaves two points, one point is
  discarded (seen); this replaced the old "refuse and keep the draft" rule,
  and three Pen tests were updated to match. Not built: Merge (drag a point
  onto another), Make Quads, Inset/Segments, snap aids, Topology Pen. Pen
  also has a button in Create > Draw now.
- Pen Wall Mode (built after Jason's QA, 11-05; choices are mine, not seen):
  the clicked path becomes a flat strip of quads in the drawing plane, with
  mitred bends (capped for very sharp ones). Both Sides centres it on the
  path (2 x Offset wide); Inner and Outer put an Offset-wide strip on one
  side (Inner = right of travel, seen from the plane's normal). Turning
  walls on with Offset 0 sets it to 0.1 m. Two points are enough for a wall.
  Right-drag left/right sets Offset live. Walls need Type Polygon. Not
  built: Inset, Segments, standing (extruded) walls. Open: is "wall" meant
  to stand up out of the plane? If so, say so and it becomes an extrude.
- Torus, Capsule and Arc now draw out like Cone and Ellipsoid (Jason QA
  11-05): arming the tool shows nothing until a drag or a panel edit. The
  instant shape is only under Unit (Ctrl/Shift-click). Text still shows its
  remembered lettering at once.
- The Create layout follows the hand-off except Merge has its own group
  (the README also lists Unmerge/Merge as a row under Edit).

## Snapping (snapping-2026-11-05), provisional

- SN-08: no stickiness; the handle lets go as soon as it leaves the Inner
  Range. With Vertex and Grid both on, the nearer on screen wins, and a
  100 % grid always offers a crossing.
- SN-09: points of other visible meshes are targets; Operandi has no hidden
  points yet.
- SN-11: Grid Distance below 100 % snaps within that fraction of half a
  square of a crossing, on both axes.
- SN-12: the Create panel's Draw tools don't snap yet (follow-up).
- SN-07: only the Default preset; named presets wait.

## Cameras and lights: spec v3/v4 (Jason's hands-on observations, 2026-11-05)

Built from v3/v4; values in `camera_light_defaults.rs`.

- CL-Q16 confirmed: hidden by default in the Model view (already built).
- CL-13 glyphs (shapes observed, sizes guessed): light grey unselected,
  selection colour when selected. Camera: movie-camera body with two reels
  and a lens on −Z, a constant ~48 points on screen (Display Size 0);
  selected: dotted frustum and frame out to Focus Distance. Directional:
  cylinder along Z (1 m across, 1 m long at Display Size 1), solid line
  and filled arrowhead 1 m along −Z. Point: 1 m star (three axes, four
  diagonals). Spot: lamp housing 0.5 m long opening to −Z; selected: dotted
  cone 2 m long with Cone Angle spread and the Soft Edge's inner ring.
  Area: Width × Height rectangle (or ellipse) in local XY, dotted centre
  cross, solid line and filled arrowhead half the smaller side along −Z.
  *Guesses*: every size, line count, arrow length, the reels, the dotted
  centre being a cross (one line or two?) and the frustum length.
- CL-14 tool channels: with Move, Rotate or Transform active on the selected
  camera or light in Item mode, Tool Properties adds its own channels: area
  Width/Height, spot Cone Angle/Soft Edge, camera Focal Length (and Focus
  Distance, spec v4), point Radius; directional none. Each change is a tweak
  of the tool (its own Undo inside the tool, kept on Drop, undone by
  Cancel). Scale doesn't show them (not in the observation).
- CL-14 handles (positions observed, drags *guessed*, spec v4): area square
  grabs mid +X side and mid top, resizing about the centre; spot solid
  circle at the cone edge and dotted circle at the Soft Edge start, 90
  points down −Z on screen (the distance follows the view; *guess*), grab
  crosses on radius lines at +X (Cone Angle) and +Y (Soft Edge); camera
  grab cross at Focus Distance on the axis (drag along the axis edits it;
  the cross on the camera body is the transform tool's own centre handle,
  spec v4.1, so nothing extra is built there); point Radius as three great circles with crosses at +X and +Y,
  or one centre cross at Radius 0 that grows it. Circles light purple,
  crosses and squares cyan (theme colours "Light Handle Circles/Grabs").
  One tweak (undo step) per drag.
- Focus Distance added to cameras (default 1 m, observed); only the frustum
  and its handle use it until depth of field exists.
- CL-17/18 Camera view looks through the selected camera, or else the newest;
  the header shows its name plus "Render Camera" only for the render camera.
  The render frame's darker bands were already built.
- CL-19 Light view (look along the selected spot): *not built*, follow-up.
- CL-21 Items list: own glyph per kind; the render camera row is bold (drawn
  twice, half a point apart, since the app has no bold face) with a render
  marker; "Set as Render Camera" moves both. Order is creation order.
- Intensity labels: Radiant Exitance (directional), Radiant Intensity (point,
  spot), Radiance (area); the unit reads "W/srm²" for every kind, as
  observed, even though a directional light's exitance is W/m² (odd; kept).

Spec v4.1 answers: CL-Q03 answered, one Undo removes a just-created camera
or light (as built); one Undo reverts a whole Alt+drag orbit in Camera view
(as built).

Still open: what the spot/camera/point handle drags really do, area-light
brightness (CL-Q14).

## Shader tree skeleton (ST-1, 2026-11-05)

Built on the hand-off's placeholders (specifications/shader-tree-2026-11-05/
QUESTIONS.md). Operandi-side choices, all *provisional*:

- ST-Q01 Set Material names the new group after the tag and its material
  "<tag> Material". The hand-off doesn't say what the rows are called.
- ST-Q02 (Shader: superseded by Tier 1 G-20, a new Shader with nothing
  selected goes to the very top) Add Layer puts every new layer under the Base Shader as "the lowest
  shader directly under Render". If Jason moves Base Shader, new layers
  follow it.
- ST-Q03 A tree that only differs from the default by layers added and
  deleted again saves like a new scene (version 13 or lower).
- ST-Q04 Tree edits are refused while a tool is live or a Pen draft is open,
  like Set Material.

## Shader tree first render (ST-4, 2026-11-05)

Hand-off v0.2 §8 rules are built as measured. Operandi-side choices for the
first version, all *provisional* ("close enough and sane"):

- ST-Q05 Channels onto Cycles' principled shader: Base Color = Diffuse Color ×
  Diffuse Amount; Metallic = Metallic + Reflection Amount (Reflection Color
  unused); Specular Amount sets the IOR as before when the surface isn't
  transparent, else IOR = Refractive Index and Specular IOR Level scales the
  reflectance; Alpha = 1 − Dissolve (× Alpha Value for Constant alpha);
  emission = Luminous Color at Luminous Intensity. Sheen Tint, Flatness,
  Fresnel, Transparent Color and Absorption aren't used yet.
- ST-Q06 Coverage = opacity × texture alpha × the Layer Mask under it (Q-17);
  a Layer Mask's own opacity fades it toward "no mask" (Q-11).
- ST-Q07 Two materials at partial opacity mix per channel (Q-16).
- ST-Q08 Normal Multiply and Normal Map Blend act as Normal (Q-12; still
  open now that normal maps render, see ST-Q22). Hard Light is Overlay with
  the sides swapped.
- ST-Q09 Every projection renders as UV Map for now; images use the polygons'
  UVs.
- ST-Q10 Not rendered yet: drivers, stencil, fur, Object Normal, Vector
  Displacement; Shader effects other than Full Shading; Receive Shadows
  (Cycles has no per-object switch). (Selection-set masks render since Tier 1
  G-01; Bump, Normal and Displacement since G-07, ST-Q21..Q26.) Answered for
  bump/normal/displacement by the G-07 audit.
- ST-Q11 Polygons whose result equals the default tree's keep the studio clay
  render, as before. A scene whose tree was never edited renders its
  material table mapped into the default tree, and that mapping becomes the
  tree on its first tree edit or Set Material (one undo step).
- ST-Q12 (superseded 2026-11-06 by ST-Q13) The viewport still shows the
  material table, not the tree.
- ST-Q13 Viewport colours come from the shader tree (2026-11-06,
  provisional): each polygon shows Diffuse Color × Diffuse Amount of the
  tree folded for its item, material and part, the same fold renders use,
  so item, item-group and tag masks, group and layer opacity and blend
  modes all show. Polygons that come out at the untouched tree's colour
  keep the theme's plain fill. Image Map layers show as the picture's
  average colour until the viewport draws image maps; a missing picture
  is mid grey. GL Display off on the winning Shader hides the textures in
  the viewport; GL Display on a Material isn't used yet. Only the colour
  reaches the viewport (no specular, roughness, luminous or transparency
  there yet). Smoothing still comes from the material table, as in
  renders. Because Diffuse Amount now counts, a stored material looks a
  little darker than before (80 % by default).

## Shader tree Tier 1 (specifications/shader-tree-audit-2026-11-06), provisional

- ST-Q05 (answered 2026-11-06, research hand-off "shader settings -> Cycles
  translation map v0.1", fixes 1-4; branch material-brightness) Principled:
  IOR 1.5 and Specular IOR Level = Specular Amount, so 50 % reflects 0.04
  straight on and 100 % 0.08, a straight line (the old curve to 0.9 is gone
  from renders). Base Color = Diffuse Color; Diffuse Amount is ignored
  (Physically Based: × Diffuse Amount). Transparent Amount mixes the
  principled surface with a Transparent BSDF (Refractive Index ≤ 1.0) or a
  Glass BSDF (IOR = Refractive Index, roughness = Refraction Roughness),
  both in Transparent Color; no Principled Transmission; the surface keeps
  reflecting at IOR 1.5. Dissolve/alpha wraps the mix as an outer mix with
  a clear Transparent BSDF. With Match Specular on, Reflection Amount,
  Color and Fresnel have no effect; Metallic = Metallic only. Specular
  Fresnel still isn't used. Measured: a calibration render matches all 11
  reference values within 0.4 %.
- ST-Q27 Match Specular off: Reflection Amount still splits by Reflection
  Fresnel into Metallic and the Coat (the earlier G-02 mapping; Reflection
  Color unused). What does the reference do with Match Specular off?
- ST-Q28 Shading Model Traditional and Energy Conserving render exactly as
  Principled. How do they differ in the reference?
- ST-Q29 Not covered by the translation map, kept as they were: glTF export
  and reading pre-version-15 files still use the old Specular curve
  (`material::specular_reflectance`); a Material layer's Shading Model and
  Match Specular are not blended: the topmost applied Material's win,
  whatever its opacity. Should glTF export follow the new linear mapping?
- ST-Q13 G-04 two-zone block (Zone 1/2 Value, Color, Alpha, Bias, Gain) is in
  core (`shader_tree::TwoZone`, Perlin bias/gain curves, 50 % = identity) but
  no layer carries it yet: Image Map has no zones and Constant keeps its one
  colour/value. It joins the first procedural texture. Are the reference's
  bias/gain curves Perlin's?
- ST-Q14 Image Map adjustment order: swizzle, alpha mode, per-channel invert,
  gamma (out = in^(1/gamma), so 2.2 brightens), brightness (multiply),
  contrast (about 0.5), clamp to 0..1; scalar effects then map luminance from
  Low (black) to High (white). Is the order and the gamma direction right?
- ST-Q15 Swizzling: RGBA/RGB use the colour, Alpha/Red/Green/Blue a grey of
  that channel; RGB also leaves the image's alpha out (full coverage). Alpha
  Only: the alpha is the layer's value and the layer covers fully. Ignore:
  full coverage. Antialiasing, its strength and Minimum Spot are stored only.
- ST-Q16 G-06 Divide uses the v0.4 fit (1 − B + 2L) / (3 (1 + B)); against
  the measured points it is within 0.004 (e.g. B 0.8, L 0.5: 0.222 vs 0.219).
- ST-Q17 G-06 Soft Light uses the v0.4 formulas (B + (2L − 1)(√B − B) above
  0.5); B 0.2, L 0.75 gives 0.324 against the measured 0.320.
- ST-Q20 G-20: Size 1 m and Repeat aren't stored yet (Texture Locators are
  Tier 2); only the X axis start is. A Shader added with a layer selected
  still follows Q-2 (lands in the selected group).
- ST-Q18 Files before native version 15 stored Specular as the reflectance;
  reading them converts every stored Specular (material table, tree
  Materials, Constant layers on Specular Amount) to the amount that renders
  the same, and older glTF exports likewise. Stored values otherwise stay;
  only Reflection Fresnel (0 %), Clearcoat Bump (100 %) and the Image Map
  adjustments (defaults) are new. A Base Material still at the old starting
  values keeps rendering as the studio clay (ST-Q11).
- ST-Q19 G-19: Material and texture layers above the topmost applicable
  Shader (panel order) are left out for that surface; Layer and Group Masks
  are not, and Groups/Folders still blend what they hold below the shader.

## Bump, normal maps, displacement (G-07, branch bump-normal-disp), provisional

- ST-Q21 Displacement dicing: a fixed rate of 1 pixel (Settings.dicing_rate),
  linear subdivision of the render triangles (Operandi's own subdivision is
  applied first and wins), at most 12 levels. The coarse first Preview pass
  dices at its own bigger pixels. Hard edges (split render points) open
  cracks when displaced, since each side moves along its own normal; smooth
  surfaces stay closed. Is a per-material or per-item dicing rate wanted?
- ST-Q22 Normal Multiply and Normal Map Blend still blend as Normal, also on
  Normal and Bump layers.
- ST-Q23 Material layers have no height, normal or displacement of their
  own: they leave those folded values alone (Groups and Folders blend them
  like any channel). Bump Amplitude, Displacement Distance and Clearcoat
  Bump come from the material fold as other channels do.
- ST-Q24 Normal maps: Cycles' Normal Map node, tangent space, OpenGL
  convention (green up); their images are read as plain numbers (no colour
  conversion), while Bump and Displacement images are read as colour like
  every other image. A mesh with UVs on any polygon counts as having UVs.
  Invert on a Normal layer inverts all three components. Are bump and
  displacement images meant to be read without the colour conversion too?
- ST-Q25 Clearcoat Bump: at 100 % the coat follows the bumped/normal-mapped
  normal, at 0 % it stays smooth; in between a second Bump/Normal Map pair
  runs at that strength (Cycles blends normals by strength, not an exact
  scale of the tilt).
- ST-Q26 A constant Displacement moves the whole surface along its normal
  (the spec's 0.5 = half distance). Displaced meshes only change in Cycles;
  the viewport shows neither bump, normal maps nor displacement yet.

## Selection on mixed meshes (select-tab, 2026-11-05), provisional

Jason: a unit sphere refused Grow ("only works on all-quad meshes"). The
all-quad, max-four-edge guard was a first-version bounded scope (selection.md
line 146 allowed "basic regular-quad results"), not a spec rule: SEL-054/055
only say "adjacent". Now:

- Grow and Shrink work on any polygon mesh (triangles, n-gons, poles).
- SEL-Q-LOOP-01 (SEL-058/060, SEL-U05): Loop and Ring no longer refuse a whole
  mesh with triangles, n-gons or poles. Starting state: default Globe sphere.
  Actions: Loop or Ring from one quad/edge. Provisional reading: an edge loop
  stops at a point that doesn't have four edges (a pole ends a meridian loop;
  the edge touching the pole is kept); a ring stops at a non-quad; a polygon
  loop stops at a non-quad and keeps it selected (as the one-seed walk already
  did). If an edge loop can't add anything, it still refuses ("nothing
  changed"). Research: confirm where the reference stops and whether the
  terminating triangle is included in a polygon loop.

## Next / Previous Loop (select-tab, 2026-11-05), provisional

SEL-Q-LOOP-02 (SEL-057, SEL-LP-02/03/04, SEL-B2-01). Built for polygons and
edges from the measured Grid4 cases in specifications/selection-2026-11-02;
they all pass as tests. Provisional readings beyond them:

- Polygons: walk the loop from its first selected polygon towards its
  earliest-selected neighbour; Next takes the right-hand neighbours of that
  walk (by polygon winding), Previous the left. If the whole side is open
  border, bounce to the other side and reverse the order (matches
  [3,7,11,15] → [14,10,6,2]). Next then Previous returns the loop.
- Edges: both commands cross the polygon whose winding runs along the first
  selected edge from its lower to higher point index (the measured X=2 loop
  went to X=1 for both, so Previous is NOT the inverse of Next); an open
  border gives the whole border loop. Research: is there a case where edge
  Previous differs from Next, and what decides it?
- Points: not built. LP-04 (row 9,8,7,6,5 → border, below) and SEL-B2-01
  (column 2,7,…,22 → Next +X, Previous −X) don't fit one direction rule
  that I could find. Refused with a message for now.
- Poles and non-quads: stepping onto a band with triangles/n-gons refuses
  ("stops at a pole"); a band whose side is open only partway refuses.
- Shift+Left/Right "add next/previous loop" (KBD-126/128): built as Add
  Next Loop / Add Previous Loop (GitHub #886, Sylvain's call, 2026-12-08),
  provisional. Each key adds the first unselected loop stepping outward
  on its side of the first selected loop, unless the other side has grown:
  then it takes back that side's outermost loop (a stack per side, read
  from the selection). Sides step: polygons by the Next /
  Previous rule above; edges cross the polygon plain Next crosses for Add
  Next and the other polygon for Add Previous, so the two grow opposite
  sides. Growth stops at an open border. The Add commands are available
  in Polygon and Edge mode.
- Left/Right arrows are bound by default (KBD-125/127), like Up/Down for
  More/Less; remappable.

## Import selection mode (item-drag-fast, 2026-11-05), provisional

**IMP-Q01.** Starting state: an LXO, OBJ, STL, glTF/GLB or GEO file opened
or imported as a new unsaved scene. Operandi used to leave it in the
default Polygon mode with nothing selected, where Move moved every point of
the mesh (it looks like moving the object but edits the mesh). Jason chose
(2026-11-05) that an import opens in Item mode with the active mesh, or the
first mesh, selected. Research: what selection mode and active item does
the reference leave after importing a scene or a mesh file?

## BA-Q01 — Polygon Bevel with nothing selected (2026-11-05)

Spec IDs: bevel-activation-2026-11-05 rule 7 (BA11) vs
polygon-bevel-2026-11-02 PB-O-01 / oracle PB-O-B6-empty-selection.

Starting state: one mesh, Polygon mode, no polygon selected (a lone quad
in PB-O-B6-empty-selection). Action: Polygon Bevel, apply.

Unclear: BA11 says applying changes nothing ("Other polygon tools act on
every polygon in that case; Bevel doesn't"). The earlier measured oracle
bevels the quad (4/1 → 8/5 points/polygons). Both were observed in Modo;
is one an interactive apply and the other a scripted one? Operandi keeps
PB-O-01 (bevel every polygon) until this is answered.

## Provisional readings from the B3–B6 specs (2026-11-05)

Built as the most conservative reading; each waits on the spec's own
open question.

- **Q-ST-01** (set-position): World Space and Work Plane both on is
  refused with a message.
- **Set Position, Edge mode, nothing selected** (set-position rule 2 lists
  only Vertex/Polygon empty cases): refused ("Select edges").
- **ST15** (set-position): a rotated work plane can't be set in Operandi
  (its work plane is axis-aligned), so that case isn't checked.
- **Q-CV-04** (command-conventions): unknown argument names and extra
  arguments are refused, never ignored.
- **Q-NM-01** (new-mesh): the item list's New adds the mesh at the end of
  the list, with the selected item's parent.
- **VTO-Q03** (vertex-tool-options): Vertex Extrude starts at the recorded
  Width 0 since LO-05 (2026-12-03, LO-Q1 open).

## Render button and Preview window (render-preview, 2026-11-05)

Picks from Jason's v1 behaviour brief, all provisional until confirmed by
the spec side. Starting state for each: a scene with a mesh, Cycles build.

- **RP-Q1** Keys: F9 = Render (final render into the Render window, or bring
  it to the front while one runs); F8 = Preview (open, or bring to the
  front; never closes). Both remappable in the Input Map. The two buttons
  sit in the top bar right of Work Plane… (Jason's QA, 2026-11-06). The Render
  button's icon is a sphere in a picture frame (generator recipe `render`).
- **RP-Q2** The Preview is a separate OS window titled "Preview", one at a
  time, opening paused; it remembers its size and place
  (preview-window.json). Closing it stops the render and frees the picture.
- **RP-Q3** Engine: progressive Cycles, not a raster preview. Each start is
  a coarse pass (1/8 of the pixels across, 1 sample, no denoise) then the
  full pass with adaptive sampling (threshold 0.05) to 256 samples and
  OpenImageDenoise at the end. It is a new Cycles session per start, not
  one persistent interactive session; the scene is rebuilt on each restart.
  A persistent session (no device/scene rebuild on edit) is a possible
  follow-up if restarts feel slow on big scenes.
- **RP-Q4** What restarts it: any change to geometry, transforms,
  visibility, materials, the shader tree, lights, cameras, the chosen
  camera, preview navigation, window size (unless Full Resolution or Lock),
  options or Preview Settings. Selection changes don't. The scene is
  compared 5 times a second; restarts wait 120 ms for changes to settle.
  While paused, a change marks the picture stale and Resume starts over.
- **RP-Q5** Effect: (Shading) and Final Colour both show the beauty pass;
  Alpha renders with transparent film and shows alpha as grey. Shading:
  Full and Fast render the same in v1. LUT sRGB (default) or Linear.
- **RP-Q6** Options defaults: Scene Preview, all four built light paths on,
  Automatic Geometry Updates on, Use Multiple Threads (cores − 1), Show
  Only Visible Items on. Final Render Quality = Full Resolution + every light
  path + render-level subdivision; below it, subdivision renders at the
  viewport level. Light paths off: Shadows → no light casts shadows;
  Global Illumination / Reflections / Refractions → that bounce kind 0.
  Options aren't saved between launches; Preview Settings are.
- **RP-Q7** Picture: letterboxed in the render frame's aspect (720 × 480 with
  a scene camera; the viewport's shape without one). Shift+wheel zooms in
  25/50/100/200/400 % steps, double-click fits again.
- **RP-Q8** Navigation: dragging in the picture (or on the Pan/Orbit/Zoom
  icons) moves a preview-only camera, starting from the chosen camera;
  the scene's camera item is not changed. Plain drag orbits, Shift pans,
  Ctrl zooms, wheel zooms; camera roll is not kept once you navigate.
  Choosing a camera in the popup resets it. Trackball Rotation offers Off
  only (viewports have no trackball yet).
- **RP-Q9** F9 while the Preview renders pauses the Preview until the final
  render ends, then resumes it; the Preview doesn't restart while a final
  render runs (it catches up afterwards).
- **RP-Q10** Not built in v1, shown greyed ("Not available yet"): the other
  Geometry modes, Render All Outputs, Displacements, Fur, Volumetrics,
  Motion Blur, Render Proxy, Load/Save Progressive Render, Save Layered
  Image, Update Under Mouse, Tool Activation, Render Animation, Heat Map,
  Bake Mode, layer overlay. Save Image writes PNG or JPEG; EXR needs the
  `image` crate's exr feature (a new dependency) and is left out.
  Right-click material pick is not built. The Preview's small controls
  (padlock, pan/orbit/zoom, maximise, cog, triangle) are drawn shapes, not
  icon artwork, until icons are made and approved.
- **RP-Q13** (provisional, 2026-12-01) Renderer: the Preview draws with the
  Render item's renderer when it's a kit's that runs live sessions (`live
  = true`: Storm and the other Hydra renderers), through one live session
  kept while the window is open; otherwise Cycles. No Preview-only
  renderer choice. Pause sends `pause` (a renderer that can pause keeps
  its samples); Status on Finished starts a new session. Cycles-only
  options and settings grey out ("Used by Cycles"). Unlit scenes get the
  Storm view's camera light. Film offset, panoramas and depth of field
  aren't sent to the live view yet; pictures are 8-bit sRGB.

## Inset and Shift tools (inset-shift, 2026-11-06), provisional

- **TA1-Q08 Shift.** The gap list says only "extrudes each selected
  polygon along its own normal" (Shift distance, default 0). Starting
  state: cube, polygons 0 and 1 selected (neighbours). Action: Shift 0.5.
  Built: each polygon moves 0.5 along its own normal on new points (no
  sharing between neighbours, like Inset rule 1), with a side quad per
  edge; caps keep their slots, tags and UVs; caps stay selected; nothing
  selected shifts every polygon; Shift 0 builds the degenerate quads as
  Inset 0 does. Unclear: whether neighbours share points (group extrude),
  the side-quad order and UVs, and what nothing selected does.
- **TA1-Q09 Inset/Shift interaction.** Built: Inset's handle and
  drag-anywhere act like Bevel's Inset square (right/out = bigger inner
  copy); Shift's handle points along the first selected polygon's normal
  and drag-anywhere up/down sets it. Distances are world metres (item
  scale divided out). Unclear: the reference's handles for both.

## Viewport header buttons (viewport-buttons, 2026-11-06), provisional

Built from the coordinator's summary of BEHAVIOR-VIEWPORT-BUTTONS v1 (the
spec file itself isn't in `specifications/`). Open questions, with the
reading built:

- **VB-Q1. Answered by Jason, 2026-11-06:** the Maximise button is always
  shown: orange whenever one view fills the frame (maximised in its group,
  or alone in its layout), white when the group shows all its views. In a
  lone view, the button (or Numpad 0 / Alt+0) builds a 2 x 2 quad: Top,
  Perspective / Front, Right. The view keeps all its state and takes the
  slot matching its type (Top, Front, Right; Perspective's slot for
  Perspective, free Orthographic, Camera and Bottom/Back/Left); the other
  three are new default views. After that it is an ordinary group.
  Provisional: the view keeps its world scale as it shrinks into its slot
  (as Maximise does), and the new views start unframed.
- **VB-Q2.** A plain click on Pan, Rotate or Zoom does nothing.
- **VB-Q3.** Every mouse button drags the same; modifiers are ignored.
- **VB-Q4.** Ortho views are not linked in Operandi: every view has its
  own camera and nothing ties Top/Front/Right together. Not built; waiting
  on Jason (v1.1).
- **VB-Q5.** Zoom Drag Axis defaults to Left to Right. Operandi already had
  this preference (preferences-2026-11-04 NAVIGATION, default Bottom to
  Top, unmeasured); the Zoom button uses the same setting, so the in-view
  drag-zoom (Ctrl+Alt drag) now also zooms in left to right by default.
  Research: is the default measured, and does the in-view drag-zoom follow
  the same preference?

Other readings marked provisional:

- Rotate shows in Perspective, the free Orthographic view (what orbiting an
  axis view turns into) and Camera view; the six axis views omit it.
  Operandi has no Light view yet.
- Spec v1.1: the Pan button moves the view the way you drag (the scene
  slides the other way) at 3x the pointer's travel (`PAN_BUTTON_RATE`,
  tuned by feel); Reverse Pan Widget Direction gives grab feel at the same
  rate. Rotate and Zoom keep the in-view rates. Zoom counts only
  horizontal movement with the default Left to Right.
- During a Pan/Rotate/Zoom drag the pointer is hidden and put back on the
  icon after every move (each move is read relative to the icon), so the
  drag never runs out of screen. There was no pointer-lock code to reuse;
  this uses window pointer warps. If macOS delays events after a warp the
  drag may feel sticky: check in the GUI pass (VB-T5).
- Spec v1.1: Maximise and Restore keep world scale. The projection scales
  with the view's height times its lens, so the view's lens takes the
  height change (perspective: a wider field of view, same eye). The lens
  now survives changing the view type; Frame All allows for it. Camera
  view keeps its camera's lens and is not rescaled.
- Revert to default resets the view's display settings (every popover row
  except View Type); the camera is left alone.
- Show Viewport Controls and Information off hides the corner buttons and
  the two lines of view information at the top left; the view type and
  Display menus, the axis badge and tool hints stay.
- Show Grid offers Always and Never only.
- Show Vertices and Show Verts are view-wide, so they sit under Active
  Meshes only.
- Gradient Top is a new theme colour (Preferences > Display > Colors).

Demoted to later (each needs a feature Operandi doesn't have yet): Camera
Item and Light Item lists (no per-view camera choice, no Light view);
Trackball Rotation (no trackball orbit) and Orbit Selected (no orbit about
the selection); Show Locators (no locator items); Show Selections, Show
Selection Normals, Show Selected Filling, Show Selected Outline (selection
is baked into each view's GPU geometry); Use Shader Tree (the views don't
draw from the shader tree); Wireframe Colour (the overlay colour is a theme
colour, not per group); Show Cages/Guides (no subdivision cage display).
Skipped per the brief: HUD, presets beyond Revert, viewport linking.

### Viewport Properties layout (LAYOUT-PROPERTIES-PANEL v1.2), provisional

Specs: specifications/viewport-buttons-2026-11-06/ (the behaviour file is a
summary relayed by the coordinator; the layout file is the v1.2 addendum).

- View Type also lists Orthographic (Operandi's free ortho view, which
  orbiting an axis view turns into), after Perspective. Camera shows only
  when the scene has a camera.
- Show UV Boundaries and Show Vertices are view-wide in Operandi, so they
  appear once, under Active Meshes > Shading, not again under Inactive.
- Show Grid offers Always and Never (Inactive Work Plane isn't built).
- In All Tabs the two Shading bars read "Shading (Active Meshes)" and
  "Shading (Inactive Meshes)" so they can be told apart.
- "Show Viewport Controls and Information" is wider than the control
  column at 420 px; it is cut short with "…" and the tooltip has it in full.
- One Tab ⏷ and All Tabs ⏷ list the tabs: picking one switches mode and
  shows (or scrolls to) that tab; clicking the name only switches mode.
- Folded sections save to viewport-properties.json (per user, all views).
- When the window is too short for the full tab names, the tab font
  shrinks (to 7 pt at least) so the strip fits.

Left out (needs a feature Operandi doesn't have): Light view type,
Orientation, Overlay Drawing, Selected Item Drawing, Camera Item, Light
Item, the Viewport Independence section, Trackball Rotation and Orbit
Selected (so no Mouse Control section), Show Locators, Show Work Plane,
Draw Faded Grid, Faded Grid Color Axes, Show Selections, Show Selection
Normals, Show Selected Filling, Show Selected Outline, Use Shader Tree, Use
Texture, Ambient Intensity, Ambient Color, Wireframe Color, Show Geometry
Boundaries, Edge Thickness, Show Cages, Show Guides. The popover's Show
Verts row is gone (Show Vertices = Always covers it); the Display menu
keeps its own Show Verts toggle.
- The popover's tab strip is Operandi's own vertical tabs (side_tabs.rs, as
  on the toolbox and Properties panel): white text on the chosen tab with
  the orange edge, the others dimmed, at the toolbox's size (Jason,
  2026-11-06). It runs the popover's full height, title rows included.- Floating header (Jason, 2026-11-06): the view header's buttons float
  over the top of the 3D view, each on a translucent backing (new colour
  Header Button Backing, drawn at 75 % opacity); no strip. Heights: the
  strip was 22 points and its corner buttons 18; the floating row is 19
  and its corner buttons 16. The top-left information text moved down 22
  points to clear it. Presses on a button stay the button's; presses in
  the gaps reach the view.- Header round 3 (Jason, 2026-11-06): Navigate, Frame All, Frame
  Selection and Split View left the header for a new View menu (with
  Maximise, Viewport Properties, Tear Off View, Close View and Navigation
  Help; Navigation Help shows the current mouse preset's gestures, which
  the old Navigate tooltip didn't follow). Buttons fill with the view's
  background colour at 92 % opacity (pure see-through was not tried: text
  over a light mesh needs the fill) with a 1-point edge (new colour Header
  Button Border; Header Button Backing is gone). Views have no tab bars:
  dragging a view's tab to rearrange or dock is gone, and Tear Off and
  Close View moved to the View menu; docking a torn-off window puts its
  view back as a split, not a tab.
- Show View Information (per view, gear > Drawing and Control): the two
  top-left lines; off by default. No toggle existed before (they followed
  Show Viewport Controls and Information only). A new field, so every
  saved view and preset loads with it off.

## Panel corner dot (panel-corner-dot, 2026-11-06), provisional

Built from the coordinator's summary of PANEL-DOT v1 (the spec file isn't in
`specifications/`); docs/PANEL_CORNER_DOT.md. Open questions, with the
reading built:

- **PANEL-Q01.** The Toolbox, Items and Properties are fixed side panels,
  not panes in the workspace layout, so they can't swap with or dock beside
  views. Their dots activate and outline; dragged outside every panel (or
  Detach) the panel floats at the release point; a floating one dropped on
  the main window docks back in its own side panel; Duplicate, Copy,
  Delete, Maximize and the splits are greyed for them. Moving them into the
  layout is a separate step.
- **PANEL-Q02.** Drag cursor: egui has no hollow-rectangle cursor, so the
  system closed hand (Copy cursor with Shift) is shown, with a small hollow
  rectangle drawn beside the pointer in the window the drag started in.
- **PANEL-Q03.** Shift+drag onto a view's centre zone does nothing (status:
  drop a copy on an edge); on an edge it docks a copy there.
- **PANEL-Q04.** Ctrl+drag: the copy goes on the side the drag went (right,
  left, below or above) and becomes the active view.
- **PANEL-Q05.** The dot menu's Maximize is greyed for a view alone in its
  group (View > Four Views still builds the quad from a lone view).
- **PANEL-Q06.** Detach is greyed for a view alone in a floating window (it
  has its own window already).
- **PANEL-Q07.** Duplicate docks the copy at the right of the panel's own
  window's layout; the original stays active. Copy and Detach open their
  window 30 points right of and below the panel's top-left.
- **PANEL-Q08.** Closing a floating view window discards its views; closing
  a floating side panel's window still docks the panel back (there would be
  no way to get the Toolbox back otherwise).
- **PANEL-Q09.** A floating window's saved position is where it opened;
  moving it by hand isn't saved.
- **PANEL-Q10.** A press inside a view makes the views active again; a press
  inside a side panel's body doesn't make it active (only its dot does).
- **PANEL-Q11.** Dropping a view on a side panel does nothing.
- **PANEL-Q12.** Dot drags across OS windows rely on the system sending the
  drag's pointer moves to the window it started in; to be checked on macOS
  (PD-07).

## Add Loop and Slide options (add-loop-slide, 2026-11-06), provisional

Tool audit Tier 1 items 1–2. The gap list gives option names and defaults
only; these readings are Operandi's own until measured.

- **TA1-Q01 Absolute Distance.** Starting state: G3, Add Loop armed,
  Absolute Distance on, Distance 1 = 0.2 m. Action: click edge 1–2. Built:
  every ring edge is cut 0.2 m from its end on the clicked edge's
  lower-numbered point's side (Offset from End: from the other side),
  clamped to 1 %..99 % of each edge; Position is ignored; dragging after
  the click sets Distance 1. Unclear: which end is "start" for a click,
  whether the distance is per edge or along the clicked edge only, and
  what a drag does.
- **TA1-Q02 Both Sides.** Built: a second loop at 1 − Position (with
  Absolute Distance: Distance 2 from the opposite end) in the same edit;
  one loop when the two coincide (consistent with AL-05). Where the two
  absolute distances would cross on a short edge, the second point stays
  just past the first. Unclear: the reference's handling of crossing
  distances and of Both Sides with Middle.
- **TA1-Q03 Preserve Curvature / Tension.** Built: each new point sits on
  a cubic Hermite curve along the crossed edge; each end tangent points
  along the edge that continues the run past that end (the one neighbour
  sharing no polygon with the edge), with the edge's length, times
  Tension; no such neighbour → the straight edge. Straight, even runs give
  the plain cut. Unclear: the reference's curve type and what Tension
  0 % / 200 % do. The same curve is used by Slide.
- **AL-Q01 Add Loop Keep Quads** (2026-12-02). Answered by spec v1.2
  (hands-on): a loop's stops are the same with Keep Quads on or off (a
  triangle becomes a quad, a pentagon a hexagon). Add Loop's ring never
  turns a corner, so Keep Quads changes nothing on Add Loop; built that
  way. Pole stops not measured.
- **AL-Q02 Add Loop Split / Cap Sections / Gap** (2026-12-02). Built:
  exactly Loop Slice's options (LS-33): Split leaves two separate loops,
  Gap opens that width centred on the loop, Cap Sections closes each side
  of a loop that runs all the way round; Cap Sections and Gap do nothing
  without Split (greyed). Both Sides and Absolute Distance place the loops
  as usual; with Split, two absolute distances that cross on a short edge
  are refused instead of hugging (TA1-Q02). Matches spec v1 AL2-02
  (measured on Loop Slice: Split doubles points, caps only on a ring that
  goes all the way round, Gap half each way). Both Sides confirmed by
  hands-on (v1.2); Offset from End still unmeasured (ALQ-2).

- **ER-Q01 Edge Relax on plain edges** (2026-12-02, spec add-loop-options
  v1.1 AL2-04). Built: a selection with no bevel strip relaxes each open
  chain p0..pn-1 (3+ edges): p0, p1, pn-2, pn-1 stay; p2..pn-3 go onto a
  cubic Hermite from p1 to pn-2 with unit end directions × chord length,
  each at its projection fraction along p1→pn-2; Offset slides p1/pn-2
  out along the end edges. Matches the spec's straight-end cases exactly
  and its symmetric zig-zag closely; the asymmetric cases (ERX2-A, B2)
  differ slightly: known differences until the rule is pinned down. Not built
  yet: Tension, Depth, Propagate, Add Point. Closed loops: see ER-Q02.
- **ER-Q02 Edge Relax on closed loops — approved deviation** (Jason,
  2026-12-02: "design a proper close loop tool"). The reference treats a
  loop as a chain with an arbitrary start and throws points across it;
  Operandi doesn't copy that. Built: every point is recomputed once,
  most-out-of-line first, from the two points on each side (leaving itself
  out): a Hermite between its neighbours whose ends follow the circles
  through the neighbouring points, sized to trace a circular arc, at its
  chord place. A point pushed off a round loop goes back exactly onto
  the circle; a clean round loop doesn't move; a square loop rounds off.
  Offset does nothing on a loop. Loops of three edges are refused.
- **TA1-Q04 Stop Negative Slide.** Answered for edges by ESS-01..04
  (2026-12-03): both signs slide; Percent is limited to ±100 %, Distance
  to the shortest rail across the selection. Vertex Slide (unmeasured)
  keeps the old reading: negative amounts do nothing, each point stops at
  its rail's end.
- **ESS-Q1 / ESS-Q2 Stop with falloff, Stop in Linear.** Not measured.
  Built (*provisional*): the limit applies to the typed amount, then the
  falloff weight; Linear takes the same limits.
- **TA1-Q05 Loop Slide.** ES-05 measured a Percent 1.5 edge slide passing
  the next loop with Loop Slide on (the default), so "on keeps the slide
  inside the rails" can't be right for edges. Built: Edge Slide's Loop
  Slide is shown fixed on (greyed); on Vertex Slide, on keeps Percent
  within ±100 % and off lets a point carry on past its edge's end along the
  edge's line. A Distance is never clamped by Loop Slide (FOM-Q03,
  2026-12-02). Unclear: what Loop Slide off does to an edge slide.
- **TA1-Q06 Slip UVs.** Built: slid points get UVs interpolated along the
  rail (polygons holding the rail) or extrapolated along the opposite edge
  (polygons on the other side), on every UV map, since Operandi has no
  active UV map. Unclear: which map the reference uses and what happens at
  UV seams.
- **TA1-Q07 Edge Slide Merge Vertices.** ES-04 says the reference refuses
  Merge off for a Radial edge slide and merges anyway; shown fixed on
  (greyed). Duplicate is greyed (not built).

## Drop Action (drop-action, 2026-11-06), provisional

Spec `specifications/drop-action-2026-11-06`. Built with the spec's picks
for DA-Q1..Q6 (saved choice; Place moves only; viewport only; every
selected item, Insert family the pressed one; Insert takes the
destination's old slot; Place and Align by the smallest turn of +Y).
Readings of my own, for Jason to confirm:

- **DA-Q7** Place / Place and Align ray-test the destination's cage
  polygons, not its subdivided surface, so on a smooth mesh the point can
  sit slightly off the drawn surface.
- **DA-Q8** When a solve would need shear (a non-uniformly scaled, rotated
  parent), Parent in Place, Match, Insert and Place refuse the whole drop
  with a status message, as Parent To, Keep Position already does.
- **DA-Q9** Pressing an unselected item selects it (as a click does); a
  press-release without movement (under 3 points) is an ordinary click
  and selects only that item, even inside a multi-item selection.
- **DA-Q10** Several sources with Place / Place and Align all land on the
  same surface point.
- **DA-Q11** If one source of a multi-item drop is refused (e.g. a loop),
  the whole drop is refused; the spec doesn't say whether the others
  should still apply.
- **DA-Q12** The dropdown has no icon yet (icons go through the generator
  and Jason's approval); its face is text with a ⏷.

## Weld drag (weld-drag, 2026-11-06), provisional

Spec WD-01..05 (drag a point onto another to weld). Start: Vertex mode,
Weld armed, a mesh with points in view.

- **WD-Q01.** Points hidden behind the surface can't be pressed or snapped
  to (the same visibility rule as point picking). Should snapping see
  through the surface, or follow the display mode?
- **WD-Q02.** Dragging onto a point that shares a polygon but not an edge
  (a quad's opposite corner) is refused as Join refuses it ("would fold a
  polygon onto itself; nothing changed"). Should it split the polygon
  instead?
- **WD-Q03.** Selection: a selected dragged point drops out of the selection
  after a merge; other selected points stay (renumbered). Edge and polygon
  selections are cleared when polygons change, as for every Vertex edit.
- **WD-Q04.** The drag is previewed as an overlay (the point and its edges
  follow the pointer; the target gets a ring); the scene changes only on
  release. Esc mid-drag cancels the drag and keeps Weld armed.
- **WD-Q05.** A press and release without moving does nothing (no undo
  step). A move-only release is labelled "Weld" in the undo history.
- **WD-Q06.** The press uses the existing point-pick radius (12 points);
  snapping uses 15. With several points inside 15, the nearest wins.

## Light properties Tier 1 (light-properties, 2026-11-06), provisional

Spec `specifications/light-properties-2026-11-06`. Built with the spec's
picks LPQ-06 (Set Temperature stores RGB only), LPQ-07 (Affect Diffuse /
Specular on/off; a loaded partial value counts as on, flagged in the panel
and the render status notes) and LPQ-08 (portals have no light material).
Readings of my own, for Jason to confirm:

- **LPROP-Q01 Kelvin colour.** Set Temperature uses a public black-body
  curve fit (Helland, from Charity's table), converted to linear RGB and
  scaled so the brightest channel is 1 (brightness stays with Intensity).
  6600 K comes out white; the reference's white point and scaling unknown.
- **LPROP-Q02 Default for Select and Lock.** Read as "selectable" and
  "unlocked"; nothing inherited from parents.
- **LPROP-Q03 Visible Yes vs the eye.** Yes overrides Show Cameras / Show
  Lights, but the Items-list eye still hides the item (and the eye still
  drives Render Default, LP-10).
- **LPROP-Q04 Select No.** Only Item-mode clicks in 3D views ignore the
  item (a click on it picks nothing; it doesn't pick through to the item
  behind). Component modes on the active mesh still pick.
- **LPROP-Q05 Visible to Reflection / Refraction in Cycles.** Cycles can't
  separate the two: either one turns the light's multiple importance
  sampling on, so every bounced ray can hit its shape. With both off (the
  default), highlights still come from direct sampling, as before.
- **LPROP-Q06 Portal.** Points into the room along its −Z (arrow in the
  viewport). Environment Only is stored and shown but renders the same on or
  off (Cycles portals only gather world light). The render adds Cycles'
  world background light whenever a portal exists. No Targeting rows (not
  built for any light yet) and no Samples row.
- **LPROP-Q07 What Lock refuses.** Typed Item Transform fields (greyed),
  Move/Rotate/Scale/Transform drags (no handles, drags change nothing),
  Camera view navigation of a locked camera, Backdrop Auto Fit / Size and
  Drop Action moves. Parenting from the Items list (keeping the world
  position) is still allowed. Of the display rows only Visible exists to
  lock (Pivot, Center, Size not built).
- **LPROP-Q08 Multi-light edits (LP-51).** A light row edited with several
  lights selected applies to every selected light, including kinds that
  don't show that row (the value is kept, unused, as on a kind change).
- **LPROP-Q09 Label look.** Drawn 6 points up-right of the item's centre
  plus Label Offset (points, +Y up), 12 pt, locator colour (selection
  colour when selected); hidden when the item isn't drawn.

### Light properties Tier 2 (light-properties-t2, 2026-11-06), provisional

Built with the spec's picks LPQ-02 (cylinder tube: answered 2026-12-11,
along local Z, centred on the item, ends dark; was local X), LPQ-03 (Physical Sun rows grey while it's off) and LPQ-04 (our own
city list, default San Francisco 37.53° N, 122.30° W, UTC−8). Light
Linking (LP-30..32) is **not built**: Operandi has no item groups yet
(LPQ-05), and inventing them is out of scope.

- **LPROP-Q10 Targeting maths.** The aimed item points −Z at the target's
  centre with +Y as near world up as possible, then Roll about the aim. It
  keeps its own Scale; a parent's scale or shear doesn't reach it. Aiming
  straight up or down uses world −Z as the up reference.
- **LPROP-Q11 Targeting limits.** Set Target refuses the item itself and
  anything under it. Targets aiming at each other stop after 8 lookups.
  Lock refuses target edits. A targeted camera's Camera-view navigation
  moves it, but the aim wins, so the view turns back to the target. Time
  Offset is parked (no animation); Set Focus Distance isn't shown on lights.
- **LPROP-Q12 Physical Sun strength.** Below the horizon the light is left
  out of renders. None = absolute clear-sky sunlight (Kasten–Young air mass,
  Meinel transmittance, about 1000 W/m² overhead); Clamp = that curve
  relative to the sun overhead × Radiant Exitance; Replace = Radiant
  Exitance. Haze 3 is the clear sky; higher thickens the air (less, never
  warmer, light: colour isn't changed).
- **LPROP-Q13 Physical Sun rows.** Time is decimal hours (with an hh:mm
  read-out); Day is a month dropdown plus Day of Month. When Physical Sun
  and a target are both on, the sun wins.
- **LPROP-Q14 Location.** Our list of 12 cities; picking one fills Latitude,
  Longitude and Time Zone (one undo step). Numbers that match no city show
  "(custom)".
- **LPROP-Q15 EULUMDAT.** .ldt files aren't read (Cycles reads IES only);
  Browse... lists .ies.
- **LPROP-Q16 Photometric mapping.** Loading a file sets Radiant Intensity
  = the file's peak candela ÷ 177.83 lm/W (the D65 efficacy Cycles itself
  uses) and Width/Height = the file's opening width/length. In Cycles the
  strength is Intensity ÷ that, times the file's own shape, so a just-loaded
  light renders exactly the file. A Cone Angle under 180° renders as a spot
  (Cycles spots stop at 180°); 180°–360° as an unlimited point light. The
  size softens it as a sphere of half the larger side. The file is read
  when rendering; one that can't be read renders as a plain point light,
  with a status note.
- **LPROP-Q17 Cylinder in Cycles.** Cycles has no cylinder lamp: it renders
  as a hidden glowing open tube (32 sides) with the light's radiance, and
  casts no shadow itself. Visible to Camera applies; Visible to Reflection
  follows Affect Specular (Cycles can't separate them on a surface),
  refraction always sees it. Falloff is ignored as for every light. No
  viewport handles yet; Radius and Length sit in the Move/Rotate/Transform
  tool panel.
- **LPROP-Q18 Mesh light.** Any mesh light that renders hides its
  prototype from the render (it's still drawn in the viewport); the
  prototype's own materials are replaced by the glow. Use Prototype
  Transform off places the prototype's shape by the light's transform. The
  prototype renders at its render subdivision level.

### Light properties Tier 3, lights (light-properties-t3, 2026-11-06), provisional

- **LPROP-Q19 Volumetric beam shape and density.** The beam is a closed
  volume: a cylinder down a directional light's −Z (Radius × Height), a cone
  from a spot (Base, widening by the Cone Angle, over Height), a sphere
  round a point or photometric light (Sphere Radius). Density 100 % = 1 per
  metre in Cycles' volume scatter; Light Attenuation fades it by (1 −
  Attenuation) per metre from the light. Every light in the scene lights the
  beam, not only its own. Samples (LP-41) has no Cycles meaning and isn't
  shown.
- **LPROP-Q20 Light Shift.** Stored and shown, not rendered (Cycles' volume
  scatter has one colour; a distance tint would need a colour ramp we can't
  check against the reference).
- **LPROP-Q21 Importance.** Cycles has no per-light importance: stored,
  shown, saved, not rendered. A Dome light keeps it stored but has no row.
- **LPROP-Q22 Affect Subsurface.** Cycles lights have no subsurface ray
  switch (subsurface uses diffuse rays): stored, shown, saved, not rendered.
- **LPROP-Q23 Physical Sun Gamma.** Stored, shown, saved, not rendered:
  without the daylight sky (the environment spec's job) there's nothing it
  can honestly change.
- **LPROP-Q24 LPE Label passes.** Each label is a Cycles light group: the
  render saves one extra PNG per label beside the picture ("Render 3
  (Key).png"); the render window still shows the full picture only. Dome
  lights are part of the world, not a group.
- **LPROP-Q25 Light material.** Enable off = no light; Opacity scales the
  light (one material, LM-04); Blend Mode is stored and shown but changes
  nothing (nothing under the material). Image layers (gobos) blend over
  white with their own Blend Mode and Opacity (new layers: Multiply, 100 %)
  and render on spot lights only, projected through the cone and clipped
  outside it; other kinds keep the layers but render without them.
- **LPROP-Q26 Dome light.** An even world light of colour × Radiance
  added to the world for every ray except camera rays (so it lights without
  showing in the background). Shadow Type None can't apply to world light in
  Cycles (shadows stay on); its hidden 10 m radius isn't used.
- **LPROP-Q27 Store Location.** Places are saved in the user's
  sun-locations.json (not an undo step); a name already stored is replaced.
  They're picked from a "Stored Location" row under Location.

### Shared item tabs Tier 3 (light-properties-t3, 2026-11-06), provisional

- **LPROP-Q28 Pivot / Center.** Default reads as No (no marker); Yes draws a
  ring (Pivot) or a cross (Center) at the item's origin. Operandi items have
  no separate pivot point yet, so both mark the origin. Lock refuses them.
- **LPROP-Q29 Draw Options on meshes.** Enable, Wireframe and Wireframe
  Color recolour camera and light glyphs now. Meshes keep the view's wire
  colour: a per-item wire colour needs the GPU wire shader to take one per
  item (not built). Background Light / Dark use the view's light and dark
  line colours.
- **LPROP-Q29, #954 Fill scope (provisional).** On a Locator or Group Locator,
  set Shape to Custom, turn Solid on and choose a Fill mode in Display >
  Draw Options. Fill colours the lit faces and selection uses the selection
  accent. CP-D07 leaves mesh fill unspecified. Should the same rows also
  override shaded mesh faces, and in which viewport shading modes?
- **LPROP-Q30 Dimensions.** v1 rows only: Visibility (Off / On / Selected),
  Opacity, Show X/Y/Z. The readout is the world bounding box's size per
  axis, as dashed edges with their lengths. Min/max warning sizes and
  link/chain children are not built.
- **LPROP-Q31 Notes.** Title plus nine lines; drawn next to the item while
  it's selected. Trailing empty lines are dropped.
- **LPROP-Q32 Redirect.** One step only (a redirect's own redirect isn't
  followed); a missing target is ignored. Applies to Item-mode clicks.
- **LPROP-Q33 Pick Walk defaults.** Up = parent, Down = first child, Left /
  Right = previous / next item with the same parent in Items-list order; a
  Pick Walk item overrides. The arrow keys walk only in Item mode with no
  tool active (they keep Select More/Less etc. in component modes).
- **LPROP-Q34 Tooltip.** Shown next to the pointer while hovering the item
  in a 3D view, in Item mode.
- **LPROP-Q35 Per-item Drop Action.** The destination's Destination action
  wins, then the source's Source action, then the top bar; with either set,
  a drag starts even when the top bar says (none). Assembly is stored only
  (there are no presets to drop yet).
- **LPROP-Q36 User Channels.** v1 types Float, Distance, Angle,
  Percentage, Integer, Boolean, String, Divider (scalars only, no vector
  modes); Channel Name unique per item (letters, digits, spaces, _);
  numbers clamp to the limits, Integers round; Divider is a heading row.
  Stored and saved; nothing links them. No Edit User Channel rename yet.
  (Superseded 2026-12-11 by CHL-70: one store with the rig's user
  channels, which key and link.)
- **LPROP-Q37 Tags.** Built-in Comment (multi-line) plus custom types
  typed in Add Tags; one tag per type; no tag-definition preferences.

## Item groups and Light Linking (item-groups, 2026-11-06), provisional

No behaviour spec for groups exists yet (Jason decided to build a small
generic version). Light Linking follows LP-30..32 with the picks LPQ-03
(Item Group and Mode greyed while Control is off) and LPQ-05 (default
none). Every choice below is ours, to be checked against a future spec:

- **GRP-Q01 What a group is.** A named, ordered list of items of any kind;
  an item may be in several groups; groups hold no transform or display
  settings and aren't items (they don't appear in the Items list).
- **GRP-Q02 Names.** Unique per scene; a new group is "Group", then
  "Group (2)"…; renaming to a taken name gets the next free suffix.
  Names are trimmed, 1–256 bytes.
- **GRP-Q03 Deleting.** Deleting an item takes it out of every group (one
  undo step with the delete); deleting a group never deletes its items; a
  light pointing at a deleted group behaves as if it had none.
- **GRP-Q04 Selecting.** Clicking a group in the Groups tab selects its
  existing members (first one primary), like clicking items: no undo step.
  Clicking a member row selects that item.
- **GRP-Q05 Where.** A Groups tab beside Scenes and Shading in the Items
  panel (New Group, Delete Group, Add Selected, Remove Selected, rows with
  a member count, ▸ to expand, double-click to rename) and Item > New Group
  from Selection. No drag-and-drop into groups yet.
- **GRP-Q06 Light Linking in Cycles.** Each linked light becomes a Cycles
  light-set rule; items get the receiver set of the rules that leave them
  out. Shadows follow the same sets (shadow linking): an item a light
  doesn't light also doesn't cast that light's shadow. Cycles allows 64
  sets; scenes with more distinct combinations share set 0 for the rest.
- **GRP-Q07 Empty cases.** Include with no group or an empty group lights
  nothing; Exclude with no group lights everything (as the brief asked).
- **GRP-Q08 Native version 18** for groups and Light Linking (17 at first; renumbered at merge because the Material Shading Model took 17).

## Preferences v2 Tier 1 (specifications/preferences-2026-11-06), provisional

Every default the spec leaves as "—" is marked provisional where it is
defined; most keep Operandi's behaviour so far. Readings to confirm:

- **PREF-Q6 Allow Modifier Chording, Invert Drag Scrolling: left out.**
  Operandi's input map binds keys only, so there are no mouse-button
  chords for modifiers to join; its lists scroll by wheel or trackpad
  (both covered by Invert Mouse Wheel Scrolling), and egui's drag-to-scroll
  (touch screens) has no hook to reverse. What do these change in the
  reference on a Mac with a mouse and trackpad?
- **PREF-Q7 Per-view Trackball Rotation.** The view's own choice sits in
  Viewport Properties > General Visibility as Use Preference / On / Off.
  Where does the reference keep it? Camera view keeps two-axis orbit (a
  render camera has no roll). Trackball speed: Mouse multiplier only until
  Input Device exists.
- **PREF-Q8 Flatness of Perspective curve.** 60 % keeps Operandi's lens;
  every 40 points doubles or halves it (0 % ≈ 115° view, 100 % ≈ 31°).
  Lens and distance change together so the target keeps its size. The
  reference's mapping isn't known.
- **PREF-Q9 Default Scene.** Only Operandi scene files are used (an LXO
  needs the background import); a file that won't load is skipped with a
  status line. Does the reference's Default Scene also apply when opening
  the app with a file?
- **PREF-Q10 Numeric Enter as Tab** uses macOS's keypad Enter key code
  (egui reports both Enter keys alike); other platforms have no keypad
  detection yet.
- **PREF-Q11 Point Selection Priority** is a distance in points: a point
  wins over an edge up to this much nearer. Default 12 (the hit size), so
  Tweak keeps preferring points as before. Type and range unmeasured
  (SEL-P-Q2).
- **PREF-Q12 Mouse Regions Trigger Selections.** A right-click without
  movement on a point, edge or polygon switches to its mode and selects
  just it (one undo step for the mode, one for the pick). Off, the click
  still opens the selection menu. Does the reference also select it?
- **PREF-Q13 X-ray transparency.** Transparency: Selection (labelled Hidden
  Selection Opacity since 2026-11-29, same saved key) is the hidden
  selection's opacity, 50 % by default (#69, 2026-11-28; it was 0 %, hidden,
  which read as missing); drawn on the
  graphics card for selected points, edges and polygon wire. Handles: the
  hidden handle's opacity, 100 % (today: always drawn) by default; judged
  at each handle's middle, not while a drag changes the scene. Which way
  does the reference's percentage run, and what are its defaults?
- **PREF-Q14 Handle points.** Large Points are the square handle ends
  (9 px), Small Points the falloff handles (12 px, hit 16 px), Handle
  Scale: Small applies to falloff handles, Plane Handle Ratio to the
  view-plane (free move) square, Unselected Tool Handles to falloff
  handles. Rotation Snap Angle 15°, with Ctrl held as the Rotate handle
  drag begins.
- **PREF-Q15 Item Drawing size** scales camera and light glyphs (not an
  Area light's real size). The current scene's value is saved in the
  scene; it is not an undo step.
- **PREF-Q16 Grid increments.** The reference's Plane and Grid Increments
  choices aren't listed (GRD-Q1); Operandi offers 1-2-5 (as before), 1-5,
  powers of 10 and powers of 2.
- **PREF-Q17 Use OS Color Picker** switches the light colour, shading and
  Preferences colour swatches. Set Material keeps the macOS picker it
  already had (its spec says so), whatever this preference says.
- **PREF-Q18 Reset "In the Future…" Messages** is left out: Operandi has
  no dialog the user can hide (the crash prompt's "Don't ask for this one"
  is per crash). Reset Preferences keeps the input map, saved colour
  schemes and viewport presets.
- **PREF-Q19 Default Material** tags new primitives' polygons (and Pen
  and the create tools that add geometry); other new polygons (extrude,
  bevel) take their neighbours' tags as before.

### Preferences v2 Tier 2, provisional

- **PREF-Q20 Copy and Paste defaults.** The spec reads the reference's
  default as "old selection kept, pasted geometry unselected"; Operandi's
  Paste so far clears the old selection and selects what it pasted, so
  Select Pasted and Deselect before Pasting start on. Which should win?
- **PREF-Q21 Max GL Polygon Count** asks after a recorded step takes the
  drawn count over the cap (default 5,000,000; 0 = off): Keep or Undo.
  Bounding Box Threshold draws the chosen items as boxes only while the
  view is navigated and the scene is over that cap (GPU path).
  **Answered (Jason, 2026-11-13): triangles.** The cap counts the same
  number as the "GL: n" overlay line: triangles drawn for visible items
  after subdivision (cached GPU fill, else counted from the polygon list
  by subdivision kind, never from the smooth-shading flag). The dialog
  says "The views now draw N triangles…"; the preference keeps its name
  and saved key (`max_gl_polygons`).
  **Superseded (Jason, 2026-11-20): a deliberate departure from the
  reference.** No fixed cap and no question. Operandi watches the graphics
  card's own memory (Metal's working-set budget on macOS; other platforms
  report none yet) and, near the budget, draws the heaviest items as box
  stand-ins and releases their geometry, with a note in the view; they
  come back when there is room. Bounding Box Threshold now applies near
  that budget. Old `max_gl_polygons` values still load and are dropped on
  save (`gpu_memory.rs`).
- **PREF-Q22 Icon and popup scales.** Default Form Icon Size scales the
  toolbox (Small 0.8×, Large 1.25×). Popup Transparency applies to menus,
  popups and the Viewport Properties popover; dialogs stay opaque.
  Popover Dismissal applies to Viewport Properties (Operandi's one
  popover).
- **PREF-Q23 Defer Smoothing During Interaction** shades every polygon flat
  while a tool drag runs, and smooth again on the mouse-up.
- **PREF-Q24 Coordinate Rounding** applies to points picked on the work
  plane by the creation tools, Pen, Tweak's plane drags and the numeric
  drags; Normal ≈ a step every 3 points, Fine every point, both from the
  grid increment series.
- **PREF-Q25 Up Axis** turns orbit, Top/Front/Right, the ground grid and
  OBJ/STL/glTF/GEO import and export (files are Y-up). Primitives keep
  their default axes, and saved scenes don't record the up axis.
- **PREF-Q26 Input Device.** Mouse puts the pointer back during header
  button drags (so they never hit the screen edge); Tablet and Hybrid let
  it stop at the edge and use the tablet trackball speed. Operandi's tool
  drags never warp the pointer, so Hybrid acts like Tablet.
- **PREF-Q27 File I/O.** OBJ writes a .mtl (colour only) by default as the
  spec says; STL's ASCII choice stays in File > Export; glTF tangents are
  averaged per vertex (not MikkTSpace); JPEG sub-sampling isn't offered.
## Deform presets, Push, Smooth (deform-presets, 2026-11-06), provisional

Spec `specifications/deform-presets-2026-11-06`. TW-Q1 answered (Twist
turns by weight × Angle; Swirl does the same). Starting values from its
STARTING-VALUES.md. Readings of my own, for Jason to confirm:

- **DF-Q3 Fit on activation.** The spec fits the falloff on the first click,
  with a Linear line running across the pointer's screen direction. Built:
  fitted when the button is pressed, to the selection's box (whole mesh with
  nothing selected); Linear along the box's longest axis with Start (full
  effect) at its high end, Radial centred on the box at half its size. Fit to
  Selection in Tool Properties refits. Pointer-based fitting and right-drag
  to redraw the falloff are not built.
- **DF-Q4 Item mode.** Presets, Push and Smooth refuse Item mode with a
  message instead of switching modes.
- **DF-Q5 Smooth starts applied.** Smooth works as soon as it starts, at
  Strength 1; fields and the drag rework that one result from the start.
  A left/right drag changes Strength by 1 per 200 px. Strength above 1 is
  split into more passes of at most 1 (SM-Q1 open). Preserve Volume is a
  Taubin inflate step after each pass (SM-Q1). Lock Sharp Edges compares
  the angle between the two polygons' normals with Sharp Angle.
- **DF-Q6 Push drag.** Up pushes out, down pulls in, at the move arrow's
  scale. Selected normals outside Polygon mode behave like Averaged. Points
  with no polygon don't move.
- **DF-Q7 Redo after Undo-closes.** Undo past a preset's start closes it and
  gives back the falloff; Redo reopens the plain transform, not the preset.
- **DF-Q8 Layout (corrected 2026-11-06, DEFORM-LAYOUT-CORRECTION).** The
  full 18-button panel is shown with unbuilt tools greyed out ("Not built
  yet"); Soft Drag, Smooth, Soft Selection Move and Bulge are flyouts. Built
  here: a flyout opens on a 0.35 s hold or a right-click (the right-click is
  Operandi's addition); the face remembers the last pick for the session
  only (not saved between launches). Every Deform button uses a placeholder
  icon until artwork exists. Tweak is renamed Element Move (Jason,
  2026-11-06): label, input action and command ID `ElementMove`
  (`tool.set ElementMove on`); `tweak` stays as a deprecated alias and a
  saved "Tweak" key binding carries over.

## Slice tools Tier 1A (slice-tools, 2026-11-06), provisional

Spec: specifications/toolbox-panels-2026-11-06 (EDIT.md "Slice section",
STARTING-VALUES-1A-1B.md 1A). Starting values are built as listed there.
Start: a mesh, the Edit tab, one of Loop Slice (Alt+C), Edge Slice (G),
Polygon Slice (Shift+C).

- **SL-Q01 (LS-Q1).** Loop Slice first activation: with a selected edge (Edge
  mode) or two neighbouring selected polygons (Polygon mode) the slice shows
  at once at 50 % (part of the activation step); with no ring it waits, and
  a click on an edge picks that ring (Shift+click adds another ring). What
  does the reference do with nothing selected?
- **SL-Q02.** Changing Count re-spaces the slices evenly, also in Free mode;
  bar Add/Remove keep the other slices where they are. Symmetry mirrors the
  dragged slice's partner; an odd middle slice stays at 50 %.
- **SL-Q03.** Slice N-gon on continues the ring through even-sided n-gons
  (to the opposite side); odd-sided ones end it like triangles (they take
  the points, uncut).
- **SL-Q04.** Keep Quads: built 2026-11-16 (branch loop-slice-options) as
  LS-B04 below. Still open: which edges the reference adds where the ring
  ends on a selected triangle or n-gon.
- **SL-Q05.** *Mostly answered* by spec section 7 (2026-11-16); Split,
  Cap Sections, Gap and the profile options are built (LS-B05..LS-B08).
- **SL-Q06.** Select New Polygon: Edge mode selects the new loop edges,
  Polygon mode the cut polygons' pieces, Vertex mode changes nothing. Bar
  end dots: the right one sets Length, the left one moves the bar's start
  (its right end stays); either also sets Slider Y.
- **SL-Q07 (ES-Q1).** Edge Slice: a path starts on an edge; an inside point
  (Inside Polygons) joins the cut once the path leaves its polygon through
  an edge, and changes nothing before that. A click on an edge of a polygon
  that isn't next to the last point is refused. Non-quads are cut the same
  way. One path per session: after closing, clicks are refused until Drop.
- **SL-Q08.** Edge Slice Offset (cuts into a polygon's interior) isn't built
  (greyed at 0).
- **SL-Q09.** Edge Slice Multi Slice cuts along the straight line (#1214, note
  1214): a far click gets a point on every edge the line crosses, walked
  polygon to polygon. Provisional: the line is straight ON SCREEN and the
  points sit where it meets each edge (O1, O2); a line through a corner is
  not special-cased (O3); no preview of the middle points (O4); Shift+click
  to start a separate chain is not built (one chain per cut); the walk
  stops with a status if the line leaves the mesh (a sphere's far side).
  Always Raycast off lets wireframe views pick edges behind the surface.
  Snap Value also keeps a point one step off the edge ends. A Ctrl or Split
  at Middle point stays at the middle while dragged.
- **SL-Q10.** Answered 2026-12-18 by measurement (SPEC-20261218T170154,
  PSN-05/05b/07): Angle Snap acts only with global snapping on, within
  Angle / 4 of a multiple, keeping the length; a snapped point wins; Ctrl
  holds the end on the nearer work-plane axis line, snapping on or off.
- **SL-Q11.** Polygon Slice middle-click repeat: the new cut starts at the
  pointer with the current cut's length and direction (not centred there).
  A plain drag away from the current line draws it again; Shift+drag adds a
  cut. End handles grab within 8 points, the line within 6.
- **PS-Q1.** Infinite off: a polygon is cut where its crossing with the plane
  overlaps the drawn line's extent along the line (a 3D reading; it matches
  the on-screen segment in a view along the work plane's normal).
- **SL-Q12 (PS-Q2).** Polygon Slice Split: each piece's side is its centre's
  side of the plane; points on the cut are copied for the positive side.
  Gap moves each side's cut points away from the plane along their side
  edge; Offset Side Center splits the Gap, Above puts it all on the
  normal's side, Below on the other (labels provisional). Cap Sections caps
  every closed loop of new edges on each side; copied points have no point
  map records.
- **SL-Q13.** Polygon Slice Start/End fields edit the current cut; before the
  first cut they show the starting line and typing a value makes that cut.
  Fast Slice draws the line during a drag and cuts on release.
- **SL-Q14.** Two Loop Slice rings that cross inside one polygon are refused
  ("Slices can't cross inside one polygon").
- **SL-Q15.** The Edit tab sits between Select and Vertex (there is no
  Duplicate tab yet). Its buttons are text rows until their icons are
  generated and approved. New theme colours: Slice Bar and Line, Slice
  Points, Slice Closing Point (Highlights).
- **SL-Q16 (forum report; Jason's hands-on check 2026-11-25).** Edge Slice
  may start inside a polygon (Inside Polygons on) and end or close on an
  edge, a point or the first point. A loose end left inside a polygon is
  never kept as a hanging chain: on an open path each loose end runs on to
  its polygon's nearest corner (as the reference's preview does); when both
  ends would meet the same corner, that stretch isn't cut. Closed, the loop
  runs back through the leading inside points. A loop closed wholly inside
  one polygon becomes a polygon of its own, and the rest is joined to it
  by two links from the loop points nearest two different corners (no
  holes, as PS-13's builder note). Replaces SL-Q07's "a path starts on an
  edge".
- **SL-Q17 (forum report, 2026-11-25).** A click within 8 pt of an existing
  point puts the cut through that point (it wins over the edges meeting
  there); a path can end or close on a point. Two points on one edge (or
  a point and an edge point on the edge it ends) make no cut. Does the
  reference snap to points, and from how far?
- **SL-Q18 (Jason 2026-11-25, Operandi's own option).** Edge Slice **Add
  Support Edges** (off): every polygon holding a new cut point with more
  than four sides is split into quads (one triangle for an odd count) by
  edges between existing corners; no point is added. Plan: fewest pieces,
  squarest corners, convex pieces, new edges inside the polygon, cheaper
  from a new point, never doubling an existing edge. Polygons over 32
  sides are left as they are.

## Items list header (item-list-header, 2026-11-06)

Decided 2026-11-06 (settled defaults, not provisional):

- **IL-Q1 Find field.** The top row of the Add Item menu is a find field:
  typing lists every entry whose name contains the text (any case); Enter
  makes the first one Operandi can make.
- **IL-Q2 Add Item label.** The label opens the same menu as the ▾ arrow.
  The item browser is later work.
- **IL-Q3 Unsupported entries.** Shown disabled with the tooltip "Not yet
  in Operandi". Categories with nothing enabled are hidden unless "Show
  unsupported" (bottom of the menu, off by default, remembered) is ticked.
  Today only Lights has enabled entries (all nine kinds). Replaced by
  IL-Q4 (2026-11-23).
- **IL-Q4 Only what Operandi makes (Jason, 2026-11-23; deliberate
  departure from IL-02).** Add Item lists only the types Operandi can
  make: Backdrop Item, Camera, Mesh, Lights (nine kinds) and Locators
  (Group Locator). IL-02's other entries and the categories left empty
  (Deformers, Dynamics, Falloffs, Forces, Particles, Procedural, Volumes,
  Other) are gone, and so is Show unsupported. An entry returns when
  Operandi can make its type.
- **IL-Q5 Instancer in Add Item (issue #134, 2026-11-29, provisional).**
  Particles returns with one entry, Instancer (key `replicator`): an
  empty Replicator at the origin, no Point Source or Prototype ("(none)"
  in Properties) until picked, undo step "New Instancer". Is Particles the
  right category, and should a selected mesh become its Prototype?

Provisional:

- **IL-CMD Script command names and arguments.** The spec gives none.
  Following `<domain>.<verb>`: `item.add <type>` with types `mesh`,
  `camera`, `backdrop`, `light.<kind>` (all nine kinds), and
  `item.pattern <select|unselect|hide> [pattern]` (MCP: `type`; `action`,
  `pattern`, `limit_to_children`). The list filters are view state and
  have no command. Which names and arguments should these have?
- **IL-P1 Placement with a selected item that has children.** The new item
  goes after the selected item in its parent's list, so it's drawn below
  the selected item's children.
- **IL-P2 Pattern with no match.** Select / Unselect / Hide refuse with a
  status message and no undo step; Unselect with no selected match does the
  same. Select with matches makes the first match (list order) active.
- **IL-P3 Absent features.** Groups (tick and Group action), By Color,
  Color, Has Notes and the Search-notes toggle are shown disabled. Item
  groups and notes arrived on main while this was built (merge 2026-11-06)
  but aren't wired into the Items list yet; groups aren't items, so they
  get no type tick. All nine light kinds are in Add Item.
- **IL-P4 Sorting.** Sort by Name is case-insensitive; with Sort by Type
  too, types come first (Backdrops, Cameras, Lights, Meshes), names within.
  Flatten sorts the whole flat list.
- **IL-P5 Text Flat without Flatten.** Matches show at the base level with
  no nesting dots (dots are Flatten's).
- **IL-P6 Header toggles.** Text labels "Sel", "Notes", "Text" until the
  icon generator has recipes for them.

## Pie menus, stage 1 (pie-menus, 2026-11-07), provisional

- **PM-Q1 Ctrl+Space on macOS.** Ctrl+Space is the factory chord (real
  Control, not Cmd). macOS uses Ctrl+Space to switch input sources when
  more than one is enabled, and then Operandi never sees the key. Ctrl+1 /
  Ctrl+2 are macOS "Switch to Desktop 1/2" shortcuts when those are turned
  on (off by default). Keep these chords, or pick others for macOS?
- **PM-Q2 Plain Space.** Space alone stays reserved (mode cycle / Drop), so
  only Space with a modifier can be bound. The input map's "Space is
  reserved" rule was relaxed to plain Space only.
- **PM-Q3 Viewport toggle mapping.** Lights, Cameras, Grid and Vertices map
  to the view's Show Lights, Show Cameras, Show Grid and Show Verts.
  "Wireframe overlay" flips the active meshes' overlay between None and
  Uniform. "Background shading" flips the view background between None and
  Gradient. Texture locators and Locators are blank (no such items). Are
  the two readings right?
- **PM-Q4 Which view.** View direction, shading and toggle entries act on
  the active view, like the existing Top View / Shaded View shortcuts, not
  necessarily the view under the pointer.
- **PM-Q5 View entries set, not toggle.** The pie's Top/Front/Right set
  that view. The existing Top View / Front View / Right View shortcuts
  flip to the opposite view when already there; the pie uses new
  "View Top" … "View Camera" commands instead. Camera is disabled when the
  scene has no camera.
- **PM-Q6 Disabled entries.** An entry is disabled where its shortcut
  would not run (`input::available`, as the Cmd-click modeling menu does):
  e.g. Bevel outside Polygon mode, Extrude in Edge/Vertex mode. Falloffs
  are disabled while a tool without falloff support is live; action
  centres while the context can't be validated. A disabled slot still
  highlights (greyed) so the user sees why releasing does nothing.
- **PM-Q7 Blank slots.** Falloffs: Cylinder, Airbrush, Screen, Element,
  Vertex map. Action centres: Pivot (VAC-Q04). Modeling: Edge knife, Soft
  drag (Edge Slice and Soft Move exist but aren't the same tools). Toggles:
  Texture locators, Locators. Shading: none blank.
- **PM-Q8 Clicks.** A click runs the slot whose label it hits, or the
  highlighted wedge within about 236 px of the centre; a click on an empty
  or disabled slot, in the dead zone or farther out closes with nothing.
  Release picks by direction at any distance. Any other mouse button
  closes. Losing window focus closes.
- **PM-Q9 Not while dragging.** A pie key does nothing while a mouse
  button is held (mid-drag), so a pie can't run a tool in the middle of
  another drag.
- **PM-Q10 Icons.** Entries show labels only; icons are optional and not
  drawn yet.
- **PM-Q11 Choice marks.** Falloff entries also show which falloff is
  active (the spec lists view, shading, selection mode and action centre).
- **PM-Q12 Letting go of a chord (2026-11-15).** Hold, point, release
  runs a slot with no click (Jason). Letting go of the chord's modifier
  first (Ctrl before Space) counts as letting go, as does the key no
  longer being down when its key-up never arrives. A press, move and
  release batched into one frame still runs the slot.
- **PM-Q13 Tight layout (Jason, 2026-11-15: "a lot tighter").** Buttons
  of 120×36 px in five rows 46 px apart (10 px gaps), sides level with
  the centre dot, diagonals tucked between; about 400×220 px in all.
  Longer labels widen their button outward. The pointer over a button
  picks it even where a diagonal's corner reaches into a side's wedge.
  The greyed-entry reason shows under the whole pie.
- **PM-Q14 Pies as forms (pie engine, 2026-11-27).** A pie is a form
  with style `pie` (UIC-308); its first eight controls are the slots,
  clockwise from the top, and an empty slot is a `space` control. Shipped
  pies keep icon mode Text (labels only, as before); a New Pie starts with
  eight empty slots and Both. The Layouts pie stays generated (its slots
  are the layouts), opened through the same engine, and can't be exported
  or used as a sub-pie.
- **PM-Q15 Sub-pie gesture.** Picking a sub-pie slot (releasing the key
  over it, or clicking it) opens the sub-pie in place at the same centre
  instead of closing (UIC-310). The key is up by then, so the sub-pie
  waits for a click. Esc, or a click in the centre's dead zone, goes back
  one level; in the outermost pie both still close it, as before.
- **PM-Q16 Loops.** Setting a sub-pie that leads back to the pie is
  refused (`operandi.form.slot`), and the Form Editor only offers pies
  that don't. A loop that arrives another way (a hand-edited file, an
  import over existing pies) greys the slot naming a pie that is already
  open, with the reason.
- **PM-Q17 Any line's state.** A slot whose line isn't one of the pies'
  own view, shading, toggle, falloff or action-centre lines or an Input
  Map action is greyed from its command's answer and, when the answer is
  "on", shows a filled dot. A line no command has is red and does
  nothing (UIC-221); an `@macro` line counts as known, as on toolbox
  buttons (UIC-222), until macros exist.
- **PM-Q18 The name in the centre (UIC-313).** One line, at most 130 px,
  ending in "…" when longer, on a small plate that replaces the dot; the
  arrow toward the highlighted slot sits just outside the plate.
- **PM-Q19 Input Map rows.** Shipped pies keep their old row names (Pie:
  View Direction ...); the saved map stores the line `operandi.pie.open
  <id>`, and a map or layout key saved with the old names moves to the
  new lines. A user pie's row comes after the factory actions, named
  "Pie: <its name>". Assign Key opens the Input Map on that row, waiting
  for its keys; nothing is saved until Save Input Map.
- **PM-Q20 Pie files (UIC-312).** Export Pie writes JSON (`.oppie`):
  version, the pie's id and its form with every sub-pie form it reaches.
  Without a file panel it saves to the data folder's Saved Pies folder,
  as Save Form does (LAY-Q67). Import Pie with an id that is taken asks
  Rename / Replace / Cancel; Rename gives `<id>.2` (then .3 ...) and
  points slots at the renamed sub-pies; Replace saves over the user's
  copy (Revert still brings a shipped pie back).
- **PM-Q21 Dragging slots.** In the Form Editor's ring, dragging a slot
  onto another swaps the two (`operandi.form.swap`), so every other slot
  keeps its place, rather than moving the rest along.
- **PM-Q22 Sub-pie slots.** A sub-pie slot shows its own label or else
  the sub-pie's name, with a small triangle at its outer end pointing
  away from the centre (a tiny flat glyph, not an icon).
- **PM-Q23 Pick (Form Editor, 2026-11-27).** Pick sits beside History
  under a Command field (pie slots and every button control). The next
  click on a button drawn in the window (toolbox, toolbar, workbench, the
  in-window menus) fills the control: its line, the icon the clicked
  button wears (its own, else its tool's), and its label only when the
  control has none. The control is found by its line among all forms, so
  a line on several buttons takes the first form's look. Lines the Form
  Editor itself runs (operandi.form.*, operandi.pie.*, workbench edits)
  still run while picking, and a key's line is never picked. The native
  macOS menu bar's entries can't be picked (they aren't clicks in the
  window). The pointer is the system pointing hand while picking (Jason,
  2026-11-27), for Pick to Add too.
- **PM-Q24 Icons (UIC-314).** Browse Icons lists the icon studio's icons
  (rendered set), stored by the name forms already use; a custom file
  (PNG, JPEG or SVG, drawn at up to 64 px) replaces a built-in icon on
  that control and the other way round. Choosing a file copies it into
  the data folder's Layouts/Icons (the same picture again reuses the copy;
  another picture with the same name becomes name-2). Clear removes both.
- **PM-Q25 Icons in files.** Export Pie embeds each custom file (base64,
  by name) and Import Pie writes them into the importer's Layouts/Icons.
  Save Form, which has no Import Form yet, copies them into a
  "<form> icons" folder beside the saved file and names those copies.
  A missing file draws a dashed box with "?" in the pie and the editor,
  and the editor says "Missing file".

## Texture Locators, stage 1 (texture-locators, 2026-11-07), provisional

Spec: docs/specs/BEHAVIOR-TEXTURE-LOCATOR.md.

- **TL-Q01 Image Map without UVs.** The spec starts an Image Map on UV Map
  "when the mesh has UVs". With no UVs it starts on UV Map too (renders once
  UVs exist). Should it start on another projection (Planar?) then?
- **TL-Q02 Option lists.** Settled by the full spec (2026-11-07): Front
  Culling, Random Offsets, Falloff and Tangent use its names; files saved
  with the stage 1 placeholders read through aliases (Front Only → Cull
  Backfacing, Item → Particles and Replicas, Part → Mesh Parts, Linear →
  Linear X).
- **TL-Q03 Auto Size details.** Applies to every visible mesh polygon the
  layer's enclosing Material Groups match (item mask and polygon tag).
  World Coordinates off: the box of those points in each item's own space
  (one union across items). A flat side (zero extent) keeps the locator's
  current size instead of 0.
- **TL-Q04 One UV map per surface.** A render surface exports one UV set.
  When layers on the same surface ask for different UV maps, the first one
  asked wins. A subdivided surface without the named map falls back to the
  first map.
- **TL-Q05 Planar repeat counts.** Planar u, v are multiplied by the repeat
  counts after centring: ((L + 0.5) × repeat), so tiles grow from the
  image's corner at L = −0.5, not from the locator centre.
- **TL-Q06 Viewport.** The viewport still shows an image layer as its
  average colour; only Solid (an image covers nothing) is reflected.
  Placement and tiling aren't drawn; the locator gizmo is a later stage.
- **TL-Q07 Missing locator.** A layer whose locator item was deleted from
  the Items list renders as UV Map with repeat 1, and its Locator setting
  shows "(missing)". Deleting the Texture Group item itself uses the normal
  item delete.
- **TL-Q08 Expander.** The locator expander is a small arrow after the
  type tag, separate from the arrow that opens a texture's mask children.
- **TL-Q09 Rotation order.** The sub-tab offers XYZ and ZXY, the orders
  item transforms support today.
- **TL-Q10 Mixed tiling in renders.** With different modes on the two axes
  the coordinates are tiled with shader maths first and the image read with
  Edge (or Clip for Reset); bilinear filtering can show a faint seam at
  tile borders. Same-mode axes use the image's own extension.
- **TL-Q11 Procedural UV coordinates.** Settled by the stage 2 spec:
  procedurals get (U·wrapU, V·wrapV, 0); UV Rotation and tiling don't apply.

## Procedural textures, stage 2 (procedurals-stage2, 2026-11-07), provisional

Spec: docs/specs/BEHAVIOR-PROCEDURAL-TEXTURES.md.

- **PT-Q01 Zone names.** Grid: Line / Filler; Dots: Dot / Filler (from the
  spec). Checker: Checker 1 / Checker 2; Noise: Zone 1 / Zone 2 (our
  choice). Properties rows read "<zone> Value / Color / Alpha".
- **PT-Q02 2D plane orientation.** A 2D pattern on Solid uses the plane
  perpendicular to the Projection Axis with the same in-plane axes as a
  Planar image: X (−z, y), Y (x, −z), Z (x, y). This matters for Line,
  Triangle and Hexagon grids and Hexagon dots.
- **PT-Q03 Line grid direction.** Line = lines of constant u (vertical
  lines on axis Z, at u = ±0.5…).
- **PT-Q04 Triangle diagonal.** The diagonal set runs through the square
  corners along u − v = const, same Line Width measured across the line.
- **PT-Q05 Hexagon geometry.** Grid Hexagon: cells 1 locator size across
  the flats, a cell centred on the locator, neighbours along u. Dots
  Hexagon: rows 1 cell apart (not √3/2), odd rows shifted half a cell.
- **PT-Q06 Ramps.** Line/dot edges ramp over Transition Width centred on
  the edge. Line Width 100 % with a ramp leaves the cell centres at a 50 %
  mix rather than all line.
- **PT-Q07 Noise maths.** Our own gradient noise on the CPU (tests, future
  previews); renders use Cycles' Noise Texture, one node per octave, so
  they match in scale, contrast and look, not value for value. Frequencies
  is limited to 1..8 (one node each). Turbulence: t = 2 × the weighted mean
  of |octave|, clamped to 0..1.
- **PT-Q08 Smooth Tops.** The first octave's t scales every finer octave by
  (1 − Smooth Tops × t).
- **PT-Q09 Flow Noise.** CPU: each lattice gradient turns about its own axis
  by Flow Phase full turns (one cycle per 1.0). Cycles also loops every
  1.0 (2026-11-19): each octave crossfades two 4D noises, at W = the
  phase's fraction and W = fraction - 1, with cos/sin weights. It matches
  the viewport in look, not value for value.
- **PT-Q10 Viewport.** Procedural layers show as the zone mix at t = 0.5
  (Bias/Gain ignored there); the row tooltip says so.
- **PT-Q11 Stored only.** Value / Hue / Saturation / Alpha Variation for
  Checker, Grid and Dots.
- **PT-Q12 Dot Width range.** 0 to 1000 % (dots past 100 % overlap their
  neighbours' cells; only the own cell's dot is drawn).

### Projections, stage 3 (projections-stage3, 2026-11-07), provisional

- **TL-Q12 Front Culling scope.** Culling and the Flip modes render for
  Planar only (the projection with one direction). Cylindrical, Spherical,
  Cubic, Box and Triplanar ignore it; UV Map too.
- **TL-Q13 Flips.** Flip Backfacing mirrors u and v about the locator
  centre (before repeat), Flip U / Flip V one of them.
- **TL-Q14 Box negative faces.** Each negative face mirrors u, which reads
  right way round from outside on all three axes.
- **TL-Q15 Cubic ties.** On equal normal components X wins over Y and Z, Y
  over Z (Box the same, plus the normal's sign).
- **TL-Q16 Triplanar frame.** Triplanar follows the locator's rotation, like
  Cubic.
- **TL-Q17 Falloff measure.** Measured in locator space (so it follows
  rotation and Size): per axis |L·f|; Cubic takes the largest, Spherical the
  length, Linear one axis; opacity = 1 − that, clamped. Applies to every
  projection, images, Constants and procedurals.
- **TL-Q18 Normal.** Cubic/Box/Triplanar and culling use the shading normal
  (smoothed, before bump).
- **TL-Q19 Auto Size uniform.** Chosen (2026-11-07): when the locator's
  Size is uniform, Auto Size sets all three axes to the box's largest side;
  otherwise each axis to its own side (a flat side keeps its size).

### Procedurals, stage 4 (procedurals-stage4, 2026-11-07), provisional

- **PT-Q13 Cellular measure.** Feature points: one jittered point per unit
  cell (3D). Angular: d = 1 − clamp(2 (F2 − F1)) (0 deep in a cell, 1 on
  the edge between the two nearest points); Round: d = 2 F1. Cell where
  d < Cell Width, ramped over Transition Width. Frequencies average finer
  copies like Noise; Smooth Tops scales the finer ones by (1 − st × t₀).
  Renders use Cycles' Voronoi; since 2026-11-21 the core and the viewport
  use the same Voronoi (MXG-Q11), so the cells sit where renders put them.
- **PT-Q14 Variations.** Per cell three randoms (brightness, hue,
  saturation): brightness × (1 − a·r), hue + a·(r − ½), saturation ×
  (1 − a·r); colour effects only. Cells: Checker squares, Grid cells
  (Triangle: each half square; Hexagon: each hex), Dots cells, Cellular
  cells.
- **PT-Q15 Alpha Variation.** Checker/Grid/Dots: alpha × (1 − a·r) with the
  brightness random (cells that darken also fade).
- **PT-Q16 Wood.** r = distance from the axis + Waviness × Ring Scale ×
  noise(p / Wave Scale); rings = ½ + ½ cos(2π r / Ring Scale) (filler at
  the centre, ring half a spacing out); grain = noise(p / Grain Scale)
  mixed in at Graininess / 2.
- **PT-Q17 Ripples.** Sources fixed pseudo-random points in the locator's
  unit cube (up to 32); t = ½ − ½ × mean cos(2π (d / Wavelength + Phase)),
  crests at t = 0.
- **PT-Q18 Weave.** Yarns 0.5 apart (one over-under per locator size);
  the horizontal yarn is on top where floor(2u) + floor(2v) is even;
  Roundness blends flat (1) toward a tube profile √(1 − x²) across the
  strand. No transition ramp at yarn edges.

### Textures, stage 5 (textures-stage5, 2026-11-07), provisional

- **PT-Q19 Gabor mapping.** Renders use Cycles' Gabor Texture (2D, in the
  plane perpendicular to the axis): Scale 4 kernels per metre, Frequency
  × 32 cycles per kernel, Anisotropy = 1 − Bandwidth, Orientation as set;
  Random Offset shifts the input as a seed. The core has its own sparse
  Gabor noise for tests (look, not values).
- **PT-Q20 Gabor specks.** t = 1 − smoothstep(0.5, 0.9, |noise|): mostly
  zone 2 with zone 1 specks where the noise peaks, as the spec's default
  look; clean stripes show as thin lines at the stripe crests.
- **PT-Q21 Brightness / Contrast.** Gabor and Poisson: t' = clamp((t − ½)
  (1 + Contrast) + ½ + Brightness), in place of Bias/Gain (hidden for them).
- **PT-Q22 Poisson Cells.** Scale = 2^(Level − 1) cells per metre;
  feature-point randomness 0.25 (evenly spaced); Cell Width × Density is
  the cell size; Angular/Round as Cellular; Solid 3D Cells off = 2D cells in
  the plane. Cells don't tile exactly at the locator square's edges (Cycles'
  Voronoi has no period). Use Profile Gradient ramps across the whole cell
  instead of the Transition Width.
- **PT-Q23 Viewport.** Procedural layers are evaluated at each mesh corner
  (item space) and blended across polygons: right on dense meshes, coarse
  on low-poly ones. Images still show their average. A selected polygon
  shows the selection fill.
- **TL-Q20 Gizmo.** A Texture Locator draws when its item is selected or a
  selected Shading layer uses it: its axes plus Planar's square, a
  cylinder, three rings, or a unit cube, at Size, from the locator's world
  matrix. The interactive Planar drag is not built (skipped as large).
  *Update 2026-11-09 (planar-drag):* per the Planar spec there is no
  dedicated drag (the item tools place it; PD-Q02); a World-Coordinates-off
  locator now draws through its surface item (PD-Q07), and Planar draws an
  up tick and a projection-axis line (PD-Q13).
- **TL-Q21 Stage 6 storage.** (Front, Light Probe, Implicit UV and Projection Camera render since 2026-11-17: TL-Q30..Q32.) Front, Light Probe, Implicit UV, Random
  Offsets + Texture Offset Strength, Real World Size + X/Y, Tangent, Particle
  Source, Texture Replicator, Projection Camera and World Transforms are
  stored and saved (version 23), not rendered.

- **TL-Q11 Procedural UV coordinates.** The spec gives procedurals
  (U·wrapU, V·wrapV, 0) under UV Map; UV Rotation is applied to them too.

## Shader tree remaining, stage 1 (hand-off shader-tree-remaining-2026-11-07)

Built with the hand-off's defaults SQ-1, SQ-2, SH-1 (control switches fall
through now, not in stage 7), SH-2, SH-3 (the Light Group is an item group),
SH-4, SH-5, SH-6. Provisional readings of our own:

- **SR-Q01 Indirect Illum Type entries.** Only the starting value
  (Irradiance Caching) is specified, so the menu has that one entry.
  Stored only.
- **SR-Q02 RGBA coverage.** The colour folds exactly as a Diffuse Color
  layer (the image's alpha is also its coverage, per Image Map Alpha). The
  cut folds with the layer's opacity and masks, then cuts where the folded
  value is above 50 %: an RGBA layer at 50 % opacity or less cuts nothing.
- **SR-Q03 Indirect multipliers.** Indirect Illum Multiplier and both
  Indirect Saturations are stored only: Cycles has no per-surface control
  of light arriving by bounces.
- **SR-Q04 Direct Illum Multiplier and Receive Shadows off** render through
  copies of each scene light (strength × multiplier; nothing shadows the
  copy when Receive Shadows is off) that light only those surfaces. Not
  copied: the default studio sun (scenes without lights), cylinder and
  mesh lights, and the world. Those light such surfaces at full strength
  and still cast shadows on them.
- **SR-Q05 Alpha Type Constant** holds the surface out of the alpha by
  1 − Alpha Value (Cycles Holdout). The surface still renders, its colour
  premultiplied by that alpha; Dissolve and cut-outs still lower alpha.
- **SR-Q06 Fog** applies to camera rays only: a fogged surface seen in a
  mirror isn't fogged, and fog doesn't light other surfaces. Distance is
  straight-line from the camera (SH-6).
- **SR-Q07 Visible to Occlusion Rays** is stored only until the Occlusion
  texture / AO output exist.
- **SR-Q08 Viewport.** The viewport shows none of the cut-outs or fog;
  renders (Render Viewport, Preview) do.
- **SR-Q09 Shader light linking, Include with no group** links nothing
  (spec §7: "No group chosen: no linking"), unlike a light's own Linking
  where Include with no group lights nothing. Non-light members of the
  group are ignored.

## Ctrl constrain (HM v1, 2026-11-07)

- **HM-Q01 Move plane squares.** HM-13 asks for Ctrl on a Move plane
  square to lock within that plane. Operandi's Move has only three axis
  arrows and the centre free-move square; adding plane squares is new UI
  (needs Jason's OK under the UI bible). Not built. Ctrl on the centre
  square behaves like a Ctrl haul (work-plane axis lock).
- **HM-Q02 Ctrl Tweak distance** (provisional). The locked Tweak moves the
  grabbed element by the drag's world movement projected onto the axis;
  in a view looking along the axis that is less than the pointer moved.
- **HM-Q03 Ctrl on a Scale axis handle with unequal start values**
  (provisional). All three axes are multiplied by the same factor, so
  equal values stay equal and unequal ones keep their ratios.
## MCP bridge, still-life gaps (2026-11-07, provisional)

Operandi's own interface, not a reference behaviour; recorded so Jason can
confirm the choices.

- **MCP-Q01 scene_save is Save As.** *Decided (Jason, 2026-11-07): keep.* In the running app `scene_save` now
  makes the saved file the document (title loses its `*`), so `scene_new`
  works after it. `copy: true` keeps the old save-a-copy behaviour.
- **MCP-Q02 Changing a light's type.** *Decided (Jason, 2026-11-07):* keep
  `light_set type` and add a Type dropdown to the light's Properties panel
  (done). A switch is one undo step; it keeps the shared settings (colour,
  intensity number, shadow, render, visibility, light material, linking,
  transform, name) and settings both types use (radius between Point,
  Spot, Cylinder; falloff between Point, Spot, Area; size and shape between
  Area and Portal), and resets the rest to the new type's defaults
  (`LightSettings::with_kind`). Intensity is converted (Jason,
  2026-11-07: "switching light types should convert brightness"); see
  LT-Q01. MCP reports what it measures as `intensity_measures`.
- **LT-Q01 Brightness rule on a type switch** (decided by us, 2026-11-07).
  The new Intensity gives the same irradiance at a reference point 1 m in
  front of the light, on its axis, facing it
  (`LightSettings::irradiance_per_intensity`): Directional E = I (sun
  strength); Point, Spot, Photometric E = I / 1 m²; Area E = L·A (outline
  area, ellipse π/4·w·h); Cylinder E = L·2r·length (side-on); Dome
  E = πL. Area and Cylinder use the far-field form whatever their size,
  so a big area light switched to Point is brighter close up and matches
  from a few sizes away. Not converted (number kept): Mesh (its glowing
  area belongs to another item) and Portal (emits nothing). Ignored: the
  item's scale, Falloff setting, a Photometric file's own scale, and the
  spot cone (on-axis brightness doesn't depend on it).
- **MCP-Q03 mesh_get no longer reports a per-face `smooth` flag.** *Decided
  (Jason, 2026-11-07): fine.* It never
  affected shading (SS-Q-OP01); `smoothing` (the scene-wide rule, set with
  `smoothing.set`) replaces it.
- **MCP-Q04 Capture timing.** `viewport_capture` with another view shows
  that view in the app until eframe's screenshot arrives (one or two
  frames), then puts the view back.
- **MCP-Q05 Render settings on the scene.** Samples (default 16, the
  renderer's old fixed value), Denoise and Adaptive Threshold now live on
  the scene (native version 27) and are set with `render_settings_set`.
  No panel shows them yet, and no spec describes a render settings panel.
  Exposure, white level, ISO and gamma are the Final Color Render
  Output's own settings; `render_settings_set` edits those (the per-output
  Denoising stays stored only, RO-Q07; the scene's Denoise is the one used).

## Shader tree remaining, stage 2: Gradient and Drivers (gradient family v1)

Built with GQ-1 (clamped smooth curve), GQ-2 (slope to 180°), GQ-3 (layers
below), GQ-4 (brightness), GQ-6 (new key at input 0). Our own readings:

- **GR-Q01 Renderer ramp.** Cycles reads a curve as 64 evenly spaced
  samples between its first and last key, linear between samples: a
  Stepped key softens over 1/64 of the span.
- **GR-Q02 Stored-only inputs** (Thickness, Bumpless / Locator Incidence,
  XYZ Distance to Locator, particle inputs) and **Group Mask /
  Layer Mask** inputs read 0. Masks aren't folded channels in Operandi.
- **GR-Q03 Editor.** Inline Value / Color strip (drag keys, middle-click or
  Ctrl+Alt+click adds) plus a numeric key list with shape and remove. No
  Edit Gradient window, presets or Recent group yet.
- **GR-Q04 Texture U / V** read the map the layer's UV Map projection
  names, raw 0 → 1 (its Repeat and UV Rotation are ignored). With any
  other projection (a new Gradient starts on Solid), or UV Map with no map
  named, they read the mesh's first UV map: its legacy per-polygon UVs if
  it has them, else the first map by name (2026-11-09: renders used to
  read only the legacy UVs, so every primitive's "Texture" map read 0). A
  mesh without UVs reads 0, and the render's status line says so. Is UV
  Map required, and does Repeat apply?
- **GR-Q05 Distance to Locator** is metres from the locator's origin in
  the world; from the world origin when the layer has no locator.
- **GR-Q06 Viewport** shows a Gradient's colour at incidence 0 and
  distance 0 (it has no view there). Screen X/Y/R read 0 there too.
- **GR-Q07 Screen X / Y / R ranges** (built 2026-11-09, provisional; the
  reference's ranges aren't measurable by script). Screen X: 0 at the
  render frame's left edge, 1 at its right. Screen Y: 0 at the bottom, 1 at
  the top. Screen R: 0 at the frame centre, 1 at the corners (distance in
  pixels over half the frame diagonal, so the frame's aspect counts). A
  region render keeps the whole frame's coordinates. Right ranges and
  directions? Pixels or 0..1 instead?
- **GR-Q08 One UV map per material in Cycles.** A material's layers all
  read the same UV map in a render: the first named one the tree asks for.
  A Texture U Gradient on map A beside an Image Map on map B reads A for
  both.

## Shader tree remaining, stage 3: Vertex Map and Variation textures

Built with GQ-5 (weights clamped) and GQ-7 (plain mask reading). Ours:

- **VM-Q01 Missing point values.** A point the map doesn't list reads
  weight 0 (colour black, opaque) but still counts as covered; only a mesh
  without the map at all leaves the layer out.
- **VM-Q02 Subdivided surfaces.** v2 (2026-12-03, #446): smooth pieces of
  a subdivision surface get the cage polygon's corner values, linearly
  subdivided as UVs are (SDV-15), not the smooth limit of the map; before
  that they got none and the layer vanished. Variation numbers come from
  the cage polygon.
- **VM-Q03 Colour maps on scalar effects** use the colour's brightness.
- **VM-Q04 Islands** are polygons sharing a point; each item's islands and
  each item get a stable random number from its id (SplitMix64), so
  renaming or moving an item keeps its number, duplicating gives a new one.
- **VM-Q05 Variation Particle / Texture Particle** read 0 until Operandi
  has particles.

## Shader tree remaining, stage 4: Process and Occlusion

Built with PQ-1 (reuse the two-zone Bias / Gain), PQ-2 (order), PQ-3
(nothing below: nothing), PQ-4 (other occlusion types render as Uniform).

- **PR-Q01 Bias / Gain fit.** Operandi's two-zone curves (Perlin's) land
  within 0.07 of the measured Process points, not 0.04. Schlick's form,
  t / ((1/b − 2)(1 − t) + 1), hits Bias 30 % exactly and the rest within
  0.03. Switch both the textures' and the Process curves to it?
- **PR-Q02 "Directly below"** is the next enabled sibling below in the same
  Group / Folder, with the same effect; a Process above anything else
  (material, mask, another Process, a texture of another effect) does
  nothing.
- **PR-Q03 Occlusion settings** stored only: Spread Angle (Cycles' AO
  uses the whole hemisphere), Max Cavity / Cutoff Angle, Variance, Vertex
  Cache, and Visible to Occlusion Rays (Cycles' AO sees every surface).
  Same Surface Only = only this object. Thickness fires rays inside.

## Shader tree remaining, stage 5: group Scale, Apply to Sub-Group, Material extras

Built with XQ-1 (50 % = half size), XQ-2 (nested multiply), XQ-3 (Apply
Scale resets to 100 % and bakes sizes), XQ-4 (anisotropy = 2 × (phase −
0.5)). Ours:

- **GX-Q01 Distances for "surfaces in the group"** are scaled on the
  group's result, so a Base Material outside the group is scaled too where
  the group applies; a group mask or partial opacity blends the scaled and
  unscaled values.
- **GX-Q02 Apply Scale on shared locators.** A locator used by layers
  outside the group changes for them too. UV Map locators bake into the
  repeat counts, others into the locator's Size.
- **GX-Q03 Apply to Sub-Group** applies when any tagged group anywhere
  inside matches the polygon.
- **GX-Q04 Rendered extras:** Use Refractive Index (Principled IOR =
  Refractive Index, Specular IOR Level 50 %), Subsurface Phase, Rounded
  Edge Width (Cycles Bevel, no angle limit, all surfaces), Absorption
  Distance on Glass with a constant Transparent Color (Volume Absorption).
  Dispersion is stored: Operandi's glass is a Glass BSDF, which has none.
  Everything else in the table is stored. A normal map replaces the
  rounded normal; a bump adds to it.

## Shader tree remaining, stage 6: Render Outputs (render outputs v1)

Built with RQ-1 (processing order) and RQ-2 (range 0 = unlimited). Ours:

- **RO-Q01 Specular / Reflection Shading** are both Cycles' glossy light
  (it doesn't split highlights from reflections).
- **RO-Q02 Subsurface Shading and Motion Vector** render empty: Cycles
  folds subsurface into diffuse, and motion needs motion blur data.
- **RO-Q03 Outputs inside a Material Group** *Update 2026-11-17 (RO-Q03 v2):
  built.* Each of the first 8 grouped outputs gets a coverage AOV that
  every surface its group applies to writes 1 into; the output is
  multiplied by it (anti-aliased edges, alpha too). Later grouped
  outputs still record every surface (Cycles ABI 25). Was: record every surface (RQ-3's
  zero fill isn't built).
- **RO-Q04 Saving.** Each output other than the first Final Color saves
  next to the render as "Render N (Output name).png" in the render format;
  an untouched Alpha output isn't saved apart (the picture has alpha).
  Output Filename / Format are stored only. *Update 2026-11-17 (RO-Q04 v2):*
  both now apply when a render is saved: Filename is relative to the
  render's folder (empty = "Render N (Name)"), Format any of the Save
  Image formats ("(as the render)" keeps the render's).
- **RO-Q05 Depth** is Cycles' depth pass (along the view axis), not the
  straight-line distance; they agree at the picture's centre.
- **RO-Q06 Geometric Normal** shows the shading normal (no separate pass).
- **RO-Q07 Stored only:** per-output Denoising and Antialiasing,
  contours, per-channel levels. *Update 2026-11-20:* Colorspace now
  applies (RO-Q13).
- **RO-Q08 Approximations:** Photographic exposure = ISO / 100; Bloom is a
  three-pass box blur; Vignette is a cos⁴ falloff × Amount (not from the
  focal length and film size).

Cycles built-in outputs (branch cycles-render-outputs, 2026-11-20), all
*provisional*. RO-Q09 is left for the material-value thread.

- **RO-Q10 Illumination (Direct / Indirect / Total)** are Cycles' diffuse
  light passes (light already divided by the diffuse albedo); Total is
  their sum. Surfaces with no diffuse part (pure metal, glass) show black.
  Starting state: a scene with a chrome sphere; Illumination (Total): is
  the sphere black, or should it show the light reaching it?
- **RO-Q11 UV Coordinates** is (u, v, 0) from the UV map the surface's
  image lookups use, else the polygon's own UVs, else the first map; no
  UVs = black. With the output on, every mesh sends Cycles its UVs.
- **RO-Q12 Segment ID**: a segment is one rendered surface piece (an item
  and its first material tag of a Cycles surface; tags whose surfaces
  come out identical share one). Colour: a stable hash of item id and
  material tag → hue, full saturation, value 0.5–1, the same across
  renders and reopening. Written through the Cycles object colour. Cycles'
  Object / Material Index passes are the alternative if ids are wanted
  as numbers.
- **RO-Q13 Colorspace** is Default / Linear / sRGB (no OCIO config yet; an
  OCIO list comes with the A31 / MaterialX colour work). Default: beauty
  outputs are sRGB in 8/16-bit files and linear in EXR / HDR; data outputs
  (Alpha, Depth, Normals, Object / UV Coordinates, Motion, Incidence,
  Segment ID, Cryptomatte) are always linear, so an 8-bit Depth file now
  holds its linear numbers, not sRGB-encoded ones. Linear / sRGB force the
  numbers (sRGB in an EXR = sRGB-encoded floats). The render window shows
  linear outputs raw and forced-sRGB ones through sRGB; Default beauty
  outputs follow the window's view switch. Cryptomatte ignores it (greyed).
- **RO-Q14 Material values and colour space**: the number-valued material
  outputs (amounts, coefficients, roughness, dPdu / dPdv) count as data
  (always linear at Default); Subsurface / Transparent Color act like
  Diffuse Color (beauty rules).
- **RO-Q15 Cryptomatte levels**: Cycles keeps one depth for every type, so
  a render uses the most levels any Cryptomatte output asks for (rounded
  up to even, 2–16); outputs of one type share one set of layers.
  Several outputs with different types coexist.
- **RO-Q16 Cryptomatte names**: Object = the item's name, Asset = its
  top-level ancestor's name (its own without a parent), Material = the
  polygons' material tag; clay (untouched) surfaces get a named clay
  surface of their own so the tag still counts, and the plain default
  surface is "Default". Duplicates: the same name is the same id (two
  items called "Cube" are one matte). Manifests come from Cycles; names
  Cycles writes unescaped are repaired, nameless lights / world dropped.
- **RO-Q17 OpenEXR Multilayer** is a Save Image format in the render
  window, not an output Format (it is the whole render). One part: the
  picture as R, G, B, A; every other output as "<Output name>.R/.G/.B/.A"
  (single-value outputs keep RGB too; dots in names become "_", repeated
  names get " 2"); Cryptomatte as "CryptoObject00.R/G/B/A"... with the
  standard name / hash / conversion / manifest header attributes. All 32-bit
  float, scanline ZIP (lossless). The render cache keeps each slot's raw
  Cryptomatte layers (slot-<id>-crypto.exr) so a history slot saves them.
  The window preview of a Cryptomatte output is each pixel in its top id's
  colour.

Render outputs group D (branch render-outputs-d, 2026-11-20). D-Q1..Q4
are Jason's answers (2026-11-20, source: reference behaviour); the rest are
*provisional* guesses.

- **RO-Q18 Illumination (Unshadowed)** (D-Q1, Jason): only the light items'
  direct light, with their shadows removed: no environment / sky, no
  glowing surfaces, no bounce light. A sky-only scene renders black.
  Built as the helper render's Diffuse Direct alone (`unshadowed_settings`
  in operandi-cycles/src/outputs.rs: empty world and dome, glowing
  surfaces in no light set (`lamps_only`), light shadows off, bounces 0).
  Surfaces with no diffuse part (metal, glass) show black, as RO-Q10.
- **RO-Q19 Helper render** (D-Q2, Jason): a second Cycles render after the
  main one, only when an Illumination / Diffuse Shading (Unshadowed)
  output is enabled; same camera, size, samples, seed and noise
  threshold; transparent bounces stay the main render's; Direct
  Caustics' caustics-only light copies are left out; not denoised. The
  render window shows "Unshadowed pass" while it runs. Finish early also
  ends the helper early; Cancel cancels both. *Provisional:* the Preview
  never runs it (the outputs appear after a final render only). Known
  approximation: an area light's direct light found by bounce rays is
  still blocked; point, spot and sun lights are exact.
- **RO-Q20 Diffuse Shading (Unshadowed)** (D-Q4, Jason): Illumination
  (Unshadowed) × Diffuse Color, treated as exact.
- **RO-Q21 Light Path Expressions** (D-Q3, Jason): shipped with its gaps;
  an expression the passes can't give renders black, with "Not supported
  by the renderer: <reason>" under the field and in the render window's
  status line, and the nearest exact expression in the tooltip.
- **RO-Q22 Language** (provisional): `C` first; `<RD> <RS> <TD> <TS>`
  (also `<R.>` etc. and `<RD'label'>`), `R T D S`, `L O B V`, `.`, `.*`
  (once, `*` only after `.`), `[ ]` without labels or `.`, `'label'` after
  an event; spaces are ignored; `+` is refused. Errors give the
  character position.
- **RO-Q23 Diffuse** (provisional): `<RD>` maps to Cycles' diffuse passes and
  counts as exact although translucency and subsurface sit in them; `R`
  and `T` (which take in only part of the diffuse pass) are approximate;
  `<TD>` alone is not supported.
- **RO-Q24 `CL`** (provisional): lamps the camera sees directly share the
  Emission pass with glowing surfaces, so `CL` is approximate (`CO` and
  `C[LO]` exact). `CV` reads both volume passes (approximate).
- **RO-Q25 Light groups** (provisional): `C.*L'x'` and `C.*B'x'` read lights
  labelled x plus the world when the first visible environment's LPE
  Label is x (one group). Hidden groups `__lpe_lights` (lights with no
  label, for `C.*L`), `__lpe_emitters` (glowing surfaces, for `C.*O`) and
  `__lpe_world` are made only when an expression needs them and aren't
  shown or saved as light groups. Glowing surfaces have no LPE Label, so
  `C.*O'x'` is not supported. A light's own visible geometry with no label
  counts as a glowing surface.
- **RO-Q26 End events after a bounce** (provisional): Cycles' light passes
  count lamps, glowing surfaces and the environment together, so
  `C<RD>L` reads the diffuse pass whole (exact, as the spec's table says);
  `C<RD>O` / `C<RD>B` and similar are approximate.
- **RO-Q27 Add Per-Light Render Outputs** (provisional): Render menu, command
  `operandi.render.addPerLightOutputs`; one Light Path Expressions output
  per renderable light, `C.*L'<label>'`, named "LPE: <expression>"; a
  light with an empty LPE Label gets its item name as its label; lights
  sharing a label get one output; lights whose output exists are skipped;
  labels holding a quote are skipped; one undo step; nothing to add is an
  error in the status line.
- **RO-Q28 Light Path Expressions in the Preview** (provisional): not shown;
  after a final render only, like every output.
- **RO-Q29 Shaded AA Samples** (provisional): Cycles' sample count pass,
  heat map t = (samples − adaptive minimum) / (Maximum Quality − adaptive
  minimum), hue 240° × (1 − t), blue → cyan → green → yellow → red. The
  minimum is Cycles' automatic one (16 / threshold^0.3, at least 4).
  Noise Threshold 0: no pass, solid red, and the status line says "Noise
  Threshold is off: every pixel gets every sample". A data output: Image
  Processing and Colorspace are greyed (UIC-117) and never applied.
- **RO-Q30 Shaded AA Samples in OpenEXR Multilayer** (provisional): the heat
  map as `<name>.R/G/B/A` plus the raw t as `<name>.Y` (full float).
  8/16-bit files get the heat-map colours.
- **RO-Q31 Labels** (provisional): the website's Rendering list uses
  "Illumination (Unshadowed)", "Light Path Expressions" and "Shaded AA
  Samples", which match; "Diffuse Shading (Unshadowed)" isn't on it.

## Colour field and picker; polygon tag modes (colour-nav notes 07 and 04, 2026-11-07), provisional

- **CN-Q01 Pointer wrap.** The pointer hides during a swatch drag but
  doesn't wrap at the screen edge (egui has no pointer warp here); a long
  drag stops at the edge.
- **CN-Q02 Click on a number — answered** (Jason, 2026-11-08): a plain
  click on a swatch number opens the picker, same as anywhere on the
  swatch; numbers change only by dragging or by typing in the picker's
  fields. Built: a click is press and release within 3 points, and the
  picker opens on release; no double-click inline edit, no wait.
- **CN-Q03 Display space and drags.** With Display Color Values in Display
  Space on, numbers and typed values are display-encoded, but drag rates
  still act on the stored linear values. Display space is on by default
  (Research, 2026-11-21): colour numbers show and take sRGB-encoded values
  with 2 decimals, stored values stay linear, and swatches are the stored
  colour through the display transform whatever the number display.
  Units files from before (version 1) turn it on once on load.
- **CN-Q04 Picker settings** (model, wheel type, Stops, axis, strip) are
  kept for the session only, shared by every field. The Colour Theme
  Editor (dockable picker) is not built.
- **CN-Q05 Hex RGB field** is display-encoded when Display Space is on
  (the default); otherwise it is the stored value × 255, like the swatch's Hex unit.
  Kelvin is a curve fit (within ~3 % round trip over 2000–9000 K).
- **PT-Q3 Changing Polygon Tag Type in the mode** keeps the polygons
  selected and starts the region list again (the next click replaces).
- **PT-Q4 Regions across meshes.** Operandi selects polygons on one mesh
  at a time, so a Material region is selected on the clicked mesh only,
  not on every mesh with that material.
- **PT-Q5 Tag mode isn't saved.** A reopened scene is in Polygon mode with
  the same polygons selected. Plain entry (no Alt) keeps the current
  polygon selection; Grow, Invert and other selection operations change
  polygons without updating the region list.
- **PT-Q2 answered:** key 4 was unbound in the default input map; it now
  enters the tag mode.

## Image Viewer, stage 1 (branch image-viewer, 2026-11-07), provisional

- **IV-Q10 Strip numbers.** The number on a thumbnail is its place in the
  strip (1 = newest), so it matches the key that picks it (1–9, 0 = 10th).
  The render-order number ("Render 12") is in the tooltip and is the Save
  Image name. If the spec means the badge shows render order, keys and
  badges would disagree after the 10th render.
- **IV-Q11 Region vs pan.** A **Region** toggle in the render controls
  (on by default, remembered) decides a plain drag: on, it draws the render
  region (as before); off, it pans a zoomed picture. Middle-drag always
  pans; while rendering a plain drag pans. Which default does the spec want?
- **IV-Q12 Region renders are slots.** A finished Render Region adds a new
  slot (the old picture with the region re-rendered) rather than replacing
  the slot it started from. Rendering a region over an older slot copies
  that slot into the picture first.
- **IV-Q13 Cache files.** One plain float RGBA OpenEXR file per output
  (`slot-<id>-<k>.exr`, RLE-compressed) plus an 8-bit thumbnail and
  `index.json`, in Recent Frames (default: the app data folder's
  `Recent Frames`). A 1920 × 1080 output is about 20–33 MB, so ten slots
  can use a few hundred MB. Light groups are kept as extra outputs.
  Changing the folder starts the history from that folder's own index; the
  old folder's files stay.
- **IV-Q14 Integer formats and the view.** PNG/TIFF 16-bit get the
  display transform too (sRGB or Linear), like the 8-bit formats; only EXR
  and HDR keep linear floats. Load Image... treats every non-float file as
  sRGB and linearises it. HDR drops alpha.
- **IV-Q15 Clipping stripes** are in picture pixels (8-pixel period), so
  they grow when zoomed in. Only R, G and B count (alpha over 1 doesn't).
- **IV-Q16 Statistics.** Peak memory shows "Not reported by the renderer"
  (Cycles doesn't give it to us yet). "Polygons after subdivision" is the
  triangle count sent to Cycles. Times in tooltips are UTC.
- **IV-Q17 Keys.** The viewer's T, P, I, C, S, Cmd+A and Cmd+S are
  editable Input Map entries ("Image Viewer: …", context "Render window
  focused"); digits and plain Space are fixed (plain Space can't be bound).
  F9 in the viewer renders; Alt+Shift+F9 is global. Multi-select (Ctrl or
  Cmd+click) only marks slots in stage 1: nothing acts on a multi-selection
  yet (Compare and Save All Outputs come later).
- **IV-Q18 Statistics device.** "GPU" or "CPU" is read from Cycles' device
  name (anything without "CPU" counts as GPU).

## Navigation, lock and hide (nav-lock-hide, 2026-11-07), provisional

Built from the coordinator's NAV / LCK / HID brief; see
`specifications/nav-lock-hide-2026-11-07/AUDIT.md`.

- **NLH-Q01 What a locked element covers.** Locking reaches *down*: a locked
  polygon also locks its edges and points, a locked edge its two points.
  Selection in each mode skips locked elements of that mode.
- **NLH-Q02 Shared points (LCK-20 [Q]).** No command moves a point used by
  locked or hidden geometry, even when unlocked geometry shares it. Moves,
  rotates and deformers leave those points in place; an edit that changes
  topology and would alter locked/hidden geometry (Bevel of everything with
  a locked polygon) is refused: "This would change locked or hidden
  geometry". Hidden polygons' points are protected the same way, so moving a
  shown neighbour leaves the shared corners behind.
- **NLH-Q03 Hide reaches up (HID-03).** A hidden point hides every edge and
  polygon using it, a hidden edge the polygons using it; a hidden polygon
  hides only itself.
- **NLH-Q04 Invert in each mode.** Lock/Hide Invert swaps only the current
  mode's set (polygons in Polygon mode, edges in Edge mode, points in Vertex
  mode). In Item mode it swaps the selected items' polygons and points.
- **NLH-Q05 Item mode.** J/H lock or hide all geometry of the selected mesh
  items; Shift+J/Shift+H the other mesh items. Component modes act on the
  current mesh only.
- **NLH-Q06 Item lock and delete (LCK-05 [Q]).** Deleting a locked item is
  allowed. Parenting refuses when the item being parented is locked;
  parenting *under* a locked item is allowed.
- **NLH-Q07 Show Locked Mesh Items (LCK-25)** is one app-wide View menu
  toggle for now, not a per-view option.
- **NLH-Q08 Locked colour default** is a grey-blue (0.45, 0.55, 0.72); the
  spec names the theme entry but not a value.
- **NLH-Q09 Navigation numbers [OP].** Turntable 0.6 rad/s; (the flick,
  which slowed with e^(−3t), became look around on 2026-11-22); Zoom In/Out halve/double the
  distance; Align Selected faces the selection's area-weighted average
  normal, world up kept at the top.
- **NLH-Q10 Command names.** The name map has no entries for these actions,
  so they use their menu names (Lock Selected, Hide Invert, Zoom In, ...).
- **NLH-Q11 No UV viewport.** LCK-27 and HID-06 wait for one.

## Presets, Stage 0 (presets-stage0, 2026-11-07), provisional

Spec: PRESET-BROWSER.md (UI conventions bible), PB-40..52. Decided by
Jason: PB-Q1 (a preset is a cut-down scene file, `.oppreset`), PB-Q2
(default folder: Presets in the data folder), PB-Q3 (material load with no
material group: refuse, change nothing).

- **PB-Q4 Save Item Preset with a material selected.** The shader tree
  keeps its selection while its tab is hidden, so File > Save Item Preset…
  saves a material preset only while the Shading tab is in front with a
  material or material group selected; otherwise the selected items. Right?
- **PB-Q5 Render settings preset.** Operandi has no render item. The
  preset holds the scene's render settings (samples, denoise, adaptive
  threshold), the Render Output layers and the render camera (added as an
  extra camera on load); loading replaces the settings and every Render
  Output. Picture size lives on the camera, so it comes with the camera.
- **PB-Q6 Mesh presets and materials.** A mesh preset brings the Material
  Groups that shade its polygon tags; on load they are added only when the
  scene has no material for that tag (the scene's own wins). Right, or
  should the preset's material replace it, or never come along?
- **PB-Q7 References left behind.** Material Group item masks become
  "(all)" in presets; light linking groups, a light's prototype and item
  targets outside the preset are cleared.
- **PB-Q8 Transforms by kind.** Item presets: meshes drop the item
  transform (PB-44, with a note on save); lights and cameras keep their
  world placement. Assembly presets keep every transform (an arrangement).
  Should lights/cameras in an Item preset also land at the origin?
- **PB-Q9 Environment.** Operandi has no environment items yet, so an
  environment preset is every light (no meshes). Loading removes every
  light first. Should it also carry the scene's environment meshes, or the
  Shaders?
- **PB-Q10 Material load target.** The material preset replaces everything
  inside the selected Material Group; the group keeps its name, mask, blend
  and opacity. A selected Material (not a group) is refused, as PB-Q3.
## Primitives on a moved mesh (Jason, 2026-11-07)

Primitives (drawn, numeric and unit) now go into a moved, rotated, scaled
or parented mesh: built in world space, mapped into the item's local space,
item transform kept. Only a transform with no inverse is refused.

- **PRIM-MOVED-Q01 Unit primitive placement on a moved mesh** (provisional).
  Start: a mesh moved to (1.5, −2, 3), rotated and scaled 2 × 0.5 × 1.5.
  Ctrl-click Cube (or any unit shape). Unclear: is the unit shape made at
  the world origin at world size (built), or at the item's own origin, in
  its axes and scale? The unit-primitive spec says "centred on the origin"
  and "Size X is always world X", written for untransformed meshes.

## Edge loop around an n-gon cap (2026-11-07)

- **LOOP-NGON-01** (provisional). Start: 8-sided cylinder, each cap one
  n-gon. Double-click a rim edge (or Select > Loop). Built: the loop goes
  around the cap's perimeter (8 edges), then stays on that n-gon. Only
  polygons with more than four sides count, and only edges with a polygon
  on both sides (open borders keep their rule). Unclear: should a triangle
  beside a quad (a fan in a quad grid) also start a perimeter walk? Left
  out so the existing fan behaviour (stop at the pole) stays.

## Corner Pan/Rotate/Zoom drag feel (Jason, 2026-11-07)

Jason found the corner buttons "all over the place", with drift on an axis
he wasn't moving. Cause: the drag read the pointer's place relative to the
icon it is put back on, but the put-back lands late, so a place measured
from before it counted part of a move twice or not at all, and the first
frame jumped by the press's offset from the icon's centre. Now the drag
reads the mouse's own movement (raw motion) once the platform sends it,
counts the first frame from the press, and puts the pointer back where it
was pressed. Rates are unchanged (Pan 3x, Rotate and Zoom as in-view).

- **VBF-Q1 Raw motion units off macOS** (provisional). macOS reports the
  mouse's own movement in points; Windows and Linux report device units,
  taken here as physical pixels (divided by the display scale). A
  high-resolution mouse may make the buttons faster there: check when
  Windows/Linux are validated.
- VBF-2 (Jason, first QA build): on macOS the drag shook in place and
  snapped back. The mouse's own movement there includes each put-back as a
  move the other way, cancelling the real one. On macOS the pointer is now
  locked in place for the drag (hidden, no put-backs) and unlocked on
  release or Esc, then returned to the press; Windows and Linux keep the
  put-back.

## Shared tree list and panel groups (UI bible section 10, 2026-11-08)

Items, Shader Tree and Groups are drawn by one tree-list component
(`tree_list.rs`, UIC-130). Built per the bible; where it was silent or the
feature behind a column doesn't exist yet:

- **TREE-Q01 Items world/local space column** (UIC-150). Left out until
  Operandi has reference spaces (UIC-117: unbuilt features are left out).
  The edit-mode column shows the active mesh; clicking it makes that item
  the active mesh (provisional).
- **TREE-Q02 Sibling order in the Items list.** *Built 2026-11-08
  (branch item-tree-reorder).* Sibling order is the order of the scene's
  item array, which the native file already stores (no format bump).
  Drop zones: top quarter of a row = before it, bottom quarter = after it
  (on an open parent: its first child), middle = onto it; a scene row is
  "onto" (last top-level item) except its open bottom band (first item).
  Provisional choices: (a) a locked item can be reordered among its
  siblings but not reparented (LCK-05 keeps its links); (b) while Sort by
  Name/Type is on, a between-drop still changes the stored order, which
  the sorted list doesn't show; (c) a drop into another scene lands last
  there; (d) the insert line's level follows the hovered row only, so the
  gap after a branch's last child can't target the branch's parent level
  (drop below the list or before the next row instead); (e) no MCP verb
  yet (no reference name for it in the name map).
- **TREE-Q03 Groups group-type column and "Filter field"** (UIC-153). Left
  out: there is one kind of group and nothing to filter by yet. The funnel
  gives the search row. Delete Group and Add / Remove Selected moved from
  the old tool row onto the group's right-click menu (UIC-144).
- **TREE-Q04 Mesh Stack** (UIC-151). Not built or registered: Operandi has no
  mesh operators. The component has everything it needs (value column "#",
  state eye); it is a registration once operators exist.
- **TREE-Q05 Shader Tree's "one icon"** on the second tool row (UIC-152):
  unknown which; left out.
- **TREE-Q06 Icons.** The edit-mode column header is a letter "E", the
  funnel is a letter "F", and Groups rows use a "G" tag until the icon
  generator has recipes for them.
- **TREE-Q07 One panel kind per layout.** A panel's state belongs to its
  kind, so each kind is open once: the "+" menu greys kinds already in the
  group, and adding one open in the other group moves it there (not when it
  is that group's only tab). Close Tab is on a tab's right-click menu and
  never closes a group's last tab.
- **TREE-Q08 Alt+click solo** (UIC-138) remembers what it hid; Alt+click
  the same eye again shows those again. Locked items are left alone.
- Double-click on a row now selects its children (UIC-38) instead of
  renaming (FLAGS F9); rename is click, pause, click (UIC-39) or the row
  menu's Rename….

## Viewport Properties header (UIC-103 / FLAGS F11, UIC-111 / F13)

- One Tab ▾ and All Tabs ▾ are now preset menus; One Tab / All Tabs
  *display* moved to the O key over the open popover (O elsewhere still
  opens and closes it). Presets hold every row the tab shows except View
  Type (that is the view's camera). Saved in `viewport-tab-presets.json`.
- **VPH-Q1 "(new, selected tabs …)"**: a sub-menu with a tick per tab and a
  name field (provisional; the guide doesn't show how tabs are chosen).
- **VPH-Q2 Save Default for 3D View** makes new views (splits, Shift-drag
  copies) start with those settings, over the Grid Visibility preference.
  The "… Hauling" entries wait for hauling (left out, UIC-117).
- The label column is as wide as the longest label on show (one tab, or
  all tabs in All Tabs view), capped at 45% of the panel with "…" and a
  tooltip. The status-circle column (UIC-112) isn't in this panel yet: that
  belongs with the shared form component.
## Shared form component (2026-11-08, branch dialog-component)

UIC-80..99 and UIC-100..125 applied to every options dialog and
confirmation. Where a spec or a missing case needed a reading:

- **FORM-Q01 Spec titles vs UIC-81** (Jason OK'd, 2026-11-08). Dialog titles are now
  the command's name: "Scale Offset" (was "Enter Inset Amount", spec
  polyscale-offset), "Set Part" (was "Polygon Set Part"), "Set Material",
  "Set Position", "New Vertex", "Merge". If a spec's own title should win,
  say so.
- **FORM-Q02 Spec "no retained value" vs UIC-95** (Jason OK'd, 2026-11-08). Scale
  Offset's Inset starts at 0 m every time (SO-U02) and Set Part / Set
  Material's names start from the targets (SP-10/SP-Q03), so those rows
  are not remembered; every other dialog row is.
- **FORM-Q03 Recovery prompt's Cancel** (Jason OK'd, 2026-11-08). UIC-84 needs a
  Cancel; Recover Scene had only Recover / Discard. Cancel now keeps the
  journals on disk for the next launch and turns off journaling for the
  session so nothing overwrites them.
- **FORM-Q04 Polygon cap question** (provisional). It was Undo / Keep with
  Escape = Undo. Now "Undo the change?" OK undoes, Cancel/Escape keeps it,
  so Cancel changes nothing (UIC-96).
- **FORM-Q07 Control types** (provisional). Vertex Reorder Index's Mode
  (Swap/Top/Bottom) and Merge's Range (Automatic/Fixed) are now segments
  (UIC-89: 2–4 short options); CONTROL-TYPES row 17 had Mode as a
  dropdown.
- **FORM-Q05 Errors without new rows**. A refused OK (bad number, command
  refusal) keeps the dialog open; the reason goes to the status line and
  OK's tooltip, a bad number stays in its field outlined red. No error line
  is added under the form (UIC-82/92). Save As over an existing file: the
  first OK says "File exists: OK again replaces it", the second replaces.
- **FORM-Q06 Not converted**. LXO import progress / partial-import report /
  results (long scrolling reports, not options); Preferences and Input Map
  (editor windows); Work Plane Settings, Diagnostics, Snapping, Preview
  Settings and Smooth Shift Mini Properties (floating panels: panel mode,
  later). "..." labels keep three dots where they were; new ones use "…".
## Panel mode across the property panels (2026-11-08, branch panel-mode)

Every property panel now draws its rows through the shared form's panel
mode (`form::rows`, `option_row` forwards to it). Where a rule couldn't be
followed yet, or needed a reading:

- **FORM-Q08 Unbuilt rows vs earlier "show greyed" decisions.** UIC-117
  leaves unbuilt options out, so the greyed placeholder rows went:
  Tweak (Always Raycast, Mix Mode, Slip UVs), Sketch Extrude's
  unmeasured rows, Chamfer Edit's Absolute Size and unbuilt Mode/Shape
  entries, Slide's Duplicate, Bridge's Make UVs / Curve / Profiles,
  Ellipsoid's Handle Mode / Show Corner, Path Slice's Preview Geometry and
  depths, Snapping's unbuilt targets and rounding/angle rows, Preview's
  Heat Map / Bake Mode / Layer Overlay, a light's "Not used yet" values.
  **Edge Bevel / Edge Chamfer keep theirs greyed** (Jason asked for that,
  EBC-Q03). Should any other tool keep its greyed rows?
- **FORM-Q09 Status circles where no default is to hand** (closed,
  deferred, 2026-11-08). Corrected meaning (UIC-112 rewritten): the
  circle is the channel status light (None, Constant, Animated, Key,
  Driven, Driver, Mixed, Undefined). Each channel row carries a
  `ChannelStatus` (`form/status.rs`); only None (plain ring, at the
  default) and Constant (filled, non-default) can occur until animation,
  links and drivers exist. Rows that know their default show Constant once
  changed; a multi-selection shows Constant if any value is non-default.
  Clicking the light does nothing yet (later: set/remove key); it has no
  reset menu. No defaults-wiring pass: rows whose helpers don't know a
  default keep the light's space empty, as before.
- **FORM-Q10 Tool Properties' Apply / Drop / Cancel buttons** (provisional).
  These are tool actions under the rows, left as they were (full panel
  width), not field-column buttons (UIC-116 reads as being about property
  rows).
- **FORM-Q11 Help text in Tool Properties** (provisional). The weak
  one-line hints under a tool's rows ("Nothing selected insets every
  polygon.") stay; they aren't rows. Preferences pages' "left out" notes
  stay as notes under their sections.
- **FORM-Q12 Item channel drags** (provisional). Item Transform's arrows
  step 0.01 m / 0.5° / 0.01 per point (Shift ×10, Option or physical Ctrl
  ×0.1); one drag is one undo step. The steps are a guess.
- **FORM-Q13 Viewport Properties' Wireframe Opacity** steps by dragging its
  arrows sideways (UIC-53) instead of the old click-up/click-down arrows.
- Not changed: the toolbox tabs (Select, Create, Edit… are button grids,
  not property panels), the Preferences and Input Map windows' frames and
  page list, the colour picker, and UIC-103's header row (reserved slot,
  as the brief said).

## Edit tab wave 2 path slicing (path-slice, 2026-11-08), provisional

Spec `docs/specs/edit-wave2/WAVE2-PATH-SLICE.md` (its PS-Q1..Q8 are written
here as W2-PS-Q1.. so they don't clash with Polygon Slice's PS-Q1 above).
Built readings, each in its own function in `path_slice.rs`:

- **W2-PS-Q1 (inner points).** A path point inside a polygon lands on the
  polygon's plane, moved along the axis. A crossing within 1e-6 of an edge
  end snaps onto that end's point.
- **W2-PS-Q2 (open ends).** A run that ends inside a polygon makes no edge;
  the point it added on the polygon's edge stays.
- **W2-PS-Q3 (outline inside one polygon).** The outline becomes a polygon;
  the ring around it is split in two by bridges from the outline point
  nearest a corner, and the one halfway round, to their nearest corners (no
  single-edge bridge: Operandi's polygons can't repeat a point).
- **W2-PS-Q4 (Front Face Only).** "Front" = normal pointing to the axis's
  positive side (Y: upward faces).
- **W2-PS-Q5 (Path Steps).** Even by curve parameter over the whole curve;
  the curve passes through its points (Catmull-Rom). Auto keeps a sample each
  time the curve has turned Smooth Angle.
- **W2-PS-Q6 (Tunnel, Core).** Tunnel isn't built (greyed). Core deletes the
  considered polygons outside every closed outline (box sides too); an open
  path makes Core and Stencil act like Slice.
- **W2-PS-Q7/Q8.** Selected polygons only when any are selected (Polygon
  mode), else all; pieces of selected polygons stay selected.
- **W2-PS-Q9 (Pen self-snaps).** World Axis, Straight Line and Right Angle
  snap a new segment when within 5° (strength not specified).
- **W2-PS-Q10 (Action Axis for Pen/Curve).** The work plane's normal when the
  first point was placed. Primitive's is the clicked face's normal.
- **W2-PS-Q11 (shape frame).** A placed shape's X runs along the world axis
  lying flattest in the face (X, then Z, then Y). Heading turns about the
  face normal, Pitch about the shape's X, Bank about its Y.
- **W2-PS-Q12 (not built).** Right-drag resize from the centre, Show Rotate
  Handles, Exponent, Preset profiles and Extend Open Edge are greyed. The
  Pen's points are placed on the work plane, not on the surface.
- **W2-PS-Q13 (clones).** Clone X/Y repeat the shape at its full size plus
  Clone Gap; Center off puts the first copy on the place, the rest to +X/+Y.

## Edit tab wave 3 Polygon Axis Slice (path-slice, 2026-11-08), provisional

Spec `docs/specs/edit-wave3/WAVE3-AXIS-SLICE.md`.

- **AX-Q1.** Built as the spec's provisional rule (Number 1/0/0, Size
  0.25 m). Size: cuts Size apart, centred, as many as fit strictly inside
  the box (an even count when that fits more). Note: the reference name map
  lists `poly.julienne` starts as Number 0/0/0 and Size 1 m; which is right?
- **AX-Q2.** Dragging moves Offset along the world axes nearest the screen's
  right and up directions; one metre per metre under the pointer at the
  box's centre.
- Works on the selected polygons in Polygon mode, all polygons in other
  modes; selected polygons' pieces stay selected.
## Subdivide group and Center, edit wave 1 (2026-11-08)

Spec: `docs/specs/edit-wave1/SUBDIVIDE.md` (its own SUB-Q1..Q7 stay open).
Operandi's provisional readings, built and marked as such:

- **SUBT-Q01 Script words.** The name map gives `poly.subdivide "ccsds"`,
  `"flat"`, `"smooth"` for the three buttons but no word for the dialog-only
  SDS Subdivide method; Operandi uses `sds`. The map types `type` and `bound`
  as integers without their values; Operandi takes words (`ccsds`, `flat`,
  `smooth`, `sds`; `smooth`, `crease`, `creaseEdges`) or the dialog's order
  (0 Faceted .. 3 Catmull-Clark; 0 Smooth All .. 2 Crease Edges). Which
  integers does the reference use?
- **SUBT-Q02 Edge weights after an explicit Catmull-Clark step.** Start: a
  cube with one edge at weight 1. SDS Subdivide. Built: the edge point is
  the midpoint (sharpness 10 x weight, as the subdivision spec), and each
  half keeps weight 0.9 (one sharpness step used, so a later display level
  matches). UnSubdivide adds the 0.1 back. Faceted and Smooth keep the
  weight on both halves. Unmeasured (SUB-Q2).
- **SUBT-Q03 Item mode.** Subdivide in Item mode works on every polygon of
  every selected mesh item, one undo step (closed by corrected SUB-03).
  UnSubdivide in Item mode still works on the active mesh only
  (provisional).
- **SUBT-Q04 UnSubdivide where the step can't be undone exactly.** Points
  with three edges and no solved neighbour (a cube's corners) use the
  parallelogram estimate 3P' - 2F, exact for a Catmull-Clark cube. A
  Faceted cube's corners then go to +/-7/6 (1.1667); the oracle
  `cube_flat_unsub` says exactly +/-1.15. No simple local rule found that
  gives both 0.5 (Catmull-Clark cube) and 1.15 (Faceted cube); a linear one
  would need weights 2.85 P' + 0.2 E - 2.05 F. More cases (a Faceted grid,
  a once-subdivided pyramid) would pin it down.
- **SUBT-Q05 Smooth's push (SUB-Q1).** Each new point lies on a curve
  between two points whose end tangents follow the points' smoothed
  normals (Hermite, tangents as long as the chord); a centre is the average
  of the curved diagonals. This gives exactly the spec's two cube values;
  nothing else is measured.
- **SUBT-Q06 Linear UVs off (SUB-Q6).** UVs get the same Catmull-Clark step
  with UV seams as borders; on a partial selection the outline UVs stay put
  so the neighbours' UVs still meet.
- **SUBT-Q07 Fractal (SUB-Q5).** Only the new points move, each by a random
  vector up to Fractal% of its polygon's mean edge length.
- **SUBT-Q08 UnSubdivide details (updated by corrected SUB-40/40a).**
  Unselected neighbours keep their topology: outline points they took in
  a partial Subdivide stay in them. Corner hints only rank the possible
  groupings (fewest groups breaking a hint wins); they never refuse one.
  Afterwards the merged polygons are selected when polygons were selected;
  with nothing selected nothing is (the oracle's `selected_polygons: []`).
- **SUBT-Q09 Freeze... dialog. Closed** by corrected SUB-50: ten fields
  with their starting values, only Tessellation acts (off keeps the cage),
  the rest disabled with "Not available yet". `poly.freeze` with no
  arguments opens it; the plain `freeze` phrase still runs Freeze.
- **SUBT-Q10 SDS Subdivide's angle on non-planar polygons (SUB-Q4).**
  Built from the oracle `bump3_all_sds_method_angle20`: each polygon's
  normal for the angle test is taken at its first corner, (v1 - v0) x
  (v_last - v0), not averaged. This explains all of that case's creases,
  including the ones that aren't mirror-symmetric. One case only; it
  depends on the polygons' corner order.
- **SUBT-Q11 Shift+D. Closed** by corrected SUB-03 (2026-11-08): Shift+D
  opens the Subdivide options in Vertex/Edge/Polygon mode and is Instance in
  Item mode (a status message until instances exist). Jason's report of
  linked duplicates was Item mode.
- **SUBT-Q12 Keymap, later.** Ctrl+D duplicate with children, Ctrl+Alt+D
  duplicate the item alone, Shift+Alt+D instance the item alone. Not built.
- **SUBT-Q13 Instance (SUB-03a), a future job.** Shares the source mesh,
  own transforms starting at the source's position/rotation/scale/parent,
  shading from the source, italic in the Item List with its own icon, only
  the new instances selected afterwards, one undo step. Needs an instance
  item type (file format, render, MCP) before it can be built.
- **SUBT-Q14 Dialog look.** The Subdivide, UnSubdivide and Freeze
  dialogs use an interim layout (labels right-aligned in a left column,
  fields beside them, OK/Cancel column on the right with Return/Esc) from
  one shared helper, `dialog_form.rs`. They will be restyled there when
  the conventions bible's dialog rule lands. *Closed 2026-11-08 (branch
  dialog-component): they use the shared form (UIC-80..99) and
  `dialog_form.rs` is deleted. Iteration is a whole-number field with
  arrows, kept in 0..16.*
- **SUBT-Q15 Partial UnSubdivide keeps outline points (SUB-40b, Jason).**
  Merged polygons on the outline of a partial UnSubdivide include the old
  edge midpoints their unselected neighbours still use (n-gons of 5 to 8
  sides), moved to the middle of their restored corners; neighbours keep
  their topology. Built and tested on an open grid and on closed meshes
  (every edge shared by two polygons, all facing out). A further iteration
  over those n-gons is refused (SUB-44).

### Wave 2 spec v1, measured (path-slice-fixes, 2026-11-08)

Spec v1 replaces the readings above where it measured them; the 18 oracle
cases run as `crates/operandi-core/tests/path_slice_cases.rs`. Built now:
the ribbon also cuts polygons seen edge-on (a box's sides); every path
vertex inside a polygon is kept, a straight two-point curve's step points
too; Front Face Only = normal along +axis; Tunnel deletes the inside on
every crossed surface with no walls; Core and Tunnel drop the points left
unused; a circle's first corner lies on the shape's +Y (world -Z on Axis
Y); Bank turns about the axis. Deliberate differences, kept and adjusted
in the case test:

- **Existing points reused** where the path passes through them (PS-10).
- **No slits (PS-12)** and **no single-seam keyholes (PS-13)**: a polygon
  can't visit a point twice, so a slit is left out (the crossing point on
  the polygon's edge stays) and a keyhole is two pieces.
- **No T-junctions:** a cut point on an edge also goes into the
  neighbouring polygon, even one not cut (the reference leaves the side
  quads of a Front Face Only cube untouched).
- **Bent curves:** Operandi's Catmull-Rom shape (as PS-21 asks); the
  reference's step points through three points sit a little apart, so the
  test checks counts and the middle point there.
- **W2-PS-Q14 (answered, spec v1.1).** The shape has its own right-handed
  frame with local Z as the cutter axis; Half Size X runs along local X.
  Axis Y: (local X, local Y, axis) = (world Z, world X, world Y). Built;
  other axes follow the same cycle (provisional for tilted faces).
- **W2-PS-Q15 (answered).** Heading about local X, then Pitch about local Y,
  then Bank about the axis, right-handed; Heading and Pitch signs still
  provisional. 21 cases pass.

### Polygon Axis Slice spec v1, measured (axis-slice-measured, 2026-11-08)

Spec `docs/specs/edit-wave3/WAVE3-AXIS-SLICE.md` v1; its 17 oracle cases
run as `crates/operandi-core/tests/axis_slice_cases.rs` and all pass.
Replaces the AX-Q1 readings above: Numbers start at 0 and Size at 1 m;
Number mode spaces N cuts L/(N+1) apart with Offset wrapped into one
spacing; Size mode cuts at min + Offset + k·Size strictly inside the box.
Whole-number fields now step by 1 on a click of their arrows (right half
up, left half down, Shift 10) and by whole steps when dragged (UIC-53);
other fields don't step on a click yet, since their step size is open
(UIC-53 [Q]). Mouse-wheel stepping isn't built: no Operandi field has it
yet. AX-Q2 (drag mapping) stays as built: the world axes nearest the
screen's right and up.

- **W3-AX-Q1 (Offset wrap, from Jason's test).** AX-13's wrap into 0..s
  kept a single cut from moving left of the middle, and a -s/2..s/2 wrap
  made cuts flip back a third of the way out. In the reference, Jason
  says the cuts feel like they wrap round to the other side and keep
  their spacing. Built: each cut wraps round the box's length (a cut slid
  off one end comes in at the other). This matches 16 of the 17 cases;
  quad_numX1_off25 (one cut, Offset 2.5 on a 4 m quad) records the cut at
  0.5, where this rule gives -1.5. Which is right?

### Data-driven Tool Properties (tool-props-data, 2026-11-08)

Tools now declare their Tool Properties as field lists (`tool_form.rs`);
one renderer and one confirm route serve them all. Pilot: Cube, Sphere,
Cylinder, Cone, Ellipsoid, Torus, Capsule, Arc, Tube, Text, Spike and
Polygon Reduction. Small changes where the old per-tool code differed:

- **FORM-Q14 One confirm rule for every tool** (provisional). After a
  value is taken, every field shows the accepted value in its unit (typed
  `1/2` shows `0.5 m`), and an option change takes any pending typed text
  with it; a refused field blocks the option and is marked. Cone, Ellipsoid
  and the shapes already did this; Cube, Sphere and Cylinder now do too
  (before, a typed `1/2` stayed as typed and an option ignored pending
  text). Fields nobody is editing follow values the tool changes itself
  (handles, Reset, Reduction's initialization).
- **FORM-Q15 Sphere Subdivision Level** (provisional). Now an ordinary
  whole-number field with its mini-slider arrows (UIC-53), 0 to 6; it was a
  drag value without arrows.
- **FORM-Q16 Text's Font row** (provisional). Now a dropdown row on the
  shared label column; it was a label and dropdown laid out by hand.
- **FORM-Q17 Percent fields read "%"** (provisional). Reduction's Boundary
  and Material Border Weight accept a typed `%` now; before, typing one was
  refused as an incompatible unit.

### Group Locators (group-locators, 2026-11-08)

Built from a generic design brief, not a measured spec; everything here is
provisional.

- **GL-Q1 Where Parent to Group Locator puts the locator.** Built: with
  one shared parent the locator sits under it with an identity transform
  (children keep their local transforms exactly); otherwise it is top
  level at the world origin and children are parented in place (a child
  that would need shear refuses the whole command). Should it sit at the
  selection's centre (bounding box or pivot average) instead?
- **GL-Q2 Script name for the item type.** Built: Add Item key
  `locator.group`; MCP `item_get` reports kind `groupLocator`. What are the
  reference names for the item type and for Parent to Group Locator (no
  script command is exposed yet)?
- **GL-Q3 Shortcut for Parent to Group Locator.** Built: none; it is in
  Item Operations (Cmd+click in Items mode) and the Items row right-click
  menu. Is there a default key?
- **GL-Q4 Deleting a parent** (decided by Jason, 2026-11-08). Deleting
  any item with child items asks "The item <name> has child items. Do you
  want to delete the child items too?" ("Some of the selected items have
  child items. …" for several). Yes deletes the item and everything below
  it; No deletes the item and moves its direct children to the scene root
  in place, each keeping its own hierarchy; a child whose place would need
  shear keeps its local transform and the status line says so. Each answer
  is one undo step; items without children delete as before. Was: Delete
  refused with "Dangling parent reference".
- **GL-Q6 Delete without the dialog** (provisional). Scripts and MCP: plain
  `item.delete` / `DeleteItem` moves children to the root in place; MCP
  `item.delete children:delete|root` deletes every selected item with that
  choice (`DeleteItems`).
- **GL-Q7 The question's buttons** (decided by Jason, 2026-11-08). Yes /
  No / Cancel, stacked in the dialog's right-hand button column, each with
  its key at its right: Yes = Return, No = Escape, Cancel = Shift+Escape.
  **UI bible deviation, Jason's OK:** the shared dialog gains a question
  style (`form::Dialog::question`, `Outcome::No`). It departs from UIC-83/84
  (buttons are Yes / No / Cancel, not OK / Cancel / extras), UIC-85
  (Escape answers No; Shift+Escape cancels) and UIC-94 (the button column
  is 112 wide instead of 70, to fit "Cancel  Shift+Esc"). UIC-82 (a click
  outside cancels) and UIC-96 (Cancel changes nothing) still hold. Every
  other dialog keeps OK / Cancel.
- **GL-Q8 "In the future" for the delete question** (follow-up, not
  built). A dropdown under the message (Ask Me / Always Yes / Always No)
  saved in user preferences. Left for later.
- **GL-Q5 LXO export.** LXO export can't write empty items yet, so Group
  Locators are left out and their children move up to the locator's own
  parent in place (with a note). Should they be written as LXO locators?
- Row icon (Jason, 2026-11-08): a little blue folder (painted
  placeholder, theme colour `items.group_locator_icon`); the Texture
  Group's folder stays in the row's text colour.
- Viewport picking: like cameras and lights (CL-Q09), a click on a Group
  Locator's shape selects it in Item mode (#130).

## Multiple active meshes, stage 1 (2026-11-08, branch multi-active-meshes)

Jason's direction (2026-11-08): every selected mesh item is active in
component modes. Provisional readings:

- **MAM-Q01 A selection command that fails on one mesh.** Select All,
  Grow, Loop, Convert and the other Select menu commands run on each active
  mesh in turn. Where one fails (nothing selected to grow, a polyline) that
  mesh is left as it was and the others still change; the command only
  reports an error when it fails on every mesh.
- **MAM-Q02 Plain click on another active mesh.** Clears the current mode's
  components on every active mesh, then selects; the primary item stays
  (it doesn't become the clicked mesh).
- **MAM-Q03 Tools with an empty primary.** Tools edit only the primary.
  With nothing of the current mode on the primary but components on another
  active mesh, a tool refuses (instead of treating "nothing selected" as
  the whole primary). Shape tools still add to the primary.
- **MAM-Q04 Item mode look.** Every selected mesh draws in the active
  display style, in Item mode too; only the primary shows the item
  selection fill.
- **MAM-Q05 Hidden selected meshes** keep their component selections but
  don't draw, pick or take part in selection commands until shown again.
- **MAM-Q06 Still primary-only:** Select Symmetrical and Symmetry mirror
  highlights, tag selection modes (Material/Part/Set regions), selection
  sets, Hide/Lock of selected components, Copy/Paste and every mesh-editing
  tool.
- **MAM-Q07 Cmd-click toggles items** (Jason, 2026-11-08, revising FLAGS
  F1). In every tree list (Items list and the others) Cmd-click and physical
  Ctrl-click both add or remove one row; Opt-click is a plain click. In the
  viewport in Item mode, Shift-click adds a mesh and Ctrl-click toggles it.
  Cmd-click in the viewport is still the modeling menu (and Shift+Cmd is
  Polygon Selection Fill), so it does not toggle there; open question for
  Jason.
### Every tool on field lists (tool-props-data-2, 2026-11-08)

The rest of the tools moved onto declared field lists: the live tools
(`live_fields.rs`: Transform, Move, Rotate, Scale with deform falloff rows,
Tweak, Push, Smooth, Bevel, Extrude, Inset, Shift, Poly Haul, Chamfer Edit,
Sketch Extrude, the Edge and Vertex tools, the seven Slice tools, the item
channel and Negative Scale rows), Bridge, Pen, Smooth Shift / Thicken,
Add Loop / Add Point, the Create utilities and the draw tools. The old
per-tool drawing and confirm code is gone. Changes where it differed:

- **FORM-Q18 Name fields confirm like numbers** (provisional). Material
  Name (Bevel, Edge Bevel/Chamfer, Vertex/Edge Extrude, Vertex Bevel), the
  Slice cutter's Material and Edge Selection Set now take effect on Enter
  or on leaving the field; before, each keystroke re-ran the preview.
- **FORM-Q19 Extrude Make UVs is a segments row** (provisional), like
  Bevel's. Without a selected UV map the whole row greys, label included;
  before, only the buttons greyed.
- **FORM-Q20 Push and Smooth numbers work from the panel** (fix). Push
  Distance and Smooth Strength, Iterations and Sharp Angle had no entry in
  the old confirm route, so typing in them changed nothing. Iterations
  now refuses anything but a whole number from 0 to 1000.
- **FORM-Q21 Falloff and item channel rows are number fields**
  (provisional). A deform preset's Start/End (Center/Size) and Custom
  In/Out, and a camera or light's channels in Move/Rotate/Transform, are
  ordinary fields with arrows (typed, confirmed, scrubbed) instead of drag
  values. An invalid falloff is refused and marked instead of ignored;
  channel values outside their range clamp, as before.
- **FORM-Q22 One row layout for the draw tools, Sketch, Draw Patch,
  Create utilities and Add Loop / Add Point** (provisional). They used
  their own 90 px label rows; they now sit on the shared label column with
  arrows on every number (UIC-113, UIC-53).
- **FORM-Q23 Refusals name the field by its label** (provisional). Typing
  nonsense in, say, Loop Slice Count reads "Count: …"; the old route
  called most such fields "Transform X".
- **FORM-Q24 Tool State rows** (provisional). Bevel's and Smooth Shift's
  state pickers are labelled dropdown rows ("Profile", "Tool State") and
  the state name is a "Name" row. Recalling a Bevel state now clears the
  typed name with the other fields (it used to stay).
- **FORM-Q25 Polygon Slice's first typed cut** (provisional). Typing Start
  or End before any cut makes one on the work plane; the old route stood
  it up on world Y.
- **FORM-Q26 Edge End is a segments row** with one tooltip covering
  Profile and Triangle Fan (each button had its own); Vertex Slide's UV
  Map is a fixed dropdown that says why.
- **FORM-Q27 A failed save leaves the field text as it was**; before, it
  restored the confirmed values but not the text shown.

### Viewport Properties phase 1 (viewport-props, 2026-11-08)

- **VP-Q01 Wireframe overlay keys** (provisional). The brief puts the
  active meshes' overlay on `/` None, `Shift+/` Uniform, `Ctrl+/` Colored,
  but `/` and `Shift+/` are already Turn and Turn Upright (NAV-10..18).
  Built: three input-map actions (Wireframe Overlay None / Uniform /
  Colored) acting on the view under the pointer, unbound. Which keys win?
  **Answered 2026-12-02 (research FK-4):** the keypad's `/` (None,
  Shift Uniform, Ctrl Colored); the main row's `/` stays Turn.
- **VP-Q02 Esc on a pinned panel** (provisional). Esc closes an unpinned
  panel; a pinned one closes only from its circle. Should Esc close a
  pinned panel too?
- **VP-Q03 Header row and the other tabs** (provisional). Phase 1 asks for
  only Active and Inactive Meshes and no Presets / One Tab / All Tabs row.
  The panel already had working Drawing and Control, Visibility and
  Advanced Options tabs and that header row (tab presets, Save Default for
  3D View), so they were kept; the old "O over the panel shows all tabs
  in one column" mode was dropped (phase 4). Keep or hide them until
  phase 4?
- **VP-Q04 Inactive Show Vertices** (provisional). Operandi draws points
  only for the active meshes, so Inactive Meshes > Display (Show Vertices,
  default Never) is left out. Same for Show Geometry Boundaries, Edge
  Thickness, Show Cages, Show Guides (no such drawing yet) and Show Locked
  Mesh Elements (today one app-wide View-menu switch; per view it would
  rebuild GPU geometry per view).
- **VP-Q05 Last selected mesh, how far "as if still selected" goes**
  (provisional, VP-04 v2.1). With no mesh selected, the last selected one
  draws active and limits component picks (Pick Other Meshes off). In
  Vertex/Edge/Polygon mode a mesh command (Select All, Flip, Thicken, a
  tool ...) selects it again and edits it; a component click on it
  selects it with that component. Not adopted: Item mode (nothing
  selected means nothing to move), item and scene commands (Add Item,
  parent, hide, delete ...), and mode switches. Unhiding a hidden
  remembered mesh brings back its active look; a selected camera or light
  leaves it active. Right calls?
- **VP-Q06 Visibility tab, per-view GPU colours** (P2, provisional).
  Use Shader Tree and Use Texture are left out for now: the views share
  one set of GPU meshes with the materials baked in, so a per-view switch
  would rebuild every mesh each frame while two views differ. They need
  per-view material colours on the graphics card (a follow-up step).
  Show Selected Filling (and Show Selections off) re-tints only the
  selected polygons, but does so every frame while two views differ.
  Displacements stays Later (no viewport displacement). Show Scene
  Lighting defaults to off as the spec says, so the Advanced style is lit
  by the view's own light until it is turned on; that changes how
  Advanced looked before. Show Texture Locators off keeps today's
  behaviour (selected or Shader-Tree-picked locators still draw). The
  work plane counts as Active once it is fixed or centred off the origin.
  Selection normals are half the polygon's size long.
- **VP-Q07 Drawing and Control tab** (P3, provisional). Built: Camera
  Item ((Current Selection) or a scene camera; picking one switches the
  view to Camera view through it), and a Mouse Control section with
  Trackball Rotation (moved from Visibility) and Orbit Selected (orbit
  about the selection's bounding-box centre; nothing selected orbits as
  usual). Left out: Overlay Drawing (cameras, lights and locators already
  draw over the meshes, so there's no "off" yet), Selected Item Drawing
  (the selected item's tint and outline come as one; splitting them is GPU
  work, like VP-Q06), and Light Item (there is no Light view).
- **VP-Q08 Advanced Options and point size** (P5, provisional). Ambient
  Intensity defaults to 62 % and Ambient Color to white, which is the
  ambient every style already used, so nothing changes until edited;
  range 0–200 %. Independent Point Size is on the Active Meshes tab only
  (inactive meshes draw no points, VP-Q04); Point Size starts at 3 px
  (Preferences > Selection's default), range 1–20, and picking keeps
  Preferences' hit size.
- **VP-Q09 Transparency Overrides** (P5b, provisional). Built per mesh
  tab: Transparency Mode (Normal, Ghost, X-Ray), Front and Back Polygon
  Color and Opacity, Overlay (Active tab only) and Flat Shaded. Ghost draws
  polygons facing you at the front colour/opacity (default light blue-grey,
  25 %) and those facing away at the back colour/opacity (grey, 60 %);
  X-Ray drops the front ones. See-through polygons write no depth, so
  everything behind them and their own hidden edges show. Left out: front
  and back wireframe colours, Back Wireframe Opacity and Link Wire Opacity
  (Operandi's edges don't know which way they face). Defaults wanted?

### Sculpt foundation (sculpt-foundation, 2026-11-08)

The spec's own SQ-02/04/05/06/07/08 picks are built as written (selection
ignored; screen-space ring; front-facing points only; relative right-drag;
one stroke = one step "Undo <Brush> Stroke"; no default keys). Builder
picks the spec leaves open, all provisional:

- **SCQ-01 Move and Offset Mode** (SC-123, SC-102). *Decided by Jason
  2026-11-08: as built.* Spec greys only Normal Mode, Density Mode and
  Interpolation Step on Move. Offset Mode / Offset Distance have nothing to
  act on in a grab, so they are greyed too (Offset Amount scales how far
  points follow); Continuous Stroke is greyed with Interpolation Step.
- **SCQ-02 Dab dose** (SC-24, SC-41). "Distance moved = size × Offset
  Amount" is read as the full move of one sweep across a point: each dab
  moves `full × weight × step`, so a stroke's strength doesn't depend on
  Interpolation Step and a single click is a small bump. Max Stroke applies
  the full move in one dab. Is a click meant to give the full offset?
- **SCQ-03 Attenuate cap** (SC-44). A point stops at `full offset × its
  weight`, so the bump keeps the tip's profile instead of flattening into
  a plateau at the full offset.
- **SCQ-04 Shape curves** (SC-31). Linear 1−t, Smooth 1−(3t²−2t³), Bulge
  √(1−t²), Fat 1−t⁴, Sharp (1−t)², Very Sharp (1−t)⁴; Bias is Schlick's
  bias (50 % = none). Only the names were given.
- **SCQ-05 Uniform smoothing amount** (SC-62): after each dab, a smoothing
  pass at 20 % of Smooth Amount. Low Pressure is listed greyed (no pen
  pressure is read yet, SC-45: pressure is always 1).
- **SCQ-06 Volume-keeping smooth** (SC-63): Taubin (smooth, then the same
  amount ×1.04 back out).
- **SCQ-07 Continuous Stroke** (SC-42): fills large steps by laying dabs
  at no more than 10 % of the radius (the dose follows the spacing).
- **SCQ-08 Undo label with Shift** (SC-92): a Shift-smoothing stroke is
  "Smooth Stroke", not the active brush's name.
- **SCQ-09 Auto Scale** (SC-21): the world size is fixed from the first
  stroke after turning it on (Size × metres per pixel then).
- **SCQ-10 Smooth on borders**: border points (not locked) average with
  their border neighbours only, so Smooth slides them along the edge
  instead of shrinking the opening. Mirrored dabs near the symmetry plane
  overlap their originals and add up (Attenuate caps it).
- **SCQ-11 Move and back faces** (#38, Jason 2026-11-26). Starting state: a
  subdivided cube, front ortho view, Move with the tip covering the mesh.
  Every brush skips points facing away, so Move drags the front and leaves
  the back. Built: a Move setting **Move Back Faces** (off by default) that
  also grabs points facing away inside the tip. Open: does the reference
  Move grab back faces, and should the default be on? Needs a hands-on check.
  *Answered by spec sculpt-move-back-faces-2026-12-05 (SMB-01..04):* Move
  always grabs every point in the tip, weighted by 3-D distance; the
  reference has no switch, so the checkbox is gone. Other brushes unchanged
  (SMB-Q1 open).
- **SCQ-12 Push, Smooth and Move forms** (2026-11-27). *Answered by spec
  BEHAVIOR-SCULPT-PUSH-SMOOTH-MOVE (SPM-01..30), built as written:* Push =
  Inflate's rows with Normal Mode (Average) and no Paint Mode; Smooth =
  Sculpt Mode, Offset Amount, greyed Soft Filter; Move = Sculpt Mode, Move
  Mode, Offset Amount, Smooth Amount, greyed Rigid UVs (Move Back Faces
  dropped 2026-12-05, SMB-04).
  The four list Sculpt Mode's three choices and Curve Constraint as None,
  Background 3D, Background 2D. Lock Borders / Lock Corners sit side by
  side on one row (SPM-01), a UIC-115 departure Jason approved 2026-11-28.
- **PH-Q37 Handles on Cone, Ellipsoid, Torus, Capsule, Text** (#37; Q-CN-06,
  NPR-Q01 leave them open). Built (provisional): once drawn, move arrows at
  the centre and a radius square at each end of each axis; Ellipsoid and
  Torus resize from the centre, Cone and Capsule keep the far side; the
  Torus squares set Radius X/Y/Z as the panel does (along the axis Height,
  across it Cross Section with Hole Size kept); Text gets arrows only. Open:
  Handle Mode and Show Corner, and whether the Torus should offer ring and
  tube radius handles instead.

## Multiple active meshes, stage 2: transforms (2026-11-08, branch multi-active-transforms)

- **MAM-Q08 Several items rotate and scale about one shared centre**
  (provisional, Jason's card pending): the mean of the selected items'
  world positions, where the handle sits. `Scene::item_pivots` is the one
  place to switch to each item's own origin. One selected item still
  turns about itself.
  *Replaced 2026-11-28 by AC-RULES v6 section 4: each item about its own
  pivot (ACR-Q35).*
- **MAM-Q09 Symmetry with several meshes.** Each mesh mirrors in its own
  space as before; the shared handle doesn't take Symmetry's side-of-the-
  first-pick adjustment that one mesh gets.
- **MAM-Q10 Several items move in world space.** With one item, Move adds
  to its own Position channels (a child moves in its parent's space, as
  before); with several, each moves by the drag in world space so they move
  together. Rotation and Scale channels change as one item's do.
- **MAM-Q11 Nothing selected on one mesh.** In a component mode a mesh
  with nothing of the mode selected stays put while another active mesh
  has a selection; with nothing selected on any, every active mesh moves
  whole.

## Multiple active meshes, stage 3: tools (2026-11-08, branch multi-active-tools)

Mesh-editing commands and tools run on every active mesh, each with its
own components, as one undo step (`multi_tools.rs`). Provisional readings:

- **MAM-Q12 All or nothing.** A mesh edit that fails on one mesh (Merge
  with one polygon there, Flip of a polyline) refuses on all of them, and
  the message names the mesh. Selection commands (Select Symmetrical, Use
  Selection Set, Select Polygon Set) follow MAM-Q01 instead: a mesh where
  they fail keeps its selection. A command that is a quiet no-op on one
  mesh but refuses there as "nothing to do" (Flatten Ngons on planar
  n-gons, say) therefore refuses for all; tell us if that's wrong.
- **MAM-Q13 Starting values from one mesh.** Values a tool reads from the
  mesh when it starts (Edge Weight's current weight, Edge/Vertex Extrude's
  starting Width, Vertex Slide's rail direction) come from the first mesh
  with a selection (the primary when it has one). Vertex Slide then slides
  every mesh along that one world direction.
- **MAM-Q14 Item mode.** One-shot commands in Item mode (Subdivide,
  Triple, Mesh Cleanup...) run on every selected shown mesh, whole.
- **MAM-Q15 Dialog targets.** Set Material, Set Part, Set Position and
  Mesh Cleanup show the primary's values when they open; with several
  meshes the command applies to each mesh's own selection.
- **MAM-Q16 Tweak** grabs a point, edge or polygon on any active mesh and
  moves that mesh only (one element per drag, as before).
- **MAM-Q17 Still primary-only** (they pick or join specific elements, or
  move geometry between items): Loop Slice and Edge Slice (their rings and
  edges are picked on one mesh), Poly Haul, Add Edge Point/Loop, Weld
  (point ids), Sync Vertex Order, Cut/Copy/Paste, Merge/Unmerge Items,
  Bridge, Spike, Polygon Reduction, Pen and the shape tools (they add to
  the primary), Scale Offset Detach, Center Selection, Symmetry mirror
  highlights, tag selection modes (Material/Part/Set
  region clicks), and the Duplicate tab's live tools (Mirror, Radial
  Sweep, Clone, Array, Radial Array: their Item-mode copies are new items
  and their placement handle is the primary's). Detriangulate runs on
  every active mesh like the other one-shot commands. With nothing selected on the primary but components on
  another mesh, these still refuse (MAM-Q03).

## MCP bridge gaps from the hero renders (2026-11-09, branch mcp-bridge-gaps)

- **MCPH-Q01 Second inset Bevel on a grouped round cap** (M17-Q04): with
  Group Polygons on, a second `poly.bevel` with an inset on the pole cap of
  a round shape (the ring of polygons around a pole, already inset once) is
  refused with "Inset crosses cap edges"; Extrude works there. Is the
  reference's grouped inset of such a cap expected to succeed (the group's
  outline shrinks as one polygon), or does it also stop? Unchanged until
  answered: the refusal is the M17-Q04 decision.
- **MCPH-Q02 Material channel names on the bridge** (provisional, Operandi
  choice): `material_set` and `shader_layer_set` name channels after the
  Shading panel's rows in snake_case (`diffuse_color`, `clearcoat_amount`),
  in bridge units (fractions 0–1, radians, metres). The reference name map
  has no entries for these yet; when it does, the map's names should be
  added as aliases.
- **MCPH-Q03 Subdivision on the bridge** (provisional): no map name for
  Tab / Shift+Tab or the per-mesh levels, so they are one Operandi tool,
  `subdivision_set`.
## Duplicate tools v1 (2026-11-08, branch duplicate-tools)

- **DUP-Q01 Internal walls after a weld** (provisional). Two polygons left
  on the same points by Merge Vertices are both removed for every tool, not
  only Mirror (MR-43): an Operandi edge holds at most two polygons, so
  CL-31 / AR-32's "touching faces remain back to back" can't be stored.
  Touching clones therefore join into one hollow piece.
- **DUP-Q02 Welds inside one copy** (provisional). New points of the same
  copy never weld to each other, matching DS-23's rule for the source's own
  close points; DS-22 read literally would weld them.
- **DUP-Q03 Lathe's first ring** (provisional). The swept surface starts on
  the profile's own points only where that can't put three polygons on an
  edge: lines and curves (used up), and border edges on a part turn. Face
  outlines and full-turn edges sweep from new points beside them. Faces in
  Polygon mode sweep the outline of their region (shared edges once);
  branching profiles are refused with a message.
- **DUP-Q04 Clone Scale and Rotate** (spec v1.2, DQ-13 pending a hand
  check). Built as compounding per-step factors: copy *i* is sized
  Scale^*i* and turned *i* × Rotate about its own centre, nothing random.
- **DUP-Q05 Click away (DS-34).** Lathe and Radial Array: a click away from
  the handle moves the axis of the current sweep there; no second sweep
  (Jason, 2026-11-08, after the result was swept again). Differs from
  spec v1.3's DS-34, which still says a new placement: needs the spec
  updated to Jason's call. Clone: a new drag
  starts a new row (the previous one stays as its own undo step). Mirror
  ignores later clicks; Array's left-drag is spacing (AR-21).
- **DUP-Q06 Item mode details** (provisional). Copies go right after their
  source in the Items list with the source's parent; Replace Source moves
  the source item itself into slot 0; random scale/turn and non-uniform
  scale on a rotated item are decomposed approximately (no shear).
- **DUP-Q07 Handle tooltips** (UIC-05): built to DS-38 (shown at once,
  beside the pointer, no hover delay yet).
- **DUP-Q08 Detriangulate settings** are remembered across restarts with
  the Subdivide settings file (UIC-95). It runs in any mode (whole mesh
  outside Polygon mode, DT-11) and in Polygon mode selects the quads and
  leftover triangles (DT-26), even when nothing was selected.

## Shader layer menu (shader layer menu v0.1, 2026-11-09)

- **SLM-Q01 Editor colours** (merge, 2026-11-09). The menu's Editor Color
  uses note 10's 17 named colours (editor_color.rs) rather than the spec's
  12; the colour stays the row's own and isn't linked by instances.
- **SLM-Q02 Paste placement** (spec [?]). Directly above the selected row
  in its parent; with nothing selected, below the Base Shader like Add
  Layer. Pasted names follow the Duplicate rule ("(n)").
- **SLM-Q03 Copy/Paste of an instance** (provisional). Like Duplicate: a
  plain layer with the source's values. A copy of a Library item pastes as
  an ordinary group; Duplicate of a Library item stays in the Library.
- **SLM-Q04 Paste Values** (spec [?]). Copies the Layer block (Enable,
  Opacity, Blend, Invert) and every type setting; name, position, Texture
  Locator and editor colour stay. Type match is by type name, so Noise →
  Noise but not Noise → Checker.
- **SLM-Q05 Change Type naming** (spec [?] allows it). "Layer" becomes
  "Layer (2)" as measured, but a layer still named after its type takes
  the new type's name ("Constant" → "Gradient"). Instances can't change
  type; changing a source changes its instances' type too.
- **SLM-Q06 Instance links** (provisional). Every setting is linked
  except the eye (Enable), which stays the row's own. Colour components
  are separate settings; lists of keys (gradients) are one setting. An
  instance shares its source's Texture Locator unless it overrides that
  setting.
- **SLM-Q07 What can be instanced** (provisional). Materials, Shaders and
  texture layers. Groups, Folders, Render Outputs and references can't;
  a texture's masks aren't instanced with it. Create Instance on an
  instance links to its source.
- **SLM-Q08 Revert to Source** (spec: Operandi's choice). Overridden
  settings show their label in italics; right-click the label for Revert
  to Source; "Revert All to Source" under the instance's header drops all
  overrides. Deleting an instance leaves the source (assumed).
- **SLM-Q09 Instance file storage** (provisional). Files keep the link and
  the list of overridden settings, and also the instance's current values;
  on load every non-overridden value is taken from the source again, so
  the result is what "only the overrides" would give.
- **SLM-Q10 Library masks** (spec [?]). A group keeps its mask when it
  goes into the Library; the Library row's tooltip names it.
- **SLM-Q11 Deleting a Library item with references** (spec [?]). Yes /
  No / Cancel: Yes De-References them first (they stay as real copies), No
  deletes them too, Cancel changes nothing. A plain Delete from a script
  deletes the references too.
- **SLM-Q12 Lock Preset** (provisional). Locked items refuse every edit
  to their layers (settings, names, order, adding or deleting inside) with
  "<name> is locked: Unlock Preset to edit it"; their Properties are
  greyed. Deleting the whole item and changing row colours still work.
- **SLM-Q13 Reference rows** (provisional). A reference has its own eye
  and name; turning its eye off turns the referenced layers off there.
  It can't sit inside the Library, and a group holding a reference can't
  go into the Library (De-Reference first). Loading a material preset onto
  the Library heading isn't built yet: load it into the tree, then drag
  the group onto the Library.
## Item editor colours (note 10, 2026-11-09), provisional

- **IC-Q1 LXO — answered** (research, 2026-11-09): an item tag `COLR`
  with the lower-case name; missing or "none" is none; unknown names
  ("teal", "gray") are none, also for `item.editorColor` and native
  files. Built: Operandi's LXO export writes COLR on coloured meshes and
  both LXO readers take it back; COLR on any other item type (locators,
  materials) is accepted, but those items aren't imported yet, so their
  colour is dropped with them.
- **IC-Q2 Select popover Group action** is still greyed (it was before
  this work); Select, Unselect and Hide act on the colour matches.
- **IC-Q3 "(none)" in the By Color dropdowns** filters or selects the items
  with no editor colour.
- **IC-Q4 Groups tab.** Member rows carry the mark and the Editor Color
  menu; group rows themselves have no colour (groups aren't items).
  Schematic node outlines come with the schematic.

## Channel light and Reset to Default (CH-Q1 answered, 2026-11-09)

- **CH-Q1 answered** (Jason, 2026-11-09): show the default/changed light
  now with right-click Reset to Default. Built as above.
- **CH-Q2 Coverage.** Only rows that declare a default show a light:
  Preferences, Item Display/Assembly, the camera rows that had one, and
  now Shader Tree layer channels. Light, camera and procedural texture
  rows need their defaults declared (moves with the channel registry,
  F1).
- **CH-Q3 What "default" means for a layer.** A layer's lights compare
  with the values Add Layer gives that type (a texture keeps its image or
  map); the Base Material compares with the full material defaults.

## Viewport image textures (2026-11-09, branch viewport-image-textures), provisional

- **VIT-Q01 Bicubic filtering.** Starting state: an Image Map with
  Filtering = Bicubic. The viewport samples it bilinear (with mipmaps);
  renders use Cycles' cubic. Unclear whether the realtime view should
  match cubic exactly.
- **VIT-Q02 Gradient Geometry inputs in the viewport.** Starting state: a
  Gradient on Incidence / Slope / Camera Distance / Back Facing / Screen
  X/Y/R (or a Vertex Map attribute, or Occlusion) blended with an image.
  The viewport reads them as the CPU fold does (0, 0, 1: no view, no mesh
  attributes, nothing around the point). Should the realtime view use the
  viewport camera and the mesh's vertex maps instead?
- **VIT-Q03 Several procedural patterns with an image.** Starting state:
  one surface whose colour reads an image and two different procedural
  patterns. One pattern per surface is evaluated per corner and passed to
  the GPU; with two or more the surface keeps the average-colour path.
  Is per-pixel procedural drawing wanted in the viewport?
- **VIT-Q04 Image paths in saved scenes.** Native scenes keep image paths
  as written (an absolute path, or one relative to the working folder);
  nothing resolves them against the scene file's folder. The fixture
  stores repository-relative paths, so QA uses a copy with absolute paths.
- **VIT-Q05 Command names for scene images.** Reload Image now runs
  through `image.reload <image name|file path|all>`, and `image.list`
  reports the scene's images (UIC-160..164). The reference name map has
  no entry for either, so the names are Operandi's own `<domain>.<verb>`
  (provisional). Reload changes no scene data, so it adds no undo step.

## Planar texture placement (planar-drag, 2026-11-09)

Built first from a coordinator brief, then cut back to the Planar behaviour
spec (2026-11-09) on Jason's word "just do the modo way": there is no
dedicated drag; a texture is placed with the ordinary Move / Rotate / Scale
/ Transform tools on its Texture Locator. Code: `operandi-core/src/
planar_texture.rs`, `operandi-app/src/uv/planar_texture_ui.rs`, the gizmo in
`camera_light_ui.rs`. Starting state for all: a mesh with a texture layer
whose Texture Locator is Planar, Item mode.

- **PD-Q01 Target.** The layer target is the locator of the *one* texture
  layer selected in the Shading panel (any projection); with several
  texture layers selected, none.
- **PD-Q02 Selecting the layer selects its locator (spec: the layer makes
  its locator the item tools' target, as if the locator were selected).**
  Selecting one texture layer in the Shading panel runs a plain
  `select.item` of its locator, the same as clicking it in the Items list,
  whether or not a tool is active: a live Move/Rotate/Scale/Transform
  moves to it, and one started afterwards (W) starts on it. Only on a
  *change* of that layer selection, so clicking the mesh afterwards still
  selects the mesh. Items mode only (spec: in vertex/edge/polygon modes
  the tools act on the mesh as usual; the plane still draws but isn't the
  target), so there the item selection is left alone. A hidden or locked
  locator isn't selected.
- **PD-Q03 Side grabs — removed** per Jason 2026-11-09 ("just do the modo
  way"): the spec has no dedicated drag.
- **PD-Q04 Corner grabs — removed** per Jason 2026-11-09 ("just do the
  modo way").
- **PD-Q05 Inside-square slide — removed** per Jason 2026-11-09 ("just do
  the modo way"); the Move tool moves the locator. No UIC-76 break remains,
  and the Ctrl (F1) slide test went with it.
- **PD-Q06, PD-Q09, PD-Q10 — moot** (they were about the grabs): one undo
  step per drag is now simply the item tools' own behaviour.
- **PD-Q07 World Coordinates off.** The render places such a locator in
  each surface item's own space. The plane now draws there, through the
  *host*: the first visible mesh (item order) with a polygon a layer using
  the locator applies to. With several surfaces at different places the
  texture shows on each, but the plane is drawn on the host only. No host:
  world space as before.
- **PD-Q08 Tool handle vs plane (World Coordinates off).** The spec says
  the tool handles align to the locator's rotation with World Coordinates
  off. Operandi's Move/Rotate/Scale handle sits at the locator item's own
  world position and follows the action-axis setting as for any item, so
  with the host away from the origin, or turned, the handle and the drawn
  plane are apart. Not built yet (the item tools don't know about render
  space).
- **PD-Q11 Tooltips — removed** with the grabs (per Jason 2026-11-09).
- **PD-Q12 Commands (UIC-160..165).** Names from the reference name map,
  in core's command registry (`command_registry.rs`, run by
  `command_exec.rs` for the command line, scripts and the MCP bridge
  alike): `transform.channel name:<channel> value:<v> [item:<id>]`
  (Transform Channel), e.g. `transform.channel name:scl.X value:2`; value
  `?` reads the channel (UIC-163), as `item.channel` does. While
  Move/Rotate/Scale/Transform holds that Texture Locator alone, the core
  turns it into a tweak of that tool (one undo step inside it, the tool's
  offset kept), the same step a Scale-handle drag makes; idle it is the
  ordinary Item Transform step. `item.transform` (registry-2's
  Operandi-only command, typed and bridge) takes the same route. Moving
  the tool to the layer's locator (PD-Q02) is the map's `select.item
  item:<id>` (Select Item); `item.select` stays as a deprecated alias.
  Provisional: (a) the channel names pos.X/Y/Z, rot.X/Y/Z, scl.X/Y/Z are
  the ones Operandi's LXO files already use, not a channel list from the
  map; rot is the item's stored Euler angle in radians (`90deg`
  accepted). (b) select.item's `mode` and `mask` are accepted and
  ignored; transform.channel's `mode`, `filter` and `replace` are refused
  ("not supported yet"), as item.channel's mode is; the map gives no
  values for them. (c) No macro recorder yet (UIC-161). (d) Registry-2
  refuses typed and bridge commands while a tool is active ("the person at
  the keyboard wins"). Typed at the keyboard, select.item,
  transform.channel and item.transform are let through while a
  Move/Rotate/Scale/Transform is live in Items mode (they join it); an open
  dialog or a mouse drag still refuses them. Scripts and the MCP bridge
  still wait for the tool to close, so a script can't join a live tool.
- **PD-Q13 Plane drawing (spec).** Whenever the locator or its layer is
  selected, tool or not: the outline at Size in the selected-item colour,
  1 px; a line from the centre along the projection axis, 25 % of the
  smaller in-plane side; an "up" tick on the middle of the +V edge pointing
  outward along +V. Provisional: the spec doesn't give the tick's length;
  it is 10 % of the smaller in-plane side. The locator's own three short
  axes still draw as before (TL-Q20). With Show Texture Locators on, the
  unselected ones keep the locator colour.
- **PD-Q14 Size clamp (spec: 0.001 m).** Every path stops each Size axis
  at 1 mm from zero, keeping its sign: the item tools' preview, a typed or
  scripted `transform.channel` / Item Transform, the Texture Locator
  panel (its Size fields now start at 0.001), Apply Scale and Auto Size.
- **Not built from the spec:** snapping for the item tools on a locator
  follows whatever they do for any item; nothing locator-specific was
  added.

## Environments (2026-11-09, branch environments), provisional

- **ENV-Q-OP1 Channel names.** The general value setter (`item.channel`)
  needs each environment setting's channel name. The specs give UI names
  only, so `environment.rs` uses provisional short names (`intensity`,
  `visCamera`, `zenColor`, `skyExp`, `fogType`, …; `ITEM_CHANNELS` and
  `MATERIAL_CHANNELS`). Which names does the reference use for the
  Environment item and the Environment Material?
- **ENV-Q-OP2 LXO environments.** LXO import skips lights, cameras and
  environments today (scene/shader state). Starting state: an LXO with an
  environment and envMaterial. Which of their channels should map onto
  Operandi's Environment (channel names and units)? Until then an imported
  scene gets the default environment.
- **ENV-Q-OP3 Environments in the Item List.** *Answered (Jason,
  2026-11-09; ENVIRONMENT-PLACEMENT §1):* not in the Item List under any
  filter; only in the Shader Tree's Environments section. An item type
  with no transform doesn't go in the Item List. Done on branch
  env-not-in-items (`Item::in_item_list`).
- **ENV-Q-OP4 Old files.** Native files before version 33 that have a
  camera or light get the default environment on load (they were made in
  the app); bare scenes without lights don't. A scene with no environment
  on purpose is written as version 33 so it stays without one.
- **ENV-Q-OP5 Physically-based Daylight in the CPU/viewport colour.** The
  viewport and the Rust reference draw it as the 4 Color Gradient of its
  colours until a sky model is chosen for them (Q-ENV1).
- **ENV-Q-OP6 Blend modes over an environment.** Starting state: a texture
  layer under an environment with Blend Mode Subtract, Color Dodge,
  Color Burn, Soft Light, Divide, Hard Light or a normal-map blend.
  Add, Multiply, Screen, Difference, Darken, Lighten and Overlay mix as
  Cycles' Mix Color does; the others blend as Normal for now. Should they
  match the surface blends exactly?
- **ENV-Q-OP7 Procedural and Gradient layers under an environment.** They
  can be added and saved, but renders draw only Constant and Image Map
  environment layers today. Gradient inputs that depend on a surface
  (incidence, slope…) have no meaning on the sky: which inputs apply?
- **ENV-Q-OP8 Image orientation.** Spherical about Y: u = 0.5 +
  longitude/360° with longitude from +Z toward +X, v = 0.5 +
  latitude/180°, as the locator spec. The locator's rotation turns the
  image; the environment item has no transform (ENVIRONMENT-PLACEMENT
  §2). Position and Size are ignored.
- **ENV-Q-OP9 Old environment transforms (ENVIRONMENT-PLACEMENT §2).**
  Scenes and presets saved before env-not-in-items could give an
  environment a transform, a parent or children. On load they are dropped,
  not folded into the layers [chosen]: the Environment Material's
  gradients have no placement of their own, and image layers' locators
  can be shared with other layers, so folding would turn those too. A
  child is unparented where it stands. Renders never applied anything
  else.
- **ENV-Q-OP10 Item > Create Environment placement (§3.5).** The spec puts
  it right after Create Backdrop, but Operandi's Item menu has no Create
  Backdrop (backdrops come from Add Item in the Items list). Create
  Environment stays the Item menu's first entry. Should Item get a Create
  Backdrop entry?
- **ENV-Q-OP11 Environment selection and the Item List (§3.3).** Clicking
  an Environment row makes the environment the item selection (so
  item.* commands, Delete and the Properties panel reach it); mesh items
  are deselected, as clicking an item elsewhere does. The Item List shows
  no environment rows, so nothing there is highlighted. Is "Selection
  doesn't touch the Item List" meant to keep the mesh selection instead?
  Environment Material and environment layer rows select one at a time.
- **ENV-Q-OP12 Environment row menus (§3.4).** Presets is greyed: presets of
  one environment aren't wired (File > Save Environment Preset… saves every
  light and environment). The Environments header's own right-click menu
  keeps one entry, Create Environment (item.create environment); the spec
  lists no header menu.

  latitude/180°, as the locator spec. The environment item's rotation and
  the locator's rotation both turn the image [chosen]; Position and Size
  are ignored.

## 3D mouse stage 1 (branch spacemouse-1, no spec)

- **SM-Q01 Direction of each motion.** The puck moves the scene ("object"
  feel): push right, the scene goes right; lift, it rises; pull toward
  you, it comes closer; twist and tilt turn it the same way. Confirmed by
  Jason on a SpaceNavigator through 3DxWare (2026-11-09) for every motion;
  the sideways tilt (roll) was backwards and is flipped. A camera ("fly")
  feel could come later as an option.
- **SM-Q02 Rates.** Full deflection orbits 2 rad/s, pans one view
  distance per second and zooms e^1.5 (about 4.5×) per second, times
  Speed; linear past a 5 % dead zone. No response curve yet.
- **SM-Q03 Roll.** Sideways tilt banks the view only with Roll with
  Sideways Tilt on (off by default, as a mouse orbit never rolls).
- **SM-Q04 Which windows react.** Only while Operandi is the focused app;
  the hovered main-window view, else the active view. Floating view
  windows and the Preview aren't targets yet.
- **SM-Q05 3DxWare value range.** Through the driver, full deflection is
  taken as ±512 and rescaled to the raw-HID ±350, so both feel alike.
  Measured 2026-12-02: with ±1024 assumed, a SpaceNavigator through
  3DxWare topped out at ±51 % in the
  Preferences readout, while a SpaceMouse Enterprise on Windows (raw HID)
  reached ±100 %. `OPERANDI_SPACEMOUSE_LOG=<file>` logs the first states.
- **SM-Q06 How the driver's settings combine with ours.** 3DxWare applies
  its per-app speed, axis flips and disabled axes first; Operandi's Speed
  multiplies that and its Invert flips it again. The driver knows Operandi
  by its process name (the executable name), not the bundle ID: the
  client API takes a name.
- **SM-Q07 3DxWare's own button actions.** Operandi asks the driver for
  every button (button mask all), so 3DxWare should hand presses to
  Operandi instead of running its own assignment. To confirm on the live
  puck that a button with a 3DxWare action does only Operandi's shortcut.
- **SM-Q08 Push/pull zoom missing on Windows.** A tester with a SpaceMouse
  Enterprise on Windows (raw HID, 2026-12-01) can pan and orbit but never
  zoom. Not reproduced (no Windows puck here); the zoom code is covered by
  tests, so the push/pull axis probably never arrives. Built: live Cap
  Pushes / Cap Turns readouts on the 3D Mouse page to show what arrives,
  and Zoom With (Push/Pull default, Lift/Press) as a workaround.
  Provisional until the tester's readout says which it is.

## Slider min/max labels (ui.slider_min_max_labels, approved change to UIC-90)

- **MINMAX-Q01 Guard limits.** Some fields clamp to huge values only to stop
  runaway input (±1e6, ±1e9). Built: limits at ±1e6 or beyond count as open,
  so those fields get no labels. Provisional; is there a better cut-off?
- **MINMAX-Q02 Fields in grids.** Value boxes laid out in an egui grid (the
  colour picker's channel rows, the image viewer, the input map editor)
  draw their labels under the box, but the grid doesn't grow its row for
  them, so they may overlap the next grid row. Built as is; to check in the
  GUI pass and give those rows the extra height if it looks wrong.

## Tool activation (specifications/tool-activation/TOOL-ACTIVATION.md)

- **TA-Q01 Shift+click: does it change the selection?** Shift+click (or
  Shift+drag) with Polygon Bevel on keeps the current bevel and starts a
  fresh one, values reset, on the current polygon selection (Jason,
  2026-11-09). Built: the selection stays as it is (the caps). Provisional.
  Also provisional: the trigger is Shift+press anywhere off the handles (on
  a face or not), as the older Shift-click continue was.
- **TA-Q02 Polygon Bevel with nothing selected. Resolved (TOOL-ACTIVATION
  v1.2):** keep PB-O-01, it bevels every polygon, as the code does. With
  live panel edits that happens on the first edit. Provisional until Jason
  checks it in the GUI (BLQ-15).
- **TA-Q03 Reset, Recall and Profile before any edit.** Built: only a value
  edit (typed or dragged) makes Bevel live; Reset Tool Attributes, recalling
  a tool state and picking a profile before any edit only store, as before.
  Provisional.
- **TA-Q04 Undo after Drop. See TA-07 (TOOL-ACTIVATION v1.2, provisional).**
  Inside the tool each edit, drag and Shift+click undoes on its own (tool
  stays on). Once dropped, switched or cancelled, each bevel of the session
  is one undo step: every bevel closed by Shift+click / Shift+drag, then the
  open one (on Cancel the open one is thrown away).
- **TA-05 follow-up (not built).** Polygon Extrude's panel Apply button
  that extrudes with the panel values without a viewport click.

## Viewport shading (VS, 2026-11-09)

- **VS-Q01 Material colours in the shaded styles.** The spec gives values
  for the default grey only. Built: Solid, Shaded, Texture, Default and
  Advanced multiply the material colour (factors = target ÷ 204, so default
  grey hits the targets; Shaded therefore still shows material colours).
  Gooch, Cel and Reflection ignore the material and use their fixed colours.
  Provisional.
- **VS-Q02 Vertex Map's wire.** Not in VS-1's list of eight styles, so it
  keeps the light Wireframe colour. Provisional.
- **VS-Q03 Reflection brightness and blur. Resolved (spec v1.1):**
  Reflection is a camera-fixed matcap looked up by the view-space normal.
  Built with Blender's clay_studio matcap (bright top, warm middle, cool
  rim), diffuse + specular, 32×32, sRGB-encoded with no other exposure
  change; the world HDRI and its blur are gone. The matcap choice is by eye.
- **VS-Q04 Advanced highlight width.** "Small, tight": Blinn-Phong exponent
  100, strength 0.14 (peak 251 measured). Default peaks at 215 rather than
  ~211 (one shared 45° light, as allowed). Provisional.
- **VS-Q05 Advanced ambient default.** Ambient Intensity now defaults to 44 %
  (90 on default grey, target 89). Saved views that stored 62 keep 62.
  Provisional.
- **VS-Q06 Cel (and Gooch) in Top/Right views. Resolved (spec v1.1):**
  both are fixed to the camera, with Cel's eye the real direction to the
  eye per pixel, so Top and Right look like Front and the outline follows
  the silhouette. Cel's spot threshold is now N·H > 0.94.
- **VS-Q07 Selection over the display styles (Jason, 2026-11-10).** Built:
  the style shades first, then the highlight (selection, symmetry
  selection, locked, rollover) goes on top: the highlight colour times how
  bright the style made the default grey. In the lit styles that equals
  the old look exactly. In Gooch, Cel and Reflection the brightness only
  follows the style from 45 % up (`MARKED_FLOOR`, by eye), so dark tones
  don't bury the selection. Vertex Map keeps its own tint. Provisional.
- **VS-Q08 Reflection matcap choice (Operandi extra, Jason 2026-11-10).**
  Viewport Properties > Advanced > Reflection: Matcap (8 built-in Blender
  matcaps or Custom Image), Matcap Image (path) and Load Image…, all
  running `operandi.view3d.matcap` (Operandi-only, not an undo step like
  the other view3d settings). Saved per view; custom images by path.
  Default Full Metal (Jason picked "the metal one", 2026-11-10; one line,
  `matcap::DEFAULT`); views saved before matcaps existed load with it too.
- **VS-N01 Naming deviation: the Reflection style is called Matcap
  (Jason approved, 2026-11-10).** The reference name is "Reflection".
  Operandi shows "Matcap" in the Display menu, the Shading Style list, the
  view header and the Viewport Properties > Advanced section (rows Image,
  Custom Image, Load Image…). `view3d.shadingStyle Reflection`, the pie
  menu's "Shading Reflection" and the MCP bridge's `reflection` still work;
  saved views and presets are unchanged on disk (the style is stored as
  before).
- **VS-Q09 Show Wireframe in Item Mode, off (viewport-display spec
  2026-11-03; Jason, 2026-11-10).** The spec says only what "on" does
  (every shown mesh draws its wire in Item mode). With the default Uniform
  overlay, "off" changed nothing, and the wire always showed. Built: in
  Item mode the plain wire draws only when the box is ticked; component
  modes keep the group's overlay; Wireframe style is unaffected.
  Provisional, while the spec side checks what the reference does with the
  box off. Main had the same behaviour before this change.
  **Answered by VS-6 (spec v1.2, 2026-11-11):** off hides the plain wire
  in Item mode even with the overlay on; the box and Colored are the
  defaults. Built on branch item-mode-wire.

## Items list eye hides children — 2026-11-10 (branch group-eye-children)

Built from GV-01..06 (behaviour notes, 2026-11-10): an eye click with
Auto Hide Child Items on (now the default) hides the item and its subtree
through it ("all off", `Item::hides_children`, native v35), the children
keeping their own eyes; off, only the item. Ctrl/Cmd+click is a plain
click; any parent, not only Group Locators. Answers ITEM-Q02.

- **GEYE-Q01 Shift+click and Alt+click on a parent's eye** (provisional):
  Shift is a plain click; Alt+click solos the item with its subtree, every
  other row hidden on its own (a hidden ancestor of the soloed item turns
  to a plain off so it draws). Unverified in the reference.
- **GEYE-Q02 Child eye under a hidden parent** (GV-05, Operandi's call):
  drawn faded; clicking it toggles the child's own eye and it stays hidden
  until the parent shows. Does the reference draw or allow this?
- **GEYE-Q03 Eye sweep** (provisional): a drag down the eye column uses
  the same rule per row; hiding a parent and its child in one sweep also
  turns the child's own eye off.

## Delete an edge loop — 2026-11-10 (branch claude/project-thread-byrc95)

Jason, 2026-11-10: selecting an edge loop and pressing Delete should remove
the loop, merge the polygons on either side and remove the points left
over, leaving valid geometry. Built: Delete / Backspace over a viewport in
Edge mode run Edge Remove (`edge.remove`); with the Items list focused they
still delete items. Edge Remove itself now takes out leftover points.
Jason then widened it: Delete removes the selected elements as a general
rule. Over a viewport the keys run the name map's `delete` command. A
deleted point takes every polygon using it, leaving one hole edged by the
untouched outer ring (eight-sided around a quad-grid point, no triangles;
Jason, 2026-11-10, not Vertex Remove's diamond). Deleted polygons go and
so do the points only they used. Edges run Edge Remove; Item mode runs
Delete Item (supersedes PAR-012's Items-list-only
reading). The `delete` line still has to reach
`specifications/command-names/MODO-NAMES-SUBSET.txt` through the spec path.

- **Delete vs Backspace** (Jason, 2026-11-10, later the same day): forward
  Delete (fn+Delete on Mac laptops) runs `delete`, which also takes the
  points left unused; Backspace removes edges and polygons but keeps their
  points (Edge Remove, Remove; CMD-E-01, REM-001). Points: both keys run
  `delete`. Edge Remove itself is back to keeping points.
- **ER-Q01 Which points does Delete take out?** (provisional) A point of a
  removed edge goes when no polygon uses it any more, or when it is left
  between exactly two interior edges (as all along a removed loop). Border
  points stay (CMD-E-01/02 measured only points that keep other edges), as
  do points on a polyline and any point whose removal would leave a polygon
  under three sides. Does the reference also take out a border point left
  between two border edges (the strip's 1–4 case)? Since issue #5
  (2026-11-23, provisional): a border point left between two border edges
  of one polygon goes when they run in a straight line (a loop cut's ends);
  a corner stays. Edge Remove still keeps every point.
- **ER-Q02 Delete in Polygon mode drops orphaned points** (Jason's
  leftover-points rule): unlike Remove (REM-001 keeps every point), Delete
  also drops points only the deleted polygons used. Points that were
  already unused stay.
- **Delete leaves no orphans** (Jason, 2026-11-15): forward Delete in Edge
  mode also takes every point it leaves with nothing attached, such as the
  far corners of a lone quad or triangle that goes when its edge's points
  leave it. Backspace (Edge Remove, Remove) still keeps points.
- **ED-Q01 Delete on a polyline span (provisional).** A selected edge of a
  polyline (a stray edge with no polygons) was refused ("Remove dissolves
  interior edges"). Delete now cuts the span out: an open line splits there,
  a closed line opens there, a piece left with one point goes, and points
  left unused go. Start: an open line 0-1-2-3, Edge mode, span 1-2 selected,
  Delete. Does the reference split the line, delete the whole line, or
  refuse? Backspace (Edge Remove) still refuses on lines.

## Pen tablet (pen tablet plan stages 1–2, SC-45, SC-62)

- **PTQ-01 Pressure source on macOS.** winit 0.30 (eframe 0.33) reports no
  pen pressure, tilt or eraser on macOS, so Operandi reads them from AppKit
  in its existing `sendEvent:` observer (no new monitor, no vendor SDK, no
  new crate). Only events AppKit marks as tablet events carry pen values;
  plain mice and trackpads (including Force Touch pressure) stay at full
  pressure, so mouse sculpting is unchanged [chosen]. Windows and Linux
  always report a mouse at full pressure until they get their own reader.
- **PTQ-02 Pressure Curve shapes.** Soft = p^0.5, Linear = p, Firm = p^2
  [provisional]. The curve is applied once where samples arrive, so every
  later user of pressure sees the curved value.
- **PTQ-03 Low Pressure threshold.** With Smooth Mode = Low Pressure a dab
  under 35 % pressure smooths (at Smooth Amount, its pressure stretched over
  0..1 below the line), a harder one sculpts at its own pressure
  [provisional]. The undo label stays the brush's ("Push Stroke"), as the
  stroke is still that brush. Move ignores Low Pressure (it grabs).
- **PTQ-04 Pressure Sets Brush Size.** Lives in Preferences > Input > Pen
  Tablet with the curve and the eraser (not in the Sculpt tab), off by
  default. Size = brush size × pressure, never under 5 %; dab spacing
  shrinks with it so small dabs still join [provisional]. Strength follows
  pressure either way (SC-45).
- **PTQ-05 Low Pressure greyed.** The Smooth Mode entry greys until a pen
  has come near the tablet (a proximity event or any tablet point) in this
  session, not until "a tablet is attached": macOS has no event for an
  idle attached tablet. A setting saved as Low Pressure still loads; with a
  mouse (full pressure) it sculpts as Shift Key would without Shift.
- **PTQ-06 Eraser end.** Read at the press like the modifier keys (SC
  section 7): Invert (default) = Ctrl, Smooth = Shift; held keys still add
  their own effect. Only sculpt strokes use it; elsewhere the eraser is an
  ordinary left button.
- **PTQ-07 Pressure keys.** The preferences use the automatic group keys
  `input.pen_pressure_curve`, `input.pen_eraser_action` and
  `input.pen_pressure_size` (snake case like the other group fields), not
  the camel-case names sketched in the plan. Rename when the reference name
  map has entries for them.

## Absolute Scaling (snaps-precision-2026-11-10 part A)

- **ABS-Q01 (spec Q1) popover.** Which modifier opens the window as a
  popover isn't known, so only the floating window is built.
- **ABS-Q02 (spec Q2) flat axes.** Answered (Jason, 2026-11-10): every mode
  leaves a zero-size axis alone; Uniform with a zero-size Uniform Axis does
  nothing and says so. Cases 11, 13, 17, 25, 29, 34 have Operandi answers.
- **ABS-Q03 (spec Q3) selection after.** The reference adds the working
  set to the vertex selection. Not done: the selection is left exactly as
  it was [provisional].
- **ABS-Q04 (spec Q4) Orient frame.** The frame is the smallest-volume box
  (then smallest surface) among the world axes and frames built from pairs
  of the selection's edge directions and polygon normals; sides are named
  after the world axis they lie closest to, a 45° tie going to the longer
  side first (case 37). AS-18 (flat turned square): Operandi fits the square
  (1 × 1 × 0) and Uniform scales it; the reference did nothing
  [provisional].
- **ABS-Q05 (spec Q5) undo.** One step per press; Grab Size records none.
- **ABS-Q08 (spec Q8) script arguments.** `scale.absolute`'s optional
  arguments become the window's values for that press and after, then the
  press refreshes them as the buttons do [provisional]. Centers take
  center/high/low, an index, or the stored names (highX, lowY).
- **ABS-Q09 (spec Q9) hidden/locked geometry.** Measured like any other
  point; the usual element protection keeps it from moving [provisional].
- **ABS-Q10 window layout.** X, Y, Z and the three Centers are one row
  each (UIC-110), not three fields on one row. The open state isn't kept
  across restarts (A2 says persistent; UIC-73) [provisional].
- **ABS-Q12 Origin centre (Operandi addition, Jason 2026-11-11).** X/Y/Z
  Center also offer Origin: that axis scales about the item's origin (0 in
  the mesh's own coordinates), so the geometry doesn't slide off the
  origin. Script value `origin` (or `originX` etc.). Not in the reference.
- **ABS-Q11 item transforms with several meshes.** Each mesh's points are
  combined in its own local coordinates (A4); with differently placed items
  the shared box mixes spaces. Only same-transform items were measured
  (case 38).

## Snaps and Precision panel (snaps-precision-2026-11-10 v1.2)

All of these are the spec's [guess] defaults or my own; Jason corrects later.

- **SPQ-01 Snapping state.** A preset turns snapping on and leaves it on;
  its button again drops the tool; another preset swaps (spec Q2 guess).
- **SPQ-02 Geometry Snap mode.** Operandi's snapping has Vertex and Grid
  targets only, so every preset snaps to vertices (no edge or polygon
  centres or nearest points yet). Tightness 15 px isn't applied; the user's
  Inner/Outer Range are.
- **SPQ-03 Element centre.** The four handle presets wait for one click on
  a vertex, edge or polygon (Auto Center pick): centre = its middle, axes
  Z = its normal (a point's or edge's: the average of its polygons'). The
  click isn't snapped. The previous action centre comes back when the
  preset's tool goes.
- **SPQ-04 Scale/Size Absolute handles.** Per axis a base circle at the base
  length and a scale square at base × factor; factor = (B − centre) / base
  along the axis, at least 0.001 (no mirroring by drag). Ctrl on a square
  scales all axes alike. Where the two coincide the base is picked first,
  then the square. Scale Absolute keeps the plain Scale handles too.
- **SPQ-05 Planar Rotate.** Axis = the clicked element's normal (the frame's
  Z). Rest handle starts at the frame's +X, 96 px out; the rotate handle 60
  px. Moving the rest handle keeps any turn so far. Ctrl steps by Rotation
  Snap Angle.
- **SPQ-06 Planar Rotate Snap Axis.** Start/end handles start on the axis
  either side of the centre; once both are dragged the axis runs start →
  end through the centre. Setting an axis after a turn keeps the turn as
  its own step.
- **SPQ-07 Advanced Handles.** One-way set of the selected tool handle
  style (greyed while Advanced). Advanced now means: plain Rotate also
  shows the planar rest/rotate handles (about its Z). No View ▸ Tool
  Handles menu yet (Preferences > Tool Handles has the setting).
- **SPQ-08 Menu.** Edit ▸ Snapping order: Snaps and Precision, Snapping
  Options…, divider, Snapping. Mesh Constraints isn't built, so it isn't
  listed. The panel doesn't reopen after a restart (§2).

## Text fields keep their keys — 2026-11-10 (branch text-field-keys)

- **TFK-Q01 Tab in a lone text field.** UIC-51 covers numeric fields; Jason
  asked (2026-11-10) for Tab to reach text fields too. A field with no other
  field in its panel (search boxes, the command line, an inline rename)
  keeps focus on Tab, and Tab does nothing there [provisional]. Should Tab
  leave the field instead?
- **TFK-Q02 Cmd shortcuts while typing.** Every shortcut is off while a
  field has focus, Cmd+S/Cmd+W included, as before for listed fields; the
  field's own Cmd+A/C/V/Z still work [provisional]. Should Save work while
  typing?

## Booleans stage 1 — 2026-11-11 (branch booleans; spec booleans/BOOLEANS.md)

- **BOOL-Q1 Last Selected** (spec Q1). Built as recommended: within the
  active mesh, every connected piece holding a selected polygon is the
  driver and the rest is the target [provisional]. Needs Polygon mode with a
  selection; Include Children is greyed there.
- **BOOL-Q3 Open input** (spec Q3). Refused with one notice naming the item
  and the problem (open edges, edges with more than two polygons, polygons
  facing opposite ways, inside out, passing through itself, curves) and a
  **Select Problem Edges** button [provisional]. **Close holes and retry**
  isn't built: Operandi has no hole-fill command yet.
- **BOOL-Q4 Engine disagreement.** Every boolean also runs boolmesh; when its
  volume or extent differs from Manifold's by more than a millionth of the
  inputs' size, nothing changes and the status line says the engines
  disagreed. Should that be a notice like the refusals instead?
- **BOOL-Q5 Not built yet.** BOOL-30 named result sets (Intersecting Edges,
  Polygons from Geometry/Driver Surface), BOOL-22 progress bar and Esc
  cancel (the boolean runs in one go), Solid Drill, Axis Drill, Curve
  Boolean and the procedural versions (later stages).
- **BOOL-Q6 Locked or hidden elements** on the target: refused ("unlock and
  unhide them first") [provisional]. Should a boolean keep them instead?
- **BOOL-Q7 Corner data on new points.** UV maps blend within the source
  polygon (barycentric in its triangle holding the point). Corner weights,
  colours, normals and legacy per-polygon UVs can't be interpolated by the
  shared rebuild yet, so a mesh with those on cut polygons is refused
  ("nothing changed").
- **BOOL-Q8 Add and other tools.** Add's result is deliberately non-manifold
  (four polygons on each crossing edge). It is recorded as an admitted
  exception, so tools that refuse non-manifold meshes refuse it until it is
  cleaned up.

## Render item settings — 2026-11-11 (branch render-item, spec render-item-2026-11-11)

- **RI defaults (spec v1.2).** New scenes: Maximum Quality 64, Noise
  Threshold 10 % (Cycles 0.1), depths 8 / 4 / 8, Preview Convergence
  Target 97.5 % and Max Render Time 5 min. Older scenes keep 16 samples,
  their threshold and Denoise, Cycles' 7 / 7 / 7, and a Preview with no
  target or time limit. Today Operandi passes Cycles its defaults (7 each)
  for final renders (RI-Q06).
- **RI-B01 Noise Threshold 0 %.** The spec says 0 % lets Cycles choose with
  adaptive sampling always on. Older scenes stored 0 meaning "adaptive
  sampling off", so 0 % stays "off" to keep them rendering as before
  [provisional]. New scenes start at 10 %.
- **RI-B02 Total bounces.** The mapping says max bounces = largest depth
  + 1. Built as the largest depth, so older scenes (Cycles' 7 / 7 / 7,
  total 7) render exactly as before [provisional]. Transparent bounces
  follow Refraction Depth as the mapping says (7 for older scenes, Cycles'
  own value).
- **RI-B03 Denoising.** RI-Q05 moves Denoise onto the Final Color output.
  Built as one switch: every Final Color output's Denoising row shows and
  sets it, with None or Intel Open Image Denoise only; other outputs keep
  their stored choice. Per-output denoising would need the render to
  denoise each output on its own [provisional].
- **RI-B04 Frame size presets and link.** RI-F03 asks for a value presets
  arrow (UIC-55) and a link (UIC-56). The shared form has neither yet, so
  Width and Height are two plain rows; the presets and link come with the
  form widgets.
- **RI-B05 Left for later.** Tier 1 Pixel Aspect Ratio, Render Region (and
  tying it to the render window's Region) and the frame presets; all Tier
  2 rows, Apply Preset (built-ins 16 / 64 / 512, 20 / 10 / 2 %) and QuickCam
  Resolution (RI-Q11). Film Back Preset still sets film only (CAM-Q04
  stays open).
- **RI-B06 User Channels and Tags tabs.** RI-10 lists them, but those
  tabs store their data on scene items and the Render item isn't one. Left
  off until they can hold the Render item's own data (UIC-117 exception:
  not built, so not shown).
- **RI-B07 Convergence Target.** RI-P01 says the Preview stops at this
  share of Maximum Quality. Built as a share of the Preview's own Samples
  (Preview Settings, the RP sample target), so the Preview keeps its own
  quality setting [provisional]. Max Render Time stops the Preview through
  Cycles' time limit and keeps the picture so far; F9 never uses either.

## Sculpt toolbox brushes — 2026-11-11 (branch claude/project-thread-09ebuw, spec sculpt-toolbox-2026-11-11 v1.1)

Built on the Blender-derived maths in `operandi-core/src/sculpt_blender`.
The spec's own open questions SCT-Q01..Q16 stand; these are the builds
chosen for them.

- **SCB-01 Fold profile (SCT-Q05).** Tip weight × a signed profile: −1 at
  the centre, 0 at half the radius (`FOLD_CROSSOVER`), +1 at the rim, where
  the tip fades it to nothing. Additive, along the Average normal
  [provisional].
- **SCB-02 Clay (SCT-Q06, Q07).** The plane is the surface at the press
  (sampled with Blender's plane sampler from the press positions) moved
  Level × radius along the Normal Mode direction (Average). Points below
  move toward it by Offset Amount × weight per dab and never past it, so a
  longer stroke doesn't build higher. Ctrl: the plane sits Level below and
  points above it are cut down [provisional]. Density Mode is shown but the
  plane is already the cap.
- **SCB-03 Smudge (SCT-Q08).** Each dab moves points by the pointer's step
  since the last dab, flattened into each point's tangent plane, × weight ×
  Offset Amount (Blender's Nudge). Ctrl reverses [provisional].
- **SCB-04 Scar (SCT-Q09).** Draw inward along the Average normal plus a
  pinch toward the stroke line (the axis across the stroke), at the same
  strength [provisional]. Ctrl: outward with the same pinch.
- **SCB-05 Flatten (SCT-Q10).** Brush Center: the plane through the dab
  centre with the surface normal, re-taken each dab; Mouse Down: the press
  centre and normal for the whole stroke. Inverted Flatten off: only points
  above the plane move (below stay put); on: only points below. Each dab
  moves a point Offset Amount × weight of the way. Ctrl pushes up (Draw
  along the Average normal) [provisional].
- **SCB-06 Pinches, Spin, Emboss (SCT-Q11, Q13).** Pinches slide in each
  point's tangent plane by Offset Amount × weight × the dab spacing share.
  Spin turns Offset Amount × weight × 90° per radius of travel, clockwise
  looking down the axis toward the surface; mirrored dabs turn the other
  way. Emboss: pointer travel along the screen's right axis × Offset
  Amount × weight, along each point's own normal at the press [all
  provisional].
- **SCB-07 Move Slide (SCT-Q14).** Each point's move loses its part along
  the point's normal at the press, so it slides in its tangent plane. On a
  curved surface points can still leave it for long drags [provisional].
- **Toggles for Jason.** `ATTENUATE_ON_PLAIN_MESHES` (sculpt.rs, false):
  true makes Attenuate fade toward the shape at the stroke's start. Masks
  (SCT-Q15) aren't built yet.
- **Skipped rows.** Carve's Set Color / Color / Alpha and Inflate's Paint
  Mode (image painting only, SCT-07) aren't shown yet; Sculpt Mode and
  Curve Constraint rows show their image and background choices greyed.

## Vertex Map Tools and falloff — 2026-11-11 (branch vertex-map-tools, spec vertex-map-tools-2026-11-11 v1)

The spec's VM-Q01..Q12 stand; these are the builds chosen.

- **VMB-01 Stroke formulas (VM-Q12).** As the spec's guesses: Paint
  new = old + (1 − old) × Paint Value × weight (Ctrl: old − old × k);
  Smooth toward the edge neighbours' average, no value read as 0 (Ctrl
  sharpens); Scale Down × (1 − Scale Amount × weight × 0.1) per dab, only
  points with a value (Ctrl scales up); Erase removes values; Set Value
  writes Value under the whole brush with no fade (Ctrl erases)
  [provisional].
- **N32 Overlapping Paint dabs (VMT-05, VMT-10, VM-Q12).** Start with an
  empty weight map and sweep the full-pressure Paint brush over one point
  at 20%. A centred dab gives 0.20, as specified. The viewport samples
  every 5% of the brush radius by default and feeds each sample to the
  same formula. Twenty full-tip dabs give `1 − 0.8^20 ≈ 0.988`. The
  existing core test also requires repeated dabs in one stroke to build
  toward 1. Should interpolated samples share a strength budget per pass,
  or should VMT-05 cap the change per press-to-release stroke, even when
  the brush passes over the same point again?
  Owner, 2026-11-19: a whole stroke at X% strength adds about X%; overlapping dabs within one stroke must not stack toward full.
  Paint now blends from the press-time value toward 1 (Ctrl: toward 0)
  using the strongest dab at each point. This supersedes VMB-01 for Paint.
- **N32 Subdivision weight display (VMT-30, VMT-31).** Show Weightmaps
  already interpolates per-point weights on ordinary faces. Both the CPU
  tessellation and GPU patch paths use one average per cage polygon.
  Should evaluated surface vertices use weights interpolated in cage
  coordinates (like linear UVs) or follow subdivision's smooth evaluation?
  Live weight edits currently rebuild the full GPU geometry, so a display
  fix also needs a local update path for affected faces during painting.
  The active paint tool's bright dots come from a separate viewport
  overlay. The GPU vertex dots already use their normal colours.
  N32 removes the separate dot overlay. *Provisional:* both subdivision
  paths still use the cage polygon average. Smooth evaluation is deferred
  until both paths can update the weights of affected faces locally.
- **VMB-02 Normalize (VM-Q04).** Only lowers the other weight maps at an
  edited point, and only when the total passes 100 %; does nothing with a
  single map [provisional].
- **VMB-03 Selected map.** Operandi had no selected vertex map, so it is
  tool state (`Editor::selected_weight_map`), picked in the Falloff menu
  and the Vertex Map Tools section; not saved with the scene. A Vertex Map
  falloff on a mesh without that map weighs 0 there [provisional].
- **VMB-04 Names (VM-Q01).** New Weight Map starts as "Weight Map"; a
  stroke with nothing selected makes and selects "Weight" (VMT-18), as its
  own undo step before the stroke's.
- **VMB-05 Display (VM-Q09, Q10).** While a Vertex Map Tool is on, each
  point with a value is drawn in the weight colours (VMT-30, matches
  VM-CASE-16); points with no value aren't drawn. Show Weightmaps / Show
  Weight Values options and the Vertex Map shading style reading point
  maps aren't built yet.
- **VMB-06 Command names.** From the registry reply: tools
  `sculpt.vmapPaint`, `sculpt.vmapSmooth`, `sculpt.vmapScale`,
  `sculpt.vmapErase`, `sculpt.vmapSetVal`; `vertMap.new`,
  `select.vertexMap`, `sculpt.liveWeightEdit live:<bool>`;
  `falloff.vertexMap mode index mix` and `falloff.invert` (also `tool.set
  falloff.<kind> on|off`, the Add Falloff route). Added to the name map
  (MODO-NAMES-SUBSET.txt) with Jason's OK, 2026-11-11.
  `tool.attr` on the tools' shared attributes (oval, sval, normalize, ...)
  isn't wired yet.
- **VMB-07 Symmetry and the falloff.** Transforms read a Vertex Map
  falloff at the point's own value, not its positive-side mirror's
  (FAL-B2-04 samples Linear / Radial at the mirror) [provisional].

## Mesh Stack v1 (specifications/meshops-2026-11-11)

- **MOQ-01 Auto-capture (MO-20).** Polygons selected on the mesh become the
  new op's Select by Index only when the op lands directly above the Base
  Mesh (its input is the Base Mesh). Anywhere else the op works on the
  whole mesh, because selection numbers the Base Mesh, not the result
  below the op (SAFE-06) [provisional].
- **MOQ-02 Selection on a mesh with a stack.** Outside Edit Base Mesh, the
  mesh shows its result and keeps no component selection (SAFE-06);
  components are picked in Edit Base Mesh only. Select by Index Set/Add
  /Remove read the Base Mesh selection [provisional].
- **MOQ-03 Direct tools (Q1).** A command that would change the Base Mesh
  of a mesh with a stack is refused with the Edit Base Mesh / Freeze
  message; a failed command on such a mesh gets that hint appended. A
  command that changes nothing (Flip on an empty Base Mesh) runs.
- **MOQ-04 Time limit (SAFE-04, SAFE-10).** Not enforced: a timed failure
  would make results depend on machine speed (SAFE-11). Evaluation runs off
  the UI thread and newer edits cancel it between ops. Output limits are
  fixed at 4 million polygons and points, not yet preferences.
- **MOQ-05 Freeze and export wait.** Freeze, render, preview and export
  evaluate the current recipe on the UI thread when the background result
  isn't ready (SAFE-14 needs a current result). A very heavy stack can
  pause the UI there.
- **MOQ-06 Op values.** Ops store the reference attributes Operandi builds
  (registry MESHOPS-NAMES rev 2); unbuilt ones (Cube radius, axis, UV
  options, Bevel segments...) aren't stored and `item.channel` refuses
  them. Mirror and Array save as a Clone Effector (`effector.clone.item`:
  merge, dist) with a `pmodel.mirror` / `pmodel.array` generator in its
  Tool Pipe (registry rev 3, confirmed); v1 files with the flat
  `mirror.clone.item` / `array.clone.item` form still load. Triangulate has
  no channels of its own.
  Subdivide `type` and `boundary` use the dialog order (SUBT-Q01).
  Subdivide's Fractal isn't an op value (fixed seed).
- **MOQ-07 Ops as script targets.** Ops aren't scene items in Operandi, so
  `item.delete`, `item.parent`, `item.channel`, `select.item` and the
  `deformer.*` commands take `op:<item>:<op>`; `op:<item>:base` selects the
  Base Mesh row. `item.parent position:` counts in evaluation order (0 runs
  first).
- **MOQ-08 Tab and layout.** The Mesh Stack tab is the last tab of the upper
  side panel (MO-10 puts it beside the Items list) and shows only the
  selected mesh (MO-28). No Item List inside it, no Ghosted/Hide/Single/
  Filter buttons, no Defer/Pause, no viewport handles on ops (MO-19) and
  no Tab/Shift+S/Shift+F/backtick shortcuts (Q4) in v1. Add Operator is a
  menu (the preset browser isn't merged). The selected op's values show
  in the Properties panel (one "Mesh Op" category) rather than under
  the list.
- **MOQ-09 Ghost.** Edit Base Mesh draws the full result as a light-blue
  see-through wire (up to 200,000 edges); the colour isn't a preference
  yet. Mid-stack ghosting (MO-26) isn't built.
- **MOQ-10 What still reads the Base Mesh.** Viewport drawing, picking,
  polygon counts, Cycles render and preview, and OBJ/STL/glTF/LXO export
  use the result. Frame/Fit bounds, measuring, snapping to a procedural
  mesh, MCP mesh queries and LXO stack round-trips still see the Base
  Mesh (the spec's full `.mesh` audit is later work).
- **MOQ-11 Bevel on a whole closed mesh.** With no Select by Index and
  Group Polygons on, a closed mesh has no region edge, so the op bevels
  each polygon on its own instead of failing [provisional].
- **MOQ-12 Loop found when opening a file (SAFE-07).** The op that closes
  the loop is turned off; Operandi has no load-warnings list yet, so the
  only sign is its eye being off [provisional].
- **MOQ-13 A linked item still evaluating.** In the viewport, an op whose
  linked item is still being evaluated in the background waits and keeps
  showing its last result, instead of failing for a moment [provisional].
- **MOQ-14 Links ignore the source's Edit Base Mesh.** An op reading an
  item that is in Edit Base Mesh reads that item's full result, not its
  Base Mesh [provisional].
- **MOQ-15 Boolean op driver (BOP-01/30).** The op links one Driver
  Surface; Operandi also lets that be a group, which then drives with all
  its meshes [provisional].
- **MOQ-16 Adding a Boolean op (BOP-10).** No create dialog yet: a second
  selected mesh becomes the driver; with none, the op shows "choose its
  Driver Surface" until one is picked in Properties [provisional].
- **MOQ-17 Union All (BOP-31).** Every driver already acts as one solid
  (BOOL-07), so Union All gives the same result as Union [provisional].
- **MOQ-18 Boolean on an empty mesh below.** Passes through unchanged
  [provisional].
- **MOQ-19 Merge Meshes switches (MM-Q1, MM-Q5).** Polygon Tags off drops
  part tags and keeps materials; the second channel named `curve` isn't
  kept (Operandi's values are named once); Spline Patch, Text and Curve
  Fill switch polygon types Operandi doesn't have yet [provisional].
- **MOQ-20 Links in files.** Operandi saves an op's links in its values
  (`driver`, `sources`) and Merge Hierarchy as `hierarchy`; reference files
  use links and an item tag (BOP-01, MM-02/03), so the LXO reader and
  writer will have to translate [provisional].
- **MOQ-21 Selection ops pick polygons only.** Edge and point groups
  (`newEdges`, `loop`, `intersecting` ...) and Convert wait for edge and
  vertex ops [provisional].
- **MOQ-22 How groups follow polygons.** A group stays on a polygon an op
  above leaves untouched (same corners); a polygon an op rebuilds leaves
  its groups. Bevel and Smooth Shift `sides` = their new polygons that
  aren't fronts; no `back` yet [provisional].
- **MOQ-23 Range and Pattern values.** Range is Start, End (0 = last,
  inclusive), Step; Pattern is the 1,0 text. Channel names and the Select
  by Selection Set type id (`operandi.selset.selop`) are Operandi's own
  [provisional].
- **MOQ-24 A Selection input that picks nothing.** The op leaves its
  input unchanged (PG-04 leaves it to the op) [provisional].
- **MOQ-25 Edge and vertex ops' elements.** Until selection ops pick
  edges and points (MOQ-21), an edge op works on every edge or the edges
  of the polygons its Selection input picked; a vertex or deform op on
  every point or those polygons' points [provisional].
- **MOQ-26 Channels kept but not built.** Some ops save reference channels
  their engine doesn't use yet; they are kept and saved but not shown
  (hidden fields): Edge Bevel sharp/mitering/coplanar/boundExtend, most of
  Edge Chamfer's and Edge Relax's extras, Vertex Bevel Use Material,
  Vertex Merge allowSelfMerge/mergeToClosest, Slice axis/snap/fast, Axis
  Drill selectEdges/selectionSetName/frontOnly, Polygon Reduce Legacy
  Mode, Jitter's rigid and UV options, UV Unwrap's projection, symmetry
  and seam choices, most Pack UVs region options, Transform UV tile and W
  [provisional].
- **MOQ-27 Jitter op.** Operandi has no direct Jitter tool; the op moves
  each point by a seeded random amount within +/- Range per axis
  [provisional].
- **MOQ-28 Ops not built yet.** Loop Slice, Edge Slide, Bridge, Chamfer
  Edit, Curve/Pen/Primitive Slice, Curve and 2D primitive ops, Cone,
  Capsule, Ellipsoid, Toroid and Text as ops, Thicken (a preset of Smooth
  Shift), Create Polygons, Set Polygon Type, Freeze op (needs the item's
  subdivision settings), Surface Constraint, Scatter/Curve/Pen/Particle
  Clone, Radial Sweep, Create UV Map, UV Fit, UV Rectangle, UV Flip,
  Convert UV to Mesh, vertex map ops, Transfer Vertex Map [open].
- **MOQ-29 Add browser (AB-xx).** Entries use their direct tool's
  generator icon (Cube, Bevel, Edge Relax ...); ops with none (Flip
  Polygons, Polygon Unify, Delete, Mesh Cleanup) use the default cube
  (Jason 2026-11-17); "+" and
  "(add path…)" are greyed (these lists are built in); the funnel shows or
  hides the search row; no gear button; selection ops are added from an
  op's Selection input (Add Selection…, a plain list) rather than a
  Selection folder in Add Operator; Add Item's label opens the browser and
  its arrow the IL-02 menu; Deformers and Assemblies roots stay hidden
  while empty [provisional].
## Nodes N1 (specifications/nodes-n1-2026-11-11)

- **NM-Q01 NM-T1 reference.** No reference render of the Noise -> Color
  Ramp graph made in Blender's Cycles exists yet. The test renders the
  graph and checks every pixel lies on the ramp and the noise varies; a
  pixel diff needs a reference picture (and its camera) made in Blender.
- **NM-Q04 Ramp interpolation.** Color Ramp Linear, Constant and Ease are
  baked as Blender's colour band does; Cardinal and B-Spline are read as
  Linear [provisional].
- **NM-Q05 Several Node Materials.** Only the topmost Node Material that
  reaches a polygon renders; one below it is hidden, not mixed
  [provisional].
- **NM-Q06 What "ignores layers below" covers.** The whole layered result
  (including layers above the Node Material in its group that drive
  ordinary channels) is the Mix Shader's first input; the graph's surface
  replaces it by the layer's coverage (opacity x masks x groups).
- **NM-Q07 Viewport (NM-40).** The background bake isn't built: the
  viewport shows the spec's "while baking" colour always (the principled
  Base Color when it is a plain value, an Emission/Glass/Transparent
  colour likewise, else mid grey), mixed over the layers by coverage.
- **NM-Q08 Generated coordinates.** Meshes using a graph get Blender's
  Generated coordinates: 0..1 across the mesh's own bounding box (a flat
  axis spans 2 m), in the mesh's space.
- **NM-Q09 Displacement.** A graph linked into the Material Output's
  Displacement replaces the layers' displacement and is true displacement
  (diced), as the tree does today; Bump-only isn't offered.
- **NM-Q10 Preset badge.** `Preset::has_nodes` is there for the "Nodes"
  badge; the preset browser isn't on main yet, so nothing draws it.

## Blender materials converter, Lane A (BMC, 2026-11-11, branch blender-materials-starter)

Built from the coordinator's brief "Step 1: Layers lane + CC0 starter pack"
(no behaviour spec). Readings marked here are provisional.

- **BMC-Q01 Credits field.** Licence, source URL and credit live in the
  preset header as `source: {licence, url, credit}`; a preset carrying one
  needs native version 37. Older builds refuse such a preset (unknown
  header field); older presets load unchanged. Is that the field the
  preset browser should show and copy?
- **BMC-Q02 Mapping offset.** A UV Map locator has repeat and rotation but
  no offset, so a Mapping node's Location is dropped with a note
  [provisional]. None of the 32 starter materials use one.
- **BMC-Q03 Generated coordinates.** Images on Texture Coordinate >
  Generated are read with the mesh's UVs [provisional]; there is no
  bounding-box projection to match it exactly.
- **BMC-Q04 Transmission.** Principled Transmission becomes Transparent
  Amount with the base colour as Transparent Color, the IOR and the
  roughness [provisional, approximate]. The forward translation never
  feeds the principled Transmission.
- **BMC-Q05 Which material.** A .blend may hold several materials
  (ambientCG ships _NORMAL and _DISPLACEMENT variants). The converter
  takes the one using the most of the folder's pictures, a normal or bump
  breaking ties [chosen]; `--material` overrides.
- **BMC-Q06 Maps the graph leaves out.** With a graph, the graph decides
  which maps are used; the folder's other maps (ambientCG's DX normal,
  displacement and AO) are left out with a note [chosen]. Without a graph
  the loader's CD-21..25 rules apply.
- **BMC-Q07 Strength above 1.** Normal Map strength becomes the layer's
  opacity, so strengths above 1 are used as 1 (noted). Bump amplitude is
  Distance × Strength [provisional].
- **BMC-Q08 Data maps in Cycles.** Found while building: the Cycles bridge
  read every picture except normal maps with the sRGB curve, so roughness,
  metal, height, opacity and similar maps rendered darker than meant. Now
  only colour inputs (base, subsurface radius, specular tint, emission
  colour) read as sRGB; the rest read as plain data, as Blender's
  Non-Color does. The realtime viewport still uploads every image as sRGB
  (`material_gpu.rs`); not changed here.
- **BMC-Q09 Packed AO order (loader).** The texture-set loader put a packed
  ARM map's AO multiply below the base colour, where it was covered and
  did nothing. Fixed in the shared module (preset/texture_set.rs) the same
  way as the browser's fix on main (20c52bee): only the packed AO multiply
  goes above the colour; its roughness and metal stay below. The browser now
  loads sets through that module (its copy in library.rs is gone).

## Viewport split and tear-off v1 — 2026-11-11 (branch viewport-split-tearoff, spec viewport-split-tearoff-2026-11-11)

The spec's own questions VST-Q02..Q07 stay open (VST-Q01 answered: four
directions). Build choices on top of them:

- **VSB-01 List minimum.** Toolbox / Items / Properties minimum is
  100 × 80 pt ("header plus two rows" read as 80) [provisional]. Side
  panels aren't in the layout yet (PANEL-Q01), so it only matters later.
- **VSB-02 Detach place.** Detach puts the new window's top-left (title bar
  included) at the view's old top-left, so the content sits one title bar
  lower than the view did [provisional].
- **VSB-03 Torn-off views on top.** Always on top, as palettes (VST-Q05
  answered by Jason 2026-11-11: yes). They still sit anywhere on any
  screen, outside the main window too.
- **VSB-04 Window too small for every minimum.** Dividers still move as long
  as no panel already under its minimum gets smaller (VST-26 overflow rule)
  [provisional].
- **VSB-05 Split preview colours.** Insert line and fill use the drop
  indicator colour; refused splits use the error text colour (VST-Q07)
  [provisional].

## 2026-11-11 — UV Unwrap and Pack UVs (spec uv-unwrap-pack-relax v1.1, branch claude/project-thread-iwegbz)

Spec questions UV-Q2..Q16 are the spec's own; these are the readings
Operandi built while they're open, plus its own gaps.

- **UV-Q4 Method.** Built to the option help: Conformal runs least squares
  conformal maps, Angle Based runs ABF++ and then LSCM [provisional].
- **UV-Q16 Gap values.** Relative Gap Size 0.2 gives about 0.005 at the tile
  edge (UVW observation), so the island margin is `gap × 0.025` of the
  layout. Pack Gaps 0.2 gives 0.01 at the edge and about 0.004 between
  islands (UVP-08): edge `gaps × 0.05`, between `gaps × 0.02`. Both fields
  show the stored number (0.2) [provisional].
- **UV-Q17 Iterations.** Iterations 0 leaves the Initial Projection fitted
  into the tile; any other value runs the solver. The direct solvers don't
  use the count, so 1 and 100 give the same result. Is the count meant to
  run more passes of something (a relax after the solve)?
- **UV-Q18 Island orientation.** After solving, each island is turned so
  its edges run along U and V as far as they can, then its longer side is
  laid along the Pinning Axis, then Offset Angle is added. (The solver's own
  minimum-area turn set a cube's cross of faces at 45°.) Start: a cube cut
  at the cap and the four verticals; is the cross square to the tile with
  its longer side along U?
- **UV-Q19 Stretch.** Pack's Stretch scales each moving island uniformly so
  its UV area matches its 3D area relative to the others; it doesn't
  reshape islands. Does Stretch also change an island's proportions?
- **UV-Q20 Unwrap as a dialog.** The spec makes UV Unwrap an interactive
  tool with live Tool Properties and viewport drags for Iterations. With no
  UV viewport yet, Operandi has UV Unwrap... as a dialog with the same
  fields, in order; OK runs it as one undo step. The tool comes with the UV
  viewport.
- **UV-Q21 Unwrap layout.** Islands are laid side by side without rotation
  (bounding boxes), the layout preferring wider than tall, then scaled
  together so the longer side spans the tile from (0, 0). UVW-11's 1 × 0.75
  holds. With Update Layout off the layout is still fitted (UV-Q3).
- **UV-Q22 Planar projection frames.** Planar along X is seen from +X (U =
  -Z, V = Y), along Y from +Y (U = X, V = -Z), along Z from +Z (U = X, V =
  Y); Cylindrical and Spherical take U around the axis from its first side
  axis. Which way does the reference face each projection?
- **UV-Q23 Several meshes.** Unwrap runs on every active mesh in one step;
  Pack packs the active mesh's islands only (the spec packs several meshes
  together).
- **UV-Q24 UV view as a view mode.** View > UV View switches the active
  view between 3D and UV space (a "3D" button in its header switches back),
  so any view of a quad can be the UV view. The reference has a UV layout
  with its own viewport instead. Not saved with the layout yet.
- **UV-Q25 What the UV view draws.** Only the active mesh's UVs, in the
  view's chosen map (the mesh's UV map by default); no background items yet
  (Show Inactive UVs). Grid every 0.1 over 0-1, labels every 0.5 inside,
  the axis lines, the UDIM number 1001 at the tile's centre; no backdrop
  image or checker yet (UV-Q15), no coverage readout.
- **AC rulebook pass 2026-11-21 (built).** AC-22 Auto Axis keeps World
  axes (the X/Y/Z main-axis buttons aren't built yet); AC-21 the menu's
  Selection Border takes Selection axes; AC-30/31 plain Element picks a
  polygon (centre + normal as Y), edge (middle, normal, its direction as
  X) or point; AC-40 Screen takes the view's axes when chosen (new axis
  rule "Screen"), its click isn't snapped and its depth runs through the
  selection's box centre. Not yet: G7 item mode (Origin/Parent/Pivot
  centres for item transforms) and G8-G10 (menu lists, label, Automatic's
  axis handle).
- **AC-75 / AC-Q2 Local handle (Jason, 2026-11-21, built).** The one
  Local handle sits on the last selected element's cluster, at its box
  centre, with its frame. Clusters join only through the selection
  (AC-03): polygons a row apart stay two clusters. *Provisional (AC-Q5):*
  a polygon cluster's normal goes on the item axis nearest it (Y facing
  up, as ACS-11/12; Z on a wall facing Z, with Y up the wall and X around
  it; X on a wall facing X), as a line takes the axis nearest it (AC-73).
  Start: a polygon on a wall facing X, Local, Rotate Y 30. Does it turn
  about world-up or about its normal?
- **UV-Q26 Overlap and Distortion.** Overlap tints whole polygons whose UV
  triangles overlap another's, not only the overlapping area (UVV-02).
  Distortion colours each polygon by log2 of its UV/3D area share against
  the map's, full red at half and full blue at double (UVV-03).
- **UV-Q27 UV view keys.** Alt+drag pans, Ctrl/Cmd+Alt+drag zooms (left to
  right zooms in), the wheel zooms about the pointer, A and Shift+A frame
  all UVs or the selection's, . and , zoom. G stays Edge Slice (the spec's
  "centre on the cursor" would take it), and the U/V-only pans and box zoom
  aren't built. A click selects (Shift adds, Ctrl or Cmd removes; an empty
  plain click clears); no paint or lasso selection in the UV view yet.
- **UV navigation presets (#953, UVS-1 §4).** Open a UV view, choose a
  different Mouse Navigation preset or edit the Custom map, then drag.
  Pan and Zoom follow the chosen bindings. What should the tumble gesture
  do in a flat view? It leaves the view and UVs alone with these presets.
  The native preset keeps the gestures in UV-Q27. *Provisional.*
- Not built yet, greyed or refused with a reason: Symmetrize, the UV Seam
  Map source (Operandi has no seam maps), Pack Regions Nearest, Polygon Tag
  and By Item, Background Constraint, Pack UVs to New Map, Unwrap & Relax,
  UV Relax, Cut Map, the UV viewport.

## Freeze v2 (specifications/freeze-2026-11-10, v2)

v2 replaces the v1 guesses (FRZ-B01..B09) where it observed the reference:
selection limits scope, Tessellation off freezes nothing, on-curve points
are kept, 36 steps per span always. Still provisional:

- **FRZ-B01 (Q1)** Polygon mode with nothing selected, and Edge mode, act
  on the whole mesh, like Item mode. Vertex mode with points selected
  freezes nothing and says "Nothing to freeze: Freeze doesn't act on
  selected points"; Vertex mode with none selected acts on the whole mesh.
- **FRZ-B02** Straight polylines are left as they are (observed).
- **FRZ-B03** Frozen curves are added after the other polygons, not in the
  curve's old place. B-Spline points go unless another polygon uses them;
  a B-Spline end shared with another polygon is not reused as a sample.
- **FRZ-B04 (Q5)** Decided (Jason, 2026-11-11: "go with the guide"):
  Fixed Spans off cuts adaptively by Curve Refinement Angle (Option A). A frozen Curve
  (through-points kind) follows Operandi's drawing, so its span-1 midpoint
  is (0.5, 0.6875, 0) against the reference's 0.702254 (the open Curve
  end-tangent question above).
- **FRZ-B05** Curve Refinement Angle runs 0.01°..180°.
- **FRZ-B07** Nothing is selected afterwards in Polygon mode (observed);
  Item mode keeps the item selected.
- **FRZ-B08** `face` 0 = Faces, 1 = Polylines (reference), 2 = 2 Point
  Polygons (Operandi-only), names faces / polylines / twoPointPolygons;
  other values are rejected.
- **FRZ-B09** A straight or S-shaped open curve frozen as Faces is kept as
  an explicit degenerate face (the reference makes the flat Face too). An
  adaptive Faces result with only two samples becomes a two-point line. A
  line that shares a point with a subdivision cage keeps its own copy of
  that point after the surface freezes.
- **FRZ-B10** Polygon mode with some subdivision polygons selected freezes
  them as a patch of their own: along the border with unselected smooth
  polygons the result follows the patch's boundary rule, so it can differ
  slightly from the whole surface's shape there.
- **FRZ-B11 (Q3)** Closed curves: the closing span is sampled too and a
  Polylines result is closed; anchors are kept as for open curves.

## Solid Drill and Axis Drill — 2026-11-11 (branch drills, spec drills-2026-11-11)

Built with the spec's Q1–Q8 defaults (Q1 two hole-free polygons per hole; Q2 numbers 0 Core 1 Tunnel 2 Stencil 3 Slice, dialog Core, Stencil, Tunnel, Slice; Q3 Y; Q4 Core; Q5 Material starts "Stencil"; Q6 on-surface pieces inside; Q7 walls cut by the prism; Q8 Material greyed, UIC-92).

- **DRILL-Q1 Surface Item row.** The spec says shown only for Specific Surface Item; built greyed in place instead (UIC-92/117, as Boolean). [provisional]
- **DRILL-Q2 Slice along existing edges** (D3): nothing changes, so no undo step and a status note ("the cut lines lie on existing edges"). Same for Tunnel/Stencil/Slice when the driver doesn't reach the target (DRILL-25). [provisional]
- **DRILL-Q3 Not built yet.** DRILL-22 named result sets (Intersecting Edges, Stencil Polygons, Polygons from Geometry), as BOOL-Q5; DRILL-09 progress and Esc cancel; DRILL-30 procedural versions.
- **DRILL-Q4 Per-point maps on new points** (weights, morphs, point colours) aren't interpolated; corner maps (UVs etc.) are, within the source polygon (as BOOL-Q7).
- **DRILL-Q5 Several Solid Drill drivers** are unioned first (Manifold), so cuts inside an overlap don't appear. Axis Drill shadows the same way (DR-A5).
- **DRILL-Q6 Pieces touching themselves at one point** (a cut loop meeting a polygon's outline at a single corner from inside) are refused with nothing changed rather than split further. [provisional]

## Viewport materials — 2026-11-11 (branch claude/project-thread-szcspe)

Advanced style now approximates the Cycles principled surface (Blender
EEVEE maths). Built readings, all *provisional*:

- **VM-Q01 Base colour.** Start: a material with Diffuse Amount 50 %.
  Advanced uses Diffuse Color alone (the render's base colour); the other
  styles keep Diffuse × Amount. A textured Amount stays multiplied in
  Advanced too. **Decided (Jason, 2026-11-11): keep as built.**
- **VM-Q02 Highlight of smooth surfaces.** The key light is a point, so a
  mirror would show no highlight; the highlight uses Roughness of at least
  10 %. Should the view light have a size?
- **VM-Q03 VS-3's tight Advanced highlight.** VS-3 measured a small, tight
  highlight on the default grey. With the default material (Roughness
  40 %) it is now broader, still peaking at white halfway between light
  and eye. **Decided (Jason, 2026-11-11): keep the principled highlight
  everywhere.**
- **VM-Q04 Normal map tangents.** Tangents come from how UVs change on
  screen, not stored (MikkTSpace) tangents; seams and mirrored UVs may
  differ slightly from the render.
- **VM-Q05 Reflections.** Reflections see a flat environment equal to the
  Advanced ambient, not the scene's environment or backdrop.
- **VM-Q06 Left out.** Dissolve and Transparent Amount (needs a sorted
  see-through pass), subsurface, refraction, anisotropy, Diffuse Roughness
  (Oren-Nayar), coat tint and coat bump, displacement; cut-outs still cast
  shadows; bump/normal from procedural patterns (they are per corner).
  *Update 2026-11-17 (shader-tree-complete):* Dissolve and Transparent
  Amount were added by viewport transparency; refraction, subsurface,
  coat tint and coat bump now draw (VM-Q08, VM-Q09).
- **VM-Q07 Which styles.** Only Advanced draws the principled surface,
  bump, normal map and cut-outs. Should Texture or Default show cut-outs?

## Preset browser Stage 1 (preset-browser-2026-11-11) — 2026-11-11 (branch claude/project-thread-ljnnlt)

Built on the spec's defaults: BQ-01 F6, BQ-02 thumbnails, BQ-03 highest
resolution found, BQ-04 AO multiplies base colour, BQ-06 roots reorder by
drag. BQ-05 (starter pack) not built. Provisional readings:

- **PB1-Q01** PB-107 "file watcher": the shown folder and every root are
  looked at every 1.5 s (modified time and entry count), not an OS watcher,
  so no new dependency. Is a second or so of delay fine?
- **PB1-Q02** PB-110 material dropped on geometry. **Changed by Jason
  (2026-11-11, branch browser-views):** the drop targets the material tag
  of the polygon under the pointer: every polygon of that mesh with that
  tag. While dragging, only those polygons highlight (replaced, not added
  to, as the pointer crosses into another tag; cleared off the views or on
  Esc), the views don't select or run tools under the drag, and the scene
  doesn't change. On release the material goes INTO that tag's existing
  material group, replacing the group's contents (the group keeps its
  name, mask, blend and opacity), one undo step; polygons keep their tags
  and no new group is made. A tag with no group yet gets one, named after
  the tag. A second drop on the same group replaces the first. Same for
  material presets and texture sets, and the same replace rule as loading
  into a selected group (`preset.do target:`, Shading panel). The old rule
  (selected polygons else whole mesh, new tag per drop) is gone; a mixed or
  empty polygon list from a script still gets a new tag.
- **PB1-Q15** (provisional) A drop replaces EVERYTHING in the target group:
  layers added by hand can't be told from ones an earlier drop or load put
  there. A group's tag shared with other meshes changes them too (it's the
  same material group).
- **PB1-Q03** CD-21 opacity map: drives Dissolve, inverted (white = solid).
- **PB1-Q04** CD-25 height map: Displacement effect, with the set's material
  displacing 1 cm (new materials displace 0). Or Bump instead?
- **PB1-Q05** CD-13 HDR: the camera-visible environment's top Image Map layer
  takes the picture, else a new Spherical Image Map layer goes on top; other
  layers stay. A scene with no environment gets one.
- **PB1-Q06** CD-26 Save as Material Preset… saves next to the texture set
  (numbered when taken), not into a chosen folder. Should it ask for a
  folder, or always use the Presets root?
- **PB1-Q07** CD-21 a packed ARM/ORM map together with separate AO,
  roughness or metal maps: the separate maps win; the packed one fills only
  what's missing.
- **PB1-Q08** PB-113 thumbnails rendered for presets found in a folder go to
  the cache only; the picture is written into the file only for presets
  saved through the browser, CD-26 saves, and Replace Thumbnail.
- **PB1-Q09** PB-26 search: names only (Stage 1 has no tags), in the shown
  folder and everything below it (up to 20,000 entries), case-insensitive.
- **PB1-Q10** CD-12 double-clicking a picture opens it in the Render window's
  image viewer.
- **PB1-Q11** PB-120 drag to save: from Item List and Shader Tree rows. The
  3D viewport has no drag-out gesture for items, so that route isn't built.
- **PB1-Q12** Icons: kind letters on placeholders and list rows until the icon
  generator has recipes for the browser's kinds (needs Jason's review).
- **PB1-Q13** PB-14 (collapsing the tree with Back/Forward/Up/New Folder
  buttons) isn't in Stage 1's PB-102 layout and isn't built; New Folder… is
  on the folder right-click menu.
- **PB1-Q14** PB-114 ball: hole 35° half-angle, wall 10% of the radius,
  textures repeat 3 times around and 1.5 times hole to pole; 160 px renders
  at 24 samples, sun from the upper left, grey world.
  **Changed by Jason (2026-11-11, branch browser-views):** the big
  camera-facing hole made thumbnails stare into the cavern. Now a glossy
  ball fills 88% of the picture height with a small opening (19°
  half-angle) up and to the right, turned partly away from the camera, so
  only the cut edge and a sliver of the inside show. Rendered over a clear
  background with a shadow-catcher floor, laid over a soft grey vertical
  gradient (no floor line); a big soft area key from the upper left and a
  dimmer fill from the right. Environment presets share the ball. Cached
  renders carry a look number (`r2-`), so old ones are redone; files with
  an embedded picture keep it until re-rendered
  (`operandi-app --rerender-thumbnails <folder>`). Light strengths are
  tuned by eye, provisional.
- **PB1-Q15** CD-21 a map named only `_mask` (Poly Haven `*_mask_1k`):
  provisional, not read as opacity and left unused. Poly Haven uses it
  for weave cut-outs (hessian_230, rough_linen) and for paint/wear masks
  (wood_peeling_paint_weathered), and wiring the paint mask to Dissolve
  made the wood see-through. Should `mask` ever mean opacity (e.g. only
  in fabric sets), or should a converter flag pick it?
- Command names: the registry thread's (2026-11-11); `pbview.*`, `file.*`
  and `layout.window` are recorded in the registry test until their lines
  reach `specifications/command-names` (waiting on Jason).

## USD export stage 1 (branch usd-io, 2026-11-11)

Not Modo questions: USD is Operandi's own format choice, following
Blender's exporter. Recorded so they get a look before import maps them back.

- **USD-Q01** Boundary Rule → `interpolateBoundary`: Crease → `edgeAndCorner`,
  Smooth and Crease Edges → `edgeOnly`. Crease Edges has no USD equivalent;
  is `edgeOnly` the right fallback?
- **USD-Q02** UV Boundary Rule → `faceVaryingLinearInterpolation`: Linear
  UVs → `all`; Crease → `cornersPlus1`, Smooth → `none`, Crease Edges →
  `boundaries`. A guess at the closest OpenSubdiv rule.
- **USD-Q03** Sub-D (Subdivs) polygons are written as Catmull-Clark, the only
  smooth scheme USD has, so they look slightly different elsewhere.
- **USD-Q04** Negative edge weights (softening, EW2-04) and polylines/curves
  aren't written; polylines could become BasisCurves later.
- **USD-Q05** An image layer blended by its own alpha over a constant below
  it is written as the plain image (exact for opaque pictures).
  UsdPreviewSurface has no per-pixel blend.
- **USD-Q06** Inputs UsdPreviewSurface can't express (procedural patterns,
  gradients, Texture Locator projections other than UV, mixes of several
  images) are written as their average value (`Expr::eval`, patterns at
  0.5), with a note. Baking them to pictures would be a later step.
- **USD-Q07** One Material per tag subset: when parts or selection sets shade
  polygons of one tag differently, the subset takes its first polygon's.
- **USD-Q08** Light power in USD units, from what Operandi gives Cycles: a
  point/spot/photometric light of power 4πI is written as intensity 4I with
  `normalize` on (Blender writes P / π); area lights as their radiance with
  `normalize` on; directional lights as the Cycles sun strength / 4 and
  angle = Spread Angle / 2 (both as Blender writes them); cylinder and dome
  lights as their radiance. Checked only against the formulas, not against
  another renderer's picture.
- **USD-Q09** The environment is baked to a 256 × 128 lat-long `.hdr`
  (OpenEXR's lat-long convention, which UsdLux names: longitude 0 at +Z,
  +π/2 at +X, top row +Y), from the environment rays of kind Indirect see.
  Image layers on it lose detail at that size. USDZ viewers may not read
  `.hdr`.

## Remesh (branch remesh, 2026-11-11; no behaviour spec yet)

Built from the coordinator's brief and the registry thread's names; every
default below is provisional until the reference is measured.

- **REM-Q01** `sculpt.remesh density` (0–1, higher finer): mapped to 16 voxels
  along the mesh's longest side at 0 and 640 at 1, growing geometrically
  (default 0.5, about 101). What does the reference's density mean, and its
  default?
- **REM-Q02** `mesh.retopo` defaults: Polygon Target 5000, Relative 25 %,
  Crease Angle 0 (off), Boundary Align on, Vertex Normals on, New Mesh off.
  EDIT.md lists Poly Count Mode Relative / Absolute / **Adaptive**; Adaptive
  isn't built (no reading of what it does).
- **REM-Q03** Retopo Edge Lock / Retopo Edge Flow and the density weight map
  (EDIT.md): QuadriFlow only follows creases and borders, so these guides
  aren't built. `enableSymmetry` and `quadsOnly:false` are refused;
  `scalingStrength` and the other symmetry arguments aren't accepted.
- **REM-Q04** What remesh keeps: material = the mesh's most used one; UV maps
  kept by name but empty; parts, selection sets, morphs and corner data
  dropped. Voxel Remesh carries point weight and colour maps from the
  nearest old point (`keepMaps`, Operandi only). Locked or hidden components
  refuse the command.
- **REM-Q05** Blocks / Smooth / Sharp (`operandi.remesh`, no reference
  command) run on Operandi's grid engine with octree sizing (2^depth cells
  over the longest side / scale); Blender's dualcon was tried and dropped
  (broken surfaces; Jason agreed 2026-11-11). Defaults: Smooth, depth 6,
  scale 90 %, sharpness 1, Remove Disconnected off, threshold 100 %.
- **REM-Q06** Button places: Edit tab after a divider (EDIT.md §1):
  Automatic Retopology... and Remesh...; Sculpt tab: Remesh... (opens on
  Voxel); Geometry menu: both.

## OpenPBR and MaterialX (branch openpbr-materialx, 2026-11-11)

Spec: `docs/specs/openpbr-materialx/` (the slot check overrides the
behaviour spec). Sockets checked against the pinned Cycles
(3eb35f85, 5.3 alpha) `scene/shader_nodes.cpp` and `kernel/svm/closure.h`.

- **OPM-Q01** (slot check) subsurface has its own `subsurface_color`.
  Cycles scatters with Base Color, so a new "Subsurface Albedo" channel
  leans Base Color toward it by Subsurface Amount (exact at 0 and 100 %).
  The existing "Subsurface Color" channel is Cycles' Subsurface Radius, so
  its OpenPBR identity is `subsurface_radius_scale`.
- **OPM-Q02** (slot check) dispersion: the pinned Cycles has
  "Transmission Dispersion Scale" and "Transmission Dispersion Abbe
  Number" sockets, the same two inputs as OpenPBR, so no conversion; the
  spec's "Dispersion" socket doesn't exist. Material "Dispersion" (stored
  only until now) is the scale and now renders on see-through glass;
  scenes that set it will look different (the only OPM-T1 exception;
  accepted by Jason 2026-11-11 as a deliberate look change).
- **OPM-Q03** (slot check) also built: `transmission_scatter_anisotropy`
  (Volume Scatter anisotropy), `coat_roughness_anisotropy` (stored; no
  Cycles form), `geometry_coat_tangent` (no Cycles form). coat_color is
  Cycles' "Coat Tint".
- **OPM-Q04** (slot check) thin film: micrometres in Operandi and OpenPBR,
  × 1000 to Cycles' nanometres.
- **OPM-Q05** (slot check) gltf_pbr: Operandi's own table from the glTF 2.0
  material model (materialx/import.rs `gltf_inputs`). Choices: sheen
  colour's brightest channel is fuzz weight; thickness 0 with transmission
  is thin walled; without a volume, transmission is tinted by base colour;
  occlusion multiplies the base colour like a texture set's AO;
  `alpha_mode` OPAQUE ignores alpha, MASK is read as plain opacity.
- **OPM-Q06** (slot check) target OpenPBR 1.1.2; the bundled node
  definition is checked against Operandi's table by a test.
- **OPM-Q07** Spec corrections from the socket check: Cycles has "Thin
  Wall" (an int socket), so `geometry_thin_walled` isn't an approximation:
  it sets Thin Wall, and a see-through part becomes a thin principled glass
  with no interior volume. "Coat Normal" exists but isn't driven: the coat
  follows the surface's relief by Clearcoat Bump, so only a coat normal
  equal to the geometry normal imports; a separate coat normal map has no
  layer (refused as textured). Coat Roughness default is 0.03 in Cycles
  (always given explicitly, as before).
- **OPM-Q08** `thin_film_weight` between 0 and 1: Cycles has no film
  coverage, so any weight above 0 is the whole film (note on import).
- **OPM-Q09** *Decided (Jason, 2026-11-11):* 1 nit of
  `emission_luminance` = Cycles Emission Strength 1
  (`openpbr::STRENGTH_PER_NIT`), as MaterialX's reference implementation
  emits colour × luminance. Light-bulb examples (10 000 nits) burn out in a
  default studio; that's expected.
- **OPM-Q10** `coat_darkening` below 1 is stored only: Cycles always
  darkens under the coat (note on import).
- **OPM-Q11** *Decided (Jason, 2026-11-11):* new materials start at
  OpenPBR 1.1.2's own defaults (Coat IOR 1.6, Albedo from Diffuse off with
  the 0.8 grey albedo), so a scene with an edited shader tree saves as
  native v41. Materials in older files read the pre-v41 values (Coat IOR
  1.5, albedo from Diffuse Color) and render as before; an older file's
  untouched default tree still counts as the default tree (not written).
- **OPM-Q12** Index of refraction and Specular Amount: Cycles reflects
  with IOR 1.5 at level Specular Amount, or with the Refractive Index at
  level 0.5 when Use Refractive Index is on. Import: `specular_ior` 1.5 →
  Amount = weight / 2; another index → Use Refractive Index on (weight
  other than 1 noted); see-through with weight ≠ 1 → refract with the
  index and reflect at the level with the same reflectance straight on,
  unless that's more than IOR 1.5 can give (diamond). Export writes the
  reverse. Refraction Roughness has no OpenPBR input (exports note it when
  it differs from Roughness).
- **OPM-Q13** Units: OpenPBR lengths without a `unit` are centimetres
  (its spec); Operandi stores metres. standard_surface lengths and the
  `displacement` node's scale have no unit either and are read as
  centimetres too, so ambientCG's scale 1 is 1 cm (what a texture set
  gets). Exports write centimetres without a unit.
- **OPM-Q14** ACEScg (and other wide-gamut) colour constants are converted
  to linear Rec.709; values outside it are clamped to 0..1 with a note (7
  of the 83 OpenPBR examples, all metals). Pictures aren't converted: a
  colour map whose `colorspace` isn't sRGB-encoded gets a gamma
  approximation and a note.
- **OPM-Q15** Thin-walled or filmed see-through surfaces with index 1.0
  (the soap bubble) render through the principled glass so the film
  shows; in the flat studio light the bubble is very faint.
- **MX-Q01** Simple chains, read wider than MX-03 so exports read back
  (MX-06): `multiply` by a second picture (a Multiply layer), `mix` of a
  picture over the rest by a constant (a layer at that opacity), `invert`,
  and multiply by ±1 then add 0/1 per channel (a DirectX normal's green).
  Anything else is refused whole with "needs Node Material (not yet
  supported): <node> (<category>)".
- **MX-Q02** Import notes don't refuse: UV offsets (place2d offset,
  tiledimage uvoffset) are left out; normal map scale other than 1 is left
  out; UDIM files are refused.
- **MX-Q03** *Decided (Jason, 2026-11-11):* a .mtlx beside a texture set
  with an AO map (or a packed AO) gets the set's AO Multiply layer on the
  base colour, by the texture-set loader's own rule
  (`TextureSet::add_ambient_occlusion`, `ao_maps`), in the Preset Browser,
  its thumbnails and the starter-pack converter. ambientCG materials now
  have the same layers as their texture sets.
- **MX-Q04** Export losses (listed, the Material's value stands in):
  procedural, gradient, constant and other non-image layers; blends other
  than Normal (any opacity) and Multiply (100 %); masks and nested groups;
  image gamma/contrast/low-high/clamp and Alpha Only; projections other
  than UV are written as UV. A float picture is written as `image` type
  float (MaterialX reads its first channel; Operandi used luminance).
- **MX-Q05** Multiple materials in one .mtlx: the first is imported (the
  browser and File > Import). A chooser isn't built.

## Material row greying (branch material-greying, 2026-11-12)

Jason's UIC-92 calls (2026-11-12): older Material rows grey in place like
the OpenPBR ones, and a row a texture layer drives stays live. The rules
are one table (`openpbr::GATES`), read from the render translation
(`shader_eval`), not from a spec. Provisional:

- **MG-Q01** Rows whose controlling row sits *below* them stay live
  (UIC-93 needs the control above): Specular Color (Specular Amount),
  Transparent Color (Transparent Amount), Subsurface Color (Subsurface
  Amount), Luminous Color (Luminous Intensity), Specular Amount and
  Refractive Index (Use Refractive Index). Should the rows move, or stay
  live?
- **MG-Q02** "Driven by a texture" reads as: an enabled texture layer
  with that Effect in the material's group or any group around it,
  wherever it sits there. Both the row's own channel and its controlling
  row's channel count, so a texture on Clearcoat Amount keeps every coat
  row live, and a texture on Clearcoat Roughness keeps that row live.
  Masks and layer opacity aren't considered.
- **MG-Q03** The coat rows grey only when nothing makes a coat: Clearcoat
  Amount 0 % and (Match Specular on, or Reflection Amount or Reflection
  Fresnel 0 %), since Reflection feeds the coat when Match Specular is off.
- **MG-Q04** Stored-only rows (Exit Color, Subsurface Depth/Samples,
  Rounded Edge Angle, Round Same Surface Only, Clip Value, Matte Color, GL
  Color) grey by their switch though nothing renders them yet. Blurry
  Reflection, the Volume rows and Thin Walled aren't gated.

## Operandi Library pack (F1, 2026-11-11, branch library-pack)

Not a Modo behaviour: Jason's own feature. These are choices for Jason.

- **LP-Q01** Basics sit after the user's roots (not first) so the Presets
  folder stays the first root (PB-Q2); a fresh install shows Basics first.
  They're written to the data folder's Cache/Basics at each start, not into
  the app bundle, so they work the same on every platform. *Provisional.*
- **LP-Q02** Packs found in the library folder are added as ordinary roots
  once each; removing one keeps it removed (like the Presets root). Should a
  pack instead always show, like Basics? *Provisional.*
- **LP-Q03** With two versions installed, the older root's name gets
  "(newer: <version>)" and its tooltip says where the newer one is; nothing
  is hidden or removed. *Provisional.*
- **LP-Q04** The "Get the free Operandi Library…" / "Locate Library
  Folder…" offer shows above the contents of whatever folder is shown while
  no pack root is there, not only in an empty folder. *Provisional.*
- **LP-Q05** (2026.11.5) Starter meshes carry real-world UVs (one UV unit
  is one metre) so tiling materials keep one texel size on every shape;
  islands overlap, so they aren't ready for baking. A packed 0–1 layout
  instead, or as a second UV map? *Provisional.*
- **LP-Q06** (2026.11.5) Mesh presets live in the pack's own top folder
  Meshes/<Category>/<Name>.oppreset (one file each, thumbnail inside), not
  under Starter/, so the browser shows them apart from materials. The mug
  handle's two open ends sit hidden inside the wall (the only open edges).
  *Provisional.*

## Original-compatible A1/A7 — 2026-11-11 (branch original-compat)

- **OC-Q01 (A1)** Handles with the switch on, viewport resized at the
  default view: provisional, the handle keeps today's screen size in any
  viewport height (only zoom changes it). A true world size would also
  shrink it in a shorter viewport (e.g. quad view). Which?
- **OC-Q02 (A1)** The brief says the `-`/`=` keys multiply the handle size;
  Operandi has no such keys yet, only the Handle Scale preference. Add
  them (on or off the switch)?
- **OC-Q03 (A7)** Ctrl+Shift+click on a Mac with the switch on: provisional,
  a right-click like Ctrl+click (macOS convention), not a range select.

## HDRI environments and environment presets — 2026-11-12 (branch hdri-environment)

- **HDRI-Q01** Several enabled Image Map layers under one environment: the
  view draws (and lights with) only the top one, as Normal blend; Cycles
  renders them all with their blend modes. *Provisional.*
- **HDRI-Q02** Glossy reflections in the Advanced style read one blurred
  copy of the picture for every roughness (no per-roughness mips).
  *Provisional.*
- **HDRI-Q03** Layer Opacity scales the picture's light in the Advanced
  style (over no light, not over the gradient's). *Provisional.*
- **EP-Q01** A .png/.jpg dropped on the Shader Tree's Environments section
  should become an environment image; not built yet (the Shader Tree
  doesn't take Finder drops). Today it is a Backdrop / image entry.
- **EP-Q02** Replace removes an earlier preset's item group with
  everything in it; a hand-made item the user parented inside that group
  goes too. Items parented under it from outside move to the root where
  they stand. *Provisional.*
- **EP-Q03** `preset.saveAs kind:environment filename:…` (no copy option on
  the command) keeps picture paths as they are (relative only when
  beside or under the preset); the dialog's Copy Images is the only way
  to copy. *Provisional.*

## Material editing (branch material-editing, 2026-11-12)

- **MAT-ED-Q01 Dispersion preset units.** *Decided by Jason 2026-11-12:*
  the preset values (Diamond 0.044, Zircon 0.038, Quartz 0.013, Silica
  Glass 0.01, Flourite 0.007) are physical dispersion, the gemological
  B−G figure (n at 430.8 nm − n at 686.7 nm). Picking one sets Dispersion
  (OpenPBR transmission_dispersion_scale) to 100 % and Abbe Number to
  (IOR − 1) / (k × figure), with the material's current Refractive Index
  and k = (n_F − n_C) / (n_B − n_G) ≈ 0.585 from a two-term Cauchy fit
  (`operandi_core::dispersion`; diamond gives Abbe ≈ 55, quartz ≈ 72).
  The list shows the figures; (new) saves the material's figure computed
  back from IOR, Abbe Number and Dispersion. With an index of 1 or less a
  pick is refused with a status message.

## LXO legacy (format 4.x) leniencies — 2026-11-12 (branch lxo-legacy-relax)

Asked for by Jason; these relax LEG-10/LEG-12 and are *provisional* until
the spec side confirms them.

- **LXO-LEG-Q01** Rotation orders other than ZXY: provisional, the order's
  letters are read as the order the axes apply ("zxy" = Z, then X, then Y,
  as for ZXY today) and converted once to ZXY angles giving the same
  orientation. Is that the reading Modo uses? Every converted mesh gets a
  per-mesh note ("rotation order XYZ converted to ZXY (same orientation)").
- **LXO-LEG-Q02** Pivot / Zero transform items in a mesh's xfrmCore
  stack. *Answered by the spec side 2026-11-15* (a pivot is a "Pivot
  Position" / "Pivot Position Inverse" pair wrapping rotation and scale; a
  Zero layer is an extra item holding the real offset while the core item
  reads 0), and rebuilt: the whole stack is composed in stack order as
  matrices (lowest ordinal applies first, as core scale 0, rotation 1,
  translation 2), every scale, rotation, translation and transform item
  included, each rotation in its own order. A core-only stack reads exactly
  as before. A pivot pair ("N" and "N Inverse") cancels when the pivot is
  zero or nothing between them rotates or scales. A result that is an exact
  TRS becomes the item transform (note "placed by its whole transform
  stack"); one with shear keeps its position as the transform and bakes the
  rest into the points (note). An item of another type, an unknown channel
  or a non-numeric value refuses the mesh's group with a plain reason, and a
  stack item's own problems (e.g. animation) now refuse it too. *Still
  provisional:* the inverse item is composed as its channels read (they
  hold the inverse offset); a `transform` item reads only pos/rot/scl
  channels (T·R·S, empty = identity). Confirm both.
- **LXO-LEG-Q03** A LINK whose target is above 0x7FFFFFFF: provisional, a
  link to nothing, left out with a count. `xfrmLocal` links still refuse.
- **LXO-LEG-Q04** Procedural modelling (`deformers` / `chanMods` links
  between a modeled item and a non-modelling one): the mesh's group is left
  out with a plain reason naming the ops; a file with no other mesh to
  import is refused with one plain sentence. Item-group membership
  (`itemGroups`) no longer blocks a mesh.

## Matcaps in the preset browser (MATCAPS MC-01..11) — 2026-11-12 (branch claude/project-thread-i94glh)

Spec: preset-browser-gaps-2026-11-12/MATCAPS.md. *Provisional* readings:

- **MC-Q01 (MC-02)** One click with Alt to preview a matcap until the
  pointer leaves its tile (the spec's nice-to-have) is not built.
- **MC-Q02 (MC-08)** "The view's status line" is the app's status line:
  it says "Matcap not found: name" once when the active view's matcap file
  can't be read. The view draws Clay Studio; the saved choice keeps the path,
  so the matcap comes back if the file does.
- **MC-Q03 (MC-02/03)** Double-click and drag switch only the view's
  *active* group to the Matcap style (as `view3d.shadingStyle Matcap`), not
  the inactive meshes' style. Right?
- **MC-Q04 (MC-06)** Use in All 3D Views runs
  `operandi.view3d.matcap name:custom image:<path> all:1`; `all:1` also
  switches every view's active group to the Matcap style. The `all:`
  argument is new on an Operandi-only command (registry thread told).
- **MC-Q05 (MC-05)** The Matcap menu is Viewport Properties ▸ Matcap ▸
  Image: built-ins, then a Library submenu (one submenu per folder below a
  "Matcaps" folder, "Matcaps" for pictures right in one), then Custom Image
  with its path field and Load Image… (the spec's Load File…). The list is
  found in the background from every root, again when the roots change,
  after Refresh and every 30 s.
- **MC-Q06 (MC-01)** In a Matcaps folder every picture is a matcap, HDR
  and EXR ones too, and none are read as texture-set maps. A `name.txt`
  beside a picture is its note (MC-11) and isn't listed as a file.
- **MC-Q07 (MC-07)** Pictures are read at 256×256 (the size the Matcap
  style has always used), so the 1024 cap never comes into play.
- **MC-Q08 (PG-01/MC-09)** The five starter folders are made only when the
  Presets folder doesn't exist or holds nothing, so an existing install
  doesn't get them and a folder the user deletes isn't put back.

## Preset browser gaps P1, meshes (PG-01..08) — 2026-11-12 (branch claude/project-thread-i94glh)

Spec: preset-browser-gaps-2026-11-12/GAPS.md. *Provisional* readings:

- **PG-Q01 (PG-02)** Settled (Jason, 2026-11-12): saving a mesh is a drag
  from the Item List onto a browser folder only; no drag out of a 3D view
  (a drag in the view moves things). The menu says Save Mesh Preset… when
  every selected item is a mesh.
- **PG-Q02 (PG-04)** Centre on Ground is a check box in the save dialog
  (`preset.saveAs centerOnGround:`), not in the small drop menu, which keeps
  its one-click entries. It applies to item and assembly presets.
- **PG-Q03 (PG-06)** Shift-drop rests the bottom middle of what arrives
  (box centred on X/Z, lowest Y) on the first mesh surface under the
  pointer, else on the work plane. It isn't turned to the surface's normal.
  The drop isn't yet replayable as its own command (the map's
  `preset.dropMesh` / `preset.dropScene` would carry the position): which
  arguments do they take?
- **PG-Q04 (PG-06/07)** Double-clicking a model file now adds it at the
  origin (it used to open it as its own scene); right-click ▸ Open does
  that. Double-clicking a scene still opens it.
- **PG-Q05 (PG-07)** `scene.importReference` now adds to the current scene
  (registry ruling), so File ▸ Import… does too; Open… still opens a tab.
  An imported Operandi scene brings its camera and light too unless
  `cameras:false lights:false`. A Modo scene's groups the reader refuses
  are left out with the report in the status line, without the partial
  import question.
- **PG-Q06 (PG-05)** Scene and model thumbnails render the file's meshes
  alone in the default grey material; files over 256 MB keep the 3D glyph.
- **PG-Q07 (PG-08)** A mesh dropped on a mesh is always a new item; nothing
  merges (as before).
- **PG-Q08 (PG-07)** (decided, Jason 2026-12-04) Imported items arrive
  shown but not selected, and the selection stays as it was. PG-07 had
  them selected; a model of thousands of parts then arrived with every
  part selected. Loading an Assembly preset still selects what it adds.

## Modo content folder — 2026-11-12 (branch claude/project-thread-ssvwc2)

Spec: BEHAVIOR-MODO-CONTENT-FOLDER (MC-01..40), stages 1 and 2. Black-box
only (Q-MC1): nothing below was worked out from a Modo file.

- **MC-Q01** `DESC` byte layout isn't published beyond "primary item type
  and a user-friendly description". Provisional: two zero-terminated UTF-8
  strings (LWO2's S0), type then description; anything else is ignored.
  The kind word comes from plain words in the type ("material",
  "environment", "assembly", "mesh"…), else from the FORM type. What are
  the item type names, so "Material preset" etc. are exact?
- **MC-Q02** `PRVW` is "compressed image data, flag 1 = PNG" but its header
  isn't published. Provisional: the PNG is found by PNG's own 8-byte
  signature within the chunk's first 64 bytes; no signature, no picture.
  What is the header (size, flags) before the image?
  *Update 2026-11-14 (lxoxide, see docs/DEPENDENCIES.md):* the header is
  u16 width, u16 height, u32 pixel format, u32 flags (1 = PNG); the PNG
  starts at byte 12. The signature search stays as a fallback.
  Also: a mesh preset's layers with no mesh ITEM now import as meshes in
  place, named after the layer (provisional).
- **MC-Q03** `THUM` ("uncompressed 8-bit RGBA") has no published width or
  height, so it isn't used: MC-30's order is PRVW → kind icon for now.
  Where are THUM's dimensions?
- **MC-Q04** `.lxl` FORM type is marked `[?]` (LXPM?). Provisional: a mesh
  preset may be `LXPM` or `LXOB`; anything else (e.g. `LXPR`) is refused
  with its type named. Its body is read exactly like a scene; unknown
  chunks are skipped by size, and a preset with no readable mesh is
  refused.
- **MC-Q05** MC-01 route 2 (drop into the Library folder): provisional,
  every folder in the library folder becomes a root once, like packs, so
  one the user removes doesn't come back. Symlinks are followed; Finder
  aliases and Windows shortcuts are not (they need OS APIs) — needed?
- **MC-Q06** "Under the pointer" for a dragged mesh preset: provisional,
  PG-06's rule as for model files: a plain drop lands at the origin, a
  Shift drop on the surface or work plane under the pointer. MC-11 says a
  drag lands under the pointer; is the Shift rule fine for .lxl?
- **MC-Q07** MC-13 "kit plumbing": only the listed extensions (.lxm .py
  .pl .lua .cfg) are hidden; folders are never hidden, since kit folders
  aren't defined. Should any folder names be hidden?
- **MC-Q08** Copy Into Library copies into `<library>/<folder name>`; a
  folder of that name there asks first (overwrite replaces files of the
  same name, keeps others). Hidden OS files are left behind.

## Environment Texture Locator — 2026-11-13 (branch env-texture-locator), provisional

From the coordinator's brief (no spec folder yet).

- **ETL-Q01 XYZ composition.** *Decided (Jason, 2026-11-13).* XYZ turns X
  first (Rz·Ry·Rx on column vectors), matching IT-O-H3's measured matrix,
  so all six orders turn their first letter first. Native v44: items saved
  in the old Z-first XYZ with two or more non-zero angles open in ZYX,
  which turns the same way (one angle or none turns alike in both and stays
  XYZ). LXO and USD use the corrected XYZ.
- **ETL-Q02 Light Probe.** *Answered (research, 2026-11-13).* Spherical is
  latitude-longitude; Light Probe is a mirror-ball photo unwrapped to the
  whole sphere. Environment image layers start Spherical about Y in ZXY;
  pre-v44 environment locators saved as Light Probe (drawn as
  latitude-longitude then) open as Spherical. Light Probe draws in the
  viewport and Cycles through `environment_probe_uv`.
- **ETL-Q02b Mirror ball or angular map.** *Open, provisional.* Light
  Probe is built as a true mirror ball (the photo taken along -Z of the
  locator frame, centre = +Z, rim = -Z, +Y up). Is it that, or the angular
  (Debevec) map, where the radius is linear in angle? And which way does
  the ball face by default?
- **ETL-M1 Mirrored sky.** *Decided (Jason, 2026-11-13).* The
  latitude-longitude sky read mirrored (text backwards) in the viewport
  and in Cycles alike; u now grows toward -X from +Z, so looking down -Z
  the picture reads left to right. Every scene's sky flips to the correct
  orientation.
- **ETL-Q03 Mapping on the sky.** Horizontal/Vertical Repeat, Repeat U/V,
  U/V Tile Offset, UV Rotation, Texture Offset Strength and Falloff are
  saved but don't change the sky in the viewport or Cycles (Cycles would
  need a mapping step and an ABI change). Should they apply to the
  latitude-longitude coordinates, and in which order (repeat, offset,
  rotation)? Falloff and Position have no meaning for a picture at
  infinity; Auto Size is greyed.
- **ETL-Q04 Starting order.** New environment image locators start in ZXY
  (brief). Locators from older files keep their order (XYZ), so a picture
  turned about X or Z doesn't move when it opens.

## SPEC-EDGE-EXTEND-ROTATE-SCALE v1 (2026-11-13, branch claude/project-thread-js1l2r)

- **EXT-RS-Q1 Order and centre.** *Provisional.* Offset (global and
  Local) first, then Rotate (X, then Y, then Z, as Transform) and Scale
  along the action axes about the action centre moved with the Offset, so
  EXT-RS-02 gives a 1 m square 1 m lower. Local offsets are scaled and
  turned with the edge. With Segments > 1 each row takes its share of every
  value (Rotate sweeps round in steps). Is that the order, and do the
  middle rows interpolate like this?
- **EXT-RS-Q2 Scale drag.** *Provisional.* Scale squares use Transform's
  feel (1 % per pixel, Ctrl scales all three) and stop at 0.1 %; typed
  Scale may be any finite value, negative included. Is negative scale
  allowed in the original?
- **EXT-RS-Q3 Local offsets on fins.** *Provisional.* An interior edge's
  Inset/Shift use its first neighbouring polygon (the one the fin is built
  off, EXW-Q02). Positive Inset moves the new edge outward, away from its
  polygon, in the polygon's plane; where two selected edges meet the point
  is mitred. Is outward the positive direction?
- **EXT-RS-Q4 Make UVs.** *Provisional.* U or V runs 0..1 outward across
  the new strip (row k at k/Segments); the other direction runs 0..1 along
  each connected run of selected edges by length. The values go into the
  "Texture" map (made if the mesh has no map; else the first map). Other
  maps get unassigned corners. What are the real values and map?
- **EXT-RS-Q5 Defaults.** *Answered (research, spec v1.1, 2026-11-13).*
  Move handles on; Rotate, Scale and Local off; Plane None; Haul Global;
  Make UVs U (the reference name map was right).
- **EXT-RS-Q6 Integer values.** *Answered (research, spec v1.1).*
  planeHandle none=0, move=1, scale=2; hauling global=0, local=1; uvs
  none=0, u=1, v=2. tool.attr takes the integers and the readable names.
- **EXT-RS-Q7 Shift+click.** *Provisional.* Shift+click (or Shift+drag)
  keeps the extension and starts one from the new outer edges with the same
  values, shown at once; the action frame is resolved again on the new
  edges. Each extension is its own undo step after Drop (as Bevel's TA-07).
  Shift+click before any extension does nothing and says why.

## Selection falloff and Flex (tutorial-gaps-2026-11-13, SPEC-SELECTION-FALLOFF-FLEX)

Built from the spec's reading of the guide; nothing measured yet. Each is
the provisional choice in `falloff.rs` / `deform.rs`.

- **SF-Q1 Ring weights.** *Open, provisional.* Points carry the weight;
  ring r (edges in from the border) weighs `shape(r / Steps)`, so with
  Steps 2 and Linear the border is 0, the next ring 0.5, the next 1
  (SF-01). Is the ramp offset by half a ring, or carried by polygons?
- **SF-Q2 Edges and points.** *Open, provisional.* Polygon mode: the border
  is the selected polygons' points shared with an unselected polygon (a
  mesh's open edge is not a border). Vertex and Edge modes: the border is
  the selected points (points of selected edges) with an unselected
  neighbour along an edge. A single selected edge loop is all border and
  doesn't move. How does the reference count rings for edges and points?
- **SF-Q3 No border.** *Open, provisional.* A selection with no border
  (a whole closed mesh, or nothing selected) weighs 1 everywhere.
- **SF-Q4 Inward or outward.** *Open, provisional.* The ramp runs inward
  from the border (the guide), not outward from the selection.
- **SF-Q5 Defaults.** *Registry, 2026-11-13.* Steps 2, Shape Smooth (shape
  index 3), In/Out (p0/p1) 0. The spec's table said Linear; the registry's
  attribute default wins.
- **SF-Q6 Flex's axis outside Polygon mode.** *Open, provisional.* Flex sets
  Selection Border centre and Selection axes (`center.border` +
  `axis.select`). Selection axes need selected polygons, so in Vertex and
  Edge modes Flex keeps the current axis. Dropping Flex gives back the
  action centre (and falloff) from before it started, even when the user
  changed it while Flex was open.
- **SF-Q7 Right-drag.** *Open, provisional.* With a Selection falloff under
  a live tool, a right-drag anywhere changes Steps (one per 20 px right,
  fewer to the left, never below 1) instead of the tool's own right-drag
  (Transform's scale). Flex blends positions like other falloffs
  (FAL-M-02), not angles like Twist (TW-Q1).

## Bend (tutorial-gaps-2026-11-13, SPEC-BEND)

Built from the spec's reading of the guide; nothing measured yet.

- **BD-Q1 Item mode.** *Open, provisional.* Bend refuses Item mode, like
  Push and Smooth.
- **BD-Q2 Beyond the spine's end.** *Open, provisional.* Points past the
  end turn rigidly with it (they continue along the end's tangent).
- **BD-Q3 Arc or ramp.** *Open, provisional.* A true arc: the spine keeps
  its length and curls onto a circle of radius Length / Angle; points
  beside it keep their offset along the bend axis and move in or out with
  the radius.
- **BD-Q4 Bend direction.** *Open, provisional.* The bend leans toward the
  action axis most square to the spine (ties X, then Z, then Y), so a spine
  up Y bends toward +X with World axes; Element or Work Plane axes steer it.
  The registry's Two Handles isn't a reference attribute and isn't built.
- **BD-Q5 Starting spine and base.** *Open, provisional.* On activation the
  base sits at the bottom of the target's box along the work plane's up
  axis (centred across it) and the spine runs to its top. A press off the
  model moves the base to the work plane there; a press on the model only
  bends. Drag left/right = 0.5° per pixel; the spine's end square drags in
  the view plane (Ctrl: one world axis). Base X/Y/Z are Operandi fields
  (`operandi.base0..2`); the reference places it with the action centre.
- **BD-Q6 Falloff and Symmetry.** *Open, provisional.* A falloff blends
  positions (FAL-M-02). Symmetry isn't applied yet.

## Constrain to Background (SPEC-BACKGROUND-CONSTRAINT v1, tutorial gaps 2026-11-13)

Built with Screen Axis, Vector and Point; the readings below are
provisional until the measured v2.

- **BG-Q1 Hidden polygons.** Hidden polygons of a background mesh don't
  constrain (locked ones do).
- **BG-Q2 Default mode.** Settled by MC-06 (BEHAVIOR-MESH-CONSTRAINT v1):
  Screen Axis when first turned on; later turns, and later launches,
  bring back the last options.
- **BG-Q3 Double Sided.** Off by default; off, only polygons facing the
  search count (normal against the search direction).
- **BG-Q4 Miss.** A point that meets nothing stays where the tool put it
  (BG-03), each frame afresh.
- **BG-Q5 Subdivided background.** Answered (Jason, 2026-11-15): the
  displayed smooth surface, never the cage. Smooth polygons count as the
  pieces the viewport draws at the mesh's display level; Face polygons as
  they are.
- **BG-Q6 Screen Axis line.** The whole line of sight through the point is
  searched and the hit nearest the viewer wins (orthographic: along the
  view direction; perspective: from the eye through the point). So a point
  drawn on the work plane inside the base mesh lands on its front, as the
  tutorial's Pen strips do. Is the search really one-way from the point?
- **BG-Q7 Offset direction.** Along the surface normal, toward the side the
  search came from.
- **BG-Q8 Which tools.** Live tools apply it only when they move existing
  points without adding or removing any (Move, Rotate, Scale, Transform,
  Element Move, Slide, deformers); Extrude, Bevel and other point-adding
  tools are left alone, as is Item mode. Pen constrains every point it
  places or drags. Primitives and Draw tools aren't constrained.
- **BG-Q9 Vector mode.** The line through the moved point along its own
  motion; the hit nearest where the tool put it.
- **BG-Q10 Esc.** Esc over a view clears it when no tool edit is in progress
  (no applied live tool, empty Pen draft, no Draw tool or brush) and does
  nothing else; an armed tool stays for the next Esc.
- **BG-Q11 Names.** *Answered (registry thread, 2026-11-13).* The tool is
  `const.bg` (`tool.set const.bg on`, which the Edit ▸ Snapping entry
  runs); attrs geometry, bkgOffset, negative, dblSided, handle, target.
  geometry 0–3 = Off, Screen Axis, Vector, Point (list order, spec v1.1,
  to confirm). The reference lists geometry=0 and negative=1 as defaults;
  Operandi starts at Screen Axis (BG-Q2); Negative Offset now starts on
  (MC-06, settles spec v1.1 Q9).
- **BG-Q12 Target Item.** None (every background mesh) by default; a
  target that is active or hidden constrains nothing.
- Handle Constraint (MC-05/06): a stored, saved toggle, on by default,
  shown greyed with its reason. The only curve handles are the Draw
  tools' Bezier handles, and Draw tools aren't constrained at all
  (BG-Q8), so it has nothing to act on yet.

## Mesh Constraint button and popover (BEHAVIOR-MESH-CONSTRAINT v1, 2026-11-15)

Built on branch bg-constraint-subd. The answers below are the spec's
provisional Operandi choices.

- **MC-Q1 Button label.** Provisional: while on it shows the mode's name
  ("Background"); off, "Mesh Constraint"; with Option held, "Options".
- **MC-Q2 Pipe order.** Provisional: snapping first, constraint after.
  Snapping steers the tool's input (its handle), the tool moves the
  points, then the constraint pushes the moved points onto the
  background. The tool card's `layers.constraint` says which tools take
  part.
- **MC-Q3 Snapping and constraint.** Provisional: independent switches;
  turning one on or off never changes the other.
- **MC-Q4 Esc.** Provisional: only with no tool edit in progress (no
  applied live tool, empty Pen draft, no Draw tool or brush), as BG-Q10;
  the settings are kept for the next turn-on.
- Saved settings: everything but Target Item (it names an item of one
  scene) is kept in `mesh-constraint-preferences.json`; the on/off state
  starts off each launch. Is the on state meant to survive a relaunch?
- Popover header: following UIC-181 (as the Snapping popover does) it has
  no "Mesh Constraint" title, only the pin circle; the toolbar button
  names it. The spec's row 1 lists a header title.
- Row order: the spec lists Geometry Constraint last; Operandi keeps it
  first in both the popover and Tool Properties because it greys the rows
  under it (UIC-93, controlling field first). Needs Jason's call.
## Pen Make Quads (SPEC-PEN-MAKE-QUADS, 2026-11-13)

Built on branch claude/project-thread-irzez8. Provisional readings:

- **PMQ-Q1 Wall Mode together.** *Open, provisional.* Make Quads and Wall
  Mode can't both be on: each greys the other, and the core refuses the
  pair.
- **PMQ-Q2 Facing.** *Open, provisional.* Each quad runs
  `[previous left, previous right, right, left]`, where left is the
  clicked point and right its partner. On Drop the whole strip turns to
  face the viewer, like the ordinary Pen polygon (sum of its polygons'
  normals); Flip Polygon reverses that.
- **PMQ-Q3 Undo while drawing.** *Open, provisional.* Cmd+Z takes back one
  click: a point with its partner, the triangle's point, or one
  starting-edge point. The dropped strip is one undo step.
- **PMQ-Q4 Partner when turning.** *Open, provisional (changed
  2026-11-15).* The partner is the click plus the strip's last rung (the
  last pair's left → right, as it stands, so a dragged partner carries
  on), turned by as much as the strip's left side turns at the last left
  point. The first click after the starting edge has no turn yet and takes
  the edge as drawn, so on a steady curve every rung lags by one click's
  turn. A near U-turn keeps the rung unturned. The drag that follows a
  click guesses its partner again; a later drag (after picking the point)
  doesn't move partners already made. Was: always the starting edge's
  vector, which folded quads once the strip curved (Cartoon Kid eye).
- **PMQ-Q5 Constrain to Background.** *Built (2026-11-13, changed
  2026-11-15).* The click lands on the background. Its partner's rung is
  laid flat on the surface under the click and settled onto the nearest
  surface keeping the rung's length (plus the constraint's offset), not
  pushed along the view: along the view each rung stretched over a curved
  eye and the next guess copied it. The Ctrl+click end point lands like
  any new point.
- **PMQ-Q6 After the triangle.** *Open, provisional.* A Ctrl+click
  triangle ends the strip: further clicks are refused until Shift+click
  starts a new strip or the tool is dropped. Ctrl+click right after the
  starting edge makes a lone triangle.
- **PMQ-Q7 Other polygon types.** *Open, provisional.* Make Quads works
  for Subdivision and Catmull-Clark too (the strip's polygons take that
  type); the spec names Polygons only. Vertices, Polyline and B-Spline
  ignore it (greyed).
- **PMQ-Q8 Changing mid-draft.** *Open, provisional.* Make Quads, or a
  Type change that turns the strip on or off, is refused once points are
  captured (the pairs would read as a different polygon).
- **PMQ-Q9 Numeric route.** Unchanged: four numeric points with Make
  Quads make one quad (PN06), more are refused (Q-PEN-04).
- **PMQ-Q10 Weld on drag.** The spec says dragging a strip point onto
  another welds them "as for the Pen", but the Pen's Merge isn't built
  (PEN-R02); not built here either.

## Solid Sketch phases 1–4 (spec solid-sketch v0.3) — 2026-11-13 (branch claude/project-thread-xg0zvq)

Built to the most conservative reading; each is provisional and easy to change.

- **SS-Q01** (spec Q13) Answered in spec v0.4 (2026-11-14): Level 2 bakes one Catmull-Clark step into the cage (4× the quads), marked SubD; built on branch sketch-subdiv-level2.
- **SS-Q02** (spec Q2) A node takes at most six links (root) or five (others). Past that, an extra child gets a separate closed box instead of the spec's "split the nearest face". Where should a sixth link go, and where do an end node's loops sit?
- **SS-Q03** (spec Q8b) Auto Merge merges a link's two facing loops into one (at their midpoint) when the child's facing face lies behind the parent's along the run; that gives 18 quads for three big close nodes, as counted. If merging would make a bad polygon, the cage is built unmerged. What is the real "too close" distance?
- **SS-Q04** (spec Q5) A create drag sets the half-size to the pointer's distance from the node on the work plane; right-drag scales by ×e per 100 points to the right (uniform). How does Modo map drag distance to size?
- **SS-Q05** (spec Q4) Pressing on any node selects it and a drag moves it straight away.
- **SS-Q06** (spec Q8) In Destroy mode an empty-space click does nothing.
- **SS-Q07** (spec Q9) Negative is stored (panel greyed, scripts can set it) and changes nothing.
- **SS-Q08** (spec Q10) Picking a sketch up again makes the node that was current at Drop current.
- **SS-Q09** (spec Q11) "No" starts a separate sketch and leaves the layer's polygons (the old sketch's become plain polygons once the new one is dropped). Starting on a layer with geometry but no sketch keeps that geometry.
- **SS-Q10** (spec Q12) Answered by Jason, 2026-11-13: rotate rings use the usual axis colours (red about X, green about Y, blue about Z), not the documented reverse.
- **SS-Q11** (spec Q18) Auto Align and Auto Merge ship off and remember the last values used; Subdiv Mode comes from the preset each time.
- **SS-Q12** Node frame: X along the run from the parent (the root faces its first child, else the work plane's X), Y carried from the parent by the smallest turn, then Rotate and Twist. A node's own Rotate turns its box; for the root it only spins the box about the run, since the root always faces its first child.
- **SS-Q13** Ctrl-press on a node inserts on its first link out; on a leaf it adds a child there. Ctrl+Shift is treated as Ctrl.
- **SS-Q14** "Don't ask again" on the pick-up question is kept with the dialog settings (UIC-95 memory), not yet in the Preferences window. Clearing it needs a Preferences row.
- **SS-Q15** (spec Q15) Hidden args `tension`, `material`, `part`, `uvmap`, `uvProj`, `cenU`, `cenV`, `rotU` are accepted by `tool.attr solid.sketch`, stored with the sketch and unused.
- **SS-Q16** (spec Q16) Symmetry is ignored.
- **SS-Q17** (spec 5.5, #128) Override, Jason 2026-11-29: picking a stored sketch up again rebuilds only the sketch's own polygons; the layer's other geometry stays (the spec rebuilds the whole layer). The sketch's polygons are the ones matching its cage point for point; one edited since Drop stays as an ordinary polygon.

## Draw point modes, repeat transform, drag snap (specs draw-edit-repeat-snap-2026-11-13) — 2026-11-13 (branch draw-edit-repeat-snap)

Built to the most conservative reading; each is provisional.

- **RPT-Q5** (RPT-Q1..Q3) The repeat memory lasts for one tool session (dropped, cancelled or re-activated: gone); the pivot follows the current action centre each repeat; the fields restart at zero after each apply as before (HND-Q03), so they show neither step nor total. Element Move isn't covered (it has no "last amount").
- **DPM-Q5** (DPM-Q2) Bezier Delete keeps the neighbours' handles as they were (no refit).
- **DPM-Q6** (DPM-Q3) Delete may take a curve down to one point; it then waits in the tool as a first point, and Drop removes it (DRW-Q08).
- **DPM-Q7** (DPM-Q4) Mode comes back as last used, per tool; a curve reopened from the selection still opens in Edit (CV-20). Not saved between app runs.
- **DPM-Q8** Insert (Bezier) needs a click within 12 px of the curve; a click on a point or handle in Insert mode picks and drags it, as in Edit.
- **DPM-Q9** Pen Add now inserts after the current point (DPM-09) instead of always appending; Make Quads strips still grow at the end. Pen Undo steps back through adds, drags (one step each) and deletes, not only the last point.
- **DSN-Q6** (DSN-Q2) No hysteresis: leaving Inner Range lets the point go.
- **DSN-Q7** (DSN-Q4) Pen has no Straight Line / Right Angle / World Axis targets in Operandi yet, so DSN-11 has nothing to act on.
- **DSN-Q8** With snapping off, a dragged or placed Curve/B-Spline/Bezier point still joins another mesh point within 8 px (the existing join for Draw Patch). Should it, given DSN-T03/T06?
- **DRW-Q150** (#150, Leo 2026-11-29; beyond CV-20, needs Jason's OK) A plain click on a Curve, B-Spline or Bezier in Polygons mode, with no tool on, turns on that Draw tool in Edit mode on it (Preferences > Selection: Selecting a Curve Opens Its Tool, default on). In Edit mode a plain click past its points leaves the tool and selects as usual. Shift/Ctrl clicks, the lasso and clicks under a modeling tool never open it. *Provisional.*
## Direct Caustics and Absorption Distance — 2026-11-13 (branch whiskey-caustics), provisional

- **DC-Q01 Light kinds.** Spot, point, area and directional lights all cast
  direct caustics (Cycles' MNEE takes all four); cylinder and mesh lights
  don't. Is that the reference's set?
- **DC-Q02 Photon rows.** Operandi has no photon map: Total Photons, Local
  Photons and Walkthrough Mode are saved and shown but don't change the
  render. Cleaner caustics come from Maximum Quality. Fine, or should
  Total Photons scale samples somehow?
- **DC-Q03 Shader visibility.** A Glass surface whose Shader has Visible to
  Refraction off casts no direct caustic. Correct?
- **DC-Q04 Caustics on see-through surfaces.** A surface that casts
  (see-through Glass) receives no direct caustics; every other mesh does.
  Which surfaces receive in the reference?
- **DC-Q05 Indirect Caustics row.** The spec lists it in the Global
  Illumination tab's Caustics section, so it moved there from Settings >
  More (render item spec v1.2). Is it in both places, or only here?
- **DC-L1 Limits (not a question).** MNEE needs smooth shading on the
  glass, follows at most 6 surfaces (glass, liquid and glass again use 4
  to 6) and only refraction (no mirror caustics from lights).
- **AD-Q4 Absorption Distance 0 on a solid.** Starting state: a closed
  slab, Transparent Color 0.5 grey, index 1, Absorption Distance 0. The
  spec (AD-02) expects 0.5 through it; Operandi tints at each surface the
  ray crosses, so 0.25 (0.5 in, 0.5 out), whatever the thickness. Kept as
  it was (it changes every existing transparent material). Should a solid
  tint once?
  **Answered 2026-11-13 (render fix list F4): tint once.** Built: a
  non-thin-wall see-through surface at distance 0 passes the square root of
  a constant Transparent Color at each crossing, so a closed solid passes
  the colour once.
- **AD-Q7 Distance 0 on an open sheet or a textured colour (provisional).**
  After F4, a single-sided open sheet (not Thin Wall) crossed once passes
  only the square root of the colour (0.71 for 0.5), and a textured
  Transparent Color still tints at each crossing (0.25 for 0.5). Should an
  open sheet be treated as a thin wall, and is a textured colour worth a
  square-root node?
- **AD-Q5 Transparent Amount below 100 %.** Absorption applies to the
  light that goes through (the see-through share); the rest is the opaque
  surface. Confirm.
- **AD-Q6 Overlapping volumes.** Where liquid overlaps glass both absorb
  (Cycles adds their volumes). Confirm.

## Viewport transparency (spec: tutorial-gaps-2026-11-13 SPEC-VIEWPORT-TRANSPARENCY v1, branch `viewport-transparency`)

Built as an Operandi improvement (Jason, 2026-11-14), not a reference match.

- **VT-Q01 Which styles.** Decided by Jason 2026-11-14: Advanced only.
  Every other style (Shaded, Texture, Default, Solid, Vertex Map, Gooch,
  Cel, Matcap) draws see-through materials solid. Transparency Override
  groups (VP-80) keep their own drawing.
- **VT-Q02 Keeping clear glass readable (provisional, by eye).** A
  see-through surface reflects 6 % of a light grey facing the eye, rising
  to 60 % at its silhouette, plus a small key-light highlight (gpu.rs
  `GLASS_*`). No refraction, IOR or absorption.
- **VT-Q03 Overlaps (provisional).** Items sort back to front by the centre
  of their bounds; inside an item the far side draws before the near side.
  Interleaved surfaces of two items can sort wrong (no per-pixel sorting).
  See-through surfaces don't write depth, so the wire and selection of what
  is behind still draw.
- **VT-Q04 Setting off, or a style that draws solid (provisional).** A
  see-through surface draws opaque but leans toward its Transparent Color
  (× 0.75) by its Transparent Amount, so Diffuse Amount 0 glass is light
  grey, never black. Subdivision surfaces big enough to draw as GPU patches
  (500k+ pieces) also draw this way for now.
- **VT-Q05 The setting.** Preferences > Display > Show Material
  Transparency, on by default (spec suggestion, undecided).
- **VT-Q06 Selection.** Selected see-through polygons draw solid in the
  selection colour, like a whole selected item, so what is selected stays
  clear. Picking still hits the nearest active polygon; to pick liquid
  inside glass, make the liquid the active mesh.
- **VT-Q07 Shadows.** Decided by Jason 2026-11-14: lighter by
  transparency. With Show Material Transparency on, a see-through surface
  casts a shadow lighter by how much shows through (98 % clear ≈ faint,
  50 % ≈ half); opaque casters and the setting off keep solid shadows.
  Built as a dithered shadow-map pass for items with see-through polygons
  only, which the lookup's 3×3 filter averages; the shadow is uncoloured
  (Transparent Color doesn't tint it).
- Dissolve folds in as an untinted see-through share.

## Symmetry for the modelling tools (symmetry-2026-11-13, phase 1)

- **SYM3-Q11 Solid Sketch twins with Symmetry off (provisional).** Q8's
  recommended answer (stay linked, nag) is built as: twins keep mirroring
  every edit even with Symmetry off; only new nodes get no twin. Confirm,
  or should edits go one-sided until Symmetry is back on?
- **SYM3-Q12 First Solid Sketch node off the plane.** **Answered (spec
  v3.1, SYM-B3-10 seen):** the first node always lands on the plane. Built.
- **SYM3-Q13 Edge Extend Rotate/Scale with Symmetry.** Offset is mirrored
  for the partner side; Rotate and Scale aren't yet (provisional).
- **SYM3-Q14 Loop Slice ring that is its own mirror.** A ring whose band
  crosses the plane along the axis cuts each edge from its walk direction;
  at positions other than 50 % such a cut can land off-symmetric.
- **SYM3-Q15 Symmetrize Polygons with loose points on the replaced side.**
  Refused with a message (provisional). Delete them, or keep and mirror?
- **SYM3-Q16 Symmetry Tool details.** Built from spec section 9 and v3.1.
  Open: the reference tool ID and argument names (Operandi uses
  `operandi.symmetry.tool` for now); the drag gain (right raises Threshold
  by the drag's world length); points near the plane (built: within half of
  Threshold, with no other partner, they snap onto it); whether it acts on
  the selection only or the whole mesh (built: whole mesh).
- **SYM3-Q17 Phase 2 provisional readings.** An Edge Slice path that crosses
  the plane is cut once (its mirror can't be placed on the first cut's
  pieces); Axis Slice's mirrored Offset assumes the cut box is centred on
  the plane; Clone/Array/Radial Array with nothing selected copy everything
  with the placement as entered; a polygon across the plane goes with the
  primary side's pass (Sketch Extrude, Clone).
- **SYM3-Q18 Toggle Symmetry's default key.** Section 8 asks for one key
  (Q2: the reference's key if it has one). Built unbound and remappable
  until research names the key.
- **SYM3-Q-OP01 Seam snap with the plane facing the view (provisional,
  2026-11-14).** With X Symmetry in the Left or Right view, every point
  sits on the seam on screen, so SYM3-23's screen test snapped every
  placed point to X = 0. Now the seam snap is skipped when the way to the
  plane runs within about 11° of the view ray. Is that the intended rule?
- **DRAW-Q-OP01 Depth of a placed point (Jason, 2026-11-14; provisional
  edges).** In a view without perspective, a new Solid Sketch node or
  Curve/B-Spline/Bezier point keeps the view-depth coordinate of the
  point it extends (the current one); only the two in-view axes come from
  the pointer. Kept on the work plane: Perspective views, the first point,
  a fixed work plane and Lock Preferred Plane. The Pen keeps its draft's
  plane (a polygon is flat). Should Perspective follow the previous point
  too?

## X-Ray / Ghost quick toggle (xray-toggle-2026-11-13)

- **XR-Q1 Default key for Toggle X-Ray.** Unbound (spec Q1); set it in the
  Input Map. Confirm none, or pick one.
- **XR-Q2 Picking in X-Ray (provisional).** Clicks still pick the nearest
  surface under the pointer, even where its front polygons are clear, as
  the spec says until measured; the middle-button lasso reaches hidden
  elements. Should a click in X-Ray pick through the clear front faces to
  what's behind them (the "select a joint inside a character" use case)?
- **XR-Q3 Styles (provisional).** The buttons work in every style but
  Wireframe, the same styles the Viewport Properties row allows (spec Q3).
  Confirm, or limit Ghost/X-Ray to the solid and advanced styles.
- **XR-Q4 Alt+click with Make Inactive Same as Active / Invisible
  (provisional).** Alt greys the buttons then (the inactive meshes follow
  the active ones, or aren't drawn) and a click says why. Confirm.

## Light view (view menu Light entry, coordinator brief 2026-11-14, branch `claude/project-thread-bywy7w`)

- **LV-Q1 Orbit point (provisional).** A light has no Target Distance, so
  orbit and dolly turn about a point straight ahead of it: on entering,
  where the light's aim passes the previous view's centre (1 m ahead when
  that's behind it); after that, as far ahead as navigation left it. Is
  there a stored distance, or another rule?
- **LV-Q2 Field of view (provisional).** A spot light's view fits its whole
  cone across the view's shorter side; every other light (and spots wider
  than 160°) uses a new view's lens. Confirm, or should every light use one
  fixed lens?
- **LV-Q3 Roll (provisional).** As in Camera view, the view keeps world up
  at the top, so navigating writes a light with no roll about its aim
  (visible on area and cylinder lights). Should the view take the light's
  own roll?
- **LV-Q4 (Current Selection) (provisional).** The view follows whichever
  light is selected and keeps the last one while something else is
  selected; the entry is greyed when no light is selected. Confirm, or
  should it fix the light selected at the moment of picking?

## Vertex Bevel batch 1 (vertex-tools-2026-11-14 v1.1, branch `vertex-bevel`)

- *VXB-Q1 and VXB-Q2 answered in spec v1.2 (VX-B08, VX-B09) and built.*
- **VXB-Q3 Inside points next to a clamped cut (provisional).** In the
  VX-B08 clamped case at L2, Operandi's inside rule matches one of the four
  check points within 0.01; the others are 0.011, 0.012 and 0.04 out (the
  sector beside the clamped cut sits 0.04 further out than the reference's
  (-0.4514, -0.5)). The reference pulls the inside points toward a clamped
  cut much more than the border does. Probe: the same case at L3 and L4,
  and a cube corner with one short edge at L2, listing every inside point.
- **VXB-Q1 Clamped fillets (answered).** When a clamp leaves a side's
  two cuts at different distances from the point (one edge shorter than
  Inset), no circular arc is tangent to both edges there. Operandi
  stretches the arc to meet both cuts (still tangent to both edges). Grid
  point 5 with point 6 moved to make one 0.1 m edge, Inset 0.2, Round
  Level 2: what does the fillet on that side look like?
- **VXB-Q2 Cap UVs (answered).** Fillet points take the UVs their place
  has inside their own polygon; cap points inside blend the corners'
  UVs (the centre the average of the original corners). Interior grid
  point, UV map on, Round Level 2: how are the cap's UVs laid out?
- *VXB-Q3 answered in spec v1.3 (VX-B11) and built.*

## Vertex batch 2: Merge and Join (vertex-tools-2026-11-14 v1.3, branch `vertex-merge`)

- **VXM-Q1 Merge / Join Discontinuous UV Values (provisional).** On (the
  dialogs' default), corners at a merged point whose UVs are now equal share
  one UV; corners with different UVs keep theirs, so seams stay. Off, every
  corner keeps its own UV even when the values match. Probe: two quads with
  separate coincident points on a shared side, UVs equal there; Merge with
  the option on and off, then move one UV in the UV view: does the other
  corner follow? And with different UVs: are they averaged?
- **VXM-Q2 One-point polygons (provisional).** Keep 1-Vertex Polygons keeps
  a polygon squashed to two corners as a two-point line. A polygon squashed
  to one corner is still removed, since Operandi's mesh has no one-point
  polygons yet (Create's Point Polygon, VX-CR01, will need them too). Which
  of the two does the reference keep?
- **VXE-Q1 Vertex Extrude starting Width (open, Jason).** Spec v1.3 VX-E
  says Width starts at 0; Operandi starts it at a tenth of the shortest
  edge (EXW-Q01) so dragging the Extrude arrow alone does something.
  Now 0, as measured (LO-05); LO-Q1 asks Jason to confirm.
- **LXO-LEG-Q05** (2026-11-14, branch lxoxide-borrow) Format 4.x records
  Operandi meets but doesn't use are skipped with a named note instead of
  refusing the file: sub-scene/reference records (IASS, AANI, REFS, SUBS,
  XREF), unknown ITEM/ACTN records, a repeated ACTN parent (first kept),
  a missing or non-UTF-8 ENCO (strings still read as strict UTF-8, except
  names: changed 2026-11-15 from the spec side's review, a name (item,
  VNAM, layer, polygon tag, vertex map) that isn't UTF-8 is decoded as
  Windows-1252 with a note "Name '…' decoded as ANSI (Windows-1252)"
  instead of refusing the file; with ENCO=2 it still refuses).
  Provisional: a channel stored twice keeps its value when both agree;
  disagreeing values, unreadable CHNV vector types and unreadable ACTN value
  types refuse only a modeled owner's group. Are any of these unsafe?
- **LXO-LEG-Q06** (2026-12-15, branch lxo-legacy-edge-weights) LEG-06
  said to keep subdivision edge weights once Operandi can store them; it
  can. Formats 2–4 now read a VMED SUBV map (dimension 1) with the format
  16/17 layout (type, dimension, name, then point A, point B, weight) and
  keep its weights as the mesh's edge weights, like the 16/17 reader:
  zero is no weight, and weights on edges no polygon has are counted in a
  note; an entry naming the same point twice is skipped silently.
  Answered 2026-12-15 by spec subd-uv-colour-edgew EWL-01..03 (formats
  3.0/4.0/4.1 confirmed; 2.x still assumed, EWL-Q1). Point subdivision
  weights (SUBV on VMAP) are still left out with a note.
- **LXO-OLD-Q01** (2026-11-14, branch lxoxide-borrow) LXO formats 2.x and
  3.x (Modo older than 8) are read by the format 4.x reader, mesh content
  only, using lxoxide (MIT, ea7ede6) as the reference for record layouts.
  *Provisional* rules, all built black-box (no Modo-saved file inspected):
  - LEG-OLD-01: 2.x/3.x are accepted instead of refused; every refusal now
    names the file's format (`[LXO format 2.1]`).
  - LEG-OLD-02: their LAYR settings after the item id (subdivision level,
    curve angle, tail length) aren't checked, since they don't change the
    polygon cage. The layer matrix must still be identity. See LEG-Q05 for
    sculpt data.
  - ITEM.CHNL (a scalar channel named by a string, no CHNM index) reads
    like CHAN.
  - LEG-OLD-03: an ITEM repeated with the same id, kind and name (common
    in presets) is one item, its records merged; channels that disagree
    refuse its group. The same id on a different kind or name still
    refuses the file.
  - LEG-OLD-04: links and action values aimed at items the file doesn't
    contain (the render item's `shadeLoc`, the scene's setup action) are
    left out with a note. Applies to format 4.x too.
  - LEG-OLD-05: PRST/PPRT item tags on any item (preset markers) are left
    out with a note.
  - LEG-OLD-06: one- and two-point polygons in FACE/SUBD/PSUB blocks are
    left out with a count, their tags and corner UVs with them; the other
    polygons keep theirs.
  - LEG-OLD-07: in a mesh preset (LXPM) of format 2.x–4.x, a layer whose
    item id names no mesh item imports as a mesh of its own (named after
    the layer, at the root), and a mesh item with no layer is left out.
    Scenes (LXOB) still refuse both.
  - A mask or other shader item's `shadeLoc` link to a mesh no longer
    refuses the mesh (LEG-12: shading, not placement or geometry).
  - A UV map giving one corner two values is left out, not the file.
  Still refused (counts from Jason's Modo Content, 914 files, 724 open):
  LEG-14 bad geometry 95, rig/schematic/dynamics/instance links 40,
  procedural modelling 32, offset layer pivot 8 (is a nonzero LAYR pivot
  an offset to add to the points, or only the pivot?), format 4.x layer
  settings or sculpt data 8, unknown item tags 4. Are any of the rules
  above unsafe, and what does a LAYR pivot do?
  - **LAYR pivot: answered by the spec side 2026-11-15.** Stored points are
    absolute; a nonzero LAYR pivot doesn't move them. Formats 2.x–4.x and
    the phase-1 reader (Q-LX-04, which added the pivot to the points) now
    import points as stored and note "layer pivot (x, y, z) kept as
    information only, not applied" per mesh. The Modo 16/17 strict reader
    still refuses one. Checked against the spec's world boxes for four
    local presets (Sofa_c683, Pendant Heart 01, Hand 01, Shelving_Enam):
    all match to 1e-4, axis for axis. Open: the legacy reader keeps Z as
    stored while phase 1 negates it; which is right for each format?

- **LEG-Q08** (2026-12-13, ACS3 format 4.1 samples at 6805cdf). *Provisional*:
  the observed 72-byte layer settings for Bolo and Dog and the IDSD, IDSS,
  PSTL, RPBM, RSIF, RSIS, RSIT and RSXL tags do not affect the cage. The layer matrix must
  still be identity. LXPR character presets carry inline setup action names
  (CHNN/CHNL and CHNS); gradients without a name table are skipped.
- **LEG-Q09** (2026-12-13, ACS3 Car and Bolo). *Provisional*: skip legacy
  mesh instances, schematic and rig bookkeeping links, and Dynamic Parent
  and Matrix Compose wiring. Keep the source geometry and static placement.
- **LEG-Q10** (2026-12-13, ACS3 format 4.1 hierarchy). *Provisional*: keep a
  mesh under its plain locator ancestry and read visibility as the corresponding
  native eye state. Unsupported transform stacks still leave the group out.
- **LEG-Q11** (2026-12-13, ACS3 character rig reconstruction). *Provisional*:
  choose Quad/Rex/Car from the distinctive module kinds and Retarget Biped from
  the preset tag. Fit the guides that match. Use the saved influence map names
  and item links to rebuild supported skin and rigid attachments.

## Modo material presets (.lxp), BEHAVIOR-LXP-MATERIALS v1.1 (branch `lxp-materials`, 2026-11-15)

Builder questions, all *provisional*:

- LXP-B01 Stage A: Incidence, Driver A–D, Process and Occlusion already
  existed. Incidence now also draws per pixel in the viewport (it was one
  flat value there, the head-on one). Reflection Color still reaches no
  render input (ST-Q05): a gradient on it folds into the channel but
  doesn't change the picture. Occlusion stays 1 in the viewport (Cycles AO
  only).
- LXP-B02 / LXP-B02b *Answered* (Research, 2026-11-15): OPM-Q09 stands,
  1 nit = 1 render unit; the spec's × 683 was a mistake. A `.lxp`
  Luminous Intensity is render-unit radiance taken 1:1 as
  emission_luminance, so White LED is 1.7 × lumiCol 0.98. The earlier
  `.lxp`-only ÷ 683 path is gone; glTF/USD are unchanged.
- LXP-B02a *Answered* (Research, 2026-11-15): any surface of radiance L
  renders pixel L whatever made it. Mesh and cylinder lights now feed
  their Emission with strength L, not π·L (a radiant exitance E would be
  E/π), so they are 1/π as bright as before (about 0.32×, −1.65 stops) at
  the same Intensity. Area lights keep power L·area·π, which Cycles shows
  as radiance L. Pixel tests: material, mesh light and area light, each
  pixel 1.0 at radiance 1 (`emission_units_tests`). Found on the way: a
  lamp (area, point, spot) with Visible to Camera but neither Visible to
  Reflection nor Refraction doesn't show to the camera, because Cycles
  only intersects lamps with MIS on and the bridge turns MIS on from
  those two rows only. Not changed here (it's a C bridge change).
- LXP-B03 Render-only settings (rays, clipping, exit colour, Specular
  Fresnel) go in the note but don't light the tile's info dot; only
  look-changing drops and approximations do.
- LXP-B04 A material with no stored `brdfType` reads as Physically Based;
  `blinn` and `ashikhmin` are the legacy models (§3.3). In the user's
  content: 394 none, 610 ashikhmin, 231 blinn, 37 gtr.
- LXP-B05 Layer order: siblings sort by their `parent` link ordinal,
  turned round when that puts the material on top. Nested masks are
  flattened into one group; a preset with several materials keeps the
  first ("only the first material kept").
- LXP-B06 LXP-05 "every bump/diffColor layer dropped" read as every Bump
  layer or every Diffuse Color layer.
- LXP-B07 *Answered* (Research, 2026-11-15): each gradient record is one
  number curve keyed by channel name (`value`, `color.R/G/B/A`) with an
  interpolation flag (0 curve → Smooth, 1 Linear, 2 Stepped). Built:
  colour effects build keys at the union of the R/G/B(/A) curves' inputs,
  a missing component holds the item's static channel value or 0, any
  stepped component steps the colour; a lone record on a colour effect is
  read as `value` and goes grey with "colour gradient had only a value
  curve"; unknown flags read Smooth with "gradient curve approximated".
  Provisional: a missing alpha curve with no static value is 1 (opaque),
  not 0.
- LXP-B07a *Answered* (published spec 7.6.7 and 10.6, 2026-11-15):
  ITEM-level GRAD = S0 name (empty = `value`), VX envelope, U4 flags;
  action GRAD = VX CHNM index, VX envelope, U4 flags, S0 name used when
  the index is 0. Built: actions apply parents first (PRNT) so a child
  wins, `setup` and `edit` only (the content's 69 `scene` actions and any
  `anim` are left out and counted), action GRADs replace item-level ones
  by channel name, and action CHAN values reach every item. Content
  survey: 0 colour-effect gradients go grey now.
- LXP-B07b *Provisional*: an action `CHNN` is read as CHAN with an S0
  name in place of the index (U2 type, VX envelope, value). None occur in
  the content, so it's untested against real files.
- LXP-B07c *Answered* (Research, 2026-11-15): percent-typed gradient
  values (34 of 170 records in the content) are 0–1 fractions like
  `float` ones, and aren't clamped: over 100 % is legitimate. Before,
  these 456 layers were dropped as "gradient with percent keys".
- LXP-B08 Out-of-range values (frequencies past 8, ratios, IOR) are
  clamped with a note; a locator scale of 0 keeps a 1 m texture size with
  a note. Colour space: Operandi reads colour maps as sRGB and data maps
  linear, so a `(none)` colour map is noted as read sRGB.
- LXP-B09 The "partial" badge is a small "partial" caption at the tile's
  bottom left (like MC-10's "geometry only") in the warning colour; the
  info dot is an accent dot at the top right whose tooltip is the note
  and whose click puts it in the status bar. The thumbnail stays Modo's
  PRVW (LXP-Q4: until we render our own). The UI bible wasn't on this
  machine, so no UIC numbers were checked.

## Item transform Reset + Freeze (freeze-transforms-2026-11-14, stage 1, branch `freeze-transforms`)

- **FRZT-Q01 Pivot (provisional).** Operandi items have no pivot offset
  channel: the pivot is the item's centre. So the bake is exact with no
  pivot term (rule 4.2.6 holds trivially). After Freeze Position or All the
  centre is at the parent's origin, as §4.1 says; it can't "keep its place
  on the mesh" because there is nothing to hold it. Revisit when a pivot
  channel lands (stage 2?).
- **FRZT-Q02 Animated channels (provisional).** Operandi has no keyframes
  yet, so no channel is animated and the "Position is animated, Freeze
  skipped" refusal (rule 4.2.8) has nothing to fire on. No keyed-channel
  test was possible. To build with animation.
- **FRZT-Q03 Instances (provisional).** Operandi has no mesh instances. The
  closest thing is a Mesh light whose prototype is the frozen mesh. With Use
  Prototype Transform on (default) it stays put. With it off the light draws
  the prototype's local points in its own frame, so a Freeze changes its
  shape; not compensated (that would rewrite the light's channels). Starting
  state: mesh light, Use Prototype Transform off, prototype rotated; Freeze
  All on the prototype. Should the light's shape be kept?
- **FRZT-Q04 Stored Solid Sketch (provisional).** A mesh that holds a Solid
  Sketch drops the stored sketch on Freeze, because its nodes are in the old
  local space and picking it up would rebuild in the wrong place. Option:
  transform the sketch nodes instead (only exact for similarity bakes).
- **FRZT-Q05 Children that would shear (provisional).** Baking a rotation
  under non-uniform scale is exact for the points (B = S⁻¹RS), but a rotated
  child would need shear to keep its place, which Operandi channels can't
  hold. That item's Freeze is skipped with a note ("… would shear under its
  non-uniform scale, Freeze Rotation skipped; try Freeze All on both"); the
  rest of the selection still freezes. Same for Scale/All with non-uniform
  scale and a rotated child. Start: parent scale 1,3,1 rotated Z 30°, child
  rotated Z 20°; Freeze Rotation on the parent. Is skipping right, or should
  the child be allowed to move?
- **FRZT-Q06 Freeze on mixed selections (provisional).** The panel shows
  Freeze when the active item is a mesh; a selection whose active item is a
  camera shows only Reset even if meshes are also selected. Item > Transform
  offers Freeze whenever any selected item is a mesh.

## Selection inference (selection-inference-2026-11-15 v1.1) — 2026-11-15 (branch selection-inference)

Defaults SI-Q03 (Crease and Split Normals from polygons: outline), SI-Q04
(plain Join lands on the last point in SI-07 order) and SI-Q05 (show the
inferred elements) are built as the spec gives them. Operandi readings:

- **SI-B01 Highlight look (provisional).** While a point or edge tool works
  on an inferred set, the viewport draws that set as the tool's own mode's
  selection (selected dots or edges, on the smooth surface through the
  shared path), not a separate lighter colour; the polygon tint of a
  Polygon-mode selection is not drawn until the tool ends.
- **SI-B02 Weld drag (not built).** The Weld drag tool still arms only in
  Vertex mode: it drags one picked point, so there is no set to infer.
- **SI-B03 Other-mode lists (provisional).** The inferred set is written
  into the tool's own element list (selected points or edges), which stays
  as the tool leaves it, also after Cancel; that list was ignored in the
  starting mode anyway (SI-04).
- **SI-B04 Kept selection after the edit (provisional).** The selection
  made in the starting mode is kept by index where the index still exists;
  for the tools tested (Vertex Bevel, Edge Bevel, Join, Align, Split) the
  index still names the same element. A tool that renumbers polygons
  would keep the wrong ones.
- **SI-B05 Selection falloff (provisional).** A Selection falloff reads the
  tool's own mode (the inferred set), not the starting selection.
- **SI-B06 Empty selection message.** A tool that refuses an empty set in
  its own mode refuses it from another mode with its own-mode message
  ("Vertex Bevel needs selected points in Vertex mode").

## Bridge in Edge mode — 2026-11-15

From Jason's report (two open border edges, Apply greyed). Spec:
`bridge-2026-11-05` (Edge mode BR16/BR17).
- **BRI-Q05 (reworked)** Bridge no longer needs default work plane, action
  center, falloff or bevel profile settings. It builds from the two
  selections alone in the mesh's own space, with no handle or drag for those
  settings to act on, so they are ignored. If the reference does use any of
  them for Bridge, which and how?
- **BRI-Q07 Curve and Smooth for edges (provisional).** The spec measures
  Curve only on facing polygons (section normals) and BR17 on coplanar
  edges (even spacing). For edges, the curve leaves each side across its
  edge in the plane of that side's border polygons: Curve uses one averaged
  direction per side, Smooth each point's own. A side whose polygons don't
  lead towards the other side (a lid's rim seen from straight below) leaves
  straight. Start: a flat quad's border edge and a wall quad's bottom edge
  one unit across and up; Segments 3. What path does the reference take?
- **BRI-Q08 Flip, Reverse Direction and Remove in Edge mode
  (provisional).** An edge bridge always runs against both borders' corner
  order so it faces like the polygons it joins; Operandi's mesh rules need
  that (no inside-out joins, no edge with three polygons). So Flip Polygons
  and Reverse Direction are greyed and ignored in Edge mode, and Remove
  Polygons has nothing to remove. When the two sides face opposite ways the
  only bridge would cross itself, so it is refused with "Flip one side's
  polygons, then bridge". Edges inside the surface (polygons on both sides)
  are refused too. Does the reference build an inconsistent or non-manifold
  bridge in these cases?

## Falloffs batch 1 — 2026-11-15

Spec: falloff-2026-11-15 BEHAVIOR-FALLOFFS v1.1 (project files), batch 1.
- **FO-Q04 (provisional default).** Selection Steps by mouse: with a tool
  that takes falloff open, a right-click (moving under 4 px) adds one Step;
  a right-drag adds one per 20 px right and removes one per 20 px left. It
  acts on the first Selection layer in the stack. Does the reference use a
  click, a drag, or both, and which way adds?
- **FO-Q09 (answered, Jason 2026-11-15: "ok for deviation").** The row is
  **Shape** on every falloff and on Tweak, where the reference says Shape
  Preset on the geometric ones. Approved bible deviation.
- **FO-17 not reachable yet.** A tool that ignores falloff refuses to start
  while a falloff is active (FAL-T, `falloff_refusal`), and the menu is greyed
  while such a tool is open, so the greyed "This tool ignores falloff"
  section never shows. Should such tools start and ignore the falloff instead?
- **FO-16.** With no tool open the falloff sections show under Tool
  Properties' "Select a tool" line (no separate empty header row).
- **Unbuilt rows left out (UIC-117):** Use World Transforms (batch 3).
- **FO-40 default End.** Factory End is now 0,1,0 (measured); FO-04 still
  fits it to the selection when a tool is open.

## Falloffs batch 2 — 2026-11-17

Spec: falloff-2026-11-15 v1.1, batch 2 (G12 Element, G13 Soft Selection,
G14 Coplanar).
- **FO-Q05 (provisional default).** Soft Selection Radius by mouse: with a
  tool that takes falloff open, a right-drag changes Radius, one metre of
  view per pixel at the selection's centre, right for more. With Use
  Connectivity, distance runs along polygon sides from the selection;
  without, straight-line. A Selection layer in the stack takes the
  right-drag first (Steps).
- **FO-Q06 (provisional default).** Coplanar: the selection's polygons (the
  selected ones in Polygon mode, otherwise those whose corners are all
  selected) set one facing, their summed area-weighted normal. Polygons
  facing within Angle of it take part (spreading across shared sides with
  Use Connectivity), each weighing Shape(angle / Angle); Angle 0 takes
  polygons within 0.01°. A point takes the most of its polygons. Is the
  angle measured against the selection's facing or against the neighbour
  it spreads from, and does "coplanar" also need the same plane offset?
- **FO-Q11.** Element: Range is measured from the picked element's points
  in every mode, as Tweak does (TWK-12); FO-45 says from its centre for the
  Center modes. Which? (The Center modes do put the action centre at the
  element's centre.)
- **FO-Q12.** Element press: with Move/Rotate/Scale/Transform and an
  Element layer, a press off the handles picks the element under the
  pointer (the falloff's Element Mode decides which kinds), puts the action
  centre on it and drags freely; each press is its own undo step. A press
  on the handles drags the last pick. Nothing moves before the first pick.
  Is the selection ignored entirely (as built), and should the handles jump
  to the element on hover?
- **FO-Q13.** Reaching outside the selection (FO-47) is built for the
  transform tools (Move, Rotate, Scale, Transform and their presets). The
  other tools that take falloff (Bevel, Smooth, Push, Slide, Bend, edge and
  vertex tools) still work on the selection only, with these falloffs
  weighting inside it. Should any of them reach too?
- **FO-Q14.** Command names `falloff.softSelection`, `falloff.element`,
  `falloff.coplanar` and their keyed options (radius, connectivity, angle,
  mode, range, connect, shape, p0, p1, mix) are our guesses; the reference
  name map has none for them.
- **Always Raycast** is stored and shown; Operandi always picks on the
  surface it draws, so it changes nothing (provisional).
- **Show Vertex / Show Edge** draw for the first layer only (greyed on
  added layers); Show Weights (proposed) is the View ▸ Show Falloffs toggle.

## Falloffs batch 3 — 2026-11-17

Spec: falloff-2026-11-15 v1.1, batch 3 (G07 World Transforms, G08 draw by
drag, G09 per-axis handles, G10 Cylinder).
- **FO-05 (provisional reading).** Choosing Linear, Cylinder or Radial in
  the Falloff menu, or the section's **Draw in View** button, arms
  drawing: the next unmodified press off the handles sets the origin (on
  the plane facing the view through the tool's centre), the drag sets the
  size, the release accepts, and drawing disarms. Otherwise presses select
  or drive the tool as before. Linear runs press → release point; Radial is
  a sphere and Cylinder a tube of the dragged radius. Does the reference
  draw on every press while the falloff is the active tool, and does Radial
  get one size or three?
- **FO-35 default off (measured) changes old behaviour on moved meshes.**
  Falloffs are now read in each mesh's own space unless Use World
  Transforms is ticked; Auto Size and the deform presets (Soft Move, Taper,
  Twist…) fit in the active mesh's own space. For meshes at the origin
  nothing changes.
- **FO-40/41/42 per-axis handles.** Short lines in the axis colours, 34 px
  long, from Linear's Start and End and from Radial's and Cylinder's
  Center; each moves that one coordinate (in the falloff's own space).
- **FO-42 Cylinder outline (proposed):** rings across the Axis at the
  centre and two radii either side, joined by four lines; Size handles for
  the two cross axes only. Choosing Cylinder with a tool open fits it to
  the selection (FO-04); Linear and Radial keep their last settings
  (FAL-M-03), as before.
- **#839 (provisional, FAL-M-04/06, FO-05).** With a geometric falloff
  chosen, pressing Auto Size fits its layer once. In Item mode it fits the
  visible selected meshes. A successful fit of the primary layer finishes
  its pending draw so the next viewport drag can use the fit. Do these
  Item-mode and draw-completion rules match the reference?

## Falloffs batch 4 — 2026-11-17

Spec: falloff-2026-11-15 v1.1, batch 4 (G11 Screen, G15 Lasso, G16
Airbrush).
- **FO-Q08 (default taken: yes).** Screen, Lasso and Airbrush weights are
  worked out from the view when drawn or painted and stick to the points
  ("stamps", per stack layer and mesh); moving the camera afterwards
  changes nothing. Editing Screen's or Lasso's options works the stamp out
  again in the current view. Topology changes drop a stamp (weight 0).
- **Drawing.** Choosing Screen or Lasso arms drawing (as FO-05), and so
  does their Draw in View button: Screen's press sets Center, the drag its
  Size; Lasso draws its Style (Lasso freehand, Rectangle corner to corner,
  Circle from its centre, Ellipse in a box) and stamps on release. Screen
  has no on-screen handles yet (Draw again or type Center/Size).
- **Airbrush.** With a tool that takes falloff open (or none), an
  unmodified press off the handles paints; each pointer sample adds
  Strength × Smooth(d / Size), clamped to 1, and the live tool re-applies
  with its current values (so set the tool's values first, then scrub).
  Right-drag resizes the brush, 1 px per px. "Clear Paint" empties it.
  The paint stays until the falloff type changes.
- **Transparent** (Screen, Airbrush): off, a point counts only when a
  polygon around it faces the view. Lasso always projects through.
- **Lasso Use World Transforms** is stored only: the shape's weights are
  fixed when drawn.

## Falloffs batch 5 — 2026-11-17

Spec: falloff-2026-11-15 v1.1, batch 5 (G17 Noise, G18 Vertex Map colour
and morph maps, G20 Image).
- **FO-50 (proposed shape).** Noise is our own gradient noise of position
  ÷ Scale with a fixed seed, mapped −1..1 → 0..1 (0.5 on every lattice
  point). Reads own-space or world positions per Use World Transforms.
- **FO-49 colour and morph maps.** The falloff menu's map picker (still
  labelled Weight Map) now lists morph and colour maps after the weight
  maps, marked "(morph)" / "(colour)"; the sculpt tab's picker lists weight
  maps only. A colour map's point value is the mean of its corners'
  colours; Magnitude = mean of R, G, B; Component Index 0..3 = R, G, B, A.
  Morph: Magnitude = offset length, Component 0..2 = X, Y, Z. A name used
  by more than one kind reads the weight map, then the morph, then the
  colour map. With two Vertex Map layers each reads its own Mode/Index.
- **FO-54 Image.** The picture is chosen with Browse… (any format the app
  reads; turned to grey) and kept for the session, not saved with the
  scene. Laid over the view, it spans the view's height, centred, at
  Scale 100 %; Pos is in picture widths/heights. Weights are stamped when
  chosen or edited (FO-Q08), like Screen. Soft Border fades each tile's
  edges over that per cent of its half-size. Through the UV map, each
  point uses the mean of its corners' UVs in the mesh's selected UV map.
  No on-screen handles yet (FO-54's centre/rotate handles); Mix Mode is
  shown (Operandi adds it).

## Falloffs batch 6 — 2026-11-17

Spec: falloff-2026-11-15 v1.1, batch 6 (G19 Path, G21 Curvature).
- **FO-53 Path (provisional gestures).** Choosing Path turns on point
  adding (the section's Add Points / Stop Adding Points button toggles
  it): each unmodified click off the handles adds a control point on the
  plane facing the view through the last point (the tool's centre for the
  first). Points are falloff handles: drag one to move it. Clear Path
  removes them. The curve is our own Catmull-Rom through the points (not
  the curve tool's); weight Smooth(distance / Size). Points live in the
  mesh's own space unless Use World Transforms is on. They are tool
  context, not saved. Should clicks add points only with no tool open?
- **FO-Q07 Curvature (provisional formula).** Each point's bend is how far
  its neighbours' average sits below it along its normal, divided by their
  mean distance (positive on bumps, negative in dips); weight = 0.5 +
  bend × Scale, clamped to 0..1. Flat areas weigh 0.5. This doesn't yet
  match "low Scale favours concave, high Scale convex"; it needs the
  reference's formula or measured cases.

## Join with Symmetry — 2026-11-15

From Jason's report (cartoon kid tutorial: edge Join with Symmetry on
refused "needs exactly two selected edges", because symmetric picking
selects four). No spec covers Join with Symmetry.
- **SYM-JOIN-Q1 (provisional).** Edge Join / Join Averaged: with a pair of
  edges on each side and none on the centre line, each side's pair joins by
  itself (first pick onto second, or halfway), in one weld, so points the
  pairs share on the plane weld once. Two edges (one side, on or across the
  centre line, an edge and its mirror) join as without Symmetry; any other
  count refuses and says how many edges sit on each side and on the centre
  line. Vertex Join: two or more points on each side and none on the plane
  weld per side; otherwise all the points weld into one as before. Start:
  Symmetry X, two facing quad gaps mirrored on ±X, both edges of each gap
  picked. Does the reference join each side separately, and what does it
  do with three edges, or a pair plus a centre-line edge?
## Twist Bevel (twist-bevel-2026-11-15 v1.1) — 2026-11-15 (branch twist-bevel)

The spec's own open questions TB-Q01..Q12 are built with its defaults
(Segments 4, Normal/Action Axis, the Profile, bias and spacing formulas,
+X-flattened Bend Direction 0°, falloff on Shift/Inset/Rotation/Bend, Bend
Direction locked for a group across the symmetry plane, Bend clamp ±360°,
drag anywhere = Shift, twist about the moving tangent). TB-Q09: Tool States
are left out entirely (a later shared job), not even Reset. TB-Q10: the
credit line is used as written. Build readings of our own, all provisional:

- **TB-B01 Action Axis direction.** Rotation Axis = Action Axis twists about
  the action frame's Y axis (its "main direction"), mirrored for a group on
  the mirror side. Start: a polygon facing +X, Action Axis World, Rotation
  90°. Which axis of the action frame is meant?
- **TB-B02 Readout.** Operandi has no readout next to the pointer yet, so a
  handle drag shows "Twist Bevel · Rotation 42.5°" on the status line.
- **TB-B03 Closed selection.** A group whose normals cancel can't reach the
  tool (a closed region has no outline, which the region finder already
  refuses), so the whole Twist Bevel refuses rather than one group.
- **TB-B04 Folded walls.** A wall that twists or bends so far that it
  crosses itself (a sharp twist over a short Shift, or a bend radius under
  the tube's half width) refuses the preview, like Bevel's folded bands:
  "a wall twists or folds too far; add Segments or Shift, or lower
  Rotation". The last good shape stays until it's fixed.
- **TB-B05 Falloffs that read points.** A Vertex Map or Selection falloff
  has no value at the base centre, so a tube takes the mean of its points'
  weights. Position falloffs (Linear, Radial) are read at the centre.
- **TB-B06 Handle increments.** The bend, twist and inset handles don't
  step by Rotation Snap Angle or value increments yet (spec section 5's
  "if increment snapping is on"); Operandi has no increment-snapping
  switch for tool values. Only the Shift arrow snaps (to targets).
- **TB-B07 Continue keeps the shape.** Shift+click starts a new twist bevel
  on the caps with Shift and Inset at 0 and Rotation, Bend, Profile and
  spacing kept, so a chain of segments can share one curl.
- **TB-B08 One mesh.** Twist Bevel runs on the primary mesh only, not on
  every active mesh as Bevel does.
- **TB-B09 Icon.** The generator's `twist-bevel` icon (Jason approved it,
  2026-11-15).
- **TB-B10 Scripts.** `tool.attr poly.twistBevel rotation|bend|bendDirection`
  take radians, as every tool.attr angle does; the panel shows
  degrees. Field keys follow the spec's names: shift, inset, segments,
  group, rotation, rotationAxis, profile, profileBias, segmentSpacing,
  centerBias, bend, bendDirection.

## Selection action centre in Edge and Vertex mode (2026-11-15)

- **ACS-Q01 Selection axes without polygons.** Specs: action-center-2026-11-01
  (D18-A), action-center-scale-2026-11-06, selection-inference-2026-11-15.
  Start: a mesh in Edge or Vertex mode with edges or points selected; choose
  Action Center ▸ Selection. Unclear: which axes the reference takes from
  edges or points. *Provisional:* the equal-vote average normal of the
  polygons that use the selected edges (Edge) or touch the selected points
  (Vertex), same maths as polygons; World axes when nothing is selected or
  the selection touches no polygon (wires); opposing normals still refuse
  with the existing "indeterminate" message. Selection Center Auto Axis
  uses the same axes and falls back to World instead of refusing.

## Nits batch 1 (branch `nits-batch-1`, 2026-11-15)

- **BD-Q7 Bend Action Axis.** Spec: deform-presets-2026-11-06 (Bend lists
  only "Action Axis Auto"). Start: Bend on an upright column. Jason asked
  for an Action Axis choice. *Provisional:* Auto / X / Y / Z (field
  `operandi.actionAxis`); X/Y/Z is the action axis the bend turns around,
  so it leans along spine × axis; an axis along the spine falls back to
  Auto. Unclear: whether the reference offers this and how it names it.
- **LOOP-HOLE-01 Edge loop on a hole's border.** Spec: selection-2026-11-02
  SEL-LP-03 (an open grid's border loops). Start: a grid with an opening
  whose corner points carry two spokes as well as the two border edges;
  double-click a border edge of the opening. *Provisional:* where the
  straight walk has two ways on and the edge is a border, it follows the
  only other border edge, so the whole opening's rim is selected.
- **SYM-MAKE-Q1 Make Polygon with Symmetry.** Start: Symmetry X, points
  picked on one side (each pick also selects its mirror). *Provisional:*
  four or more picks make that polygon and its mirror, each wound like its
  neighbours; two picks make one polygon across the plane (picks, then
  their mirrors back). A selection that doesn't alternate pick, mirror is
  made as is. Unclear: the reference's rule, and three picks spanning the
  plane (made as two mirrored triangles here).
- **EBC-Q11 update.** Edge Bevel's end slide is now refused only where the
  polygons the slide runs over face more than 45° away from the strip's
  polygons at that point (was: every polygon around the point within 20°),
  so ends on curved organic surfaces bevel (Jason, 2026-11-15). The 90°
  box/fold case is still refused. Open: the reference's threshold.

## Tool presets stage 1 (2026-11-15, spec tool-presets v0.2)

Jason decided TP-Q1 (restore on drop), TP-Q3 (axis dialog for now) and
TP-Q4 (readable data file in the app) on 2026-11-15; TP-Q2 is still open,
and today's behaviour (tools start from the values last finished with)
stays. Builder's readings:

- **TP-B01 Twist and Swirl action layers.** Section 6a gives Twist an Auto
  action axis and Swirl an Auto action centre and axis. Today they leave the
  user's action centre alone, and the migration must not change behaviour,
  so their rows name only the falloff. Adding the layers is a one-line data
  change in `presets/factory-tool-presets.toml` once confirmed.
- **TP-B02 No Auto action axis.** Operandi has Automatic as an action
  centre but no Auto action axis, so Flare's row names an Automatic centre
  and no axis slot (Push moves along normals, so the axis doesn't change
  its result).
- **TP-B03 Flare's falloff direction.** Section 8 says "the Linear falloff
  end gets the full push and the start gets none". Operandi's Linear
  falloff has full effect at its Start, and Flare is fitted like Shear and
  Taper (Start at the selection's high end, DF-Q3), so the top of a column
  gets the full push and the foot none. *Provisional.*
- **TP-B04 Reset under Thicken (TP-15).** The spec says Reset under Thicken
  already gives Thicken's values; on main it gave Smooth Shift's (a test
  said so on purpose). It now gives Thicken's, as TP-15 asks, and so does
  starting Thicken again after that Reset. Reverting is one line in
  `smooth_shift_editor.rs`.
- **TP-B05 Flip It and shared points.** Flip It mirrors the points of the
  polygons it flips. Points shared with polygons it doesn't flip move too
  (as Scale −1 would); when that would squash a neighbour flat, Flip It
  refuses and nothing changes. Best on separate pieces. Vertex and Edge
  mode refuse, as Flip does; nothing selected or Item mode flips the whole
  mesh. *Provisional.*
- **TP-B06 Rows without layers.** Element Move, Push, Thicken, the
  Transform tools and the app modes (Weld, Quick Align, Ground Align) are
  rows too, so the table lists every preset button, but their buttons still
  start them as before. Weld's snapping layer is its own fixed 15 px point
  snap, separate from the user's Snapping settings, so it takes nothing
  from the user and gives nothing back. Uniform Scale (`TransformUScale`)
  has no Operandi tool yet and has no row.

## Drag layer and Loop Slice (loop-slice-2026-11-15)

Builder's provisional readings; the spec's own questions are in
`specifications/loop-slice-2026-11-15/QUESTIONS.md`. Feel numbers are all in
`operandi_core::haul::feel`.

- **DL-B01 One-value buttons lock at once.** DL-04 says the first clear
  direction picks the value. When a button drives only one value (Loop
  Slice right = Count), a drag that starts a little up or down still
  changes it, by its sideways part, instead of doing nothing. With two
  values the first 4 px decide (DL-Q01). *Provisional.*
- **DL-B02 Trackpad keys (DL-Q04).** Cmd+left-drag = middle-drag,
  Cmd+Shift+left-drag = right-drag, only for tools whose row lists that
  button and only off the handles. Not Ctrl: on a Mac Ctrl+click is the
  real Ctrl and never a right-click (BIBLE Keys, FLAGS F1), and Ctrl
  already constrains drags. Cmd and Cmd+Shift do nothing to a live tool
  off its handles today (the Cmd menu and Cmd+Shift Fill only run with no
  tool). *Provisional.*
- **DL-B03 Left button kept for most tools.** Polygon Bevel, Edge Bevel,
  Chamfer edit, Vertex Bevel/Extrude and Smooth Shift already drive the
  spec's left values with a drag anywhere (DRAG-Q01) without an axis lock.
  Their table rows leave the left button out, so that drag is unchanged;
  moving it onto the layer is one line each in
  `presets/factory-hauls.toml`. Jason to decide.
- **DL-B04 Hauls go through the panel field.** Each table value is a Tool
  Properties field key; a haul writes the field's own setter, so limits
  and refusals match typing. A greyed field isn't hauled (the status says
  why). A value past a limit stops at the last one the tool took.
- **LS-B01 Inset with no profile (LS-Q10).** Every new loop point is pushed
  Inset metres against the mean normal of its edge's polygons (positive =
  groove). Works with Preserve Curvature. Profiles aren't built, so Inset
  is always live. *Provisional.*
- **LS-B02 Left drag only with Edit = Move (LS-21).** With Edit Add or
  Remove, a press off the bar picks a ring as before (LS-Q06 open).
- **LS-B03 Ring pick on release.** A left press off the bar that moves
  less than 4 px picks a ring when it comes up (it used to on the press).
- **LS-B04 Keep Quads (SL-Q04, LS-72).** Greyed until Slice Selected is on.
  It only touches selected polygons the slice points land on without being
  cut across (where the ring stops at a selected triangle or n-gon): each
  gets edges from a slice point three corners on, cutting off quads while
  it has an even number of sides above four. Odd ones (a pentagon after
  the cut) stay as they are: edges alone can't make them quads, and no new
  points are added. *Provisional.*
- **LS-B05 Split with no Gap where the cut stops inside the mesh.** With
  Slice Selected the last edge (next to an uncut polygon) keeps one point:
  the split closes there, so the neighbour stays 5-sided as LS-72 and the
  two sides meet at that point. With a Gap that edge takes both loops and
  the neighbour spans the gap. *Provisional.*
- **LS-B06 Cap Sections.** Only a ring that runs all the way round (closed)
  is capped: one polygon per side per slice, wound to match its
  neighbours, material and part from the piece next to it. *Provisional.*
- **LS-B07 Gap.** Each side moves half the Gap along every ring edge (in
  that edge's own length, so a 0.1 m Gap on a 1 m edge gives 45 %/55 %,
  LS-73). A Gap wider than the ring is refused. *Provisional* for edges of
  different lengths.
- **LS-B08 Profile cut (LS-40..LS-43, LS-74).** Operandi's own shapes from
  the shared Profile layer (`operandi_core::profile`): Round Groove, V
  Groove, Square Slot, T Slot, Saw Notch. Each profile point is one loop;
  x across the ring is the shape's own x (0..1 across each ring edge, so it
  is scaled to the ring's width and the symmetric shapes come out
  centred); depth is pushed against the edge's mean normal. Keep Aspect on:
  depth = shape depth x the ring edge's length; off: the deepest point
  goes Inset deep. Reverse Direction mirrors x; Reverse Inset flips in and
  out. Count and Position are set aside and greyed (LS-Q13, approved). Corner data along the edge is
  interpolated by an even spread between the first and last points' x,
  which keeps undercuts (T Slot) in order. *Provisional.*
- **LS-Q13 Count/Position with a profile.** *Approved (Jason,
  2026-11-16: "yeah you can grey them out"):* they change nothing while a
  profile is picked (Count stays 1, LS-74), so Current, Count, Position and
  the Uniform button grey in place with "The profile sets the loops"
  (UIC-92), like Inset. Noted in the spec's greying table on branch
  loop-slice-options.
- **LS-Q14 (new) Split with a profile.** Not measured. Built: every
  profile loop is split like a slice (so the groove comes apart along each
  loop, with Gap strips between). Is that what the reference does, or does
  Split separate only once across the whole profile?
- **LS-Q15 Slice Selected with unselected polygons between selected
  ones.** *Answered (measured 2026-11-20, spec section 8):* the polygon
  between isn't cut; it takes one point on each side it shares with a cut
  polygon. Each connected group of selected polygons is cut on its own; a
  lone selected polygon is cut across its first side (point 0 to 1) and
  the opposite one. Built.
- **LS-Q16 Slice Selected turning at corners (LS-32).** *Answered
  (measured 2026-11-20):* an L is cut down the middle of the strip, the
  corner polygon from the middle of its entry side to the middle of its
  exit side (a triangle and a five-sided rest), the same with Slice
  Selected off (the ends then run on round the ring). A 2x2 block gets a
  closed loop round its centre, each polygon cut corner to corner. Built
  (`selection_rings` in slice.rs).
- **LS-Q17 (open) 2x2 block with Slice Selected off.** The reference's cut
  leaves the selection and depends on pick order; no rule yet. Unchanged:
  the block's two directions cross and the tool waits for a click
  (SL-Q14).
- **LS-Q18 (new) Slice Selected on a group that branches.** A selected
  polygon sharing three or more sides with the rest (a T, a 2x3 or 3x3
  block) has no single middle line. Built *provisional:* that group is left
  uncut. What does the reference do?
- **LS-Q19 (new, forum report 2026-11-22) A lone polygon with Slice
  Selected off.** LS-01 needs two neighbouring polygons; a lone selected
  polygon (the default, Slice Selected off) gave no cut, which read as
  "Loop Slice refuses to cut on faces". Built *provisional:* each selected
  polygon that shares no side with another names the ring through its
  first side (point 0 to 1, as LS-75 does with Slice Selected on), and the
  cut runs on round that ring. Does the reference cut there, and across
  which side? Also open: a click on a polygon's middle (not near an edge)
  while Loop Slice is live only says "click an edge" (LS-03 covers edge
  clicks only).
- **LS-Q20 (new, GitHub #23) Slice Selected with edges selected.** LS-32
  names selected polygons only, so in Edge mode Slice Selected did nothing
  and the whole ring was cut. Built *provisional:* the cut crosses only the
  selected edges. A polygon is cut when both sides the cut crosses are
  selected; a selected edge with no such polygon cuts just the polygons on
  either side of it. Unselected polygons take the new points (LS-72). What
  does the reference do with edges selected?
- **LS-B09 Slices keep creation order (LS-71).** Free mode no longer sorts
  positions; Current, the bar's highlighted triangle and the middle-drag
  stepping follow the order the slices were added. Uniform and Symmetry
  still place theirs left to right.

- **FS-01/FS-02, falloff weights as surface shading (approved departure, Jason 2026-12-14).** Testers found the per-point dots ugly and hard to read. With Show Falloffs on, the active mesh's filled polygons are now shaded by the falloff weight in the weight-map colours (green no influence, red full; the HT-5 weight tint, lit). Dots stay where nothing is filled: every point in a view whose active meshes draw as Wireframe, and points on no polygon (curves, loose points). Weights are read from the drag's starting mesh, so the shading holds still (and costs no rebuild) through a tool drag; meshes over 20,000 points show none, as before. Show Vertex off hides both. Known edge: a view with Show Weight Maps off shows another item's weight map while a falloff is shown, if some other view has Show Weight Maps on.

- **PF-06, Loop Slice current slice (provisional).** A middle click on the slider bar makes the nearest slice current without moving it (a middle drag elsewhere still hauls Current). In Symmetry, a slice dragged past the middle stays current after the slices re-sort. The current slice's loop is drawn on the model in the marker's orange (Jason 2026-12-14, from a tester video; other loops keep their usual colour). It is drawn over the surface, hidden sides included, and is cut on its own with the session's other options, so with Keep Quads its extra quad edges aren't tinted. Open: does a middle click on a loop in the view pick it?

## Bend v2 handles (bend-handles-2026-11-15, branch `bend-v2`, 2026-11-16)

Readings built for BH-Q01..Q11; all *provisional* until measured.
Start for each: Bend live on an upright target (capsule or strip).

- **BH-Q01..Q03** *Answered* by spec v2.1 section 5 (measured, BN-40..43):
  true arc, rigid past the end, +Angle leans toward spine × axis (a turn of
  -Angle about the axis). The v1 readings already matched; no maths
  changed. Tests: `bend_v21.rs` (BD-01..05).
- **BH-Q04** Starting spine: from the action centre up the work plane's Y,
  as long as the target's box along it. A target long along a ground axis
  still gets an upright spine.
- **BH-Q04 / BH-Q05 ANSWERED 2026-11-16** by BN-24 (revised): every centre
  click refits the spine along the work-plane axis with the larger
  far-side distance; the Axis goes to the plane's normal (BN-30b). The
  entries below are kept for history.
- **BH-Q05** After a click moves the centre, the spine keeps its vector, so
  its end moves with the centre.
- **BH-Q06** Ctrl while dragging the ring steps Angle by Rotation Snap
  Angle, like the Rotate ring (HM-20).
- **BH-Q07** The spine's end snaps to targets when snapping is on (not
  during a Ctrl one-axis drag). It and the centre may snap to the target's
  own points; points the bend has already moved are left out (SN2-17).
- **BH-Q08** A press off the handles moves the centre, and the rest of that
  drag keeps moving it (snapping each sample). It never bends.
- **BH-Q09** Deform Space: shown and kept (on by default), no effect.
- **BH-Q10** Starting Axis: the axis the old Auto turned around, from the
  spine: Z for a spine up Y, Y for a spine along X or Z.
- **BH-Q11** Move unchanged (still keeps its centre on a press on the
  model).
- **BH-Q12** (BN-45) Axis along the spine: the bend can't turn the spine
  round it, so the mesh stays unmoved and the status bar reads "The bend
  axis runs along the spine; pick another axis". *Provisional* until Jason
  decides.
- **BH-Q13** (BN-47) Values remembered between uses: Angle, Spine, axis and
  Both Sides come back (a remembered Angle bends at once); the centre still
  comes from the action centre, because Bend's pivot is the shared action
  centre (BN-02) and a remembered point could sit far from a new
  selection. Spec lists the centre as remembered too; which centre?
  *Provisional.*
- **BH-B01 Action Axis Auto.** Operandi has no separate Auto axis; the row
  sets World axes and Bend's own X/Y/Z row picks one. Replaces N01's
  Auto/X/Y/Z (BD-Q7).
- **BH-B02 Not built yet** (left out of the panel, UIC-117): Slip UVs and
  Morph (G9; Operandi has no shared transform Slip UVs / Morph setting to
  use yet) and the Action Axis Handle option (G10, shared Action Axis
  work). Both are later batches.
- **BH-B03 Labels.** The centre rows read "Center X / Y / Z" under the
  "Auto Action Center" heading (UIC-114 first-row naming) where the spec
  lists "X, Y, Z".

## Nits batch 2 (branch `nits-batch-2`, 2026-11-16)

- **EBC-Q11 update 2 (N08).** Edge Bevel no longer refuses an open strip
  whose end meets a sharp fold (Jason, 2026-11-16, from a reference result
  he described: the strip splits along its whole length and at each open
  end the two new edges close back to the end point). Where the end point
  can't slide (a slide edge leads over polygons more than 45° from the
  strip's), it is kept and both sides meet at it, as Edge Chamfer's kept
  point does; flat ends still slide as measured (UVN-T-01, EBC-B3-06).
  Open: whether the reference ever slides a bent end, and its threshold.

## UV editing stage 1 (branch `uv-stage-1`, 2026-11-16)

Specs: `specifications/uv-editing-2026-11-16` (UVE-1, UVT, UVS-1). Every
reading below is built and marked *provisional* in code.

- **UVE-1 Q1** New Map's default name when "Texture" exists: "Texture 2",
  "Texture 3", ... *Provisional.*
- **UVE-1 Q2** Deleting a map leaves Image Map layers and Texture
  Locators naming it as they are (they show the renderer's missing-map
  fallback). Renaming doesn't follow into them either, since locators name
  maps across meshes. *Provisional.*
- **UVE-1 Q3** Paste works on any mesh whose polygons have the copied
  mesh's corner counts (same topology). *Provisional.*
- **UVE-1 Q4** Fit UVs: Keep Proportion starts on, Gaps 0 %, the block sits
  at the region's lower-left corner, Gaps is a margin on every side.
  Alt+click (per Polygon, "as a Barycentric layout") stretches to fill.
  *Provisional.*
- **UVE-1 Q5 / UVT-52** Mirror Center starts at 0.5 and is remembered.
  *Provisional.*
- **UVE-1 Q6** Positive UV angles turn counter-clockwise. *Provisional.*
- **UVT-Q05** Snapping in a UV view: grid only, the action centre lands on
  0.1 steps while Snapping is on. *Provisional.*
- **UVT-Q03 (applied to UV transforms)** A position falloff (Linear,
  Radial) is read at (U, V, 0) in a UV view; Vertex Map and Selection
  falloffs read their points as in 3D. The falloff handles aren't drawn in
  the UV view yet. *Provisional.*
- **UVT-08** Ctrl/Cmd+click opens the dialog first for Flip, Mirror and
  Align as well as Fit (the guide says it for Fit). *Provisional.*
- **UV-B01 Action centre in UV space.** Origin = (0, 0); Local = each
  island's own centre; every other mode the target's bounding-box centre.
  A clicked centre (Element, Screen) isn't read in a UV view yet.
  *Provisional.*
- **UV-B02 Edge rows outside Edge mode** (Align's Alt+click): runs of
  selected points joined by mesh edges in Vertex mode, each island in
  Polygon mode. *Provisional.*
- **UV-B03 Rename — settled (UVT-200, 2026-11-16).** Double-click on a map
  in the UV Maps list opens the UV Editor on it; rename stays
  click-pause-click or right-click > Rename… (UIC-39).
- **UV-B04 Selecting in the UV view** selects mesh points, edges and
  polygons (shared with 3D), so clicking a point on a seam selects all its
  UV positions (UVT-03 "selects the UV positions under the cursor" needs a
  per-corner selection Operandi doesn't have yet). *Provisional.*
- **UV-B06 Layout bar** (UVT-200/201, UIC-11..18): only the Model and UV
  tabs; "+", reordering, stars, collapse, layout sets and the quick
  switcher aren't built. The Model layout is the user's own arrangement
  (no default to reset to); the UV layout isn't saved between launches
  (the app opens in Model). The toolbox's UV tab shows only in the UV
  layout, so the Model layout's nine tabs keep their full length. A
  separate layouts effort replaces this. *Superseded by layouts stage 1
  (LAY-Q1..Q10 below), 2026-11-16.*
- **UV-B07 UV Editor window** (UVT-200): one at a time; its tool strip has
  Move, Rotate, Scale, Transform, Unwrap, Pack and the island buttons
  ("the common UV tools", our pick). *Provisional.*
- **UV-B05 Checker** (UVT-114, approved Operandi extra, Jason 2026-11-16):
  plain polygons show it through the selected map; a polygon whose
  material reads an image shows it through the map that material names.
  *Provisional.*

## Nits batch 3 (branch `nits-batch-3`, 2026-11-16)

- **N11 Ctrl+G.** Jason asked for Ctrl+G grouping. *Provisional:* Ctrl+G
  runs Parent to Group Locator (GL-04) on the selected items. Unclear:
  whether the reference's Ctrl+G makes a group locator (hierarchy) or a
  Groups-tab group.

## Layouts stage 1 (layouts-2026-11-16)

- **LAY-Q1 Three columns only.** The file's frame tree holds the side
  panels (LAY-61), but this build draws only the three-column shape
  (toolbox over Tool Properties | views | two tab groups, UIC-196). A file
  that places panels another way is refused and the shipped default opens.
  *Provisional* until a later stage draws any tree.
- **LAY-Q2 When the open command runs.** When a layout opens from its file
  (first time in a session, at launch, after a reset), not when switching
  back to it: LAY-33 "exactly as left" wins, so a toolbox tab you picked in
  UV stays. *Provisional.*
- **LAY-Q3 Side widths as fractions.** They apply when a layout opens
  (launch, switch, reset). Resizing the window inside a session keeps the
  panels' widths in points as before, and the stored fraction follows. A
  fresh install at a width other than 1440 gets panels at the fraction
  (1280 wide: 217 pt instead of 244). *Provisional.*
- **LAY-Q4 Cameras.** Kept per view while switching in a session; not
  written to layout files, so a relaunch opens every view with the launch
  camera, as before. Views a layout opens fresh get the current camera in
  Perspective (as the UV layout did). *Provisional.*
- **LAY-Q5 Floating panels.** Window > Float side panels stay app-wide
  (panel-layout.json, LAY-60's separate file). Torn-off view windows,
  including the UV Editor, belong to the layout they were opened in.
  *Superseded by stage 6* (LAY-52 and the spec's LAY-Q2 answer: every
  floating window belongs to the app; see "Layouts stage 6" below).
- **LAY-Q6 Layout menu.** A new top-level Layout menu, after View, with a
  Layouts submenu; View > Layout's two lock entries stay where they are.
  *Provisional.*
- **LAY-Q7 Reset.** Double-clicking any layout tab asks, then resets it to
  its shipped file and deletes the user's copy. That now includes Model
  (before, Model had no default and refused). *Provisional.*
- **LAY-Q8 Per-layout panels.** Each layout has its own tab groups, Items
  filter, split fractions and side widths. UV opens with the default tabs
  plus UV Maps in front and the default widths, not the user's Model tabs
  and widths as the stopgap did. *Provisional.*
- **LAY-Q9 Missing kinds.** An unknown kind in a tab group or the view area
  is an empty panel showing its name ("(not in this version)") and is
  written back with its name; one in the left column makes the file
  refused (LAY-Q1). *Provisional.*
- **LAY-Q10 Reserved fields.** A split's `locked` and a tab group's
  `minimized` are read and written but unused; View > Layout's divider
  lock stays app-wide. A view's display settings are stored only when they
  differ from the new-view default. *Provisional.*

## Default colours (colors-2026-11-16 v2, branch `colour-defaults`, 2026-11-16)

Built: section 2 defaults (panels, buttons, fields, lists, selection,
tabs, view header) with new tokens (Tab Strip, Tab Text, Tree Lines, Items Header Text, Items Selected Text, view header button /
text / on); the interface sections listed first in Preferences > Colors
with Reset Section per section (per-swatch reset was already there);
section 3's stock Perspective / Orthographic / UV schemes as per-view-kind
colours (new "Orthographic Views" and "UV View" sections); D1-D4.

- **COL-B1 not built yet:** tooltip colours (#F0F0B4 / black / #FFAA00),
  scroll bar track and handle, field-being-edited colour and the tree's
  expand-arrow colour. egui draws tooltips, scroll bars and focused text
  fields from shared window and widget colours, so each needs its own
  drawing hook first. The arrow is a generator icon.
- **COL-B2 Perspective background:** Operandi has no "Deformers Active"
  state, so the Perspective view uses Background #383838 (D6 not chosen),
  not the #303030 the reference shows with deformers on.
- **COL-B3 Primary selection:** UIC-34 keeps the primary row a shade
  darker (#353535) than other selected rows (#3B3B3B, D4).
- **COL-B4 Per-view schemes:** each view kind has fixed scheme colours
  (editable); picking a different named scheme per view is not built.
- **COL-B5 State columns and header (Jason, 2026-11-16):** the narrow
  state columns and the column header row use the list background and
  stripe like the rest of the tree, not the spec's darker #303030 / #3A3A3A
  (they read as a near-black gutter). Header = list colour, editable.

Layouts stage 2 (BEHAVIOR-LAYOUTS-STAGE2.md, branch layouts-stage-2):

- **LAY-Q11 What a blank layout and the content arrow cover.** Arbitrary
  arrangements are built in the view area (middle column) only. A new
  blank layout (copy box off) and Clear Layout keep the side columns
  (toolbox / Tool Properties, the two tab groups) and make the view area
  one empty panel. The content arrow on a view-area panel offers 3D View,
  UV View and Empty; side-column kinds (Items, Properties, ...) are listed
  by category but greyed ("Opens in the side columns in this build").
  Tabbed Viewport is greyed. Spec: UIC-193/LAY-73/LAY-74 say any kind in
  any slot and "a blank window". *Provisional* until the side columns are
  part of the frame tree.
- **LAY-Q12 Rename, delete, revert by kind.** Only layouts you made can be
  renamed or deleted; only shipped layouts can be reverted (a layout you
  made has no default; Revert/Reset is greyed for it). Spec says Rename
  without limiting it. *Provisional.*
- **LAY-Q13 Shared side columns.** UIC-192/LAY-72: "Shipped layouts share
  one left column and one right column." Not built: each layout keeps its
  own tab groups as in stage 1 (LAY-Q8). Changing it would change what
  stage 1 users see when switching. **Decided (Jason 2026-11-16): keep
  the Model and UV side columns separate**, not shared, a deliberate
  deviation from UIC-192/LAY-72. Nothing to build.
- **LAY-Q14 Pieces.** A piece is a view-area panel (Save Viewport As) or
  the whole view area (Save Viewport Group As), saved under a name and a
  category in the data folder's `Pieces` folder. Saving it again updates
  every layout that shows it: slots tagged with that piece (their kind and
  settings) and layouts whose whole view area is that group piece.
  Switched-away layouts reopen from their updated files (their in-session
  cameras are dropped). A group piece placed into a slot that isn't the
  whole view area is a copy (not updated later). No pieces ship.
  *Provisional.*
- **LAY-Q15 Layouts button.** UIC-18's "Layouts button in the bottom
  toolbar": Operandi has no bottom toolbar, so the switcher opens from
  Layout > Recent Layouts…, Ctrl+Shift+Tab and the Layouts pie (Ctrl+`)
  only. *Not built.*
- **LAY-Q16 The switcher and the pie.** Ctrl+Shift+Tab opens the switcher
  with the next layout outlined; each further Tab moves on; releasing
  Ctrl or Shift switches. From the menu it waits: click, Return, or Esc;
  Tab/Shift+Tab and arrows move. The Layouts pie lists the bar's layouts
  (starred-only respected), first eight. Both keys are in the Input Map.
  *Provisional.*
- **LAY-Q17 Stars and the bar.** Model and UV ship starred (their files);
  a new layout isn't. With "starred only" on, the current layout's tab
  shows even when unstarred. The collapse control is a "‹" at the bar's
  left; the collapsed strip is a 6-point bar. Right-click on a tab: Rename,
  Delete, Reset. *Provisional.*
- **LAY-Q18 Locks per layout.** Layout > Lock Thumb / Divider Dragging
  belong to the layout showing (in layouts.json). The old app-wide
  layout-locks.json is read once as the starting value of every layout
  without its own; it isn't written any more. *Provisional.*
- **LAY-Q19 Content arrow on views.** The arrow is a small triangle at the
  view header's far right (the corner buttons move left by 14 points) and
  at the top right of UV views and empty panels; a click or right-click
  opens its menu. *Provisional* (it changes Model's header slightly).

### Layouts stage 3 (toolbox as forms, batch 1)

- **LAY-Q20 Button looks.** The old tabs draw buttons three ways (the
  toolbox's flat cells and rows, and standard framed buttons). To keep a
  converted tab paint-identical, a form control has a `look`: `toolbox`
  (default) or `framed`. A framed button in a vertical form shows its
  shortcut after its label; in a horizontal form it shows the label only.
  The spec names style and icon mode per form, not a per-button look.
  *Provisional*; unifying the looks would change what the tabs show and
  needs Jason's OK (UIC bible).
- **LAY-Q21 Proficiency level of the toolbox.** LAY-86's filter works on
  forms (Basic < Standard < Advanced, tested), but there is no Base Form
  Proficiency preference yet, so the toolbox shows everything (Advanced).
  *Provisional.*
- **LAY-Q22 Variant lines.** UIC-197's Alt/Ctrl variants are per button:
  a control may name a `shift`, `alt` and `ctrl` line (Ctrl is Cmd on
  macOS); a click with Ctrl/Cmd runs the ctrl line first, then Shift, then
  Alt (the island buttons' old order), else the plain line. The set-button
  row above the toolbox (Click = show, Alt+click = popover, Ctrl+click =
  palette) is not built; the tabs stay as they are. *Provisional.*
- **LAY-Q23 Island buttons as a command.** The UV island buttons had no
  command line, so they get `operandi.uv.preset <id> [plain|shift|alt|options]`
  (Operandi name, class undoable; `options` opens the dialog). Name is a
  placeholder for the reference name map (NAMES-NEEDED). *Provisional.*
- **LAY-Q24 Where user forms live.** One file per changed form,
  `Layouts/Forms/<form id>.json`, in the same Layouts data folder (a
  subfolder so it is never read as a layout). A copy equal to the shipped
  form isn't written. Revert is `operandi.form.revert <id>`; the editor
  that makes copies is stage 4. *Provisional.*
- **LAY-Q25 Sections.** A labelled divider starts a section that runs to
  the next labelled divider or the form's end; its fold state is kept by
  its `id` (default `<form id>/<label>`), so the UV tab keeps its old
  "uv-tools" fold key. Unlabelled dividers are plain separators.
  *Provisional.*
- **LAY-Q26 Gaps.** The old Select tab spaces its groups 6 points apart
  with no line. LAY-80 lists buttons, sub-forms and dividers only; forms
  get a fourth kind, `"space": <points>`, to keep the look. Or should a
  gap be a divider style? *Provisional.*
- **LAY-Q27 Flyouts.** UIC-197's flyouts (Select tab's Convert) are a
  sub-form with style `menu`: one button, labelled by the sub-form's
  control, opening a menu of its lines with their shortcuts. It greys
  (with the first reason) while none of its lines can run. *Provisional.*
- **LAY-Q28 Placeholders.** Rows for commands Operandi doesn't have are
  the line `operandi.notBuilt "<name>"` (class quiet), whose state answer
  is always "<name> · not in Operandi yet", so they stay grey without UI
  logic. A red unknown line (UIC-221) would read as a broken file.
  *Provisional.*
- **LAY-Q29 Select tab tooltips.** Tooltips hold `{shortcut}`, replaced
  by the line's current binding or "unassigned". While a tool is live
  the old rows added " · drop the active tool first" to the tooltip; now
  the command's reason ("Drop or Cancel the active tool first") shows
  instead, as on every form button. The Selection Sets rows run
  select.editSet / convertGroup / useSet / deleteSet since layouts-stage-3c
  (Jason: "make them work"). *Provisional.*
- **LAY-Q30 Tool flyouts (batch 3, Deform tab).** The Deform tab's
  hold-to-open flyouts are sub-forms of a new style, `flyout`: one
  button wearing one of its lines (the face, `face` on the control picks
  the first), click runs the face, hold (0.35 s) or right-click opens the
  list, a pick runs and becomes the face (kept for the session). Lit
  while any of its lines is on; greyed with the first reason only while
  none can run (UIC-223), so Soft Selection Move, whose four tools are
  all unbuilt, is now greyed (it was drawn live and said "Not built yet"
  on click). Every other row paints as before. *Provisional.*
- **LAY-Q31 Modifier-clicks and wording on Deform.** The old Deform rows
  refused Shift/Alt/Ctrl-clicks with "Deform tools don't support
  modifier-clicks yet"; as form buttons with no variants a modifier-click
  runs the plain line, like Element Move and Push already did. Unbuilt
  rows now say "<name> · not in Operandi yet" (LAY-Q28) instead of "Not
  built yet". *Provisional.*
- **LAY-Q32 Headings and flat tool rows (batch 3, Duplicate tab).** The
  Duplicate tab's Extend / Clone / Array / Duplicate titles are a new
  `heading` control (a title that doesn't fold). Its tool rows keep the
  flat look (no border) with `look: flat`; Deform's Element Move and Push
  keep the bordered tool button. The Align row's half-width buttons
  draw no shortcut (`noShortcut`), as before. *Provisional.*
- **LAY-Q33 New commands for the Vertex and Edge tabs (batch 4).** The
  rows that called the app directly now run commands: `Add Loop` and
  `Add Point` (Operandi actions; arm, or disarm when armed, like the old
  rows; `tool.set edge.addLoop on` still only arms) and `Drop Weld`
  (turns Weld off; unavailable while Weld is off, which is what shows the
  tab's Drop Weld button, LAY-85). The Edge tab's Set Position... runs the
  shared `Set Position` action, so it now shows that action's binding if
  one is set (the old row's key had no binding). Names provisional until
  the reference name map has entries. *Provisional.*
- **LAY-Q34 Greyed rows' tooltips (batch 4).** New Vertex... and Reorder
  Index... grey outside Vertex mode from their commands' answers, with the
  same reason ("Switch to Vertices mode first"). Hovered while greyed they
  now show the row's tooltip under the reason, as every form button does
  (the old rows showed the reason alone). *Provisional.*
- **LAY-Q35 Checkbox and plain-button looks (batch 4).** Show Vertices
  stays a checkbox: `look: check`, ticked from the command's lit answer
  (new: Show Vertices lights while the setting is on), a click runs the
  line. Drop Weld stays a natural-width button with Drop's shortcut:
  `look: button`. Tooltips that ended in the binding as buttons draw it
  ("  [Ctrl+L] ") use the new `{binding}` placeholder. *Provisional.*
- **LAY-Q36 Labelled variants (batch 5, Polygon tab).** Set Material...
  shows Set Part... while Alt (Option) is held, as before (MB). In a form
  a variant may now be `{"line", "label", "tooltip"}` instead of a bare
  line: while exactly its key is held the button wears that label, lights
  and greys from that line and shows that tooltip; a click runs what was
  shown at the press. Keys follow the MB rules (physical Control is Ctrl,
  Cmd never counts), not the bare variants' Ctrl-or-Cmd. `{variants}` in
  a tooltip lists them ("Option: Set Part..."). The MB table no longer
  has a Set Material entry. *Provisional.*
- **LAY-Q37 Modifier-clicks and lit rows on Polygon (batch 5).** The old
  rows refused Shift/Alt/Ctrl-clicks ("... doesn't support modifier-clicks
  yet"); as form buttons with no variants a modifier-click runs the plain
  line (LAY-Q31's rule). Pen, Spike, Polygon Reduction, Set Position,
  Scale Offset, Flip It, Flip It Origin, Set Part and Set Material light
  from new answers. Because the Edge tab's Set Position... runs the same
  `Set Position` line, it now also lights while Set Vertex Position is
  open. Flip, Spin Quad, Unify..., Split, Quadruple and Align keep their
  natural-width framed look as `look: natural`. *Provisional.*
- **LAY-Q38 Pen tooltip (batch 5).** The Pen row's tooltip was "Polygon
  Pen · Unassigned" (or "Polygon Pen ·   [P] "); it is now
  "Polygon Pen · {shortcut}", the binding as text or "unassigned", like
  the other form tooltips. The only visible change on the tab.
  *Provisional.*
- **LAY-Q39 Edit tab (batch 6).** The Slide button is two show-when
  sub-forms on a new quiet query command, `operandi.mode.is <modes>`
  (available only in those selection modes), so it wears Vertex Slide's
  icon and key in Vertex mode and Edge Slide's otherwise. Both run the new
  `Edit Slide` (class tool), which greys outside Vertex and Edge mode with
  the old reason. A control's new `shortcut` names whose binding it shows.
  Alt on SDS Subdivide runs the new `SDS Subdivide 2X` (undoable); Alt on
  Center X / Y / Z runs `vert.center xy|yz|zx`. Freeze... runs bare
  `poly.freeze` (its dialog). The UV operations are one shared form,
  `toolbox.uv.ops`, in both the UV and Edit tabs, so a user copy changes
  both. Dicer and Julienne are `operandi.notBuilt` placeholders and now say
  "<name> · not in Operandi yet" (they gave the wave 4 reason). *Provisional.*
- **LAY-Q40 Sculpt tab (batch 6).** Three escape hatches (in
  `command_form::WIDGETS`): the Tangent / Center Pinch slot (its face is a
  setting, not a session memory like a tool flyout's), the Weight Map
  drop-down and the New Weight Map… in-menu form. Widgets may now sit in a
  horizontal row. Vertex Map Tools and Tips are `look: weak` headings.
  Brush tooltips use the new `{chord}` placeholder (the binding as the
  input map displays it, or "Unassigned"). *Provisional.*
- **LAY-Q41 Create tab left for its own batch (batch 6).** Its primitive
  cells wear MB variants that draw an Item / Unit corner tag and run unit
  primitives that have no command lines yet (about eight new commands),
  Cube / Sphere / Cylinder keep their variants inside the tool button, and
  the Tube cell has its own hold popup with Solid Sketch. Each needs a new
  form piece; Create stays drawn by its code until then.
- **LAY-Q42 Unit primitive commands (batch 7, Create tab).** The
  primitives' Shift and Ctrl variants run twelve new lines named like the
  existing Ellipsoid ones: `Cube Unit` / `Cube New Unit`, and the same for
  Sphere, Cylinder, Cone, Torus and Capsule (class undoable). `<Name> Unit`
  adds a 1 m primitive to the current mesh, `<Name> New Unit` as a new mesh
  item, as the old variant route did. Names provisional until the reference
  name map has entries. `Item Merge` now says "Merge: select two or more
  meshes..." itself when fewer are selected (the old button checked first),
  so a typed or scripted line says it too. *Provisional.*
- **LAY-Q43 Corner tags and tool-button variants (batch 7).** A labelled
  variant may carry a `tag`, drawn in the cell's top-left corner while it
  shows ("Item" for Shift, "Unit" for Ctrl). Cube / Sphere / Cylinder are
  tool buttons with labelled variants: the bordered tool cell wears the
  shown variant (its tag, its line's binding) and the form runs what was
  shown at the press. The MB variant table has no primitive entries any
  more. Like the old variant buttons, a labelled-variant click does
  nothing while a modal, menu, navigation drag or layout gesture owns the
  input; this now applies to the Polygon tab's Set Material... too.
  *Provisional.*
- **LAY-Q44 Hold cells (batch 7, Tube).** A sub-form of the new style
  `hold`: a cell whose click runs its first line; right-click, or holding
  the press 0.8 s (the old Tube cell's time; tool flyouts use 0.35 s),
  opens a menu of all its lines, each lit from its answer. It wears the
  icon of its first lit line, lights while any is on, has the small corner
  cue, and may sit in a horizontal row. Unlike a tool flyout it doesn't
  remember a pick: a click always runs Tube, as before. *Provisional.*
- **LAY-Q45 Row columns, tall rows and binding placeholders (batch 7).** A
  horizontal form's `columns` shares the width as if it had that many
  controls (Draw's Arc / Tube / Pen row keeps the grid's quarter cells).
  `look: tall` is a text row at the icon rows' height (Snaps and
  Precision). Tooltips gain `{binding:<line>}` (another line's binding as
  buttons draw it: Tube names Solid Sketch's key, each variant names its
  primitive's key, as before) and `{andBinding}` (" · " and the binding,
  or nothing when unbound). *Provisional.*
- **LAY-Q46 Create tab changes (batch 7).** Paint-identical to the old tab
  in 1196 comparisons plus the Tube menu open. Visible only with a user
  binding: the Pen cell's tooltip ends in the binding as the input map
  shows it ("P", via `{chord}`) instead of "  [P] "; and a user-bound unit
  line (e.g. `Cube Unit`) shows its key in the cell while its variant
  shows (there was no such line before). Text and Arc no longer refuse
  modifier-clicks; they run the plain line (LAY-Q31's rule). The
  Primitives and Draw fold states sit with the other sections' (neither is
  saved between runs, as before). No escape hatches. *Provisional.*

### Layouts stage 4: workbench edit mode (BEHAVIOR-LAYOUTS-STAGE4.md)

- **LAY-Q47 The top workbench and the new tab.** Start: the shipped Model
  layout. The spec puts an empty workbench in the toolbox and one "along
  the top". Built: the toolbox has a Workbench tab, last in the strip,
  that joins the strip the first time it's opened (Layout > Workbench,
  Edit Workbench or `operandi.toolbox.tab workbench`) and stays for the
  session, as the UV tab does. Always showing it made the nine Model tabs
  shorter in any window up to about 1080 pt tall (the strip only just
  fits nine; the PAR-014 strip tests caught it), which the "looks
  identical" build rule forbids. The top one (`toolbar.workbench`) is a
  slim (26 pt) row under the menu bar, hidden until Layout > Top
  Workbench (`operandi.workbench.topBar`) shows it. Unclear: whether
  either should show from the start. *Provisional; Jason to choose.*
- **LAY-Q48 Workbench undo and where edits live.** Start: a workbench
  with items. Built: every edit writes the user's copy of the form at
  once (LAY-87; Revert drops it). Workbench edits aren't scene undo
  steps (Cmd+Z undoes the scene, as with layouts); `operandi.workbench.undo`
  (Undo Edit in the edit tools) takes them back for this session.
  Revert also forgets that undo. *Provisional.*
- **LAY-Q49 Popup face.** Built as a stored, saved choice (Default,
  Pop-up, Buttons) on any button; forms have no choice control yet, so
  every face draws as a button. Unclear: what each face draws for a
  command with a list of values. *Provisional.*
- **LAY-Q50 Alignment, picked items and the edit view.** Built: a
  workbench lays its buttons in rows of three units, Normal one, Wide two,
  Full Width three (a row breaks when the next one doesn't fit). Picked
  items start Full Width so they read like toolbox rows; Normal is the
  file default. While editing, items show one per row (chips along the
  top) so they can be dragged and right-clicked; the units show again
  when editing ends. A picked toolbox button takes the label, icon and
  tooltip of the first form button running that line. Add Divider with
  Label names it "Section N"; Label in its right-click menu renames it.
  *Provisional.*
- **LAY-Q51 Tool pipe preset.** Start: a tool open with an action centre,
  a falloff and symmetry set. Built: Add Tool Pipe ▸ As Preset adds one
  button running `cmds.batch` with, in pipe order, the action centre
  (`action center <name>`, when it is one the menu sets directly), the
  falloff type (`Falloff linear|radial|none`, which uses the falloff's
  remembered preset, not its exact handles), the symmetry axis, then the
  tool's line. Weight-map, Invert and Selection falloffs, Element and
  Screen centres, the tool's own values, snapping and the constraint
  aren't recorded yet. As Macro and As Script are greyed, "not in
  Operandi yet" (no macro recorder or script runner). *Provisional.*
- **LAY-Q52 Pick to Add sources.** Built: a click on any button or menu
  item whose line runs through `execute` (the toolbox, menus, forms), a
  Tool Properties row (added as a property control that shows the live
  row while that tool is open, its name greyed otherwise), a Preset
  Browser entry (a `preset.do` button) or a Command History line. Keys,
  viewport clicks, the macOS menu bar and the workbench's own commands
  still run. A picked
  button doesn't run. Buttons whose action isn't a line (a few older
  menus that call the app directly, panel widgets) aren't picked; their
  clicks run as usual. *Provisional.*
- **LAY-Q53 Customizable Workbench flag.** Built as `"workbench": true` in
  a form file; any such form draws with Edit Workbench and its edit
  tools. No UI sets it until the Form Editor (stage 7); Show in Form
  Editor is greyed. *Provisional.*
- **LAY-Q54 Icon-only workbench buttons (UIC-212).** Start: a workbench
  button, editing, right-click. The Label field starts from the label
  shown (the tool's or command's name by default). Built: clearing it
  (empty, Enter) makes the button icon-only (`"noLabel": true`); icon-only
  buttons take half a slot, so six fit a row at Normal, Wide takes two,
  Full Width the whole row. The tooltip still names the button. **Reset
  Label** brings back the default name; typing the default name does the
  same. A button with no icon to show (no tool icon, slug or custom
  picture) or drawn as a checkbox keeps showing its name, never a blank
  button. A divider's Label edits its section text. Unclear: whether the
  reference has an icon-only state, how it sizes it, and whether Reset
  Label is offered. *Provisional.*

### Layouts stage 5: per-layout key maps (BEHAVIOR-LAYOUTS-STAGE5.md)

- **LAY-Q55 Lookup order (LAY-20, UIC-201).** Start: a layout sets a key
  for one action. Built: the dispatcher's existing conditions (selection
  mode, tool active, pointer over a view, Items list focused, Render
  window focused) are checked as before, on one map: the global map with
  the layout's keys on top. A layout key on action A replaces A's global
  key, and in that layout hides every global action with the same chord
  that can apply at the same time as A (`input::contexts_overlap`).
  Global actions sharing the chord in other contexts keep it (Edge Bevel's
  B beside a layout's Polygon Bevel B; the Render window's keys). So
  "layout, then the per-mode/tool contexts, then global" reads as: within
  each context the layout's key wins; a layout never reaches into a
  context its action can't apply in. The layout's context is the `keys`
  map in its file (LAY-71), named after the layout; the reserved
  `key_context` name field stays unused. Unclear: whether the reference
  lets a layout context shadow keys across modes. *Provisional.*
- **LAY-Q56 Revert and the layout's keys.** Start: a shipped layout with
  a changed arrangement and its own keys; Layout > Reset Layout (or a
  double-click on its tab). Built: Revert puts the arrangement back and
  **keeps** the keys; the question has an unticked "Also clear its N
  layout keys" box, and the status line says the keys were kept.
  `operandi.layout.revert keys:true` clears them too. The Input Map's
  **Clear this layout's keys** and `operandi.layout.clearKeys` remove them
  on their own. Unclear: what the reference's layout reset does with a
  layout's key context. *Provisional.*
- **LAY-Q57 New, Save As and copies.** Start: a layout with keys; Layout >
  New (blank) or Save Layout As / New with copy. Built: a copy carries the
  keys; a blank new layout starts with none. Rename keeps them; Delete
  removes them with the file. *Provisional.*
- **LAY-Q58 The Input Map's two scopes.** Start: Input Map, "Keys for".
  Built: Global (as before) or "This layout (<name>)", always the layout
  showing. In the layout scope a row shows the key that fires there;
  Clear makes it unbound *in this layout* (an empty chord); **Use Global**
  drops the layout's key. Rows the layout sets show ◆, rows whose global
  key it hides show ◇, in both scopes; tooltips name the layout and the
  global key. Reset All to Defaults (global scope only) leaves layouts'
  keys alone. Save writes both maps. Two layout keys on one chord in one
  context are a clash, as in the global map. Unknown actions and chords
  that don't read in a layout file are kept but do nothing. Unclear: the
  reference editor's presentation. *Provisional.*
- **LAY-Q59 Project input-map presets.** Start: File > Project, save or
  load the Input Map preset. Built: the preset is the global map only; a
  layout's keys travel with its layout file. *Provisional.*

### Layouts stage 6: palettes as layouts (BEHAVIOR-LAYOUTS-STAGE6.md)

- **Spec LAY-Q2 (torn-off views on a layout switch): ANSWERED 2026-11-17**
  (behaviour only, via the coordinator). This is the stage 6 spec's
  LAY-Q2, not this file's stage 1 LAY-Q2 above. A floating (torn-off) view
  belongs to the app, like a palette: a switch never touches it (same
  place, size, camera and shading); the layout switched to shows its own
  views; switching back to the layout it was torn from opens that layout's
  saved version, so the slot gets a fresh view (shading from the file,
  camera as it was at the tear-off) and the floating one stays: two views.
  Closing the floating window is permanent. Built that way
  (`palettes.rs`, `carry_floating` = `take_floating` / `put_back_floating`,
  `open_torn_from`); no switch left to flip. Floating views now live in
  palettes.json, not in layout files (a file that lists some still opens
  them, once).
- **LAY-Q60 "The saved version" after a tear-off.** Start: Model with two
  views; tear one off; work on in Model; switch away and back. Built: the
  version that opens is Model's file as it was the frame before the
  tear-off, so changes made in Model after the tear-off (and before
  leaving) are not kept. Several tear-offs from one layout: the earliest
  file opens (it has every slot); only the first tear-off's slot gets the
  torn view's camera, the others the layout's fresh camera. Origins are
  not kept over a restart: after a relaunch, switching back opens the
  layout's current file. Docking the floating view back into the main
  window drops its origin. Unclear: whether "saved version" means the file
  before the tear-off or the latest one. *Provisional.*
- **LAY-Q61 Toggle Palettes and opening one.** Start: palettes hidden with
  ` (LAY-53). Built: opening any palette (menu, `layout.window`, the
  double-click in UV Maps) shows them all again and brings that one
  forward; toggling a hidden palette's menu item shows them rather than
  closing it. ` with nothing open says so and does nothing. The small
  pop-up palettes (Snaps, Absolute, Work Plane, Preview's) hide with the
  rest. Torn-off views are not palettes and stay. *Provisional.*
- **LAY-Q62 Images and Channels palettes.** LAY-51 gives them sizes
  (400 x 600) but Operandi has no Images or Channels panel yet, so they
  are not shipped (no empty windows). Adding the panel kind and a palette
  file is all they need. *Open: needs the panels.*
- **LAY-Q63 Extra palettes and names.** Built: a Command History palette
  (400 x 600, not in LAY-51); "Shading" shows the Shader Tree panel;
  "Vertex Maps" shows the UV Maps list (the only vertex map list so far);
  the "UV View palette" is a plain UV view without the UV Editor's tool
  strip (900 x 600). Panel palettes draw a second copy of the panel; the
  docked one stays. Toolbox / Items / Properties take the panel out of the
  side column while they float, as Float did. *Provisional.*
- **LAY-Q64 The UV Maps double-click.** Built: it opens the UV Editor (or
  brings it forward); it never closes it. Texture > Open UV Editor and
  `layout.window hash:uvEditor` toggle. *Provisional.*
- **LAY-Q65 Palette ids.** `layout.window hash:` takes presetBrowser (as
  before), uvEditor, uvView, toolbox, items, properties, shading, groups,
  vertexMaps, commandHistory (build names). Toggle Palettes is the Input
  Map action "Toggle Palettes" (`) and `operandi.layout.togglePalettes`
  (placeholder, NAMES-NEEDED.md). The Window menu's Float entries and
  Preset Browser moved to Layout > Windows/Palettes (UIC-184).
  *Provisional.*

### Layouts stage 7: menus as forms and the Form Editor (BEHAVIOR-LAYOUTS-STAGE7.md)

- **LAY-Q66 Menus converted, menus left hard-coded.** Built: Texture,
  Render and Help are forms (`menu.texture`, `menu.render`, `menu.help`)
  and System (new) is `menu.system`; each was checked identical to the
  old code (titles, shortcuts, greying reasons, ticks, no native key
  equivalents; `form_editor_tests.rs`) and the old code deleted. Their
  greying and ticks now come from the commands' own answers (UIC-223), so
  the lines are recorded in the Command History as menu lines (UIC-224).
  Left hard-coded, logged per the spec: File (recent files, open scenes,
  project presets and fixed File key equivalents), Edit (undo/redo
  reasons from the history, snapping popovers), Select (modes, tag kinds,
  lasso styles and Partial, which has no command), Item and Geometry
  (submenus: a menu's title is a fixed string, so a sub-form can't be a
  submenu yet), Tools (tool lists built from tool tables), View (per-view
  answers under the pointer, the Light submenu), Layout (the layout and
  palette lists change at run time) and Window (Compact / Standard have no
  commands). The in-window menu bar on Windows and Linux draws Help and
  System from the same model; its other menus stay as they were.
  Toolbars: the top workbench row was already a form; the top toolbar is
  hard-coded (left as is). *Provisional.* (2026-11-17, menus as forms:
  every menu is a form now, LAY-Q71..Q80.)
- **LAY-Q67 Save Form.** "Save Form to its own file" writes the form's
  JSON (`operandi.form.export`) to filename:, else to the data folder's
  `Saved Forms/<id>.json` (no file panel yet). Edits themselves are saved
  as the user's copy as they are made (LAY-87). *Provisional.*
- **LAY-Q68 Groups.** A form's group is its id's first word (toolbox →
  Toolbox, toolbar → Toolbars, menu → Menus, else Forms) unless the user
  moved it with the Group property or made it in a group; user groups are
  kept in `Layouts/form-groups.json`. Groups never change behaviour.
  *Provisional.*
- **LAY-Q69 Find Form.** The next primary click on a button (a toolbox
  button, a workbench button, an in-window menu item) selects the form
  and control that runs its line, preferring the toolbox tab showing,
  instead of running it. Clicks on headings, gaps, panels or the native
  macOS menu bar aren't caught (they run no line through the app's click
  path). Esc stops. *Provisional.*
- **LAY-Q70 Form Editor properties.** A control shows the workbench
  right-click's properties (label, command, tooltip, icon file, width,
  toggle, pop-up, level) plus icon, shortcut and, for a divider, show only
  when; a form shows label, style, icons, icon size, Customizable
  Workbench, show only when, slot (form, head/tail, sort), columns and
  group. Text fields set on Enter or when they lose focus. Edits share the
  workbench's Undo Edit; Revert drops the user's copy (on a form you made,
  it deletes the form). Preview Form draws the form at toolbox width
  under the properties; its buttons work. *Provisional.*

### Menus as forms (follows layouts stage 7, LAY-Q66; UIC-10, UIC-210, UIC-213)

LAY-Q66's hard-coded menus are all forms now; nothing in the menu bar is
hand-written (menu_forms.rs).

- **LAY-Q71 The bar and its forms.** Built: the bar is the form
  `menu.bar`, each of its sub-forms one menu (`menu.file` ...
  `menu.help`) titled with the form's label; each submenu is a form of
  its own (`menu.file.export`, `menu.layout.palettes`, ...), so the Form
  Editor shows and edits it. Changing a menu form's label renames the
  menu. Menus show every level (Advanced); a form's showWhen hides a
  whole menu or submenu; a divider in a menu is a plain separator (a
  labelled divider's showWhen isn't read there). *Provisional.*
- **LAY-Q72 Live lists.** Built: a `list` control fills a menu section
  from a named source: `scenes` (File > Current), `recentProjects`,
  `layouts` (Layout > Layouts) and `palettes` (Layout > Windows/
  Palettes). Each gives every entry its label, line, tick and greying.
  No recent projects: one greyed "No Recent Projects" entry, as before.
  An unknown source shows one greyed "<source> (live)" entry. In the
  Form Editor a list is one item, "Recent Projects (live)", that moves
  and deletes as a whole and has no properties beyond Level.
  *Provisional.*
- **LAY-Q73 Run-time titles.** Built: `{title}` in a label is the line's
  answered title, `{title:<line>}` another line's (a command's answer
  gained a title, `CommandState::title`); a line that answers none shows
  the line. Used by Edit > Undo / Redo ("Undo Cube") and View > Maximise
  (Four Views / Maximise Viewport / Restore Viewport Layout); submenu
  labels take `{title:<line>}` too. *Provisional.*
- **LAY-Q74 New command names.** Built: every menu entry runs a registry
  command (UIC-164 has no menu gaps left), so every menu click is a
  Command History line (UIC-160, UIC-224). 18 placeholders (NAMES-NEEDED.md)
  plus two name map names: `viewport.split` (View > Split View) and
  `viewport.detach` (Tear Off View); their direction:/keep:/fromMouse:
  aren't read yet. The phrase lines "Split View" and "Tear Off View" only
  reached the Split and Tear tools by prefix, so the menus don't use
  them; a test checks every menu line names its command exactly.
  *Provisional.*
- **LAY-Q75 Bare lines open dialogs (CMD-12).** Built: bare `mesh.cleanup`
  opens Mesh Cleanup (it was an error); bare `operandi.layout.create`,
  `.saveAs` and `.rename` open their dialogs. `operandi.layout.delete`
  and `.revert` keep their bare behaviour (scripts use it) and take
  `ask:true` for the menu's confirmation, rather than CMD-13's `+`
  prefix, which is unconfirmed. Bare `preset.saveAs` follows the Preset
  Browser's gear toggle for `mtlx:` and bare `operandi.materialx.import`
  goes above the selected shader layer, as the menu lines did.
  *Provisional.*
- **LAY-Q76 Greying from the commands' answers (UIC-223).** Built, and
  visible: Boolean, Solid Drill, Axis Drill, Remesh and Automatic
  Retopology grey in Geometry > Polygon while a tool is active (their
  toolbox buttons already did; the old menu didn't). Cone in Item >
  Primitive ticks while Cone is armed. The other way round, the
  menus' rule became the commands': the Select tab's selection rows,
  Edit's Lock and View's Hide now also grey while an Ellipsoid, shape,
  Spike or Bridge session is open, and Center's Item-mode reason is
  `vert.center`'s own. *Provisional.*
- **LAY-Q77 The in-window bar (Windows, Linux).** Built: it draws all
  thirteen menus from the same forms as the macOS bar, with submenus;
  its short hand-written File/Edit/Select/Item/Geometry/Tools copies and
  the Window menu's own Float checkboxes are gone (the stage 6 loose
  end: Float is Layout > Windows/Palettes, as on macOS). Its entries no
  longer grey themselves while their own menu is open (stage 7's
  in-window System and Help entries did nothing for that reason). About
  Operandi still heads Help there. *Provisional.*
- **LAY-Q78 Small differences in what an entry does.** Item > Create
  Environment runs `item.create environment`: it also lands in Add
  Item's recent list and says "New Environment" in the status line.
  *Provisional.*
- **LAY-Q79 The macOS bar.** Built: it updates titles, ticks and greying
  in place, and rebuilds the menus (never while one is open) when their
  shape changes: a live list grows, a menu form is edited. Native key
  equivalents are a control's `keyEquivalent` (File's Save, Close Scene,
  Close All only, as before). Quit and About stay AppKit's app menu.
  *Provisional.*
- **LAY-Q80 Escape hatches.** None needed: `command_form::WIDGETS` is
  unchanged and no menu entry is custom-drawn.

## Click to start (tool-click-start-2026-11-16)

- **CS-Q01 DECIDED 2026-11-16 (Jason: consistency over the reference).**
  Polygon Bevel, Edge Bevel, Vertex Bevel and Edge Chamfer wait for the
  first click like the other tools (CS-07), although the reference starts
  them at once. An approved deviation, marked in the flag table. Vertex
  Extrude still starts at once. Once live, their drag anywhere and re-drag
  work as before.
  - **Revisited 2026-11-23, approved 2026-11-26 (UIC-77):**
    Polygon, Edge and Vertex Bevel start at once again, as the spec's
    table has it. Pressing B showed the Tool Properties but no gizmo on the
    selection until a click in the view, which a tester reported as a bug.
    Vertex Bevel also gets its Inset arrow (see ACS-Q-HANDLE1), so all
    three show a gizmo when picked. Edge Chamfer still waits for the click.
- **CS-Q02** The first click lands on the mesh surface under the pointer
  even with snapping off (snapping on: the snapped point; off the mesh:
  the work plane). *Provisional.*
- **CS-Q03** Apply on an armed tool keeps the panel's values; the tool
  stays armed on the result, so a later click (or Apply) runs those values
  again on the new mesh. Panel edits and `tool.attr` on an armed tool only
  store values, from scripts too. *Provisional.*
- **CS-Q04** The drag that follows the activating press is the tool's
  normal off-handle drag (Bevel: drag anywhere; Bend: moves the centre and
  refits; Taper/Shear: the Scale/Move free drag). *Provisional.*
- Also provisional on this branch:
  - CS-11: only Bend has its own Auto axis row, so it's the only tool
    whose axis the click sets; other tools keep their action axis.
  - CS-13: Linear/Radial falloffs keep the fit made when the row was
    picked (TP-17); the target can't change while armed.
  - CS-20: a later click away from the handles refits Bend only; other
    tools keep today's off-handle press.
  - "Magnet" is read as row `xfrm.magnet` (its button says Soft Move) and
    waits for a click.
  - Not moved onto the shared layer: primitives (they draw from the
    press), the Duplicate tools (DS-30/31: their Apply makes the copies
    and then values edit them live, unlike CS-21) and the slices (they cut
    where clicked). Their flags are off in the table; their own waiting
    is unchanged. Not in Operandi yet or not pipe tools: Soft Drag,
    Element Push, Jitter, Quantize, Bridge (a session of its own), Pen
    (draft of its own), Snap Drag, Drag Weld (app mode).

## Command History, stage H (ui-architecture-2026-11-16; CMD, HIS, UIC-224..229)

- **CH-Q01** A line's outcome: refused when it fails through the shared
  run path (`run_ok`), a parser's `fail`, or an unknown name. A few older
  parsers set the status text without saying they failed; those lines
  are recorded as succeeded with their status as the message.
  *Provisional.*
- **CH-Q02** `history.max` defaults to 1000 lines and
  `history.resultsMax` to 200; both last for the session only (not
  preferences). *Provisional; reference defaults unknown.*
- **CH-Q03** Argument names: `history.max count:`, `history.resultsMax
  count:`, `history.clear results:` (Operandi's way to clear Results),
  `cmds.undoTo index:` (the undo length to leave), `cmds.batch label:
  c1:..c9:` (nine lines at most). *Provisional; the reference's names
  aren't in the local docs.*
- **CH-Q04** A tool session records `tool.set <tool> on`, one `tool.attr
  <tool> <field> <value>` per Tool Properties value that changed (field
  keys as the panel names them, script units), the line that ended it as
  fired (`tool.drop`, `Drop`), then `tool.set <tool> off`. Values are
  compared when a mouse button is released, a key is pressed and around
  each command, never per mouse move. Does the reference write
  `tool.doApply` on Drop as well? *Provisional.*
- **CH-Q05** Class marks in the Undos, History and Results rows are the
  tree list's letter tags (U undoable, R redoable, I UI, S side effect,
  Q quiet) until the icon generator has recipes for them.
- **CH-Q06** The Undos tab lists document steps. Tweaks inside a live
  tool (mid-tool undo) aren't rows of their own; undoing a tweak takes
  its `tool.attr` lines back out of the session. Pen points, Solid Sketch
  edits and Polygon Reduction steps keep no lines of their own; their
  dropped step keeps the session's lines. *Provisional.*
- **CH-Q07** "Show UI Only Commands" / "Show Side Effect Commands" in the
  undo list (CMD-01) aren't built: UI and side-effect commands make no
  undo steps here, so they show only in History.
- **CH-Q08** The Commands tab shows internal names; the option to show
  user names instead (HIS-30) waits for user names in the registry.
- **CH-Q09** Lines double-clicked in the panel are recorded with source
  "typed" (they go to Results, HIS-50); the drag row's `cmds.undoTo` is
  "button".
- **CH-Q10** MCP bridge calls other than `command_run` are recorded as
  `<tool> <JSON arguments>`, which is not a registry line (they can't be
  rerun from the History yet).
- **CH-Q11** Undo, Redo and `cmds.undoTo` are class quiet (CMD-02: never
  undo steps; they show in History only).

## UV transform pipe (branch `uv-transform-pipe`, 2026-11-16)

Specs: `specifications/uv-2026-11-16` (BRIEF-TRANSFORM-PIPE-IN-UV,
ADDENDUM-GENERAL-TOOLS-IN-UV, UVT-130..139). The three guesses the brief
names are one constant each in `operandi-core/src/uv/uv_pipe.rs`.

- **UVT-Q11** Range in a UV view is in UV units (`RANGE_UNITS`; `Pixels`
  is built too: Range then reads as UV-view pixels). *Provisional.*
- **UVT-Q12** Use Connectivity / Rigid mean the UV island
  (`CONNECTIVITY`; `Mesh` reads 3D connectivity instead). *Provisional.*
- **UVT rotate direction** Positive angles turn counter-clockwise, U right
  and V up (`ROTATE_COUNTER_CLOCKWISE`, as UVE-1 Q6). *Provisional.*
- **UVT-Q13** UVT-131 "a click with no drag shows the handles on it":
  not built; a click on an element with Element Move does nothing yet.
  *Provisional.*
- **UVT-Q14** Soft Drag, Jitter and the Screen falloff aren't built in 3D
  yet (the Deform tab shows them greyed), so they don't run on UVs either.
  Once built they need only `uv_pipe::runs_on_uvs`. *Open: next batch.*
- **UVT-Q15** Action centres (UVT-133): Selection, Automatic and Border
  are worked out on the UV proxy as in 3D (Selection = the selected UV
  positions' average); Local turns each island about its own centre;
  Screen falls back to the selection centre (build guess). Element takes a
  UV point or edge middle clicked in the UV view while the tool runs
  there. Axes are always U, V and the view axis. *Provisional.*
- **UVT-Q16** Slide (UVT-137, edge mode): started in a UV view it slides
  the current map's UVs along their UV edges. The Slide panel's UV Map
  field (sliding a map's UVs from a 3D view) isn't built. *Provisional.*
- **UVT-Q17** Element Move's Range field keeps its " m" unit text in a UV
  view, though the value is UV units. *Provisional.*
- **UVT-138** Element Move has no Slip UVs option in Operandi, and Slide's
  UV-keeping option isn't touched in UV space (the proxy has no UVs of its
  own), so nothing needed greying.

## UV tools finish (branch claude/project-thread-ll5iqr, 2026-11-18)

Specs: `specifications/uv-editing-2026-11-16` (BEHAVIOR-UV-TOOLS, UVS-1)
and `specifications/uv-2026-11-16`. All *provisional*.

- **UVT-Q13 answered here (build):** a click with Element Move on a UV
  element puts Move handles on it (U teal, V yellow, centre square);
  dragging an arrow moves the element along that axis only.
- **UVT-Q16 (build):** Slide's UV Map field: (none) slides points; a map
  slides that map's UVs from any view (`UvToolSpace::pinned`).
- **UVT-Q17 (build):** Range reads in UV units in a UV view (no "m").
- **UVT-P01** Project starting values (UVT-Q02): Planar, Axis Y,
  Automatic. Atlas and Atlas 2 wait for the xatlas port.
- **UVT-P02** Project Automatic (UVT-Q09): Planar, Cubic and View keep the
  aspect, the longer side spanning the tile from its lower-left corner;
  Cylindrical and Spherical fill 0-1 in V over the selection's height.
  Manual: Size spans the tile, Center lands on its middle.
- **UVT-P03** Project measures in the item's own space; Project from View
  in world space as the view sees it, the view's height being the tile
  when Auto Scale is off. No 3D handle for Manual's frame (UVT-Q01).
- **UVT-P04** Barycentric: quads to the tile's corners from corner 0
  counter-clockwise; triangles (0,0) (1,0) (0.5,1); larger polygons on the
  inscribed circle.
- **UVR-P01** Relax Conformal / Angle Based: each Iteration closes 10 % of
  the way to the re-solved island (fitted back onto where it was by one
  turn, scale and move); Spring and Adaptive count passes.
- **UVR-P02** Boundary Maintain: border points move only along their
  border; Straighten: corners where the border turns more than 30°,
  points between them on the straight line (Uniform Spans evens them).
- **UVR-P03** Relax's falloff weighs mesh points in 3D in either view
  (UVT-Q03).
- **UVR-P04** Relax with no UV map starts and does nothing until
  Iterations is raised (then says why).
- **UVR-P05** Drag anywhere with Unwrap, Relax and Unwrap & Relax: one
  Iteration per 2 px, right for more (UV-Q6). Not built: Interactive
  pins, Pause, Save Constraints, UV Symmetry, Show Transform Handles.
- **UVO-P01** Quick Align turns the whole island about the reference
  edge's middle (UVT-Q06); the reference is the first selected edge, or
  the first two selected points.
- **UVO-P02** Split sizes (UVT-Q07): plain 0.00001 (invisible, but two UV
  positions), Ctrl 0.01, Shift 0.03 UV units; each side moves half the
  distance square away from the cut.
- **UVO-P03** Sew / Move and Sew's "selected side": the side whose island
  holds more selected polygons, else the larger island. Shift moves the
  selected side onto the other, Alt the other onto the selected.
- **UVO-P04** Rotate Polygons (UVT-Q10): each corner takes the next
  corner's UV.
- **UVO-P05** Island Align's toolbox shows U Min / Center / Max and V Min /
  Center / Max (the other axis unchanged) instead of the 4 x 4 grid; the
  command takes any pair.
- **UVO-P06** Paste Connectivity walks both selections from their first
  polygons across shared edges; Select Error UVs' overlap test compares
  the triangles of different polygons.

- **UVS-P01** Seam maps (UVT-101) live in `MeshAttributes::edge_sets`
  under the key prefix `#uvseam:`, so every edit that renumbers edges
  carries them and files need no new version; selection set lists leave
  them out.
- **UVS-P02** The first seam map is "UV Seam"; Cut Map's UV Seam... picks
  or names the one its buttons use. Seam Marker grows the Conditional Loop
  with its starting stop rules into the map (the selection stays).
- **UVY-P01** UV Symmetry's Center starts at 0.5; partners are UV
  positions within 0.00001 of the mirrored place; when both partners moved,
  the one that moved further drives; points on the line stay on it.
- **UVY-P02** Center welds positions within 0.005 of the line (each mesh
  point's ones to their average along it). Symmetrize's Align to Symmetry
  Axis, Relax's UV Symmetry and Unwrap's Symmetrize aren't built.
- **UVV-P01** Coverage samples the 0-1 tile on a 128 x 128 grid; the
  Flipped tint starts off; tile numbers show once the view goes past tile
  1001.
- **UVV-P02** UDIM Indicator is built as buttons, not a tool: Select
  Tile... (Select UVs in the Region) and four arrows moving the selected
  islands a tile; no see-through frame, Manual frame or coverage inside it.
- **UVP-P01** Pack Nearest: islands are grouped by the tile their bounding
  box's centre is in, each group packed into that tile.
- **UVP-P02** Pack Polygon Tag: each tag's polygons pack into their own
  tile from 1001 along U (ten to a row), tags in name order; Smoothing
  Group splits smooth and flat polygons; Selection Set uses each polygon's
  first set by name. By Item: each active mesh to its own tile in list
  order, its new map named after it.
- **UVP-P03** Background Constraint: the other visible meshes' islands in
  a map of the same name stay put inside the region and are packed round.

- **UVA-P01** Atlas / Atlas 2 charting is Operandi's own D-Charts style
  region growing (as xatlas's ClusteredCharts works, no xatlas code):
  Atlas lets a polygon turn up to about 35° from its chart's mean normal,
  Atlas 2 about 70°, roundness weight 0.15.
- **UVA-P02** Atlas 2 starts at Segments 8, Iterations 4 (UVT-Q02); seeds
  spread by facing, the largest charts reseed each round.
- **UVA-P03** Orientation turns each chart so world up (+Y; +Z for charts
  facing up or down) runs up V; charts are never mirrored.
- **UVA-P04** Atlas charts pack by their bounding boxes (quick enough for
  the live tool).
- **UVE5-P01** Peeler: Uniformity starts at 0 % (UVT-Q04); every grid
  region is stretched to fill the Min/Max U/V box; the walk starts at the
  lowest-numbered quad touching the cut. Peeler is a live tool like
  Project.
- **UVE-P01** Export UVs draws each UV edge once, black 1-unit lines on no
  background, the tile 1024 units square (V up).
- **UVE-P02** Convert UVs to Mesh: a new item "<name> UVs" with U to X and
  V to Y in metres, keeping the map; it becomes the selected item.
- **UVE-P03** Transfer UVs: the primary active mesh's selected map onto
  every other active mesh with the same polygons (corner counts and
  edges); the spec's "two neighbouring polygons" picking isn't needed for
  meshes numbered alike, so it isn't built.

- **UVB-P01** Box Transform: the pivot starts at the box's centre; each
  drag ends a step of the session (as Move's), so the next drag's box is
  the moved UVs'; right-dragging a corner scales evenly.
- **UVB-P02** Box Transform's Shift snap lands the box's lower-left corner
  on the 0.1 grid (UVT-Q05).
- **UVB-P03** Box U/V and Gaps aren't built (Offset moves the box).
- **UVBR-P01** The Split and Sew brush is a UV view mode (UV tab > Brush,
  Alt+click for Sew), not a separate tool: a stroke runs once, when it
  ends, on the points within the brush (20 px to start); Split moves each
  side 0.01 apart; Sew joins every copy of a brushed point at their
  average. Move Part isn't built.
- **UVR-P06** Relax Interactive: pins last for the tool session; Pause and
  Save Constraints aren't built; with pins the solve goes all the way.

## Shader tree complete (branch shader-tree-complete, 2026-11-17)

The hand-off folders `shader-tree-remaining-2026-11-07` and
`procedural-textures-2026-11-07` aren't in the repo; built from
`docs/specs/BEHAVIOR-TEXTURE-LOCATOR.md`, the earlier questions below and
the code. All *provisional*.

- **TL-Q30 Front projection.** The picture of the Projection Camera (the
  render camera when none is chosen or it's gone) is laid on the surface:
  u, v run 0 → 1 from its bottom-left to top-right corner at the render
  resolution, Film Fit and Film Offset as the render frames it (Offset
  ignored for orthographic cameras), then × Repeat; UV Rotation doesn't
  apply. Surfaces behind the camera read the mirrored projection. Front
  Culling doesn't cull Front. With no camera in the scene it renders as
  UV Map, and the panel says so.
- **TL-Q31 Light Probe on a surface.** The direction from the locator's
  centre to the point is read off the mirror ball exactly as an
  environment Light Probe reads a ray direction (ETL-Q02b): Projection
  Axis is the picture's up, the ball's centre is the axis after it (Y:
  +Z). Then × Repeat.
- **TL-Q32 Implicit UV without fur.** Operandi has no fibres, so each
  polygon is its own 0..1 patch: a triangle (0,0) (1,0) (0,1), a quad the
  unit square in its winding order, larger polygons evenly round the
  circle inside the square. A material reads one UV map in a render
  (GR-Q08), so Implicit UV beside a UV Map layer in one material reads
  whichever comes first.
- **VM-Q05 update (2026-11-17).** An environment without an image
  (gradients, constant colours, Daylight's colours) now lights and
  reflects in Advanced through a 256 × 128 picture made from its own
  colours, as an image environment does. Scenes with no environment keep
  the flat ambient.
- **VM-Q08 Subsurface in the viewport.** Subsurface Weight wraps the key
  light past the terminator by up to 0.5 (in N·L), per channel by
  Subsurface Radius (largest channel = full wrap), so skin-like
  materials glow red at the shadow line. No blur or light through thin
  parts. Coat Tint colours what is under the coat by Coat Weight; the
  coat's highlight follows the bump and normal map by Clearcoat Bump.
- **VM-Q09 Refraction in the viewport.** Each see-through surface's near
  side shows what is behind it shifted against its normal by
  (IOR − 1) × 6 % of the view's height (no thickness, no ray tracing,
  only opaque things behind are shifted; a second glass behind shows
  straight). Strength by eye.
- **VM-Q10 Cut-out shadows in the viewport.** A material with cut-outs
  (Stencil, an RGBA cut) casts a dithered shadow lighter by the share its
  cut-outs remove on average (images as their average), like see-through
  materials (VT-Q07), in Advanced. The shadow isn't cut to the
  pattern's shape: that needs the material's per-pixel program in the
  shadow pass (follow-up).
- **VM-Q11 Still left out of the viewport (2026-11-17).** Displacement
  (needs a new per-corner value in the fill vertices and drag-time
  evaluation) and bump / normal from procedural patterns per pixel
  (needs every pattern ported to the GPU). Both still render in Cycles.
- **GR-Q03 v2 / GR-Q09 Edit Gradient window (provisional).** "Edit
  Gradient…" under a Gradient layer's strip opens a resizable window: the
  Input Parameter, a large strip of the curve the effect reads, its key
  list, and Presets ▾ (Ramp Up / Down or Black to White / White to Black,
  Bell, Four Steps; colour adds Rainbow, Heat, Cool to Warm) with a Recent
  group (the last 8 curves replaced or closed, this session only), Reverse
  (mirror across the keys' span), Distribute Evenly and Reset. Presets
  fill the keys' span, or the input's usual range (0..90°, Slope 0..180°,
  0..10 m, 0..1) when the keys span nothing. Each change is one undo step.
- **PQ-5 Occlusion types (provisional).** Every type renders now, in
  Cycles (the viewport still reads them as open, as before). Uniform, Up,
  Down Slope and Reflection fire their rays round the normal, world +Y,
  halfway between the normal and straight down, and the view's mirror
  direction; Thickness fires into the surface. Concavity: rays out,
  this object only (dark in creases). Convexity: rays in, this object only
  (dark on ridges). Concavity & Convexity and Curvature:
  ½ + ½ (inside − outside), so creases read high, ridges low, flat ½;
  Curvature always this object only. Spread Angle, Max Cavity Angle and
  Cutoff Angle stay stored (Cycles' AO is a whole hemisphere). Cycles ABI 23.
- **SH-2b Shader Effect (provisional, shader-tree-complete).** A Shader set
  to an Effect other than Full Shading makes the surfaces it governs
  render only that part of their light, by switching the rest of the
  principled surface off: Diffuse (no reflections, emission or
  see-through part), Specular / Reflection (the same glossy light, RO-Q01;
  the base colour kept only where metallic), Transparent (only the
  see-through part), Subsurface (no reflections, sheen, emission or
  see-through; the share Subsurface Amount leaves stays diffuse),
  Luminous (only emission), Fog (black under its fog). Alpha and cut-outs
  stay. The Advanced viewport draws the same.
- **GR-Q10 More Gradient inputs (provisional).** Bumpless Incident =
  Incidence (renders don't bend the normal a Gradient reads by the bump).
  Locator Incidence: degrees between the normal and the direction to the
  layer's locator (world origin without one), 0 facing it. XYZ Distance to
  Locator: the largest of |x|, |y|, |z| in the locator's own space, so its
  Size scales it (a box-shaped distance). Thickness: 1 m × the share of
  rays fired into the surface that leave this object within 1 m (paper
  thin reads near 0, 1 m or more reads 1 m); the viewport reads 1 m.
  Still stored only: Group Mask and Layer Mask (masks aren't folded
  values in Operandi) and the four particle inputs (no particles).
  Cycles ABI 24.
- **VM-Q11 v2 (2026-11-17, built).** Procedural patterns now draw per
  pixel in the viewport (colour, bump, normal), from pattern.wgsl, a port
  of procedural.rs that matches it on the GPU. Displacement shows in the
  Advanced style: each corner moves along its normal by the material's
  displacement, worked out in the vertex shader every frame, so it
  follows drags at no extra CPU cost. Provisional limits: corners of
  faceted polygons (no smooth normal) don't move; a box's corners carry
  each face's normal, so its faces part where Cycles would dice and stay
  closed; the wireframe, shadows, picking and subdivision patches use
  the undisplaced surface.

## Path tools and curve commands (modelling-parity groups 2 and 3, 2026-11-17)

Specs: CURVE-EXTRUDE-PEN-CLONE v1 (CX-xx), SPEC-CURVE-CLONE v1,
CURVE-COMMANDS-2D-SHAPES v1 (CC-xx). Built provisionally as below.

- **CX-Q1 Pen Extrude (hands-on 2026-11-17, CX-30..32, built)** — one
  section per pen point, no in-between steps; sections turn like Pen Clone.
  The button: Start at Source off, Cap Start off, Cap End on, Invert on.
  Corner Scale (on) widens an inner section across the bend by
  1 / cos(half the bend) so both walls keep their thickness (build guess,
  CX-Q1). Not built: Type Open/Closed as a choice (Closed is the path's
  own Closed), Load Selected Edges, Current Point X/Y/Z, Sweep UVs,
  Curve Cage and the Profiles sections.
- **CX-Q2 Pen Clone Corner on** — not built; the Pen Clone button's preset
  has Corner off, and the option isn't shown.
- **CX-Q3** Section orientation at the first point when the polygon isn't
  perpendicular to the path: the polygon stays as it is (it *is* the
  first section); later sections carry its normal along the path with
  the least twist from the polygon's own normal.
- **CX-Q4 Bezier / B-Spline Extrude** — same rules with those curve kinds.
- **CX-Q5 Invert (provisional)** — the walls follow the selected
  polygons' winding. Invert on (all three extrude buttons) keeps that;
  off reverses a free-standing selection. Polygons joined to the rest of
  the mesh always keep the mesh's winding and get no start cap (the walls
  start from the hole they leave). Size is the scale of the last section
  (Clone: the last copy), spread evenly; Pivot, Angle, Tolerance and Sweep
  UVs aren't shown (new walls get no UVs yet).
- **CX-Q6 Ids** — the buttons' tool.set ids are Operandi's own
  (`CurveExtrude`, `BezierExtrude`, `BSplineExtrude`, `CurveClone`,
  `BezierClone`, `BSplineClone`, `PenClone`); the name map has no entries.
- **CX-Q7 Mesh Stack** — Curve Extrude, Curve Clone and Pen Clone ops
  (`curve.extrude.item`, `curve.clone.item`, `pen.clone.item`) keep the
  path as their own points; the reference's ops read a curve item through
  `pmodel.pathGenCurve` + `gen.pathsteps.item`, which Operandi doesn't
  have yet.
- **CX-Q8 Curve end tangent** — CX-13 measures the last section facing
  (1,1)/√2; Operandi's Curve (the "natural end" rule, see the Draw tools
  note above) ends at about 38.7° on the same points. CX-10 says use
  Operandi's curve, so the section follows Operandi's tangent.
- **CX-Q-FOLLOW / EC-xx Existing curves as paths (2026-12-04, spec
  extrude-along-curve EC-01..31)** — built: EC-01 (a curve selected with
  the polygons loads as Curve Extrude's path on activation, first
  selected curve, world space, its own kind; a plain polyline becomes a
  Pen path) and EC-02/EC-30 (the Curve Extrude, Curve Clone and Pen Clone
  ops take **Path Item** + **Curve Index** and re-run when that curve
  changes; Pen Clone stays one copy per point). Operandi's own addition
  (provisional): a **Follow Curve** dropdown in the path tools' panel
  listing every visible curve in the base scene, so a curve in another
  mesh (EC-Q1) or the Clone tools' background-curve case works from the
  tool too; the copy is an ordinary path and bakes on Drop. Not built:
  the op's observed
  starting values (EC table: Start at Source off, Cap Start on, Invert
  off; the ops keep the extrude buttons' values until CX-Q5's Invert
  reading is settled), EC-Q1..Q5.
- **EC-xx spec v1.1 (2026-12-05), built:** EC-21 Start / End / Slide
  on the Curve Extrude, Curve Clone and Pen Clone ops (`start`, `end`,
  `slide`): by length; Start/End held to 0..1, swapped when crossed;
  piece = Start+Slide .. End+Slide, cut at an open path's ends (Slide
  100 % puts every section on the end), wrapping round a closed one
  (a piece may cross the seam; the whole loop slid stays a loop). EC-20
  Start at Source off moves the polygons onto the piece start (a group
  joined to other polygons stays put and its walls start from its hole,
  provisional); the live ops' clones then all sit on the piece and the
  original stays (the buttons keep CC-Q3). EC-24 Align to Normal
  (`alignNormal`, new ops on, older scenes off): the source is turned by
  the smallest turn onto the path's start direction (backwards when more
  than 90° off), then carried as with it off. EC-27 the whole closed path
  sweeps a ring with no caps (the buttons' Closed too). EC-26 every curve
  of the Path Item by default; **Curves** picks them ("1", "0,2", "0-1";
  none or unreadable = pass through with a note); Curve Index kept,
  hidden, no effect; each further curve sweeps its own copy of the
  source. The live ops always space by length. EC-Q1 and EC-Q8 answered
  in v1.2, below.
- **EC-xx spec v1.2 (2026-12-05), built:** EC-28 (EC-Q8) the frame is
  carried step by step (rotation-minimising) with Align to Normal on and
  off; the code already did this, now tested on a bent curve and a helix.
  EC-29 new live ops start with Start at Source off, Cap Start on,
  Invert off (older scenes keep their stored values). EC-30b the live
  Curve Extrude op's Invert ignores the source's facing (off = inside-out
  tube, on = out); the buttons keep CX-Q5. EC-31b Align to Normal in the
  direct Curve/Bezier/B-Spline Extrude and Clone panels (off), after Align
  to Path. EC-33 (EC-Q1) the first click in empty space with no path yet
  takes a curve selected with the polygons, else a curve in a visible,
  unselected mesh other than the edited one; the click adds no point and
  activation loads nothing. Provisional: with several background curves,
  the first in Items order. Open: EC-30b for polygons joined to the mesh
  (keep CX-Q5's rule).
- **EC-Q901 (provisional).** Follow Curve and EC-33 use evaluated Mesh
  Stack curves on other meshes. The active mesh stays at the level being
  edited. A whole closed sweep from attached polygons builds a separate
  ring and keeps the source polygons, so the ring's seam has two walls.
  Research to confirm the procedural picker and attached closed sweeps.
- **CC-Q3 (Curve Clone)** — the source counts as the first copy: Steps 3
  makes the source plus 2 copies; with Start at Source off the copies
  still skip the first position. Scale Pivot Bottom is the bounding box's
  lowest Y, centred in X and Z. Copies turn from the path's first
  direction (so a path drawn flat keeps them upright). Background curves
  as paths (SPEC-CURVE-CLONE Q1) not built.
- **Bank / Twist** — Bank is one roll for every section (not per point);
  Twist is spread from 0 at the first section to its value at the last.
  Closed sweeps end where they began, with the caps as set.
- **Path points** land on the smooth surface of another mesh under the
  pointer, else on the work plane, then snap. Bezier clicks get smooth
  handles (the last two anchors are reshaped); a Sketch stroke is fitted
  with the VectorCraft fit to about 3 px.
- **CC-40..43 Curve offsets (hands-on, built)** — Enter Offset Amount
  (Offset, starts 0 m). Each control point moves along its corner's mitre
  so every segment stays Offset away; positive goes inside a closed curve
  whichever way it winds (CC-Q2); the copy is a new curve in the same item,
  same kind and point order, selected after. Trio adds both sides. Open
  curves use the same rule with their ends moved square to their one
  segment (build guess); copies are never joined to the original.
- **CC-50..54 Conversions (hands-on, built)** — the result is a new item
  Converted_Curve / Converted_Bezier / Converted_Bspline placed like the
  source, the source kept; the target curve tool then opens on it in Edit
  mode (Q drops it). Curve→Bezier and B-Spline→Bezier are exact (each span
  is a cubic; a Curve's handles come out ± (next − previous) / 6).
  Bezier→B-Spline: first knot then every handle (closed: 2n + 1 control
  points; open: ends on the last knot). Curve→B-Spline goes through the
  Bezier first; Bezier→Curve and B-Spline→Curve keep the span ends only
  (build guesses). Greyed without a curve of the source type (CC-54).
- **CC-Q3 Bezier Tangent Sharp** — each affected handle aims at its
  neighbouring knot and keeps its own length (the observed Out shortening
  to 0.167 and the In handle's direction aren't copied). Smooth: both on
  the line from the In handle's reverse to the Out handle, own lengths;
  Uniform: that line, both at the average length. Out / In change one
  handle (it lines up with the other); Set Length gives the affected
  handles Length. Works on selected knots in Vertex mode.
- **CC-Q4 Align Winding Axis** — only Automatic (the world axis the
  curves face along most). Merge Curves joins selected open Curves and
  polylines that share end points (by point), closing a chain whose ends
  meet.
- **CC-Q5 2D shape planes** — Axis Y is observed (XZ plane, Position Y
  along +Z). Axis X puts the shape in YZ (Position X → Y, Position Y →
  Z); Axis Z in XY. Rectangle's first corner is top-left (−X, +Z),
  turning toward +X.
- **CC-11 Curve Fill** — each closed curve fills on its own; nested curves
  don't make holes yet. Curves and polylines fill on their own points
  (MF1); Bezier and B-Spline curves fill on new points along their
  outline (12 per span), since they don't pass through their handles.
- **CC-30 Set Curves Color** — a session setting of the app (all views),
  not per view yet.

## Generators and on-hold ops (modelling-parity batch 5, 2026-11-17)

Spec: SCATTER-UVRECT-TRANSFER-CONSTRAINT v1 (GO-xx). Built provisionally:

- **GO-06 Scatter variation** — each copy's scale is 1 ± Scale (per axis,
  below 100%) and its turn ± Rotate degrees per axis, from the Seed.
  Operandi's own random numbers (GO-05).
- **GO-Q4 Scatter op spread** — Mitchell's best candidate (each point the
  farthest of up to 200 seeded tries); the source counts as slot 0 and
  copies take the other slots. Saved as `scatter.clone.item` (one op, not
  the reference's generator + effector pair).
- **GO-Q2 Half Ray** — built as Directional. Save Surface Normal isn't
  built (kept in the file, not shown).
- **GO-Q1 UV Rectangle size** — without Pack the island keeps its total UV
  area; its first corner and its average turn (Procrustes fit, mirrored
  islands stay mirrored). Pack uses Pack UVs with Gaps. The "warning" for
  islands that aren't full quad grids is a status note; with none
  straightened the command refuses. Command name `operandi.uv.rectangle`
  (GO-Q5: the reference's command name isn't in the name map).
- **GO-Q3 Transfer Vertex Map** — Distance sampling only (the nearest spot
  of the source surface), in world space; types Position, Relative Morph,
  Weight, RGBA and UV (UV writes every corner of the point, so no seams;
  UV Completion and Flip UVs aren't built). The command reads the first
  shown background mesh; the op reads its Source Item link. Command name
  `operandi.vertMap.transfer`.
- **UnSubdivide op** — not registered here: the Mesh Stack branch
  (claude/project-thread-fcjo2t) already has `poly.unsubdiv.item`.
- **JD-Q1 Julienne / Dicer (EDIT.md v0)** — built as commands with a
  dialog (`operandi.julienne`, `operandi.dicer`; Edit tab rows Julienne…
  and Dicer…) on the Boolean engine: closed pieces, inner faces take Inner
  Material (empty: the mesh's own), Gap between pieces. Julienne's planes
  run through the mesh's centre, Offset apart along Offset's direction;
  the click-to-place origin, drag offset, Size, Rotate, Angle Snap and
  Preview Only aren't built. Dicer draws each plane's direction in a box
  shaped by Fragment Scale and its position within half the mesh's size
  of its centre; Randomness isn't built. Open meshes are refused, as
  Boolean refuses them.
- **Curve Boolean** — not built here: the Mesh Stack branch's Boolean batch
  has the solid Boolean op; a curve boolean needs its own spec pass.
## Deform finish (modelling parity batch 1, DEFORM-PROBES 2026-11-17)

- **DFF-Q01 Jitter Seed (provisional).** The bare tool starts at 137 and the Deform button at 666 (DP starting values). Operandi starts every way of picking the tool at 666 (the button's); the MeshOp starts at 137 (TYPE-IDS).
- **DFF-Q02 Rigid Rotate / Rigid Scale amounts (provisional).** Not probed. Each connected piece turns about its centre by up to the angle whose arc at the piece's edge is Range (per enabled axis), and scales by up to the factor that grows its edge by Range. Same seed, same result.
- **DFF-Q03 Radial Align anchor (DP-Q1, provisional).** A closed loop keeps its point farthest from the centre at its angle (matches DP-RA-1/2); an open run keeps its first point. Start Angle turns the result from there in every mode; N-Sided's Rotate adds to it.
- **DFF-Q04 Radial Align N-Sided with fewer points than Sides (provisional).** Points are spread over the corners. With more points than Sides each corner gets one and the extra points go on the last sides from the anchor, evenly (DP-13 case).
- **DFF-Q05 Linear Align Curve mode (provisional).** The run is smoothed with its ends fixed (Smoothing Iterations passes), then respaced evenly along itself when Uniform is on; Preserve Original Curve skips the smoothing. Exponent: a superellipse, 0 round.
- **DFF-Q06 Linear Align on closed loops (provisional).** A closed loop or a polygon border has no ends, so it is refused with a message (Radial Align takes those). Typed Radius > 0 replaces the measured one (DP-Q2 open).
- **DFF-Q07 Align handles and Center (not built).** The Align tools have no viewport handles or Center X/Y/Z rows yet; drag sets Weight. Relax Mesh Constrain = solve against the fixed border until settled (DP-21, RM-Q1); off = 5 gentle passes of 0.2 (fitted to DP-RM-1).
- **DFF-Q08 MeshOp ids (provisional).** TYPE-IDS names only Jitter. Quantize, Radial Align, Linear Align and Relax Mesh ops use Operandi's ids `xfrm.quantize.item`, `xfrm.radialAlign.item`, `xfrm.linearAlign.item`, `sculpt.relaxMesh.item`; Quantize's op grid is in the mesh's own space. Vortex's rotation axis is the tool's own (DP-Q3).

- **PF-04, Radial Align drags (tester video; handles still open).** Left drag off the handles: sideways Radius (starting from the measured radius when Radius is 0, never below 0.1 mm), up/down Start Angle at 0.5° a pixel. Middle drag sideways: Weight. Right drag sideways: Smoothing Iterations. Handles are not built: the spec's ring at the radius and a centre handle need a research probe first, because Radial Align has no centre value (each run is centred on its own points), so what a dragged centre changes is unknown. Same question for the other Deform-tab tools without handles (Push, Smooth, Jitter, Quantize, Linear Align).

- **PF-11c, Push arrow handle (probed 2026-12-14; provisional parts).** Push shows one blue arrow, labelled Distance, at the action centre along the selection's average normal (polygons', edges' or points' by mode); dragging it changes Distance. Provisional: Operandi's Push isn't click-to-start, so the arrow shows as soon as the tool is on (the probe saw it only after the first click); the arrow's drag rate is the shared arrow rate (the probe's drag was cut short). Smooth's left drag already sets Strength sideways (PF-11's haul row), so nothing changed there; Linear Align, Jitter and Quantize already match. Radial Align's centre and edge handles (PF-11a) are a separate change.

- **PF-11a, Radial Align handles (probed 2026-12-14; provisional parts).** A still left click places the centre handle where it lands (mesh, else work plane; Center X/Y/Z fill in and become editable). Then: a centre point with a small X/Y/Z move gizmo and an edge point at Radius and Start Angle, joined by a line. Dragging the edge point sets Radius only (distance from the centre handle, in the mesh's own space). The gizmo's arrows move the centre handle; dragging the centre point itself slides it in the circle's plane (provisional, not probed). The centre handle steers only the handles: the result still circles each run's own middle, as TX-07 found (typing Center changed nothing). Open: does a second click move the centre again (here every still click does), and should the edge point's Radius be measured from the centre handle or from the run's own middle?

## Selection tools (modelling parity batch 4, SELECTION-TOOLS v1)

- **SL-Q1 Coplanar Edges Flatness (provisional).** The pair's points' largest distance from the plane through the shared edge (average of the two normals), over the pair's longest point-to-point span. Passes SL-CE1/CE2.
- **SL-Q2 Diagonal pairing (provisional).** Diagonal selects exactly the edges Detriangulate would remove with the same options (same pairing, same starting values as SL-44). Passes SL-DI1; SL-DI2 checked as a valid pairing.
- **SL-Q3 Coplanar Polygons Angle (provisional).** 5° on the button. The tool is a dialog that stays open: each change re-runs from the start polygons (one undo step each); Cancel takes them back; no Tool Properties panel or viewport clicks yet.
- **SL-Q4 Conditional Loop stops (provisional).** Built: Loop Both Directions, Max Loop, Shared Polygon, Sharp Angles (a turn over 45°, an Operandi value), Length Difference (longer over shorter minus 1 above the tolerance), Selection (stop at the Nth already selected edge). Selection Set and Seam Map stops aren't built (no edge sets or seam maps). The button grows from the last selected edge (Loop From: Last). Conditional Loop Tool is a dialog that runs once.
- **SL-Q5 Lazy Selection reach (provisional).** Three times the pick radius for points and edges; polygons pick as before. Saved with the selection preferences.
- **SL-Q6 Shortest Path Mode (provisional).** Toggle `Shortest Path Mode`: a Shift+click that adds an element also adds the path to it from the element selected before (a second undo step); Ctrl+Shift+click adds without a path. No hover preview yet.

## Topology and clean-up (modelling parity batch 6, TOPOLOGY-CLEANUP-TOOLS v1)

- **TC-Q2 Triple Fan (provisional).** The pivot is the last selected vertex (the selection keeps vertices across modes); every selected polygon with four or more corners that uses it fans from it, keeping its winding. No vertex, or none on such a polygon: a message, no change. The probe's triangle list (0,2,1)… reads wound the other way; Operandi keeps each polygon's own facing (TC-01 "facing unchanged").
- **TC-Q3 Collapse Selection (provisional).** One new point per connected region (polygons joined by edges). A region whose outline isn't one loop (a hole, or a whole closed mesh) is refused. The centre's UVs and corner maps are the outline corners' average; point maps aren't set on it.
- **TC-30 Axis Rotate (provisional).** Operandi's preset id `AxisRotate` (the name map gives none): Rotate with only the ring on the work plane's normal (XZ → Y, YZ → X, XY → Z), Alt+Shift+E, in the Tools menu. Advanced Handles, lever handle, Item-mode T/R/S switches and middle-click repeat are Rotate's as they are.
- **Not built in batch 6 (Jason, 2026-11-17: hands-on batch later):** Topology Pen, Tack Tool and Retopo Sketch (all pointer-driven, TC-Q1); Retopo Edge Lock / Flow wait with Retopo Sketch, since Automatic Retopology doesn't read edge sets yet.

## Hands-on Deform batch (2026-11-17, observed in Jason's session)

- **SD-Q1 answered.** Soft Drag: Move with a Screen falloff, circle 20 px, right-drag resizes; weight 1 − screen distance / radius (linear; the Screen falloff is linear now, was Smooth). Nothing selected: whatever is under the circle moves; with a selection only selected points, weighted. Each left press centres the circle on the pointer (Operandi's reading of "around the pointer").
- **DP-Q5 answered.** Element Push: hover highlights the element; the drag moves it along its normal, a polygon as one flat piece along its polygon normal; Range (0) spreads the move to neighbours by 1 − 3D distance / Range, along the same direction. Distance per pixel is Push's own (unchanged).
- **DP-Q6 answered.** Soft Selection: linear 1 − d / Radius; Use Connectivity on: d along mesh edges and disconnected parts never move; off: straight-line d, so near disconnected parts move. The handle's axes follow the selection in any component mode (new action-axis layer `selection_all`; Flex keeps polygon-only `selection`).

## Topology batch (TC-22, TC-45, TC-52; observed hands-on 2026-11-17)

- **TC-22 Tack (built).** A left click on a polygon's front side of another shown mesh puts the selection there: the selection's centre on the polygon's centre, its face flat against it facing the other way (Align on), everything connected carried along (Move Connected Vertices on). Offset, Size and Rotate (a turn about the target's normal) apply. Not built yet: Copy Geometry / Shift+click, Make Bridge, Mode (TC-Q4). TC-Q5 (provisional): polygons of the active mesh are refused.
- **TC-45 Topology Pen (built, partly).** Preset `mesh.topology` on Element Move: a plain left-drag moves an element and isn't snapped (TC-Q6 left open; the Background constraint, if the user has it on, still applies as for Element Move). Shift+left-drag on an edge pulls out one new quad when released (no live preview yet); its two new points land on the nearest background surface. The other modes and mouse shortcuts (TC-42) wait for their hands-on check.
- **TC-52 Retopo Sketch (built).** A left-drag across a background mesh (shown, not active) makes one open Curve in the active mesh, a point every 3 cm along the stroke, each on the background's front surface. Selection sets (Retopo Edge Lock / Flow) and the TC-51 options aren't built yet.

## Toolbox Topology and Curve tabs (TOOLBOX-TOPOLOGY-CURVE v1, TB-xx, 2026-11-17)

- **TB-01** Topology and Curve now follow Polygon in the tab strip. The
  rest of Operandi's strip is unchanged (Create, Select, Deform, Sculpt,
  Duplicate, Edit, Vertex, Edge, Polygon; UV after Edit in the UV layout);
  Fusion isn't built. The Curve tab was missing from the strip on main
  before this (its form existed): fixed.
- **TB-Q1 Topology presets (provisional)** — each Tools button runs
  `operandi.topology.tool <tool>`: it turns Constrain to Background on
  (and snapping, for Topology Pen, Pen and Topology Sketch), then starts
  the tool. Both stay on after the tool drops (the Settings section's
  Constrain to Background button turns it off); TP-12's give-back isn't
  built for these app-run tools. Grow Quads and Subdivide don't project
  onto the background yet (TB-12).
- Not built, rows say why: Contour, Instance Mirror, Merge Instance,
  Topology Mode, Offset, Selection Hit Size, Foreground Opacity, Hair
  Guide. Soft Selection runs `tool.set falloff.softSelection on`.
- **TB-20 Curve tab** — laid out as the spec: Tools, Commands (offset
  flyouts), the Convert Curves flyout, Bezier Tangent. The six 2D shapes
  are no longer on this tab (they are Mesh Stack, Create › Curves in Add
  Operator).
- **CC-43 Open Curve Offset (v9 spec)** — matches: one new open curve in
  the same item, mitred inner corners, positive to the left of travel
  seen from the plane's positive axis; the ends sit beside the original
  ends (the spec's build rule; the observed 0.1 × (2 + √5) slide isn't
  copied). Trio does both sides.
## Curve Boolean (CURVE-BOOLEAN v1, CB-xx, 2026-11-17)

Built as written for CB-10..19 (the six acceptance cases pass). Provisional:

- **CB-Q1** Open curves, Close / Trim Open Curves, Self Intersection and the
  Constraint Target / Offset aren't built; only closed curves take part.
- **CB-Q2** Bezier and B-Spline curves are cut as their control polygons
  (straight segments) and the results are polylines.
- **Driver Mesh** (Driver Curve = Driver Mesh Item, Include Children) isn't
  built: the drivers are the mesh's own unselected closed curves (with none,
  the other selected curves, used up as CB-18 says).
- Edges lying along each other aren't split specially; points left in the
  middle of a straight side are dropped from Union/Intersect/Subtract
  results.
- Command name `curve.boolean` (Edit tab, Curve Boolean...).

## 3D painting stage 1 (PNT-01..39, PNT-300..309, 2026-11-17)

Built from the coordinator's summary of the spec (the spec file wasn't in
this repo). Provisional readings:

- **PNT-Q01** Command names are Operandi's own (`operandi.image.*`,
  `operandi.paint.*`): the reference name map has no painting commands.
- **PNT-Q02** New Image's default name is "Image" ("Image (2)" …); a
  layer from Add … Texture is named after its image.
- **PNT-Q03** Add Mask Texture with no layer selected is refused ("Select
  the layer to mask first"). Add Color/Displacement with no Material Group
  goes where Add Layer puts a layer (above the Base Material).
- **PNT-Q04** Flatten Layers keeps the flattened layers but turns them off
  (so the look doesn't change), includes hidden selected layers, and makes
  an RGBA image at the deepest source depth.
- **PNT-Q05** Bake UV Border Size starts at 8 px.
- **PNT-Q06** Preferences > Images & Painting isn't drawn yet; Auto Create
  Textures, Bake UV Border Size and "Also save changed images" are
  commands (`operandi.paint.autoCreate`, `.uvBorder`, `.alsoSaveImages`),
  not saved between sessions. "Also save changed images" is a File menu
  tick, not a checkbox in the save panel.
- **PNT-Q07** Only RGB and Grayscale Photoshop files are read (CMYK, Lab,
  Indexed are refused).
- **PNT-Q08** A rebuilt Composite uses the layers' blend modes where the
  shader tree has the same mode (Normal for the others) and ignores group
  opacity and blend.
- **PNT-Q09** The Images list marks Photoshop images with a text glyph,
  not a generated layer-stack icon (needs an icon and Jason's approval).
  The paint target's paintbrush reuses the generator's vertex-map paint
  icon.
- **PNT-Q10** The viewport shows a Photoshop image's Composite on every
  Image Map using it, whichever PSD Layer the map picks.
- **PNT-Q11** Auto Create Textures on: painting with no texture asks "No
  texture selected. Add a new texture?" (Add makes a Color texture with
  New Image's last values); off: the refusal only.
- **PNT-Q12** New images have no file until saved; Save All asks for a
  file for each new image in turn. Auto-save writes changed images beside
  its backup as `<backup> <image>.<ext>`.

## 3D painting stage 2: brush engine (PNT-40..89, 2026-11-18)

Built from the coordinator's copy of the stage 2 spec. Provisional
readings (numbering continues the spec's PNT-Q list where it named one):

- **PNT-Q06** Stroke undo label "<Tool> Stroke" ("Airbrush Stroke").
- **PNT-Q10** Sculpt and paint share one tip implementation and one
  spacing routine (brush_engine.rs), but not one set of values: sculpt
  keeps a tip per brush (changing that would change sculpt results, which
  the regression gate forbids), and the three paint tools share one paint
  tip. Changing Size while sculpting doesn't change the paint tip.
- **PNT-Q11** Symmetry: the mirror dab is the stroke's surface point
  mirrored through the mesh's symmetry plane, projected to the screen,
  with the same screen radius.
- **PNT-Q12** Density: dab strength = tip weight × Density × pressure;
  Airbrush accumulates m + (1 − m) × dab, Paintbrush and Eraser keep
  max(m, dab); the image shows mask × Opacity over the pixels at the press.
- **PNT-Q13** Attenuation: linear, dab k of N gets 1 − k / N (dab N and
  later lay nothing).
- **PNT-Q14** BG Color starts black.
- **PNT-Q15** Ctrl+Shift+click colour picking isn't built yet; FG/BG
  Color rows use the colour button.
- **PNT-Q16** Bias is the sculpt tips' Schlick bias.
- **PNT-Q17** Custom tip profile: a cubic Bézier from the centre (1) to
  the rim (0), handles set by In / Out Weight (length) and Slope (rise).
  Paint's starting shape is Smooth (sculpt's stays Fat).
- **PNT-Q18** Maximum Brush Size is 500 px, a constant (no preference page
  yet); right-drag and the Size row stop there.
- **PNT-Q19** Live display re-sends the whole image to the GPU at most
  about 30 times a second during a stroke, not only the changed tiles
  (the stroke tracks the changed rectangle for that later).
  *Closed 2026-11-27 (painting speed pass):* only changed 64 × 64 tiles go
  to the card, every frame, in the 3D views, the UV view, the Image Viewer
  and the Images list; undo and redo write back only the stroke's tiles.
- **PNT-Q20** Only the paint target's mesh is painted, and only it hides
  texels (other meshes in front don't block the paint); every polygon of
  the mesh takes paint, not only those the target's material group covers.
- **PNT-Q21** The Default Brush preference isn't built: picking a paint
  tool keeps the current tip (Smooth to start).
- **PNT-Q22** The Paint tab has no tool-choice (flyout) buttons yet: each
  later tool is its own greyed button. The Current Image row opens the
  Images window, which holds the Texture picker. The Paint tab joins the
  tab strip once opened (Texture > Paint Tools > Paint Tab, or a paint tool
  turned on), like UV and Workbench, rather than as a Sculpt/Paint sub-tab.
- **PNT-Q23** Painting a Photoshop layer shows the layer itself in the
  views while the stroke goes on; the Composite is rebuilt on release.
- **PNT-Q24** Tool Properties for paint tools are drawn by the painting
  module (plain rows running `operandi.paint.set`), not the shared
  ToolFields lists, so the field-list tests don't cover them yet.

## 3D painting stage 3: more paint tools (PNT-90..129, 2026-11-18)

Provisional readings (the spec's own PNT-Q20..Q27 numbers clash with stage
2's list, so these continue as PNT-Q25+ where noted):

- **Smudge** carries the colour one dab step back along the drag into each
  texel, mixed by tip weight × Density × pressure × Opacity (no separate
  pickup buffer; the image's own pixels are the "finger").
- **Blur / Sharpen** (spec PNT-Q20): Gaussian of radius 2 texels × Density
  (at least 0.5), mixed by tip weight × Opacity; Sharpen moves away from the
  same average (unsharp mask).
- **Clone** (spec PNT-Q21, 22): the offset is kept until a new source is
  set; only the screen-matched copy is built (Use View Projection shown
  greyed). The source is sampled from the image as it was at the stroke's
  start. Ctrl+click (Cmd on macOS keeps its menu otherwise; with Clone Cmd
  isn't blocked).
- **Line** (spec PNT-Q23, 24): outlines stroked with the tip, Shape starts
  Line; pressure, symmetry don't apply to shapes.
- **Fill** (spec PNT-Q25): the whole image within tolerance, per RGBA
  channel; Opacity × Density × FG Alpha. Clicking in the UV Editor isn't
  built (3D view only).
- **Gradients** (spec PNT-Q26): the ends are the pixels under the press and
  release; Radial's radius is their UV distance. Alt+click on the Linear
  Gradient button for Radial isn't built (separate buttons instead).
- **Tool-choice buttons** (PNT-93, 111): not built; each tool has its own
  button.
- **PNT-Q31** Use Falloff with Fill and the gradients weighs only pixels
  the view reaches (others aren't changed).
- **Lasso** (spec PNT-Q27): a falloff of the painting tools only, not yet
  on Operandi's falloff stack: Use Falloff on a paint tool applies it (mixed
  with the stack's falloff by its Mix Mode). It's held in screen space, so
  moving the view moves its volume. Handles to adjust it aren't built:
  drawing again replaces it; Clear Lasso removes it. Use World Transforms is
  stored (it only matters to mesh-point weights, `Lasso::point_weights`).

## 3D painting stage 4: tips, Tablet Nozzle, brush presets (PNT-130..169, 2026-11-18)

- **PNT-Q28** Procedural tip: the Shader Tree's Noise / Cellular / Dots
  pattern (their starting settings) at the texel's UV × 8 / Scale, Bias and
  Gain as the two-zone curves, times the Smooth tip's round profile;
  Amplitude 0 % gives the plain profile. W uses a fixed depth (no per-dab
  W yet).
- **PNT-Q29** Keep Aspect: the longer side of the picture spans the dab.
- **PNT-Q30** Speed: half strength (or size) at 1000 screen points a second.
- **PNT-Q31** Rotation starts Align.
- **PNT-Q32** Jitter 100 % = up to ± the full value: Spacing ± one gap,
  Position up to one tip radius (uniform over the disc), Size ± 100 %,
  Rotation ± 180°, Strength up to − 100 %. Pressure Sensitivity: Low p²,
  Medium p, High √p, on top of the pen pressure curve preference.
- **PNT-Q33** Sphere tip: FG shaded by the ball's height (Height Shading),
  Flatness lifting it toward flat, a fixed highlight up-left (Specular);
  painted as colour, so it suits colour and bump images alike.
- **PNT-Q34** Roller: the picture's U runs along the stroke by the distance
  travelled (in tip radii), turned with the stroke when the nozzle aligns.
- **PNT-Q35** Procedural / Sphere share no tool-choice button: separate
  buttons, as in stage 3.
- **PNT-Q36** Text tip fonts: Operandi's own (Ubuntu Light, Hack), not the
  installed system fonts; Bold and Italics are always faked.
- **PNT-Q37** Brush presets are their own `.opbrush` JSON files in
  Presets/Brushes, applied from Texture > Paint Tools > Brush Presets, not
  yet Preset Browser items or the tool-preset recipe format.
- **PNT-Q38** Sculpt with the new tips, the nozzle and brush presets
  (PNT-151, 241, 246, 247) isn't built: painting builds show the Sculpt
  tab's buttons greyed; sculpt brushes behave exactly as before.
- **PNT-Q39** Without the Nozzle button, dabs aren't rotated (stage 2's
  look); Stamp and Text take the dragged angle either way.

## 3D painting stage 5: inks and Curve Constraint (PNT-170..200, 2026-11-18)

- **PNT-Q40** (from the "painting does nothing" fix) A press paints the
  textured mesh under the pointer even when it isn't selected, and with no
  Image Map layer selected the top Image Map layer with an image is the
  target. A curve or untextured mesh in front doesn't take the press.
- **PNT-Q41** The ink stack is shared by the paint tools that take inks
  (Airbrush, Paintbrush, Eraser, Clone, Smudge, Blur, Sharp, Line), like the
  tip, not kept per tool. Fill and the gradients ignore it. On Eraser,
  Clone, Smudge, Blur and Sharp an ink only changes strength, not colour.
  One button per ink (no tool-choice flyouts yet).
- **PNT-Q42** Image Ink's Fit View stretches the picture over the whole
  view (width and height); Auto Scale keeps its size on the model as the
  view zooms in or out (scale × the view distance when shown ÷ now).
  Soft Border fades only the picture's edge with Repeat off.
- **PNT-Q43** Use Color as Mask: the picture's brightness is a stencil
  (white lets the tool's own colour through, black holds it back). UV
  Mask: its brightness at the texel's UV multiplies the paint, blurred
  over Mask Blur Radius pixels (up to 8), Invert Mask flips it.
- **PNT-Q44** E/R turn the widget 5° (E clockwise), D/F size it by 5 %.
  They clash with the global Rotate (E), Scale (R), Subdivide (D) and Flip
  (F) and win only while the widget shows with an ink-taking tool on. The
  rotate handle turns half a degree per point dragged left/right.
- **PNT-Q45** Projection Ink's camera is a selected camera, else the render
  camera. Show Image draws the camera's background at Image Distance as a
  flat picture (no perspective correction across it). Exposure is 2^EV.
  Stamp fills the selected polygons of the painted mesh in Polygon mode,
  else every visible texel.
- **PNT-Q46** Parametric Ink's Slope and Incidence Angle use the flat
  polygon normal (no smoothing); Displacement and Tangent Pressure are
  greyed (no displaced surface; the pen reports no barrel pressure).
  In/Out trim the 0..1 parameter range before the shape curve.
- **PNT-Q47** Random Ink: Hue 100 % = ± half a turn round the colour
  wheel; Saturation and Brightness 100 % = ± 100 % of the value; one draw
  per dab (the mirror dab shares it).
- **PNT-Q48** Curve Constraint: every visible, unselected mesh's curves
  (polylines and smooth curves, drawn as sampled) are background curves.
  With none, the stroke paints freely and says so. Background 2D snaps
  each pointer position to the nearest on-screen point of the nearest
  curve; Background 3D snaps the surface point to the nearest curve point
  in space and paints only surface within the tip's radius of it.
- **PNT-Q49** Inks on sculpt brushes (PNT-243) stay greyed ("Inks work
  with the paint tools only").

## 3D painting stage 6: layout, toolbox set, menus, preferences, UV painting, polish (PNT-210..239, 2026-11-18)

Settled by this stage: PNT-Q06 (stage 1: the page is drawn now, still not
saved), PNT-Q15 (colour pick built), PNT-Q18 (Maximum Brush Size is a
preference), PNT-Q21 (Default Brush built), PNT-Q22 / Q35 (flyouts built),
stage 1's PNT-Q10 (the viewport shows a picked PSD layer).

- **PNT-Q50** The brush preset strip is drawn over the bottom 64 points of
  the 3D view (layouts can't put a strip panel in the view column yet).
  A thumbnail is the tip's falloff as a soft disc with the tip kind's
  initial and the preset's name, not a painted sample.
- **PNT-Q51** The Sculpt/Paint set replaces the toolbox's tabs while the
  Paint layout shows (Sculpt Tools, Paint Tools, Vertex Map Tools,
  Utilities; Hair and Particle Tools left out). Vertex Map Tools repeats
  the Sculpt tab's vertex map section. Other layouts keep the usual tabs.
- **PNT-Q52** Utilities: Relax Mesh runs `sculpt.relaxMesh`; Geometry to
  Brush, Copy to Morph, Convert to Multiresolution and Background to
  Multiresolution are greyed ("Not in Operandi's sculpting yet"), as are
  Add Fur Texture and Convert to Vector Displacement.
- **PNT-Q53** The Image Viewer for painted images is a window of its own
  (not the Render window), showing the image's live pixels and, for a
  Photoshop image, a PSD Layer picker.
- **PNT-Q54** Images & Painting / Default Tools aren't saved between
  sessions yet. Enable Image Antialiasing by Default starts on and sets
  Antialiasing on Add Texture's new layer (stored; Cycles filters by
  Filtering alone). Default Foreground Color sets every paint tool's FG
  when changed. Default Brush is picked when a paint tool turns on with
  none on; Last Selected keeps the tip. Always Display Images as Icons
  shows the Images window as a thumbnail grid.
- **PNT-Q55** Ctrl+Shift+click picks the painted image's colour under
  the pointer (unlit), not the shaded pixel on screen.
- **PNT-Q56** UV view painting: the image shows behind the UV map only
  while a paint tool is on; while one is on, the UV view's selection and
  UV tools don't take left drags (Alt still navigates). Symmetry, the
  Curve Constraint and Projection Ink have no surface there and do
  nothing.
- **PNT-Q57** The paint Lasso is not put on the falloff stack (the stack's
  Lasso falloff stamps one weight per mesh point, too coarse for pixels);
  it stays painting's own, with a move handle (centre square) and a size
  handle (corner circle) usable with any paint tool on. With Use World
  Transforms on it stays on the model through the view it was drawn in;
  once the view moves its outline and handles hide and a note says it's
  there.
- **PNT-Q58** Only changed tiles going to the GPU (PNT-51) isn't built:
  the whole image goes about 30 times a second (as PNT-Q19).
  *Built 2026-11-18:* in the 3D views a stroke writes only its changed
  rectangle (and the mip pixels over it) into the texture, every frame; a
  UV-view stroke still sends whole pictures ~30 a second, and the Images
  viewer window updates at the release.
  *Closed 2026-11-27:* the UV view's and viewer's textures take only the
  changed tiles too (see PNT-Q19).
- **PNT-Q59** Tool-choice flyouts: Fill / Linear / Radial Gradient, Blur
  / Sharp, Procedural / Sphere, and one Inks flyout (its items add or
  remove that ink). Line, Smudge and Lasso stand alone. Hold or
  right-click opens a flyout; it keeps its last pick for the session.
  Alt+click on the face showing Linear Gradient turns on Radial.
- **PNT-Q60** The viewport shows a Photoshop image's picked layer when an
  Image Map using the image picks one (the first such map decides for
  every map of that image).
- **PNT-Q61** Starter brushes with pictures (PNT-245) aren't built.
- **PNT-Q62** Sub-D (Tab) meshes are painted on the smooth surface the
  view draws (the subdivided surface at the item's level, with its
  interpolated UVs), so paint lands under the brush. With Use Falloff on,
  the falloff's weights belong to the cage points, so the cage is painted
  instead.
## Spec v8 checks (2026-11-17)

- **GO-30..35 Transfer Vertex Map (fixed to match).** Type now lists the reference's nine in order (Position, Weight, Subdivision Weight, UV, Relative Morph, Absolute Morph, RGB, RGBA, Vertex Normal), so the op's saved `type` index matches the reference; Subdivision Weight, Absolute Morph and Vertex Normal are refused (no such maps in Operandi). New Sampling Space (Local ignores both items' placements, World uses them) and Sampling Method (Raycast along the target point's normal, a miss leaves the point unset; Distance takes the nearest spot, past the edge the edge's value). Values interpolate across the source polygon. **GO-Q1 (provisional):** the starting Space and Method aren't recorded; Operandi starts World and Distance (what it did before). Transfer ops saved before this change with type 1..4 read under the new order.
- **SL-64 Conditional Loop (fixed to match).** Row, closed ring, Max Loop 1 (nothing added) and Stop at Selection (stops on reaching the other selected edge, which stays) already matched. Sharp Angles stopped an octagonal ring after one edge: the sharp turn is now over 60° (was 45°), so 45° ring corners carry on and a 90° fold stops (provisional, SL-Q4).
## Spec v9 (final parity specs, 2026-11-17)

- **TC-33 Axis Rotate (built).** Picking it arms it: no ring until a left click in the view; the click is the rotation centre (Automatic centre layer) and the ring is the world axis the view looks along (the work plane's normal). Tool Properties: Angle, Apply, and a note pointing at Snap Angle (15°, Preferences ▸ Handles; Ctrl+drag snaps). Item mode keeps the user's centre (items don't take an Automatic centre yet). TC-Q7 (other views) as provisional.
- **DP-46 Soft Drag Transparent (already built).** Off: only points facing the view; on: hidden and back-facing points under the circle too (the Screen falloff's Transparent check in Tool Properties). DP-Q7 open.
- **TC-46 Topology Pen (built).** Moves never conform, even with Constrain to Background on; only new points land on the surface. TC-42 shortcuts built: left-drag Move, Shift+left-drag Duplicate (edge → strip), Shift+middle-click Add Loop (an edge loop across the clicked edge, at its middle), Ctrl+middle-click Remove (the element under the pointer; border edges refused). Not built yet: right-click Move Edge Loop, middle-click Split, Shift+right Duplicate Loop, Ctrl+left Slide (Ctrl+left keeps Element Move's axis lock), the Smoothing shortcuts.
- **TC-22 Tack (built).** Copy Geometry (and Shift+left-click) tacks a copy and leaves the original; Make Bridge onto another mesh does nothing at all (status says so); no Mode drop-down.
- **TC-53 Retopo Edge Lock / Flow (built).** Edit tab ▸ Commands: the selected polygons (curves) join the RetopoEdgeLock / RetopoFlow selection sets; other sets stay.
- **TC-54 Dicer placement (built).** Edit tab's Axis Slice flyout holds Polygon Slice, Polygon Axis Slice (its face), Pen Slice, Primitive Slice and Dicer. Julienne is gone, button and command (`operandi.julienne`, `Command::Julienne`): EDIT.md v0 had specced it as its own closed-slice tool, but TC-54 says Julienne is Axis Slice (Jason, 2026-11-17: remove it).

## Nits batch 4 (branch `nits-batch-4`, 2026-11-17)

- **Q-DC-04 Move arrows on drawn primitives (N21).** Spec:
  drag-creation-2026-11-06 (no rule for positioning). Start: a Sphere or
  Cylinder drawn by a drag. Jason asked for move arrows at the centre.
  *Provisional:* once drawn, three axis arrows at the shape's centre move
  it along X/Y/Z (as the Cube's arrows already do); the radius squares
  still shape it. Unclear: the reference's handle layout for the round
  primitives, and for Cone/Torus/Capsule/Ellipsoid (not changed).
- **N25 Edge Extend first click.** Spec: tool-click-start CS-14 ("Others:
  the click just shows the handles"). Jason (2026-11-17): the click makes
  the extension at zero offset, so the next tool (Scale) works on the new
  edges at once. *Built:* the click builds the rows on the source edges
  (zero-area polygons, allowed as degenerate until dragged open).
- **N27 Handle side with Symmetry.** Jason (2026-11-17): handles sat
  halfway between the two halves. *Built:* every tool's handle sits at the
  centre of the selection on the working side: the side the active view
  looks at (its orbit target, else its eye) when the selection has
  something there, else the first-selected element's side (the selection's
  order alone made the handle jump after lassos and tool results). Edge Extend's Rotate and Scale
  then run per side (two passes): each half about its own centre, the far
  half mirrored. A strip that crosses the plane is split where it leaves
  the plane, as the other two-pass tools do.

## Behaviour-check fixes (branch `check-fixes-1118`, 2026-11-18)

- **Selection echo (MCP).** Each mode keeps its own selection list. The
  bridge's echo now gives every mode's list (it showed only the current
  mode's), so scripts and the oracle checks see Make Polygon's new
  polygon, and Edge Subdivide's and Edge Bevel's new points, as the specs
  record them.
- **SYM-Q-ORDER Select Symmetrical's added points (provisional).** Spec:
  symmetry-2026-11-01 SYM-B2-01. Start: F1, Symmetry X, points picked by
  script. *Built:* the picks stay in pick order and the missing
  counterparts follow in descending index, which fits all six cases
  (9, 6 → 9, 6, 8, 5). Unclear: whether descending index is the rule
  beyond these cases, and the order for edges and polygons (one addition
  measured; they still walk back from the latest pick).
- **SYM-SEL-07 script picks.** The bridge's `select` no longer adds the
  mirror with Symmetry on; pointer picks still do (SYM-B2-10).
- **SEL-B2-04 rectangle order.** Built as measured: line by line from the
  first pick, each line running across the later of the first pick's two
  sides into the rectangle (the SEL-B2-03 "later side edge" rule). Only
  Grid4 is measured; on other topology it is a reading of the same rule.
- **MP06 one-point polygon (provisional).** Spec: make-split-2026-11-05
  rule 2. *Built:* Make Polygon (Auto) from one point makes a polygon of
  that point, stored as an open straight line of one point: no spans, no
  area, no edges; surface tools skip it as they skip lines. It survives
  undo, save/reopen, every export, subdivision and every command (tests
  `one_point_polygon`). Unclear: whether the reference draws it (Operandi
  draws only the point), and what tools such as Extrude do with it.
- **CMD-Q-HOLE Merge with holes. Decided (Jason, 2026-11-29): no keyhole
  polygons, a deliberate difference from the reference.** Spec:
  mesh-commands-2026-11-02 CMD-P-05. The reference merges a ring into one
  keyhole polygon (the outer border, then the hole, joined by a doubled
  bridge whose two points repeat). Operandi has no keyhole polygons, as a
  former developer of the reference suggested on the forum: every tool
  would otherwise have to allow for them. *Built:* a region with holes is
  cut along two interior edge paths per hole (the second starting as far
  round the hole as one reaches, through interior points only) into
  ordinary polygons, the way Path Slice (PS-13) and Drill already split
  holes, so a ring merges into two polygons and each extra hole adds one.
  A region whose holes can't be cut that way is refused. Oracle replay
  pins CMD-O-merge-ring-with-hole as a known departure (16/2 instead of
  16/1).
- **M17-Q04 reversed for plain Bevel (needs Jason's OK).** Spec:
  polygon-bevel-2026-11-02 PB-C-01/04. Jason chose earlier to refuse
  insets past the centre; this batch's brief asked for the reference's
  result. *Built:* plain Bevel (and its drag) no longer refuses or clamps:
  a zero-size cap is an admitted degenerate face, an inverted or
  self-crossing cap or wall is kept as asked and drawn with a simple fan.
  Twist Bevel still refuses a fold. Commit "Fix 3b" alone holds the change,
  so it can be reverted on its own.

## Behaviour-check fixes — 2026-11-18 (branch check-fixes-1118b)

The behaviour check on main ce1290f5, replayed in
`crates/operandi-mcp/tests/oracle_replay.rs` (now drives every
extrude, smooth-shift-thicken, split, quadruple and flip case).
- **VE04 / VE08 lone corner (provisional).** Spec: extrude-2026-11-05
  (Q-EX-03's vertex part is open). *Built:* Vertex Extrude on a point with
  one polygon cuts the corner off (two points replace it), raises nothing
  and leaves it unselected, as measured. Edge and Vertex Extrude with
  nothing selected now turn on and act on everything (EE07, VE08); they
  start with a Width from the mesh's shortest edge.
- **Not changed, the oracle conflicts with an earlier decision:**
  EE04/EE07 border edges (Q-EX-03 decided: proper ridge); SP04/SP10/SP13
  (Q-MS-03 decided: cut each consecutive pair); QD09 and QD18 (Q-QD-01
  decided: never join points of one row; QD09's triangle 2,3,4 has zero
  area); SS06/TH10 Scale centre (**Q-SS-04 DECIDED** (Jason 11-18: scale
  follows the selected Action Center; intentional difference from the
  reference, SS06/TH10 known differences). No action centre, Selection,
  Selection Center Auto Axis and Automatic: the shifted selection's box
  middle; Selection Border: its border points' average; Origin: the
  item's origin; Element/Screen: the picked point; Local: each piece's
  own middle. With Symmetry a point centre is mirrored for the other
  side's points);
  EBC-O-E3-06-one-chamfer and PE-O-E5-moved-item (ORQ-01 decided: no
  duplicate or zero-area faces; E5's result holds two face pairs that are
  each other reversed); PE-O-E1-nonplanar-shiftX (its result puts three
  polygons on edge 0-1, which the mesh rules refuse; ORQ-02).
- **Not changed, the spec doesn't pin it:** NPR-O-TUB-05 By Length (NPR-Q08:
  the reference's length estimate is unknown; even arc length is within
  5 mm); SS10/TH12 selection after with nothing selected (Q-SS-10).
- **Already passing here:** TH11 (needed `thicken` on the bridge's
  `smooth_shift` params, added with `sharp`, `angle_weight`,
  `both_sides`), MP19, FL07, QD16.
- **New-point UVs at seams (SQ-UV-01; UVN-T-01, T-04, T-06), provisional.**
  Spec: new-point-uvs-2026-11-02. The seam cases of Edge Bevel, Vertex
  Bevel and Grow Quads now match
  (`crates/operandi-core/tests/new_point_uvs_measured.rs`). *Built:* Edge
  Bevel's strip takes its F2 side's frame on every corner (the polygon
  where the selected edge runs from its higher to its lower point; the
  measured "right neighbour" in both UVN-B2-02 layouts), carried across the
  edge from the other side by the shift/turn that lines the edge's UVs up.
  An end polygon's point slid along an edge from the removed point keeps the
  interpolated UV only when every polygon on that edge carries the point's
  continuous UV, otherwise it takes that continuous UV; Vertex Bevel's cap
  (Round Level 0) needs only one such polygon on the cut's edge, and one
  choice serves every UV map. Grow Quads' border corners take their points'
  stored continuous UVs. *Open:* Operandi meshes (and LXO import) keep only
  corner UVs, so "continuous" there is the point's UV in its
  lowest-numbered polygon, and Grow Quads keeps the border polygon's UV;
  the frame choice for other corner orders (UVN-B2-02's open part);
  Vertex Bevel Round Level 1+, Edge Chamfer seams and anything at a fold
  (polygons not in one plane, e.g. a cube's edge, where one frame would put
  UVs off the island) keep the per-polygon rule.

## Behaviour-check fixes 2026-11-18c (branch `check-fixes-1118c`)

- **AC-Q20 Selection's box space, provisional.** Check case
  AC-rotate-Selection (action-center-2026-11-18, not in this repo; behaviour
  from the coordinator's brief). Start: two islands in an item moved and
  turned 30° about Y; Action Center Selection; Rotate. Selection and
  Selection Center Auto Axis now centre on the middle of the selection's
  bounding box, not the average of its points (this replaces an earlier
  unique-vertex average).
  *Provisional:* the box is taken in the item's own space and its middle
  placed in the world, so it turns with the item; several meshes at once
  use a world box. With Symmetry on, the picked side's box. Automatic and
  None are unchanged (Automatic: world box; None: average). Unclear: which
  space the reference's box is in.
- **AC-Q21 Local's centre and axes, provisional.** Check cases
  AC-scale-Local and AC-rotate-Local (same source). Start: the same two
  islands, Action Center Local, Scale or Rotate. Each connected piece now
  turns and scales about the middle of its own item-space box (as AC-Q20)
  and with its own axes: D18-A's frame from its polygons' averaged normal
  (the selected polygons, or those around the selected edges or points, or
  every polygon with nothing selected). Like Selection Center Auto Axis,
  this overrides the chosen axes; a piece with no polygon, or whose normals
  cancel, keeps them. With Symmetry on, a point brought over from the other
  side uses its piece's mirror image. Unclear: whether the reference's
  piece axes follow D18-A's X/Z choice, and box vs average for the piece
  centre (equal in every measured case).
- **MOQ-30 Merge Meshes' Use World Transforms, provisional.** Check cases
  MOP-MM-M03_useWorld0 and MOP-MM-M04_both0
  (`specifications/checks-ac-meshops-2026-11-18`). Start: target T (empty,
  at (0, 2, 0)) and source S1 (unit cube at (3, 0, 0)), a Merge Meshes op
  on T. The cases place M03 like the default (by the source's world
  transform) and M04 like Source World Transform off (the source's own
  points), so the switch (`useWorldXfrm`, default on, a row under Source
  World Transform) is stored and saved but changes nothing here; placement
  follows Source World Transform alone. (Batch 3 first read it as
  ignoring the item transforms; the exact cases replaced that reading on
  2026-11-18.) Unclear: what the switch does change in the reference,
  perhaps falloff sampling as FAL-B2-07's Use World Transforms.
- **MOQ-31 Grouped Bevel op on regions it can't group (GitHub #25, #29).**
  A Polygon Bevel op with Group Polygons on whose selection (from
  selection ops) has islands touching only at a corner, a whole closed
  part, or a pinched outline used to fail and pass its input through.
  It now bevels each edge-connected region as a group, and a region it
  still can't group polygon by polygon [provisional]. Corner-touching
  islands are answered (PB-CT-01..06, 2026-12-05): never grouped, never
  refused; each bevels on its own, the shared corner point stays and
  each cap gets its own corner. The Polygon Bevel tool now does the same
  (it used to refuse them with Group Polygons on).
- **MOQ-32 Bridge op with no Selection, provisional.** TYPE-IDS "Bridge".
  A Bridge op whose Selection picks nothing in particular bridges the
  mesh's border edges, so two loose open pieces join. Unclear: what the
  reference bridges with no selection, and its Mode option order.
- **MOQ-33 Thicken op's type id, provisional.** The reference saves
  Thicken as `poly.smshift.item` named "Thicken"; Operandi gives it its own
  id `poly.thicken.item` (same values, Thicken on). LXO import should map
  the reference form to it.
- **MOQ-34 Set Polygon Type op on lines, provisional.** Lines in the op's
  selection are left as they are. Unclear: the reference's option list
  past Face (Operandi: Face, Subdivision, Catmull-Clark).
- **MOQ-35 Loop Slice op's Count and Position, provisional.** With Count
  above 1 the loops are spaced evenly and Position is set aside (as the
  tool's Count field does). No Selection cuts every ring. Unclear: how the
  reference places several loops from its one `pos` channel.
- **MOQ-36 Edge Slide op picks edges, provisional.** The reference's Sel is
  VRTX; Operandi's Edge Slide works on edges, so the op picks edges.
  Unclear: what the reference slides from a point selection.
- **MOQ-37 Hard Edge op's Mode and Selection, provisional.** The op picks
  edges (reference Sel VRTX). Mode 0 Selection hardens the chosen edges,
  1 By Angle those sharper than Angle; the reference default "auto" reads
  as Selection. Hard Edge Convert uses default smoothing settings (an op
  can't read the scene's). Unclear: the reference's Mode options.
- **MOQ-38 Part Tag op's type id, provisional.** Not in TYPE-IDS.md;
  Operandi uses `pmodel.partTag.item` with one channel `partName`, after
  Material Tag. Needs the reference's id and channel name.
- **MOQ-39 Batch 2 selection ops, provisional.** Select Connected (whole
  parts the selection below touches), Select by Polygon Tag (Material or
  Part), Select Coplanar Polygons (grows across edges while within Angle
  of the polygon it grew from), Select by Hard Edges and Select Vertex
  Map Value (weight maps; a point with no value is 0). Type ids and
  channels are Operandi's own. Not built: Convert (selection ops already
  convert between polygons, edges and points), Select by Falloff and
  Conditional Loop (need specs). Select by Border is Select Border.
- **MOQ-40 Assign Selection Set stores polygons, provisional.** Reference
  Sel is VRTX; Operandi stores the chosen polygons as a polygon set.
- **MOQ-41 Curve Convert op converts in place, provisional.** TYPE-IDS
  "Curve Convert". The buttons make a new item; the op replaces the curves
  (new ones at the end of the list). "Curve to Bezier" = its defaults.
- **MOQ-42 Curve Winding Aligner Axis, provisional.** Only Automatic is
  built (CC-Q4); Axis is kept, not shown.
- **MOQ-43 Curve Fill op, provisional.** One flat polygon per closed curve
  (CC-10); Fill Steps, Edge Weight, UVs, curve range kept, not shown; no
  holes (CC-11). Most hidden reference channels aren't kept.
- **MOQ-44 Curve Boolean op driver, provisional.** Driver = unselected
  curves; no Selection = all cut each other. Close/Trim/Offset/Self
  Intersection kept, not built.
- **MOQ-45 Edges to Curves op lists, provisional.** Curve Type Polyline /
  Curve / Bezier, Mode Continuous / Separate, Delete Geometry removes the
  polygons the edges belong to; Bezier Tangent Weight kept, not shown.
- **MOQ-46 Curve Rebuild op, provisional.** Evenly spaced by length along
  the drawn shape; result a Curve (lines stay lines). Rebuild Spans
  built 2026-11-27 (MOQ-69).
- **MOQ-47 Radial Sweep op id, provisional.** `radial.sweep.item`, one op
  (reference: Sweep Effector + Helix). Unused Sweep Effector channels not
  kept. Mesh space.
- **MOQ-48 Curve Sweep op profile, provisional.** 8-sided round profile,
  diameter Size; End Caps None/Start/End/Both; curves stay. Preset shapes,
  start/end percent, normal finding and gradients not built or kept.
- **MOQ-49 Text op choice order, provisional.** Location Top/Middle/Bottom,
  Justification Left/Center/Right by position; Operandi's font default.
- **MOQ-50 Arc op channels, provisional.** From the help table, not
  confirmed; Arc tool defaults; Start/End give direction and plane only.
- **MOQ-51 Sweep Effector and Create Polygons ops not built.** A bare Sweep
  Effector needs a generator in its Tool Pipe (Curve Extrude and Radial
  Sweep already are generator + sweep); Create Polygons' Positions are a
  runtime list that isn't saved, so a stack can't hold them.
- **MOQ-52 Create UV Map op, provisional.** Projection Type by position
  in the tool's list; World Space kept, not built (mesh space).
- **MOQ-53 UV Relax op, provisional.** Mode/Boundary by position ("lscm"
  = Conformal); transform-handle channels kept, not built; unchosen
  polygons hidden from the relax.
- **MOQ-54 UV Unwrap and Relax op, provisional.** Unwrap step as the UV
  Unwrap op (MOQ-26), then Relax; Relax Mode default Adaptive.
- **MOQ-55 Convert UV to Mesh op, provisional.** Result is the layout
  alone (the command makes a new item).
- **MOQ-56 Create Vertex Map types, provisional.** Weight, UV, Morph, RGB,
  RGBA by position; blank name adds nothing.
- **MOQ-57 Set Weight blank map, provisional.** Blank Map Name = first
  weight map, else "Weight"; Map Type kept, not built.
- **MOQ-58 Flood Weight High/Low, provisional.** 100% / 0%.
- **MOQ-59 Set RGB, provisional.** Blank name = first colour map, else
  "Color"; RGB alpha 1; Force Discontinuous etc. kept, not built.
- **MOQ-60 Geodesic Weight, provisional.** Shortest edge-path distance
  from the op's chosen points (Input Array isn't saved); no Selection adds
  nothing; Triangulate and advanced kept, not built.
- **MOQ-61 Set Seam blank map, provisional.** "UV Seam" (UVS-P02).
- **MOQ-62 Set Vertex Normals channels, provisional.** Tolerance, Method,
  Angle, Power, Color Map Name kept, not built; Vertex Normal Options
  defaults. UV Transform (`uvtransform`) built 2026-11-27 (MOQ-69).
- **MOQ-63 Path slice ops' cutter, provisional.** Curve Slice, Pen Slice
  and Primitive Slice (Operandi ids `curve.slice.item`, `pen.slice.item`,
  `prim.slice.item`; the reference saves generator + `effector.cutter.item`
  pairs) cut in mesh space with the tools' engine. Operation lists the
  built cuts by position (Core, Tunnel, Stencil, Slice); Axis by position
  X, Y, Z, Custom, Action Axis; depth0/depth1/preview kept, not shown.
  Select Sliced Edges adds the new edges to the named edge set. Slice
  Effector alone (needs a generator) not built; Lace Geometry built
  2026-11-27 (MOQ-69).
- **MOQ-64 Curve/Pen Slice path, provisional.** Curve Index / Polyline
  Index count the mesh's own curve elements in order (no curve items
  yet); the curve isn't cut and stays; Action Axis = world Y; no curves =
  pass-through, an index past the last curve fails. Curve Slice samples
  Steps even steps by length over [Start+Slide, End+Slide]; Automatic
  keeps a step per Smoothing Angle turned. Alignment channels not kept.
- **MOQ-65 Primitive Slice shape, provisional.** Type = Rectangle,
  Circle, Ellipse (Preset not built, Content Preset channels not kept);
  the shape's axis is always the Axis X/Y/Z vector (default Z); Action
  Axis = that vector. Handles, Lazy Apply, Exponent, Extend Open Edge not
  kept.
- **MOQ-66 Tool pipe steps, provisional.** Symmetry (`symmetry.tool.item`)
  and Set Work Plane (`pmodel.workplane.item`) pass the mesh through and
  set state for every op above until replaced; an off step sets nothing.
  Symmetry adds the mirror partners (matched by position across the
  mesh-space axis = 0 plane, tolerance 1e-6 of the mesh size) of each
  op's resolved Selection; it doesn't mirror ops without a Selection or
  the moves of transform ops. Set Work Plane moves the new points of the
  Create primitives and curve shapes by Offset and Angle X, then Y, then
  Z (R = Rz·Ry·Rx).
- **MOQ-67 Falloff step, provisional.** `falloff.meshop.item` (Operandi's
  own id; TYPE-IDS has no stack falloff entry) keeps a copy of the active
  falloff layers, taken when added, as the primitive ops do (#15). Ops
  above that keep the point count have each moved point scaled by the
  weight at its old place (mesh space, clamped 0..1); ops that change the
  point count run unshaped with a note. Only positional falloffs (Linear,
  Radial, Cylinder, Noise); selection, element and vertex-map falloffs and
  per-op falloff override not built. An empty step clears the one below.
  2026-11-26 (Jason): one rule for the stack. The primitive ops (#15/#35)
  no longer keep their own falloff copy; they build with the Falloff
  step's falloff through their Falloff Scale/Offset/Twist rows (an old
  scene's copy is read and ignored). The step's falloff points are its
  view handles.
- **MOQ-68 Deformer steps, provisional.** (2026-12-11: the Selection
  input, Vortex, Weight Influence and the Bend/Twist rows below are
  replaced by DI-01..12; see "Deformer influence" at the end.) No deformer channels in
  TYPE-IDS, so ids (`deform.bend.item`, `deform.twist.item`), values and
  defaults are Operandi's own, in a "Deformers" Add folder. A deformer
  moves only points (Selection by points; none = all) by Strength, in mesh
  space; shaping comes from a Falloff step below (MOQ-67), not a falloff of
  its own. Bend uses the Bend tool's kernel (Center = its base; an Axis
  along the Spine leaves the points). Twist turns by Angle x clamp(distance
  along Axis / Length, 0, 1). Angle starts at 90°. Plan:
  /mnt/project-files/meshops-deformers-2026-11-26/DEFORMERS-PLAN.md.
  Batch 10: Transform Effector (`deform.transform.item`: scale, then
  turn X/Y/Z, then move, about Center; starts as no change), Rotate
  Effector (`deform.rotate.item`), Magnet (`deform.magnet.item`: Offset
  times (1 - (d/Radius)^2)^2).
  Batch 11: Weight Influence (`deform.weightInfluence.item`: Offset x
  map weight, unmapped points stay), Push Influence
  (`deform.pushInfluence.item`: along averaged polygon normals x Distance
  x optional map weight), Morph Influence (`deform.morphInfluence.item`:
  relative morph offsets x Strength). A missing map fails the step.
  Batch 12: Vortex (`deform.vortex.item`: turn Angle x (1-(d/Radius)^2)^2
  by distance from the line), Lattice (`deform.lattice.item`: Bernstein
  free-form deformation in the Min..Max box, Divisions 2-16 per axis,
  offsets set by dragging its control points in the view; outside points
  stay).
  Batch 13: Spline Deformer (`deform.spline.item`), Bezier Deformer
  (`deform.bezier.item`, Bezier curves only) and Curve Constraint
  (`deform.curveConstraint.item`, nearest spot, Radius 0 = all) read the
  mesh's own curves by index (no curve items yet); frames by parallel
  transport from the world axis least in line with the start; curve
  points never move; past the ends the mesh carries on straight.
  Batch 14: Wrap (`deform.wrap.item`): each point is bound to its nearest
  spot on the Target (polygon, triangle, two weights, offset in the
  triangle's frame), saved with the step (Jason 2026-11-26); Rebind is a
  Properties button that measures it again. A changed point count below
  or missing target polygons pass the mesh through and ask for Rebind.
  Scripts rebind with `deformer.rebind deformer:op:<item>:<op>`
  (Operandi's own name, 2026-11-27).
- **MOQ-69 Tidy batch ops, provisional.** Spec: Operandi-specs
  meshops-tidy-2026-11-27 (TB-xx). Built with the spec's suggested answers
  (Jason to confirm): TB-Q1 an edge's falloff weight at its midpoint;
  TB-Q2 one falloff per Select by Falloff (Operandi keeps a copy of the
  active falloff, as the Falloff step, in mesh space, no falloff item);
  TB-Q3 Distance spans = floor(L/D + 1e-6); TB-Q4 a closed curve's
  closing span splits like any other; TB-Q5 UV Transform matches split
  triangles by barycentric weights; TB-Q6 Lace Start/End trim properly,
  Start ≥ End adds nothing. Also Operandi's readings: Conditional Loop's
  "first point" is the lower point number, seeds of another kind convert
  to edges, a walk from inside stops at a border point, edges on the
  arriving edge's polygons are tried last; Rebuild Spans picks a span
  when a chosen edge joins two of its stored points, an axis cast looks
  the Flip way then the other, Broken Tangents on leaves a pushed knot's
  handles, Span Reduction / Falloff By Distance saved with no effect,
  choices stored by position, Alignment Mesh key `alignmentMesh`; UV
  Transform with Use Source Transform off ignores the item's own
  placement; Lace's Guide Mesh key `guide`, Custom Profile not built
  (note, circle), closed whole guides make an uncapped closed tube.
- **UVN-O-grow-quads-seam with corner UVs only, provisional.** Spec:
  new-point-uvs-2026-11-02 (UVN-T-06). Start: the seam grid, read as corner
  UVs only (how Operandi and imported meshes keep UVs); Grow Quads on edges
  13-14, 14-15. The two border corners now match: where the border polygon
  is an island moved by one constant shift from a lower-numbered polygon
  across a shared edge (polygon 8 vs 7 and 5, u+1), its border corners take
  its UV plus that shift. A stored point UV still wins. Unclear: seams that
  aren't a pure shift (scaled or turned islands) keep the border polygon's
  UV, and chains of shifted islands take one step only.
- **Edge Extrude at an interior end (UVN-O-edge-extrude-cont/-seam).**
  Spec: extrude-2026-11-05 (EE06's end rule), new-point-uvs-2026-11-02.
  Start: a 3×3 grid, Edge Extrude Width 0.2, Extrude 0.2 on the middle
  edge 5-9, whose ends each have two more polygons. Operandi kept the end
  point and closed the end with one quad through it (three corners on a
  line): 13 polygons against 15. Now the edge between those two polygons
  slides too, both drop the corner, and each gets its own end triangle, as
  EE06 does for a cube's one: 15 polygons, and the continuous case matches
  point for point. Seam case (2026-11-18, provisional): on a flat selected
  edge whose two polygons' UVs differ by one constant shift, both ridge
  quads take the higher-numbered polygon's island (the −X wall's outer
  corners u = x/3 + 1, the ridge about 1.667); floor points and end
  triangles keep their own side. -seam now matches too. Unclear: which
  island wins when the lower-numbered polygon is the shifted one, and at
  a fold.
- **Edge Chamfer interior ends (UVN-O-edge-chamfer-cont/-seam): known
  difference, ORQ-01.** The reference's 14 polygons are Operandi's 10 plus
  two coincident zero-area triangles at each end ([5,18,17] ×2, [9,16,19]
  ×2), which ORQ-01 (decided 2026-11-04) keeps refusing. Not changed.
- **FQ-Q01 Fill Quads shape (UVN-O-fill-quads-cont/-seam), provisional.**
  Spec: new-point-uvs-2026-11-02 UVN-T-07, plus Jason's measurements of
  2026-11-18 (Grid off, border selected counter-clockwise from the hole's
  lower-left corner): a 2×1 hole gets two squares split by the middle rung;
  a 3×1 hole a square at the start end, then a diagonal from the far end's
  start-side corner to the top of that rung (two 4-sided pieces with three
  corners on a line); a 2×2 hole fans both cuts from the middle of one
  side. Built: an 8-edge loop takes three border edges at a time from a
  start point `s`, walking the way the selection runs (cuts `s`–`s+3`,
  `s+3`–`s+6`, a fan from `s+3`); `s` makes the two cuts shortest in all,
  ties go to the shorter last cut, then to the first from the selection's
  start. That gives the 3×1 result and, on UVN-T-07's loop, the
  reference's fan from point 13 (fill-quads-cont now matches exactly).
  Other loops keep the ladder of rungs (a 2×1 hole's single rung is the
  middle one; 4×1 and longer holes stay squares). UVs on an 8-edge flat
  loop: a new polygon's first two corners (its border edge into the fan
  point) keep the UVs of the polygon across that edge; the others take
  their point's continuous UV, recovered across a seam island's constant
  shift on corner-only meshes. Held back: on fill-quads-seam the reference
  also moves the untouched polygon [2, 3, 8, 7]'s corner at point 8 across
  the seam (u 1 to 2); Operandi leaves existing polygons alone. Unclear:
  which side the 2×2 fan takes when the selection starts elsewhere or runs
  clockwise, how loops of 10+ edges are cut, and whether Symmetry should
  make a hole on the axis fill as mirror images.

## USD import U1/U2 (branch usd-import, 2026-11-18)

Spec: `docs/BEHAVIOR-USD-IMPORT.md` (Operandi's own format choice; Blender
5.2.2 exports are the test files). All provisional; each is what was built.

- **USD-IQ01** The `st` UV primvar becomes Operandi's primary map
  ("Texture", the one tools look for first); every other UV primvar keeps
  its name. Round trips with the exporter, which writes "Texture" as `st`.
- **USD-IQ02** Operandi's shading doesn't read stored normals, so authored
  normals are kept as a corner normal map named `normals`, and each
  polygon whose corner normals all agree is marked flat (others smooth).
  Subdivision meshes ignore authored normals (USD's rule).
- **USD-IQ03** A Z-up file is turned by seeing every transform through the
  turn (`turn · local · turn⁻¹`, points and normals turned too), so items
  get the rotations a Y-up file would give them; rotation orders follow
  the axes (Blender's XYZ arrives as XZY with the same angles). The
  alternative, a -90° X on every top item, was rejected as noise.
- **USD-IQ04** One top-level Xform with no transform of its own (Blender's
  and Operandi's `/root`) is dropped; its children are the top items.
- **USD-IQ05** An Xform whose Mesh children have no transform of their own
  (and nothing below them) is one mesh item named after the Xform, holding
  all of them; other Xforms are Group Locators. A Mesh with its own
  transform is its own item.
- **USD-IQ06** Operandi has no instance items, so native instances and
  PointInstancer instances arrive as copies sharing one mesh until edited
  (the report counts them). The dialog's Instances row is greyed at
  Copies with that reason.
- **USD-IQ07** A material named "Default" (how Operandi's exporter names
  untagged polygons) tags its polygons with the default material; its
  Material Group still comes in, for the "Default" tag.
- **USD-IQ08** Unauthored `subdivisionScheme` means Catmull-Clark (USD's
  fallback); `loop` is read as Catmull-Clark and `bilinear` as plain
  polygons, with a note. `interpolateBoundary` edgeAndCorner → Crease,
  edgeOnly and none → Smooth; `faceVaryingLinearInterpolation` all →
  Linear UVs, none → Smooth, boundaries → Crease Edges, the corners rules →
  Crease. Crease sharpness ÷ 10 is the edge weight (the exporter's 10 ×
  weight), capped at 1; corner sharpness has no Operandi equivalent and is
  reported.
- **USD-IQ09** A missing picture keeps its layer, pointing at the written
  path made absolute against its layer, with a one-pixel size until the
  file is found, so it shows the missing-file look (USD-T5).
- **USD-IQ10** Both networks go through Operandi's MaterialX reader. Before
  that, a surface shader's lobes switched off by a zero weight drop their
  connected inputs (Blender wires the base colour picture into
  `subsurface_color`), and `geometry_normal` / `geometry_tangent` inputs
  fed only by nodes that rebuild the geometric directions (`normal`,
  `tangent`, `normalize`, `rotate3d`...) are left unset, which is the same.
  A network the reader still refuses falls back to the other one, then to
  a plain tag; the report says which and why.
- **USD-IQ11** Pictures inside a .usdz are unpacked into the project's
  `sourceimages/<file name>/`, or `<file>_textures/` beside the file
  without a project.
- **USD-IQ12** Cameras, lights and the dome light (U3) and the graphs
  sidecar (U4) are counted in the report; their dialog rows are greyed
  with that reason until those stages.
- **USD-IQ13** Constant-interpolation colour primvars (one colour for the
  whole mesh, how many exporters write `displayColor`) are not made into
  colour maps; the report names them. Guide and proxy purpose meshes are
  left out and named; `resetXformStack` is read as an ordinary local
  transform, with a note.
  Provisional (2026-11-29, hydra-h4): a constant `displayColor` on
  polygons with no bound material now shades them, as Hydra draws it: a
  Material Group per colour, tag `displayColor_RRGGBB` (8-bit sRGB hex),
  base colour the linear value (Pixar's Kitchen Set came in grey). Bound
  polygons and Materials: None keep the old behaviour. A per-point or
  per-corner displayColor stays a colour map and doesn't tint unbound
  polygons yet.
- **USD-IQ14** (fixed in U6) Found while testing USD-T3: the exporter writes the
  imported roughness picture layer of a MaterialX material as a plain
  value ("Procedural or layered textures written as plain values"); base
  colour and normal pictures round-trip. Export-side, not changed here.
- **USD-IQ15** (U3) A camera or light looks down its local −Z in the file
  and in the scene, so its item takes `turn · local` (not seen through the
  turn on its own side) and its children `local · turn⁻¹`; the dome's
  picture keeps its local +Y pole (`turn · world` on its image layer's
  Texture Locator). Checked against Blender's render of USD-T1: the same
  framing pixel for pixel.
- **USD-IQ16** (U3) Light units, the export's read backwards (Blender's):
  a normalized light's power is π × intensity whatever its size, an
  unnormalized one's π × intensity × its own surface area (item scale not
  counted); × 2^exposure; colour temperature tints when enabled; a
  ShapingAPI cone under 90° makes a spot (cone = 2 × the half-angle,
  softness = Cycles' spot blend); DistantLight intensity × 4 is the
  Cycles sun strength, Spread Angle = 2 × angle. Mesh lights are left out.
  Only the first DomeLight is used; its colour tint is left out (noted).
  Fixed in the export at the same time: area lights were written as their
  radiance, too dim by their area; they are now radiance × area,
  normalized, which reads back the same.
- **USD-IQ17** (U3) USD camera lens and film values are tenths of a scene
  unit; Film Fit is Horizontal (the horizontal aperture spans the
  picture); a film not 16:9 turns on the camera's resolution override at
  the same width and the film's shape; USD's fallback clipping range
  (1 to 1,000,000) means Clipping stays off; an fStop turns depth of field
  on.

## 3D painting stage 7: sculpt extras (PNT-151, 241..247, 260..264, 2026-11-18)

- **PNT-Q63** Sculpt brushes keep their own tip choice and tip values
  (PNT-42/Q10); the Tablet Nozzle and the ink stack are one for paint and
  sculpt. Picking Smooth or Hard on the Sculpt tab takes the extra tip off.
- **PNT-Q64** A Texture/Stamp tip on a sculpt brush is signed around its
  Offset only with Use as Mask on (white pushes out, black in, the zero
  point not at all); otherwise its alpha is the weight. A colour (vector
  displacement) picture is read as brightness: moving points by its RGB
  vector isn't built.
- **PNT-Q65** Stamp and Text tips on sculpt brushes act as ordinary dab
  tips; the press-drag-release "stamp once" gesture is paint-only so far.
- **PNT-Q66** On sculpt brushes the nozzle's Rotation and speed aren't
  used (dabs don't turn; speed reads 0); strength (per-dab Offset Amount),
  size and position jitter are.
- **PNT-Q67** Random Ink on sculpt scales each dab's strength by its
  brightness; Hue and Saturation do nothing. Image Ink scales by the
  picture's brightness through the view; Parametric by its mask.
  Projection Ink is greyed ("Projection Ink works with the paint tools
  only").
- **PNT-Q68** The mask is one value per point per mesh, kept for the
  session (undoable, never saved). Mask brushes use the Vertex Map Tools'
  formulas on a hidden map the meshes lend for the stroke; Ctrl on Erase
  and Set Value does what it does on those tools. The red display is drawn
  over front-facing polygons without a hidden-surface test. The mask
  brushes wear the Vertex Map icons (no new artwork yet). With Sub-D the
  mask is on the cage points.
- **PNT-Q69** The starter brushes are built in, not preset files; a crumb
  brush's picture becomes a scene image named after the brush the first
  time it's applied. Dynamic Smooth only differs from Smooth with a pen.
- **PNT-Q70** Geometry to Brush relaxes the patch by neighbour averaging
  with its border held (Iterations passes, stopping early once settled),
  scales the largest offset to white (or full colour), and lays the
  picture out in the plane facing the Projection Axis. The picture is a
  new image "Brush from Geometry"; it becomes the sculpt Texture tip (and
  the paint tools' when one is on), Use as Mask on, Offset 50 %.
- **PNT-Q71** Copy to Morph stays greyed: Operandi has no morph maps.
- **PNT-Q72** Background Constraint on sculpt brushes is the app's
  Constrain to Background (on/off, target, offset, double-sided) with the
  vertex tools' search along the last view pressed in.
- **PNT-Q73** Clear Mask and Bake Falloff act on the active mesh.
- **PNT-Q74** (test drive 2026-11-26) Zoomed in on a small image the
  texels sit further apart on screen than the dabs (a couple of points),
  and Smudge changed nothing. Smudge now pulls colour only once the drag
  has gone one texel spacing (every dab when texels are dense, as
  before), and Smudge and Clone look up to 8 points (was 2) for the
  texel under a screen point. Provisional: the spec doesn't say how
  sampling works between texels.
- **USD-IQ18** (U4) A sidecar graph replaces a material only when its
  name is exactly the USD material's prim name (Blender writes both from
  the material's name; names Blender made safe for USD, with spaces or
  dots, don't match). It replaces the whole Material Group's contents
  (the MaterialX or Preview Surface layers and their Texture Locators)
  with one Node Material layer named "<material> Node Material". A graph
  Node Materials can't render is refused whole and the flattened material
  stays (reported).
- **USD-IQ19** (U5) Mesh Instances (`Item::instance_of`, native version
  51), built provisionally ahead of IT-PHY-04's Control+Shift drag: an
  instance shares its source's mesh (one copy-on-write mesh) and keeps
  its own transform, name, parent and visibility. After every recorded
  edit the scene re-shares them; an edit made on an instance reaches its
  source and the other instances; deleting the source leaves the
  instances as ordinary meshes. Item-list marking, making instances by
  hand and the Instance action are not built. The import makes the first
  item showing a prototype's mesh the source and the rest its instances
  (Instances option; Copies keeps separate items).
- **USD-IQ20** (U6) The export writes each Material Group's MaterialX
  network (Operandi's own .mtlx writer: open_pbr_surface and image nodes,
  nodedefs ND_<category>_<type>, extract/convert named after their input,
  normalmap as ND_normalmap_float) as Shader prims under the Material on
  `outputs:mtlx:surface`, beside the UsdPreviewSurface on
  `outputs:surface`; the base material (no group) is Preview Surface only.
  Creases are written on every mesh, not only Catmull-Clark ones (Blender
  writes and reads them on plain meshes). Mesh Instances are written as
  separate meshes (no USD instancing yet). USD-IQ14 is fixed: a data map
  read through one channel and blended by its own alpha is written as
  that channel.
- **USD-IQ21** (render-camera-picks, 2026-11-18, provisional) Which camera
  an imported USD scene renders through. Starting state: a stage with
  several cameras. Built: the `camera` relationship of the RenderSettings
  prim the stage's `renderSettingsPrimPath` metadata names, else of the
  first RenderSettings prim with one, becomes the render camera; with
  none, the render camera stays unchosen (the first camera renders).
  Blender 5.2.2's export of the chess set writes no RenderSettings and no
  camera metadata, so its active camera (Camera_002) can't be recovered
  and that scene renders through its first camera. Unclear: should an
  import pick a camera some other way (the last one, one named in
  customLayerData), or ask?
- **USD-IQ25** (usd-pointinstancer-export, 2026-11-19, provisional) When
  the export writes Mesh Instances as a UsdGeomPointInstancer
  (crates/operandi-usd/src/point_instancer.rs). Built: at least 16
  Mesh Instances of one source under one parent, each with no items
  below it, the source's materials and subdivision, and a positive
  scale, become one PointInstancer `<source>_instances` under that
  parent: positions, orientations (quath, plus quatf orientationsf for
  readers since OpenUSD 24.11), scales, ids 0..n, invisibleIds for eyes
  that are off, and one prototype, an instanceable reference to the
  source's `/root/_prototypes` meshes. customData `operandi:scatter` and
  `operandi:names` let the import bring the same items back under the
  parent, named, as Mesh Instances of the source. Fewer, or the ones
  that differ, stay instanceable Xforms. A 1,000-copy scatter: 63 KB
  .usdc and 0.017 s to import, against 116 KB and 0.097 s as Xforms
  (debug build). Lossy: positions are float (Xforms keep doubles),
  Euler angles and rotation order come back as an equivalent rotation,
  and other programs see points, not named prims. Unclear: is 16 the
  right threshold, should it be a preference, and should instances with
  children still scatter (their children as separate items)?
- **USD-IQ22** (usd-export-gaps, 2026-11-19, provisional) How the USD
  export writes mesh data USD has no Operandi equivalent for, and how the
  import reads it back. Built: weight maps as float primvars; typed maps
  as float/float2..4 primvars (6-number kinds as float with elementSize 6;
  rgb3/rgba4 as colours); colour maps as color4f primvars; the first
  colour map of a mesh as displayColor (+ displayOpacity when any alpha
  isn't 1). Point maps are `vertex`, corner maps `faceVarying`; a map
  that misses points or corners is indexed with unauthoredValuesIndex 0.
  Morph maps are UsdSkelBlendShape prims bound through UsdSkelBindingAPI
  (no Skeleton; Blender 5.2.2 reads them as shape keys). Parts and polygon
  sets are face GeomSubsets, point sets point GeomSubsets (families
  operandi:part / operandi:polygonSet / operandi:pointSet); edge sets go
  in the mesh's customData as point pairs (USD 0.26 also has edge
  subsets; unused). Each carries customData "operandi" (its Operandi name,
  map kind, level). Mesh Instances (supersedes USD-IQ20's "separate
  meshes"): each item of an instance group gets a child Xform, no
  transform, instanceable, referencing `/root/_prototypes/<source>` (a
  class); one that shades or subdivides differently from its source is a
  copy (reported). The import takes such a holder's meshes as the item's
  own, so instance_of comes back. Still not written, each reported:
  selection set groups, smoothing group names, Solid Sketch nodes, normal
  maps beyond the shading normals, kit items, locators with nothing
  below. Unclear: should typed vector maps be turned with the up axis on
  export too (they are on import), and should rgb3/rgba4 prefer
  displayColor over colour maps?
- **USD-IQ23** (usd-import-foreign, 2026-11-19, provisional) What the
  import makes of other programs' mesh data (no Operandi customData).
  Built: a float primvar per point (vertex/varying) becomes a weight map,
  per corner (faceVarying) a corner weight map; a uniform (per-polygon)
  primvar goes on each corner of its polygon. Ints and vectors become
  typed maps: 1 value weight1, 2 uv2, 3 by role (normal3f normal3,
  point3f absolute_position3, vector3f or no role vector3, ints rgb3
  unturned), 4 rgba4; ints are stored as floats. Colours stay colour
  maps. A float2 with no texCoord role is a UV map only when named like
  one (st, st0, st_*, uv*, UV*, UVMap, map1). Constant primvars,
  elementSize > 1 and `skel:` skinning weights are left out (constant
  ones noted). GeomSubsets of any family but materialBind and Operandi's
  own: face subsets are polygon sets, point subsets point sets, edge
  subsets edge sets, named after the subset prim. Every bound
  UsdSkelBlendShape is a morph map (Blender shape keys); inbetweens are
  left out. Blender 5.2.2 writes vertex groups as plain float primvars,
  so they come in as weight maps. Unclear: should ints have their own map
  kind, should a no-role float3 be a direction (turned) or plain numbers,
  and should two subsets of one name in different families merge (they
  do now)?

## Action Center Local axes and UV bridge (2026-11-18, branch uv-relax-bridge)

ACL-01..04 (Local per-island axes) replace AC-Q21's axis choice (D18-A's
normal Y with projected world Z) with the principal-axis rule. Checks
AC-move-Local-islands and AC-move-Local pass
(`tests/action_center_local_axes.rs`).

- **ACL-Q1 Spread weighting, provisional.** Each moved point of the island
  weighs the same (not by polygon area). Start: an island of one big and
  several small quads, Local, Move along X. Does area change the axis?
- **ACL-Q2 Local Y and Z, provisional.** Local Y is the principal
  direction nearest the island's averaged polygon normal (pointed with it;
  the least-spread one when the island has no polygon), X is the other
  one nearest item X, and Z = X × Y. This keeps D18-A's Y = normal, so
  Local Rotate/Scale about Y still turn about the normal; the brief's
  suggestion was Z = normal. X is chosen among the two in-plane
  directions only, so a wall-like island never takes its normal as X.
  Start: a quad in the YZ plane, Local, Move along X. Which way does it go?
- **ACL-Q3 Ties, provisional.** Two in-plane directions equally near X:
  the one of more spread (the L of three quads takes −45°). Equal spread
  (a square): the item's X laid into the island's plane. Ties are within
  1e-4 relative. Tests avoid other ties.
- **ACL-Q4 Turned items, provisional.** "Nearest X" uses the item's own X,
  so axes turn with the item; AC-move-Local's square island (a tie, not
  checked by the case) moves along the item's X. With Symmetry, a mirrored
  island's X is pointed along +X again, so the pair moves as mirror images.
- **ACL-Q5 Straight-line islands: superseded** by AC-73 (action-centers
  rulebook 2026-11-21): the tool axis nearest the line is turned onto it
  (built; which axis is AC-Q1, provisional), and AC-75: the Local handle
  takes the last selected element's cluster frame (built; handle position
  stays the selection's box centre, AC-Q2).
- **UV-Q26 Seamless cube unwrap layout (not built, needs a decision).**
  Start: a 1 m cube, no seams, UV Unwrap with Reset values. The reference
  turns two of the six one-face islands 45° and fills about 0.88 × 0.99;
  Operandi keeps all six square in a 3 × 2 grid, 0.99 × 0.66. Matching it
  goes against UV-Q18 (islands turned square to U and V) and UV-Q21
  (islands laid out without rotation, which gives UVW-11's 1 × 0.75), so
  it waits for a decision. Needed: the reference's UVs per face for this
  case, and whether UVW-11's 1 × 0.75 cross must still hold.

## Viewport header toggles (branch `viewport-header-toggles`, 2026-11-18)

- **HT-D1 XR-1 / UIC-24 deviation, Jason's call.** XR-1's Normal / Ghost /
  X-Ray radio group is one Transparency pop-up button (HT-1): glyph of the
  active meshes' mode, lit when not Normal, corner triangle (UIC-25). A
  quick click toggles Normal and the view's last non-Normal mode (X-Ray
  until one is used) [OP]; hold or right-click opens the list; Alt for the
  inactive meshes (UIC-27). Then a small separator (HT-2) and three toggles
  running the existing `view3d.showLocators`, `view3d.inactiveInvisible`
  and `view3d.sameAsActive` (HT-3), lit from their `?` answer (UIC-223).
  The last mode used is per view for the session only, not saved.
- **HT-Q2 Hold time.** 400 ms assumed (provisional).
- *Provisional:* the toggles' and Transparency button's glyphs are drawn
  shapes like the other header buttons, not generator icons yet.
- **HT-5/HT-6 Show Weightmaps / Show UV Distortion (spec v1.1, branch
  `viewport-weights-distortion`).** `view3d.showweights state:` and
  `view3d.showDistortion enabled:`, registered with the other viewport
  commands (UIC-160/165, class Ui), per-view rows in Viewport Properties
  (Active Meshes) and saved with the view; first after the separator.
  Greyed with a tip in Wireframe, like the Transparency button.
- **HT-Q3 Weight tint strength.** The weight colour replaces the colour it
  covers before lighting (so VMT-30's colours show, lit); distortion mixes
  at the UV view's own opacity (150/255). Provisional.
- **HT-Q4 Smooth surfaces.** Subdivision pieces and Tab patches take their
  cage polygon's average weight (flat per polygon), not per-point blending.
  Provisional.
- **HT-Q5 Name map. Answered (Research, 2026-11-18):** both are genuine
  reference names. Added to `MODO-NAMES-SUBSET.txt` as
  `view3d.showweights(state:boolean)` and
  `view3d.showDistortion(enabled:boolean, bgmesh:integer)`; the
  Operandi-only marks are off. *Provisional:* `bgmesh:1` is accepted but
  treated as 0. UV Distortion is one setting per view, so honouring it
  for inactive meshes (as the Transparency button's Alt does) would need a
  separate inactive setting through the saved view, presets and GPU tint.
- *Speed:* with UV Distortion on, any mesh change rebuilds the item's
  geometry (the whole map's ratio can recolour every polygon); with
  Weightmaps on, a weight edit does. Both off by default.

## Collapsible top bar and side bars (branch `top-bar-collapse`, 2026-11-18)

- **TB-01 UIC-16 deviation, Jason's call.** UIC-16 puts a collapse control
  at the bar's left end. Here the Operandi logo is that control: a click
  on it collapses the whole top row (logo, in-window menus, file state,
  layout tabs) to a thin line across the window. The line takes the
  theme's hover colour under the pointer; a single click on it does
  nothing, a double-click or a drag down past a few points brings the bar
  back. Tooltips: "Collapse bar" on the logo, "Double-click to show bar"
  on the line. No separate collapse button.
- **TB-02 Layout tabs' "‹" button removed, Jason's call.** The small
  arrow right of "Saved / Untitled" that hid only the layout tabs is gone,
  with its state: an old layouts.json `collapsed` key is ignored, so the
  tabs show. Its command `operandi.layout.collapse` had no other user and
  is replaced by `operandi.bar.collapse bar:top|left|right on: width:`.
- **TB-03 Side bars collapse, Jason's call.** A double-click on a docked
  side bar's resize line collapses it to a 6 pt line at that window edge,
  with the same look and code as the top bar's line (collapse_line.rs).
  A double-click on the line reopens it at its old width; a drag out
  reopens it where the drag lets go, or at the old width when that is
  under the bar's minimum; a single click does nothing. Tooltip
  "Double-click to show panel"; resize cursor. With the right bar
  collapsed the Command History entry line goes with it.
- All three states are kept in layouts.json between launches (app-wide,
  not per layout). *Provisional:* a fresh line ignores clicks for 0.35 s,
  so a double-click on the logo doesn't collapse and reopen at once.

### Docking J2 (owner's docking brief, D-02)

Start with two views in the centre and Tool Properties docked under the
toolbox. Drag the Tool Properties grip onto an edge of one view.

**Answered (owner, 2026-11-19 11:00 CT).** Split that view's slot and dock
Tool Properties beside it. The other view keeps its slot (UIC-72).

### Docking J3 (owner's docking brief, D-02, D-04, D-12)

Start in Model with Shader Tree selected in the upper right group and
Properties selected in the lower group. Drag the upper group's corner dot
onto the lower group's tab row or compass centre. Which tabs join the
destination, in what order, and which comes to the front?

*Answered by the owner, 2026-11-19 (D-02, D-04):* A drop into a
group joins its tabs. Insert new kinds in source order at the tab-row
drop position, or append them at compass centre. Keep any matching
destination tab in place and activate it if it was the dragged front
kind. Compass arrows, edge strips and dividers create separate panes
and never join their tabs. Keyboard routing follows each group's
visible active tab (D-12).

### Mixed docking tab rows (owner's docking brief, D-04)

Start with Item List and Shader Tree in a sidebar row. Drop a viewport
grip between those two tabs. Should the viewport appear inline between
them, with the sidebar controls in the same row, or should the sidebar
row remain together when it shares the slot with the viewport? Inline
insertion requires a common tab model for the registered panels and the
dock tree panes.

*Provisional:* Keep the registered row together as one entry when it
shares a slot with a tree pane. A drop between registered groups uses
the ordered merge above. A drop on a dock tree tab row uses that row's
exact insertion position.

### Leaving the source row (owner's docking brief, D-05)

Start with several tabs in one row, then drag one past the edge of the
row or through work-area space between targets. How much room should a
reorder gesture have, and what should happen on a release without a target?

*Provisional:* The source row has a six-point margin for reordering. A
release inside the main window without a docking target leaves the layout
as it was. Moving the last registry tab to a different slot removes its
empty source group.

### Floating dock windows (owner's docking brief, D-06 and D-10)

Float Tool Properties or a mixed group, then try to move or close its
window, or switch layouts. Where should docking begin? Where should a
closed panel return, and which layout owns a floating group?

*Provisional:* Drag the title strip inside the window to dock. The system
title bar moves the window. Closing a window holding a dock panel returns
its contents to the main window's right edge. Windows holding dock panels
belong to the layout that owns their panes. Existing palette and
view-only window behaviours follow LAY-50 through LAY-53.

### Tool Tabs docking (owner's docking brief, D-07 and D-12)

Open a stock or older layout, or move Tool Tabs into a tab group or a
floating window. Which orientation and size should Tool Tabs use where
there is no dock side, and what should the arrows do when the row overflows?

*Provisional:* Project the original vertical strip beside the toolbox
until a docking move needs separate tiles. A tab-group join or floating
window keeps the last orientation. An edge, arrow or divider drop sets
the orientation from its side. A horizontal edge drop fixes the strip
to one row, including its grip and padding.
Each scroll arrow advances most of a row without changing the active
category. Scroll position is transient. A short standalone vertical
strip scrolls vertically.

### Tool set bar (owner's docking brief, D-08 and D-12)

Open a customized layout and choose UV or Paint. Which existing category
opens, and should the Paint set also show the Paint layout's brush strip?
Where do the switches from the retired layout tab row go?

*Provisional:* Model opens Create, UV opens the existing UV form and
keeps the UV-enabled category strip, and Paint opens Paint Tools in the
existing Sculpt/Paint set. Its preset strip stays on the layout that
opened it. Ordering and stars remain available through their commands,
with the starred-only filter applied to the Layouts pie. Window >
Layouts reuses Layout > Layouts (intentional menu snapshot change).

### Layout-owned viewport windows and the shipped Model (D-10 and D-11)

Tear off a viewport from the dock tree, then switch layouts. How should
this interact with the earlier LAY-Q2 provisional behavior? The default
image also names Item List, Display and Channels while the current
registry has Items and item-specific categories inside Properties.

*Provisional:* Dock tree layouts own their torn-off viewports. Older
column layouts keep the existing app-wide viewport tear-off behavior,
and viewport windows already embedded in a saved layout stay with it.
Named palettes keep their LAY-52 behavior. Use the registered Items and
Properties panels, including the existing Mesh Stack tab and the
item-dependent Properties categories. The horizontal Tool Tabs row fits
its contents. The lower row keeps the previous Model column and divider
proportions.

The legacy Toolbox palette removes the combined toolbox column for as
long as it is open. In Model's dock tree, Tool Properties is a separate
dock panel and stays docked when the Toolbox palette opens.

### Panel recovery (D-04, D-10)

If the original sidebar row is missing or both rows are floating, where
should Window > Panels put a recovered panel?

*Provisional:* Panel recovery uses the docked Items row first, then the
docked Properties row. It creates a row on the right if one is absent.
If both rows float, it opens the recovered panel on the right of the
main window.

### Short side strips (D-03, D-04)

With multiple side panes stacked beside the viewport, which pane owns the
short strip?

*Provisional:* The short strip follows the closest visible side pane. For
equal horizontal gaps, it follows the upper pane. The narrow divider
remains an insertion target.

### Mode bar and message line (owner, 2026-11-19)

The owner asked for the mode bar (Selection, Action Center, Falloff,
Symmetry, constraints, snapping, Work Plane, Drop Action, Render, Preview)
to dock top or bottom only, saved in layouts, default bottom above the
command line; and for the message line to become a thin strip at the
bottom of the Tool Properties column.

*Provisional:* The mode bar is a full-width bar at the window's top or
bottom, moved by dragging its grip into the other half of the window or by
its right-click menu (Esc cancels the drag). It is not a dock-tree leaf and
doesn't float. Layout files store `mode_bar_bottom`; files without it keep
the bar at the top. The message line moves under Tool Properties only in
dock-tree layouts (every shipped layout); older fixed-column layouts, a
floating or collapsed Tool Properties, and long Help text keep it under the
views.

### Companion panels and layout highlight (owner, 2026-11-19)

*Provisional:* Picking the UV tool set splits the active view and makes
the new view a UV view, unless a UV view already shows; leaving the set
closes it only if the set opened it. This supersedes D-08's "a set button
never changes the layout" for companion views only. While open, the
companion view is part of the layout like any view (it saves with it);
switching layouts forgets which view was the companion. A layout's entry
(pie, Layout and Window menus) is lit when it is the open layout, with its
own tool set and no companion view open.

## Material-value render outputs (branch `material-value-outputs`, 2026-11-19)

Thirteen Render Output effects that write a material's own values, not
light (material_values.rs). Starting state for all: a mesh with the Base
Material, one of these outputs added under Add Layer > Special > Render
Output > Material Values, then Render.

- **MV-Q01 Diffuse Coefficient.** *Provisional:* Diffuse Color × Diffuse
  Amount, for every shading model (Principled renders Base Color =
  Diffuse Color alone; this output still multiplies).
- **MV-Q02 Diffuse Energy Conservation.** Provisional (2026-11-20): yes,
  specular and coat take their share (straight-on reflectance, no angle
  dependence); awaiting Jason. Diffuse Coefficient × (1 − Transparent
  Amount) × (1 − Subsurface Amount) × (1 − Metallic as rendered: the
  channel, plus Reflection Amount × (1 − Reflection Fresnel) with Match
  Specular off) × (1 − F0) × (1 − Coat Weight as rendered × 0.04). F0 is
  the specular layer's straight-on reflectance: 0.08 × Specular Amount
  (0.04 at 50 %), or ((n − 1) / (n + 1))² with Use Refractive Index on.
- **MV-Q03 Specular Coefficient.** *Provisional:* Specular Color ×
  Specular Amount.
- **MV-Q04 Reflection Coefficient.** *Provisional:* Reflection Color ×
  Reflection Amount; with Match Specular on (the default) it equals
  Specular Coefficient, since reflections follow specular then.
- **MV-Q05 Where the values come from.** *Provisional:* the folded
  per-surface values (texture layers count) at the first camera hit,
  averaged over the pixel's samples like other passes; nothing hit (the
  background) is 0. Grey values are shown as grey (all three channels).
  A surface seen through a transparent one shows the front surface's
  values.
- **MV-Q06 dPdu / dPdv.** *Provisional:* unit world-space directions from
  the mesh's first UV map (Cycles' mikktspace tangent, perpendicular to
  the shading normal); dPdv = normal × dPdu. Raw −1..1 values, no remap,
  so negative components show black. A mesh without UVs writes 0. Unclear:
  whether the reference uses the named texture's UV map, the
  unnormalised derivative length, or a 0..1 remap.
- **MV-Q07 Studio clay.** *Provisional:* while any material-value output
  is enabled, no surface is swapped for the studio clay (its shader writes
  no values), so an untouched scene's Diffuse Amount output shows the
  default material's value, not black. The picture itself looks the same.
- **MV-Q08 AOV names (master plan A31).** Each value is a colour AOV named
  `operandi_value_<name>` (`diffuse_amount`, ..., `dpdu`, `dpdv`), so a
  future MaterialX/OpenPBR surface graph only has to write the same named
  AOVs. The table in material_values.rs gives each value's OpenPBR meaning.

## USD curves (2026-11-19, branch usd-curves)

- **USD-IQ24** (provisional) How line elements map to USD curves, both
  ways (crates/operandi-usd/src/curves.rs). Export, exact: polylines are
  linear BasisCurves; Beziers cubic bezier; closed B-Splines cubic
  bspline periodic, open (clamped) ones cubic NurbsCurves with clamped
  uniform knots; Curves cubic catmullRom (periodic when closed), an open
  end without Start/End Control getting a made-up control point with the
  same end tangent, listed in customData `operandi:kinds` so the import
  drops it. One prim per schema/type/basis/wrap in the item's Xform;
  every curve has its own points (shared points come back unwelded); a
  weight1 typed map `widths` is the widths. Import: linear polylines,
  bezier Beziers, periodic bspline closed B-Splines, other bspline
  converted exactly to Beziers, catmullRom Curves with Start and End
  Control (`pinned` ends get USD's 2·P0−P1 point), NURBS of order 2
  polylines, cubic unweighted clamped-uniform NURBS B-Splines, other
  NURBS sampled into polylines (12 steps a knot span, reported),
  HermiteCurves polylines through their points (reported). Widths
  (constant, uniform or per point) come in as the `widths` typed map, in
  metres. Lossy: NURBS other than the above, hermite tangents, widths
  that aren't per point/curve/constant, curve primvars other than widths,
  and the order of line elements among polygons. Unclear: should
  imported widths be a native curve thickness once Operandi has one, and
  should a closed Curve export with its point order rotated to match
  other programs' start point?

### Shared pivot service (ac-symmetry-rulebook-2026-11-19, branch shared-pivot-service)

Built from RULEBOOK.md v1.2 and cases.json. Matrix results and the cases
each question holds back are in `tests/ac_symmetry_rulebook.rs`
(`KNOWN_GAPS`).

| ID | Starting state and actions | What's unclear / what Operandi does |
|---|---|---|
| ACS-Q3 (rulebook) | Fixture pair (or pair + straddle, or one quad), Action Center Selection, Selection Border, Element or Local, Symmetry X/Y/Z or off; Scale 2, 1.5, 1 typed | The reference's custom axis frame (tool Z along the axis, tool X world X made perpendicular, in 11 of 16 cases) differs from Operandi's D18-A Selection axes (Y along the normal, Z near world Z), Element's frame (`PickedFrame::from_z`) and Local's ACS-12 frame. Centres match in all 26 hands-on cases; 14 cases' points differ only by the frame and are known gaps. *Provisional:* Operandi's frames unchanged. Adopting the reference frame would change D18-A, a user-approved rule: the owner's call. |
| ACS-Q4 (rulebook) | Item moved +0.7 X, Symmetry X, centre typed at world X 0.2 or 0.7 | The reference picked the primary side from the centre's world X. *Provisional:* Operandi tests the centre against the item's own plane (ACS-08), so these 10 cases are known gaps. |
| ACS-Q5 (rulebook) | Symmetry X, a selection with points on the plane (a piece across it, a centre loop) | Do points on the plane count toward the + half's centre (ACS-01)? *Provisional:* no; only points strictly on + count (on-plane counts as −, ACS-03). If nothing is strictly on + or −, the whole selection is used. |
| ACS-Q6 (rulebook) | Parent, Pivot, Pivot Center Parent Axis with a turned parent | *Provisional:* Parent = the parent's world position (the world origin without a parent) with the parent's axes; Pivot = the mesh item's world position with its axes; Pivot Center Parent Axis = Pivot's centre with the parent's axes. Only unturned items were recorded. |
| ACS-Q8 (rulebook) | Symmetry with Work Plane on, typed Move (SYM-B2-08 oracle) | Where the scripted centre sat relative to the moved plane isn't recorded. *Provisional:* no Work Plane special case any more; the primary side is the centre's side as everywhere (ACS-03). The SYM-B2-08 oracle passes with Operandi's own centre. |
| ACS-B1 | Symmetry X, select a − element first, then its mirror (or look at the − half in the view); open a tool | N27 (Jason, 2026-11-17) put the handle on the first-picked side, or the side the view looked at. ACS-01 says selection order and pointer position don't matter: the handle is on the + half, and a click (ACS-07) or typed centre moves the work to the − side. *Built:* ACS-01; the view-side and first-pick rules are gone. Tools without a pivot of their own (Edge Slide, Vertex Slide, Jitter, Relax, Bend's side, Twist Bevel, the two-pass Duplicate/Sketch tools) take the same primary side. |
| ACS-B2 | Symmetry X, a connected piece across the plane selected (N30) | N30 kept such a piece's handle on the plane; ACS-01 takes the + half's points (seen with the straddling quad). *Built:* ACS-01. |
| ACS-B3 | Symmetry X, Move typed with no centre placed (SYM-TR-02) | SYM-TR-02's "typed values as entered on the − side" was recorded by script with the centre at the origin. ACS-03 makes it the centre's side; Operandi's centre is on the + half (ACS-01), so typed values now apply as entered on +, like a drag. The old oracle tests now place the centre at the origin to keep checking SYM-TR-02. |
| ACS-B4 | Action Center None, any tool | The rulebook table makes None "like Automatic": the bounding-box centre. VAC-T12 had the vertex average. *Built:* the box centre. |
| ACS-B5 | Selection Border, Symmetry X, a whole row of quads across the plane (Jason's hand check) | "The handle sat on the + half's border, at its outer edge." *Provisional:* the average of the border points strictly on + (for a row from x −2 to 2, x = 1.5). If the hand check meant the outermost edge itself, this needs a correction. |
| ACS-B6 | Linear Falloff, Symmetry X, centre on the plane or on − | ACS-13 (hand check with the handle on +) and FAL-B2-04 (recorded with the centre on the plane). *Built:* every point reads its weight at its + side position, so both sides fade as mirror images whichever side is primary. |
| ACS-B7 | Automatic or None, click away from the model | The table says the click gives X and Z on the work plane and keeps the selection centre's height. *Built* for the ground work plane in every view; other work planes keep the earlier rule (the ray at the current centre's depth). Screen's ~1 mm unsnapped difference isn't modelled. |
- **PF-Q08 / PF-Q09 (BEHAVIOR-PARITY-FIXES), 2026-11-19: answered
  2026-11-20.** PF-08: Newell normal through the bounding-box centre
  (built). PF-09: chord-weighted Hermite tangents with mirrored open ends
  (built).

- **Q-CE-05 (chamfer-edit-2026-11-05 CE12), 2026-11-20.** Start: the
  2-segment round chamfer (polygons 1, 2 selected), Source Segments 2,
  Segments 4. The reference's six new points sit off the box's end caps
  (z 0.966 / 0.034 instead of 1 / 0) and off the arc. *Operandi:* the two
  strips merge into one between the outer polygons (rule 6) and are
  rebuilt on the decided arc (Q-CE-01) with every point on its cap;
  counts and polygons match the reference, positions within 0.04 in x, y.
  Unclear: whether the reference's z drift is intended. CE16/CE17 stay
  refused (Q-CE-03 still open).

  Answered 2026-11-20: keep Operandi's behaviour. Q-CE-03 answered the
  same day and built (pf-bridge-2): CE16/CE17 slice the run.
- **PF-Q08 / PF-Q09 (BEHAVIOR-PARITY-FIXES), 2026-11-19: answered
  2026-11-20.** PF-08: Newell normal through the bounding-box centre
  (built). PF-09: chord-weighted Hermite tangents with mirrored open ends
  (built).

### Service holdouts (2026-11-20, branch service-holdouts)

| ID | Starting state and actions | What's unclear / what Operandi does |
|---|---|---|
| ACS-Q-HANDLE1 | Edge or vertex tool, several edges or points selected, picked in different orders; Symmetry on or off | **Answered (spec side, 2026-11-21):** Edge Bevel, Edge Extrude, Edge Chamfer and Vertex Extrude put the handle at the selection's bounding-box centre (pick order doesn't matter; under Symmetry, the primary side's box), arms starting about 25 px out. Edge Slide: one arrow across the first-picked edge at its midpoint; Vertex Slide: arrows along each edge leaving the first-picked point (pick order matters). Edge Relax and Vertex Bevel draw no handle (drag anywhere). *Revisited 2026-11-23, approved 2026-11-26:* Vertex Bevel shows one Inset handle on the handle point along the selection's normal, drawn as a blue scale handle (a square end) rather than an arrow (the maintainer), so every Bevel shows a gizmo when picked; its drag off the arrow is unchanged. *Built:* all of it except Vertex Slide still shows one rail arrow (from the first-picked point), not one per edge. Other vertex tools (Merge, Tear) keep the point nearest the box centre. |
| SNH-Q01 | Pen or Pen Slice, Snapping on with World Axis / Straight Line / Right Angle ticked | **Answered (spec side, 2026-11-21):** a dragged point locks when it is within Inner Range screen pixels of a lock line through the previous point, whatever the segment length; Snap Angle has no effect; locks act only while a point is dragged (press-drag to place, or moving one), never on a plain click; the point is projected onto the line; a point target in range still wins (SN2-37). *Built* (`snap_kinds::lock_segment`). |
| SNH-Q02 | Solid Sketch, Symmetry on, a new node near the plane and near a snap target | **Answered (spec side, 2026-11-21):** the seam pulls within about 8 px (none with Symmetry off), snap targets pull within 8 px on node creation, and when both are in range the nearer on screen wins, the seam on a tie. *Built.* Moving a node still snaps with Inner Range and has no seam pull. |

### MaterialX graphs, slice 1 (2026-11-20, branch claude/project-thread-93alht)

Built from the public MaterialX and OpenPBR specifications and Cycles'
node definitions (no behaviour spec; the plan is Jason's A31 approval).

| ID | Starting state and actions | What's unclear / what Operandi does |
|---|---|---|
| MXG-Q01 | Import a `.mtlx` with `place2d` rotate 30 | Which way the picture turns. *Provisional:* MaterialX's rotate2d turns the coordinates clockwise, so Cycles' Mapping gets −30°. Needs one render compared with MaterialX's own viewer. |
| MXG-Q02 | `tiledimage` with uvoffset (0.25, 0) | *Provisional:* coordinates × uvtiling − uvoffset (picture moves right). Same check as Q01. |
| MXG-Q03 | `noise2d`/`noise3d`/`fractal3d`/`cellnoise` in a graph | Cycles has no MaterialX noise. *Provisional:* Cycles Noise (or White Noise of the floored cell) remapped to MaterialX's −1..1 × amplitude + pivot; a note says so. Same look, different pattern. |
| MXG-Q04 | `UsdUVTexture` with sourceColorSpace auto | *Provisional:* sRGB for the rgb output of 8-bit pictures, data for single channels and for EXR/HDR linear. |
| MXG-Q05 | Graph with OpenPBR transmission_color, coat_darkening, transmission depth/scatter | Cycles' Principled BSDF has no slots. *Provisional:* transmission colour mixed into Base Color by the weight; the others left out with a note. |
| MXG-Q06 | Graph material in a scene saved with project-relative paths | The graph's pictures stay relative to the folder it was imported from (absolute), not rewritten to `project:` paths or copied into the project. Stage 2. |
| MXG-Q07 | Advanced viewport, a graph layer with a node the viewport doesn't draw (Camera, Window or Reflection coordinates; Geometry ▸ Incoming; an object-space normal map) | *Provisional (stage 5):* that input uses the socket's own value (or Cycles' default), the rest of the graph draws. Renders are unaffected. (Voronoi draws since 2026-11-21.) |
| MXG-Q08 | Advanced viewport, Fresnel or Layer Weight in a graph | *Provisional:* the angle to the eye per pixel, as Incidence gradients use; the node's own Normal input and back faces (Cycles swaps the index there) are left out. |
| MXG-Q09 | Advanced viewport, a Bump node on a Principled Normal | *Provisional:* drawn as the tree's bump with height × Strength × Distance; Cycles blends the bent normal by Strength instead, so strong, short bumps look softer in the viewport. Displacement from a graph isn't drawn. |
| MXG-Q10 | Advanced viewport, a Mix Shader of a Principled and an Emission (or Glass, Transparent) | *Provisional:* each channel (base colour, emission, transmission...) is mixed by the factor, as one surface; Cycles mixes the two lights. Close for most mixes; differs where one side is see-through. |
| MXG-Q11 | Shader tree Cellular or Poisson Cells layer, viewport vs render | Resolved 2026-11-21: the core's cells (`procedural::cells_with`) and the viewport's (`pattern.wgsl`) are Cycles' Voronoi F1/F2 (`cycles_voronoi`), and per-cell variation uses the Voronoi cell colour, as renders do. Poisson Cells' low randomness offsets each point from its cell's corner (Cycles' Randomness), not round the centre as the old reference did. |
| MXG-Q11 | Node editor (A3): Material Group > Show as Nodes, then the user wants to change something in the window | No spec covers editing (Nodes N1 puts add/wire/delete in N2). *Provisional (slice 1):* the window is read-only for every graph; edits go through the Shader Tree, and the window follows them (UIC-244). Needs a spec for: which edits the node view allows on a tree material (values only? adding nodes, which become which layers?), how a node with no layer form is kept, undo granularity per drag/wire. |
| MXG-Q12 | Open a scene whose saved graph differs from what its layers now give (an older build's sums, or an outside edit) | *Provisional (stage 4):* renders and exports use the saved graph for those polygons until their layers are edited; the viewport draws the layers, and nothing in the Shader Tree marks the material. Needs: should the tree mark a pinned material, should the viewport draw the graph, and should opening show a note. |
| MXG-Q13 | A texture placed by a locator on several items (each item sees the locator differently) | *Provisional (stage 4):* the saved graph holds placement as reference numbers filled in per item, so items share one graph; a surface whose sums run through a placement number (none in the tests) is saved per item. Cleaner later: a placement node naming the locator, if outside readers ever need the `.opscene` graphs directly. |

## Clean-room leftovers — 2026-11-20 (Operandi's own rules, pending research)

- **Q-CE-06 Chamfer Edit, borders at different distances from the corner.**
  The clean spec only probed equal distances. Operandi builds the decided
  arc (Q-CE-01) for distances of 1 and stretches it along each face to that
  border's distance, so it still meets both faces tangentially. Research
  question: a 90° chamfer with insets 0.2 and 0.4, Segments 3, Depth 100 %,
  0 % and −100 %; wanted: the new points.
- **Q-CE-07 Chamfer Edit, left drag and action centre (2026-12-14).**
  Jason: Chamfer Edit "doesn't work at all"; it refused to start under any
  action centre but (none). *Provisional:* it ignores the action centre
  (it works from the strips it finds) and still refuses a falloff. A left
  drag lowers Offset below 0 to narrow the chamfer (rule 2 is relative:
  0.5 - 0.1 = 0.4); a narrowing that would close the chamfer or turn it
  inside out is refused and the drag stays at the last good result (only
  Absolute Size 0 closes a chamfer, rule 4). Research question: what the
  reference does when a relative Offset narrows past the corner, and its
  drag rate.
- **Q-SS-03 Sharp with split smoothing groups.** Operandi: a face split off
  by the smoothing angle moves exactly Offset (SS11b moved 0.3; not copied).
- **Q-SS-05 Both Sides on a closed corner.** Operandi moves original points
  back along the selected faces' own direction (SS11d not copied).
- **Q-SS-10 Selection after, nothing selected.** Operandi: the shifted
  polygons weren't selected, so they stay unselected; the bridge quads are
  selected. Matches SS10 and TH12.

## Node editing — 2026-11-20 (NE-01..NE-19, provisional readings)

- **NE-Q01 Which layer inputs take wires.** *Closed 2026-11-21 (Jason:
  texture layers too).* A Material layer's colour and amount channels
  (node_view.rs `CHANNELS`), a texture layer's plain settings (a
  Constant's Color or Value, a procedural's Color/Value 1 and 2;
  node_view_settings.rs) and free nodes' inputs. Mixing nodes' opacity and
  blend take no wires (NE-05). Since branch node-wires-more-layers also:
  an Image Map's Gamma, Brightness, Contrast and (scalar effects) Low and
  High Value; a Gradient's Input Parameter (the number its curves look
  up); a weight Vertex Map Texture's and an Occlusion's zone colours or
  values; and any of these on a layer used as a mask. See NE-Q07.
- **NE-Q02 Compatible types (NE-08).** Built: same type, a float into any
  number, colour3 and vector3 into each other. Shader outputs drive nothing.
- **NE-Q03 Free nodes in material presets.** A material preset saves the
  layers only; the group's free nodes stay in the scene (copy/paste
  between materials is "later" in the spec).
- **NE-Q04 Which channels a Material box lists.** Built: Diffuse Color and
  Amount, Roughness, Metallic, Specular Amount, Luminous Color, plus any
  channel that differs from a new material or is driven.
- **NE-Q05 "Inline" values (NE-01).** *Closed 2026-11-21 (Jason: edit on
  the boxes).* Values are fields on the boxes: drag or click and type; a
  colour is its swatch; a mixing node shows only Opacity and Blend
  (NE-05). A drag is one undo step on release (UIC-224/226). Zoomed out
  below 60 % the values show without fields. The side panel stays for the
  selected box.
- **NE-Q06 A float free node into a colour input** writes `nodename` with
  the colour type in exported MaterialX (no `convert` node yet).
- **NE-Q07 Texture inputs that take no wires** (provisional, branch
  node-wires-more-layers). An Image Map's picture (a file, not a value)
  and its switches (swizzle, alpha, invert, clamp, filtering); a
  Gradient's curve keys (a list) and its Input choice; a colour Vertex
  Map's colours (they are the map); Occlusion's rays, distance and angles
  (Cycles' AO node reads them as fixed settings); zone alphas, bias, gain;
  Variation and Process layers. A wired Image Map Gamma below 0 renders
  as 1 / gamma regardless (the own value skips gamma ≤ 0). Which of these
  should take wires?

## Duplicate panel, part A — 2026-11-20 (duplicate-panel-2026-11-20 DX-xx)

- **DXQ-1 Transform order.** *Provisional:* items go to spots in item-list
  order, top to bottom; the first item is the placer's source, so it keeps
  the first spot (its own place for Array, Radial Array and Scatter, the
  path's first place for paths). Hands-on check pending.
- **DX-23 reading.** A spot's turn and size go on top of the item's own,
  about the item's position and in its own axes, so a non-uniform size never
  makes shear. Curve paths' Size (a copier option) doesn't apply: items keep
  their size.
- **DX-25.** A locked item stays put and doesn't use up a spot; the panel
  says how many stayed.
- **DXQ-4 answered (build side).** Duplicate Item copies the first-selected
  item alone; children are not copied. So Duplicate stays as it is and
  Duplicate Hierarchy (new) copies each selected item's whole branch.
- **Handles.** The Array / Radial Array handles still centre on the
  selection's bounding box, not the first item's position; values are right,
  the handle can sit off the items. *Provisional.*

## Instance duplicates and Symmetrize (BEHAVIOR-DUPLICATE-PANEL part B, 2026-11-20, branch dup-instance-symmetrize)

- **DX-Q1 Parent Off.** *Provisional:* copies stay at the source's level
  (top level for a top-level source), which is what Item mode did before
  DX-32. The spec says "top level"; they differ only for a source that
  has a parent.
- **DX-Q2 Hierarchy with Instance.** *Provisional:* mesh children of an
  instance copy are instances too; other children are plain copies.
- **DX-Q3 Bounding Box and the instance tint (DX-31, DX-35)** aren't built:
  items have no per-item box display, and the viewport's wire colour is
  per look, not per item. Left out (UIC-117) until a small display spec.
- **DXQ-2** checked in code, not by render: the viewport flips winding for
  a negative-determinant item and Cycles gets the item matrix as the
  object transform, so Instance Mirror uses a negative X scale (DX-34).
  GUI check 7 confirms it.
- **DXQ-3 answered (the maintainer, 2026-11-20: OK):** Symmetrize uses the
  whole mesh and clears a component selection (DX-43). **Replaced
  2026-12-16** by the research addendum DX-43a..i (#1506): a polygon
  selection is the region; Vertex/Edge selections change nothing.
- **DX-Q4 Symmetrize plane** is in the item's own space (like Symmetry's
  Symmetrize), not world space.

## Topology Pen v2 (TP-xx) 2026-11-20

Built from BEHAVIOR-TOPOLOGY-PEN (2026-11-20) on branch topology-pen. These are the provisional readings, marked in the code (`topology_pen.rs`, `topology_pen_ui.rs`):

- **TPQ-1 Modifier gestures in other modes.** The spec lists them for Move mode. Operandi lets them work in every Mode; the Mode only changes what a plain left-drag does.
- **TPQ-2 Duplicate on a border vertex.** Makes a triangle with the border neighbour whose edge points nearest the drag direction. The new point lands on the background.
- **TPQ-3 Remove on a border vertex.** Refused ("border points can't be removed"). An interior vertex is dissolved, so its polygons join into one. A lone point goes with its one-point polygon.
- **TPQ-4 Which loop.** Remove, Smoothing and Shift+right Duplicate use the Select Loop rule (stops at a triangle, n-gon, pole or border). A Move of a loop uses Tweak's Edge Loops rule (TWK-16), which stops at the same places.
- **TPQ-5 Fill.** "Average edge length near the click" is the average of the edges at the 8 nearest points. With no edges there (only one-point polygons), the nearest points' average spacing is used instead. "Non-overlapping" is checked in the plane facing the viewer: no side crosses an existing edge, no existing point is inside, no side already has two polygons, and the click isn't on a polygon. A Fill polygon that touches existing polygons takes their winding (Make Polygon's rule); otherwise it faces the viewer.
- **TPQ-6 Smoothing.** One pass on the press, then another every 4 px of pointer travel. The radius is centred where the pointer meets the mesh. Border points relax along the border. A corner (Lock Corner) is a border point used by only one polygon. Re-conform puts each moved point on the nearest background point.
- **TPQ-7 Smart snapping and the fields.** The dragged point nearest another point within the pick radius jumps onto it; one weld per drag. Right-drag in empty space sets Radius with Tweak's range sphere, not a circle. The Add Loop Position field shows where the last loop went; typing it doesn't move that loop. Typing an Offset moves the last moved element by the change, as one undo step.
- **Not built (left out of the panel, UIC-117 exception):** Backface, Raycast Inactive Surfaces, Slip UVs. **Symmetry:** Move mirrors as Tweak does. The other modes don't apply to the mirrored element yet.
| SNH-Q03 | Pen or Pen Slice, Straight Line ticked, dragging the third or later point | Is the Straight Line lock the continuation of the previous segment through the previous point? *Provisional:* yes (the line through the previous point along the previous segment). |
| ACS-Q-HANDLE2 | Edge Weight, several edges selected in different orders | Where does Edge Weight's handle sit? Unchecked by the spec side. *Provisional:* unchanged: the selected edge nearest the selection's box centre. |

## Node View key and menu — 2026-11-20 (branch node-view-open, provisional)

- NV-Q01: Window ▸ Node View (also under Layout ▸ Windows/Palettes) and Cmd+Shift+N open the node view of the selected Material Group, or the group the selected layer sits in; with nothing suitable selected, the group already shown, else the first Material Group; with none, a status message. Key and menu open the same view, though UIC-184 has keys open popovers (the node view has no popover form). Confirm the key and the fallback.

## Missing tools group 2 (G2-PLANE-TEAPOT v1) — 2026-11-21 (branch missing-tools-2, provisional)

- MT6-08: Operandi has no primitive list in its Geometry menu; Teapot, Teapot Item and Plane Item went into Item ▸ Primitive (where the other primitives are). Command names "Teapot", "Teapot Item", "Plane Item" are Operandi's own (no tool id in the name map).
- MT6-04: 6 × 6 quads per patch; the lid and the body stay separate pieces of the one mesh (the 1987 data doesn't join them), as do the handle and spout ends (they run into the body). Faces are turned outward per piece (the polygons round each piece's highest point face up).
- MT6 tool: a drag in the viewport moves the teapot's box centre, as Text does; there's no drawn size.
- Data: the site publishes the control points only inside its viewer; they were recovered exactly from the viewer's own resolution-3 patch tessellation (4 × 4 samples solve back to the 16 control points; all reproduce to 2e-5 and match the classic values).
## Missing tools group 1 (G1-SMALL-COMMANDS v1) — 2026-11-21 (branch missing-tools-1, provisional)

- Q-FB-1: Fix Black Dots keeps the pinch points, unused (as the reference). Q-FB-2: a bent pair (FB-C) still merges into one non-flat polygon. One pass: a merge that leaves a new pinch (a cube corner) isn't merged again in the same run.
- Q-EZ-1/Q-EZ-2: Edge Zip refuses open-border edges and edges beside a non-quad ("Edge Zip needs edges with a quad on each side") instead of welding.
- Q-DR-1: Diagonal Re-Direct refuses (the whole command, "Select two diagonal polygons.") when a side polygon isn't a quad, C isn't surrounded by exactly four polygons, or a selected quad has no diagonal partner. With several pairs (DR-F), C is selected for each pair whose side quads were both rebuilt. M's UVs blend the side quad's corners equally.
- Names: no reference names known for these three; Operandi's own `operandi.mesh.fixBlackDots`, `operandi.edge.zip`, `operandi.poly.diagonalRedirect` until the name map has them. All three run on the primary mesh only (not each active mesh).

## Missing tools group 3 (G3-TOPOLOGY-TAB v1) — 2026-11-21 (branch missing-tools-3)

- Q-MI-1 decided (Jason, 2026-11-21): **flip.** Merge Instance turns the added polygons round when the instance's placement mirrors (negative determinant), so both halves face the same way (`FLIP_MIRRORED` in merge_instance.rs). Q-MI-2 (provisional): two or more instances are refused.
- MT7 (provisional): Topology Mode draws the active meshes' faces with the Transparency Override's Overlay fill (Ghost: front and back, flat, Topo Face at the Foreground Opacity), and their plain wire and points without the depth test. An edge whose polygons all face away draws in Topo Back Edge. Selected-element highlights and Sub-D cage wire are still depth-tested. Hide back-facing points is a CPU test per point (the polygons round it), rebuilt as the view turns. The view-menu entry is in the viewport's display menu; the spec's 0–1 RGB defaults are stored as 0–255 (51,51,51 / 28,64,105 / 97,158,235).
- MT8 (provisional): Topology Offset is a preference and a Topology tab field, but because the foreground already draws over everything it has no visible effect yet.

## Missing tools group 5: Contour (G5-CONTOUR v1) — 2026-11-21 (branch missing-tools-4)

- Q-CT-1 decided (Jason, 2026-11-21): Lines, Curve and Face all take MT13-05's spacing and counts. Lines closes with Operandi's closed-polyline flag (a polyline's closure adds a span, never a repeated point), the same shape as repeating the first point.
- CT-1 (provisional): the cut is of the background's faceted surface (CT-7's 0.4868 end is exactly that), so evenly spaced points between the sphere's vertices sit on its flat polygons, up to 0.5 % inside radius 0.5, not within 0.0001 of it.
- MT13-06/07/13 as written (provisional). Open pieces run from the end nearer the line's end (CT-7, CT-8). With Cull Occluded Open Curves, the open piece furthest along the slice direction (toward the viewer) stays. A typed zero Slice Direction is refused ("draw it in a view or set another direction"). Select New Polygons selects the new polygons in the current mode. Angle Snap snaps the line's angle on screen.
- Icon: Contour has its rendered icon (icon studio, 2026-11-21).

## Missing tools group 6: Mesh Paint (G6-MESH-PAINT v1) — 2026-11-21 (branch missing-tools-5, provisional)

- Q-MP-1 readings as built: Strokes scatters, once the pointer has moved a brush radius, Brush Density ÷ 10 copies (at least one) at random in the brush circle, falloff 1 at the centre to 0 at the edge, heading along the stroke; Density effects keep a point with that chance. Surface Align turns the source's +Y onto the normal and its +Z along the stroke (Strokes, Linear). Random size: one factor within Size X's variation of 1 (Adaptive + Random times the brush size). Drop: the drag's length scales (1 + length/100 pt) and its angle turns about the normal. Slide with Ctrl first: the drag sizes the copy.
- Mesh Paint is a Create-tab utility (like Retopo Sketch), not a live tool: each click or stroke is one undo step (MP-16) and its random choices come from a seed stored with the step. Slide shows the brush circle, not a live copy, while dragging.
- Not built (provisional): the Target Mesh setting (the selected mesh is always the target), 3D Brush (stored only), tablet tilt (the tablet modes fall back to Surface Align / the view's up), snapping to Vertex / Polygon Center (MP-17's second half). Symmetry mirrors each copy across the target's symmetry plane.
- Icons: both buttons wear their rendered icons (the Alt variant its own). Mesh Paint is a utility, not a `Tool`, so it has no row in tool_speed_guard_tests (a stroke commits once, on release; drag frames only ray-cast the target).

- MT8 Topology Offset dropped (Jason, 2026-11-21): no effect while foreground draws on top.

## Missing tools group 7: Patch Curves (G7-PATCH-CURVES v1) — 2026-11-21 (branch patch-curves, provisional)
- PC-Q1 (provisional): with three curves, the corner opposite the first picked curve collapses (the second and third curves' shared end); the row of cells touching it is triangles and the corner is one shared point.
- PC-Q2 (provisional): Knot spacing = divisions evenly spaced in sample index of the frozen curve sampling (the same steps per span), so each span between control points gets an equal share. Read from the option name, not measured.
- PC-Q3 (Jason, 2026-11-21: build live patches; branch patch-curves-2): Freeze is off by default. Closing the loop leaves one `Patch` polygon on the corners (each corner's two curve ends are joined into one point). The evaluated scene shows it tessellated at the mesh's Patch Subdivisions (Subdivision section of the item properties, default 16), so the viewport, Cycles and exports read the cells; saves keep the patch (native version 57); Freeze makes the cells real. With Freeze on, the frozen grid is built as before. Either way the closing click is one undo step and an option change rebuilds the last patch while it's still the last step.
- PC-7 provisional readings: a live patch always spaces by Length and has no UVs of its own (cells blend the patch's corner UVs); Perpendicular, Parallel, Type 1/2 and Make UVs are greyed while Freeze is off. The first cell takes the patch polygon's number, the others follow the mesh's polygons; picking and component editing see the one patch polygon (as for Mesh Stack results), while the viewport draws the cells, so in Vertex mode the cells' points show too. Flip on a three-corner patch changes which corner collapses.
- PC-Q5 (provisional): a patch whose boundary curve was deleted (no open curve joins two neighbouring corners, by point or by position) is broken: it draws, renders and exports nothing, stays in the scene, and Freeze leaves it as it is.
- Kept from main: ends within 0.1 mm count as shared, so drawn curves (which have their own end points) still patch; the spec's "ends that only touch build nothing" is not applied. Each corner reuses the start point of the curve that begins there. Save Boundaries isn't an option: the curves always stay.

## Missing tools group 8: Replica family (G8-REPLICA-FAMILY v1) — 2026-11-21 (branch replicas, provisional)
- RP-Q1 (provisional): Snap Rotation rounds each random angle to whole 90° steps.
- RP-Q2 (provisional): Freeze Replicator puts one Mesh Instance per copy (Density's share) into the Replicator's group, named "proto (2)", "proto (3)", …; the Replicator and its point cloud (when it's in the same group) go; the group is selected.
- RP-Q3 (provisional): Point Source reads points only (Vertices); Surface mode isn't built. (2026-12-06: Surface built, see RP2-Q05.)
- RP-Q4 (provisional): Replica Source builds Active Item only; Specific Item, All Background Meshes, Mesh Layer Preset and Random Presets are listed greyed. Parent Selected puts the group under the replicated item. The path tools (Curve/Bezier/B-Spline Replica, Pen Replicate) have no Replica section yet and always use Active Item / Scene.
- Storage: each point is a copy's pivot; its rotation (XYZ angles, radians) and scale (mirror = negative X) are vector maps "Replica Rotation" / "Replica Scale" on the cloud. The placement's own rotation and scale go into the point, the prototype's own rotation and scale don't; Use Source Transforms on multiplies them in. Random values are uniform in ±range per point and channel from the Seed (Blender's Instance on Points + Random Value), applied on top of the point's transform; Uniform Scale uses Random Scale X for all axes. Default Seed 401.
- The evaluated scene shows copies as Mesh Instances (ids out of the document's range); picking ignores them. Viewport: wire boxes by default; the view's Replicators option (None / Selected / All) shades them. Cycles builds one render mesh per prototype and places copies by matrix (the session then shares one Cycles mesh); USD export always writes a Replicator's copies as a PointInstancer (mirrored copies stay Xforms). Native version 58 (live patches took 57).
- Mesh Paint Replica: one Replicator per stroke; with several background meshes each dab's pick is kept per point ("Replica Member" map, Replicator `members`). It's the Ctrl variant of the Mesh Paint button and a "Create Replicator" switch in its panel; Parent doesn't apply.
- Icons: the Replica buttons have no icons of their own yet (the Instance buttons in those flyouts have none either; Mesh Paint Replica borrows mesh-paint-instance). For the icon studio: replica-clone, curve-replica, bezier-replica, bspline-replica, pen-replicate, replica-scatter, replica-array, replica-radial-array, replica-mirror, mesh-paint-replica.

## Q and Esc as general keys (SC-078, SC-080) — 2026-11-21 (branch claude/project-thread-s4394q)
- SCQ-ESC-1 (provisional): SC-080 says Esc "cancels the current operation; else drops the selection", the bible (UIC-24, UIC-66) says Esc drops the active tool. Built as one step per press: a field edit cancels (UIC-51), menus/drags/background constraint/falloff as before, then over a view the active tool drops keeping its edit (Create cancels its scratch points), then the selection of the selection mode drops (`select.drop`, input-map "Drop Selection", one undo step). Esc acts only over a 3D view (UIC-70). Unclear: whether "cancel the current operation" should undo an applied tool edit instead of keeping it.
- SCQ-ESC-2 (provisional): `select.drop` takes no arguments yet; the name map's `type` and `mask` values aren't given.

## Missing tools group 9: Vertex Normal Tools + Guides (G9-VERTEX-NORMALS-GUIDES v1) — 2026-11-21 (branch vertex-normals-guides, provisional)
- VN-Q1 (provisional): Recalculate weights each polygon by area × corner angle (either off with Area / Angle Weighting), modelled on Blender's Weighted Normal; Sum Co-Planar Areas groups polygons within Coplanar Tolerance and adds their weights. With Full Weighting off, a corner whose largest coplanar group has more than 3× the next group's area takes that direction alone (Face Influence); on, the plain weighted average. High Quality Normals has no effect. Area and Full Weighting are linked as the spec says.
- The drawn and rendered normal map is the mesh's first (`normal_map_order`); the viewport and Cycles now read it where it sets a corner, so the tools' results show. Recalculate makes the map "Vertex Normal" (or the custom name) and puts a new map first.
- Harden modes as built: Vertices (Connected Verts: both ends selected), Edges, Polygons (outer border), By Angle (selected edges, all when none), UV Auto/Edge/Polygon Boundaries from the current UV map's seams (edges whose two polygons give an end different UVs). Harden with nothing picked is refused. Soften's plain button softens every edge.
- VN-8 Transfer Normals reads the source's shading normals (its map, else its smoothing) at the nearest surface point and writes every corner of each target point; World Space (on by default) turns the source's own map with it. Vertex Map Transfer accepts Vertex Normal now.
- VN-10 Spin's Offset defaults to 1; corner data (UVs, normals, weights, colours) moves with its points. Morph to Normals points each corner along the morph offset at its point (points that don't move keep theirs). Rename takes the custom name from Options (or `name:` on the line).
- VN-0: the palette is its own window (`layout.window hash:vertexNormalTools`), from Geometry ▸ Vertex Normal Tools... and an Edge-tab button beside Split Normals. A Model-toolbar button didn't fit without breaking the mode bar's layout (mode bar test), so it's on the Edge tab instead; text-only buttons until the icon studio makes them. Options save to vertex-normal-preferences.json; changing one re-runs Recalculate when the active mesh has a map.
- VN-11 Cage tab: not built (lowest priority); the tab says so.
- GD-Q1 (provisional): the Guides tool is a utility (Edit ▸ Snapping ▸ Guides, or `Guides`), so it takes the viewport while on; guides draw and snap with any tool. A drag draws the current guide as Two Points (start/end on the work plane, or snapped to a point) and turns Enable and Show on; a locked guide refuses. Planar Ray: Angle from the plane's first axis to its second (YZ: +Y→+Z), Distance 1 m by default. Guides draw as thin light-blue lines. Snap to Guide makes the guide a snapping target for every role (nearest point along it on screen). Ruler Array guides aren't in Operandi yet.
- GD-3: guides save with the scene (native version 59; replicas took 58).
- Icons for the icon studio: vertex-normal-tools, recalculate-normals, harden-normals, soften-normals, guides.

## Soft Move's own falloff (TP-19, Mug tutorial) — 2026-11-21 (branch soft-move-falloff, provisional)
- TP-19 (from Jason's tutorial walk-through, behaviour only): a tool row's falloff layer can say `at_tool = true` (factory-tool-presets.toml). The falloff keeps its fitted size (TP-17) but its centre goes to the tool's centre when the tool starts and on the first click (CS-10), so the falloff and the transform handle begin at one spot and are then edited apart. Radial and Cylinder only; Soft Move is the only row that uses it. Bulge (Radial, also waits for a click) keeps its fit to the selection's centre until Jason says otherwise.
- TP-19 view (provisional): a Radial or Cylinder falloff's Size handles draw as filled boxes in their axis colour (the Scale handles' shape), on top of the tool's handles, and take the press where they overlap a tool handle. The falloff's Centre and its per-axis handles give way to the live tool's handle under the pointer (with no live tool they behave as before), since a tool that brings its own falloff puts both centres on one spot. Unclear: whether later clicks away from the handles (CS-20) should move the falloff with the tool; built: only the first click does.

## Animation phases 1-2 (BEHAVIOR-TIME-KEYS, BEHAVIOR-TIMELINE) — 2026-11-22 (branch animation-time-keys, provisional)
- TK-Q01 Smooth Flat rule: inner slope = 1.5 × the slope through both neighbours, zero at a peak or dip, capped at 3 × either side's slope, then Fritsch-Carlson scaled if both ends of a segment lean in. Matches every TK-13 value; near-equal neighbours unprobed.
- TK-Q02 Auto / Auto Flat end keys point straight at their one neighbour (Smooth Flat ends stay flat).
- TK-Q03 Time Snap also snaps typed and scripted times (`operandi.time.set time:0.51` lands on a frame); off, any time is kept.
- TK-Q04 Auto Key Animated: an edit that the curve already gives at the key time adds no key (a transform tool's Drop after its drags were keyed). Auto Key All keys the selected items' changed channels only.
- TK-Q05 Discard (TK-41) is an undo step; Apply keys at the key time.
- TK-Q06 Reset puts transforms back to 0/1 and other channels to their rest value (the value before the first key).
- TK-Q07 Keyable channels: transforms, and number / on-off / choice / colour-component channels whose setter is a light, camera, item-common or transform edit; camera focalLength, focusDistance, targetDistance and fStop channels added (names provisional). Shader-layer channels are not keyable yet.
- TK-Q08 The Wrap end behaviour plays to the end, then stops back at the frame playback started on.
- TK-Q09 Shortcuts: `/`, `,` `.`, Shift+R and Shift+Y already belong to Turn, Zoom In/Out, Quick Align and Flex globally, so they are animation keys only in the Animate layout's keys (UIC-201). Ctrl+arrows are macOS Mission Control keys by default and may never reach the app.
- TL-Q01 The timeline is a bottom strip opened by the bottom bar's clock button and by the Animate layout, not yet a dockable panel kind (UIC-190..195).
- TL-Q02 Timeline pan is Shift+middle-drag, zoom the wheel over the ruler, until the reference gestures are probed (TL-15).
- TL-Q03 Paste of keys copied from one item into a scene where other items are selected goes to the first selected item's same channels; otherwise back to the same item ids. Paste Insert pushes later keys by the pasted span plus one frame.
- TL-Q04 Remove Frame never deletes or merges keys: a channel whose next key would land on the one before it doesn't move.
- TL-Q05 Playblast writes a PNG sequence (no movie encoder yet) and opens its first frame; the HUD isn't hidden yet. Render Frame Range writes `<name>_0000.png` into the project's renders/ folder, else ~/Pictures/Operandi Renders.
- TL-Q06 USD: TL-83's Animation option is a `scene.saveAs animation:on|off|current` argument; the File > Export dialog has no control for it yet (always on). Lights export intensity and colour samples; cameras focal length, apertures, f-stop and focus distance.
- TL-Q07 The Animate layout uses the Model toolbox set; an animation toolbox set (UIC-197) waits for its icons.
- Command names are Operandi's own (`operandi.time.*`, `operandi.key.*`, `operandi.marker.*`, `operandi.channel.select`, `operandi.anim.*`, `operandi.render.frameRange`, `operandi.view.playblast`): the name map has none (UIC-165).

## Forum gizmo report (2026-11-22)

- FG-Q01 Plane circles under a non-World action axis: the arrows follow the action axis but the circles stay flat in world planes (PH-21, provisional), placed at the arrows' corners, so they look skewed or edge-on away from the gizmo (forum screenshot). Options: (a) circles lie in their two arrows' plane and drag along those arrows; (b) world circles at the world-axis corners; (c) hide the circles unless the axis is World.
- FG-Q02 Selection and Local axes on a ring around a hole (a tunnel loop): the polygons' normals nearly cancel, and the small leftover picks the in-plane axes, so with uneven segments the gizmo spins around the tunnel direction by an arbitrary angle (an arch ring: 125°). Should a vote whose normals mostly cancel count as "no common normal" (Local: axes from the ring's shape; Selection: its current "indeterminate" message), and below what share?

## Graph editor, phase 3 (BEHAVIOR-GRAPH-EDITOR) — 2026-11-22 (branch animation-held, provisional)
- GE-Q01 Weighted handles: a weight scales the handle to `weight × a third of the segment` in time; weight 1 is exactly the plain (Hermite) curve. Weights run 0.01-3.
- GE-Q02 Slopes in commands and the query are per frame (`operandi.key.handle slope:`), as the graph shows them; curves store them per second.
- GE-Q03 Constant Smooth, Oscillate Smooth and Offset Repeat Smooth behave as their plain versions until the spec says how they differ. Linear extends along the end key's slope.
- GE-Q04 Cycle (GE-62) forces the last key to the first key's value and gives it the first key's out slope as its in slope.
- GE-Q05 Key Keeping Shape sets the new key and its two neighbours to Manual slopes (today's values), which keeps a cubic curve exactly.
- GE-Q06 Set Frame (absolute) moves the earliest selected key to the frame and keeps the others' spacing; ripple and per-channel linking aren't built.
- GE-Q07 Shown curves: the selected channels; with none selected, the listed items' animated channels. Normalised and Stacked map each curve's key range; Isolate shows the first selected key's curve.
- GE-Q08 Built 2026-11-22: Box Scale (GE-44), Ctrl+Shift+drag copies (GE-31), Ctrl+Alt+right-drag box zoom (GE-20), Speed view (GE-81), envelope presets (GE-83), Ctrl/Shift+wheel rows in Stacked (GE-82), clamped/overshoot hint (GE-X4), retime strip (GE-X5), In/Out slope pop-ups (GE-53), Animation Editors (GE-01).
- GE-Q09 Provisional: Box Scale Ctrl+corner drag scales time and value together about the opposite corner (no warp). Envelope presets are `.openvelope` files in Presets/Envelopes, listed in the graph's Presets menu; not yet shown in the Preset Browser and no drag-drop onto the graph. Overshoot hint is a ring on keys whose curve passes beyond both neighbours. Retime marks live in the editor only (not saved).

## Rig phase 4 (2026-11-23, branch graph-editor-resize)

- RG-Q01 Rig pieces are scene data (`Animation::rig`, native v62), not items; their channels key like any (`<piece id>:influence`). Settled 2026-11-23: they show in the Items list as rows under their item (rig-items-list), and in the Schematic.
- RG-Q02 The evaluated scene places each rigged item at its evaluated world as a root item (parent links are only in the document), so every reader (viewport, renders, export, picking) sees the rig; Item-mode handles sit at the evaluated place, and a transform tool on a driven channel is refused with "Driven by <piece>". Provisional.
- RG-Q03 RG-04 [OP]: a driven field greys with "Driven by <piece>" and shows the evaluated value (the rig's result under the item's parent).
- RG-Q04 RG-31 Affect X/Y/Z on rotations works on world XYZ Euler angles; Influence blends position and scale linearly and rotation by slerp. Provisional.
- RG-Q05 Direction with Up parallel to the aim falls back to world +X (+Z when the aim lies along X); measured RG-44 cases hit exactly. Axis X aims X with Y towards up; Axis Y aims Y with Z towards up. Provisional.
- RG-Q06 Path: Percent and Offset are fractions (1 = 100%); Wrap takes Percent modulo 100% (an exact lap lands on the end); smooth curves are sampled 24 steps per span for arc length. Provisional.
- RG-Q07 Ctrl/Shift+click forms (RG-26/27) are menu entries for now ("… (multiple)", Constrain > Remove); the Rig toolbox tab with live Ctrl/Shift labels comes with the rest of the Rig UI. Selection pick order: the other selected items in order, the active item last.
- RG-Q08 The "0 targets weigh nothing" and "Use Pivots" cases use the target's pivot point in its own space (`pivot.position`).
- RG-Q09 RG-50/52/53: the Channel Links window holds the relationship keys (driver value, driven value, Key, Delete Key) and the User Channels list and Add row; the in-viewport panel, prev/next arrows, the Graph button, the item properties' User Channels tab and the label drag of RG-54 (the command `operandi.rig.bindUserChannel` does it) come with the Rig UI pass. Provisional.
- RG-Q10 RG-52 relationship curves key the driver's value as the curve's time (seconds); smooth-flat and hold-outside as TK-12/13.
- RG-Q11 RG-60 Expression: inputs are named wires (`in.<name>`), `time` (seconds) and `frame` built in; an expression with a syntax error is refused when typed and, if loaded, outputs 0 with its error in `operandi.rig.query`. The error's red field and position marker come with the Rig UI pass.
- RG-Q12 RG-61/62: Blend, Min, Max and Index are piece channels, overridden by a wired input of that name; Switch picks the inputs in name order.
- RG-Q13 RG-63: every item has read-only `world.pos/rot/scl.X..Z` and `local.*` channels for links and modifiers to read; worlds are the document's (before the rig), so reading them never loops. Matrix-typed compose/decompose nodes aren't built (Operandi has no matrix channels yet).
- RG-Q14 §8 Bake keys pos/rot/scl on every frame of the range (angles kept continuous) and disables every piece on the baked items; driven non-transform channels aren't baked.
- RG-Q15 RG-70..72: the Schematic is Operandi's own small node view (the shader node view is built on the shader tree's board and doesn't fit items): automatic columns (drivers, pieces, driven), nodes dragged by hand aren't saved, items appear when a piece uses them or with Add Selected Item. Constraints are wired from Animate > Constrain; the Schematic wires links and modifiers and deletes wires and pieces.
- GE-Q08 Not built yet: Box Scale tool (GE-44), Ctrl+Shift+drag copies (GE-31), Ctrl+Alt+right box zoom, Link related keys (GE-42), Speed view (GE-81), envelope presets (GE-83), stacked-row wheel stepping, clamped hint (GE-X4), retime tool (GE-X5), the in/out slope pop-ups (the menu and presets cover them).

## Statistics panel (BEHAVIOR-STATISTICS, development/specs/statistics-panel) — 2026-11-23 (branch statistics-panel, provisional)
- STAT-Q01 Drawn (GPU) Active/Background show triangles, the GL readout's own unit (the spec says polygons; reusing the readout was asked for).
- STAT-Q02 "Flat" edges and "Flat with a neighbour": the two polygons' Newell normals within 0.01° (they share the edge, so that puts them in one plane). Not flat uses the Flatten tools' rule (1e-12 of the extent, Q5); no preference added, since Flatten has a rule, not a setting.
- STAT-Q03 Filter row dropped (Jason, 2026-11-23: Modo-style panel); acceptance check 7 not built.
- STAT-Q04 Open groups are saved per user (statistics-panel.json in the data folder), not per layout.
- STAT-Q05 Polygon and edge counts: an edge's polygon count is its distinct surface polygons (lines don't count; a two-point polygon counts once); one-point polygons have no edge. Vertex polygon counts include lines.
- STAT-Q06 With no selected mesh in a component mode every shown mesh is counted, and + makes the meshes it selects on active. Items count every item; hidden items too.
- STAT-Q07 Rename and Delete of parts and materials reach every mesh and the Shader Tree's group masks; sets, maps and smoothing groups only the counted meshes. Renaming onto a name in use is refused; "Default" can't be renamed or removed. Clear works on weight, UV, morph and colour maps; Normal maps refuse.

## Python scripting preview (2026-11-22, branch python-scripting)

- PY-Q01 A whole script is one undo step (UIC-227), named "Script <file>" / "Console: <line>"; `undo_group` names a step inside it. Provisional: the script's lines show in the History tab as their own lines (source script), not yet as sub-commands of the script's line.
- PY-Q02 `operandi.run` reports what the line's Command History record says (`ok` and its message). Commands that report a failure only on the status line (not `last_failure`) read as success; the hardening branch's undo-reporting work covers the same gap.
- PY-Q03 In the running app, `python_run` (MCP) runs on the bridge's headless path (headless commands, all-or-nothing like other bridge calls); the console and Run Script… use the app's full typed-line path.
- PY-Q04 The Script Console is a floating window (UIC-183) from System > Script Console; no shortcut yet. Console lines are one statement (echoes its value) or a block.

## Rig phase 5 (2026-11-23, branch graph-editor-resize)

- SK-Q01 Setup mode is a view state of the scene (`Animation::setup`, never saved); undo and redo keep it as it is, like the current time. Setup values are each animated channel's `rest`; unanimated channels' own values are their setup values. Constraints still evaluate in setup mode; the skin shows the rest shape (SK-51).
- SK-Q02 SK-03 Restore Setup throws away the channel's keys (its edit values) and puts the setup value back; Item to Setup copies the value shown now into the setup value. Provisional.
- SK-Q03 SK-15 numbering: the number counts per name and side (Joint1, Joint1_L, Joint1_R); a mirrored pair shares its number. A joint on the mirror plane gets no suffix and no mirror. Provisional.
- SK-Q04 SK-16 the Axis (roll) is chosen as near as it can be to perpendicular to world up (Z up when the bone is vertical); a leaf keeps its orientation. Provisional.
- SK-Q05 SK-10 a drag after the click moves the joint in the plane through it facing the view; SK-18 shape: three rings a tenth of the bone long (a fixed screen size for leaves) and a four-sided bone. Provisional.
- SK-Q06 The skin's MeshOp id is Operandi's own (`operandi.skin.item`); the name map has none. Provisional.
- SK-Q07 Bind pose = the joints' setup pose, read from their channels' setup values (bound joints get setup channels with no keys); constraints and targets don't count in it; the mesh item's own placement is today's, so moving the mesh item alone doesn't deform it. World off is stored but acts as on. Provisional.
- SK-Q08 Sharpness raises each weight (relative to the point's strongest) to the power 2^Sharpness before normalising; a Smooth influence curves its weight with 3w²−2w³. Provisional.
- SK-Q09 Bind: Distance weights are (nearest distance / this bone's distance)^k with k 2/4/8 for Low/Medium/High; ties go to the child bone; a point seeing no bone in Visible takes its nearest; Heat's joints-inside test counts surface crossings along one ray; map names are the joints' names; the skin goes to the bottom of the stack. Provisional.
- SK-Q10 Weight tools: Mirror copies the + side to the − side by default, matching within 0.0001; Split gives on-plane points half to each side and removes the original; Merge adds capped at 100% and removes the source; Transfer takes the nearest source point's weights (not the nearest surface point); Adjust Weights is a command (additive or set) until its drag tool lands. Provisional.
- SK-Q11 UsdSkel: joints aren't written as Xforms (the Skeleton stands for them); the stage's /root becomes the SkelRoot; on import the mesh's own placement stands for geomBindTransform, joints' setup pose is the bind transforms, and every joint channel that changes across the SkelAnimation samples gets a key at each sample. Provisional.
- IK-Q01 Apply IK outside Setup is refused ("Apply IK needs Setup mode…"), like Bind (SK-02); the spec says to apply in Setup but not that it's refused. Provisional.
- IK-Q02 IK-02 hierarchy: `<root>_IKRoot` takes the chain root's place under its parent and holds the root joint and the goal. Provisional (spec [probe]).
- IK-Q03 IK-07 Soft is a fraction of the chain's reach (0.1 = the last 10% eases in, exponential); IK-08 stretch ratio 1 + Scale Factor·(distance/reach − 1), shared by Base and Mid amounts; End amount is stored but a two-bone chain has no third bone. Provisional.
- IK-Q04 IK-06 the created pole sits one first-bone length out from the middle joint on the bend side, under the IK root group. Provisional (spec [probe]).
- IK-Q05 FABRIK: a straight chain first leans its inner joints 0.1% of the chain length towards the pole (else it can't pick a side); with Root Locked off only the backward pass runs; Twist Spread shares the goal's turn about the end bone (against its rotation at Apply) evenly over the bones. Provisional.
- IK-Q06 Limits are on the joint's local rotation channels (its rotation order, relative to its parent), so a two-bone knee's limit adds to its rest bend; the soft wall is the last 10%×strength of the range (two-bone and chain use strength 1 until full-body's Limits Strength); Limit FK clamps after each recorded edit; the fan is drawn about the parent's axes. Provisional.
- IK-Q07 Switch: when Blend has no keys yet, its old value is keyed one frame before the switch too, so earlier frames keep their pose; to FK keys every chain joint's position and rotation; Select Switch Channels selects the items (no channel sets yet); Disable IK needs Setup mode. Provisional.
- IK-Q08 Full-body IK: the solver is a rig piece on the root (no separate solver item); goals made by Add Goal are top-level items; pins (tasks with no goal) take priority and goals act in what the pins leave free, so a far goal can't drag a planted foot; each step's error is clamped to 10% of the hierarchy's size and the whole step scaled so no joint turns more than 0.2 rad (or moves 5%) at once; Tolerance is in millimetres (×0.001 m, and ×0.001 rad for orientations); Precision sets the damping (λ = 0.1/Precision). Provisional.
- IK-Q09 Pose tool: other IK solvers are left out of the drag's solve (the hierarchy moves as plain FK, the answer written into its channels); "screen space" drags in the plane through the joint facing the view, Ctrl+drag on the work plane; Shift twist is 0.5° per pixel; each frame of a drag re-solves from the press. Provisional.

## Character rig, ACS milestone 1 (2026-11-23, branch claude/project-thread-cezhnf)

BEHAVIOR-ACS-FEATURES v1 (ACS-xx there; ACSF here so they don't clash with the action centre's ACS-Qn). Piece internals are the builder's design until spec v2 (Jason, 2026-11-23).

- ACSF-Q01 ACS-01 what each context shows: Guide shows the rig's guides and hides its joints; every other context shows the joints and hides the guides. Animate shows the bind joints too until controllers exist. Meshes are never hidden by a context. Provisional.
- ACSF-Q02 ACS-02 Setup mode: every context but Animate turns Setup mode on (guides and the bind skeleton are setup state); guide, option and build commands run in Setup mode and then put it back as the context wants. Provisional.
- ACSF-Q03 ACS-31 guide symmetry: after any edit that moved guides, the side whose guides moved leads (the left when both did) and the other side's guides become its mirror across the rig root's YZ plane; centre guides are put on that plane. Live drags follow in the preview too. Provisional.
- ACSF-Q04 ACS-22 module options (vertebrae, neck joints, twist joints) are one set for the rig, shared by both sides of a mirrored pair. Lowering a count that would delete bound joints is refused ("unbind it…"). Provisional.
- ACSF-Q05 ACS-23/25 serial pieces: vertebrae and twist joints sit evenly in line along the line between two guides, as joints of the chain (so they take weights), not yet twist-spreading drivers; that waits for controllers. Provisional.
- ACSF-Q06 ACS-34 Fit Guides to Mesh: the rig root goes to the mesh's floor at its bounds centre, Reference Size becomes its height, guides go to the Biped template, then each is centred inside the mesh by rays: spine and head front to back, arm joints up-down and front to back, leg joints across (from their own side) and front to back, the head top, fingertip and toe tip to the mesh's surface. Assumes a T pose facing +Z with the character's left on +X. Provisional.
- ACSF-Q08 ACS3 port phase 2 step 1 (`acs3_controllers.rs`): FK controllers follow ACS3's Biped preset for which joints have one, their names, chains and shape kinds; their sizes are ours. ACS3 drives its spine with Upper and Lower controllers through a spline and its shoulders by an aim target; here both are plain FK (Hips, Vertebra Tweaks, Upper; Shoulder Base) until the spline and IK steps (the spine since step 2, ACSF-Q09). Joints follow by a Transform constraint holding the rest offset. A controller drag turns it about the view direction. Provisional.
- ACSF-Q09 ACS3 port phase 2 step 2 (`acs3_spline_spine.rs`, from the Biped preset's Spine rig): Lower at Vertebra 1 (turned like the hips bone, the Hips under it) and Upper at the chest; vertebra points blended between them by two smooth falloffs over the Vertebra 1 to chest distance, each output aimed at the next point with a deformed up point, the chest output turned with Upper, lengths kept. Ours: "smooth" read as smoothstep (3t²−2t³); the two influences blended linearly by a Position Constraint on two pins, where ACS3's normalizing folder blends by dual quaternions (differs only when Lower and Upper turn far apart); controller box sizes halved from the preset (reference size 2). Stretch, Isolate Orientation and the Spine panel wait for the stretch-and-panels step. Provisional.
- ACSF-Q10 ACS3 port phase 2 step 3 (`acs3_ik.rs`, from the Biped preset's Leg and Arm rigs): IK legs on and arms off by default; the reverse foot RevHeel > RevFootTip > RevFootBall > ankle goal, RevFootToes under RevFootTip; knee pole in front of the knee, elbow pole behind; Hand_IK at the wrist. Built as the two-bone IK solver on each limb's FK controller chain plus Rotation constraints (foot or hand to its goal, toes to RevFootToes). Ours: pole distances (0.36 and 0.3 of the reference size), shape sizes; bank pivots, foot twist, knee orientation and IK stretch wait for the stretch-and-panels step. Provisional.
- ACSF-Q11 ACS3 port phase 2 step 4 (`acs3_ikfk.rs`, from `rs/ikfk.py`): a limb's switch is its IK amount (the two-bone IK's Blend and the end and toes controllers' Rotation Influence); matching on by default (to FK: FK controllers take the posed IK worlds; to IK: the hand IK controller, or the reverse foot moved by its heel, puts the goal on the FK end, and the pole goes to the middle's bend side at its old distance). In Animate a limb shows only its mode's controllers. Ours: the switch sets values, not keys (ACS3 keys both modes at the switch frame); toggle picks IK below 0.5. Provisional.
- ACSF-Q12 ACS3 port phase 2 step 5 stretch (`acs3_stretch.rs`, from the Biped preset's `*Stretch (Ctrl)` items): a Leg or Arm Stretch's Z scale lengthens both of the limb's bones (it moves the middle and end controllers out along their rest offsets; ACS3's leg wiring lengthens the thigh) and its X/Y scale squashes the two limb joints (their Transform constraints' scale offset, so twist joints squash too and controllers keep their size); Neck Stretch lengthens the neck segments and moves the head out; Head, Spine Hips and Spine Chest Stretch scale their joint; Root Stretch scales the Root controller (it follows the Root by Position and Rotation constraints instead of hanging from it). Stretch controllers hang from the controller of their part, at the middle of its first bone. Shoulder, hand, finger, jaw and eye stretch aren't made. Cylinder sizes are the preset's halved (reference size 2). Provisional.
- ACSF-Q13 ACS3 port phase 2 step 5 panels (`acs3_panels.rs`): Leg, Arm, Spine, Neck and finger panels with ACS3's channel names and defaults, except SoftIK, which defaults to 0 (ACS3: 0.01; Operandi's two-bone Soft eases the last share of the reach, so 0.01 moved the rest pose); the arms' IKFKBlend starts at 0 (FK) as before. IKFKBlend links to the two-bone Blend and the hand/foot/toes Rotation Influence; a rig built before panels keeps its pieces' Blend and Stretch as the panel's values. IndControllersVisible off hides that neck's or finger's segment controllers in Animate. Spine StretchAmount is the Influence of Position constraints pulling each spine output after the first (and the chest's) onto the point it aims at. Panel places and sizes are ours. Not made: Base (its only channel is CycleMode), Head, Shoulder and Eyes panels, IsolateOrientation, AutoSteppedBlending, the head's targeting channels. Provisional.
- ACSF-Q14 ACS3 port phase 2 step 5 twist (`acs3_twist.rs`): a Twist Constraint on each limb joint and twist joint turns it about its own bone by Amount times the twist of a source controller in a reference frame (swing-twist split about the rest bone). Upper sections (thigh, upper arm): source its own controller, reference the controller above; the joint takes Auto x (Minimum - 1), so at Minimum 0 it doesn't twist. Lower sections (shin, forearm): source the foot or hand controller, reference the section's controller; the joint takes Auto x Minimum. Twist joint i of n adds Auto x (Maximum - Minimum) x i/n on top of its section joint, so the last one has the Maximum. Manual Twist isn't wired. Provisional.
- ACSF-Q15 ACS3 port phase 2 step 5 reverse foot (`acs3_ik.rs`): RevHeel > RevFootTip > BankInner > BankOuter > BallDriven > RevFootTwist (Ctrl) > ankle goal, with RevFootBall (Ctrl) and RevFootToes (Ctrl) under the tip. RevFootBall's local rot.X, when positive, turns BallDriven (heel lift); its rot.Z splits by max/min onto the bank pivots, the side lifting the outer edge rolling on the inner pivot on both feet (ACS3 assigns min to inner, max to outer; the sign mapping is ours). The ball's negative rot.X (ACS3 sends it to the toes) does nothing yet. KneeOrientation (Ctrl) is a ring at the knee round the hip-to-ankle line; its turn from rest (rot.Z) is the two-bone Orient. Provisional.
- ACSF-Q16 ACS3 port phase 2 step 6 space switching (`acs3_spaces.rs`, from `rs/controller_dyna_space_op.py`, `servers/rs_cmd_controller_dynaSpaceUtil.py` and the Biped preset's `rsacAnimationSpace`): a Dynamic controller gets a Dynamic Parent piece (World = 0, Default = its own parent = 1, added parents after); switches are compensated. Build Skeleton makes the IK hands, RevHeel (our ikHeel) and the arm and leg poles Dynamic, and puts every switcher back on Default with the offset that keeps the built place; it keeps added spaces and a controller made Fixed. DECIDED (Jason 2026-12-02): unlike ACS3 (only an Animated space switches), an unanimated space switches too (one choice for the whole shot) and an Animated one keys every switch, stepped, with its offsets. Removing a space that isn't animated goes back to Default in place. Base_Main and the head aim target are Dynamic in the preset but not ported yet. The rest is provisional.
- ACSF-Q30 ACS3 port bind tools (`acs3_bind.rs`, from `rs/bind.py`, `rs/bind_meshes_op.py`, `servers/rs_cmd_bind_*.py`): the rig keeps a list of bind meshes (native 86); Assign doesn't freeze the mesh's transform as ACS3 does (Operandi's skin works in the mesh's own space) and doesn't ask: a script passes autoUnbind to unassign a bound mesh. Bind with nothing selected binds the assigned meshes not yet bound; Bind, Bind from Maps, Copy and Transfer add what they bind to the list. Provisional.
- ACSF-Q31 Unbind keeps the weight maps by default (ACS3's backupWeights); ACS3 copies weight-container maps back to joint-named maps, which Operandi doesn't need (its maps are already named after the joints). Bind from Maps matches a joint to a map given as role=map, else named like the joint, else like its role, ignoring case; ACS3 reads a bind map stored on the mesh and edited in a popup per joint, which isn't built (the `operandi.acs.bindMap` query shows the matches). Provisional.
- ACSF-Q32 Transfer Bind samples in world space (ACS3 transfers in local space, after Assign froze the meshes) with Transfer Vertex Map's Distance or Raycast; Copy and Transfer leave out joints whose map is missing or empty on the target (ACS3's skipUnusedDeformers, always on). Provisional.
- ACSF-Q33 Mirror Weights mirrors across the rig root's YZ plane (ACS3 turns on its host's X symmetry and uses a compiled mirror command, whose rules aren't readable): points pair within 0.1 mm; every map on the away side is rebuilt from its twin's map on the from side, both left and right joints' maps, and centre maps are made symmetrical; points on the plane keep centre weights and copy side maps from their twin. Topology symmetry (ACS3 symType 1) isn't built. From the right by default, as ACS3. Provisional.
- ACSF-Q34 Optimize takes joints with a missing or empty map out of the skin and keeps the maps; if every map is empty it refuses. Select Deforming Joints selects the skin's joints with any weight (ACS3 selects every connected effector). Provisional.
- ACSF-Q35 ACS3 port rigid meshes (`acs3_attach.rs`, from `rs/attach_*.py`): Attach Rigid Meshes uses a Transform constraint with the rest offset (ACS3 parents the item into the rig's attachment set and merges it into the bind mesh when asked); the merge-into-bind-mesh option isn't built. The joint is the last picked joint, or given by id or role. Provisional.
- ACSF-Q36 Bind Proxies gives each polygon to the joint with the most summed weight on its points (ACS3 partitions by weights the same way, but can also keep proxies as one mesh with rigid parts); proxies are new mesh items in world space attached as rigid meshes. Box Proxies are boxes from each joint to its first child joint, 0.3 of the bone's length across, square to the joint's X axis; end joints get none. Provisional.
- ACSF-Q37 Resolutions (ACS-13, from `rs/resolutions.py`): a rig keeps named mesh sets and a current one; showing one hides meshes that are in other sets only (meshes in no set always show); no current one shows all. The first proxies make "Default" from the bind meshes. Hiding is by the rig, not the items' own visibility, so an item's eye is untouched. The Rig tab only switches Default/Proxy/All; adding and renaming sets is command-only for now. Provisional.
- ACSF-Q40 ACS3 port phase 3 retarget solve (`acs3_retarget.rs`): ACS3 hands the solve to Modo's Full Body IK retargeting; ours gives each linked controller its source joint's world turn since the rest pose (`R = S(t)·S0⁻¹·C0`), solved parent first, and keys rotation on every linked controller and position on the Root only. Finger seg2/seg3 keep only their local X turn (ACS3's hinge joints). Provisional.
- ACSF-Q41 Retarget root: the source root drives the Root controller so the hips land where the source's hips do, scaled by the ratio of the two hip heights (ACS3's `CRoot` → `Root_Main`). Provisional.
- ACSF-Q42 Retarget spine: the spline spine takes the source's chest on Spine_Upper and leaves the vertebra Tweaks alone (ACS3's Retarget Biped has an FK spine, `CVertebra_1/2` unlinked). Provisional.
- ACSF-Q43 Retarget Bake switches the arms and legs to FK first (the bake keys FK controllers); ACS3 does the same through its FBIK setup. Range defaults to the current range; at most 100 000 frames. Provisional.
- ACSF-Q44 Retarget source names: the key drops underscores as well as spaces (ACS3's comment says so, its code drops only spaces). Retarget map files are Operandi JSON (`{"operandiRetargetMap":1,"links":{role:name}}`); loading matches the exact name, then the key. Not ported: the retarget skeleton items and their visibility/lock commands, the 3-joint spine option, live preview, world offset for character-space controllers. Provisional.
- ACSF-Q45 ACS3 port phase 3 presets (`acs3_presets.rs`): the file is Operandi's own JSON (`.rigpreset`), not a Modo assembly; values keyed `role:channel`. Thumbnails not ported. Provisional.
- ACSF-Q46 Pose preset mirroring is geometric: each controller's turn and move since rest is mirrored across the rig's X = 0 plane onto its twin (ACS3 flips channel values, which needs zeroed controllers; ours keep rest turns in their channels). A one-sided pose loaded with the other side's controller selected lands mirrored (`mirror:auto`). Provisional.
- ACSF-Q47 Action preset loading replaces the curves of the channels it holds (ACS3 makes a new action; Operandi has no actions yet). A Guide preset doesn't carry rig options, so guides a rig lacks are skipped. Provisional.
- ACSF-Q48 ACS3 leftovers batch 1 Isolate Orientation (`acs3_isolate.rs`): the Spine (on Lower and Upper), Neck, Head, Leg, Arm and finger panels' IsolateOrientation turns the space of the module's first controller towards the rig root's turn (ACS3: the Base's), about that controller's rest place, keeping the rest turn between them. The rig root stands in for Base_Main, which isn't ported. Provisional.
- ACSF-Q49 ACS3 leftovers batch 1 Manual Twist: `<Section>ManualTwist` (an angle) is added to the section's twist and spread like the auto twist (Minimum on the section joint, Minimum to Maximum along its twist joints), with Auto Twist on or off; ACS3's exact wiring sits inside its leg and arm assemblies. AutoSteppedBlending (default 1, ACS3's) makes the IK blend `b·(1−s) + floor(b)·s`, so with it on a limb is FK until IKFKBlend is 100%. Arms get SoftIK too (ACS3 has it on both limbs; default 0 as in ACSF-Q13). The Base panel carries CycleMode, which nothing in the Biped reads (ACS3 the same). Provisional.
- ACSF-Q50 ACS3 leftovers batch 1 stretch controllers: Shoulder_Stretch and each finger's Stretch lengthen their chain by Z and squash it by X/Y (like the neck's); Arm_HandStretch, Jaw_Stretch and Eyeball_Stretch scale their joint (like the head's). Their sizes are ours. The Eyes controller's stretch waits for the Eyes controller (head and eye targeting, batch 2). Provisional.
- ACSF-Q51 ACS3 leftovers batch 2 (`acs3_aim.rs`), shoulder targeting: ACS3's Shoulder is an Aim At Joint that always aims at Shoulder_Target. Ours has a Shoulder panel **Targeting** channel defaulting to 0 (plain FK), so retargeting and presets that key the shoulder's FK controller keep working; set it to 1 for ACS3's behaviour. Pin To Target and Auto Stretch Amount follow ACS3. Provisional.
- ACSF-Q52 ACS3 leftovers batch 2, head targeting: Targeting turns the head from its FK turn to look from the head's base to Head_TargetMain (no separate TargetBase item), up from Head_AimUpVector, rolled by Head_TargetBank's Z; Stepped Blending is `t*(1-s)+floor(t)*s` like the limbs'. Pin To Target slides the head so its tip lands on the target; Stretch Amount scales its length. The targets' rest distances (3 head lengths in front, up vector 1.5 above) and the shapes' sizes are ours. The shoulders' targets hang from the chest and the eyes' from the head; the head's follows the Base (batch 2b, ACSF-Q54). Provisional.
- ACSF-Q53 ACS3 leftovers batch 2, Eyes controller: EyesController_FKMain turns both eyeballs (each eyeball's space takes the controller's turn, keeping its rest offset); its target sits 2 head lengths in front (ACS3's TargetRestDistanceFactor). Targeting, Stepped Blending and Isolate Orientation work as on the head; Pin To Target and Stretch Amount have no joint to act on, as in ACS3's Biped, and do nothing. The Eyes controller's stretch (deferred in ACSF-Q50) is still not built. Provisional.
- ACSF-Q54 ACS3 leftovers batch 2b (`acs3_base.rs`), Base_Main: the top controller, on the floor at the rig's place; the Root hangs from it, the Base panel rides on it, and Isolate Orientation and the head's target follow it (ACS3's rig space). It and Head_TargetMain start Dynamic, as in ACS3's Biped. Drawn as a ring (ACS3's is an arrow plus a ring; the size is ours). A rig built before it gets it on its next Build Skeleton. Provisional.
- ACSF-Q55 ACS3 leftovers batch 2b, Space drop-down: ACS3's Space Switching Tools popover holds `rs.ctrl.setDynaParent ?` (and a Draw toggle, not ported). Ours is a drop-down row on the Rig tab under the space flyout (an `acs.spaceField` widget until forms get a Choice control), greyed with a reason when the selection has no Dynamic controller (UIC-117). Provisional.
- ACSF-Q56 ACS3 leftovers batch 3, topology mirror: Mirror Weights `symmetry:topology` (ACS3 `rs.bind.mirrorWeights symType:topology`) pairs points by Operandi's own topology symmetry walk (`symmetry::topology_counterparts`) across the rig's YZ plane, the mesh's points taken into rig space; points it can't pair are left alone. On the Rig tab it is Mirror Weights' Alt+click (ours). Provisional.
- ACSF-Q57 ACS3 leftovers batch 3, Merge Rigid Meshes (`acs3_merge.rs`, ACS3 `mergeRigidOrProxyMesh`): ACS3 only merges while baking; ours is its own command (`operandi.acs.mergeRigid`, Rig tab Attach flyout). It merges into the shown resolution's first bound bind mesh (ACS3 makes an empty 'Rigid Meshes' bind mesh when there is none; ours refuses), adds the joint to the skin when missing (map named after the joint), and deletes the merged rigid meshes. Provisional.
- ACSF-Q58 ACS3 leftovers batch 3, Resolution drop-down (ACS3 `rs.bind.resolutionPopup`): the Rig tab's Resolution field (`acs.resolutionField`, after the Attach flyout) lists the selected (else newest) rig's resolutions plus All; a pick runs `operandi.acs.resolutionSet`. Greyed when the rig has no resolutions. Provisional.
- ACSF-Q59 ACS3 leftovers batch 3, Bind Map dialog (ACS3 `rs.bind.mapBindLocator`): ACS3 keeps a per-mesh joint-to-map table edited by one popup per bind locator; ours keeps no table (no file format change) and edits the picks in one scrolling dialog (Shift+click Bind from Maps, `operandi.acs.bindMapDialog`), each joint starting at the name match. OK runs one `operandi.acs.bindFromMap` naming only the changed joints; `role=` (empty) is ACS3's (none). The dialog draws the shared dialog's parts itself because form dialogs can't scroll (UIC-81..85 kept). Map names with commas or `=` can't be given. Provisional.
- ACSF-Q60 ACS3 leftovers batch 4, full-body retarget solve (`acs3_retarget_reach.rs`): ACS3 bakes through Modo's Full Body IK; ours adds, after the turn solve (ACSF-Q40), a two-bone reach on each fully linked FK arm and leg: the ankle moves from its rest place as the source's ankle moves from its own, scaled by the hip heights (ACSF-Q41's scale), and the wrist sits from the shoulder in the source's direction at the same share of the arm's length. The bend stays in the limb's current plane (else the source's), out of reach goes straight, and the hand and foot keep the source's world turn. Default `solve:fullBody`; `solve:rotations` is the old turns-only bake. No balance, spine or floor-contact solving. Provisional.
- ACSF-Q61 Retarget Biped (lane 2a, spec RB-01..RB-06; `acs3_preset_retarget_biped.rs`, `acs3_retarget_root.rs`): guides, modules and plugs come from ACS3's presets; controller looks reuse the Biped's sizes except Root Main/Hips, Chest and Shoulders (spec sizes halved for reference size 2). Not built yet: the Hips' translation lock (it can still be moved), the Spine's Bend and Stretch controllers and IndControllersVisible (RB-Q1), the Chest/Shoulder Secondary and Stretch controllers (RB-05), and the std.joint properties. The Spine option is 2 or 3 segments (the retarget skeleton maps Vertebra 1..3 onto them); a guide past the count stays and is unused. Fit to Mesh centres the Root and Chest front to back. Provisional.
- ACSF-Q62 Retarget Biped IK space (`acs3_ik.rs` goal_space): the IK feet, knee poles, IK hands and elbow poles hang from the Base controller, because the Retarget Biped's Root Main sits at the pelvis and moving the body must not drag planted feet. ACS3 places them through each limb's space switcher; which space it starts in was not read. The Biped keeps them on its ground Root. Provisional.
- ACSF-Q63 Retarget Biped retarget skeleton (`acs3_retarget_skeleton.rs`, RB-06): ACS3 adds RetargetRotation/RetargetPosition transform items to each mapped controller; ours is one Retarget Drive piece per controller (two on the Root), which turns it by its retarget joint's turn from the rest measured at Attach, before the controller's own turn, scaled by Blending x the part's weight. The skeleton hangs from the Base; with a two-segment spine Vertebra 3 is left out and Vertebra 4 hangs from Vertebra 2. The Root's move is taken in its joint's parent space and added to the Root controller's place. Ring sizes are ours. Shoulder Base drives the shoulder controller, FootToes the toes controller. IK limbs ignore the skeleton. Provisional.
- MOD-Q01 Auto Rig module commands (lane 2f, `acs3_module_commands.rs`): `operandi.acs.moduleAdd` makes only the simple kinds (Joint, Adv Joint, Aim At Joint, FK Chain) with guides above their socket (ACS3 drops a saved module from its library); Spine, Arm and Leg come from duplicating or mirroring one the rig has. Deleting follows ACS3 (a right, lead-side module takes its left twin; plugged modules are disconnected). Renaming an arm, leg, spine or head turns off its built-in features (IK, stretch, panels), which still find the Biped's parts by name. Reset Guides only knows the preset's guides. Commands only; the Rig tab panel comes later with the UI owners. Provisional.
- MOD-Q02 Rig presets (`.rigpreset`, kind rig): Operandi's JSON holding the module list, the options, guide values and guide parents, not ACS3's `.lxp`; loading replaces the rig's modules and guides (adds and removes guides), then Build Skeleton applies it. Provisional.
- ACSF-Car-Q01 Path Car (lane 2e): with a long straight or closed curve, bring Offset to 100%, then change the front steering offset and seek backward through a bend. Confirm the endpoint clamp and tangent/up frame, the bank scale on a non-24 fps scene, and one wheel revolution at exactly 2π times the guide radius. The provisional rig clamps to one lap, uses the path item's Y as up, and banks from the preset's 1/24-second look-ahead. Body controls use standard locator outlines and the path uses the Properties slider. The source's viewport drag regions, transform locks and speed readout are pending.
- BVH-Q01 BVH import units: BVH has no unit; a rest skeleton taller than 10 file units is read as centimetres (status says so), otherwise metres. Provisional.
- BVH-Q02 BVH import timing: the scene takes the file's frame rate (rounded to a common rate) and its range; joints get the rotation order of their channel list and keys in radians on every frame. Provisional.
- ACSF-Q07 ACS3 port phase 1 (`acs3_biped.rs`, from ACS3's own source): ACSF-Q03 for the ACS3 Biped follows ACS3 (right guides drive their left twins, the whole matrix mirrored) when both sides or only centre guides moved; the moved side still leads when only one did. ACSF-Q05 follows ACS3: twist joints are leaves of their limb joint at i/(n+1), turned like it. Still ours: extra Neck Joints spread from Neck Seg 1 to the Head Base (ACS3's Biped neck has none), and Fit to Mesh's per-guide rays (ACS3 fits by hand; thigh guides, being the hip joints inside the pelvis, are only centred front to back); face, eye, finger and foot-pivot guides keep their template places relative to their parent. Provisional.

- RG-Q90 Items list rig rows (rig-items-list): a piece row selects its item and stays marked; renaming stores the piece's own name (`operandi.rig.rename`, empty = the kind's label); the eye column is the piece's Enable; IK pieces delete with Remove IK. A skin row (SK-36) opens to its joint influences; its menu has Enable, Bake Weights, Duplicate and Freeze, Delete (Unbind, Setup only); Rename, Duplicate and plain Freeze (which must ask first) aren't there yet. Provisional.
- RG-Q91 Flaky under load: `rig_phase4::rg06_only_items_downstream_of_a_change_are_evaluated` asserts a debug-build frame time (200 constrained items under 41.7 ms); with the Mac busy (load average ~53, 2026-11-23) it measured 45.9 and 56.6 ms and failed, and passes when the machine is quiet. Left as it is for now; the fix is to time the release build (or count evaluations instead of milliseconds). Open.
- RG-Q92 Pick order (rig-pick-order): the last picked item is the primary and `also` holds the earlier picks oldest first (`Scene::picked_items`); rig commands read that order. Visible changes: Ctrl/Shift-click makes the clicked item active (Properties, gizmo, active mesh); Items-list Shift range makes the clicked end primary (was the anchor); removing the primary promotes the most recent pick (was the oldest); bridge `select` mode item add:true now adds (it replaced). Merge, Parent to Group Locator and New Group keep first-pick order; a light edit spreads to the selected lights whichever of them is edited. Provisional.

## LXO scene import: hierarchy, animation, rig (2026-11-23, branch lxo-animation-import, provisional)

From a real Modo 17.1 scene that wouldn't open (a user's file, never in the repo). Written from the file layout only; no Modo behaviour was observed.

- LXO-AN-Q01 Modo `locator` and `groupLocator` items both import as Group Locators (Operandi's one transform-only item); their draw shape, size and inherit channels aren't read. `meshInst` becomes a Mesh Instance of the mesh its `source` link names. Provisional.
- LXO-AN-Q02 A transform stack with more than one item of a kind (a "Zero" rotation beside the core one): the `type core` item gives the value; others are left out, noted only when not identity. Shear items aren't read (noted when any shear is over 1e-6). Provisional.
- LXO-AN-Q03 Polygon types other than FACE, SUBD and PSUB (B-spline curves, curves, text, bones…): the whole POLS chunk is skipped by name, its records unread (a BCRV record holds more than corner indices). Edge weights on edges no polygon has are dropped with a note; zero-area polygons and non-manifold edges are kept and marked as every importer does (`interchange::finish_mesh`). Provisional.

## LXO import: animation, cameras, lights and rigs (2026-11-24, spec lxo-import-anim-rig-2026-11-24, branch claude/project-thread-ahtmlr, provisional)

The spec's own defaults (Q-LXA-01..11) are used as written. Found while testing against its fixtures:

- LXO-AR-Q01 LXA-72 scale constraint `offset`: the file stores 0 for no offset. Read as an offset added to a scale of 1 (Operandi offset = 1 + stored). Only 0 was seen.
- LXO-AR-Q02 The spec's cases for `constraints.lxo` disagree with themselves about Dst_expr: its world matrices leave it unmoved, its modifier results move it by the Expression. The test follows the modifier results. Which is right?
- LXO-AR-Q03 LXA-71 says a direct link copies the driver's value, but the spec's cases show a distance driving a rotation in display units (1 m gives 1°). A link between a rotation and another channel imports as an Expression `A * π/180` (or `180/π`). Angles other than transform rotations (cone angle, user channels) are not converted yet. Confirm in the spec.
- LXO-AR-Q04 The spec's world matrices for `constraints.lxo` hold the targets where the edit layer pins them, not where their keys move them (the import drops those edits, LXA-03). The test pins those six targets to compare the constraint maths alone.
- LXO-AR-Q05 Q-LXA-08: Operandi's two-bone solver bends `ik-and-stacked-constraints.lxo`'s chain to the side its setup pose bends; the spec's matrices have the knee on the other side. The end joint, bone lengths and chain plane agree. Does the solver's `plane`/`sense` setting pick the side?

- LXO-AR-Q06 `HCRV` polygons (the path in `path-blend-shader.lxo`): read as per curve a count, a 4-byte flags word and that many point indices, imported as open Curve polylines with no end controls. The flags aren't decoded. Confirm the layout.
- LXO-AR-Q07 Planar IK three bars imports as chain IK (Q-LXA-14): the end reaches the goal within the solver's tolerance (a few mm in `planar-ik.lxo`); `weightA` (the bend share) and `orient2/3` have no Operandi setting and are left out.

## Multiresolution sculpting (2026-11-23, branch claude/project-thread-0cmp4g, provisional)

Built without a behaviour spec (Jason approved the feature; none of this was observed in the reference). Every answer below is Operandi's own provisional reading.

- MR-Q01 Detail flows up, not down: sculpting at level k changes only level k's detail (stored per point in a frame of the smoothed level below, so it rides along when lower levels change). Lower levels are not reshaped to follow a high-level stroke; stepping down after sculpting big forms at the top shows the lower level as it was. Open: should strokes at a high level also update the levels below?
- MR-Q02 Every level is plain Catmull-Clark of the whole cage (creases and the mesh's Boundary Rule at the first Add Level), whatever kind its polygons are; level meshes above 0 are Face polygons (no further display subdivision), keeping each base polygon's material, part and smoothing.
- MR-Q03 Budgets: at most 6 levels and 8,000,000 polygons per level (Operandi's numbers).
- MR-Q04 Above level 0, only UV maps (subdivided linearly per polygon), materials and parts carry; weight maps, morphs, colour maps, selection sets, vertex normals and edge weights stay on the base, and edits to them at a higher level are lost on stepping.
- MR-Q05 Locks and hidden elements are cleared on every level change.
- MR-Q06 Topology changes (any tool adding or removing polygons) while the mesh is multiresolution leave the detail unable to follow: stepping and Add Level refuse with a reason, the read-out says "polygons changed", Apply Multiresolution keeps the mesh as it is; undo restores.
- MR-Q07 Attenuate (SCT-43) fades the current level's detail toward the smoothed level below (the level with no detail of its own); greyed at level 0 and on plain meshes. Its Amount (25 %) is the share of the remaining detail removed per full-weight dab.
- MR-Q08 Command names are Operandi's own (`operandi.multires.*`) until the name map has the reference's; Convert to Multiresolution and Background to Multiresolution on the painting Utilities tab stay greyed (their behaviour is unknown). Render uses the level you are at (no separate render level). No sculpt layers, no default shortcuts for stepping.

## Edge Bevel: Segments, Mitering, Loop Slide (2026-11-24 to 26, branch bevel-gizmos-mitering, proposed)

A Windows tester's reports and requests, built from their screenshots; no
Modo material. **Approved by the maintainer 2026-11-26** as built, with the
Segments counting, Vertex Bevel's handle and Free Orbit/Free Cursor's place
changed as noted.

- **EBC-Q-CAP1 (changes N08 for one case).** At a strip's single end where
  more polygons meet than its two sides and one end polygon, the edges
  between them now end where they cross the end's profile and the old point
  goes (it spiked back before). Concave corners, where they miss the
  profile, keep N08. Edge Chamfer unchanged.
- **EBC-Q-SEG1 (changes EBC-B3-02's panel name; approved 2026-11-26).**
  Round Level is shown as Segments: the rows of polygons across the strip,
  1 to 64, 1 being flat, any count (odd counts aren't measured). Edge
  Chamfer's Segments always counted this way (EBC-D-02) and are unchanged.
  Scripts: `segments`; `level` still sets 2 x level rows. Vertex Bevel and
  the Mesh Stack's Edge and Vertex Bevel ops show Segments too; Vertex
  Bevel's cap needs an even count above 1 (VX-B02's 2 x Round Level), so
  an odd count steps on to the next even one, and `level` still works.
  Mesh Stack ops saved with `level` load as 2 x level Segments, and ones
  saved before Loop Slide load with it on (as they were built).
- **EBC-Q-MO1 (fills EBC-Q03's Mitering for Edge Bevel).** Mitering Offset:
  an edge this far beyond the bevel on each side, with a second handle.
- **EBC-Q-LS1 (new option).** Loop Slide, Edge Bevel only, on by default
  (2026-11-26: on is the measured result, EBC-B3-03, at corners that
  aren't square; off keeps the full width through them).
  Off: points of the polygons around the strip that it would reach move out
  of its way (along their edge, or across the polygon beyond), so it keeps
  its full width. On: nothing moves; the strip slides along the edges beside
  it and narrows. `tool.attr edge.bevel loopSlide`.
  **Removed 2026-12-03 (Jason):** the reference has no such option, and a
  tester's pleated wall twisted with it on. EB-FOLD-01..05 (measured
  2026-12-02): rows are mitred on each fold's bisector, convex and concave;
  the floor rail moves Inset × max(1, 2·sin(t/2)) along it. Old scripts'
  `loopSlide` and saved Mesh Stack ops' `loopSlide` are accepted and
  ignored.
- **EBC-Q-CB1 (provisional, 2026-12-03).** EB-CB-01..03 (measured on a
  tester's Y-shaped chain): where the chain bends onto an edge the surface
  is flat across (an inset's diagonal), the rows lie in the face's plane,
  the rails move the full Inset along the bend's two unselected edges, and
  the rows are equal angle steps on a quarter circle about bend + Inset
  along both. Built. Open: an unselected edge shorter than the Inset
  between two strips would slide off its end; Operandi then puts its point
  where the two strips' sides meet (as before), so wide bevels still work.
  Unmeasured: what the reference does there.
- **EBC-Q-CP1 (new option).** Mitering Style, Edge Bevel only, for corners
  where rounded strips meet: Default (the default), Neutral, Uniform, Pinch.
  Patch and Radial are built but hidden until finished.
  `tool.attr edge.bevel miteringStyle` (`cornerPattern` still works).
- **EBC-Q-RND1 (answered 2026-11-28; forum's oval corners).** Round
  profiles between unequal sides, as on a 24-sided cap rim with Loop Slide
  on, where EBC-B3-03's sum put the cap side only 0.26 Inset in while the
  wall side moved the full Inset (a 3.9 : 1 oval). Answer: with Loop Slide
  on, the cap-side point moves Inset × max(1, 2·cos(φ/2)) along the
  corner's bisector, φ the cap polygon's corner angle (EBC-B3-03's sum at
  120° and sharper, exactly the Inset above it); the wall side always moves
  the full Inset. The profile is the quarter circle stretched to those two
  distances about the old corner point (tangent to both sides), rows at
  equal angle steps, so it only looks elliptical at sharp corners (3-5
  sided caps). Checked on 7, 8, 12 and 24-sided rims, fan caps and
  two-edge picks. Built; tests in edge_bevel_roundness.rs.

## MeshBlend B1 (2026-11-24, branch claude/project-thread-20fok5, provisional)

Spec meshblend-2026-11-24. Readings where the spec is silent:

- MB-Q01 A Trim added or switched to with no Primary named acts on every Primary of the item (SB-11 sets the relationship by pick order; scripts and the panel's Add rows have no second pick). Untrim narrows it.
- MB-Q02 Keep Cage Points uses the cage at Subdivision 0 (SB-22 says the result sits on the cage; how strips then meet it is B2's question).
- MB-Q03 Duplicate and Convert makes the frozen copy but doesn't hide the MeshBlend Item or its sources (SB-53 says it hides them); Convert to Mesh is the existing Freeze of the item's whole stack.
- MB-Q04 When the polygons rebuilt from provenance break a mesh rule, the result falls back to the engine's triangles for that rebuild (seen once in random sequences); the cause is open.
- MB-Q05 A rebuild that fails shows the failure on the op's row and passes the (empty) Base Mesh through, as every Mesh Stack op does; ST-04's "keep the last good result" isn't built yet.
- MB-Q06 Sources are read as the viewport shows them (SB-23): subdivision polygons as their smooth surface at the source's Subdivision level, plain Face polygons as they are. SB-20 says every source is smoothed; read literally, a plain 1-segment cube blended as a ball and a cylinder's n-gon cap came to a point (Jason's QA, 2026-11-24).

## Schematic workspaces (2026-11-24, branch claude/project-thread-mna1o9, provisional)

Spec schematic-2026-11-24 (BEHAVIOR-SCHEMATIC, LXO-SCHEMATIC-FORMAT). Readings where it is silent:

- SC-Q10 LXO places are scaled 6 points per unit, not the suggested 4: Operandi's nodes are 170 points wide with a row per linked channel, so at 4 columns and stacked nodes overlapped. Nodes that still overlap are moved down (each column keeps its order). Check HC-02's CONTROLS page.
- SC-Q11 SC-16: a new piece on no page shows (unsaved) on the first saved page holding an item it touches, beside that item; it is saved when moved or arranged. Pieces on no page and touching nothing placed show on "Unplaced".
- SC-Q12 Not built yet: marquee select (SC-69; left-drag on empty space still pans), multi-node selection, collapse (SC-29), backdrops/notes/elbows (imported as counts only), expanded vector rows (VXPD), hover magnify (SC-67). Fit Selected frames the node clicked last.

- MB-Q07 New MeshBlends use the Closed, clean output (SB-50 lists Closed as the default); Closed keeps the cut faces as triangles.
- MB-Q08 Relative Strip Width is a share of the average cage edge length of all enabled sources (SB-31b says the two sources at that join).
- MB-Q09 A strip's own Width is always a distance, whatever Width Units says; Rows stay shared so corner patches always fit. Overrides apply only while Strip Width is above 0.
- MB-Q10 Strip picking (#114) reads a result polygon's strip from the MeshBlend op's last run, so it works while the MeshBlend op is what shapes the drawn result. When ops above it change the polygon count it picks nothing (provisional); a map through later ops would fix that.
- MB-Q11 Strip selection (#114): in the viewport Shift adds (the issue's A-3) while in the list Shift selects a range (UIC-31). Override Defaults, like Width and Profile, applies to every selected strip when ticked on a selected one; on a strip that isn't selected it changes that strip alone.
- MB-Q12 Corner patches (#114, Sylvain 2026-11-30): a corner patch shows in the selection colour while every strip it joins is selected, so a full selection has no gaps. It still never shows the hover and a click on it is empty space (A-10).
- MB-Q13 Tapered strips (#115), provisional: a strip's Start is the end nearer, along the join, to its lowest point (Y, then X, then Z, the order strip ids use; a tie goes to the lower end), marked while selected. Swap Widths swaps Start and End Width instead of moving Start. The narrowing for "width that fits" scales both ends together, so the taper keeps its shape. Turning Taper on in a script fills Start and End Width from the strip's Width override, else Strip Width (the distance field, even with Percent units).

## Primitive MeshOps with the tools' options (2026-11-25, GitHub #14, branch claude/project-thread-8fccr9, provisional)

- PRIM-OP-Q01 The eight primitive ops (Cube, Sphere, Ellipsoid, Cone, Torus, Cylinder, Capsule, Teapot) run their tools' generators (primitive_ops.rs). Value names the map doesn't give are Operandi's own: `makeUVs`, `axis`, `method` (Sphere Mode), `level`, `capTop`/`capBottom`, `polType`, `edgeWeight`, `compensation`, `gaps`, `uvMap`, `endSegments`, `endSize`, `ends`, `bulge`, `bulgeTop`/`bulgeSide`, `ringRadius`, `crossSection`, `height`, `size`. Rename when the map has the reference's.
- PRIM-OP-Q02 Not op values: the tools' handle rows (Handle Mode, Min/Max, Show Corner), Torus Hole Size (derived) and Ellipsoid Numeric Symmetry (a Symmetrize op does it). Sphere Mode offers Globe, Tessellated and Quad Ball (Quad Ball since 2026-12-02). The op form can't grey a row yet, so Subdivision Level shows in Globe mode too and is ignored there.
- PRIM-OP-Q03 An op's primitive keeps the "Texture" UV map name and no material; the tools rename to the Default Texture Map and add the Default Material (user preferences, which would make a saved stack evaluate differently per machine).

## Falloffs on primitives (2026-11-25, GitHub #15, branch claude/project-thread-8fccr9, provisional)

- PRIM-FO-Q01 The global falloff shapes the Cube, Sphere and Cylinder while they're made (shape_falloff.rs); only Linear, Radial, Cylinder, Noise and Invert layers can weigh new points, and the others grey the Falloff section with a reason. The weight scales (about the axis), moves and turns each ring; at weight w a value changes by w of its full amount.
- PRIM-FO-Q02 Follow Falloff spacing re-spaces rings by 1 + 4 × |slope| of the spine weight (Operandi's own number); greyed on the Sphere.
- PRIM-FO-Q03 (2026-11-26, #35) Cone, Capsule, Torus and Ellipsoid take the falloff too, tools and ops alike. Follow Falloff spacing only on the Cone (straight-sided); greyed elsewhere. The Torus's spine is its axis, so Spine sampling reads one weight per height. Their tools have no Fit Falloff to Shape yet. Supersedes the earlier "not yet".
- PRIM-OP-Q04 A primitive op's falloff copy reads the op's own positions (the item's local space) whether its layers have Use World Transforms on or off.
- PRIM-FO-Q04 Fit Falloff to Shape puts the Linear Start on the top of the shape, where the tool's top size handle is; there the tool's handle wins the press (TP-19), so the falloff's Start is moved with its axis arrows or by typing.
- **PRIM-FO-Q05 Maintainer-approved (2026-12-08, #863).** Operandi design decision with no reference precedent. In direct modelling and Mesh Stack primitives, the falloff is a radius profile: at the default Scale of 0%, radius = original radius × weight. The thick Linear end keeps the original radius. Scale sets the radius percentage at weight zero, so 100% disables radius taper. This supersedes the scaling part of PRIM-FO-Q01. Offset, Twist and non-primitive tools keep their influence rules.

## Mesh Stack selections of edges and points (2026-11-25, GitHub #19, branch claude/project-thread-8fccr9, provisional)

- SEL-Q01 Edge ops pick edges (numbered as `Mesh::edges`, the sorted unique point pairs) and Vertex ops points; other ops polygons. Supersedes MOQ-21/MOQ-25. Selection ops picking in another kind convert: edge if one of its polygons, polygon if one of its edges, point if on a picked polygon or edge.
- SEL-Q02 Rule ops are Operandi's own (`operandi.edgeAngle.selop`, `operandi.border.selop`, `operandi.sides.selop`, `operandi.facing.selop`); Edges by Angle measures between the two polygons' normals (0° flat), an edge with one or three+ polygons is never picked by it.
- SEL-Q03 A captured Select by Index keeps the element count it was made on (`select_by_index_count` in the file); a different count below shows a hint on the op row, and the op still runs. Indexes typed into Select by Index have no count.
- SEL-Q04 Selection Set reads a set of the op's own kind first, then a polygon set of that name.
- SEL-Q05 Batch 1 rules (Vertex Count with Tris/Quads/N-gons presets, Area, Edge Length, Convex/Concave, Normal, Plane, Distance, N Randomly, Random Parts, Vertices by Edge Count, Symmetric, UV Seam) follow Steve Hill's own descriptions of his kit in #19; they measure in the mesh's own space only (no World Coordinates option or transform input yet). Polygon Sides and Facing were replaced by Vertex Count and Normal.
- SEL-Q06 Converting points to edges or polygons needs all their points picked; polygons and edges to points take any. Random Parts joins polygons through shared points.

## Live MeshOp falloffs and primitive op handles (2026-11-25, Steve Hill via Jason, branch claude/project-thread-8fccr9, provisional)

- MOP-H-Q01 A primitive op's falloff is its own: its Falloff Type (None, Linear, Radial, Cylinder, Noise) and that type's values are op rows, and changes evaluate at once. A new one starts fitted to the shape (Linear from top to base along its Axis; Radial and Cylinder at its centre and size). Combining several falloffs in the panel is parked (Jason, 2026-11-25).
- MOP-H-Q03 (2026-11-26, Jason) The selected primitive op also shows the tools' Move handles: an arrow per axis (72 px, Handle Scale) and a plane square per axis pair, in the op's item axes; a square on an arrow's shaft wins the press.
- MOP-H-Q02 With a primitive op's row selected and no tool on, the view shows its centre (moves in the view plane), one size square per axis and its falloff's points (Linear Start/End, Radial/Cylinder Center). Drags move by the view-plane delta like the falloff handles (falloff_view.rs); the size square takes the delta along its own axis. Other op types' handles come later, a family at a time.

- **MSF-Q838** Select a stack step with a Linear falloff and look at its endpoint handles. The falloff specs define the ramp but give no arrow shape for those handles. Open question: which handles, if any, should use arrows? The existing shape stays.

## Tool tab cycling (2026-11-25, tool-tab-cycling v1.1, branch claude/project-thread-rjq1h8, provisional)

- TTC-Q01 (spec Q1) Ctrl+Tab in a multi-line text field pages the tool tabs; the field types no tab. Spec default.
- TTC-Q02 (spec Q2) A hidden or collapsed tool panel (no tab strip drawn) isn't reopened; the keys do nothing. Spec default.
- TTC-Q03 T1 reads "Create → Edit"; Operandi's Model strip has Select right of Create, so Ctrl+Tab on Create opens Select (rule 1, on-screen order).
- TTC-Q04 Ctrl+Shift+Tab was the Layout Switcher's key (UIC-18). The switcher now starts with no key (Layout > Recent Layouts… still opens it); a saved key map still holding its old factory key hands it to Previous Tool Tab. UIC-18 updated with Jason's OK (2026-11-25: Ctrl+` already switches layouts).
- TTC-Q05 Floating panels in their own OS windows don't take the keys (eframe runs no raw-input hook there); the main window does.
- TTC-Q06 Spec 5 (announce the tab): the switch sends a "<Tab> tab" value-changed event and puts the same text on the message line; a full screen-reader announcement waits for Q4's accessibility work.

## Older LXO scenes (old-lxo-2026-11-25, GitHub #20, 2026-11-25)

- **OLD-B01 Plug-in items still have their links read (OLD-04).** An item
  of a kind the importer doesn't know is never imported and its records
  aren't counted, but its LINK records are still read: a deformer,
  constraint or rig item stores its link to the mesh it changes, and
  LEG-10 refuses that mesh. Skipping the item whole would import such a
  mesh unchanged without saying so. Built *provisional:* links only.
- **OLD-B02 What counts as "unknown" (OLD-04).** Every kind other than the
  modelled ones (mesh, translation, rotation, scale, meshInst, transform)
  and the scene/shader list (camera, light, material...), so locators and
  rig items are skipped the same way; none of them was imported before.
  The note reads "'<kind>' items not imported (not modelling, or plug-in
  data)".
- **OLD-B03 Memory (OLD-06).** The old reader charged points and polygons
  twice against the import budget. Now it charges what the 16/17 reader
  does: T7 (1.21 M polygons) costs 1.1 GiB against 0.97 GiB for the same
  file as format 16.0. The app's budget is half the free memory (at least
  1 GiB), so T7 opens on any machine with about 2.2 GiB free.

## Action Center rule sheet v6, step 1 (2026-11-27, branch ac-rewrite-1, provisional)

Built: A-SEL (Selection axes = principal axes of the moved points),
C-BORDER (box middle of the edges shared with unselected polygons), S-01..S-04
for both, Element in force when chosen. Where the sheet left room:

- ACR-Q01 A-SEL with nothing selected: the sheet says "the points the tool moves", which is then every point of the mesh. Built that way (it was World before); a whole cube still gets World through the tie rule.
- ACR-Q02 A-SEL's Z sign, "the moved polygons' summed normal": built as the unit normals of the selected polygons; in Edge and Vertex mode the polygons using the selected edges or points; under Symmetry only polygons with a point on the side that votes. A polygon across the plane therefore votes on the + side.
- ACR-Q03 A-SEL with a centre placed on the − side (S-07 meets S-02): the axes come from the selected points on the side the centre was placed on, so centre, axes and the driving side agree. The sheet only says "+ side". Reset Action Center brings the + side's frame back.
- ACR-Q04 A-SEL ties: "within 1e-6 (relative)" is measured on the spreads' variances, relative to the largest one.
- ACR-Q05 C-BORDER's box is taken in world space (the sheet says item space only for C-SEL); with no border edge it is C-SEL's item-space box.
- ACR-Q06 A selection with points only on the − side gets World axes under Symmetry (S-02 "none there → World"), though its centre comes from the − side (S-01). Built as written; it looks odd on a one-sided selection.
- ACR-Q07 Polygon Bevel and Twist Bevel read the old "normal on Y" frame. Bevel's Shift arrow now follows the selection's average normal under Selection axes too, and its Inset arrow the frame's X laid square to it. Twist Bevel's Rotation Axis = Action Axis reads the frame's Z under Selection axes (the flat-patch normal), Y under every other axis rule.
- ACR-Q08 Smooth Shift and Thicken's Scale about Selection Border uses the same C-BORDER (box middle of the shifted border points; it was their average, over edges used by one selected polygon).
- ACR-Q09 **Sheet against a recorded case.** Rulebook case ACS-H-select-x-pair-rotate (Selection, Symmetry X, a tilted pair, Rotate Y 30° typed) was recorded turning about world Y. The sheet puts every tool's typed values in the one A-SEL frame, whose Y there is world Z. Built as the sheet says; the case is listed as a known gap in `ac_symmetry_rulebook.rs`. The nine Selection and Selection Border Scale cases of the same rulebook now pass with that frame (they were known gaps before).
- ACR-Q10 A-SEL under Symmetry with a selected polygon lying across the plane (rulebook cases ACS-H-select-x-PC-scale and -pairstraddle-scale, still known gaps): the sheet doesn't say whether such a polygon's + side points and its normal count. Built: its points strictly on the + side count, and its normal too. *Step 6 (2026-12-01): such a polygon now counts whole, all its corners; both cases pass. See ACR-Q45.*

## Action Center rule sheet v6, step 2: presses (2026-11-27, branch ac-rewrite-2, GitHub #32 and #39, provisional)

Built: what a press off the handle does under each Action Center (`ActionContext::press`), Element picking on every press (C-ELEM, A-ELEM with Z on the normal), C-AUTO and C-SCREEN placing on every press, every other centre staying put. Where the sheet left room:

- ACR-Q11 Screen before any press ("as C-AUTO"): the centre is Automatic's at the moment Screen is chosen and doesn't follow a later selection change until the next press. `CenterMode::Screen` holds a point; an unplaced Screen needs the data-model step.
- ACR-Q12 A-ELEM, an edge's X: "the edge's own direction" has two ways round; built from its lower-numbered point to the other.
- ACR-Q13 Presses pick or place while Move, Rotate, Scale or Transform is on. With no tool on a press still selects, and other tools keep their own press. The old one-shot click also worked before a tool was on; Element chosen then waits at the world origin for the first press with a transform tool.
- ACR-Q14 The Snaps and Precision presets keep their own set-up click and their own axes (`PickedFrame::from_z`); while a preset runs, presses don't re-pick. That one click is still taken before the handles are tested.
- ACR-Q15 C-AUTO's "work plane" is the plane the view's grid uses (XZ, YZ or XY through the work plane's centre, chosen per view unless fixed). A press that never meets it (edge-on, or behind the view) lands at the centre's own depth, facing the view.
- ACR-Q16 A press that moves the centre first keeps what the tool did so far as its own step, as the old empty-space press did; section 7's "re-apply in the new frame" is for menu changes.
- ACR-Q17 A placed centre snaps to the selection's own points, edges and polygons too (SN2-17 leaves what the tool moves out of a handle drag's targets; nothing moves while a centre is placed), and the search is at the pointer, not at the old centre's height above it.
- ACR-Q18 Gone with VAC-Q02: a press on the selected element no longer puts a moved centre back (under None and Automatic every press places; under the others nothing moves).
- ACR-Q19 Item mode is unchanged; its presses come with the Item-mode step. *Done in step 4: Item mode follows the same press rule.*
- ACR-Q20 In a UV view with a UV tool on, Element picks the UV point or edge under every click (UVT-133 was one click).
- ACR-Q37 Automatic, a drag off the handle (#145, Leo 2026-11-29): the sheet has the same press drag the tool. Built for Automatic only: the press places the centre and dragging on moves only the centre, snapped live, with nothing in the scene moving; the handle then works the tool. None and Screen keep the sheet's press. **Answered (Jason, 2026-11-30): keep it; AC rule sheet v7 now says this.**

## Solid Sketch handles (#45, 2026-11-27)

- **SSH-Q1 (Jason, 2026-11-27, answered on #45).** Red, green and blue squares size the node along X, Y and Z; Twist has its own dark green handle, dragged left and right. Replaces spec 5.2's green = Twist. *Built.* Provisional: the Twist dot sits 18 points beyond the green square on screen (straight up when Y is seen end-on), and a drag turns half a degree per point, right one way and left the other.

## Action Center rule sheet v6, step 3: one pivot service (2026-11-27, branch ac-rewrite-3, provisional)

Built: the pivot service resolves a drag's base once into groups (`pivot_service::Resolved`: handle, and per mesh its groups with identity, frame, twin frame and targets carrying role and side); the transform tools' preview, handle and handle drag read only that. Local's axes are their own axis rule (`AxisOrientation::Local`), so the two mixing rules exist. Where the sheet left room:

- ACR-Q21 Local axes with one centre under Symmetry: the frame is the last-selected element's cluster's; when that cluster is on the other side of the plane from the primary centre, its mirror image is used (the frame its twin has), so the primary side still takes the values as entered.
- ACR-Q22 Local axes with one centre and nothing selected: no cluster holds a last-selected element, so the tool's own axes (World).
- ACR-Q23 The primary frame is the service's when the tool starts, when the Action Center, Symmetry or a placed centre changes, and on Reset; between drags Move and Transform still carry it along with what they moved (the handle follows the selection even under Origin, as before). The groups are resolved about that carried frame.
- ACR-Q24 S-09 is unchanged in this step: a Local cluster on the other side is edited in `LocalPiece::mirrored`, which keeps X pointing along +X; the review's inward-facing case (the twin's frame should be the exact mirror image) is still open. *Done in step 6, ACR-Q44.*
- ACR-Q25 Under Local the handle shows the last-selected cluster's own frame also when that cluster is on the non-primary side under Symmetry (as before); its values are then the mirror image of what the arrows suggest. *Changed in step 6: the handle there is the mirror image of the twin's frame, ACR-Q44.*
- ACR-Q26 A falloff that reaches past the selection (Soft Selection, Coplanar, Element) adds its points to the groups, as before; in Vertex mode they can join Local clusters, and the handle now follows the same clusters the edit uses.
- ACR-Q27 The Default Action Center preferences list no Local centre or Local axis yet (menu table, step 5); the bridge takes `axis: "local"`.
- ACR-Q28 **Local handle on touching faces (Jason's hands-on check, 2026-11-27).** A wedge, its two sloped faces selected left then right, Local, Rotate. The faces share the ridge, so C-LOCAL makes them one cluster: the handle sits at the cluster's box middle with axes fitted to all its points (the longer left face dominates), and pick order plays no part. Jason expected the handle on the last-selected face with that face's own frame. The sheet says cluster centre and cluster frame; which to build is his call. Also open under the sheet's own wording: A-LOCAL's Z should be the cluster's normal vote itself, where the code takes the fitted direction nearest it (the review's A-LOCAL row). Steps 2 and 3 behave the same here. Tests: `ac_local_touching_faces.rs` (his expectation is the ignored one).
- ACR-Q29 **Local's axes: the sheet's Z-normal against a typed Rotate case (2026-11-28, branch ac-rewrite-3b).** Jason's report: a cube's two opposite X walls, Local, Rotate, Symmetry off: the ring about the shared level direction leaned the walls opposite ways. Cause: AC-Q5 (the normal on the item axis nearest it) gave the wall facing −X the opposite Z. Built: A-LOCAL as AC-RULES v6 has it, Z on the normal at any tilt, X along the surface pointed to +X, Y = Z × X; AC-Q5 and ACS-12 ("Local Y is the island normal") are superseded. The recorded cases disagree with each other: ACS-H-local-x-pair-scale (Scale 2, 1.5, 1 typed, Symmetry X) was recorded with Z along the normal and now passes; ACS-HL-rotate-local-typedRY30 (Rotate Y 30 typed, Symmetry off) was recorded turning each island about its normal, which is Rotate Z under the sheet, and is now a known gap. Which is right for Rotate? Start: eight islands selected, Local, Rotate Y 30 typed. (Keeping Y on the normal at any tilt would also fix Jason's report and pass the Rotate case, but fail the Scale case and the sheet.)
- ACR-Q30 **A-LOCAL details the sheet leaves open, provisional.** (a) Both in-surface directions as near X (a wall facing straight along X): the one nearer the item's Z, pointed to +Z, so the wall gets its level direction, as A-ELEM takes world Z there; still equal, the one of more spread (ACL-Q3). (b) Z on a cluster that isn't flat is the principal direction nearest the normal vote, not the vote itself: ACS-HL-scale-local-dragX and -rotate-local-dragRing were recorded that way on the bent strip (to 1e-3). (c) A vote that mostly cancels still falls back to the cluster's shape (FG-Q02). (d) "Nearest X" is the item's X (ACL-Q4), the sheet says world X; the two agree on an item that isn't turned.

## VDB Volumes (2026-11-28, branch vdb-volume, provisional)

- **VDB-Q1** No spec yet; built from Leo's own VDBKit (MIT) and the general "volume item" idea. Start: Add Item > Volumes > VDB Volume, pick a `.vdb` (the Volumes category returns under IL-Q4). Provisional: the item type key `volume.vdb`, the channel names (VDBKit's `vdb...` names), defaults, the panel and that the scene keeps the file's path rather than a copy. Open for Research: the reference item's type and channel names (for script porting), whether it renders, plays sequences (`name.####.vdb`) and deforms. None of those are built; Cycles rendering and sequences come later (deformers: VDB-Q2).

- **VDB-Q2** No spec (Leo asked for it on 2026-11-29, GitHub #135: deform VDB Volumes like Gaussian Splats; whether the reference app deforms VDB items is open, VDB-Q1). Built: the volume's own Mesh Stack takes Deformers-folder steps only, run through the splat carrier (`SplatDrive`) on a lattice over the volume's texel box (32 cells along the longest side, one cell of margin all round); the moved lattice is inverted (Newton's method per moved cell, first cell wins where cells fold) into a field over its box (64 cells along the longest side) holding each point's rest texel; the viewport ray marches the field's box and reads the bricks through it (trilinear). Density is resampled, not mass-preserving: a stretched part looks as dense per metre as before. Make Proxy spreads up to 20,000 points through the non-empty bricks. Provisional: the lattice and field sizes, resampled density, the empty-brick jump shortened by the field's least squeeze, the proxy first, then the item's steps; no Bake for deformed volumes (there is no VDB writer).

## Gaussian Splats (2026-11-28, branch gaussian-splats, provisional)

- **GS-Q1** No spec (Modo has no splat item; Jason OK'd it on 2026-11-28 as beyond Modo); built from Leo's own GSplatKit (MIT). Start: File > Import a 3DGS `.ply`, or Add Item > Volumes > Gaussian Splats and pick one. Provisional: the item type key `splats.gaussian`, its place under Volumes, the channel names (GSplatKit's `gs...` names), defaults (Max Points 2,000,000, Flip Axes on, View-Dependent Color on), the panel, keeping the file's path rather than a copy, and that File > Import turns a 3DGS `.ply` into this item instead of a point mesh. Not built: Cycles rendering, crop handles in the viewport, `.splat`/`.spz` files.
- **GS-Q2** No spec (beyond Modo; Leo asked for it on 2026-11-28). Deformers on Gaussian Splats: the item's own Mesh Stack takes Deformers-folder steps only (falloffs go in each deformer's Falloffs slot, MSF-B1), run on a carrier of four points per splat (centre plus its three axes); the moved axis points give the local deformation J, which turns and stretches the drawn axes, and J's closest rotation turns SH band 1. Skin and Wrap go through a proxy: Make Proxy adds a 20,000-point mesh under the item; splats bind to their 6 nearest proxy points (GSplatKit's method). Provisional: the proxy moves first, then the item's steps; 20,000 points; a step's Selection input is ignored on splats; Bake writes centre, rotation, scales and SH band 1 (higher bands keep their values) and leaves the item on its source with its deformers; a deformed splat's crop and floater filters read the deformed centres and the undeformed neighbour distances.

## Action Center rule sheet v6, step 4: Item mode (2026-11-28, branch ac-rewrite-4, provisional)

Built: Item transforms go through the pivot service (`item_pivots.rs`): one frame per item, the items' pivots as the "points". Origin, Parent, Element, Screen and a placed centre turn items round that centre; every other centre is the item's own pivot. Axes: World / Work Plane / Screen as chosen, Parent the parent's, Selection / Element / Local / Pivot the item's own. Symmetry never applies. Presses follow `ActionContext::press` in Item mode too (answers ACR-Q19). VAC-Q04's refusal is gone.

- ACR-Q31 **(none) in Item mode still writes the channels.** The sheet makes (none) C-AUTO + World axes, the same as Automatic. Built: with the default Action Center the values go straight into Position, Rotation and Scale as before (IT-07: one child item moves in its parent's space; Rotate adds to the three angles; Scale multiplies the item's own scale; MAM-Q10: several items move in the world). Automatic and every other Action Center use their centre and axes exactly. Kept because a World-axis uneven Scale of a turned item can't be stored (ACR-Q32), so the default Scale would stop working on any turned item. Should (none) follow the sheet anyway?
- ACR-Q32 **An edit that would skew an item is refused.** Position, Rotation and Scale hold no skew. An uneven scale along axes turned from the item's own (Origin, Item World, Parent axes on a turned item), or a turn under an unevenly scaled parent, would need it. Built: the preview is refused with "<item> would be skewed: ..." and nothing moves; an even scale, and a scale along axes that line up with the item's own in any order, work. Alternatives: move the item and drop the skew (closest fit), or move its pivot only and leave its scale alone. Which? *Answered (Jason's card, 2026-11-28, relayed by the coordinator): step 4 merges with the refusal as built; skew support for items is a separate job afterwards.* *Done 2026-11-29 (item shear step 2): the edit is applied and the lean goes into the item's shear; nothing is refused.*
- ACR-Q33 **Pivot's axes with several items.** A-PIVOT reads "the active item's own axes". Built: each item's own axes in Item mode (so Pivot and Item Local agree there); with the active item's axes for all, an uneven Scale would skew every item turned differently. Confirm.
- ACR-Q34 **Screen before a press in Item mode** ("each item's own pivot until pressed"): `CenterMode::Screen` holds one point (ACR-Q11), so choosing Screen in Item mode puts it on the primary item's pivot; several items go round that point until a press places it.
- ACR-Q35 **Several items with (none) or Automatic now turn and scale each about its own pivot** (the sheet's C-AUTO in Item mode). This replaces MAM-Q08's shared middle; the handle sits on the primary item. A press beside the items places one centre for all of them, which gives the old behaviour. That press now counts for one item too: with Rotate or Scale on, a press beside an item under (none) or Automatic puts the centre there and the item goes round it (before, the handle jumped to the press but the item turned in place).
- ACR-Q36 **Details the sheet leaves open, provisional.** (a) A placed centre (C-AUTO's press, a typed centre) is one centre for every item, and stays where it was put after a Move step (in component modes the frame rides along, ACR-Q23); between drags the Item-mode frame is the Action Center's own answer, so Origin stays the origin. *Changed 2026-12-14 (#697, tester report): Move and Transform carry the Item-mode handle along as in component modes; see AC-Q697.* (b) A-ELEM uses each item's own axes, so in Item mode an Element pick only moves the centre. (c) An item's own axes under an unevenly scaled parent: X as it is, Y made square to it, Z = X × Y. (d) An item's pivot is its position, or its rig pivot (RG-14); with rig pieces the handle shows the rigged place and the edit is written to the item's own channels. (e) After a turn about another frame the three rotation angles are the set nearest the old values. (f) A Texture Locator's projection drag (PD-Q06) works under (none) only. (g) Tool presets in Item mode are unchanged (Axis Rotate keeps the user's centre).

## Action Center rule sheet v6, step 5: the menu table (2026-11-30, branch ac-rewrite-5, provisional)

Built: one table of the fifteen named modes and the Center and Axis lists (`action_center_modes.rs`). The toolbar menu, its ticks and label, the `action center` command and the pies, workbench presets, tool presets and the Default Action Center preferences all read it; their own lists are gone. Answers ACR-Q27 (the preferences list Local).

- ACR-Q37 **Automatic's axes: the parts still open.** The sheet's A-AUTO also has an Action Axis X / Y / Z choice and an axis handle that turns the frame; A-NONE is the same without them. Not built (outside Bend's own Action Axis row). A-ORIGIN is a state of its own (`AxisOrientation::Origin`), so the Axis list's Automatic and Origin are two entries with two ticks.
- ACR-Q38 **Automatic follows the work plane. *Decided (Jason's card, 2026-11-30): "Automatic follows the work plane".*** Built: Automatic's axes, and (none)'s (A-NONE is "as A-AUTO"), are the work plane's when it has been set off the world's ground plane, otherwise the World's (`Scene::workplane_axes`, `AxisOrientation::basis_in`); Origin's are the World's always (*reversed by ACR-Q49, 2026-12-07: Origin's follow a fixed work plane*). The explicit Work Plane XZ / YZ / XY entries stay out of the menu. Provisional details: (a) Operandi's work plane is one of three planes through a centre, with no free tilt, so "set off world" is **fixed to YZ or XY** (Work Plane > Plane); the automatic work plane, which follows the view, and one fixed to XZ give the World axes, so typed values never depend on the view. (b) The frame is that plane's as `Workplane(p)` always had it: the plane's normal on Y (YZ: X = −world Y, Y = world X, Z = world Z; XY: X = world X, Y = world Z, Z = −world Y). (c) In Item mode (none) writes straight into the channels (ACR-Q31) only while its axes are the World's; with the work plane set off world the items take the values about their own pivots in the plane's frame. (d) Every tool that reads the Action Center's frame under (none) or Automatic follows too (Bend's Action Axis Auto among them). (e) An older preferences file whose Default Action Axis names a Work Plane frame keeps that explicit frame (it does not become Automatic, which would give World axes unless the work plane is set), and stays listed in Preferences while it is the value; the test bridge still takes `axis: "xz" | "yz" | "xy"`. A tilted work plane (fitted to a polygon, say) would need the work plane itself to hold a rotation first.
- ACR-Q39 **Item World, Item Local, Item Parent.** Built as the sheet has them: three named modes below the lists (Pivot's centre with the Origin, Local and Parent axes). Item Parent is the same pair as Pivot Center Parent Axis, so both are ticked together and the toolbar reads "Pivot · Parent Axis" for either. Jason saw these in the reference as a separate, always-ticked item-transform setting with Item World the default; that is not in the sheet and not decided.
- ACR-Q40 **Details the sheet leaves open, provisional.** (a) The toolbar reads "Action Center" (unlit) for (none) and "Action Center: <centre>" otherwise (N31), with " · <Axis> Axis" when the axis isn't the one the mode of the centre's name has; so Selection Center Auto Axis reads "Selection · Automatic Axis" and Item World "Pivot · Origin Axis". (b) From (none), picking from the Axis list turns the centre into Automatic's (the same rule): only the default state has (none)'s axis. (c) Part (beyond the sheet) sits at the foot of the Center list; it changes the centre only. (d) The command takes each mode by name ("action center selection border"), `center <rule>` and `axis <rule>` for the lists, and the older "selection auto axis". (e) Element chosen again keeps its pick; Screen chosen again starts over from the view. (f) A tool preset's `axis = "world"` is the Origin axis rule; `auto` is Automatic's. (g) Last Selected brings Element back unpicked and Screen at the world origin with World axes.

## Action Center rule sheet v6, step 6: falloff and Symmetry (2026-12-01, branch ac-rewrite-6)

Built: sections 5 and 6 on the pivot service. The side a falloff is read on is one function (`MirrorMap::falloff_side`); a Vertex Map falloff takes a mirror partner's value (`Target::partner`); a mirrored Local cluster's twin frame is exactly its twin's and its handle the mirror image (S-09); a selected polygon across the plane counts whole for A-SEL (S-02). Where the sheet left room:

- ACR-Q41 **Which side a falloff is read on when the − side is primary. *Decided (Jason, 2026-12-01, relayed by the coordinator): always the + side, as measured.*** Section 6 says "a point on the non-primary side takes its weight at its mirror position", which read literally has a − primary side read the falloff where its points are. FAL-B2-04 (case negative-only: the − point of a pair selected alone, Symmetry X, Linear 0 to +2, Move Y 1) recorded 0.5, the weight at its + mirror, not its own 1. Built: the + side always; the sheet's sentence holds whenever + is primary, as in ACS-13's hand check. Switching is one line (`falloff_side` returning the primary side). Still worth a hand check: ACS-13 again with the handle placed on the − side, and with Symmetry Y, Z and an offset (FAL-B2-04 leaves those open).
- ACR-Q42 **Falloffs that read point ids, provisional.** (a) A Vertex Map falloff (weight, colour and morph maps): a point read across the plane takes its mirror partner's value; the partner is the point at its mirror position (SYM3-04, or by connectivity with Topology on). (b) No point at the mirror position: its own value (the cautious choice: it keeps what the map's author painted there; 0 would freeze it). (c) The layers worked out from the selection (Selection, Soft Selection, Coplanar, Element) keep each point's own value: Symmetry doesn't mirror the selection (S-06), so with only one side selected an unselected partner would give a selected point no weight and nothing would move. Element mirrors its own pick already (FO-45). (d) The layers drawn or computed per point (Screen, Lasso, Airbrush, Image, Path, Curvature, Random) also keep each point's own value, as before; whether the spatial ones among them should read the mirror position is open.
- ACR-Q43 **Rotate presets that turn by weight × Angle (Twist, Swirl, Vortex, Soft Selection Rotate).** Section 6 blends positions, p + w·(T(p) − p). These presets turn each point by its weight's share of the angle instead (`angle_by_weight`), which is the answered TW-Q1 and DP-30..32: a blend would pull points toward the axis. Kept as it is; the plain Rotate tool with a falloff blends positions as the sheet says. Is the sheet's blend meant for the plain transform tools only?
- ACR-Q44 **S-09, provisional details.** (a) The twin frame comes from the cluster's own fit, mirrored and signed the way its mirror image would be fitted (so the same on an exactly symmetric mesh); on a mesh that isn't quite symmetric it is not the neighbouring cluster's own fit. Fixed on the way: a cluster with no normal vote (a band round a limb along the mirror axis) used to get a twin frame with Z reversed, so two such bands moved the same way along Z instead of apart. (b) The handle on a cluster across the plane is the mirror image of its twin's frame, a left-handed frame: each arrow points the way its value moves that cluster, and ring drags are measured that way round (`handle_handedness`). Typed values still apply to the + side as entered (S-03). (c) A cluster lying across the plane keeps one frame fitted to all of it; its points on the other side are edited in that frame's mirror image.
- ACR-Q45 **S-02, which elements vote, provisional.** A selected polygon with a corner strictly on the voting side counts with all its corners (so do its corners on the plane), and its normal votes; a polygon with none there doesn't count. This is the frame ACS-H-select-x-PC-scale and ACS-H-select-x-pairstraddle-scale were recorded with (principal axes of all eight points, to four places). By analogy, not recorded: a selected edge with an end on that side counts with both ends; selected points count one by one; with nothing selected the points on that side count one by one, as before. The centre still comes from the + side's points only (S-01).
- ACR-Q46 **RBQ-2, what the handle's "main axis" is (step 7, 2026-12-05, provisional).** Rule: in a Perspective view with Automatic, a placement press makes the handle's main axis the work-plane axis that points most along the view. The sheet uses "main axis" once, in A-AUTO: the Action Axis X / Y / Z buttons "choose the main axis" of a frame that stays the World's or the work plane's. Two readings: (a) the press sets that X / Y / Z choice and the frame stays as it is; (b) the press turns the frame so its Y (the axis the work-plane frames carry their normal on) lies along that axis. *Picked (a)*, the one that fits the sheet: (b) would change what typed X / Y / Z values mean after every click, which A-AUTO's frame rule doesn't allow. Built: `Command::SetActionMainAxis`, stored with the placed centre (`Live::main_axis`, read by `Editor::main_axis`), set by the left and the right press for Automatic with Automatic axes only (None is A-NONE: no choice); the candidates are the handle frame's three axes, the greatest |axis · view direction| wins, a tie goes to the earlier of X, Y, Z; the work plane's Preferred Plane bias plays no part. It goes when the placed centre goes (Action Center changed, centre put back, tool dropped). The status line reads "Center placed; main axis Z". Open: nothing else reads the main axis yet, because the Action Axis buttons and the axis handle are still unbuilt (ACR-Q37, "Automatic's axes: the parts still open"); what the main axis does to Move, Rotate and Scale is not in the sheet. A press in a view without perspective leaves it as it is (the rule names Perspective views only).
- ACR-Q47 **RBQ-3, the 5 mm step and snapping (step 7, 2026-12-05, provisional).** Rule: Automatic stores placed centres on a 5 mm step; Screen stays exact. Built (`PLACED_CENTRE_STEP`, `ActionContext::stored_press`): with Snapping on and a target found (a point, edge, polygon or grid snap), the snap wins and is stored exactly as found, with no 5 mm rounding; with Snapping off, or on with nothing in reach, each world coordinate goes to its nearest multiple of 5 mm, the kept depth included. Also provisional: (a) "Automatic" is read as the centre rule C-AUTO, so (none) steps too (one row of the sheet); (b) the centre dragged under Automatic (#145) moves on the step as well; (c) a centre typed or set by a script (`SetActionCenter`) is not stepped; (d) with a Linear falloff the right press's End is the exact press point while Automatic's centre is on the step, so the two can differ by up to 2.5 mm per axis (RB-08 has the centre "go there too").
- ACR-Q48 **RBQ-1, details (step 7, 2026-12-05, provisional).** Rule: in orthographic views the placement depth is the selection centre's depth along the view direction, not the current centre's. Built (`PressView::depth_from`, `Editor::selection_centre`): the "selection centre" is where C-AUTO puts the centre before any press (the box middle of what the tool moves as it is now, the + half under Symmetry, the primary item's pivot in Item mode), for Automatic, None and Screen, left and right press, the centre drag, and the right press's Linear falloff ends. In Top, Front, Right and their opposites the coordinate square to the work plane is the depth along the view, so the rule is exact. In the free Orthographic view the work plane is not square to the view: the press still lands on the work plane and takes the coordinate square to it from the selection's centre (the sheet's hit rule with the new reference), rather than landing on the view plane through the selection's centre. Perspective views are unchanged.
- ACR-Q49 **Origin follows a fixed work plane. *Decided (Jason, 2026-12-07): centre and axes follow the work plane; this reverses ACR-Q38's "Origin's axes are the World's always" (in his earlier tests the ground plane was the work plane).*** Report: with the work plane aligned to a small part (a hair tuft on a head), the Origin handle sat at the world origin inside the body instead of at the base of the part. Built (`Scene::workplane_origin`, `Scene::workplane_origin_axes`): once the work plane is fixed (Work Plane > Plane, or aligned to a selection), Origin's centre is the plane's centre and its axes the plane's frame, tilt included (normal on Y), in components and Items mode; the automatic work plane leaves the world origin and World axes. Every user of the A-ORIGIN axis rule follows: Origin, Axis > Origin, Item World, tool presets' `axis = "world"`. Open: Automatic's axes still follow only a plane fixed to YZ or XY (ACR-Q38 (a)), not a tilted, aligned one.

### AFS Action Center frame (2026-12-14)

- **AFS-Q6. *Answered (spec follow-up, 2026-12-14): AFS-12.*** Local,
  several separate pieces: each keeps its own centre; its axes are its own
  frame (the one it gets alone) related to the first piece's (the one
  holding the lowest polygon) by Q_i = R_i · R_1ᵀ, R = [X, Z, X × Z] of the
  piece's frame (the item's axes for a default-frame piece). Move and Scale
  go along Q_i · F_1, which is each piece's own frame when the first one is
  Selection-style.
- **AFS-Q7. *Answered: AFS-15.*** Local, single piece: flat (selected or
  not) takes Z across it and X its largest spread (AFS-02 signs); not flat
  and lined up with the item's axes (boxes, cylinders, a sphere, an open
  box, a cube turned about one axis) the default frame X = item Z, Y = item
  X, Z = item Y; not flat and turned inside the item its principal-spread
  frame; equal spread every way the default frame.
- **AFS-Q8. *Answered: AFS-13.*** A lone point: Z its normal, Y the item's
  Y made square to Z (the item's +Z when the normal runs along ±Y), X =
  Y × Z. Normal +Y gives X = -item X (was item X).
- **AFS-Q9. *Answered: AFS-12.*** Rotate under Local with several pieces:
  the first piece turns about the world axes, piece i about Q_i · the world
  axes, each through its own centre. Straight-line pieces among several
  keep turning in their AC-73 frame (AC-T73a).
- **AFS-Q10. *Answered: confirmed.*** Transform under Selection, Border and
  Local: rotation as Rotate (world axes, or Q_i under Local), Move and
  Scale along the frame.
- **AFS-Q11. *Answered: AFS-14.*** Symmetry, Automatic: the centre is the
  box of the selected + side points with the selected points on the plane,
  also when the selection reaches across the plane (top-row quads from
  x = -0.5 to 1 centre at x = 0.5).
- **AFS-Q13 (answered 2026-12-14, provisional).** AFS-12 (typed values)
  disagreed with three earlier hand-drag recordings on the islands mesh
  (AC-move-Local-islands, ACS-HL-rotate-local-dragRing,
  ACS-HL-scale-local-dragX: each island in its own frame). Answer: a
  handle drag follows the same Local rules as typed values (AFS-12/15);
  the drag recordings are superseded. `ac_symmetry_rulebook.rs` checks the
  two ACS-HL drags against AFS-12 (the first island keeps its recorded
  points, every other island takes the same change turned by its Q), and
  `action_center_local_axes.rs` the islands move.
- **AFS-Q14. *Answered: AFS-16.*** A flat Local piece facing a negative
  direction, when it is the only piece: Z is its normal as it faces
  (the bottom cap's blue points down). See AFS-Q16 for several pieces.
- **AFS-Q15. *Answered (Jason's hand check, 2026-12-14 15:02Z).*** The
  handle is drawn in the typed frame: on a top cap under Local, blue Z
  along the normal, red X and green Y in the face. Operandi draws Move /
  Scale / Transform arrows from the pivot service's frame (red = typed X);
  `afs_single_element_handle_tests.rs` checks arrows and an arrow drag.
- **AFS-Q16 (provisional).** AFS-16 is measured on single elements. With
  several Local pieces, does a flat piece facing a negative direction
  keep its normal as Z? Doing so would turn two opposite walls of a box
  180° apart under AFS-12 and Rotate would fold them into a wedge again
  (Jason's 2026-11-28 report). Built: AFS-16's polygon and edge frames
  only for the only piece; with several, each flat piece keeps AFS-02's
  signs and edges keep AC-73. A lone point always takes AFS-16's point
  frame. Selection / Border with one point: unchanged (World).

## Keyable Properties channels (GitHub #41, 2026-11-28, provisional)

- KC-Q1 **Which state shows when several apply.** UIC-112 lists the states but not their order. Built: driven first (a key under a driven channel does nothing), then edited / key / animated, then driver, then none / constant. An animated channel that also feeds a link shows its key state, not the arrow.
- KC-Q2 **Layer channel names.** A material or texture layer's settings key by their label in snake case (`diffuse_amount`), the same keys the node view wires into; the table channels keep their names (`opacity`). Provisional until the reference name map names material channels.

- **MSF-B1 Per-op falloffs, step 1, provisional** (BEHAVIOR-MESHOP-FALLOFFS, #43; replaces MOQ-67). Falloff items (`Item::falloff`, v69) and a typed Falloffs slot (`MeshOp::falloffs`, a list of `{falloff, blend}` links) on the 50 MSF-07 op types (`FALLOFF_OPS`). One falloff per op for now: Add/Link replace. Weights are read in the falloff item's space; a new falloff copies the mesh item's transform and parent and is fitted to the op's Center/Size/Axis. Old Falloff steps convert on open; new ones are refused. Not yet: the Blend row for a second falloff, Strength, selection/vertex-map falloffs, UV and vertex map steps weighed (their rows say "Not shaped by falloffs yet"). Deformers get the slot too (MSF-08, provisional until Jason's OK): weight times Strength; an old Falloff step under a deformer moves into its slot on open.
- **PRIM-Q05 Depth of a flat base seen end-on, provisional** (forum report 2026-11-28). Cube/Cylinder/Sphere: draw the base in a Top, Front or Right view, then drag again. The depth axis points at the viewer, so its handle has no screen length. Built: a drag anywhere (or on the end-on handle) moves the depth side by the vertical drag, up the screen toward the viewer, at the view's scale. Was a refusal ("Can't tell which Cube side..." / "viewed end-on"). Does the reference give depth in these views, and which way?

## Render passes (2026-11-28, branch render-passes, provisional)

No spec; behaviour follows Leonard Billeke's PassMonkey kit (render_passes.rs).

- RP-Q1 A pass stores values as `item.channel` text; activating writes them through the channels' own commands, deactivating writes the saved base back. Keyed channels get a static value (a pass doesn't hold curves).
- RP-Q2 While a pass is active, an edit of a group channel goes into that pass (checked after every undo step); edits of other channels stay in the scene.
- RP-Q3 Two groups sharing a channel: the group activated last decides it; Shared Channels lists them, nothing stops it.
- RP-Q4 Batch renders name files `<name>_<pass>.<ext>` (combinations: names joined with " + "), png or exr, in the project's renders folder; the batch leaves no undo step when the scene ends as it started.
- RP-Q5 The Image Viewer's Pass list narrows the strip to one pass's renders; strip number keys still count every slot.
- RP-Q6 Rec leaves out selection, lock, label, tooltip, user tag, pick-walk, drop, redirect and target channels, and scene time.
- RP-Q11 Items of a pass group (GitHub #188): an ordered item list saved with the group (native version 78). Membership changes no value; it feeds the Channels picker, Passes From Items with nothing selected, and selecting the group's items. Removing an item keeps its channels unless asked (`channels:true`); deleting an item drops it.
- RP-Q12 Pass groups show in the Groups panel below the item groups, each with Passes / Items / Channels under it; clicking a pass activates it, its eye shows the active one. Drag and drop: items from the Items list or the 3D view, and channels by their label in Properties or the Channels panel, join the pass group they are let go over, anywhere on its rows (items go to Items, channels to Channels).
- RP-Q14 LXO import of pass groups (GitHub #1012, provisional, no spec): a `group` tagged `GTYP=render` is a pass group; its passes are the `actionclip` items it links to, in link order, named by their `ACPA` tag (Render flag from `enable`); each pass's values are the scene-kind action layer with that name, else the one layer with records on that pass item alone (a layer's header ID is its place, not the pass's). Channels come from `chanGroups` links, items from `itemGroups`. Material values are converted by rebuilding the material with the pass's values and keeping the layer settings that change. No pass is active after import. To confirm: the active pass a file was saved with, pass values on channels the group does not carry (left out), and a pass's render camera (`cameraIndex` on the render item, left out).

## Steve's bug batch (GitHub #85 #86 #90-#93, 2026-11-28)

- SBB-Q1 **Polygon tools from Vertex or Edge mode (#86) replaces SI-03.** A contributor reports the reference treats a polygon tool started in Vertex or Edge mode as working on every polygon, even with polygons selected earlier. Built: every polygon (as Polygon mode with nothing selected); the mode and its selection stay; Spike too. Sketch Extrude and Curve Extrude still refuse (SI-03). Research to confirm, and whether the path tools follow.
- SBB-Q2 **Vertex Bevel with nothing selected (#93) replaces SI-12's refusal.** Built: every point, as Vertex Extrude (VE08). Research to confirm.
- SBB-Q3 **Grouped Polygon Bevel on a whole closed mesh (#85).** Reported as growing in every direction. Built: no border, so no walls; the points shift along their normals and Inset does nothing. Research to confirm what Inset does there.

## Muscles, demo slice (MUSCLES spec MU-01..51, 2026-11-29, branch muscle-deformer-demo, provisional)

Built: the Muscle and Muscle Push Mesh Stack steps, Add Muscle, Attach Muscles, Set Rest, Add Arm Muscles and `operandi.muscle.query`. Where the spec left room:

- MU-Q1 **Capsule profile.** MU-11 gives the values, not the curve. Built: the radius runs from Radius × End Radius at each end to Radius in the middle along a half sine wave, with a point at each tip; the bulge (MU-13) scales the middle fully and the ends not at all, along the same wave. Offset Start / Offset End move that end along the Start-End line toward the other end, as a percentage of the distance between them (0% or more; together at most 95%). End Radius is a fraction of Radius (default 35%).
- MU-Q2 **Fatness limits.** The middle never gets thinner than 0.2 × or fatter than 5 × its rest radius, so a muscle whose ends nearly meet doesn't blow up. Tension adds its value to the factor (0.5 = half as fat again).
- MU-Q3 **Rest Length when made.** Read with the scene in its setup pose when it has one (Setup mode's values), otherwise as it stands. Set Rest reads it as it stands now (MU-12), like Wrap's Rebind.
- MU-Q4 **Tension keys (MU-14).** Mesh Stack values hold no keys yet (KC, "not yet keyable"). Built: the muscle item has a `muscleTension` channel that is the step's Tension; it keys through `operandi.key.set channels:<muscle>:muscleTension` and the channel list. The Tension row in Properties has no status light yet.
- MU-Q5 **Add Muscle with one item picked.** MU-16 covers two and none. Built: with fewer than two items picked, two new locators are made as if nothing were picked; more than two use the first two. The command form (`operandi.muscle.add start: end:`) wants both or neither.
- MU-Q6 **Push direction and fade.** MU-21 says "outward" and "fading smoothly". Built: straight away from the muscle's Start-End line; full at the muscle's surface and inside it, fading with a smoothstep to nothing at Reach beyond the surface; nothing past the tips. Weight Map scales it per point; Strength scales it all.
- MU-Q7 **Jiggle numbers (MU-30).** Built: a damped spring on the fatness, run over the half second before the frame at eight sub-steps a frame, so any frame gives the same answer however you reach it (MU-31). Stiffness 0-100% maps to 2-12 Hz; Damping 0-100% to a damping ratio of 0.05-1; Jiggle scales how much of the spring's lag and overshoot is shown. The spring reads keyed motion only: dragging a joint by hand shows no jiggle.
- MU-Q8 **Arm muscle placement (MU-40).** Sizes come from the rig's height. Each muscle's ends are new locators parented to the upper arm and forearm joints ("Bicep Start L" ...), so they can be moved by hand; placement is by proportion (bicep in front, tricep behind, ending on the point of the elbow), not fitted to the mesh. Running it again leaves arms that already have their muscles alone.
- MU-Q9 **Out of renders (MU-41).** There was no per-item "wire only" or "not in renders" state for meshes. Built: a muscle draws as wireframe in the 3D view and is left out of Cycles renders; a Show in Renders checkbox on the Muscle step brings it back. The Items list eye still hides it everywhere.
- MU-Q10 **Start and End pickers.** A new field kind lists every item (MU-10), where other steps' pickers list meshes or locators only.
- MU-Q11 **Add Item.** Muscle sits in the Add Item browser's "Deformers" category (an IL-02 category that was hidden while it had nothing Operandi makes); Muscle is the only entry.
- MU-Q12 **Icons.** Add Muscle, Attach Muscles, Set Rest and Add Arm Muscles use existing icons as placeholders (capsule, skin-mesh, update-rest-pose, biped-rig) until the studio icons Muscle and Attach Muscles are rendered and approved. *Update 2026-11-28:* studio icons `muscle` and `attach-muscles` rendered and wired (Add Muscle / Muscle step, Attach Muscles / Muscle Push step), awaiting Jason's visual approval; Set Rest and Add Arm Muscles keep their existing icons.
- MU-Q13 **On the item (Jason, 2026-11-29).** A selected muscle shows its Muscle step in the item's Properties (in place of Subdivision), has the muscle icon in the Items list, and a new muscle gets a red wireframe colour through Draw Options (CP-D07), which the user can change; a muscle always draws in that colour, lifted halfway to white while selected (changed 2026-11-29: the view's active wire colour made a selected or last-touched muscle near black). *Built.*

## Viewport zones and the Windows pie (2026-11-29, branch layout-pie-2, provisional)

Built on Leo's request (window_pie.rs): three fixed zones around the view
area, each on or off with a content the user picks, and a pie
(`pie.windows`) that toggles them and switches layouts.

- **WIN-PIE-Q1 Zones, sizes, defaults.** Leo's: Left Viewport about 40% of
  the views' width and as tall as them; Right Viewport about 22% of the
  width and the full height; Lower Viewport about 35% of the height, under
  the Left one and the views but not the Right one. Defaults: Preview,
  Mesh Stack, Schematic. Built: zones are dock-tree panes beside the view
  area, never in its frame tree (LAY-Q11); closing one gives the views
  exactly their room back. Provisional: after any zone change the open
  zones go back to these sizes (a divider drag on another zone is lost);
  one content shows in one zone at a time; a side-column panel a zone
  shows leaves its tab group meanwhile; the zones and their contents are
  kept per layout in `window-zones.json` in the data folder, not in the
  layout files; in a layout already docked by hand (side columns in the
  dock tree) the zones go around the whole tree. Until Jason's side-column
  rework says where these kinds live.
- **WIN-PIE-Q2 Key: Option+Space (Alt+Space).** Leo chose Alt+Space for
  this pie (2026-11-29). UIC-63 gives Alt+Space to the quick-access
  popover, which isn't built yet; the popover would need another key.
  **Needs the maintainer's decision.**
- **WIN-PIE-Q3 The strip and the pie's slots.** Each zone, and each view
  while a zone is open, has a row of content icons from the existing
  icon set (placeholders until the icon studio has zone icons: cube,
  uv-unwrap, eye, render, stacked, schematic, tree-node-material,
  tree-shader, hierarchy). On the views only 3D View and UV View act (in
  place); the rest are greyed. The pie: W/E/S the zones, N, NE, SE, SW,
  NW the first five layouts (Operandi ships three: Model, Animate, UV).

## Muscles, stage 2 part A: any item drives the skin (MU-60..66, 2026-11-29, branch muscles-stage2-a-item-influences, provisional)

Built: the skin step takes any item with a place as an influence; `operandi.skin.addInfluence`, `fillByDistance` (and its dialog) and `removeInfluence`. Where the spec left room:

- MU-Q20 **Fill by Distance's fade (MU-62).** Built: measured in the setup pose from the item's own position (not its shape or bounds), full weight at the item, a smoothstep down to nothing at Radius. Default Radius 10 cm. Filling again replaces the influence's map; points now outside lose it. Where the item takes a point whole, the others keep a trace (one part in a billion, together) so their proportions survive for Remove.
- MU-Q21 **"The same Normalize rule as removing a joint" (MU-64).** There was no command that takes a joint out of a skin. Built: Remove Influence (joints too): the map is deleted (keepMaps keeps it) and at each point it held the others are scaled back up to 100%. Needs Setup mode, like Bind and Unbind. Deleting the item from the scene leaves its entry in the skin as a missing influence, as a deleted joint does (SK), and the others share the point at evaluation.
- MU-Q22 **Map name clash.** Two influences with the same item name: the second map is "<name> (2)". A map follows its item's rename as a joint's does (SK-23).
- MU-Q23 **What can't be an influence.** An environment (no place) and the bound mesh itself are refused. Cameras and lights are allowed.
- MU-Q24 **Weights list (MU-65).** Read as the Skin row's influence list in the Items list: an item shows the icon it has in the list. Selecting an influence item selects its weight map for the brushes, as SK-40 does for joints. The influence menu gains Fill by Distance… and Remove Influence.
- MU-Q25 **Icons.** Add Influence and Fill by Distance use existing icons (add-joints-to-bind, smooth-weights) until the studio's Add Influence icon is rendered and approved; the spec lists no icon for Fill by Distance.
- MU-Q26 **Dual Quaternion.** An item influence's scale is dropped under Dual Quaternion, as a joint's is (SK-33).
- MU-Q27 **What Fill by Distance measures to (MU-62; Mac QA 2026-11-29).** "Within a Radius of the item" was first built as the item's origin, which for a muscle is the world origin, far from its body, so nothing was filled. Built now: the origin for locators and groups; the nearest edge of the mesh for a mesh item; the Start to End line for a muscle. Note MU-63 still holds: a mesh or muscle influence moves the skin only when the *item* moves, and a muscle's item doesn't move when its ends do, so a muscle used as an influence holds its points still while the joints move. Shape-following is Muscle Push. *Provisional.*

- MU-Q30 **Which values get a light (MU-70).** Built: Tension and Bulge only, as the spec names them. Bulge became a channel (`muscleBulge`) so it can hold keys like Tension. Jiggle, Stiffness, Damping and Radius stay plain values. *Provisional.*
- MU-Q31 **What counts as a hand drag (MU-71).** The spec says dragging a Start or End item, or a joint that moves one. Built: with playback stopped and out of Setup, any move of a muscle's ends at an unchanged time wobbles it in the 3D view, whatever moved them (a tool drag, a typed value, undo). A change of time (stepping, scrubbing) or of the muscle's own values never does. *Provisional:* undo and typed values wobble too; say if only tool drags should.
- MU-Q32 **How the wobble settles (MU-71).** Built: the MU-30 spring (Stiffness, Damping, scaled by Jiggle) runs on the wall clock, and its effect fades to nothing over the 0.5 s after the ends last moved, so a loosely damped muscle is still within the half second the spec asks for. Jiggle at 0 never wobbles. With several 3D views open they share one spring per muscle. *Provisional.*
- MU-Q33 **Hand test (MU-72).** The scripted half (second bound mesh, mesh bound later, run from Animate at another frame, undo/redo, save/reopen) found nothing to fix. The eyes-and-mouse half (docs/MUSCLES_ARM_GUI_QA.md: muscles sit inside the skin, sizes look right, the swell looks right) needs the Mac. *Open until run.*
- MU-Q40 **Where body muscles sit (MU-80).** The spec says between the joints that make sense, offset so they lie under the skin. Built: placed from the skeleton only (a fraction along a bone, then in front, behind, above or below it, in character heights), not from the bound mesh, so on a thin or bulky character they may poke out or sit deep until the anchors are moved. Each muscle ends past the next joint so folding it changes the length: thigh front on the kneecap, thigh back down the back of the shin, calf on the heel, forearm top and underside on the two faces of the hand, pectoral from chest joint to the front of the upper arm. *Provisional; the numbers want a look on a real character.*
- MU-Q41 **Names (MU-80).** Built: Bicep, Tricep, Forearm_Top, Forearm_Under, Thigh_Front, Thigh_Back, Calf, Pectoral, each with _L or _R. *Provisional.*
- MU-Q42 **Add Arm Muscles stays (MU-80).** "Extends Add Arm Muscles" is read as a second command that includes the arm pair; Add Arm Muscles is still there and Add Body Muscles skips muscles it already made. *Provisional.*
- MU-Q43 **What Mirror Muscle mirrors across, and how it finds the twin (MU-82).** Built: the rig root's own X = 0 when the muscle or its ends belong to a rig, else the world's X = 0. The twin is the item with the same parent and the name with _L and _R swapped; with no side in the name it is "<name> Mirror". An end that is a rig joint uses the other side's joint (a centre joint is shared); any other end gets an anchor locator with the swapped name under the twin of its parent, moved there on later runs. Values copied: all of them, Rest Length included. Keys on Tension or Bulge are not copied. A muscle whose two ends are both on the middle is refused. *Provisional.*
- MU-Q44 **Second demo scene (MU-83).** Built by a test from an ACS3 Biped with capsules standing in for a body (no character mesh is available to the build side), the full muscle set with Jiggle, and a one-second flex of both elbows and knees. A walk needs the rig's controllers (ACS3 phase 2). *Provisional: a flex, not a walk.*
- MU-Q45 **Unbound rigs (MU-80; Mac QA 2026-11-29).** The spec says "on a bound ACS3 Biped". Built: Add Arm Muscles and Add Body Muscles also run on a rig with no mesh bound yet; the muscles are made, and a later run attaches whatever has been bound since. *Provisional; say if it should refuse instead.*
- MU-Q46 **Setup pose (MU-80, MU-82; Mac QA 2026-11-29).** Muscles are placed, measured and mirrored from the setup pose read straight from the scene (keyed channels at their setup values), without switching the scene into Setup mode and back, so the frame, pose and mode showing are untouched and undo can't change them. A pose that was never keyed *is* the setup pose, so it is what gets used. *Built.*
- MU-Q50 **Torso, neck and jaw muscles (MU-100, stage 3).** Built like MU-Q40: placed from the skeleton only, in character heights. Deltoid from the collarbone bone to the top of the upper arm; Trapezius from the back of the neck to the top of the collarbone; Lat from the middle of the back to under the upper arm; Glute from the back of the hips to the back of the thigh; Abs from the front of the chest to the front of the hips, either side of the middle; Neck from the top of the breastbone to behind the ear; Jaw from the cheekbone to the back corner of the jaw. The ACS3 head and jaw bones point forward, so their ends sit along and beside those bones. *Provisional; the numbers want a look on a real character.*
- MU-Q51 **Face muscles (stage 3).** The ACS3 Biped has a head, jaw and eyes but no face joints, so only the jaw muscle is built. *Open: more face muscles wait for face joints.*
- MU-Q52 **How colliding muscles give way (MU-111).** Built: each point of a colliding muscle inside another colliding muscle moves straight away from that muscle's centre line by half of how deep it is, so two muscles meet about halfway; a point never moves more than 90% of the way to its own centre line. No volume is kept: a flattened muscle doesn't bulge out elsewhere. Collide works on any muscles with it on, not just ones in the same rig. *Provisional.*
- MU-Q53 **Combining colliding pushes (MU-112).** Built: the strongest colliding muscle's push counts in full and each weaker one adds only what it pushes past that in its own direction; muscles with Collide off still add up (MU-21), on top. *Provisional.*
- MU-Q54 **Peak shape (MU-120).** Built: the half sine wave of MU-Q1 is stretched to rise from Start to the peak and fall from the peak to End; the bulge (MU-13) follows the same curve. 50% gives exactly the old shape. *Provisional.*
- MU-Q55 **Old scenes (MU-110, MU-120).** Saved Muscle steps without Peak or Collide read as 50% and off, so they look as they did. Running Add Body Muscles again on a stage 2 rig adds only the new muscles; the old ones keep Collide off until it is ticked. *Built.*
- MU-Q56 **Sliding (stage 3 "still out").** Muscle Push already moves skin straight out from the muscle's line wherever the muscle is now, so the skin slides over a muscle rather than being carried along it. The opposite, skin that sticks to and is dragged along with the muscle, isn't built. *Open: say if sticky skin is wanted.*

## Profiles, Slice 1 (BEHAVIOR-PROFILES 2026-11-18, branch profile-library, provisional)

Built: one shared library of 16 1D profiles, pickers in Bevel, Edge Bevel / Edge Chamfer and Loop Slice, Save Profile Preset. Where the spec left room:

- PR-Q04 **Starter set.** Jason OK'd the 16 1D shapes (2026-11-29). The 16 2D shapes wait for Slice 2, when a tool can use them. *Decided.*
- PR-Q05 **Several curves in one item.** Built: the selected curve is saved, else the first; the status line says how many there were. *Provisional.*
- PR-Q06 **Segments with a profile.** Built: Linear and Smooth keep their measured counts (1, 2, 3, 4, 8). Every other profile takes any count: Segments 1 uses the profile's own points (the nearest thing to "automatic"), more resamples it evenly along its length (so sharp corners can be cut off at low counts). No Segments 0. *Provisional.*
- PR-Q07 **2D profiles in 1D tools.** Built: hidden (Bevel, Edge Bevel and Loop Slice list 1D only). No "show all" toggle yet. *Provisional.*
- PR-Q08 **Profile file and drawing plane.** Built: its own small JSON file, `.opprofile` (format version 1), not a cut-down scene like other presets, since it holds no items. The curve is read as the view facing its Axis shows it: Z (front) X across / Y up; X (side) -Z across / Y up; Y (top) X across / -Z up. A 1D profile is stored left to right, starting at out 0, scaled so it runs 0..1 across; the drawn size is kept (PR-Q03). Centering affects 2D only. *Provisional.*
- EBC-Q-PRF1 **Edge Bevel with a profile (PR-21, PR-Q02).** Built: the profile is turned and scaled so its first point lands on one side of the strip and its last on the other; a corner shape's (1, 0) is the far corner of the parallelogram on the two sides, so Round bulges toward the original edge (matching Round's arc) and Cove away from it; a groove's depth goes into the surface. Reverse Direction reads it from the other side; Reverse Depth mirrors it across the strip's chord. Depth blends it with the flat chord, as for Round. Segments 1 uses the profile's own points (up to 64 rows). Corners where strips meet keep their own fills. *Provisional.*

## Mesh Stack selection items, step 1 (BEHAVIOR-MESHOP-SELECTIONS v1.1 MSS-01..22, 2026-11-29, branch meshop-selections-1, provisional)

- **MSS-Q01 Where selection items live.** In `Scene::selection_items`, with their own id range, not as `Scene::items`: they have no transform, never render or export, and stay out of the Items list (MSS-50) without special cases. Stack Helpers (MSS-51, step 8) will list them.
- **MSS-Q02 Copies get their own items.** A mesh that appears in an edit (Duplicate, paste, Unmerge) and shares selection items with another mesh gets copies, so a copy's selection is its own. Linking an existing item on purpose (step 2) shares.
- **MSS-Q03 Default Blend per kind.** New rows default to Add (v1.1, Steve Hill); Select Symmetric and Select Conditional Loop default to Override, because Add would keep the selection below as well as the mirror or the loops.
- **MSS-Q04 Index buttons.** Set / Add / Remove / Clear edit the op's lowest Select by Index row (made at the bottom when there is none); Clear empties it instead of removing it, which counts as no selection (MSS-13). Script indices for `selop.edit` now count every row, the Select by Index included.

## Work Plane button aligns to the selection (GitHub #142, 2026-11-29, branch workplane-fit-selection, provisional)

No spec; built from Leo's report that the reference's Work Plane button aligns the work plane to the selection on a click.

- **WP-FIT-Q1 Slanted selections.** Operandi's work plane is a major plane with a centre, so the fit takes the major plane nearest the selection's normal through the middle of its bounding box. The reference turns the plane onto the selection; that needs a rotated work plane in every drawing tool. *Provisional.*
- **WP-FIT-Q2 Nothing selected.** Built: a click goes back to the automatic plane through the origin. *Provisional.*
- **WP-FIT-Q3 Settings.** Built: right-click on the button opens Work Plane Settings (as Snapping's button). *Provisional.*

## Work Plane stage 1 (spec work-plane-2026-12-06 v1, 2026-12-06, branch work-plane-button)

Built: WP-10..13 (button grey/lit toggle), WP-20..28 align rules, WP-40 reset; a click always shows the plane (Jason, 2026-12-06); plane changes are undo steps and a turned plane is saved (native version 95). WP-FIT-Q1..Q3 above are replaced by this.

- **WP-Q2 (built as recommended)** several polygons: Z along the first polygon's longest edge. *Provisional.*
- **WP-Q3 (built as recommended)** two points or one edge: Z along the line, normal as near world up as it can be. *Provisional.*
- **WP-Q4 (built as recommended)** normals that cancel, or nothing at all: the major plane facing the view. *Provisional.*
- **WP-Q5 (built as recommended)** several items: the first selected item's position and axes. *Provisional.*
- **WP-STAGE-1 Tools on a turned plane.** Placement, hauling and snapping (WP-60..69) still use `Workplane::plane`, the major plane nearest the turned one, through its centre; only the grid draws turned. Next stage.
- **WP-ALT-CLICK** Option-click opens Work Plane Settings, not the WP-15 pop-over (not built); right-click still opens them too. *Provisional.*

## Work Plane stage 2 (spec work-plane-2026-12-06 v1)

- **WP-29 surface roll.** Align to Geometry keeps Z as close to its previous direction as the surface allows. *Provisional.*
- **WP-Q6 (WP-29b).** Align to View uses the camera target as the centre. *Provisional.*
- **WP-Q8 (WP-33).** Walk uses one minor grid step at the plane in the view. *Provisional.*
- **WP-14/WP-40 visibility.** Every plane edit shows the grid, including a reset to Automatic.
- **WP-50/WP-71 keypad toggle.** Keypad `*` is pending because egui has no distinct `NumpadMultiply` key. The **Show Work Plane** setting controls visibility.

## LightWave LWO import and export (no spec; 2026-11-30, branch lwo-import, provisional)

Built from the public LWO2/LWOB format documents; nothing here claims Modo parity.

- LWO-Q01 **Colour space.** Surface colours (COLR) are read as sRGB and turned linear, and written back as sRGB. *Provisional.*
- LWO-Q02 **Surface values to the material.** Base colour = COLR × DIFF; SPEC → Specular weight; GLOS → roughness 1 − GLOS; REFL → metalness; TRAN → transmission with RIND as IOR; LUMI → emission (colour × LUMI). Export inverts this (DIFF 1, so a round trip folds diffuse into the colour). *Provisional: approximate, not a renderer match.*
- LWO-Q03 **Image layer order.** BLOKs are stacked by ordinal with the lowest at the bottom; only UV-projected IMAP layers on COLR, LUMI, SPEC, GLOS, REFL, TRAN come in. *Provisional.*
- LWO-Q04 **Pivots.** A layer's pivot becomes the item position and points are stored relative to it (world places kept); a child's position is its pivot less its parent's. Export writes the item's world position as the pivot and bakes rotation and scale into the points. *Provisional.*
- LWO-Q05 **LWO3.** Layout 2025 FORM SURF imports the connected Standard or Principled node and static Scalar links. Layout 2025.0.5 saved both surface NSTA states as 1. Its renderer followed a Scalar wired to Luminous with either flag, including after saving. Follow these connections for both values. Other editors remain untested. Are all authored colours linear across project colour settings? *Provisional* — use linear values and approximate shading through OpenPBR. Keep source records as material group tags.
- LWO-Q06 **Image nodes.** Layout 2025.0.5 prioritizes the numbered clip over inline RGB and alpha settings. How should project defaults and custom profiles transfer? *Provisional.* Support linear and sRGB overrides with approximate gamma. Assume ordinary colour stills use sRGB and data uses linear.
- LWO-Q07 **Surface detail.** Do slopes and tangents match across renderers? *Provisional.* Keep static strengths, scale bump from native default height and use tangent-space normals.
- LWO-Q08 **UV space.** Layout 2025.0.5 ignored spatial position and rotation under UV projection. Is there a portable editable UV transform? *Provisional.* Preserve dormant controls and bake rotation after repeat into a separate UV map.
- LWO-Q09 **Linked edits.** How can saved instance identities be verified after a topology change or a scene rebuild? *Provisional.* Require ordered point connectivity, layer pivots, surface assignment and shot item IDs to match. Publish new files. Leave the originals and live shot alone.

## LightWave LWS scene export and import (no spec; 2026-11-30, branch lws-scenes, provisional)

Based on the public LWSC version 3 scene document and measurements of generated LWSC 8 scenes in Layout 2025.0.5. Ordinary export uses LWSC 8. On generated LWSC 3 exports, Layout's conversion multiplied intensity by 3.14, treated colour values as linear and reset the measured point and spot falloff to zero.

- LWS-Q01 **Object path.** Export writes the object file's absolute path in `LoadObjectLayer`; import tries that path, then beside the scene, then `Objects` beside it or one level up. *Provisional.*
- LWS-Q02 **Zoom Factor.** Layout 2025 uses 2 × focal length / aperture height. For horizontal fit, export divides film width by display aspect. Without aperture height, assume the legacy horizontal convention. SDK field angles and lens settings agree at 24 fps on square and non-square pixel shots, including a 35 mm lens and animated focus, zoom and f-stop. A 1440 × 1080 half-size shot with 4:3 pixel aspect has a 960 × 540 square-pixel equivalent. SDK resolution reports the original dimensions. Check final render size and fractional rounding separately. *Provisional.*
- LWS-Q03 **Light intensity.** 100 % (1.0) means a new Operandi light of that kind's default intensity. Measured point and spot falloff codes 1 to 3 become SDK code 1 on LWSC 8 resave. Inverse distance is an approximation. *Provisional.* Physical attenuation and rendered brightness remain unverified.
- LWS-Q04 **Light colour.** Explicit Linear and sRGB profiles on LWSC 8 lights match the 2025 SDK colour after multiplying linear RGB by relative intensity. Unknown profiles use an assumed sRGB transfer. Legacy files use the earlier sRGB approximation.
- LWS-Q05 **Spotlight cone.** On Layout 2025.0.5 the static cone half-angle and edge are degrees. Keyed channels use radians in both spellings. At 24 fps the reported half-cone stops at pi and the soft edge stops at the evaluated half-cone. Preserve a linear crossing with an additional native key. *Provisional.* Check nonlinear overshoot and renderer behavior.
- LWS-Q06 **Animation.** Layout 2025.0.5 recomputes full TCB handles. For full LWSC 8 Hermite and shape 2 spans, divide incoming and outgoing parameter slots four and five by the elapsed seconds between the two neighboring keys. The missing endpoint neighbor contributes 1/3600 s. Layout normalizes shape 2 to 1. On measured 24 and 30 fps motion the linear tails agree with a secant 1/1800 s inside the span. Full weighted time inversion matches a 1 microsecond stopping tolerance. The optional native key field is versioned separately from ordinary curves. A measured 15-frame weighted slide at 30 fps reproduced all 11 positions in Layout, including frames 31, 33 and 37 beyond the shot range. The 33 samples on the other three tracks stayed unchanged. *Provisional.* Check subframes, other rates and extrapolation opposite a repeating boundary before broadening the measured cases.
- LWS-Q07 **Pivots.** At explicit RotationOrder 3, Layout 2025.0.5 object placement agrees with Position + PivotHPB(degrees) times MotionHPB(radians) times Scale times (point minus PivotPosition). Two nonzero turns and two scales match child origins. All eight independently transformed mesh points on the large-turn pair agree within 0.00000028 m. A scene copy translating the nonuniformly scaled parent by 0.5 m on X reproduced the measured shift at all four transformed vertices. Combine a static source pivot turn with static item orientation and retain the pivot position. Scene copies keep the raw turn and refuse item rotation changes on these items. *Provisional.* Retain guards on animated item rotation with a turned pivot, legacy and camera or light turns, and other explicit orders. Verify those cases separately.
- LWS-Q08 **Mixed curves.** At 24 fps, 432 SDK positions on the 36 neighboring shape pairs and 36 additional controls match using slot five as the outgoing delta into weighted Bézier, or the two-neighbor secant and zero slope from linear and stepped keys into ordinary cubics. From weighted to ordinary cubic, the outgoing delta is the slope from the key to the absolute outgoing control point times 1/3600 s. Refuse source-copy shifts across that join. *Provisional.* Check near-coincident control times, first-key joins and other rates separately.
- LWS-Q09 **Rest pose and skin.** Layout 2025.0.5 writes standard bone rest directions in degrees and motion rotations in radians. Keep separate local setup and motion values. With order 3, static mesh space and unit-strength map-only normalised bones, linear skinning matches the transformed points in six samples of each of three controls. The largest point difference was below 0.00000023 m, including a single weight of 0.5 and a nonzero rest turn. On a fourth control, applying the relative object morph before skinning matched within 0.00000017 m when replaying the measured joint rotations. A single relative Morph Mixer after Bones displaced the same weighted point after skinning. That order agreed within 0.00000015 m in the native comparison. Applying the named offset earlier missed by 0.389 m at the peak. *Provisional.* Verify animated mesh space, other weight modes, plugin-driven motion and other deformer orders separately.
- LWS-Q10 **Endpoint timing.** On Layout 2025.0.5 at 24 fps, multi-key channels with Repeat and Reset apply the post behavior at the exact final time. Negative whole Repeat periods use the first value. A single linear key holds through Reset. For linear pre-extrapolation from shape 3 into shape 4, the slope is Δvalue × Δseconds / (Δseconds + 1/3600 s). With first shape 0 or 4 the measured pre-extrapolation was flat. These conventions travel only on affected Layout curves in native version 136. *Provisional.* Check other single-key shapes, nonzero TCB settings and other frame rates.
- LWS-Q11 **Goals, targets and sampling.** Layout 2025.0.5 on the generated straight chain with two HController 3 links and a FullTimeIK position goal bends towards negative X when the goal stays in front, in the heading plane on the positive X side. The native analytic solver's maximum measured point discrepancy was below 0.000019 m, including a translated goal. An Upper bone with TargetItem and both HController and PController 1 aimed correctly. Code 2 left rotation zero on the same shot. These observations cover the measured static owner and default control settings only. Capture other solved skeletons explicitly at whole frames. *Provisional.* Check other controller options, roll, limits and intermediate motion independently.

## Hydra kit, Storm shadows (2026-11-29, branch hydra-h2, provisional)

- HY-Q01 **Storm shadows off on the Mac.** Storm's shadow maps don't draw with Metal in OpenUSD 26.08, so the helper turns them on only when Hgi isn't Metal (OpenGL or Vulkan: Windows and Linux), for distant lights only, and on the Mac notes "Storm can't draw shadows on macOS yet". The non-Mac path hasn't been run (Storm ships on the Mac only so far). *Provisional.* TODO: recheck Storm shadows on Metal at the next OpenUSD update.

## Right-click Action Center placement (UIC-320, RB-01..RB-11, 2026-12-01, branch ac-right-click, provisional)

- RB-Q01 **A plain right click with a Linear falloff.** RB-08 says it sets Start and End both to the press point, but core refuses a Linear falloff whose ends meet. Built: the falloff stays as it was (under Automatic the centre still goes to the press). *Provisional.*
- RB-Q02 **Radial radii in a turned view.** RB-09 sets the radii "on the matching view axes". The falloff's radii run along X, Y, Z, so each takes the drag along screen right and up in proportion to how far that axis lines up with them (exact in Top, Front and Right; a blend in a turned Perspective view). Cylinder and Screen falloffs keep MN-03.2's right drag. *Provisional.*
- RB-Q03 **Order of right-button claims.** The Selection falloff's Steps, Airbrush / Soft Drag size and Soft Selection Radius right drags still come first; the placement takes the press only when none of them does. *Provisional.*

## Hydra kit, Arnold (2026-12-01, branch hydra-h6, provisional)

- HY-Q02 **Arnold in the live view.** Start: Arnold's plug-in built into the kit, a live session (`operandi-hydra live`) with `OPERANDI_KIT_RENDERER=arnold`. Actions: the first picture comes red with depth; then the view (camera) changes. Arnold's log shows it rendering the new view, but the colour and depth buffers the helper reads stay empty and say converged. Unclear whether arnold-usd needs something else from the engine after a free-camera change. Built: the Display menu's live mode stays Storm only; Arnold is F9 and Render Range only. The test is `a_live_arnold_session_draws_the_red_cube_and_follows_the_camera` (ignored). *Provisional.*
- HY-Q03 **Arnold's licence check.** Each Arnold render (and the first live picture) waits about 10 s for Autodesk's licensing before rendering with a watermark. Not changed (setting ARNOLD_LICENSE_ORDER=none would skip it but is the user's licence choice). *Provisional.*
- HY-Q04 **Another Arnold version than the kit's** (branch hydra-arnold-kit). Start: the Arnold kit (built for 7.5) on, Arnold Folder pointing at a 7.4 or 7.6 install. Provisional: the library is still loaded and Preferences warns ("This is Arnold 7.4…; the Arnold kit was built for Arnold 7.5. It may not load."); a crash only stops the helper. Alternative: refuse a different major.minor outright.
- HY-Q05 **Get Arnold Kit… picks the newest release with a package for this computer**, not the newest Operandi can load; a kit for a newer kit API is then refused by the Install Kit dialog. Provisional until releases carry a minimum Operandi version.

## Duplicate Mode on the transform tools (GitHub #184, 2026-11-30, branch move-duplicate-mode, provisional)

Built from Leo's feature request (no spec beyond IT-PHY-04): Duplicate Mode (Duplicate / Instance) on Move, Rotate, Scale and Transform; Control+Shift on a handle in Items mode copies the selected items that way and drags the copies.

- TDM-Q01 **Which items, and where.** Every selected item is copied (before: only the primary one). Each copy keeps its source's parent and goes to the end of the item list, as Item > Duplicate does; a selected child is not re-parented under its parent's copy. *Provisional.*
- TDM-Q02 **Instance of what.** Instance makes Mesh Instances of the mesh items (an instance of an instance points at the first source); items that can't be instanced (locators, lights, cameras) are copied. In Duplicate mode a copy of an instance stays an instance of the same source, as Item > Duplicate does today. *Provisional.*
- TDM-Q03 **One setting for the session.** The mode is shared by the four tools and kept until quit (not saved, not per tool). Greyed in Vertex, Edge and Polygon mode, where Control+Shift copies polygons (HM-06). *Provisional.*
- TDM-Q04 **Loose points (#799).** In Vertex mode Control+Shift with Move, Rotate, Scale or Transform copies selected points no polygon uses (point clouds) with their vertex maps; copies get fresh Replica Ids. Move with any selected point that has edges keeps the DT-23 slide and copies nothing; Rotate/Scale/Transform copy whole polygons plus the loose points. Copies keep the source's vertex set membership. *Provisional.*

## Replicators 2.0, part 1 (stable ids, weighted variants, Convert to Instancer; 2026-11-30, branch replicator-stable-ids, provisional)

Leo's Replicators 2.0 spec draft (beyond Modo where marked; built to show Jason and the community). Where the draft left room:

- RP2-Q01 **Instance ids.** Built: a `Replica Id` weight map on the point cloud (whole numbers); clouds the Replica tools and Mesh Paint Replica make get one, numbered from 0. Without the map the id is the point index, so older scenes evaluate exactly as before. A duplicated or missing id gets the next id above all ids in use, in point order. Density, every random value and the evaluated copy ids follow the id. Hierarchy children take free copy numbers above the copies'. *Provisional.*
- RP2-Q02 **Assign Instance Ids.** Built: a button in the Instancer panel while the cloud has no map (and a command phrase); points that already have a usable id keep it. One undo step; nothing to do adds none. *Provisional.*
- RP2-Q03 **Weighted variants.** Built: an optional variant list on the Instancer (mesh, weight, on/off) that replaces the Prototype while it has rows; Use Weighted Variants starts it from the Prototype's mesh, group meshes or Mesh Paint meshes at weight 1. Pick: Random (weighted, from the Seed; equal weights pick exactly as the group did), Point Map (the `Replica Member` value names the row; a row that's off or gone picks at random), Sequential (instance id modulo the rows in use). Weight 0 or off: never picked. Falloff- and texture-driven picks come with the modifier stack. *Provisional;* the Use Weighted Variants button is parked (Leo, 2026-11-30): the panel shows the list only on Instancers that already have one.
- RP2-Q04 **Convert to Instancer.** Built: the primary selected mesh is the prototype, every other selected mesh with the same number of points is fitted to it (rotation, translation, one uniform scale; up to 2,000 sampled points; error under 0.1 % of the copy's size). Fitted copies go and become points of one new Instancer at the root (Use Source Transforms on, so each copy keeps its exact look); mirrored copies, other shapes, meshes with children and meshes other items instance stay, counted in the undo label. Ported from Dmytro Holub's h3d_propagate_tools (MIT, DEPENDENCIES.md). *Provisional.*
- RP2-Q05 **Surface Generator (RP-Q3).** No spec text on this machine beyond "Surface mode isn't built". Built as in Modo's model (Leo, 2026-12-06): a separate **Surface Generator** item (Add Item › Particles; script key `generator.surface`, provisional) whose points an Instancer's Point Source reads; one generator can feed several Instancers, and freezing one Instancer keeps it. Settings: Source (a mesh item), Spacing (metres, default 0.1, at least 0.001), Seed, Align to Normal (default on). Each polygon gets area / Spacing² points (the fraction by chance), each at a uniform random place from the Seed. Ids come from (polygon index, sample number), so a smaller Spacing keeps the points already there and an edit to one polygon moves only its own. Align to Normal turns each point's Y axis to the polygon normal, X along its first edge. The Source's base mesh is read (not its Mesh Stack); the generator's own transform doesn't move the points; Point Map pick doesn't apply. Native version 99 (95 to 98 belong to the physics PRs). Unclear: Modo's surface generator settings (count vs spacing, density by texture or falloff, a minimum distance, weight maps), and whether the generator's transform should move the points. *Provisional.*
- RP2-Q06 **Curve Generator.** No spec text. Built like the Surface Generator (Leo, 2026-12-06: Modo's model of separate generator items): Add Item › Particles › **Curve Generator** (script key `generator.curve`, provisional). Both are one item component (`Item::generator`, kind `surface` or `curve`; the kind can't change). Settings: Source (a mesh item), Spacing (metres, default 0.1), Align to Curve (default on); Seed isn't used and is hidden. Every curve element (Line, Curve, B-Spline, Bezier) of the Source's base mesh is drawn as finely as a frozen curve and walked by arc length: a point at its start, then every Spacing; an open curve ends on its end when the length is a whole number of Spacings; a closed curve doesn't repeat its start. Ids come from (curve element, point number). Align: X along the curve, Y as near the mesh's +Y as it can (+Z for a vertical run). Unclear: Modo's curve generator settings (a count instead of a spacing, start/end offsets, random jitter, a twist or up vector), and whether polygon edges should count as curves. *Provisional.*
- RP2-Q07 **Push Apart (Beyond Modo, Leo 2026-12-06: "nur eine zusätzliche node").** A point-operator item (Add Item › Particles › Push Apart; key `operator.pushApart`, provisional; `Item::push_apart`, native version 99) between a point source and an Instancer. Input: a generator, a mesh or another Push Apart (loops refused). Shapes come from the first Instancer in the Items list that reads it, per point as it places the copy (variant pick, randoms, Base Scale; Density ignored): Sphere (bounding-box sphere), Footprint (box centre, radius from X and Z extent), Detailed (spheres on the occupied cells of a 3 x 3 x 3 grid over the box). Push Apart mode: Iterations rounds (default 20, 1..200), each overlapping pair moves half its depth each way (Jacobi, pairs in instance-id order); Surface Generator points slide in their polygon's plane, Curve Generator points along their direction (no re-projection onto curved surfaces or curves yet). Remove Leftovers (default on) and Remove Overlaps mode drop greedily in id order. Padding in the points' space (a scaled source scales it). Solved on the source's own points, so an animated item transform moves the result rigidly; solves are memoised by input content. Unclear: whether drops should prefer keeping bigger copies, re-projection on curved surfaces, a minimum distance without an Instancer, and per-variant shapes from several Instancers. *Provisional.*
- RP2-Q08 **Extended Instancer Options, Weighted Variants and Any Item Type (Beyond Modo, Jason's OK via Leo 2026-12-06).** One preference, Preferences › Defaults › Mesh Items › **Extended Instancer Options** (off by default), shows the Instancer tab's options beyond the reference: **Use Weighted Variants** (parked 2026-11-30, back behind it) and **Any Item Type**. A scene already using one always shows its rows. Any Item Type (per Instancer, saved only when on, native version 99): the Prototype, a group's members and variants may be lights, cameras and plain locators, not only meshes; a plain locator Prototype is copied itself (with Hierarchy, with its children), a Group Locator still means "pick one of its children". Instancers, generators, Push Aparts and environments are never copied. Light and camera copies are real items in the evaluated scene; past 256 the tab warns. Unclear: whether cameras should be copyable at all, and a hard limit for light copies. *Provisional.*
- RP2-Q09 **Per-instance time (Beyond Modo, Jason's OK).** Instancer settings `time` (saved only when not default, native version 99): Time Offset (s), Random Time Offset (s, 0..), Speed (%, default 100), Random Speed (± %), Time Loop (Hold / Loop / Ping-Pong within the scene's start..end). A copy's time = start + (now − start)·speed − offset, randoms from the Seed and instance id (channels 11, 12), rounded to the nearest frame; the scene is posed once per distinct frame, at most 64 poses per Instancer per evaluation (coarser groups past that). Follows: the copied item's and (Hierarchy) its children's animated channels. Not yet: mesh deformation (deformers, rigs, caches) per copy time, a loop range other than the scene's. Shown under Extended Instancer Options. *Provisional.*
- RP2-Q10 **Single-instance overrides and Detach Selected (Beyond Modo, Jason's OK).** Instancer setting `overrides` (instance id → hidden, offset m, rotation °, scale, variant; saved only when not empty, native version 99). Applied in the point's frame before the Instancer's random values (copy = point · override · random · own); a variant override applies only when the Instancer can pick that item. A viewport click on a copy picks it (Shift adds copies of the same Instancer); the Instancer tab's Picked Copies rows edit one copy, Hide / Reset the picked ones, Clear Overrides all. Detach Selected (`DetachInstances`, one undo step) makes items beside the Instancer (meshes become Mesh Instances of the source), named after the source, selected, and hides the copies. Unclear: whether an override should follow a point whose id changes (without stable ids it follows the point index); no override gizmo in the view yet (fields only). *Provisional.*
- RP2-Q11 **Viewport level of detail (Beyond Modo, Jason's OK).** Instancer setting `lod` (saved only when not default, native version 99): Viewport Detail Full / Proxy / Bounding Box / Point, Detail Distance (m, 0: every copy), Proxy (a plain mesh item). Copies whose centre is nearer the view's eye than the distance draw in full; the rest take the style, in the viewport only (renders, exports and Freeze are unchanged). Proxy draws the proxy item's mesh with the copy's placement (model it at the prototype's origin and size); every variant gets the same proxy; no proxy picked draws full. Point draws a small wire box (2% of the copy's size). Unclear: per-variant proxies, a screen-size rule instead of a distance, a hard cap on drawn copies. *Provisional.*
- RP2-Q12 **Shading per copy (Beyond Modo's Instance Info, Jason's OK).** The Variation Texture's Particle source (until now r = 0) reads Cycles' Object Info Random. Each Instancer copy's object gets random id = SplitMix(copy id, Instancer Seed) (`replicator::shading_random`, Cycles C ABI 32: `OcMesh.random_id`, `OC_GEOMETRY_OBJECT_RANDOM`); any other mesh 0, so Particle on an ordinary mesh still renders 0. Copies keep their number while points elsewhere change when ids are stable; a Seed change reshuffles. Not yet: the viewport preview (shows 0), Texture Particle, render snapshots and kit renderers (Hydra, 3Delight, Arnold) and USD/MaterialX export of the number; with Hierarchy each child copy gets its own number rather than its parent copy's. *Provisional.*

## Mesh Stack selections, step 6: select on the stack's result (BEHAVIOR-MESHOP-SELECTIONS v1.1 MSS-30..33, 2026-11-30, branch meshop-select-on-stack, provisional)

- **MSS-Q05 The Base Mesh row's level.** MSS-31 names an op row and "otherwise the full result". Built as written: the Base Mesh row selected (outside Edit Base Mesh) selects on the full result, like no row, so leaving Edit Base Mesh (which leaves that row selected) shows the result again. Picking for an op at the very bottom stays in Edit Base Mesh, as before (MOQ-01). *Provisional.* (v1.2: clicking the row now turns on Edit Base Mesh, MSS-Q16.)
- **MSS-Q06 Another row.** A selection made at one row is kept when another row is selected, but hidden there (it numbers other geometry); a pick at the new row starts fresh. Only a deleted row or a changed count clears it (MSS-32). This lets Set (MSS-43) read the selection made on the row below the op while the op's own row is selected. *Provisional.*
- **MSS-Q07 Showing the level.** "The viewport shows that level while selecting" is read as: in Vertex, Edge or Polygon mode the active mesh draws its geometry at the selected row (the ops above are hidden); Item mode always shows the full result. Other meshes and the Storm view show their full results. *Provisional.*
- **MSS-Q08 Not saved.** The selection on a stack isn't written to the scene file; a reopened scene starts without one. Undo and Redo carry it like any selection. *Provisional.*
- **MSS-Q09 Stack Helpers (partial).** Built: a closed **Stack Helpers** row after a mesh's op rows, listing each selection item its ops use once, in first-use order (bottom op, bottom row first), "shared" when other meshes use it; a click selects the mesh and the first row that uses it, so the item's values show on that row's tab. Falloffs (2026-12-05): a falloff item that only this mesh's ops reach (directly or through falloff groups) lists after the selections, group then its rows, and leaves the top level (`Scene::stack_owned_falloffs`); a click selects the falloff item. Provisional: one with items parented under it stays top-level (so its children stay reachable), and a hidden falloff can't be found by the list's search. Groups are listed too. Unclear: the row's place (after the ops is a guess).
- **MSS-Q10 Selection groups (provisional).** Built for selections (MSS-80..82): New > Selection Group, rows inside fold bottom first, the group row blends with its own settings, nesting, sharing, loops refused, cleanup and copies with the mesh. A group row is open by default. Rows picked inside a group show in a **Group Row** section on the tab of the op's row that holds the group (there is no tab per inner row). Falloff groups (a falloff item whose rows are its `group`) work the same way; a row inside one shows Enable / Invert / Blend in a **Group Row** section and its shape on its own falloff item. Dragging rows into and out of groups was added with MSS-Q11. Scripts (2026-12-05): `selop.create`/`selop.edit` take `group:<id>`, `selop.create type:operandi.group.selop` makes a group, `selop.group`/`selop.ungroup` and `meshop.falloffGroup`/`meshop.falloffUngroup` group in place, `meshop.falloffAdd type:group` and `group:<id>` on the falloff row commands (names Operandi's own). "Shared by N" counts only ops that link the item directly, not through a group.
- **MSS-Q11 Grouping rows in place (provisional, asked for by Steve Hill's tester).** Ctrl/Shift+click picks several selection or falloff rows in one list; the row menu's **Group** puts them in a new group where the lowest one was (they keep their order and settings), and the group row starts with a new row's settings (selections: Add; falloffs: the F-6 rule), never copying a grouped row's Blend (MrUzu via Jason, 2026-12-02). **Ungroup** puts a group's rows back in its place and drops the group row's own settings (the group item stays, as after Remove, MSS-22). Dropping rows on a group row puts them in on top (UIC-143); dropping them on a row or slot row of another list moves them there. Ungroup dropping the group row's settings confirmed by MrUzu (2026-12-02). Ctrl+G (2026-12-05, provisional, Operandi's own): over the Mesh Stack panel it groups the picked rows (action Group Stack Rows, a panel key scoped "Over the Mesh Stack", which wins there over Ctrl+G Parent to Group Locator); with nothing picked it only says so.
- **MSS-Q16 Ghosted view, Hide and the Base Mesh row (spec v1.2 MSS-102..109, GitHub #494; provisional parts).** Built: header buttons Ghosted (per mesh, on by default; list state, not saved or undone: `Editor::ghost_off`) and Hide (= Preferences > Display > Ghosted Mesh Drawing > Drawing Style, Hide by default; off sets Shade, MSS-104). Opacity 14%, colour = theme Ghosted Mesh (0.39, 0.58, 0.93). The ghost shows while the active mesh is shown below its full result: a lower op row, a selection row (its op's input) or Edit Base Mesh. Shade is a see-through fill of the polygons facing the eye drawn over the view (like Topology Mode's overlay, so not hidden by nearer geometry); Wireframe draws the result's edges with the view's edges. Neither is pickable (MSS-105). Guesses: (1) what Ghosted view **off** does isn't in the spec; built as "lower rows don't isolate their level": the view shows and selects on the full result. (2) The preferences sit under Display, not a Procedural Modeling defaults page (Operandi has none). (3) The Base Mesh row click is Edit Base Mesh (MSS-107, replaces MSS-Q05's "full result"); picking any op or selection row of that mesh leaves it; Edit Base Mesh switches Items mode to Polygons. Edit Base Mesh's ghost now follows Hide, so by default it no longer draws (it always drew a wire before).
- **MSS-Q15 Green highlight of a picked selection row (spec v1.2 MSS-90..93, GitHub #494; provisional parts).** Built: while a selection row is picked, the viewport draws its op's rows combined from the bottom up to and including it (`Editor::sel_row_result`), numbered on the op's input, in the theme colour Selection Operations (`viewport.selection_ops`, default green): polygons as the rollover-style fill, edges as wide strokes, points as small crosses sized 1% of the mesh's bounding-box diagonal (Operandi's own size). A result that is the whole mesh shows nothing (MSS-12/13 make an empty result mean everything). Nothing is drawn when only the op is picked, or in Item mode. The exact shade and the point mark's shape weren't measured.
- **MSS-Q14 Picking selection rows apart from their op (spec v1.2 MSS-94..99, GitHub #494; provisional parts).** Built: a click on a selection row picks only that row (`Editor::sel_row`, list state, not undone; `Editor::meshop_select_row`); picking an op lets go of it. Both together: Ctrl+click the op of the picked row, Ctrl+click a selection row of the picked op, or click a row in the op tab's list (the reference's click modifiers weren't observed; Ctrl+click among selection rows still picks several for Group, MSS-Q11). A picked row selects on its op's input, the Base Mesh for the bottom op (a new `StackLevel::Base`; direct tools there are still refused, MSS-33/109). Select by Index's buttons moved from the op's tab to the row's tab (Set, Clear, Add, Remove) and edit that row; scripts (`selop.selection`) with no row picked still edit the op's bottom-most Select by Index (MSS-Q04). Not yet: the green highlight (MSS-90..93) and the Base Mesh / ghost view rules (MSS-102..109).
- **MSS-Q13 Grow / Shrink and Boundary Edges (spec v1.2 MSS-112..116, GitHub #494; provisional parts).** Type ids `operandi.growShrink.selop` (value `steps`) and `operandi.boundaryEdges.selop` are Operandi's own. Both start on **Override** like Symmetric (MSS-Q03): with Add, Shrink and Boundary Edges would keep everything below. Steps field limited to ±1000 (a field limit only). Edges grow to every edge sharing an end point as MSS-115 says; its one measured case (a border edge giving 4 edges) was presumably a corner edge, since a mid-border edge reaches 5 this way (an edge-through-polygons reading would give 4 there; unclear). Boundary Edges on an edge or point op reads the polygons the selection below fully covers; on a polygon op it hands over the polygons whose edges are all on the outline (a lone polygon is its own outline).
- **MSS-Q12 Convert rules corrected and Tight Conversion (spec v1.2 MSS-110/111, GitHub #502).** Convert now follows MSS-110: down ("any part") polygons to edges/points and edges to points; up ("all parts") points to edges/polygons and, changed from v1.1, edges to polygons (a polygon needs all its edges; it used to need one). Older scenes with an edge-picking row on a polygon op can pick fewer polygons. **Tight Conversion** is Operandi's own (Jason 2026-12-05, Modo has none): a per-row on/off next to Convert From (saved as `tightconvert`, native version 92), off by default. On, picked polygons give only edges with two or more picked polygons (the same as Convert then Boundary Edges Subtract, MSS-111) and only points whose edges all count that way (*provisional*: the reference has no tight points). It covers Convert From and polygon picks read on an edge or point op (Select by Previous Operation, a polygon Selection Set, tags). Scripts can't set either through `selop.edit` while it is off (the values check accepts only keys the row already writes); that needs `script_command` split first.

## Item shear, step 1 (2026-11-28, branch claude/project-thread-jkt44w, provisional)

- SHEAR-Q01 **What a shear item's numbers mean.** No spec says what the three shear values of a transform do, or what the name map calls the channels. Built (our own, docs/ITEM_SHEAR.md): an item's matrix is move · turn · shear · scale; XY leans the item's Y axis toward X per unit of Y, XZ leans Z toward X, YZ leans Z toward Y; channels `shearXY`, `shearXZ`, `shearYZ` (the names our LXO reader sees on a shear item). Is that the reference's meaning and order, so a file's shear item can be imported as these channels? Until answered LXO shear items stay left out with their report line.
- SHEAR-Q02 **Built to the recommended answers, waiting on Jason** (scope note section 5). (1) Item Transform has three Shear rows under Scale Factor, always shown (UIC-114, UIC-117; not in Mini Properties), and Shear is in the Reset and Freeze menus (the freeze spec's hidden entries). (2) The value is a plain number with no unit: how far one axis leans toward another per unit (UIC-113 wants a unit on every number; a ratio has none). An angle would read more naturally but keys unevenly. (3) A leaning item's handle shows square axes. (4) (none) in Item mode still writes straight into the channels (ACR-Q31). (5) No message when an edit leans an item. Confirm or change each.
- SHEAR-Q03 **Step 2, provisional choices** (2026-11-29). Nothing is refused for want of a lean: Item-mode edits (was ACR-Q32), Parent keeping position, Delete moving children to the root, Parent to Group Locator, Freeze's child fix-up and the drop actions write it into the item's shear. Where the old channels can hold the result they are worked out as before, so nothing that worked changes. Details: (a) no message when an edit leans an item; (b) on a leaning source or destination, Match Position only moves, Match Rotation takes the destination's turn (its axes made square, X first) and keeps the source's shape, Match Scale takes the destination's size and lean; (c) Insert gives the source the frame's turn and place and keeps its own size and lean; (d) Place moves a leaning item and Place and Align turns it whole; (e) copies (Duplicate, Array, Instance, the Transform duplicate tools, replicas) keep a lean; (f) rig, IK and skin tools still read an item as move, turn and scale and drop a lean when they rewrite one (step 7).

## Rounded Cube and Quad Ball (spec rounded-cube-quad-ball-2026-12-02 v2, branch rounded-cube-quad-ball, provisional)

- RCQ-Q01 **Sharp's holding row.** The spec gives positions only (RQ-1). Built: the holding row sits 0.8 × u in from the rounding's edge, where u solves u × segments = (π/2)(1 − u), and the rounding between the holding rows is a circle of radius (1 − 0.8u) × Radius. This reproduces the five measured rounded boxes to six decimals; other Radius Segments are extrapolated. *Provisional.*
- RCQ-Q02 **Bulge.** Built: the rounding is a superellipse with exponent 2 / (2 + Bulge). That matches the measured box along the rounding Axis exactly; across the Axis the measured box's holding row also moved (0.275 → 0.309 of Radius) and the curve differs by up to 0.01 of Radius, which isn't modelled. Bulge is accepted from -1 to 10; at Radius 0 it's greyed with "corner radius must be non-zero" rather than refused after the fact (RC-05). *Provisional.*
- RCQ-Q03 **Radius bigger than half a side.** Not measured. Built: the rounding stops at half the smallest side, and points that meet are welded. A rounded box with a zero side (the flat draft) is the plain flat polygon. *Provisional.*
- RCQ-Q04 **UVs.** Rounded boxes and Quad Balls use Operandi's Cube UV layout (faces placed by their facing), not the measured cross layout (PRIM-C-02 isn't built for the plain Cube either). *Provisional.*
- RCQ-Q05 **Middle drag (RC-06).** Middle drag on the Cube keeps MN-03.1 (copy the drawn shape); rounding is set on the panel only. Telling the two apart would need a new gesture rule.

## Middle-click repeat for the geometry creation tools (middle-click repeat spec v1, MR-01..07, 2026-12-02, branch creation-tools-middle-repeat, provisional)

- **MR-Q1 What a middle drag drives.** Built: a tool whose drag-layer row has a middle entry (Edge Bevel, Edge Chamfer: Depth) drives it on the new step; Polygon Bevel drives its Shift (Jason, 2026-12-02); the others drive what their plain left drag away from the handles does (Extrude: free move; Vertex Bevel: Inset; Inset, Shift, Smart Inset, Edge Extrude, Edge Extend, Vertex Extrude: their drag-anywhere values). *Provisional* until research watches it.
- **MR-Q2 Edge tools act on what the step selected** (answered for Edge Bevel/Chamfer by spec v2 MR-03a, measured by script). Edge Bevel repeats on the whole strip it selected, end rungs included: a 1 m box edge at Width 0.1 or 0.3 goes 10/7 then 14/11 with 12 edges selected, as measured. Where our Edge Bevel can't make the same step on that selection (the flat grid's middle edge, where the end edges are short; more than one Segment), the repeat is refused: nothing changes, the status line says why, and the middle drag changes the current bevel's Depth as before. Edge Extrude repeats on the ridge edges, Edge Extend on the new edges. Edge Chamfer selects nothing after a step, so its repeat chamfers every edge of the mesh, as the reference does (Jason chose this over a refusal, 2026-12-02): a box edge goes 10/7, then 30/32 as measured. The same refusal stops any repeat whose step left nothing selected.
- **MR-Q3 A fresh tool.** Built: with nothing made yet (the scene still as the tool found it) a middle press changes nothing and the status line says "Nothing to repeat yet: drag or type a value first", as Polygon Bevel (Jason, 2026-12-02). *Provisional.*
- **MR-Q4 Smooth Shift and Thicken keep their own middle gesture:** a click repeats (clone), a middle drag changes Scale / Max Angle of the current step, not a new one. Unchanged here; the spec says "keep". Twist Bevel (an Operandi extra) has no repeat for now (Jason, 2026-12-02).
- **MR-Q5 Continue for more tools.** The repeat starts the next step with Continue, which now also works for Inset, Shift, Smart Inset, Edge Bevel, Edge Chamfer, Edge Extrude, Vertex Bevel and Vertex Extrude (`Tool::repeats_on_middle`). Their Shift+click is unchanged (no Shift+click continue added).

## Edge Relax Tension and Propagate (spec pen-curves-2026-12-02 ER-10/11, branch edge-relax-tension-propagate)

- **ER-Q03 Propagate rows and Offset.** Built: each propagated row is relaxed as its own chain with Offset 0 (Offset slides only the selected chain's ends). Rows stop at a border, a non-quad or a row that runs into used points; a row too short or bent to relax ends its side quietly. *Provisional.*
- **ER-Q04 Propagate Scale and Shape.** Unmeasured (no change with one moving ring). Built: row 1 full strength, the last row Propagate Scale, rows between blended Smooth (smoothstep) or Linear. *Provisional.*
- **ER-Q05 Positive side.** Built: the side where the chain's edges run backwards in the quads' winding (right-hand side, chain running from its lowest-numbered end). Needs a reversed-chain case.
- **ER-Q06 Bevel strips and loops.** Tension/Depth are not applied to the bevel-strip rebuild; on closed loops (ER-Q02 rule) they scale the arc-sized tangents. Convergence and Arc Approximation are greyed (ALQ-3). *Provisional.*

## Slide fixes (slide fixes spec v2 SL-01..07, 2026-12-02, branch slide-parity-2026-12-02)

- **SL-Q01 Which side is positive (SL-02, ES-Q01).** Built: in Radial mode a positive amount slides each connected group of selected edges toward the side whose rail ends are nearer the mesh's own origin (local, so moving the item changes nothing), summed over the group; a tie (a loop through the origin) goes toward -X, then -Y, then -Z. It ignores winding, numbering, pick order, action centre and view. It passes all 16 batch-2 cases and every v2 straight-loop row, and 2 of the 7 slanted loops that cross the origin; the other 5 are listed as known differences in `tests/edge_slide_duplicate.rs`. The spec suggested deciding from the loop's centre, but that fits only 1 of the 7 slanted rows, so the summed distances stayed. *Provisional* for slanted loops.
- **SL-Q02 Duplicate (SL-05).** Built as measured: the original stays, the copy is an inserted loop (each slid point cut into its rail, the polygons on the slide side split), both the original and the copy end up selected, an open chain's end leaves a 5-sided neighbour, Segments N adds N evenly spaced rows between them, and at exactly 100 % in Radial the copy merges into the neighbour (nothing added, the neighbour's edges join the selection). *Provisional:* past 100 %, or some points at 100 % and others not (falloff), is refused with a message; Linear at 100 % is refused (it never merges); with Segments only the original and the outer copy are selected; Vertex Slide's Duplicate stays greyed.
- **SL-Q03 Linear, Direction, Use Handle Vector, Merge (SL-04).** Built: Mode (Radial/Linear) and Direction X/Y/Z; in Linear each point slides along whichever of its rails points most along Direction (zero slides nothing) and never merges. Use Handle Vector is kept and shown (Linear only) with no effect, as measured by script. Merge stays a greyed row: Radial always merges and Linear never does, so the setting can't change a result; the test bridge refuses `merge: false` in Radial. *Provisional:* landing exactly on the neighbour in Linear would leave zero-width polygons and is refused. The Mesh Stack op keeps its saved `mode`/`dir` channels unused, since the order of its Mode values isn't recorded.
- **SL-Q04 Grid-loop distance (SL-03).** The ES-O-ES-grid-loop-dist case has a Distance value but Percent interpolation (the reset value), so the reference doesn't move; Operandi's test reads it the same way and passes. The 11-27 fail is likely the check script treating it as Distance.
- **SL-Q05 Loop Slide on edges.** Now a plain checkbox; the measured edge slides came out the same with it off, so it changes nothing on edges (Vertex Slide keeps its ±100 % meaning).

## Slide and Slice parity options (spec slide-slice-parity-2026-12-03 SL-01..05, branch slide-slice-parity, provisional)

- **SSP-Q01 Polygon Slice, where a cut stops inside a polygon (SL-04).** The measured 12/6 result means the end points belong to no polygon, so they're added as lone points; an edge crossing inside the line's reach on such a polygon isn't added (unmeasured). A cut drawn in a view keeps using the view's work plane and sets Axis to that axis (X/Y/Z); only typed cuts and Axis/Vector edits use Axis. The old PS-Q1 reading (a partly covered polygon was cut whole) is replaced.
- **SSP-Q02 Edge Slide Relax and Projection (SL-02).** Greyed in 3D ("Only when sliding in a UV map"); live and stored in a UV slide but they change nothing yet: what they do to the slid UVs is on the hands-on list. Snapping (drag only) and Handle Line Size (the handle has no line to thicken yet) are stored only (SL-03).
- **SSP-Q03 Edge Slice Count, Current Position, Distance 1/2, Direction (SL-05).** The spec suggested greyed rows "Not measured yet"; UIC-117 leaves unbuilt options out of the panel, so they're kept as unbuilt records instead. Showing them greyed would be a bible deviation (Jason's call).
- **SSP-Q04 Edge Slide profile options (SL-01).** Inset, Reverse Direction, Reverse Inset and Keep Aspect are real greyed rows at their defaults with the reference's messages (greyed by another setting, so UIC-117 keeps them), and the test bridge refuses non-default values with the same reasons.

## Pen options (spec pen-curves-2026-12-02 PC-10..13, branch pen-options)

- **PC-Q8 U/V Direction across a wall.** Measured only on one 3-segment line: v ran 0 to 1/3 at Offset 0.1 and 0.3. Built: v = 0 on the wall's right side and 1 / (segments of the line) on its left; every point of a rounded corner takes its path point's u. *Provisional.*
- **PC-Q9 Planar scale.** Built: s = the drawn line's larger X/Y extent (PN13 and PC-pen-wall-uvs-proj0 both fit the line, not the wall outline); no offset. *Provisional* for lines that don't start at the origin.
- **PC-Q10 Click-only options.** Distance and the three snaps are stored with the reference defaults but greyed; Align/Orient/Local/Corner are stored and editable with no effect (PC-12). Merge keeps its greyed row (shown off: Operandi doesn't merge clicked points yet).

## Bridge parity (2026-12-02, branch bridge-parity, spec bridge-parity-2026-12-02)

- Q-BR2-01 **Uneven inner rings.** With Segments above 1, the reference's inner-ring points don't follow one rule across BRP-uneven-4-6-s3, -6-4-s3, -4-8-s2 and -4-3-s2: some columns head for a corner of the smaller loop and others for an edge midpoint (4→6: corners 0,1,1,2 then the midpoints of edges 2-3 and 3-0), and in 4→8 the octagon's ring starts a quarter turn round. Operandi shares the smaller loop's points out evenly (nearest whole share, halves up, best start) and runs each column to its shared point; counts and the triangles' row match. Wanted: the rule, or a case with a non-square smaller loop. *Provisional.*
- Q-BR2-02 **Odd section with Continuous off.** The spec text says the leftover section is left alone and not removed, but BRP-ms3-continuous-off measures it removed (4 polygons out). Built as measured: Remove Polygons takes every selected polygon. *Provisional.*
- Q-BR2-03 **Pairing ties.** Ties go to the later start in the second loop's stored order (BRP-rot45, -orient, -ms3-picks-021, -ms4), except the closing bridge of BRP-ms4-close, which takes the earlier. Built: later everywhere. Also: Close Bridges with Continuous off, and Reverse Direction on a chain's later bridges, are unmeasured (built: Close needs Continuous; Reverse flips every bridge's second end). *Provisional.*

## Curve options (spec pen-curves-2026-12-02 PC-01..06, branch curve-options)

- **PC-Q1 (answered, Jason 2026-12-02) B-Spline UVs with Make UVs off.** The reference writes a B-Spline's Texture map either way; Operandi follows the checkbox for every curve type (a chosen deviation).
- **PC-Q6 Number of Points.** Built: raising the count adds points at the origin, lowering it removes points from the end, and Current Point moves to the last point when it would fall off. *Provisional.*
- **PC-Q7 Fill polygon.** Built as a plain polygon over the curve's control points (not the evaluated curve), rebuilt just before the curve on every edit, with planar X/Y UVs when Make UVs is on (PC-05 provisional). Turning Closed off drops the fill. B-Spline Start/End Control and Weight are greyed (PC-Q2).

## Default-key commands (key defaults spec v1 KD-03..05, 2026-12-02, branch default-keys-commands, provisional)

- **KD-Q2 Handle size step.** Built: each - or = press multiplies Handle Scale: Standard by 1.25, within its 0.25-4 range.
- **KD-Q3 0 and Ctrl+0 from the other states.** Built: 0 swaps Basic and Advanced, and from hidden shows Advanced; Ctrl+0 hides, and shows Basic again (the previous style isn't remembered). Basic and Advanced still draw alike in Operandi.
- **KD-Q4 What repeat repeats.** Built: Alt+R runs the newest line in the History that didn't fail and isn't a repeat; both keys look past a tool's values (`tool.attr`), Drop, Cancel and its `tool.set … off` end to the line that started the tool. Ctrl+R also skips interface, quiet (undo, redo, queries) and Selection-area commands. Does the reference count those the same?
- **KD-Q5 L's locator and Z's channels.** Built: L adds a Group Locator (Operandi has no plain Locator); Z selects every keyable channel of the selected items, replacing the channel selection.

## Transform options (spec transform-parity-2026-12-03 TX-01..06, branch transform-parity-options)

- **TX-Q2 Transform switches at start.** The reference's Transform resets to Translate off, Rotate on, Scale on; Operandi's Transform button is the all-in-one preset, so all three start on. A switched-off part refuses non-zero values and turning it off resets them. Its handles still show (dragging one is refused). *Provisional.*
- **TX-Q3 Slip UVs on seams and long moves.** Built: the landing polygon's mapping goes to the point's corners in the island it lands in; corners in other islands carry on their own polygon's mapping. The search covers 6 rings of polygons round the point; past that the nearest polygon's mapping carries on. Every UV map and polygon UV slips. *Provisional.*
- **TX-Q4 Jitter Seed 137 vs DFF-Q01.** Changed every Jitter start to 137 as TX-06 says; DFF-Q01 had recorded 666 for the Deform tab button. Does the button still preset 666?
- **TX-Q5 Hands-on rows.** Morph, Pivot, Position Only, Compensation, Absolute Handle/Size, Haul, Transform Normal Maps, Jitter Lock Stacked and Quantize Step U/V are stored with the reference's defaults and greyed. Radial Align Center / Radial Handle X/Y/Z (TX-07) are stored and greyed too (branch transform-parity-leftovers), starting at 0, 0, 0: the spec gives no starting values. *Provisional.*
- **TX-Q6 Handles of a switched-off part.** ANSWERED (research 9791660, measured): a part that's off has its handles hidden and not pressable (built); with Translate off a drag away from the handles still moves (Haul stays Translate; built, branch transform-haul-parts), and the centre mark becomes a pale disc (built). Typed or scripted values in an off part stay refused. Still open: (a) Haul Rotate / Scale with that part off (not measured, *provisional*: Haul isn't built, drags always move); (b) with Translate or Scale off the reference shows three faint plane circles between the axes, which it doesn't draw with all parts on (ours draw them with all on, PH-32): what does a drag on one do in each case? Not built; (c) the reference hides a part's panel rows (Haul unless all on; Absolute Handle and Negative Scale with Scale off). Decided (Jason, 2026-12-05): grey them, don't hide (UIC-117); Negative Scale now greys with Scale off.

## Primitive options (spec transform-parity-2026-12-03 PR-01..06, branch primitive-parity-options)

- **PR-Q1 UV layouts differ from the reference's.** Our Cube, Sphere and Cylinder layouts are our own (Jason 2026-11-01), so the spec's measured UV numbers can't match; the rules do. Gaps: u' = g + u(1 − 2g) on every map, Cylinder caps included (the reference shrinks caps a little more; side rule kept). Compensation: Cube tiles and Cylinder wall/caps laid out again in real units; Sphere (all three modes), Torus and Capsule scale U and V by the sheet's real width and height. *Provisional* for Torus, Capsule, Tessellated and Quad Ball.
- **PR-Q2 Flip Plane.** Stored on every primitive and op, with no effect on typed creation (as measured). Its effect while drawing waits for the hands-on pass.
- **PR-Q3 Cylinder Bulge floor.** Clamped at −1.5 like the Torus and Capsule (refused below); measured cases go down to −0.9.

## Items list menu on several items (#447, branch items-menu-multi-select)

- **IM-Q1 (answered, Jason 2026-12-03) Rename… on several items.** The row being edited takes the typed name and the other selected items get "Name (2)", "Name (3)", ... in list order, skipping names already used, in one undo step. `item.name` from scripts still renames only the current item.

## Behaviour-check fixes (spec behaviour-fixes-2026-12-03, parity batch 7, branch behaviour-fixes-7)

- **BF-Q2 Use World Transforms off on a turned or scaled item (BF-02).** Built: the item's position counts, its rotation and scale don't (only translation was measured). *Provisional.*
- **BF-Q3 Negative Axis Slice Offset (BF-08).** A positive Offset counts modulo the spacing, measured from the min side (quad_numX1_off25). A negative one still wraps round the box's length as Jason's hands-on check found; no negative case is recorded. *Provisional.*
- **BF-Q4 TH11 (BF-07).** Thicken with its Thicken box off already drops the original polygons (17/12) in core, through the editor (Thicken tool, configure then apply) and through the test bridge (`tool_run` Thicken with `thicken: false`). The 18/16 in the check is likely the check passing the box some other way. What does the check send?
- **BF-Q5 Missing data (BF-09, BF-10).** `grid2_sds_method_crease` isn't in the specs repo. The repo's `grid_unsub_partial` records the reference refusing (`"error": true`), while BF-10 says it rebuilds. Both need the newer recordings pushed.

## Leftover options (parity batch 6, leftovers-parity-2026-12-03)

- **LO-Q1** (open, Jason): Vertex and Edge Extrude Width at 0 after a
  reset, as measured (LO-05), is its own pull request (branch
  extrude-width-zero), since the start Width was Jason's fix (2026-11-04).
- **LO-Q2** (open, Jason): Cone Bulge (LO-01) is built in its own pull
  request (branch cone-bulge) so it can be dropped if leaving it out
  (CA-D01) was a choice. Floor −1.5 as the Cylinder's (PR-Q3); the UV
  layout keeps the round ring's angles (provisional).
- **LO-Q3** Text Split (LO-04): a polygon can't hold several separate
  outlines in Operandi, so letters are always separate polygons and Line,
  Word and Character give the same polygons. *Provisional*: Split is
  stored only. Does Split change anything else the user can see (selection
  pieces, polygon tags)?
- **LO-Q4** Text Output Type Bezier: the curves keep the font's own
  pieces (straight pieces get handles at a third and two thirds, quadratic
  pieces are raised to cubic). Only the curve count was measured.
- **LO-06 not built** (stored-only rows): Smooth Thread and Loop Slice Draw
  Sliced Edges sit in panels on the function-size allowlist (a split first)
  and change nothing; Loop Slice's is listed as display-only and Smooth Slip
  UVs waits for the shared Slip UVs (PR #434). Polygon Reduction Legacy Mode
  stays out (decided Q-RD-03).

## Locator shapes (#148, spec locator-shapes-2026-12-03 LS-01..08, branch locator-shapes)

- **LS-Q1** Circle segments and the Point dot weren't measured. Built: 48-segment circles, a 2-point dot. *Provisional.*
- **LS-Q2** The settings are plain item settings (undoable, saved, scriptable with `item.channel`), not keyable channels yet.
- **LS-Q3** Solid fill colour: the viewport's Solid colour, lit by a headlight; the selection colour while selected. *Provisional.*
- **LS-Q4** Group Locator's default drawing: LS-05 describes a Locator's axis cross. Built: a Group Locator keeps its GL-10 corner brackets, a cube Display Size across above 0, a constant size on screen at 0. Does a Group Locator draw the axis cross instead?
- **LS-Q5** Align to View with Axis X or Y (only a Circle with Axis Z was measured): built as the chosen Axis pointing at the eye, the first cross axis to screen right. *Provisional.*
- **LS-Q6** (Jason) LS-03 hides the custom rows under Shape Default; UIC-92/UIC-117 say greyed, never hidden. Built the bible's way (greyed). Hiding them is a bible deviation and needs Jason's OK.
- **LS-Q7** Not done here: LXO import still makes a Group Locator from a `locator` item, and USD's item plan (`item_prim`, on the function-size allowlist) passes plain Locators by unless they hold children.

- **CP-D04, provisional appearance.** The earlier item-display rule gives mesh items no glyph. The maintainer now requests an item marker even on empty meshes. With Show Locators on, visible meshes use a small three-axis cross at the item origin, as do empty meshes. Item mode picks it and Move edits the item. Is there a distinct mesh marker or a separate visibility rule?

## OBJ import options (spec obj-import-options-2026-12-04 OI-01..13, branch obj-import-options)

- **OI-Q1** Does the reference's dialog remember a value changed and OK'd? Built the bible's way (UIC-95: values come back as last OK'd, first use off / off / off / Meters).
- **OI-Q2** The reference's Groups preference seemed to do nothing with the dialog suppressed. Built: Operandi honours it (OI-12).
- **OI-Q3** The OK command is a placeholder name, `operandi.obj.import` (like `operandi.usd.import`), until the registry names it. Preset Browser model drops still import with the preferences and don't ask (not an OI-01 entry point). *Provisional.*
- **OI-Q4** (OI-14..20) Does Import as Static Mesh keep the file's normals? Research couldn't check it by script. Built: the normals go through to the static item as for a mesh (not checked after its triangulation). *Provisional.*
- **OI-D1 (approved departure, Jason 2026-12-06) Import Normals.** OI-02 lists the reference's rows and OI-14..20 keep `vn` always, with no option. Jason asked for an on/off row anyway, as a lever for testing shading and memory problems. Built: **Import Normals** row after Import Groups as Separate Meshes (UIC-86/87 checkbox row, UIC-82 tooltip, UIC-95 remembered), on by default (today's behaviour), a File I/O preference and `operandi.obj.import normals:true|false`. Off: `vn` lines are still read and checked, but no corner keeps one. No UI bible rule is broken.

## Sculpt feel (spec sculpt-feel-2026-12-04 SF-01..31, branch sculpt-feel)

Built: the Fat tip is the measured bell (SF-01), dabs every 0.1 R (SF-05),
no dab on a click (SF-03/04), R × Amount / 6 per dab (SF-06), Attenuated as
a soft limit (SF-11), one push direction per dab from the press surface
(SF-14), Smooth once per pointer sample (SF-15..19), Fold digs (SF-20),
Scar pulls in (SF-21), Flatten works on one dab (SF-22), Smudge (SF-29),
Emboss press (SF-25). 75 of the 146 reference cases match
(`tests/sculpt_feel_cases.rs`; the misses are below).

- **SF-Q1..Q5** as in the spec. Built: two full averaging steps per Smooth
  sample; per-dab strength × √(step / 5 %) (matches the 20 % and 100 %
  lines); pen pressure unchanged; pinch 0.17 and spin 0.062 rad per sample
  at 100 % (fitted to the 25 % dabs only; the 10 % and 100 % cases are off by
  up to 40 %). *Provisional.*
- **SF-Q6** Fold's and Smooth's own profiles (SF-18, SF-20) were measured
  with the default tip only. Built: with any other tip shape or Bias, both
  follow the tip's curve. *Provisional.*
- **SF-Q7** Scar: the sideways pull follows SF-18's wide profile (fits the
  one-dab cases), at most half the way to the crease line per dab (so
  points don't land on each other), and the dip never goes deeper than one
  dab. The 9-sample sparse line case (no sideways pull, 0.075 m dip) doesn't
  fit that and is unexplained. *Provisional.*
- **SF-Q8** Additive lines come out about 8 % higher than measured (0.124 vs
  0.115 m) while single dabs match within 0.1 %; the attenuated soft limit
  (0.92 R) was fitted on our own additive sum, so the default lines match.
  The sparse attenuated line is 5 % high. Unexplained.
- **SF-Q9** Not matched, left as is: the reference's Smooth "dab" cases
  (their pass count is lower than section 8's 13 samples gives), Flatten
  and Clay lines (the reference's dense lines move less than its sparse
  ones), Emboss at R 0.125, Move held still (moves 0.035 m in the
  reference) and Uniform smoothing on a checker.

## Drag-tool parity v0.1 (spec drag-tool-parity-2026-12-04 DT-01..10, branch drag-tool-parity)

- Built: DT-01 (Polygon Bevel only), DT-02, DT-04, DT-05, DT-06, DT-08. Waiting for v0.2: DT-03, DT-07, DT-09, DT-10.
- **DT-Q6** (answered by v0.3 DT-17, built 2026-12-05: Smooth Shift/Thicken drive Shift sideways only, Edge/Vertex Extrude lock, all at 0.28; Edge Extend keeps both 1:1) DT-01 was measured on Polygon Bevel. Smooth Shift/Thicken, Edge and Vertex Extrude and Edge Extend's Local haul also drive two values with a left drag off the handles; they still drive both at once. Do they lock to the first direction too? (A flat Edge Extrude may need both to make valid polygons.)
- **DT-Q7** (answered by v0.3 DT-18, built 2026-12-05: right = more Inset, at 0.28) DT-02 flipped Polygon Bevel's sideways drag (right = more Inset). The Inset tool's own drag anywhere was built to match Bevel's old sign (right = less Inset) and is unchanged. Which way does Inset's go?
- **DT-Q8** (Edge Chamfer confirmed by v0.3 DT-19) DT-05's Depth rate (+32 % per 100 px) and its "any Segments" rule were measured on Edge Bevel. Edge Chamfer and Chamfer share the Depth value and get the same rate; their greying is unchanged. *Provisional.*
- **DT-Q9** DT-06: a middle *click* with nothing made yet still does nothing (MR-06, Jason's deviation); only a drag acts as a left drag. DT-08: Ctrl+Shift off a handle copies with Rotate, Scale and Transform too (measured with Move only). *Provisional.*
- **DT-Q10** (answered 2026-12-04, research: the reference's first left drag on a fresh Extrude moves it 1:1) The first left drag now makes the extrusion and moves it with the pointer; a click alone still makes it in place.
- **DT-Q11** (answered by v0.3 DT-21, built 2026-12-05: no limit, negatives allowed) DT-05 takes Depth past 100 %: Edge Bevel now takes Depth 0–1000 % (Chamfer's top) instead of 0–100 %, typed or dragged. Is there a real upper limit? *Provisional.*

- **PF-12, Percent snapping on drags (approved departure, Jason 2026-12-14, from a tester video).** A percentage dragged with **Ctrl** held at the press lands on whole percents, with **Shift** on tens, at full pointer speed: FreeHaul drags (any button, Loop Slice's Position included) snap the value itself; the field scrub arrows snap the change, as they already do for other kinds. Distances and other values keep slow/fast (Ctrl a tenth on hauls; Shift ×10 and Option ×0.1 on scrubs). On a Mac trackpad, Cmd+Shift (the right-drag stand-in) does not snap. Provisional: the Loop Slice bar's own drag is unchanged (Ctrl there still snaps to the middle); off-handle tool drags that aren't hauls are unchanged; Shift doesn't speed up a distance haul (none did before).

## Drag-tool parity v0.2 (spec v0.2 DT-03..15, branch drag-tool-parity-v02)

- Built: DT-03 (Polygon and Edge Bevel haul 0.28 of the pointer), DT-04 vertical ignored on Edge Bevel/Chamfer right drags, DT-05 (Edge Bevel middle drag = Depth of the current step; a click still repeats), DT-07 (Bevel middle drag adds to Inset or Shift at 0.64), DT-09 (Ctrl off the handles = 1/10), DT-10 (Shift off the handles on Bevel = new step at 10×), DT-11 (Edge mode Ctrl+Shift Move = Edge Extend, Move comes back), DT-12 (Edge Bevel vertical = Mitering Offset), DT-13 (Cube right drag), DT-15 (Pen Merge, 5 px). DT-14 needed nothing. Research questions DT-Q1..Q5 stay with Research.
- **DT-Q12** (answered, Jason 2026-12-04: keep our rule; revisit only if someone complains) DT-06's Bevel "zero step, then a driven step" isn't built: a fresh Bevel's middle drag still acts as a plain left drag, and a middle click still does nothing (MR-06).
- **DT-Q13** (answered by DT-17, see DT-Q6) DT-01's one-value lock covers Polygon Bevel and Edge Bevel only; the other two-value drags wait for DT-Q6.
- **DT-Q14** (answered by v0.3 DT-22, built 2026-12-05: Ctrl slows right drags to 1/10 too; middle, Edge Slide and Edge Extend ignore it; Bevel middle rate stays 0.64, DT-Q2) DT-09's Ctrl slows left drags off the handles only, and not on Edge/Vertex Slide, Edge Extend or Vertex Tear (their Ctrl already means something). Right and middle hauls ignore Ctrl. DT-07's 0.64 and DT-10's 10× rest on one case each (DT-Q2). *Provisional.*
- **DT-Q15** DT-11 is built for Move in Edge mode only; Vertex mode waits for DT-Q3. Rotate, Scale and Transform keep the plain copy.
- **DT-Q16** (slow step answered by v0.3 DT-24, built 2026-12-05: 66.7 px) DT-13: "on the shape" is the box's screen outline (the bounding rectangle of its eight corners), and the slow X step is 100 px from one case (DT-Q4). The Input Map's Advanced "Cube segment detent" (session only, starts at 12) now scales both steps, 12 = as measured; the row should go or be renamed when `input_map_window` and `with_environment` are next split. *Provisional.*
- **DT-Q17** (answered by v0.3 DT-25, built 2026-12-05: reach 25 px, between the measured 20 reused and 30 not; the reference's pull with Merge off, which may be a snapping setting, isn't built) DT-15: the 5 px reach is measured; a click reuses the nearest visible point of the Pen's mesh, and Drop welds new points that land on old ones. Typed points weld only when exactly on an old point. *Provisional.*

- **Q-PH-836, provisional.** After a changed haul, Shift+click keeps that edit and readies the same mode at its default drag amounts. The next drag supplies a fresh target in element modes. The Poly Haul specs mention Shift as a temporary mode modifier in Offset but give no rule for a Shift-click after a haul. How should the two gestures be distinguished if that modifier is wired?

## Drag-tool parity v0.3 Ctrl+Shift drags (spec drag-tools-2026-12-05 DT-20, DT-23, branch edge-vertex-ctrl-shift)

- Built: DT-20 (Edge-mode Ctrl+Shift with Rotate, Scale and Transform extrudes the edges, the tool comes back; answers DT-Q9's copy part, Polygon-mode copy confirmed, middle click stays MR-06) and DT-23 (Vertex-mode Ctrl+Shift Move slides the points along an edge, nothing copied; answers DT-Q15).
- **DT-Q18** DT-20: Rotate's and Scale's plain free drags now run at the measured 30° and 132 % per 100 px (were 0.5°/px and 1 %/px; built 2026-12-05, one case each, also used by the centre handles). Turning a single edge about its own middle makes a self-crossing quad, which Edge Extend refuses (the reference keeps it); kept refused, since the shared mesh check every command relies on (normals, triangulation, save) rejects zero-normal faces. DT-23: with several points selected, all move along the last-selected point's chosen edge; when no visible edge is within 60° of the drag the end-on edge, else the first, is taken (DT-Q3). Vertex-mode Rotate/Scale keep the whole-polygon copy. *Provisional.*
- **DT-Q19** (Jason, 2026-12-07: correction) DT-01's first-direction lock, and DT-17's extension of it, were a wrong measurement: a drag off the handles drives both of a tool's values at once. Built that way for Polygon Bevel, Edge Bevel, Smooth Shift/Thicken (still Shift sideways only, DT-17) and Edge/Vertex Extrude. DT-01 and DT-17's lock wording need re-checking on the spec side; the tests that encoded the lock (`drag_anywhere_tests.rs` dt01_*, `drag_parity_tests.rs` dt17_*) now check both values.

## Wireframe Opacity in Item mode (viewport-display VS-6, branch item-mode-wire-opacity)

- **VS-Q10** (Jason, 2026-12-04) The viewport-display spec says Show Wireframe in Item Mode draws every mesh's wire "Uniform, full opacity", so the Wireframe Opacity slider did nothing in Item mode (a tester took it for broken). Jason's call: Item mode keeps the group's Wireframe Opacity, like component modes. Built that way; the box still decides whether the wire draws at all, and a None overlay still turns on as Colored. Spec side: update VS-6's "full opacity" wording.

## Static Mesh import (spec huge-scene-memory-2026-12-04 HS-11..16, branch static-mesh-import)

- Built: HS-11 (as an ordinary mesh item with a flag, so it draws, renders and saves as a mesh does), HS-12 (triangulated, materials kept, morph maps dropped), HS-13 (item-level work only: one rule refuses any command that would change its geometry, and its points, edges and polygons can't be selected), HS-14 (own type in Statistics; Items list > Change Type both ways), HS-15 (OBJ import), HS-16 (same view styles).
- **HS-Q4** HS-15 says a static item is full at "more than about 10,000 triangles", with the cases 10,001 + 10,001 (one item) and 10,050 + 10,050 (two). Built with 10,025, between the two. What is the exact number, or what else does it count? *Provisional.*
- **HS-Q5** HS-12 freezes subdivision at its current level. Change Type refuses a mesh with subdivision polygons, a Mesh Stack or sculpt levels and asks for a freeze first. *Provisional.*
- **HS-Q6** HS-13's "not a deformer target, replicator point source or dynamics body" isn't enforced yet; nothing stops a deformer being pointed at a static mesh. Its stored geometry still never changes.
- **HS-Q7** `item.setType` on a mesh item takes `staticMesh` and `mesh` (on a light it still takes light types). What words does the name map use for these two types? *Provisional.*
- **HS-Q8** HS-11's lower memory isn't there yet: a static mesh is stored as any mesh is. The compact triangle store can follow without changing files' meaning (the flag is what's saved).
- **HS-Q9** Preferences > File I/O > Import as Static Mesh starts off (the OBJ dialog's row does too, OI-05). The OI spec notes the reference ships its preference on. Which should Operandi's be?
- **HS-Q10** (HS-12) What should happen when triangulation refuses a polygon during OBJ import as a Static Mesh or Change Type to Static Mesh? The provisional behavior keeps the polygon untriangulated and reports the count in the OBJ import notes.

## Key map import (spec KEYMAP-IMPORT-FORMAT KF-01..44, branch keymap-import-reference)

- Built: KF-01/02 (any XML file; only `InputRemapping` sections), KF-10..16 mapping, KF-30..33 (command checked against the registry; `tool.set` checked against our tool ids), KF-40..44 (diff over the keys being edited, imported key wins an equal clash, report grouped by reason, lands in the Input Map's draft so Cancel undoes it).
- **KF-Q5** KF-14 says the reference's `ctrl` becomes `Ctrl`. In Operandi `Ctrl` is the real Control key on a Mac and `Cmd` is Command (Ctrl elsewhere), so `ctrl` becomes `Cmd`, which is the same physical key the reference used on each platform. *Provisional.*
- **KF-Q6** Layout contexts (`layout_<Name>`) are skipped and reported: Operandi's layout keys hold Input Map actions only, not command lines. *Provisional.*
- **KF-Q7** Regions other than `.anywhere` are skipped and reported: Operandi's panels don't name spots under the pointer yet (`Here.region` is always empty).
- **KF-Q8** KF-33's `!` and `?` / `?+` forms go across as typed when the registry knows the command; their arguments are only checked as far as `parser_spelling` checks them. *Provisional.*
- **KF-Q9** KF-42 "offer to save the report": built as **Copy Report** (clipboard) in the Input Map's import report. *Provisional.*

## Custom modifier keys (input-map spec G13, IM-06, branch keymap-modifier-keys)

- Built: Designate Modifier in the Input Map's Modifier Keys section; chords name the held keys first ("D+Shift+W"); matching is exact (plain W doesn't fire while D is held); removing one that keys use warns with the count and waits for Remove Anyway.
- **IM-Q4** IM-06 doesn't say what a designated key does on its own. Built: nothing (its own keys stop working while it's a modifier, and the status line says how many); keys that name a removed modifier stay but never fire. Escape can't be designated. *Provisional.*

## Mouse actions in the 3D views (input-map spec G8 rest, IM-11, branch view-mouse-actions)

- Built: Preferences > Input > Mouse Actions remaps the 3D views' selection actions (Select, Add, Remove; Lasso, Lasso Add/Remove; Lasso Through, Through Add/Remove) and a live tool's three buttons (Tool: Main / Alternate / Middle). Defaults are today's chords, so nothing changes until a user edits them. A moved press is translated at the view into the factory chord, so every tool follows the map.
- **IM-Q5** IM-11 names per-panel and per-tool action tables but not how they're picked or how modifiers combine. Built: two tables (no tool live = Selection, exact modifiers; tool live = Tool, the action's modifiers plus any others, which pass through to the tool); navigation chords match first; an action's factory chord does nothing once the action moves (IM-23) unless another action takes it; Cmd presses on a Mac (modelling menu) are never translated; no per-tool tables, no click-vs-drag trigger kinds (IM-13). The UV view, Schematic, Graph Editor and panel controls keep fixed buttons. *Provisional.*

## Apply in Tool Properties (research spec TPN-01..06, GitHub #545, branch fix-545-tool-apply-button)

- Built: TPN-01 (no tool: the panel shows only its hint, and `tool.apply` with no tool is refused; the old "Apply Last Cube" is gone), TPN-03/04 for the Cube, Sphere and Cylinder (Apply makes one from the panel's values while nothing is drawn, one undo step, tool stays picked; greyed with the reason once drawn) and for tools armed by Click to Start (Apply stays in place, greyed, after the click).
- TPN-Q1 (answered, TPN-07): a picked Cube, Sphere or Cylinder starts from the size and position that tool finished with last time (each its own), so Apply before a drag makes the same one in the same spot. Before its first use and after Reset Tool Attributes it starts at 1 m at the origin (Sphere radius 0.5, Cylinder radius 0.5 and half height 0.75). Built. TPN-07's Lock isn't built: Operandi has no tool Lock yet.
- TPN-Q2 (answered, TPN-08..10; branch tool-apply-stays-ready): the Duplicate-tab tools that wait for a first click (Mirror, Clone, Array, Radial Array, Scatter Clone, Radial Sweep, and the Transform copier's presets) already had Apply (DS-31), but it started the tool. Now Apply makes the copies once, one undo step, and the tool stays un-started; Apply again makes a second set, and live editing starts only with a click in the view. This replaces DS-31. Curve Clone, Curve Extrude and Symmetrize have no Apply. Polygon Slice: Apply before the first drag cuts once along Start→End with the plane containing Axis, and a session starts from the last cut made.
- **TPN-Q5** Polygon Slice's Start, End and Axis before its first ever use: built with the existing starting line (−1..1 m on X, Axis Y, STARTING-VALUES 1A). *Provisional.*
- **TPN-Q6** The other slices (Axis, Edge, Loop, Curve, Pen) have no Apply per TPN-08; Primitive Slice is unknown and has none here.

## Edge Bevel strip end under a sloped cap (spec edge-bevel-sloped-cap-2026-12-02, EBS-07..12, branch edge-bevel-cap-keeps-corner)

- Built: EBS-07 (the sliding end of EBS-01..06 only for Round at one segment in Inset mode), EBS-08 (Round with more segments keeps the old point; one flat polygon at the rim closes the end), EBS-09 (Width mode the same), EBS-10 (Square and Sharp keep the point, their rows end on it, no end polygon). EBS-11's stray point and EBS-12's open seam are not copied (the clean-rule principle): no loose point, and Square is welded at every segment count.
- **EBS-Q1** Width mode at one Round segment wasn't measured (EBS-09 is Level 1). Built as "Width keeps the point": a flat triangle at the rim closes the end. Does the reference slide the end there as Inset mode does? *Provisional.*
- **EBS-Q2** A library profile in place of Round/Square/Sharp follows the segment rule (one segment in Inset mode slides, otherwise the point is kept). Unmeasured. *Provisional.*

## Edge Bevel Mitering Offset around the ends (research note EBM-01..05, 2026-12-11, branch edge-bevel-miter-ring)

- Built: EBM-01/04 (the offset edges close into one ring: each end polygon gets one straight edge between the two side rows' points), EBM-03 (the band between the bevel's end and that edge is one flat polygon). EBM-02 already held on main: a bevelled edge ending at a corner cuts the corner off the end polygon, no triangle. All five reference cases (square and triangle ends, mitering on/off, Round Level 0/1) match point and polygon counts.
- **EBM-Q1** Several bevelled edges meeting at one corner, Width mode, Square/Sharp shapes and non-flat end regions weren't measured. Polygons beside a bevelled edge keep following the strip's outline; every other polygon next to a strip gets one straight edge. Where two ends' rows across one end polygon would cross (three sides of a square bevelled wide), the end polygons keep no row. *Provisional.*

## Edge Bevel Mitering Offset round a corner cap (research note EBV-01..06, 2026-12-11, branch edge-bevel-miter-cap-ring)

- Built: EBV-03/06 (the ring also goes round the cap closing a strip's end where four or more polygons meet: one band in each polygon bordering it, the cap unchanged), EBV-05 (a strip's far cap too). EBV-01/02 (the caps themselves) already held. V4, V5 and T4 match point and polygon counts with mitering on and off.
- Built: EBV-04 (two strips meeting at a corner share an edge; with mitering their bands meet on a mitre edge from the shared corner to the bands' inset corner) and Square/Sharp at a four-polygon corner (the old point stays as the strip's middle point, no cap). T3 and V4 Square/Sharp match the reference counts.
- **EBV-Q1** Round Level above 0 at a cap corner, three or more bevelled edges at one corner, and Width mode's distance rule weren't measured. *Provisional.*

## Setup toolset gaps (MISSING-TOOLS 2026-11-23, branch setup-toolset-gaps)

- Built: the Setup set's **Locator** button (Add Locator, also in the Animation set), a **Match** row (Match, Position, Rotation, Scale: `item.drop action:match…` with no destination) and a **Work Plane** row (Align to Selection, and the new `operandi.workPlane.reset`). Text buttons until the icon studio renders icons for them.
- **DA-Q-MATCH-BUTTON** The Match buttons are a toolbox form of Drop Action's DA-14..17. With no destination given, the last selected item is the one matched and the items selected before it change; fewer than two selected items is refused with a hint. Which item the reference's own Match commands treat as the target (first or last selected) isn't in a spec. *Provisional.*
- **WP-RESET-Q1** `operandi.workPlane.reset` has no reference-map name and no default key yet. The key defaults list Home (fit to geometry), Shift+Home (fit to selection) and End (reset) for the work plane; left unbound here because Home/End may already mean something in Operandi's views. *Provisional.*

## LXO channel-set import (spec lxo-channel-sets-2026-12-05, LCS-01..16, branch lxo-channel-sets)

- Built: LCS-01..12 (channel-set groups in file order, header name, CLNK members sorted by position, transform channels onto their owner, repeats, unresolved and unknown channels dropped, empty sets kept, current set from `currentGroups`). Whole-item members (LCS-11) are skipped and counted in the import report (LCS-Q03). Checked against all four Modo-saved fixtures.
- **LCS-I1** A mesh's `visible` channel (fixture B) has no Operandi channel, so that member is dropped (LCS-07's rule). *Provisional* until item visibility is a channel.
- Export (LCS-06, LCS-13, LCS-14) isn't built: the LXE export profile doesn't write groups yet.

## Vertex Slide edge choice (research spec vertex-slide-edge-choice-2026-12-05 v0.2, VS-EDGE-01..18, GitHub #586, branch vertex-slide-edge-choice)

- Built: VS-EDGE-11 (a blue arrow along each edge of the first-selected point, at most 3/4 of the edge on screen, in place of the one rail arrow), VS-EDGE-13 (the arrow under the pointer highlights), VS-EDGE-14 (the pressed arrow's edge for the whole drag, in Percent, by the drag's part along the arrow), VS-EDGE-15 (each new press keeps the last slide and starts another from where the points are; the arrows follow the moved point), VS-EDGE-17 (a press off the arrows doesn't slide), VS-EDGE-18 (arrows on the first-selected point only; every point slides along its own best edge, VS-EDGE-02/04, already the core's rule).
- Built (branch vertex-slide-normal-arrow): VS-EDGE-12/16, a green arrow along the point's normal (a press on the point takes it); its drag moves the points along their normals by the dragged distance and switches Interpolation to Distance (`Parameters::vertex_slide_along_normal`, `vertex_commands::vertex_slide_along_normals`). The point's square isn't drawn pale while hovered (VS-EDGE-13's second half).
- **VS-Q9** Several points with the normal arrow: each moves along its own normal (the reference was seen with one point). *Provisional.*
- **VS-Q4** Nothing ahead (every edge points backward): the core keeps taking the least-backward edge, not the reference's fixed edge (clean-rule principle).
- **VS-17a** A press off the arrows is an ordinary selection drag in the reference; here it does nothing and the status line asks for a handle (the tool-live press route has no selection drag). *Provisional.*
- **VS-Q7** Exact arrow length and drag scale: arrows are 72 points (Handle Scale) capped at 3/4 of the edge; the drag follows the pointer along the edge's line as the other arrows do. *Provisional.*

## Rigid-body physics, core side (physics handoff spec, stages 0 and 1, branch physics-core)

- Built (core): bodies (Dynamic, Kinematic, Collider) as a property block on mesh and locator items, the Dynamics Solver item, `operandi.physics.*` commands, the scene adapter (scale baked into shapes, a locator's shape from its size), live play steps the solver, scrubbing reads the cache, setup edits make the cache stale, a kinematic key change makes it stale from the first changed frame, Bake to Keys (one undo step), the `.opsim` file beside the scene, native version 95.
- **PHYS-Q01** No reference names exist for the body block, the solver item or the commands. Built with Operandi's own `operandi.physics.*` names and labels (Make Dynamic, Make Kinematic, Make Collider, Dynamics Solver). *Provisional* until the name map has rows.
- **PHYS-Q02** Defaults: density 1000 kg/m³, friction 0.5, bounce 0, 4 substeps, 8 iterations, gravity −9.81 m/s² on Y, a checkpoint every 10 frames, locator size 1 m, collider shape Auto. *Provisional.*
- **PHYS-Q03** A scene with no solver: Make Dynamic/Kinematic/Collider add one in the same undo step. Several solvers: a body without its own pick belongs to the first. *Provisional.*
- **PHYS-Q04** Frames not simulated show the setup pose; frames after the solver's end hold the last frame; the start frame always shows the setup. *Provisional.*
- **PHYS-Q05** Bake to Keys turns the baked bodies Kinematic, so they follow their keys and still push the others (instead of removing the body). Keys are linear, thinned to 0.1 mm and 0.01°. *Provisional.*
- **PHYS-Q06** The spec keeps an unsaved scene's cache in a temporary folder that moves on the first save. Built: the cache lives in memory and is written as `<scene>.opsim` on save; Save As writes it beside the new file. A crash loses an unsaved scene's cache. *Provisional.*
- **PHYS-Q07** Editing a body at a frame other than the solver start edits its setup pose (the item's own transform), never the simulated pose shown. *Provisional.*
- **PHYS-Q08** App side: the Physics tab follows the kind's own tab and shows only on bodies; Animate > Dynamics (Make Dynamic / Kinematic / Collider, Remove Physics, Add Dynamics Solver, Simulate, Clear Cache, Bake to Keys) makes them, and shows only in a physics build (Leo, 2026-12-06, #668); the cache bar is a 3-point strip under the ruler, green simulated, amber out of date (colours not in the theme yet); Simulate, Clear Cache and Bake to Keys sit on the solver's tab. Labels (Type, Collision Shape, Collider Size, Checkpoint Every ...) are Operandi's own. *Provisional* (UI bible review).
- **PHYS-Q09** A second solver comes from the solver tab's Add Dynamics Solver button and `operandi.physics.solver.add`; Add Item has no Dynamics Solver entry yet, and the solver has no Items glyph or viewport drawing. *Provisional.*
- **PHYS-Q10** The Dynamics Solver gets a **Method** row (Rapier, AVBD; command argument `method`, words `rapier` / `avbd`), Rapier by default; left out of the file and the setup hash when it is Rapier. AVBD has no joints yet; its bounce is a velocity pass after each substep (average of both colliders' Bounce, none below the speed gravity adds in two substeps). Names and bounce rule *provisional*.
- **PHYS-Q11** Stage 2 constraints: a Dynamics Constraint locator item (native version 97) whose place and turn are the joint frame; hinge and slider use its X axis; angles, limits and motors measure Body A against Body B (first pick A, second B; one pick holds A to the world). Types Fixed (Glue), Ball, Hinge, Slider, Spring; Glue joins selected bodies whose boxes are 1 mm apart or closer. New constraints sit between the bodies' box centres with world axes; Collide Connected off; break force/torque off; spring 1000 N/m, 10 N·s/m, rest at the start distance; motor 1 rad/s, 1000 N·m. Commands `operandi.physics.constraint.add/set`, `operandi.physics.glue`. Rapier reads a joint's force from its last solver pass, so a short knock may not break it where AVBD would. All names and defaults *provisional*.
- **PHYS-Q12** Stage 3 forces, goals and events: a Dynamics Force locator item (native version 98); its Y axis is the direction (vortex axis), its place the centre, its scale stretches the falloff. Types Directional, Wind, Radial, Newton, Drag, Vortex, Turbulence; strength in m/s² with Ignore Mass on (default), N off; wind and drag in 1/s. Falloff None, Sphere, Box, Cylinder, Linear with Linear, Ease In, Ease Out, Smooth curves and Invert. A force is applied as a velocity change before each substep at the body's centre of mass (no torque except drag's spin). Goals are implicit damped springs on the body's origin (100 1/s², 20 1/s), position only unless Goal Turns. Events are impacts of at least 1 N·s (summed per body pair and frame) and broken constraints, read from the cache. A step hook API exists in the physics crate; the Python bridge for it is not built. All names and defaults *provisional*.
- **PHYS-Q24** Physics settings as channels (pilot: Dynamics Solver and Dynamics Force, `physics_channels.rs`): every setting but the solver's Start and End Frame and a force's body list is an `item.channel` name (`solverSubsteps`, `solverGravityY`, `forceStrength`, `forceFalloffSizeX`...), keyable and mappable on a Schematic item node with a typed port. A keyed force Strength is sampled on every frame of the solver's range; every other keyed setting (solver and force) is read at the solver's start frame, as the rest of the setup is. A key change makes the whole cache out of date (not only from the first changed frame). Body, constraint, particle, cloth, continuum and smoke channels follow once the pattern is settled. Names, prefixes and which settings change during a run are our own, *provisional*.
- **PHYS-Q23** Liquid quality (FLIP, Material Body tab, Liquid only; native version 117 when changed from defaults): **Keep Swirls** (APIC transfer; on by default, also for liquids in older scenes; Splashiness greyed while it is on), **Even Particles** (reseeding to a quarter share inside, thinning above twice the share, and bridging holes in thin stretching sheets; on by default), **Surface Tension** (N/m, 0 by default, at most 10), **Narrow Band** (0 off, else 2 to 16 voxels of particles under the surface; deeper liquid kept on the grid and shown as eight stand-in points per voxel with ids from 2^63). The free surface is a ghost-fluid level set, bodies cut voxel faces by how open they are, and over-packed liquid gets a divergence target. Commands `operandi.physics.continuum.set attr:apic/reseed/surfaceTension/narrowBand`; the liquid cache chunk is format 4 (the narrow band's deep cells; format 1 to 3 files still read). APIC itself comes from #1006. Names, defaults and thresholds are our own, *provisional*.
- **PHYS-Q22** Stage 11 Particle Surface: a mesh item with `PhysicsData::ParticleSurface` (native version 115) names a source (Particles item, material body, or any mesh's points). The shown scene replaces its own (empty) mesh with a closed quad surface around the source's particles at the shown frame: a sparse grid (8³ blocks near particles, lattice anchored at the world origin), the averaged-position field |x − x̄| − r̄ with weights (1 − d²/R²)³, R = Reach × radius, then tangled cells untangled by moving the nearest outside corner just inside, surface nets, and Taubin smoothing (λ 0.5, μ −0.53). A simulated source away from its simulated frames gives an empty surface. Defaults: radius = the Particles item's radius, or 0.6 × a material body's Resolution; Voxel Size = radius / 2; Reach 2; Smoothing 4; Use Particle Size on; material = the source's most used material. Freeze Particle Surface writes the surface at the current frame (simulating to it when uncached) into the mesh and ends the block. Commands `operandi.physics.surface.add/set/freeze`, tab Particle Surface. No velocity or other maps on the surface, no UVs, no motion blur vectors, no adaptive grid, no thin-sheet preservation. Built surfaces are kept per frame in memory (keyed by a hash of particles, settings, world matrix and material; 1 GiB, least recently used goes first), a worker builds frames after the current one while idle (up to 3/4 of the budget), and a surface hidden in the views isn't built for the viewport. Our own method, names and values, *provisional*.
- **PHYS-Q21** Stage 9 in the scene: a Smoke Domain is a VDB Volume item with `PhysicsData::SmokeDomain` (box Size X×Z around the item, Y up from it; Size times the item's scale, rotation ignored, smoke shown unscaled (#860); voxel 0.05 m, 2×3×2 m; closed floor, other walls open). Smoke and fire sources (`PhysicsData::SmokeSource`) are meshes (a shell of Thickness around the surface) or plain Locators (a ball of Radius); fire = fuel, and a domain burns when any of its sources has fuel. Each shown frame is written as a .vdb (density, temperature, flame, fuel) into a temporary folder per setup and the evaluated volume reads it; Export VDB Sequence writes all frames. Commands `operandi.physics.smoke.*`, tabs Smoke Domain and Smoke Source, native version 104. Not in Cycles yet. Our own model, names and values, *provisional*.
- **PHYS-Q20** Stages 8 and 10 in the scene: a closed mesh item gets `PhysicsData::Continuum` (sand, snow, soil, slurry on MLS-MPM; liquid on FLIP). Its inside fills at the solver's start frame; from the first stepped frame the shown scene replaces the mesh with one point per grain (particle maps, so a Replicator instances them). Domain: mesh bounds + 1 m margin, reaching down to the highest Collider/Kinematic body below the material (#859), or explicit corners; walls on every side, Liquid can open its top. Defaults: resolution 0.05 m, friction angle 30° (soil 35°), cohesion 2 kPa, slurry viscosity 1 Pa·s, splashiness 0.95. Commands `operandi.physics.continuum.*`, tab Material Body, native version 103. One-way coupling. A separate Particle Surface item meshes the points (PHYS-Q22). Material values (native version 116): Poisson's ratio, snow's critical compression/stretch/hardening and slurry's bulk modulus are optional settings (absent = the type's own, so older scenes simulate unchanged); the tab's Material Values section shows every law number with the type's own filled in, and Material Preset (`attr:preset`, `physics_continua_presets.rs`: 14 presets, the first of each type its own values; snow variations after Stomakhin et al. 2013) writes the type and all values, which stay editable. Beyond Modo (Modo has no MPM). Our own model, names and values, *provisional*.
- **PHYS-Q19** Stage 8b bonds (`ConstraintKind::Bond`, constraint type Bond, made by Shatter): on Rapier, dynamic bodies joined by bonds are one compound body until bonds break. After every substep each piece's contact force (contact impulse / substep) is scaled by the share of its body's total contact force past the body's weight (mass × |g|), so resting never breaks; a piece shares its force evenly over its living bonds, and the load reaches 3 pieces further, halving per piece. A bond breaks for good past its Break Force (Break Torque ignored). An island that falls away keeps the velocity its points had. Bonds to a non-dynamic body or the world, and every bond on AVBD, are fixed joints with joint-force breaking. Other constraints on a piece stay on the compound's original body after a split. Shatter presets (`physics_shatter_presets.rs`): glass, ceramic, ice, concrete, stone (pieces, pattern, break force, density). Our own model and values, *provisional*.
- **PHYS-Q18** Stage 8 fracture, Shatter (`operandi.physics.shatter`, Animate > Dynamics > Shatter and Shatter (Impact)): Voronoi pieces of a closed mesh, seeds from a fixed SplitMix64 sequence placed inside it (uniform, or impact: random directions at reach × u³ from the impact point), each cell the mesh trimmed by every seed's half-way plane that still crosses it (Manifold), islands split into pieces, pieces under minVolume × volume dropped. Pieces are triangle mesh items centred on their middle under "<name> Pieces", Dynamic with the automatic (convex) shape; pieces of neighbouring cells with overlapping faces on their plane get a Fixed constraint (collide off) under "Bonds" with Break Force 500 N; cut faces get material "Shatter Inside"; the source is hidden and loses its body. Defaults pieces 20, seed 1. Not yet: breaking on impact (procedural mode), compound bodies with a bond graph, pieces breaking again, UVs on pieces, merged polygons, Replicator shatter, presets. Names and defaults *provisional*.
- **PHYS-Q18c** Secondary Shatter (`levels` 1-3, `subPieces` 2-50, default 1/6; Animate > Dynamics > Shatter (Secondary) = levels:2): each piece re-shattered uniform with a seed from seed/level/piece index; inner bonds Break Force × 2 per level; parent bonds handed down to child pairs whose faces overlap on the parent cut (else the two children nearest the old bond); a piece that can't break stays whole; about pieces × subPieces^(levels-1) capped at 2000. Operandi's own; strength factor and limits *provisional*. `impact:hit` (Shatter (Impact) menu): a scratch copy of the scene, the mesh made one Dynamic body, is simulated over the frame range; the earliest new contact on it at least half as hard as the hardest gives the impact point, carried back to the current pose. Not yet: fracture while simulating (bodies added mid-run). `crumbs` (0-1000, default 0): a "<name> Crumbs" Particles item (radius 0.12 × cube root of the mean piece volume, clamped 2-50 mm; mass from the pieces' density, default 1000 kg/m³; bounce 0.1, friction 0.8) and a Bond Breaks emitter (new emitter type, native version 105; rate = crumbs per broken constraint at its joint point carried by body A, velocity of A at that point × Inherit 1, spread 180°, speed 0.5 m/s, lifetime until the end). Beyond Modo (fracture to grains): Jason to confirm. Not yet: pieces turning wholly into grains. Start Asleep (`asleep`, native version 106): a dynamic body starts asleep on both solvers and wakes on contact (Rapier's own wake; AVBD wakes on a fast contact); Leo counts it as an improvement of Modo's activation. Bond strength (`operandi.physics.constraint.strength factor:`, 0.001-1000; Animate > Dynamics > Weaken/Strengthen Bonds (Falloff) = 0.5/2): break force and torque × lerp(1, factor, w), w the active falloff at the bond (position-only layers: Linear, Radial, Cylinder, Noise, Invert; no falloff w = 1); targets bonds among, under or joined to the selection. Bond view: bonds coloured red (weakest of their group) to blue (strongest), log scale, only when strengths differ; broken bonds hidden unless selected. Operandi's own; *provisional*. Not yet: weight maps on the source mesh.
- **PHYS-Q17** Stage 6b ropes and soft bodies, in the cloth solver: a cloth mesh's polylines and two-point polygons are ropes (each span keeps its length, a bend joins each point that two spans share, **Mass per Length** default 0.05 kg/m split to the span's ends). **Keep Shape** (0 to 1, default 0) pulls the points toward their start shape after every small step by shape matching (Müller 2005, rotation by Müller 2016's iteration), the share per step chosen so a frame matches the setting at any substep count. **Make Soft Body** (`operandi.physics.cloth.make preset:softBody`) is cloth with Keep Shape 0.5, bend 1, stretch 0.001, 1 kg/m². Both fields stay out of the file at their defaults (no version bump). No volume tetrahedra (a soft body is its surface), no rope twist or thickness. Stage 6c: after the points, each triangle and rope span is pushed out of bodies it comes closer to than Thickness (parry contact, the push shared by barycentric weight and inverse mass, friction like a point's), so thin bodies can't pass between points. Names, labels and defaults *provisional*.
- **PHYS-Q16** Stage 7 GPU: the Dynamics Solver's **Compute** (CPU, Graphics Card; `operandi.physics.solver.set attr:compute value:cpu|gpu`, left out of the file while CPU) runs particles on the graphics card through wgpu: one compute dispatch per system and frame, one thread per particle through every substep. The CPU still emits, applies the particle limit and orders hits and deaths, so the same particles live and die; positions stay within about 2 mm of the CPU path over a second of bouncing, and the result is the same on the same machine. Systems a force reaches, or that meet a hull or mesh collider, stay on the CPU (forces and hull/mesh distance on the card come later); bodies and cloth always run on the CPU. The `.opsim` cache records the card and driver. Name and label *provisional*.
- **PHYS-Q15** Stage 6 cloth: a mesh item becomes cloth with a cloth block (`PhysicsData::Cloth`, native version 101). Its polygons, split into triangles, and its points in world space at the solver's start frame are the cloth and its rest shape; points with weight above 0.5 in the weight map **Pin** follow the item's own animation (`operandi.physics.cloth.pin` writes weight 1). XPBD small steps ported from aisPhysics: stretch on every edge, bend between the two points across each inner edge, optional tethers to the nearest pin along the cloth, strain limit, pressure on the closed volume, air drag across and along each triangle, point self-collision by spatial hash. Defaults: 0.2 kg/m², stretch 0, bend 0.01 m/N, damping 0.1/s, drag 0.2 and 0.02, collide on, thickness 1 cm, friction 0.3, 20 substeps. Collisions with bodies are one way (cloth doesn't push them) and point against shape, not edge or triangle against shape; the Mesh Stack is ignored (the base mesh is simulated). The shown scene replaces the mesh's points at simulated frames; Freeze Simulation (`operandi.physics.cloth.freeze`) writes them into the mesh and takes the cloth block off. Forces push cloth, and a force's body list may name it. Commands `operandi.physics.cloth.make/remove/set/pin/freeze`. All names and defaults *provisional*.
- **PHYS-Q14** Stage 5 Dynamic Replicator: an Instancer made Dynamic or Collider (the ordinary body block on the Instancer item, no new file version) simulates each copy drawn at render Density as a body, up to 50,000, named by its stable instance id (ids above 2^24−1 are left out). A copy collides as the hull corners of the mesh it copies, scaled by the copy's own scale; Automatic, Box, Sphere, Capsule and Convex Hull work, Mesh and Convex Decomposition don't; Kinematic copies are refused. A force body list naming the Instancer reaches all its copies. Freeze Simulation (`operandi.physics.replicas.freeze`) writes each simulated copy's place and turn into its point as cloud⁻¹ × copy × offset⁻¹ (the Instancer's randoms stay), adds a Rotation map (and a Scale map only when a point's scale isn't 1), and takes the body off the Instancer; a Point Source made by a Mesh Stack or a Particles item is refused. Copies aren't baked to keys and have no goals. All names and rules *provisional*.
- **PHYS-Q13** Stage 4 particles: a **Particles** item (a mesh item whose shown mesh is its particles' points; native version 100) and a **Particle Emitter** locator item. Emitters: Point, Sphere, Box, Disc (about Y), Surface (a mesh's polygons, along their normals), Body Impacts, Particle Hits, Particle Deaths; they emit along their Y axis. Defaults: radius 5 cm, mass 0.1 kg, drag 0.1 1/s, gravity scale 1, collide on, bounce 0.3, friction 0.5, at most 100,000 alive; rate 50/s (event emitters 5 per event, spread 60°, lifetime 1 s), speed 2 m/s ±20%, spread 15°, lifetime 3 s ±20%, random rotation on. Particles collide with bodies but not with each other, and don't push bodies. Every force pushes particles; a force's body list may name a Particles item. The points carry rotation, scale (when not 1), id and, with more than one prototype, a member index, so an Instancer turns, scales and picks per particle (**Replicate on Particles**). A Surface emitter reads its mesh at the start frame (moves with the item, not a deforming mesh). Commands `operandi.physics.particles.add/set/replicate`, `operandi.physics.emitter.add/set`. All names and defaults *provisional*.

## Item Rotate rings as a gimbal (research spec item-rotate-scale-2026-12-06 IRS-01..22, GitHub #610, branch item-gimbal-rings-610)

- Built: IRS-02..05, IRS-09, IRS-11, IRS-12 (under the default Action Center the Rotate rings, and Transform's, are the item's gimbal: one ring per rotation channel about the axis it turns the item about now, in the item's rotation order; `item_pivots::gimbal_axes`, `Editor::item_ring_axes`), IRS-10's rings (the last selected item's). Already the core's rule: IRS-01, IRS-06..08 (one channel per ring, pivot fixed), IRS-13..19 for one item.
- **IRS-I1** Several items selected: the Scale handles and Move arrows stay on the World axes (MAM-Q10), not the last selected item's parent frame (IRS-17). The channel values already match. *Provisional.*
- **IRS-Q1** A drag off the rings (free rotate) under the default Action Center still picks the two handle-frame axes nearest the screen's; the reference's outer ring wasn't measured. *Provisional.*
- **IRS-I2** New items start in rotation order XYZ here; the spec measured ZXY as the reference's default. Not changed in this branch (it would change what existing scripts and scenes get); for the maintainer.

## OBJ .mtl materials (research spec obj-mtl-materials-2026-12-06, MTL-01..28, branch obj-mtl-materials)

- Built: MTL-01..05, MTL-07 (Open), MTL-11..17, MTL-19..28, and the Ignore Ambient Color option (OI-07, row no longer greyed; dialog, preference, `ignoreAmbient:`). Groups are made at import (`interchange/obj_mtl.rs`), not on the first Shader Tree edit.
- **MTL-D1** (approved departure, Jason 2026-12-06, MTL-Q02): the scene keeps its Base Material after opening an OBJ whose .mtl was read.
- **MTL-D2** (approved departure, Jason 2026-12-06, MTL-Q03): `_NNN` sequences in names are not decoded (MTL-09); names come in as written.
- **MTL-D3** (approved departure, Jason 2026-12-06): every `usemtl` name a polygon uses that no library definition has (or every name, with no library or a missing one) gets a plain group at import, below the library's groups in first-use order: "<name> (Material)" holding a new Material with the tag's stored or default values. The reference gives such a name no group (MTL-08, MTL-03). Before this the groups only appeared, grey, on the first Shader Tree edit. A `newmtl` with no statements that polygons use counts as undefined. Names are noted while the reader counts lines (no polygon pass).
- **MTL-I1** Colours (`Kd`, `Ks`, `Ka`) and roughness outside 0..1 are clamped: Operandi's Material fields take 0 to 1 (MTL-13, MTL-15, MTL-Q04). *Provisional.*
- **MTL-I2** File > Import into a scene that already has a group for a material tag keeps that group and adds none (the preset rule PB-Q6); the reference always adds a new group on top (MTL-10, MTL-06 clash names). Needs `preset_candidate` (allowlisted) split first; follow-up. *Provisional.*
- **MTL-I3** Picture colour space is the Image Map's default (MTL-Q05 unmeasured). *Provisional.*

## UV map list Paste follows the selection (research spec uv-component-pick-copy-2026-12-07, UVM-01..07, GitHub #750, branch uv-map-paste-selection-750)

- Built: UVM-01..05, UVM-07 (`uv/uv_map_paste.rs`). A point's shared value is its stored point UV, else its value in its lowest-numbered polygon (`continuous_uv`, as the seam tools read it).
- **UVM-Q01** Paste onto another mesh still needs the same polygons (UVE-1 Q3); several maps selected in the list paste into the clicked one only. *Provisional.*
- **UVM-I1** A selection in Item mode pastes the whole map, like no selection. *Provisional.*
## UV view picks one UV copy (research spec uv-component-pick-copy-2026-12-07, UVP-01..13, GitHub #758, branch uv-copy-pick-758)

- Built: UVP-01..05, UVP-07 (click, Shift, Ctrl, paint, lasso), UVP-08 and UVP-10 for the tools that run on the UV proxy (Move, Rotate, Scale, Transform, Element Move, Smooth ...), UVP-11 (3D tools see the point). Record: `Selection::uv_copies` (`selections/uv_copy_selection.rs`), read by `uv_pipe::map_selection`.
- **UVP-Q03** Ctrl on one copy of a point selected whole leaves it whole. *Provisional.*
- **UVP-09** A pick takes every copy of the point drawn on the same spot. *Provisional.*
- **UVP-I1** A selection change that doesn't work by copy (Select All, Grow, mode change, mesh edits) turns copy picks into whole points; 3D clicks keep the other points' copy picks. Copy picks are not saved. *Provisional.*
- **UVP-I2** Not built yet: UVP-12 (UV edge pick on one side of a seam) and the UV island/Set Value commands that read the selection outside the proxy (`uv_edit::plan`, allowlisted, needs a split first); they still treat a copy-picked point as whole. Follow-up.

- **UVT-310, Stretch.** With a mapped mesh in a UV view, activate Stretch.
  Which existing tool or preset does this name refer to? Scale's U/V
  controls cover axis stretching in the meantime.
- **UVT-310, Bend.** With joined UV polygons, activate Bend in the UV view
  and drag. Confirm the initial spine, centre and gesture. *Provisional:*
  fit the existing Bend spine in the UV plane and drag horizontally to turn.
  **Answered (Jason 2026-12-17, after Greg's report that Bend had no
  handles in UV):** the 3D Bend handles flattened into UV (uv_bend.rs):
  ring turns Angle, spine-end marker moves the spine, any other press
  moves the centre. The horizontal drag-to-turn is gone.
## UV view context menu — 2026-12-07 (provisional)

UVT-340. With UV polygons selected, right-click and choose Flip, Rotate or
Mirror. Does each entry act immediately or offer axes or other choices?
The menu provisionally runs Flip U, Rotate Polygons and Mirror about U = 0.5.

## Rename Material (GitHub #299, Jason's review 2026-12-01, branch material-rename-stats)

- **RMAT-Q1** Where users reach Rename Material isn't researched. Built *provisionally* as **Rename Material…** at the top of a Material Group's right-click menu in the Shader Tree (a group masking a material tag other than Default), above the label-only **Rename…**; it asks for the new name and runs `operandi.material.rename old:<tag> new:<tag>`. Where does the reference put it (menu, Polygon Tags/Statistics, a dialog), and does it ask for the name the same way?
- **RMAT-Q2** Mesh-op and procedural fields that name a material (so procedural items keep theirs after a rename) are not renamed yet. Follow-up.

## Set to Work Plane and Center/Pivot editing — 2026-12-08

- **MWP-04 (provisional).** With the plane in Automatic, orbit to a tilted
  perspective view and match an item. Use the world origin and axes for now.
- **MWP-40 / CP-50 (provisional, product decision).** With several subjects
  selected, one click or one completed Center/Pivot drag is one undo step.
- **MWP-53 (provisional names).** The behavior spec describes separate commands
  but the available name map has no IDs. Use the existing `operandi.workPlane`
  namespace until the command IDs are measured.
- **CP-30/32 (provisional).** In Pivot mode, move and rotate a pivot with the
  normal transform tools; the item should hold its world placement, and Scale
  is ignored until measured.
- **CP-Q4 (provisional).** Select several centers and rotate them. Use the
  normal Item action-center behavior pending a measurement of whether the
  default rotates the centers individually or as a group.
- **CP-51 (provisional).** Operandi round-trips edited pivots through LXO via
  optional metadata. The reference file representation still needs confirmation.

## Cycles viewport quality

- **CVP-D01 (maintainer approved, 2026-12-09).** Display > Cycles Viewport
  Settings… opens a live floating palette with Fast, Full and editable
  quality fields (UIC-180/183/189, UIC-110/113/115/119). This is an Operandi
  design. The UI bible has no rule for the preset names, values or Custom
  state. Full uses the previous factory Preview quality and the scene's
  ray depths, with caustics off by default. Fast's tuning is a starting
  point. The viewport keeps its own versioned preferences and the scene's
  preview convergence and time limit. The texture cap uses Cycles' image
  limit (bridge ABI 33). The existing bindings expose no light-tree or
  ambient-occlusion bounce speed controls.

## Loop band growth and Symmetry in command history (#891, 2026-12-08, provisional)

- **SEL-LOOP-SYM** Add Next / Add Previous Loop (`select.loop next|prev additive:true`) follow the session's Symmetry, like the other loop and grow selections. Command history records no Symmetry argument for selection commands, so replaying one after Symmetry changed can select differently. Shared by every symmetry-aware selection command; to be settled for all of them at once (record Symmetry as an argument, or record the resulting selection).

## Windows and Linux menu bar — 2026-12-09

- **UIC-10 (provisional).** Alt focus, mnemonics and arrow navigation are
  deferred. Several menu letters already have Alt bindings in the input
  map, and Alt also starts viewport navigation gestures.

## Alembic import hierarchy (#916, 2026-12-09, provisional)

- **ABC-Q-TREE** Alembic import builds items from the transform hierarchy. A node holding one mesh and no other inheriting node becomes one mesh item named after the node. Identity groups stay as Group Locators. Nodes that ignore their parent become top-level items. Shear is kept. A flattened axis uses a 1e-6 scale. Open: face sets as material tags, cameras, hierarchy on export, and separately editable rotation/scale pivots (first-sample placement kept, node origin editable). *Decided (Jason, 2026-12-09): merged items keep the node's name; no name-joining option for now.*
- **ABC-Q-PIVOTS** A node origin becomes the item center. For files with separate rotation and scale pivot operations, import preserves their first-sample placement. Should import also expose those pivots for editing, and how should distinct pivots map to Operandi's single item pivot?

## advanced-viewport-2026-12-08

- **§0, §1.** In Advanced with layered materials, switch between Simple,
  Basic and Full. Simple keeps base colour and uses flat camera lighting.
  Basic provisionally uses Lambert and Blinn–Phong with environment lighting
  and relief maps. Full keeps the existing shading layers and glass path.
  Confirm which material effects and transparency participate in Basic.
  The name map has no entries for the new choices, so the commands use
  `operandi.view3d.advanced*`. Existing mapped shadow and ambient commands
  still apply.
- **§1.** With texture-driven transparency or displacement, turn off Use
  Textures. Image and procedural layers in the Shader Tree are removed from
  the Advanced surface evaluation. Node graph image inputs evaluate without
  image samples, so a graph can produce a different fallback from its
  equivalent Shader Tree. Displacement is disabled and shadow casters are
  treated as opaque. Confirm the intended fallback for those cases.
- **§2, §3.** With both a scene light and an environment, switch between the
  five lighting sources. The scene contribution uses the first eligible light
  and keeps the existing projection. Default Viewport also adds the view
  light. Older views with Show Scene Lighting enabled retain the scene-key
  fallback until a source is explicitly picked. The normal default is Default
  + Environment. Only the primary direct light casts a shadow.
- **§10.** With Advanced active next to a wireframe-only group, enable Without
  Wireframe or Without Wireframe and Widgets. The override applies to the
  viewport. Without Wireframe removes mesh lines in both groups. Without
  Wireframe and Widgets also suppresses view overlays, with the header kept
  available. Confirm which editing aids should remain visible.
- **§11.** The presets apply the implemented options. Simplified Modelling
  retains today's ambient default and uses Default Viewport lighting. Group
  flattening, shadow cascades, configurable AA, transparency depth, SSR,
  OCIO, curvature and SSAO are outside this batch.

### Progressive AA and presets (spec §§7, 11)

- **§7.** In an Advanced view, set Progressive AA Frames to 16, orbit, and
  stop. The view shows the standard raster picture during movement and
  refines the mesh rasterization after a stable frame. One frame is off.
  The saved count allows 1–255. What range does the reference
  accept?
- **§7.** Surface Anti-Aliasing exposes Off and MSAA, with interoperable
  1x and 4x counts. System preserves older layouts’ automatic 4x where
  supported. Quality uses Off. Which other sample counts are expected?
- **§7.** System line smoothing uses the viewport rasterizer’s native
  coverage, with 4× samples where color and depth both support it. Off uses
  hard-edged strokes and Full filters stroke widths in the shader. Quality
  uses Full. The exact System backend behavior and Full filter are unverified.
- **§11.** Apply each topology preset to an Advanced view with both mesh
  groups visible. The verified Ghost, Overlay, and lit settings apply to
  the active group. Which other values differ between the two presets, and
  what does each set on inactive meshes?
- **§11.** Simplified Modelling sets 16 progressive frames. The viewport-wide
  curvature and Correct transparency depth 1 settings belong to their
  respective stages. Group flattening, shadow cascades and a viewport
  color-space selector have no matching Advanced controls here.

### Viewport colour management (Advanced viewport §6, provisional)

- **VCM-Q01.** In an Advanced view, choose Color Space OCIO, sRGB or
  Linear. OCIO is the default for new views and every preset (VCM-01,
  spec subd-uv-colour-edgew-2026-12-15); a layout saved earlier without
  the setting keeps sRGB. OCIO reads `$OCIO`; without it the scene config
  is the standard one whose view is the plain piecewise sRGB curve clipped
  at 1 (VCM-02), which is the picture as drawn, so no table is baked
  (Operandi has no global OCIO setting yet). A `$OCIO` config uses its
  default display and view from linear Rec.709. Open: whether Modo's
  plain sRGB mode is a 2.2 power curve (VCM-Q1). The shading is
  display-referred 8-bit, so OCIO sees only 0–1 linear values (no HDR
  highlights) and is baked into a 33³ table. Only Advanced surfaces change;
  wire, grid, background and overlays don't. The §6 preference that turns
  colour management on for all views is not built; it is off by default
  and left Shaded unchanged (VCM-04), so the other styles stay uncorrected.
  Does OCIO cover the background?

### Progressive depth of field (Advanced viewport §8, provisional)

- Look through a perspective camera with Depth of Field enabled, turn on
  Progressive Depth of Field, and stop moving. The view uses 32 aperture
  samples or the higher configured Progressive AA Frames count. Other camera
  projections and free views keep their usual picture. The viewport follows
  the camera’s focus distance or target, F-stop and iris. Which choices and
  camera prerequisites does the reference use?

## Inactive Meshes pie (Ctrl+6, 2026-12-09, provisional)

- **PIE-INACTIVE-Q1** Ctrl+6 opens a pie for the view's inactive meshes: Invisible (N), Wireframe (E), Flat Shaded (SE), Show Weightmaps (S), Same as Active (W). Provisional: Flat Shaded draws with the Solid style (flat, unlit); Wireframe and Flat Shaded turn Make Inactive Invisible and Inactive Same As Active off so the pick shows; Invisible and Same as Active are independent toggles. Open: should the style slots restore the previous state when picked again, and does Flat Shaded mean Solid or lit Shaded?

- **PF-08, Viewport Toggles pie Background Shading (answered, Jason 2026-12-14).** The Ctrl+1 pie's "Toggle Background Shading" slot runs Toggle Inactive Same As Active: it flips that one display option and leaves the inactive meshes' own style and the gradient backdrop (Viewport Properties) alone.

## Make Polygon from a chain of edges — 2026-12-08 (Sylvain, provisional)

- MK-Q-CHAIN: in Edges mode, P makes one polygon through a chain of three or
  more connected edges, open or closed, in chain order. Two edges sharing a
  point keep MK-C01 (a quad: the existing corner point, or a new one). The
  reference makes a quad there (checked by Jason 2026-12-09), so the first
  version's triangle was dropped; a Quad / Triangle setting could be added
  if testers want the triangle. Two separate edges keep the quad; one edge is
  refused. Several separate chains make one polygon each, in one undo step.
  Open: what a branching selection, or a lone edge beside a chain, should make
  (both are refused for now).

## Mesh Stack falloffs in item space (FLS-01..09, 2026-12-09, provisional)

- **FLS-Q-PLACE** A falloff item's placement is its own Position / Rotation / Scale (about its rig pivot), read in the mesh item's space; its parents are ignored. New falloff items now start with no transform (they used to copy the mesh's), so their values read as typed. Open: should a falloff parented to a locator follow that locator (in the mesh's space)?
- **FLS-Q-OLD** Answered (Jason 2026-12-09: fix old scenes on open). Native version 110: a scene that the old world-space reading would shape differently saves as 110 (one where both agree keeps its older number); opening an older one gives each linked falloff the transform `mesh_world⁻¹ · falloff_world` (its old world-space meaning for its mesh), so it looks as before; a falloff that copied its mesh's transform ends up untransformed. Provisional: a falloff shared by meshes with different transforms matches the first user in the item order (not the selection); keyed falloff channels keep their keys; a falloff whose result is squashed flat is left as it was. Falloffs no op links are untouched.
- **FLS-Q-ITEM** Selecting the falloff item itself and moving it in Item mode still shows the item gizmo at its own transform as a world placement, not carried by its mesh. Only the Mesh Stack step's falloff handles follow the mesh (FLS-06/07).

## Advanced viewport curvature (§9 and §11, provisional)

- AVP-CURVATURE-01. On a fresh view, select a curvature display and apply the
  Simplified Modelling preset. The spec leaves the slider range, starting value,
  and screen-space mode of the preset open. Use 0–100%, start at 50%, and use
  Screen-Space Normals for Simplified Modelling.
- AVP-CURVATURE-02. In Material mode, place a Curvature occlusion layer inside
  a masked material group. Use the enabled layer and matching polygon context
  to opt in. Should painted masks, layer opacity above zero, or the layer's
  distance alter the viewport effect?
- AVP-CURVATURE-03. Orbit a smooth rounded mesh with a small normal-map
  pattern. Screen-Space Normals currently uses a wide fit to visible depth to
  estimate the mesh's surface normals. Should its input include authored
  normals, normal maps or bump maps? Fast uses interpolated mesh normals.

## Kit API 4 initial live callbacks

- **Kit API phase 2, sections 1, 4 and 6.** The first installed Python
  workflow declares one tool and one widget in `[interaction]`. It
  previews with guides and commits channel edits on release. Tool kinds,
  typed package grants, explicit Apply, and native interactive callbacks
  still need their public declarations and acceptance checks. Which
  manifest shapes should replace this provisional single-tool profile?

## Simulation counts and many Instancer copies in the 3D view (2026-12-10, provisional)

- A 3D view shows one line per shown simulation with particles at the current frame ("<item>: 184,532 particles"), under its header (under View Information's lines when those show); it is not a View Information option and playblasts leave it out. Is that the place and the wording, and should it be an option?
- Past 100,000 Instancer copies (children included) in a view's evaluated scene, an orange line warns that the view may be slow and points to Display Density. The threshold is Operandi's own (about a third of a second to remake the copies on each frame of a playing simulation on a 4-core machine). Nothing is lowered automatically.
- `operandi.scene.snapshot`: each scatter gets `count` and `revision`, and `matrices:` (all, none or scatter ids, default all) says which carry their rows, the way `geometry:` does for meshes.

## Deformer influence (DI-01..12, 2026-12-11, provisional)

- DI-01/02/04: deformers have no Selection input; an Influence Type (saved
  `influenceType`, 0-5 in the spec's order) and Name (`influenceName`) pick
  the points, drawn in an Influence section. The step's eye is its Enable.
  Muscle and UV Transform (also in the Deformers folder) are unchanged.
- DI-03: the Name row lists names on the Base Mesh and the stack's result,
  not only the mesh coming into the step.
- DI-06: an old Weight Influence opens as a Transform Effector (Position =
  its Offset) with Weight Map influence; an empty Map Name opens as Entire
  Mesh.
- DI-07: an old deformer's Selection becomes a vertex selection set
  "<step> Influence" on the Base Mesh when only deformers are below it
  (rules resolved once, at open, on the Base Mesh). Otherwise Entire Mesh,
  with a row note until the Influence is edited.
- DI-08/09 (DI-Q1): Twist turns by Twist Per Unit x h + Spiral Amount x
  d / Spiral Radius (times exp(-|h| / Spiral Radius) with Spiral Decay),
  radius scaled by max(0, 1 + Taper Per Unit x h); h along the axis from
  Center (negative behind it), d from the axis. Old Twist: Twist Per Unit
  = Angle / Length (no longer stops at Length or the Center). Old Vortex:
  Spiral Amount = Angle at Spiral Radius = Radius (its fade ran the other
  way, so the look changes).
- DI-10: Bend uses the Bend tool's arc, leaning as the tool starts for that
  spine (Axis Y curls toward +X); points behind Center stay. Superseded
  2026-12-16 by EFX-10/11 (measured): X curls to +Y, Y to +Z, Z to +X, on a
  circle of Length / Angle, the rest carrying on straight; behind the
  effector nothing moves (EFX-Q2 still open). With Use
  Length off the arc radius is Radius and it builds up over Radius x Angle;
  with it on, Radius is greyed and unused (not shown as following Length).
  Old Bend: Axis = the Spine's longest direction, Length = its length; the
  old turn axis and Both Sides are dropped.
- DI-Q2: Weight Map weights are clamped to 0..1.

- LXO-STACK-Q1: answered (research note lxo-transform-types-2026-12-11): `none` = user-added entry, `21` = Zero, `piv`/`sys`/`inv` = pivots. Built: `none` entries kept as stack entries. Open: an added Rotation entry uses the item's rotation order; the format 2-4 reader and export still use the fixed stack.

## Channels list panel (CHL-xx, 2026-12-11, provisional)

- CHL-21: Operandi items carry their transforms themselves (no separate
  transform items), so the Position, Rotation and Scale nodes always sit
  inside the item node, titled "Position (Item)"; no "Transform"/Matrix4
  row and no Rotation Order row yet (Rotation Order isn't keyable here).
- CHL-28: no internal channels are listed today, so there is no Show All
  option yet.
- CHL-29: built-in channels have no display labels yet; rows show the
  internal name in title case ("drawSize" -> "Draw Size") and the internal
  name in the tooltip.
- CHL-42: Source shows the active render pass's name when it holds the
  channel, "keys" when animated, "edit" for an edit not keyed yet, "link"
  when driven, else empty. Operandi has no setup or action layers.
- CHL-13 (Group Members) and CHL-31's "FirstItem, etc." header text are
  not built; a merged item node reads "Item [n]".
- CHL-80 (row menu, provisional): Cut copies, then runs Remove All (keys
  go too: the copy keeps values only, not animation). Paste only goes
  between channels of the same kind (angle, distance, percent, integer,
  boolean, enum with the same choices, plain number); the kind comes from
  the copied channel when it was copied, so an angle pasted on a distance
  changes nothing.
- CHL-81, 90, 92 (row menu, provisional): the "set value" slot, Move/Assign
  Setup Value entries and Assign Channel as Input/Output are left out
  (Operandi has none of those features); Add Channel to Schematic puts the
  channels on the Schematic's current page, making a first page when there
  is none. CHL-83: Key Set is left out (no key sets).
- CHL-87 (provisional): Bake runs the current range with no range dialog and
  no ellipsis in its label.
- CHL-91 (provisional): Input Items are the targets of the piece that
  drives the channel; Output Items are the controlled items of pieces that
  read the channel's item (a link reads its driver channel only).
- CHL-97 (provisional): a lock guards the value: `item.channel`,
  `transform.channel`, `operandi.rig.userChannelSet`, Paste, Remove Value,
  Remove All and Cut are refused in core. Keying, Remove Key, Bake and
  deleting a user channel stay allowed. Locks are saved (native 118).
- CHL-62, 65 (provisional): S, I and O are extra keys scoped "Over the
  Channels panel" (Input Map editor); they work in every selection mode.
- Row menu entries show no shortcut text yet (the panel's own S, I and O
  keys are not listed beside the entries).
- CHL-17: header order Lock, Load, Animated Only, Transform Channels, Item
  Channels, then an Options menu (Group by Item / Flat List, Show Merged)
  and the funnel last (UIC-132). Superseded by v1.1 below (icon buttons,
  gear on the right).

### Channels list panel v1.1 (spec delta CHL-130..226, 2026-12-11, provisional)

- CHL-58 (approved departure, Jason 2026-12-11): a press and drag on a
  number in the Value column scrubs it (same rates and Shift/Option/Ctrl as
  number fields; one undo step per drag; a drag on an unselected row
  selects it). A still click works as before. Reason: users long asked the
  reference app for this and never got it, and it fits "dragging for
  everything" across Operandi's number fields.
- CHL-140..147 (updated with transform stacks stage 1): an "(add ...)" row
  runs `operandi.transform.addEntry kind:<kind> row:0` (one undo step);
  added entries are listed as nodes in stack order, titled by name, with a
  counter "(2)", "(3)" counting up from the bottom while the name is the
  default. Entries are not items in Operandi, so the new entry is not
  added to the item selection (CHL-147's selection part not built).
  Right-click an added node: Reset Transform / Delete Transform. Added
  Rotation nodes have no Rotation Order row (they turn in the item's). The Transform matrix and the item-type matrices are greyed
  placeholders; inherit rows are not listed (no inherit flags yet).
- CHL-180..185 (provisional): Haul column assignments are scene data
  (`Animation::hauls`, native v121, undoable). An assignment drag also
  turns the Channel Haul tool on (C over a 3D view toggles it). OH-Q8:
  while Channel Haul is on, clicks in a 3D view don't select (UIC-78); an
  unassigned left or right press does nothing, an unassigned middle press
  keeps the view's middle gestures, navigation comes first. A drag is one
  `operandi.channel.setValues` step (locked, driven and locked-item
  channels left out); Esc, focus loss, a time change, a document switch or
  any command mid-drag cancels it. Rates are the Value column's. OH-Q9: Clear All clears the items the panel
  is showing. OH-Q11: Duplicate copies an item's assignments to the copy.
- FreeHaul stage 2, UIC-326 (provisional, Jason 12-12 "sensible rules
  for now"): tool hauls the user sets on a field's haul icon are session
  overrides per tool (`haul::overrides`), not undo steps and not saved
  (stage 4 saves defaults). A drag adds (OH-02), Ctrl replaces; Clear All
  (OH-Q9) clears every slot of that tool, factory ones included, until
  restart. OH-Q12: a value driven by several slots shows the first slot's
  mark; the tooltip lists all. Icons only on the panels the drag writes
  through (Live, Primitive, Smooth Shift, Cone, Ellipsoid, Shape): Bridge,
  Spike and Mesh Stack op fields have none yet. Press order: a user's
  right or middle value is checked before the tools' own right and middle
  gestures (after navigation); a user's left value after the handle hit,
  with no modifier or Ctrl only. Still clicks keep their job (transform
  tools: left/right place the Action Center, middle repeats; MR-01 repeat;
  Smooth Shift clone). Create sessions keep their own left drag. Ctrl makes
  a user's left haul ten times finer, as DT-09/DT-22.
- OH-Q13 (provisional, Jason 2026-12-14 "change or clear the hauling
  assignment" by right-clicking the haul icon): the haul icon's menu opens
  on a left or right click and lists the six slots before Clear This /
  Clear All. Tool fields: an unticked slot *moves* the value there (its
  other slots drop it; the slot keeps its other values), a ticked slot
  drops it, the tool's own drag (OWN_DRAGS) shows ticked and greyed.
  Session-only and not undoable, like a drag on the icon. Channel rows:
  a slot runs haulAssign (one undo step), the row's own ticked slot runs
  haulClear.
- OH-20 / FreeHaul stage 4 (provisional, Jason 2026-12-14 "save hauling
  presets per tool"): one saved default per tool, from the haul icon's
  menu (Save Hauling as Default / Load Default Hauling / Restore Factory
  Hauling), in `hauling.json` (JSON like the other data-folder files,
  not the spec's hauling.toml). A save stores all six slots, so later
  factory-table changes don't move a saved tool. No named presets and no
  per-item-type defaults (OH-21) yet. The empty icon shows while the
  pointer is anywhere on its row.
- UIC-326 every number (provisional, Jason 2026-12-14 "a haul should be
  able to be assigned to any numeric value on a tool"): Bridge, Spike,
  Polygon Reduction, Edge Insert, Draw, Pen, Solid Sketch, sculpt brushes
  and Utility panels and the falloff / Constrain to Background sections
  have haul icons (owner `Panel:<name>`, no factory hauls). The panel
  tools keep the left button (their clicks apply, place or paint), so
  left entries are greyed there; sections take left only with an editing
  tool on. A section's hauls are shared by every tool. Sculpt brushes
  share one owner. Paint brushes and the Constrain popover still have no
  icons.
- OH-01 / OH-31 Mesh Stack ops (provisional, Jason 2026-12-16 "hauling
  needs to be added to all of the numeric properties for mesh ops"):
  every number row of an op's Properties (counts, distances, angles,
  percentages, plain numbers, and a Python op's number channels, each
  part of a vector) takes the key light and haul cell of channel
  `op<id>.<name>`; switches and choices don't (they key through the
  Channels panel). Op channels read in their field's units in the
  Channels panel, Channel Haul and its rates.
- Channel Haul panel (provisional, Jason 2026-12-16, wording for UIC-66
  pending his OK): the Channel Haul command (C) opens Mini Properties
  centred just above the 3D view's bottom, listing each hauled channel's
  name and value (drag or type; one undo step); it closes when Channel
  Haul turns off. A Mini Properties opened with Space stays. The status
  line reads "Channel Haul [Snap: ON/OFF]" while the tool is on.
- Channel circle spec v0.4 (CC-xx, 2026-12-16; Jason's hands-on check):
  the row's name label picks channels (ours already did, UIC-119); the
  circle doesn't. Built provisional: Properties haul button only on picked
  rows or rows with their own assignment (CC-30, UIC-326 change pending
  Jason's OK); the Channel Haul panel reopens where it was left (CC-41),
  rows show a yellow dot once edited, click puts the value back (CC-42);
  one channel reads by its own name, several as "Item: Channel" (CC-Q8).
  Not built: the 6-channel limit (CC-40), the view's "Channels: N" info
  (CC-46), op-haul on selecting a mesh op (CC-47), the orange box around a
  picked circle (CC-24; ours draws the #133 orange bar).
- UIC-326 amendment (Jason 12-13 card "Icons on Properties panel rows",
  provisional details): the Properties panel's keyable number rows (any
  channel whose value is a number) show the Channels panel's Haul cell at
  the row's left edge; a long label starts after it and is cut with "…".
  Assign = haulAssign + select + Channel Haul on, as the Haul column.
  Clear All there clears the row's items (the selected items). Rows show
  no cell while the animation switch is off (they have no channel row).
- CHL-200: the options gear sits at the right end of the panel's header
  (the tab bar has no gear slot).
- CHL-160: "Edited" uses the constant dot's grey; ChannelStatus::Constant
  stands in for "not at its default" (no defaults table).
- CHL-190: the search row is the shared tree-list search (text/pattern,
  match case, flat), kept as is for UIC-40.
- CHL-213: Esc over the panel clears the item selection; it is handled in
  the panel's draw, not the Input Map.
- CHL-202, 203: Group by Package and Show All are greyed (no packages, no
  hidden channels).
- Header and row-mark icons are painted placeholders until the icon studio
  renders the ICONS.md set.

### User channels in the Channels panel (lane C, CHL-25, 70..78, 93, 94; provisional)

- CHL-75: Edit User Channel is a small dialog (OK / Cancel, one undo step),
  not a popover that applies each field as you commit it. "Remove Minimum /
  Maximum Value" are the Use Minimum / Maximum checkboxes, unticked.
- CHL-25 / CHL-26: Operandi has no separate transform items, so the
  "(add user channel)" row sits only at the end of an item's node (merged:
  the first item's), never under Position, Rotation or Scale, and there is
  no row in Flat List (it has no nodes). New channels are always made on
  the item.
- CHL-70: the Default, Minimum and Maximum fields are plain numbers (angles
  in radians, distances in metres, percentages 0 to 1), the units the
  commands take; the tooltip says so. Unit-aware fields need the type to
  change the row's unit while the dialog is open.
- CHL-71: Types are Float, Distance, Angle, Percentage, Time, Integer,
  Boolean, String and Divider (the v1 minimum plus Time, which the core
  already has). Choice exists in core but is not offered yet.
- CHL-73: RGB and RGBA need the float type; the commands (not only the
  dialog) refuse anything else.
- CHL-74 / CHL-24: String and Divider user channels are listed after the
  number ones, not in creation order among them.
- CHL-76: Change User Channel Type is for number channels only (String and
  Divider can't change); it keeps the name, keys and place in the list.
- CHL-77: Delete Channel on several channels runs one command per channel,
  so it is one undo step per channel, not one in total (provisional).
- #1103 (the Properties tab's Add User Channel box closed on every click):
  fixed by CHL-70's one store: the tab's Add User Channel... now opens the
  Channels panel's Create User Channel dialog, and its rows are the rig
  user channels (each with a ✕ to delete it; a String's text is editable).
  Older files' item-extras channels move to the rig's user channels on
  open (spaces in a name become _, the old name stays the label).

- CHL-103 (drag, provisional): only channel rows carry a drag; an item or
  Position/Rotation/Scale node row does not (dragging a node to bring all
  its channels is unbuilt). A drag from an unselected row brings only that
  row and leaves the selection as it was; a selected row brings the whole
  selection. A faded name follows the pointer. CHL-101: the Groups list
  already took channel drags for pass groups (RP-Q12); item-group and
  channel-set rows take none yet.
- CHL-50..57 (value cells, provisional): the Value column has no
  click-pause-click; a number is one click then typing (the shared field,
  UIC-51), because the shared field is click-to-type already. Booleans read
  True/False as text (no checkbox). Item-link lists show every other item
  with a filter over 8 entries; "suitable items" (CHL-56) is unknown, so
  all are offered. Text with a double quote in it stores it as an
  apostrophe (the command line has no escape).
- CHL-97: no lock command exists yet; `channel_locked` in
  channel_value_editors.rs is a stub returning false until the row-menu
  lane lands Lock. Driven channels (CHL-98) already refuse and grey.
- CHL-55, CHL-99: String and Divider user channels are now listed (they
  hold no number, so they were never keyable); String sets through
  `operandi.rig.userChannelSet text:`.

## Navigation pointers (NC-20..32, #1144, 2026-12-11, provisional)

- NC-Q1: the spec was observed on macOS only. Windows and Linux get the
  same three Operandi pointers (orbit, pan, zoom), drawn in code
  (`viewport/nav_pointer.rs`) as 24 px images with a centre hot spot.
- NC-31 (drag on a header navigation icon): the pointer stays hidden and
  held at the press point during the drag, as before (VB-Q3); the spec
  says it stays visible and still at the icon. Hover shows the pointer.
- NC-24 keys the shape to the navigation action (NC-11), so a remapped
  combo shows the shape of what it does. Wheel zoom leaves the pointer
  alone (NC-30, unchanged).

## Mesh data carry: are these differences between tools intended? (MC-Q, 2026-12-11)

Found while designing the shared `MeshCarry` helper (geometry/mesh_carry.rs).
The helper keeps each tool's current result bit for bit; nothing is unified
until Research answers.

- MC-Q1: a new point between points where only some have a weight (or
  morph delta). Polygon Subdivide gives the new point a value only when
  every source point has one; CDT Triangulate gives it one when any source
  has one, counting the missing ones as 0. Which is right, or do the two
  tools really differ?
- MC-Q2: an edge recorded as exceptional (more than two polygons, or two
  with the same direction) after some of its polygons are deleted. Polygon
  Remove forgets the record once the remaining uses are ordinary;
  `Mesh::remove_faces` (used by other tools) keeps it while any use is
  left. Internal bookkeeping, not visible behaviour: listed so the port of
  those tools picks one rule on purpose.
- MC-Q3: appending one mesh to another (Merge Items, Paste, generators)
  keeps the target's current UV map and Solid Sketch and drops the
  incoming mesh's. When the target has no UV maps, the incoming mesh's
  chosen map is forgotten and UV tools fall back to the default pick.
  Should the incoming choice be kept when the target has none?
- MC-Q4: copying part of a mesh (Cut, Copy, Duplicate, Transform Repeat,
  curve and meshop copies: `clipboard::subset`) forgets the source's
  current UV map choice, its Solid Sketch and its exceptional-edge record.
  The last one means a copy that includes an edge used by three polygons
  (or twice in one direction) fails the mesh check, so that Copy is
  refused. Should the copy keep the record for the edges it takes (and
  the current UV map when the copy has that map)?
- MC-Q5: a polygon that keeps only some of its corners in such a copy (Cut
  in Vertex mode) keeps its material, part, smoothing, kind and smoothing
  label but leaves its polygon sets and the degenerate-polygon list
  (`WholeOnly`). Leaving the degenerate list means a copy whose partial
  polygon is still degenerate fails the mesh check. Intended?
- MC-Q6: a new point's averaged point data (Polygon Subdivide) is rounded
  two ways: typed point maps add each value divided by the count, the
  other kinds add each value times 1/count, so results can differ in the
  last digit. Internal, nothing visible: listed so the tools pick one
  rule on purpose when CDT Triangulate moves onto the helper.
- MC-Q7: the tools that rebuild polygons from old ones (Polygon
  Subdivide, the edge commands, Triangulate: `rebuild`) keep an edge set
  entry on an edge they split or remove, so it names an edge that no
  longer exists. Creases on such an edge are dropped instead (Subdivide
  gives the two halves the crease). Should the halves join the edge set,
  or the entry go? The exceptional-edge record is also kept unchanged
  there; the tools that use `rebuild` on such meshes refuse them.
- MC-Q8: Polygon Subdivide gives every new corner its own UV record id,
  so the four corners at a new centre point (and the corners at a new
  edge point) share UV coordinates but not identity: to UV tools that
  read record ids, every new point is a seam. Spike's apex shares one id.
  Should the corners of one new point inside one UV island share an id?

## Automatic Action Center: centre fields and axis handle (AAX, issue #1166, 2026-12-12)

Spec ac-axis-fields-2026-12-12 (AAX-01..18).

- AAX-Q6 Centre and axis edits are not undo steps, as in the reference.
  **Answered (Jason, 2026-12-12): follow the reference.**
- AAX-Q7 The Center X / Y / Z rows follow a viewport press that places
  the centre; the reference leaves them showing the last typed value.
  **Approved departure (Jason, 2026-12-12): our rows update** (clean rule
  where the reference is inconsistent).
- AAX-Q4 Deform Space (AAX-01) is left out of the Automatic section until
  its meaning is known (UIC-117). Provisional.
- AAX-16 (sections stay in Tool Properties after the tool is dropped) is
  not built: the rows show while a transform tool is live. Provisional.
- AAX-Q3 The main axis starts at X (first button). Provisional.
- AAX-07/18 The Action Axis setting is kept between Automatic and
  Selection Center Auto Axis (both A-AUTO) and reset by any other axis
  rule; a placement press's main axis (RBQ-2, ACR-Q46 reading (a)) now
  sets the X / Y / Z choice.
- AAX-Q5 Axis handle sizes: 60 px line, 8 px square (research's
  suggestion, not measured); the square follows the pointer across the
  plane through it square to the view. Provisional.
- AAX-Q2 No modifier keys on the axis handle drag. Provisional.
- LAY-50 (**Jason's correction, 2026-12-12, #1191**): the research said "each
  palette exists once". Wrong: choosing a panel from Layout > Windows/Palettes
  toggles a floating copy even when the panel is already docked or in a tab.
  One floating copy per panel at most (not a new one each time). Built for
  Toolbox, Items and Properties (side_copies.rs); the other palettes already
  worked this way. The Float entry on a panel's header still moves the panel.
  Specs (private repo) LAY-50 to be updated to match.

- **PF-05, Action Axis handle look (provisional).** A tester couldn't find the axis handle. Checked: with Automatic and a transform tool, the Center X / Y / Z rows type and drag, and the handle shows once Tool Properties' Handle is Single or Two (it starts at None, AAX-06). The handle is now easier to see: 2 px lines, 10 px squares with a dark rim (was 1.5 px and 8 px). For a Modo hands-on check: the handle's real size and colours, and whether Handle should start at Single.

## Scene building from scripts (MCP feature requests, 2026-12-13)

- select.item mode numbers: the name map types `mode` as an integer. Operandi
  takes set / add / remove / toggle as words and 0-3 in that order.
  Provisional until research confirms the reference's numbering.
- `operandi.scene.import` (scripts' import without a dialog) has no name in
  the map; Operandi's own name until one is found. Its added items become
  the item selection, as MCP `scene_import` always did.
- Mesh Stack op values as item channels (`op<id>.<name>`, meshop_channels.rs):
  the name form is Operandi's own and provisional. Research: what the
  reference calls a mesh operation's channels when a link or a key names
  them, and whether a driven op value shows as driven in the op's
  Properties.

### ACS3 Biped variants, muscle joints and eyelids

- **ACS3-2D-01 (provisional).** With an eyelid's closed point out of the fitted lid's pitch plane, set Eye Open to 0. Operandi projects the closed point into that plane. The reference's out-of-plane response is open.
- **ACS3-2D-02 (provisional).** With a muscle's endpoints coincident, or with reversed stretch limits, pose the rig. Operandi keeps the head's forward direction on coincidence, gives Maximum Stretch precedence, and retains a positive span for scale evaluation.

### ACS3 sample poses and actions (lane 3d, 2026-12-13)

- **ACSF-3D-01 (provisional).** Load ACS3's Bolo or Biped `Idle` pose onto our Biped. Channels for controllers ours lacks are skipped: chain Bend controllers (Neck, fingers), the arms' and legs' SpaceOffset and ElbowIK rotY, Base RootMotion (lane 3b), the Head space switcher, the Dog's ear third segment. Which of these should our rigs grow?
- **ACSF-3D-02 (provisional).** ACS3 keys a loaded pose at the current time; ours does the same through the existing pose path, and an action's curves keep the file's key times in seconds.

### ACSF-3B-Q01 Base root motion on imported rigs

The original Base property detects the `rootMotion` piece. Import currently detects its bind locator by the preset's standard `Base_RootMotion` name. A source rig with a renamed bind locator needs a piece-identity check. The rebuilt controller uses the source piece's pyramid shape at an Operandi reference-size ratio.

- **ACSF-3A-Q01 (provisional).** On a built Auto Rig, switch to Alternate.
  Operandi uses its existing local part spellings with ACS3's Alternate
  prefix and side tokens. Should internal or custom part names use any
  additional tokens?
- **ACSF-3A-Q02 (provisional).** Switch the palette on a rig with guides
  and controllers. The viewport glyph uses one swatch per item. The root
  guide uses the root swatch where available and other guides use the
  primary guide swatch. Legacy rigs use the existing theme colours until a
  scheme is chosen. Which guide roles should use secondary swatches?


### ACS3 Rig Clay (lane 3c)

- **ACSF-3C-Q01.** Starting with a built rig that has several visible controllers in one module, click its region. Which controller should it prefer for each preset and pose? Provisionally use the first visible controller in build order. A controller-specific region picks the named controller.
- **ACSF-3C-Q02.** On a rig mesh, rebuild from polygon selection sets. Which imported region naming schemes should be accepted? Provisionally match exact module IDs and controller roles and report overlaps.
- **ACSF-3C-Q03.** Run mirrored Auto Setup where both sides already have source assignments. Which side wins a disagreement? Provisionally preserve each source assignment and fill only unclaimed counterparts across mesh-local X or topology.
- **ACSF-3C-Q04.** Rename a rig module or replace its mesh topology after assigning a region. Which edits should transfer regions to new owners or faces? Provisionally retain known polygon survivors and resolve owners by role. Reassign regions whose role or polygon has been replaced.

### Polygon Reduction drag and UVs (poly-reduce-2026-11-05, Q-RD-04)

- **Q-RD-04a (provisional, Jason 2026-12-14).** Starting Polygon Reduction on an eligible selection initializes at once, so Number shows the current count instead of 0, and a left/right viewport drag or a Number-field scrub reduces from there (0.5 % of the count per pixel; up/down does nothing). Is the reference's Number really 0 until something is clicked, and what is its drag rate?
- **Q-RD-04b (provisional).** UVs and corner maps on the reduced polygons: each output corner copies a source corner of the same point; points whose corners differ (UV seams, hard normal edges) never move, and a collapse across an edge whose far point differs on its two sides is skipped. Does the reference let seams slide or blend UVs instead?

### Mini Properties for every tool (PF-03, video review 2026-12-14)

- **PF-03-Q01 (provisional).** Press Space with any tool on. Which rows does the reference's short view list per tool? Provisionally: the fields the tool's factory hauls (and its own left drag) drive, plus its mode pick and main values, listed per tool in `tools/mini_fields.rs`. Tools with no haul table row (Push, the align tools, the UV tools ...) use a hand-picked list that needs a hands-on check.

## Pie fill-out part A (PIE-xx, 2026-12-14, provisional)

- **PIE-Q1** Shading pie NW reads "Reflection" (the reference label);
  the style keeps its name Matcap everywhere else. Provisional.
- **PIE-A1** Shading (second, unbound) pie, slot NE "Wireframe": the
  spec doesn't say whether it is the Wireframe shading style or the
  wireframe overlay toggle. Built as the shading style (its other six
  slots are styles). Provisional.
- **PIE-A2** Viewports pie, SW "UV Editor": the spec wants a popover;
  Operandi has no UV editor popover yet, so the slot opens the UV Editor
  palette (its own window). Provisional.
- **PIE-A3** Layouts pie (PIE-10): Operandi keeps stars as a set, not an
  order, so starred layouts show in switcher order. With none starred it
  shows every layout. The current layout shows only when starred.
- **PIE-A4** Not-built slots (PIE-T6) run `operandi.pie.notBuilt
  what:{…}`: always greyed with "Not built yet: …"; swap the line for the
  real command once it exists. Used here for Viewports NE (Color) and
  Quick Launch E (Lists).
- **PIE-A5** The Items slot of Selection & Transforms has no icon yet
  (no Items-mode icon exists), so it shows its label only.

## Pie fill-out part B (PIE-xx, 2026-12-14, provisional)

- **PIE-B1** Ctrl+5 Mode (PIE-E1): built as the fallback the spec allows,
  a sub-pie of the five modes (Move N, Duplicate NE, Remove E, Split SE,
  Add Loop S), not an inline chooser. PIE-Q4 provisional: 5 modes.
- **PIE-B2** Ctrl+5 Backface: Operandi's Topology Pen has the setting
  stored but not built (its Tool Properties row is left out), so the
  slot is greyed "Not built yet", as is Slip UVs (PIE-Q3).
- **PIE-B3** Ctrl+5 Mode slot itself stays enabled with the pen off (a
  sub-pie slot); the modes inside are greyed until the pen is on.
- **PIE-B4** Ctrl+4 slots run the Topology tab's own lines, so they start
  their tools exactly as the tab does (TB-11; the Topology Pen turns
  snapping off while it is up, TP-04, unlike the spec's "snapping on").
- **PIE-B5** Brushes (PIE-15): every tip has a command already
  (`operandi.paint.tip` / `operandi.paint.sculptTip`); the pie runs
  `operandi.paint.activeTip`, which picks the sculpt or paint one as the
  toolbox does. Browse opens the Preset Browser (not filtered to brush
  presets yet).
- **PIE-B6** Animate pie (PIE-14): bound in the Animate layout only, not
  limited to the 3D view (the spec's fallback). Camera View is greyed
  "Not built yet". Key Animated Items runs Key Selected Items (keys every
  animated channel of the selected items, TK-23).
- **PIE-B7** Viewport Restore: UV and 3D Model switch the view under the
  pointer in place (`operandi.panel.kind`); Split Vertical is View > Split
  View; Split Horizontal, Preview, Preset Browser and Graph Editor in place
  are greyed "Not built yet". "3D Ani" (second pie) is a plain 3D view
  (PIE-Q7).
- **PIE-B8** Palettes / Tool Palettes: Channel Links, Channels, 3D View,
  Camera View, Sculpt & Paint Toolbar, Animate Toolbar, Display & Assembly
  Properties and Curves are greyed "Not built yet"; Graph Editor, Tool
  Properties and Snaps run their existing open/close commands.
- **PIE-B9** Windows pie diagonals (PIE-13 / PIE-Q6) not changed: it is
  Leo's run-time pie and the spec marks it low priority.

### Item Move handle after a drag (#697, 2026-12-14, provisional)

- **AC-Q697.** Item mode, Action Center Origin, Move tool: drag a cube, let go. Does the handle stay with the cube (tester report, #697) or go back to the origin? Built provisionally as the report says: a Move or Transform drag carries the handle, and the Action Center is placed again only when the tool starts. Rotate and Scale handles never moved, so they are unchanged.

### Weight Map Falloff on Mesh Stack ops (WMF, #1376, 2026-12-14)

- **WMF-Q1 (provisional, spec recommendation).** Invert on a Weight Map row is 1 − w, unclamped, applied before Strength.
- **WMF-Q3 (provisional).** The item's name follows the chosen map only while it still has the name it was given; a renamed map doesn't rename the falloff, and a falloff naming a renamed map weighs 0 (WMF-07).
- **WMF-Q6 (answered, Jason 2026-12-14).** Not offered on primitives, curve primitives or type ops, which weigh positions; adding one there by script is refused.
- **WMF-Q7 (answered, Jason 2026-12-14).** A falloff list that holds a Weight Map row isn't clamped to 0..1 as it blends; lists without one clamp as before (F-3).
- **Not built yet:** the Gradient curve (WMF-11), Polygon Bevel's Falloff Weight modes and zero-corner skip (WMF-20/21), Polygon Extrude (WMF-24) and Set Weight (WMF-25).

### Depth and normals for image generation (IG-Q01, 2026-12-14, provisional)

- **IG-Q01.** Normal Space (World, Camera, Image Generation) on the normal outputs and Normalize on Depth are Operandi's own, asked for by Leo to feed image generators; no spec covers them. Starting state: a scene with a Depth output (Remap and Normalize on) and a Shading Normal output in Image Generation space. Action: F9. Unclear: are red left, green up, blue toward the camera the right Image Generation colours, and should Normalize's background be black?

### Duplicate tool handles v2 (BEHAVIOR-HANDLES-v2, 2026-12-14, provisional)

- **DH-Q1 (CL-41).** Clone's arrows follow the action axis in the reference (Element tilted them). Built world-aligned for now, the spec's LIKELY reading for a world action axis; following the Action Axis is a follow-up.
- **DH-Q2 (RA-41, MR-61, CL-46, SC-05).** Kept as before or as the spec's provisional reading: Radial Array's End Angle grip stays; Mirror's Up cross still hinges Angle; Clone right-drag count stays (CL-22); Scatter's centre grip moves Center in the view plane.
- **Not built yet:** CL-45 / AR-45 rows (Independent Rotation, Angle Snap, Array Rotate; behaviour not probed), SC-06 per-copy tripods (optional), Curve Clone's right-drag Closed and middle-drag delete (CVC-03).

## Drag feel: vertical boost and slip tolerance (DF-xx, Jason 2026-12-14, approved departure)

One shared layer, `operandi_core::haul::Feel` (Jason: "fix the feel globally for any tools that use hauling", no per-tool fixes). Every viewport drag that turns pointer travel into numbers goes through it: hauls (FreeHaul, right/middle drags, `Tracker::update` takes a `Feel`), Channel Haul, a tool's drag off its handles, and the numeric drags (Spike, Bridge segments, Polygon Reduction). A test fails if one of those paths stops calling it.

- **DF-01** Up/down travel counts 1.75×. Preference: Tool Handles > Vertical Drag Boost.
- **DF-02** Two-value drags off the handles (Bevel, Edge Bevel, Edge/Vertex Extrude; both values move at once, DT-Q19) take their first clear direction (past `AXIS_LOCK_PX`) as the main one. The other direction is ignored while the pointer stays within 20° of it (at least 40 px near the press) and counts from the cone's edge after that, no jump. A fixed allowance alone (even 60 px) still let long sideways drags miter at the end. Preferences: Drag Slip Tolerance, Drag Slip Angle. Hauls already drive one direction only.
- **DF-03** Nothing moves until the direction is picked (the first 4 px); before, those pixels nudged Mitering for a moment.
- **DF-04** Left out on purpose: handle drags (the handle stays under the pointer), drags that move geometry with the pointer (Edge Extend, Vertex Tear, free Move), drawing shapes and tube points, the free Rotate drag (two rotation axes; ask Jason), and panel field scrubs (sideways only, their own Shift/Ctrl speeds).
- **DF-05** Defaults 1.75×, 40 px, 20° are Jason's picks after tuning with a temporary slider window (removed). Distances are egui points (logical), so screen scale doesn't change the feel.

### Tools remember their settings (tool-memory-2026-12-14, #1424, provisional)

- **TLM-04 action centre per tool.** AC-3 says Rotate's action centre doesn't change Move's. Operandi keeps one action centre for all tools (AC rules; its Last Selected default is already remembered across restarts), so only each tool's own options are per tool. Starting state: Rotate with Origin, then pick Move. Unclear: is the action centre really kept per toolbar entry, or is AC-3 a reading of the stored tool records?
- **TLM-04 toolbar preset rows.** A preset row (Soft Move, Scale Absolute, the Duplicate rows ...) starts from the row's values every time and its drop isn't kept as the tool's memory. Unclear: does each row keep its own last values?
- **TLM2-Q2 typing into a fresh primitive (provisional, 2026-12-15).** Spec tool-memory-2026-12-15 (TLM2-02) says picking shows and changes nothing. Operandi: a value typed into a picked Cube, Sphere or Cylinder before the first drag only changes the panel; Apply or a drag makes it (until now a typed value drew it at once at the remembered place). Unclear: does the reference's UI panel create it at once? (Scripted value changes didn't.)
- **TLM3 amounts vs counts (spec tool-memory-2026-12-16, supersedes TLM-01/02/06 and TLM2-01/04).** Primitives keep every value (TLM3-01). Every other live tool keeps its counts and options and starts its amounts at factory values (TLM3-02..05). The amounts are the ones each tool's own drag sets (`tool_memory::PARAMETER_AMOUNTS`, following the app's OWN_DRAGS list, plus transform deltas and Extrude's extent); counts, switches, choices, profiles and panel-only numbers (Smooth Shift's max angle, Vertex Merge's distance) are kept. Same for the tool preset keys in `tool_memory::TOOL_PRESET_AMOUNTS`. Smooth Shift and Thicken still keep their Offset (TLM3-Q5, provisional): their saved Tool States are built on retained values, so resetting it needs that spec revisited. Provisional: which drag-set values count as amounts for tools research didn't drive (Jitter, Quantize, Symmetry threshold, Smooth strength, Bend angle, Edge Bevel mitering). Command dialogs (Freeze, Subdivide, Remesh, UV) still keep their values. Jason chose 2026-12-16 "amounts reset, counts stay": D-1 (counts kept), D-2 (Move/Rotate keep Slip UVs; the reference resets it), D-3 (Extrude's extent resets; the reference shows it). Open: TLM3-Q1..Q4.
- (Superseded by TLM3 above.) **TLM-06 / TLM-Q1 amounts.** (TLM2-04 says the reference keeps the amount in the panel but never applies it on pick; Operandi still shows it at rest, which the spec allows.) Move, Rotate, Scale, Transform, Tweak, Push, Edge and Vertex Slide, Edge Weight and Edge Relax start each use with no amount. Polygon Extrude also starts each use with zero Extent (#1462). Every other tool (Bevel, Inset, Bend ...) keeps its amounts as AC-1 shows. Confirm the list.
- **Not built yet:** Lock (TLM-12, TLM-Q2), the shared Lock UVs / Update Morphs switches (TLM-05: Operandi has no such shared switches yet), falloff settings per falloff type beyond Linear and Radial, and sculpt brush values (TLM-Q3; the sculpt panel keeps its own settings file).

### Edge Bevel Square corners (EBQ-01..09, 2026-12-14, provisional)

- **EBQ-Q2.** Only Inset mode, Square, Round Level 0, Mitering Offset 0 was measured (Jason's cylinder with boxes, matched exactly). Sharp, Width mode, Mitering Offset above 0 and falloff weights use the same rule: where two or more strips meet, the old point stays and each strip's middle row ends the Inset (times the point's weight) along its edge. *Provisional.*

### Curve display and Edge picking (curve-display-1442, CDE-xx, #1442, provisional)

- **CDE-Q5 (CDE-13, Bezier edges).** The spec says a Bezier's edges run anchor to anchor and its handles are on no edge. Operandi's Bezier edges still join every stored point (anchor, handle, handle, anchor), and changing that would change the edge model under every edge tool. So for now the curve between two anchors picks and lights the middle span (out handle to next in handle), and the anchor–handle spans are not pickable or drawn in Edge mode. *Provisional.* Making real anchor-to-anchor edges is a follow-up for Jason to schedule.
- **CDE-Q1 / CDE-Q2 / CDE-Q3** as the spec states: picking uses the same pieces as the highlight; each B-Spline edge lights its own piece (the reference's glitch is not copied); a closed B-Spline has N edges over N equal parameter steps.
- **Not built yet:** CDE-16 (small hollow circle at a selected curve's first point in Polygon mode). CDE-20..25 (control lines only with a curve tool, and the tool starting on click) were not changed: clicking a curve in Polygon mode already opens its tool (Selecting a Curve Opens Its Tool); whether each tool draws exactly the lines CDE-21..23 list is not checked.

### Bug batch 2026-12-15-b (#1464 #1467 #1468 #1473 #1475 #1477, provisional)

- **BRI-Q1475 (bridge-lines-1475, BRL-01..10).** Edge-mode Bridge takes edges of lines (polyline elements): ends pair by nearness, open lines face by the first-picked line (BRL-03), Flip Polygons turns them (BRL-04), Reverse Direction does nothing on open lines (BRL-05), Remove Polygons deletes only lines whose every edge is selected (BRL-01/06), closed loops face away from the loops' middle (BRL-08/10). **Not built:** BRL-07 (curves are bridged along their control points, not resampled; sample count is BRL-Q1), BRL-09 (Reverse Direction on closed line loops). A line bridged to a polygon border keeps the border's facing (not measured).
- **Mouse-down rule (the maintainer, 2026-12-15).** A tool that acts on a click in the 3D view acts on mouse down; toolbar buttons still act on release. Built for Bridge and Spike: the press applies (when no result is live) and the drag reshapes it. A press on a live result still applies again on a still release, as before. Polygon Reduction keeps press-to-ready, release-to-keep. Bible wording waits for the maintainer.
- **SEL-Q1477 (Ring, several seeds).** Ring joins the ring of every selected edge, seeds first in pick order, as Edge Loop's several seeds do (2026-11-06); it no longer refuses edges in different strips.
- **CLP-Q1467 (items).** Item-mode Copy takes the selected items as an Assembly preset does (branches, materials, animation, world placement); Paste adds and selects them in any open scene, one undo step. Cut of items and the Paste Tool for items are not built.
- **#1468 / #1473 (list arrow keys).** With the pointer over a tree list (Items list, Shader Tree), plain Up/Down select the row above/below and Right/Left open/close or step in/out; the input map's arrow bindings and Item-mode pick walk stand aside there.

### Primitives with no mesh selected (primitive-no-mesh-2026-12-15, PNM-xx, provisional)

- **PNM-02..04.** With no mesh selected (nothing, or a camera, light or locator), a primitive builds in the last selected mesh (VP-04), also in Item mode. Operandi selects that mesh again; the reference keeps the other item selected (PNM-Q1, not built: the tools edit the selected item).
- **PNM-D1 (the maintainer, 2026-12-15, departure).** With no last mesh, the reference refuses ("No active mesh"). Operandi makes a new **Mesh** item as its own "New Mesh" step when the tool is picked, so the button never looks dead; the shape still draws only on the first drag or Apply. If the tool closes with nothing drawn and "New Mesh" is still the newest step, the mesh and its step go. A Unit shape added to the existing mesh (Plane, Teapot, Ctrl-click) makes the mesh in its own one step.

### Create Polygons and Curve To Bezier (meshops-full-pass-2026-12-16; measured spec meshops-weight-poly-bezier-2026-12-16)

- **Create Polygons (`pmodel.createPolygons`)** is not built: it makes polygons from Positions arrays fed in through the node graph (WPB-CP-01..04), and Operandi has no array input yet. Its catalogue rows Point Mode, Rotation, shape size and Deform Behavior don't exist.
- **Curve To Bezier (`curveToBezier`)** follows WPB-CB-01..07 (end handles per v1.1 CB-05). Open: **CB-Q2** the Tangent Normals input (not built); **CB-Q3** Bezier and B-Spline inputs (not measured; not counted by Curve Index or converted).

### Transform Effector handles (deformers-vs-meshops DVM-01..03, 2026-12-16, provisional)

- **Superseded by effector items (EFI, below).** The effector is now its own item, moved with the ordinary W/E/R tools, so the step's own handles (TEH-01) were removed; TEH-Q1 is answered by EFI and TEH-Q2 no longer applies.

- **TEH-01 (built).** With a Transform Effector step picked and no tool on, the view shows the effector's place (Center + Position). W, E and R (and the Move, Rotate and Scale buttons and menu entries) show Move, Rotate or Scale handles there instead of starting the tool on the mesh; dragging one edits Position, Rotation or Scale live, one undo step per drag. Space, Q or Esc put the handles away. Move arrows and rings follow the mesh's axes; Scale follows the effector's turn (its Scale is applied before its Rotation).
- **TEH-Q1 (not built).** In the reference the effector is its own item (DVM-01, DVM-14): listed in the Items list, keyable, moved with the ordinary item tools, and the step only names it. Operandi keeps the effector's placement on the step. Making it an item changes the Mesh Stack's selection rules (the stack follows the selected mesh) and saved scenes; it waits for the maintainer's call.
- **TEH-Q2.** Rotate Effector has no handles yet (its Angle and Axis don't map onto rings one to one).

## Bug batch 2026-12-15-d (#1502, #1505, #1506)

- **#1502 Delete with nothing selected:** in Vertex, Edge or Polygon mode
  Delete removes the whole active mesh (polygons, curves, loose points,
  hidden ones too), the shared "nothing selected = everything" rule. An
  empty mesh is refused.
- **#1505:** hidden points and edges no longer light up or pick (HID-03
  extended to Vertex and Edge mode picking).
- **DX-43-Q3 Topology with a selection** (provisional): Topology on keeps
  to the whole mesh; the addendum measured Topology off only.
- **DX-43-Q4 Weld onto a third polygon** (provisional): the reference
  welds a selected half's copy to on-plane points an unselected removed-side
  polygon also uses (case U, 21/12). Operandi's meshes can't put three
  polygons on one edge, so the copy keeps its own on-plane points there
  (24/12, as Merge off).
- **DX-43-Q1/Q2** (hidden or locked polygons in a selection; other axes and
  offsets) stay open as the addendum lists them.

### Weight map ops (meshops-full-pass-2026-12-16; measured spec meshops-weight-poly-bezier-2026-12-16)

GWO-Q1..Q6 were answered by measurement (WPB-GW/JW/RW/SW); the ops follow those rules. Still open (built as noted, nothing guessed beyond it):

- Answered by spec v1.1: Linear Gradient (part ring = 1 - part), border values (only 1.0 blocks), Flood Border on strips (+2 rings past the border), Jitter Min/Max (plain numbers), Remap Falloff Type Before/After.
- **GW-Q2b** Flood Border on 2D regions and border values above 1 (built: the strip rule; 1 or more blocks).
- **GW-Q3** Not measured, provisional: Grow with a falloff on points that already had a weight (the falloff scales the kept value); Shrink with a falloff, border map, Save Step Map or Linear Gradient (as Grow / Linear).
- **RW-Q1** Remap's Automatic Input with a Selection (built: the whole map's lowest/highest). **RW-Q3** Remap and Smooth with a blank or missing Map Name (built: no change, as Grow and Jitter measured). Not built: the Gradient curves of Grow and Remap (their default straight line is used), Target Map Types other than a weight map, Map Type containers.

## Effector items (EFI, MFP-05..08 / DVM-01..04, 2026-12-16, provisional)

- Built: Transform and Rotation Effector steps are driven by a plain
  Locator effector item (`ItemCommon::effector`, native v136) linked by the
  step's `effector` value; points move by the effector's change from its
  rest pose, read in the mesh's space. Old steps' Center/Position/
  Rotation/Scale (Angle/Axis) open as an effector item placed to match.
  Rotate Effector is labelled Rotation Effector (MFP-08). Bend, Twist,
  Magnet next; Lattice/Spline/Bezier control locators after (MFP-05).
- EFI-Q1: rest pose = the effector's local transform when made; only Set
  Rest Pose (`operandi.effector.setRest`) changes it. Operandi has no
  separate setup action, so moving it in Setup mode deforms too. An item
  without effector settings linked as an effector rests at its setup pose.
- EFI-Q2: Local YZ/XZ/XY Rotation all act as Local, applying only the
  effector's turn (MFP-07 names them; meaning not measured).
- EFI-Q3: the rest is read under the effector's parent as the parent is
  now, so moving a parent of both deforms nothing.
- EFI-Q4: adding a deformer to a mesh links a selected effector item that
  doesn't already drive that mesh (DVM-08 one effector, many meshes);
  otherwise a new one is made beside the mesh (same parent) and selected
  with the step picked (DVM-13). Picking a step row while an effector is
  selected goes back to the row's mesh; Select Effector goes the other way.
- EFI-Q5: Strength stays on the step (Operandi's own, not in MFP-06's
  influence rows). Interpolation (MFP-06) is not built yet.
- Bend, Twist, Magnet (step 2): Bend and Twist start at the effector's
  position with the Axis turned by it; its scale changes nothing (DVM-02).
  Old steps' Center becomes the effector's place. Magnet's Center/Offset
  become the effector's rest and move; Radius is called Range.
- EFI-Q6: Magnet's points follow the effector's whole change from rest
  (move, turn and scale, about the effector) scaled by the fade
  (1 - (d / Range)^2)^2 from the rest position; the reference only says
  "pulls points within a range towards the effector's movement".
  Repulsive, Shape (plane/sphere/cylinder), Axis and Solid Core (MFP
  catalogue) are not built yet.
- Lattice (step 3, MFP-05 / G2): a Lattice Effector item is the cage (the
  unit box around it at rest; its scale sizes the box) and each control
  point is a plain "Lattice Point" locator under it. Old steps' Min/Max
  become the effector's place and scale; their offsets place the points.
  Its old drag handles on the step are gone (the points are items).
- EFI-Q7: Divisions stay Operandi's own (control points per axis, 3 x 3 x 3
  default; the reference's Division X/Y/Z default 2/4/2 and made 3 x 5 x 3
  = 45 locators, so it likely counts cells). Changing them deletes the
  old points and makes new ones at rest. A deleted point acts as if at
  rest. A new Lattice Effector sits at the mesh's origin with a 1 m box,
  as the old default box, not fitted to the mesh.
- EFI-Q8 (provisional, Jason's 2026-12-16 test build): with an effector
  step picked in the Mesh Stack (which selects its mesh), W, E and R
  select the step's effector in Items mode and start Move, Rotate or
  Scale on it, instead of transforming the mesh item or refusing in a
  component mode ("The selected mesh is empty"). Select Effector also
  switches to Items mode. What the reference's transform keys do with a
  deformer row picked is not measured.

## Effectors, one pattern for every kind (EFX spec 2026-12-16, MOL)

- EFX-01..03 built for Transform, Rotation, Bend, Twist and Magnet: the
  effector item holds its kind, its own Enable and every shaping setting
  (native version 141); the operator's form is its Influence only (no
  effector picker, no Select Effector button: its Mesh Ops row selects it).
  Settings given to a step by name (older files, `meshop.set`) wait in
  its `effectorSettings` value and move onto the effector at open and
  after each edit. Settings are effector channels (`effector.angle`); a
  mesh's old `op<id>.angle` channel reads and writes the effector's, so
  older keys and links keep working.
- EFX-L1 (provisional): Lattice keeps Divisions and Strength on its
  operator (EFX-Q1 open; its control locators are remade from them).
- EFX-L2 (provisional): Strength (Operandi's own, no row in EFX-03) moves
  to the effector and shows there only while it isn't 100%.
- EFX-L3 (provisional): two steps that linked one effector with different
  settings (only possible on 2026-12-16 builds) open with the later
  step's.
- Not built: the operator's Interpolation (EFX-Q5 open) and Use World
  Transform (its effect isn't measured); Deformation Mode stays in the
  effector's own section rather than in its Transform section.
- MOL-01..06, MOL-10/11: the Mesh Ops list has the mesh row on top, ops
  one level in; an effector's operator reads "Bend (Full Mesh)" (the
  suffix dimmed, while Influence is Entire Mesh); opened, an Effector
  group row holds the effector's row (eye, selected when it is).
  Operators are no longer listed in the Items list (#162 is undone);
  the mesh keeps its gear. MOL-Q1..Q5 not built.

## Mesh op inputs (meshops full pass 2026-12-16, GAPS G4/G5, MFP-11/12)

- **G4.** Thicken and Primitive Slice have a Falloffs slot. Thicken weighs
  its shift as Smooth Shift does; Primitive Slice adds points, so its row
  says it isn't shaped yet, like the other slices (MSF-10).
- **G5.** Symmetrize (polygons, DX-43a region) and Hard Edge Convert
  (edges) gained a Selection input. Curve Sweep, Curve Fill, Curve Rebuild,
  Transform UV Map and Set Vertex Normals lost theirs and work on the whole
  mesh; a Selection link left in an older file is kept but unused, and the
  row says so (results of such files change).
- **MFP-Q6 Hard Edge Convert** (measured 2026-12-16): with no Selection
  (or one that isn't wired) every edge whose shading really splits turns
  hard; Remove Smoothing Groups clears every polygon. Still provisional:
  with a wired Selection only the chosen edges turn hard (not measured).
- **MFP-Q7 Geodesic Weight** (measured 2026-12-16, Jason chose Start
  Locators): no Selection. Start points are the mesh points nearest the
  linked Locators (the reference reads them through an array input);
  locator size does nothing; distance over the triangulated surface,
  nearest start wins; no locator or Triangulate Mesh off = no map. The
  reference's ~0.03 at a second start point isn't matched, and on the
  measured strip (starts at x 2 and x 8) the heat solver gives 0.67 at
  x 0 and 0.55 at x 10 where the reference gives 0.64 and 0.70.

## Mesh ops full pass, lane C-high (meshops-full-pass 2026-12-16, provisional)

- **MFP-Q8 Select Loop / Select Ring rows.** Built under the measured ids `loop.selop.item` and `ring.selop.item` (no settings beyond Enable / Invert / Blend; Override by default as measured). The catalogue gives no meaning, so they reuse the Loop and Ring commands' walks on the selection below and keep what was below: polygons → polygon loops; edges → edge loops / rings; points → the loops or rings of edges whose two points are picked, as points. Provisional: Ring on polygons passes the selection through unchanged (no measured meaning); a walk that can't start adds nothing instead of failing the op; meshes with lines or curves pass through. Which of these does the reference do?
- **MFP-Q9 Freeze op.** Built as `freeze.meshop.item` running the direct Freeze at the item's own subdivision settings; the kind checks (Subdivs, Catmull-Clark, Curves, Bezier, B-Spline, Spline Patch) pick what freezes. Provisional: **Polyline**, **Text** and **Curve Fill** are stored but greyed (Operandi's lines are straight already; its Text and Curve Fill ops already output polygons); `face` offers the two measured choices (Faces, Polylines); **Fixed Spans** defaults off and **Curve Refinement Angle** to 5° as measured (the direct dialog defaults Fixed Spans on); the unlabelled `drill` and `axis` values are not kept (an LXO or script that sets them is refused). Nothing to freeze passes the mesh on rather than erroring. What do `drill` and `axis` do, and does the reference freeze polylines into faces when Polyline is on?
- **MFP-Q10 Type Filter and the Selection Operators (not built).** CATALOGUE gives `typefilter.selop` only "passes on vertex/edge/polygon parts of a selection separately" and the three Selection Operators are "meaning not confirmed"; none has a setting beyond Enable / Invert / Blend (the operators' index/pos/normal rows have no labels). In Operandi every row already picks in its op's kind and **Convert From** changes kind per row, so there is no reading that would do anything a user could see. Needs Research: what a Type Filter row changes in a stack (a before/after on a mixed selection), and what the operators combine.

## Primitive step saved names (mesh-op gap lane 4, 2026-12-16)

- **PRIM-OP-Q05 Sphere Mode order** (answered, measured 2026-12-16): the
  reference saves 0 Globe, 1 Quad Ball, 2 Tessellated. The steps now do;
  version 1 values (1 and 2 swapped) are swapped on read.
- **PRIM-OP-Q06 Torus Radius X/Y/Z, Min/Max and Hole Size** (answered,
  measured 2026-12-16; not built yet): each overrides a Torus size only
  when Ring Radius, Cross Section or Height sits at its default. Open: with
  Cross Section changed, Hole seems to scale a fixed 0.25 instead of Radius.
- **PRIM-OP-Q07 Ellipsoid Ring Radius, Cross Section, Height** (answered,
  measured 2026-12-16; not built yet): Cross Section and Height replace the
  radii when away from their defaults; Ring Radius and Hole do nothing, so
  they stay out (no unbacked settings).
- **PRIM-OP-Q08 Handle Mode and Show Corner Handles on steps** (open): the
  tools build Handle Mode only on the Cube and no Show Corner at all, so
  the steps leave both out until the tools have them.
- **PRIM-OP-Q09 Min and Max on primitive steps** (answered, measured
  2026-12-16): nothing writes back between Min/Max and Position/Size. Per
  axis and side, a Min (Max) away from its default places that side;
  one at its default leaves the side at Position − Size (+ Size; half Size
  on the Cube). Built on Cube, Sphere, Cylinder, Cone, Capsule, Ellipsoid.

## Bug batch 2026-12-16-a

- **#1517 (provisional):** Set Mesh Data with polygons and Set Point Cloud
  replace the whole mesh, so they drop the item's locked and hidden sets
  (they numbered the old elements, like the UV maps and selection that
  already went). Points alone keep them. Alternative: refuse the script
  while anything is locked or hidden.
- **SKQ-1 (provisional, #1518):** Setup mode stays unsaved (SK-01), but a
  reopened scene starts in Setup when a character rig is in a Setup
  context. When Setup mode differs from that at save (turned on by hand,
  or a new rig before its first guide edit), the items are saved in the
  pose the scene will reopen in, so it reopens and saves the same.

## Colour picker swatches (#1513, CS-xx, 2026-12-16, provisional)

- **CSQ-1 (CS research Q-1):** the Windows dialog's 16 custom colours are
  kept for the session only, between openings, not across restarts.
- **CSQ-2 (Q-2):** on a Mac the system Colors panel floats and the field
  follows it live (as Use OS Color Picker already did); the picker steps
  aside while it is open.
- **CSQ-3 (Q-3):** a preset loads on double-click or right-click > Load;
  a single click does nothing.
- Our calls: Linux has no system dialog (the swatch's tooltip says so);
  Save Preset names the colour "Color N" with no dialog (rename from the
  strip); presets always load their exact (HDR) value, so there is no
  Load Presets as HDR option (CS-19). Not built yet: harmony Save as
  Presets (CS-16), folders and extra paths (CS-12, CS-22).
- **Approved departure (Jason 2026-12-16):** Use OS Color Picker is on by
  default (was off, PREF-Q17) on macOS and now Windows too, so a colour
  field opens the system picker. Files saved under the old default pick
  it up once. Operandi's picker stays for Linux, for colours above 1
  (the system pickers clip them), and with the preference off. Bible
  UIC-58 amended.
- **Backup picker redesign (Jason approved the mockup 2026-12-16):**
  Operandi's own picker gets a bigger wheel (200 pt) with the strip
  standing beside it, Old/New swatches (Old = the colour at opening,
  click restores), an eyedropper inside the window (window capture;
  studio-rendered eyedropper icon), HSV/RGB/Kelvin
  tabs with one number row plus Hex, Stops only on HDR fields (non-HDR
  fields pick with Stops 1), and a System Picker… button. Hue as Wheel
  and Axis moved to Options. CS-15 built: drag New onto the "+" slot to
  save, onto a user preset to replace its colour (onto a starter swatch:
  saves a new one, our call).

## Clone family settings and falloffs (meshops full pass MFP-12/12a, GAPS D, 2026-12-16)

- **MFP-12a (measured):** a falloff on a clone op is linked and saved but
  changes nothing. Clone, Radial Array, Radial Sweep, Curve/Pen Clone and
  Curve Extrude were not measured; treated the same (provisional).
- **MFP-Q9a Scale Pivot** (measured, research cf_scalepivot_all.json):
  Front = −Z, Back = +Z of the source's bounding box. Old saves read Center (how they were built); new
  steps start at Bottom (the reference's default).
- **MFP-Q9b Array Rotate** (measured, research cf_rot_mirror_all.json):
  Rotate Y/Z turn every copy alike about the Scale Pivot point, the source
  not at all. Rotate X (`angP`) not measured, not built.
- **MFP-Q9c Mirror** (measured): Three Points = the plane through
  Center, Left and Up as points; Free Rotation = normal Left × Up through
  Center, Angle ignored; Axis + Angle turns the plane (Axis X measured).
  Angle with Three Points not measured: ignored, as in Free Rotation.
- **MFP-Q9d not kept:** Source, Source Index and the curve-source rows
  (Curve Subdivision Tolerance, Offset X/Y, Reverse X/Y): nothing in
  Operandi backs them (no unbacked settings, 2026-12-12). Scale Pivot is
  only on the ops that scale copies (no greyed rows).
- **Path ops** (same list): Curve Clone and Pen Clone take Vertex Only
  and Scale Pivot (old saves read Bottom, how path copies were always
  held). Curve Index and Align to Normal now save as `index` and `orient`;
  old `curveIndex` and `alignNormal` still read.
- **MFP-Q9e Corner Scale, Sweep UVs, Angle** (measured, research
  path_penextrude_corner_*, path_penclone_corner_*, path_curveextrude_*,
  ce_rect_*): built. Sweep UVs with Angle measured as "most UVs drop",
  not a rule: Operandi writes none while Angle is set (Sweep UVs greyed),
  for Jason to confirm. Radial Sweep's rows still not kept.
- **Smoothing Angle "default differs"** on Curve Clone/Extrude: 0.087 rad
  is the list rounding 5° (0.0873); no change.
- **Curve Sweep's 21 rows** were not done in this lane.

## Bug batch 2026-12-16-b

- **SL-Q-1564 (provisional, #1564):** an Edge Slice point slides to 0% and
  100% of its edge (it used to stop one Snap step, or 0.1%, short). There it
  welds: the cut goes through the existing end point, with no new point.
  From the tester's description of the reference; not measured.

## Shift+click starts a new step (geometry creation tools, 2026-12-16)

Source: the reference's published mouse standards: for geometry creation tools, Shift+click resets the tool and starts a new application of it, hauling the new one (Polygon Bevel is its example). Jason asked for Extrude to match Bevel (2026-12-16). Built for Bevel, Twist Bevel, Extrude, Inset, Shift, Smart Inset, Edge Extrude, Vertex Bevel and Vertex Extrude (the MR-01 creation tools); the drag in the same press shapes the new step (`viewport/shift_new_step.rs`).
- **SSN-Q1 Edge Bevel / Edge Chamfer.** Not changed yet. Resetting Width to 0 means a lone Shift+click (no drag) would leave a zero-width strip, because our Edge Bevel still builds one at Width 0. Research: what does a Shift+click with no drag do with Edge Bevel and Edge Chamfer, and does the new step start at Width 0?
- **SSN-Q2 Which tools.** The page names no list; we used the middle-click repeat's measured set (MR-01). Research: confirm each by hand, especially Inset, Shift, Smart Inset and the Vertex tools.

## UV Unwrap panel (Greg's UV feedback, 2026-12-17)

Approved departures (Jason 2026-12-17: UV work may improve on the reference):
- **UVU-D1 Apply.** UVS-1 §1 shows the result as soon as the tool is live. Ours solves only on **Apply** (or an Iterations drag in a view), and the panel says when the settings changed since the last Apply. `Parameters::uv_unwrap_applied`.
- **UVU-D2 Method first, named by algorithm.** The Method row moves to the top and reads Conformal (LSCM), Angle Based (ABF++), and the new Minimum Stretch (SLIM, `mode:slim`, Iterations = solver steps).

## Straighten UV edges (2026-12-17)

Sources: Maxon's Cinema 4D help (UV Straighten and its settings: Auto Align, Keep Length, Equidistant Distribution) and Blender's manual (UV Align > Straighten: each UV moves to the closest point on the segment between the ends). Operandi calls where they say nothing (Jason 2026-12-17: UV work may improve on the reference):
- **STR-D1** Each UV-space chain is straightened on its own; loops and branches are skipped. Only the chain's UVs move, not the rest of the island.
- **STR-D2** Defaults: Auto Align on, Keep Length off, Equidistant off. An aligned line runs through the ends' midpoint, and a kept length is centred there.
- **STR-D3** The button is plain, with Shift for Keep Length and Alt for Auto Align off. Equidistant is on the command line only for now.
