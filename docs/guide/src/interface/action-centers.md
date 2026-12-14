<!-- help-ids: Action Center, operandi.falloff.setCurve, operandi.falloff.getCurve ; template: concept ; since: 0.1.0 -->
# Action Centers

An Action Center decides two things for **Move**, **Rotate**, **Scale** and **Transform**: where the handle sits (the center the tool turns and scales about) and which way its three arrows point (the axes your values are measured along). You choose one from the **Action Center** button in the row of modeling aids under the viewport.

The same choice also steers other tools that work about a center, such as **Flex** and **Smooth Shift**.

## Choose an Action Center

1. Click **Action Center** under the viewport.
2. Click a name in the list. The handle of the tool you are using moves and turns at once, and what you have already dragged is kept.

Each name is a pair: a center and a set of axes. Picking a name sets both.

You can also use a key: **Alt+A** (Option+A on a Mac) chooses **Automatic**, **Alt+W** chooses **Origin** (the origin) and **Alt+S** chooses **Selection**. The menu shows these keys next to the names, and you can change them in the Input Map.

| Name | Center | Axes |
| --- | --- | --- |
| **(none)** | Middle of the box around what the tool moves, until you press in the view. | World, or the work plane's (see below) |
| **Automatic** | Middle of the box around what the tool moves, until you press in the view. | World, or the work plane's (see below) |
| **Selection** | Middle of the box around the selection. | Follow the selection's shape |
| **Selection Border** | Middle of the selection's border (see below). | Follow the selection's shape |
| **Selection Center Auto Axis** | Middle of the box around the selection. | World, or the work plane's |
| **Element** | The polygon, edge or point you press. | From what you pressed |
| **Screen** | Where you press in the view. | Face the view |
| **Origin** | The world origin, or the work plane's center once you have fixed or aligned the work plane. | World, or the fixed work plane's |
| **Parent** | The parent item's position. | The parent item's |
| **Local** | Each connected piece about its own middle. | Each piece's own |
| **Pivot** | The item's own position. | The item's own, turned with the item |
| **Pivot Center Parent Axis** | The item's own position. | The parent item's |
| **Item World** | The item's own position. | World, always |
| **Item Local** | The item's own position. | Each piece's own (the item's own in **Items** mode) |
| **Item Parent** | The item's own position. | The parent item's |

With nothing selected, "what the tool moves" is the whole mesh.

The three **Item** names sit below the **Center** and **Axis** submenus. **Item Parent** is the same pair as **Pivot Center Parent Axis**, so both are ticked together.

### Read it from the button

The **Action Center** button names the center in use. When the axes are not the ones that center's own name comes with, it names them too: **Pivot** reads "Action Center: Pivot", and **Pivot Center Parent Axis** reads "Action Center: Pivot · Parent Axis". With **(none)** the button reads just "Action Center" and is not lit.

## Mix a center and an axis

The **Center** and **Axis** submenus change one half of an Action Center and keep the other. **Center** lists **Automatic**, **Selection**, **Selection Border**, **Element**, **Screen**, **Origin**, **Parent**, **Local** and **Pivot**, with **Part** at the foot (see below). **Axis** lists **Automatic**, **Selection**, **Element**, **Screen**, **Origin**, **Parent**, **Local** and **Pivot**. The tick in each list shows the half in use, and the top line of the menu always shows both.

### Automatic axes follow the work plane

**Automatic** axes, which **(none)**, **Automatic** and **Selection Center Auto Axis** use, are the World axes until you set the work plane to an upright plane. Open **Work Plane…** in the **Mode bar** and set **Plane** to **YZ** or **XY**: the handle turns to that plane, with its green Y arrow along the plane's normal, the way Y stands on the ground normally. On **YZ** the green arrow points along world X; on **XY** it points along world Z. Values you type are measured along those arrows. **Reset / Automatic** in the same settings, or **Plane** set to **XZ**, gives the World axes back.

**Origin** follows the work plane once you fix it or align it to a selection: its center is the work plane's center and its axes are the work plane's, tilted with it. With the automatic work plane, Origin is the world origin with the World axes. Align the work plane to a part (a tuft of hair on a head, say) and choose **Origin** to turn and scale about the base of that part, along its own directions.

In **Items** mode the same holds: with the work plane set to **YZ** or **XY**, **(none)** moves, turns and scales each item along the plane's axes instead of writing the values straight into the item's own channels.

**Element** in either list makes a press in the view pick: choose **Center > Element** and each press moves the center to what you pressed and keeps your axes; choose **Axis > Element** and each press takes its axes from what you pressed and keeps your center.

**Local** is the one that needs a word of explanation, because it works on each connected piece (each *cluster*) of your selection separately:

- **Local** center with another axis, for example **Local** and then **Axis > Origin**: each cluster still turns and scales about its own middle, but all of them use that one set of axes. Handy for scaling many separate panels flat along the world Y direction, each in place.
- Another center with **Local** axes, for example **Local** and then **Center > Origin**: everything turns and scales about that one center, with the axes of the cluster you selected last. When the selection was made in one go, with **Select All** or by a script, the last polygon, edge or point in its list counts as selected last, so the same selection always gives the same axes.

The handle always shows the center and axes your values are measured in. Under **Local** it sits on the cluster you selected last.

## Local

**Local** gives every cluster of your selection its own center and its own axes, so one drag or one typed value works on each of them in place.

A cluster on its own gets axes from its shape:

- **Flat** (a floor, a wall, a single polygon, a whole plane with nothing selected): the same axes **Selection** would give it (see **Selection and Selection Border** below). Blue goes straight across it, red along its longest direction, each pointing so that its biggest part is positive. A floor gets blue pointing up and red along its longer side, and the bottom of a box gets the same axes: blue still points up.
- **Not flat, and lined up with the item's axes** (a whole box of any proportions, a cylinder or a tube along X, Y or Z, a sphere, an open box, a cube turned about one axis, or a mesh with nothing selected): a fixed set of axes, red along the item's Z, green along the item's X and blue along the item's Y. Typing **Move** X 0.1, Y 0.2, Z 0.4 then moves it 0.2 along X, 0.4 along Y and 0.1 along Z.
- **Not flat, and turned inside the item** (a box rotated within its mesh, an L-shaped patch around a corner): red along its longest direction and blue through its thinnest, as **Selection** does.
- **A single point**: blue along its normal (the average of the polygons around it), green the item's Y laid square to blue (the item's Z when the normal points straight up or down), red square to both. On the corner of a box, **Move** X 0.1, Y 0.2, Z 0.4 moves the corner mostly outward along its normal.
- **Edges in a straight line**: the handle's nearest axis is turned onto the line.

