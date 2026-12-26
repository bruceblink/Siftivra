"""Validate local raw artifacts used by the paired native samples report."""

import hashlib
import json
import math
from pathlib import Path
import re


METRICS = {
    "phys_footprint_bytes": "footprint",
    "loopback_requests": "loopback",
    "loopback_response_bytes": "loopback",
    "first_visible_ms": "native_present_trace",
    "input_to_present_ms": "native_present_trace",
    "frame_interval_ms": "native_present_trace",
    "dropped_frame_percent": "native_present_trace",
    "cpu_percent": "process_sampler",
    "gpu_percent": "native_gpu_trace",
    "power_watts": "native_power_trace",
    "cache_hit_ratio": "app_event_log",
    "recovery_ms": "native_present_trace",
    "process_exit_ms": "process_sampler",
}
RAW_KINDS = {"process_tree", "footprint", "loopback", "measurement", "other"}
MAX_RAW_BYTES = 64 * 1024 * 1024


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(value):
    return hashlib.sha256(value).hexdigest()


def is_digest(value, length=64):
    return isinstance(value, str) and re.fullmatch(rf"[0-9a-f]{{{length}}}", value) is not None


def number(value):
    return type(value) in (int, float) and math.isfinite(value) and value >= 0


def load_artifacts(raw, base):
    require(isinstance(raw, list), "raw must be an array")
    artifacts = []
    for entry in raw:
        require(isinstance(entry, dict) and entry.get("kind") in RAW_KINDS, "invalid raw kind")
        path = Path(entry["path"])
        require(not path.is_absolute(), "raw path must be relative to the input file")
        resolved = (base / path).resolve()
        require(resolved.is_relative_to(base), "raw path escapes the input directory")
        require(resolved.is_file() and resolved.stat().st_size <= MAX_RAW_BYTES, f"invalid raw file: {path}")
        data = resolved.read_bytes()
        require(is_digest(entry.get("sha256")) and digest(data) == entry["sha256"], f"raw hash mismatch: {path}")
        artifacts.append((entry, data))
    return artifacts


def process_tree(data, root):
    require(type(root) is int and root > 0, "footprint requires root_pid")
    parents = {}
    for line in data.decode().splitlines():
        if not line.strip():
            continue
        match = re.fullmatch(r"\s*(\d+)\s+(\d+)\s*", line)
        require(match is not None, "process_tree must contain ps pid/ppid columns")
        pid, parent = map(int, match.groups())
        require(pid not in parents, "duplicate process_tree pid")
        parents[pid] = parent
    require(root in parents, "root_pid absent from process_tree")
    found = {root}
    while True:
        children = {pid for pid, parent in parents.items() if parent in found} - found
        if not children:
            return found
        found.update(children)


def footprint(data):
    text = data.decode()
    pids = re.findall(r"(?m)^.*\[(\d+)\]:[^\n]*$", text)
    values = re.findall(r"(?m)^\s*phys_footprint:\s*(\d+)\s+B\s*$", text)
    require(len(pids) == len(values) == 1, "footprint must contain one pid and phys_footprint in bytes")
    return int(pids[0]), int(values[0])


def loopback_events(entry, data):
    events = []
    previous = 0
    for line in data.decode().splitlines():
        if not line.strip():
            continue
        event = json.loads(line)
        sequence = event.get("sequence")
        require(type(sequence) is int and sequence > 0 and (previous == 0 or sequence == previous + 1),
                "loopback sequences must be contiguous")
        require(isinstance(event.get("method"), str) and isinstance(event.get("route"), str), "invalid loopback event")
        require(type(event.get("status")) is int and type(event.get("body_complete")) is bool,
                "invalid loopback status or body_complete")
        size = event.get("response_bytes")
        require((event["body_complete"] and type(size) is int and size >= 0)
                or (not event["body_complete"] and size is None), "invalid loopback byte count")
        previous = sequence
        events.append(event)
    first, last = entry.get("first_sequence"), entry.get("last_sequence")
    require((first is None) == (last is None), "loopback requires both sequence bounds")
    if first is not None:
        require(type(first) is int and type(last) is int and 0 < first <= last, "invalid sequence bounds")
        events = [event for event in events if first <= event["sequence"] <= last]
        require(len(events) == last - first + 1, "loopback sequence range has gaps")
    # Old logs have no client field. A selected range must be wholly legacy
    # or belong to exactly one known client, even when the log contains both.
    clients = [event["client"] for event in events if "client" in event]
    require(not clients or (len(clients) == len(events) and
            all(client in ("latestnews", "siftivra") for client in clients) and len(set(clients)) == 1),
            "invalid or mixed loopback client tags")
    return events


