#!/usr/bin/env python3
"""Validate and summarize paired native samples without dropping slow or noisy values.

Input is JSONL. The first line is a session, then one line per pair in execution
order. See --example for the schema and --conditions for the per-scenario hash.
Raw paths are relative to the JSONL directory. Each raw artifact needs its SHA-256.
Footprint requires a `ps -axo pid=,ppid=` artifact and one `footprint -p PID
--noCategories -f bytes` artifact per process. Loopback artifacts use the JSONL
format from loopback_feed.py; optional first_sequence/last_sequence select a
contiguous range. Measurement artifacts are JSON {method, metrics} records.
The report is a validation of supplied evidence, not proof of native acceptance.

Run --example to print an unmeasured template and FILE --conditions to get the
scenario hashes. Replace example revisions and conditions with actual values.
Each attempt has status, reason, commit, lock_sha256, conditions_sha256, raw,
metrics and missing. A metric is {value, raw: [artifact indexes]}; footprint
also needs root_pid. An artifact is {kind, path, sha256}. Kinds are process_tree,
footprint, loopback, measurement and other. Missing metrics need a reason.
Request counts include failures. Byte counts include complete 2xx server
writes only and cannot establish client consumption. --require-complete checks
minimum paired counts, not performance targets or trace authenticity.
"""

import argparse
import json
from pathlib import Path
import sys

from native_samples_evidence import METRICS, digest, is_digest, load_artifacts, number, require, validate_metric


APPS = ("latestnews", "siftivra")
MIN_PAIRS = {"cold": 10, "warm": 10, "interaction": 7, "soak": 1}
STATUSES = {"ok", "noisy", "failed", "not_run"}
MACHINE_FIELDS = ("id", "os", "arch", "display", "resolution", "fonts", "power")


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def condition_hash(session, scenario):
    return digest(canonical({"machine": session["machine"], "fixture_sha256": session["fixture_sha256"],
                             "scenario": scenario}))


def validate_session(session):
    require(session.get("type") == "session" and session.get("version") == 1, "invalid session header")
    machine = session["machine"]
    require(all(isinstance(machine.get(key), str) and machine[key].strip() for key in MACHINE_FIELDS),
            "machine must identify device, OS, display, resolution, fonts and power")
    require(number(machine.get("refresh_hz")) and machine["refresh_hz"] > 0, "invalid refresh_hz")
    require(is_digest(session.get("fixture_sha256")), "invalid fixture SHA-256")
    require(set(session["apps"]) == set(APPS), "session needs both apps")
    for app in APPS:
        info = session["apps"][app]
        require(is_digest(info.get("commit"), 40) and is_digest(info.get("lock_sha256"))
                and isinstance(info.get("runtime"), str) and info["runtime"].strip(), "invalid app revision or runtime")
    scenarios = {}
    for scenario in session["scenarios"]:
        key = scenario["id"]
        require(isinstance(key, str) and key and key not in scenarios, "duplicate or invalid scenario id")
        require(scenario.get("kind") in MIN_PAIRS, "invalid scenario kind")
        require(all(isinstance(scenario.get(k), str) and scenario[k].strip() for k in ("cache", "workload")),
                "scenario needs cache and workload")
        require(number(scenario.get("update_hz")), "scenario needs update_hz")
        metrics = scenario["metrics"]
        require(isinstance(metrics, list) and metrics and len(set(metrics)) == len(metrics)
                and all(metric in METRICS for metric in metrics), "invalid scenario metrics")
        scenarios[key] = scenario
    require(bool(scenarios), "no scenarios declared")
    return scenarios


def validate_attempt(attempt, app, session, scenario, base):
    require(attempt.get("status") in STATUSES, "invalid attempt status")
    status = attempt["status"]
    require(isinstance(attempt.get("reason"), str) and (status == "ok" or attempt["reason"].strip()),
            "non-ok attempts need a reason")
    require(attempt.get("conditions_sha256") == condition_hash(session, scenario), "conditions differ from session")
    for key in ("commit", "lock_sha256"):
        require(attempt.get(key) == session["apps"][app][key], f"{app} {key} differs from session")
    artifacts = load_artifacts(attempt["raw"], base)
    metrics = attempt["metrics"]
    missing = attempt.get("missing", {})
    expected = set(scenario["metrics"])
    require(isinstance(metrics, dict) and isinstance(missing, dict) and set(metrics).isdisjoint(missing)
            and set(metrics) | set(missing) == expected, "each requested metric needs a value or missing reason")
    require(all(isinstance(reason, str) and reason.strip() for reason in missing.values()), "missing reason is empty")
    require(status != "not_run" or not metrics, "not_run cannot contain measurements")
    require(status != "ok" or not missing, "ok cannot omit a requested metric")
    for name, metric in metrics.items():
        validate_metric(name, metric, artifacts)
    return artifacts


