#!/usr/bin/env python3
"""Draw the Font Awesome icons the App takes from react-icons, and the Bootstrap icons in its announcement editor, as white PNG files in assets/img/icon.

Usage: python3 tools/convert_icons.py ../RiceCall/node_modules/react-icons/fa/index.mjs reference/src/components/features/announcement-editor/index.tsx
"""
import math
import pathlib
import re
import struct
import sys
import zlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
ICONS = "FaCheckCircle FaArrowRight FaSpinner FaNetworkWired FaServer FaCloud FaGithub FaDiscord".split()
TOOLS = "bold italic underline align-left align-center align-right smile".split()
SIZE, SAMPLES = 64, 4
TOKEN = re.compile(r"[MmLlHhVvCcSsQqTtAaZz]|[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?")
COUNT = {"M": 2, "L": 2, "H": 1, "V": 1, "C": 6, "S": 4, "Q": 4, "T": 2, "A": 7, "Z": 0}


def tokens(path):
    """The commands with their numbers. The flags of an arc may stand without a space between them."""
    place, command, values, out = 0, None, [], []
    while True:
        while place < len(path) and path[place] in " ,\n\t":
            place += 1
        if place >= len(path):
            return out
        if path[place].isalpha():
            command, place = path[place], place + 1
            if command in "Zz":
                out.append((command, []))
            continue
        need = COUNT[command.upper()]
        if command in "Aa" and len(values) in (3, 4):
            values.append(float(path[place]))
            place += 1
        else:
            found = TOKEN.match(path, place)
            values.append(float(found.group()))
            place = found.end()
        if len(values) == need:
            out.append((command, values))
            values = []
            command = {"M": "L", "m": "l"}.get(command, command)


def arc(start, values, end):
    rx, ry, turn, large, sweep = abs(values[0]), abs(values[1]), math.radians(values[2]), values[3], values[4]
    if not rx or not ry:
        return [end]
    cos, sin = math.cos(turn), math.sin(turn)
    dx, dy = (start[0] - end[0]) / 2, (start[1] - end[1]) / 2
    x, y = cos * dx + sin * dy, -sin * dx + cos * dy
    scale = max(1, math.sqrt((x / rx) ** 2 + (y / ry) ** 2))
    rx, ry = rx * scale, ry * scale
    below = (rx * y) ** 2 + (ry * x) ** 2
    factor = math.sqrt(max(0, ((rx * ry) ** 2 - below) / below)) if below else 0
    factor = -factor if large == sweep else factor
    cx, cy = factor * rx * y / ry, -factor * ry * x / rx
    first = math.atan2((y - cy) / ry, (x - cx) / rx)
    angle = math.atan2((-y - cy) / ry, (-x - cx) / rx) - first
    if sweep and angle < 0:
        angle += 2 * math.pi
    if not sweep and angle > 0:
        angle -= 2 * math.pi
    middle = (cos * cx - sin * cy + (start[0] + end[0]) / 2, sin * cx + cos * cy + (start[1] + end[1]) / 2)
    points = []
    for step in range(1, 25):
        at = first + angle * step / 24
        px, py = rx * math.cos(at), ry * math.sin(at)
        points.append((cos * px - sin * py + middle[0], sin * px + cos * py + middle[1]))
    return points


def outlines(path):
    shapes, shape, pos, handle = [], [], (0, 0), None
    for command, values in tokens(path):
        kind, is_relative = command.upper(), command.islower()
        base = pos if is_relative else (0, 0)
        if kind == "Z":
            pos = shape[0]
            shapes.append(shape)
            shape, handle = [pos], None
            continue
        if kind == "A":
            end = (values[5] + base[0], values[6] + base[1])
            shape += arc(pos, values, end)
            pos, handle = end, None
            continue
        if kind == "H":
            points = [(values[0] + base[0], pos[1])]
        elif kind == "V":
            points = [(pos[0], values[0] + base[1])]
        else:
            points = [(values[i] + base[0], values[i + 1] + base[1]) for i in range(0, len(values), 2)]
        if kind == "M":
            if len(shape) > 1:
                shapes.append(shape)
            shape, pos, handle = points, points[0], None
            continue
        if kind in "ST":
            mirrored = (2 * pos[0] - handle[0], 2 * pos[1] - handle[1]) if handle else pos
            points = [mirrored] + points
        if len(points) == 1:
            shape += points
            pos, handle = points[0], None
            continue
        curve = [pos] + points
        for step in range(1, 17):
            level, t = curve, step / 16
            while len(level) > 1:
                level = [(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t) for a, b in zip(level, level[1:])]
            shape.append(level[0])
        pos, handle = curve[-1], curve[-2]
    return shapes + ([shape] if len(shape) > 1 else [])


def draw(path, width, height):
    size = SIZE * SAMPLES
    scale = size / max(width, height)
    left, top = (size - width * scale) / 2, (size - height * scale) / 2
    edges = []
    for shape in outlines(path):
        points = [(x * scale + left, y * scale + top) for x, y in shape]
        edges += [(a, b) for a, b in zip(points, points[1:] + points[:1]) if a[1] != b[1]]
    cover = [[0] * SIZE for _ in range(SIZE)]
    for line in range(size):
        y, crossings = line + 0.5, []
        for (x0, y0), (x1, y1) in edges:
            if min(y0, y1) <= y < max(y0, y1):
                crossings.append((x0 + (y - y0) * (x1 - x0) / (y1 - y0), 1 if y1 > y0 else -1))
        crossings.sort()
        winding = 0
        for (x, turn), (following, _) in zip(crossings, crossings[1:]):
            winding += turn
            if winding:
                for sample in range(max(0, math.ceil(x - 0.5)), min(size, math.ceil(following - 0.5))):
                    cover[line // SAMPLES][sample // SAMPLES] += 1
    return b"".join(b"\0" + b"".join(bytes((255, 255, 255, value * 255 // SAMPLES**2)) for value in row) for row in cover)


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


def save(name, path, width, height):
    raw = draw(path, width, height)
    (ROOT / "assets/img/icon" / f"{name}.png").write_bytes(
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")
    )


def main():
    (ROOT / "assets/img/icon").mkdir(parents=True, exist_ok=True)
    source = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
    for name in ICONS:
        text = re.search(rf"function {name} ?\(props\) \{{\s*return GenIcon\((.*?)\)\(props\)", source, re.S).group(1)
        width, height = map(float, re.search(r'viewBox":"0 0 ([0-9.]+) ([0-9.]+)"', text).groups())
        save(name, re.search(r'"d":"([^"]*)"', text).group(1), width, height)
    pictures = re.findall(r"<svg.*?</svg>", pathlib.Path(sys.argv[2]).read_text(encoding="utf-8"), re.S)
    for name, picture in zip(TOOLS, pictures, strict=True):
        save(name, " ".join(re.findall(r'\bd="([^"]*)"', picture)), 16, 16)


main()
