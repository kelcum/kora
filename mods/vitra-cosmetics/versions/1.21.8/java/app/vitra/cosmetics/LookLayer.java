package app.vitra.cosmetics;

import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.blaze3d.vertex.VertexConsumer;
import net.minecraft.client.Minecraft;
import net.minecraft.client.model.player.PlayerModel;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.renderer.MultiBufferSource;
import net.minecraft.client.renderer.entity.LivingEntityRenderer;
import net.minecraft.client.renderer.entity.RenderLayerParent;
import net.minecraft.client.renderer.entity.layers.RenderLayer;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import net.minecraft.core.component.DataComponents;
import net.minecraft.world.entity.Entity;

public final class LookLayer extends RenderLayer<AvatarRenderState, PlayerModel> {
    private static final int FULL_BRIGHT = 15728880;

    public LookLayer(RenderLayerParent<AvatarRenderState, PlayerModel> parent) {
        super(parent);
    }

    @Override
    public void render(PoseStack poseStack, MultiBufferSource buffers, int light, AvatarRenderState state, float yRot, float xRot) {
        ClientLevel level = Minecraft.getInstance().level;
        Entity entity = level == null ? null : level.getEntity(state.id);
        if (entity == null) return;
        for (Looks.Part<?> part : Looks.of(body(entity, state))) draw(part, poseStack, buffers, light, state);
    }

    private <P> void draw(Looks.Part<P> part, PoseStack poseStack, MultiBufferSource buffers, int light, AvatarRenderState state) {
        poseStack.pushPose();
        getParentModel().root().translateAndRotate(poseStack);
        if (part.anchor() == Looks.Anchor.HEAD) getParentModel().head.translateAndRotate(poseStack);
        if (part.anchor() == Looks.Anchor.BODY) getParentModel().body.translateAndRotate(poseStack);
        poseStack.translate(0f, 0f, part.back());
        part.model().setupAnim(part.pose());
        VertexConsumer buffer = buffers.getBuffer(part.model().renderType(part.texture()));
        part.model().renderToBuffer(poseStack, buffer, part.glow() ? FULL_BRIGHT : light, LivingEntityRenderer.getOverlayCoords(state, 0f));
        poseStack.popPose();
    }

    private static Body body(Entity entity, AvatarRenderState s) {
        boolean chest = s.chestEquipment != null && !s.chestEquipment.isEmpty();
        return new Body(s.id, entity.getUUID(), s.x, s.y, s.z, s.bodyRot, s.yRot, s.walkAnimationPos, s.walkAnimationSpeed,
            s.isCrouching, s.isInvisible, s.isFallFlying, s.isVisuallySwimming,
            !s.headItem.isEmpty() || s.headEquipment != null && !s.headEquipment.isEmpty(),
            chest, chest && s.chestEquipment.has(DataComponents.GLIDER));
    }
}
