from copy import deepcopy
import unittest

from capture_u3 import REQUIRED_BY_WORKSPACE, validate_geometry


def wide_elements():
    elements = {key: {"rect": [0.0, 36.0, 1.0, 1.0]} for key in REQUIRED_BY_WORKSPACE["feed"]}
    elements.update({
        "workspace-sidebar": {"rect": [0.0, 36.0, 280.0, 1044.0]},
        "sidebar-divider": {"rect": [280.0, 36.0, 8.0, 1044.0], "role": "separator",
                            "focusable": True, "label": "Resize sidebar"},
        "feed-items": {"rect": [296.0, 200.0, 600.0, 880.0]},
        "workspace-divider": {"rect": [896.0, 36.0, 12.0, 1044.0], "role": "separator",
                              "focusable": True, "label": "Resize article list"},
        "workspace-divider-line": {"rect": [901.5, 36.0, 1.0, 1044.0], "focusable": False},
        "detail-inspector": {"rect": [908.0, 36.0, 996.0, 1044.0]},
    })
    return elements


class SplitterGeometryTests(unittest.TestCase):
    def test_wide_hit_areas_and_visible_rule(self):
        result = validate_geometry({"warnings": []}, wide_elements(), (1920, 1080), "feed")
        self.assertEqual(result["layout"], "wide")

    def test_rejects_invalid_hit_areas_and_rules(self):
        changes = [
            ("sidebar-divider", "rect", [281.0, 36.0, 8.0, 1044.0]),
            ("sidebar-divider", "rect", [280.0, 37.0, 8.0, 1043.0]),
            ("workspace-divider", "rect", [896.0, 36.0, 1.0, 1044.0]),
            ("workspace-divider", "rect", [897.0, 36.0, 12.0, 1044.0]),
            ("workspace-divider", "role", "group"),
            ("workspace-divider-line", "rect", [901.5, 36.0, 2.0, 1044.0]),
            ("workspace-divider-line", "rect", [902.5, 36.0, 1.0, 1044.0]),
            ("workspace-divider-line", "rect", [901.5, 37.0, 1.0, 1043.0]),
            ("workspace-divider-line", "rect", [901.5, 36.0, 1.0, 1043.0]),
            ("workspace-divider-line", "focusable", True),
        ]
        for key, field, value in changes:
            with self.subTest(key=key, field=field, value=value):
                elements = deepcopy(wide_elements())
                elements[key][field] = value
                with self.assertRaises(ValueError):
                    validate_geometry({"warnings": []}, elements, (1920, 1080), "feed")

    def test_rejects_missing_visible_rule(self):
        elements = wide_elements()
        del elements["workspace-divider-line"]
        with self.assertRaisesRegex(ValueError, "missing visible divider"):
            validate_geometry({"warnings": []}, elements, (1920, 1080), "feed")
