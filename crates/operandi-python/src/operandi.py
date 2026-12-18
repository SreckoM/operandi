# SPDX-License-Identifier: MIT
# Copyright (c) 2026 the Operandi contributors. Part of the kit SDK; see
# LICENSE-SDK at the repository root.
"""Operandi scripting.

Every call goes through the same commands as the command line, menus and
the MCP bridge, so whatever a script does a person could type.

    import operandi
    operandi.run("operandi.time.set frame:12")
    with operandi.undo_group("Bounce"):
        operandi.run("transform.channel name:pos.Y value:2")
        operandi.run("operandi.key.set channels:1:pos.Y")
    print(operandi.query("operandi.anim.query"))
"""

import contextlib as _contextlib
import json as _json

import _operandi


class CommandError(Exception):
    """A command refused or failed; the message is the command's own."""


def _line(command, args):
    if not args:
        return command
    parts = [command]
    for key, value in args.items():
        if isinstance(value, bool):
            value = "true" if value else "false"
        elif isinstance(value, (list, dict)):
            value = _json.dumps(value, separators=(",", ":"))
        value = str(value)
        if any(c.isspace() for c in value) or value == "":
            value = "{" + value + "}"
        parts.append(f"{key}:{value}")
    return " ".join(parts)


def run(command, check=True, **args):
    """Runs a command line, e.g. run("operandi.time.set frame:12") or
    run("operandi.time.set", frame=12).

    Returns True, or the command's answer text for a line that answers.
    A command that refuses or fails raises CommandError with its own
    message; with check=False it returns False instead.
    """
    ok, text = _operandi.call("run", _line(command, args))
    if not ok:
        if check:
            raise CommandError(text)
        return False
    return True if text is None else text


def query(command, **args):
    """Runs a query (it changes nothing) and returns its answer: a Python
    value for a JSON answer, else the text. Raises CommandError when the
    line isn't a query or the query fails."""
    ok, text = _operandi.call("query", _line(command, args))
    if not ok:
        raise CommandError(text)
    try:
        return _json.loads(text)
    except (TypeError, ValueError):
        return text


@_contextlib.contextmanager
def undo_group(name="Script"):
    """Every undo step the block makes becomes one, named name. Groups
    nest: only the outermost one makes the step."""
    ok, text = _operandi.call("group_begin", name)
    if not ok:
        raise CommandError(text)
    try:
        yield
    finally:
        _operandi.call("group_end", "")


def mesh_get(item=None, flat=False):
    """A mesh item's points and polygons (item space, metres) as
    {"item", "points", "polygons"}. points is a list of (x, y, z), or with
    flat=True one memoryview of doubles x0, y0, z0, x1, ..."""
    ok, found, points, polygons = _operandi.mesh_get(item, flat)
    if not ok:
        raise CommandError(found)
    if flat:
        points = memoryview(points).cast("d")
    return {"item": found, "points": points, "polygons": polygons}


def mesh_set(points, polygons=None, item=None, materials=None, parts=None, kinds=None, uvs=None, weights=None, colors=None, morphs=None, creases=None):
    """Sets a mesh item's points, and its polygons when given, as one undo
    step. points: a list of (x, y, z), or any buffer of doubles (array("d"),
    a memoryview) holding x0, y0, z0, x1, ... polygons: lists of point
    indices. Points alone must keep the point count.

    Per-polygon data, in the same step and the same shapes as a Python
    Mesh Op's Mesh: materials and parts (one name or None per polygon;
    a None material is Default, or the polygon's own when only points are
    given; a None part is no part; each new material tag shows in the
    Shader Tree), kinds ("face", "subdiv", "curve" ... per polygon), uvs ({map name: per polygon a list of (u, v)
    per corner, or None}), weights / colors / morphs ({map name: {point
    index: value}}) and creases ([(a, b, weight), ...]). Each one given
    replaces what the mesh had of that kind."""
    data = {k: v for k, v in (
        ("materials", materials), ("parts", parts), ("kinds", kinds),
        ("uvs", uvs), ("weights", weights), ("colors", colors),
        ("morphs", morphs), ("creases", creases)) if v is not None}
    for key in ("weights", "colors", "morphs"):
        if key in data:
            # JSON object keys are text; point indices go as strings.
            data[key] = {m: {str(p): v for p, v in d.items()}
                         for m, d in data[key].items()}
    encoded = _json.dumps(data) if data else None
    ok, text = _operandi.mesh_set(points, polygons, item, encoded)
    if not ok:
        raise CommandError(text)


