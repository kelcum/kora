import {
  BufferAttribute,
  BufferGeometry,
  CanvasTexture,
  Points,
  PointsMaterial,
  Vector3,
  type Object3D,
} from "three";
import { modelThumb, type BuiltHat, type HatDef } from "./hats";

const models = import.meta.glob<WingDef>("./wings/*.json", { eager: true, import: "default" });
const images = import.meta.glob<string>("./wings/*.png", { eager: true, query: "?url", import: "default" });

export const WINGS: WingDef[] = Object.entries(models)
  .map(([path, def]) => ({ ...def, image: images[path.replace(/\.json$/, ".png")] }))
  .sort((a, b) => a.order - b.order);

export const wingsById = (id: string | null | undefined) => WINGS.find((w) => w.id === id) ?? null;

export type WingEffect = "feathers" | "embers" | "shimmer" | "glitter";

export interface WingDef extends HatDef {
  effect?: WingEffect | null;
}

export interface WingInput {
  speed: number;
  vy: number;
  crouching: boolean;
  flying: boolean;
  rest: number;
  show: boolean;
}

export interface WingPose {
  sweep: number;
  raise: number;
  tip: number;
  pitch: number;
}

const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

export class WingMotion {
  private open = 0;
  private vo = 0;
  private air = 0;
  private phase = 0;
  private time = 0;
  private pitch = 0;
  private vp = 0;
  intensity = 0;

  unfold() {
    this.open = 0;
    this.vo = 6;
  }

  step(dt: number, input: WingInput): WingPose {
    dt = clamp(dt, 0, 0.05);
    this.time += dt;
    const show = input.show && this.time % 7 > 5.2;
    const airTarget = input.flying || Math.abs(input.vy) > 1.5 || show ? 1 : 0;
    this.air += (airTarget - this.air) * Math.min(1, dt * (airTarget > this.air ? 5 : 1.6));
    const openTarget = input.crouching ? 0 : clamp(lerp(input.rest + Math.min(0.3, input.speed * 0.05), 1, this.air), 0, 1);
    this.vo += ((openTarget - this.open) * 26 - this.vo * 8) * dt;
    this.open = clamp(this.open + this.vo * dt, -0.1, 1.15);

    const freq = lerp(0.55, 2.6, this.air) + input.speed * 0.07;
    this.phase += Math.PI * 2 * freq * dt;
    const amp = (lerp(0.07, 0.5, this.air) + input.speed * 0.01) * clamp(this.open * 1.4, 0.15, 1);
    const flap = Math.sin(this.phase);
    const lag = Math.sin(this.phase - 0.9);

    const drag = clamp(input.speed * 0.035, 0, 0.35);
    this.vp += ((drag - this.pitch) * 40 - this.vp * 9) * dt;
    this.pitch += this.vp * dt;
    this.intensity = this.air;

    return {
      sweep: lerp(1.25, 0.28, this.open) + amp * flap + Math.sin(this.time * 1.6) * 0.025,
      raise: lerp(0.04, 0.3, this.open) + amp * 0.55 * Math.cos(this.phase),
      tip: lerp(0.95, 0.06, this.open) + amp * 0.65 * lag,
      pitch: 0.1 + this.pitch,
    };
  }
}

export function applyWingPose(wings: BuiltHat, pose: WingPose) {
  for (const { obj, part } of wings.parts) {
    const side = part.name.startsWith("left") ? 1 : part.name.startsWith("right") ? -1 : 0;
    if (side === 0) {
      obj.rotation.x = pose.pitch;
    } else if (part.name.endsWith("_tip")) {
      obj.rotation.y = side * pose.tip;
    } else {
      obj.rotation.y = side * pose.sweep;
      obj.rotation.z = side * pose.raise;
    }
  }
}

export function wingsThumb(def: HatDef, size = 112): Promise<string> {
  return modelThumb(
    def,
    { size: [8, 12, 4], y: -6, dir: [0.42, 0.22, -1] },
    (built) => applyWingPose(built, { sweep: 0.42, raise: 0.24, tip: 0.12, pitch: 0.1 }),
    size,
  );
}

interface EffectStyle {
  colors: [number, number, number][];
  size: number;
  life: [number, number];
  vy: number;
  drift: number;
  gravity: number;
  twinkle: number;
  rate: number;
}

