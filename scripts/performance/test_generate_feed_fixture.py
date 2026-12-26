"""Tests for the shared, offline S3 Feed snapshot generator."""

import json
import subprocess
import sys
import tempfile
import unittest
from collections import Counter
from datetime import datetime, timedelta
from pathlib import Path
from urllib.parse import urlsplit

from generate_feed_fixture import encode_fixture, generate_fixture


SCRIPT = Path(__file__).with_name("generate_feed_fixture.py")


class FeedFixtureTests(unittest.TestCase):
    def test_shapes_and_identity_for_both_sizes(self):
        for rows in (3000, 10000):
            with self.subTest(rows=rows):
                fixture = generate_fixture(rows)
                self.assertEqual(set(fixture), {"version", "generated_at", "sources", "articles"})
                self.assertEqual(fixture["version"], 1)
                self.assertEqual(fixture["generated_at"], "2026-12-20T12:00:00Z")
                sources = fixture["sources"]
                self.assertEqual(len(sources), 30)
                self.assertEqual(sources[0], {"id": "source-01", "name": "Synthetic source 01"})
                self.assertEqual(sources[-1], {"id": "source-30", "name": "Synthetic source 30"})
                self.assertTrue(all(set(source) == {"id", "name"} for source in sources))
                source_ids = {source["id"] for source in sources}
                self.assertEqual(len(source_ids), 30)
                articles = fixture["articles"]
                self.assertEqual(len(articles), rows)
                self.assertTrue(all(set(article) == {"id", "source_id", "title", "url", "published_at"} for article in articles))
                self.assertEqual(len({article["id"] for article in articles}), rows)
                self.assertEqual(len({article["url"] for article in articles}), rows)
                self.assertEqual({article["source_id"] for article in articles}, source_ids)
                counts = Counter(article["source_id"] for article in articles)
                self.assertLessEqual(max(counts.values()) - min(counts.values()), 1)
                for article in articles:
                    url = urlsplit(article["url"])
                    self.assertEqual((url.scheme, url.netloc), ("https", "example.test"))

    def test_order_timestamps_and_prefix_are_stable(self):
        small = generate_fixture(3000)
        large = generate_fixture(10000)
        self.assertEqual(small["sources"], large["sources"])
        self.assertEqual(small["articles"], large["articles"][:3000])
        first, second, last = large["articles"][0], large["articles"][1], large["articles"][-1]
        self.assertEqual(first["id"], "source-01-item-000001")
        self.assertEqual(first["title"], "Synthetic article 000001")
        self.assertEqual(first["url"], "https://example.test/articles/000001")
        self.assertEqual(second["source_id"], "source-02")
        self.assertEqual(large["articles"][30]["id"], "source-01-item-000002")
        start = datetime.fromisoformat(large["generated_at"])
        self.assertEqual(datetime.fromisoformat(first["published_at"]), start)
        self.assertEqual(datetime.fromisoformat(last["published_at"]), start - timedelta(seconds=9999))
        for index, article in enumerate(large["articles"]):
            self.assertEqual(article["source_id"], large["sources"][index % 30]["id"])
            self.assertEqual(datetime.fromisoformat(article["published_at"]), start - timedelta(seconds=index))

    def test_cli_is_byte_stable_and_does_not_overwrite(self):
        expected = encode_fixture(3000)
        self.assertTrue(expected.endswith(b"\n"))
        self.assertEqual(json.loads(expected)["version"], 1)
        command = [sys.executable, str(SCRIPT), "--rows", "3000"]
        self.assertEqual(subprocess.check_output(command), expected)
        self.assertEqual(subprocess.check_output(command), expected)
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "feed.json"
            subprocess.run([*command, "--output", str(output)], check=True)
            self.assertEqual(output.read_bytes(), expected)
            repeated = subprocess.run([*command, "--output", str(output)], capture_output=True)
            self.assertNotEqual(repeated.returncode, 0)
            self.assertEqual(output.read_bytes(), expected)

    def test_invalid_row_count_is_rejected(self):
        with self.assertRaises(ValueError):
            generate_fixture(900)
        result = subprocess.run([sys.executable, str(SCRIPT), "--rows", "900"], capture_output=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stdout, b"")


if __name__ == "__main__":
    unittest.main()
