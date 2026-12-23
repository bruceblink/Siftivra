import os
import json
import struct
import tempfile
from pathlib import Path
from unittest.mock import patch
import unittest
import zlib

from capture import profile, prove_offline
from capture_u3 import REQUIRED_BY_WORKSPACE, tree_elements
from validate import COMMON, SIDEBAR_CONTROLS, PNG_SIGNATURE, decode_png, pixel_diff, tree_geometry


def png(rows, width=2, color=6):
    def chunk(kind, body):
        return (struct.pack(">I", len(body)) + kind + body
                + struct.pack(">I", zlib.crc32(kind + body)))
    return (PNG_SIGNATURE + chunk(b"IHDR", struct.pack(">IIBBBBB", width, len(rows),
            8, color, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(b"".join(rows)))
            + chunk(b"IEND", b""))


PIXELS = b"\xff\x00\x00\xff\x00\xff\x00\xff"


def tree(scene="feed", size=(960, 640)):
    keys = COMMON | ({"history-query", "history-event-detail", "detail-open"}
                    if scene == "history" else
                    {"detail-empty" if scene == "feed" else "detail-open"})
    rects = {k: [0, 0, 100, 100] for k in keys}
    rects["detail-inspector"] = ([0, 110, 100, 100] if size[0] < 1200
                                 else [110, 0, 100, 100])
    return {"viewport": list(size), "scale": 1, "warnings": [], "elements":
            [{"key": k, "rect": r} for k, r in rects.items()] +
            [{"key": "item-a", "rect": [0, 0, 20, 20]}]}


class EvidenceTests(unittest.TestCase):
    def test_u3_virtual_row_keeps_article_for_group_article_key_pair(self):
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / "tree.json"
            elements = [
                {"key": key, "role": "group"}
                for key in REQUIRED_BY_WORKSPACE["discover"]
            ]
            elements.extend([
                {"key": "item-fixture", "role": "group"},
                {"key": "item-fixture", "role": "article"},
            ])
            path.write_text(json.dumps({
                "viewport": [960.0, 640.0],
                "scale": 1,
                "warnings": [],
                "elements": elements,
            }), encoding="utf-8")

            _, by_key = tree_elements(path, (960, 640), "discover")

        self.assertEqual(by_key["item-fixture"]["role"], "article")

    def test_valid(self):
        pixels, stats = decode_png(png([b"\0" + PIXELS]), (2, 1))
        self.assertEqual(pixels, PIXELS)
        self.assertEqual(stats["visible_rgb_colors"], 2)

    def test_rgb(self):
        pixels, _ = decode_png(png([b"\0\xff\0\0\0\xff\0"], color=2), (2, 1))
        self.assertEqual(pixels, PIXELS)

    def test_filters(self):
        for mode in range(5):
            # Identical rows: Up/Average/Paeth depend on the preceding row.
            prev = PIXELS
            encoded = []
            for i, value in enumerate(PIXELS):
                a = PIXELS[i-4] if i >= 4 else 0
                b = prev[i]
                c = prev[i-4] if i >= 4 else 0
                from validate import paeth
                pred = [0, a, b, (a+b)//2, paeth(a,b,c)][mode]
                encoded.append((value-pred)%256)
            result, _ = decode_png(png([b"\0"+PIXELS, bytes([mode])+bytes(encoded)]), (2, 2))
            self.assertEqual(result, PIXELS*2)

    def test_bad_crc(self):
        data = bytearray(png([b"\0"+PIXELS]))
        data[-1] ^= 1
        with self.assertRaises(ValueError):
            decode_png(data, (2, 1))

    def test_truncated_and_trailing(self):
        data = png([b"\0"+PIXELS])
        for bad in (data[:-1], data+b"x", b"not png"):
            with self.assertRaises(ValueError):
                decode_png(bad, (2, 1))

    def test_wrong_dimensions(self):
        with self.assertRaises(ValueError):
            decode_png(png([b"\0"+PIXELS]), (1, 2))

    def test_uniform(self):
        with self.assertRaises(ValueError):
            decode_png(png([b"\0"+PIXELS[:4]*2]), (2, 1))

    def test_transparent(self):
        with self.assertRaises(ValueError):
            decode_png(png([b"\0\xff\0\0\0\0\xff\0\0"]), (2, 1))

    def test_invalid_filter_and_extra_decompressed_data(self):
        for row in (b"\5"+PIXELS, b"\0"+PIXELS+b"x"):
            with self.assertRaises(ValueError):
                decode_png(png([row]), (2, 1))

    def test_valid_trees(self):
        for scene in ("feed", "selected", "history"):
            self.assertIn("detail-inspector", tree_geometry(tree(scene), (960, 640), scene))

    def test_missing_duplicate_key(self):
        for duplicate in (False, True):
            t = tree()
            if duplicate:
                t["elements"].append(t["elements"][0])
            else:
                t["elements"].pop(0)
            with self.assertRaises(ValueError):
                tree_geometry(t, (960, 640), "feed")

    def test_shared_sidebar_controls_are_required_exactly_once_in_every_scene(self):
        for scene in ("feed", "selected", "history"):
            for key in sorted(SIDEBAR_CONTROLS):
                with self.subTest(scene=scene, key=key):
                    for duplicate in (False, True):
                        t = tree(scene)
                        element = next(e for e in t["elements"] if e["key"] == key)
                        if duplicate:
                            t["elements"].append(element.copy())
                        else:
                            t["elements"].remove(element)
                        with self.assertRaisesRegex(ValueError, "missing/duplicate key"):
                            tree_geometry(t, (960, 640), scene)

    def test_sidebar_control_must_remain_inside_sidebar_horizontally(self):
        for scene in ("feed", "selected", "history"):
            for size in ((1920, 1080), (1200, 819), (1199, 820), (960, 640)):
                for key in sorted(SIDEBAR_CONTROLS):
                    with self.subTest(scene=scene, size=size, key=key):
                        for x in (-1, 71):
                            t = tree(scene, size)
                            element = next(e for e in t["elements"] if e["key"] == key)
                            element["rect"] = [x, size[1] + 60, 30, 20]
                            with self.assertRaisesRegex(ValueError, "sidebar control outside sidebar"):
                                tree_geometry(t, size, scene)
                        # Exact left/right containment is allowed even for scrolled controls.
                        for x in (0, 70):
                            t = tree(scene, size)
                            element = next(e for e in t["elements"] if e["key"] == key)
                            element["rect"] = [x, size[1] + 60, 30, 20]
                            tree_geometry(t, size, scene)

    def test_width_and_height_breakpoints_are_independent(self):
        for size in ((1200, 820), (1200, 819), (1199, 820), (960, 640)):
            with self.subTest(size=size):
                t = tree(size=size)
                tree_geometry(t, size, "feed")
                detail = next(e for e in t["elements"] if e["key"] == "detail-inspector")
                # Reversing the expected orientation must fail the overlap guard.
                detail["rect"] = ([0, 110, 100, 100] if size[0] >= 1200
                                  else [110, 0, 100, 100])
                with self.assertRaisesRegex(ValueError, "Feed/detail overlap"):
                    tree_geometry(t, size, "feed")

    def test_wrong_scene(self):
        with self.assertRaises(ValueError):
            tree_geometry(tree("feed"), (960, 640), "selected")
        with self.assertRaises(ValueError):
            tree_geometry(tree("feed"), (960, 640), "history")

    def test_geometry_and_warnings(self):
        for change in ("overlap", "warnings", "viewport", "scale", "invalid_rect"):
            t = tree()
            e = next(e for e in t["elements"] if e["key"] == "detail-inspector")
            if change == "overlap":
                e["rect"][1] = 10
            elif change == "warnings":
                t["warnings"] = ["unexpected overflow"]
            elif change == "viewport":
                t["viewport"] = [720, 480]
            elif change == "scale":
                t["scale"] = 2
            else:
                e["rect"][3] = float("nan")
            with self.assertRaises(ValueError):
                tree_geometry(t, (960, 640), "feed")

    def test_virtual_content_can_extend_beyond_viewport(self):
        t = tree()
        next(e for e in t["elements"] if e["key"] == "feed-rows")["rect"][3] = 500
        tree_geometry(t, (960, 640), "feed")

    def test_isolated_environment(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, {
            "SIFTIVRA_STORAGE_PATH": "/real/db", "HTTPS_PROXY": "bad",
            "RUNE_INSPECT_SOCKET": "bad", "GITHUB_TOKEN": "secret",
        }):
            home = Path(tmp) / "home"
            env = profile(home)
            self.assertEqual(env["HOME"], str(home))
            self.assertTrue(Path(env["TMPDIR"]).is_dir())
            self.assertTrue(all(k not in env for k in ("SIFTIVRA_STORAGE_PATH",
                "HTTPS_PROXY", "RUNE_INSPECT_SOCKET", "GITHUB_TOKEN")))

    def test_offline_fails_closed_without_macos(self):
        with patch("capture.platform.system", return_value="Linux"):
            with self.assertRaisesRegex(ValueError, "refusing unsandboxed capture"):
                prove_offline(None, None, None)

    def test_pixel_diff(self):
        self.assertEqual(pixel_diff(PIXELS, PIXELS)["changed_pixels"], 0)
        self.assertEqual(pixel_diff(PIXELS, PIXELS[::-1])["changed_pixels"], 2)


if __name__ == "__main__":
    unittest.main()
