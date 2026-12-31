#!/usr/bin/env python3
"""Verify a sustained capture directory and summarize its single-app samples.

The capture summary and its raw files must remain together. A complete run
means the requested resource samples were collected, not that S3 passed.
"""

import argparse
import json
from pathlib import Path
import sys

from native_samples_evidence import cpu_interval_percent, load_artifacts, number, require, validate_metric
from native_samples_report import distribution


def slot_artifacts(slot, root):
    """Verify every listed hash and keep paths inside the slot directory."""
    prefix = f"slot-{slot['index']:03d}/"
    entries = slot.get("artifacts", [])
    require(isinstance(entries, list), "slot artifacts must be an array")
    paths = [entry["path"] for entry in entries]
    require(len(set(paths)) == len(paths) and all(path.startswith(prefix) and ".." not in Path(path).parts
                                                for path in paths),
            "duplicate or misplaced slot artifact")
    return load_artifacts([dict(entry, kind="other") for entry in entries], root)


def frontmost_state(files, slot, pid, identity, interval, capture, observe):
    """Only classify observed endpoints, never infer visibility between them."""
    require(("frontmost.json" in files) == observe, "frontmost evidence declaration mismatch")
    if not observe:
        return "unobserved"
    data = json.loads(files["frontmost.json"])
    require(isinstance(data, dict) and all(type(data.get(key)) is int and data[key] == value
            for key, value in (("index", slot["index"]), ("root_pid", pid), ("root_start_ticks", identity))),
            "frontmost slot or process identity mismatch")
    before, after = data.get("before"), data.get("after")
    for point in (before, after):
        require(isinstance(point, dict) and type(point.get("at_ns")) is int and
                point.get("state") in ("frontmost", "other", "unknown"), "invalid frontmost observation")
    samples = [sample for snapshot in interval["snapshots"] for sample in snapshot]
    require(slot["started_monotonic_ns"] <= before["at_ns"] <= capture["start_monotonic_ns"]
            <= capture["end_monotonic_ns"] <= after["at_ns"] <= slot["ended_monotonic_ns"]
            and all(before["at_ns"] <= sample["before_ns"] <= sample["after_ns"] <= after["at_ns"]
                    for sample in samples), "frontmost observations must bracket resource capture")
    states = (before["state"], after["state"])
    if "other" in states:
        return "other"
    return "unknown" if "unknown" in states else "both"


def verify_slot(slot, root, pid, identity, observe):
    artifacts = slot_artifacts(slot, root)
    if slot["status"] != "ok":
        require("cpu_percent" not in slot and "phys_footprint_bytes" not in slot,
                "failed slots cannot contain accepted metrics")
        return
    prefix = f"slot-{slot['index']:03d}/"
    files = {entry["path"].removeprefix(prefix): data for entry, data in artifacts}
    hashes = {entry["path"].removeprefix(prefix): entry["sha256"] for entry, _ in artifacts}
    require("cpu.json" in files and "footprint/capture.json" in files, "missing slot evidence")
    cpu = json.loads(files["cpu.json"])
    require(cpu.get("method") == "process_sampler" and "cpu_interval" in cpu, "missing CPU interval")
    interval = cpu["cpu_interval"]
    require(interval.get("root_pid") == pid, "CPU root PID mismatch")
    expected_cpu = cpu_interval_percent(interval)
    for snapshot in interval["snapshots"]:
        require(next(sample for sample in snapshot if sample["pid"] == pid)["start_ticks"] == identity,
                "CPU root identity mismatch")
        for sample in snapshot:
            require(slot["started_monotonic_ns"] <= sample["before_ns"] <= sample["after_ns"]
                    <= slot["ended_monotonic_ns"], "CPU sample outside slot")
    require(number(cpu["metrics"]["cpu_percent"]) and number(slot["cpu_percent"])
            and cpu["metrics"]["cpu_percent"] == slot["cpu_percent"] == expected_cpu, "CPU metric mismatch")

    capture = json.loads(files["footprint/capture.json"])
    require(capture.get("status") == "ok" and capture.get("root_pid") == pid, "footprint root PID mismatch")
    require(slot["started_monotonic_ns"] <= capture["start_monotonic_ns"] <= capture["end_monotonic_ns"]
            <= slot["ended_monotonic_ns"], "footprint outside slot")
    raw = capture["raw"]
    footprint_artifacts = load_artifacts(raw, root / prefix / "footprint")
    for entry in raw:
        require(hashes.get("footprint/" + entry["path"]) == entry["sha256"],
                "footprint artifact missing from slot manifest")
    metric = capture["metric"]
    require(metric.get("root_pid") == pid, "footprint metric root mismatch")
    validate_metric("phys_footprint_bytes", metric, footprint_artifacts)
    require(metric["value"] == slot["phys_footprint_bytes"], "footprint metric mismatch")
    return frontmost_state(files, slot, pid, identity, interval, capture, observe)


