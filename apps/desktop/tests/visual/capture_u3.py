"""Run a bounded U3 workbench headless matrix.

This collector is separate from the U0.1 baseline collector.  It exercises the
registered desktop workspace scenes at the approved window sizes and
captures both application themes by toggling the real theme control through a
Rune input script.  The output is intentionally temporary evidence; it is not
a golden and it is not native-window evidence.
"""

import argparse
import json
import platform
from pathlib import Path
import subprocess
import sys
import tempfile

from validate import (
    decode_png,
    require,
    sha,
    status_notice_geometry,
    workspace_header_geometry,
)

RUNE = "32ca207562f0f043d00773373f914f389ac7dc34"
TOOLCHAIN = "1.100.1"
# Keep the approved initial/minimum sizes and capture both sides of the
# responsive width/height thresholds.  The exact threshold remains wide, while
# the immediately smaller dimension exercises the compact branch.
SIZES = ((1920, 1080), (1200, 820), (1199, 820), (1200, 819), (960, 640))
SCENES = {
    "feed": "refreshed",
    "discover": "discover-fixture",
    "history": "history-fixture",
    "reading-list": "reading-list",
    "hidden": "hidden",
}
REQUIRED_COMMON = {
    "window-chrome",
    "workspace-sidebar",
    "sidebar-brand-row",
    "workspace-content",
    "workspace-divider",
    "workspace-hero",
    "workspace-heading",
    "feed-toolbar",
    "feed-items",
    "feed-rows",
    "detail-inspector",
    "article-detail",
    "article-detail-header",
    "reading-summary",
    "source-summary",
}
REQUIRED_BY_WORKSPACE = {
    "feed": REQUIRED_COMMON | {"remote-base-url", "remote-discover", "remote-refresh", "detail-empty"},
    "discover": REQUIRED_COMMON,
    "history": REQUIRED_COMMON | {"history-query", "history-event-detail", "detail-open-article"},
    "reading-list": REQUIRED_COMMON | {"detail-empty"},
    "hidden": REQUIRED_COMMON | {"detail-empty"},
}
WORKSPACE_NAV_KEYS = {
    "feed": "workspace-feed",
    "discover": "workspace-discover",
    "history": "workspace-history",
    "reading-list": "workspace-reading-list",
    "hidden": "workspace-hidden",
}
SANDBOX = ["/usr/bin/sandbox-exec", "-p", "(version 1)(allow default)(deny network*)"]


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2, sort_keys=True, allow_nan=False) + "\n",
                    encoding="utf-8")


def git(root, *args):
    return subprocess.check_output(["git", *args], cwd=root, text=True).strip()


def environment(home):
    """Keep credentials, proxies and application storage out of the run."""
    return {
        "PATH": "/usr/bin:/bin:/usr/sbin:/sbin",
        "HOME": str(home),
        "CFFIXED_USER_HOME": str(home),
        "TMPDIR": str(home / "tmp"),
        "TZ": "UTC",
        "LANG": "en_US.UTF-8",
        "LC_ALL": "en_US.UTF-8",
        "XDG_CONFIG_HOME": str(home / "config"),
        "XDG_DATA_HOME": str(home / "data"),
        "XDG_CACHE_HOME": str(home / "cache"),
    }


def profile(home):
    home.mkdir(parents=True)
    for name in ("tmp", "config", "data", "cache"):
        (home / name).mkdir()
    return environment(home)


def run_logged(args, directory, *, cwd, env):
    stdout = directory / "stdout.log"
    stderr = directory / "stderr.log"
    try:
        result = subprocess.run(args, cwd=cwd, env=env, stdout=stdout.open("wb"),
                                stderr=stderr.open("wb"), timeout=180, check=False)
    except (OSError, subprocess.TimeoutExpired) as exc:
        write_json(directory / "command.json", {
            "argv": list(map(str, args)), "exit_code": None, "error": str(exc),
        })
        raise
    write_json(directory / "command.json", {
        "argv": list(map(str, args)), "exit_code": result.returncode,
    })
    require(result.returncode == 0,
            f"capture failed with exit {result.returncode}; see {stderr}")


