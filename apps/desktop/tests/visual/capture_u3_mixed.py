"""Capture the bounded mixed-language UI scene without native-window claims."""

import argparse
import json
import math
import platform
import subprocess
import tempfile
from pathlib import Path

from validate import decode_png, require, sha

RUNE = "32ca207562f0f043d00773373f914f389ac7dc34"
TOOLCHAIN = "1.101.0"
SIZES = ((1920, 1080), (960, 640))
SANDBOX = ["/usr/bin/sandbox-exec", "-p", "(version 1)(allow default)(deny network*)"]
TITLE_FRAGMENT = "系统设计：Rust の未来 🚀"
SOURCE_FRAGMENT = "研究"
ROW_KEY = "item-fixture-mixed-language"


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2, sort_keys=True, ensure_ascii=False) + "\n",
                    encoding="utf-8")


def git(root, *args):
    return subprocess.check_output(["git", *args], cwd=root, text=True).strip()


def profile(home):
    home.mkdir(parents=True)
    for name in ("tmp", "config", "data", "cache"):
        (home / name).mkdir()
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


def run_logged(args, directory, *, cwd, env):
    stdout = directory / "stdout.log"
    stderr = directory / "stderr.log"
    result = subprocess.run(args, cwd=cwd, env=env, stdout=stdout.open("wb"),
                            stderr=stderr.open("wb"), timeout=180, check=False)
    write_json(directory / "command.json", {"argv": list(map(str, args)),
                                             "exit_code": result.returncode})
    require(result.returncode == 0, f"capture failed; see {stderr}")


def element_bounds(element, name):
    """Read one finite Rune bounds rectangle for structural assertions."""
    bounds = element.get("inkBounds") or element.get("rect")
    require(isinstance(bounds, list) and len(bounds) == 4
            and all(isinstance(value, (int, float)) and not isinstance(value, bool)
                    and math.isfinite(float(value)) for value in bounds)
            and bounds[2] >= 0.0 and bounds[3] >= 0.0,
            f"invalid visible text bounds for {name}: {bounds}")
    return [float(value) for value in bounds]


def contains(outer, inner):
    return (inner[0] >= outer[0] - 0.01
            and inner[0] + inner[2] <= outer[0] + outer[2] + 0.01
            and inner[1] >= outer[1] - 0.01
            and inner[1] + inner[3] <= outer[1] + outer[3] + 0.01)


def overlaps(first, second):
    return (first[0] < second[0] + second[2] - 0.01
            and second[0] < first[0] + first[2] - 0.01
            and first[1] < second[1] + second[3] - 0.01
            and second[1] < first[1] + first[3] - 0.01)


def validate_row_text_geometry(elements, row):
    """Require visible text ink to stay within the fixed-height ArticleRow."""
    row_bounds = element_bounds(row, ROW_KEY)
    row_path = row.get("path", "") + "/"
    visible_text = [element for element in elements
                    if element.get("role") == "text"
                    and element.get("path", "").startswith(row_path)]
    require(visible_text, "ArticleRow has no visible text geometry")
    for element in visible_text:
        bounds = element_bounds(element, element.get("text", "ArticleRow text"))
        require(contains(row_bounds, bounds),
                f"visible ArticleRow text exceeds fixed row {row_bounds}: "
                f"{element.get('text', '')[:96]!r} bounds={bounds}")
    return {"visible_text_count": len(visible_text), "row": row_bounds}


