package app.vitra.cosmetics;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.mojang.blaze3d.platform.NativeImage;
import net.minecraft.client.Minecraft;
import net.minecraft.client.model.Model;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.model.geom.ModelPart;
import net.minecraft.client.model.geom.PartPose;
import net.minecraft.client.model.geom.builders.CubeDeformation;
import net.minecraft.client.model.geom.builders.CubeListBuilder;
import net.minecraft.client.model.geom.builders.LayerDefinition;
import net.minecraft.client.model.geom.builders.MeshDefinition;
import net.minecraft.client.model.geom.builders.PartDefinition;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import net.minecraft.client.renderer.rendertype.RenderTypes;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.core.particles.DustParticleOptions;
import net.minecraft.core.particles.ParticleOptions;
import net.minecraft.core.particles.ParticleTypes;
import net.minecraft.resources.Identifier;

import java.io.FileNotFoundException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;

public final class Hats {
    private static final float DEG = (float) (Math.PI / 180.0);
    private static final long FORGET_NS = 10_000_000_000L;
    private static final Random RANDOM = new Random();

    public record Pose(float pitch, float roll, float lagPitch, float lagRoll, float lift, float twist, float time) {}

    public record Loaded(HatModel model, Identifier texture, boolean glow, String effect) {}

    private static final Map<String, Loaded> loaded = new HashMap<>();
    private static final Set<String> failed = new HashSet<>();
    private static final Map<Integer, Motion> motions = new HashMap<>();
    private static long lastSweep;

    private Hats() {}

    public static Loaded get(String id) {
        if (id == null || failed.contains(id)) return null;
        Loaded hat = loaded.get(id);
        if (hat != null) return hat;
        try {
            hat = load(id);
            loaded.put(id, hat);
            return hat;
        } catch (Exception e) {
            failed.add(id);
            VitraCosmetics.LOG.warn("Couldn't load hat {}", id, e);
            return null;
        }
    }

    private static InputStream resource(String path) throws FileNotFoundException {
        InputStream in = Hats.class.getResourceAsStream(path);
        if (in == null) throw new FileNotFoundException(path);
        return in;
    }

    public record Baked(ModelPart root, JsonObject def, Identifier texture, boolean glow) {}

    static Baked bake(String kind, String id) throws Exception {
        if (!id.matches("[a-z]{1,32}")) throw new IllegalArgumentException("bad " + kind + " id " + id);
        JsonObject def;
        try (InputStream in = resource("/assets/vitra/" + kind + "/" + id + ".json")) {
            def = JsonParser.parseReader(new InputStreamReader(in, StandardCharsets.UTF_8)).getAsJsonObject();
        }
        byte[] png;
        try (InputStream in = resource("/assets/vitra/textures/" + kind + "/" + id + ".png")) {
            png = in.readAllBytes();
        }
        NativeImage image = NativeImage.read(png);
        Identifier texture = Identifier.fromNamespaceAndPath("vitra", kind + "/" + id);
        Minecraft.getInstance().getTextureManager().register(texture, new DynamicTexture(() -> "Vitra " + kind + " " + id, image));
        JsonArray size = def.getAsJsonArray("texture");
        MeshDefinition mesh = new MeshDefinition();
        addPart(mesh.getRoot(), def.getAsJsonObject("root"));
        ModelPart baked = LayerDefinition.create(mesh, size.get(0).getAsInt(), size.get(1).getAsInt()).bakeRoot();
        return new Baked(baked, def, texture, def.get("glow").getAsBoolean());
    }

    private static Loaded load(String id) throws Exception {
        Baked b = bake("hats", id);
        JsonElement effect = b.def().get("effect");
        return new Loaded(new HatModel(b.root(), b.def().getAsJsonObject("root"), b.glow()), b.texture(), b.glow(),
            effect == null || effect.isJsonNull() ? "" : effect.getAsString());
    }