With several clusters, the first one (the one holding the lowest-numbered polygon) is the reference, and every other cluster's axes are carried over from it by the turn that takes the first cluster's shape onto its own. In practice:

- **Move** and **Scale** go along each cluster's own axes when the first cluster is flat or turned. When the first cluster has the fixed axes, a turned cluster's red follows the item's Z and its green and blue turn with the cluster.
- **Rotate** turns the first cluster about the World axes, and every other cluster about the World axes carried into it by that same turn. Two walls of a box facing each other have the same shape, so both turn about the World axes the same way and the box shears instead of folding into a wedge.

Moving along blue pushes a flat cluster in or out through its own surface. Scaling along blue flattens or thickens it.

## Selection and Selection Border

Both give the handle axes that follow the shape of what you selected, so the arrows line up with your model instead of with the world:

- **X** (red) points along the direction the selection is longest in.
- **Z** (blue) points through the direction it is thinnest in. For a flat patch of polygons that is straight across the surface.
- **Y** (green) is the direction left over, square to the other two.

Red and blue each point the way their biggest part is positive. A floor patch gets blue pointing up whether it faces up or down, and a patch facing −X gets blue toward +X, the same as one facing +X. The axes are measured in the item's own space, so on a turned item they turn with it and a typed value moves the same way it would before the turn.

