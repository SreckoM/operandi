"""Opt-in observations for a saved LWO Link. Layout 2025, Python 2.7."""
from __future__ import print_function

import hashlib
import json
import os
import re
import sys
import tempfile
import uuid
try:
    from thread import get_ident
except ImportError:
    from _thread import get_ident

import lwsdk

__author__ = "Operandi"
__version__ = "0.1"
__date__ = "2026-12-16"
__lwver__ = "2025"
__plugindesc__ = "Manually observe one saved pair and share a fresh checkpoint"
__pluginname__ = "OperandiSyncWatch"

STATE = "_operandi_lwo_observation_v1"
HEX = re.compile(r"^[0-9a-f]{32}\Z")
MAX_EVENTS = 100000


def _source(raw, ext):
    if not raw:
        raise ValueError("Save the object and shot before observing them.")
    path = raw.replace("\\", "/")
    if path.startswith(":"):
        path = "/" + path[1:]
    if (not os.path.isabs(path) or path.startswith("//") or
            not re.match(r"^(?:[A-Za-z]:)?/[A-Za-z0-9_./ -]+\Z", path) or
            any(part in (".", "..") for part in path.split("/")) or
            not path.lower().endswith(ext) or os.path.islink(path) or not os.path.isfile(path)):
        raise ValueError("Use the original local ASCII " + ext + " file.")
    return path


def _files():
    items = list(lwsdk.LWInterfaceInfo().selected_items())
    if len(items) != 1 or lwsdk.LWItemInfo().type(items[0]) != lwsdk.LWI_OBJECT:
        raise ValueError("Select exactly one saved object.")
    obj = _source(lwsdk.LWObjectInfo().filename(items[0]), ".lwo")
    shot = _source(lwsdk.LWSceneInfo().filename, ".lws")
    return obj, shot, "%08x" % int(items[0])


def _watchers():
    info = lwsdk.LWItemInfo()
    count = 0
    for index in range(1, 1025):
        name = info.server(None, lwsdk.LWMASTER_HCLASS, index)
        if not name:
            return count
        if name == __pluginname__:
            count += 1
    raise ValueError("Could not verify the scene Master list.")