    private static float[] floats(JsonObject o, String key) {
        JsonArray a = o.getAsJsonArray(key);
        float[] out = new float[a.size()];
        for (int i = 0; i < out.length; i++) out[i] = a.get(i).getAsFloat();
        return out;
    }

    private static void addPart(PartDefinition parent, JsonObject p) {
        CubeListBuilder cubes = CubeListBuilder.create();
        for (JsonElement e : p.getAsJsonArray("cubes")) {
            JsonObject c = e.getAsJsonObject();
            float[] from = floats(c, "from"), size = floats(c, "size"), uv = floats(c, "uv");
            cubes.texOffs((int) uv[0], (int) uv[1])
                .addBox(from[0], from[1], from[2], size[0], size[1], size[2], new CubeDeformation(c.get("inflate").getAsFloat()));
        }
        float[] pivot = floats(p, "pivot"), rot = floats(p, "rotation");
        PartDefinition part = parent.addOrReplaceChild(p.get("name").getAsString(), cubes,
            PartPose.offsetAndRotation(pivot[0], pivot[1], pivot[2], rot[0] * DEG, rot[1] * DEG, rot[2] * DEG));
        for (JsonElement e : p.getAsJsonArray("children")) addPart(part, e.getAsJsonObject());
    }

    public static Pose motion(AvatarRenderState s, Loaded hat) {
        long frame = Clock.now();
        if (frame - lastSweep > FORGET_NS / 2) {
            lastSweep = frame;
            Iterator<Motion> it = motions.values().iterator();
            while (it.hasNext()) if (frame - it.next().lastFrame > FORGET_NS) it.remove();
        }
        return motions.computeIfAbsent(s.id, k -> new Motion()).step(frame, s, hat.effect());
    }

    public static final class HatModel extends Model<Pose> {
        private record Flex(ModelPart part, PartPose rest, float flex, float bob, boolean top) {}

        private final List<Flex> flexes = new ArrayList<>();

        HatModel(ModelPart root, JsonObject def, boolean glow) {
            super(root, glow ? RenderTypes::entityTranslucentEmissive : RenderTypes::entityCutout);
            collect(root.getChild(def.get("name").getAsString()), def, true);
        }

        private void collect(ModelPart part, JsonObject def, boolean top) {
            flexes.add(new Flex(part, part.getInitialPose(), def.get("flex").getAsFloat(), def.get("bob").getAsFloat(), top));
            for (JsonElement e : def.getAsJsonArray("children")) {
                JsonObject child = e.getAsJsonObject();
                collect(part.getChild(child.get("name").getAsString()), child, false);
            }
        }

        @Override
        public void setupAnim(Pose p) {
            resetPose();
            for (Flex f : flexes) {
                ModelPart m = f.part;
                if (f.top) {
                    m.y = f.rest.y() - p.lift;
                    m.xRot = f.rest.xRot() + p.pitch * f.flex;
                    m.yRot = f.rest.yRot() + p.twist;
                    m.zRot = f.rest.zRot() + p.roll * f.flex;
                } else {
                    m.y = f.rest.y() - (float) Math.sin(p.time * 2.2f) * f.bob;
                    m.xRot = f.rest.xRot() + (p.lagPitch + p.pitch * 0.35f) * f.flex;
                    m.zRot = f.rest.zRot() + (p.lagRoll + p.roll * 0.35f) * f.flex;
                }
            }
        }
    }

    private static final class Motion {
        long lastFrame = Long.MIN_VALUE;
        private Pose pose = new Pose(0, 0, 0, 0, 0, 0, 0);
        private double px, py, pz;
        private float lastYaw;
        private boolean seen;
        private float pitch, roll, vp, vr, lp, lr, vlp, vlr, lift, vl, twist, vt, time, emit;

        private static float clamp(float v, float lo, float hi) {
            return Math.max(lo, Math.min(hi, v));
        }