def put_items(entries, label="Put Items", instances=False):
    """Creates and changes many items as one undo step and returns their
    ids, in order. Much faster than one command per item for a bridge
    bringing a whole file in. Each entry is a dict:
    item (an id to change; left out makes a new item), kind ("mesh" or
    "group"), name, parent (an id, or "root"), parent_entry (the index of
    an earlier or later entry in this list), points and polygons (as for
    mesh_set), or weld instead of them: {"positions": x, y, z per loop
    corner as array("f"), "indices": array("i"), "faces": array("i") face
    id per loop (left out: triangles), "scale": 1.0, "z_up_to_y_up":
    False}, welded into shared points by Operandi; material (every
    polygon's material tag), tags ({type: value}; "" removes), visible,
    position, rotation (radians, XYZ order) and scale ([x, y, z] each),
    instance_of (a mesh item's id) or instance_of_entry (an entry's
    index): the item becomes a Mesh Instance showing that mesh;
    mesh_from or mesh_from_entry instead: it gets its own copy of that
    mesh (normals, hard edges, UVs), which later edits don't share.
    instances=True finds copies among the entries' meshes (the same
    polygons, the points turned, moved, scaled or mirrored) and makes them
    instances of the first, placed by position, rotation and scale.
    Any problem refuses the whole call."""
    ok, text = _operandi.put_items(label, list(entries), instances)
    if not ok:
        raise CommandError(text)
    return [int(i) for i in text.split()] if text else []


def cloud_set(points, rotations=None, scales=None, item=None):
    """Makes mesh item `item` (default the active item) a points-only
    cloud for Replicators, as one undo step: points (x, y, z) place the
    copies, rotations (x, y, z angles in radians, as item rotations) and
    scales ((x, y, z), or one number for a uniform scale) give each copy
    its own turn and size, one per point. Point a Replicator's Point
    Source at the item to place copies there; rewriting a cloud with as
    many points keeps each copy's random values."""
    args = {"points": [list(p) for p in points]}
    if item is not None:
        args["item"] = item
    if rotations is not None:
        args["rotations"] = [list(r) for r in rotations]
    if scales is not None:
        args["scales"] = [s if isinstance(s, (int, float)) else list(s)
                          for s in scales]
    run("operandi.cloud.set", **args)


def _item_ids():
    return {i["id"] for i in items()}


def import_file(path):
    """Adds the meshes of an interchange file (OBJ, STL, glTF/GLB, PLY,
    FBX, Alembic, 3MF, USD ...) to the open scene as one undo step, as
    File > Import does but without a dialog, and returns the new items'
    ids. The new items become the item selection."""
    before = _item_ids()
    run("operandi.scene.import", filename=str(path))
    return sorted(_item_ids() - before)


def export_file(path, format=None):
    """Writes the scene to an interchange file as File > Export does (the
    format from format, e.g. "obj", "glb", "fbx", "usd", or from the
    file's extension). The document keeps its own file name and saved
    state."""
    args = {"filename": str(path)}
    if format is not None:
        args["format"] = format
    run("scene.saveAs", **args)


def select_items(ids, mode="set"):
    """Selects items by id for Merge Meshes, Parent to Group Locator or
    Delete: mode "set" makes them the item selection (the first one
    primary), "add" adds them, "remove" takes them out, "toggle" flips
    each. One step for the whole list."""
    ids = list(ids)
    with undo_group("Select Items"):
        if mode == "set":
            run("select.item")
            mode = "add"
        # Added last-to-first, so the first id ends up primary.
        for item in (reversed(ids) if mode == "add" else ids):
            run("select.item", item=item, mode=mode)


def create_item(type, name=None, parent=None, position=None, rotation=None, scale=None):
    """Adds an item of `type` (a key from command_help item.create, e.g.
    "mesh", "locator", "camera", "light.area") and returns its id, as one
    undo step: named `name`, under `parent` (an item id; None: the scene
    root) and with its local position (m), rotation (radians, XYZ) and
    scale given as (x, y, z). The new item is selected, as Add Item
    leaves it."""
    before = _item_ids()
    with undo_group("Create Item"):
        run("item.create", type=type)
        new = [i for i in items() if i["id"] not in before]
        if not new:
            raise CommandError(f"item.create {type} made no item")
        chosen = [i for i in new if i.get("selected")] or new
        entry = max(chosen, key=lambda i: i["id"])
        item = entry["id"]
        if name is not None:
            run("item.name", name=name)
        if entry.get("parent") != parent:
            args = {"item": item, "keep_position": False}
            if parent is not None:
                args["parent"] = parent
            run("item.parent", **args)
        transform = {k: list(v) for k, v in (
            ("translation", position), ("rotation", rotation),
            ("scale", scale)) if v is not None}
        if transform:
            run("item.transform", item=item, **transform)
    return item


