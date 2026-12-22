package app.vitra.cosmetics;

import app.vitra.cosmetics.mixin.ClientAdvancementsMixin;
import net.minecraft.advancements.AdvancementHolder;
import net.minecraft.advancements.AdvancementProgress;
import net.minecraft.advancements.DisplayInfo;
import net.minecraft.client.multiplayer.ClientAdvancements;
import net.minecraft.network.chat.Component;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

public final class Goals {
    public record Goal(Object key, String id, AdvancementProgress progress, Card card) {}

    public record Card(String frame, Component title, Component description) {}

    private Goals() {}

    public static List<Goal> of(ClientAdvancements advancements) {
        List<Goal> goals = new ArrayList<>();
        for (Map.Entry<AdvancementHolder, AdvancementProgress> e : ((ClientAdvancementsMixin) advancements).vitra$progress().entrySet()) {
            DisplayInfo display = e.getKey().value().display().orElse(null);
            goals.add(new Goal(e.getKey(), e.getKey().id().toString(), e.getValue(),
                display == null ? null : new Card(display.getType().getSerializedName(), display.getTitle(), display.getDescription())));
        }
        return goals;
    }
}