A few examples: a flat patch gets Z across it and X along its longer side. A long strip gets X along the strip. A band of polygons around an arm or a pipe gets X along the arm when the band is longer than the arm is thick.

When two directions are equally long (a square patch, a round ring), the tie is broken toward the world X axis, so the handle does not spin to a random angle. A shape with no longer or shorter direction at all, such as a cube, a single point or nothing to measure, gets the World axes.

The two differ only in where the handle sits:

- **Selection** puts it in the middle of the box around the selection. The box is measured in world space, so on a turned item it is the box you see, not one turned with the item. **Selection Center Auto Axis** uses the same center.
- **Selection Border** puts it in the middle of the border: the edges where your selected polygons meet polygons you did not select. Open edges at the rim of a mesh do not count. If the selection touches the rest of the mesh in two places, like a band around an arm, the handle sits halfway between the two. This is the center to use for bending a limb at a joint or turning a panel about its hinge.

**Selection Border** needs selected polygons with unselected neighbors. With edges or points selected, or when you select a whole mesh, it works like **Selection**.

### Rotating under Selection, Selection Border and Local

**Rotate** under **Selection**, **Selection Border** and **Local** turns about the World axes through the handle's center, not about the selection's own axes. **Rotate** Y 30 always turns about the world's up direction, however the selection is shaped or the item is turned, and the **Rotate** handle shows the World axes to match. **Move** and **Scale** still go along the selection's axes. **Transform** turns the same way while it moves and scales along the selection's axes.

Under **Selection** and **Selection Border** several separate pieces share one center and one set of axes. Under **Local** with several clusters, each turns about its own center, about the World axes carried into it from the first cluster (see **Local** above).

Both work on any selection, whatever its shape.

## With Symmetry on

When **Symmetry** is on and your selection has a mirrored half, the **+** side is in charge:

- The handle sits on the **+** side, and for **Selection** and **Selection Border** its center and its axes come from the selected points on that side only. The mirrored half does not pull the arrows off line.
- The **+** side moves, turns and scales exactly as you drag or type.
- The other side does the mirror image: a move toward the mirror plane becomes a move toward it from the other side, and a turn goes the other way round.

If nothing on the **+** side is selected, the handle goes to the other side and **Selection** and **Selection Border** use the World axes.

A selected polygon that lies across the mirror plane counts whole for the **Selection** and **Selection Border** axes: all its corners are measured, the ones on the other side too. The same goes for a selected edge that crosses the plane. The center still comes from the points on the **+** side.

With the **Automatic** (or no) Action Center, the center also counts the selected points that lie on the mirror plane itself, so a patch that touches the plane scales and turns about the middle of its whole **+** side box. That holds when the selection reaches across the plane too: select a row of polygons from x = -0.5 to x = 1 and the center sits at x = 0.5, the selected points on the other side use its mirror image at x = -0.5, the points on the plane stay on it, and unselected points stay where they are even when their mirror twin moves.

**Origin**, **Parent** and **Pivot** keep their fixed centers when Symmetry is on.

### Local with Symmetry

Under **Local** each cluster keeps its own center, and a cluster on the other side of the mirror plane moves as the mirror image of its twin. Select a patch on each arm of a figure, choose **Local** and move along blue or red: both patches move the same distance on their own arm, as mirror images.

When the cluster you selected last is on the other side, the handle sits on it and shows the mirror image of its twin's axes. Each arrow points the way its value moves the cluster under the handle, and a ring turns that cluster the way you drag. Its twin on the **+** side does the mirror image, and typed values still read as they apply to the **+** side.

### Read a Linear falloff in the viewport

The width of the Linear falloff outline shows its strength between
**Start** and **End**. The outline faces the view and takes its width from
the falloff's length in the scene, with a minimum width for readability.
Changing **Shape** updates the outline to match
the ramp, including **Ease-In**, **Ease-Out** and **Custom**.

