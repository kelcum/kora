package app.vitra.cosmetics;

import java.util.UUID;

public record Body(
    int id, UUID uuid, double x, double y, double z,
    float bodyRot, float yRot, float walkPos, float walkSpeed,
    boolean crouching, boolean invisible, boolean gliding, boolean swimming,
    boolean headCovered, boolean chestCovered, boolean elytra
) {}
