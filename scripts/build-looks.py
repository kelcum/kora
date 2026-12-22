import json
import math
import os
import random

from PIL import Image

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
MOD_OUT = os.path.join(ROOT, "mods", "vitra-cosmetics", "src", "main", "resources", "assets", "vitra")
APP_OUT = os.path.join(ROOT, "src", "features", "skins")
RES = 4
TEX_W = 64


def hexrgb(h):
    h = h.lstrip("#")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


def mix(a, b, t):
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))


def scale(c, f):
    return tuple(max(0, min(255, round(v * f))) for v in c)


class Cube:
    def __init__(self, frm, size, paint, inflate=0.0):
        self.frm = frm
        self.size = size
        self.paint = paint
        self.inflate = inflate
        self.uv = None


class Part:
    def __init__(self, name, pivot=(0, 0, 0), rot=(0, 0, 0), flex=0.0, bob=0.0, cubes=(), children=()):
        self.name = name
        self.pivot = pivot
        self.rot = rot
        self.flex = flex
        self.bob = bob
        self.cubes = list(cubes)
        self.children = list(children)

    def all_cubes(self):
        out = list(self.cubes)
        for c in self.children:
            out += c.all_cubes()
        return out

    def to_json(self):
        return {
            "name": self.name,
            "pivot": list(self.pivot),
            "rotation": list(self.rot),
            "flex": self.flex,
            "bob": self.bob,
            "cubes": [{"from": list(c.frm), "size": list(c.size), "uv": list(c.uv), "inflate": c.inflate} for c in self.cubes],
            "children": [c.to_json() for c in self.children],
        }


def faces(u, v, w, h, d):
    return {
        "up": (u + d, v, w, d),
        "down": (u + d + w, v, w, d),
        "west": (u, v + d, d, h),
        "north": (u + d, v + d, w, h),
        "east": (u + d + w, v + d, d, h),
        "south": (u + 2 * d + w, v + d, w, h),
    }


LIGHT = {"up": 1.1, "down": 0.72, "north": 1.0, "south": 0.94, "east": 0.97, "west": 0.97}


class Canvas:
    def __init__(self, w, h, seed):
        self.img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        self.px = self.img.load()
        self.rng = random.Random(seed)

    def put(self, x, y, c, a=255):
        if 0 <= x < self.img.width and 0 <= y < self.img.height:
            self.px[x, y] = (*c, a)

    def get(self, x, y):
        return self.px[x, y][:3]


class Face:
    def __init__(self, canvas, name, rect):
        self.c = canvas
        self.name = name
        self.x0, self.y0 = round(rect[0] * RES), round(rect[1] * RES)
        self.w, self.h = round(rect[2] * RES), round(rect[3] * RES)

    def put(self, x, y, color, a=255):
        if 0 <= x < self.w and 0 <= y < self.h:
            self.c.put(self.x0 + x, self.y0 + y, color, a)

    def get(self, x, y):
        return self.c.get(self.x0 + x, self.y0 + y)

    def rect(self, x, y, w, h, color):
        for yy in range(y, y + h):
            for xx in range(x, x + w):
                self.put(xx, yy, color)

    def shade(self, x, y, f):
        if 0 <= x < self.w and 0 <= y < self.h:
            self.put(x, y, scale(self.get(x, y), f))


def base(color, grain=0.035, gradient=0.12, rim=0.78, top_rim=None):
    col = hexrgb(color) if isinstance(color, str) else color

    def paint(f):
        lit = LIGHT[f.name]
        for y in range(f.h):
            for x in range(f.w):
                g = 1.0
                if f.name in ("north", "south", "east", "west") and f.h > 1:
                    g = 1.0 + gradient / 2 - gradient * (y / max(1, f.h - 1))
                n = 1.0 + (f.c.rng.random() - 0.5) * 2 * grain
                f.put(x, y, scale(col, lit * g * n))
        if rim:
            for x in range(f.w):
                f.shade(x, f.h - 1, rim)
                f.shade(x, 0, top_rim if top_rim else 1.0 + (1.0 - rim) * 0.6)
            for y in range(f.h):
                f.shade(0, y, 1.0 + (1.0 - rim) * 0.3)
                f.shade(f.w - 1, y, rim + 0.08)
    return paint


def layered(*painters):
    def paint(f):
        for p in painters:
            p(f)
    return paint


def only(names, painter):
    def paint(f):
        if f.name in names:
            painter(f)
    return paint


def sides(painter):
    return only(("north", "south", "east", "west"), painter)


def gold(highlight=True):
    g = hexrgb("#f2b632")
    hi = hexrgb("#fff0a6")
    lo = hexrgb("#a8650f")

    def paint(f):
        base(g, grain=0.05, gradient=0.28, rim=0.7)(f)
        if highlight and f.name in ("north", "west", "up") and f.w > 3 and f.h > 3:
            for y in range(1, min(3, f.h - 1)):
                for x in range(1, f.w - 1):
                    if (x + y) % 5 == 0:
                        f.put(x, y, mix(f.get(x, y), hi, 0.7))
        if f.h >= 8 and f.name in ("north", "south", "east", "west"):
            mid = f.h // 2
            for x in range(1, f.w - 1):
                f.put(x, mid, mix(f.get(x, mid), lo, 0.55))
                f.put(x, mid - 1, mix(f.get(x, mid - 1), hi, 0.35))
    return paint


def gem(color):
    col = hexrgb(color)

    def paint(f):
        base(col, grain=0.02, gradient=0.35, rim=0.55)(f)
        for y in range(f.h):
            for x in range(f.w):
                if x + y <= 2:
                    f.put(x, y, mix(f.get(x, y), (255, 255, 255), 0.65))
        if f.w > 2 and f.h > 2:
            f.put(f.w - 2, f.h - 2, scale(col, 0.55))
    return paint


def velvet(color):
    col = hexrgb(color)

    def paint(f):
        base(col, grain=0.06, gradient=0.1, rim=0.82)(f)
        if f.name == "up":
            for y in range(1, f.h - 1):
                for x in range(1, f.w - 1):
                    if (x * 3 + y * 5) % 11 == 0:
                        f.put(x, y, hexrgb("#ffd76a"))
    return paint


def stars(color, density=0.018, seed_bias=0):
    col = hexrgb(color)

    def paint(f):
        if f.name not in ("north", "south", "east", "west", "up"):
            return
        n = max(1, int(f.w * f.h * density))
        for _ in range(n):
            x = f.c.rng.randrange(1, max(2, f.w - 1))
            y = f.c.rng.randrange(1, max(2, f.h - 1))
            f.put(x, y, col)
            if f.c.rng.random() < 0.45:
                for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    f.put(x + dx, y + dy, mix(f.get(x + dx, y + dy), col, 0.55))
    return paint


def band_bottom(color, rows):
    col = hexrgb(color)

    def paint(f):
        if f.name not in ("north", "south", "east", "west"):
            return
        for y in range(f.h - rows, f.h):
            for x in range(f.w):
                k = 1.08 if y == f.h - rows else (0.8 if y == f.h - 1 else 1.0)
                f.put(x, y, scale(col, LIGHT[f.name] * k))
    return paint