### Draw a custom falloff curve

In **Tool Properties**, choose **Curve** in a falloff's **Shape** menu. The
graph starts as a straight line, with full weight on the left and zero on the
right. The horizontal axis is position along the falloff and the vertical axis
is weight.

- Click the line to add a key. A curve can have up to eight keys.
- Drag a key to change its position and weight. The first and last keys stay
  at the ends, but you can drag them up or down.
- Right-click an inside key to remove it. Undo reverses an add, a removal, or a
  whole drag.

Weights stay between 0 and 1, and the smooth curve stays between the weights
of neighbouring keys. A Radial or Cylinder falloff still ends at its outer
boundary. An open transform updates while you drag, and the active Curve
falloff saves with the scene.

To set the first active layer from a script or the command field, run
`operandi.falloff.setCurve keys:{[[0,1],[0.5,0.8],[1,0]]}`. Use `layer:1` for
the first added layer. `operandi.falloff.getCurve` reads the keys. To edit or
read a Mesh Stack falloff instead, add `falloff:<item ID>`.

### A falloff with Symmetry

A falloff fades the two sides as mirror images of each other. Operandi reads the falloff on the **+** side of the mirror plane: a point on the other side takes the strength found at its mirror position. So set the falloff up over the **+** side of your model, even when you drag from the other side.

A **Vertex Map** falloff does the same with painted weights: a point on the other side takes the weight of the point that mirrors it. A point with no mirror partner uses its own weight.

Falloffs that come from the selection itself, such as **Selection** and **Soft Selection**, are not mirrored. Each point keeps the strength its own selection gives it.

The handle's center is never faded by a falloff. Points are blended toward where the full move, turn or scale about that center would put them.

## In Items mode

With whole items selected (**Items** mode), **Move**, **Rotate**, **Scale** and **Transform** use the same Action Centers. An item has no points to measure, so its *pivot* stands in for it: the point the item turns and scales about, which is normally its position.

| Action Center | Center | Axes |
| --- | --- | --- |
| **Origin** | The world origin, or the fixed work plane's center. | World, or the fixed work plane's |
| **Parent** | The pivot of the item's parent. The world origin for an item with no parent. | The parent's |
| **Pivot Center Parent Axis** | The item's own pivot. | The parent's |
| **Selection**, **Selection Border**, **Local**, **Pivot** | The item's own pivot. | The item's own |
| **Automatic**, **Selection Center Auto Axis** | The item's own pivot. | World |
| **Element** | The polygon, edge or point you press. | The item's own |
| **Screen** | The pivot of the item you selected last, until you press in the view. | Face the view |

When the center is not the item's own pivot, the item goes round it. Choose **Origin** and drag a **Rotate** ring: every selected item swings around the world origin (or the fixed work plane's center) and turns by the same angle as it goes. Choose **Pivot** and the same drag turns each item where it stands.

The center is placed when you start the tool. A **Move** or **Transform** drag carries the handle along with the items, so with **Origin** the handle leaves the origin with your first drag and the next drag carries on from where it is. Drop the tool and start it again to put the handle back on the Action Center.

With several items selected, each one uses its own center and its own axes. Under **Parent**, two items with different parents each go round their own parent. Under **Local** or **Pivot**, each turns about itself along its own axes, however it has been rotated. The one handle sits on the item you selected last and shows that item's center and axes.

A press in the view works as it does on a mesh. Under **(none)** and **Automatic** it places the center, and the placed center is one center for every selected item, so they all go round it together. Under **Automatic** a drag only moves the center, as on a mesh. Under **Element** it picks the polygon, edge or point under the pointer.

**Symmetry** has no effect in **Items** mode. Locked items stay put, and so does an item whose parent is selected too: it follows its parent and is not moved twice.

### (none) in Items mode

