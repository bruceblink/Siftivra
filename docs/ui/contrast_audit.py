#!/usr/bin/env python3
"""Audit the approved prototype token pairs with WCAG relative luminance."""

from __future__ import annotations

import json
import sys


TOKENS = {
    "dark": {
        "surface.default": "#1B1D20",
        "content.primary": "#F1F2F4",
        "content.secondary": "#A0A4AA",
        "content.quiet": "#82878F",
        "accent.primary": "#2E6FBE",
        "accent.on": "#FFFFFF",
        "accent.text": "#D8E8FF",
        "status.danger": "#FFAAA8",
        "status.dangerSurface": "#422326",
        "status.success": "#60D394",
    },
    "light": {
        "surface.default": "#FFFFFF",
        "content.primary": "#1B1D20",
        "content.secondary": "#60666E",
        "content.quiet": "#6C727A",
        "accent.primary": "#2E6FBE",
        "accent.on": "#FFFFFF",
        "accent.text": "#214B83",
        "status.danger": "#A52F31",
        "status.dangerSurface": "#FFE5E4",
        "status.success": "#1B6F40",
    },
}

PAIRS = (
    ("content.primary", "surface.default", "body text", 4.5),
    ("content.secondary", "surface.default", "secondary text", 4.5),
    ("content.quiet", "surface.default", "quiet text", 4.5),
    ("accent.on", "accent.primary", "accent control text", 4.5),
    ("accent.text", "surface.default", "accent text", 4.5),
    ("status.danger", "status.dangerSurface", "danger text", 4.5),
    ("status.success", "surface.default", "success text", 4.5),
)


def luminance(value: str) -> float:
    channels = [int(value[index : index + 2], 16) / 255 for index in (1, 3, 5)]
    linear = [
        channel / 12.92
        if channel <= 0.04045
        else ((channel + 0.055) / 1.055) ** 2.4
        for channel in channels
    ]
    return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]


def contrast(first: str, second: str) -> float:
    left, right = luminance(first), luminance(second)
    return (max(left, right) + 0.05) / (min(left, right) + 0.05)


def main() -> int:
    results = []
    for theme, tokens in TOKENS.items():
        for foreground, background, label, threshold in PAIRS:
            value = contrast(tokens[foreground], tokens[background])
            results.append(
                {
                    "theme": theme,
                    "pair": f"{foreground}/{background}",
                    "label": label,
                    "ratio": round(value, 3),
                    "threshold": threshold,
                    "status": "PASS" if value >= threshold else "FAIL",
                }
            )
    print(json.dumps(results, indent=2, sort_keys=True))
    return 0 if all(result["status"] == "PASS" for result in results) else 1


if __name__ == "__main__":
    sys.exit(main())