def tree_elements(path, size, workspace):
    tree = json.loads(path.read_text(encoding="utf-8"))
    require(tree.get("viewport") == [float(size[0]), float(size[1])],
            f"wrong viewport for {workspace}: {tree.get('viewport')}")
    require(tree.get("scale") == 1, f"wrong scale for {workspace}")
    require(tree.get("warnings") == [], f"Rune warnings for {workspace}: {tree.get('warnings')}")
    elements = tree.get("elements")
    require(isinstance(elements, list) and all(isinstance(e, dict) for e in elements),
            f"missing elements for {workspace}")
    by_key = {}
    for element in elements:
        key = element.get("key")
        if isinstance(key, str):
            previous = by_key.get(key)
            if previous is None:
                by_key[key] = element
                continue
            allowed_virtual_pair = (
                key.startswith("item-")
                and {previous.get("role"), element.get("role")} == {"group", "article"}
            )
            require(allowed_virtual_pair, f"duplicate key {key} in {workspace}")
            if element.get("role") == "article":
                by_key[key] = element
    required = REQUIRED_BY_WORKSPACE[workspace]
    missing = sorted(required - by_key.keys())
    require(not missing, f"missing keys for {workspace}: {missing}")
    require(any(key.startswith("item-") for key in by_key),
            f"missing ArticleRow key for {workspace}")
    return tree, by_key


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


def require_inside(bounds, key, parent, parent_key, workspace):
    require(bounds[0] >= parent[0] - 0.01
            and bounds[0] + bounds[2] <= parent[0] + parent[2] + 0.01
            and bounds[1] >= parent[1] - 0.01
            and bounds[1] + bounds[3] <= parent[1] + parent[3] + 0.01,
            f"{key} outside {parent_key} for {workspace}: {bounds}")


def require_visible(bounds, key, viewport_height, workspace):
    require(bounds[1] >= 0.0 and bounds[1] + bounds[3] <= viewport_height + 0.01,
            f"{key} outside visible window for {workspace}: {bounds}")


def validate_workspace_navigation(by_key, workspace):
    """Require stable sidebar keys and exactly one selected workspace."""
    selected_key = WORKSPACE_NAV_KEYS[workspace]
    for name, key in WORKSPACE_NAV_KEYS.items():
        element = by_key.get(key)
        require(element is not None, f"missing workspace navigation key {key}")
        require(element.get("role") == "button",
                f"wrong role for workspace navigation {key}")
        require(element.get("focusable") is True,
                f"workspace navigation is not focusable: {key}")
        selected = element.get("itemSelected", False) is True
        label = element.get("label") or ""
        if key == selected_key:
            require(selected, f"workspace navigation is not selected: {key}")
            require("(selected)" in label,
                    f"selected workspace label is incomplete: {key}")
        else:
            require(not selected, f"unexpected selected workspace: {key}")
            require("(selected)" not in label,
                    f"unselected workspace label is selected: {key}")


def validate_source_controls(tree, by_key, workspace):
    """Check one accessible source selection and source-label containment."""
    source_buttons = {
        key: element
        for key, element in by_key.items()
        if (key == "source-all" or key.startswith("source-"))
        and element.get("role") == "button"
    }
    selected_keys = [
        key
        for key, element in source_buttons.items()
        if element.get("itemSelected", False) is True
    ]
    require(len(selected_keys) == 1,
            f"expected one selected source in {workspace}, got {selected_keys}")
    for key, element in source_buttons.items():
        selected = key == selected_keys[0]
        label = element.get("label") or ""
        require(("(selected)" in label) is selected,
                f"source label and selection differ for {key} in {workspace}")

        child_path = element.get("path", "") + "/"
        display_text = next((
            candidate
            for candidate in tree["elements"]
            if candidate.get("path", "").startswith(child_path)
            and candidate.get("role") == "text"
            and candidate.get("text") != "●"
        ), None)
        require(display_text is not None,
                f"source text is missing for {key} in {workspace}")
        button_rect = rect(element, key)
        text_rect = rect(display_text, key + " label")
        require(
            text_rect[0] >= button_rect[0] + 9.99
            and text_rect[0] + text_rect[2] <= button_rect[0] + button_rect[2] - 9.99,
            f"source label exceeds its padded row for {key} in {workspace}: "
            f"button={button_rect}, text={text_rect}",
        )


