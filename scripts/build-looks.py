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


def wing_set(wid, name, order, glow, effect, shape, covert=None):
    sides = []
    for side, nm in ((1, "left"), (-1, "right")):
        x_in = 0 if side > 0 else -INNER
        x_tip = 0 if side > 0 else -(SPAN - INNER)
        inner = [Cube((x_in, -4, 0), (INNER, TALL, 0), wing_plane(shape, side, 0, INNER, TALL))]
        outer = [Cube((x_tip, -4, 0), (SPAN - INNER, TALL, 0), wing_plane(shape, side, INNER, SPAN - INNER, TALL))]
        if covert:
            inner.append(Cube((x_in, -4, 0.35), (INNER, 7, 0), wing_plane(covert, side, 0, INNER, 7)))
            outer.append(Cube((x_tip, -4, 0.35), (SPAN - INNER, 7, 0), wing_plane(covert, side, INNER, SPAN - INNER, 7)))
        tip = Part(f"{nm}_tip", (INNER * side, 0, 0), cubes=outer)
        sides.append(Part(nm, (1.25 * side, 0, 0), cubes=inner, children=[tip]))
    root = Part("wings", (0, 1.5, 2.4), children=sides)
    return {"id": wid, "name": name, "order": order, "glow": glow, "double": True, "effect": effect, "root": root}


def wings():
    return [
        wing_set("angel", "Angel wings", 0, False, "feathers", angel_shape, angel_coverts),
        wing_set("dragon", "Dragon wings", 1, False, "embers", dragon_shape),
        wing_set("butterfly", "Morpho wings", 2, False, "shimmer", butterfly_shape),
        wing_set("fairy", "Fairy wings", 3, True, "glitter", fairy_shape),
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
    hats = [crown(), top_hat(), wizard(), beanie(), party_hat(), halo()]
    for kind, items in (("hats", hats), ("wings", wings()), ("auras", auras())):
        for i, item in enumerate(items):
            data, img = build(item, 7919 * (i + 1))
            write(kind, data, img)
            print(f"{kind}/{data['id']}: texture {data['texture'][0]}x{data['texture'][1]} at {RES}x")


if __name__ == "__main__":
    main()
