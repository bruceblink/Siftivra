"""Check that visual evidence uses the repository's pinned Rust toolchain."""

from pathlib import Path
import tomllib
import unittest


class ToolchainTests(unittest.TestCase):
    def test_desktop_and_visual_pins_match_root(self):
        visual = Path(__file__).resolve().parent
        root = visual.parents[3]

        def channel(path):
            return tomllib.loads(path.read_text(encoding="utf-8"))["toolchain"]["channel"]

        expected = channel(root / "rust-toolchain.toml")
        self.assertEqual(channel(root / "apps/desktop/rust-toolchain.toml"), expected)
        for name in ("capture.py", "capture_u3.py", "capture_u3_mixed.py", "capture_u4_detail.py"):
            with self.subTest(script=name):
                lines = (visual / name).read_text(encoding="utf-8").splitlines()
                self.assertIn(f'TOOLCHAIN = "{expected}"', lines)