def validate_action_semantics(by_key, workspace):
    """Check key actions are reachable and unavailable refresh is fail-closed."""
    require_control(by_key, "theme-toggle", role="button",
                    label_contains="theme")
    first_row = next((key for key in by_key if key.startswith("item-")), None)
    require(first_row is not None, f"missing ArticleRow for {workspace}")
    require_control(by_key, first_row, role="article", label_contains="Article")
    save_key = f"reading-save-{first_row[5:]}"
    if save_key in by_key:
        require_control(by_key, save_key, role="button")

    detail_actions = ("detail-reading-save", "detail-reading-read", "detail-reading-hide")
    if "detail-reading-save" in by_key:
        for key in detail_actions:
            require_control(by_key, key, role="button")

    if workspace == "feed":
        require_control(by_key, "refresh", role="button",
                        label_contains="Refresh local fixture")
        for key in ("remote-discover", "remote-refresh"):
            require_control(by_key, key, role="button", label_contains="explicit opt-in")
        require_control(by_key, "remote-base-url", role="textbox",
                        label_contains="explicit opt-in")
    elif workspace == "history":
        require_control(by_key, "history-search", role="button",
                        label_contains="explicit opt-in")
    elif workspace == "discover":
        require_control(by_key, "refresh", role="button",
                        label_contains="Reload crawler fixture")
    else:
        require_control(by_key, "refresh", role="button", focusable=False,
                        disabled=True, label_contains="Refresh unavailable")


def validate_sidebar_theme_layout(tree, by_key, theme, workspace):
    """Check sidebar theme-toggle placement, target label, and full visibility."""
    for key in ("workspace-sidebar", "theme-toggle"):
        require(key in by_key, f"missing {key} for sidebar theme layout in {workspace}")
    sidebar = rect(by_key["workspace-sidebar"], "workspace-sidebar")
    toggle_element = by_key["theme-toggle"]
    toggle = rect(toggle_element, "theme-toggle")
    require(toggle[2] >= 32.0 and toggle[3] >= 32.0,
            f"theme toggle is smaller than its 32px hit target for {workspace}: {toggle}")
    require_inside(toggle, "theme toggle", sidebar, "sidebar", workspace)

    viewport = tree.get("viewport")
    require(isinstance(viewport, list) and len(viewport) == 2
            and isinstance(viewport[1], (int, float)),
            f"missing viewport height for {workspace}")
    require_visible(toggle, "theme toggle", viewport[1], workspace)

    next_theme = "dark" if theme == "light" else "light"
    expected_label = f"Switch to {next_theme} theme"
    require_control(by_key, "theme-toggle", role="button")
    require(toggle_element.get("label") == expected_label,
            f"theme toggle names the wrong target for {workspace}")

    require("sidebar-brand-row" in by_key,
            f"missing sidebar-brand-row for sidebar theme layout in {workspace}")
    brand_row = rect(by_key["sidebar-brand-row"], "sidebar-brand-row")
    require_inside(brand_row, "sidebar brand row", sidebar, "sidebar", workspace)
    require_visible(brand_row, "sidebar brand row", viewport[1], workspace)

    brand_titles = [
        element for element in tree["elements"]
        if element.get("text") == "Siftivra"
        and "workspace-sidebar/" in element.get("path", "")
        and "sidebar-brand-row" in element.get("path", "")
    ]
    require(len(brand_titles) == 1,
            f"expected one Siftivra title in brand row for {workspace}")
    brand_title = rect(brand_titles[0], "sidebar brand title")
    require_inside(brand_title, "brand title", brand_row, "sidebar brand row", workspace)
    require_inside(toggle, "theme toggle", brand_row, "sidebar brand row", workspace)

    title_center_y = brand_title[1] + brand_title[3] / 2
    toggle_center_y = toggle[1] + toggle[3] / 2
    require(brand_title[0] + brand_title[2] <= toggle[0] + 0.01
            and abs(title_center_y - toggle_center_y) <= 2.0,
            f"theme toggle is not aligned to the right of sidebar brand for {workspace}")

    require("global-search" in by_key,
            f"missing global-search for sidebar theme layout in {workspace}")
    search = rect(by_key["global-search"], "global-search")
    require(search[1] >= brand_row[1] + brand_row[3] - 0.01,
            f"global search overlaps the sidebar brand row for {workspace}")
    require_inside(search, "global search", sidebar, "sidebar", workspace)
    require_visible(search, "global search", viewport[1], workspace)
    return {"sidebar_brand_row": brand_row, "theme_toggle": toggle}


