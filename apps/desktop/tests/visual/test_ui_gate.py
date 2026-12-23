"""Direct stdlib regression checks for the UI software acceptance gate."""

from __future__ import annotations

import json
from pathlib import Path

from ui_gate import evaluate_matrix


SHA = "d07daa825bebaa2ea83c5e02de649535aaf6e383"


def case(case_id: str, status: str, evidence: str = "") -> dict[str, str]:
    return {"id": case_id, "status": status, "evidence": evidence}


def test_pass_and_not_applicable_with_reason_are_accepted() -> None:
    matrix = {
        "cases": [
            case("UI-PASS", "PASS", f"app SHA {SHA}"),
            case("UI-N/A", "NOT_APPLICABLE", "NOT_APPLICABLE: no menu path in approved product scope"),
        ]
    }
    result = evaluate_matrix(matrix, ["UI-PASS", "UI-N/A"], SHA)
    assert result.accepted, result.reasons


def test_fail_not_run_and_blocked_reject() -> None:
    for status in ("FAIL", "NOT_RUN", "BLOCKED"):
        result = evaluate_matrix(
            {"cases": [case("UI-CASE", status, f"app SHA {SHA}")]},
            ["UI-CASE"],
            SHA,
        )
        assert not result.accepted
        assert "status" in result.reasons[0]


def test_expired_sha_and_missing_na_reason_reject() -> None:
    expired = evaluate_matrix(
        {"cases": [case("UI-CASE", "PASS", "app SHA 0000000")]},
        ["UI-CASE"],
        SHA,
    )
    assert not expired.accepted
    assert "does not bind" in expired.reasons[0]

    no_reason = evaluate_matrix(
        {"cases": [case("UI-CASE", "NOT_APPLICABLE", "out of scope")]},
        ["UI-CASE"],
        SHA,
    )
    assert not no_reason.accepted
    assert "no reason" in no_reason.reasons[0]


def test_repository_matrix_has_expected_shape() -> None:
    root = Path(__file__).resolve().parents[4]
    matrix = json.loads((root / "docs/ui/acceptance-matrix-v1.json").read_text(encoding="utf-8"))
    assert isinstance(matrix.get("cases"), list)
    assert {case["id"] for case in matrix["cases"]}.__len__() == len(matrix["cases"])


if __name__ == "__main__":
    test_pass_and_not_applicable_with_reason_are_accepted()
    test_fail_not_run_and_blocked_reject()
    test_expired_sha_and_missing_na_reason_reject()
    test_repository_matrix_has_expected_shape()
    print("UI gate regression: PASS (positive and negative samples)")
