import math
import random
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.boundsPen import BoundsPen

OUT = Path(__file__).resolve().parent
FONTS = Path("C:/Windows/Fonts")
_fonts = {}


def font(name):
    if name not in _fonts:
        t = TTFont(FONTS / name)
        _fonts[name] = (t.getGlyphSet(), t.getBestCmap(), t["head"].unitsPerEm)
    return _fonts[name]


def glyph(name, ch, size):
    gs, cmap, upm = font(name)
    g = gs[cmap[ord(ch)]]
    bp = BoundsPen(gs)
    g.draw(bp)
    s = size / upm
    x0, y0, x1, y1 = bp.bounds
    return g, s, (x0 * s, y0 * s, x1 * s, y1 * s)


def glyph_path(name, ch, size, x, base):
    gs, cmap, upm = font(name)
    g = gs[cmap[ord(ch)]]
    s = size / upm
    pen = SVGPathPen(gs)
    g.draw(TransformPen(pen, (s, 0, 0, -s, x, base)))
    return pen.getCommands()


def f(v):
    return f"{v:.2f}".rstrip("0").rstrip(".")


def ellipse_d(rx, ry):
    return f"M{f(-rx)} 0a{f(rx)} {f(ry)} 0 1 0 {f(2*rx)} 0a{f(rx)} {f(ry)} 0 1 0 {f(-2*rx)} 0Z"


def band_d(ro, ri, k):
    return ellipse_d(ro, ro * k) + ellipse_d(ri, ri * k)


