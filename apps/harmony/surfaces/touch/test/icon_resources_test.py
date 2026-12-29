#!/usr/bin/env python3
"""Every declared app media icon must resolve in the Harmony module and keep stroke geometry."""

import json
import re
from pathlib import Path

touch = Path(__file__).resolve().parents[1]
root = Path(__file__).resolve().parents[5]
media = touch.parent.parent / "app" / "entry" / "src" / "main" / "resources" / "base" / "media"
icons = set(re.findall(r"\$r\('app\.media\.(icon_\w+)'\)", (touch / "Icons.ets").read_text()))
assert icons, "No touch icon references found"
packaged = {asset.stem for asset in media.iterdir() if asset.is_file()}
missing = icons - packaged
assert not missing, f"Missing Harmony media resources: {', '.join(sorted(missing))}"

source_icons = json.loads((root / "platform/icons/icons.json").read_text(encoding="utf-8"))
broken_strokes = []
for icon in sorted(icons):
    key = icon[len("icon_"):].replace("_", "-")
    src = source_icons.get(key) or source_icons.get(icon[len("icon_"):])
    if not src or 'fill="none"' not in src.get("body", ""):
        continue
    svg = (media / f"{icon}.svg").read_text(encoding="utf-8")
    if 'fill="none"' not in svg or "stroke=" not in svg or "<g " in svg:
        broken_strokes.append(icon)
assert not broken_strokes, f"Stroked icons lost stroke attributes: {', '.join(broken_strokes)}"
print(f"Harmony has valid packaged resources for all {len(icons)} touch icons")
