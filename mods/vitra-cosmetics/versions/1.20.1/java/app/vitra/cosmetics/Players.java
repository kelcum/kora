package app.vitra.cosmetics;

import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.client.multiplayer.ServerData;

import java.util.UUID;

public final class Players {
    private Players() {}

    public static UUID id(PlayerInfo info) {
        return info.getProfile().getId();
    }

    public static boolean realm(ServerData server) {
        return Minecraft.getInstance().isConnectedToRealms();
    }
}
