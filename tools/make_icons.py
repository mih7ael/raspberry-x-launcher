"""Make the bundled app icons (src-tauri/icons) from the Raspberry X artwork.

    python tools/make_icons.py

Needs Pillow. The artwork is the original logo on a rounded tile with some
space around it, so it is not bigger than other icons. Sizes up to 24 px (tray,
Explorer lists) use the "small" artwork, where the RX mark fills more of the tile.
"""
import io
import struct
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
BRAND = ROOT / "assets/brand"
OUT = ROOT / "src-tauri/icons"
ICO_SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
PNGS = [("32x32.png", 32), ("128x128.png", 128), ("128x128@2x.png", 256), ("icon.png", 512)]


def main():
    large = Image.open(BRAND / "raspberry-x-icon-app.png").convert("RGBA")
    small = Image.open(BRAND / "raspberry-x-icon-small-app.png").convert("RGBA")

    def make(size):
        return (small if size <= 24 else large).resize((size, size), Image.LANCZOS)

    for name, size in PNGS:
        make(size).save(OUT / name, optimize=True)

    data = []
    for size in ICO_SIZES:
        b = io.BytesIO()
        make(size).save(b, "PNG", optimize=True)
        data.append(b.getvalue())
    ico = bytearray(struct.pack("<HHH", 0, 1, len(data)))
    offset = 6 + 16 * len(data)
    for s, d in zip(ICO_SIZES, data):
        ico += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(d), offset)
        offset += len(d)
    (OUT / "icon.ico").write_bytes(bytes(ico) + b"".join(data))


if __name__ == "__main__":
    main()