def undo(steps=1):
    """Undoes the last step (or `steps` steps), as Edit > Undo does.
    Returns True; raises CommandError when there is nothing to undo."""
    for _ in range(steps):
        run("app.undo")
    return True


def redo(steps=1):
    """Redoes the last undone step (or `steps` steps), as Edit > Redo.
    Returns True; raises CommandError when there is nothing to redo."""
    for _ in range(steps):
        run("app.redo")
    return True


def set_time(frame):
    """Goes to a frame (not an undo step)."""
    run("operandi.time.set", frame=frame)


def set_channel(item, name, value):
    """Sets an item channel such as pos.Y, rot.X or scl.Z (one undo step;
    Auto Key keys it when on)."""
    run("transform.channel", name=name, value=value, item=item)


def set_key(item, *names):
    """Keys the named channels of item at the current time."""
    run("operandi.key.set", channels=",".join(f"{item}:{n}" for n in names))


# -- items and tags ----------------------------------------------------------

def items(tag=None, value=None):
    """Every item as a dict: id, name, kind, parent, visible, selected, tags. With
    tag, only items that have a tag of that type (with value, that value)."""
    args = {}
    if tag is not None:
        args["tag"] = tag
    if value is not None:
        args["value"] = value
    return query("operandi.item.list", **args)


def tag(item, kind):
    """The item's tag of type kind ("" when it has none)."""
    answer = query("item.channel", item=item, name="tag:" + kind, value="?")
    return "" if answer is None else str(answer)


def tags(item):
    """Every tag of the item as {type: value}: its key/value metadata (set
    with set_tag, found with items(tag=..., value=...))."""
    for entry in items():
        if entry.get("id") == item:
            return dict(entry.get("tags") or {})
    raise ValueError("no item %r" % (item,))


def set_tag(item, kind, value):
    """Sets the item's tag of type kind; "" removes it (one undo step)."""
    value = str(value)
    if value == "" and tag(item, kind) == "":
        return
    run("item.channel", item=item, name="tag:" + kind, value=value)


def scene_snapshot(geometry=None, time=None, lxo=False, transforms=False, matrices=None):
    """The evaluated scene for a bridge to an outside renderer, as a dict:
    time, render size, render camera, every mesh (id, name, parent, visible,
    world, revision), materials by tag, lights, Replicators as scatters and
    the environment. geometry: mesh ids (or "all") whose points, polygons,
    tags, UVs and normals come too. time: seconds, the scene at that moment
    (the document doesn't move). lxo: True adds "lxo", the records an LXO
    import kept for kits (plug-in materials, node graphs and settings).
    matrices: which scatters carry their copies' world rows: None or "all"
    (every one), "none", or scatter ids. Every scatter has a count and a
    revision, so a bridge that polls asks for rows only when one changed.
    transforms: True answers only where things are (camera, lights, meshes'
    id, visible and world), cheap enough for every tick."""
    if transforms:
        return query("operandi.scene.snapshot", transforms=True)

    args = {}
    if geometry is not None:
        if not isinstance(geometry, str):
            geometry = ",".join(str(int(g)) for g in geometry)
        args["geometry"] = geometry
    if time is not None:
        args["time"] = float(time)
    if lxo:
        args["lxo"] = True
    if matrices is not None:
        if not isinstance(matrices, str):
            matrices = ",".join(str(m) for m in matrices) or "none"
        args["matrices"] = matrices
    return query("operandi.scene.snapshot", **args)


def view_camera():
    """The active 3D view's eye, in the shape scene_snapshot() gives the
    render camera (world rows, horizontal fov, projection, ortho_width),
    with the view's aspect, size and name: for a bridge whose renderer
    follows the viewport. Only the app answers it."""
    return query("operandi.view.camera")

