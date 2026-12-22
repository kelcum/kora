package app.vitra.cosmetics;

import net.minecraft.network.chat.Style;
import net.minecraft.resources.Identifier;

public final class BadgeFont {
    public static final Style STYLE = Style.EMPTY
        .withFont(Identifier.fromNamespaceAndPath("vitra", "badge"))
        .withColor(0xFFFFFF)
        .withShadowColor(0);

    private BadgeFont() {}
}