def check_loopback_overlap(app, artifacts, metrics, used):
    # A log range may serve both byte and count metrics in the same attempt.
    from native_samples_evidence import loopback_events

    indexes = {i for name, metric in metrics.items() if METRICS[name] == "loopback" for i in metric["raw"]}
    current = set()
    tag_presence = set()
    errors = incomplete = 0
    for index in indexes:
        entry, data = artifacts[index]
        for event in loopback_events(entry, data):
            tag_presence.add("client" in event)
            require(event.get("client", app) == app, f"loopback client differs from {app} attempt")
            key = (entry["sha256"], event["sequence"])
            require(key not in current, "duplicate loopback event in attempt")
            current.add(key)
            errors += not 200 <= event["status"] < 300
            incomplete += not event["body_complete"]
    require(len(tag_presence) <= 1, "mixed tagged and untagged loopback client evidence")
    require(current.isdisjoint(used), "loopback events reused across attempts")
    used.update(current)
    return errors, incomplete


def percentile(sorted_values, probability):
    position = (len(sorted_values) - 1) * probability
    low = int(position)
    high = min(low + 1, len(sorted_values) - 1)
    return sorted_values[low] + (sorted_values[high] - sorted_values[low]) * (position - low)


def distribution(values):
    if not values:
        return None
    ordered = sorted(values)
    return {"n": len(ordered), "min": ordered[0], "p50": percentile(ordered, .5),
            "p95": percentile(ordered, .95), "p99": percentile(ordered, .99), "max": ordered[-1]}


def summarize_metric(pairs, name):
    values = {app: [] for app in APPS}
    deltas, ratios = [], []
    zero_baselines = 0
    complete_pairs = 0
    for pair in pairs:
        attempts = [pair["attempts"][app] for app in APPS]
        measurements = [attempt["metrics"].get(name, {}).get("value") for attempt in attempts]
        for app, value in zip(APPS, measurements):
            if value is not None:
                values[app].append(value)
        if all(value is not None for value in measurements):
            baseline, candidate = measurements
            deltas.append(candidate - baseline)
            if baseline != 0:
                ratios.append(candidate / baseline)
            else:
                zero_baselines += 1
            if all(attempt["status"] in ("ok", "noisy") for attempt in attempts):
                complete_pairs += 1
    return {"measured_pairs": len(deltas), "completed_pairs": complete_pairs, "zero_baselines": zero_baselines,
            "apps": {app: distribution(values[app]) for app in APPS},
            "candidate_minus_baseline": distribution(deltas), "candidate_over_baseline": distribution(ratios),
            "status": "MEASURED" if any(values.values()) else "NOT_RUN"}


def build_report(session, pairs, base):
    scenarios = validate_session(session)
    groups = {key: [] for key in scenarios}
    http_errors = {key: {app: 0 for app in APPS} for key in scenarios}
    incomplete_bodies = {key: {app: 0 for app in APPS} for key in scenarios}
    used_events = set()
    previous = None
    for index, pair in enumerate(pairs, 1):
        require(pair.get("type") == "pair" and pair.get("index") == index, "pair indexes must be consecutive")
        require(pair.get("scenario") in scenarios, "unknown scenario")
        order = pair["order"]
        require(order in [list(APPS), list(reversed(APPS))], "invalid app order")
        require(previous is None or order == list(reversed(previous)), "app order must alternate")
        previous = order
        require(set(pair["attempts"]) == set(APPS), "pair must contain both attempts")
        scenario = scenarios[pair["scenario"]]
        for app in order:
            attempt = pair["attempts"][app]
            artifacts = validate_attempt(attempt, app, session, scenario, base)
            errors, incomplete = check_loopback_overlap(app, artifacts, attempt["metrics"], used_events)
            http_errors[pair["scenario"]][app] += errors
            incomplete_bodies[pair["scenario"]][app] += incomplete
        groups[pair["scenario"]].append(pair)

    summaries = {}
    for key, scenario in scenarios.items():
        group = groups[key]
        minimum = MIN_PAIRS[scenario["kind"]]
        metrics = {name: summarize_metric(group, name) for name in scenario["metrics"]}
        status_counts = {app: {status: sum(p["attempts"][app]["status"] == status for p in group)
                               for status in sorted(STATUSES)} for app in APPS}
        summaries[key] = {"minimum_pairs": minimum, "attempted_pairs": len(group), "status_counts": status_counts,
                          "loopback_non_2xx": http_errors[key],
                          "loopback_incomplete_bodies": incomplete_bodies[key],
                          "metrics": metrics, "sampling_complete": all(m["completed_pairs"] >= minimum for m in metrics.values()),
                          "unmeasured": {name: session.get("unmeasured", {}).get(name, "not requested in this scenario")
                                         for name in METRICS if name not in metrics},
                          "quality_review_required": any(http_errors[key].values()) or any(incomplete_bodies[key].values()) or
                          any(p["attempts"][app]["status"] != "ok" for p in group for app in APPS)}
    measured = {name for s in scenarios.values() for name in s["metrics"]}
    absent_kinds = sorted(set(MIN_PAIRS) - {s["kind"] for s in scenarios.values()})
    return {"version": 1, "session": session, "scenarios": summaries, "missing_scenario_kinds": absent_kinds,
            "unmeasured": {name: session.get("unmeasured", {}).get(name, "not requested or measured")
                           for name in METRICS if name not in measured},
            "sampling_complete": not absent_kinds and all(s["sampling_complete"] for s in summaries.values()),
            "acceptance": "NOT_EVALUATED", "pairs": pairs,
            "notes": ["All measured values, including noisy and failed attempts, are included in distributions.",
                      "Percentiles use linear interpolation; deltas are candidate minus baseline.",
                      "Ratios with a zero baseline are undefined; zero_baselines counts them.",
                      "Loopback bytes count complete 2xx server writes, not confirmed client consumption.",
                      "Footprint sums process phys_footprint and can count shared mappings more than once.",
                      "Measurement JSON declares its method; verify its underlying native trace separately.",
                      "Only recorded raw artifacts are validated; native presentation and power require their own traces."]}


