"""Capture one selected mesh's evaluated skeleton in Layout 2025 Python 2.7."""
from __future__ import print_function

import hashlib
import json
import math
import os
import re
import shutil
import tempfile
import uuid

import lwsdk as lw

__author__ = "Operandi"
__version__ = "0.1"
__date__ = "2026-12-16"
__lwver__ = "2025"
__plugindesc__ = "Save a shot copy with sampled local joint motion for Operandi"
__pluginname__ = "OperandiSampleRig"

# Keep these in sync with interchange/lws/rig/sampled.rs. Bound both the
# length of the foreground operation and the eventual native key allocation.
MAX_FRAMES = 10000
MAX_JOINTS = 512
MAX_POSES = 64000
MAX_JSON = 16 * 1024 * 1024
MAX_SHOT = 64 * 1024 * 1024


def _local(raw, suffix):
    if not raw:
        raise ValueError("Choose a saved local " + suffix + " file.")
    path = raw.replace("\\", "/")
    if path.startswith(":"):
        path = "/" + path[1:]
    if (not os.path.isabs(path) or path.startswith("//") or
            not re.match(r"^(?:[A-Za-z]:)?/[A-Za-z0-9_./ -]+\Z", path) or
            ".." in path.split("/") or not path.lower().endswith(suffix)
            or not os.path.isfile(path) or os.path.islink(path)):
        raise ValueError("Use a saved local ASCII " + suffix + " file.")
    return path


def _shot():
    return _local(lw.LWSceneInfo().filename, ".lws")


def _selection():
    handles = list(lw.LWInterfaceInfo().selected_items())
    if len(handles) != 1 or lw.LWItemInfo().type(handles[0]) != lw.LWI_OBJECT:
        raise ValueError("Select exactly one saved mesh with bones.")
    return handles[0]


