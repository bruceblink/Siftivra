"""Check the observation boundary independently of native presentation."""
from functools import partial
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from capture_native_sustained import capture_slot, collect, observe_frontmost
from test_capture_native_sustained import FakeClock, FakeUsage, fake_sampler
from native_samples_evidence import digest
from test_verify_native_sustained import make_run, write_json
from verify_native_sustained import verify


class FrontmostTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.summary = make_run(self.root, count=1)
        self.path = self.root / "summary.json"
        self.summary["observe_frontmost"] = True
        self.sample = {"root_pid": 42, "root_start_ticks": 10, "index": 0,
                       "before": {"at_ns": 100_000_000_050, "state": "frontmost"},
                       "after": {"at_ns": 101_250_000_000, "state": "frontmost"}}

    def save(self):
        path = self.root / "slot-000/frontmost.json"
        write_json(path, self.sample)
        self.summary["slots"][0]["artifacts"].append(
            {"path": "slot-000/frontmost.json", "sha256": digest(path.read_bytes())})
        write_json(self.path, self.summary)

    def test_legacy_unknown_not_foreground(self):
        self.assertEqual(verify(self.path)["frontmost_slots"]["unobserved"], 1)

    def test_both_endpoints_are_not_continuous_proof(self):
        self.save()
        report = verify(self.path)
        self.assertEqual(report["frontmost_slots"]["both"], 1)
        self.assertEqual(report["s3_acceptance"], "NOT_EVALUATED")

    def test_background_and_unknown_keep_resource_samples(self):
        for state in ("other", "unknown"):
            self.sample["after"]["state"] = state
            self.save()
            report = verify(self.path)
            self.assertEqual(report["frontmost_slots"][state], 1)
            self.assertEqual(report["cpu_percent"]["n"], 1)
            self.summary["slots"][0]["artifacts"].pop()

    def test_missing_declared_evidence(self):
        write_json(self.path, self.summary)
        with self.assertRaisesRegex(ValueError, "frontmost"):
            verify(self.path)

    def test_rehashed_invalid_observations(self):
        for key, value in (("index", 1), ("root_pid", 43), ("root_start_ticks", 11),
                           ("before", {"at_ns": 100_000_000_200, "state": "frontmost"}),
                           ("after", {"at_ns": 101_199_999_999, "state": "other"}),
                           ("after", {"at_ns": 101_300_000_001, "state": "other"}),
                           ("after", {"at_ns": 101_250_000_000, "state": "yes"})):
            with self.subTest(key=key, value=value), patch.dict(self.sample, {key: value}):
                self.save()
                with self.assertRaisesRegex(ValueError, "frontmost"):
                    verify(self.path)
                self.summary["slots"][0]["artifacts"].pop()

    def test_collection_binds_both_points_and_records_no_other_app_identity(self):
        clock = FakeClock()
        out = self.root / "probe"
        with patch("subprocess.run", side_effect=[
            subprocess.CompletedProcess([], 0, b"frontmost"),
            subprocess.CompletedProcess([], 0, b"unexpected private data"),
        ]):
            summary = collect(42, out, slots=1, usage=FakeUsage(), clock=clock, sleep=clock.sleep,
                              slot_capture=partial(capture_slot, runner=fake_sampler), observe=True)
        self.assertTrue(summary["observe_frontmost"])
        self.assertEqual(summary["status"], "ok")
        path = out / "slot-000/frontmost.json"
        data = json.loads(path.read_bytes())
        self.assertEqual(data["before"]["state"], "frontmost")
        self.assertEqual(data["after"]["state"], "unknown")
        self.assertNotIn(b"private", path.read_bytes())
        self.assertIn({"path": "slot-000/frontmost.json", "sha256": digest(path.read_bytes())},
                      summary["slots"][0]["artifacts"])

    def test_probe_failure_is_unknown(self):
        for exc in (OSError(), subprocess.TimeoutExpired("probe", 1)):
            with patch("subprocess.run", side_effect=exc):
                self.assertEqual(observe_frontmost(42, 10, lambda: 9)["state"], "unknown")