With **(none)**, the values you drag or type go straight into the item's own **Position**, **Rotation** and **Scale**: **Rotate** adds to the three rotation angles and **Scale** multiplies the item's own scale. With one item selected, **Move** adds to its position, so a child item moves along its parent's directions, and its handle's arrows point that way too. Dragging a **Move** or **Transform** arrow keeps the item under the pointer even when its parent is scaled. Under a parent scaled ×2, a 1 m drag adds 0.5 to **Position**. A value you type is added to **Position** as entered. If the parent's hierarchy combines turns and uneven scaling so its directions lean, the arrows follow those directions. A plane circle moves along the two arrows it sits between. Several selected items each turn and scale about their own pivot and move together.

Under **(none)** the three **Rotate** rings (and the rings of **Transform**) are the item's own rotation rings, one for each rotation angle: each ring is drawn around the axis that angle turns the item about right now, so the item always turns the way you drag the ring. They follow the item's **Rotation Order**. The ring of the angle applied last stays on the parent's axis (a world axis for an item with no parent), the ring of the angle applied first follows the item's own axis, and the one in between is carried round by the last. On a rotated item the rings are therefore not at right angles to each other, and when the middle angle reaches 90° two of them line up. With several items selected the rings are those of the item you selected last, and every selected item takes the same angle. The **Scale** handles and **Move** arrows do not tilt with the item; they stay on its parent's directions.

### When a scale leans an item

Scale an item by different amounts along axes that are turned away from its own, and the item leans: a box becomes a slanted box. That is the shape its polygons would take if you scaled them the same way, and the item lands exactly there. Choose **Origin**, turn a cube 45° and scale it along X to see it.

The lean is stored with the item, next to its position, rotation and scale, and shows in the three **Shear** rows of **Item Transform**. **Shear XY** is how far the item's Y axis leans toward its X for each unit along Y (0.5 is half a metre sideways per metre up); **XZ** leans Z toward X, and **YZ** leans Z toward Y. You can type the values too. Children follow the lean, it is saved with the scene, and undo takes it away again. A turn can lean an item too, when its parent has been scaled unevenly.

To stretch an item along its own axes instead, use an Action Center with the item's own axes (**Local**, **Pivot** or **Selection**). A scale by the same amount on all three axes never leans anything.

To take a lean out, choose **Shear** from **Reset** in **Item Transform**, or bake it into the mesh with **Shear** from **Freeze** (see [Reset and Freeze transforms](../modeling/reset-freeze-transforms.md)). The Shear rows key and animate like position, rotation and scale; a script knows them as the channels `shearXY`, `shearXZ` and `shearYZ`.

## Press in the view to move the center

With **Move**, **Rotate**, **Scale** or **Transform** on, a press in the view that is not on the tool's handle does one of three things, depending on the Action Center. Except under **Automatic**, the same press then drags the tool, so you can press and drag in one go. A press on a handle always works the handle.

| Action Center | What a press does |
| --- | --- |
| **Automatic** | Puts the center where you pressed. Keep the button down and drag to move the handle further; nothing else moves. |
| **(none)** | Puts the center where you pressed. Every press moves it again. |
| **Screen** | Puts the center where you pressed and turns the axes to face the view. |
| **Element** | Picks the polygon, edge or point under the pointer. |
| All the others | Nothing: the center stays where its rule puts it. |

What you did before the press is kept.

### (none) and Automatic

The press lands on the view's work plane, the plane its grid is drawn on: usually the ground in a **Perspective** view, and the facing plane in **Front**, **Top** and **Right**. The center takes its two coordinates in that plane from where you pressed. Where the third comes from depends on the view:

- In a **Perspective** view the center keeps its own height above the plane. So over the ground the handle slides under your pointer without rising or sinking.
- In **Front**, **Top**, **Right** and the other views without perspective, the center goes to the depth of your selection: the middle of the box around what the tool moves. You cannot see depth in these views, so the center stays with the thing you are working on. If you snapped it onto something nearer or farther away, the next press brings it back to the selection's depth.

