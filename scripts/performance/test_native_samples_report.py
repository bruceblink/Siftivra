"""Software tests for the native paired-evidence validator. No native claims."""

import copy
import json
from pathlib import Path
import tempfile
import unittest

from native_samples_evidence import digest, loopback_events, validate_metric
from native_samples_report import APPS, build_report, condition_hash, example


class NativeSamplesTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name).resolve()
        self.session = example()[0]
        self.sequence = 0

    def artifact(self, kind, data):
        name = f"raw-{len(list(self.base.iterdir()))}.txt"
        (self.base / name).write_bytes(data)
        return {"kind": kind, "path": name, "sha256": digest(data)}

    def attempt(self, app, scenario, status="ok", value=100):
        self.sequence += 1
        tree = self.artifact("process_tree", b"42 1\n43 42\n99 1\n")
        one = self.artifact("footprint", f"app [42]: 64-bit\n phys_footprint: {value} B\n".encode())
        two = self.artifact("footprint", b"helper [43]: 64-bit\n phys_footprint: 10 B\n")
        log = self.artifact("loopback", (json.dumps({"sequence": self.sequence, "method": "GET", "route": "/api/v1/node",
                                                     "status": 200, "response_bytes": 50, "body_complete": True}) + "\n").encode())
        return {"status": status, "reason": "" if status == "ok" else "synthetic quality issue",
                "commit": self.session["apps"][app]["commit"], "lock_sha256": self.session["apps"][app]["lock_sha256"],
                "conditions_sha256": condition_hash(self.session, scenario), "raw": [tree, one, two, log],
                "metrics": {"phys_footprint_bytes": {"value": value + 10, "raw": [0, 1, 2], "root_pid": 42},
                            "loopback_requests": {"value": 1, "raw": [3]},
                            "loopback_response_bytes": {"value": 50, "raw": [3]}}, "missing": {}}

    def pairs(self, counts=(10, 10, 7, 1)):
        pairs = []
        for scenario, count in zip(self.session["scenarios"], counts):
            for _ in range(count):
                index = len(pairs) + 1
                order = list(APPS if index % 2 else reversed(APPS))
                attempts = {app: self.attempt(app, scenario) for app in order}
                pairs.append({"type": "pair", "index": index, "scenario": scenario["id"], "order": order,
                              "attempts": attempts})
        return pairs

    def test_minimums_and_statistics_include_noisy_and_failed_values(self):
        pairs = self.pairs()
        pairs[0]["attempts"]["latestnews"]["status"] = "noisy"
        pairs[0]["attempts"]["latestnews"]["reason"] = "synthetic noise"
        pairs[1]["attempts"]["siftivra"]["status"] = "failed"
        pairs[1]["attempts"]["siftivra"]["reason"] = "synthetic failure after measurement"
        report = build_report(self.session, pairs, self.base)
        cold = report["scenarios"]["cold"]
        self.assertFalse(report["sampling_complete"])
        self.assertTrue(cold["quality_review_required"])
        self.assertEqual(cold["metrics"]["phys_footprint_bytes"]["apps"]["siftivra"]["n"], 10)
        self.assertEqual(cold["metrics"]["phys_footprint_bytes"]["completed_pairs"], 9)
        self.assertEqual(report["acceptance"], "NOT_EVALUATED")
        self.assertEqual(len(report["pairs"]), 28)
        self.assertEqual(cold["unmeasured"]["gpu_percent"], "not requested in this scenario")

    def test_complete_and_partial_reports(self):
        self.assertFalse(build_report(self.session, [], self.base)["sampling_complete"])
        self.assertTrue(build_report(self.session, self.pairs(), self.base)["sampling_complete"])

    def test_missing_soak_scenario_cannot_complete_sampling(self):
        self.session["scenarios"] = [s for s in self.session["scenarios"] if s["kind"] != "soak"]
        report = build_report(self.session, self.pairs((10, 10, 7)), self.base)
        self.assertEqual(report["missing_scenario_kinds"], ["soak"])
        self.assertFalse(report["sampling_complete"])

    def test_soak_requires_a_completed_pair_for_each_metric(self):
        pairs = self.pairs()
        attempt = pairs[-1]["attempts"]["siftivra"]
        del attempt["metrics"]["phys_footprint_bytes"]
        attempt["missing"]["phys_footprint_bytes"] = "capture unavailable"
        attempt.update(status="noisy", reason="footprint unavailable")
        report = build_report(self.session, pairs, self.base)
        soak = report["scenarios"]["soak"]
        self.assertFalse(report["sampling_complete"])
        self.assertEqual(soak["metrics"]["phys_footprint_bytes"]["completed_pairs"], 0)
        self.assertEqual(soak["metrics"]["loopback_requests"]["completed_pairs"], 1)
        self.assertEqual(report["acceptance"], "NOT_EVALUATED")

    def test_example_includes_unmeasured_soak(self):
        session, *pairs = example()
        report = build_report(session, pairs, self.base)
        self.assertEqual(report["missing_scenario_kinds"], [])
        self.assertFalse(report["sampling_complete"])
        soak = report["scenarios"]["soak"]
        self.assertEqual(soak["status_counts"]["siftivra"]["not_run"], 1)
        self.assertEqual(soak["metrics"]["phys_footprint_bytes"]["completed_pairs"], 0)

    def test_rejects_order_conditions_hash_and_uncovered_tree(self):
        pairs = self.pairs((2, 0, 0))
        for mutation in ("order", "conditions", "hash", "tree", "count", "missing"):
            changed = copy.deepcopy(pairs)
            attempt = changed[1]["attempts"]["latestnews"]
            if mutation == "order":
                changed[1]["order"] = changed[0]["order"]
            elif mutation == "conditions":
                attempt["conditions_sha256"] = "0" * 64
            elif mutation == "hash":
                attempt["raw"][0]["sha256"] = "0" * 64
            elif mutation == "tree":
                attempt["metrics"]["phys_footprint_bytes"]["raw"] = [0, 1]
            elif mutation == "count":
                attempt["metrics"]["loopback_requests"]["value"] = 2
            else:
                del attempt["metrics"]["loopback_requests"]
            with self.subTest(mutation=mutation), self.assertRaises(ValueError):
                build_report(self.session, changed, self.base)

    def test_rejects_reused_requests_and_path_escape(self):
        pairs = self.pairs((2, 0, 0))
        first = pairs[0]["attempts"]["latestnews"]
        second = pairs[1]["attempts"]["latestnews"]
        second["raw"][3] = first["raw"][3]
        with self.assertRaisesRegex(ValueError, "reused"):
            build_report(self.session, pairs, self.base)
        second["raw"][3] = {"kind": "loopback", "path": "../outside", "sha256": "0" * 64}
        with self.assertRaisesRegex(ValueError, "escapes"):
            build_report(self.session, pairs, self.base)

    def test_missing_metrics_require_reason_and_never_become_zero(self):
        pairs = self.pairs((1, 0, 0))
        attempt = pairs[0]["attempts"]["latestnews"]
        attempt.update(status="not_run", reason="capture unavailable", raw=[], metrics={},
                       missing={name: "unavailable" for name in self.session["scenarios"][0]["metrics"]})
        report = build_report(self.session, pairs, self.base)
        metric = report["scenarios"]["cold"]["metrics"]["phys_footprint_bytes"]
        self.assertIsNone(metric["apps"]["latestnews"])
        self.assertEqual(metric["measured_pairs"], 0)

    def test_native_trace_method_and_loopback_gaps_are_checked(self):
        raw = json.dumps({"method": "native_present_trace", "metrics": {"input_to_present_ms": 12}}).encode()
        validate_metric("input_to_present_ms", {"value": 12, "raw": [0]}, [({"kind": "measurement"}, raw)])
        with self.assertRaisesRegex(ValueError, "requires native_gpu_trace"):
            validate_metric("gpu_percent", {"value": 12, "raw": [0]}, [({"kind": "measurement"}, raw)])
        events = b'\n'.join(json.dumps({"sequence": i, "method": "GET", "route": "/", "status": 200,
                                        "response_bytes": 1, "body_complete": True}).encode() for i in (1, 3))
        with self.assertRaisesRegex(ValueError, "contiguous"):
            loopback_events({}, events)

    def test_paired_loopback_ranges_must_match_the_attempt_client(self):
        pairs = self.pairs((1, 0, 0))
        events = [{"sequence": index, "method": "GET", "route": "/api/v1/node", "status": 200,
                   "response_bytes": 50, "body_complete": True, "client": client}
                  for index, client in enumerate(APPS, 1)]
        log = self.artifact("loopback", "\n".join(map(json.dumps, events)).encode())
        for index, app in enumerate(APPS, 1):
            pairs[0]["attempts"][app]["raw"][3] = {**log, "first_sequence": index, "last_sequence": index}
        self.assertTrue(build_report(self.session, pairs, self.base)["scenarios"]["cold"]["metrics"])

        swapped = copy.deepcopy(pairs)
        for index, app in enumerate(reversed(APPS), 1):
            swapped[0]["attempts"][app]["raw"][3].update(first_sequence=index, last_sequence=index)
        with self.assertRaisesRegex(ValueError, "client"):
            build_report(self.session, swapped, self.base)

        for invalid in ("unknown", None, "missing"):
            changed = copy.deepcopy(events)
            if invalid == "missing":
                del changed[1]["client"]
            else:
                changed[1]["client"] = invalid
            raw = "\n".join(map(json.dumps, changed)).encode()
            with self.subTest(client=invalid), self.assertRaisesRegex(ValueError, "client"):
                loopback_events({"first_sequence": 1, "last_sequence": 2}, raw)
        raw = "\n".join(map(json.dumps, events)).encode()
        with self.assertRaisesRegex(ValueError, "client"):
            loopback_events({"first_sequence": 1, "last_sequence": 2}, raw)

    def test_attempt_cannot_mix_tagged_and_legacy_loopback_metrics(self):
        pairs = self.pairs((1, 0, 0))
        attempt = pairs[0]["attempts"]["latestnews"]
        event = {"sequence": 999, "method": "GET", "route": "/api/v1/node", "status": 200,
                 "response_bytes": 50, "body_complete": True, "client": "latestnews"}
        attempt["raw"][3] = self.artifact("loopback", json.dumps(event).encode())
        del event["client"]
        event["sequence"] = 1000
        attempt["raw"].append(self.artifact("loopback", json.dumps(event).encode()))
        attempt["metrics"]["loopback_response_bytes"]["raw"] = [4]
        with self.assertRaisesRegex(ValueError, "client"):
            build_report(self.session, pairs, self.base)

    def test_http_failure_is_visible_even_if_attempt_was_marked_ok(self):
        pairs = self.pairs((1, 0, 0))
        attempt = pairs[0]["attempts"]["latestnews"]
        log = self.artifact("loopback", json.dumps({"sequence": 999, "method": "GET", "route": "/rejected",
                                                   "status": 503, "response_bytes": 50, "body_complete": True}).encode())
        attempt["raw"][3] = log
        attempt["metrics"]["loopback_response_bytes"]["value"] = 0
        report = build_report(self.session, pairs, self.base)["scenarios"]["cold"]
        self.assertEqual(report["loopback_non_2xx"]["latestnews"], 1)
        self.assertTrue(report["quality_review_required"])

    def test_incomplete_body_has_unknown_bytes_and_is_not_counted(self):
        pairs = self.pairs((1, 0, 0))
        attempt = pairs[0]["attempts"]["latestnews"]
        event = {"sequence": 999, "method": "GET", "route": "/", "status": 200,
                 "body_complete": False, "response_bytes": None}
        attempt["raw"][3] = self.artifact("loopback", json.dumps(event).encode())
        attempt["metrics"]["loopback_response_bytes"]["value"] = 0
        report = build_report(self.session, pairs, self.base)["scenarios"]["cold"]
        self.assertEqual(report["loopback_incomplete_bodies"]["latestnews"], 1)
        self.assertTrue(report["quality_review_required"])
        event["response_bytes"] = 123
        with self.assertRaisesRegex(ValueError, "byte count"):
            loopback_events({}, json.dumps(event).encode())


if __name__ == "__main__":
    unittest.main()
