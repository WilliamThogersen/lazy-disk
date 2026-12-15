import colorsys
import math
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

SCALE = 4
SIZE = 1024 * SCALE
CENTER = 512
TILE = (100, 100, 924, 924)
RINGS = [(138, 214), (220, 282), (288, 336)]
GAP_DEGREES = 2.2
TREE = [
    (0.34, [(0.55, [0.6, 0.3]), (0.30, [0.7]), (0.15, [])]),
    (0.22, [(0.5, [0.5, 0.35]), (0.35, [0.8]), (0.15, [])]),
    (0.17, [(0.6, [0.7]), (0.4, [0.5, 0.4])]),
    (0.12, [(0.7, [0.6]), (0.3, [])]),
    (0.09, [(1.0, [0.45])]),
    (0.06, [(0.6, []), (0.4, [])]),
]


def s(v):
    return int(round(v * SCALE))


def hsl(h, sat, light, alpha=255):
    r, g, b = colorsys.hls_to_rgb(h % 1.0, light, sat)
    return (int(round(r * 255)), int(round(g * 255)), int(round(b * 255)), alpha)


def diagonal(size, start, stop):
    vertical = Image.linear_gradient("L")
    ramp = Image.blend(vertical, vertical.transpose(Image.Transpose.TRANSPOSE), 0.5).resize((size, size), Image.BICUBIC)
    return Image.composite(Image.new("RGBA", (size, size), stop), Image.new("RGBA", (size, size), start), ramp)


def squircle_mask():
    mask = Image.new("L", (SIZE, SIZE), 0)
    side = TILE[2] - TILE[0]
    ImageDraw.Draw(mask).rounded_rectangle(tuple(s(v) for v in TILE), radius=s(side * 0.225), fill=255)
    return mask


def shadow(mask):
    blurred = mask.filter(ImageFilter.GaussianBlur(s(18)))
    layer = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    offset = Image.new("L", (SIZE, SIZE), 0)
    offset.paste(blurred, (0, s(14)))
    layer.putalpha(offset.point(lambda v: int(v * 0.45)))
    return layer


def point(radius, degrees):
    angle = math.radians(degrees)
    return (s(CENTER + radius * math.sin(angle)), s(CENTER - radius * math.cos(angle)))


def sector(draw, inner, outer, start, end, fill):
    start, end = start + GAP_DEGREES / 2, end - GAP_DEGREES / 2
    if end <= start:
        return
    steps = max(4, int((end - start) / 1.5))
    outer_arc = [point(outer, start + (end - start) * i / steps) for i in range(steps + 1)]
    inner_arc = [point(inner, end - (end - start) * i / steps) for i in range(steps + 1)]
    draw.polygon(outer_arc + inner_arc, fill=fill)


def color(position, depth):
    hue = 0.30 + position * 0.92
    return hsl(hue, 0.66, 0.60 + 0.05 * depth)


def sunburst():
    layer = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    draw = ImageDraw.Draw(layer)
    start = 0.0
    for share, children in TREE:
        span = share * 360.0
        sector(draw, *RINGS[0], start, start + span, color(start / 360.0, 0))
        child_start = start
        for child_share, grandchildren in children:
            child_span = span * child_share
            sector(draw, *RINGS[1], child_start, child_start + child_span, color(child_start / 360.0, 1))
            grand_start = child_start
            for grand_share in grandchildren:
                grand_span = child_span * grand_share
                sector(draw, *RINGS[2], grand_start, grand_start + grand_span, color(grand_start / 360.0, 2))
                grand_start += grand_span
            child_start += child_span
        start += span
    return layer


def hole():
    layer = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    draw = ImageDraw.Draw(layer)
    radius = RINGS[0][0] - 8
    draw.ellipse((s(CENTER - radius), s(CENTER - radius), s(CENTER + radius), s(CENTER + radius)), fill=(30, 31, 38, 255))
    return layer


def gloss(mask):
    layer = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    shine = Image.linear_gradient("L").resize((SIZE, SIZE)).point(lambda v: int(max(0, 150 - v) * 0.22))
    clipped = Image.new("L", (SIZE, SIZE), 0)
    clipped.paste(shine, (0, 0), mask)
    layer.putalpha(clipped)
    return layer


def render():
    mask = squircle_mask()
    base = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    base.alpha_composite(shadow(mask))
    face = diagonal(SIZE, (54, 56, 70, 255), (24, 25, 32, 255))
    face.putalpha(mask)
    base.alpha_composite(face)
    white = Image.new("RGBA", (SIZE, SIZE), (255, 255, 255, 0))
    white.putalpha(gloss(mask).getchannel("A"))
    base.alpha_composite(white)
    base.alpha_composite(sunburst())
    base.alpha_composite(hole())
    return base.resize((1024, 1024), Image.LANCZOS)


def write_icns(icon, out):
    with tempfile.TemporaryDirectory() as tmp:
        iconset = Path(tmp) / "LazyDisk.iconset"
        iconset.mkdir()
        for size in (16, 32, 128, 256, 512):
            icon.resize((size, size), Image.LANCZOS).save(iconset / f"icon_{size}x{size}.png")
            icon.resize((size * 2, size * 2), Image.LANCZOS).save(iconset / f"icon_{size}x{size}@2x.png")
        subprocess.run(["iconutil", "-c", "icns", str(iconset), "-o", str(out)], check=True)


def main():
    here = Path(__file__).resolve().parent
    icon = render()
    icon.save(here / "lazy-disk.png")
    write_icns(icon, here / "LazyDisk.icns")
    print(here / "LazyDisk.icns")


if __name__ == "__main__":
    sys.exit(main())
