"""Tests for the local macOS process-footprint evidence collector."""

import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from capture_native_footprint import capture
from native_samples_evidence import load_artifacts, validate_metric


class FootprintCaptureTests(unittest.TestCase):
    def test_captures_family_and_validates_report_artifacts(self):
        snapshots = [b" 42 1\n 43 42\n 99 1\n"] * 3

        def command(args, timeout):
            if args[0] == "/bin/ps":
                return snapshots.pop()
            pid = int(args[2])
            return f"private-name [{pid}]: 64-bit\n phys_footprint: {pid} B\n".encode()

        with tempfile.TemporaryDirectory() as temp, patch("capture_native_footprint.run", command):
            directory = Path(temp) / "sample"
            result = capture(42, directory)
            self.assertEqual(result["status"], "ok")
            self.assertLessEqual(result["start_monotonic_ns"], result["end_monotonic_ns"])
            artifacts = load_artifacts(result["raw"], directory.resolve())
            validate_metric("phys_footprint_bytes", result["metric"], artifacts)
            self.assertEqual(result["metric"]["value"], 85)
            self.assertNotIn("private-name", "".join(p.read_text() for p in directory.iterdir()))
            with self.assertRaises(FileExistsError):
                capture(42, directory)

    def test_rejects_changed_family_and_keeps_failure_evidence(self):
        snapshots = iter([b"42 1\n43 42\n", b"42 1\n43 42\n", b"42 1\n"])

        def command(args, timeout):
            if args[0] == "/bin/ps":
                return next(snapshots)
            return f"app [{args[2]}]: 64-bit\n phys_footprint: 10 B\n".encode()

        with tempfile.TemporaryDirectory() as temp, patch("capture_native_footprint.run", command):
            directory = Path(temp) / "sample"
            with self.assertRaisesRegex(ValueError, "family changed"):
                capture(42, directory)
            result = json.loads((directory / "capture.json").read_text())
            self.assertEqual(result["status"], "failed")
            self.assertNotIn("metric", result)

    def test_rejects_wrong_pid_and_duplicate_process_rows(self):
        cases = [
            (b"42 1\n", b"wrong [43]: 64-bit\n phys_footprint: 10 B\n", "PID mismatch"),
            (b"42 1\n42 2\n", None, "duplicate process_tree"),
            (b"43 1\n", None, "root_pid absent"),
        ]
        for snapshot, output, message in cases:
            with self.subTest(message=message), tempfile.TemporaryDirectory() as temp:
                def command(args, timeout):
                    return snapshot if args[0] == "/bin/ps" else output

                directory = Path(temp) / "sample"
                with patch("capture_native_footprint.run", command), self.assertRaisesRegex(ValueError, message):
                    capture(42, directory)
                result = json.loads((directory / "capture.json").read_text())
                self.assertEqual(result["status"], "failed")
                self.assertNotIn("metric", result)


if __name__ == "__main__":
    unittest.main()
