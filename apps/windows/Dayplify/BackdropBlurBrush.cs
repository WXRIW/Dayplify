using Microsoft.Graphics.Canvas.Effects;
using Microsoft.UI.Composition;
using Microsoft.UI.Xaml.Media;

namespace Dayplify;

// Sample only the app content behind the brush. Tint belongs to the XAML
// layer above it so a solid list background stays the same color.
public sealed partial class BackdropBlurBrush : XamlCompositionBrushBase
{
    public double BlurAmount { get; set; } = 8;
    private CompositionBackdropBrush? backdrop;

    protected override void OnConnected()
    {
        if (CompositionBrush != null || !new Windows.UI.ViewManagement.UISettings().AdvancedEffectsEnabled)
            return;

        var compositor = CompositionTarget.GetCompositorForCurrentThread();
        using var blur = new GaussianBlurEffect
        {
            Source = new CompositionEffectSourceParameter("Backdrop"),
            BlurAmount = (float)BlurAmount,
            BorderMode = EffectBorderMode.Hard
        };
        using var factory = compositor.CreateEffectFactory(blur);
        if (factory.ExtendedError != null) return;
        var brush = factory.CreateBrush();
        backdrop = compositor.CreateBackdropBrush();
        brush.SetSourceParameter("Backdrop", backdrop);
        CompositionBrush = brush;
    }

    protected override void OnDisconnected()
    {
        var brush = CompositionBrush;
        CompositionBrush = null;
        brush?.Dispose();
        backdrop?.Dispose();
        backdrop = null;
    }
}
