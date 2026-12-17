import {
  AmbientLight,
  Box3,
  BoxGeometry,
  BufferAttribute,
  CanvasTexture,
  DirectionalLight,
  DoubleSide,
  FrontSide,
  Group,
  Mesh,
  MeshStandardMaterial,
  NearestFilter,
  Object3D,
  PerspectiveCamera,
  Scene,
  Vector3,
  WebGLRenderer,
} from "three";

export interface HatCube {
  from: [number, number, number];
  size: [number, number, number];
  uv: [number, number];
  inflate: number;
}

export interface HatPart {
  name: string;
  pivot: [number, number, number];
  rotation: [number, number, number];
  flex: number;
  bob: number;
  cubes: HatCube[];
  children: HatPart[];
}

export interface HatDef {
  id: string;
  name: string;
  order: number;
  glow: boolean;
  double?: boolean;
  texture: [number, number];
  root: HatPart;
  image: string;
}

const models = import.meta.glob<HatDef>("./hats/*.json", { eager: true, import: "default" });
const images = import.meta.glob<string>("./hats/*.png", { eager: true, query: "?url", import: "default" });

export const HATS: HatDef[] = Object.entries(models)
  .map(([path, def]) => ({ ...def, image: images[path.replace(/\.json$/, ".png")] }))
  .sort((a, b) => a.order - b.order);

export const hatById = (id: string | null | undefined) => HATS.find((h) => h.id === id) ?? null;

const DEG = Math.PI / 180;

function setUVs(box: BoxGeometry, u: number, v: number, w: number, h: number, d: number, tw: number, th: number) {
  const quad = (x1: number, y1: number, x2: number, y2: number) => [
    [x1 / tw, 1 - y2 / th],
    [x2 / tw, 1 - y2 / th],
    [x2 / tw, 1 - y1 / th],
    [x1 / tw, 1 - y1 / th],
  ];
  const top = quad(u + d, v, u + w + d, v + d);
  const bottom = quad(u + w + d, v, u + w * 2 + d, v + d);
  const left = quad(u, v + d, u + d, v + d + h);
  const front = quad(u + d, v + d, u + w + d, v + d + h);
  const right = quad(u + w + d, v + d, u + w + d * 2, v + h + d);
  const back = quad(u + w + d * 2, v + d, u + w * 2 + d * 2, v + h + d);
  const order = [
    [right[3], right[2], right[0], right[1]],
    [left[3], left[2], left[0], left[1]],
    [top[3], top[2], top[0], top[1]],
    [bottom[0], bottom[1], bottom[3], bottom[2]],
    [front[3], front[2], front[0], front[1]],
    [back[3], back[2], back[0], back[1]],
  ];
  const uv = box.attributes.uv as BufferAttribute;
  uv.set(new Float32Array(order.flat(2)));
  uv.needsUpdate = true;
}

export interface BuiltHat {
  root: Group;
  parts: { obj: Object3D; part: HatPart }[];
  dispose: () => void;
}

