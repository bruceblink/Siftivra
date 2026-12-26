"""Collect U0.1 evidence from the pinned desktop binary on macOS; no golden."""
import argparse
import json
import os
import platform
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import tomllib

from validate import decode_png, pixel_diff, require, sha, tree_geometry

RUNE = "32ca207562f0f043d00773373f914f389ac7dc34"
TOOLCHAIN = "1.100.1"
SIZES = [(1920, 1080), (1280, 820), (960, 640), (720, 480)]
SANDBOX = ["/usr/bin/sandbox-exec", "-p", "(version 1)(allow default)(deny network*)"]
# Same isolated environment and sandbox used for the control and every capture.
PROBE = """import errno,socket,sys
try:
    with socket.socket() as s:
        s.settimeout(3)
        s.connect(('127.0.0.1', int(sys.argv[1])))
except OSError as exc:
    print(repr(exc))
    sys.exit(77 if exc.errno in (errno.EPERM, errno.EACCES) else 1)
sys.exit(0)
"""


def digest(path):
    return sha(path.read_bytes())


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2, sort_keys=True, allow_nan=False)+"\n",
                    encoding="utf-8")


def run_logged(args, directory, name, *, cwd, env=None, expected=0):
    with (directory / (name + ".stdout.log")).open("wb") as out, (
            directory / (name + ".stderr.log")).open("wb") as err:
        try:
            result = subprocess.run(args, cwd=cwd, env=env, stdout=out, stderr=err,
                                    timeout=180, check=False)
        except (OSError, subprocess.TimeoutExpired) as exc:
            write_json(directory / (name + ".command.json"),
                       {"argv": list(map(str, args)), "exit_code": None, "error": str(exc)})
            raise
    write_json(directory / (name + ".command.json"),
               {"argv": list(map(str, args)), "exit_code": result.returncode})
    require(result.returncode == expected,
            f"{name}: exit {result.returncode}, expected {expected}; see logs")


def environment(home):
    # Do not inherit credentials, proxies, SIFTIVRA_* or RUNE_*.
    return {"PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "HOME": str(home),
            "CFFIXED_USER_HOME": str(home), "TMPDIR": str(home / "tmp"),
            "TZ": "UTC", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8",
            "XDG_CONFIG_HOME": str(home / "config"), "XDG_DATA_HOME": str(home / "data"),
            "XDG_CACHE_HOME": str(home / "cache")}


def profile(home):
    home.mkdir()
    for name in ("tmp", "config", "data", "cache"):
        (home / name).mkdir()
    return environment(home)


def prove_offline(root, out, home):
    require(platform.system() == "Darwin" and Path(SANDBOX[0]).is_file(),
            "macOS sandbox-exec unavailable; refusing unsandboxed capture")
    env = profile(home)
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        listener.listen(2)
        args = [sys.executable, "-c", PROBE, str(listener.getsockname()[1])]
        run_logged(args, out, "network-positive", cwd=root, env=env)
        connection, _ = listener.accept()
        connection.close()
        run_logged(SANDBOX + args, out, "network-denied", cwd=root, env=env, expected=77)


def git(root, *args):
    return subprocess.check_output(["git", *args], cwd=root, text=True).strip()