def _digest(path):
    if os.path.islink(path) or not os.path.isfile(path):
        raise ValueError("Missing or redirected source file.")
    h = hashlib.sha256()
    with open(path, "rb") as src:
        for block in iter(lambda: src.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def _key(path):
    return hashlib.sha256((path.lower() if os.name == "nt" else path).encode("ascii")).hexdigest()


def _write(path, data):
    if os.path.lexists(path):
        raise ValueError("Observation record already exists. Start a fresh observation.")
    fd, tmp = tempfile.mkstemp(prefix=".operandi-", dir=os.path.dirname(path))
    try:
        with os.fdopen(fd, "wb") as dst:
            dst.write(json.dumps(data, sort_keys=True).encode("ascii"))
            dst.flush()
            os.fsync(dst.fileno())
        if os.name == "nt":
            os.rename(tmp, path)  # Fails if the output already exists.
        else:
            os.link(tmp, path)
    finally:
        if os.path.lexists(tmp):
            os.unlink(tmp)


def _suffixes(path):
    stem, ext = os.path.splitext(os.path.basename(path))
    prefix = stem + "-checkpoint-"
    return set(name[len(prefix):-4] for name in os.listdir(os.path.dirname(path))
               if name.startswith(prefix) and name.endswith(ext.lower()) and
               HEX.match(name[len(prefix):-4]))


def _checkpoint(path, suffix):
    stem, ext = os.path.splitext(path)
    return _source(stem + "-checkpoint-" + suffix + ext.lower(), ext.lower())


def _peer(watch):
    path = watch.stem + ".lwack"
    if os.path.lexists(watch.stem + ".lwstop"):
        raise ValueError("Stopped in Operandi. Cancel this observation before starting again.")
    if os.path.islink(path) or not os.path.isfile(path):
        raise ValueError("Use Pair Selected Link in Operandi first.")
    with open(path, "rb") as src:
        raw = src.read(4097)
    if len(raw) > 4096:
        raise ValueError("Invalid observation acknowledgement.")
    data = json.loads(raw.decode("ascii"))
    if (set(data) != set(("version", "watch", "session", "link", "revision")) or
            data["version"] != 1 or data["watch"] != watch.invite["watch"] or
            not HEX.match(data["link"]) or not HEX.match(data["session"]) or
            not 0 < data["revision"] <= 0xffffffffffffffff):
        raise ValueError("The acknowledgement does not match this observation.")
    return data


class Watch(object):
    def __init__(self, state=None):
        # Removing the Master unloads its Python 2.7 module and clears the
        # globals used by its methods. Keep only plain data on sys and bind
        # it to the current invocation's methods each time.
        if state is not None:
            self.__dict__ = state
            return
        self.thread = get_ident()
        self.obj, self.shot, target = _files()
        token = uuid.uuid4().hex
        self.stem = self.shot[:-4] + "-watch-" + token
        self.invite = dict(version=1, watch=token, target=target,
                           object_key=_key(self.obj), shot_key=_key(self.shot),
                           object_sha=_digest(self.obj), shot_sha=_digest(self.shot))
        self.active = True
        self.events = 0
        self.peer = None
        self.boundaries = frozenset(int(getattr(lwsdk, name)) for name in (
            "LWEVNT_NOTIFY_SCENE_CLEAR_STARTING", "LWEVNT_NOTIFY_SCENE_LOAD_STARTING",
            "LWEVNT_NOTIFY_SCENE_SAVE_STARTING", "LWEVNT_NOTIFY_RENDER_STARTING",
            "LWEVNT_NOTIFY_ITEM_ADDED", "LWEVNT_NOTIFY_ITEM_REMOVING"))

    def verify(self):
        if (self.thread != get_ident() or
                _files() != (self.obj, self.shot, self.invite["target"]) or
                _digest(self.obj) != self.invite["object_sha"] or
                _digest(self.shot) != self.invite["shot_sha"]):
            raise ValueError("The source, thread or selection changed. Cancel and start again.")

    def end(self):
        if not self.active or _watchers() != 1:
            raise ValueError("Observation interrupted. Cancel and start again.")
        self.verify()
        peer = _peer(self)
        if not self.events:
            raise ValueError("No notifications yet. Select the linked object again.")
        # Do not infer a fresh checkpoint from its timestamp. Both names
        # must be absent at the instant the observation is frozen.
        self.before = _suffixes(self.obj) | _suffixes(self.shot)
        self.peer = peer
        self.active = False

    def share(self):
        if self.active or self.peer is None:
            raise ValueError("End the observation before making the checkpoint.")
        if _watchers():
            raise ValueError("Remove the Operandi Sync Watch Master before making the checkpoint.")
        self.verify()
        if _peer(self) != self.peer:
            raise ValueError("The paired application session changed.")
        fresh = (_suffixes(self.obj) | _suffixes(self.shot)) - self.before
        if len(fresh) != 1:
            raise ValueError("Expected exactly one new Operandi Checkpoint since End Observation.")
        suffix = next(iter(fresh))
        obj = _checkpoint(self.obj, suffix)
        shot = _checkpoint(self.shot, suffix)
        # A mistakenly saved scene Master must not travel in the new shot.
        with open(shot, "rb") as src:
            if any(__pluginname__.encode("ascii") in line for line in src):
                raise ValueError("Checkpoint contains the observer. Remove it and start again.")
        data = dict(peer=self.peer, events=self.events, checkpoint=suffix,
                    object_sha=_digest(obj), shot_sha=_digest(shot))
        self.verify()
        _write(self.stem + ".lwnote", data)


class OperandiSyncWatch(lwsdk.IMaster):
    def __init__(self, context):
        super(OperandiSyncWatch, self).__init__()
        self.type = lwsdk.LWMAST_SCENE

    def flags(self):
        return lwsdk.LWMASTF_RECEIVE_NOTIFICATIONS

    def event(self, access):
        # No command, SDK scene access, payload, file I/O or network here.
        watch = getattr(sys, STATE, None)
        if type(watch) is not dict or not watch.get("active"):
            return 0.0
        try:
            if get_ident() != watch["thread"] or watch["events"] >= MAX_EVENTS:
                watch["active"] = False
                return 0.0
            if not hasattr(access, "eventCode"):
                access = lwsdk.LWMasterAccess(access)
            if int(access.eventCode) in watch["boundaries"]:
                watch["active"] = False
            else:
                watch["events"] += 1
        except Exception:
            watch["active"] = False
        return 0.0


def _action(name):
    state = getattr(sys, STATE, None)
    if name == "start":
        if state is not None:
            raise ValueError("Cancel the active observation first.")
        if _watchers() != 1:
            raise ValueError("Attach exactly one Operandi Sync Watch scene Master first.")
        watch = Watch()
        path = watch.stem + ".lwobs"
        _write(path, watch.invite)
        setattr(sys, STATE, watch.__dict__)
        return "Pair this observation in Operandi", path
    if state is None:
        raise ValueError("No active observation in this Layout session.")
    if type(state) is not dict:
        # An observation started by the older plug-in may only be cancelled.
        if name != "cancel":
            raise ValueError("Cancel the previous observation and start again.")
        state = vars(state)
    watch = Watch(state)
    if name == "end":
        watch.end()
        return ("Observation ended. Remove the Operandi Sync Watch Master.",
                "Run Operandi Checkpoint once, then Operandi Share Checkpoint.")
    if name == "share":
        watch.share()
        delattr(sys, STATE)
        return "Checkpoint shared", "Choose Check for Updates in Operandi."
    if name == "cancel":
        watch.active = False
        delattr(sys, STATE)
        path = watch.stem + ".lwstop"
        if not os.path.lexists(path):
            _write(path, {"stopped": True})
        return "Observation cancelled", "Remove the Operandi Sync Watch Master."
    raise ValueError("Unknown observation action.")


class _Button(lwsdk.IGeneric):
    def __init__(self, context):
        super(_Button, self).__init__()

    def process(self, access):
        try:
            first, second = _action(self.action)
            lwsdk.LWMessageFuncs().info(first, second)
        except Exception as error:
            lwsdk.LWMessageFuncs().error("Operandi observation", str(error))
        return lwsdk.AFUNC_OK


class OperandiStartObservation(_Button):
    action = "start"


class OperandiEndObservation(_Button):
    action = "end"


class OperandiShareCheckpoint(_Button):
    action = "share"


class OperandiCancelObservation(_Button):
    action = "cancel"


def _tag(name):
    return [(name, lwsdk.SRVTAG_USERNAME | lwsdk.LANGID_USENGLISH)]


ServerRecord = {
    lwsdk.MasterFactory(__pluginname__, OperandiSyncWatch): _tag("Operandi Sync Watch"),
    lwsdk.GenericFactory("OperandiStartObservation", OperandiStartObservation): _tag("Operandi Start Observation"),
    lwsdk.GenericFactory("OperandiEndObservation", OperandiEndObservation): _tag("Operandi End Observation"),
    lwsdk.GenericFactory("OperandiShareCheckpoint", OperandiShareCheckpoint): _tag("Operandi Share Checkpoint"),
    lwsdk.GenericFactory("OperandiCancelObservation", OperandiCancelObservation): _tag("Operandi Cancel Observation"),
}

