"""The clean picture, the lettering and its place that were chosen for a title's wide card.

The choosing is done elsewhere, once per title. This step reads the answers from `card_art.jsonl` in
the work folder and keeps the ones that make sense. Without the file no title has a choice, and an
app writes the title's name instead.

A line is `{"kind": "tv", "id": 7, "picture": "/a.jpg", "logo": "/b.png", "at": [44, 60, 300, 200],
"white": true}`. `at` is where the whole logo file stands: left, top, width and height in thousandths
of the picture, from its left and top edge. `white` is left out unless the logo is drawn as one
shape in the colour of text.
"""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any

CARD_ART_FILE = "card_art.jsonl"
WHOLE = 1000
# An approved bitmap can have transparent padding outside the crop.
PADDED_EDGE = 1050
PICTURE = re.compile(r"/[A-Za-z0-9_-]+\.(?:jpg|png|webp)")
# a drawing (.svg) is not a picture every app can show
LOGO = re.compile(r"/[A-Za-z0-9_-]+\.(?:png|webp)")


def _is_whole(value: Any) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


def card_art(choice: dict[str, Any]) -> str | None:
    """The `card_art` cell of one choice, or None when a part is missing or cannot be right."""
    picture, logo, at = choice.get("picture"), choice.get("logo"), choice.get("at")
    white = choice.get("white", False)
    if not (isinstance(picture, str) and PICTURE.fullmatch(picture)):
        return None
    if not (isinstance(logo, str) and LOGO.fullmatch(logo)):
        return None
    if not (isinstance(at, list) and len(at) == 4 and all(_is_whole(n) for n in at)):
        return None
    if not isinstance(white, bool):
        return None
    left, top, wide, high = at
    if (
        not 0 <= left < WHOLE
        or not 0 <= top < WHOLE
        or min(wide, high) < 1
        or left + wide > PADDED_EDGE
        or top + high > PADDED_EDGE
    ):
        return None
    cell: dict[str, Any] = {"picture": picture, "logo": logo, "at": at}
    if white:
        cell["white"] = True
    return json.dumps(cell, separators=(",", ":"))


def read_card_art(path: Path) -> tuple[dict[tuple[str, int], str], int]:
    """The cells by kind and id, and how many lines were left out."""
    held: dict[tuple[str, int], str] = {}
    refused = 0
    if not path.exists():
        return held, refused
    with path.open(encoding="utf-8") as lines:
        for line in filter(str.strip, lines):
            try:
                choice = json.loads(line)
            except ValueError:
                choice = None
            cell = card_art(choice) if isinstance(choice, dict) else None
            if (
                cell is None
                or choice.get("kind") not in ("movie", "tv")
                or not _is_whole(choice.get("id"))
                or not 0 < choice["id"] < 2**31
                or (choice["kind"], choice["id"]) in held
            ):
                refused += 1
                continue
            held[choice["kind"], choice["id"]] = cell
    return held, refused
