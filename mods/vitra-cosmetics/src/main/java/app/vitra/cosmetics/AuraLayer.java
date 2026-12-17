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

public final class AuraLayer extends RenderLayer<AvatarRenderState, PlayerModel> {
    private static final int FULL_BRIGHT = 15728880;

    public AuraLayer(RenderLayerParent<AvatarRenderState, PlayerModel> parent) {
        super(parent);
    }

    @Override
    public void submit(PoseStack poseStack, SubmitNodeCollector collector, int light, AvatarRenderState state, float yRot, float xRot) {
        if (state.isInvisible) return;
        ClientLevel level = Minecraft.getInstance().level;
        if (level == null) return;
        Entity entity = level.getEntity(state.id);
        if (entity == null) return;
        Auras.Loaded aura = Auras.get(Directory.aura(entity.getUUID()));
        if (aura == null) return;
        Auras.Pose pose = Auras.motion(state, aura);
        if (state.isFallFlying || state.isVisuallySwimming || pose.ground() < 0.02f) return;
        poseStack.pushPose();
        getParentModel().root().translateAndRotate(poseStack);
        collector.submitModel(aura.model(), pose, poseStack, aura.model().renderType(aura.texture()),
            FULL_BRIGHT, LivingEntityRenderer.getOverlayCoords(state, 0f), state.outlineColor);
        poseStack.popPose();
    }
}