export function buildHat(def: HatDef, image: HTMLImageElement): BuiltHat {
  const canvas = document.createElement("canvas");
  canvas.width = image.naturalWidth;
  canvas.height = image.naturalHeight;
  canvas.getContext("2d")!.drawImage(image, 0, 0);
  const texture = new CanvasTexture(canvas);
  texture.magFilter = NearestFilter;
  texture.minFilter = NearestFilter;
  const material = new MeshStandardMaterial({
    map: texture,
    side: def.double ? DoubleSide : FrontSide,
    depthWrite: !(def.glow && def.double),
    transparent: true,
    alphaTest: 1e-5,
    ...(def.glow ? { emissive: 0xffffff, emissiveMap: texture, emissiveIntensity: 0.9 } : {}),
  });
  const [tw, th] = def.texture;
  const geometries: BoxGeometry[] = [];
  const parts: BuiltHat["parts"] = [];

  const build = (part: HatPart): Group => {
    const g = new Group();
    g.name = part.name;
    g.position.set(part.pivot[0], -part.pivot[1], -part.pivot[2]);
    g.rotation.order = "ZYX";
    g.rotation.set(part.rotation[0] * DEG, -part.rotation[1] * DEG, -part.rotation[2] * DEG);
    for (const c of part.cubes) {
      const [w, h, d] = c.size;
      const i = c.inflate * 2;
      const box = new BoxGeometry(w + i, h + i, d + i);
      setUVs(box, c.uv[0], c.uv[1], w, h, d, tw, th);
      geometries.push(box);
      const mesh = new Mesh(box, material);
      mesh.position.set(c.from[0] + w / 2, -(c.from[1] + h / 2), -(c.from[2] + d / 2));
      g.add(mesh);
    }
    parts.push({ obj: g, part });
    for (const child of part.children) g.add(build(child));
    return g;
  };

  const root = build(def.root);
  return {
    root,
    parts,
    dispose: () => {
      geometries.forEach((b) => b.dispose());
      material.dispose();
      texture.dispose();
    },
  };
}

export interface HatInput {
  yaw: number;
  speed: number;
  vy: number;
  walkPhase: number;
  walkAmount: number;
}

export interface HatPose {
  pitch: number;
  roll: number;
  lagPitch: number;
  lagRoll: number;
  lift: number;
  twist: number;
  time: number;
}

const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));

export class HatMotion {
  private pitch = 0;
  private roll = 0;
  private vp = 0;
  private vr = 0;
  private lp = 0;
  private lr = 0;
  private vlp = 0;
  private vlr = 0;
  private lift = 0;
  private vl = 0;
  private twist = 0;
  private vt = 0;
  private lastYaw: number | null = null;
  private time = 0;

  drop(height = 7) {
    this.lift = height;
    this.vl = 0;
  }

  step(dt: number, input: HatInput): HatPose {
    dt = clamp(dt, 0, 0.05);
    this.time += dt;
    let yawRate = 0;
    if (this.lastYaw !== null && dt > 0) {
      let d = input.yaw - this.lastYaw;
      d = ((((d + 180) % 360) + 360) % 360) - 180;
      yawRate = clamp(d / dt, -720, 720);
    }
    this.lastYaw = input.yaw;

    const swing = Math.sin(input.walkPhase * 0.6662) * input.walkAmount;
    const tp = clamp(-input.speed * 0.032, -0.22, 0.22);
    const tr = clamp(-yawRate * 0.0009, -0.3, 0.3) + swing * 0.07;
    const tl = clamp(-input.vy * 0.1, -0.45, 1.2) + Math.abs(Math.cos(input.walkPhase * 0.6662)) * input.walkAmount * 0.3;

    const k = 90;
    const c = 10;
    this.vp += ((tp - this.pitch) * k - this.vp * c) * dt;
    this.vr += ((tr - this.roll) * k - this.vr * c) * dt;
    this.pitch += this.vp * dt;
    this.roll += this.vr * dt;

    const k2 = 38;
    const c2 = 5.5;
    this.vlp += ((this.pitch - this.lp) * k2 - this.vlp * c2) * dt;
    this.vlr += ((this.roll - this.lr) * k2 - this.vlr * c2) * dt;
    this.lp += this.vlp * dt;
    this.lr += this.vlr * dt;

    const tt = clamp(-yawRate * 0.0007, -0.28, 0.28);
    this.vt += ((tt - this.twist) * 70 - this.vt * 9) * dt;
    this.twist += this.vt * dt;

    const k3 = 140;
    const c3 = 9;
    this.vl += ((tl - this.lift) * k3 - this.vl * c3) * dt;
    this.lift += this.vl * dt;
    if (this.lift < -0.6) {
      this.lift = -0.6;
      this.vl = Math.abs(this.vl) * 0.35;
    }

    return {
      pitch: this.pitch,
      roll: this.roll,
      lagPitch: this.lp - this.pitch,
      lagRoll: this.lr - this.roll + Math.sin(this.time * 1.3) * 0.025,
      lift: this.lift,
      twist: this.twist,
      time: this.time,
    };
  }
}

