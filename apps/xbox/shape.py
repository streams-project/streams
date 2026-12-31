"""Emit C++ TV shape, brand metadata, and brand mark vectors from brand.json."""

import json
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path


def parse_hex_argb(color: str, opacity: float = 1.0) -> int:
    s = color.strip()
    if not s.startswith("#"):
        return 0
    hex_str = s[1:]
    if len(hex_str) == 3:
        hex_str = "".join(c * 2 for c in hex_str)
    if len(hex_str) == 6:
        rgb = int(hex_str, 16)
        a = max(0, min(255, round(opacity * 255.0)))
        return (a << 24) | rgb
    if len(hex_str) == 8:
        a_base = int(hex_str[0:2], 16) / 255.0
        rgb = int(hex_str[2:8], 16)
        a = max(0, min(255, round(a_base * opacity * 255.0)))
        return (a << 24) | rgb
    return 0


def local_tag(tag: str) -> str:
    return tag.rsplit("}", 1)[-1]


def cpp_escape(text: str) -> str:
    return (
        text.replace("\\", "\\\\")
        .replace('"', '\\"')
        .replace("\n", "\\n")
        .replace("\r", "")
    )


def parse_mark_svg(svg_path: Path):
    root = ET.fromstring(svg_path.read_text(encoding="utf-8"))
    vb = root.attrib.get("viewBox", "0 0 1024 1024").split()
    vb_w = float(vb[2]) if len(vb) >= 4 else 1024.0
    vb_h = float(vb[3]) if len(vb) >= 4 else 1024.0

    gradients = {}
    clip_paths = {}

    for elem in root.iter():
        tag = local_tag(elem.tag)
        if tag == "linearGradient":
            gid = elem.attrib.get("id", "")
            x1 = float(elem.attrib.get("x1", "0"))
            y1 = float(elem.attrib.get("y1", "0"))
            x2 = float(elem.attrib.get("x2", str(vb_w)))
            y2 = float(elem.attrib.get("y2", str(vb_h)))
            stops = []
            for child in elem:
                if local_tag(child.tag) == "stop":
                    off_raw = child.attrib.get("offset", "0").strip()
                    off = float(off_raw[:-1]) / 100.0 if off_raw.endswith("%") else float(off_raw)
                    col = child.attrib.get("stop-color", "#FFFFFF")
                    op = float(child.attrib.get("stop-opacity", "1"))
                    stops.append((off, parse_hex_argb(col, op)))
            if gid and stops:
                gradients[gid] = (x1, y1, x2, y2, stops)
        elif tag == "clipPath":
            cid = elem.attrib.get("id", "")
            for child in elem:
                if local_tag(child.tag) == "path" and child.attrib.get("d"):
                    clip_paths[cid] = child.attrib["d"]
                    break

    layers = []

    def walk(node, inherited_opacity: float, clip_d: str, in_filter: bool):
        tag = local_tag(node.tag)
        if tag in ("defs", "linearGradient", "clipPath", "filter"):
            return
        op = inherited_opacity * float(node.attrib.get("opacity", "1"))
        has_filter = in_filter or bool(node.attrib.get("filter"))
        cur_clip = clip_d
        cp_attr = node.attrib.get("clip-path", "")
        m_cp = re.search(r"url\(#([^)]+)\)", cp_attr)
        if m_cp and m_cp.group(1) in clip_paths:
            cur_clip = clip_paths[m_cp.group(1)]

        if tag == "path" and not has_filter:
            d = node.attrib.get("d", "")
            fill = node.attrib.get("fill", "")
            if not d or fill == "none":
                return
            # When a full-canvas rectangle is clipped to a clipPath, paint the clipPath directly.
            use_d = cur_clip if (cur_clip and d.startswith("M0 0H")) else d
            m_url = re.search(r"url\(#([^)]+)\)", fill)
            if m_url and m_url.group(1) in gradients:
                x1, y1, x2, y2, stops = gradients[m_url.group(1)]
                scaled_stops = []
                for off, argb in stops:
                    a = ((argb >> 24) & 0xFF) / 255.0
                    a_out = max(0, min(255, round(a * op * 255.0)))
                    scaled_stops.append((off, (a_out << 24) | (argb & 0xFFFFFF)))
                layers.append((use_d, x1, y1, x2, y2, scaled_stops))
            elif fill.startswith("#"):
                argb = parse_hex_argb(fill, op)
                layers.append((use_d, 0.0, 0.0, vb_w, vb_h, [(0.0, argb), (1.0, argb)]))
            return

        for child in node:
            walk(child, op, cur_clip, has_filter)

    walk(root, 1.0, "", False)
    return vb_w, vb_h, layers


def main() -> None:
    brand_path = Path(sys.argv[1]).resolve()
    brand = json.loads(brand_path.read_text(encoding="utf-8"))
    shape = brand["shape"]

    print("#pragma once")
    print("#include <cstddef>")
    print("#include <cstdint>")
    print("#include <string_view>")
    print()
    print("namespace streams::paint::shape {")
    for role in ("button_radius", "card_radius", "card_radius_compact", "chip_radius",
                 "field_radius", "panel_radius"):
        value = shape[role]
        if type(value) is not int or value < 0:
            raise ValueError(role)
        print(f"inline constexpr int {role} = {value};")
    print("}")
    print()
    brand_name = brand.get("name", "")
    font_body = brand.get("fonts", {}).get("body", "Inter")
    print("namespace streams::paint::brand {")
    print(f'inline constexpr std::string_view name = "{cpp_escape(brand_name)}";')
    print(f'inline constexpr std::string_view font_body = "{cpp_escape(font_body)}";')
    print("}")
    print()

    assets_rel = brand.get("assets", "")
    mark_svg = brand_path.parent / assets_rel / "mark.svg" if assets_rel else None
    vb_w, vb_h, layers = (1024.0, 1024.0, [])
    if mark_svg and mark_svg.is_file():
        vb_w, vb_h, layers = parse_mark_svg(mark_svg)

    print("namespace streams::paint::brand_mark {")
    print("struct Stop { float offset; std::uint32_t color; };")
    print("struct Layer {")
    print("    const char *path;")
    print("    float x1, y1, x2, y2;")
    print("    const Stop *stops;")
    print("    std::size_t stop_count;")
    print("};")
    print(f"inline constexpr float viewbox_w = {vb_w:.2f}f;")
    print(f"inline constexpr float viewbox_h = {vb_h:.2f}f;")
    for idx, (_d, _x1, _y1, _x2, _y2, stops) in enumerate(layers):
        entries = ", ".join(f"{{{off:.4f}f, 0x{col:08X}u}}" for off, col in stops)
        print(f"inline constexpr Stop kStops_{idx}[] = {{{entries}}};")
    if layers:
        print("inline constexpr Layer kLayers[] = {")
        for idx, (d, x1, y1, x2, y2, stops) in enumerate(layers):
            print(
                f'    {{"{cpp_escape(d)}", {x1:.2f}f, {y1:.2f}f, {x2:.2f}f, {y2:.2f}f, '
                f"kStops_{idx}, {len(stops)}}},"
            )
        print("};")
        print(f"inline constexpr std::size_t kLayerCount = {len(layers)};")
    else:
        print("inline constexpr const Layer *kLayers = nullptr;")
        print("inline constexpr std::size_t kLayerCount = 0;")
    print("}")


if __name__ == "__main__":
    main()
