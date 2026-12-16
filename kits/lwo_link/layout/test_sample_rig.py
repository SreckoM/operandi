"""Run with python3 -B -m unittest test_sample_rig from this directory."""
import hashlib
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import types
import unittest
from unittest import mock


class SampleRigTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        self.shot = self.folder / "My Shot.lws"
        self.obj = self.folder / "Wired.lwo"
        self.shot.write_bytes(b"original shot")
        self.obj.write_bytes(b"original mesh")
        self.raw = (b"LWSC\r\n8\r\nFirstFrame -1\r\nLastFrame 2\r\nFramesPerSecond 24\r\n"
                    b"LoadObjectLayer 1 10000001 Wired.lwo\r\n"
                    b"Plugin X\r\nLoadObjectLayer 1 10000001 Keep.lwo\r\nEndPlugin\r\n")
        self.body, self.joint = 0x10000001, 0x40000000
        self.selection = [self.body]
        self.frame = 1
        self.calls = []
        self.sdk = sdk = types.ModuleType("lwsdk")
        sdk.IGeneric = object
        sdk.SRVTAG_USERNAME = sdk.LANGID_USENGLISH = 1
        sdk.GenericFactory = lambda name, cls: name
        sdk.LWI_OBJECT, sdk.LWI_BONE = range(2)
        sdk.LWIP_POSITION, sdk.LWIP_ROTATION, sdk.LWIP_SCALING = range(3)
        info = types.SimpleNamespace(
            first=lambda kind, owner: self.joint if kind == sdk.LWI_BONE else self.body,
            next=lambda item: None, type=lambda item: sdk.LWI_OBJECT,
            parent=lambda item: self.body,
            param=lambda item, field, t: [[0, 0, 0], [t, 0, 0], [1, 1, 1]][field])
        sdk.LWItemInfo = lambda: info
        sdk.LWObjectInfo = lambda: types.SimpleNamespace(filename=lambda item: str(self.obj))
        sdk.LWSceneInfo = lambda: types.SimpleNamespace(filename=str(self.shot), framesPerSecond=24.)
        sdk.LWInterfaceInfo = lambda: types.SimpleNamespace(selected_items=lambda: self.selection)
        sdk.LWBoneInfo = lambda: types.SimpleNamespace(
            restLength=lambda item: 0.5, restParam=lambda item, field: (0, 0, 0))
        sdk.LWTimeInfo = lambda: types.SimpleNamespace(frame=self.frame, time=self.frame / 24.)
        sdk.command = self.command
        path = Path(__file__).with_name("OperandiSampleRig.py")
        spec = importlib.util.spec_from_file_location("OperandiSampleRig", path)
        self.plugin = importlib.util.module_from_spec(spec)
        with mock.patch.dict(sys.modules, {"lwsdk": sdk}):
            spec.loader.exec_module(self.plugin)

    def command(self, cmd):
        self.calls.append(cmd)
        action, arg = cmd.split(" ", 1)
        if action == "SaveSceneCopy":
            with open(arg, "xb") as f:
                f.write(self.raw)
        else:
            self.assertEqual(action, "GoToFrame")
            self.frame = int(arg)
        return 1

    def test_two_captures_preserve_sources_playhead_and_opaque_bytes(self):
        for _ in range(2):
            shot, samples = map(Path, self.plugin.capture())
            self.assertIn(b"LoadObjectLayer 1 10000001 Keep.lwo\r\n", shot.read_bytes())
            data = json.loads(samples.read_bytes())
            self.assertEqual(data["version"], 1)
            self.assertEqual(data["scene_sha256"], hashlib.sha256(shot.read_bytes()).hexdigest())
            self.assertEqual(data["objects"], [{"id": self.body,
                                                "sha256": hashlib.sha256(self.obj.read_bytes()).hexdigest()}])
            self.assertEqual(data["owner"], self.body)
            self.assertEqual(data["joints"][0]["id"], self.joint)
            self.assertEqual(data["joints"][0]["parent"], self.body)
            self.assertEqual(data["joints"][0]["rest"], [0, 0, 0, 0, 0, 0, 0.5])
            self.assertEqual([k[3] for k in data["joints"][0]["keys"]], [f / 24. for f in range(-1, 3)])
            self.assertEqual(self.frame, 1)
        self.assertEqual(len(list(self.folder.iterdir())), 6)
        self.assertEqual(self.shot.read_bytes(), b"original shot")
        self.assertEqual(self.obj.read_bytes(), b"original mesh")

    def test_failure_during_pose_restores_time_and_publishes_nothing(self):
        for bad in [float("inf"), float("nan")]:
            self.sdk.LWItemInfo().param = lambda item, field, time: [bad] * 3
            with self.assertRaises(ValueError):
                self.plugin.capture()
            self.assertEqual(self.frame, 1)
            self.assertEqual(len(list(self.folder.iterdir())), 2)

    def test_changed_object_is_rejected(self):
        def change(cmd):
            self.obj.write_bytes(cmd.encode())
            return self.command(cmd)
        self.sdk.command = change
        with self.assertRaises(ValueError):
            self.plugin.capture()
        self.assertEqual(len(list(self.folder.iterdir())), 2)

    def test_invalid_selection_and_range(self):
        self.selection = []
        with self.assertRaises(ValueError):
            self.plugin.capture()
        self.assertEqual(self.calls, [])
        self.selection = [self.body]
        for pattern, changed in [(b"LastFrame 2", b"LastFrame 20000"),
                                 (b"10000001", b"10000002"),
                                 (b"EndPlugin", b""),
                                 (b"FramesPerSecond 24", b"FramesPerSecond 30")]:
            with mock.patch.object(self, "raw", self.raw.replace(pattern, changed)):
                with self.assertRaises(ValueError):
                    self.plugin.capture()
        self.assertEqual(len(list(self.folder.iterdir())), 2)

    def test_no_overwrite(self):
        class Token:
            hex = 'reserved'
        target = self.folder / "My Shot-rig-reserved.json"
        target.write_bytes(b'occupied')
        with mock.patch.object(self.plugin.uuid, "uuid4", lambda: Token()):
            with self.assertRaises(ValueError):
                self.plugin.capture()
        self.assertEqual(target.read_bytes(), b'occupied')
        self.assertFalse(self.calls)

    def test_generic_reports_the_pair_and_catches_failures(self):
        messages = mock.Mock()
        self.sdk.LWMessageFuncs = lambda: messages
        self.sdk.AFUNC_OK = 9
        action = self.plugin.OperandiSampleRig(None)
        self.assertEqual(action.process(None), 9)
        messages.info.assert_called_once()
        shot, companion = map(Path, messages.info.call_args.args)
        self.assertTrue(shot.is_file() and companion.is_file())
        self.assertEqual(shot.with_suffix(".json"), companion)
        self.selection = []
        self.assertEqual(action.process(None), 9)
        messages.error.assert_called_once()
        self.assertEqual(self.frame, 1)

    def test_restore_frame_on_failed_navigation_or_hierarchy_change(self):
        def refuse_to_advance(cmd):
            return 0 if cmd == "GoToFrame 0" else self.command(cmd)
        self.sdk.command = refuse_to_advance
        with self.assertRaisesRegex(ValueError, "could not evaluate"):
            self.plugin.capture()
        self.assertEqual(self.frame, 1)
        self.sdk.command = self.command
        self.sdk.LWItemInfo().parent = lambda joint: self.body if self.frame == 1 else 7
        with self.assertRaisesRegex(ValueError, "hierarchy changed"):
            self.plugin.capture()
        self.assertEqual(self.frame, 1)
        self.assertEqual(set(self.folder.iterdir()), {self.obj, self.shot})

    def test_path_and_publication_guards(self):
        for name in ["../Wrong.lws", "Wrong.lws", "//network/Shot.lws", "/bad\ncommand.lws"]:
            with self.assertRaises(ValueError):
                self.plugin._local(name, ".lws")
        with self.assertRaises(OSError):
            self.plugin._publish(str(self.obj), str(self.shot))
        self.assertEqual(self.shot.read_bytes(), b"original shot")
        self.assertEqual(self.obj.read_bytes(), b"original mesh")

    def test_changed_selection_after_sampling_does_not_publish(self):
        def change(cmd):
            if cmd == "GoToFrame 2":
                self.selection = []
            return self.command(cmd)
        self.sdk.command = change
        with self.assertRaisesRegex(ValueError, "Select exactly one"):
            self.plugin.capture()
        self.assertEqual(self.frame, 1)
        self.assertEqual(set(self.folder.iterdir()), {self.obj, self.shot})
