"""Fail-closed software acceptance gate for the UI case matrix.

The evaluator is intentionally independent from GitHub Actions and native
platform checks.  It validates the small set of invariants that a release
summary needs before it can claim that required software cases passed:

* every required case exists;
* ``PASS`` evidence names the candidate application SHA;
* ``FAIL``, ``NOT_RUN`` and ``BLOCKED`` reject the gate;
* ``NOT_APPLICABLE`` is accepted only with an explicit reason; and
* unknown statuses reject the gate instead of being treated as success.

The current repository matrix remains a record of individual cases.  This
module does not mutate it and does not claim that the full U6 release gate has
passed.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Iterable


KNOWN_STATUSES = {"PASS", "FAIL", "NOT_RUN", "BLOCKED", "NOT_APPLICABLE"}
SHA_RE = re.compile(r"^[0-9a-fA-F]{7,64}$")


@dataclass(frozen=True)
class GateResult:
    """Result of evaluating one required case set."""

    accepted: bool
    reasons: tuple[str, ...]

    def as_dict(self) -> dict[str, Any]:
        return {"accepted": self.accepted, "reasons": list(self.reasons)}


def _case_map(matrix: dict[str, Any]) -> dict[str, dict[str, Any]]:
    cases = matrix.get("cases")
    if not isinstance(cases, list):
        raise ValueError("matrix.cases must be an array")
    result: dict[str, dict[str, Any]] = {}
    for case in cases:
        if not isinstance(case, dict) or not isinstance(case.get("id"), str):
            raise ValueError("every matrix case must be an object with a string id")
        case_id = case["id"]
        if case_id in result:
            raise ValueError(f"duplicate case id: {case_id}")
        result[case_id] = case
    return result


def _not_applicable_reason(case: dict[str, Any]) -> str | None:
    explicit = case.get("not_applicable_reason")
    if isinstance(explicit, str) and explicit.strip():
        return explicit.strip()
    evidence = case.get("evidence")
    if isinstance(evidence, str):
        normalized = evidence.lower()
        if "not_applicable" in normalized or "not applicable" in normalized or "不适用" in evidence:
            return evidence.strip()
    return None


def evaluate_matrix(
    matrix: dict[str, Any], required_ids: Iterable[str], candidate_sha: str
) -> GateResult:
    """Evaluate required software cases with fail-closed semantics."""

    reasons: list[str] = []
    if not SHA_RE.fullmatch(candidate_sha):
        reasons.append("candidate SHA is missing or has an invalid format")
    cases = _case_map(matrix)
    required = list(required_ids)
    if not required:
        reasons.append("required case set is empty")

    for case_id in required:
        case = cases.get(case_id)
        if case is None:
            reasons.append(f"{case_id}: required case is missing")
            continue
        status = case.get("status")
        if status not in KNOWN_STATUSES:
            reasons.append(f"{case_id}: unknown status {status!r}")
            continue
        if status == "PASS":
            evidence = case.get("evidence")
            if not isinstance(evidence, str) or candidate_sha.lower() not in evidence.lower():
                reasons.append(f"{case_id}: PASS evidence does not bind candidate SHA {candidate_sha}")
        elif status == "NOT_APPLICABLE":
            if _not_applicable_reason(case) is None:
                reasons.append(f"{case_id}: NOT_APPLICABLE has no reason")
        else:
            reasons.append(f"{case_id}: status {status} rejects the gate")

    return GateResult(accepted=not reasons, reasons=tuple(reasons))


def _load_matrix(path: Path) -> dict[str, Any]:
    value = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(value, dict):
        raise ValueError("matrix root must be an object")
    return value


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--matrix", type=Path, required=True)
    parser.add_argument("--candidate-sha", required=True)
    parser.add_argument("--required", nargs="+", required=True, metavar="CASE_ID")
    args = parser.parse_args(argv)

    try:
        result = evaluate_matrix(_load_matrix(args.matrix), args.required, args.candidate_sha)
    except (OSError, ValueError, json.JSONDecodeError) as exc:
        print(json.dumps({"accepted": False, "reasons": [f"input error: {exc}"]}))
        return 2
    print(json.dumps(result.as_dict(), ensure_ascii=False, sort_keys=True))
    return 0 if result.accepted else 1


if __name__ == "__main__":
    raise SystemExit(main())
