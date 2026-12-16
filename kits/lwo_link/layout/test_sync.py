"""Unit tests for the opt-in companion. The mock SDK has no command API."""
import importlib.util
import json
import os
from pathlib import Path
import sys
import tempfile
import threading
import types
import unittest
from unittest import mock


def read(path):
    return json.loads(path.read_text(encoding="ascii"))


class Observation(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.obj = self.root / "My Object.lwo"
        self.shot = self.root / "Scene.lws"
        self.obj.write_bytes(b"original object")
        self.shot.write_bytes(b"original shot")
        self.selected = [0x1000000a]
        self.servers = ["Another", "OperandiSyncWatch"]
        self.messages = []
        sdk = types.ModuleType("lwsdk")
        sdk.IMaster = sdk.IGeneric = object
        sdk.MasterFactory = sdk.GenericFactory = lambda name, cls: name
        sdk.SRVTAG_USERNAME = sdk.LANGID_USENGLISH = 1
        sdk.AFUNC_OK, sdk.LWI_OBJECT, sdk.LWMAST_SCENE, sdk.LWMASTF_RECEIVE_NOTIFICATIONS = range(4)
        sdk.LWMASTER_HCLASS = "MasterHandler"
        for index, name in enumerate(("SCENE_CLEAR_STARTING", "SCENE_LOAD_STARTING",
                                      "SCENE_SAVE_STARTING", "RENDER_STARTING",
                                      "ITEM_ADDED", "ITEM_REMOVING")):
            setattr(sdk, "LWEVNT_NOTIFY_" + name, index + 1)
        sdk.LWItemInfo = lambda: types.SimpleNamespace(type=lambda item: 1, server=self.server)
        sdk.LWInterfaceInfo = lambda: types.SimpleNamespace(selected_items=lambda: self.selected)
        sdk.LWObjectInfo = lambda: types.SimpleNamespace(filename=lambda item: str(self.obj))
        sdk.LWSceneInfo = lambda: types.SimpleNamespace(filename=str(self.shot))
        sdk.LWMessageFuncs = lambda: types.SimpleNamespace(
            info=lambda a, b: self.messages.append((a, b)),
            error=lambda a, b: self.messages.append(("error", b)))
        self.sdk = sdk
        self.load_plugin()
        self.addCleanup(lambda: vars(sys).pop(self.plugin.STATE, None))

    def load_plugin(self):
        path = Path(__file__).with_name("OperandiSync.py")
        spec = importlib.util.spec_from_file_location("OperandiSync", path)
        self.plugin = importlib.util.module_from_spec(spec)
        with mock.patch.dict(sys.modules, {"lwsdk": self.sdk}):
            spec.loader.exec_module(self.plugin)
        self.master = self.plugin.OperandiSyncWatch(None)
        self.act = self.plugin._action

    def unload_and_reload(self):
        # Python 2.7 clears globals even when old bound methods still exist.
        for key in vars(self.plugin):
            if not key.startswith("__"):
                setattr(self.plugin, key, None)
        self.load_plugin()

    def server(self, item, cls, index):
        self.assertIsNone(item)
        self.assertEqual(cls, "MasterHandler")
        return self.servers[index-1] if index <= len(self.servers) else None

    def start(self):
        self.invite = Path(self.act("start")[1])
        self.ack = self.invite.with_suffix(".lwack")
        self.note = self.invite.with_suffix(".lwnote")
        self.stop = self.invite.with_suffix(".lwstop")
        self.watch = getattr(sys, self.plugin.STATE)
        self.peer = dict(version=1, watch=read(self.invite)["watch"], link="b"*32,
                         session="c"*32, revision=1)
        self.ack.write_text(json.dumps(self.peer))

    def events(self, count=1, code=30):
        access = types.SimpleNamespace(eventCode=code)
        for _ in range(count):
            self.master.event(access)

    def freeze(self):
        self.start()
        self.events()
        self.act("end")
        self.servers.pop()

    def copy(self, suffix="a"*32, contents=b"new shot"):
        for path, data in [(self.obj, b"new object"), (self.shot, contents)]:
            path.with_name(path.stem + "-checkpoint-" + suffix + path.suffix).write_bytes(data)

    def test_only_four_deliberate_buttons_and_a_scene_master(self):
        self.assertEqual(set(self.plugin.ServerRecord), {
            "OperandiSyncWatch", "OperandiStartObservation", "OperandiEndObservation",
            "OperandiShareCheckpoint", "OperandiCancelObservation"})
        self.assertEqual(self.master.type, 2)
        self.assertEqual(self.master.flags(), 3)
        self.assertEqual(self.plugin.OperandiStartObservation(None).process(None), 0)
        self.assertTrue(Path(self.messages[0][1]).is_file())
        self.assertEqual(self.plugin.OperandiStartObservation(None).process(None), 0)
        self.assertEqual(self.messages[1][0], "error")
        self.act("cancel")
        self.events()
        self.assertFalse(hasattr(sys, self.plugin.STATE))

    def test_notifications_collapse_to_one_immutable_terminal_copy(self):
        self.start()
        self.assertEqual(read(self.invite)["target"], "1000000a")
        self.assertEqual(len(read(self.invite)["shot_sha"]), 64)
        self.assertNotIn(str(self.root), self.invite.read_text())
        self.assertRaises(ValueError, self.act, "start")
        self.assertRaises(ValueError, self.act, "end")
        self.assertRaises(ValueError, self.act, "share")
        self.events(40650)
        self.assertFalse(self.note.exists())
        self.act("end")
        self.events(5)
        self.copy()
        self.assertRaises(ValueError, self.act, "share")
        self.servers.pop()
        self.act("share")
        self.assertEqual(read(self.note)["peer"], self.peer)
        self.assertEqual(read(self.note)["events"], 40650)
        self.assertEqual(read(self.note)["checkpoint"], "a"*32)
        self.assertFalse(hasattr(sys, self.plugin.STATE))
        self.assertRaises(ValueError, self.act, "share")
        self.assertEqual(self.obj.read_bytes(), b"original object")
        self.assertEqual(self.shot.read_bytes(), b"original shot")

    def test_share_after_master_module_globals_cleared(self):
        self.freeze()
        self.unload_and_reload()
        self.copy()
        self.assertEqual(self.plugin.OperandiShareCheckpoint(None).process(None), 0)
        self.assertEqual(self.messages[0][0], "Checkpoint shared")
        self.assertEqual(read(self.note)["peer"], self.peer)
        self.assertEqual(read(self.note)["events"], 1)
        self.assertFalse(hasattr(sys, self.plugin.STATE))

    def test_actions_rebind_to_current_module_without_losing_guards(self):
        self.start()
        self.unload_and_reload()
        self.events(4)
        self.unload_and_reload()
        self.act("end")
        self.servers.pop()
        self.unload_and_reload()
        self.copy()
        self.ack.write_text(json.dumps(dict(self.peer, session="d"*32)))
        self.assertRaisesRegex(ValueError, "session changed", self.act, "share")
        self.ack.write_text(json.dumps(self.peer))
        self.stop.write_text("Stopped")
        self.assertRaisesRegex(ValueError, "Stopped", self.act, "share")
        self.unload_and_reload()
        self.act("cancel")
        self.assertFalse(self.note.exists())
        self.assertEqual(self.stop.read_text(), "Stopped")
        self.assertFalse(hasattr(sys, self.plugin.STATE))

    def test_legacy_instance_can_only_be_cancelled(self):
        self.start()
        setattr(sys, self.plugin.STATE, self.plugin.Watch(self.watch))
        self.unload_and_reload()
        for action in ("start", "end", "share"):
            self.assertRaisesRegex(ValueError, "Cancel", self.act, action)
        self.act("cancel")
        self.assertEqual(read(self.stop), {"stopped": True})
        self.assertFalse(self.note.exists())
        self.assertFalse(hasattr(sys, self.plugin.STATE))

    def test_requires_single_selection_and_master(self):
        self.servers.append("OperandiSyncWatch")
        self.assertRaises(ValueError, self.act, "start")
        self.servers[:] = []
        self.assertRaises(ValueError, self.act, "start")
        self.servers.append("OperandiSyncWatch")
        self.selected[:] = []
        self.assertRaises(ValueError, self.act, "start")
        self.assertFalse(list(self.root.glob("*.lwobs")))

    def test_stop_after_frozen_prevents_publication(self):
        self.freeze()
        self.stop.write_text("Stopped")
        self.copy()
        self.assertRaises(ValueError, self.act, "share")
        self.act("cancel")
        self.assertFalse(self.note.exists())
        self.assertEqual(self.stop.read_text(), "Stopped")

    def test_replaced_peer_and_source_fail_closed(self):
        self.freeze()
        self.copy()
        self.ack.write_text(json.dumps(dict(self.peer, session="f"*32)))
        self.assertRaises(ValueError, self.act, "share")
        self.ack.write_text(json.dumps(self.peer))
        self.shot.write_bytes(b"different shot")
        self.assertRaises(ValueError, self.act, "share")
        self.assertFalse(self.note.exists())

    def test_missing_unexpected_oversized_or_early_ack(self):
        self.start()
        self.events()
        self.ack.unlink()
        self.assertRaises(ValueError, self.act, "end")
        for raw in (" " * 4097, json.dumps(dict(self.peer, watch="e"*32)),
                    json.dumps(dict(self.peer, extra_field="unsupported"))):
            self.ack.write_text(raw)
            self.assertRaises(ValueError, self.act, "end")
        self.assertTrue(self.watch["active"])
        self.act("cancel")
        self.assertTrue(self.stop.exists())

    def test_old_partial_or_ambiguous_checkpoint_names_never_match(self):
        self.copy()
        self.freeze()
        self.assertRaises(ValueError, self.act, "share")
        (self.root / ("Scene-checkpoint-" + "b"*32 + ".lws")).write_bytes(b"partial")
        self.assertRaises(ValueError, self.act, "share")
        self.copy("c"*32)
        self.assertRaises(ValueError, self.act, "share")
        self.assertFalse(self.note.exists())

    def test_observer_in_checkpoint_refused_even_after_manual_removal(self):
        self.freeze()
        self.copy(contents=b"Plugin MasterHandler 1 OperandiSyncWatch\n")
        self.assertRaises(ValueError, self.act, "share")
        self.assertFalse(self.note.exists())

    def test_thread_boundary_and_limit_require_new_observation(self):
        for code in range(1, 7):
            self.start()
            self.events(2, code)
            self.assertRaises(ValueError, self.act, "end")
            self.act("cancel")
        self.start()
        worker = threading.Thread(target=self.events)
        worker.start()
        worker.join()
        self.assertFalse(self.watch["active"])
        self.act("cancel")
        self.start()
        self.events(100001)
        self.assertEqual(self.watch["events"], 100000)
        self.assertFalse(self.watch["active"])
        self.assertRaises(ValueError, self.act, "end")

    def test_writer_failure_cleans_temp_and_existing_marker_survives(self):
        self.freeze()
        self.copy()
        with mock.patch.object(os, "rename" if os.name == "nt" else "link", side_effect=OSError):
            self.assertRaises(OSError, self.act, "share")
        self.assertFalse(self.note.exists())
        self.assertFalse(list(self.root.glob(".operandi-*")))
        self.note.write_bytes(b"occupied")
        self.assertRaises(ValueError, self.act, "share")
        self.assertEqual(self.note.read_bytes(), b"occupied")
        self.act("cancel")
