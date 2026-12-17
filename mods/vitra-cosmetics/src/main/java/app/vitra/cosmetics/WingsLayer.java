package app.vitra.cosmetics;

import com.mojang.blaze3d.vertex.PoseStack;
import net.minecraft.client.Minecraft;
import net.minecraft.client.model.player.PlayerModel;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.client.renderer.entity.LivingEntityRenderer;
import net.minecraft.client.renderer.entity.RenderLayerParent;
import net.minecraft.client.renderer.entity.layers.RenderLayer;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import net.minecraft.core.component.DataComponents;
import net.minecraft.world.entity.Entity;

public final class WingsLayer extends RenderLayer<AvatarRenderState, PlayerModel> {
    private static final int FULL_BRIGHT = 15728880;

    public WingsLayer(RenderLayerParent<AvatarRenderState, PlayerModel> parent) {
        super(parent);
    }

    @Override
    public void submit(PoseStack poseStack, SubmitNodeCollector collector, int light, AvatarRenderState state, float yRot, float xRot) {
        if (state.isInvisible) return;
        boolean chest = state.chestEquipment != null && !state.chestEquipment.isEmpty();
        if (chest && state.chestEquipment.has(DataComponents.GLIDER)) return;
        ClientLevel level = Minecraft.getInstance().level;
        if (level == null) return;
        Entity entity = level.getEntity(state.id);
        if (entity == null) return;
        Wings.Loaded wings = Wings.get(Directory.wings(entity.getUUID()));
        if (wings == null) return;
        Wings.Pose pose = Wings.motion(state, wings);
        poseStack.pushPose();
        getParentModel().root().translateAndRotate(poseStack);
        getParentModel().body.translateAndRotate(poseStack);
        if (chest) poseStack.translate(0f, 0f, 1f / 16f);
        collector.submitModel(wings.model(), pose, poseStack, wings.model().renderType(wings.texture()),
            wings.glow() ? FULL_BRIGHT : light, LivingEntityRenderer.getOverlayCoords(state, 0f), state.outlineColor);
        poseStack.popPose();
    }
}
