import { BufferAttribute, BufferGeometry, CanvasTexture, Points, PointsMaterial } from "three";
import { modelThumb, type BuiltHat, type HatDef } from "./hats";

export type AuraEffect = "celestial" | "inferno" | "frost" | "void" | "sakura" | "spirit" | "sculk" | "beacon";

export interface AuraDef extends HatDef {
  effect?: AuraEffect | null;
}

const models = import.meta.glob<AuraDef>("./auras/*.json", { eager: true, import: "default" });
const images = import.meta.glob<string>("./auras/*.png", { eager: true, query: "?url", import: "default" });

export const AURAS: AuraDef[] = Object.entries(models)
  .map(([path, def]) => ({ ...def, image: images[path.replace(/\.json$/, ".png")] }))
  .sort((a, b) => a.order - b.order);

export const auraById = (id: string | null | undefined) => AURAS.find((a) => a.id === id) ?? null;

export function applyAuraPose(aura: BuiltHat, time: number) {
  for (const { obj, part } of aura.parts) {
    const n = part.name;
    if (n === "disc") {
      const k = 1 + Math.sin(time * 1.7) * 0.05;
      obj.scale.set(k, 1, k);
    } else if (n === "ring") {
      obj.rotation.y = -time * 0.45;
    } else if (n === "inner") {
      obj.rotation.y = time * 0.8;
    } else if (n === "orbit") {
      obj.rotation.y = -time * 1.1;
    } else if (n.startsWith("charm")) {
      const i = Number(n.slice(5)) || 0;
      obj.position.y = -(part.pivot[1] + Math.sin(time * 2.1 + i * 2.1) * 1.4);
      obj.rotation.y = -(part.rotation[1] * Math.PI) / 180 - time * 2.4;
    }
  }
}

interface Spawn {
  x: number;
  y: number;
  z: number;
  vx: number;
  vy: number;
  vz: number;
  from: [number, number, number];
  to: [number, number, number];
  life: number;
}

interface AuraStyle {
  size: number;
  rate: number;
  sway: number;
  twinkle: number;
  pull: number;
  spawn: (t: number, i: number) => Spawn;
}

const rnd = (a: number, b: number) => a + Math.random() * (b - a);
const pick = <T,>(list: T[]) => list[Math.floor(Math.random() * list.length)];

