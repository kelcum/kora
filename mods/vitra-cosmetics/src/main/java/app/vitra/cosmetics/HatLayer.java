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
import net.minecraft.world.entity.Entity;

public final class HatLayer extends RenderLayer<AvatarRenderState, PlayerModel> {
    private static final int FULL_BRIGHT = 15728880;

    public HatLayer(RenderLayerParent<AvatarRenderState, PlayerModel> parent) {
        super(parent);
    }

    @Override
    public void submit(PoseStack poseStack, SubmitNodeCollector collector, int light, AvatarRenderState state, float yRot, float xRot) {
        if (state.isInvisible || !state.headItem.isEmpty()) return;
        if (state.headEquipment != null && !state.headEquipment.isEmpty()) return;
        ClientLevel level = Minecraft.getInstance().level;
        if (level == null) return;
        Entity entity = level.getEntity(state.id);
        if (entity == null) return;
        Hats.Loaded hat = Hats.get(Directory.hat(entity.getUUID()));
        if (hat == null) return;
        Hats.Pose pose = Hats.motion(state, hat);
        poseStack.pushPose();
        getParentModel().root().translateAndRotate(poseStack);
        getParentModel().translateToHead(poseStack);
        collector.submitModel(hat.model(), pose, poseStack, hat.model().renderType(hat.texture()),
            hat.glow() ? FULL_BRIGHT : light, LivingEntityRenderer.getOverlayCoords(state, 0f), state.outlineColor);
        poseStack.popPose();
    }
}