export function applyHatPose(hat: BuiltHat, pose: HatPose) {
  for (const { obj, part } of hat.parts) {
    const base = part.rotation;
    if (part.name === "hat") {
      obj.position.y = -part.pivot[1] + pose.lift;
      obj.rotation.x = base[0] * DEG + pose.pitch * part.flex;
      obj.rotation.y = -base[1] * DEG - pose.twist;
      obj.rotation.z = -base[2] * DEG - pose.roll * part.flex;
    } else {
      obj.position.y = -part.pivot[1] + Math.sin(pose.time * 2.2) * part.bob;
      obj.rotation.x = base[0] * DEG + (pose.lagPitch + pose.pitch * 0.35) * part.flex;
      obj.rotation.z = -base[2] * DEG - (pose.lagRoll + pose.roll * 0.35) * part.flex;
    }
  }
}

export function loadHatImage(def: HatDef): Promise<HTMLImageElement> {
  const img = new Image();
  img.src = def.image;
  return img.decode().then(() => img);
}

let thumbRenderer: WebGLRenderer | null = null;
const thumbs = new Map<string, Promise<string>>();

export interface ThumbStand {
  size: [number, number, number];
  y: number;
  dir: [number, number, number];
}

export function modelThumb(def: HatDef, stand: ThumbStand, pose: (built: BuiltHat) => void, size = 112): Promise<string> {
  const key = `${def.id}:${size}`;
  let p = thumbs.get(key);
  if (!p) {
    p = loadHatImage(def).then((img) => {
      thumbRenderer ??= new WebGLRenderer({ alpha: true, antialias: true, preserveDrawingBuffer: true });
      const r = thumbRenderer;
      r.setPixelRatio(1);
      r.setSize(size, size, false);
      r.setClearColor(0x000000, 0);
      const scene = new Scene();
      scene.add(new AmbientLight(0xffffff, 1.7));
      const sun = new DirectionalLight(0xffffff, 1.6);
      sun.position.set(-6, 12, 10);
      scene.add(sun);
      const standMat = new MeshStandardMaterial({ color: 0x8f86a8, transparent: true, opacity: 0.35 });
      const standBox = new BoxGeometry(...stand.size);
      const standMesh = new Mesh(standBox, standMat);
      standMesh.position.y = stand.y;
      scene.add(standMesh);
      const built = buildHat(def, img);
      const holder = new Group();
      holder.add(built.root);
      scene.add(holder);
      pose(built);
      const box = new Box3().setFromObject(holder).union(new Box3().setFromObject(standMesh));
      const center = box.getCenter(new Vector3());
      const radius = box.getSize(new Vector3()).length() / 2;
      const cam = new PerspectiveCamera(30, 1, 0.1, 500);
      const dist = radius / Math.sin((15 * Math.PI) / 180);
      cam.position.copy(center).addScaledVector(new Vector3(...stand.dir).normalize(), dist);
      cam.lookAt(center);
      r.render(scene, cam);
      const url = r.domElement.toDataURL("image/png");
      built.dispose();
      standBox.dispose();
      standMat.dispose();
      return url;
    });
    thumbs.set(key, p);
    p.catch(() => thumbs.delete(key));
  }
  return p;
}

export function hatThumb(def: HatDef, size = 112): Promise<string> {
  return modelThumb(
    def,
    { size: [8, 8, 8], y: 4, dir: [0.62, 0.42, 1] },
    (built) => applyHatPose(built, { pitch: 0, roll: 0, lagPitch: 0, lagRoll: 0, lift: 0, twist: 0, time: 0 }),
    size,
  );
}
