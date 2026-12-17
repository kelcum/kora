import { useEffect, useRef } from "react";
import * as skinview3d from "skinview3d";
import { Box3, Group } from "three";
import { applyHatPose, buildHat, HatMotion, type BuiltHat, type HatDef } from "./hats";
import type { AnimatedCape } from "./vitraCape";
import { applyWingPose, WingEffects, WingMotion, type WingDef } from "./wings";
import { applyAuraPose, AuraEffects, type AuraDef } from "./auras";

export type ViewAngle = "front" | "back" | "left" | "right" | "showcase";
export type AnimationKind = "idle" | "walk" | "run" | "wave" | "crouch" | "none";

const ANGLES: Record<ViewAngle, number> = { front: 0, right: Math.PI / 2, back: Math.PI, left: -Math.PI / 2, showcase: Math.PI * 1.22 };

function makeAnimation(kind: AnimationKind) {
  switch (kind) {
    case "idle":
      return new skinview3d.IdleAnimation();
    case "walk":
      return new skinview3d.WalkingAnimation();
    case "run":
      return new skinview3d.RunningAnimation();
    case "wave":
      return new skinview3d.WaveAnimation();
    case "crouch":
      return new skinview3d.CrouchAnimation();
    default:
      return null;
  }
}

export function SkinViewer3D({
  skin,
  model,
  cape,
  elytra,
  animation,
  autoRotate,
  view,
  viewNonce,
  zoom,
  nameTag,
  rotateSpeed = 1.4,
  interactive = true,
  hat = null,
  wings = null,
  aura = null,
}: {
  skin: string;
  model: "classic" | "slim";
  cape: string | AnimatedCape | null;
  elytra: boolean;
  animation: AnimationKind;
  autoRotate: boolean;
  view: ViewAngle;
  viewNonce: number;
  zoom: number;
  nameTag?: string | null;
  rotateSpeed?: number;
  interactive?: boolean;
  hat?: HatDef | null;
  wings?: WingDef | null;
  aura?: AuraDef | null;
}) {
  const wrapRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const viewerRef = useRef<skinview3d.SkinViewer | null>(null);
  const animationRef = useRef(animation);
  animationRef.current = animation;
  const zoomRef = useRef(zoom);
  zoomRef.current = zoom;
  const fitRef = useRef(1);
  const frameRef = useRef({ hatShift: 0, hatFit: 1, auraShift: 0, auraFit: 1 });
  const reframe = () => {
    const v = viewerRef.current;
    if (!v) return;
    const f = frameRef.current;
    v.playerWrapper.position.y = f.hatShift + f.auraShift;
    fitRef.current = Math.min(f.hatFit, f.auraFit);
    v.zoom = zoomRef.current * fitRef.current;
  };

  useEffect(() => {
    const canvas = canvasRef.current!;
    const wrap = wrapRef.current!;
    const viewer = new skinview3d.SkinViewer({
      canvas,
      width: wrap.clientWidth,
      height: wrap.clientHeight,
      pixelRatio: "match-device",
      fov: 40,
      zoom: 0.85,
    });
    viewer.background = null;
    viewer.controls.enablePan = false;
    viewer.controls.enableDamping = true;
    viewer.controls.minDistance = 22;
    viewer.controls.maxDistance = 90;
    viewer.globalLight.intensity = 2.6;
    viewer.cameraLight.intensity = 0.9;
    viewerRef.current = viewer;

    const ro = new ResizeObserver(() => viewer.setSize(wrap.clientWidth, wrap.clientHeight));
    ro.observe(wrap);
    const syncPause = () => {
      viewer.renderPaused = document.hidden || document.documentElement.dataset.idle === "true";
    };
    const mo = new MutationObserver(syncPause);
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ["data-idle"] });
    document.addEventListener("visibilitychange", syncPause);
    return () => {
      ro.disconnect();
      mo.disconnect();
      document.removeEventListener("visibilitychange", syncPause);
      viewer.dispose();
      viewerRef.current = null;
    };
  }, []);

  useEffect(() => {
    viewerRef.current?.loadSkin(skin, { model: model === "slim" ? "slim" : "default" });
  }, [skin, model]);

  useEffect(() => {
    const v = viewerRef.current;
    if (!v) return;
    const backEquipment = elytra ? "elytra" : "cape";
    if (!cape || (wings && !elytra)) return void v.resetCape();
    if (typeof cape === "string") return void v.loadCape(cape, { backEquipment });
    v.loadCape(cape.frames[0], { backEquipment });
    if (cape.frames.length < 2) return;
    let i = 0;
    const timer = setInterval(() => {
      i = (i + 1) % cape.frames.length;
      const g = v.capeCanvas.getContext("2d")!;
      g.clearRect(0, 0, v.capeCanvas.width, v.capeCanvas.height);
      g.drawImage(cape.frames[i], 0, 0, v.capeCanvas.width, v.capeCanvas.height);
      const map = v.playerObject.cape.map ?? v.playerObject.elytra.map;
      if (map) map.needsUpdate = true;
    }, Math.max(30, cape.delay));
    return () => clearInterval(timer);
  }, [cape, elytra, wings]);

  useEffect(() => {
    const v = viewerRef.current;
    if (!v) return;
    const anim = makeAnimation(animation);
    if (anim) anim.speed = animation === "run" ? 0.9 : 0.75;
    v.animation = anim;
  }, [animation]);

  useEffect(() => {
    const v = viewerRef.current;
    if (!v || !hat) return;
    let built: BuiltHat | null = null;
    let raf = 0;
    let gone = false;
    const motion = new HatMotion();
    motion.drop();
    const img = new Image();
    img.src = hat.image;
    img
      .decode()
      .then(() => {
        if (gone) return;
        const h = buildHat(hat, img);
        built = h;
        v.playerObject.skin.head.add(h.root);
        v.playerWrapper.updateMatrixWorld(true);
        const top = new Box3().setFromObject(h.root).max.y - v.playerWrapper.position.y;
        frameRef.current.hatShift = -Math.max(0, top - 16) / 2;
        frameRef.current.hatFit = Math.min(1, 42 / (top + 22));
        reframe();
        let last = performance.now();
        let amp = 0.3;
        const tick = (now: number) => {
          raf = requestAnimationFrame(tick);
          const dt = (now - last) / 1000;
          last = now;
          if (v.renderPaused) return;
          const skin = v.playerObject.skin;
          const kind = animationRef.current;
          const leg = skin.rightLeg.rotation.x;
          amp = Math.max(amp * 0.995, Math.abs(leg), 0.3);
          const moving = kind === "walk" || kind === "run";
          const s = Math.max(-1, Math.min(1, leg / amp));
          applyHatPose(
            h,
            motion.step(dt, {
              yaw: (-skin.head.rotation.y * 180) / Math.PI,
              speed: kind === "run" ? 5.6 : kind === "walk" ? 3 : 0,
              vy: 0,
              walkPhase: Math.asin(s) / 0.6662,
              walkAmount: moving ? (kind === "run" ? 1 : 0.6) : 0,
            }),
          );
        };
        raf = requestAnimationFrame(tick);
      })
      .catch(() => {});
    return () => {
      gone = true;
      cancelAnimationFrame(raf);
      if (built) {
        built.root.removeFromParent();
        frameRef.current.hatShift = 0;
        frameRef.current.hatFit = 1;
        reframe();
        built.dispose();
      }
    };
  }, [hat]);

  useEffect(() => {
    const v = viewerRef.current;
    if (!v || !wings || elytra) return;
    let built: BuiltHat | null = null;
    let fx: WingEffects | null = null;
    let raf = 0;
    let gone = false;
    const holder = new Group();
    holder.position.y = 6;
    const motion = new WingMotion();
    motion.unfold();
    const img = new Image();
    img.src = wings.image;
    img
      .decode()
      .then(() => {
        if (gone) return;
        const w = buildHat(wings, img);
        built = w;
        holder.add(w.root);
        v.playerObject.skin.body.add(holder);
        if (wings.effect) {
          const effects = new WingEffects(wings.effect, w);
          fx = effects;
          v.scene.add(effects.points);
        }
        let last = performance.now();
        const tick = (now: number) => {
          raf = requestAnimationFrame(tick);
          const dt = (now - last) / 1000;
          last = now;
          if (v.renderPaused) return;
          const kind = animationRef.current;
          applyWingPose(
            w,
            motion.step(dt, {
              speed: kind === "run" ? 5.6 : kind === "walk" ? 3 : 0,
              vy: 0,
              crouching: kind === "crouch",
              flying: false,
              rest: 0.5,
              show: true,
            }),
          );
          fx?.step(dt, motion.intensity);
        };
        raf = requestAnimationFrame(tick);
      })
      .catch(() => {});
    return () => {
      gone = true;
      cancelAnimationFrame(raf);
      holder.removeFromParent();
      if (built) built.dispose();
      if (fx) fx.dispose();
    };
  }, [wings, elytra]);

  useEffect(() => {
    const v = viewerRef.current;
    if (!v || !aura) return;
    let built: BuiltHat | null = null;
    let fx: AuraEffects | null = null;
    let raf = 0;
    let gone = false;
    const img = new Image();
    img.src = aura.image;
    img
      .decode()
      .then(() => {
        if (gone) return;
        const a = buildHat(aura, img);
        built = a;
        v.playerObject.add(a.root);
        frameRef.current.auraShift = 5;
        frameRef.current.auraFit = 0.86;
        reframe();
        if (aura.effect) {
          const effects = new AuraEffects(aura.effect);
          fx = effects;
          a.root.add(effects.points);
        }
        let last = performance.now();
        let time = 0;
        const tick = (now: number) => {
          raf = requestAnimationFrame(tick);
          const dt = Math.min(0.05, (now - last) / 1000);
          last = now;
          if (v.renderPaused) return;
          time += dt;
          applyAuraPose(a, time);
          fx?.step(dt);
        };
        raf = requestAnimationFrame(tick);
      })
      .catch(() => {});
    return () => {
      gone = true;
      cancelAnimationFrame(raf);
      if (fx) fx.dispose();
      frameRef.current.auraShift = 0;
      frameRef.current.auraFit = 1;
      reframe();
      if (built) {
        built.root.removeFromParent();
        built.dispose();
      }
    };
  }, [aura]);

  useEffect(() => {
    const v = viewerRef.current;
    if (!v) return;
    v.autoRotate = autoRotate;
    v.autoRotateSpeed = rotateSpeed;
  }, [autoRotate, rotateSpeed]);

  useEffect(() => {
    const v = viewerRef.current;
    if (v) v.controls.enableZoom = interactive;
  }, [interactive]);

  useEffect(() => {
    const v = viewerRef.current;
    if (v) v.zoom = zoom * fitRef.current;
  }, [zoom]);

  useEffect(() => {
    const v = viewerRef.current;
    if (v) v.nameTag = nameTag ?? null;
  }, [nameTag]);

  useEffect(() => {
    const v = viewerRef.current;
    if (!v) return;
    const dist = v.camera.position.length();
    const a = ANGLES[view];
    const up = view === "showcase" ? 0.22 : 0;
    const flat = Math.sqrt(1 - up * up) * dist;
    v.camera.position.set(Math.sin(a) * flat, up * dist, Math.cos(a) * flat);
    v.playerWrapper.rotation.y = 0;
    v.playerObject.rotation.y = 0;
    v.controls.update();
  }, [view, viewNonce]);

  return (
    <div ref={wrapRef} className="skin-canvas-wrap">
      <canvas ref={canvasRef} />
    </div>
  );
}

