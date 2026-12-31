#!/usr/bin/env python3
"""Sample one live macOS ARM64 application over a fixed monotonic slot grid.

Each slot captures CPU and physical footprint using the existing samplers.
The default 120 slots span 30 minutes. Missed or failed slots remain in the
summary and never contribute to successful measurements. This tool does not
generate application traffic or measure GPU, power, or presentation timing.
"""

import argparse
from functools import partial
import json
import os
from pathlib import Path
import platform
import signal
import subprocess
import sys
import time

from capture_native_cpu import MacProcessUsage
from native_samples_evidence import digest, require


SAMPLER_DIR = Path(__file__).resolve().parent
MAX_SLOTS = 480
MAX_START_DELAY_SECONDS = 1.0


def write_summary(directory, summary):
    """Publish the latest complete summary so interrupted runs retain progress."""
    temporary = directory / "summary.tmp"
    temporary.write_text(json.dumps(summary, indent=2, allow_nan=False) + "\n", encoding="utf8")
    temporary.replace(directory / "summary.json")


def run_sampler(arguments, deadline, clock=time.monotonic):
    """Bound the sampler and its children to the current slot's deadline."""
    remaining = deadline - clock()
    require(remaining > 0, "slot deadline reached")
    process = subprocess.Popen(
        [sys.executable, "-B", *map(str, arguments)],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True,
    )
    try:
        return_code = process.wait(timeout=max(0, deadline - clock()))
    except (subprocess.TimeoutExpired, KeyboardInterrupt) as error:
        # The process group belongs to this invocation and includes any
        # footprint/ps children that might still be running.
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        process.wait()
        if isinstance(error, KeyboardInterrupt):
            raise
        raise ValueError("sampler exceeded slot deadline") from error
    require(return_code == 0, f"{Path(arguments[0]).name} exited {return_code}")


def artifact_list(directory, slot_dir):
    """Record only files created beneath the slot, with paths relative to the run."""
    return [{"path": str(path.relative_to(directory)), "sha256": digest(path.read_bytes())}
            for path in sorted(slot_dir.rglob("*")) if path.is_file()]


def root_identity(pid, usage):
    sample = usage.sample(pid, 0)
    return sample["start_ticks"]


def observe_frontmost(pid, deadline, clock):
    """Ask AppKit without activating windows or logging another application's identity."""
    script = """
        ObjC.import("AppKit");
        function run(argv) {
            const app = $.NSWorkspace.sharedWorkspace.frontmostApplication;
            const active = app ? app.processIdentifier : 0;
            return !(active > 0) ? "unknown" : (active === Number(argv[0]) ? "frontmost" : "other");
        }
    """
    state = "unknown"
    remaining = deadline - clock()
    if remaining > 0:
        try:
            result = subprocess.run(
                ["/usr/bin/osascript", "-l", "JavaScript", "-e", script, str(pid)],
                stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=min(1.0, remaining),
            )
            if result.returncode == 0 and result.stdout.strip() in (b"frontmost", b"other"):
                state = result.stdout.strip().decode("ascii")
        except (OSError, subprocess.TimeoutExpired):
            pass  # An unavailable observation must never count as a foreground match.
    return {"at_ns": time.monotonic_ns(), "state": state}


def capture_slot(pid, identity, usage, directory, index, deadline, cpu_seconds,
                 clock=time.monotonic, runner=run_sampler, observe=False):
    """Capture one slot and retain partial artifacts on any failure."""
    slot_dir = directory / f"slot-{index:03d}"
    slot_dir.mkdir()
    result = {"index": index, "status": "failed", "started_monotonic_ns": time.monotonic_ns()}
    try:
        require(root_identity(pid, usage) == identity, "root process identity changed")
        if observe:
            before = observe_frontmost(pid, deadline, clock)
        runner([SAMPLER_DIR / "capture_native_cpu.py", "--pid", pid, "--seconds", cpu_seconds,
                "--out", slot_dir / "cpu.json"], deadline, clock)
        cpu = json.loads((slot_dir / "cpu.json").read_text(encoding="utf8"))
        for snapshot in cpu["cpu_interval"]["snapshots"]:
            root = next(sample for sample in snapshot if sample["pid"] == pid)
            require(root["start_ticks"] == identity, "CPU root process identity changed")
        require(root_identity(pid, usage) == identity, "root process identity changed")
        runner([SAMPLER_DIR / "capture_native_footprint.py", "--pid", pid,
                "--out", slot_dir / "footprint"], deadline, clock)
        footprint = json.loads((slot_dir / "footprint" / "capture.json").read_text(encoding="utf8"))
        require(footprint["status"] == "ok" and footprint["root_pid"] == pid,
                "footprint root process mismatch")
        require(root_identity(pid, usage) == identity, "root process identity changed")
        if observe:
            after = observe_frontmost(pid, deadline, clock)
            require(root_identity(pid, usage) == identity, "root process identity changed")
            evidence = {"index": index, "root_pid": pid, "root_start_ticks": identity,
                        "before": before, "after": after}
            (slot_dir / "frontmost.json").write_text(json.dumps(evidence) + "\n", encoding="utf8")
        require(clock() <= deadline, "slot exceeded deadline")
        result.update(status="ok", cpu_percent=cpu["metrics"]["cpu_percent"],
                      phys_footprint_bytes=footprint["metric"]["value"])
    except KeyboardInterrupt:
        result.update(reason="capture interrupted", interrupted=True)
    except (ValueError, OSError, KeyError, StopIteration, TypeError) as error:
        result["reason"] = str(error) or type(error).__name__
    result["ended_monotonic_ns"] = time.monotonic_ns()
    result["artifacts"] = artifact_list(directory, slot_dir)
    return result