The center lands on the nearest 5 mm in each direction, so its position is a round number you can read and type again.

With **Snapping** on, the center snaps to what is under the pointer: a point, an edge, a polygon or the grid, whichever your snapping settings allow. A snap wins over the 5 mm step: the center sits exactly on what it snapped to. It can snap to the selection itself, so you can put a pivot on a corner of the piece you are about to turn.

Under **Automatic** in a **Perspective** view, the press also sets the handle's *main axis*: the one of its three axes that points most along your line of sight. Look down at the model and it is Y; look along the ground from the front and it is Z. The status bar names it, for example "Center placed; main axis Z". The handle's arrows keep their directions, and values you type mean what they did before. **(none)** has no main axis, and a press in a view without perspective leaves it as it was.

Under **Automatic** a drag beside the handle moves only the handle: it follows the pointer in 5 mm steps and, with **Snapping** on, jumps onto the points, edges and polygons it passes over, so you can push it onto a corner and let go there. Your model stays where it is. Then drag the handle itself to move, turn or scale about that spot. Under **(none)** the same drag works the tool from the new center straight away.

### Slide the handle along an axis

Under **Automatic** and **(none)**, **Move**, **Rotate**, **Scale** and **Transform** draw a small cyan cross on the white square in the middle of the handle, one short arm along each of the handle's axes. Drag an arm to slide the handle itself along that axis: your model stays where it is, and the arm lights up while you drag. With **Snapping** on, the handle stops level with the point, edge or polygon under the pointer, so you can line it up with a corner without leaving the axis. Then drag the handle's arrows, rings or square to work the tool about the new spot.

The white square in the middle still does what it always did, and so do the rest of each arrow and its tip. Like a center you place with a press, it lasts until you drop or switch the tool or change the selection.

### Turn the axes with the axis handle

Set **Handle** in the **Action Axis Auto** section to show it. It sits on the tool's handle, a thin light-blue line with a small cyan square at the end; the square lights up when the pointer is over it.

- **Single Handle:** one line, pointing the opposite way to the main axis. Drag its square anywhere: the axes turn freely so the main axis points from the square through the center, and the other two follow.
- **Two Handles:** two lines, along the two axes square to the main axis. Drag either square to spin the axes around the main axis only.

Turning never snaps to steps. **Move**, **Rotate**, **Scale** and **Transform** then work along the turned axes: the arrows, rings and the values you type all use them. Click an **Axis** button to square them up again.

### Type the center

Under **Automatic**, **Tool Properties** for **Move**, **Rotate**, **Scale** and **Transform** has an **Auto Action Center** section with **Center X**, **Y** and **Z**: where the handle sits, in scene units. Type a value and the handle jumps there; your model stays where it is, and the tool then works about the new spot. A press in the view updates the three numbers too. These are the center's own position, not the tool's offset rows. **(none)** and the other Action Centers have no such rows.

Moving the center this way is not a step on its own: **Undo** takes back your last edit to the model, not where you put the center.

### Choose and turn Automatic's axes

Under **Automatic** (and **Selection Center Auto Axis**) **Tool Properties** also has an **Action Axis Auto** section:

- **Axis X / Y / Z** chooses the main axis, X to start with. Clicking one also puts the axes back square to the world (or to an upright work plane).
- **Handle** shows a handle in the view that turns the axes: **None** (no handle, the default), **Single Handle** or **Two Handles**. See "Turn the axes with the axis handle" below.

Once you turn the axes with the handle, none of the X / Y / Z buttons stays lit. The turned axes, and the Handle setting, stay while you drop the tool and pick it again, and when you switch between **Automatic** and **Selection Center Auto Axis**; choosing any other Action Center puts them back to the world axes with no handle. Like moving the center, turning the axes is not an undo step.

### Screen