def _hash(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def _items(info, kind, owner=None):
    current = info.first(kind, owner)
    seen = set()
    while current:
        key = int(current)
        if key in seen:
            raise ValueError("Repeated scene item.")
        seen.add(key)
        yield current
        current = info.next(current)


def _references(raw, info, body):
    """Pin each saved top-level object ID to its active disk file. Never
    trust names in plug-in payloads as file references or edit sites."""
    if (not raw.startswith((b"LWSC\n8\n", b"LWSC\r\n8\r\n")) or
            len(raw) > MAX_SHOT or b"\0" in raw or re.search(br"\r(?!\n)", raw)):
        raise ValueError("Expected a saved LWSC 8 scene up to 64 MiB.")
    live = dict((int(o), o) for o in _items(info, lw.LWI_OBJECT))
    settings, objects, lines = {}, {}, []
    plugin, depth = False, 0
    for row in raw.split(b"\n"):
        parts = row.split(None, 1)
        word = parts[0] if parts else b""
        if plugin:
            plugin = word != b"EndPlugin"
        elif word == b"{":
            depth += 1
        elif word == b"}":
            depth -= 1
            if depth < 0:
                raise ValueError("Unbalanced scene block.")
        elif word == b"Plugin":
            plugin = True
        elif not depth and word in (b"FirstFrame", b"LastFrame", b"FramesPerSecond"):
            if word in settings or len(parts) != 2:
                raise ValueError("Ambiguous scene timing.")
            settings[word] = parts[1].strip()
        elif not depth and word.startswith(b"LoadObject"):
            m = re.match(br"^LoadObjectLayer +[1-9][0-9]* +(1[0-9A-Fa-f]{7}) +([^\r\n]+)\r?\Z", row)
            if not m:
                raise ValueError("Expected saved layer references with item IDs.")
            key = int(m.group(1), 16)
            if key in objects or key not in live:
                raise ValueError("Missing or repeated object in the shot copy.")
            path = _local(lw.LWObjectInfo().filename(live[key]), ".lwo")
            objects[key] = path
            # SaveSceneCopy can use relative paths from its temporary
            # folder. Bind the new copy to the actual selected shot's paths.
            target = ":" + path[1:] if path.startswith("/") else path
            row = row[:m.start(2)] + target.encode("ascii") + row[m.end(2):]
        lines.append(row)
    if plugin or depth or int(body) not in objects or len(settings) != 3:
        raise ValueError("Incomplete scene copy or missing selected mesh.")
    first, last = int(settings[b"FirstFrame"]), int(settings[b"LastFrame"])
    fps = float(settings[b"FramesPerSecond"])
    if not (0 < fps and abs(fps - lw.LWSceneInfo().framesPerSecond) < 1e-7):
        raise ValueError("Scene rate changed during capture.")
    if not 1 <= last - first + 1 <= MAX_FRAMES:
        raise ValueError("Choose a range of 1 to 10,000 frames.")
    return b"\n".join(lines), objects, first, last, fps


def _objects(objects):
    hashes = dict((p, _hash(p)) for p in set(objects.values()))
    return [dict(id=k, sha256=hashes[objects[k]]) for k in sorted(objects)]


def _go(scene, frame, rate):
    if _shot() != scene:
        raise ValueError("The active shot changed.")
    lw.command("GoToFrame " + str(frame))
    clock = lw.LWTimeInfo()
    if (_shot() != scene or clock.frame != frame or
            abs(clock.time - frame / float(rate)) > 1e-7):
        raise ValueError("Layout could not evaluate the requested frame.")
    return clock.time


def _vec(v):
    values = list(v)
    if len(values) != 3 or any(math.isnan(x) or math.isinf(x) for x in values):
        raise ValueError("Invalid bone transform.")
    return values


def _sample(scene, info, body, first, last, fps):
    bones = lw.LWBoneInfo()
    handles, joints = [], []
    for handle in _items(info, lw.LWI_BONE, body):
        handles.append(handle)
        if len(handles) > MAX_JOINTS or len(handles) * (last - first + 1) > MAX_POSES:
            raise ValueError("Limit the capture to 512 joints and 64,000 joint poses.")
        rest = _vec(bones.restParam(handle, lw.LWIP_POSITION))
        rest += _vec(bones.restParam(handle, lw.LWIP_ROTATION))
        rest.append(bones.restLength(handle))
        joints.append(dict(id=int(handle), parent=int(info.parent(handle)), rest=rest, keys=[]))
    if not joints:
        raise ValueError("The selected mesh has no bones.")
    clock = lw.LWTimeInfo()
    saved = int(clock.frame)
    if abs(clock.time - saved / float(fps)) > 1e-7:
        raise ValueError("Move the playhead to a whole frame before capture.")
    try:
        for frame in range(first, last + 1):
            time = _go(scene, frame, fps)
            for handle, joint in zip(handles, joints):
                if int(info.parent(handle)) != joint["parent"]:
                    raise ValueError("The bone hierarchy changed.")
                row = _vec(info.param(handle, lw.LWIP_POSITION, time))
                row += _vec(info.param(handle, lw.LWIP_ROTATION, time))
                row += _vec(info.param(handle, lw.LWIP_SCALING, time))
                if min(row[6:]) <= 0:
                    raise ValueError("Sampled bone scales must be positive.")
                joint["keys"].append(row)
    finally:
        if _shot() == scene:
            _go(scene, saved, fps)
    return joints


def _write(path, data):
    with open(path, "wb") as f:
        f.write(data)
        f.flush()
        os.fsync(f.fileno())


def _publish(source, destination):
    # Windows rename and POSIX hard-link creation refuse occupied paths.
    if os.name == "nt":
        os.rename(source, destination)
    else:
        os.link(source, destination)


def capture():
    scene, body, info = _shot(), _selection(), lw.LWItemInfo()
    root = os.path.dirname(scene)
    base = scene[:-4] + "-rig-" + uuid.uuid4().hex
    shot, samples = base + ".lws", base + ".json"
    if os.path.lexists(shot) or os.path.lexists(samples):
        raise ValueError("The generated filename is occupied.")
    work = tempfile.mkdtemp(prefix="Operandi-", dir=root)
    try:
        raw = os.path.join(work, "Source.lws")
        if lw.command("SaveSceneCopy " + raw.replace("\\", "/")) != 1:
            raise ValueError("Could not save a fresh scene copy.")
        if _shot() != scene or int(_selection()) != int(body) or os.path.islink(raw):
            raise ValueError("The selected shot changed.")
        with open(raw, "rb") as f:
            data, objects, first, last, fps = _references(f.read(MAX_SHOT + 1), info, body)
        initial = _objects(objects)
        joints = _sample(scene, info, body, first, last, fps)
        payload = dict(version=1, scene_sha256=hashlib.sha256(data).hexdigest(),
                       objects=initial, owner=int(body), first=first, last=last,
                       fps=fps, joints=joints)
        encoded = json.dumps(payload, allow_nan=False, separators=(",", ":")).encode("ascii")
        if len(encoded) > MAX_JSON or len(data) > MAX_SHOT:
            raise ValueError("Reduce the frame range or scene size.")
        staged, sidecar = os.path.join(work, "Shot.lws"), os.path.join(work, "Samples.json")
        _write(staged, data)
        _write(sidecar, encoded)
        if _shot() != scene or int(_selection()) != int(body) or initial != _objects(objects):
            raise ValueError("The shot or its objects changed during capture.")
        _publish(staged, shot)
        _publish(sidecar, samples)
        return shot, samples
    finally:
        shutil.rmtree(work, ignore_errors=True)


class OperandiSampleRig(lw.IGeneric):
    def __init__(self, context):
        super(OperandiSampleRig, self).__init__()

    def process(self, generic_access):
        try:
            shot, samples = capture()
        except Exception as error:
            lw.LWMessageFuncs().error("Operandi rig capture failed", str(error))
        else:
            lw.LWMessageFuncs().info(shot, samples)
        return lw.AFUNC_OK


ServerTagInfo = [("Operandi Sample Rig", lw.SRVTAG_USERNAME | lw.LANGID_USENGLISH)]
ServerRecord = {lw.GenericFactory(__pluginname__, OperandiSampleRig): ServerTagInfo}

if __name__ == "operandi_once":
    lw.LWMessageFuncs().info(*capture())
