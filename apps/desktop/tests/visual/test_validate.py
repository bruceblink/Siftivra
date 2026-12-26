import os
import json
import struct
import tempfile
from pathlib import Path
from unittest.mock import patch
import unittest
import zlib

from capture import profile, prove_offline
from capture_u3 import (
    REQUIRED_BY_WORKSPACE,
    tree_elements,
    validate_sidebar_theme_layout,
    validate_workspace_bottom_alignment,
    validate_workspace_top_alignment,
)
from capture_u3_mixed import (
    ROW_KEY as MIXED_ROW_KEY,
    TITLE_FRAGMENT,
    validate_detail_summary_geometry,
    validate_row_text_geometry,
)
from validate import (
    COMMON,
    ACCOUNT_CONTROLS,
    REMOTE,
    SETTINGS_CONTROLS,
    SIDEBAR_CONTROLS,
    PNG_SIGNATURE,
    decode_png,
    pixel_diff,
    tree_geometry,
)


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


def settings_tree(size=(960, 640)):
    elements = [
        {"key": "workspace-sidebar", "rect": [0, 36, 240, size[1] - 36]},
        {"key": "settings-open", "role": "button", "focusable": True,
         "rect": [14, size[1] - 50, 210, 36]},
        {"key": "account-open", "role": "button", "focusable": True,
         "rect": [14, size[1] - 90, 210, 36]},
        {"key": "settings-panel", "role": "group", "rect": [252, 36, size[0] - 264, size[1] - 48]},
    ]
    for index, key in enumerate(sorted(SETTINGS_CONTROLS)):
        role = ("textbox" if key == "remote-base-url" else "status" if key == "remote-status"
                else "group" if key == "remote-opt-in-controls" else "button")
        elements.append({"key": key, "role": role,
                         "focusable": True, "rect": [268, 60 + index * 40, 200, 32]})
    return {"viewport": list(size), "scale": 1, "warnings": [], "elements": elements}


