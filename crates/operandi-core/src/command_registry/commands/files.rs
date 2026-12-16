//! Debug and file commands (one section of `COMMANDS`, in table order).
use super::*;

pub(super) const COMMANDS: &[Entry] = &[
    // ---------------------------------------------------------- debug
    // The app's benchmarks (operandi.bench.*) need its window: the app
    // registers them itself (operandi-app command_handlers.rs).
    // ================================================= typed actions
    // ---------------------------------------------------------- files
    script("scene.open", Files, "Opens a scene file; without a filename opens the file panel.")
        .aliases(&["Open"])
        .args(&[opt("filename", ArgType::Path, N, None)])
        .example("scene.open /nonexistent.opscene").side_effect(),
    script("scene.new", Files, "Opens a new, empty scene in its own tab.").side_effect(),
    script("scene.save", Files, "Saves the current scene; a scene never saved asks for a file name.").side_effect(),
    script("scene.saveAs", Files, "Saves the scene under a file name; a format (or a filename whose extension names one) writes an interchange file instead, leaving the scene's own name alone. Without a filename opens the save panel.")
        .headless(
            "Export the scene to an interchange file, as File > Export does (Mesh Stack results, hidden items as hidden). The document keeps its own file name and unsaved state, and nothing is added to the history. Here it only exports: it needs filename plus a format (format:, or a file extension that names one); to save the .opscene use scene_save.",
            &[
            jreq("filename", "string", "The file to write."),
            jopt(
                "format",
                "string",
                "obj, stl, stlAscii, gltf, glb, geo, svg, lxo, ply, plyAscii, abc, usd, usda, usdc, usdz, fbx, 3mf, step, iges, lwo or lws; default from the file's extension (.stl and .ply mean binary, .stp and .igs are STEP and IGES). USD needs the running app's exporter (operandi-mcp --attach).",
            ),
            jopt(
                "export",
                "boolean",
                "Accepted; here scene.saveAs always exports.",
            ),
            jopt(
                "animation",
                "string",
                "USD: on (default; time samples once a frame over the scene range), off, or current (the current frame only).",
            ),
        ],
        )
        .args(&[
            opt("filename", ArgType::Path, N, None),
            opt("format", EXPORT_FORMATS, N, None),
            opt("export", BOOL, N, Some("false")),
            opt("animation", ArgType::Choice(&["on", "off", "current"]), N, None),
        ]).side_effect(),
    script("scene.close", Files, "Closes the current scene (asks first when it has unsaved changes).").side_effect(),
    script("scene.closeAll", Files, "Asks to close every open scene.").side_effect(),
    super::lwo_link::ENTRY,
    script("operandi.mdd.attach", Files, "Attach an MDD point cache to a rest mesh as an undoable Mesh Stack row.")
        .on_editor(
            "Attach standard MDD in pivot-relative or absolute LWO coordinates, or explicitly attach a Layout MDDE world cache. The cache rest points must match the editable mesh in order.",
            &[
                jopt("filename", "string", "The existing MDD cache. Omit in the app to choose a file."),
                jopt("item", "integer", "The mesh item. Defaults to the active item."),
                jopt("offset", "number", "Delay playback by this many seconds. Defaults to zero."),
                jopt("space", "string", "local (default), layout-object for absolute LWO coordinates, or layout-world for the Layout 2025.0.5 MD Multi-Baker Y-up MDDE variant."),
                jopt("pivot", "[x, y, z]", "Source LWO layer pivot in XYZ file metres for layout-object or layout-world. Defaults to zero."),
            ],
            crate::meshops::meshop_mdd::run,
        )
        .args(&[
            opt("filename", ArgType::Path, N, None),
            opt("item", INT, N, None),
            opt("offset", FLOAT, N, Some("0")),
            opt("space", ArgType::Choice(&["local", "layout-object", "layout-world"]), N, Some("local")),
            opt("pivot", ArgType::Text, N, None),
        ])
        .undo().operandi().example("operandi.mdd.attach filename:cache.mdd"),
    script("operandi.mdd.relink", Files, "Locate a moved MDD cache or explicitly bind a replacement to the existing playback row.")
        .on_editor(
            "Relink the first Mesh Stack row to a byte-identical MDD cache. Use replace:true to bind a different cache that matches the original rest points in order.",
            &[
                jopt("filename", "string", "The existing MDD cache. Omit in the app to choose a file."),
                jopt("item", "integer", "The mesh item. Defaults to the active item."),
                jopt("replace", "boolean", "Allow a new cache revision. Defaults to false."),
            ],
            crate::meshops::meshop_mdd::run,
        )
        .args(&[opt("filename", ArgType::Path, N, None), opt("item", INT, N, None), opt("replace", BOOL, N, Some("false"))])
        .undo().operandi().example("operandi.mdd.relink filename:moved.mdd"),
    script("operandi.mdd.export", Files, "Bake one mesh's point motion through its Mesh Stack into a new MDD file.")
        .on_editor(
            "Bake the specified mesh at each scene frame. The destination must be a new MDD filename.",
            &[
                jopt("filename", "string", "The new MDD cache. Omit in the app to choose a file."),
                jopt("item", "integer", "The mesh item. Defaults to the active item."),
                jopt("first", "signed integer", "First frame, inclusive. Defaults to the frame containing the scene start."),
                jopt("last", "signed integer", "Last frame, inclusive. Defaults to the frame containing the scene end."),
                jopt("space", "string", "local (default) or layout-object for absolute LWO coordinates."),
                jopt("pivot", "[x, y, z]", "Source LWO layer pivot in XYZ file metres for layout-object. Defaults to zero."),
            ],
            crate::meshops::meshop_mdd::run,
        )
        .args(&[
            opt("filename", ArgType::Path, N, None),
            opt("item", INT, N, None),
            opt("first", INT, N, None),
            opt("last", INT, N, None),
            opt("space", ArgType::Choice(&["local", "layout-object"]), N, Some("local")),
            opt("pivot", ArgType::Text, N, None),
        ])
        .side_effect().operandi().example("operandi.mdd.export filename:baked.mdd first:0 last:24"),
    super::scene_import::ENTRY,
    // USD import (docs/BEHAVIOR-USD-IMPORT.md): Operandi's own name, a
    // placeholder until the registry thread rules on it.
    script("operandi.usd.import", Files, "Opens a USD file (.usd, .usda, .usdc, .usdz) as a new unsaved scene with these import options and shows the import report: upAxis file/y/z, units file/m/cm/mm/in/ft, materials materialx/preview/none, cameras, lights and graphs (the node graph sidecar, graphsFile or <name>_graphs.json beside it) true/false, payloads:false to leave payloads unloaded (each payload prim a box to load later). Without a filename opens the file panel, whose USD files ask the Import USD options.")
        .operandi()
        .args(&[
            opt("filename", ArgType::Path, N, None),
            opt("upAxis", ArgType::Choice(&["file", "y", "z"]), N, Some("file")),
            opt("units", ArgType::Choice(&["file", "m", "cm", "mm", "in", "ft"]), N, Some("file")),
            opt("materials", ArgType::Choice(&["materialx", "preview", "none"]), N, Some("materialx")),
            opt("cameras", BOOL, N, Some("true")),
            opt("lights", BOOL, N, Some("true")),
            opt("graphs", BOOL, N, Some("true")),
            opt("graphsFile", ArgType::Path, N, None),
            opt("instances", ArgType::Choice(&["instances", "copies"]), N, Some("instances")),
            opt("payloads", BOOL, N, Some("true")),
        ])
        .side_effect(),
    // OBJ import options (OI-01..13): Operandi's own name, a placeholder
    // like operandi.usd.import's.
    script("operandi.obj.import", Files, "Imports an OBJ file with these options and never asks: units m/cm/mm/in (the unit the file's numbers are in) and groups true/false (every g group its own mesh, not only every o object); either left out follows Preferences > File I/O > Wavefront OBJ. into:new (default) opens it as a new unsaved scene, into:current adds it to this one. Without a filename opens the file panel, whose OBJ files ask the Import OBJ options.")
        .operandi()
        .args(&[
            opt("filename", ArgType::Path, N, None),
            opt("units", ArgType::Choice(&["m", "cm", "mm", "in"]), N, None),
            opt("groups", BOOL, N, None),
            opt("into", ArgType::Choice(&["new", "current"]), N, Some("new")),
        ])
        .side_effect(),
    script("scene.importReference", Files, "Adds a scene or model file's items (Operandi or LXO scene, OBJ, STL, glTF, GEO, PLY, FBX, 3MF, Alembic, USD, SVG as curves; picked by extension) to the current scene, selected, as one undo step; meshes/shaders/lights/environments/cameras:false leave those out. options:{...} gives a kit importer's option values as JSON (keys from its [[importer.option]] tables; the rest take their defaults). Without a filename opens the import panel. scene.open opens a file as its own scene.")
        .args(&[
            opt("filename", ArgType::Path, N, None),
            opt("meshes", BOOL, N, Some("true")),
            opt("shaders", BOOL, N, Some("true")),
            opt("lights", BOOL, N, Some("true")),
            opt("environments", BOOL, N, Some("true")),
            opt("cameras", BOOL, N, Some("true")),
            opt("options", ArgType::Json, N, None),
        ]).undo(),
    script("reference.add", Files, "Adds a Reference item that links a file (USD, an Operandi scene, or any file Import reads) instead of copying it: the file's items show and render under it, and the scene saves only the path. It goes at the top of the scene, or under parent (an item id). One undo step. Without a filename opens the file panel.")
        .headless(
            "Add a Reference item linking a file (USD, an Operandi scene, or any file Import reads): its items show and render under it, read-only, and the scene saves only the path. It goes at the top of the scene, or under parent; the new item becomes the selection. One undo step.",
            &[
            jreq("filename", "string", "The file to link."),
            jopt("parent", "integer", "The item to put it under; omit for the top of the scene."),
        ],
        )
        .args(&[opt("filename", ArgType::Path, N, None), opt("parent", INT, N, None)])
        .undo()
        .operandi(),
    script("reference.makeLocal", Files, "Turns a Reference item's linked items into ordinary items under it (item, else the selected Reference item), as one undo step; the item stays as a Group Locator.")
        .headless(
            "Make Local: a Reference item's linked items become ordinary items under it (item, else the selected Reference item); it stays as a Group Locator. One undo step.",
            &[jopt("item", "integer", "The Reference item; omit for the selected one.")],
        )
        .args(&[opt("item", INT, N, None)])
        .undo()
        .operandi(),
    script("reference.reload", Files, "Reads linked files again to show changes made on disk: one Reference item's (item), one file's (filename), else the selected Reference items', else every one's. Not an undo step.")
        .headless(
            "Read linked files again to show changes made on disk: one Reference item's (item), one file (filename), else the selected Reference items', else every one's. Not an undo step; scene_info's references say which files changed on disk.",
            &[
            jopt("item", "integer", "A Reference item whose file to read again."),
            jopt("filename", "string", "A linked file to read again."),
        ],
        )
        .args(&[opt("item", INT, N, None), opt("filename", ArgType::Path, N, None)])
        .side_effect()
        .operandi(),
    script("usd.exportOverrides", Files, "Writes only what changed since the scene's items were imported from USD, as a .usda override layer that sublayers the original files: moved, hidden, reshaped and re-materialled items as overrides, deleted ones deactivated, new ones defined. full:true writes imported meshes whose polygons changed in full. Without a filename opens the file panel.")
        .args(&[
            opt("filename", ArgType::Path, N, None),
            opt("full", BOOL, N, Some("false")),
        ])
        .side_effect()
        .operandi(),
    script("usd.payload", Files, "Loads (load:true, the default) or unloads (load:false) the payloads of the selected items from USD, or of every one in the scene with all:true. An unloaded payload's contents leave the scene and its item shows a dashed box where they were; loading reads them from the file again. One undo step per file; the state saves with the scene.")
        .args(&[
            opt("load", BOOL, N, Some("true")),
            opt("all", BOOL, N, Some("false")),
        ])
        .undo()
        .operandi(),
    script("usd.setVariant", Files, "Picks another variant in a variant set of the selected item's USD prim, or of the nearest prim above it that has the set (prim: names it): what the file composes with that variant replaces the items there, as one undo step. The selection is saved with the scene and written by usd.exportOverrides.")
        .args(&[
            arg("set", ArgType::Text, N),
            arg("variant", ArgType::Text, N),
            opt("prim", ArgType::Text, N, None),
        ])
        .undo()
        .operandi(),
];
