"""Validate a pinned Rune visual manifest without rendering or network access.

The validator checks artifact identity and the structural invariants that make a
headless capture reviewable.  It does not compare pixels with a newly rendered
release and it does not prove native-window behavior.  Those checks remain
separate acceptance work.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import re
from pathlib import Path
from typing import Any

try:  # Support package discovery and direct script execution.
    from .validate import decode_png, pixel_diff
except ImportError:
    from validate import decode_png, pixel_diff


COMMIT_SHA = re.compile(r"^[0-9a-fA-F]{40,64}$")
CAPTURE_ID = re.compile(
    r"^(?P<scene>refreshed|selected|history-fixture|light)-"
    r"(?P<theme>dark|light)-(?P<width>[1-9][0-9]*)x(?P<height>[1-9][0-9]*)$"
)
SCENES = {"refreshed", "selected", "history-fixture", "light"}
MAX_TREE_BYTES = 8 * 1024 * 1024


def _require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def _json(path: Path) -> Any:
    def reject_constant(value: str) -> None:
        raise ValueError(f"{path}: non-finite JSON constant {value}")

    try:
        return json.loads(path.read_text(encoding="utf-8"), parse_constant=reject_constant)
    except json.JSONDecodeError as exc:
        raise ValueError(f"{path}: invalid JSON: {exc}") from exc


def _sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _artifact(manifest: Path, value: Any, field: str) -> Path:
    _require(isinstance(value, str) and value.strip(), f"{field} must be a non-empty path")
    path = Path(value)
    if not path.is_absolute():
        path = manifest.parent / path
    path = path.resolve()
    _require(path.is_file(), f"{field} does not point to a regular file: {path}")
    return path


def _commit_sha(value: Any, field: str) -> str:
    _require(isinstance(value, str) and COMMIT_SHA.fullmatch(value),
             f"{field} must be a full hexadecimal commit SHA")
    return value.lower()


def _dimensions(value: Any, field: str) -> tuple[int, int]:
    _require(isinstance(value, list) and len(value) == 2, f"{field} must contain two dimensions")
    dimensions: list[int] = []
    for item in value:
        _require(isinstance(item, (int, float)) and not isinstance(item, bool)
                 and math.isfinite(float(item)) and float(item).is_integer()
                 and int(item) > 0,
                 f"{field} contains an invalid dimension")
        dimensions.append(int(item))
    return dimensions[0], dimensions[1]


def _hash(value: Any, field: str) -> str:
    _require(isinstance(value, str) and re.fullmatch(r"[0-9a-fA-F]{64}", value),
             f"{field} must be a SHA-256 hexadecimal digest")
    return value.lower()


def _tree_invariants(path: Path, viewport: tuple[int, int], scale: float) -> int:
    _require(path.stat().st_size <= MAX_TREE_BYTES, f"tree exceeds {MAX_TREE_BYTES} bytes: {path}")
    tree = _json(path)
    _require(isinstance(tree, dict), f"tree must be an object: {path}")
    _require(_dimensions(tree.get("viewport"), "tree.viewport") == viewport,
             f"tree viewport mismatch: {path}")
    tree_scale = tree.get("scale")
    _require(isinstance(tree_scale, (int, float)) and not isinstance(tree_scale, bool)
             and math.isfinite(float(tree_scale)) and float(tree_scale) == scale,
             f"tree scale mismatch: {path}")
    _require(tree.get("warnings") == [], f"tree warnings must be empty: {path}")
    elements = tree.get("elements")
    _require(isinstance(elements, list), f"tree elements must be an array: {path}")
    keys: list[str] = []
    for element in elements:
        _require(isinstance(element, dict), f"tree element must be an object: {path}")
        key = element.get("key")
        if key is not None:
            _require(isinstance(key, str) and key, f"tree key must be a non-empty string: {path}")
            keys.append(key)
    _require(len(keys) == len(set(keys)), f"tree contains duplicate keys: {path}")
    return len(keys)


def _capture(manifest: Path, entry: Any, index: int) -> dict[str, Any]:
    _require(isinstance(entry, dict), f"captures[{index}] must be an object")
    required = ("id", "png", "tree", "png_sha256", "tree_sha256",
                "png_bytes", "viewport", "scale", "warnings", "key_count")
    for field in required:
        _require(field in entry, f"captures[{index}] missing {field}")

    capture_id = entry["id"]
    _require(isinstance(capture_id, str) and capture_id, f"captures[{index}].id must be non-empty")
    match = CAPTURE_ID.fullmatch(capture_id)
    _require(match is not None, f"captures[{index}].id has an unsupported format: {capture_id}")
    # The approved product manifest predates an explicit scene field.  Its
    # stable capture id already contains the scene, so accept the old shape and
    # cross-check an explicit field when a newer producer provides one.
    scene = match.group("scene")
    if "scene" in entry:
        _require(entry["scene"] in SCENES,
                 f"captures[{index}].scene is unsupported: {entry['scene']!r}")
        _require(entry["scene"] == scene, f"captures[{index}] id/scene mismatch")
    viewport = _dimensions(entry["viewport"], f"captures[{index}].viewport")
    _require((int(match.group("width")), int(match.group("height"))) == viewport,
             f"captures[{index}] id/viewport mismatch")
    scale_value = entry["scale"]
    _require(isinstance(scale_value, (int, float)) and not isinstance(scale_value, bool)
             and math.isfinite(float(scale_value)) and float(scale_value) > 0,
             f"captures[{index}].scale must be a positive finite number")
    scale = float(scale_value)
    _require(entry["warnings"] == [], f"captures[{index}].warnings must be empty")
    _require(isinstance(entry["key_count"], int) and not isinstance(entry["key_count"], bool)
             and entry["key_count"] >= 0, f"captures[{index}].key_count is invalid")

    png = _artifact(manifest, entry["png"], f"captures[{index}].png")
    tree = _artifact(manifest, entry["tree"], f"captures[{index}].tree")
    expected_png_sha = _hash(entry["png_sha256"], f"captures[{index}].png_sha256")
    expected_tree_sha = _hash(entry["tree_sha256"], f"captures[{index}].tree_sha256")
    _require(_sha256(png) == expected_png_sha, f"PNG SHA-256 mismatch: {capture_id}")
    _require(_sha256(tree) == expected_tree_sha, f"tree SHA-256 mismatch: {capture_id}")
    _require(entry["png_bytes"] == png.stat().st_size,
             f"PNG byte count mismatch: {capture_id}")
    decode_png(png.read_bytes(), viewport)
    key_count = _tree_invariants(tree, viewport, scale)
    _require(key_count == entry["key_count"], f"tree key count mismatch: {capture_id}")
    return {"id": capture_id, "scene": scene, "viewport": list(viewport), "scale": scale}


def validate_manifest(path: Path, candidate_sha: str, *, require_approved: bool = True) -> dict[str, Any]:
    """Validate a visual manifest and return a small review summary.

    ``candidate_sha`` is mandatory so a stale approved artifact cannot be
    mistaken for evidence for the current application commit.  ``allow_pending``
    is only intended for inspecting an unapproved capture directory; it never
    changes the acceptance status of UI-038.
    """
    manifest = path.resolve()
    _require(manifest.is_file(), f"manifest does not exist: {manifest}")
    data = _json(manifest)
    _require(isinstance(data, dict), "manifest root must be an object")
    _require(data.get("schema_version") == 1, "manifest schema_version must be 1")
    status = data.get("status")
    _require(status in {"APPROVED", "PENDING_HUMAN_APPROVAL"},
             f"manifest status is unsupported: {status!r}")
    if require_approved:
        _require(status == "APPROVED", "manifest is not approved")
    app_sha = _commit_sha(data.get("app_sha"), "manifest.app_sha")
    expected = _commit_sha(candidate_sha, "candidate_sha")
    _require(app_sha == expected, f"manifest app_sha {app_sha} does not match candidate {expected}")
    for field in ("scope", "rune_sha", "toolchain"):
        _require(isinstance(data.get(field), str) and data[field].strip(),
                 f"manifest.{field} must be a non-empty string")
    captures = data.get("captures")
    _require(isinstance(captures, list) and captures, "manifest.captures must be non-empty")
    seen: set[str] = set()
    results = []
    for index, entry in enumerate(captures):
        result = _capture(manifest, entry, index)
        _require(result["id"] not in seen, f"duplicate capture id: {result['id']}")
        seen.add(result["id"])
        results.append(result)
    return {"accepted": status == "APPROVED", "validated": True, "status": status,
            "app_sha": app_sha,
            "capture_count": len(results), "captures": results,
            "manifest_sha256": _sha256(manifest)}


def _capture_artifacts(path: Path) -> dict[str, tuple[Path, Path]]:
    """Resolve the PNG/tree files after the manifest has passed validation."""
    data = _json(path.resolve())
    return {
        entry["id"]: (
            _artifact(path, entry["png"], f"captures[{entry['id']}].png"),
            _artifact(path, entry["tree"], f"captures[{entry['id']}].tree"),
        )
        for entry in data["captures"]
    }


def compare_manifests(
    baseline_path: Path,
    candidate_path: Path,
    baseline_sha: str,
    candidate_sha: str,
    *,
    require_approved: bool = True,
) -> dict[str, Any]:
    """Compare matching captures without applying an unapproved pixel threshold.

    Both manifests are validated before any pixels are decoded.  A successful
    result means that the two artifact sets were compared; it is not an
    approval decision.  Reviewers must inspect the reported changes and decide
    whether a baseline update is allowed.
    """
    baseline = validate_manifest(
        baseline_path, baseline_sha, require_approved=require_approved
    )
    candidate = validate_manifest(
        candidate_path, candidate_sha, require_approved=require_approved
    )
    baseline_by_id = {capture["id"]: capture for capture in baseline["captures"]}
    candidate_by_id = {capture["id"]: capture for capture in candidate["captures"]}
    _require(
        set(baseline_by_id) == set(candidate_by_id),
        "capture ID set mismatch: "
        f"missing={sorted(set(baseline_by_id) - set(candidate_by_id))}, "
        f"extra={sorted(set(candidate_by_id) - set(baseline_by_id))}",
    )
    baseline_artifacts = _capture_artifacts(baseline_path)
    candidate_artifacts = _capture_artifacts(candidate_path)
    captures: list[dict[str, Any]] = []
    for capture_id in sorted(baseline_by_id):
        baseline_capture = baseline_by_id[capture_id]
        candidate_capture = candidate_by_id[capture_id]
        _require(
            baseline_capture["viewport"] == candidate_capture["viewport"],
            f"viewport mismatch: {capture_id}",
        )
        _require(
            baseline_capture["scale"] == candidate_capture["scale"],
            f"scale mismatch: {capture_id}",
        )
        baseline_png = baseline_artifacts[capture_id][0]
        candidate_png = candidate_artifacts[capture_id][0]
        viewport = tuple(baseline_capture["viewport"])
        baseline_pixels, baseline_stats = decode_png(baseline_png.read_bytes(), viewport)
        candidate_pixels, candidate_stats = decode_png(candidate_png.read_bytes(), viewport)
        _require(
            (baseline_stats["width"], baseline_stats["height"])
            == (candidate_stats["width"], candidate_stats["height"]),
            f"PNG dimension mismatch: {capture_id}",
        )
        diff = pixel_diff(baseline_pixels, candidate_pixels)
        captures.append(
            {
                "id": capture_id,
                "changed_pixels": diff["changed_pixels"],
                "total_pixels": diff["total_pixels"],
                "baseline_png_sha256": _sha256(baseline_png),
                "candidate_png_sha256": _sha256(candidate_png),
            }
        )
    return {
        "validated": True,
        "comparison_complete": True,
        "approval_required": True,
        "baseline": {
            "app_sha": baseline["app_sha"],
            "manifest_sha256": baseline["manifest_sha256"],
            "status": baseline["status"],
        },
        "candidate": {
            "app_sha": candidate["app_sha"],
            "manifest_sha256": candidate["manifest_sha256"],
            "status": candidate["status"],
        },
        "capture_count": len(captures),
        "captures": captures,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--manifest", required=True, type=Path,
        help="manifest to validate, or candidate manifest when --baseline is supplied",
    )
    parser.add_argument("--candidate-sha", required=True)
    parser.add_argument("--baseline", type=Path, help="baseline manifest to compare")
    parser.add_argument("--baseline-sha", help="expected baseline app SHA for comparison")
    parser.add_argument("--allow-pending", action="store_true",
                        help="inspect a pending capture without treating it as approved")
    args = parser.parse_args(argv)
    try:
        if args.baseline is None:
            _require(args.baseline_sha is None, "--baseline-sha requires --baseline")
            result = validate_manifest(
                args.manifest, args.candidate_sha, require_approved=not args.allow_pending
            )
        else:
            _require(args.baseline_sha is not None, "--baseline requires --baseline-sha")
            result = compare_manifests(
                args.baseline,
                args.manifest,
                args.baseline_sha,
                args.candidate_sha,
                require_approved=not args.allow_pending,
            )
    except (OSError, ValueError) as exc:
        print(json.dumps({"accepted": False, "reasons": [str(exc)]}, ensure_ascii=False))
        return 1
    print(json.dumps(result, ensure_ascii=False, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
