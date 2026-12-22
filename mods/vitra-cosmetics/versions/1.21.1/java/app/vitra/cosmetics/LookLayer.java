package app.vitra.cosmetics;

import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.blaze3d.vertex.VertexConsumer;
import net.minecraft.client.model.player.PlayerModel;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.client.renderer.MultiBufferSource;
import net.minecraft.client.renderer.entity.LivingEntityRenderer;
import net.minecraft.client.renderer.entity.RenderLayerParent;
import net.minecraft.client.renderer.entity.layers.RenderLayer;
import net.minecraft.util.Mth;
import net.minecraft.world.entity.EquipmentSlot;
import net.minecraft.world.item.ElytraItem;
import net.minecraft.world.item.ItemStack;

public final class LookLayer extends RenderLayer<AbstractClientPlayer, PlayerModel<AbstractClientPlayer>> {
    private static final int FULL_BRIGHT = 15728880;

    public LookLayer(RenderLayerParent<AbstractClientPlayer, PlayerModel<AbstractClientPlayer>> parent) {
        super(parent);
    }

    @Override
    public void render(PoseStack poseStack, MultiBufferSource buffers, int light, AbstractClientPlayer player,
                       float walkPos, float walkSpeed, float partial, float age, float yRot, float xRot) {
        for (Looks.Part<?> part : Looks.of(body(player, walkPos, walkSpeed, partial, yRot))) draw(part, poseStack, buffers, light, player);
    }

    private <P> void draw(Looks.Part<P> part, PoseStack poseStack, MultiBufferSource buffers, int light, AbstractClientPlayer player) {
        poseStack.pushPose();
        if (part.anchor() == Looks.Anchor.HEAD) getParentModel().head.translateAndRotate(poseStack);
        if (part.anchor() == Looks.Anchor.BODY) getParentModel().body.translateAndRotate(poseStack);
        poseStack.translate(0f, 0f, part.back());
        part.model().setupAnim(part.pose());
        VertexConsumer buffer = buffers.getBuffer(part.model().renderType(part.texture()));
        part.model().draw(poseStack, buffer, part.glow() ? FULL_BRIGHT : light, LivingEntityRenderer.getOverlayCoords(player, 0f));
        poseStack.popPose();
    }

    private static Body body(AbstractClientPlayer p, float walkPos, float walkSpeed, float partial, float yRot) {
        ItemStack chest = p.getItemBySlot(EquipmentSlot.CHEST);
        return new Body(p.getId(), p.getUUID(), Mth.lerp(partial, p.xOld, p.getX()), Mth.lerp(partial, p.yOld, p.getY()), Mth.lerp(partial, p.zOld, p.getZ()),
            Mth.rotLerp(partial, p.yBodyRotO, p.yBodyRot), yRot, walkPos, walkSpeed,
            p.isCrouching(), p.isInvisible(), p.isFallFlying(), p.isVisuallySwimming(),
            !p.getItemBySlot(EquipmentSlot.HEAD).isEmpty(), !chest.isEmpty(), chest.getItem() instanceof ElytraItem);
    }
}
