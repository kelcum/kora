package app.vitra.cosmetics;

import net.minecraft.client.model.Model;
import net.minecraft.client.model.geom.ModelPart;
import net.minecraft.client.renderer.rendertype.RenderTypes;

public abstract class LookModel<P> extends Model<P> {
    protected LookModel(ModelPart root, boolean glow) {
        super(root, glow ? RenderTypes::entityTranslucentEmissive : RenderTypes::entityCutout);
    }

    @Override
    public abstract void setupAnim(P pose);
}