def verify(summary_path):
    """Validate the fixed grid, terminal counts and raw evidence before reporting."""
    summary_path = Path(summary_path).resolve()
    root = summary_path.parent
    summary = json.loads(summary_path.read_text(encoding="utf8"))
    require(summary.get("platform") == "darwin-arm64", "invalid capture platform")
    status = summary.get("status")
    require(status in ("running", "ok", "incomplete", "interrupted"), "invalid capture status")
    pid, identity = summary["root_pid"], summary["root_start_ticks"]
    requested, interval = summary["slots_requested"], summary["interval_seconds"]
    require(type(pid) is int and pid > 0 and type(identity) is int and identity > 0, "invalid root identity")
    require(type(requested) is int and 1 <= requested <= 480 and number(interval) and 2 <= interval <= 300,
            "invalid capture grid")
    require(number(summary["cpu_seconds"]) and 0.1 <= summary["cpu_seconds"] <= 60
            and summary["cpu_seconds"] < interval, "invalid CPU interval")
    slots = summary["slots"]
    require(isinstance(slots, list) and len(slots) <= requested, "invalid slot count")
    counts = {"ok": 0, "failed": 0, "missed": 0, "not_run": requested - len(slots)}
    observe = summary.get("observe_frontmost", False)
    require(type(observe) is bool, "invalid frontmost declaration")
    foreground = dict.fromkeys(("both", "other", "unknown", "unobserved"), 0)
    cpu, memory = [], []
    start = summary["start_monotonic_seconds"]
    require(number(start), "invalid start time")
    for index, slot in enumerate(slots):
        require(slot.get("index") == index and slot.get("scheduled_monotonic_seconds") == start + index * interval,
                "slot index or schedule mismatch")
        state = slot.get("status")
        require(state in ("ok", "failed", "missed"), "invalid slot status")
        counts[state] += 1
        if state == "ok":
            scheduled_ns = (start + index * interval) * 1_000_000_000
            require(scheduled_ns - 1000 <= slot["started_monotonic_ns"] <= scheduled_ns + interval * 1e9
                    and slot["started_monotonic_ns"] <= slot["ended_monotonic_ns"] <= scheduled_ns + interval * 1e9,
                    "slot timing outside scheduled interval")
        observed = verify_slot(slot, root, pid, identity, observe)
        if state == "ok":
            foreground[observed] += 1
            cpu.append(slot["cpu_percent"])
            memory.append(slot["phys_footprint_bytes"])
    if status != "running":
        require(summary.get("counts") == counts, "terminal counts mismatch")
        end = summary["end_monotonic_seconds"]
        require(number(end) and end >= start and all(slot.get("ended_monotonic_ns", 0) <= end * 1e9 + 1000
                                                     for slot in slots), "invalid terminal time")
    if status == "ok":
        require(counts["ok"] == requested and summary["end_monotonic_seconds"] >= start + requested * interval,
                "successful capture ended before the full grid")
    complete = status == "ok" and requested == 120 and interval == 15 and counts["ok"] == 120
    return {"status": status, "complete_30_minutes": complete, "counts": counts,
            "slots_requested": requested, "interval_seconds": interval,
            "cpu_percent": distribution(cpu), "phys_footprint_bytes": distribution(memory),
            "frontmost_slots": foreground,
            "s3_acceptance": "NOT_EVALUATED"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("summary", type=Path, help="capture summary.json")
    args = parser.parse_args()
    try:
        print(json.dumps(verify(args.summary), indent=2, allow_nan=False))
    except (ValueError, OSError, KeyError, TypeError, StopIteration) as error:
        print(f"Sustained verification failed: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