def validate_workspace_top_alignment(by_key, workspace, size):
    """Align the workspace top with the titlebar and the wide Article panel."""
    chrome = rect(by_key["window-chrome"], "window-chrome")
    sidebar = rect(by_key["workspace-sidebar"], "workspace-sidebar")
    content = rect(by_key["workspace-content"], "workspace-content")
    hero = rect(by_key["workspace-hero"], "workspace-hero")
    baseline = chrome[1] + chrome[3]
    require(abs(sidebar[1] - baseline) <= 0.01,
            f"sidebar does not start at titlebar bottom for {workspace}: "
            f"{sidebar[1]:.2f} vs {baseline:.2f}px")
    require(abs(content[1] - baseline) <= 0.01,
            f"workspace does not start at titlebar bottom for {workspace}: "
            f"{content[1]:.2f} vs {baseline:.2f}px")
    require(abs(hero[1] - baseline) <= 0.01,
            f"Feed does not start at titlebar bottom for {workspace}: "
            f"{hero[1]:.2f} vs {baseline:.2f}px")
    offset = hero[1] - sidebar[1]
    detail = rect(by_key["detail-inspector"], "detail-inspector")
    article = rect(by_key["article-detail"], "article-detail")
    if size[0] >= 1200:
        require(abs(detail[1] - baseline) <= 0.01,
                f"Article inspector does not start at titlebar bottom for {workspace}: "
                f"{detail[1]:.2f} vs {baseline:.2f}px")
        require(abs(article[1] - baseline) <= 0.01,
                f"Article panel does not start at titlebar bottom for {workspace}: "
                f"{article[1]:.2f} vs {baseline:.2f}px")
    return {
        "titlebar_bottom": round(baseline, 2),
        "workspace_hero": hero,
        "article_inspector_top": round(detail[1], 2),
        "article_top": round(article[1], 2),
        "top_offset": round(offset, 2),
        "layout": "compact" if size[0] < 1200 else "wide",
    }


def validate_workspace_bottom_alignment(tree, by_key, size, workspace):
    """Align the wide pane bottoms and the final summary row to the viewport."""
    viewport = tree.get("viewport")
    require(isinstance(viewport, list) and len(viewport) == 2
            and isinstance(viewport[1], (int, float)),
            f"missing viewport height for {workspace}")
    viewport_bottom = float(viewport[1])
    sidebar = rect(by_key["workspace-sidebar"], "workspace-sidebar")
    content = rect(by_key["workspace-content"], "workspace-content")
    require(abs(sidebar[1] + sidebar[3] - viewport_bottom) <= 0.02,
            f"sidebar bottom does not match viewport for {workspace}: "
            f"{sidebar[1] + sidebar[3]:.2f} vs {viewport_bottom:.2f}px")
    require(abs(content[1] + content[3] - viewport_bottom) <= 0.02,
            f"workspace-content bottom does not match viewport for {workspace}: "
            f"{content[1] + content[3]:.2f} vs {viewport_bottom:.2f}px")

    if size[0] >= 1200:
        for key in (
            "feed-items",
            "workspace-divider",
            "detail-inspector",
            "inspector-summaries",
            "reading-summary",
            "source-summary",
        ):
            bounds = rect(by_key[key], key)
            require(abs(bounds[1] + bounds[3] - viewport_bottom) <= 0.02,
                    f"{key} bottom does not match viewport for {workspace}: "
                    f"{bounds[1] + bounds[3]:.2f} vs {viewport_bottom:.2f}px")

    return {
        "viewport_bottom": round(viewport_bottom, 2),
        "sidebar_bottom": round(sidebar[1] + sidebar[3], 2),
        "workspace_bottom": round(content[1] + content[3], 2),
        "layout": "compact" if size[0] < 1200 else "wide",
    }


