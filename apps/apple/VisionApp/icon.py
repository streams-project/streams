#!/usr/bin/env python3
"""Draws the three layers of the app's icon from the brand's mark: python3 icon.py (needs rsvg-convert).

The system cuts the circle, lights the layers and parts them when the icon is looked at, so each is
a plain 1024 square: the ground, the ribbon, and the arrow in front of it.
"""
import json
import subprocess
import xml.etree.ElementTree as ET
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SVG = "http://www.w3.org/2000/svg"
ET.register_namespace("", SVG)
BRAND = json.loads((ROOT / "brand.json").read_text())
STACK = HERE / "Assets.xcassets" / "AppIcon.solidimagestack"
INFO = {"info": {"author": "xcode", "version": 1}}
# The mark's share of the square, small enough to clear the circle, and its own middle.
SHARE, MIDDLE = 0.74, (445, 512)


def drawing(keep):
    root = ET.parse(ROOT / BRAND["assets"] / "mark.svg").getroot()
    mark = root.find(f"{{{SVG}}}g")
    for index, part in enumerate(list(mark)):
        if index not in keep:
            mark.remove(part)
    mark.set("transform", f"translate(512 512) scale({SHARE}) translate({-MIDDLE[0]} {-MIDDLE[1]})")
    return ET.tostring(root)


def write(path, body):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(body, indent=2) + "\n")


ground = f'<svg xmlns="{SVG}" viewBox="0 0 1024 1024"><path d="M0 0h1024v1024H0z" fill="{BRAND["colors"]["background"]}"/></svg>'.encode()
layers = {"Front": drawing({1, 2, 3}), "Middle": drawing({0}), "Back": ground}
write(HERE / "Assets.xcassets" / "Contents.json", INFO)
write(STACK / "Contents.json", {**INFO, "layers": [{"filename": f"{name}.solidimagestacklayer"} for name in layers]})
for name, svg in layers.items():
    layer = STACK / f"{name}.solidimagestacklayer"
    write(layer / "Contents.json", INFO)
    picture = layer / "Content.imageset"
    write(picture / "Contents.json", {**INFO, "images": [{"filename": f"{name}.png", "idiom": "vision", "scale": "2x"}]})
    subprocess.run(["rsvg-convert", "-w", "1024", "-h", "1024", "-o", str(picture / f"{name}.png")], input=svg, check=True)
