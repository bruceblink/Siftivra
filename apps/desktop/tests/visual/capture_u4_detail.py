"""Capture the U4.1 ArticleDetail and ReadingToolbar software matrix."""

import argparse
import json
import platform
import subprocess
import tempfile
from pathlib import Path

from validate import decode_png, require, sha

RUNE = "32ca207562f0f043d00773373f914f389ac7dc34"
TOOLCHAIN = "1.101.0"
SIZES = ((1920, 1080), (960, 640))
SANDBOX = ["/usr/bin/sandbox-exec", "-p", "(version 1)(allow default)(deny network*)"]


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2, sort_keys=True) + "\n", encoding="utf-8")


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
    result = subprocess.run(
        args,
        cwd=cwd,
        env=env,
        stdout=stdout.open("wb"),
        stderr=stderr.open("wb"),
        timeout=180,
        check=False,
    )
    write_json(directory / "command.json", {"argv": list(map(str, args)), "exit_code": result.returncode})
    require(result.returncode == 0, f"capture failed; see {stderr}")


def rect(element, key):
    value = element.get("rect")
    require(
        isinstance(value, list)
        and len(value) == 4
        and all(isinstance(number, (int, float)) for number in value)
        and value[2] > 0
        and value[3] > 0,
        f"invalid geometry for {key}",
    )
    return value


def require_control(by_key, key, role, label):
    element = by_key.get(key)
    require(element is not None, f"missing {key}")
    require(element.get("role") == role, f"wrong role for {key}")
    require(element.get("focusable") is True, f"{key} is not focusable")
    require(label in (element.get("label") or ""), f"missing label for {key}")
    rect(element, key)


def check_tree(path, size):
    tree = json.loads(path.read_text(encoding="utf-8"))
    require(tree.get("viewport") == [float(size[0]), float(size[1])], "wrong viewport")
    require(tree.get("scale") == 1 and tree.get("warnings") == [], "tree warnings/scale")
    elements = tree.get("elements")
    require(isinstance(elements, list), "missing tree elements")
    by_key = {e.get("key"): e for e in elements if isinstance(e.get("key"), str)}
    for key in (
        "workspace-feed",
        "feed-items",
        "feed-rows",
        "item-1",
        "detail-inspector",
        "article-detail",
        "article-reading-toolbar",
        "detail-reading-save",
        "detail-reading-read",
        "detail-reading-hide",
        "detail-open",
    ):
        require(key in by_key, f"missing key {key}")
        rect(by_key[key], key)
    row = by_key["item-1"]
    require(row.get("itemSelected") is True, "selected article row missing")
    require("Selected article" in (row.get("label") or ""), "selected row label missing")
    toolbar = by_key["article-reading-toolbar"]
    require(toolbar.get("role") == "toolbar", "reading toolbar role missing")
    require(toolbar.get("focusable") is False, "toolbar must not be focusable")
    require(toolbar.get("label") == "Reading actions", "reading toolbar label missing")
    require_control(by_key, "detail-reading-save", "button", "Save article")
    require_control(by_key, "detail-reading-read", "button", "Mark read")
    require_control(by_key, "detail-reading-hide", "button", "Hide article")
    require_control(by_key, "detail-open", "link", "Open selected article")
    feed = rect(by_key["feed-items"], "feed-items")
    detail = rect(by_key["detail-inspector"], "detail-inspector")
    if size[0] < 1200:
        require(feed[1] + feed[3] <= detail[1] + 0.01, "compact feed/detail overlap")
    else:
        require(feed[0] + feed[2] <= detail[0] + 0.01, "wide feed/detail overlap")
    return {"feed": feed, "detail": detail, "warnings": tree.get("warnings")}


def capture(root, binary, out, scratch, size, theme):
    label = f"detail-{theme}-{size[0]}x{size[1]}"
    directory = out / label
    directory.mkdir()
    home = scratch / label
    env = profile(home)
    script = directory / "input.json"
    events = [{"t": 0.1, "type": "key", "name": "Down"}]
    if theme == "light":
        events.append({"t": 0.2, "type": "tap", "key": "theme-toggle"})
    write_json(script, events)
    args = [
        str(binary),
        "--scene",
        "refreshed",
        "--size",
        f"{size[0]}x{size[1]}",
        "--scale",
        "1",
        "--at",
        "0.5",
        "--snap",
        str(directory / "actual.png"),
        "--tree",
        str(directory / "tree.json"),
        "--script",
        str(script),
    ]
    run_logged(SANDBOX + args, directory, cwd=home, env=env)
    _, image = decode_png((directory / "actual.png").read_bytes(), size)
    geometry = check_tree(directory / "tree.json", size)
    entry = {"id": label, "theme": theme, "logical_size": list(size), "image": image, "geometry": geometry, "status": "PASS"}
    write_json(directory / "metadata.json", entry)
    return entry


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--metadata", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[4]
    require(platform.system() == "Darwin" and Path(SANDBOX[0]).is_file(), "sandbox-exec unavailable")
    require(not git(root, "status", "--porcelain", "--untracked-files=no"), "tracked worktree is dirty")
    metadata = json.loads(args.metadata.read_text(encoding="utf-8"))
    rune = [package for package in metadata.get("packages", []) if package.get("name") == "rune"]
    require(len(rune) == 1 and rune[0].get("source", "").endswith("#" + RUNE), "Rune identity mismatch")
    rustc = subprocess.check_output(["rustup", "run", TOOLCHAIN, "rustc", "-Vv"], cwd=root, text=True)
    require(TOOLCHAIN in rustc, "Rust toolchain mismatch")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    record = {"schema_version": 1, "status": "FAIL", "captures": [], "scope": "U4.1 ArticleDetail/ReadingToolbar software evidence; not native acceptance", "provenance": {"app_commit": git(root, "rev-parse", "HEAD"), "rune_commit": RUNE, "rustc": rustc, "native": "NOT_RUN", "renderer": "Rune headless"}}
    try:
        with tempfile.TemporaryDirectory(prefix="siftivra-u4-detail-") as temporary:
            for theme in ("dark", "light"):
                for size in SIZES:
                    record["captures"].append(capture(root, args.binary.resolve(), out, Path(temporary), size, theme))
        require(len(record["captures"]) == 4, "incomplete detail matrix")
        record["status"] = "PASS"
    except Exception as exc:
        record["reason"] = str(exc)
    record["artifact_sha256"] = {str(path.relative_to(out)): sha(path.read_bytes()) for path in sorted(out.rglob("*")) if path.is_file()}
    write_json(out / "manifest.json", record)
    write_json(out / "run-status.json", {"status": record["status"], "manifest_sha256": sha((out / "manifest.json").read_bytes())})
    print(json.dumps({"status": record["status"], "captures": len(record["captures"]), "manifest_sha256": sha((out / "manifest.json").read_bytes())}))
    return 0 if record["status"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
