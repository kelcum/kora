package app.vitra.cosmetics;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import net.minecraft.client.Minecraft;
import net.minecraft.client.model.geom.ModelPart;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.player.LocalPlayer;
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

public final class Auras {
    private static final long FORGET_NS = 10_000_000_000L;
    private static final double PX = 1.0 / 16.0;
    private static final double TAU = Math.PI * 2;
    private static final Random RANDOM = new Random();

    public record Pose(float time, float ground, boolean crouching) {}

    public record Loaded(AuraModel model, Identifier texture, String effect) {}

    private static final Map<String, Loaded> loaded = new HashMap<>();
    private static final Set<String> failed = new HashSet<>();
    private static final Map<Integer, Motion> motions = new HashMap<>();
    private static long lastSweep;

    private Auras() {}

    public static Loaded get(String id) {
        if (id == null || failed.contains(id)) return null;
        Loaded a = loaded.get(id);
        if (a != null) return a;
        try {
            Hats.Baked b = Hats.bake("auras", id);
            JsonElement effect = b.def().get("effect");
            a = new Loaded(new AuraModel(b.root(), b.def().getAsJsonObject("root")), b.texture(),
                effect == null || effect.isJsonNull() ? "" : effect.getAsString());
            loaded.put(id, a);
            return a;
        } catch (Exception e) {
            failed.add(id);
            Hats.logFailure("aura", id, e);
            return null;
        }
    }

    public static Pose motion(Body s, Loaded aura) {
        long frame = Clock.now();
        if (frame - lastSweep > FORGET_NS / 2) {
            lastSweep = frame;
            Iterator<Motion> it = motions.values().iterator();
            while (it.hasNext()) if (frame - it.next().lastFrame > FORGET_NS) it.remove();
        }
        return motions.computeIfAbsent(s.id(), k -> new Motion()).step(frame, s, aura.effect());
    }

    public static final class AuraModel extends LookModel<Pose> {
        private record Piece(ModelPart part, float y, float yRot, String name, int index) {}

        private final List<Piece> pieces = new ArrayList<>();
        private final ModelPart top;
        private final float topY;

        AuraModel(ModelPart root, JsonObject def) {
            super(root, true);
            top = root.getChild(def.get("name").getAsString());
            topY = top.y;
            collect(top, def);
        }

        private void collect(ModelPart part, JsonObject def) {
            String name = def.get("name").getAsString();
            int index = name.startsWith("charm") ? Integer.parseInt(name.substring(5)) : 0;
            pieces.add(new Piece(part, part.y, part.yRot, name, index));
            for (JsonElement e : def.getAsJsonArray("children")) {
                JsonObject child = e.getAsJsonObject();
                collect(part.getChild(child.get("name").getAsString()), child);
            }
        }

        @Override
        public void setupAnim(Pose p) {
            resetPose();
            float t = p.time;
            top.y = topY - (p.crouching ? 2f : 0f);
            for (Piece piece : pieces) {
                ModelPart m = piece.part;
                switch (piece.name) {
                    case "disc" -> {
                        float k = (1f + (float) Math.sin(t * 1.7f) * 0.05f) * p.ground;
                        m.xScale = k;
                        m.zScale = k;
                    }
                    case "ring" -> {
                        m.yRot = piece.yRot + t * 0.45f;
                        m.xScale = p.ground;
                        m.zScale = p.ground;
                    }
                    case "inner" -> {
                        m.yRot = piece.yRot - t * 0.8f;
                        m.xScale = p.ground;
                        m.zScale = p.ground;
                    }
                    case "orbit" -> m.yRot = piece.yRot + t * 1.1f;
                    default -> {
                        if (piece.name.startsWith("charm")) {
                            m.y = piece.y + (float) Math.sin(t * 2.1f + piece.index * 2.1f) * 1.4f;
                            m.yRot = piece.yRot + t * 2.4f;
                        }
                    }
                }
            }
        }
    }

    private static final class Motion {
        long lastFrame = Long.MIN_VALUE;
        private Pose pose = new Pose(0, 1, false);
        private double py;
        private boolean seen;
        private float time, ground = 1f, emit, spin;
        private int count;

