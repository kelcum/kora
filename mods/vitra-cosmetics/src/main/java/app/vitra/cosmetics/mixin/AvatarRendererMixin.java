package app.vitra.cosmetics.mixin;

import app.vitra.cosmetics.AuraLayer;
import app.vitra.cosmetics.Directory;
import app.vitra.cosmetics.HatLayer;
import app.vitra.cosmetics.Wings;
import app.vitra.cosmetics.WingsLayer;
import net.minecraft.client.model.player.PlayerModel;
import net.minecraft.client.renderer.entity.EntityRendererProvider;
import net.minecraft.client.renderer.entity.LivingEntityRenderer;
import net.minecraft.client.renderer.entity.player.AvatarRenderer;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import net.minecraft.core.component.DataComponents;
import net.minecraft.world.entity.Avatar;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(AvatarRenderer.class)
abstract class AvatarRendererMixin extends LivingEntityRenderer<Avatar, AvatarRenderState, PlayerModel> {
    private AvatarRendererMixin(EntityRendererProvider.Context context, PlayerModel model, float shadow) {
        super(context, model, shadow);
    }

    @Inject(method = "<init>", at = @At("RETURN"))
    private void vitra$hat(EntityRendererProvider.Context context, boolean slim, CallbackInfo ci) {
        addLayer(new HatLayer(this));
        addLayer(new WingsLayer(this));
        addLayer(new AuraLayer(this));
    }

    @Inject(method = "extractRenderState(Lnet/minecraft/world/entity/Avatar;Lnet/minecraft/client/renderer/entity/state/AvatarRenderState;F)V", at = @At("RETURN"))
    private void vitra$wingsHideCape(Avatar avatar, AvatarRenderState state, float partial, CallbackInfo ci) {
        if (!state.showCape || Wings.get(Directory.wings(avatar.getUUID())) == null) return;
        if (state.chestEquipment != null && state.chestEquipment.has(DataComponents.GLIDER)) return;
        state.showCape = false;
    }
}
