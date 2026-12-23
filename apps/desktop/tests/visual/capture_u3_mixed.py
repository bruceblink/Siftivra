"""Capture the bounded mixed-language UI scene without native-window claims."""

import argparse
import json
import platform
import subprocess
import tempfile
from pathlib import Path

from validate import decode_png, require, sha

RUNE = "32ca207562f0f043d00773373f914f389ac7dc34"
TOOLCHAIN = "1.100.1"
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


def tree_checks(path, size):
    tree = json.loads(path.read_text(encoding="utf-8"))
    require(tree.get("viewport") == [float(size[0]), float(size[1])], "wrong viewport")
    require(tree.get("scale") == 1 and tree.get("warnings") == [], "tree warnings/scale")
    elements = tree.get("elements")
    require(isinstance(elements, list), "missing tree elements")
    by_key = {e.get("key"): e for e in elements if isinstance(e.get("key"), str)}
    for key in ("workspace-feed", "workspace-hero", "feed-items", "feed-rows",
                "detail-inspector", "article-detail", ROW_KEY, "detail-open"):
        require(key in by_key, f"missing key {key}")
        rect = by_key[key].get("rect")
        require(isinstance(rect, list) and len(rect) == 4 and rect[2] > 0 and rect[3] > 0,
                f"invalid geometry for {key}")
    row = by_key[ROW_KEY]
    label = row.get("label") or ""
    require(TITLE_FRAGMENT in label and SOURCE_FRAGMENT in label, "ArticleRow label lost text")
    require(row.get("role") == "article" and row.get("focusable") is True,
            "ArticleRow semantics missing")
    all_text = "\n".join(str(e.get("text", "")) + "\n" + str(e.get("label", ""))
                        for e in elements)
    require(TITLE_FRAGMENT in all_text and SOURCE_FRAGMENT in all_text,
            "tree did not retain mixed-language text")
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
    return {"row": row["rect"], "detail": detail, "warnings": tree.get("warnings")}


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
    rustc = subprocess.check_output(["rustup", "run", "stable", "rustc", "-Vv"],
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