const STYLES: Record<AuraEffect, AuraStyle> = {
  celestial: {
    size: 3,
    rate: 26,
    sway: 0.6,
    twinkle: 0.7,
    pull: 0,
    spawn: (t, i) => {
      if (i % 3 === 2) {
        const a = rnd(0, Math.PI * 2);
        const r = rnd(2, 13);
        return { x: Math.cos(a) * r, y: 0.5, z: Math.sin(a) * r, vx: 0, vy: rnd(3, 7), vz: 0, from: [1, 0.86, 0.45], to: [1, 0.7, 0.2], life: rnd(1.4, 2.4) };
      }
      const a = t * 2.4 + (i % 2) * Math.PI;
      return {
        x: Math.cos(a) * 12,
        y: 1,
        z: Math.sin(a) * 12,
        vx: -Math.sin(a) * 4,
        vy: 11,
        vz: Math.cos(a) * 4,
        from: [1, 1, 0.92],
        to: [1, 0.8, 0.35],
        life: 2.6,
      };
    },
  },
  inferno: {
    size: 3.4,
    rate: 34,
    sway: 1.4,
    twinkle: 0.4,
    pull: 0,
    spawn: () => {
      const a = rnd(0, Math.PI * 2);
      const r = rnd(8.5, 12);
      const spark = Math.random() < 0.15;
      return {
        x: Math.cos(a) * r,
        y: 0.5,
        z: Math.sin(a) * r,
        vx: spark ? rnd(-4, 4) : 0,
        vy: spark ? rnd(22, 30) : rnd(9, 16),
        vz: spark ? rnd(-4, 4) : 0,
        from: spark ? [1, 0.95, 0.6] : [1, 0.75, 0.25],
        to: [0.9, 0.12, 0.04],
        life: spark ? rnd(0.6, 1) : rnd(0.9, 1.6),
      };
    },
  },
  frost: {
    size: 2.8,
    rate: 22,
    sway: 2.2,
    twinkle: 0.8,
    pull: 0,
    spawn: (_, i) => {
      const a = rnd(0, Math.PI * 2);
      if (i % 4 === 3) {
        const r = rnd(9.5, 11.5);
        return { x: Math.cos(a) * r, y: 0.6, z: Math.sin(a) * r, vx: 0, vy: rnd(2, 4), vz: 0, from: [0.75, 0.93, 1], to: [0.35, 0.65, 1], life: rnd(1, 1.6) };
      }
      const r = rnd(0, 16);
      return { x: Math.cos(a) * r, y: rnd(30, 38), z: Math.sin(a) * r, vx: 0, vy: rnd(-7, -4), vz: 0, from: [1, 1, 1], to: [0.6, 0.85, 1], life: rnd(3.5, 5) };
    },
  },
  void: {
    size: 2.8,
    rate: 30,
    sway: 0.3,
    twinkle: 0.6,
    pull: 1,
    spawn: (_, i) => {
      const a = rnd(0, Math.PI * 2);
      if (i % 3 === 2) {
        const r = rnd(7, 11);
        return { x: Math.cos(a) * r, y: 0.5, z: Math.sin(a) * r, vx: 0, vy: rnd(8, 14), vz: 0, from: [0.85, 0.5, 1], to: [0.3, 0.05, 0.6], life: rnd(1.2, 2) };
      }
      const r = rnd(16, 22);
      const y = rnd(4, 30);
      const life = rnd(1.1, 1.6);
      return { x: Math.cos(a) * r, y, z: Math.sin(a) * r, vx: (-Math.cos(a) * r) / life, vy: (16 - y) / life, vz: (-Math.sin(a) * r) / life, from: [0.55, 0.25, 1], to: [1, 0.85, 1], life };
    },
  },
  sakura: {
    size: 3.2,
    rate: 18,
    sway: 3.2,
    twinkle: 0.15,
    pull: 0,
    spawn: (_, i) => {
      const a = rnd(0, Math.PI * 2);
      if (i % 4 === 3) {
        const r = rnd(7.5, 11.5);
        return { x: Math.cos(a) * r, y: 0.5, z: Math.sin(a) * r, vx: 0, vy: rnd(2, 5), vz: 0, from: [1, 0.85, 0.94], to: [1, 0.55, 0.78], life: rnd(1, 1.6) };
      }
      const r = rnd(2, 18);
      return { x: Math.cos(a) * r, y: rnd(28, 38), z: Math.sin(a) * r, vx: rnd(-2, 2), vy: rnd(-6, -3.5), vz: rnd(-2, 2), from: pick([[1, 0.72, 0.86], [1, 0.86, 0.93], [0.98, 0.6, 0.8]] as [number, number, number][]), to: [1, 0.5, 0.75], life: rnd(4, 6) };
    },
  },
  spirit: {
    size: 3,
    rate: 26,
    sway: 1.8,
    twinkle: 0.5,
    pull: 0,
    spawn: (t, i) => {
      const a = i % 2 ? rnd(0, Math.PI * 2) : t * 3.1 + (i % 4) * Math.PI;
      const r = i % 2 ? rnd(8, 11) : 9.2;
      return {
        x: Math.cos(a) * r,
        y: 0.5,
        z: Math.sin(a) * r,
        vx: -Math.sin(a) * 3,
        vy: rnd(8, 14),
        vz: Math.cos(a) * 3,
        from: [0.85, 1, 0.98],
        to: [0.12, 0.75, 0.8],
        life: rnd(1.4, 2.4),
      };
    },
  },
  sculk: {
    size: 2.8,
    rate: 20,
    sway: 1,
    twinkle: 0.7,
    pull: 0,
    spawn: () => {
      const a = rnd(0, Math.PI * 2);
      const r = rnd(4, 14);
      const soul = Math.random() < 0.08;
      return {
        x: Math.cos(a) * r,
        y: soul ? 1 : rnd(0.5, 9),
        z: Math.sin(a) * r,
        vx: 0,
        vy: soul ? rnd(8, 11) : rnd(3, 7),
        vz: 0,
        from: soul ? [0.9, 1, 1] : pick([[0.16, 0.87, 0.92], [0.06, 0.65, 0.69]] as [number, number, number][]),
        to: [0.02, 0.24, 0.32],
        life: soul ? rnd(1.6, 2.2) : rnd(0.8, 1.5),
      };
    },
  },
  beacon: {
    size: 2.4,
    rate: 14,
    sway: 0.3,
    twinkle: 0.7,
    pull: 0,
    spawn: (_, i) => {
      const a = rnd(0, Math.PI * 2);
      if (i % 5 === 0) {
        const r = rnd(0, 5);
        return { x: Math.cos(a) * r, y: 1, z: Math.sin(a) * r, vx: 0, vy: rnd(18, 24), vz: 0, from: [1, 1, 1], to: [0.6, 0.95, 1], life: rnd(1.4, 2) };
      }
      const r = rnd(4, 15);
      return {
        x: Math.cos(a) * r,
        y: rnd(0.5, 16),
        z: Math.sin(a) * r,
        vx: 0,
        vy: rnd(5, 9),
        vz: 0,
        from: pick([[0.56, 0.97, 0.9], [1, 1, 1], [1, 0.85, 0.42]] as [number, number, number][]),
        to: [0.5, 0.85, 1],
        life: rnd(0.9, 1.6),
      };
    },
  },
};