def provenance(root, binary, metadata, out):
    require(not git(root, "status", "--porcelain", "--untracked-files=no"),
            "tracked worktree is dirty")
    result = {"app_commit": git(root, "rev-parse", "HEAD"),
              "rune_commit": RUNE, "toolchain": TOOLCHAIN,
              "platform": platform.platform(), "architecture": platform.machine(),
              "python_version": platform.python_version(),
              "binary_sha256": digest(binary), "renderer": "Rune headless (backend not asserted)",
              "scale": 1, "theme": "default dark; Settings and Account also captured in light mode",
              "fixture_clock": "static synthetic publication/observation timestamps",
              "process_wall_clock_frozen": False, "random_seed": None,
              "random_seed_reason": "no random fixture generator used",
              "storage": "SessionOnly; no SIFTIVRA_STORAGE_PATH, isolated empty HOME",
              "reviewer": None, "native": "NOT_RUN", "visual_review": "NOT_RUN",
              "golden": "NOT_APPLICABLE: U0 baseline only"}
    for rel in ("Cargo.lock", "apps/desktop/Cargo.lock", "rust-toolchain.toml",
                "apps/desktop/rust-toolchain.toml", "LICENSE", "docs/licensing.md"):
        file = root / rel
        require(file.is_file() and file.stat().st_size > 0, f"missing {rel}")
        result.setdefault("inputs_sha256", {})[rel] = digest(file)
        if rel.endswith("rust-toolchain.toml"):
            require(tomllib.loads(file.read_text())["toolchain"]["channel"] == TOOLCHAIN,
                    f"toolchain mismatch: {rel}")
    lock = tomllib.loads((root / "apps/desktop/Cargo.lock").read_text())
    rune = [p for p in lock["package"] if p["name"] == "rune"]
    require(len(rune) == 1 and rune[0].get("source", "").endswith("#" + RUNE),
            "desktop lock Rune identity mismatch")
    packages = json.loads(metadata.read_text())["packages"]
    rune_pkg = [p for p in packages if p["name"] == "rune"]
    require(len(rune_pkg) == 1 and rune_pkg[0].get("source", "").endswith("#" + RUNE),
            "resolved Rune identity mismatch")
    rune_root = Path(rune_pkg[0]["manifest_path"]).parent
    require(git(rune_root, "rev-parse", "HEAD") == RUNE, "Rune checkout mismatch")
    rune_root = Path(git(rune_root, "rev-parse", "--show-toplevel"))
    fonts = sorted(p for p in rune_root.rglob("*")
                   if p.is_file() and p.suffix.lower() in (".ttf", ".otf", ".ttc")
                   and ".git" not in p.relative_to(rune_root).parts)
    require(bool(fonts), "no upstream font assets found")
    result["rune_checkout_font_sha256"] = {
        str(p.relative_to(rune_root)): digest(p) for p in fonts}
    result["actual_fallback_font"] = "NOT_RUN: checkout assets are not proof of glyph selection"
    result["rune_license_sha256"] = {
        p.name: digest(p) for p in rune_root.glob("LICENSE*") if p.is_file()}
    require(bool(result["rune_license_sha256"]), "no Rune license file")
    for rel in ("apps/desktop/src/crawler_fixture.rs", "apps/desktop/src/history_state.rs",
                "apps/desktop/src/state.rs", "apps/desktop/src/ui_layout.rs",
                "apps/desktop/src/ui_geometry.rs", "apps/desktop/src/ui_components.rs",
                "apps/desktop/src/ui_detail_components.rs",
                "apps/desktop/src/ui_sidebar.rs",
                "apps/desktop/tests/visual/validate.py",
                "apps/desktop/tests/visual/capture.py"):
        result["inputs_sha256"][rel] = digest(root / rel)
    for command, name in ((["rustc", "-Vv"], "rustc"), (["cargo", "-V"], "cargo")):
        run_logged(command, out, name, cwd=root)
    require(TOOLCHAIN in (out / "rustc.stdout.log").read_text(), "rustc version mismatch")
    return result


