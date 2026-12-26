"""Geometry and control checks shared by the U3 capture."""

from validate import require


def rect(element, key):
    value = element.get("rect")
    require(isinstance(value, list) and len(value) == 4 and
            all(isinstance(number, (int, float)) for number in value),
            f"invalid geometry for {key}")
    require(value[2] > 0 and value[3] > 0, f"zero geometry for {key}")
    return value


def require_control(by_key, key, *, role, focusable=True, disabled=False,
                    label_contains=None):
    element = by_key.get(key)
    require(element is not None, f"missing control {key}")
    require(element.get("role") == role,
            f"wrong role for {key}: {element.get('role')}")
    require(element.get("focusable") is focusable,
            f"wrong focusable state for {key}: {element.get('focusable')}")
    actual_disabled = element.get("disabled", False)
    require(actual_disabled is disabled,
            f"wrong disabled state for {key}: {actual_disabled}")
    if label_contains is not None:
        label = element.get("label") or ""
        require(label_contains.lower() in label.lower(),
                f"missing label text for {key}: {element.get('label')}")


def validate_wide_splitters(by_key, sidebar, feed, detail, divider, workspace):
    """Check the interactive hit areas separately from the visible rule."""
    require_control(by_key, "sidebar-divider", role="separator", label_contains="Resize sidebar")
    require_control(by_key, "workspace-divider", role="separator", label_contains="Resize article list")
    require("workspace-divider-line" in by_key, f"missing visible divider for {workspace}")
    sidebar_hit = rect(by_key["sidebar-divider"], "sidebar-divider")
    line = rect(by_key["workspace-divider-line"], "workspace-divider-line")

    def close(a, b):
        return abs(a - b) <= 0.02

    require(close(sidebar_hit[2], 8.0) and close(sidebar_hit[0], sidebar[0] + sidebar[2])
            and close(sidebar_hit[1], sidebar[1]) and close(sidebar_hit[3], sidebar[3])
            and sidebar_hit[0] + sidebar_hit[2] <= feed[0] + 0.02,
            f"sidebar resize area is misplaced for {workspace}: {sidebar_hit}")
    require(close(divider[2], 12.0)
            and close(feed[0] + feed[2], divider[0])
            and close(divider[0] + divider[2], detail[0])
            and close(divider[1], detail[1]) and close(divider[3], detail[3]),
            f"wide Feed/detail resize area is misplaced for {workspace}: {divider}")
    require(close(line[2], 1.0)
            and close(line[0] + line[2] / 2, divider[0] + divider[2] / 2)
            and close(line[1], divider[1]) and close(line[3], divider[3])
            and by_key["workspace-divider-line"].get("focusable", False) is False,
            f"visible divider is misplaced for {workspace}: {line}")
