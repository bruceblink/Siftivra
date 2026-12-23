"""Regression tests for the dependency-free UI token audit."""

from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path


AUDIT = Path(__file__).with_name("audit_ui_tokens.py")


def run_audit(source_root: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(AUDIT), "--source-root", str(source_root)],
        capture_output=True,
        text=True,
        check=False,
    )


def test_repository_ui_token_audit_passes() -> None:
    root = Path(__file__).resolve().parents[2] / "src"
    result = run_audit(root)
    assert result.returncode == 0, result.stdout + result.stderr
    assert "UI token audit: PASS" in result.stdout


def test_direct_color_outside_registry_is_rejected() -> None:
    with tempfile.TemporaryDirectory(prefix="siftivra-token-audit-") as directory:
        source_root = Path(directory) / "src"
        source_root.mkdir()
        (source_root / "design_system.rs").write_text("let accent = oklcha(0.5, 0.1, 250.0, 1.0);\n", encoding="utf-8")
        (source_root / "ui.rs").write_text("let color = oklcha(0.5, 0.1, 250.0, 1.0);\n", encoding="utf-8")

        result = run_audit(source_root)

    assert result.returncode == 1
    assert "ui.rs:1: direct oklcha color" in result.stdout


if __name__ == "__main__":
    test_repository_ui_token_audit_passes()
    test_direct_color_outside_registry_is_rejected()
    print("UI token audit regression: PASS (clean and negative samples)")
