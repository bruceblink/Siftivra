"""Audit desktop UI source for direct colors outside the token registry.

The product color registry is ``src/design_system.rs``. View and adapter
modules must consume ``ThemeTokens`` instead of constructing Rune colors.
This check is intentionally dependency-free so it can run before Cargo.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path


ALLOWED_REGISTRY = Path("design_system.rs")
PATTERNS = (
    (re.compile(r"\boklcha\s*\("), "direct oklcha color"),
    (re.compile(r"\b(?:Color|tok::theme)\s*(?:::|\()"), "direct Rune color"),
    (re.compile(r"(?<![\w])#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})(?![\w])"), "hex color"),
    (re.compile(r"\brgba?\s*\("), "direct RGB color"),
)


def audit(source_root: Path) -> list[str]:
    violations: list[str] = []
    for path in sorted(source_root.rglob("*.rs")):
        relative = path.relative_to(source_root)
        if relative == ALLOWED_REGISTRY:
            continue
        for line_number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            for pattern, description in PATTERNS:
                if pattern.search(line):
                    violations.append(f"{relative}:{line_number}: {description}: {line.strip()}")
    return violations


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--source-root",
        type=Path,
        default=Path(__file__).resolve().parents[2] / "src",
        help="Rust source root to audit (default: apps/desktop/src)",
    )
    args = parser.parse_args()
    source_root = args.source_root.resolve()
    if not source_root.is_dir():
        print(f"UI token audit: source root does not exist: {source_root}", file=sys.stderr)
        return 2

    violations = audit(source_root)
    if violations:
        print("UI token audit: FAIL")
        print("\n".join(violations))
        return 1
    files = sum(1 for path in source_root.rglob("*.rs") if path.relative_to(source_root) != ALLOWED_REGISTRY)
    print(f"UI token audit: PASS ({files} non-registry Rust files scanned)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
