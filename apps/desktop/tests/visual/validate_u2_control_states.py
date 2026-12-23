"""Validate the offline UI-012 control-state tree produced by Rune."""

import argparse
import json
from pathlib import Path


def require(condition, message):
    if not condition:
        raise AssertionError(message)


def by_key(tree):
    elements = tree.get("elements")
    require(isinstance(elements, list), "missing element tree")
    result = {element.get("key"): element for element in elements if element.get("key")}
    require(len(result) == len([element for element in elements if element.get("key")]),
            "duplicate element keys")
    return result


def check_button(elements, key, *, label, focusable, disabled, selected=None):
    element = elements.get(key)
    require(element is not None, f"missing {key}")
    require(element.get("role") == "button", f"{key}: wrong role")
    require(element.get("label") == label, f"{key}: wrong accessible label")
    require(element.get("focusable") is focusable, f"{key}: wrong focusable state")
    if disabled:
        require(element.get("disabled") is True, f"{key}: wrong disabled state")
    else:
        require(element.get("disabled") is not True, f"{key}: wrong disabled state")
    if selected is not None:
        require(element.get("itemSelected") is selected, f"{key}: wrong selected state")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("tree", type=Path)
    args = parser.parse_args()
    tree = json.loads(args.tree.read_text(encoding="utf-8"))
    require(tree.get("warnings") == [], "Rune tree has warnings")
    elements = by_key(tree)

    check_button(
        elements,
        "gallery-button-default",
        label="Default button",
        focusable=True,
        disabled=False,
    )
    check_button(
        elements,
        "gallery-button-selected",
        label="Selected button",
        focusable=True,
        disabled=False,
        selected=True,
    )
    check_button(
        elements,
        "gallery-button-pressed",
        label="Pressed button",
        focusable=True,
        disabled=False,
    )
    check_button(
        elements,
        "gallery-button-disabled",
        label="Disabled button",
        focusable=False,
        disabled=True,
    )
    check_button(
        elements,
        "gallery-button-loading",
        label="Refresh articles · Loading",
        focusable=False,
        disabled=True,
    )
    check_button(
        elements,
        "gallery-icon-save",
        label="Save article",
        focusable=True,
        disabled=False,
    )
    check_button(
        elements,
        "gallery-icon-read",
        label="Mark article read",
        focusable=True,
        disabled=False,
        selected=True,
    )
    check_button(
        elements,
        "gallery-icon-hidden",
        label="Hide article",
        focusable=False,
        disabled=True,
    )

    text_input = elements.get("gallery-text-input")
    require(text_input and text_input.get("role") == "textbox", "text input role")
    require(text_input.get("focusable") is True, "text input focusability")

    for key in (
        "gallery-status-info",
        "gallery-status-error",
        "gallery-status-success",
        "gallery-status-warning",
        "gallery-status-offline",
    ):
        require(elements.get(key, {}).get("role") == "status", f"{key}: wrong status role")

    print("UI-012 control-state tree: PASS")


if __name__ == "__main__":
    main()
