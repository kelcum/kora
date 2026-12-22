package app.vitra.cosmetics;

import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.core.particles.DustParticleOptions;
import net.minecraft.core.particles.ParticleOptions;

public final class Sparks {
    private Sparks() {}

    public static ParticleOptions dust(int rgb, float scale) {
        return new DustParticleOptions(rgb, scale);
    }

    public static void add(ClientLevel level, ParticleOptions particle, double x, double y, double z, double vx, double vy, double vz) {
        level.addParticle(particle, true, true, x, y, z, vx, vy, vz);
    }
}
