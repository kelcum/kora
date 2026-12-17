package app.vitra.cosmetics;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import net.minecraft.client.Minecraft;
import net.minecraft.client.model.Model;
import net.minecraft.client.model.geom.ModelPart;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import net.minecraft.client.renderer.rendertype.RenderTypes;
import net.minecraft.core.particles.DustParticleOptions;
import net.minecraft.core.particles.ParticleOptions;
import net.minecraft.core.particles.ParticleTypes;
import net.minecraft.resources.Identifier;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;

public final class Wings {
    private static final long FORGET_NS = 10_000_000_000L;
    private static final float PX = 0.9375f / 16f;
    private static final Random RANDOM = new Random();

    public record Pose(float sweep, float raise, float tip, float pitch, float air, float open) {}

    public record Loaded(WingModel model, Identifier texture, boolean glow, String effect) {}

    private static final Map<String, Loaded> loaded = new HashMap<>();
    private static final Set<String> failed = new HashSet<>();
    private static final Map<Integer, Motion> motions = new HashMap<>();
    private static long lastSweep;

    private Wings() {}

    public static Loaded get(String id) {
        if (id == null || failed.contains(id)) return null;
        Loaded w = loaded.get(id);
        if (w != null) return w;
        try {
            Hats.Baked b = Hats.bake("wings", id);
            JsonElement effect = b.def().get("effect");
            w = new Loaded(new WingModel(b.root(), b.def().getAsJsonObject("root"), b.glow()), b.texture(), b.glow(),
                effect == null || effect.isJsonNull() ? "" : effect.getAsString());
            loaded.put(id, w);
            return w;
        } catch (Exception e) {
            failed.add(id);
            VitraCosmetics.LOG.warn("Couldn't load wings {}", id, e);
            return null;
        }
    }

    public static Pose motion(AvatarRenderState s, Loaded wings) {
        long frame = Clock.now();
        if (frame - lastSweep > FORGET_NS / 2) {
            lastSweep = frame;
            Iterator<Motion> it = motions.values().iterator();
            while (it.hasNext()) if (frame - it.next().lastFrame > FORGET_NS) it.remove();
        }
        return motions.computeIfAbsent(s.id, k -> new Motion()).step(frame, s, wings.effect());
    }

    public static final class WingModel extends Model<Pose> {
        private record Joint(ModelPart part, float rx, float ry, float rz, int side, boolean tip) {}

        private final List<Joint> joints = new ArrayList<>();

        WingModel(ModelPart root, JsonObject def, boolean glow) {
            super(root, glow ? RenderTypes::entityTranslucentEmissive : RenderTypes::entityCutout);
            collect(root.getChild(def.get("name").getAsString()), def);
        }

        private void collect(ModelPart part, JsonObject def) {
            String name = def.get("name").getAsString();
            int side = name.startsWith("left") ? 1 : name.startsWith("right") ? -1 : 0;
            joints.add(new Joint(part, part.getInitialPose().xRot(), part.getInitialPose().yRot(), part.getInitialPose().zRot(), side, name.endsWith("_tip")));
            for (JsonElement e : def.getAsJsonArray("children")) {
                JsonObject child = e.getAsJsonObject();
                collect(part.getChild(child.get("name").getAsString()), child);
            }
        }

        @Override
        public void setupAnim(Pose p) {
            resetPose();
            for (Joint j : joints) {
                ModelPart m = j.part;
                if (j.side == 0) {
                    m.xRot = j.rx + p.pitch;
                } else if (j.tip) {
                    m.yRot = j.ry - j.side * p.tip;
                } else {
                    m.yRot = j.ry - j.side * p.sweep;
                    m.zRot = j.rz - j.side * p.raise;
                }
            }
        }
    }

    private static float clamp(float v, float lo, float hi) {
        return Math.max(lo, Math.min(hi, v));
    }

    private static float lerp(float a, float b, float t) {
        return a + (b - a) * t;
    }

    private static final class Motion {
        long lastFrame = Long.MIN_VALUE;
        private Pose pose = new Pose(1.25f, 0.04f, 0.95f, 0.1f, 0f, 0f);
        private double px, py, pz;
        private boolean seen;
        private float open, vo, air, phase, time, pitch, vp, emit;