**Screen** is in force as soon as you choose it: the center starts in the middle of the box around what the tool moves, and the axes face the view as it is at that moment (X to the right, Y up, Z toward you). Each press places the center the same way **(none)** does, with the same rule for depth, but it never snaps and is not moved onto the 5 mm step: it stays exactly where you pressed. The press takes the view's axes again. Turning the view afterward does not turn the axes.

### Right-click placement

With **Move**, **Rotate**, **Scale** or **Transform** on, a right press in the view places the center instead of opening the context menu, and does nothing else: your model, your selection and the Action Center stay as they are, and the tool does not drag.

- Under **Automatic**, **(none)** and **Screen** the center goes where you pressed, the same way a left press puts it there: the same depth, the same 5 mm step, and under **Automatic** the same main axis. With **Snapping** on it snaps at the press (**Screen** never snaps).
- Under **Element** the right press picks the polygon, edge or point under the pointer.
- Under every other Action Center a right press does nothing.

Dragging with the right button held does not move the center: it stays where you pressed. Then drag the handle with the left button to work the tool about that spot. Like a left-press placement, it lasts until you drop or switch the tool or change the selection.

With a **Linear** falloff on, the right drag shapes the falloff instead: where you press is its end and where you let go is its start (under **Automatic** the center also goes to the press). With a **Radial** falloff, the falloff is centered on the center, and how far you drag across and up the view sets its size along those directions; a plain right-click makes it 0. With **Symmetry** on, the falloff is set on the + side.

**Shift**+right press keeps its own meaning and places nothing. **Alt**+right press, and any right-button view navigation your input preset uses, stay navigation. **Ctrl** (**Cmd** on a Mac) makes no difference.

## Element

**Element** puts the handle on a polygon, an edge or a point of your model and lines it up with it.

1. Choose **Element** from the **Action Center** menu.
2. Turn on **Move**, **Rotate**, **Scale** or **Transform**.
3. Press a polygon, an edge or a point. The handle jumps to it: a polygon's middle, an edge's midpoint, or the point.
4. Press another one to move the handle there. You can do this as often as you like.

It works in every selection mode, on any mesh you can see, and on parts that are not selected. Your selection does not change. A press on empty space leaves the handle where it is.

The axes come from what you picked:

- **X** (red) runs exactly along an edge you picked. For a polygon or a point it is the world X direction, laid flat against the surface.
- **Z** (blue) points along the normal. An edge or a point uses the normals of the polygons that touch it. For an edge, Z is made square to the edge.
- **Y** (green) is the direction left over.

Until you pick something, the handle is at the world origin with the World axes. A point or an edge with no polygons has no normal, so it gets the World axes too.

## Part

**Part** turns and scales every part of what the tool moves about a spot on that part's own bounding box. Choose the spot and what counts as a part in **Center > Part**:

| Box position | The spot |
| --- | --- |
| **Center** | The middle of the part's box. |
| **Bottom**, **Top** | The middle of the box's lowest or highest side (world Y). |
| **Back**, **Front** | The middle of the box's back or front side (world Z). |
| **Left**, **Right** | The middle of the box's left or right side (world X). |

| Source | A part is |
| --- | --- |
| **Selection Island** | Each connected piece of the selection; with nothing selected, each connected piece of the mesh. |
| **Part Tag** | Every polygon with the same part tag, even when they don't touch. Untagged polygons make one part. |
| **All Selected** | Everything the tool moves, in one box. |

The box is measured in world space, so **Bottom** is always the lowest point, even on a turned item. The axes are the ones the menu's **Axis** submenu sets (World to start with). The handle sits on the part you selected last.

To scale a row of crates taller without lifting any of them off the floor: select them, choose **Center > Part > Bottom**, and drag **Scale** up.

## Pivot

**Pivot** uses the item's own position and the item's own axes. If the item has been rotated, the arrows are rotated with it, so **Move** X slides the selection along the item's own X direction.

In **Items** mode, with several items selected, each item uses its own position and its own axes.

## Related

- [Interface](window.md)
- [Tool Properties](../panels/tool-properties.md)
- [Flex](../deform/flex.md)
