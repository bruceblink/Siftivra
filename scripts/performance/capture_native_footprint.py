"""Capture one macOS ARM64 process-family footprint for the native samples report.

Select the live application root PID explicitly. The output directory must be
new and beneath the report input directory. The capture spans an interval and
does not establish native rendering, timing, or comparability of two apps.
When adding the result to a report attempt, prefix each raw path with the capture
directory name and adjust the metric's raw indexes to match the attempt's array.
"""

import argparse
import json
from pathlib import Path
import platform
import re
import subprocess
import sys
import time

from native_samples_evidence import digest, footprint, process_tree, require, validate_metric

MAX_PROCESSES = 32
COMMAND_TIMEOUT = 15
MAX_OUTPUT_BYTES = 4 * 1024 * 1024


def run(args, timeout):
    """Run a fixed system command without a shell or storing its stderr."""
    try:
        result = subprocess.run(args, capture_output=True, timeout=timeout, check=False)
    except (OSError, subprocess.TimeoutExpired) as error:
        raise ValueError(f"{Path(args[0]).name} could not complete") from error
    require(result.returncode == 0, f"{Path(args[0]).name} exited {result.returncode}")
    require(len(result.stdout) <= MAX_OUTPUT_BYTES, "command output exceeds limit")
    return result.stdout


def family(root):
    """Return only the selected family's PID/PPID rows from the live ps output."""
    snapshot = run(["/bin/ps", "-axo", "pid=,ppid="], COMMAND_TIMEOUT)
    members = process_tree(snapshot, root)
    require(len(members) <= MAX_PROCESSES, "process family exceeds capture limit")
    rows = {}
    for line in snapshot.decode().splitlines():
        if line.strip():
            pid, parent = map(int, line.split())
            if pid in members:
                rows[pid] = parent
    return rows


def family_bytes(rows):
    return "".join(f"{pid} {parent}\n" for pid, parent in sorted(rows.items())).encode()


def normalized_footprint(data):
    """Retain numeric footprint evidence and omit names or other command output."""
    lines = []
    for line in data.splitlines():
        header = re.fullmatch(rb".*\[(\d+)\]:\s*(\d+-bit)(?:\s+Footprint:\s*\d+\s+B\s+\(\d+ bytes per page\))?\s*", line)
        if header:
            lines.append(b"process [" + header[1] + b"]: " + header[2])
        elif re.fullmatch(rb"\s*phys_footprint(?:_peak)?:\s*\d+\s+B\s*", line):
            lines.append(line)
    return b"\n".join(lines) + b"\n"


def capture(root, directory):
    require(type(root) is int and root > 0, "root PID must be positive")
    directory = Path(directory)
    directory.mkdir(exist_ok=False)
    result = {"status": "failed", "root_pid": root, "raw": [],
              "start_monotonic_ns": time.monotonic_ns()}

    def artifact(kind, name, data):
        (directory / name).write_bytes(data)
        result["raw"].append({"kind": kind, "path": name, "sha256": digest(data)})

    try:
        initial = family(root)
        artifact("process_tree", "process-tree.txt", family_bytes(initial))
        total = 0
        for pid in sorted(initial):
            output = normalized_footprint(run(
                ["/usr/bin/footprint", "-p", str(pid), "--noCategories", "-f", "bytes"],
                COMMAND_TIMEOUT,
            ))
            artifact("footprint", f"footprint-{pid}.txt", output)
            actual_pid, size = footprint(output)
            require(actual_pid == pid, "footprint PID mismatch")
            total += size
            current = family(root)
            if current != initial:
                artifact("other", "process-tree-changed.txt", family_bytes(current))
                raise ValueError("process family changed during capture")
        metric = {"value": total, "root_pid": root, "raw": list(range(len(result["raw"])))}
        artifacts = [(entry, (directory / entry["path"]).read_bytes()) for entry in result["raw"]]
        validate_metric("phys_footprint_bytes", metric, artifacts)
        result.update(status="ok", metric=metric)
    except (ValueError, OSError, UnicodeError) as error:
        result["reason"] = str(error)
        raise
    finally:
        result["end_monotonic_ns"] = time.monotonic_ns()
        (directory / "capture.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pid", required=True, type=int, help="live application root PID")
    parser.add_argument("--out", required=True, type=Path, help="new capture directory")
    args = parser.parse_args()
    if platform.system() != "Darwin" or platform.machine() != "arm64":
        parser.error("capture requires native macOS ARM64")
    try:
        result = capture(args.pid, args.out)
    except (ValueError, OSError) as error:
        print(f"footprint capture failed: {error}", file=sys.stderr)
        return 1
    print(json.dumps(result["metric"]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