def validate_geometry(tree, by_key, size, workspace):
    viewport_width = float(size[0])
    sidebar = rect(by_key["workspace-sidebar"], "workspace-sidebar")
    feed = rect(by_key["feed-items"], "feed-items")
    detail = rect(by_key["detail-inspector"], "detail-inspector")
    divider = rect(by_key["workspace-divider"], "workspace-divider")
    require(sidebar[0] >= 0 and sidebar[1] >= 0 and sidebar[2] > 0,
            f"invalid sidebar origin for {workspace}")
    for key in REQUIRED_BY_WORKSPACE[workspace]:
        bounds = rect(by_key[key], key)
        require(bounds[0] + bounds[2] <= viewport_width + 0.01,
                f"horizontal overflow for {workspace}/{key}: {bounds}")
    if size[0] < 1200:
        require(feed[1] + feed[3] <= detail[1] + 0.01,
                f"compact Feed/detail overlap for {workspace}")
        require(abs(divider[3] - 1.0) <= 0.01
                and feed[1] + feed[3] <= divider[1] + 0.01
                and divider[1] + divider[3] <= detail[1] + 0.01,
                f"compact Feed/detail divider is misplaced for {workspace}: {divider}")
    else:
        require(feed[0] + feed[2] <= detail[0] + 0.01,
                f"wide Feed/detail overlap for {workspace}")
        require(abs(divider[2] - 1.0) <= 0.01
                and feed[0] + feed[2] <= divider[0] + 0.01
                and divider[0] + divider[2] <= detail[0] + 0.01
                and abs(divider[1] - detail[1]) <= 0.01,
                f"wide Feed/detail divider is misplaced for {workspace}: {divider}")
    return {
        "feed": feed,
        "detail": detail,
        "sidebar": sidebar,
        "layout": "compact" if size[0] < 1200 else "wide",
        "tree_warnings": tree.get("warnings"),
    }


def provenance(root, binary, metadata):
    require(platform.system() == "Darwin" and Path(SANDBOX[0]).is_file(),
            "macOS sandbox-exec unavailable; refusing unsandboxed U3 capture")
    require(not git(root, "status", "--porcelain", "--untracked-files=no"),
            "tracked worktree is dirty; bind evidence to a clean commit")
    rustc = subprocess.check_output(["rustup", "run", "stable", "rustc", "-Vv"],
                                    cwd=root, text=True).strip()
    require(TOOLCHAIN in rustc, f"unexpected Rust toolchain: {rustc.splitlines()[0]}")
    metadata_value = json.loads(metadata.read_text(encoding="utf-8"))
    packages = metadata_value.get("packages", [])
    rune = [package for package in packages if package.get("name") == "rune"]
    require(len(rune) == 1 and rune[0].get("source", "").endswith("#" + RUNE),
            "resolved Rune identity mismatch")
    for relative in ("Cargo.lock", "apps/desktop/Cargo.lock", "rust-toolchain.toml",
                     "apps/desktop/rust-toolchain.toml", "LICENSE", "docs/licensing.md"):
        file = root / relative
        require(file.is_file() and file.stat().st_size > 0, f"missing {relative}")
    return {
        "app_commit": git(root, "rev-parse", "HEAD"),
        "binary_sha256": sha(binary.read_bytes()),
        "metadata_sha256": sha(metadata.read_bytes()),
        "rune_commit": RUNE,
        "rustc": rustc,
        "platform": platform.platform(),
        "architecture": platform.machine(),
        "renderer": "Rune headless (backend not asserted)",
        "scale": 1,
        "storage": "SessionOnly; isolated empty HOME",
        "network": "sandbox-exec deny network",
        "native": "NOT_RUN",
    }


