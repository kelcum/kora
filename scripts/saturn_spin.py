import sys
import numpy as np
from PIL import Image

BANDS = np.array([
    [0.66, 0.61, 0.70], [0.80, 0.72, 0.69], [0.92, 0.82, 0.72], [0.89, 0.74, 0.61],
    [0.95, 0.87, 0.76], [0.90, 0.73, 0.56], [0.96, 0.88, 0.78], [0.93, 0.79, 0.65],
    [0.96, 0.89, 0.80], [0.86, 0.67, 0.51], [0.94, 0.83, 0.71], [0.89, 0.73, 0.59],
    [0.84, 0.67, 0.54], [0.75, 0.60, 0.53],
])


def norm(v):
    return v / np.linalg.norm(v, axis=-1, keepdims=True)


def band_color(lat, lon):
    t = (lat / np.pi + 0.5)
    t = t + 0.012 * np.sin(lon * 3 + lat * 9) + 0.006 * np.sin(lon * 7 - lat * 15)
    x = np.clip(t, 0, 1) * (len(BANDS) - 1)
    i = np.clip(np.floor(x).astype(int), 0, len(BANDS) - 2)
    f = (x - i)[..., None]
    f = f * f * (3 - 2 * f)
    c = BANDS[i] * (1 - f) + BANDS[i + 1] * f
    spot = np.exp(-(((lat + 0.42) / 0.07) ** 2 + ((np.angle(np.exp(1j * (lon - 1.2)))) / 0.22) ** 2))
    c = c * (1 - 0.35 * spot[..., None]) + np.array([0.98, 0.86, 0.72]) * 0.35 * spot[..., None]
    return c


def ring_profile(r):
    a = np.zeros_like(r)
    a += np.where((r > 1.24) & (r < 1.52), 0.22, 0)
    a += np.where((r >= 1.52) & (r < 1.95), 0.92 - 0.25 * np.abs(np.sin(r * 41)), 0)
    a += np.where((r >= 2.02) & (r < 2.28), 0.72 - 0.2 * np.abs(np.sin(r * 57)), 0)
    a *= np.where((r > 2.17) & (r < 2.19), 0.2, 1)
    edge = np.clip((r - 1.24) / 0.05, 0, 1) * np.clip((2.28 - r) / 0.04, 0, 1)
    a *= edge
    shade = 0.84 + 0.16 * np.sin(r * 23) ** 2
    col = np.stack([0.97 * shade, 0.90 * shade, 0.80 * shade], -1)
    col = np.where((r < 1.52)[..., None], col * np.array([0.82, 0.78, 0.80]), col)
    return a, col


def render(theta, size, ss=4, tilt=0.3, elev=0.42):
    n = size * ss
    span = 2.45
    u = (np.arange(n) + 0.5) / n * 2 - 1
    U, V = np.meshgrid(u * span, -u * span)
    fwd = np.array([np.sin(theta) * np.cos(elev), np.sin(elev), np.cos(theta) * np.cos(elev)])
    fwd = -fwd
    right = norm(np.cross(fwd, [0, 1, 0]))
    up = np.cross(right, fwd)
    axis = np.array([np.sin(tilt), np.cos(tilt), 0.0])
    o = U[..., None] * right + V[..., None] * up - fwd * 10
    d = fwd
    light = norm(-fwd + 0.9 * up * 0.9 - 0.75 * right)

    b = np.einsum('ijk,k->ij', o, d)
    c = np.einsum('ijk,ijk->ij', o, o) - 1
    disc = b * b - c
    hit = disc > 0
    ts = np.where(hit, -b - np.sqrt(np.maximum(disc, 0)), np.inf)
    p = o + ts[..., None] * d
    nrm = np.where(hit[..., None], p, 0)

    ax = axis
    e1 = norm(np.cross(ax, [0, 0, 1.0]))
    e2 = np.cross(ax, e1)
    spin = theta * 0.5
    z = np.einsum('ijk,k->ij', nrm, ax)
    xx = np.einsum('ijk,k->ij', nrm, e1)
    yy = np.einsum('ijk,k->ij', nrm, e2)
    lat = np.arcsin(np.clip(z, -1, 1))
    lon = np.arctan2(yy, xx) + spin
    body = band_color(lat, lon)
    lam = np.clip(np.einsum('ijk,k->ij', nrm, light), 0, 1)
    view = np.clip(np.einsum('ijk,k->ij', nrm, -d), 0, 1)
    limb = 0.55 + 0.45 * view ** 0.6
    shade = (0.16 + 0.95 * lam ** 0.85) * limb

    dn = np.dot(light, ax)
    tl = -np.einsum('ijk,k->ij', p, ax) / (dn if abs(dn) > 1e-4 else 1e-4)
    sp = p + tl[..., None] * light
    rr = np.linalg.norm(sp, axis=-1)
    ra, _ = ring_profile(rr)
    ring_shadow = np.where(tl > 0, 1 - 0.75 * ra, 1)
    shade = shade * ring_shadow

    body = body * shade[..., None]
    rim = np.exp(-((view) / 0.22) ** 2) * hit
    body = body + rim[..., None] * np.array([0.55, 0.42, 0.55]) * 0.35

    denom = np.dot(d, ax)
    tr = -np.einsum('ijk,k->ij', o, ax) / denom
    q = o + tr[..., None] * d
    r = np.linalg.norm(q, axis=-1)
    ra, rc = ring_profile(r)
    qb = np.einsum('ijk,k->ij', q, light)
    perp = q - qb[..., None] * light
    in_shadow = (np.linalg.norm(perp, axis=-1) < 1) & (qb < 0)
    lit_side = np.sign(np.dot(light, ax)) == np.sign(np.dot(-d, ax))
    rshade = np.where(in_shadow, 0.12, 1.0) * (1.0 if lit_side else 0.55)
    rc = rc * rshade[..., None]

    front = tr < ts
    rgb = np.zeros((n, n, 3))
    alpha = np.zeros((n, n))
    rgb = np.where(hit[..., None], body, rgb)
    alpha = np.where(hit, 1.0, alpha)
    over = front & (ra > 0)
    behind = (~front) & (ra > 0) & (~hit)
    rgb = np.where(over[..., None], rc * ra[..., None] + rgb * (1 - ra[..., None]), rgb)
    alpha = np.where(over, ra + alpha * (1 - ra), alpha)
    rgb = np.where(behind[..., None], rc, rgb)
    alpha = np.where(behind, ra, alpha)

    rgba = np.concatenate([np.clip(rgb, 0, 1), alpha[..., None]], -1)
    pre = rgba.copy()
    pre[..., :3] *= pre[..., 3:4]
    pre = pre.reshape(size, ss, size, ss, 4).mean((1, 3))
    a = pre[..., 3:4]
    pre[..., :3] = np.where(a > 0, pre[..., :3] / np.maximum(a, 1e-6), 0)
    return Image.fromarray((pre * 255 + 0.5).astype('uint8'), 'RGBA')


def frames(count, size):
    return [render(2 * np.pi * i / count, size) for i in range(count)]


if __name__ == '__main__':
    out = sys.argv[1]
    fs = frames(int(sys.argv[2]), int(sys.argv[3]))
    sheet = Image.new('RGBA', (fs[0].width * len(fs), fs[0].height))
    for i, f in enumerate(fs):
        sheet.paste(f, (i * f.width, 0))
    sheet.save(out)