class Saturn:
    def __init__(self, uid, cx, cy, r, ang=-47, ro=1.66, ri=1.3, k=0.25, gap=0.07):
        self.uid, self.cx, self.cy, self.r = uid, cx, cy, r
        self.ang, self.ro, self.ri, self.k, self.gap = ang, ro * r, ri * r, k, gap * r

    def tf(self):
        return f"translate({f(self.cx)} {f(self.cy)}) rotate({self.ang})"

    def halves(self):
        u, big = self.uid, self.r * 6
        return (
            f'<clipPath id="{u}cb" clipPathUnits="userSpaceOnUse"><rect x="{f(-big)}" y="{f(-big)}" width="{f(2*big)}" height="{f(big+self.r*0.02)}" transform="{self.tf()}"/></clipPath>'
            f'<clipPath id="{u}cf" clipPathUnits="userSpaceOnUse"><rect x="{f(-big)}" y="0" width="{f(2*big)}" height="{f(big)}" transform="{self.tf()}"/></clipPath>'
            f'<clipPath id="{u}cp" clipPathUnits="userSpaceOnUse"><circle cx="{f(self.cx)}" cy="{f(self.cy)}" r="{f(self.r)}"/></clipPath>'
        )

    def masks(self, ring_d=None, extra=0.0):
        u, big = self.uid, self.r * 6
        ring_d = ring_d or band_d(self.ro, self.ri, self.k)
        reg = f'maskUnits="userSpaceOnUse" x="{f(self.cx-big)}" y="{f(self.cy-big)}" width="{f(2*big)}" height="{f(2*big)}"'
        return (
            f'<mask id="{u}mb" {reg}><rect x="{f(self.cx-big)}" y="{f(self.cy-big)}" width="{f(2*big)}" height="{f(2*big)}" fill="#fff"/>'
            f'<circle cx="{f(self.cx)}" cy="{f(self.cy)}" r="{f(self.r+self.gap)}" fill="#000"/></mask>'
            f'<mask id="{u}mp" {reg}><rect x="{f(self.cx-big)}" y="{f(self.cy-big)}" width="{f(2*big)}" height="{f(2*big)}" fill="#fff"/>'
            f'<g clip-path="url(#{u}cf)"><path d="{ring_d}" transform="{self.tf()}" fill="#000" fill-rule="evenodd" stroke="#000" stroke-width="{f(2*self.gap+extra)}" stroke-linejoin="round"/></g></mask>'
        )

    def flat(self, planet, ring):
        u = self.uid
        d = band_d(self.ro, self.ri, self.k)
        defs = self.halves() + self.masks()
        body = (
            f'<g mask="url(#{u}mb)"><g clip-path="url(#{u}cb)"><path d="{d}" transform="{self.tf()}" fill="{ring}" fill-rule="evenodd"/></g></g>'
            f'<circle cx="{f(self.cx)}" cy="{f(self.cy)}" r="{f(self.r)}" fill="{planet}" mask="url(#{u}mp)"/>'
            f'<g clip-path="url(#{u}cf)"><path d="{d}" transform="{self.tf()}" fill="{ring}" fill-rule="evenodd"/></g>'
        )
        return defs, body

    def line(self, color, w):
        u = self.uid
        rr = (self.ro + self.ri) / 2
        d = ellipse_d(rr, rr * self.k)
        self.gap = max(self.gap, w * 0.62)
        defs = self.halves() + self.masks(d, w)
        body = (
            f'<g mask="url(#{u}mb)"><g clip-path="url(#{u}cb)"><path d="{d}" transform="{self.tf()}" fill="none" stroke="{color}" stroke-width="{f(w)}"/></g></g>'
            f'<circle cx="{f(self.cx)}" cy="{f(self.cy)}" r="{f(self.r-w/2)}" fill="none" stroke="{color}" stroke-width="{f(w)}" mask="url(#{u}mp)"/>'
            f'<g clip-path="url(#{u}cf)"><path d="{d}" transform="{self.tf()}" fill="none" stroke="{color}" stroke-width="{f(w)}" stroke-linecap="round"/></g>'
        )
        return defs, body

    def rings_grad(self, gid, stops):
        q = self.ri / self.ro
        st = "".join(f'<stop offset="{f(q + (1-q)*o)}" stop-color="{c}" stop-opacity="{a}"/>' for o, c, a in stops)
        return f'<radialGradient id="{gid}" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="{f(self.ro)}" gradientTransform="scale(1 {self.k})"><stop offset="0" stop-color="#000" stop-opacity="0"/>{st}</radialGradient>'

    def rich(self, bands, ring_stops, shade=0.7):
        u, r, cx, cy = self.uid, self.r, self.cx, self.cy
        d = band_d(self.ro, self.ri, self.k)
        bst = "".join(f'<stop offset="{o}" stop-color="{c}"/>' for o, c in bands)
        defs = self.halves() + self.masks() + self.rings_grad(f"{u}rg", ring_stops) + (
            f'<linearGradient id="{u}bd" gradientUnits="userSpaceOnUse" x1="0" y1="{f(-r)}" x2="0" y2="{f(r)}">{bst}</linearGradient>'
            f'<radialGradient id="{u}sh" gradientUnits="userSpaceOnUse" cx="{f(cx-0.38*r)}" cy="{f(cy-0.45*r)}" r="{f(1.7*r)}">'
            f'<stop offset="0" stop-color="#fffaf0" stop-opacity=".28"/><stop offset=".38" stop-color="#fffaf0" stop-opacity="0"/>'
            f'<stop offset=".6" stop-color="#3a1c34" stop-opacity="{shade*0.25:.2f}"/><stop offset=".85" stop-color="#1a0b22" stop-opacity="{shade*0.85:.2f}"/><stop offset="1" stop-color="#0c0612" stop-opacity="{shade:.2f}"/></radialGradient>'
            f'<linearGradient id="{u}rim" gradientUnits="userSpaceOnUse" x1="{f(cx-r)}" y1="{f(cy-r)}" x2="{f(cx+0.2*r)}" y2="{f(cy+0.2*r)}"><stop offset="0" stop-color="#fff6e8" stop-opacity=".9"/><stop offset="1" stop-color="#fff6e8" stop-opacity="0"/></linearGradient>'
            f'<filter id="{u}bl" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="{f(r*0.03)}"/></filter>'
            f'<filter id="{u}soft" x="-10%" y="-10%" width="120%" height="120%"><feGaussianBlur stdDeviation="{f(r*0.012)}"/></filter>'
        )
        ring = lambda clip: f'<g clip-path="url(#{u}{clip})"><path d="{d}" transform="{self.tf()}" fill="url(#{u}rg)" fill-rule="evenodd"/></g>'
        body = (
            f'<g mask="url(#{u}mb)">{ring("cb")}</g>'
            f'<g mask="url(#{u}mp)"><g clip-path="url(#{u}cp)">'
            f'<g transform="{self.tf()}" filter="url(#{u}soft)"><rect x="{f(-1.3*r)}" y="{f(-1.3*r)}" width="{f(2.6*r)}" height="{f(2.6*r)}" fill="url(#{u}bd)"/></g>'
            f'<g clip-path="url(#{u}cf)"><g transform="{self.tf()}" filter="url(#{u}bl)"><path d="{d}" transform="translate({f(r*0.04)} {f(r*0.15)})" fill="#1a0c1e" fill-opacity=".55" fill-rule="evenodd"/></g></g>'
            f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(r)}" fill="url(#{u}sh)"/>'
            f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(r*0.99)}" fill="none" stroke="url(#{u}rim)" stroke-width="{f(r*0.02)}"/>'
            f'</g></g>'
            f'{ring("cf")}'
        )
        return defs, body

    def eclipse(self, uid_glow=True):
        u, r, cx, cy = self.uid, self.r, self.cx, self.cy
        d = band_d(self.ro, self.ri, self.k)
        defs = self.halves() + self.masks() + (
            f'<linearGradient id="{u}rim" gradientUnits="userSpaceOnUse" x1="{f(cx-r)}" y1="{f(cy-r)}" x2="{f(cx+r*0.5)}" y2="{f(cy+r*0.6)}">'
            f'<stop offset="0" stop-color="#fff4dc"/><stop offset=".35" stop-color="#ffb86b"/><stop offset=".7" stop-color="#ff6b8b" stop-opacity=".25"/><stop offset="1" stop-color="#ff6b8b" stop-opacity="0"/></linearGradient>'
            f'<linearGradient id="{u}rg" gradientUnits="userSpaceOnUse" x1="{f(-self.ro)}" y1="0" x2="{f(self.ro)}" y2="0">'
            f'<stop offset="0" stop-color="#ffe7c2"/><stop offset=".5" stop-color="#ffb47a"/><stop offset="1" stop-color="#ff7a9a" stop-opacity=".55"/></linearGradient>'
            f'<radialGradient id="{u}pl" gradientUnits="userSpaceOnUse" cx="{f(cx-0.5*r)}" cy="{f(cy-0.55*r)}" r="{f(1.6*r)}">'
            f'<stop offset="0" stop-color="#2a1d3a"/><stop offset=".55" stop-color="#0d0914"/><stop offset="1" stop-color="#050308"/></radialGradient>'
            f'<filter id="{u}gl" x="-60%" y="-60%" width="220%" height="220%"><feGaussianBlur stdDeviation="{f(r*0.09)}"/></filter>'
        )
        rim = f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(r*0.985)}" fill="none" stroke="url(#{u}rim)" stroke-width="{f(r*0.045)}"/>'
        body = (
            f'<g opacity=".85" filter="url(#{u}gl)"><circle cx="{f(cx)}" cy="{f(cy)}" r="{f(r)}" fill="none" stroke="url(#{u}rim)" stroke-width="{f(r*0.16)}"/>'
            f'<g clip-path="url(#{u}cf)"><path d="{d}" transform="{self.tf()}" fill="#ffb47a" fill-opacity=".55" fill-rule="evenodd"/></g></g>'
            f'<g mask="url(#{u}mb)"><g clip-path="url(#{u}cb)"><path d="{d}" transform="{self.tf()}" fill="url(#{u}rg)" fill-opacity=".55" fill-rule="evenodd"/></g></g>'
            f'<g mask="url(#{u}mp)"><circle cx="{f(cx)}" cy="{f(cy)}" r="{f(r)}" fill="url(#{u}pl)"/>{rim}</g>'
            f'<g clip-path="url(#{u}cf)"><path d="{d}" transform="{self.tf()}" fill="url(#{u}rg)" fill-rule="evenodd"/></g>'
        )
        return defs, body


def stars(seed, w, h, n, color="#fff", avoid=None):
    rnd = random.Random(seed)
    out = []
    for _ in range(n):
        x, y = rnd.uniform(0, w), rnd.uniform(0, h)
        if avoid and math.hypot(x - avoid[0], y - avoid[1]) < avoid[2]:
            continue
        rr = rnd.choice([0.8, 1, 1.2, 1.6, 2.2]) * w / 1024
        out.append(f'<circle cx="{f(x)}" cy="{f(y)}" r="{f(rr)}" fill="{color}" opacity="{rnd.uniform(.18,.75):.2f}"/>')
    return "".join(out)


def word(fontname, size, color, saturn_kind, uid, gaps, ring=None, oscale=1.0, line_w=None, colors=None):
    _, _, kb = glyph(fontname, "K", size)
    _, _, ob = glyph(fontname, "O", size)
    _, _, rb = glyph(fontname, "R", size)
    _, _, ab = glyph(fontname, "A", size)
    base = ob[3]
    r = (ob[3] - ob[1]) / 2 * oscale
    ocy = base - (ob[1] + ob[3]) / 2
    ring = ring or {}
    reach = ring.get("reach", 0.06)
    x = 0.0
    parts = []
    parts.append(glyph_path(fontname, "K", size, x - kb[0], base))
    x += kb[2] - kb[0] + gaps[0] + r * reach
    ocx = x + r
    x += 2 * r + gaps[1] + r * reach
    parts.append(glyph_path(fontname, "R", size, x - rb[0], base))
    x += rb[2] - rb[0] + gaps[2]
    parts.append(glyph_path(fontname, "A", size, x - ab[0], base))
    x += ab[2] - ab[0]
    s = Saturn(uid, ocx, ocy, r, **{k: v for k, v in ring.items() if k != "reach"})
    if saturn_kind == "flat":
        defs, body = s.flat(colors[0] if colors else color, colors[1] if colors else color)
    elif saturn_kind == "line":
        defs, body = s.line(color, line_w)
    elif saturn_kind == "rich":
        defs, body = s.rich(*colors)
    else:
        defs, body = s.eclipse()
    letters = "".join(f'<path d="{p}" fill="{color}"/>' for p in parts)
    top = min(base - kb[3], ocy - r * 1.3)
    bot = max(base, ocy + r * 1.3)
    pad = r * 0.2
    vb = (-pad, top - pad, x + 2 * pad, bot - top + 2 * pad)
    return defs, letters + body, vb


def svg(vb, defs, body, w=None, h=None, extra=""):
    wh = f' width="{f(w)}"' if w else ""
    wh += f' height="{f(h)}"' if h else ""
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{" ".join(f(v) for v in vb)}"{wh}{extra}><defs>{defs}</defs>{body}</svg>'


RICH_BANDS = [(0, "#a99cb3"), (.09, "#cdb7b0"), (.17, "#ead2b8"), (.24, "#e2bd9b"), (.3, "#f2ddc2"), (.37, "#e6b98f"), (.43, "#f4e0c6"), (.5, "#ecc9a5"), (.56, "#f6e4cc"), (.63, "#dcaa82"), (.7, "#efd4b4"), (.79, "#e2b996"), (.88, "#d7ab8a"), (1, "#bf9a86")]
RICH_RING = [(0, "#bfa98f", .35), (.2, "#dcc5a8", .75), (.45, "#f3e2c9", .95), (.58, "#f7e9d4", 1), (.6, "#1a1220", 0), (.66, "#1a1220", 0), (.68, "#e9d4b8", .95), (.86, "#dcc2a2", .85), (1, "#cbb091", .55)]


def concepts():
    C = []

    def icon(uid, bg_defs, bg, make, star_seed=None, star_n=0):
        S = 1024
        sat = Saturn(uid, 512, 512, 236)
        d, b = make(sat)
        st = stars(star_seed, S, S, star_n, avoid=(512, 512, 420)) if star_seed is not None else ""
        clip = f'<clipPath id="{uid}sq"><rect width="{S}" height="{S}" rx="232"/></clipPath>'
        return svg((0, 0, S, S), bg_defs + d + clip, f'<g clip-path="url(#{uid}sq)">{bg}{st}{b}</g>')

    bg1 = '<linearGradient id="b1" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#17151f"/><stop offset="1" stop-color="#0a090f"/></linearGradient>'
    C.append(dict(
        key="solid", name="Saturn — Solid", sub="Flat planet, ring cut through with clean knockout gaps. Reads as Ø first, Saturn second. Works in one colour on anything.",
        icon=icon("i1", bg1, '<rect width="1024" height="1024" fill="url(#b1)"/>', lambda s: s.flat("#f3efe6", "#f3efe6")),
        word=word("GOTHICB.TTF", 200, "#f3efe6", "flat", "w1", (30, 40, 36), colors=("#f3efe6", "#f3efe6")),
        word_light=word("GOTHICB.TTF", 200, "#0d0c12", "flat", "l1", (30, 40, 36), colors=("#0d0c12", "#0d0c12")),
        bg="#0c0b11", panel="linear-gradient(160deg,#14121b,#0a090e)"))

    bg2 = '<radialGradient id="b2" cx=".28" cy=".2" r="1.05"><stop offset="0" stop-color="#2b1f4a"/><stop offset=".5" stop-color="#120d22"/><stop offset="1" stop-color="#06050b"/></radialGradient>'
    C.append(dict(
        key="giant", name="Saturn — Gas Giant", sub="Banded planet, soft shading, the ring's shadow and the Cassini gap. The ring is the slash. The richest option, best as the app icon.",
        icon=icon("i2", bg2, '<rect width="1024" height="1024" fill="url(#b2)"/>', lambda s: s.rich(RICH_BANDS, RICH_RING, 0.48), 7, 70),
        word=word("GOTHIC.TTF", 200, "#f6efe4", "rich", "w2", (34, 44, 40), colors=(RICH_BANDS, RICH_RING, 0.42)),
        word_light=word("GOTHIC.TTF", 200, "#15121c", "rich", "l2", (34, 44, 40), colors=(RICH_BANDS, RICH_RING, 0.38)),
        bg="#09070f", panel="radial-gradient(circle at 20% 10%,#1d1532,#0a0812 60%)"))

    bg3 = '<linearGradient id="b3" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#f4f0e8"/><stop offset="1" stop-color="#e9e3d7"/></linearGradient>'
    C.append(dict(
        key="line", name="Saturn — Orbit Line", sub="Monoline planet and orbit drawn at the exact stem weight of the letters, so the Ø sits inside the word like it was always part of the typeface.",
        icon=icon("i3", bg3, '<rect width="1024" height="1024" fill="url(#b3)"/>', lambda s: s.line("#14121a", 44)),
        word=word("GOTHIC.TTF", 200, "#f3efe6", "line", "w3", (32, 42, 40), line_w=200 / 2048 * 147),
        word_light=word("GOTHIC.TTF", 200, "#14121a", "line", "l3", (32, 42, 40), line_w=200 / 2048 * 147),
        bg="#0c0b11", panel="linear-gradient(160deg,#14121b,#0a090e)", light_icon=True))

    bg4 = '<radialGradient id="b4" cx=".5" cy=".5" r=".7"><stop offset="0" stop-color="#110c18"/><stop offset="1" stop-color="#020203"/></radialGradient>'
    C.append(dict(
        key="eclipse", name="Saturn — Eclipse", sub="A black planet lit only on its edge, the ring catching the light in front of it. Cinematic and premium, made for dark UI and splash screens.",
        icon=icon("i4", bg4, '<rect width="1024" height="1024" fill="url(#b4)"/>', lambda s: s.eclipse(), 3, 90),
        word=word("GOTHIC.TTF", 200, "#fff3e2", "eclipse", "w4", (34, 44, 40)),
        word_light=None,
        bg="#030304", panel="radial-gradient(circle at 50% 40%,#120d19,#030304 70%)"))
    return C


def page(C):
    rows = []
    for i, c in enumerate(C):
        light = ""
        if c["word_light"]:
            d, b, vb = c["word_light"]
            light = f'<div class="chip light">{svg(vb, d, b, h=54)}</div>'
        d, b, vb = c["word"]
        minis = "".join(f'<div class="mini" style="width:{s}px;height:{s}px">{c["icon"].replace("<svg ", f"<svg width=\"{s}\" height=\"{s}\" ", 1)}</div>' for s in (96, 48, 32, 16))
        rows.append(f'''
<section class="panel" id="{c["key"]}" style="background:{c["panel"]}">
  <div class="meta"><span class="num">0{i+1}</span><span class="name">{c["name"]}</span></div>
  <div class="hero">
    <div class="icon">{c["icon"].replace("<svg ", '<svg width="300" height="300" ', 1)}</div>
    <div class="wm">{svg(vb, d, b, h=150)}</div>
  </div>
  <div class="foot">
    <p>{c["sub"]}</p>
    <div class="minis">{minis}{light}</div>
  </div>
</section>''')
    return f'''<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><title>KØRA — Saturn directions</title>
<style>
*{{box-sizing:border-box;margin:0;padding:0}}
body{{background:#060509;color:#ece8f2;font-family:'Segoe UI Variable Text','Segoe UI',sans-serif;padding:40px}}
.panel{{border-radius:32px;border:1px solid #1d1a26;padding:40px 56px 36px;margin-bottom:28px;width:1360px;height:660px;display:flex;flex-direction:column;position:relative;overflow:hidden}}
.meta{{display:flex;gap:14px;align-items:baseline;font-size:13px;letter-spacing:.22em;text-transform:uppercase;color:#a7a1b8}}
.meta .num{{color:#e9c9a6}}
.hero{{flex:1;display:flex;align-items:center;gap:84px;padding-left:12px}}
.icon svg{{display:block;filter:drop-shadow(0 30px 60px rgba(0,0,0,.55))}}
.wm svg{{display:block}}
.foot{{display:flex;justify-content:space-between;align-items:flex-end;gap:40px}}
.foot p{{max-width:520px;font-size:15px;line-height:1.55;color:#b9b3c9}}
.minis{{display:flex;align-items:flex-end;gap:18px}}
.mini svg{{display:block}}
.chip{{border-radius:18px;padding:22px 30px;margin-left:14px}}
.chip.light{{background:#f3efe6}}
</style></head><body>{"".join(rows)}</body></html>'''


def tray():
    r = 1000
    s = Saturn("tr", 0, 0, r)
    d, b = s.rich(RICH_BANDS, RICH_RING, 0.48)
    t = math.radians(s.ang)
    hx = math.hypot(s.ro * math.cos(t), s.ro * s.k * math.sin(t))
    hy = math.hypot(s.ro * math.sin(t), s.ro * s.k * math.cos(t))
    h = max(hx, hy, r) * 1.02
    return svg((-h, -h, 2 * h, 2 * h), d, b)


if __name__ == "__main__":
    (OUT / "tray").mkdir(exist_ok=True)
    (OUT / "tray" / "saturn.svg").write_text(tray(), encoding="utf-8")
    C = concepts()
    (OUT / "saturn.html").write_text(page(C), encoding="utf-8")
    for c in C:
        (OUT / f"icon-{c['key']}.svg").write_text(c["icon"], encoding="utf-8")
        d, b, vb = c["word"]
        (OUT / f"wordmark-{c['key']}.svg").write_text(svg(vb, d, b), encoding="utf-8")
    print("ok", len(C))
