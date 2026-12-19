# Node graphs in Operandi: overview

**Status: merged as the start of the spec (#1284).** Draft 10, 2026-12-13.
Jason decided the group A questions (page 07); the rest are Sylvain's
calls, open to change. Where it disagrees with Jason's specs, his specs
win.

Start here. This page says in one place what the node graph
specification is for, what it decides, and where each part is. The
details are in pages 01 to 06; the open questions are in page 07; an
interactive mockup is in `mockup/`.

Written by Sylvain with Claude Code, from Operandi's code and public docs
on upstream `main`. It was written without Jason's private specs (RG, SC,
NE, NM, MO, TP): **where they disagree, his specs win** until we've talked.

---

## What a node graph is

A node graph is a chain of operations that leads to a result, drawn as
boxes (**nodes**) joined by **wires**. Each node takes values in through
its **input ports**, does one thing, and passes the result out through its
**output ports**. Operandi already has two:

- the **rig Schematic**, where channels drive other channels through
  constraints and modifiers;
- the **material node editor**, where textures and maths build a surface.

They were built separately and work differently: different menus,
different meanings for Delete, untyped ports on one side, no settings on
the nodes on the other. This specification gives them **one model, one
look and one way of working**, and opens the same canvas to two new uses:
**procedural modelling** (the Mesh Stack as a graph) and **tool presets**
built as a graph.

## The main ideas

1. **A graph is a view, never a copy.** The data lives where it already
   lives (rig pieces, Shader Tree layers, the Mesh Stack, preset
   recipes). The graph is rebuilt from it; only where boxes sit (layout)
   belongs to the graph. *(NG-01, NG-40)*
2. **A node is a view of one target.** It references an item (or a
   record that has channels, like a rig piece or a stack step) and a
   **port map** of the channels it works on, which the user builds: they
   pick only the channels the node needs, each as an input (the graph
   drives it) or an output (the graph reads it). Channel ports are generic:
   they read and edit `target.channel` exactly as Properties does. Ports
   that aren't channels (a mesh, a shader) are the domain's. The graph
   only ever edits own values; driven values are computed by the domain
   and never written back. Each domain says which targets its nodes may
   reference. *(NG-14..19)*
3. **Every port is typed.** Values (`number`, `vector3`, `color3`,
   `matrix`…) and, for some domains, whole pieces of data (`mesh`,
   `selection`, `falloff`, `tool`). The type decides what can connect,
   and shows on the canvas by colour and shape. *(NG-21, NG-21a, NG-110)*
4. **Composed values connect whole or part by part.** A vector, colour or
   matrix port can be opened to wire `x`, `y` or `z` separately, with a
   switch on the port. *(NG-27..29c, NG-120..124, NG-190..192)*
5. **Domains own the meaning.** Each kind of graph (rigging, materials,
   mesh, tool) says what its nodes are, what a wire is in its data, and
   when it computes. The canvas, the gestures and the commands are shared.
   *(NG-02, NG-62, page 05)*
6. **Levels and pages.** A level is one graph (the rig, one material, one
   mesh's stack, one preset); a node can open another level. A page shows
   part of a level with its own layout. Removing from a page is never
   deleting. *(NG-50..52)*
7. **The same gesture means the same thing everywhere.** One Add menu
   with search, drag to connect, Delete always deletes data (never a scene
   item), refusals always say why. *(page 04)*
8. **Horizontal or vertical, as the user prefers.** Positions are stored
   along and across the flow, so the orientation is a user preference
   that turns the graph 90° without touching the file. Compact nodes
   (name and dots) draw each wire from the side facing the other node,
   so both arrangements can mix in one graph. *(NG-40a, NG-44, NG-75..79)*
9. **Groups organise.** A group holds a set of nodes as one box, with
   input ports that bring values in (seen by every node inside) and
   output ports that send results out (seen by the group's neighbours).
   Wires only cross a group's edge through its ports. Cmd+G groups the
   selection; Ctrl+drag (Cmd on macOS) adds a node or takes one out, and the
   wires are rerouted through the ports. Grouping, ungrouping and moving
   nodes in or out never change a result. *(NG-53..59b, NG-125..129,
   NG-215..219)*
10. **Nodegraph ports carry a value across the surface.** Drop a wire
   from an output on the background to make a named port; drop a wire
   from an input to pick one. One receiving instance, any number of
   giving ones; local or global, never usable outside the group that
   holds it. The domain still stores ordinary wires. *(NG-64..69)*
11. **Every gesture and every button is a command.** One shared
   `graph.*` set, recorded with explicit values, one undo step per
   gesture, usable from scripts, macros and the MCP bridge, and any
   button can be remapped to a key through the Input Map. *(page 06)*

## The four domains

| Domain | One level is | Exists as a graph today? |
|---|---|---|
| **Rigging** | The scene's rig | Yes (rig Schematic) |
| **Materials** | One Material Group, or one node material graph | Yes (material board) |
| **Mesh** | One mesh item's Mesh Stack | No: the stack exists as a list |
| **Tool** | One tool preset | No: presets exist as a table |

A tool and its Mesh Stack step share one node kind, so a chain can move
between direct modelling (applied once) and procedural modelling (kept
live). *(NG-300, NG-301)*

## The pages

| Page | What it covers | Rules |
|---|---|---|
| [01 Inventory](01-inventory.md) | What the code and docs do today; how the graphs compare | (facts) |
| [02 Glossary and data model](02-glossary-data-model.md) | Words; nodes, targets and port maps, typed ports, composed ports, wires, layout, levels, pages, groups, nodegraph ports | NG-01..69 |
| [03 Canvas and drawing](03-canvas-drawing.md) | One canvas, level of detail, nodes and states, port shapes, the composed switch, wires, stubs | NG-70..139 |
| [04 Interaction](04-interaction.md) | Moving around, selecting, adding, connecting, delete / remove / hide, arranging, editing, links, keys, undo | NG-140..249 |
| [05 Domains](05-domains.md) | What rigging, materials, mesh and tool each add | NG-250..349 |
| [06 Commands and scripting](06-commands-scripting.md) | Addresses, the `graph.*` commands, the query, old commands, scripts, tests | NG-350..449 |
| [07 Open questions](07-open-questions.md) | The question still open (Q36), Jason's group A decisions, and every decision made so far | Q1..Q49 |
| [Mockup](mockup/node-graph-mockup.html) | Interactive HTML mockup of the canvas and its gestures; open it in a browser | (illustrates 03, 04, 06) |
| [Mesh Stack mockup](mockup/mesh-stack-mockup.html) | Draft for discussion: tabs with follow selection, Mesh Stack graphs with free layout, one Add menu, the order made by wires, one toolbar for every domain, stacks unfolding and editable on the rig page; its Spec notes list rules S1–S13 settled with Sylvain | (proposes additions to 03, 04, 05) |

## How it fits with what's planned

- **One Schematic** (docs/ONE_SCHEMATIC_HANDOFF.md) is already moving both
  graphs onto one shared canvas (`node_canvas`), with a breadcrumb and
  levels. This spec describes where that canvas ends up; it doesn't
  replace the plan's steps.
- **NODE_EDITING_PLAN.md** and **MATERIALX_GRAPHS.md** are the material
  side's existing plans; page 05's Materials section follows them.
- Where this spec changes current behaviour (left-drag draws a marquee
  instead of panning, one meaning for Delete, typed rig ports), the
  change is flagged and listed in page 07.

## What's provisional

Everything marked *provisional* in the pages: exact colours and sizes,
default keys, command names, the type list. The rules (typed ports, one
model, views not copies, gestures as commands) are the parts to agree on
first.