def validate_detail_summary_geometry(tree, by_key, size):
    """Keep detail content and actions separate from summaries in the scroll rail."""
    required = ("workspace-content", "detail-inspector", "article-detail",
                "article-reading-toolbar", "inspector-summaries")
    for key in required:
        require(key in by_key, f"missing detail summary layout key {key}")

    workspace = by_key["workspace-content"]
    rail = by_key["detail-inspector"]
    article = by_key["article-detail"]
    actions = by_key["article-reading-toolbar"]
    summaries = by_key["inspector-summaries"]
    workspace_path = workspace.get("path", "") + "/"
    rail_path = rail.get("path", "") + "/"
    article_path = article.get("path", "") + "/"
    require(rail.get("path", "").startswith(workspace_path),
            "detail inspector is outside workspace content")
    require(article.get("path", "").startswith(rail_path),
            "article detail is outside the scroll inspector")
    require(actions.get("path", "").startswith(article_path),
            "reading actions are outside article detail")
    require(summaries.get("path", "").startswith(rail_path),
            "inspector summaries are outside the detail rail")

    scroll_container = workspace if size[0] < 1200 else rail
    require(scroll_container.get("clips") is True,
            "overflowing detail content has no vertically clipped scroll container")

    rail_bounds = element_bounds(rail, "detail inspector")
    action_bounds = element_bounds(actions, "article reading toolbar")
    summary_bounds = element_bounds(summaries, "inspector summaries")
    require(action_bounds[0] >= rail_bounds[0] - 0.01
            and action_bounds[0] + action_bounds[2] <= rail_bounds[0] + rail_bounds[2] + 0.01,
            f"reading actions exceed detail rail horizontally: {action_bounds}")
    require(summary_bounds[0] >= rail_bounds[0] - 0.01
            and summary_bounds[0] + summary_bounds[2] <= rail_bounds[0] + rail_bounds[2] + 0.01,
            f"inspector summaries exceed detail rail horizontally: {summary_bounds}")
    if size[0] < 1200:
        require(contains(rail_bounds, summary_bounds),
                f"compact inspector summaries exceed detail rail: "
                f"{rail_bounds} / {summary_bounds}")
    require(not overlaps(action_bounds, summary_bounds),
            f"reading actions overlap inspector summaries: {action_bounds} / {summary_bounds}")

    detail_title = [element for element in tree["elements"]
                    if element.get("role") == "text"
                    and element.get("path", "").startswith(article_path)
                    and TITLE_FRAGMENT in element.get("text", "")]
    require(len(detail_title) == 1, "expected one mixed-language article detail title")
    title_bounds = element_bounds(detail_title[0], "article detail title")
    require(title_bounds[0] >= rail_bounds[0] - 0.01
            and title_bounds[0] + title_bounds[2] <= rail_bounds[0] + rail_bounds[2] + 0.01,
            f"article title exceeds detail rail horizontally: {title_bounds}")
    require(not overlaps(title_bounds, summary_bounds),
            f"article title overlaps inspector summaries: {title_bounds} / {summary_bounds}")
    return {"scroll_container": "workspace-content" if size[0] < 1200 else "detail-inspector",
            "actions": action_bounds, "summaries": summary_bounds,
            "article_title": title_bounds}


def tree_checks(path, size):
    tree = json.loads(path.read_text(encoding="utf-8"))
    require(tree.get("viewport") == [float(size[0]), float(size[1])], "wrong viewport")
    require(tree.get("scale") == 1 and tree.get("warnings") == [], "tree warnings/scale")
    elements = tree.get("elements")
    require(isinstance(elements, list), "missing tree elements")
    by_key = {e.get("key"): e for e in elements if isinstance(e.get("key"), str)}
    for key in ("workspace-feed", "workspace-hero", "feed-items", "feed-rows",
                "detail-inspector", "article-detail", "article-reading-toolbar",
                "inspector-summaries", ROW_KEY, "detail-open"):
        require(key in by_key, f"missing key {key}")
        rect = by_key[key].get("rect")
        require(isinstance(rect, list) and len(rect) == 4 and rect[2] > 0 and rect[3] > 0,
                f"invalid geometry for {key}")
    row = by_key[ROW_KEY]
    label = row.get("label") or ""
    require(TITLE_FRAGMENT in label and SOURCE_FRAGMENT in label, "ArticleRow label lost text")
    require(row.get("role") == "article" and row.get("focusable") is True,
            "ArticleRow semantics missing")
    row_geometry = validate_row_text_geometry(elements, row)
    all_text = "\n".join(str(e.get("text", "")) + "\n" + str(e.get("label", ""))
                        for e in elements)
    require(TITLE_FRAGMENT in all_text and SOURCE_FRAGMENT in all_text,
            "tree did not retain mixed-language text")
    detail_geometry = validate_detail_summary_geometry(tree, by_key, size)
    feed = by_key["feed-items"]["rect"]
    detail = by_key["detail-inspector"]["rect"]
    if size[0] < 1200:
        require(feed[1] + feed[3] <= detail[1] + 0.01, "compact overlap")
    else:
        require(feed[0] + feed[2] <= detail[0] + 0.01, "wide overlap")
    for key in ("workspace-feed", "workspace-hero", "feed-items", "detail-inspector",
                ROW_KEY, "detail-open"):
        rect = by_key[key]["rect"]
        require(rect[0] + rect[2] <= size[0] + 0.01, f"horizontal overflow {key}")
    return {"row": row["rect"], "row_text": row_geometry,
            "detail": detail, "detail_summary": detail_geometry,
            "warnings": tree.get("warnings")}


