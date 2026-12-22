package app.vitra.cosmetics;

import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.gui.components.PlayerTabOverlay;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.client.renderer.entity.player.AvatarRenderer;
import net.minecraft.world.entity.player.Player;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public final class VitraCosmetics implements ClientModInitializer {
    public static final Logger LOG = LoggerFactory.getLogger("Vitra Cosmetics");
    public static final String API = System.getProperty("vitra.cosmetics.api", "https://api.xan.gripe");
    public static final String TOKEN = System.getProperty("vitra.cosmetics.token", "");
    public static final boolean OFF = Boolean.getBoolean("vitra.cosmetics.off");

    public static boolean badgesAvailable;

    @Override
    public void onInitializeClient() {
        FabricLoader loader = FabricLoader.getInstance();
        badgesAvailable = loader.isModLoaded("fabric-resource-loader-v1") || loader.isModLoaded("fabric-resource-loader-v0");
        if (!badgesAvailable && !OFF) LOG.warn("Fabric API isn't installed, so Vitra badges are off (capes still work)");
        if (Boolean.getBoolean("vitra.cosmetics.selftest")) selfTest();
        if (!OFF) Directory.start();
        Moments.start();
    }

    private static void selfTest() {
        for (Class<?> c : new Class<?>[] {Player.class, AbstractClientPlayer.class, PlayerTabOverlay.class, AvatarRenderer.class}) {
            try {
                Class.forName(c.getName(), true, VitraCosmetics.class.getClassLoader());
            } catch (Throwable t) {
                LOG.error("Vitra Cosmetics self-test failed on {}", c.getName(), t);
                return;
            }
        }
        LOG.info("Vitra Cosmetics self-test passed");
    }
}