        Pose step(long frame, AvatarRenderState s, String effect) {
            if (Clock.sameFrame(frame, lastFrame)) return pose;
            float dt = seen ? clamp((frame - lastFrame) / 1e9f, 0f, 0.05f) : 0f;
            lastFrame = frame;
            float yaw = s.bodyRot + s.yRot;
            float speed = 0, vy = 0, yawRate = 0;
            if (seen && dt > 0) {
                double dx = s.x - px, dy = s.y - py, dz = s.z - pz;
                if (dx * dx + dy * dy + dz * dz < 100) {
                    double body = Math.toRadians(s.bodyRot);
                    speed = (float) ((dx * -Math.sin(body) + dz * Math.cos(body)) / dt);
                    vy = (float) (dy / dt);
                }
                float d = yaw - lastYaw;
                d = ((d + 180f) % 360f + 360f) % 360f - 180f;
                yawRate = clamp(d / dt, -720f, 720f);
            }
            seen = true;
            px = s.x;
            py = s.y;
            pz = s.z;
            lastYaw = yaw;
            time += dt;

            float amount = Math.min(1f, s.walkAnimationSpeed);
            float phase = s.walkAnimationPos * 0.6662f;
            float swing = (float) Math.sin(phase) * amount;
            float tp = clamp(-speed * 0.032f, -0.22f, 0.22f);
            float tr = clamp(-yawRate * 0.0009f, -0.3f, 0.3f) + swing * 0.07f;
            float tl = clamp(-vy * 0.1f, -0.45f, 1.2f) + Math.abs((float) Math.cos(phase)) * amount * 0.3f;

            vp += ((tp - pitch) * 90f - vp * 10f) * dt;
            vr += ((tr - roll) * 90f - vr * 10f) * dt;
            pitch += vp * dt;
            roll += vr * dt;

            vlp += ((pitch - lp) * 38f - vlp * 5.5f) * dt;
            vlr += ((roll - lr) * 38f - vlr * 5.5f) * dt;
            lp += vlp * dt;
            lr += vlr * dt;

            float tt = clamp(-yawRate * 0.0007f, -0.28f, 0.28f);
            vt += ((tt - twist) * 70f - vt * 9f) * dt;
            twist += vt * dt;

            vl += ((tl - lift) * 140f - vl * 9f) * dt;
            lift += vl * dt;
            if (lift < -0.6f) {
                lift = -0.6f;
                vl = Math.abs(vl) * 0.35f;
            }

            pose = new Pose(pitch, roll, lp - pitch, lr - roll + (float) Math.sin(time * 1.3f) * 0.025f, lift, twist, time);
            if (dt > 0 && effect.equals("halo") && !s.isInvisible && !Minecraft.getInstance().isPaused() && Auras.near(s)) {
                emit += dt * 6f;
                while (emit >= 1f) {
                    emit -= 1f;
                    sparkle(s);
                }
            }
            return pose;
        }
    }

    private static void sparkle(AvatarRenderState s) {
        ClientLevel level = Minecraft.getInstance().level;
        if (level == null) return;
        double a = RANDOM.nextDouble() * Math.PI * 2;
        double r = 0.18 + RANDOM.nextDouble() * 0.1;
        double y = s.y + (s.isCrouching ? 1.78 : 2.08) + (RANDOM.nextDouble() - 0.5) * 0.06;
        float roll = RANDOM.nextFloat();
        ParticleOptions particle = roll < 0.18f ? ParticleTypes.END_ROD
            : new DustParticleOptions(RANDOM.nextBoolean() ? 0xFFD25C : 0xFFF4C8, 0.72f);
        double vy = particle == ParticleTypes.END_ROD ? -0.012 : -0.025;
        level.addParticle(particle, true, true, s.x + Math.cos(a) * r, y, s.z + Math.sin(a) * r,
            Math.cos(a) * 0.006, vy, Math.sin(a) * 0.006);
    }
}