# -- kits (kit API 2, docs/KITS.md) ------------------------------------------

import collections as _collections
import importlib as _importlib
import itertools as _itertools
import sys as _sys
import threading as _threading
import time as _time

_kit_lock = _threading.Lock()
_kit_posted = {}     # kit id -> deque of functions waiting for their job
_kit_timers = {}     # kit id -> {timer id: Timer}
_kit_timer_ids = _itertools.count(1)
_kit_local = _threading.local()


class _Kit:
    """What a kit's start(kit) gets: its id, name and folders."""

    def __init__(self, id, name, folder, python_folder):
        self.id = id
        self.name = name
        self.folder = folder
        self.python_folder = python_folder

    def __repr__(self):
        return "Kit({!r})".format(self.id)


def _current_kit(kit):
    kit = kit or getattr(_kit_local, "kit", None)
    if not kit:
        raise CommandError("post() needs kit= outside a kit's own code")
    return kit


def post(fn, label="Kit", kit=None):
    """Runs fn() on Operandi's turn, as its own undo step named label.
    Any thread may post (a socket thread, a timer); fn itself may call
    everything in this module. Inside a kit's code kit= is known."""
    kit = _current_kit(kit)
    with _kit_lock:
        _kit_posted.setdefault(kit, _collections.deque()).append(fn)
    _operandi.kit_post(kit, label)


class _Timer:
    """every(): calls fn every `seconds` on Operandi's turn until stop()."""

    # A tick that waits this long (or 10 intervals, if longer) was lost:
    # its job never ran, and the timer would wait for it forever (Leo,
    # 2026-12-10: Octane stopped following until he reconnected). It is
    # handed over again. A tick that was only slow runs once all the same.
    LOST_AFTER = 5.0

    def __init__(self, kit, seconds, fn, label):
        self.kit, self.seconds, self.fn, self.label = kit, seconds, fn, label
        self._stop = _threading.Event()
        self._id = next(_kit_timer_ids)
        self._sequence = 0
        self._waiting_since = None
        self._thread = _threading.Thread(
            target=self._loop, name="operandi-kit-timer", daemon=True)

    def _loop(self):
        while not self._stop.wait(self.seconds):
            try:
                self._post_due(_time.monotonic())
            except Exception:
                pass  # one failed post mustn't end the timer

    def _post_due(self, now):
        with _kit_lock:
            if self._stop.is_set():
                return
            since = self._waiting_since
            if since is None:
                self._sequence += 1
            elif now - since < max(self.LOST_AFTER, 10 * self.seconds):
                return
            # An expired job retries the same tick. Never let it claim
            # another callback or a later tick from this timer.
            self._waiting_since = now
            ticket = (self._id, self._sequence)
        _operandi.kit_post(self.kit, self.label, ticket)

    def _tick(self, sequence):
        with _kit_lock:
            if (self._stop.is_set() or self._waiting_since is None
                    or sequence != self._sequence):
                return
            self._waiting_since = None
        _as_kit(self.kit, self.fn)

    def stop(self):
        self._stop.set()
        with _kit_lock:
            timers = _kit_timers.get(self.kit)
            if timers is not None:
                timers.pop(self._id, None)
                if not timers:
                    _kit_timers.pop(self.kit)


def kit_draw(item, shader=None, params=None, bounds=None, hide_box=False, kit=None):
    """Draws kit item `item` in the 3D view as a ray marched surface
    (docs/guide/src/kits/drawing.md). shader: WGSL defining
    kit_map(p) -> vec4 (distance, then linear RGB) and kit_dist(p) -> f32
    in the item's space, reading kit_params (vec4s); params: its numbers
    (a multiple of 4); bounds: ((x0, y0, z0), (x1, y1, z1)), the box that
    is marched; hide_box: don't draw the item's box. With params alone,
    only the numbers change (no recompile); with nothing, it stops
    drawing. Not an undo step, never saved. Only the kit's own items.
    Answers the shader's compile problem (None while there is none)."""
    kit = _current_kit(kit)
    if shader is None and bounds is None:
        mode = "clear" if params is None else "params"
        flat = None if params is None else [float(v) for v in params]
        ok, text = _operandi.kit_draw(kit, int(item), mode, None, flat)
    else:
        if shader is None or bounds is None:
            raise CommandError("kit_draw needs shader and bounds together")
        b = [float(v) for corner in bounds for v in corner]
        flat = [float(v) for v in (params or [])]
        ok, text = _operandi.kit_draw(kit, int(item), "set", str(shader), flat, b, bool(hide_box))
    if not ok:
        raise CommandError(text)
    return text