export function defaultSkin(accent = "#5b7cfa"): string {
  const c = document.createElement("canvas");
  c.width = 64;
  c.height = 64;
  const g = c.getContext("2d")!;
  const fill = (color: string, x: number, y: number, w: number, h: number) => {
    g.fillStyle = color;
    g.fillRect(x, y, w, h);
  };
  const skin = "#d9a77f";
  const hair = "#3a2a22";
  const pants = "#2b3249";
  const shoes = "#17181f";
  const shirtDark = "#2e3d7a";
  fill(skin, 0, 8, 32, 8);
  fill(hair, 8, 0, 8, 8);
  fill(skin, 16, 0, 8, 8);
  fill(hair, 0, 8, 32, 2);
  fill(hair, 24, 8, 8, 6);
  fill(hair, 0, 10, 2, 3);
  fill(hair, 22, 10, 2, 3);
  fill("#ffffff", 9, 12, 2, 1);
  fill("#ffffff", 13, 12, 2, 1);
  fill("#3b4a8a", 10, 12, 1, 1);
  fill("#3b4a8a", 13, 12, 1, 1);
  fill("#b07a5a", 11, 14, 2, 1);
  fill(accent, 16, 16, 24, 16);
  fill(shirtDark, 20, 16, 8, 4);
  fill(shirtDark, 20, 28, 8, 4);
  fill("#ffffff22", 23, 20, 2, 8);
  fill(skin, 40, 16, 16, 16);
  fill(accent, 40, 20, 16, 4);
  fill(accent, 44, 16, 4, 4);
  fill(skin, 32, 48, 16, 16);
  fill(accent, 32, 52, 16, 4);
  fill(accent, 36, 48, 4, 4);
  fill(pants, 0, 16, 16, 16);
  fill(shoes, 0, 30, 16, 2);
  fill(shoes, 8, 16, 4, 4);
  fill(pants, 16, 48, 16, 16);
  fill(shoes, 16, 62, 16, 2);
  fill(shoes, 24, 48, 4, 4);
  return c.toDataURL("image/png");
}