        Pose step(long frame, Body s, String effect) {
            if (Clock.sameFrame(frame, lastFrame)) return pose;
            float dt = seen ? Math.max(0f, Math.min(0.05f, (frame - lastFrame) / 1e9f)) : 0f;
            lastFrame = frame;
            float vy = 0;
            if (seen && dt > 0 && Math.abs(s.y() - py) < 10) vy = (float) ((s.y() - py) / dt);
            seen = true;
            py = s.y();
            time += dt;
            boolean grounded = !s.gliding() && !s.swimming() && Math.abs(vy) < 0.8f;
            float target = grounded ? 1f : 0f;
            ground += (target - ground) * Math.min(1f, dt * (grounded ? 4f : 9f));
            pose = new Pose(time, ground, s.crouching());

            if (dt > 0 && !effect.isEmpty() && !s.invisible() && !Minecraft.getInstance().isPaused() && near(s)) {
                emit += dt * 22f;
                spin += dt;
                while (emit >= 1f) {
                    emit -= 1f;
                    spawn(s, effect, spin, count++, ground);
                }
            }
            return pose;
        }
    }

    static boolean near(Body s) {
        LocalPlayer me = Minecraft.getInstance().player;
        if (me == null) return true;
        double dx = me.getX() - s.x(), dy = me.getY() - s.y(), dz = me.getZ() - s.z();
        return dx * dx + dy * dy + dz * dz < 48 * 48;
    }

    private static double rnd(double a, double b) {
        return a + RANDOM.nextDouble() * (b - a);
    }

