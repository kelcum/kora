package app.vitra.cosmetics;

import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.blaze3d.vertex.VertexConsumer;
import net.minecraft.client.model.Model;
import net.minecraft.client.model.geom.ModelPart;
import net.minecraft.client.renderer.rendertype.RenderTypes;

public abstract class LookModel<P> extends Model {
    private final ModelPart root;

    protected LookModel(ModelPart root, boolean glow) {
        super(glow ? RenderTypes::entityTranslucentEmissive : RenderTypes::entityCutoutNoCull);
        this.root = root;
    }

    public abstract void setupAnim(P pose);

    protected final void resetPose() {
        root.getAllParts().forEach(ModelPart::resetPose);
    }

    public final void draw(PoseStack poseStack, VertexConsumer buffer, int light, int overlay) {
        renderToBuffer(poseStack, buffer, light, overlay, 1f, 1f, 1f, 1f);
    }

    @Override
    public void renderToBuffer(PoseStack poseStack, VertexConsumer buffer, int light, int overlay, float r, float g, float b, float a) {
        root.render(poseStack, buffer, light, overlay, r, g, b, a);
    }
}
