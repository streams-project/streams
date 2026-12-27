"""Emit the C++ TV shape inputs from the same brand file as the other surfaces."""

import json
import sys
from pathlib import Path

shape = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))["shape"]
print("#pragma once")
print("namespace streams::paint::shape {")
for role in ("button_radius", "card_radius", "card_radius_compact", "chip_radius",
             "field_radius", "panel_radius"):
    value = shape[role]
    if type(value) is not int or value < 0:
        raise ValueError(role)
    print(f"inline constexpr int {role} = {value};")
print("}")