def example():
    """A deliberately unmeasured template. Replace every placeholder before use."""
    metrics = ["phys_footprint_bytes", "loopback_requests", "loopback_response_bytes"]
    session = {"type": "session", "version": 1,
               "machine": {"id": "EXAMPLE", "os": "EXAMPLE", "arch": "EXAMPLE", "display": "EXAMPLE",
                           "resolution": "EXAMPLE", "refresh_hz": 60, "fonts": "EXAMPLE", "power": "EXAMPLE"},
               "fixture_sha256": "0" * 64,
               "apps": {app: {"commit": "0" * 40, "lock_sha256": "0" * 64, "runtime": "EXAMPLE"} for app in APPS},
               "scenarios": [{"id": kind, "kind": kind, "cache": kind, "workload": "EXAMPLE",
                              "update_hz": 0, "metrics": metrics} for kind in MIN_PAIRS]}
    pairs = []
    for index, scenario in enumerate(session["scenarios"], 1):
        attempts = {app: {"status": "not_run", "reason": "EXAMPLE only", "commit": session["apps"][app]["commit"],
                          "lock_sha256": session["apps"][app]["lock_sha256"],
                          "conditions_sha256": condition_hash(session, scenario), "raw": [], "metrics": {},
                          "missing": {name: "not measured" for name in metrics}} for app in APPS}
        order = list(APPS if index % 2 else reversed(APPS))
        pairs.append({"type": "pair", "index": index, "scenario": scenario["id"], "order": order, "attempts": attempts})
    return [session, *pairs]


def read_input(path):
    def invalid_constant(value):
        raise ValueError(f"invalid JSON constant: {value}")
    with path.open(encoding="utf8") as stream:
        rows = [json.loads(line, parse_constant=invalid_constant) for line in stream if line.strip()]
    require(rows, "empty input")
    return rows[0], rows[1:]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path, nargs="?")
    parser.add_argument("--example", action="store_true", help="print an unmeasured JSONL template")
    parser.add_argument("--conditions", action="store_true", help="print scenario condition hashes")
    parser.add_argument("--output", type=Path, help="create a new JSON report file")
    parser.add_argument("--require-complete", action="store_true", help="exit 2 when minimum sampling is incomplete")
    args = parser.parse_args()
    try:
        if args.example:
            require(args.input is None and not args.conditions and not args.output, "--example cannot be combined with input")
            for row in example():
                print(json.dumps(row, ensure_ascii=False))
            return 0
        require(args.input is not None, "input is required")
        session, pairs = read_input(args.input)
        validate_session(session)
        if args.conditions:
            result = {s["id"]: condition_hash(session, s) for s in session["scenarios"]}
        else:
            result = build_report(session, pairs, args.input.resolve().parent)
        output = json.dumps(result, ensure_ascii=False, indent=2, allow_nan=False) + "\n"
        if args.output:
            with args.output.open("x", encoding="utf8") as stream:
                stream.write(output)
        else:
            sys.stdout.write(output)
        return 2 if args.require_complete and not args.conditions and not result["sampling_complete"] else 0
    except (ValueError, KeyError, TypeError, OSError, OverflowError) as error:
        parser.exit(1, f"{parser.prog}: {error}\n")


if __name__ == "__main__":
    raise SystemExit(main())
