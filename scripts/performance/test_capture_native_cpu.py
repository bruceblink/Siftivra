"""Tests for CPU interval arithmetic and report validation using synthetic counters."""

import copy
import json
import unittest

from native_samples_evidence import cpu_interval_percent, validate_metric


def interval():
    first = [
        {"pid": 42, "ppid": 1, "start_ticks": 10, "user_ticks": 100, "system_ticks": 20,
         "before_ns": 1000, "after_ns": 1020},
        {"pid": 43, "ppid": 42, "start_ticks": 11, "user_ticks": 200, "system_ticks": 30,
         "before_ns": 1030, "after_ns": 1050},
    ]
    last = copy.deepcopy(first)
    for sample in last:
        sample["before_ns"] += 1000
        sample["after_ns"] += 1000
        sample["user_ticks"] += 20
        sample["system_ticks"] += 5
    return {"platform": "darwin-arm64", "root_pid": 42, "timebase": {"numer": 40, "denom": 1},
            "snapshots": [first, last]}


class CpuIntervalTests(unittest.TestCase):
    def test_cpu_uses_each_process_elapsed_time_and_can_exceed_one_core(self):
        self.assertEqual(cpu_interval_percent(interval()), 200.0)

    def test_report_recalculates_embedded_interval(self):
        sample = interval()
        measurement = {"method": "process_sampler", "metrics": {"cpu_percent": 200}, "cpu_interval": sample}
        raw = [({"kind": "measurement"}, json.dumps(measurement).encode())]
        validate_metric("cpu_percent", {"value": 200, "raw": [0]}, raw)
        measurement["metrics"]["cpu_percent"] = 199
        raw = [({"kind": "measurement"}, json.dumps(measurement).encode())]
        with self.assertRaisesRegex(ValueError, "interval counters"):
            validate_metric("cpu_percent", {"value": 199, "raw": [0]}, raw)

    def test_rejects_process_changes_and_invalid_counters(self):
        for mutation in ("exit", "new", "reuse", "reparent", "counter", "overlap", "timebase", "orphan"):
            sample = interval()
            last = sample["snapshots"][1]
            if mutation == "exit":
                last.pop()
            elif mutation == "new":
                last.append({**last[1], "pid": 44})
            elif mutation == "reuse":
                last[1]["start_ticks"] += 1
            elif mutation == "reparent":
                last[1]["ppid"] = 1
            elif mutation == "counter":
                last[1]["user_ticks"] = 0
            elif mutation == "overlap":
                last[1]["before_ns"] = 1000
            elif mutation == "timebase":
                sample["timebase"]["denom"] = 0
            elif mutation == "orphan":
                sample["snapshots"][0][1]["ppid"] = 999
            with self.subTest(mutation=mutation), self.assertRaises(ValueError):
                cpu_interval_percent(sample)


if __name__ == "__main__":
    unittest.main()
