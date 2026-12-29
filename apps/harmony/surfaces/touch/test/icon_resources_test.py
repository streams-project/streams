#!/usr/bin/env python3
"""Every declared app media icon must resolve in the Harmony module as a filled-path SVG."""

import re
from pathlib import Path

touch = Path(__file__).resolve().parents[1]
media = touch.parent.parent / "app" / "entry" / "src" / "main" / "resources" / "base" / "media"
icons = set(re.findall(r"\$r\('app\.media\.(icon_\w+)'\)", (touch / "Icons.ets").read_text()))
assert icons, "No touch icon references found"
packaged = {asset.stem for asset in media.iterdir() if asset.is_file()}
missing = icons - packaged
assert not missing, f"Missing Harmony media resources: {', '.join(sorted(missing))}"

# ArkUI Image.fillColor() overrides fill="none" on stroked SVGs with a solid fill blob.
# Every packaged touch icon must therefore use pure filled outline geometry with no stroke=.
stroked = []
for icon in sorted(icons):
    svg = (media / f"{icon}.svg").read_text(encoding="utf-8")
    if 'stroke=' in svg or 'fill="none"' in svg or 'fill="#FFFFFF"' not in svg:
        stroked.append(icon)
assert not stroked, f"Touch icons must be pure filled #FFFFFF paths (ArkUI fillColor breaks stroked SVGs): {', '.join(stroked)}"
print(f"Harmony has valid filled-path packaged resources for all {len(icons)} touch icons")
