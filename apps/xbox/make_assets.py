"""Generate UWP / Xbox package logos and splash screens from brand.json (zero downloads).

Asset sizes follow Microsoft's UWP / Xbox packaging documentation:
  - App icon construction:
    https://learn.microsoft.com/en-us/windows/apps/design/style/iconography/app-icon-construction
  - Splash screens:
    https://learn.microsoft.com/en-us/windows/uwp/launch-resume/add-a-splash-screen

Uses `rsvg-convert` when present on PATH for full SVG gradient + blur fidelity, with a pure
Python/Pillow fallback (parsing `mark.svg` via `shape.parse_mark_svg`) when running on a host
without librsvg.
"""

import io
import json
import math
import re
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

from PIL import Image, ImageDraw

import shape

# (filename, width, height, kind, opaque_bg)
# kind: "mark" (square icons) or "lockup" (wide tile & splash)
ASSET_SPECS = [
    # StoreLogo (50x50 base)
    ("StoreLogo.scale-100.png", 50, 50, "mark", False),
    ("StoreLogo.scale-125.png", 63, 63, "mark", False),
    ("StoreLogo.scale-150.png", 75, 75, "mark", False),
    ("StoreLogo.scale-200.png", 100, 100, "mark", False),
    ("StoreLogo.scale-400.png", 200, 200, "mark", False),
    # Square44x44Logo (44x44 base)
    ("Square44x44Logo.scale-100.png", 44, 44, "mark", False),
    ("Square44x44Logo.scale-125.png", 55, 55, "mark", False),
    ("Square44x44Logo.scale-150.png", 66, 66, "mark", False),
    ("Square44x44Logo.scale-200.png", 88, 88, "mark", False),
    ("Square44x44Logo.scale-400.png", 176, 176, "mark", False),
    # Square150x150Logo (150x150 base, Xbox Home / My Games & Apps medium tile)
    ("Square150x150Logo.scale-100.png", 150, 150, "mark", True),
    ("Square150x150Logo.scale-125.png", 188, 188, "mark", True),
    ("Square150x150Logo.scale-150.png", 225, 225, "mark", True),
    ("Square150x150Logo.scale-200.png", 300, 300, "mark", True),
    ("Square150x150Logo.scale-400.png", 600, 600, "mark", True),
    # Square310x310Logo (310x310 base, large tile)
    ("Square310x310Logo.scale-100.png", 310, 310, "mark", True),
    ("Square310x310Logo.scale-200.png", 620, 620, "mark", True),
    ("Square310x310Logo.scale-400.png", 1240, 1240, "mark", True),
    # Wide310x150Logo (310x150 base, Xbox wide tile)
    ("Wide310x150Logo.scale-100.png", 310, 150, "lockup", True),
    ("Wide310x150Logo.scale-125.png", 388, 188, "lockup", True),
    ("Wide310x150Logo.scale-150.png", 465, 225, "lockup", True),
    ("Wide310x150Logo.scale-200.png", 620, 300, "lockup", True),
    ("Wide310x150Logo.scale-400.png", 1240, 600, "lockup", True),
    # SplashScreen (620x300 base; transparent PNG over manifest BackgroundColor)
    ("SplashScreen.scale-100.png", 620, 300, "lockup", False),
    ("SplashScreen.scale-125.png", 775, 375, "lockup", False),
    ("SplashScreen.scale-150.png", 930, 450, "lockup", False),
    ("SplashScreen.scale-200.png", 1240, 600, "lockup", False),
    ("SplashScreen.scale-400.png", 2480, 1200, "lockup", False),
]


def hex_to_rgba(color: str) -> tuple[int, int, int, int]:
    argb = shape.parse_hex_argb(color, 1.0)
    return (
        (argb >> 16) & 0xFF,
        (argb >> 8) & 0xFF,
        argb & 0xFF,
        (argb >> 24) & 0xFF,
    )


def render_svg_rsvg(svg_path: Path, max_w: int, max_h: int) -> Image.Image:
    rsvg = shutil.which("rsvg-convert")
    if not rsvg:
        raise RuntimeError("rsvg-convert not found")
    proc = subprocess.run(
        [rsvg, "--keep-aspect-ratio", "-w", str(max_w), "-h", str(max_h), str(svg_path)],
        check=True,
        stdout=subprocess.PIPE,
    )
    return Image.open(io.BytesIO(proc.stdout)).convert("RGBA")