def cpu_interval_percent(interval):
    """Recalculate a macOS CPU sample from cumulative Mach ticks and monotonic times."""
    require(isinstance(interval, dict) and interval.get("platform") == "darwin-arm64",
            "invalid CPU interval platform")
    timebase = interval.get("timebase", {})
    require(isinstance(timebase, dict), "invalid Mach timebase")
    numerator, denominator = timebase.get("numer"), timebase.get("denom")
    require(type(numerator) is int and type(denominator) is int and numerator > 0 and denominator > 0,
            "invalid Mach timebase")
    root = interval.get("root_pid")
    require(type(root) is int and root > 0, "invalid CPU root PID")
    snapshots = interval.get("snapshots")
    require(isinstance(snapshots, list) and len(snapshots) == 2, "CPU interval needs two snapshots")
    trees = []
    for snapshot in snapshots:
        require(isinstance(snapshot, list) and 0 < len(snapshot) <= 32, "invalid CPU process count")
        tree = {}
        for sample in snapshot:
            require(isinstance(sample, dict), "invalid CPU sample")
            fields = ("pid", "ppid", "start_ticks", "user_ticks", "system_ticks", "before_ns", "after_ns")
            require(all(type(sample.get(k)) is int and sample[k] >= 0 for k in fields), "invalid CPU sample fields")
            pid = sample["pid"]
            require(pid > 0 and pid not in tree and sample["start_ticks"] > 0
                    and sample["before_ns"] <= sample["after_ns"], "invalid CPU sample identity or time")
            tree[pid] = sample
        require(root in tree, "CPU root missing")
        descendants = {root}
        while True:
            children = {pid for pid, sample in tree.items() if sample["ppid"] in descendants} - descendants
            if not children:
                break
            descendants.update(children)
        require(descendants == set(tree) and tree[root]["ppid"] not in tree, "invalid CPU process tree")
        trees.append(tree)
    first, last = trees
    require(set(first) == set(last), "CPU process family changed")
    percent = 0.0
    for pid, before in first.items():
        after = last[pid]
        require((before["ppid"], before["start_ticks"]) == (after["ppid"], after["start_ticks"]),
                "CPU process identity changed")
        require(after["before_ns"] >= before["after_ns"], "CPU sample intervals overlap")
        user = after["user_ticks"] - before["user_ticks"]
        system = after["system_ticks"] - before["system_ticks"]
        require(user >= 0 and system >= 0, "CPU counters moved backwards")
        elapsed = ((after["before_ns"] - before["before_ns"]) +
                   (after["after_ns"] - before["after_ns"])) / 2
        require(elapsed > 0, "CPU sample duration must be positive")
        percent += (user + system) * numerator / denominator / elapsed * 100
    return round(percent, 6)


def validate_metric(name, metric, artifacts):
    require(name in METRICS and isinstance(metric, dict) and number(metric.get("value")), "invalid metric value")
    indexes = metric.get("raw")
    require(isinstance(indexes, list) and indexes and all(type(i) is int and 0 <= i < len(artifacts) for i in indexes)
            and len(set(indexes)) == len(indexes), "metric requires distinct raw indexes")
    selected = [artifacts[i] for i in indexes]
    method = METRICS[name]
    if method == "footprint":
        trees = [data for entry, data in selected if entry["kind"] == "process_tree"]
        samples = [footprint(data) for entry, data in selected if entry["kind"] == "footprint"]
        require(len(trees) == 1 and len(samples) == len(selected) - 1, "footprint needs one process_tree and all pid samples")
        pids = [pid for pid, _ in samples]
        require(len(set(pids)) == len(pids) and set(pids) == process_tree(trees[0], metric.get("root_pid")),
                "footprint samples must cover exactly the process tree")
        expected = sum(value for _, value in samples)
    elif method == "loopback":
        require(len(selected) == 1 and selected[0][0]["kind"] == "loopback", "loopback metric needs one log")
        events = loopback_events(*selected[0])
        # A successful server write does not prove the client consumed the body.
        expected = len(events) if name == "loopback_requests" else sum(
            e["response_bytes"] for e in events if e["body_complete"] and 200 <= e["status"] < 300
        )
    else:
        require(len(selected) == 1 and selected[0][0]["kind"] == "measurement", "metric needs a measurement artifact")
        measurement = json.loads(selected[0][1])
        require(measurement.get("method") == method, f"{name} requires {method}")
        expected = measurement.get("metrics", {}).get(name)
        require(number(expected), "measurement artifact lacks a valid metric")
        if name == "cpu_percent" and "cpu_interval" in measurement:
            require(expected == cpu_interval_percent(measurement["cpu_interval"]),
                    "CPU metric disagrees with interval counters")
    require(metric["value"] == expected, f"{name} disagrees with raw evidence")
