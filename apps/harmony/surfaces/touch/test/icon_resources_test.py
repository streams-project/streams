#!/usr/bin/env python3
"""Every declared app media icon must resolve in the Harmony module."""

import re
from pathlib import Path

touch = Path(__file__).resolve().parents[1]
media = touch.parent.parent / "app" / "entry" / "src" / "main" / "resources" / "base" / "media"
icons = set(re.findall(r"\$r\('app\.media\.(icon_\w+)'\)", (touch / "Icons.ets").read_text()))
assert icons, "No touch icon references found"
packaged = {asset.stem for asset in media.iterdir() if asset.is_file()}
missing = icons - packaged
assert not missing, f"Missing Harmony media resources: {', '.join(sorted(missing))}"
print(f"Harmony has packaged resources for all {len(icons)} touch icons")
