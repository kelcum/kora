package app.vitra.cosmetics.mixin;

import app.vitra.cosmetics.Capes;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.resources.Identifier;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(AbstractClientPlayer.class)
abstract class AbstractClientPlayerMixin {
    @Inject(method = {"getCloakTextureLocation", "getElytraTextureLocation"}, at = @At("RETURN"), cancellable = true)
    private void vitra$cape(CallbackInfoReturnable<Identifier> cir) {
        Identifier frame = Capes.textureFor(((AbstractClientPlayer) (Object) this).getUUID());
        if (frame != null) cir.setReturnValue(frame);
    }
}
