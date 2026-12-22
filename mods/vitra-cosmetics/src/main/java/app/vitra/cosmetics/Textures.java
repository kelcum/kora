package app.vitra.cosmetics;

import com.mojang.blaze3d.platform.NativeImage;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.texture.ExternalTextureProvider;
import net.minecraft.client.renderer.texture.TextureResources;
import net.minecraft.resources.Identifier;

import java.util.HashMap;
import java.util.Map;

public final class Textures {
    private static final Map<Identifier, TextureResources> uploaded = new HashMap<>();

    private Textures() {}

    public static void register(Identifier id, NativeImage image) {
        try (image) {
            TextureResources texture = TextureResources.from2dImage(id::toString, image);
            Minecraft.getInstance().getTextureManager().registerProvider(id, new ExternalTextureProvider(texture));
            TextureResources old = uploaded.put(id, texture);
            if (old != null) old.close();
        }
    }

    public static void release(Identifier id) {
        Minecraft.getInstance().getTextureManager().release(id);
        TextureResources texture = uploaded.remove(id);
        if (texture != null) texture.close();
    }
}