def collect(pid, directory, slots=120, interval=15.0, cpu_seconds=1.0,
            usage=None, clock=time.monotonic, sleep=time.sleep, slot_capture=capture_slot, observe=False):
    """Run on a fixed grid, recording late slots without catching them up."""
    require(type(pid) is int and pid > 0, "root PID must be positive")
    require(type(slots) is int and 1 <= slots <= MAX_SLOTS, "slots must be between 1 and 480")
    require(2 <= interval <= 300, "interval must be between 2 and 300 seconds")
    require(0.1 <= cpu_seconds <= 60 and cpu_seconds < interval,
            "CPU duration must be at least 0.1 seconds and shorter than the slot")
    usage = usage or MacProcessUsage()
    identity = root_identity(pid, usage)
    directory = Path(directory)
    directory.mkdir(exist_ok=False)
    start = clock()
    summary = {"status": "running", "platform": "darwin-arm64", "root_pid": pid,
               "root_start_ticks": identity, "slots_requested": slots, "interval_seconds": interval,
               "cpu_seconds": cpu_seconds, "start_monotonic_seconds": start, "slots": []}
    if observe:
        summary["observe_frontmost"] = True
        slot_capture = partial(slot_capture, observe=True)
    write_summary(directory, summary)
    try:
        for index in range(slots):
            scheduled = start + index * interval
            while (delay := scheduled - clock()) > 0:
                sleep(delay)
            now = clock()
            if now - scheduled > min(MAX_START_DELAY_SECONDS, interval / 2):
                result = {"index": index, "status": "missed", "reason": "slot start was late"}
            else:
                try:
                    require(root_identity(pid, usage) == identity, "root process identity changed")
                except (ValueError, OSError) as error:
                    result = {"index": index, "status": "failed", "reason": str(error)}
                    summary["reason"] = "root process is no longer available with its original identity"
                else:
                    result = slot_capture(pid, identity, usage, directory, index, scheduled + interval,
                                          cpu_seconds, clock)
            result["scheduled_monotonic_seconds"] = scheduled
            summary["slots"].append(result)
            write_summary(directory, summary)
            if result.get("interrupted"):
                summary["status"] = "interrupted"
                break
            if "reason" in summary:
                summary["status"] = "incomplete"
                break
        else:
            while (remaining := start + slots * interval - clock()) > 0:
                sleep(remaining)
            summary["status"] = "ok" if all(s["status"] == "ok" for s in summary["slots"]) else "incomplete"
    except (KeyboardInterrupt, OSError, ValueError) as error:
        summary["status"] = "interrupted"
        summary["reason"] = str(error) or type(error).__name__
        raise
    finally:
        summary["end_monotonic_seconds"] = clock()
        summary["counts"] = {status: sum(s["status"] == status for s in summary["slots"])
                             for status in ("ok", "failed", "missed")}
        summary["counts"]["not_run"] = slots - len(summary["slots"])
        write_summary(directory, summary)
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pid", required=True, type=int, help="live application root PID")
    parser.add_argument("--out", required=True, type=Path, help="new evidence directory")
    parser.add_argument("--slots", type=int, default=120, help="number of slots, 1–480")
    parser.add_argument("--interval", type=float, default=15.0, help="slot spacing in seconds")
    parser.add_argument("--cpu-seconds", type=float, default=1.0, help="CPU sampling interval")
    parser.add_argument("--observe-frontmost", action="store_true",
                        help="sample macOS frontmost state before and after each resource capture")
    args = parser.parse_args()
    # Route termination through the same cleanup and summary path as Ctrl+C.
    previous_handler = signal.signal(signal.SIGTERM, signal.default_int_handler)
    try:
        require(platform.system() == "Darwin" and platform.machine() == "arm64",
                "sustained capture requires native macOS ARM64")
        summary = collect(args.pid, args.out, args.slots, args.interval, args.cpu_seconds,
                          observe=args.observe_frontmost)
    except (ValueError, OSError, KeyboardInterrupt) as error:
        print(f"Sustained capture failed: {str(error) or type(error).__name__}", file=sys.stderr)
        return 1
    finally:
        signal.signal(signal.SIGTERM, previous_handler)
    print(json.dumps({"status": summary["status"], "counts": summary["counts"]}))
    return 0 if summary["status"] == "ok" else 1


if __name__ == "__main__":
    raise SystemExit(main())