const MAX = 260;
let sprite: CanvasTexture | null = null;

function spriteTexture() {
  if (sprite) return sprite;
  const c = document.createElement("canvas");
  c.width = c.height = 32;
  const g = c.getContext("2d")!;
  const grad = g.createRadialGradient(16, 16, 0, 16, 16, 16);
  grad.addColorStop(0, "rgba(255,255,255,1)");
  grad.addColorStop(0.2, "rgba(255,255,255,1)");
  grad.addColorStop(0.45, "rgba(255,255,255,0.35)");
  grad.addColorStop(1, "rgba(255,255,255,0)");
  g.fillStyle = grad;
  g.fillRect(0, 0, 32, 32);
  sprite = new CanvasTexture(c);
  return sprite;
}

export class AuraEffects {
  readonly points: Points;
  private readonly style: AuraStyle;
  private readonly pos = new Float32Array(MAX * 3);
  private readonly col = new Float32Array(MAX * 4);
  private readonly vel = new Float32Array(MAX * 3);
  private readonly from = new Float32Array(MAX * 3);
  private readonly to = new Float32Array(MAX * 3);
  private readonly age = new Float32Array(MAX);
  private readonly life = new Float32Array(MAX);
  private readonly seed = new Float32Array(MAX);
  private next = 0;
  private emit = 0;
  private count = 0;
  private time = 0;

  constructor(effect: AuraEffect) {
    this.style = STYLES[effect];
    const geo = new BufferGeometry();
    geo.setAttribute("position", new BufferAttribute(this.pos, 3));
    geo.setAttribute("color", new BufferAttribute(this.col, 4));
    this.points = new Points(
      geo,
      new PointsMaterial({
        size: this.style.size,
        map: spriteTexture(),
        vertexColors: true,
        transparent: true,
        depthWrite: false,
        sizeAttenuation: true,
      }),
    );
    this.points.frustumCulled = false;
  }

  step(dt: number) {
    dt = Math.min(dt, 0.05);
    this.time += dt;
    const s = this.style;
    this.emit += dt * s.rate;
    while (this.emit >= 1) {
      this.emit -= 1;
      const p = s.spawn(this.time, this.count++);
      const i = this.next;
      this.next = (this.next + 1) % MAX;
      this.pos.set([p.x, p.y, p.z], i * 3);
      this.vel.set([p.vx, p.vy, p.vz], i * 3);
      this.from.set(p.from, i * 3);
      this.to.set(p.to, i * 3);
      this.age[i] = 0;
      this.life[i] = p.life;
      this.seed[i] = Math.random() * 100;
    }
    for (let i = 0; i < MAX; i++) {
      const k = i * 3;
      const c = i * 4;
      if (this.age[i] >= this.life[i]) {
        this.col[c + 3] = 0;
        continue;
      }
      this.age[i] += dt;
      const t = Math.min(1, this.age[i] / this.life[i]);
      const sway = s.sway * Math.sin(this.time * 2.3 + this.seed[i]);
      const swayZ = s.sway * Math.cos(this.time * 1.9 + this.seed[i] * 1.3);
      this.pos[k] += (this.vel[k] + sway * (1 - s.pull)) * dt;
      this.pos[k + 1] += this.vel[k + 1] * dt;
      this.pos[k + 2] += (this.vel[k + 2] + swayZ * (1 - s.pull)) * dt;
      const fade = Math.min(1, t * 5) * (1 - t * t);
      const flick = 1 - s.twinkle * 0.5 * (1 + Math.sin(this.time * 13 + this.seed[i] * 7));
      this.col[c] = this.from[k] + (this.to[k] - this.from[k]) * t;
      this.col[c + 1] = this.from[k + 1] + (this.to[k + 1] - this.from[k + 1]) * t;
      this.col[c + 2] = this.from[k + 2] + (this.to[k + 2] - this.from[k + 2]) * t;
      this.col[c + 3] = Math.min(1, 1.8 * fade * (0.45 + 0.55 * flick));
    }
    this.points.geometry.attributes.position.needsUpdate = true;
    this.points.geometry.attributes.color.needsUpdate = true;
  }

  dispose() {
    this.points.removeFromParent();
    this.points.geometry.dispose();
    (this.points.material as PointsMaterial).dispose();
  }
}

export function auraThumb(def: HatDef, size = 112): Promise<string> {
  return modelThumb(
    def,
    { size: [3, 22, 3], y: -13, dir: [0.35, 1.25, 1] },
    (built) => {
      applyAuraPose(built, 0.6);
    },
    size,
  );
}
