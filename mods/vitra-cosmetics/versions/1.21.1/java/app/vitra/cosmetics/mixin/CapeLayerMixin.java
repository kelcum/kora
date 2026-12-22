package app.vitra.cosmetics.mixin;

import app.vitra.cosmetics.Directory;
import app.vitra.cosmetics.Wings;
import com.mojang.blaze3d.vertex.PoseStack;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.client.renderer.MultiBufferSource;
import net.minecraft.client.renderer.entity.layers.CapeLayer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(CapeLayer.class)
abstract class CapeLayerMixin {
    @Inject(method = "render(Lcom/mojang/blaze3d/vertex/PoseStack;Lnet/minecraft/client/renderer/MultiBufferSource;ILnet/minecraft/client/player/AbstractClientPlayer;FFFFFF)V", at = @At("HEAD"), cancellable = true)
    private void vitra$wingsHideCape(PoseStack poseStack, MultiBufferSource buffers, int light, AbstractClientPlayer player,
                                     float walkPos, float walkSpeed, float partial, float age, float yRot, float xRot, CallbackInfo ci) {
        if (Wings.get(Directory.wings(player.getUUID())) != null) ci.cancel();
    }
}
