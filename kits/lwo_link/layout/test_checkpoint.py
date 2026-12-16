"""Run with python3 -B -m unittest test_checkpoint in this folder."""
import importlib.util
import os
from pathlib import Path
import struct
import sys
import tempfile
import types
import unittest
from unittest import mock


class CheckpointTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.parent = Path(temp.name)
        self.obj = self.parent / 'My Object.lwo'
        self.shot = self.parent / 'My Shot.lws'
        self.obj.write_bytes(b'original object')
        self.shot.write_bytes(b'original scene')
        self.id = 0x1000000a
        self.selection = [self.id]
        self.calls = []
        self.copy = b"FORM" + struct.pack(">I", 8) + b"LWO3DATA"
        self.scene = self.script(self.obj)
        sdk = types.ModuleType("lwsdk")
        sdk.IGeneric = object
        sdk.GenericFactory = lambda name, cls: name
        sdk.SRVTAG_USERNAME = sdk.LANGID_USENGLISH = 1
        sdk.AFUNC_OK = 0
        sdk.LWI_OBJECT, sdk.LWI_CAMERA, sdk.LWI_LIGHT, sdk.LWI_BONE = range(4)
        sdk.LWItemInfo = lambda: types.SimpleNamespace(type=lambda item: 0)
        sdk.LWInterfaceInfo = lambda: types.SimpleNamespace(selected_items=lambda: self.selection)
        sdk.LWSceneInfo = lambda: types.SimpleNamespace(filename=str(self.shot))
        sdk.LWObjectInfo = lambda: types.SimpleNamespace(filename=lambda item: str(self.obj))
        sdk.command = self.command
        path = Path(__file__).with_name("OperandiCheckpoint.py")
        spec = importlib.util.spec_from_file_location("OperandiCheckpoint", path)
        self.plugin = importlib.util.module_from_spec(spec)
        with mock.patch.dict(sys.modules, {"lwsdk": sdk}):
            spec.loader.exec_module(self.plugin)

    def script(self, path):
        name = str(path).replace(os.sep, "/").encode("ascii")
        if name.startswith(b"/"):
            name = b":" + name[1:]
        return (b"LWSC\r\n8\r\nLoadObjectLayer 1 1000000A " + name +
                b"\r\nLoadObjectLayer 1 10000002 " + name +
                b"\r\nPlugin X\r\nLoadObjectLayer 1 10000002 old.lwo\r\nEndPlugin\r\n"
                b"AddBone 40000000\r\n{ Envelope\r\n  Key 0.4 0.5\r\n}\r\n")

    def command(self, text):
        cmd, path = text.split(" ", 1)
        self.calls.append(cmd)
        data = {"SaveObjectCopy": self.copy, "SaveSceneCopy": self.scene}[cmd]
        with open(path, "xb") as out:
            out.write(data)
        return 1

    def test_two_saves_produce_distinct_pairs(self):
        for _ in range(2):
            obj, shot = map(Path, self.plugin.checkpoint())
            self.assertEqual(obj.read_bytes(), self.copy)
            self.assertEqual(shot.read_bytes(), self.script(obj))
        self.assertEqual(self.obj.read_bytes(), b"original object")
        self.assertEqual(self.shot.read_bytes(), b"original scene")
        self.assertEqual(self.calls, ["SaveObjectCopy", "SaveSceneCopy"] * 2)
        self.assertEqual(len(list(self.parent.iterdir())), 6)

    def test_relative_sibling(self):
        self.scene = self.script(Path(self.obj.name))
        obj, shot = map(Path, self.plugin.checkpoint())
        self.assertEqual(shot.read_bytes(), self.script(obj))

    def test_no_selection_and_unsafe_name_never_save(self):
        self.selection = []
        with self.assertRaises(ValueError):
            self.plugin.checkpoint()
        with self.assertRaises(ValueError):
            self.plugin._source("/tmp/unsafe\nSaveScene.lwo", ".lwo")
        self.assertFalse(self.calls)

    def test_reject_identity_drift_and_false_success(self):
        self.scene = self.scene.replace(b"1000000A", b"1000000B")
        with self.assertRaises(ValueError):
            self.plugin.checkpoint()
        self.copy = b"FORM"
        with self.assertRaises(ValueError):
            self.plugin.checkpoint()
        self.assertEqual(set(self.parent.iterdir()), {self.obj, self.shot})

    def test_malformed_shot_never_publishes_a_pair(self):
        original = self.scene
        for extra in [b"\0", b"\rAddNullObject X", b"Plugin Open", b"LoadObjectLayer 1 10000002 duplicate"]:
            self.scene = original + extra
            with self.assertRaises(ValueError):
                self.plugin.checkpoint()
            self.assertEqual(set(self.parent.iterdir()), {self.obj, self.shot})

    def test_publish_never_replaces_an_existing_file(self):
        with self.assertRaises(OSError):
            self.plugin._publish(str(self.obj), str(self.shot))
        self.assertEqual(self.shot.read_bytes(), b"original scene")