        Pose step(long frame, AvatarRenderState s, String effect) {
            if (Clock.sameFrame(frame, lastFrame)) return pose;
            float dt = seen ? clamp((frame - lastFrame) / 1e9f, 0f, 0.05f) : 0f;
            lastFrame = frame;
            float speed = 0, vy = 0;
            if (seen && dt > 0) {
                double dx = s.x - px, dy = s.y - py, dz = s.z - pz;
                if (dx * dx + dy * dy + dz * dz < 100) {
                    speed = (float) (Math.sqrt(dx * dx + dz * dz) / dt);
                    vy = (float) (dy / dt);
                }
            } else if (!seen) {
                vo = 6f;
            }
            seen = true;
            px = s.x;
            py = s.y;
            pz = s.z;
            time += dt;

            boolean airborne = s.isFallFlying || Math.abs(vy) > 1.5f;
            float airTarget = airborne ? 1f : 0f;
            air += (airTarget - air) * Math.min(1f, dt * (airTarget > air ? 5f : 1.6f));
            float openTarget = s.isCrouching ? 0f : clamp(lerp(0.3f + Math.min(0.3f, speed * 0.05f), 1f, air), 0f, 1f);
            vo += ((openTarget - open) * 26f - vo * 8f) * dt;
            open = clamp(open + vo * dt, -0.1f, 1.15f);

            float freq = lerp(0.55f, 2.6f, air) + speed * 0.07f;
            phase += (float) (Math.PI * 2) * freq * dt;
            float amp = (lerp(0.07f, 0.5f, air) + speed * 0.01f) * clamp(open * 1.4f, 0.15f, 1f);
            float flap = (float) Math.sin(phase);

            float drag = clamp(speed * 0.035f, 0f, 0.35f);
            vp += ((drag - pitch) * 40f - vp * 9f) * dt;
            pitch += vp * dt;

            pose = new Pose(
                lerp(1.25f, 0.28f, open) + amp * flap + (float) Math.sin(time * 1.6f) * 0.025f,
                lerp(0.04f, 0.3f, open) + amp * 0.55f * (float) Math.cos(phase),
                lerp(0.95f, 0.06f, open) + amp * 0.65f * (float) Math.sin(phase - 0.9f),
                0.1f + pitch,
                air,
                clamp(open, 0f, 1f));

            if (dt > 0 && !effect.isEmpty() && !s.isInvisible && !Minecraft.getInstance().isPaused() && Auras.near(s)) {
                emit += dt * (4f + air * 10f + Math.min(3f, speed * 0.6f));
                while (emit >= 1f) {
                    emit -= 1f;
                    spawn(s, effect, pose);
                }
            }
            return pose;
        }
    }

    private static void spawn(AvatarRenderState s, String effect, Pose pose) {
        ClientLevel level = Minecraft.getInstance().level;
        if (level == null) return;
        int side = RANDOM.nextBoolean() ? 1 : -1;
        float u = 0.35f + RANDOM.nextFloat() * 0.65f;
        float r = u * 17f;
        float sweep = pose.sweep + pose.tip * u * 0.6f;
        float lateral = side * (1.25f + r * (float) Math.cos(sweep));
        float back = 2.4f + r * (float) Math.sin(sweep);
        float down = 1.5f - 4f + RANDOM.nextFloat() * 15f * (1f - u * 0.35f) - r * (float) Math.sin(pose.raise);
        float height = (s.isCrouching ? 19f : 24f) - down;
        double body = Math.toRadians(s.bodyRot);
        double lx = Math.cos(body), lz = Math.sin(body);
        double bx = Math.sin(body), bz = -Math.cos(body);
        double x = s.x + (lx * lateral + bx * back) * PX;
        double y = s.y + height * PX;
        double z = s.z + (lz * lateral + bz * back) * PX;
        double jx = (RANDOM.nextDouble() - 0.5) * 0.02, jz = (RANDOM.nextDouble() - 0.5) * 0.02;
        ParticleOptions particle;
        double vy;
        switch (effect) {
            case "feathers" -> {
                float roll = RANDOM.nextFloat();
                particle = roll < 0.55f ? ParticleTypes.WHITE_ASH : roll < 0.8f ? new DustParticleOptions(0xFFE7A6, 1.12f) : ParticleTypes.END_ROD;
                vy = particle == ParticleTypes.END_ROD ? -0.008 : -0.02;
                jx *= 0.4;
                jz *= 0.4;
            }
            case "embers" -> {
                float roll = RANDOM.nextFloat();
                particle = roll < 0.5f ? ParticleTypes.SMALL_FLAME : roll < 0.8f ? new DustParticleOptions(0xFF5A1F, 1.28f) : ParticleTypes.SMOKE;
                vy = 0.025;
            }
            case "shimmer" -> {
                float roll = RANDOM.nextFloat();
                particle = roll < 0.2f ? ParticleTypes.END_ROD : new DustParticleOptions(roll < 0.75f ? 0x4FB6FF : 0x9DE8FF, 1.2f);
                vy = -0.01;
            }
            case "glitter" -> {
                int[] colors = {0xFF9AD8, 0xC7A2FF, 0x8FF4E2, 0xFFFFFF};
                float roll = RANDOM.nextFloat();
                particle = roll < 0.12f ? ParticleTypes.END_ROD : new DustParticleOptions(colors[RANDOM.nextInt(colors.length)], 0.96f);
                vy = particle == ParticleTypes.END_ROD ? -0.006 : -0.012;
            }
            default -> {
                return;
            }
        }
        level.addParticle(particle, true, true, x, y, z, jx, vy, jz);
    }
}