def kit_draw_status(item, kit=None):
    """The compile problem of kit item `item`'s drawing shader, or None
    (also None before the view has drawn it once)."""
    ok, text = _operandi.kit_draw(_current_kit(kit), int(item), "status")
    if not ok:
        raise CommandError(text)
    return text


def every(seconds, fn, label="Kit", kit=None):
    """Calls fn() every `seconds` (at least 0.05) on Operandi's turn, each
    call its own undo step named label. Returns a Timer; a kit's timers
    stop when it is turned off."""
    kit = _current_kit(kit)
    t = _Timer(kit, max(0.05, float(seconds)), fn, label)
    with _kit_lock:
        _kit_timers.setdefault(kit, {})[t._id] = t
    t._thread.start()
    return t


def _panel(panel):
    """A panel's full id: "<kit>.<panel>", or a bare panel id inside a
    kit's own code."""
    panel = str(panel)
    if "." not in panel:
        kit = getattr(_kit_local, "kit", None)
        if kit:
            panel = kit + "." + panel
    return panel


def panel_set(panel, key, value):
    """Sets a value of a kit's panel ([[panel]] in kit.toml); key "status"
    sets its status line ("Connected"). panel is "<kit>.<panel>", or just
    the panel's id inside the kit's own code."""
    if isinstance(value, bool):
        value = "true" if value else "false"
    run("operandi.kit.panelSet", panel=_panel(panel), key=key, value=str(value))


def panel_choices(panel, key, names):
    """Gives choice value key of a kit's panel the names in the list names
    (a renderer's passes, a colour config's views); the chosen one stays
    when it is still there."""
    run("operandi.kit.panelSet", panel=_panel(panel), key=str(key) + ".choices",
        value=_json.dumps([str(n) for n in names]))


def panel_hide(panel, keys):
    """Shows every value of a kit's panel but the ones in the list keys
    (a renderer's settings of another kernel); hidden values keep their
    values. An empty list shows them all."""
    run("operandi.kit.panelSet", panel=_panel(panel), key=".hidden",
        value=_json.dumps([str(k) for k in keys]))


def panel_get(panel, key=None):
    """A value of a kit's panel (a number, True/False, a choice's index or
    text); "status" is its status line. Without key, every value as a dict."""
    if key is None:
        return query("operandi.kit.panelGet", panel=_panel(panel))
    return query("operandi.kit.panelGet", panel=_panel(panel), key=key)


def _kit_module(kit):
    mod = _sys.modules.get(kit)
    if mod is None:
        raise CommandError("Kit {} isn't running".format(kit))
    return mod


def _as_kit(kit, call, *args, **kw):
    _kit_local.kit = kit
    try:
        return call(*args, **kw)
    finally:
        _kit_local.kit = None


def _kit_start(kit, name, folder, python_folder):
    if python_folder not in _sys.path:
        _sys.path.insert(0, python_folder)
    mod = _sys.modules.get(kit)
    mod = _importlib.reload(mod) if mod else _importlib.import_module(kit)
    start = getattr(mod, "start", None)
    if start is not None:
        _as_kit(kit, start, _Kit(kit, name, folder, python_folder))


def _kit_stop(kit):
    with _kit_lock:
        timers = _kit_timers.pop(kit, {})
        _kit_posted.pop(kit, None)
    for t in timers.values():
        t.stop()
    mod = _sys.modules.get(kit)
    stop = getattr(mod, "stop", None) if mod else None
    if stop is not None:
        _as_kit(kit, stop)


def _kit_command(kit, name, args_json):
    mod = _kit_module(kit)
    fn = getattr(mod, name, None)
    if fn is None:
        raise CommandError("Kit {} has no function {}".format(kit, name))
    _as_kit(kit, fn, **_json.loads(args_json))


def _kit_run_next(kit):
    with _kit_lock:
        queue = _kit_posted.get(kit)
        fn = queue.popleft() if queue else None
    if fn is not None:
        _as_kit(kit, fn)


def _kit_run_timer(kit, timer_id, sequence):
    with _kit_lock:
        timer = _kit_timers.get(kit, {}).get(timer_id)
    if timer is not None:
        timer._tick(sequence)
