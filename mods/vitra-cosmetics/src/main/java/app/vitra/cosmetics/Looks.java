package app.vitra.cosmetics;

import net.minecraft.resources.Identifier;

import java.util.ArrayList;
import java.util.List;

public final class Looks {
    public enum Anchor { ROOT, HEAD, BODY }

    public record Part<P>(LookModel<P> model, P pose, Identifier texture, boolean glow, Anchor anchor, float back) {}

    private static final float ARMOR = 1f / 16f;

    private Looks() {}

    public static List<Part<?>> of(Body body) {
        List<Part<?>> parts = new ArrayList<>(3);
        if (body.invisible()) return parts;
        Hats.Loaded hat = body.headCovered() ? null : Hats.get(Directory.hat(body.uuid()));
        if (hat != null) parts.add(new Part<>(hat.model(), Hats.motion(body, hat), hat.texture(), hat.glow(), Anchor.HEAD, 0f));
        Wings.Loaded wings = body.elytra() ? null : Wings.get(Directory.wings(body.uuid()));
        if (wings != null) parts.add(new Part<>(wings.model(), Wings.motion(body, wings), wings.texture(), wings.glow(), Anchor.BODY, body.chestCovered() ? ARMOR : 0f));
        Auras.Loaded aura = Auras.get(Directory.aura(body.uuid()));
        if (aura != null) {
            Auras.Pose pose = Auras.motion(body, aura);
            if (!body.gliding() && !body.swimming() && pose.ground() >= 0.02f) parts.add(new Part<>(aura.model(), pose, aura.texture(), true, Anchor.ROOT, 0f));
        }
        return parts;
    }
}
