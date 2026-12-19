//! Item commands and the Mesh Stack (one section of `COMMANDS`, in table order).
use super::*;

pub(super) const COMMANDS: &[Entry] = &[
    // ---------------------------------------------------------- items
    script("item.create", Items, "Adds one item after the selected item, or under parent.")
        .headless(
            "Add an item from the Items list's Add menu (camera, a light, a mesh...), alone selected. Without parent it goes after the selected item, as the Add menu places it; scripts that build a scene give parent.",
            &[
            jreq(
                "type",
                "string",
                "Item type key; see the `types` list in command_help item.create.",
            ),
            jopt(
                "parent",
                "string",
                "An item id: the new item becomes its last child (local transform at the parent's origin). \"root\": at the end of the scene root. Left out: after the selected item, as the Add menu does (the MCP bridge's command_run uses root then).",
            ),
        ],
        )
        .args(&[arg("type", ITEM_TYPES, N)])
        .undo()
        .example("item.create mesh"),
    crate::commands::kit_plan_command::ENTRY,
    script("item.pattern", Items, "Selects, unselects or hides items whose names match a pattern.")
        .operandi()
        .headless(
            "Select, unselect or hide the items whose names match a pattern (Items list header).",
            &[
            jreq("action", "string", "\"select\", \"unselect\" or \"hide\"."),
            jopt(
                "pattern",
                "string",
                "Name pattern with * and ? wildcards; default \"*\".",
            ),
            jopt(
                "limit_to_children",
                "boolean",
                "Only descendants of the selected items; default false.",
            ),
        ],
        )
        .args(&[
            arg("action", ArgType::Choice(&["select", "unselect", "hide"]), N),
            opt("pattern", TEXT, N, Some("*")),
        ])
        .undo()
        .example("item.pattern select"),
    script("item.editorColor", Items, "Sets the selected items' Editor Color; bare reports it.")
        .operandi()
        .args(&[opt("color", TEXT, N, None)])
        .undo()
        .query(),
    script("operandi.groups.borders", Selection, "Selects the edges between a mesh's polygon groups (tag: the item tag that holds them, as a CAD bridge writes it; item: default the active item): the CAD borders.")
        .on_editor(
            "Select the edges between the polygon groups kept in an item tag (polygon_groups.rs).",
            &[
            jreq("tag", "string", "The item tag holding the groups (for example PLFG)."),
            jopt("item", "integer", "The mesh item (default the active item)."),
            jopt("angle", "number", "Degrees: only borders where the groups meet at more than this, their edges' bends averaged by length (default 0: every border)."),
        ],
            crate::polygon_groups::run,
        )
        .undo()
        .operandi()
        .example("operandi.groups.borders tag:PLFG"),
    script("operandi.groups.parts", Selection, "Gives each polygon group of a mesh its own Part tag (prefix: default \"Face \"; tag: the item tag that holds the groups).")
        .on_editor(
            "Set every polygon's Part tag to its group (prefix + group number), one undo step.",
            &[
            jreq("tag", "string", "The item tag holding the groups."),
            jopt("item", "integer", "The mesh item (default the active item)."),
            jopt("prefix", "string", "Part name before the group number (default \"Face \")."),
        ],
            crate::polygon_groups::run,
        )
        .undo()
        .operandi()
        .example("operandi.groups.parts tag:PLFG"),
    script("operandi.groups.select", Selection, "Grows the polygon selection to the whole polygon groups it touches (tag: the item tag that holds them; fillets:true also the fillets next to them): Select CAD Faces.")
        .on_editor(
            "Select every polygon of the groups the selected polygons belong to; fillets:true adds the fillets next to them (a bent group between two or more others, angle: degrees of bend at least, default 5; ratio: its area at most this share of its largest neighbour's, default 0.06), again until none is left.",
            &[
            jreq("tag", "string", "The item tag holding the groups."),
            jopt("item", "integer", "The mesh item (default the active item)."),
            jopt("fillets", "boolean", "Add the fillets next to the faces."),
            jopt("angle", "number", "With fillets: the least bend, degrees (default 5)."),
            jopt("ratio", "number", "With fillets: the largest area share of a neighbour (default 0.06)."),
        ],
            crate::polygon_groups::run,
        )
        .undo()
        .operandi()
        .example("operandi.groups.select tag:PLFG"),
    script("operandi.groups.sets", Selection, "Makes a polygon selection set of each polygon group of a mesh (prefix: default \"Face \"), replacing earlier ones with the prefix.")
        .on_editor(
            "Make one polygon selection set per group (prefix + group number), one undo step; at most 1024 sets.",
            &[
            jreq("tag", "string", "The item tag holding the groups."),
            jopt("item", "integer", "The mesh item (default the active item)."),
            jopt("prefix", "string", "Set name before the group number (default \"Face \")."),
        ],
            crate::polygon_groups::run,
        )
        .undo()
        .operandi()
        .example("operandi.groups.sets tag:PLFG"),
    script("operandi.item.gpuUnload", Items, "Unloads a mesh from the modeling viewport’s graphics memory (state:true) or loads it again (state:false). The mesh still renders.")
        .args(&[arg("item", INT, N), arg("state", BOOL, N)])
        .example("operandi.item.gpuUnload item:1 state:true")
        .operandi()
        .ui(),
    script("operandi.item.list", Items, "Reads every item (id, name, kind, parent, visible, selected, tags) as JSON (UIC-163); tag: (and value:) keep only the items with that tag.")
        .on_editor(
            "Read the items as JSON: id, name, kind (mesh, groupLocator, locator, camera, light, backdrop, environment, kit), parent, visible, tags {type: value} and groups (the item groups it is in, by name), in Items-list order. tag keeps the items that have a tag of that type; value also its value.",
            &[
            jopt("tag", "string", "Only items with a tag of this type."),
            jopt("value", "string", "With tag: only items whose tag has this value."),
        ],
            crate::item_query::run,
        )
        .query()
        .quiet()
        .operandi()
        .example("operandi.item.list tag:PLID"),
    script("operandi.scene.snapshot", Items, "Reads the evaluated scene for a bridge to an outside renderer as JSON: render size, render camera, shown meshes with world matrix and revision, materials by tag, environment, lights, Replicators as scatters, Render Outputs; geometry: adds points, polygons, tags, UVs and normals.")
        .on_editor(
            "Read the evaluated scene as JSON (kit API 2, docs/KITS.md): time {current, fps, start, end} (seconds), render {width, height, samples}, camera {world rows, fov (horizontal degrees), projection, lens_shift, focus_distance, dof, aperture_radius}, materials {tag: values, image files and OSL texture shaders (albedo_osl, roughness_osl, metallic_osl, specular_osl, opacity_osl, bump_osl) for inputs that change across a surface}, environment {image, intensity} or {kind, zenith, sky, ground, nadir, horizon, sky_exponent, ground_exponent, sun, sun_light, haze, disc_size, disc_color, disc_in_scatter, sky_gamma, clamp_sky_brightness, ground_albedo, intensity, visible_to_camera} or null, lights [{id, name, kind, world, intensity, color, shadows, sizes and angles}], scatters [{id, replicator, source, count, revision, matrices}], outputs [{id, name, effect, max_depth, occlusion_range, cryptomatte, filename, format}], meshes [{id, name, parent, visible, world, revision, instance_of, render {camera, shadows, reflection, refraction}}]. It reads the scene renders read (mesh stacks, animation at the current time). geometry adds points, polygons, tags, uvs and normals (per polygon corner) for those meshes. matrices: none (or scatter ids) leaves the copies' rows out of the other scatters, so a bridge that polls asks for them only when a scatter's revision changed. lxo:true adds the records an LXO import kept for kits. transforms:true answers only where things are, without evaluating materials, geometry or the environment: camera, lights and meshes {id, visible, world}, cheap enough for every tick.",
            &[
                jopt("geometry", "string", "Mesh item ids, comma-separated, or all: their evaluated geometry too."),
                jopt("time", "number", "Seconds: the scene at that moment (posed and evaluated) rather than the current time; the document doesn't move."),
                jopt("matrices", "string", "Which scatters carry their copies' world rows: all (default), none, or scatter ids (\"<replicator>|<source>\"), comma-separated."),
                jopt("lxo", "boolean", "Also the records an LXO import kept for kits (plug-in materials, node graphs and settings): lxo {source, items [{id, kind, name, item, channels, links, channel_links, gradients, keys}]}."),
                jopt("transforms", "boolean", "Only where things are: camera, lights and meshes {id, visible, world}, without evaluating materials, geometry or the environment."),
            ],
            crate::scene_snapshot::run,
        )
        .query()
        .quiet()
        .operandi()
        .example("operandi.scene.snapshot geometry:all"),
    script("operandi.itemGroup.add", Items, "Puts items (default the selected ones) into the item group called name:, making the group when there is none; one undo step.")
        .on_editor(
            "Add items to an item group by name (item_query.rs), making it when missing, as the Groups panel does.",
            &[
                jreq("name", "string", "The item group's name."),
                jopt("items", "string", "Item ids, comma-separated (default the selected items)."),
            ],
            crate::item_query::group_run,
        )
        .undo()
        .operandi()
        .example("operandi.itemGroup.add name:AE_Export"),
    script("operandi.itemGroup.remove", Items, "Takes items (default the selected ones) out of the item group called name:; the group stays; one undo step.")
        .on_editor(
            "Remove items from an item group by name (item_query.rs).",
            &[
                jreq("name", "string", "The item group's name."),
                jopt("items", "string", "Item ids, comma-separated (default the selected items)."),
            ],
            crate::item_query::group_run,
        )
        .undo()
        .operandi()
        .example("operandi.itemGroup.remove name:AE_Export"),
    script("operandi.scene.sample", Items, "Reads chosen items' world matrices, and cameras' lenses and lights' values, on every frame of a range as JSON, for exporters that bake animation; the document's time doesn't move.")
        .on_editor(
            "Read items over a frame range as JSON (kit API 2): fps, start, end, step, render {width, height}, render_camera, items [{id, name, kind, parent, frames [{frame, world rows, visible, camera {projection, width, height, focal_length_mm, film_width_mm, film_height_mm, film_fit, fov_h, fov_v (degrees, after Film Fit), lens_shift, focus_distance, f_stop, dof, ortho_width}, light {kind, intensity, color, shadows, cone_angle, soft_edge, radius}}]}]. Each frame is posed by keys and the rig; mesh stacks aren't evaluated.",
            &[
                jreq("items", "string", "Item ids, comma-separated."),
                jopt("start", "number", "First frame (default the scene's start)."),
                jopt("end", "number", "Last frame (default the scene's end)."),
                jopt("step", "number", "Frames between samples (default 1)."),
            ],
            crate::scene_sample::run,
        )
        .query()
        .quiet()
        .operandi()
        .example("operandi.scene.sample items:12,14 start:0 end:120"),
    // The MCP bridge's commands that had no typed form (extensibility
    // stage 2): their arguments are the bridge's JSON ones.
    script("mesh.new", Items, "Adds an empty mesh item and makes it active.")
        .operandi()
        .undo()
        .headless(
            "Add an empty mesh item and make it active.",
            &[jopt(
            "name",
            "string",
            "Name for the new mesh; default \"Mesh\" (numbered when taken).",
        )],
        ),
    // The map's Select Item (PD-Q12); item.select is its deprecated alias
    // (command_names::COMMAND_RENAMES).
    script("select.item", Selection, "Makes an item the active item (none clears the item selection); mode add, remove or toggle changes the item selection around it instead; mask is accepted, not used yet.")
        .during_transform_tool()
        .undo()
        .headless(
            "Make an item the active (selected) item (the map's Select Item; was item.select, still accepted). Doesn't change the component mode; the select tool's item argument does the same in any mode.",
            &[
            jopt(
                "item",
                "item reference",
                "Item id; omit to clear the item selection. op:<item>:<op> selects a Mesh Stack row, op:<item>:base its Base Mesh row.",
            ),
            jopt(
                "mode",
                "string",
                "set (default: the only selected item), add (to the item selection, as the primary item), remove (from it) or toggle; 0-3 name the same, in that order.",
            ),
            jopt("mask", "string", "Accepted, not used yet (the map's mask)."),
        ],
        )
        .example("select.item item:2"),
    // N11 (Jason, 2026-11-16): Ctrl+G groups the selected items under a
    // new Group Locator (GL-04).
    action("Parent to Group Locator", Items, "Parents the selected items to a new Group Locator, in place.")
        .undo()
        .operandi(),
    // KD-03 (key defaults 2026-12-02): P, Shift+P, Ctrl+P, Ctrl+Shift+P in
    // Items mode, and the Item menu's rows of the same names.
    action("Parent", Items, "Puts the other selected items under the item picked last; each keeps its own transform (Ctrl+P).")
        .undo()
        .operandi(),
    action("Parent in Place", Items, "Puts the other selected items under the item picked last, staying where they are (P).")
        .undo()
        .operandi(),
    action("Unparent", Items, "Moves every selected item with a parent to the top level; each keeps its own transform (Ctrl+Shift+P).")
        .undo()
        .operandi(),
    action("Unparent in Place", Items, "Moves every selected item with a parent to the top level, staying where it is (Shift+P).")
        .undo()
        .operandi(),
    // MSS-Q11: Ctrl+G over the Mesh Stack panel groups its picked rows.
    action("Group Stack Rows", Items, "Puts the selection or falloff rows picked in the Mesh Stack panel into a new group, in place (Ctrl+G over the panel).")
        .undo()
        .operandi(),
    // CHL-65: I and O over the Channels panel.
    action("Select Input Items", Items, "Selects the items that drive the selected channels (I over the Channels panel).")
        .ui()
        .operandi(),
    action("Select Output Items", Items, "Selects the items the selected channels drive (O over the Channels panel).")
        .ui()
        .operandi(),
    // KD-03: L adds a locator (Group Locator, Operandi's only locator).
    action("Add Locator", Items, "Adds a Locator after the selected item (L).")
        .undo()
        .operandi(),
    script("item.delete", Items, "Deletes the active item, or the item given; children:delete|root deletes every selected item.")
        .undo()
        .headless(
            "Delete the active item; with `item`, that item whatever is selected (the rest of the selection stays); with only `children`, every selected item.",
            &[
            jopt(
                "children",
                "string",
                "\"delete\" deletes their child items too; \"root\" moves them to the scene root in place (default).",
            ),
            jopt(
                "item",
                "item reference",
                "The item to delete (an item id), or a mesh operation written op:<item>:<op> (Mesh Stack).",
            ),
        ],
        ),
    script("item.name", Items, "Renames the active item.")
        .undo()
        .headless(
            "Rename the active item, a shader-tree layer, or a Mesh Stack or selection operation.",
            &[
            jreq("name", "string", "New name, 1–1024 bytes."),
            jopt(
                "layer",
                "integer",
                "A shader-tree layer id to rename instead (Operandi's own argument).",
            ),
            jopt("item", "string", "A mesh operation op:<item>:<op> or selection operation selop:<id>."),
        ],
        )
        .example("item.name Base"),
    script("item.visibility", Items, "Shows or hides an item (visible:true|false; toggles without it).")
        .operandi()
        .undo()
        .headless(
            "Show or hide an item, as its eye in the Items list does: visible true shows it, false hides it, left out toggles. A hidden item hides its children in the 3D view too unless children is false.",
            &[
            JSON_ITEM,
            jopt("visible", "boolean", "true shows the item, false hides it; left out, the eye toggles."),
            jopt(
                "children",
                "boolean",
                "When hiding: true (default, as the eye with Auto Hide Child Items on) hides its children with it; false hides only the item.",
            ),
        ],
        ),
    script("item.parent", Items, "Parents an item to another, or to the scene root.")
        .undo()
        .headless(
            "Parent an item to another (or to the scene root).",
            &[
            jopt(
                "item",
                "item reference",
                "Item id (default the active item), or a mesh operation op:<item>:<op> to move it in its Mesh Stack (with position).",
            ),
            jopt(
                "parent",
                "integer",
                "New parent's id; omit for the scene root.",
            ),
            jopt(
                "keep_position",
                "boolean",
                "true (default, as dragging in the Items list): the item stays where it is in the world, so its local transform changes. false: its local transform is kept, so it moves with its new parent.",
            ),
            jopt(
                "position",
                "integer",
                "With item:op:<item>:<op>, the op's new place in evaluation order (0 runs first).",
            ),
        ],
        ),
    // Mesh Stack (mesh_stack_editor.rs), reference names from the registry
    // thread (MESHOPS-NAMES 2026-11-11). item.delete, item.parent,
    // item.channel and select.item take an op as item:op:<item>:<op>.
    script("meshop.create", Modeling, "Adds a mesh operation to the selected mesh, above the selected row of its stack.")
        .undo()
        .headless(
            "Add a mesh operation to the selected mesh, directly above the selected row of its Mesh Operations list (on top when none is selected). Polygons selected on the Base Mesh become its Select by Index.",
            &[
            jreq(
                "type",
                "string",
                "Op type, such as prim.cube.item, poly.bevel.item, pmodel.meshmerge (Merge Meshes), boolean.meshop.item, solidDrill.meshop.item or axisDrill.meshop.item; command_help meshop.create lists every type (types).",
            ),
            jopt("mode", "integer", "Accepted, not used yet."),
            jopt("category", "string", "Accepted, not used yet."),
            jopt("applyDefaultPreset", "boolean", "Accepted, not used yet."),
        ],
        )
        .example("meshop.create type:poly.bevel.item"),
    // Tool Chain falloffs (meshop_tool_chain.rs, MSF-02..23, GitHub #43).
    script("meshop.falloffAdd", Modeling, "Adds a new falloff item as a mesh operation's falloff, fitted to the operation.")
        .operandi()
        .undo()
        .headless(
            "Add a new falloff item (Linear, Radial, Cylinder or Noise) placed where the mesh is and fitted to the operation's shape, and link it into the operation's Falloffs as a new row on top. The falloff shapes only the operations it is linked to.",
            &[
            jreq("type", "string", "linear, radial, cylinder or noise; weightmap adds a Weight Map Falloff (set its map with meshop.falloffSet map:); group adds a new, empty falloff group."),
            jopt("op", "string", "The op, op:<item>:<op>; default the selected one."),
            jopt("group", "integer", "A falloff group's item id: work on that group's rows instead of the op's own."),
        ],
        )
        .example("meshop.falloffAdd type:linear"),
    script("meshop.falloffGroup", Modeling, "Puts falloff rows of a mesh operation in a new falloff group, in place.")
        .operandi()
        .undo()
        .headless(
            "Wrap falloff rows in a new falloff group where the lowest of them was, as the row menu's Group does. The rows keep their order and settings; the group row gets a new row's settings.",
            &[
            jreq("falloffs", "array of integers", "The falloff items whose rows to group."),
            jopt("op", "string", "The op, op:<item>:<op>; default the selected one."),
            jopt("group", "integer", "A falloff group's item id: work on that group's rows instead of the op's own."),
        ],
        )
        .example("meshop.falloffGroup falloffs:7,8"),
    script("meshop.falloffLink", Modeling, "Links an existing falloff item into a mesh operation's Falloffs.")
        .operandi()
        .undo()
        .headless(
            "Link an existing falloff item into a mesh operation's Falloffs as a new row on top. One falloff can feed several operations, but not the same one twice.",
            &[
            jreq("falloff", "integer", "The falloff item's id."),
            jopt("op", "string", "The op, op:<item>:<op>; default the selected one."),
            jopt("group", "integer", "A falloff group's item id: work on that group's rows instead of the op's own."),
        ],
        )
        .example("meshop.falloffLink falloff:7 op:op:2:5"),
    script("meshop.falloffLinkSet", Modeling, "Sets one falloff row's Enable, Invert and Blend in a mesh operation's Falloffs.")
        .operandi()
        .undo()
        .headless(
            "Set one falloff row of a mesh operation: Enable, Invert and Blend belong to the row, not the falloff item, so a shared falloff can blend differently on each operation. Rows are evaluated bottom first; the bottom row that's on starts the weight, so its Blend changes nothing. Settings not given keep their value.",
            &[
            jreq("falloff", "integer", "The falloff item's id."),
            jopt("op", "string", "The op, op:<item>:<op>; default the selected one."),
            jopt("group", "integer", "A falloff group's item id: work on that group's rows instead of the op's own."),
            jopt("enable", "boolean", "The row is used (true) or skipped."),
            jopt("invert", "boolean", "Use 1 minus the falloff's weight."),
            jopt("blend", "string", "override, add, subtract, multiply, min or max: how the row combines with the rows below it."),
        ],
        )
        .example("meshop.falloffLinkSet falloff:7 blend:subtract"),
    script("meshop.falloffMove", Modeling, "Moves a falloff row up or down in a mesh operation's Falloffs.")
        .operandi()
        .undo()
        .headless(
            "Move a falloff row of a mesh operation to a new place among its rows. position counts from the bottom row (0), which is evaluated first.",
            &[
            jreq("falloff", "integer", "The falloff item's id."),
            jreq("position", "integer", "The row's new place, 0 = bottom."),
            jopt("op", "string", "The op, op:<item>:<op>; default the selected one."),
            jopt("group", "integer", "A falloff group's item id: work on that group's rows instead of the op's own."),
        ],
        )
        .example("meshop.falloffMove falloff:7 position:0"),
    script("meshop.falloffSet", Modeling, "Sets a falloff item's layers, or a Weight Map Falloff's map and strength.")
        .operandi()
        .undo()
        .headless(
            "Set a falloff item's layers: {\"first\": <falloff>, \"added\": [[<falloff>, <mix>], ...]}, as scene files save them. Only Linear, Radial, Cylinder and Noise layers (and Invert) are taken. For a Weight Map Falloff, give map and/or strength instead.",
            &[
            jreq("falloff", "integer", "The falloff item's id."),
            jopt("layers", "object", "The layers, as JSON."),
            jopt("map", "string", "A Weight Map Falloff's weight map, by name; none reads no map (every point weighs 1)."),
            jopt("strength", "number", "A Weight Map Falloff's Strength, percent (100 = full)."),
        ],
        )
        .example("meshop.falloffSet falloff:7 map:Weight strength:50"),
    script("meshop.falloffUnlink", Modeling, "Takes a falloff item out of a mesh operation's Falloffs; the falloff item stays.")
        .operandi()
        .undo()
        .headless(
            "Take a falloff item out of a mesh operation's Falloffs. The falloff item stays in the scene (delete it with item.delete).",
            &[
            jreq("falloff", "integer", "The falloff item's id."),
            jopt("op", "string", "The op, op:<item>:<op>; default the selected one."),
            jopt("group", "integer", "A falloff group's item id: work on that group's rows instead of the op's own."),
        ],
        ),
    script("meshop.falloffUngroup", Modeling, "Puts a falloff group's rows back in its place.")
        .operandi()
        .undo()
        .headless(
            "Put a falloff group row's rows back where the group row was, as the row menu's Ungroup does. The group item stays.",
            &[
            jreq("falloff", "integer", "The falloff group's item id."),
            jopt("op", "string", "The op, op:<item>:<op>; default the selected one."),
            jopt("group", "integer", "A falloff group's item id: the group row is in that group's rows instead of the op's own."),
        ],
        )
        .example("meshop.falloffUngroup falloff:9"),
    script("deformer.enable", Modeling, "Turns a mesh operation on or off.")
        .undo()
        .headless(
            "Turn a mesh operation on or off (its eye); off passes its input through.",
            &[
            jopt(
                "deformer",
                "string",
                "The op, op:<item>:<op>; default the selected one.",
            ),
            jopt("enable", "boolean", "Default true."),
        ],
        ),
    script("deformer.freeze", Modeling, "Freezes a mesh operation and those below it into the Base Mesh; duplicate:true makes a new mesh item.")
        .undo()
        .headless(
            "Freeze a mesh operation and every op below it into the Base Mesh; the ops above stay live. With duplicate, the frozen copy is a new mesh item.",
            &[
            jopt(
                "duplicate",
                "boolean",
                "Freeze into a new mesh item; default false.",
            ),
            jopt(
                "deformer",
                "string",
                "The op, op:<item>:<op>; default the selected one.",
            ),
            jopt("mesh", "integer", "Accepted, not used yet."),
        ],
        ),
    // Wrap's Rebind button as a command (MOQ-68 batch 14), so scripts can
    // bind; Operandi's own name.
    script("deformer.rebind", Modeling, "Rebinds a Wrap mesh operation to its Target, as things are now.")
        .operandi()
        .undo()
        .headless(
            "Rebind a Wrap mesh operation, as its Rebind button does: stick each point of the step's input to its nearest spot on the Target as they are now, and save that binding with the step. Refuses when the op isn't a Wrap or has no Target.",
            &[jopt(
                "deformer",
                "string",
                "The Wrap op, op:<item>:<op>; default the selected one.",
            )],
        )
        .example("deformer.rebind deformer:op:2:5"),
    // A Stash step's buttons as a command (NG-288a, meshop_stash.rs);
    // Operandi's own name.
    script("deformer.stash", Modeling, "Stores the mesh coming into a Stash step now, so it passes that copy on; clear:true forgets it.")
        .operandi()
        .undo()
        .headless(
            "Store the mesh coming into a Stash step now (its Stash and Update Stash buttons): the step then passes that stored copy on, so the steps below can change without the steps above recomputing. With clear, forget it and pass the live mesh. Refuses when the op isn't a Stash step or a step below it failed. One undo step.",
            &[
            jopt(
                "deformer",
                "string",
                "The Stash step, op:<item>:<op>; default the selected one.",
            ),
            jopt("clear", "boolean", "Forget the stored mesh; default false."),
        ],
        )
        .example("deformer.stash deformer:op:2:5"),
    // A Mesh Stack graph level's layout and unplugged steps (node graph
    // plan 4.6, NG-459, NG-462; meshops/stack_layout.rs); Operandi's own names.
    script("operandi.meshStack.place", Modeling, "Moves nodes on a Mesh Stack's graph level (key@x/y), or forgets their places.")
        .operandi()
        .undo()
        .headless(
            "Place nodes on a mesh item's Mesh Stack graph level (stack:<item>), saved with the stack: base, result, op:<id>, sel:<id>, falloff:<id> or item:<id>, each key@x/y as drawn. forget drops nodes' places (a selection or falloff node no step uses leaves the level). Layout only, never the result. One undo step.",
            &[
                jreq("item", "integer", "The mesh item whose stack it is."),
                jopt("place", "string", "Places, key@x/y,... (op:3@120/40)."),
                jopt("forget", "string", "Keys whose places to forget, key,..."),
            ],
        )
        .example("operandi.meshStack.place item:2 place:{op:5@220/120,base@20/120}"),
    script("operandi.meshStack.unplug", Modeling, "Takes a Mesh Stack step off the chain (kept, not evaluated), or puts it back.")
        .operandi()
        .undo()
        .headless(
            "Take a step off its Mesh Stack's chain: it keeps its settings but isn't evaluated, so the mesh passes through, and it moves to the top of the op list, shown under Unplugged. unplugged:false puts it back where it stands now (move it with item.parent first). One undo step.",
            &[
                jopt("deformer", "string", "The step, op:<item>:<op>; default the selected one."),
                jopt("unplugged", "boolean", "Off the chain (default true) or back on it."),
            ],
        )
        .example("operandi.meshStack.unplug deformer:op:2:5"),
    // Effector items (meshop_effector.rs, MFP-05), Operandi's own names.
    script("operandi.effector.mode", Modeling, "Sets an effector item's Deformation Mode: world, local, localYZ, localXZ or localXY.")
        .on_editor(
            "Set an effector item's Deformation Mode: world reads the effector's move in the world; local reads it against each deformed mesh's setup placement, as if the mesh were still at rest; the three local rotation modes apply only the effector's turn. One undo step.",
            &[
            jreq("mode", "string", "world, local, localYZ, localXZ or localXY."),
            jopt("item", "integer", "The effector item (default the active item)."),
        ],
            crate::meshops::meshop_effector_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.effector.mode mode:local"),
    script("operandi.effector.setRest", Modeling, "Set Rest Pose: an effector item's rest pose becomes where it is now, so it deforms nothing until moved again.")
        .on_editor(
            "Make an effector item's rest pose its current local transform. The meshes it drives go back to their undeformed shape until the effector moves again. One undo step.",
            &[jopt("item", "integer", "The effector item (default the active item).")],
            crate::meshops::meshop_effector_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.effector.setRest"),
    // The Cage Deformer (meshop_cage.rs, meshop_cage_commands.rs;
    // deformer sources step 6), Operandi's own names, reachable over MCP.
    script("operandi.cage.add", Modeling, "Add Cage Deformer: any mesh item becomes a cage that deforms another mesh, bound as things are now.")
        .on_editor(
            "Add a Cage Deformer step on top of a mesh's Mesh Stack, reading another mesh item as its cage, and bind it at once: moving or deforming the cage then moves the mesh inside with it. Default: select the cage, then the mesh last. One undo step.",
            &[
            jopt("item", "integer", "The mesh to deform (default the last selected item)."),
            jopt("cage", "integer", "The cage mesh item (default the first other selected item)."),
        ],
            crate::meshop_cage_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.cage.add item:3 cage:7"),
    script("operandi.cage.bind", Modeling, "Bind / Rebind a Cage Deformer step: the cage's rest shape becomes its points as they are now.")
        .on_editor(
            "Bind or rebind a Cage Deformer step, as its Bind button does: the cage's points as they are now (its own stack included) become its rest shape, so the mesh stays where it is until the cage moves again. One undo step.",
            &[
            jopt("deformer", "string", "The step, op:<item>:<op> (default: item's top cage step, else the selected step)."),
            jopt("item", "integer", "A mesh whose top Cage Deformer step to bind."),
        ],
            crate::meshop_cage_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.cage.bind item:3"),
    script("operandi.cage.query", Modeling, "Reads every Cage Deformer step as JSON (UIC-163): its cage, strength and binding.")
        .on_editor(
            "Read the Cage Deformer steps as JSON: steps (item, name, op, deformer, enabled, cage, cageName, cagePoints, strength, bound, restPoints, points; problem when the step has one). item limits it to one item's steps.",
            &[jopt("item", "integer", "Only this item's steps.")],
            crate::meshop_cage_commands::run,
        )
        .query()
        .quiet()
        .operandi()
        .example("operandi.cage.query"),
    // The curve deformers' Curve Item (meshop_curve_source.rs; deformer
    // sources step 5), Operandi's own names, reachable over MCP.
    script("operandi.curveDeformer.clearCurve", Modeling, "Clears a curve deformer step's Curve Item, so it follows the mesh's own curves again.")
        .on_editor(
            "Set the Curve Item of a Spline Deformer, Bezier Deformer or Curve Constraint step back to none: it follows the mesh's own curves again. One undo step.",
            &[jopt("deformer", "string", "The step, op:<item>:<op>; default the selected one.")],
            crate::meshop_curve_source::run,
        )
        .undo()
        .operandi()
        .example("operandi.curveDeformer.clearCurve deformer:op:2:5"),
    script("operandi.curveDeformer.query", Modeling, "Reads every curve deformer step and where its curve comes from, as JSON (UIC-163).")
        .on_editor(
            "Read the Spline Deformer, Bezier Deformer and Curve Constraint steps as JSON: steps (item, name, op, deformer, type, curveItem, index, source own/item/missing, and with a Curve Item its curveItemName and curves; problem when the step has one). item limits it to one item's steps.",
            &[jopt("item", "integer", "Only this item's steps.")],
            crate::meshop_curve_source::run,
        )
        .query()
        .quiet()
        .operandi()
        .example("operandi.curveDeformer.query"),
    script("operandi.curveDeformer.setCurve", Modeling, "Sets a curve deformer step's Curve Item: the other mesh item whose curve it follows.")
        .on_editor(
            "Make a Spline Deformer, Bezier Deformer or Curve Constraint step follow a curve of another mesh item (Curve Index counts that item's curves), live where the item sits and as its own stack shapes it. curve:0 goes back to the mesh's own curves. One undo step.",
            &[
            jopt("deformer", "string", "The step, op:<item>:<op>; default the selected one."),
            jopt("curve", "integer", "The curve item's id; 0 clears it."),
        ],
            crate::meshop_curve_source::run,
        )
        .undo()
        .operandi()
        .example("operandi.curveDeformer.setCurve deformer:op:2:5 curve:7"),
    // Cable Sim's Simulate button as a command (qkCableKit port).
    script("cable.simulate", Modeling, "Bakes a Cable Sim mesh operation over its frame range.")
        .operandi()
        .undo()
        .headless(
            "Simulate a Cable Sim mesh operation, as its Simulate button does: pin the drawn cable's ends to parts of the scene, solve every sample from Start Frame to End Frame with collision, and save the bake with the step. Refuses when the op isn't a Cable Sim or no end can be pinned.",
            &[jopt(
                "deformer",
                "string",
                "The Cable Sim op, op:<item>:<op>; default the selected one.",
            )],
        )
        .example("cable.simulate deformer:op:2:5"),
    // Cable Geometry's Assign Slots button as a command (qkCableKit port).
    script("cable.assignSlots", Modeling, "Sorts a Cable Geometry step's wires round their sheath by exit angle.")
        .operandi()
        .undo()
        .headless(
            "Write the slot order that sorts the wires round each sheath mouth by their exit angle (at the current time) into the Cable Geometry step's Slot Order, as its Assign Slots button does. Refuses when the op isn't a Cable Geometry or there is nothing to sort.",
            &[jopt(
                "deformer",
                "string",
                "The Cable Geometry op, op:<item>:<op>; default the selected one.",
            )],
        )
        .example("cable.assignSlots deformer:op:2:5"),
    script("mesh.freeze", Modeling, "Freezes the selected mesh's whole Mesh Stack.")
        .undo()
        .headless(
            "Freeze the selected mesh's whole Mesh Stack into a plain mesh.",
            &[],
        ),
    script("mirror.clone.create", Modeling, "Adds a Mirror mesh operation to the selected mesh.")
        .undo()
        .headless(
            "Add a Mirror mesh operation (a Clone Effector with a pmodel.mirror generator) to the selected mesh, as meshop.create does.",
            &[],
        ),
    script("array.clone.create", Modeling, "Adds an Array mesh operation to the selected mesh.")
        .undo()
        .headless(
            "Add an Array mesh operation (a Clone Effector with a pmodel.array generator) to the selected mesh, as meshop.create does.",
            &[],
        ),
    script("deformer.selectBaseMesh", Modeling, "Edit Base Mesh on or off for a mesh with a Mesh Stack.")
        .headless(
            "Edit Base Mesh on or off: direct tools then edit the mesh's Base Mesh, with the stack's result drawn as a ghost.",
            &[JSON_ITEM, jopt("select", "boolean", "Default true.")],
        ).undo(),
    // MeshBlend (meshblend/commands.rs): live smooth booleans. item is the
    // MeshBlend Item (default the selected one); source and of are mesh ids.
    script("meshblend.new", Modeling, "Makes a MeshBlend Item from the selected meshes, all as Primaries.")
        .operandi()
        .undo()
        .headless(
            "Make a MeshBlend Item: a new mesh whose Mesh Stack blends the selected meshes (all Primaries, unioned) as smooth surfaces. The new item is selected and the sources are hidden, so only the result draws (they still shape it).",
            &[],
        )
        .example("meshblend.new"),
    script("meshblend.addSource", Modeling, "Adds a mesh to a MeshBlend Item as a Primary or a Trim.")
        .operandi()
        .undo()
        .headless(
            "Add a mesh to a MeshBlend Item with a role. A Trim acts on the Primaries in of, or on every Primary when of is left out. The mesh is hidden; it still shapes the result.",
            &[
                JSON_ITEM,
                jreq("source", "integer", "The mesh item to add."),
                jopt("role", "string", "primary (default), subtract or intersect."),
                jopt("of", "array", "For a Trim: the Primary mesh ids it acts on."),
            ],
        )
        .example("meshblend.addSource source:7 role:subtract"),
    script("meshblend.role", Modeling, "Changes the role of a MeshBlend source.")
        .operandi()
        .undo()
        .headless(
            "Change a MeshBlend source's role (primary, subtract or intersect). A new Trim acts on every Primary until Trim or Untrim changes that.",
            &[
                JSON_ITEM,
                jreq("source", "integer", "The source mesh."),
                jreq("role", "string", "primary, subtract or intersect."),
            ],
        ),
    script("meshblend.trim", Modeling, "Makes MeshBlend Trims act on more Primaries.")
        .operandi()
        .undo()
        .headless(
            "Relate Trims to Primaries: each Trim in source then acts on each Primary in of.",
            &[
                JSON_ITEM,
                jreq("source", "array", "The Trim mesh id, or a list of them."),
                jreq("of", "array", "The Primary mesh id, or a list of them."),
            ],
        ),
    script("meshblend.untrim", Modeling, "Stops MeshBlend Trims acting on some Primaries.")
        .operandi()
        .undo()
        .headless(
            "Remove relationships: each Trim in source stops acting on each Primary in of.",
            &[
                JSON_ITEM,
                jreq("source", "array", "The Trim mesh id, or a list of them."),
                jreq("of", "array", "The Primary mesh id, or a list of them."),
            ],
        ),
    script("meshblend.clearRole", Modeling, "Takes a mesh out of a MeshBlend Item.")
        .operandi()
        .undo()
        .headless(
            "Take a source out of a MeshBlend Item; it is an ordinary mesh again and is shown, unless another MeshBlend still uses it.",
            &[JSON_ITEM, jreq("source", "integer", "The source mesh.")],
        ),
    script("meshblend.source", Modeling, "Sets a MeshBlend source's settings.")
        .operandi()
        .undo()
        .headless(
            "Set a MeshBlend source's settings: enabled (in the result or not), subdivision (0-3, how finely its smooth surface becomes polygons) and keepCage (use the cage's points).",
            &[
                JSON_ITEM,
                jreq("source", "integer", "The source mesh."),
                jopt("enabled", "boolean", "In the result or not."),
                jopt("subdivision", "integer", "0 to 3; 0 uses the cage as it is."),
                jopt("keepCage", "boolean", "Use the cage's points instead of the smooth surface."),
            ],
        ),
    script("meshblend.strip", Modeling, "Sets one MeshBlend strip's own width, taper and profile.")
        .operandi()
        .undo()
        .headless(
            "Give one strip of a MeshBlend Item its own Width and Profile (Override Defaults), or a width that tapers from startWidth to endWidth, by the strip's stable id as the MeshBlend panel lists it. clear removes the override.",
            &[
                JSON_ITEM,
                jreq("id", "string", "The strip, like 3-7-0 (its two sources' ids and its place)."),
                jopt("override", "boolean", "Override Defaults on or off; default on for a new override."),
                jopt("width", "number", "Its Strip Width, a distance."),
                jopt("profile", "number", "Its Strip Profile in percent, 0 to 200."),
                jopt("taper", "boolean", "Taper on or off: the width runs from startWidth at the strip's Start end to endWidth at the other. Turning it on fills both with the strip's current width unless given. A strip that closes on itself has no ends and ignores it."),
                jopt("startWidth", "number", "Its width at the Start end while tapered, a distance."),
                jopt("endWidth", "number", "Its width at the far end while tapered, a distance."),
                jopt("clear", "boolean", "Remove the override."),
            ],
        ),
    script("meshblend.convert", Modeling, "Turns a MeshBlend Item into an ordinary mesh.")
        .operandi()
        .undo()
        .headless(
            "Freeze a MeshBlend Item's result into an ordinary mesh: in place, or as a new mesh item with duplicate.",
            &[JSON_ITEM, jopt("duplicate", "boolean", "Make a new mesh item; default false.")],
        ),
    script("selop.indexcreate", Selection, "Gives the selected mesh operation a Select by Index of the selected polygons.")
        .undo()
        .headless(
            "Give the selected mesh operation a Select by Index of the polygons selected on its Base Mesh.",
            &[],
        ),
    script("selop.selection", Selection, "Sets, clears, adds to or removes from a mesh operation's Select by Index.")
        .undo()
        .headless(
            "Edit a mesh operation's Select by Index from the polygons selected on its Base Mesh.",
            &[
            jopt(
                "mode",
                "string",
                "set (default), clear, add or remove; or 0 to 3.",
            ),
            jopt(
                "item",
                "string",
                "The op, op:<item>:<op>; default the selected one.",
            ),
        ],
        ),
    script("selop.create", Selection, "Adds a selection operation to a mesh operation's Selection input.")
        .operandi()
        .undo()
        .headless(
            "Add a selection operation (index.selop.item, selbyrange.selop.item, pattern.selop.item, previous.selop, operandi.selset.selop, or operandi.group.selop for a new, empty selection group) on top of a mesh operation's Selection input, or of a selection group's rows.",
            &[
                jopt("type", "string", "The selection operation's type; required unless existing is given."),
                jopt("existing", "integer", "Link this selection item, already in the scene, instead of making a new one."),
                jopt("item", "string", "The op, op:<item>:<op>; default the selected one."),
                jopt("group", "integer", "A selection group's item id: work on that group's rows instead of the op's own."),
            ],
        ),
    script("selop.edit", Selection, "Changes or removes one of a mesh operation's selection operations.")
        .operandi()
        .undo()
        .headless(
            "Change values of, or remove, a mesh operation's selection operation (0 = bottom).",
            &[
                jreq("index", "integer", "Which selection operation, from the bottom (0)."),
                jopt("values", "object", "Values to set: enable, invert, blendmode (override, add, subtract, multiply), convertfrom, tightconvert, space (model or world on geometric rules), and the kind's own (index, start, end, step, pattern, source, name)."),
                jopt("remove", "boolean", "Remove it instead."),
                jopt("position", "integer", "Move it to this place instead, 0 = bottom."),
                jopt("item", "string", "The op, op:<item>:<op>; default the selected one."),
                jopt("group", "integer", "A selection group's item id: work on that group's rows instead of the op's own."),
                jopt("space", "string", "Geometric measurement space: model or world."),
            ],
        ),
    script("selop.group", Selection, "Puts selection rows of a mesh operation in a new selection group, in place.")
        .operandi()
        .undo()
        .headless(
            "Wrap selection rows in a new selection group where the lowest of them was, as the row menu's Group does. The rows keep their order and settings; the group row gets a new row's settings.",
            &[
                jreq("rows", "array of integers", "The rows, counted from the bottom (0)."),
                jopt("item", "string", "The op, op:<item>:<op>; default the selected one."),
                jopt("group", "integer", "A selection group's item id: work on that group's rows instead of the op's own."),
            ],
        )
        .example("selop.group rows:0,1"),
    script("selop.ungroup", Selection, "Puts a selection group's rows back in its place.")
        .operandi()
        .undo()
        .headless(
            "Put a selection group row's rows back where the group row was, as the row menu's Ungroup does. The group item stays.",
            &[
                jreq("index", "integer", "The group row, counted from the bottom (0)."),
                jopt("item", "string", "The op, op:<item>:<op>; default the selected one."),
                jopt("group", "integer", "A selection group's item id: work on that group's rows instead of the op's own."),
            ],
        )
        .example("selop.ungroup index:0"),
    script("item.drop", Items, "Runs a Drop Action from the sources onto a destination item.")
        .operandi()
        .undo()
        .headless(
            "Run a Drop Action, as when dragging items onto another in the Items list.",
            &[
            jreq(
                "action",
                "string",
                "Drop action key; see the `actions` list in command_help item.drop.",
            ),
            jopt(
                "destination",
                "integer",
                "The item dropped onto; default the last selected item, with the items selected before it as the sources (the Setup toolset's Match buttons).",
            ),
            jopt(
                "sources",
                "array of integers",
                "Items dropped; default the item selection in order (without destination, all but the last).",
            ),
            jopt(
                "ray_origin",
                "[x, y, z]",
                "Place / Place and Align only: world-space ray start, metres.",
            ),
            jopt(
                "ray_direction",
                "[x, y, z]",
                "Place / Place and Align only: world-space ray direction.",
            ),
        ],
        )
        .example("item.drop action:match_position destination:1"),
    script("item.transform", Items, "Sets an item's translation, rotation (radians), scale or shear.")
        .during_transform_tool()
        .operandi()
        .undo()
        .headless(
            "Set an item's transform (one undo step). Values are absolute; channels not given keep their value.",
            &[
            JSON_ITEM,
            jopt(
                "translation",
                "[x, y, z]",
                "Position relative to the parent, metres, absolute.",
            ),
            jopt(
                "rotation",
                "[x, y, z]",
                "Euler angles, radians, absolute (X then Y then Z, as scene_info reports).",
            ),
            jopt(
                "scale",
                "[x, y, z]",
                "Scale factors, absolute (1 = unscaled).",
            ),
            jopt(
                "shear",
                "[x, y, z]",
                "The lean as [XY, XZ, YZ], absolute (0 = none): XY is how far the item's Y axis leans toward X per unit of Y, XZ Z toward X, YZ Z toward Y.",
            ),
        ],
        ),
    script("symmetry.set", Tools, "Sets symmetry: axis off|x|y|z and offset.")
        .operandi()
        .undo()
        .headless(
            "Set modelling symmetry.",
            &[
            jopt(
                "axis",
                "string",
                "\"off\" (default), \"x\", \"y\" or \"z\".",
            ),
            jopt(
                "offset",
                "number",
                "Symmetry plane offset along the axis, metres; default 0.",
            ),
        ],
        ),
    script("select.symmetrical", Selection, "Selects the symmetrical counterparts of the selection.")
        .undo()
        .headless(
            "Add the symmetrical counterparts of the selection.",
            &[],
        ),
    script("pref.value", Preferences, "Sets (or with ? reads) one preference by name; saves it like the Preferences window. Names are Operandi's own for now.")
        .args(&[arg("name", TEXT, N), arg("value", TEXT, N)])
        .query()
        .example("pref.value input.trackball ?"),
];
