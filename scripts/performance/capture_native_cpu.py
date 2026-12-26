#!/usr/bin/env python3
"""Capture a macOS ARM64 process-family CPU interval for the native report.

The output is one measurement JSON artifact. CPU is the sum of each process's
user and system time divided by its own elapsed wall time. One busy core is
100%, so a multi-core process family can exceed 100%. Processes that start and
exit entirely between snapshots cannot be observed. A changed endpoint family
or reused PID fails the capture. The sampler does not measure GPU or power.
"""

import argparse
import ctypes
import json
from pathlib import Path
import platform
import sys
import time

from capture_native_footprint import family
from native_samples_evidence import cpu_interval_percent, require


class MachTimebase(ctypes.Structure):
    _fields_ = [("numer", ctypes.c_uint32), ("denom", ctypes.c_uint32)]


class RusageV0(ctypes.Structure):
    # Layout of struct rusage_info_v0 in the macOS SDK sys/resource.h.
    _fields_ = [("uuid", ctypes.c_ubyte * 16)] + [
        (name, ctypes.c_uint64) for name in (
            "user", "system", "idle", "interrupt", "pageins", "wired", "resident",
            "footprint", "start", "exit",
        )
    ]


class MacProcessUsage:
    def __init__(self):
        require(platform.system() == "Darwin" and platform.machine() == "arm64",
                "CPU capture requires native macOS ARM64")
        self.lib = ctypes.CDLL(None, use_errno=True)
        self.lib.mach_timebase_info.argtypes = [ctypes.POINTER(MachTimebase)]
        self.lib.mach_timebase_info.restype = ctypes.c_int
        self.lib.proc_pid_rusage.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_void_p]
        self.lib.proc_pid_rusage.restype = ctypes.c_int
        timebase = MachTimebase()
        require(self.lib.mach_timebase_info(ctypes.byref(timebase)) == 0 and timebase.denom > 0,
                "mach_timebase_info failed")
        self.timebase = {"numer": timebase.numer, "denom": timebase.denom}

    def sample(self, pid, ppid):
        usage = RusageV0()
        before = time.monotonic_ns()
        result = self.lib.proc_pid_rusage(pid, 0, ctypes.byref(usage))
        after = time.monotonic_ns()
        require(result == 0, f"proc_pid_rusage failed for PID {pid} (errno {ctypes.get_errno()})")
        require(usage.start > 0 and usage.exit == 0, f"PID {pid} is no longer live")
        return {"pid": pid, "ppid": ppid, "start_ticks": usage.start,
                "user_ticks": usage.user, "system_ticks": usage.system,
                "before_ns": before, "after_ns": after}


def snapshot(root, usage):
    members = family(root)
    samples = [usage.sample(pid, parent) for pid, parent in sorted(members.items())]
    require(family(root) == members, "CPU process family changed during snapshot")
    return samples


def capture(root, seconds, usage):
    """Capture stable endpoint families. A failed sample never produces a CPU metric."""
    require(type(root) is int and root > 0, "root PID must be positive")
    require(0.1 <= seconds <= 60, "interval must be between 0.1 and 60 seconds")
    interval = {"platform": "darwin-arm64", "root_pid": root,
                "timebase": usage.timebase, "snapshots": []}
    interval["snapshots"].append(snapshot(root, usage))
    time.sleep(seconds)
    interval["snapshots"].append(snapshot(root, usage))
    percent = cpu_interval_percent(interval)
    return {"method": "process_sampler", "metrics": {"cpu_percent": percent}, "cpu_interval": interval}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pid", type=int, required=True, help="live application root PID")
    parser.add_argument("--seconds", type=float, default=1.0, help="sleep between snapshots, 0.1 to 60 seconds")
    parser.add_argument("--out", type=Path, required=True, help="new measurement JSON file")
    args = parser.parse_args()
    try:
        result = capture(args.pid, args.seconds, MacProcessUsage())
        with args.out.open("x", encoding="utf8") as output:
            json.dump(result, output, indent=2, allow_nan=False)
            output.write("\n")
    except (ValueError, OSError) as error:
        print(f"CPU capture failed: {error}", file=sys.stderr)
        return 1
    print(json.dumps(result["metrics"]))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