def ribs(color, every=2):
    col = hexrgb(color)

    def paint(f):
        if f.name not in ("north", "south", "east", "west"):
            return
        for y in range(f.h):
            for x in range(f.w):
                if (x // every) % 2 == 1:
                    f.put(x, y, mix(f.get(x, y), col, 0.6))
    return paint


def knit_top(color):
    col = hexrgb(color)

    def paint(f):
        if f.name != "up":
            return
        cx, cy = (f.w - 1) / 2, (f.h - 1) / 2
        for y in range(f.h):
            for x in range(f.w):
                a = math.atan2(y - cy, x - cx)
                if int((a + math.pi) / (math.pi * 2) * 16) % 2 == 1:
                    f.put(x, y, mix(f.get(x, y), col, 0.5))
    return paint


def fluff(color):
    col = hexrgb(color)

    def paint(f):
        for y in range(f.h):
            for x in range(f.w):
                n = f.c.rng.random()
                k = 0.84 + n * 0.22
                f.put(x, y, scale(col, LIGHT[f.name] * k))
        for x in range(f.w):
            f.shade(x, f.h - 1, 0.86)
    return paint


def stripes(colors, height):
    cols = [hexrgb(c) for c in colors]

    def paint(f):
        if f.name not in ("north", "south", "east", "west"):
            return
        for y in range(f.h):
            for x in range(f.w):
                idx = ((y + x // 3) // height) % len(cols)
                if idx:
                    f.put(x, y, scale(cols[idx], LIGHT[f.name] * (1.04 - 0.1 * y / max(1, f.h))))
    return paint


def dots(color, every=6):
    col = hexrgb(color)

    def paint(f):
        if f.name not in ("north", "south", "east", "west"):
            return
        for y in range(2, f.h - 1, every):
            for x in range((y // every) % 2 * (every // 2) + 1, f.w - 1, every):
                f.rect(x, y, 2, 2, col)
    return paint


def sheen(color):
    col = hexrgb(color)

    def paint(f):
        if f.name not in ("north", "west", "east", "south"):
            return
        start = f.w // 5
        for y in range(1, f.h - 1):
            for x in range(start, start + max(2, f.w // 6)):
                f.put(x, y, mix(f.get(x, y), col, 0.35))
    return paint


def glow(color):
    col = hexrgb(color)
    hot = mix(col, (255, 255, 255), 0.55)

    def paint(f):
        for y in range(f.h):
            for x in range(f.w):
                edge = min(x, y, f.w - 1 - x, f.h - 1 - y)
                t = 1.0 if edge >= 1 else 0.0
                f.put(x, y, mix(col, hot, t * (0.6 + 0.4 * f.c.rng.random())))
    return paint


def around(cubes):
    out = []
    for turn in range(4):
        for frm, size, paint in cubes:
            (x, y, z), (w, h, d) = frm, size
            for _ in range(turn):
                x, z, w, d = -(z + d), x, d, w
            out.append(Cube((x, y, z), (w, h, d), paint))
    return out


def crown():
    g = gold()
    pearl = gem("#fff6e8")
    ruby = gem("#e0245e")
    sapphire = gem("#3d7dff")
    side = [
        ((-4.75, -1.5, -4.75), (9.5, 3, 0.5), g),
        ((-4.75, 1.5, -5), (9.5, 0.5, 0.75), g),
        ((-1, -2.75, -4.75), (2, 1.25, 0.5), g),
        ((-0.5, -4, -4.75), (1, 1.25, 0.5), g),
        ((-0.375, -4.75, -4.875), (0.75, 0.75, 0.75), pearl),
        ((-3.75, -2.25, -4.75), (1.5, 0.75, 0.5), g),
        ((-3.375, -3, -4.75), (0.75, 0.75, 0.5), g),
        ((-3.25, -3.5, -4.875), (0.5, 0.5, 0.75), pearl),
        ((2.25, -2.25, -4.75), (1.5, 0.75, 0.5), g),
        ((2.625, -3, -4.75), (0.75, 0.75, 0.5), g),
        ((2.75, -3.5, -4.875), (0.5, 0.5, 0.75), pearl),
        ((-0.75, -0.75, -5), (1.5, 1.5, 0.25), ruby),
        ((-3.25, -0.5, -5), (1, 1, 0.25), sapphire),
        ((2.25, -0.5, -5), (1, 1, 0.25), sapphire),
    ]
    cushion = [
        Cube((-4.25, -1.75, -4.25), (8.5, 1.25, 8.5), velvet("#8c1d40")),
        Cube((-3, -2.5, -3), (6, 0.75, 6), velvet("#8c1d40")),
        Cube((-0.25, -4.25, -1), (0.5, 1.75, 2), g),
        Cube((-1, -4.25, -0.25), (2, 1.75, 0.5), g),
        Cube((-0.5, -5, -0.5), (1, 0.75, 1), pearl),
    ]
    root = Part("hat", (0, -8, 0), (0, 0, 0), flex=0.4, cubes=around(side) + cushion)
    return {"id": "crown", "name": "Crown", "order": 0, "glow": False, "root": root}


def top_hat():
    body = "#27232f"
    p = layered(base(body, grain=0.03, gradient=0.16, rim=0.72), sheen("#6b6480"))
    ribbon = layered(base("#c13b6a", grain=0.03, gradient=0.2, rim=0.7), only(("north", "south", "east", "west"), lambda f: [f.put(x, f.h // 2, scale(f.get(x, f.h // 2), 0.85)) for x in range(f.w)]))
    brim = layered(base(body, grain=0.03, gradient=0.0, rim=0.66), only(("up",), lambda f: [f.put(x, y, mix(f.get(x, y), hexrgb("#4a4458"), 0.35)) for y in range(f.h) for x in range(f.w) if min(x, y, f.w - 1 - x, f.h - 1 - y) < 3]))
    root = Part("hat", (0, -8, 0), (-3, 0, 0), flex=1.0, cubes=[
        Cube((-6.5, 0.5, -6.5), (13, 0.5, 13), brim),
        Cube((-4.75, -7, -4.75), (9.5, 8, 9.5), p),
        Cube((-5, -7.5, -5), (10, 0.5, 10), p),
        Cube((-5, -1, -5), (10, 1.5, 10), ribbon),
        Cube((4.75, -1, -0.75), (0.5, 1.5, 1.5), gem("#e0457b")),
    ])
    return {"id": "tophat", "name": "Top hat", "order": 1, "glow": False, "root": root}


def wizard():
    cloth = "#3a2a7a"
    sky = layered(base(cloth, grain=0.05, gradient=0.22, rim=0.74), stars("#ffd75e", 0.02))
    seg1 = layered(sky, band_bottom("#f2b632", 5))
    brim = layered(base(cloth, grain=0.05, gradient=0.0, rim=0.66), stars("#ffd75e", 0.012))
    tip = layered(base(cloth, grain=0.05, gradient=0.22, rim=0.74), only(("up", "north", "south", "east", "west"), lambda f: [f.put(x, y, hexrgb("#ffd75e")) for y in range(min(4, f.h)) for x in range(f.w)]))
    s5 = Part("tip", (0, -2.5, 0), (-24, 0, 8), flex=1.7, cubes=[Cube((-0.5, -2.5, -0.5), (1, 2.5, 1), tip)])
    s4 = Part("seg4", (0, -2.5, 0), (-18, 0, 4), flex=1.25, cubes=[Cube((-1.25, -2.5, -1.25), (2.5, 2.5, 2.5), sky)], children=[s5])
    s3 = Part("seg3", (0, -2.5, 0), (-13, 0, 2), flex=0.9, cubes=[Cube((-2.25, -2.5, -2.25), (4.5, 2.5, 4.5), sky)], children=[s4])
    s2 = Part("seg2", (0, -3.5, 0), (-8, 0, 0), flex=0.55, cubes=[Cube((-3.5, -2.5, -3.5), (7, 2.5, 7), sky)], children=[s3])
    root = Part("hat", (0, -8, 0), (-4, 0, 0), flex=1.0, cubes=[
        Cube((-7.5, 0.5, -7.5), (15, 0.5, 15), brim),
        Cube((-4.75, -3.5, -4.75), (9.5, 4, 9.5), seg1),
    ], children=[s2])
    return {"id": "wizard", "name": "Wizard hat", "order": 2, "glow": False, "root": root}


def beanie():
    wool = "#d8453b"
    knit = layered(base(wool, grain=0.06, gradient=0.14, rim=0.84), ribs("#b8352e"), knit_top("#b8352e"))
    cuff = layered(base("#efe6d6", grain=0.05, gradient=0.1, rim=0.82), ribs("#d8cdb8"))
    pom = Part("pom", (0, -2, 0), (0, 0, 0), flex=2.4, cubes=[Cube((-1.25, -2.5, -1.25), (2.5, 2.5, 2.5), fluff("#f4eee4"), inflate=0.2)])
    root = Part("hat", (0, -8, 0), (0, 0, 0), flex=0.35, cubes=[
        Cube((-4.75, -1.25, -4.75), (9.5, 3.75, 9.5), knit),
        Cube((-4, -2, -4), (8, 0.75, 8), knit),
        Cube((-5, 2.5, -5), (10, 1.75, 10), cuff),
    ], children=[pom])
    return {"id": "beanie", "name": "Beanie", "order": 3, "glow": False, "root": root}


def party_hat():
    cone = layered(base("#ff5fa2", grain=0.03, gradient=0.2, rim=0.8), stripes(["#ff5fa2", "#ffd84d"], 4), dots("#5ad1ff", 7))
    pom = Part("pom", (0, -1.5, 0), (0, 0, 0), flex=1.6, cubes=[Cube((-0.75, -1.5, -0.75), (1.5, 1.5, 1.5), fluff("#fff8fb"), inflate=0.25)])
    chain = pom
    widths = [1.25, 2, 2.75, 3.5, 4.25]
    for i, w in enumerate(widths):
        flex = 0.25 + 0.12 * (len(widths) - i)
        chain = Part(f"seg{len(widths) - i}", (0, -1.5, 0), (0, 0, 0), flex=flex, cubes=[Cube((-w / 2, -1.5, -w / 2), (w, 1.5, w), cone)], children=[chain])
    chain.pivot = (0, -1, 0)
    root = Part("hat", (1, -8, 0), (-2, 0, 8), flex=1.0, cubes=[
        Cube((-2.5, -1, -2.5), (5, 1.5, 5), cone),
    ], children=[chain])
    return {"id": "party", "name": "Party hat", "order": 4, "glow": False, "root": root}


def haze(color, alpha):
    col = hexrgb(color)
    hot = mix(col, (255, 255, 255), 0.35)

    def paint(f):
        for y in range(f.h):
            for x in range(f.w):
                edge = min(x, y, f.w - 1 - x, f.h - 1 - y) / max(1.0, min(f.w, f.h) / 2)
                f.put(x, y, mix(col, hot, edge), int(alpha * (0.55 + 0.45 * edge)))
    return paint


def halo_bloom(color):
    col = hexrgb(color)
    hot = mix(col, (255, 255, 255), 0.7)

    def paint(f):
        if f.name != "up":
            return
        size = f.w / RES
        for py in range(f.h):
            for px in range(f.w):
                x = abs((px + 0.5) / RES - size / 2)
                z = abs((py + 0.5) / RES - size / 2)
                d = max(x, z) * 0.7 + math.hypot(x, z) * 0.3
                v = math.exp(-((d - 4.0) / 1.7) ** 2) * 0.62
                if v <= 0.02:
                    continue
                f.put(px, py, mix(col, hot, min(1.0, v * 1.3)), int(255 * v))
    return paint


def halo():
    g = glow("#ffd25c")
    h = haze("#ffd25c", 92)
    segs = [
        ((-3, -0.5, -4.5), (6, 1, 1)),
        ((-3, -0.5, 3.5), (6, 1, 1)),
        ((-4.5, -0.5, -3), (1, 1, 6)),
        ((3.5, -0.5, -3), (1, 1, 6)),
        ((-4, -0.5, -4), (1, 1, 1)),
        ((3, -0.5, -4), (1, 1, 1)),
        ((-4, -0.5, 3), (1, 1, 1)),
        ((3, -0.5, 3), (1, 1, 1)),
    ]
    cubes = [Cube(frm, size, g) for frm, size in segs]
    cubes += [Cube(frm, size, h, inflate=0.45) for frm, size in segs[:4]]
    cubes.append(Cube((-8, 0, -8), (16, 0, 16), halo_bloom("#ffd25c")))
    ring = Part("ring", (0, -3.5, 0), (0, 0, 0), flex=0.3, bob=0.45, cubes=cubes)
    root = Part("hat", (0, -8, 0), (0, 0, 0), flex=0.5, children=[ring])
    return {"id": "halo", "name": "Halo", "order": 5, "glow": True, "double": True, "effect": "halo", "root": root}


def silver():
    g = hexrgb("#ccd6ea")
    hi = hexrgb("#ffffff")
    lo = hexrgb("#5f6f96")

    def paint(f):
        base(g, grain=0.03, gradient=0.3, rim=0.66, top_rim=1.22)(f)
        if f.name in ("north", "south", "east", "west") and f.w > 5 and f.h > 2:
            for y in range(1, f.h - 1):
                for x in range(1, f.w - 1):
                    k = (x + y) % 9
                    if k < 2:
                        f.put(x, y, mix(f.get(x, y), hi, 0.55))
                    elif k == 6:
                        f.put(x, y, mix(f.get(x, y), lo, 0.28))
    return paint


def cut(color, spark=True):
    col = hexrgb(color)
    white = (255, 255, 255)
    tones = [mix(col, white, 0.58), mix(col, white, 0.2), scale(col, 0.92), scale(col, 0.66)]

    def paint(f):
        for y in range(f.h):
            for x in range(f.w):
                u, v = (x + 0.5) / f.w - 0.5, (y + 0.5) / f.h - 0.5
                if f.name in ("north", "south"):
                    k = (0 if v < 0 else 1) if abs(u) < abs(v) else (2 if u < 0 else 3)
                    k = (0, 3, 1, 2)[k]
                else:
                    k = {"up": 0, "west": 1, "east": 2, "down": 3}[f.name]
                c = tones[k]
                if min(x, y, f.w - 1 - x, f.h - 1 - y) == 0 and f.w > 4:
                    c = mix(c, white, 0.35)
                f.put(x, y, c)
        if spark and f.w > 4 and f.h > 4 and f.name in ("north", "south"):
            for dx, dy in ((0, 0), (1, 0), (0, 1), (2, 0), (0, 2)):
                f.put(1 + dx, 1 + dy, white)
    return paint


ICE = "#3fe8e0"


def inlay(metal, every=6):
    ice, deep = hexrgb("#7ff2ee"), hexrgb("#1f8f9c")

    def paint(f):
        metal(f)
        if f.name in ("north", "south", "east", "west") and f.h >= 5:
            mid = f.h // 2
            for x in range(every // 2, f.w - 2, every):
                f.put(x, mid - 1, ice)
                f.put(x - 1, mid, ice)
                f.put(x, mid, (255, 255, 255))
                f.put(x + 1, mid, deep)
                f.put(x, mid + 1, deep)
    return paint


def jewel(name, x, y, z, size, metal, bob=0.0, flex=0.0, setting=0.35, turn=0, both=True):
    s = size / 2
    d = max(0.25, round(size * 0.4 * 4) / 4)
    cubes = []
    if setting:
        m = s + setting
        cubes.append(Cube((-m, -m, -0.25), (m * 2, m * 2, 0.5), metal))
    cubes.append(Cube((-s, -s, -d), (size, size, d * 2 if both else d), cut(ICE)))
    table = round(size * 0.55 * 4) / 4
    if table >= 0.5:
        for z0 in ((-d - 0.25, d) if both else (-d - 0.25,)):
            cubes.append(Cube((-table / 2, -table / 2, z0), (table, table, 0.25), cut("#86f7ee", False)))
    stone = Part("stone" if turn else name, (0, 0, 0) if turn else (x, y, z), (0, 0, 45), flex=0 if turn else flex, bob=0 if turn else bob, cubes=cubes)
    return Part(name, (x, y, z), (0, turn, 0), children=[stone]) if turn else stone


def arch(name, x, y, z, tall, lean, metal, turn=0):
    half = tall * math.sin(math.radians(lean))
    legs = [Part(f"leg{k}", (k * half, 0, 0), (0, 0, -k * lean), cubes=[Cube((-0.25, -tall, -0.25), (0.5, tall, 0.5), metal)]) for k in (-1, 1)]
    return Part(name, (x, y, z), (0, turn, 0), children=legs)


def tiara():
    m = silver()
    inset = inlay(m)
    cubes = [
        Cube((-4.75, -0.25, -4.75), (9.5, 1.5, 0.75), inset),
        Cube((-5, -0.75, -5), (10, 0.5, 0.75), m),
        Cube((-5, 1.25, -5), (10, 0.25, 0.75), m),
        Cube((-4.75, 0.25, 4.25), (9.5, 0.75, 0.5), m),
        Cube((-2, -0.5, 4.25), (4, 0.75, 0.5), m),
    ]
    parts = []
    for sx in (-1, 1):
        x = 4.25 if sx > 0 else -4.75
        cubes += [
            Cube((x, -0.25, -4), (0.5, 1.5, 4), inset),
            Cube((x + 0.25 * sx, -0.75, -4.25), (0.5, 0.5, 4.5), m),
            Cube((x + 0.25 * sx, 1.25, -4.25), (0.5, 0.25, 4.5), m),
            Cube((x, 0, 0), (0.5, 1.25, 2), m),
            Cube((x, 0.25, 2), (0.5, 0.75, 2.25), m),
        ]
        n = "l" if sx < 0 else "r"
        for j, (at, tall, lean, size) in enumerate(((1.85, 3.9, 17, 1.0), (3.55, 2.9, 19, 0.75))):
            parts.append(arch(f"arch{j}{n}", at * sx, -0.5, -4.5, tall, lean, m))
            parts.append(jewel(f"peak{j}{n}", at * sx, -0.75 - tall, -4.5, size, m, setting=0.15))
        for j, (at, tall, lean, size) in enumerate(((-3.0, 2.2, 24, 0.75), (-1.35, 1.6, 28, 0.6), (0.1, 1.1, 34, 0.5))):
            parts.append(arch(f"wing{j}{n}", 4.6 * sx, -0.5, at, tall, lean, m, turn=90))
            parts.append(jewel(f"tip{j}{n}", 4.6 * sx, -0.7 - tall, at, size, m, setting=0.12, turn=90))
        parts.append(jewel(f"drop{n}", 1.9 * sx, -1.4, -4.75, 1.1, m, setting=0.25))
        parts.append(jewel(f"bud{n}", 3.55 * sx, -1.0, -4.75, 0.75, m, setting=0.2))
        parts.append(jewel(f"clasp{n}", 2.75 * sx, 0.6, 4.65, 0.6, m, setting=0.15))
    parts.append(arch("arch", 0, -0.5, -4.5, 5.25, 14, m))
    parts.append(jewel("peak", 0, -6.1, -4.5, 1.25, m, setting=0.25))
    parts.append(jewel("heart", 0, -2.1, -4.75, 2.25, m, setting=0.35))
    parts.append(jewel("clasp", 0, 0, 4.65, 1.25, m, setting=0.25))
    for i, (x, y, z, size, bob) in enumerate(((0, -8.6, -4.5, 0.9, 0.5), (-3.0, -6.6, -4.25, 0.6, -0.4), (3.0, -6.6, -4.25, 0.6, -0.4), (-5.2, -4.4, -2.2, 0.5, 0.35), (5.2, -4.4, -2.2, 0.5, 0.35))):
        parts.append(jewel(f"float{i}", x, y, z, size, m, bob=bob, flex=0.6, setting=0))
    root = Part("hat", (0, -7.5, 0), (-7, 0, 0), flex=0.35, cubes=cubes, children=parts)
    return {"id": "diamond", "name": "Diamond tiara", "order": 6, "glow": False, "root": root}


def scales(color, light, glint="#8d5bd6", size=8, tall=6):
    col, hi, gl = hexrgb(color), hexrgb(light), hexrgb(glint)

    def paint(f):
        lit = LIGHT[f.name]
        for y in range(f.h):
            for x in range(f.w):
                best = None
                for row in (y // tall, y // tall - 1):
                    sx = x + (row % 2) * (size // 2)
                    u = (sx % size + 0.5) / size - 0.5
                    v = (y - row * tall + 0.5) / tall
                    reach = 1.45 - 2.4 * u * u
                    if v <= reach:
                        best = (row, sx // size, u, v, reach)
                row, cell, u, v, reach = best or (y // tall, x // size, 0.5, 0.1, 1.0)
                c = mix(scale(col, 0.78), hi, smooth(0.15, 1.35, v) * (1 - 0.9 * abs(u)))
                if v > reach - 0.22:
                    c = mix(c, hi, 0.55)
                if f.c.rng.random() < 0.04:
                    c = mix(c, gl, 0.4)
                if hash2(row * 3.7 + f.x0, cell * 9.1 + f.y0) > 0.8:
                    c = mix(c, gl, 0.26)
                f.put(x, y, scale(c, lit))
        for x in range(f.w):
            f.shade(x, f.h - 1, 0.72)
    return paint


def horn_tone(k):
    dark, mid, tip = hexrgb("#2b2533"), hexrgb("#6d6279"), hexrgb("#efe6f2")
    return mix(dark, mid, k / 0.55) if k < 0.55 else mix(mid, tip, (k - 0.55) / 0.45)


def keratin(k0, k1, veins=False):
    glow_col, hot = hexrgb("#a62bff"), hexrgb("#f6c4ff")

    def paint(f):
        lit = LIGHT[f.name]
        crack = f.c.rng.randrange(1, max(2, f.w - 1))
        for y in range(f.h):
            k = k1 + (k0 - k1) * (y / max(1, f.h - 1)) if f.name not in ("up", "down") else (k1 if f.name == "up" else k0)
            crack = max(1, min(f.w - 2, crack + f.c.rng.choice((-1, 0, 1))))
            for x in range(f.w):
                u = (x + 0.5) / f.w
                streak = 0.94 + 0.12 * hash2(x * 1.3 + f.x0, 2.2)
                c = scale(horn_tone(k), lit * streak * (1.16 - 0.5 * abs(u - 0.36)) * (0.97 + 0.06 * f.c.rng.random()))
                if veins and f.name not in ("up", "down") and f.w > 4:
                    if x == crack:
                        c = hot
                    elif abs(x - crack) == 1:
                        c = mix(c, glow_col, 0.75)
                f.put(x, y, c)
    return paint


def growth_ring(k):
    def paint(f):
        for y in range(f.h):
            for x in range(f.w):
                g = 1.32 if y == 0 and f.name != "down" else 0.72
                if f.name == "up":
                    g = 1.12
                f.put(x, y, scale(horn_tone(k), LIGHT[f.name] * g * (0.97 + 0.06 * f.c.rng.random())))
    return paint


def dragon_eye(f):
    hot, mid, rim = hexrgb("#ffe3ff"), hexrgb("#e15bff"), hexrgb("#6d12a8")
    for y in range(f.h):
        for x in range(f.w):
            e = min(x, y, f.w - 1 - x, f.h - 1 - y)
            c = rim if e == 0 else mid
            if e >= 1 and abs(x - (f.w - 1) / 2) < f.w * 0.22:
                c = hot
            f.put(x, y, c)


def horn_chain(side):
    widths = [3.0, 2.75, 2.5, 2.25, 1.75, 1.25, 0.75, 0.5]
    lengths = [2.0, 2.25, 2.25, 2.25, 2.0, 2.0, 1.75, 1.25]
    bends = [(0, 0), (-8, -9), (-10, -13), (-10, -15), (-4, -14), (6, -10), (12, -6), (12, -4)]
    n = len(widths)
    child = None
    for i in reversed(range(n)):
        w, h = widths[i], lengths[i]
        cubes = [Cube((-w / 2, -h, -w / 2), (w, h, w), keratin(i / n, (i + 1) / n, veins=i < 3))]
        if 0 < i < 6:
            cubes.append(Cube((-w / 2 - 0.25, -0.5, -w / 2 - 0.25), (w + 0.5, 0.5, w + 0.5), growth_ring(i / n + 0.08)))
        bx, bz = bends[i]
        child = Part(f"horn{i}", (0, 0.5 - lengths[i - 1] if i else 0, 0), (bx, 0, bz * side), flex=0.05 * i, cubes=cubes, children=[child] if child else [])
    return child


def horns():
    hide = scales("#211b2b", "#5a4d6c")
    fin = keratin(0.35, 0.75)
    cubes = [
        Cube((-4.5, -0.75, -4.25), (9, 1.75, 8.75), hide),
        Cube((-3.5, -1.25, -3.5), (7, 0.5, 7), hide),
        Cube((-4.75, 0.5, -4.75), (9.5, 1, 0.75), hide),
        Cube((-1, -0.5, -5), (2, 2.5, 0.75), hide),
        Cube((-0.5, 0.25, -5.25), (1, 1, 0.5), gem("#c04dff")),
        Cube((-3.75, 0.75, 4.25), (7.5, 2, 0.75), hide),
        Cube((-2.5, 2.75, 4.25), (5, 1.5, 0.5), hide),
    ]
    for sx in (-1, 1):
        cubes += [
            Cube((4.25 if sx > 0 else -4.75, 0.5, -4), (0.5, 1.75, 7.5), hide),
            Cube((4.25 if sx > 0 else -4.75, 2.25, -0.5), (0.5, 1.5, 3.5), hide),
        ]
    fins = [(-3.4, 1.25, 1.0), (-1.5, 1.75, 1.25), (0.6, 2.0, 1.25), (2.7, 1.5, 1.0)]
    parts = []
    for i, (z, h, d) in enumerate(fins):
        parts.append(Part(f"fin{i}", (0, -1.0, z), (-22, 0, 0), cubes=[
            Cube((-0.375, -h, -d / 2), (0.75, h, d), fin),
            Cube((-0.25, -h - 0.75, -d / 2 + 0.25), (0.5, 0.75, d * 0.5), keratin(0.7, 1.0)),
        ]))
    for sx in (-1, 1):
        n = "l" if sx < 0 else "r"
        main = horn_chain(sx)
        main.name = f"horn{n}"
        main.pivot = (3.1 * sx, 0.25, -1.25)
        main.rot = (-14, 0, 62 * sx)
        parts.append(main)
        parts.append(Part(f"eye{n}", (2.6 * sx, 1.0, -5), (0, 0, -16 * sx), cubes=[
            Cube((-1.25, -0.5, -0.25), (2.5, 1, 0.75), dragon_eye),
            Cube((-1.5, -1.0, -0.75), (3, 0.5, 1), hide),
            Cube((0.75 if sx > 0 else -1.75, -1.25, -0.5), (1, 0.5, 0.75), hide),
        ]))
        parts.append(Part(f"spur{n}", (4.25 * sx, 1.5, 2.25), (-48, 0, 58 * sx), flex=0.15, cubes=[
            Cube((-0.75, -1.5, -0.75), (1.5, 1.75, 1.5), keratin(0.2, 0.5)),
            Cube((-0.5, -2.75, -0.5), (1, 1.25, 1), keratin(0.5, 0.8)),
            Cube((-0.25, -3.75, -0.25), (0.5, 1, 0.5), keratin(0.8, 1.0)),
        ]))
    root = Part("hat", (0, -8, 0), (0, 0, 0), flex=0.3, cubes=cubes, children=parts)
    return {"id": "horns", "name": "Dragon horns", "order": 7, "glow": False, "root": root}


def smooth(a, b, x):
    t = max(0.0, min(1.0, (x - a) / (b - a)))
    return t * t * (3 - 2 * t)


def hash2(s, t):
    v = math.sin(s * 12.9898 + t * 78.233) * 43758.5453
    return v - math.floor(v)


def seg_dist(p, a, b):
    ax, ay = a
    bx, by = b
    px, py = p
    dx, dy = bx - ax, by - ay
    k = max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)))
    return math.hypot(px - ax - dx * k, py - ay - dy * k), k


def inside(poly, x, y):
    hit = False
    j = len(poly) - 1
    for i in range(len(poly)):
        xi, yi = poly[i]
        xj, yj = poly[j]
        if (yi > y) != (yj > y) and x < (xj - xi) * (y - yi) / (yj - yi) + xi:
            hit = not hit
        j = i
    return hit


def ellipse(cx, cy, rx, ry, tilt):
    c, sn = math.cos(tilt), math.sin(tilt)

    def level(s, t):
        dx, dy = s - cx, t - cy
        u = dx * c + dy * sn
        v = -dx * sn + dy * c
        return (u / rx) ** 2 + (v / ry) ** 2
    return level


SPAN = 17
INNER = 7
TALL = 17


def wing_plane(shape, side, s0, w, h):
    def paint(f):
        if f.name != "south":
            return
        for py in range(f.h):
            for px in range(f.w):
                lx = 1 - (px + 0.5) / f.w
                if side < 0:
                    lx = 1 - lx
                c = shape(s0 + lx * w, (py + 0.5) / f.h * h)
                if c is not None:
                    f.put(px, py, c[:3], c[3] if len(c) > 3 else 255)
    return paint


def angel_top(s):
    if s < 7.5:
        return 5.0 - 4.5 * math.sin(s / 7.5 * math.pi / 2)
    return 0.5 + 5.5 * ((s - 7.5) / 9.5) ** 1.6


def angel_bottom(s):
    if s < 11:
        return 11 + 5.8 * math.sin(s / 11 * math.pi / 2)
    return 16.8 - 9.8 * ((s - 11) / 6) ** 1.5


def angel_shape(s, t):
    top = angel_top(s)
    a = math.atan2(s - 2.5, t + 5)
    k = a / 0.075
    fr = k - math.floor(k)
    e = abs(fr - 0.5) * 2
    bottom = angel_bottom(s) - 1.1 * e * e
    if t < top or t > bottom or s > SPAN:
        return None
    col = (250, 248, 255)
    col = scale(col, 1 - 0.14 * e * e - 0.05 * t / TALL)
    tipness = smooth(bottom - 2.5, bottom, t)
    col = mix(col, (222, 214, 250), 0.45 * tipness)
    if e > 0.86:
        col = mix(col, (196, 188, 232), 0.7)
    elif e < 0.09 and t > top + 2.5:
        col = mix(col, (214, 208, 240), 0.55)
    if t - top < 0.75:
        col = mix((255, 246, 222), (255, 226, 160), 1 - (t - top) / 0.75)
    return col


def angel_coverts(s, t):
    top = angel_top(s)
    rel = t - top
    depth = 6.2 - 3.2 * s / SPAN
    if rel < 0 or s > SPAN - 0.4:
        return None
    row = math.floor(rel / 1.5)
    q = (s + (row % 2) * 0.85) / 1.7
    fq = q - math.floor(q)
    ry = rel / 1.5 - row
    curve = 0.32 * (2 * abs(fq - 0.5)) ** 2
    if rel > depth - curve * 1.5:
        return None
    col = scale((255, 253, 255), 1 - 0.12 * ry * ry)
    if ry > 1 - curve:
        col = (206, 199, 236)
    if rel < 0.75:
        col = mix((255, 246, 222), (255, 226, 160), 1 - rel / 0.75)
    return col


def dragon_top(s):
    if s < 7.5:
        return 4.5 - 3.8 * math.sin(s / 7.5 * math.pi / 2)
    return 0.7 + 5.3 * ((s - 7.5) / 9.5) ** 1.3


WRIST = (7.5, 0.9)
FINGERS = [(15.6, 11.6), (12.6, 15.6), (8.6, 16.9)]
SHOULDER = (0.0, 12.6)


def dragon_outline():
    pts = [(0.0, 4.5)]
    for i in range(1, 41):
        x = SPAN * i / 40
        pts.append((x, dragon_top(x)))
    chain = [(SPAN, dragon_top(SPAN))] + FINGERS + [SHOULDER]
    for a, b in zip(chain, chain[1:]):
        mx, my = (a[0] + b[0]) / 2, (a[1] + b[1]) / 2
        cx, cy = mx + (WRIST[0] - mx) * 0.3, my + (WRIST[1] - my) * 0.3
        for i in range(1, 17):
            k = i / 16
            pts.append(((1 - k) ** 2 * a[0] + 2 * (1 - k) * k * cx + k * k * b[0], (1 - k) ** 2 * a[1] + 2 * (1 - k) * k * cy + k * k * b[1]))
    return pts


DRAGON = dragon_outline()


def dragon_shape(s, t):
    if not inside(DRAGON, s, t):
        return None
    edge = min(math.hypot(s - x, t - y) for x, y in DRAGON)
    bone = t - dragon_top(s) < 0.85
    shade = 0.0
    for f in FINGERS:
        d, k = seg_dist((s, t), WRIST, f)
        width = 0.55 - 0.3 * k
        if d < width:
            bone = True
            shade = d / width
        for off in (-0.22, 0.24):
            ang = math.atan2(f[1] - WRIST[1], f[0] - WRIST[0]) + off
            start = (WRIST[0] + (f[0] - WRIST[0]) * 0.45, WRIST[1] + (f[1] - WRIST[1]) * 0.45)
            end = (start[0] + math.cos(ang) * 6, start[1] + math.sin(ang) * 6)
            vd, _ = seg_dist((s, t), start, end)
            if vd < 0.13 and not bone:
                return (112, 18, 40)
    for f in FINGERS:
        if math.hypot(s - f[0], t - f[1]) < 0.45:
            return (236, 226, 204)
    if math.hypot(s - WRIST[0], t - WRIST[1] + 0.2) < 0.55:
        return (236, 226, 204)
    if bone:
        return mix((96, 50, 56), (44, 18, 24), shade if shade else min(1.0, (t - dragon_top(s)) / 0.85))
    near = min(seg_dist((s, t), WRIST, f)[0] for f in FINGERS)
    near = min(near, t - dragon_top(s))
    col = mix((104, 14, 34), (214, 48, 66), smooth(0.2, 2.8, near))
    col = mix(col, (70, 8, 24), 0.35 * t / TALL)
    if edge < 0.35:
        col = mix(col, (60, 10, 22), 0.6)
    return col


FORE = ellipse(9.0, 4.8, 8.6, 4.6, -0.32)
HIND = ellipse(5.6, 11.2, 5.8, 4.6, 0.45)
SPOTS = [(15.2, 1.6), (16.4, 3.2), (13.4, 0.9), (16.6, 5.0)]


def butterfly_shape(s, t):
    lf, lh = FORE(s, t), HIND(s, t)
    lv = min(lf, lh)
    if lv >= 1:
        return None
    r = math.hypot(s, t - 7) / SPAN
    col = mix((22, 34, 130), (40, 132, 255), smooth(0.0, 0.45, r))
    col = mix(col, (150, 236, 255), smooth(0.4, 0.8, r))
    if lh < lf:
        col = mix(col, (126, 82, 255), 0.35)
    glint = math.sin(r * 26 + s * 0.4)
    if glint > 0.8:
        col = mix(col, (220, 250, 255), 0.2)
    a = math.atan2(t - 7, s)
    k = a / 0.17
    if abs(k - math.floor(k) - 0.5) < 0.06 and r > 0.12:
        col = mix(col, (16, 24, 80), 0.75)
    if lv > 0.8:
        col = (18, 14, 34)
        for x, y in SPOTS:
            if math.hypot(s - x, t - y) < 0.42:
                col = (250, 250, 255)
    eye = math.hypot(s - 6.6, t - 12.6)
    if eye < 1.25:
        col = (255, 196, 64) if eye > 0.7 else ((18, 14, 34) if eye > 0.3 else (255, 255, 255))
    return col


UPPER = ellipse(8.8, 4.2, 8.8, 3.3, -0.38)
LOWER = ellipse(6.8, 9.6, 7.2, 2.7, 0.42)


def fairy_shape(s, t):
    lv = min(UPPER(s, t), LOWER(s, t))
    if lv >= 1:
        return None
    u = s / SPAN
    col = mix((255, 150, 215), (180, 140, 255), smooth(0.0, 0.55, u))
    col = mix(col, (120, 245, 225), smooth(0.5, 1.0, u))
    alpha = 110 + int(70 * lv)
    a = math.atan2(t - 6.5, s)
    k = a / 0.14
    if abs(k - math.floor(k) - 0.5) < 0.07 and s > 1.5:
        col = mix(col, (255, 255, 255), 0.45)
        alpha = 190
    if lv > 0.84:
        col = mix(col, (255, 255, 255), 0.55)
        alpha = 235
    h = hash2(math.floor(s * 4), math.floor(t * 4))
    if h < 0.018:
        col, alpha = (255, 255, 255), 255
    return (*col, alpha)


def wing_set(wid, name, order, glow, effect, shape, covert=None, tall=TALL, top=-4):
    sides = []
    for side, nm in ((1, "left"), (-1, "right")):
        x_in = 0 if side > 0 else -INNER
        x_tip = 0 if side > 0 else -(SPAN - INNER)
        inner = [Cube((x_in, top, 0), (INNER, tall, 0), wing_plane(shape, side, 0, INNER, tall))]
        outer = [Cube((x_tip, top, 0), (SPAN - INNER, tall, 0), wing_plane(shape, side, INNER, SPAN - INNER, tall))]
        if covert:
            inner.append(Cube((x_in, -4, 0.35), (INNER, 7, 0), wing_plane(covert, side, 0, INNER, 7)))
            outer.append(Cube((x_tip, -4, 0.35), (SPAN - INNER, 7, 0), wing_plane(covert, side, INNER, SPAN - INNER, 7)))
        tip = Part(f"{nm}_tip", (INNER * side, 0, 0), cubes=outer)
        sides.append(Part(nm, (1.25 * side, 0, 0), cubes=inner, children=[tip]))
    root = Part("wings", (0, 1.5, 2.4), children=sides)
    return {"id": wid, "name": name, "order": order, "glow": glow, "double": True, "effect": effect, "root": root}


def cell_hash(x, y, seed=0):
    h = (math.floor(x * 4) * 374761393 + math.floor(y * 4) * 668265263 + seed * 1274126177) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 1103515245) & 0xFFFFFFFF
    h = ((h ^ (h >> 16)) * 2654435761) & 0xFFFFFFFF
    return (h ^ (h >> 15)) / 0xFFFFFFFF


def noise2(x, y, seed=0.0):
    x0, y0 = math.floor(x), math.floor(y)
    fx, fy = smooth(0, 1, x - x0), smooth(0, 1, y - y0)
    a, b = hash2(x0 + seed, y0 + seed * 1.7), hash2(x0 + 1 + seed, y0 + seed * 1.7)
    c, d = hash2(x0 + seed, y0 + 1 + seed * 1.7), hash2(x0 + 1 + seed, y0 + 1 + seed * 1.7)
    return (a + (b - a) * fx) * (1 - fy) + (c + (d - c) * fx) * fy


def clouds(x, y, seed=0.0):
    return noise2(x, y, seed) * 0.55 + noise2(x * 2.1, y * 2.1, seed + 5) * 0.3 + noise2(x * 4.3, y * 4.3, seed + 11) * 0.15


def edge_dist(poly, x, y):
    return min(seg_dist((x, y), poly[i - 1], poly[i])[0] for i in range(len(poly)) if poly[i - 1] != poly[i])


def shard(angle, near, far, wide, lean=0.0):
    ax, ay = math.cos(math.radians(angle)), math.sin(math.radians(angle))
    cx, cy = 1.5, 8.5
    ring = [(near, 0.0), (near + (far - near) * 0.18, -wide * 0.62), (near + (far - near) * 0.5, -wide), (near + (far - near) * 0.8, -wide * 0.62), (far, lean),
            (near + (far - near) * 0.74, wide * 0.7), (near + (far - near) * 0.44, wide * 0.9), (near + (far - near) * 0.16, wide * 0.5)]
    return [(cx + ax * u - ay * v, cy + ay * u + ax * v) for u, v in ring]


ENDER = [shard(-30, 2.1, 16.6, 2.15, -0.6), shard(-3, 2.4, 15.0, 2.15, -0.2), shard(25, 2.4, 14.2, 2.05, 0.3), shard(54, 2.2, 12.6, 1.7, 0.7)]
SLIVERS = [shard(-16.5, 4.4, 11.0, 0.75), shard(11, 4.4, 10.4, 0.75), shard(39.5, 4.2, 9.6, 0.7)]


def shard_at(shards, s, t):
    hit = [p for p in shards if inside(p, s, t)]
    return bool(hit), min(edge_dist(p, s, t) for p in hit or shards)


def ender_void(s, t):
    hit, d = shard_at(ENDER, s, t)
    if not hit:
        return (112, 30, 220, int(110 * (1 - d / 1.0) ** 1.6)) if d < 1.0 else None
    n = clouds(s * 0.42, t * 0.42, 3.0)
    m = clouds(s * 0.36 + 9, t * 0.36, 21.0)
    out = smooth(8, 17, math.hypot(s - 1.5, t - 8.5))
    col = mix((9, 3, 24), (50, 12, 104), smooth(0.36, 0.72, n))
    col = mix(col, (10, 104, 116), 0.8 * smooth(0.5, 0.76, m))
    col = mix(col, (150, 36, 200), 0.6 * out)
    if d < 0.28:
        col = mix((206, 112, 255), (150, 48, 228), smooth(0.0, 0.28, d))
    elif d < 0.8:
        col = mix(mix(col, (92, 22, 180), 0.6), col, smooth(0.28, 0.85, d))
    return (*col, 244)


def ender_sliver(s, t):
    hit, d = shard_at(SLIVERS, s, t)
    if not hit:
        return (14, 128, 130, int(70 * (1 - d / 0.6) ** 1.6)) if d < 0.6 else None
    return (*mix((62, 196, 178), (10, 84, 96), smooth(0.0, 0.5, d)), 232)


def ender_stars(s, t):
    hit, d = shard_at(ENDER, s, t)
    if not hit or d < 0.5:
        return None
    qs, qt = math.floor(s * RES), math.floor(t * RES)
    for dx, dy, a in ((0, 0, 255), (1, 0, 150), (-1, 0, 150), (0, 1, 150), (0, -1, 150)):
        h = hash2((qs + dx) * 1.37 + 4, (qt + dy) * 2.11 - 4)
        if h < 0.018 and (a == 255 or h < 0.008):
            return (*((255, 255, 255), (150, 255, 226), (238, 170, 255), (132, 190, 255))[int(h * 1e5) % 4], a)
    return None


def ender_eye(f):
    n = f.w
    c = (n - 1) / 2
    for y in range(f.h):
        for x in range(f.w):
            r = math.hypot(x - c, y - (f.h - 1) / 2) / (n / 2)
            col = mix((120, 226, 176), (24, 142, 112), smooth(0.2, 0.75, r))
            col = mix(col, (8, 66, 72), smooth(0.7, 1.15, r))
            if abs(x - c) < 1.1 - 0.9 * abs(y - (f.h - 1) / 2) / (f.h / 2) and r < 0.8:
                col = (6, 22, 30)
            if x < c - 1 and y < c - 1 and r < 0.62:
                col = mix(col, (255, 255, 255), 0.6)
            f.put(x, y, col, 255)


def ender_block(f):
    for y in range(f.h):
        for x in range(f.w):
            e = min(x, y, f.w - 1 - x, f.h - 1 - y)
            f.put(x, y, (146, 52, 214) if e == 0 else mix((40, 6, 92), (92, 24, 168), f.c.rng.random()), 240)


def ender_wings():
    wing = wing_set("ender", "Ender wings", 4, True, "glitter", ender_void, tall=21, top=-5)
    bits = []
    for (angle, far, turn), sizes in zip(((-31.5, 16.6, 0.5), (-3.5, 15.0, -0.5), (26, 14.2, 0.5), (56.5, 12.6, -0.5)), ((0.5,), (0.75, 0.5), (0.75, 0.5), (0.5,))):
        for i, size in enumerate(sizes):
            r = far + 0.9 + i * 1.1
            bits.append((1.5 + r * math.cos(math.radians(angle)), 8.5 + r * math.sin(math.radians(angle)), turn * (i + 1), size))
    for part in wing["root"].children:
        side = 1 if part.name == "left" else -1
        tip = part.children[0]
        x_in, x_tip = (0, 0) if side > 0 else (-INNER, -(SPAN - INNER))
        for z, shape in ((0.75, ender_stars), (-0.75, ender_sliver)):
            part.cubes.append(Cube((x_in, -5, z), (INNER, 21, 0), wing_plane(shape, side, 0, INNER, 21)))
            tip.cubes.append(Cube((x_tip, -5, z), (SPAN - INNER, 21, 0), wing_plane(shape, side, INNER, SPAN - INNER, 21)))
        part.cubes.append(Cube((0.25 if side > 0 else -2.75, 2.25, -1.0), (2.5, 2.5, 2.5), ender_eye))
        for x, y, z, size in bits:
            at = round((x - INNER) * side - size / 2, 2)
            tip.cubes.append(Cube((at, round(y - 5 - size / 2, 2), round(z - size / 2, 2)), (size, size, size), ender_block))
    return wing


def plate(k=0.0, heat=0.0, trim=None):
    dark, mid, light = hexrgb("#2b2426"), hexrgb("#4d4447"), hexrgb("#8a7c7e")
    ember, hot = hexrgb("#ff6a14"), hexrgb("#ffe08a")
    edge = hexrgb(trim) if trim else None

    def paint(f):
        lit = LIGHT[f.name]
        vein = f.c.rng.randrange(1, max(2, f.w - 1))
        for y in range(f.h):
            if f.c.rng.random() < 0.55:
                vein = max(1, min(f.w - 2, vein + f.c.rng.choice((-1, 1))))
            for x in range(f.w):
                n = clouds((f.x0 + x) * 0.21, (f.y0 + y) * 0.13, 7.0)
                c = mix(dark, mid, smooth(0.25, 0.7, n))
                c = mix(c, light, 0.55 * smooth(0.6, 0.85, n))
                c = scale(c, 1.0 + k)
                if f.w > 2 and f.h > 2:
                    if x == 0 or y == 0:
                        c = mix(c, light, 0.6)
                    elif x == f.w - 1 or y == f.h - 1:
                        c = scale(c, 0.55)
                if edge and f.w > 2 and (x < 1 or x >= f.w - 1):
                    c = scale(edge, 1.1 - 0.35 * y / max(1, f.h))
                if heat and f.name in ("north", "south") and f.w > 4:
                    near = heat * (1 - y / f.h)
                    if x == vein and hash2(y * 0.31, f.x0) < near * 1.5:
                        c = hot
                    elif abs(x - vein) == 1 and hash2(y * 0.31, f.x0) < near * 1.5:
                        c = mix(c, ember, 0.85)
                f.put(x, y, scale(c, lit * (0.96 + 0.08 * f.c.rng.random())))
    return paint


def blade(name, x, y, z, angle, length, width, k, heat, trim=None):
    rows = [(0.62, 1.0), (0.24, 0.6), (0.14, 0.25)] if trim else [(0.5, 1.0), (0.24, 0.82), (0.16, 0.5), (0.1, 0.2)]
    cubes = []
    at = 0.0
    for i, (part, wide) in enumerate(rows):
        h = max(0.5, round(length * part * 4) / 4)
        w = max(0.25, round(width * wide * 4) / 4)
        d = 0.5 if i < 2 else 0.25
        cubes.append(Cube((-w / 2, at, -d / 2), (w, h, d), plate(k + 0.05 * i, heat if i == 0 else 0, trim if i == 0 else None)))
        at += h
    if not trim:
        cubes.append(Cube((-0.25, 0, 0.25), (0.5, round(length * 0.62 * 4) / 4, 0.25), plate(k + 0.45)))
    return Part(name, (x, y, z), (0, 0, angle), cubes=cubes)


def netherite_wings():
    g = gold()
    sides = []
    for side, nm in ((1, "left"), (-1, "right")):
        def box(x, y, z, w, h, d, paint, side=side):
            return Cube((x if side > 0 else -x - w, y, z), (w, h, d), paint)
        core = glow("#ff6a14")
        inner = [
            box(-0.25, -2.0, -0.75, 7.5, 1.75, 1.5, plate(0.1)),
            box(0.5, -2.25, -1, 0.75, 2.25, 2, g),
            box(3.25, -2.25, -1, 0.5, 2.25, 2, g),
            box(5.5, -3, -1.25, 2.75, 3, 2.5, plate(0.25)),
            box(6.125, -2.375, 1.0, 1.5, 1.75, 0.5, core),
            box(5.875, -2.625, 1.0, 2, 2.25, 0.375, g),
        ]
        parts = []
        for i, (x, ang, length, width) in enumerate(((1.0, 8, 7.5, 2.25), (2.75, 2, 9.0, 2.25), (4.5, -5, 10.25, 2.25))):
            parts.append(blade(f"blade{i}", x * side, -0.75, 0.3 * (i % 2), ang * side, length, width, 0.0, 0.9))
        for i, (x, ang, length) in enumerate(((1.75, 6, 4.0), (3.5, 0, 4.5), (5.25, -6, 5.0))):
            parts.append(blade(f"cover{i}", x * side, -1.0, 0.8, ang * side, length, 2.0, 0.3, 0.0, "#d99a2b"))
        outer = [
            box(0, -1.75, -0.6, 5.5, 1.5, 1.25, plate(0.15)),
            box(5.25, -1.5, -0.5, 3.0, 1.0, 1, plate(0.3)),
            box(2.75, -2, -0.85, 0.5, 2, 1.75, g),
            box(8.0, -1.25, -0.25, 1.25, 0.5, 0.5, g),
        ]
        tips = []
        for i, (x, ang, length, width) in enumerate(((0.0, -13, 11.5, 2.25), (1.4, -24, 12.0, 2.25), (2.8, -36, 12.0, 2.0), (4.2, -49, 11.25, 2.0), (5.6, -63, 10.0, 1.75), (6.9, -77, 8.5, 1.5))):
            tips.append(blade(f"blade{i}", x * side, -0.75, 0.3 * (i % 2), ang * side, length, width, 0.0, 0.8))
        for i, (x, ang, length) in enumerate(((0.75, -16, 5.0), (2.4, -31, 5.0), (4.0, -47, 4.5), (5.6, -64, 3.75))):
            tips.append(blade(f"cover{i}", x * side, -1.0, 0.8, ang * side, length, 1.75, 0.3, 0.0, "#d99a2b"))
        tip = Part(f"{nm}_tip", (INNER * side, -1.5, 0), (0, 0, 10 * side), cubes=outer, children=tips)
        sides.append(Part(nm, (1.25 * side, 0, 0), cubes=inner, children=parts + [tip]))
    root = Part("wings", (0, 1.5, 2.6), children=sides)
    return {"id": "netherite", "name": "Netherite wings", "order": 5, "glow": False, "double": False, "effect": "embers", "root": root}


def wings():
    return [
        wing_set("angel", "Angel wings", 0, False, "feathers", angel_shape, angel_coverts),
        wing_set("dragon", "Dragon wings", 1, False, "embers", dragon_shape),
        wing_set("butterfly", "Morpho wings", 2, False, "shimmer", butterfly_shape),
        wing_set("fairy", "Fairy wings", 3, True, "glitter", fairy_shape),
        ender_wings(),
        netherite_wings(),
    ]


TAU = math.pi * 2


def ring_at(r, r0, width):
    return max(0.0, 1 - abs(r - r0) / width) ** 1.6


def halo_at(r, r0, width):
    return max(0.0, 1 - abs(r - r0) / width) ** 3


def rune_band(r, a, r0, r1, cells, seed):
    if r < r0 or r > r1:
        return 0.0
    k = a / TAU * cells
    cell = math.floor(k)
    u = k - cell
    v = (r - r0) / (r1 - r0)
    h = hash2(cell * 3.1 + seed, seed * 1.7)
    if u < 0.12 or u > 0.88 or v < 0.15 or v > 0.85:
        return 0.0
    kind = int(h * 6)
    if kind == 0:
        hit = abs(u - 0.5) < 0.09 or abs(v - 0.5) < 0.12
    elif kind == 1:
        hit = abs(u - 0.3) < 0.08 or abs(u - 0.7) < 0.08 or v > 0.72
    elif kind == 2:
        hit = abs(abs(u - 0.5) * 1.6 - (1 - v) * 0.8) < 0.13
    elif kind == 3:
        hit = abs(math.hypot(u - 0.5, (v - 0.5) * 1.2) - 0.3) < 0.09
    elif kind == 4:
        hit = abs(u - 0.5) < 0.08 or (abs(v - 0.25) < 0.1 and u > 0.25) or (abs(v - 0.75) < 0.1 and u < 0.75)
    else:
        hit = abs(u - v) < 0.12 or abs(u - (1 - v)) < 0.12
    return 0.95 if hit else 0.0


def spikes(r, a, n, r0, r1, width, offset=0.0):
    k = (a / TAU * n + offset) % 1
    d = abs(k - 0.5) * 2
    reach = r0 + (r1 - r0) * max(0.0, 1 - d / width)
    if r < r0 or r > reach:
        return 0.0
    return 0.85 + 0.15 * (1 - (r - r0) / max(0.01, reach - r0))


def petal(r, a, n, r0, length, fat, offset=0.0):
    k = (a / TAU * n + offset) % 1
    ang = (k - 0.5) * TAU / n
    x = r * math.cos(ang) - r0
    y = r * math.sin(ang)
    if x < 0 or x > length:
        return 0.0
    half = fat * math.sin(x / length * math.pi) ** 0.8
    if abs(y) > half:
        return 0.0
    edge = 1 - abs(y) / max(0.01, half)
    return 0.45 + 0.55 * (1 - edge) ** 2 + 0.25 * (1 - x / length)


def snowflake(r, a, arm_len, r_in=0.0):
    k = (a / TAU * 6) % 1
    ang = (k - 0.5) * TAU / 6
    x = r * math.cos(ang)
    y = abs(r * math.sin(ang))
    if x < r_in or x > arm_len:
        return 0.0
    if y < 0.28:
        return 1.0
    for b in (0.45, 0.7):
        bx = arm_len * b
        if x > bx:
            t = x - bx
            if abs(y - t * 0.9) < 0.26 and t < arm_len * (0.3 if b < 0.6 else 0.2):
                return 0.9
    return 0.0


def spiral(r, a, arms, twist, width, r0, r1):
    if r < r0 or r > r1:
        return 0.0
    k = (a + math.log(r + 0.5) * twist) / TAU * arms
    d = abs((k % 1) - 0.5) * 2
    fade = math.sin((r - r0) / (r1 - r0) * math.pi)
    return max(0.0, 1 - d / width) ** 1.3 * fade


def aura_plane(fn, hot, mid, cold):
    def paint(f):
        if f.name != "up":
            return
        size = f.w / RES
        for py in range(f.h):
            for px in range(f.w):
                x = (px + 0.5) / RES - size / 2
                z = (py + 0.5) / RES - size / 2
                r = math.hypot(x, z)
                a = math.atan2(z, x) % TAU
                v = min(1.0, fn(r, a))
                if v <= 0.02:
                    continue
                col = mix(cold, mid, min(1.0, v * 1.6)) if v < 0.62 else mix(mid, hot, (v - 0.62) / 0.38)
                f.put(px, py, col, int(255 * min(1.0, v * 1.15)))
    return paint


def disc_fn(size):
    def fn(r, a):
        t = r / size
        if t > 1:
            return 0.0
        return 0.38 * (1 - t) ** 1.8 + 0.22 * halo_at(r, size * 0.82, size * 0.16)
    return fn


def charm(core, hot):
    def paint(f):
        for y in range(f.h):
            for x in range(f.w):
                cx, cy = (x + 0.5) / f.w - 0.5, (y + 0.5) / f.h - 0.5
                d = max(abs(cx), abs(cy)) * 2
                f.put(x, y, mix(hot, core, min(1.0, d ** 1.2 * 1.15)), 255)
    return paint


def aura_set(aid, name, order, effect, palette, outer, inner, charm_paint, charm_size=(2, 2, 2), charm_rot=(45, 45, 0)):
    hot, mid, cold = (hexrgb(c) for c in palette)
    w, h, d = charm_size
    charms = []
    for i in range(3):
        ang = i * TAU / 3
        charms.append(Part(f"charm{i}", (round(11 * math.cos(ang), 2), 0, round(11 * math.sin(ang), 2)), rot=charm_rot,
                           cubes=[Cube((-w / 2, -h / 2, -d / 2), charm_size, charm_paint)]))
    root = Part("aura", (0, 23.8, 0), children=[
        Part("disc", (0, 0, 0), cubes=[Cube((-14, 0, -14), (28, 0, 28), aura_plane(disc_fn(14), mid, mid, cold))]),
        Part("ring", (0, -0.06, 0), cubes=[Cube((-12, 0, -12), (24, 0, 24), aura_plane(outer, hot, mid, cold))]),
        Part("inner", (0, -0.12, 0), cubes=[Cube((-7, 0, -7), (14, 0, 14), aura_plane(inner, hot, mid, cold))]),
        Part("orbit", (0, -15, 0), children=charms),
    ])
    return {"id": aid, "name": name, "order": order, "glow": True, "double": True, "effect": effect, "tex_w": 128, "root": root}


def celestial_outer(r, a):
    return max(ring_at(r, 11.1, 0.35), ring_at(r, 9.0, 0.3), rune_band(r, a, 9.25, 10.85, 28, 3.0),
               spikes(r, a, 8, 11.1, 12.0, 0.18), halo_at(r, 10, 2.6) * 0.3)


def celestial_inner(r, a):
    return max(ring_at(r, 6.6, 0.3), spikes(r, a, 4, 0.5, 6.4, 0.12), spikes(r, a, 4, 0.5, 4.4, 0.1, 0.5),
               ring_at(r, 2.2, 0.25), halo_at(r, 0, 2.5) * 0.5)


def inferno_outer(r, a):
    tongue = 9.4 + 2.3 * abs(math.sin(a * 7)) ** 2 + 0.6 * math.sin(a * 19)
    body = 0.0
    if 8.6 < r < tongue:
        body = 0.55 + 0.45 * (1 - (r - 8.6) / (tongue - 8.6))
    return max(body * 0.9, ring_at(r, 8.6, 0.45), halo_at(r, 9.6, 2.4) * 0.35)


def inferno_inner(r, a):
    return max(ring_at(r, 6.3, 0.35), spiral(r, a, 5, 2.2, 0.22, 1.0, 6.2) * 0.9, halo_at(r, 0, 3) * 0.55)


def frost_outer(r, a):
    k = (a / TAU * 6) % 1
    hexr = 10.6 * math.cos(math.pi / 6) / math.cos((k - 0.5) * TAU / 6)
    return max(ring_at(r, hexr, 0.32), ring_at(r, hexr - 1.2, 0.2) * 0.7, spikes(r, a, 6, hexr, 12, 0.14, 0.5),
               spikes(r, a, 12, hexr - 1.1, hexr - 0.2, 0.25) * 0.6, halo_at(r, 10, 2.5) * 0.3)


def frost_inner(r, a):
    return max(snowflake(r, a, 6.4, 0.9), ring_at(r, 1.2, 0.3), halo_at(r, 0, 2.5) * 0.45)


def void_outer(r, a):
    return max(ring_at(r, 11.2, 0.3), spiral(r, a, 6, 3.2, 0.3, 7.0, 11.0), rune_band(r, a, 9.6, 10.9, 22, 9.0) * 0.8,
               halo_at(r, 9, 3) * 0.35)


def void_inner(r, a):
    eye = 0.0
    if r < 2.4:
        eye = 0.25 + 0.75 * (r / 2.4) ** 3
    return max(ring_at(r, 6.5, 0.3), ring_at(r, 3.4, 0.4), spiral(r, a, 3, -2.5, 0.25, 3.6, 6.3), eye)


def sakura_outer(r, a):
    return max(petal(r, a, 10, 8.2, 3.6, 0.95), ring_at(r, 8.2, 0.3), ring_at(r, 11.6, 0.22) * 0.6, halo_at(r, 9.8, 2.4) * 0.3)


def sakura_inner(r, a):
    return max(petal(r, a, 5, 0.6, 5.6, 1.7), ring_at(r, 6.6, 0.25), halo_at(r, 0, 1.4) * 0.9)


def spirit_outer(r, a):
    wisp = 0.0
    for i in range(4):
        wisp = max(wisp, spiral(r, a + i * 0.3, 8, 1.6 + i * 0.2, 0.14, 8.0, 11.8) * (1 - i * 0.18))
    return max(ring_at(r, 9.2, 0.35), wisp, halo_at(r, 9.6, 2.6) * 0.35)


def spirit_inner(r, a):
    return max(ring_at(r, 6.4, 0.3), ring_at(r, 4.6, 0.2) * 0.6, spikes(r, a, 6, 0.8, 4.4, 0.16), halo_at(r, 0, 2.2) * 0.5)


def floor_plane(fn):
    def paint(f):
        if f.name != "up":
            return
        size = f.w / RES
        for py in range(f.h):
            for px in range(f.w):
                c = fn((px + 0.5) / RES - size / 2, (py + 0.5) / RES - size / 2)
                if c is not None and c[3] > 4:
                    f.put(px, py, c[:3], min(255, int(c[3])))
    return paint


def sculk_reach(a):
    return 10.7 + 3.0 * (noise2(math.cos(a) * 1.9 + 7, math.sin(a) * 1.9 + 7, 2.0) - 0.42) + 0.6 * math.sin(a * 9 + 1.3)


def sculk_disc(x, z):
    qx, qz = math.floor(x * 2) / 2 + 0.25, math.floor(z * 2) / 2 + 0.25
    r, a = math.hypot(qx, qz), math.atan2(qz, qx)
    depth = sculk_reach(a) - r
    if depth < 0:
        soft = 70 * max(0.0, 1 + depth / 1.9) ** 2
        return (8, 92, 108, soft) if soft > 4 else None
    if depth < 0.55:
        return (11, 98, 112, 245)
    n = clouds(qx * 0.42, qz * 0.42, 6.0)
    col = mix((2, 12, 19), (7, 40, 51), smooth(0.34, 0.68, n))
    if depth < 1.1:
        col = mix(col, (10, 74, 86), 0.7)
    vein = abs(noise2(qx * 0.34 + 30, qz * 0.34 + 30, 14.0) - 0.5)
    if vein < 0.04:
        return (*mix((7, 56, 68), (15, 116, 128), smooth(0.4, 0.75, noise2(qx * 0.5, qz * 0.5, 9.0))), 245)
    patch = noise2(qx * 0.55 + 3, qz * 0.55 + 3, 17.0)
    h = cell_hash(qx, qz, 4)
    if patch > 0.68 and h > 0.6:
        return (*((104, 240, 236) if h > 0.88 else (20, 138, 150)), 248)
    return (*col, 242)


def shriek_ring(x, z):
    r, a = math.hypot(x, z), math.atan2(z, x) % TAU
    best = 0.0
    for i, (r0, span, width) in enumerate(((11.3, 0.62, 0.34), (10.3, 0.5, 0.28), (9.4, 0.4, 0.24))):
        k = (a / TAU * 3) % 1
        fade = max(0.0, 1 - abs(k - 0.5) / span * 2)
        best = max(best, max(0.0, 1 - abs(r - r0) / width) ** 1.2 * min(1.0, fade * 2.2) * (1 - 0.18 * i))
    halo = halo_at(r, 10.4, 1.9) * 0.2
    v = max(best, halo)
    if v < 0.03:
        return None
    return (*mix((5, 92, 108), (84, 226, 226), smooth(0.3, 1.0, v)), 245 * min(1.0, v * 1.2))


def warden_heart(x, z):
    r, a = math.hypot(x, z), math.atan2(z, x) % TAU
    if r > 6.9:
        return None
    if ring_at(r, 6.4, 0.4) > 0.12:
        return (*((138, 144, 112) if int(a / TAU * 64) % 4 else (70, 76, 60)), 245)
    inward = 6.2 - 2.1 * max(0.0, 1 - abs(((a / TAU * 12) % 1) - 0.5) * 2 / 0.62)
    if r > inward:
        return (*mix((168, 173, 138), (92, 98, 78), (r - inward) / 2.2), 245)
    swirl = spiral(r, a, 4, 2.4, 0.34, 0.6, 4.6)
    core = halo_at(r, 0, 3.4)
    v = max(swirl, core)
    col = mix((1, 13, 20), (12, 128, 142), smooth(0.05, 0.75, v))
    return (*mix(col, (122, 246, 240), smooth(0.75, 1.0, v)), 238)


def bone(f):
    for y in range(f.h):
        k = y / max(1, f.h - 1)
        for x in range(f.w):
            c = mix((176, 180, 146), (84, 90, 70), k)
            if x == f.w - 1:
                c = scale(c, 0.72)
            f.put(x, y, scale(c, LIGHT[f.name] * (0.94 + 0.1 * f.c.rng.random())))


def tendril(f):
    if f.name not in ("north", "south", "east", "west") or f.w < 3:
        return
    for y in range(f.h):
        k = 1 - y / (f.h - 1)
        sway = math.sin(k * 5.2) * 0.16 * k
        for x in range(f.w):
            u = (x + 0.5) / f.w - 0.5
            half = 0.34 * (1 - k) ** 0.7 + 0.1
            fork = abs(abs(u - sway) - 0.24 * smooth(0.45, 1.0, k))
            if (fork if k > 0.5 else abs(u - sway)) > (0.09 if k > 0.5 else half * 0.55):
                continue
            c = mix((3, 22, 30), (10, 74, 86), k)
            if k > 0.7:
                c = mix((14, 132, 146), (92, 234, 230), smooth(0.7, 1.0, k))
            f.put(x, y, c, 250)


def echo_shard(f):
    for y in range(f.h):
        for x in range(f.w):
            e = min(x, f.w - 1 - x)
            c = mix((3, 30, 40), (10, 82, 96), cell_hash(x, y, 5))
            if e == 0:
                c = (18, 142, 154)
            if y < 2 or y > f.h - 3:
                c = (92, 232, 228)
            f.put(x, y, c, 250)


def sculk_aura():
    aura = aura_set("sculk", "Sculk aura", 6, "spirit", ("#e9fffd", "#43e6d8", "#0b5d74"), spirit_outer, spirit_inner, echo_shard, (0.75, 2.75, 0.75), (0, 45, 0))
    disc, ring, inner, orbit = aura["root"].children
    disc.cubes[0].paint = floor_plane(sculk_disc)
    ring.cubes[0].paint = floor_plane(shriek_ring)
    inner.cubes[0].paint = floor_plane(warden_heart)
    for i, (ang, r, h, w) in enumerate(((0.35, 9.6, 5, 3), (1.25, 10.6, 3.5, 2.5), (2.2, 9.3, 4.5, 3), (3.3, 10.4, 5.5, 3), (4.1, 9.7, 3.5, 2.5), (5.0, 10.3, 5, 3), (5.85, 9.4, 4, 2.5))):
        disc.children.append(Part(f"tendril{i}", (round(r * math.cos(ang), 2), 0, round(r * math.sin(ang), 2)), (0, round(math.degrees(ang) * 1.7) % 180, 0), cubes=[
            Cube((-w / 2, -h, 0), (w, h, 0), tendril), Cube((0, -h, -w / 2), (0, h, w), tendril)]))
    for i in range(8):
        ang = i * TAU / 8
        inner.children.append(Part(f"tooth{i}", (round(6.4 * math.cos(ang), 2), 0.1, round(6.4 * math.sin(ang), 2)), (0, round(90 - math.degrees(ang)), 0), children=[
            Part("fang", (0, 0, 0), (-16 if i % 2 else -10, 0, 0), cubes=[
                Cube((-0.75, -1.25, -0.375), (1.5, 1.25, 0.75), bone), Cube((-0.5, -2.25 if i % 2 else -1.75, -0.25), (1, 1 if i % 2 else 0.5, 0.5), bone)])]))
    aura["root"].children = [disc, ring, inner, orbit]
    return aura


TIERS = [(12.0, 9.0, (176, 190, 200), (104, 120, 136)), (9.0, 6.0, (255, 184, 46), (178, 96, 10)),
         (6.0, 3.0, (36, 206, 98), (8, 108, 54)), (3.0, 0.0, (70, 226, 220), (16, 132, 146))]


def pyramid(x, z):
    m = max(abs(x), abs(z))
    if m > 12:
        v = max(0.0, 1 - (m - 12) / 2) ** 2
        return (96, 214, 255, 90 * v)
    for outer, inner, light, deep in TIERS:
        if inner <= m < outer or (inner == 0 and m < outer):
            u, w = (x % 3) / 3, (z % 3) / 3
            e = min(u, 1 - u, w, 1 - w)
            col = mix(light, deep, 0.25 + 0.55 * clouds(x * 0.9 + 40, z * 0.9 + 40, outer))
            if e < 0.09:
                col = scale(deep, 0.62)
            elif e < 0.18:
                col = mix(light, (255, 255, 255), 0.45) if (u < 0.5) == (w < 0.5) or u < 0.2 else scale(deep, 0.95)
            if outer - m < 0.3:
                return (*mix(light, (255, 255, 255), 0.65), 245)
            return (*col, 190)
    return None


def beacon_frame(x, z):
    m, n = max(abs(x), abs(z)), min(abs(x), abs(z))
    glow_v = 0.0
    if abs(m - 11.2) < 0.22:
        glow_v = 1.0
    elif abs(m - 10.2) < 0.14 and n < 8.4:
        glow_v = 0.8
    elif 10.2 < m < 11.2 and n < 8.2 and (n * 1.0) % 2.05 < 0.55:
        glow_v = 0.9
    elif m > 9.2 and n > 9.2 and m < 11.2:
        glow_v = 0.95 if max(m, n) - 9.2 < 0.3 or abs(m - n) < 0.25 else 0.35
    soft = max(0.0, 1 - abs(m - 10.9) / 1.5) ** 2 * 0.32
    v = max(glow_v, soft)
    return (*mix((40, 156, 235), (238, 255, 255), smooth(0.3, 1.0, v)), 250 * v) if v > 0.02 else None


def beacon_core(x, z):
    m, d = max(abs(x), abs(z)), abs(x) + abs(z)
    r = math.hypot(x, z)
    v = max(0.0, 1 - r / 5.5) ** 1.5 * 0.9
    if abs(d - 6.4) < 0.3 or abs(m - 6.1) < 0.2:
        v = max(v, 0.95)
    if abs(d - 4.4) < 0.18:
        v = max(v, 0.7)
    if min(abs(x), abs(z)) < 0.2 and 1.2 < m < 6.1:
        v = max(v, 0.75 * (1 - m / 9))
    return (*mix((50, 176, 240), (246, 255, 255), smooth(0.25, 0.95, v)), 250 * v) if v > 0.02 else None


def light_beam(top_alpha, low_alpha, edge):
    def paint(f):
        if f.name in ("up", "down"):
            return
        for y in range(f.h):
            k = y / max(1, f.h - 1)
            for x in range(f.w):
                u = abs((x + 0.5) / f.w - 0.5) * 2
                stream = 0.8 + 0.2 * math.sin(y * 0.21 + x * 0.9)
                a = (top_alpha + (low_alpha - top_alpha) * k ** 1.5) * stream * (edge + (1 - edge) * (u ** 3 if edge < 1 else 1))
                f.put(x, y, mix((34, 138, 226), (112, 214, 255), k), int(max(0, min(255, a))))
    return paint


def beacon_glass(f):
    for y in range(f.h):
        for x in range(f.w):
            e = min(x, y, f.w - 1 - x, f.h - 1 - y)
            if e == 0:
                f.put(x, y, (212, 250, 255), 240)
            elif x + y in (4, 5) or x + y == f.w + f.h - 6:
                f.put(x, y, (255, 255, 255), 170)
            else:
                f.put(x, y, (132, 222, 246), 60)


def beacon_light(f):
    for y in range(f.h):
        for x in range(f.w):
            e = min(x, y, f.w - 1 - x, f.h - 1 - y)
            f.put(x, y, (246, 255, 255) if e > 0 else (110, 232, 240), 255)


def obsidian(f):
    for y in range(f.h):
        for x in range(f.w):
            f.put(x, y, mix((22, 14, 38), (78, 52, 122), f.c.rng.random() ** 2), 255)


def beacon_aura():
    aura = aura_set("beacon", "Beacon aura", 7, "celestial", ("#ffffff", "#8fe8ff", "#2f8fd8"), celestial_outer, celestial_inner, beacon_glass, (3, 3, 3), (0, 0, 0))
    disc, ring, inner, orbit = aura["root"].children
    disc.cubes[0].paint = floor_plane(pyramid)
    ring.cubes[0].paint = floor_plane(beacon_frame)
    inner.cubes[0].paint = floor_plane(beacon_core)
    pillar = light_beam(0, 210, 1)
    for i, (x, z) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1))):
        ring.cubes.append(Cube((x * 10.2 - 0.5, -26, z * 10.2 - 0.5), (1, 26, 1), pillar))
        ring.cubes.append(Cube((x * 10.2 - 1.25, -18, z * 10.2 - 1.25), (2.5, 18, 2.5), light_beam(0, 84, 1)))
    inner.cubes.append(Cube((-6, -40, -6), (12, 40, 12), light_beam(0, 120, 0.3)))
    for charm_part in orbit.children:
        charm_part.cubes += [Cube((-0.75, -0.75, -0.75), (1.5, 1.5, 1.5), beacon_light), Cube((-1.25, 0.75, -1.25), (2.5, 0.5, 2.5), obsidian)]
    return aura


def auras():
    return [
        aura_set("celestial", "Celestial", 0, "celestial", ("#fffbe8", "#ffd56a", "#b07a1a"), celestial_outer, celestial_inner,
                 charm(hexrgb("#ffc94a"), hexrgb("#fffdf0")), (1.25, 1.25, 1.25)),
        aura_set("inferno", "Inferno", 1, "inferno", ("#fff2c0", "#ff8a1f", "#a11a08"), inferno_outer, inferno_inner,
                 charm(hexrgb("#ff5a12"), hexrgb("#ffe7a0")), (1.25, 1.25, 1.25)),
        aura_set("frost", "Frostbound", 2, "frost", ("#ffffff", "#9fe4ff", "#2f6fd0"), frost_outer, frost_inner,
                 charm(hexrgb("#7fd0ff"), hexrgb("#ffffff")), (0.75, 2.5, 0.75), (0, 45, 0)),
        aura_set("void", "Void", 3, "void", ("#f4d8ff", "#b04dff", "#2a0a5c"), void_outer, void_inner,
                 charm(hexrgb("#3a0e70"), hexrgb("#e0a8ff")), (1.25, 1.25, 1.25)),
        aura_set("sakura", "Sakura", 4, "sakura", ("#fff4fa", "#ff9fcf", "#c2437f"), sakura_outer, sakura_inner,
                 charm(hexrgb("#ff8cc6"), hexrgb("#fff0f7")), (1.25, 1.25, 1.25)),
        aura_set("spirit", "Soulfire", 5, "spirit", ("#e9fffd", "#43e6d8", "#0b5d74"), spirit_outer, spirit_inner,
                 charm(hexrgb("#1fc8c0"), hexrgb("#e9fffd")), (1.25, 1.25, 1.25)),
        sculk_aura(),
        beacon_aura(),
    ]


def pack(cubes, tex_w=TEX_W):
    order = sorted(cubes, key=lambda c: -(c.size[2] + c.size[1]))
    x, y, row = 0, 0, 0
    for c in order:
        w, h, d = c.size
        bw, bh = math.ceil(2 * (w + d)), math.ceil(d + h)
        if bw > tex_w:
            raise SystemExit(f"cube {c.size} is too wide for the texture")
        if x + bw > tex_w:
            x, y, row = 0, y + row, 0
        c.uv = (x, y)
        x += bw
        row = max(row, bh)
    total = y + row
    height = 16
    while height < total:
        height *= 2
    return height


def build(hat, seed):
    root = hat["root"]
    cubes = root.all_cubes()
    tex_w = hat.get("tex_w", TEX_W)
    tex_h = pack(cubes, tex_w)
    canvas = Canvas(tex_w * RES, tex_h * RES, seed)
    for c in cubes:
        w, h, d = c.size
        for name, rect in faces(c.uv[0], c.uv[1], w, h, d).items():
            c.paint(Face(canvas, name, rect))
    data = {
        "id": hat["id"],
        "name": hat["name"],
        "order": hat["order"],
        "glow": hat["glow"],
        "double": hat.get("double", False),
        "effect": hat.get("effect"),
        "texture": [tex_w, tex_h],
        "root": root.to_json(),
    }
    return data, canvas.img


def write(kind, data, img):
    hid = data["id"]
    targets = [
        (os.path.join(MOD_OUT, kind, f"{hid}.json"), os.path.join(MOD_OUT, "textures", kind, f"{hid}.png")),
        (os.path.join(APP_OUT, kind, f"{hid}.json"), os.path.join(APP_OUT, kind, f"{hid}.png")),
    ]
    for js, png in targets:
        os.makedirs(os.path.dirname(js), exist_ok=True)
        os.makedirs(os.path.dirname(png), exist_ok=True)
        with open(js, "w", encoding="utf-8", newline="\n") as fh:
            json.dump(data, fh, indent=1)
            fh.write("\n")
        img.save(png, optimize=True)


def main():
    hats = [crown(), top_hat(), wizard(), beanie(), party_hat(), halo(), tiara(), horns()]
    for kind, items in (("hats", hats), ("wings", wings()), ("auras", auras())):
        for i, item in enumerate(items):
            data, img = build(item, 7919 * (i + 1))
            write(kind, data, img)
            print(f"{kind}/{data['id']}: texture {data['texture'][0]}x{data['texture'][1]} at {RES}x")


if __name__ == "__main__":
    main()