const STYLES: Record<WingEffect, EffectStyle> = {
  feathers: {
    colors: [
      [1, 0.98, 0.94],
      [1, 0.9, 0.62],
      [0.9, 0.88, 1],
    ],
    size: 3.6,
    life: [1.6, 2.8],
    vy: -1.2,
    drift: 1.6,
    gravity: -0.6,
    twinkle: 0.2,
    rate: 11,
  },
  embers: {
    colors: [
      [1, 0.55, 0.15],
      [1, 0.32, 0.08],
      [1, 0.82, 0.35],
    ],
    size: 3.4,
    life: [0.9, 1.7],
    vy: 3.2,
    drift: 1.1,
    gravity: 1.2,
    twinkle: 0.5,
    rate: 15,
  },
  shimmer: {
    colors: [
      [0.3, 0.7, 1],
      [0.6, 0.92, 1],
      [0.45, 0.5, 1],
    ],
    size: 3.2,
    life: [1.2, 2.2],
    vy: -0.5,
    drift: 0.9,
    gravity: 0,
    twinkle: 0.8,
    rate: 13,
  },
  glitter: {
    colors: [
      [1, 0.6, 0.85],
      [0.78, 0.64, 1],
      [0.56, 0.96, 0.89],
      [1, 1, 1],
    ],
    size: 3,
    life: [1, 2],
    vy: -0.7,
    drift: 0.8,
    gravity: -0.2,
    twinkle: 1,
    rate: 16,
  },
};

const MAX = 160;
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

export class WingEffects {
  readonly points: Points;
  private readonly style: EffectStyle;
  private readonly pos = new Float32Array(MAX * 3);
  private readonly col = new Float32Array(MAX * 4);
  private readonly vel = new Float32Array(MAX * 3);
  private readonly age = new Float32Array(MAX);
  private readonly life = new Float32Array(MAX);
  private readonly tint = new Float32Array(MAX * 3);
  private readonly seed = new Float32Array(MAX);
  private readonly sources: Object3D[];
  private readonly tmp = new Vector3();
  private next = 0;
  private emit = 0;
  private time = 0;

  constructor(effect: WingEffect, wings: BuiltHat) {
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
    this.sources = wings.parts.filter(({ part }) => part.cubes.length && /^(left|right)/.test(part.name)).map(({ obj }) => obj);
    for (let i = 0; i < MAX; i++) this.life[i] = 0;
  }

  private spawn() {
    const src = this.sources[Math.floor(Math.random() * this.sources.length)];
    if (!src) return;
    const tip = /_tip$/.test(src.name);
    const right = /^right/.test(src.name);
    const w = tip ? 10 : 7;
    const u = 0.25 + Math.random() * 0.75;
    const x = (right ? -1 : 1) * u * w;
    this.tmp.set(x, 4 - Math.random() * 15 * (tip ? 1 - u * 0.3 : 1), 0);
    src.localToWorld(this.tmp);
    const i = this.next;
    this.next = (this.next + 1) % MAX;
    const s = this.style;
    this.pos.set([this.tmp.x, this.tmp.y, this.tmp.z], i * 3);
    this.vel.set([(Math.random() - 0.5) * s.drift, s.vy * (0.6 + Math.random() * 0.8), (Math.random() - 0.5) * s.drift], i * 3);
    this.tint.set(s.colors[Math.floor(Math.random() * s.colors.length)], i * 3);
    this.age[i] = 0;
    this.life[i] = s.life[0] + Math.random() * (s.life[1] - s.life[0]);
    this.seed[i] = Math.random() * 100;
  }

  step(dt: number, intensity: number) {
    dt = Math.min(dt, 0.05);
    this.time += dt;
    const s = this.style;
    this.emit += dt * s.rate * (0.35 + intensity * 1.4);
    while (this.emit >= 1) {
      this.emit -= 1;
      this.spawn();
    }
    for (let i = 0; i < MAX; i++) {
      const k = i * 3;
      const c = i * 4;
      if (this.age[i] >= this.life[i]) {
        this.col[c + 3] = 0;
        continue;
      }
      this.age[i] += dt;
      const t = this.age[i] / this.life[i];
      this.vel[k + 1] += s.gravity * dt;
      const sway = Math.sin(this.time * 3 + this.seed[i]) * s.drift * 0.6;
      this.pos[k] += (this.vel[k] + sway) * dt;
      this.pos[k + 1] += this.vel[k + 1] * dt;
      this.pos[k + 2] += this.vel[k + 2] * dt;
      const fade = Math.min(1, t * 6) * (1 - t * t);
      const flick = 1 - s.twinkle * 0.5 * (1 + Math.sin(this.time * 14 + this.seed[i] * 7));
      const a = Math.min(1, 2 * Math.max(0, fade * (0.45 + 0.55 * flick)));
      this.col[c] = this.tint[k];
      this.col[c + 1] = this.tint[k + 1];
      this.col[c + 2] = this.tint[k + 2];
      this.col[c + 3] = a;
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
