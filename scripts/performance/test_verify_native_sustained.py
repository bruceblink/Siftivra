"""Verify sustained capture evidence using the same raw formats as the samplers."""

import json
from pathlib import Path
import tempfile
import unittest

from native_samples_evidence import digest
from verify_native_sustained import verify


def write_json(path, value):
    path.write_text(json.dumps(value) + "\n", encoding="utf8")


def make_run(root, count=2, status="ok"):
    """Build small captures for integrity tests using native sampler formats."""
    slots = []
    for index in range(count):
        directory = root / f"slot-{index:03d}"
        footprint = directory / "footprint"
        footprint.mkdir(parents=True)
        scheduled = 100 + index * 15
        base = scheduled * 1_000_000_000
        snapshots = [[{"pid": 42, "ppid": 1, "start_ticks": 10,
                       "user_ticks": ticks, "system_ticks": 0,
                       "before_ns": base + offset, "after_ns": base + offset + 10}]
                     for ticks, offset in ((0, 100), (10_000_000, 1_000_000_100))]
        interval = {"platform": "darwin-arm64", "root_pid": 42,
                    "timebase": {"numer": 1, "denom": 1}, "snapshots": snapshots}
        write_json(directory / "cpu.json", {"method": "process_sampler", "metrics": {"cpu_percent": 1.0},
                                            "cpu_interval": interval})
        (footprint / "process-tree.txt").write_text("42 1\n", encoding="utf8")
        (footprint / "footprint-42.txt").write_text("process [42]: 64-bit\nphys_footprint: 123 B\n", encoding="utf8")
        raw = [{"kind": kind, "path": name, "sha256": digest((footprint / name).read_bytes())}
               for kind, name in (("process_tree", "process-tree.txt"), ("footprint", "footprint-42.txt"))]
        write_json(footprint / "capture.json", {"status": "ok", "root_pid": 42, "raw": raw,
                    "metric": {"value": 123, "root_pid": 42, "raw": [0, 1]},
                    "start_monotonic_ns": base + 1_100_000_000, "end_monotonic_ns": base + 1_200_000_000})
        artifacts = [{"path": str(path.relative_to(root)), "sha256": digest(path.read_bytes())}
                     for path in sorted(directory.rglob("*")) if path.is_file()]
        slots.append({"index": index, "status": "ok", "scheduled_monotonic_seconds": scheduled,
                      "started_monotonic_ns": base, "ended_monotonic_ns": base + 1_300_000_000,
                      "cpu_percent": 1.0, "phys_footprint_bytes": 123, "artifacts": artifacts})
    summary = {"status": status, "platform": "darwin-arm64", "root_pid": 42, "root_start_ticks": 10,
               "slots_requested": count, "interval_seconds": 15.0, "cpu_seconds": 1.0,
               "start_monotonic_seconds": 100, "end_monotonic_seconds": 100 + count * 15,
               "counts": {"ok": count, "failed": 0, "missed": 0, "not_run": 0}, "slots": slots}
    write_json(root / "summary.json", summary)
    return summary


class VerifySustainedTests(unittest.TestCase):
    def test_small_run_is_valid_but_not_complete_standard_run(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            make_run(root)
            report = verify(root / "summary.json")
            self.assertFalse(report["complete_30_minutes"])
            self.assertEqual(report["cpu_percent"]["p50"], 1.0)
            self.assertEqual(report["phys_footprint_bytes"]["max"], 123)

    def test_rejects_modified_raw_file(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            make_run(root)
            (root / "slot-000/cpu.json").write_text("{}\n", encoding="utf8")
            with self.assertRaisesRegex(ValueError, "hash"):
                verify(root / "summary.json")

    def test_rejects_incorrect_counts_and_schedule(self):
        for field in ("counts", "schedule", "identity"):
            with self.subTest(field=field), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                summary = make_run(root)
                if field == "counts":
                    summary["counts"]["ok"] = 1
                elif field == "schedule":
                    summary["slots"][1]["scheduled_monotonic_seconds"] += 1
                else:
                    summary["root_start_ticks"] = 11
                write_json(root / "summary.json", summary)
                with self.assertRaises(ValueError):
                    verify(root / "summary.json")

    def test_running_and_interrupted_cannot_be_complete(self):
        for status in ("running", "interrupted", "incomplete"):
            with self.subTest(status=status), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                make_run(root, status=status)
                self.assertFalse(verify(root / "summary.json")["complete_30_minutes"])

    def test_complete_requires_full_standard_grid_and_terminal_time(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            summary = make_run(root, count=120)
            self.assertTrue(verify(root / "summary.json")["complete_30_minutes"])
            summary["end_monotonic_seconds"] -= 1
            write_json(root / "summary.json", summary)
            with self.assertRaisesRegex(ValueError, "full grid"):
                verify(root / "summary.json")

    def test_rehashed_cpu_counters_still_must_match_metric(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            summary = make_run(root)
            cpu_path = root / "slot-000/cpu.json"
            cpu = json.loads(cpu_path.read_text())
            cpu["cpu_interval"]["snapshots"][1][0]["user_ticks"] = 20_000_000
            write_json(cpu_path, cpu)
            for entry in summary["slots"][0]["artifacts"]:
                if entry["path"] == "slot-000/cpu.json":
                    entry["sha256"] = digest(cpu_path.read_bytes())
            write_json(root / "summary.json", summary)
            with self.assertRaisesRegex(ValueError, "CPU metric"):
                verify(root / "summary.json")

    def test_incomplete_preserves_failed_and_missed_counts(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            summary = make_run(root, count=3, status="incomplete")
            summary["slots"][1] = {"index": 1, "status": "failed", "reason": "capture failed",
                                   "scheduled_monotonic_seconds": 115}
            summary["slots"][2] = {"index": 2, "status": "missed", "reason": "late",
                                   "scheduled_monotonic_seconds": 130}
            summary["counts"] = {"ok": 1, "failed": 1, "missed": 1, "not_run": 0}
            write_json(root / "summary.json", summary)
            report = verify(root / "summary.json")
            self.assertFalse(report["complete_30_minutes"])
            self.assertEqual(report["counts"], summary["counts"])
            self.assertEqual(report["cpu_percent"]["n"], 1)


if __name__ == "__main__":
    unittest.main()
