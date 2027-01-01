#!/usr/bin/env python3
"""Fail fast if the brief is missing fields that change the visual result.

Reads the filled-in assets/design-brief-template.md. A field counts only when it
has a real value, not when the template placeholder is still there.
"""
import re
import sys

REQUIRED = ["garment", "colorway", "fabric", "placement", "mockup_types"]


def read(text: str) -> dict:
    fields = {}
    for name, value in re.findall(r"^\s*-?\s*([A-Za-z_ ]+?)\s*:[ \t]*(.*)$", text, re.M):
        fields[name.strip().lower().replace(" ", "_")] = value.strip()
    return fields


def main(path: str) -> int:
    with open(path, encoding="utf-8") as file:
        fields = read(file.read())
    missing = [f for f in REQUIRED if not fields.get(f) or fields[f].startswith("{")]
    if missing:
        print("Missing brief fields:", ", ".join(missing))
        return 1
    if not re.search(r"#[0-9a-fA-F]{6}\b", fields["colorway"]):
        print("Colorway needs a HEX code like #1a1a1a")
        return 1
    print("Brief OK")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