def capture(root, binary, out, scratch, workspace, scene, size, theme):
    label = f"{workspace}-{theme}-{size[0]}x{size[1]}"
    directory = out / label
    directory.mkdir()
    home = scratch / label
    env = profile(home)
    args = [str(binary), "--scene", scene, "--size", f"{size[0]}x{size[1]}",
            "--scale", "1", "--at", "0.5", "--snap", str(directory / "actual.png"),
            "--tree", str(directory / "tree.json")]
    if theme == "light":
        script = directory / "theme.json"
        write_json(script, [{"t": 0.1, "type": "tap", "key": "theme-toggle"}])
        args += ["--script", str(script)]
    run_logged(SANDBOX + args, directory, cwd=home, env=env)
    _, image = decode_png((directory / "actual.png").read_bytes(), size)
    tree, by_key = tree_elements(directory / "tree.json", size, workspace)
    validate_workspace_navigation(by_key, workspace)
    validate_source_controls(tree, by_key, workspace)
    validate_action_semantics(by_key, workspace)
    sidebar_layout = validate_sidebar_theme_layout(tree, by_key, theme, workspace)
    workspace_top = validate_workspace_top_alignment(by_key, workspace, size)
    workspace_headers = workspace_header_geometry(by_key, size, workspace)
    notice_geometry = status_notice_geometry(by_key, workspace)
    geometry = validate_geometry(tree, by_key, size, workspace)
    workspace_bottom = validate_workspace_bottom_alignment(tree, by_key, size, workspace)
    entry = {
        "id": label,
        "workspace": workspace,
        "scene": scene,
        "theme": theme,
        "logical_size": list(size),
        "image": image,
        "geometry": geometry,
        "sidebar_theme_layout": sidebar_layout,
        "workspace_top_alignment": workspace_top,
        "workspace_header_alignment": workspace_headers,
        "status_notice_geometry": notice_geometry,
        "workspace_bottom_alignment": workspace_bottom,
        "status": "PASS",
    }
    write_json(directory / "metadata.json", entry)
    return entry


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--metadata", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[4]
    binary = args.binary.resolve()
    metadata = args.metadata.resolve()
    out = args.out.resolve()
    require(binary.is_file(), f"missing binary: {binary}")
    require(metadata.is_file(), f"missing metadata: {metadata}")
    out.mkdir(parents=True, exist_ok=False)
    record = {"schema_version": 1, "status": "FAIL", "captures": [],
              "scope": "U3 software headless matrix; not native acceptance"}
    try:
        record["provenance"] = provenance(root, binary, metadata)
        with tempfile.TemporaryDirectory(prefix="siftivra-u3-") as temporary:
            scratch = Path(temporary)
            for workspace, scene in SCENES.items():
                for theme in ("dark", "light"):
                    for size in SIZES:
                        record["captures"].append(
                            capture(root, binary, out, scratch, workspace, scene, size, theme)
                        )
        require(len(record["captures"]) == len(SCENES) * 2 * len(SIZES),
                "incomplete U3 matrix")
        record["status"] = "PASS"
    except Exception as exc:
        record["reason"] = str(exc)
        print(f"U3 headless matrix FAIL: {exc}", file=sys.stderr)
    record["artifact_sha256"] = {
        str(path.relative_to(out)): sha(path.read_bytes())
        for path in sorted(out.rglob("*"))
        if path.is_file() and path.name not in ("manifest.json", "run-status.json")
    }
    write_json(out / "manifest.json", record)
    write_json(out / "run-status.json", {
        "status": record["status"], "manifest_sha256": sha((out / "manifest.json").read_bytes()),
    })
    print(json.dumps({"status": record["status"], "captures": len(record["captures"]),
                      "manifest_sha256": sha((out / "manifest.json").read_bytes())}))
    return 0 if record["status"] == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
