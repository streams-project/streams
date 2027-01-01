#!/usr/bin/env python3
"""The made up files the tests choose from: `uv run --with pillow python make.py`."""

from PIL import Image, ImageDraw


def main() -> None:
    # Calm on the left, and something bright and busy on the right.
    busy = Image.new("RGB", (300, 169), (24, 40, 90))
    draw = ImageDraw.Draw(busy)
    for x in range(180, 290, 8):
        for y in range(20, 160, 8):
            draw.rectangle((x, y, x + 4, y + 4), fill=(240, 200 - y, 30 + x // 2))
    busy.save("right.jpg", quality=85)
    busy.transpose(Image.Transpose.FLIP_LEFT_RIGHT).save("left.jpg", quality=85)
    # A white name with a clear rim of a tenth on every side.
    name = Image.new("RGBA", (200, 60), (0, 0, 0, 0))
    draw = ImageDraw.Draw(name)
    for x in range(20, 180, 20):
        draw.rectangle((x, 6, x + 13, 53), fill=(255, 255, 255, 255))
    name.save("white.png")
    dark = Image.new("RGBA", name.size, (5, 5, 5, 255))
    dark.putalpha(name.getchannel("A"))
    dark.save("dark.png")


main()