def _sample_path_points(d: str, scale: float) -> list[tuple[float, float]]:
    """Approximate an SVG path (`M`, `L`, `H`, `V`, `A`, `Z`) into polygon vertices."""
    tokens = re.findall(r"[A-Za-z]|[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?", d)
    pts: list[tuple[float, float]] = []
    i = 0
    cmd = ""
    cx = cy = 0.0
    while i < len(tokens):
        if tokens[i].isalpha():
            cmd = tokens[i]
            i += 1
            if cmd in ("Z", "z"):
                continue
        if cmd in ("M", "L"):
            cx, cy = float(tokens[i]), float(tokens[i + 1])
            i += 2
            pts.append((cx * scale, cy * scale))
            if cmd == "M":
                cmd = "L"
        elif cmd == "H":
            cx = float(tokens[i])
            i += 1
            pts.append((cx * scale, cy * scale))
        elif cmd == "V":
            cy = float(tokens[i])
            i += 1
            pts.append((cx * scale, cy * scale))
        elif cmd == "A":
            # rx ry rot large sweep x y
            nx, ny = float(tokens[i + 5]), float(tokens[i + 6])
            i += 7
            cx, cy = nx, ny
            pts.append((cx * scale, cy * scale))
        else:
            i += 1
    return pts


def render_mark_pillow_fallback(mark_svg: Path, target_size: int) -> Image.Image:
    vb_w, vb_h, layers = shape.parse_mark_svg(mark_svg)
    ss = max(target_size * 2, 256)
    scale = ss / max(vb_w, vb_h)
    canvas = Image.new("RGBA", (ss, ss), (0, 0, 0, 0))
    for d, _x1, _y1, _x2, _y2, stops in layers:
        pts = _sample_path_points(d, scale)
        if len(pts) < 3 or not stops:
            continue
        mid_argb = stops[len(stops) // 2][1]
        rgba = (
            (mid_argb >> 16) & 0xFF,
            (mid_argb >> 8) & 0xFF,
            mid_argb & 0xFF,
            (mid_argb >> 24) & 0xFF,
        )
        layer = Image.new("RGBA", (ss, ss), (0, 0, 0, 0))
        ImageDraw.Draw(layer).polygon(pts, fill=rgba)
        canvas = Image.alpha_composite(canvas, layer)
    return canvas.resize((target_size, target_size), Image.Resampling.LANCZOS)


def render_svg_fitted(svg_path: Path, fallback_mark: Path, max_w: int, max_h: int) -> Image.Image:
    if shutil.which("rsvg-convert"):
        img = render_svg_rsvg(svg_path, max_w, max_h)
        # Trim empty transparent padding on lockup SVGs so centering is optically balanced.
        bbox = img.getbbox()
        if bbox:
            cropped = img.crop(bbox)
            if cropped.width > max_w or cropped.height > max_h:
                ratio = min(max_w / cropped.width, max_h / cropped.height)
                cropped = cropped.resize(
                    (max(1, round(cropped.width * ratio)), max(1, round(cropped.height * ratio))),
                    Image.Resampling.LANCZOS,
                )
            return cropped
        return img
    return render_mark_pillow_fallback(fallback_mark, min(max_w, max_h))


def build_asset(
    out_path: Path,
    width: int,
    height: int,
    kind: str,
    opaque_bg: bool,
    bg_rgba: tuple[int, int, int, int],
    mark_svg: Path,
    lockup_svg: Path,
) -> None:
    canvas = Image.new("RGBA", (width, height), bg_rgba if opaque_bg else (0, 0, 0, 0))
    if kind == "mark":
        # Larger mark share on small transparent Store/44px icons; generous margin on console tiles.
        share = 0.74 if not opaque_bg else (0.54 if width <= 600 else 0.46)
        side = max(8, round(min(width, height) * share))
        art = render_svg_fitted(mark_svg, mark_svg, side, side)
    else:
        src = lockup_svg if lockup_svg.is_file() else mark_svg
        max_w = max(16, round(width * (0.72 if opaque_bg else 0.56)))
        max_h = max(16, round(height * (0.44 if opaque_bg else 0.34)))
        art = render_svg_fitted(src, mark_svg, max_w, max_h)

    x = (width - art.width) // 2
    y = (height - art.height) // 2
    canvas.alpha_composite(art, (x, y))

    if opaque_bg:
        canvas.convert("RGB").save(out_path, format="PNG", optimize=True)
    else:
        canvas.save(out_path, format="PNG", optimize=True)


def verify_assets(out_dir: Path) -> int:
    checked = 0
    for name, exp_w, exp_h, _kind, opaque_bg in ASSET_SPECS:
        p = out_dir / name
        if not p.is_file():
            raise AssertionError(f"missing asset: {p}")
        with Image.open(p) as im:
            if im.size != (exp_w, exp_h):
                raise AssertionError(f"{name}: expected {exp_w}x{exp_h}, got {im.size}")
            rgba = im.convert("RGBA")
            extrema = rgba.getextrema()
            # Ensure image is non-empty and has real brand artwork (not solid colour/blank).
            channels_vary = any(lo != hi for lo, hi in extrema[:3])
            if not channels_vary:
                raise AssertionError(f"{name}: image has flat RGB channels (blank artwork)")
            if not opaque_bg and extrema[3][1] == 0:
                raise AssertionError(f"{name}: completely transparent alpha")
        checked += 1
    return checked


def verify_windows_project(brand_path: Path, brand: dict) -> None:
    """Verify apps/xbox/windows/{CMakeLists.txt,Package.appxmanifest.in,*.{h,cpp}} statically."""
    root = brand_path.parent
    xbox = root / "apps/xbox"
    win = xbox / "windows"

    cmake = (win / "CMakeLists.txt").read_text(encoding="utf-8")
    missing = []
    checked_paths = 0
    for m in re.finditer(r'"\$\{(XBOX_ROOT|CMAKE_CURRENT_SOURCE_DIR)\}/([^"]+)"', cmake):
        base = xbox if m.group(1) == "XBOX_ROOT" else win
        p = (base / m.group(2)).resolve()
        checked_paths += 1
        if not p.exists():
            missing.append(str(p))
    if missing:
        raise AssertionError(f"missing paths in windows/CMakeLists.txt: {missing}")

    inc_dirs = [
        win,
        xbox,
        root / "platform/contract/generated/types",
        root / "platform/bridges/c",
        xbox / "wire",
    ]
    bad_inc = []
    checked_inc = 0
    for f in sorted(list(win.glob("*.h")) + list(win.glob("*.cpp"))):
        text = f.read_text(encoding="utf-8")
        for m in re.finditer(r'^\s*#include\s+"([^"]+)"', text, re.M):
            hdr = m.group(1)
            if hdr == "brand_shape.h":
                continue
            checked_inc += 1
            if not any((d / hdr).is_file() for d in inc_dirs):
                bad_inc.append(f"{f.name}: {hdr}")
    if bad_inc:
        raise AssertionError(f"unresolved local headers in apps/xbox/windows: {bad_inc}")

    manifest_in = (win / "Package.appxmanifest.in").read_text(encoding="utf-8")
    manifest_xml = manifest_in.replace("@XBOX_BRAND_NAME@", brand["name"]).replace(
        "@XBOX_BRAND_BG@", brand["colors"]["background"]
    )
    if "@" in manifest_xml:
        raise AssertionError("unreplaced template placeholder in Package.appxmanifest.in")
    ET.fromstring(manifest_xml)

    spec_stems = {name.split(".scale-")[0] for name, *_ in ASSET_SPECS}
    manifest_assets = re.findall(r"Assets\\([A-Za-z0-9_]+)\.png", manifest_xml)
    if not manifest_assets:
        raise AssertionError("no Assets\\*.png targets found in Package.appxmanifest.in")
    for stem in manifest_assets:
        if stem not in spec_stems:
            raise AssertionError(f"manifest target Assets\\{stem}.png missing from ASSET_SPECS")

    cmake_assets = set(re.findall(r'\$\{ASSETS_OUT\}/([^"]+\.png)', cmake))
    py_assets = {name for name, *_ in ASSET_SPECS}
    if cmake_assets != py_assets:
        raise AssertionError(f"CMakeLists XBOX_PACKAGE_ASSETS mismatch: {cmake_assets ^ py_assets}")

    if "NOMINMAX" not in cmake or "WIN32_LEAN_AND_MEAN" not in cmake:
        raise AssertionError("windows/CMakeLists.txt must define NOMINMAX and WIN32_LEAN_AND_MEAN")
    for line in cmake.splitlines():
        if line.strip().startswith("target_compile_options") and "/await" in line:
            raise AssertionError("legacy /await must not be combined with /std:c++20")

    print(
        f"verified windows project: {checked_paths} CMake paths, {checked_inc} local headers, "
        f"{len(manifest_assets)} manifest asset targets, {len(py_assets)}/28 CMake PNGs"
    )


def main() -> None:
    if len(sys.argv) < 3:
        print(
            "usage: make_assets.py <brand.json> <out_dir> [--check] [--check-windows]",
            file=sys.stderr,
        )
        sys.exit(2)

    brand_path = Path(sys.argv[1]).resolve()
    out_dir = Path(sys.argv[2]).resolve()
    do_check = "--check" in sys.argv[3:]
    do_check_windows = "--check-windows" in sys.argv[3:]

    brand = json.loads(brand_path.read_text(encoding="utf-8"))
    assets_dir = brand_path.parent / brand["assets"]
    mark_svg = assets_dir / "mark.svg"
    lockup_svg = assets_dir / "lockup-on-dark.svg"
    if not mark_svg.is_file():
        raise FileNotFoundError(f"missing brand mark SVG: {mark_svg}")

    bg_rgba = hex_to_rgba(brand["colors"]["background"])
    out_dir.mkdir(parents=True, exist_ok=True)

    for name, width, height, kind, opaque_bg in ASSET_SPECS:
        build_asset(out_dir / name, width, height, kind, opaque_bg, bg_rgba, mark_svg, lockup_svg)

    if do_check:
        n = verify_assets(out_dir)
        print(f"verified {n} of {len(ASSET_SPECS)} Xbox package assets in {out_dir}")
    if do_check_windows:
        verify_windows_project(brand_path, brand)


if __name__ == "__main__":
    main()
