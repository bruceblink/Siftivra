"""Exercise sustained capture scheduling and failure handling without a product app."""

import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
import unittest

from capture_native_sustained import capture_slot, collect, run_sampler


class FakeClock:
    def __init__(self):
        self.now = 100.0

    def __call__(self):
        return self.now

    def sleep(self, seconds):
        self.now += seconds


class FakeUsage:
    def __init__(self, starts=(10,)):
        self.starts = iter(starts)
        self.last = 0

    def sample(self, pid, ppid):
        self.last = next(self.starts, self.last)
        return {"start_ticks": self.last}


def fake_sampler(arguments, deadline, clock):
    target = Path(arguments[-1])
    if target.name == "cpu.json":
        target.write_text(json.dumps({"metrics": {"cpu_percent": 5.0}, "cpu_interval": {
            "snapshots": [[{"pid": 42, "start_ticks": 10}], [{"pid": 42, "start_ticks": 10}]]}}))
    else:
        target.mkdir()
        (target / "capture.json").write_text(json.dumps({
            "status": "ok", "root_pid": 42, "metric": {"value": 1234}}))


class SustainedCaptureTests(unittest.TestCase):
    @unittest.skipUnless(os.name == "posix" and hasattr(signal, "SIGTERM"), "requires POSIX SIGTERM")
    def test_cli_sigterm_records_interrupted_summary(self):
        # Use the real CLI and scheduler with a synthetic slot so this also runs
        # on POSIX CI hosts without macOS process sampling APIs.
        program = """
import sys
import capture_native_sustained as capture
class Usage:
    def sample(self, pid, ppid):
        return {"start_ticks": 10}
collect = capture.collect
def synthetic_collect(pid, directory, slots, interval, cpu_seconds, *, observe):
    return collect(pid, directory, slots, interval, cpu_seconds, usage=Usage(), observe=observe,
                   slot_capture=lambda pid, identity, usage, directory, index, *args:
                   {"index": index, "status": "ok"})
capture.collect = synthetic_collect
capture.platform.system = lambda: "Darwin"
capture.platform.machine = lambda: "arm64"
sys.exit(capture.main())
"""
        with tempfile.TemporaryDirectory() as temporary:
            out = Path(temporary) / "run"
            environment = os.environ.copy()
            environment["PYTHONPATH"] = str(Path(__file__).resolve().parent)
            process = subprocess.Popen(
                [sys.executable, "-B", "-c", program, "--pid", "42", "--out", str(out), "--slots", "3"],
                env=environment, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
            )
            try:
                deadline = time.monotonic() + 5
                while time.monotonic() < deadline and process.poll() is None:
                    try:
                        summary = json.loads((out / "summary.json").read_text())
                        if summary["slots"]:
                            break
                    except (FileNotFoundError, json.JSONDecodeError):
                        pass
                    time.sleep(0.02)
                else:
                    self.fail("CLI did not record its first slot")
                process.terminate()
                process.communicate(timeout=5)
                self.assertNotEqual(process.returncode, 0)
                summary = json.loads((out / "summary.json").read_text())
                self.assertEqual(summary["status"], "interrupted")
                self.assertEqual(summary["counts"], {"ok": 1, "failed": 0, "missed": 0, "not_run": 2})
            finally:
                if process.poll() is None:
                    process.kill()
                process.communicate()

    def test_slot_retains_hashes_and_uses_existing_sampler_outputs(self):
        clock = FakeClock()
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            result = capture_slot(42, 10, FakeUsage((10,)), directory, 0, 115, 1,
                                  clock=clock, runner=fake_sampler)
            self.assertEqual(result["status"], "ok")
            self.assertEqual(result["cpu_percent"], 5)
            self.assertEqual(result["phys_footprint_bytes"], 1234)
            self.assertEqual(len(result["artifacts"]), 2)
            self.assertTrue(all(len(entry["sha256"]) == 64 for entry in result["artifacts"]))

    def test_process_reuse_and_late_capture_do_not_produce_metrics(self):
        for starts, now in (((10, 11), 100), ((10,), 116)):
            with self.subTest(starts=starts, now=now), tempfile.TemporaryDirectory() as temporary:
                clock = FakeClock()
                clock.now = now
                result = capture_slot(42, 10, FakeUsage(starts), Path(temporary), 0, 115, 1,
                                      clock=clock, runner=fake_sampler)
                self.assertEqual(result["status"], "failed")
                self.assertNotIn("cpu_percent", result)
                self.assertIn("reason", result)

    def test_grid_records_missed_slots_without_catching_up(self):
        clock = FakeClock()
        calls = []

        def slow_first(pid, identity, usage, directory, index, deadline, seconds, clock):
            calls.append((index, deadline))
            if index == 0:
                clock.sleep(32)
                return {"index": index, "status": "failed", "reason": "overrun"}
            return {"index": index, "status": "ok"}

        with tempfile.TemporaryDirectory() as temporary:
            out = Path(temporary) / "run"
            summary = collect(42, out, slots=4, interval=15, usage=FakeUsage((10,)),
                              clock=clock, sleep=clock.sleep, slot_capture=slow_first)
            self.assertEqual([s["status"] for s in summary["slots"]],
                             ["failed", "missed", "missed", "ok"])
            self.assertEqual(calls, [(0, 115), (3, 160)])
            self.assertEqual(summary["counts"], {"ok": 1, "failed": 1, "missed": 2, "not_run": 0})
            self.assertEqual(summary["status"], "incomplete")
            self.assertEqual(json.loads((out / "summary.json").read_text()), summary)
            self.assertEqual(clock(), 160)

    def test_interruption_preserves_summary_and_remaining_slots(self):
        clock = FakeClock()

        def interrupt(*args):
            raise KeyboardInterrupt()

        with tempfile.TemporaryDirectory() as temporary:
            out = Path(temporary) / "run"
            with self.assertRaises(KeyboardInterrupt):
                collect(42, out, slots=3, usage=FakeUsage((10,)), clock=clock,
                        sleep=clock.sleep, slot_capture=interrupt)
            summary = json.loads((out / "summary.json").read_text())
            self.assertEqual(summary["status"], "interrupted")
            self.assertEqual(summary["counts"]["not_run"], 3)

    def test_interrupted_slot_keeps_partial_artifact_hashes(self):
        clock = FakeClock()

        def interrupt_after_write(arguments, deadline, clock):
            Path(arguments[-1]).write_text('{"partial": true}')
            raise KeyboardInterrupt()

        def capture_interrupted(*args):
            return capture_slot(*args, runner=interrupt_after_write)

        with tempfile.TemporaryDirectory() as temporary:
            out = Path(temporary) / "run"
            summary = collect(42, out, slots=3, usage=FakeUsage((10,)), clock=clock,
                              sleep=clock.sleep, slot_capture=capture_interrupted)
            self.assertEqual(summary["status"], "interrupted")
            self.assertEqual(summary["counts"], {"ok": 0, "failed": 1, "missed": 0, "not_run": 2})
            self.assertEqual(summary["slots"][0]["artifacts"][0]["path"], "slot-000/cpu.json")
            self.assertEqual(len(summary["slots"][0]["artifacts"][0]["sha256"]), 64)

    def test_root_exit_or_reuse_stops_without_waiting(self):
        clock = FakeClock()
        with tempfile.TemporaryDirectory() as temporary:
            out = Path(temporary) / "run"
            summary = collect(42, out, slots=3, usage=FakeUsage((10, 11)), clock=clock,
                              sleep=clock.sleep)
            self.assertEqual(summary["status"], "incomplete")
            self.assertEqual(summary["counts"], {"ok": 0, "failed": 1, "missed": 0, "not_run": 2})
            self.assertEqual(clock(), 100)

    def test_invalid_parameters_and_existing_output_are_rejected(self):
        with tempfile.TemporaryDirectory() as temporary:
            out = Path(temporary) / "run"
            for options in ({"slots": 0}, {"slots": 481}, {"interval": 1}, {"cpu_seconds": 15}):
                with self.subTest(options=options), self.assertRaises(ValueError):
                    collect(42, out, usage=FakeUsage((10,)), **options)
            out.mkdir()
            with self.assertRaises(FileExistsError):
                collect(42, out, usage=FakeUsage((10,)))

    def test_sampler_timeout_stops_its_own_process(self):
        with tempfile.TemporaryDirectory() as temporary:
            script = Path(temporary) / "sleep.py"
            script.write_text("import time\ntime.sleep(20)\n")
            with self.assertRaisesRegex(ValueError, "deadline"):
                run_sampler([script], time.monotonic() + 0.2)


if __name__ == "__main__":
    unittest.main()