class EvidenceTests(unittest.TestCase):
    def mixed_layout_tree(self, *, size=(1200, 640), row_title_bounds=None,
                          detail_title_bounds=None, action_bounds=None,
                          summary_bounds=None, compact_rail_height=700.0):
        if size[0] < 1200:
            workspace = {
                "key": "workspace-content",
                "path": "#0/#1/#1/workspace-content",
                "rect": [100.0, 0.0, size[0] - 100.0, float(size[1])],
                "clips": True,
            }
            rail = {
                "key": "detail-inspector",
                "path": workspace["path"] + "/detail-inspector",
                "rect": [100.0, 700.0, size[0] - 100.0, compact_rail_height],
            }
            article_bounds = [rail["rect"][0], rail["rect"][1], rail["rect"][2], 500.0]
            default_action = [rail["rect"][0] + 16.0, rail["rect"][1] + 300.0,
                              rail["rect"][2] - 32.0, 36.0]
            default_summary = [rail["rect"][0], rail["rect"][1] + 520.0,
                               rail["rect"][2], 120.0]
        else:
            workspace = {
                "key": "workspace-content",
                "path": "#0/#1/#1/workspace-content",
                "rect": [100.0, 0.0, size[0] - 100.0, float(size[1])],
            }
            rail = {
                "key": "detail-inspector",
                "path": workspace["path"] + "/detail-inspector",
                "rect": [size[0] - 500.0, 40.0, 400.0, 400.0],
                "clips": True,
            }
            article_bounds = [rail["rect"][0], rail["rect"][1], rail["rect"][2], 500.0]
            default_action = [rail["rect"][0] + 16.0, rail["rect"][1] + 300.0,
                              rail["rect"][2] - 32.0, 36.0]
            default_summary = [rail["rect"][0], rail["rect"][1] + 560.0,
                               rail["rect"][2], 120.0]

        article = {
            "key": "article-detail",
            "path": rail["path"] + "/article-detail",
            "rect": article_bounds,
        }
        actions = {
            "key": "article-reading-toolbar",
            "path": article["path"] + "/article-reading-toolbar",
            "rect": action_bounds or default_action,
        }
        summaries = {
            "key": "inspector-summaries",
            "path": rail["path"] + "/inspector-summaries",
            "rect": summary_bounds or default_summary,
        }
        row_path = "#0/#1/#1/workspace-content/feed-rows/" + MIXED_ROW_KEY
        row_bounds = [110.0, 120.0, 360.0, 104.0]
        row = {
            "key": MIXED_ROW_KEY,
            "path": row_path,
            "role": "article",
            "rect": row_bounds,
        }
        metadata = {
            "role": "text",
            "path": row_path + "/metadata",
            "text": "Source: engineering · Time: 2026-12-23",
            "rect": [120.0, 128.0, 240.0, 16.0],
            "inkBounds": [120.0, 128.0, 220.0, 16.0],
        }
        row_title = {
            "role": "text",
            "path": row_path + "/title",
            "text": TITLE_FRAGMENT + " — " + "A" * 180,
            "rect": row_title_bounds or [120.0, 150.0, 330.0, 40.0],
            "inkBounds": row_title_bounds or [120.0, 150.0, 325.0, 40.0],
        }
        detail_title = {
            "role": "text",
            "path": article["path"] + "/title",
            "text": TITLE_FRAGMENT + " — " + "A" * 180,
            "rect": detail_title_bounds or [article_bounds[0] + 16.0,
                                             article_bounds[1] + 40.0, 340.0, 80.0],
            "inkBounds": detail_title_bounds or [article_bounds[0] + 16.0,
                                                  article_bounds[1] + 40.0, 335.0, 80.0],
        }
        elements = [workspace, rail, article, actions, summaries,
                    row, metadata, row_title, detail_title]
        tree_value = {"viewport": list(size), "elements": elements}
        by_key = {element["key"]: element for element in elements if "key" in element}
        return tree_value, by_key, row

    def sidebar_theme_tree(self, *, theme_toggle_rect, hero_y=64.0, theme="dark",
                           toggle_label=None):
        sidebar = {"key": "workspace-sidebar", "rect": [0, 64, 399.36, 1016]}
        chrome = {"key": "window-chrome", "rect": [0, 0, 960, 64]}
        content = {"key": "workspace-content", "rect": [413.36, 64, 546.64, 560]}
        brand_row = {"key": "sidebar-brand-row", "rect": [14, 64, 371.36, 46]}
        brand = {
            "path": "#0/#1/workspace-sidebar/sidebar-brand-row/#0",
            "rect": [14, 64, 109.66, 46],
            "text": "Siftivra",
        }
        toggle = {
            "key": "theme-toggle",
            "role": "button",
            "label": toggle_label or (
                "Switch to dark theme" if theme == "light" else "Switch to light theme"
            ),
            "focusable": True,
            "rect": theme_toggle_rect,
        }
        search = {"key": "global-search", "rect": [14, 119, 371.36, 38]}
        hero = {"key": "workspace-hero", "rect": [413.36, hero_y, 638, 127]}
        workspace_heading = {"key": "workspace-heading", "rect": [413.36, hero_y, 638, 46]}
        detail = {"key": "detail-inspector", "rect": [1052, hero_y, 500, 400]}
        article = {"key": "article-detail", "rect": [1052, hero_y, 500, 380]}
        article_header = {"key": "article-detail-header", "rect": [1070, hero_y, 464, 46]}
        elements = [chrome, sidebar, content, brand_row, brand, toggle, search, hero,
                    workspace_heading, detail, article, article_header]
        return {"viewport": [960.0, 640.0], "elements": elements}, {
            element.get("key"): element for element in elements
                                        if element.get("key")}

    def test_theme_toggle_is_aligned_with_sidebar_brand_in_both_themes(self):
        for theme in ("dark", "light"):
            with self.subTest(theme=theme):
                current_tree, elements = self.sidebar_theme_tree(
                    theme_toggle_rect=[333.0, 69.0, 36.0, 36.0],
                    theme=theme,
                )
                geometry = validate_sidebar_theme_layout(
                    current_tree, elements, theme, "feed"
                )
                self.assertEqual(geometry["theme_toggle"], [333.0, 69.0, 36.0, 36.0])
                self.assertEqual(
                    validate_workspace_top_alignment(elements, "feed", (960, 640))["top_offset"],
                    0.0,
                )

    def test_u3_rejects_old_16_point_workspace_top_padding(self):
        _, elements = self.sidebar_theme_tree(
            theme_toggle_rect=[333.0, 69.0, 36.0, 36.0],
            hero_y=80.0,
        )
        elements["workspace-content"]["rect"][1] = 80.0
        with self.assertRaisesRegex(ValueError, "titlebar bottom"):
            validate_workspace_top_alignment(elements, "history", (960, 640))

    def test_wide_feed_and_article_share_the_titlebar_baseline(self):
        for workspace in ("feed", "history"):
            for size in ((1920, 1080), (1200, 820)):
                with self.subTest(workspace=workspace, size=size):
                    width, height = size
                    elements = {
                        "window-chrome": {"rect": [0.0, 0.0, width, 36.0]},
                        "workspace-sidebar": {"rect": [0.0, 36.0, 280.0, height - 36.0]},
                        "workspace-content": {"rect": [296.0, 36.0, width - 296.0, height - 52.0]},
                        "workspace-hero": {"rect": [296.0, 36.0, 600.0, 110.0]},
                        "detail-inspector": {"rect": [900.0, 36.0, width - 916.0, height - 52.0]},
                        "article-detail": {"rect": [900.0, 36.0, width - 916.0, height - 100.0]},
                    }
                    geometry = validate_workspace_top_alignment(elements, workspace, size)
                    self.assertEqual(geometry["titlebar_bottom"], 36.0)
                    self.assertEqual(geometry["workspace_hero"][1], 36.0)
                    self.assertEqual(geometry["article_top"], 36.0)

    def test_compact_article_remains_stacked_below_feed(self):
        elements = {
            "window-chrome": {"rect": [0.0, 0.0, 960.0, 36.0]},
            "workspace-sidebar": {"rect": [0.0, 36.0, 200.0, 604.0]},
            "workspace-content": {"rect": [200.0, 36.0, 760.0, 604.0]},
            "workspace-hero": {"rect": [200.0, 36.0, 740.0, 110.0]},
            "detail-inspector": {"rect": [200.0, 824.0, 760.0, 520.0]},
            "article-detail": {"rect": [200.0, 824.0, 760.0, 450.0]},
        }
        geometry = validate_workspace_top_alignment(elements, "feed", (960, 640))
        self.assertEqual(geometry["layout"], "compact")
        self.assertEqual(geometry["titlebar_bottom"], 36.0)
        self.assertEqual(geometry["article_top"], 824.0)

    def test_u3_rejects_old_16_point_workspace_bottom_padding(self):
        tree_value = {"viewport": [1920.0, 1080.0]}
        elements = {
            "workspace-sidebar": {"rect": [0.0, 36.0, 399.36, 1044.0]},
            "workspace-content": {"rect": [415.36, 36.0, 1488.64, 1028.0]},
            "feed-items": {"rect": [415.36, 237.38, 625.23, 826.63]},
            "workspace-divider": {"rect": [1046.09, 36.0, 1.0, 1028.0]},
            "detail-inspector": {"rect": [1052.59, 36.0, 851.41, 1028.0]},
            "inspector-summaries": {"rect": [1052.59, 996.0, 851.41, 68.0]},
            "reading-summary": {"rect": [1052.59, 996.0, 420.7, 68.0]},
            "source-summary": {"rect": [1483.3, 996.0, 420.7, 68.0]},
        }
        with self.assertRaisesRegex(ValueError, "workspace-content bottom"):
            validate_workspace_bottom_alignment(tree_value, elements, (1920, 1080), "history")

    def test_wide_workspace_panes_and_last_summary_share_viewport_bottom(self):
        tree_value = {"viewport": [1920.0, 1080.0]}
        elements = {
            "workspace-sidebar": {"rect": [0.0, 36.0, 399.36, 1044.0]},
            "workspace-content": {"rect": [415.36, 36.0, 1488.64, 1044.0]},
            "feed-items": {"rect": [415.36, 237.38, 625.23, 842.62]},
            "workspace-divider": {"rect": [1046.09, 36.0, 1.0, 1044.0]},
            "detail-inspector": {"rect": [1052.59, 36.0, 851.41, 1044.0]},
            "inspector-summaries": {"rect": [1052.59, 1012.0, 851.41, 68.0]},
            "reading-summary": {"rect": [1052.59, 1012.0, 420.7, 68.0]},
            "source-summary": {"rect": [1483.3, 1012.0, 420.7, 68.0]},
        }
        geometry = validate_workspace_bottom_alignment(tree_value, elements, (1920, 1080), "history")
        self.assertEqual(geometry["layout"], "wide")
        self.assertEqual(geometry["workspace_bottom"], 1080.0)

    def test_compact_workspace_viewport_reaches_window_bottom(self):
        tree_value = {"viewport": [960.0, 640.0]}
        elements = {
            "workspace-sidebar": {"rect": [0.0, 36.0, 200.0, 604.0]},
            "workspace-content": {"rect": [200.0, 36.0, 760.0, 604.0]},
        }
        geometry = validate_workspace_bottom_alignment(tree_value, elements, (960, 640), "feed")
        self.assertEqual(geometry["layout"], "compact")
        self.assertEqual(geometry["workspace_bottom"], 640.0)

    def test_old_topbar_theme_toggle_is_rejected_outside_sidebar(self):
        baseline_tree, elements = self.sidebar_theme_tree(
            theme_toggle_rect=[399.36, 64.0, 36.0, 36.0]
        )
        with self.assertRaisesRegex(ValueError, "theme toggle outside sidebar"):
            validate_sidebar_theme_layout(baseline_tree, elements, "dark", "feed")

    def test_old_theme_toggle_spacer_is_rejected_below_sidebar_top(self):
        current_tree, elements = self.sidebar_theme_tree(
            theme_toggle_rect=[333.0, 69.0, 36.0, 36.0],
            hero_y=114.0,
        )
        validate_sidebar_theme_layout(current_tree, elements, "dark", "feed")
        with self.assertRaisesRegex(ValueError, "titlebar bottom"):
            validate_workspace_top_alignment(elements, "feed", (960, 640))

    def test_theme_toggle_target_label_must_be_exact(self):
        baseline_tree, elements = self.sidebar_theme_tree(
            theme_toggle_rect=[333.0, 69.0, 36.0, 36.0],
            toggle_label="Theme toggle · Switch to light theme",
        )
        with self.assertRaisesRegex(ValueError, "names the wrong target"):
            validate_sidebar_theme_layout(baseline_tree, elements, "dark", "feed")

    def test_theme_toggle_must_be_visible_and_meet_hit_target(self):
        cases = (
            ([333.0, 69.0, 31.0, 36.0], "32px hit target"),
            ([333.0, 69.0, 36.0, 31.0], "32px hit target"),
            ([333.0, 60.0, 36.0, 36.0], "outside sidebar"),
            ([333.0, 620.0, 36.0, 36.0], "outside visible window"),
        )
        for rect, message in cases:
            with self.subTest(rect=rect):
                current_tree, elements = self.sidebar_theme_tree(theme_toggle_rect=rect)
                with self.assertRaisesRegex(ValueError, message):
                    validate_sidebar_theme_layout(current_tree, elements, "dark", "feed")

    def test_sidebar_brand_and_search_must_fit_complete_rows(self):
        current_tree, elements = self.sidebar_theme_tree(
            theme_toggle_rect=[333.0, 69.0, 36.0, 36.0]
        )
        del elements["global-search"]
        with self.assertRaisesRegex(ValueError, "missing global-search"):
            validate_sidebar_theme_layout(current_tree, elements, "dark", "feed")

        current_tree, elements = self.sidebar_theme_tree(
            theme_toggle_rect=[333.0, 69.0, 36.0, 36.0]
        )
        elements["global-search"]["rect"] = [14, 119, 371.36, 800]
        with self.assertRaisesRegex(ValueError, "global search outside visible window"):
            validate_sidebar_theme_layout(current_tree, elements, "dark", "feed")

    def test_mixed_article_row_text_must_fit_its_fixed_height(self):
        current_tree, _, row = self.mixed_layout_tree(
            row_title_bounds=[120.0, 175.0, 330.0, 70.0]
        )
        with self.assertRaisesRegex(ValueError, "visible ArticleRow text exceeds fixed row"):
            validate_row_text_geometry(current_tree["elements"], row)

        current_tree, _, row = self.mixed_layout_tree()
        geometry = validate_row_text_geometry(current_tree["elements"], row)
        self.assertEqual(geometry["visible_text_count"], 2)

    def test_mixed_detail_title_and_actions_do_not_overlap_summary(self):
        current_tree, elements, row = self.mixed_layout_tree(
            size=(1200, 640),
            detail_title_bounds=[716.0, 560.0, 335.0, 80.0],
        )
        validate_row_text_geometry(current_tree["elements"], row)
        with self.assertRaisesRegex(ValueError, "article title overlaps inspector summaries"):
            validate_detail_summary_geometry(current_tree, elements, (1200, 640))

        current_tree, elements, _ = self.mixed_layout_tree(
            size=(1200, 640), action_bounds=[720.0, 600.0, 360.0, 36.0]
        )
        with self.assertRaisesRegex(ValueError, "reading actions overlap inspector summaries"):
            validate_detail_summary_geometry(current_tree, elements, (1200, 640))

    def test_mixed_detail_overflow_remains_scrollable_without_viewport_height_limit(self):
        for size in ((1200, 640), (960, 640)):
            with self.subTest(size=size):
                current_tree, elements, row = self.mixed_layout_tree(size=size)
                validate_row_text_geometry(current_tree["elements"], row)
                geometry = validate_detail_summary_geometry(current_tree, elements, size)
                expected_scroll = "workspace-content" if size[0] < 1200 else "detail-inspector"
                self.assertEqual(geometry["scroll_container"], expected_scroll)

    def test_compact_detail_summary_fits_complete_inspector_rail(self):
        current_tree, elements, _ = self.mixed_layout_tree(
            size=(960, 640), compact_rail_height=520.0
        )
        with self.assertRaisesRegex(ValueError, "compact inspector summaries exceed detail rail"):
            validate_detail_summary_geometry(current_tree, elements, (960, 640))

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

    def test_settings_controls_are_absent_from_workspace_scenes(self):
        for scene in ("feed", "selected", "history"):
            for key in sorted(SETTINGS_CONTROLS | {"settings-panel"}):
                with self.subTest(scene=scene, key=key):
                    t = tree(scene)
                    t["elements"].append({"key": key, "rect": [0, 0, 10, 10]})
                    with self.assertRaisesRegex(ValueError, "wrong scene"):
                        tree_geometry(t, (960, 640), scene)

    def test_settings_panel_requires_accessible_contained_controls(self):
        for size in ((1920, 1080), (960, 640)):
            t = settings_tree(size)
            self.assertEqual(set(tree_geometry(t, size, "settings")),
                             SETTINGS_CONTROLS | {"settings-panel", "settings-open", "account-open", "workspace-sidebar"})
            for key in REMOTE | {"settings-back", "settings-open"}:
                for field, value in (("role", "text"), ("focusable", False)):
                    with self.subTest(size=size, key=key, field=field):
                        changed = settings_tree(size)
                        element = next(e for e in changed["elements"] if e["key"] == key)
                        element[field] = value
                        with self.assertRaisesRegex(ValueError, "control semantics"):
                            tree_geometry(changed, size, "settings")
            for key in SETTINGS_CONTROLS:
                with self.subTest(size=size, key=key):
                    changed = settings_tree(size)
                    element = next(e for e in changed["elements"] if e["key"] == key)
                    element["rect"][0] = 0
                    with self.assertRaisesRegex(ValueError, "outside panel"):
                        tree_geometry(changed, size, "settings")
                    element["rect"][0] = 268
                    changed["elements"].append(element.copy())
                    with self.assertRaisesRegex(ValueError, "missing/duplicate settings key"):
                        tree_geometry(changed, size, "settings")

    def test_account_capabilities_are_explicitly_unavailable(self):
        size = (960, 640)
        t = settings_tree(size)
        t["elements"] = [e for e in t["elements"]
                         if e["key"] in {"workspace-sidebar", "settings-open", "account-open"}]
        t["elements"].append({"key": "account-panel", "role": "group", "path": "#account-panel",
                              "rect": [252, 36, 696, 592]})
        for index, key in enumerate(sorted(ACCOUNT_CONTROLS)):
            t["elements"].append({"key": key, "role": "button" if key.endswith(("back", "sign-in")) else "group",
                                  "focusable": key == "account-back", "disabled": key == "account-sign-in",
                                  "label": "Sign in unavailable" if key == "account-sign-in" else "Unavailable",
                                  "path": "#account-panel/" + key,
                                  "rect": [268, 60 + index * 40, 200, 32]})
            if key in ("account-sync", "account-billing"):
                t["elements"].append({"role": "text", "path": "#account-panel/" + key + "/text",
                                      "text": "Unavailable"})
        self.assertIn("account-sign-in", tree_geometry(t, size, "account"))
        sign_in = next(e for e in t["elements"] if e.get("key") == "account-sign-in")
        sign_in["disabled"] = False
        with self.assertRaisesRegex(ValueError, "explicitly unavailable"):
            tree_geometry(t, size, "account")
        sign_in["disabled"] = True
        t["elements"].append({"role": "textbox", "path": "#account-panel/credentials"})
        with self.assertRaisesRegex(ValueError, "credential fields"):
            tree_geometry(t, size, "account")
        t["elements"].pop()
        t["elements"].append({"key": "remote-base-url", "rect": [268, 260, 200, 32]})
        with self.assertRaisesRegex(ValueError, "account must replace"):
            tree_geometry(t, size, "account")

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
