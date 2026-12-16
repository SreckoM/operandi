"""Manual, non-destructive checkpoint for Layout 2025's Python 2.7 host."""
from __future__ import print_function

import os
import re
import shutil
import struct
import tempfile
import uuid

import lwsdk

__author__ = "Operandi"
__version__ = "0.1"
__date__ = "2026-12-15"
__lwver__ = "2025"
__plugindesc__ = "Save fresh object and shot copies for Operandi"
__pluginname__ = "OperandiCheckpoint"


def _source(filename, extension):
    if not filename:
        raise ValueError("Save the object and scene before making a checkpoint.")
    if filename.startswith(":"):
        filename = "/" + filename[1:]
    filename = filename.replace("\\", "/")
    # PCore command strings are unquoted. Keep the filenames local and
    # literal, with no command separators, control bytes or path traversal.
    if (not os.path.isabs(filename) or filename.startswith("//") or
            not re.match(r"^(?:[A-Za-z]:)?/[A-Za-z0-9_./ -]+\Z", filename) or
            ".." in filename.split("/") or not filename.lower().endswith(extension)
            or not os.path.isfile(filename)):
        raise ValueError("Expected a saved local ASCII " + extension + " path.")
    return filename


def _selection():
    selected = list(lwsdk.LWInterfaceInfo().selected_items())
    if len(selected) != 1 or lwsdk.LWItemInfo().type(selected[0]) != lwsdk.LWI_OBJECT:
        raise ValueError("Select one saved mesh object.")
    obj = selected[0]
    path = _source(lwsdk.LWObjectInfo().filename(obj), ".lwo")
    scene = _source(lwsdk.LWSceneInfo().filename, ".lws")
    return path, scene, "%08x" % int(obj)


def _save(command, path):
    if os.path.lexists(path):
        raise ValueError("Checkpoint destination is occupied.")
    if lwsdk.command(command + " " + path.replace("\\", "/")) != 1:
        raise ValueError(command + " failed.")
    if not os.path.isfile(path) or os.path.islink(path):
        raise ValueError("No file written by " + command + ".")


def _validate_object(path):
    with open(path, "rb") as src:
        header = src.read(12)
        size = os.fstat(src.fileno()).st_size
    if (size <= 12 or header[:4] != b"FORM" or header[8:] != b"LWO3" or
            struct.unpack(">I", header[4:8])[0] != size - 8):
        raise ValueError("Expected a complete LWO3 copy.")


def _resolve(path, scene):
    if os.path.isabs(path):
        return path
    if b".." in path.split(b"/") or b":" in path:
        raise ValueError("Unsafe relative reference.")
    directory = os.path.dirname(scene).encode("ascii")
    candidates = [os.path.join(folder, path) for folder in (directory, os.path.dirname(directory))]
    found = set(os.path.normpath(p) for p in candidates if os.path.isfile(p))
    if len(found) != 1:
        raise ValueError("Missing or ambiguous relative object reference.")
    return found.pop().replace(b"\\", b"/")


def _stage(raw, old, new, selected, scene):
    # Never reinterpret an animation, plug-in payload or embedded string.
    if not raw.startswith((b"LWSC\n8\n", b"LWSC\r\n8\r\n")):
        raise ValueError("Save the scene in the 2025 format.")
    if b"\0" in raw or re.search(br"\r(?!\n)", raw):
        raise ValueError("Unsupported scene line endings or embedded NUL.")
    result = []
    found = False
    ids = set()
    plugin = False
    depth = 0
    for line in raw.split(b"\n"):
        token = (line.split(None, 1) or [b""])[0]
        if plugin:
            plugin = token != b"EndPlugin"
        elif token == b"{":
            depth += 1
        elif token == b"}":
            depth -= 1
            if depth < 0:
                raise ValueError("Unbalanced scene data.")
        elif depth == 0 and token == b"Plugin":
            plugin = True
        elif depth == 0 and token.startswith(b"LoadObject"):
            match = re.match(br"^LoadObjectLayer +[1-9][0-9]* +(1[0-9A-Fa-f]{7}) +([^\r\n]+)\r?\Z", line)
            if not match or match.group(1).lower() in ids:
                raise ValueError("Ambiguous object identity.")
            key = match.group(1).lower()
            ids.add(key)
            source = match.group(2)
            mac = source.startswith(b":")
            path = b"/" + source[1:] if mac else source
            path = path.replace(b"\\", b"/")
            if _resolve(path, scene) == old.encode("ascii"):
                replacement = (":" + new[1:] if new.startswith("/") else new).encode("ascii")
                line = line[:match.start(2)] + replacement + line[match.end(2):]
                found |= key == selected.encode("ascii")
        result.append(line)
    if not found or depth or plugin:
        raise ValueError("Could not verify selected object in the saved scene.")
    return b"\n".join(result)


def _publish(src, dst):
    # Link creation fails if a file already exists. Windows rename also
    # refuses existing destinations, unlike POSIX rename.
    if os.name == "nt":
        os.rename(src, dst)
    else:
        os.link(src, dst)


def checkpoint():
    old, scene, selected = _selection()
    token = "-checkpoint-" + uuid.uuid4().hex
    obj = old[:-4] + token + ".lwo"
    shot = scene[:-4] + token + ".lws"
    if os.path.lexists(obj) or os.path.lexists(shot):
        raise ValueError("Choose a fresh checkpoint.")
    # Reserve private directories before issuing commands that can overwrite.
    # Publish only after checking both copies. The shot is published last.
    temps = []
    try:
        for path in (old, scene):
            temps.append(tempfile.mkdtemp(prefix="Operandi-", dir=os.path.dirname(path)))
        copy = os.path.join(temps[0], "Object.lwo")
        raw = os.path.join(temps[1], "Raw.lws")
        staged = os.path.join(temps[1], "Shot.lws")
        _save("SaveObjectCopy", copy)
        _validate_object(copy)
        _save("SaveSceneCopy", raw)
        if _selection() != (old, scene, selected):
            raise ValueError("Selection changed while saving.")
        with open(raw, "rb") as src:
            patched = _stage(src.read(), old, obj, selected, scene)
        with open(staged, "wb") as dst:
            dst.write(patched)
            dst.flush()
            os.fsync(dst.fileno())
        _publish(copy, obj)
        _publish(staged, shot)
        return obj, shot
    finally:
        for directory in temps:
            shutil.rmtree(directory, ignore_errors=True)


class OperandiCheckpoint(lwsdk.IGeneric):
    def __init__(self, context):
        super(OperandiCheckpoint, self).__init__()

    def process(self, generic_access):
        try:
            obj, shot = checkpoint()
        except Exception as error:
            lwsdk.LWMessageFuncs().error("Operandi checkpoint failed", str(error))
            return lwsdk.AFUNC_OK
        lwsdk.LWMessageFuncs().info(obj, shot)
        return lwsdk.AFUNC_OK


ServerTagInfo = [("Operandi Checkpoint", lwsdk.SRVTAG_USERNAME | lwsdk.LANGID_USENGLISH)]
ServerRecord = {lwsdk.GenericFactory(__pluginname__, OperandiCheckpoint): ServerTagInfo}

if __name__ == "operandi_once":
    obj, shot = checkpoint()
    lwsdk.LWMessageFuncs().info(obj, shot)
