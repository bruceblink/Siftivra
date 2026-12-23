import copy
import hashlib
import json
import shutil
import struct
import tempfile
import unittest
import zlib
from pathlib import Path

try:  # Support both package discovery and direct script execution.
    from .visual_regression import compare_manifests, validate_manifest
except ImportError:
    from visual_regression import compare_manifests, validate_manifest


PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
PIXELS = b"\xff\x00\x00\xff\x00\xff\x00\xff"


def png(rows, width=2, color=6):
    def chunk(kind, body):
        return (struct.pack(">I", len(body)) + kind + body
                + struct.pack(">I", zlib.crc32(kind + body)))

    return (PNG_SIGNATURE + chunk(b"IHDR", struct.pack(">IIBBBBB", width, len(rows),
            8, color, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(b"".join(rows)))
            + chunk(b"IEND", b""))


def tree(scene="feed", size=(2, 1)):
    del scene
    return {"viewport": list(size), "scale": 1, "warnings": [],
            "elements": [{"key": "workspace-sidebar", "rect": [0, 0, 1, 1]},
                          {"path": "#0", "rect": [0, 0, 2, 1]}]}


APP_SHA = "a" * 40


def write_fixture(root: Path) -> Path:
    root.mkdir(parents=True, exist_ok=True)
    image = root / "refreshed-dark-2x1.png"
    tree_path = root / "refreshed-dark-2x1.json"
    image.write_bytes(png([b"\0" + PIXELS]))
    tree_value = tree("feed", (2, 1))
    tree_path.write_text(json.dumps(tree_value) + "\n", encoding="utf-8")
    keys = [element["key"] for element in tree_value["elements"] if "key" in element]
    manifest = {
        "schema_version": 1,
        "status": "APPROVED",
        "scope": "software fixture",
        "app_sha": APP_SHA,
        "rune_sha": "b" * 40,
        "toolchain": "1.100.1",
        "captures": [{
            "id": "refreshed-dark-2x1",
            "scene": "refreshed",
            "png": image.name,
            "tree": tree_path.name,
            "png_sha256": hashlib.sha256(image.read_bytes()).hexdigest(),
            "tree_sha256": hashlib.sha256(tree_path.read_bytes()).hexdigest(),
            "png_bytes": image.stat().st_size,
            "viewport": [2, 1],
            "scale": 1,
            "warnings": [],
            "key_count": len(keys),
        }],
    }
    path = root / "manifest.json"
    path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    return path


class VisualRegressionTests(unittest.TestCase):
    def test_valid_manifest_binds_candidate_and_artifacts(self):
        with tempfile.TemporaryDirectory() as temporary:
            result = validate_manifest(write_fixture(Path(temporary)), APP_SHA)
        self.assertTrue(result["accepted"])
        self.assertEqual(result["capture_count"], 1)

    def test_candidate_mismatch_is_rejected(self):
        with tempfile.TemporaryDirectory() as temporary:
            with self.assertRaisesRegex(ValueError, "does not match candidate"):
                validate_manifest(write_fixture(Path(temporary)), "c" * 40)

    def test_pending_manifest_requires_explicit_inspection_mode(self):
        with tempfile.TemporaryDirectory() as temporary:
            manifest = write_fixture(Path(temporary))
            value = json.loads(manifest.read_text())
            value["status"] = "PENDING_HUMAN_APPROVAL"
            manifest.write_text(json.dumps(value), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "not approved"):
                validate_manifest(manifest, APP_SHA)
            result = validate_manifest(manifest, APP_SHA, require_approved=False)
            self.assertTrue(result["validated"])
            self.assertFalse(result["accepted"])

    def test_digest_and_byte_count_mismatch_are_rejected(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            manifest = write_fixture(root)
            value = json.loads(manifest.read_text())
            value["captures"][0]["png_sha256"] = "0" * 64
            manifest.write_text(json.dumps(value), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "PNG SHA-256 mismatch"):
                validate_manifest(manifest, APP_SHA)

            manifest = write_fixture(root)
            value = json.loads(manifest.read_text())
            value["captures"][0]["png_bytes"] += 1
            manifest.write_text(json.dumps(value), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "PNG byte count mismatch"):
                validate_manifest(manifest, APP_SHA)

    def test_tree_warnings_and_duplicate_keys_are_rejected(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            manifest = write_fixture(root)
            value = json.loads(manifest.read_text())
            tree_path = root / value["captures"][0]["tree"]
            tree_value = json.loads(tree_path.read_text())
            tree_value["warnings"] = ["unexpected overflow"]
            tree_path.write_text(json.dumps(tree_value), encoding="utf-8")
            value["captures"][0]["tree_sha256"] = hashlib.sha256(tree_path.read_bytes()).hexdigest()
            manifest.write_text(json.dumps(value), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "warnings"):
                validate_manifest(manifest, APP_SHA)

            manifest = write_fixture(root)
            value = json.loads(manifest.read_text())
            tree_path = root / value["captures"][0]["tree"]
            tree_value = json.loads(tree_path.read_text())
            tree_value["elements"].append(copy.deepcopy(tree_value["elements"][0]))
            tree_path.write_text(json.dumps(tree_value), encoding="utf-8")
            value["captures"][0]["tree_sha256"] = hashlib.sha256(tree_path.read_bytes()).hexdigest()
            manifest.write_text(json.dumps(value), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "duplicate keys"):
                validate_manifest(manifest, APP_SHA)

    def test_missing_artifact_and_duplicate_capture_id_are_rejected(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            manifest = write_fixture(root)
            value = json.loads(manifest.read_text())
            value["captures"][0]["tree"] = "missing.json"
            manifest.write_text(json.dumps(value), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "does not point to a regular file"):
                validate_manifest(manifest, APP_SHA)

            manifest = write_fixture(root)
            value = json.loads(manifest.read_text())
            value["captures"].append(copy.deepcopy(value["captures"][0]))
            manifest.write_text(json.dumps(value), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "duplicate capture id"):
                validate_manifest(manifest, APP_SHA)

    def test_identical_manifests_compare_without_approval_decision(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            baseline = write_fixture(root / "baseline")
            candidate_root = root / "candidate"
            shutil.copytree(baseline.parent, candidate_root)
            result = compare_manifests(
                baseline,
                candidate_root / baseline.name,
                APP_SHA,
                APP_SHA,
            )
        self.assertTrue(result["validated"])
        self.assertTrue(result["comparison_complete"])
        self.assertTrue(result["approval_required"])
        self.assertEqual(result["captures"][0]["changed_pixels"], 0)
        self.assertEqual(result["captures"][0]["total_pixels"], 2)

    def test_single_pixel_change_is_reported_without_threshold(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            baseline = write_fixture(root / "baseline")
            candidate_root = root / "candidate"
            shutil.copytree(baseline.parent, candidate_root)
            candidate_image = candidate_root / "refreshed-dark-2x1.png"
            candidate_image.write_bytes(png([b"\0" + b"\xff\x00\x00\xff\x00\x00\xff\xff"]))
            candidate_manifest = candidate_root / baseline.name
            value = json.loads(candidate_manifest.read_text())
            value["app_sha"] = "c" * 40
            value["captures"][0]["png_sha256"] = hashlib.sha256(
                candidate_image.read_bytes()
            ).hexdigest()
            value["captures"][0]["png_bytes"] = candidate_image.stat().st_size
            candidate_manifest.write_text(json.dumps(value), encoding="utf-8")
            result = compare_manifests(baseline, candidate_manifest, APP_SHA, "c" * 40)
        self.assertEqual(result["captures"][0]["changed_pixels"], 1)
        self.assertEqual(result["captures"][0]["total_pixels"], 2)

    def test_capture_id_set_mismatch_is_rejected(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            baseline = write_fixture(root / "baseline")
            candidate_root = root / "candidate"
            shutil.copytree(baseline.parent, candidate_root)
            candidate_manifest = candidate_root / baseline.name
            value = json.loads(candidate_manifest.read_text())
            value["app_sha"] = "c" * 40
            value["captures"][0]["id"] = "refreshed-light-2x1"
            candidate_manifest.write_text(json.dumps(value), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "capture ID set mismatch"):
                compare_manifests(baseline, candidate_manifest, APP_SHA, "c" * 40)

    def test_scale_mismatch_is_rejected_after_each_manifest_validates(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            baseline = write_fixture(root / "baseline")
            candidate_root = root / "candidate"
            shutil.copytree(baseline.parent, candidate_root)
            candidate_manifest = candidate_root / baseline.name
            candidate_tree = candidate_root / "refreshed-dark-2x1.json"
            tree_value = json.loads(candidate_tree.read_text())
            tree_value["scale"] = 2
            candidate_tree.write_text(json.dumps(tree_value), encoding="utf-8")
            value = json.loads(candidate_manifest.read_text())
            value["app_sha"] = "c" * 40
            value["captures"][0]["scale"] = 2
            value["captures"][0]["tree_sha256"] = hashlib.sha256(
                candidate_tree.read_bytes()
            ).hexdigest()
            candidate_manifest.write_text(json.dumps(value), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "scale mismatch"):
                compare_manifests(baseline, candidate_manifest, APP_SHA, "c" * 40)

    def test_candidate_sha_and_corrupt_png_are_rejected(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            baseline = write_fixture(root / "baseline")
            candidate_root = root / "candidate"
            shutil.copytree(baseline.parent, candidate_root)
            candidate_manifest = candidate_root / baseline.name
            value = json.loads(candidate_manifest.read_text())
            value["app_sha"] = "c" * 40
            candidate_image = candidate_root / "refreshed-dark-2x1.png"
            candidate_image.write_bytes(b"not a png")
            value["captures"][0]["png_sha256"] = hashlib.sha256(
                candidate_image.read_bytes()
            ).hexdigest()
            value["captures"][0]["png_bytes"] = candidate_image.stat().st_size
            candidate_manifest.write_text(json.dumps(value), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "does not match candidate"):
                compare_manifests(baseline, candidate_manifest, APP_SHA, "d" * 40)
            with self.assertRaisesRegex(ValueError, "missing PNG signature"):
                compare_manifests(baseline, candidate_manifest, APP_SHA, "c" * 40)


if __name__ == "__main__":
    unittest.main()
