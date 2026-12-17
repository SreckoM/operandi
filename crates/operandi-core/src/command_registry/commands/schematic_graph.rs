//! The one Schematic's own commands (One Schematic step 5A; node graph
//! spec NG-153, `docs/design/node-graph/06-commands-scripting.md`): which
//! level a Schematic panel shows, and its panels. View state only (UI
//! class), never undo steps. `operandi.graph.*` per the maintainer
//! (2026-12-13); `operandi.graph.open` and `operandi.graph.view` already
//! belong to the Graph Editor, so the level command is `openLevel`.
use super::*;

pub(super) const COMMANDS: &[Entry] = &[
    script("operandi.graph.openLevel", Items, "Shows a level in the Schematic panel last used (NG-153): level:rig (the Scene), level:material:<group id> (a Material Group's board) or level:mtlx:<graph id> (a node graph, read only) or level:group:<group id> (inside a group on the rig, NG-216); optional page:<name>.")
        .operandi()
        .args(&[arg("level", TEXT, N), opt("page", TEXT, N, None)])
        .example("operandi.graph.openLevel level:rig")
        .ui(),
    script("operandi.graph.levelUp", Items, "Goes up one level in the Schematic panel last used (NG-153): the go-out key, Cmd+Up over a Schematic.")
        .operandi()
        .ui(),
    script("operandi.graph.followSelection", Items, "Turns Follow selection on or off for the Schematic panel last used: on, it follows the Shader Tree selection and Node View or Show as Nodes may show their material in it; off, it keeps its level.")
        .operandi()
        .args(&[opt("on", ArgType::Choice(&["true", "false", "toggle"]), N, Some("toggle"))])
        .ui(),
    script("operandi.graph.tool", Items, "What a left-drag on empty Schematic space does (NG-162, NG-184a): box or lasso selects (a user preference), cut arms the cut line for the next drag, which cuts every wire it crosses; cut again, or Esc, cancels it. X over a Schematic is cut.")
        .operandi()
        .args(&[arg("value", ArgType::Choice(&["box", "lasso", "cut"]), N)])
        .example("operandi.graph.tool value:lasso")
        .ui(),
    script("operandi.graph.display", Items, "How Schematic nodes are drawn (node graph spec NG-75, NG-76a): display:compact draws each node as its name with bare dots on the edges facing its wires, and its other ports in a fan on hover; display:expanded draws every port on its own row. With node:<key>, expands or shrinks that one node on a compact page; one node is expanded at a time.")
        .operandi()
        .args(&[
            arg("display", ArgType::Choice(&["compact", "expanded", "toggle"]), N),
            opt("node", TEXT, N, None),
        ])
        .example("operandi.graph.display display:compact")
        .ui(),
    script("operandi.graph.orientation", Items, "Which way data flows on the rig Schematic (NG-44): horizontal, left to right, or vertical, top to bottom. Compact nodes' dots face their wires either way (NG-77). A user preference for the rigging domain.")
        .operandi()
        .args(&[arg("value", ArgType::Choice(&["horizontal", "vertical", "toggle"]), N)])
        .example("operandi.graph.orientation value:vertical")
        .ui(),
    script("operandi.graph.arrangeSafeZone", Items, "Sets the smallest gap Arrange leaves between Schematic nodes, in page units (NG-212f; default 24). A user preference: never saved in the scene, never an undo step.")
        .operandi()
        .args(&[arg("value", ArgType::Int, N)])
        .example("operandi.graph.arrangeSafeZone value:32")
        .ui(),
    script("operandi.graph.minimap", Items, "Shows or hides the Schematic's minimap, and sets where it sits (x,y in points from the canvas's top-left corner) and its size (NG-135a). A user preference: never saved in the scene, never an undo step. With no argument it toggles.")
        .operandi()
        .args(&[
            opt("on", ArgType::Choice(&["true", "false", "toggle"]), N, None),
            opt("at", TEXT, N, None),
            opt("size", TEXT, N, None),
        ])
        .example("operandi.graph.minimap on:toggle")
        .ui(),
    script("operandi.graph.centerView", Items, "Centres the view of the Schematic last used on a page point, x,y in page units (NG-150, NG-152a): what a minimap click records. Never an undo step.")
        .operandi()
        .args(&[arg("center", TEXT, N)])
        .example("operandi.graph.centerView center:120,40")
        .ui(),
    script("operandi.graph.pinSelection", Items, "Pins or unpins the nodes selected on the Schematic panel last used, so Arrange leaves them where they are (NG-212e): P over a Schematic. Runs operandi.graph.pin for them.")
        .operandi()
        .ui(),
    script("operandi.graph.portLinks", Items, "Shows or hides the dashed links between a nodegraph port's instances on the Schematic (NG-127d). A view setting: never saved in the scene, never an undo step.")
        .operandi()
        .args(&[arg("value", ArgType::Choice(&["on", "off", "toggle"]), N)])
        .example("operandi.graph.portLinks value:off")
        .ui(),
    script("operandi.graph.newWindow", Items, "Opens another Schematic window at the level of the panel last used, with Follow selection off, so it keeps that level.")
        .operandi()
        .ui(),
    script("operandi.graph.panels", Items, "Says in the status line which Schematic panels exist: where each is shown, its level and page, and whether it follows the selection.")
        .operandi()
        .ui(),
];