def capture(root, binary, out, scratch, scene, size, attempt, theme="dark"):
    theme_label = f"-{theme}" if scene in ("settings", "account") else ""
    label = f"{scene}{theme_label}-{size[0]}x{size[1]}-r{attempt}"
    directory = out / label
    directory.mkdir()
    home = scratch / label
    env = profile(home)
    scene_name = {"history": "history-fixture", "settings": "settings", "account": "account"}.get(scene, "refreshed")
    args = [str(binary), "--scene", scene_name,
            "--size", f"{size[0]}x{size[1]}", "--scale", "1",
            "--at", "0.5", "--snap", str(directory / "actual.png"),
            "--tree", str(directory / "tree.json")]
    if scene == "selected":
        script = directory / "input.json"
        write_json(script, [{"t": 0.1, "type": "key", "name": "Down"}])
        args += ["--script", str(script)]
    if theme == "light":
        script = directory / "theme.json"
        write_json(script, [{"t": 0.1, "type": "tap", "key": "theme-toggle"}])
        args += ["--script", str(script)]
    run_logged(SANDBOX + args, directory, "capture", cwd=home, env=env)
    pixels, image = decode_png((directory / "actual.png").read_bytes(), size)
    tree = json.loads((directory / "tree.json").read_text())
    toggles = [element for element in tree["elements"] if element.get("key") == "theme-toggle"]
    next_theme = "dark" if theme == "light" else "light"
    require(len(toggles) == 1 and toggles[0].get("label") == f"Switch to {next_theme} theme",
            f"{label}: captured theme does not match {theme}")
    geometry = tree_geometry(tree, size, scene)
    entry = {"id": label, "scene": scene, "theme": theme, "logical_size": size, "attempt": attempt,
             "image": image, "geometry": geometry, "status": "PASS"}
    write_json(directory / "metadata.json", entry)
    print(f"{label}: PASS {image['pixel_sha256']} colors={image['visible_rgb_colors']}", flush=True)
    return entry, pixels


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--metadata", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[4]
    out = args.out.resolve()
    binary = args.binary.resolve()
    # Exclusive creation prevents accepting stale evidence from an earlier run.
    out.mkdir(parents=True, exist_ok=False)
    (out / "run-status.json").write_text('{"status":"FAIL","reason":"capture not completed"}\n')
    record = {"schema_version": 1, "status": "FAIL", "captures": [], "repeat_diffs": [],
              "scope": "headless baseline; not U0 phase approval"}
    try:
        record["provenance"] = provenance(root, binary, args.metadata.resolve(), out)
        with tempfile.TemporaryDirectory(prefix="siftivra-ui-") as temporary:
            scratch = Path(temporary)
            prove_offline(root, out, scratch / "network-control")
            record["offline_runtime_proven"] = True
            baseline = None
            baseline_geometry = None
            for scene in ("feed", "selected", "history"):
                for size in SIZES:
                    attempts = 5 if scene == "feed" and size == (1280, 820) else 1
                    for attempt in range(1, attempts + 1):
                        entry, pixels = capture(root, binary, out, scratch, scene, size, attempt)
                        record["captures"].append(entry)
                        if attempts == 5:
                            if baseline is None:
                                baseline, baseline_geometry = pixels, entry["geometry"]
                            else:
                                diff = pixel_diff(baseline, pixels)
                                diff["capture"] = entry["id"]
                                diff["geometry_equal"] = baseline_geometry == entry["geometry"]
                                record["repeat_diffs"].append(diff)
                                require(diff["geometry_equal"], "repeat geometry differs")
            for scene in ("settings", "account"):
                for theme in ("dark", "light"):
                    for size in SIZES:
                        entry, _ = capture(root, binary, out, scratch, scene, size, 1, theme)
                        record["captures"].append(entry)
            require(len(record["captures"]) == 32 and len(record["repeat_diffs"]) == 4,
                    "incomplete capture matrix")
            record["status"] = "PASS"
    except Exception as exc:
        record["reason"] = str(exc)
        print(f"U0.1 headless capture FAIL: {exc}", file=sys.stderr)
    finally:
        record["artifact_sha256"] = {
            str(p.relative_to(out)): digest(p) for p in sorted(out.rglob("*"))
            if p.is_file() and p.name not in ("manifest.json", "run-status.json")}
        write_json(out / "manifest.json", record)
        write_json(out / "run-status.json", {"status": record["status"],
                   "manifest_sha256": digest(out / "manifest.json")})
    print(json.dumps({"status": record["status"], "captures": len(record["captures"]),
                      "repeat_diffs": record["repeat_diffs"],
                      "manifest_sha256": digest(out / "manifest.json")}), flush=True)
    return 0 if record["status"] == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