    private static void spawn(Body s, String effect, float t, int i, float ground) {
        ClientLevel level = Minecraft.getInstance().level;
        if (level == null) return;
        double a = rnd(0, TAU);
        double feet = s.y() + 0.05;
        ParticleOptions particle;
        double r, x, y, z, vx = 0, vy = 0, vz = 0;
        switch (effect) {
            case "celestial" -> {
                if (i % 3 == 2) {
                    r = rnd(2, 13) * PX;
                    particle = Sparks.dust(RANDOM.nextBoolean() ? 0xFFD56A : 0xFFF4C8, 1.12f);
                    y = feet + 0.1;
                    vy = 0.03;
                } else {
                    a = t * 2.4 + (i % 2) * Math.PI;
                    r = 12 * PX;
                    particle = ParticleTypes.END_ROD;
                    y = feet + 0.05;
                    vx = -Math.sin(a) * 0.015;
                    vz = Math.cos(a) * 0.015;
                    vy = 0.045;
                }
                if (RANDOM.nextFloat() < 0.08f) {
                    particle = Sparks.dust(0xFFFFFF, 1.6f);
                    y = feet + rnd(0.3, 1.6);
                    r = rnd(8, 14) * PX;
                }
            }
            case "inferno" -> {
                r = rnd(8.5, 12) * PX;
                y = feet + 0.05;
                float roll = RANDOM.nextFloat();
                if (roll < 0.45f) {
                    particle = ParticleTypes.FLAME;
                    vy = rnd(0.02, 0.05);
                } else if (roll < 0.75f) {
                    particle = ParticleTypes.SMALL_FLAME;
                    vy = rnd(0.03, 0.06);
                } else if (roll < 0.9f) {
                    particle = Sparks.dust(RANDOM.nextBoolean() ? 0xFF7A1A : 0xFFC14A, 1.44f);
                    vy = 0.08;
                } else if (roll < 0.96f) {
                    particle = ParticleTypes.SMOKE;
                    vy = 0.03;
                } else {
                    particle = ParticleTypes.LAVA;
                }
            }
            case "frost" -> {
                if (i % 4 == 3) {
                    r = rnd(9.5, 11.5) * PX;
                    y = feet + 0.1;
                    particle = Sparks.dust(RANDOM.nextBoolean() ? 0xBFEFFF : 0xFFFFFF, 1.12f);
                    vy = 0.02;
                } else {
                    r = rnd(0, 16) * PX;
                    y = feet + rnd(2.1, 2.5);
                    particle = ParticleTypes.SNOWFLAKE;
                    vy = -0.03;
                    vx = rnd(-0.01, 0.01);
                    vz = rnd(-0.01, 0.01);
                }
                if (RANDOM.nextFloat() < 0.07f) {
                    particle = ParticleTypes.END_ROD;
                    r = rnd(4, 12) * PX;
                    y = feet + rnd(0.2, 1.2);
                    vx = vz = 0;
                    vy = 0.01;
                }
            }
            case "void" -> {
                if (i % 3 == 2) {
                    r = rnd(7, 11) * PX;
                    y = feet + 0.05;
                    particle = ParticleTypes.REVERSE_PORTAL;
                    vy = rnd(0.02, 0.06);
                } else {
                    r = 0;
                    y = feet + 1.0;
                    particle = RANDOM.nextFloat() < 0.7f ? ParticleTypes.ENCHANT : ParticleTypes.PORTAL;
                    double out = rnd(1.0, 1.4);
                    vx = Math.cos(a) * out;
                    vz = Math.sin(a) * out;
                    vy = rnd(-0.8, 0.9);
                }
            }
            case "sakura" -> {
                if (i % 4 == 3) {
                    r = rnd(7.5, 11.5) * PX;
                    y = feet + 0.1;
                    particle = Sparks.dust(RANDOM.nextBoolean() ? 0xFF9FCF : 0xFFE0EF, 1.2f);
                    vy = 0.02;
                } else if (i % 2 == 0) {
                    r = rnd(2, 18) * PX;
                    y = feet + rnd(1.9, 2.5);
                    particle = ParticleTypes.CHERRY_LEAVES;
                } else {
                    return;
                }
            }
            case "spirit" -> {
                boolean strand = i % 2 == 0;
                if (strand) a = t * 3.1 + (i % 4) * Math.PI / 2;
                r = (strand ? 9.2 : rnd(8, 11)) * PX;
                y = feet + 0.05;
                float roll = RANDOM.nextFloat();
                particle = roll < 0.55f ? ParticleTypes.SOUL_FIRE_FLAME : roll < 0.85f ? Sparks.dust(0x43E6D8, 1.28f) : ParticleTypes.SOUL;
                vy = particle == ParticleTypes.SOUL ? 0.02 : rnd(0.03, 0.06);
                vx = -Math.sin(a) * 0.012;
                vz = Math.cos(a) * 0.012;
            }
            case "beacon" -> {
                if (i % 12 == 0) {
                    r = rnd(0, 5) * PX;
                    y = feet + 0.1;
                    particle = ParticleTypes.END_ROD;
                    vy = 0.07;
                } else if (i % 3 == 0) {
                    r = rnd(4, 15) * PX;
                    y = feet + rnd(0.05, 1.1);
                    float roll = RANDOM.nextFloat();
                    particle = Sparks.dust(roll < 0.45f ? 0x8FF7E6 : roll < 0.8f ? 0xFFFFFF : 0xFFD86B, 0.7f);
                    vy = 0.05;
                } else {
                    return;
                }
            }
            case "sculk" -> {
                r = rnd(4, 14) * PX;
                y = feet + 0.05;
                float roll = RANDOM.nextFloat();
                if (roll < 0.5f) {
                    particle = ParticleTypes.SCULK_CHARGE_POP;
                    vy = rnd(0.02, 0.05);
                } else if (roll < 0.56f) {
                    particle = ParticleTypes.SCULK_SOUL;
                    vy = 0.03;
                } else if (roll < 0.85f) {
                    particle = Sparks.dust(RANDOM.nextBoolean() ? 0x29DFEB : 0x0FA5AF, 0.9f);
                    y = feet + rnd(0.05, 0.7);
                    vy = 0.03;
                } else {
                    return;
                }
            }
            default -> {
                return;
            }
        }
        if (ground < 0.5f && y < feet + 0.3) y = feet + 0.3;
        x = s.x() + Math.cos(a) * r;
        z = s.z() + Math.sin(a) * r;
        Sparks.add(level, particle, x, y, z, vx, vy, vz);
    }
}
