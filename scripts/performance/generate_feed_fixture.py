#!/usr/bin/env python3
"""Generate a deterministic, synthetic loaded Feed snapshot for S3 probes.

The snapshot is shared test input. It is not a LatestNews API response and
must not be used as a single latest-feed response.
"""

import argparse
import json
import sys
from datetime import datetime, timedelta, timezone
from pathlib import Path


SOURCE_COUNT = 30
ROW_COUNTS = (3000, 10000)
GENERATED_AT = datetime(2026, 12, 20, 12, 0, 0, tzinfo=timezone.utc)


def timestamp(value: datetime) -> str:
    """Return a fixed UTC RFC3339 timestamp with second precision."""
    return value.isoformat(timespec="seconds").replace("+00:00", "Z")


def generate_fixture(rows: int) -> dict:
    """Build the agreed snapshot in newest-first, round-robin source order."""
    if rows not in ROW_COUNTS:
        raise ValueError(f"rows must be one of {ROW_COUNTS}")
    sources = [
        {"id": f"source-{index:02d}", "name": f"Synthetic source {index:02d}"}
        for index in range(1, SOURCE_COUNT + 1)
    ]
    articles = []
    for index in range(rows):
        source = sources[index % SOURCE_COUNT]
        source_number = index // SOURCE_COUNT + 1
        number = index + 1
        articles.append(
            {
                "id": f"{source['id']}-item-{source_number:06d}",
                "source_id": source["id"],
                "title": f"Synthetic article {number:06d}",
                "url": f"https://example.test/articles/{number:06d}",
                "published_at": timestamp(GENERATED_AT - timedelta(seconds=index)),
            }
        )
    return {
        "version": 1,
        "generated_at": timestamp(GENERATED_AT),
        "sources": sources,
        "articles": articles,
    }


def encode_fixture(rows: int) -> bytes:
    """Encode as UTF-8 JSON with stable separators and one trailing LF."""
    return (json.dumps(generate_fixture(rows), ensure_ascii=False, separators=(",", ":")) + "\n").encode("utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rows", type=int, choices=ROW_COUNTS, default=3000)
    parser.add_argument("--output", type=Path, help="Create a new file instead of writing to stdout")
    args = parser.parse_args()
    data = encode_fixture(args.rows)
    try:
        if args.output is None:
            sys.stdout.buffer.write(data)
        else:
            with args.output.open("xb") as output:
                output.write(data)
    except OSError as error:
        parser.exit(1, f"{parser.prog}: {error}\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