def capture(root, binary, out, scratch, size, theme):
    label = f"mixed-language-{theme}-{size[0]}x{size[1]}"
    directory = out / label
    directory.mkdir()
    home = scratch / label
    args = [str(binary), "--scene", "mixed-language", "--size", f"{size[0]}x{size[1]}",
            "--scale", "1", "--at", "0.5", "--snap", str(directory / "actual.png"),
            "--tree", str(directory / "tree.json")]
    if theme == "light":
        script = directory / "theme.json"
        write_json(script, [{"t": 0.1, "type": "tap", "key": "theme-toggle"}])
        args += ["--script", str(script)]
    run_logged(SANDBOX + args, directory, cwd=home, env=profile(home))
    _, image = decode_png((directory / "actual.png").read_bytes(), size)
    geometry = tree_checks(directory / "tree.json", size)
    entry = {"id": label, "theme": theme, "logical_size": list(size),
             "image": image, "geometry": geometry, "status": "PASS"}
    write_json(directory / "metadata.json", entry)
    return entry


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--metadata", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[4]
    require(platform.system() == "Darwin" and Path(SANDBOX[0]).is_file(),
            "macOS sandbox-exec unavailable")
    require(not git(root, "status", "--porcelain", "--untracked-files=no"),
            "tracked worktree is dirty")
    metadata = json.loads(args.metadata.read_text(encoding="utf-8"))
    rune = [p for p in metadata.get("packages", []) if p.get("name") == "rune"]
    require(len(rune) == 1 and rune[0].get("source", "").endswith("#" + RUNE),
            "Rune identity mismatch")
    rustc = subprocess.check_output(["rustup", "run", TOOLCHAIN, "rustc", "-Vv"],
                                    cwd=root, text=True)
    require(TOOLCHAIN in rustc, "Rust toolchain mismatch")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    record = {"schema_version": 1, "status": "FAIL", "captures": [],
              "scope": "U3.3 mixed-language software headless evidence; not native acceptance",
              "provenance": {"app_commit": git(root, "rev-parse", "HEAD"),
                             "rune_commit": RUNE, "rustc": rustc,
                             "native": "NOT_RUN", "renderer": "Rune headless"}}
    try:
        with tempfile.TemporaryDirectory(prefix="siftivra-u3-mixed-") as temporary:
            for theme in ("dark", "light"):
                for size in SIZES:
                    record["captures"].append(
                        capture(root, args.binary.resolve(), out, Path(temporary), size, theme)
                    )
        require(len(record["captures"]) == 4, "incomplete mixed-language matrix")
        record["status"] = "PASS"
    except Exception as exc:
        record["reason"] = str(exc)
    record["artifact_sha256"] = {
        str(p.relative_to(out)): sha(p.read_bytes()) for p in sorted(out.rglob("*"))
        if p.is_file()
    }
    write_json(out / "manifest.json", record)
    write_json(out / "run-status.json", {"status": record["status"],
                                         "manifest_sha256": sha((out / "manifest.json").read_bytes())})
    print(json.dumps({"status": record["status"], "captures": len(record["captures"]),
                      "manifest_sha256": sha((out / "manifest.json").read_bytes())}))
    return 0 if record["status"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
