#!/usr/bin/env python3
"""Copy the images the Rust sources use from the RiceCall App into assets/img.

PNG, JPG, WebP and GIF files are copied unchanged. An SVG of the App is pixel art made of <rect> elements only, so it converts to
a PNG of the same size without loss (and much smaller); the sources use the name of the PNG. Pictures that no source uses any more are removed, except those that
other tools made (`icon`, `tray`).

Usage: python3 tools/convert_assets.py reference/public
"""
import pathlib
import re
import shutil
import struct
import sys
import zlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
KINDS = "svg|gif|png|PNG|jpg|webp"
NAME = re.compile(rf"[\"'(/\[]([A-Za-z0-9_+ ./-]+?\.(?:{KINDS}))\b")
OWN = ("icon", "tray")
RECT = re.compile(r"<rect\b([^>]*?)/?>")
ATTR = re.compile(r'([a-z-]+)="([^"]*)"')


def color(value):
    value = value.lstrip("#")
    if len(value) in (3, 4):
        value = "".join(c * 2 for c in value)
    if len(value) == 6:
        value += "ff"
    return bytes.fromhex(value)


def convert(source, target):
    text = source.read_text(encoding="utf-8")
    width, height = map(int, re.search(r'viewBox="0 0 (\d+) (\d+)"', text).groups())
    pixels = bytearray(width * height * 4)
    for match in RECT.finditer(text):
        attrs = dict(ATTR.findall(match.group(1)))
        unknown = set(attrs) - {"x", "y", "width", "height", "fill"}
        if unknown:
            raise SystemExit(f"{source}: unsupported attributes {unknown}")
        x, y = int(attrs.get("x", 0)), int(attrs.get("y", 0))
        w, h = int(attrs["width"]), int(attrs["height"])
        row = color(attrs["fill"]) * w
        for line in range(y, y + h):
            start = (line * width + x) * 4
            pixels[start : start + len(row)] = row
    raw = b"".join(b"\0" + pixels[r * width * 4 : (r + 1) * width * 4] for r in range(height))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def main():
    public = pathlib.Path(sys.argv[1]).resolve()
    used = set()
    for file in (ROOT / "src").rglob("*.rs"):
        text = file.read_text(encoding="utf-8")
        used.update(name.strip("/") for name in NAME.findall(text))
        # `images: smiles/*.gif` in a comment names pictures whose names the code builds.
        for pattern in re.findall(r"images: (\S+)", text):
            used.update(str(found.relative_to(public)) for found in public.glob(pattern))
    missing, total, kept = [], 0, set()
    for name in sorted(used):
        if name.split("/")[0] in OWN:
            continue
        source = public / name
        if not source.exists():
            source = source.with_suffix(".svg")
        if not source.exists():
            missing.append(name)
            continue
        target = ROOT / "assets/img" / name
        if not target.exists():
            if source.suffix == ".svg":
                convert(source, target)
            else:
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(source, target)
        total += target.stat().st_size
        kept.add(target)
    for file in (ROOT / "assets/img").rglob("*.*"):
        if file not in kept and file.relative_to(ROOT / "assets/img").parts[0] not in OWN:
            file.unlink()
            print("removed:", file.relative_to(ROOT / "assets/img"))
    print(f"{len(used) - len(missing)} images, {total / 1024:.0f} KB")
    for name in missing:
        print("missing:", name)


main()
