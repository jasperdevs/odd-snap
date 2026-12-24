using System.Windows;
using System.Windows.Media;
using OddSnap.Toolkit;
using Brush = System.Windows.Media.Brush;

namespace OddSnap.Helpers;

public static partial class ToolIcons
{
    static partial void FindInSystem(string id, double size, ref FrameworkElement? element)
    {
        using var small = Desktop.Current.GetIcon(id, false, 8);
        if (small is null)
            return;
        element = new SystemIcon(id) { Width = size, Height = size };
        element.SetResourceReference(SystemIcon.ForegroundProperty, "ThemeTextPrimaryBrush");
    }

    private sealed class SystemIcon : FrameworkElement
    {
        private readonly string _id;
        public static readonly DependencyProperty ForegroundProperty = DependencyProperty.Register("Foreground", typeof(Brush), typeof(SystemIcon), new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsRender));

        public SystemIcon(string id)
        {
            _id = id;
            Services.LocalizationService.SetIsLeftToRight(this, true);
        }

        protected override void OnRender(DrawingContext drawingContext)
        {
            if (GetValue(ForegroundProperty) is Brush brush)
                drawingContext.DrawDrawing(new IconDrawing(_id, false, brush, new Rect(RenderSize), IconDrawing.WindowDetail));
        }
    }
}
