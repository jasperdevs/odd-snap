using System.Runtime.CompilerServices;
using System.Windows;
using System.Windows.Media;
using OddSnap.Models;

namespace OddSnap.UI;

public static class UiScale
{
    public const double Default = AppSettings.DefaultUiScale;
    public const double Min = AppSettings.MinUiScale;
    public const double Max = AppSettings.MaxUiScale;

    private static readonly ConditionalWeakTable<Window, WindowScaleState> WindowStates = new();

    public static double Current { get; private set; } = Default;

    public static event Action<double>? Changed;

    public static double Normalize(double scale)
        => AppSettings.NormalizeUiScale(scale);

    public static void Set(double scale)
    {
        var normalized = Normalize(scale);
        if (Math.Abs(Current - normalized) < 0.001)
            return;

        Current = normalized;
        Helpers.UiChrome.SetUiScale(normalized);
        Changed?.Invoke(normalized);
    }

    public static void ApplyToWindow(Window window, FrameworkElement root, bool scaleWindowBounds)
    {
        var scale = Normalize(Current);
        bool fitsContent = window.SizeToContent != SizeToContent.Manual;
        if (scaleWindowBounds && fitsContent)
            scale = FitOnScreen(window, root, scale);
        root.LayoutTransform = Math.Abs(scale - 1.0) < 0.001
            ? Transform.Identity
            : new ScaleTransform(scale, scale);

        if (!scaleWindowBounds)
            return;

        var state = WindowStates.GetValue(window, static w => new WindowScaleState(
            w.Width,
            w.Height,
            w.MinWidth,
            w.MinHeight));

        // Activation refreshes the theme without discarding the user's resized bounds.
        if (Math.Abs(state.LastAppliedScale - scale) < 0.001)
            return;

        state.LastAppliedScale = scale;

        if (!fitsContent)
        {
            window.MinWidth = Math.Max(320, state.MinWidth * scale);
            window.MinHeight = Math.Max(240, state.MinHeight * scale);
        }

        if (!double.IsNaN(state.Width) && !double.IsInfinity(state.Width) && state.Width > 0)
            window.Width = state.Width * scale;
        if (!double.IsNaN(state.Height) && !double.IsInfinity(state.Height) && state.Height > 0)
            window.Height = state.Height * scale;

        ClampToCurrentMonitor(window);
    }

    /// <summary>A window as tall as its content can't be scrolled, so on a small screen it grows less.</summary>
    private static double FitOnScreen(Window window, FrameworkElement root, double scale)
    {
        const double titleBarAndEdge = 56;
        if (scale <= 1)
            return scale;
        root.LayoutTransform = Transform.Identity;
        root.Measure(new System.Windows.Size(window.Width, double.PositiveInfinity));
        return Math.Clamp((WindowPlacement.WorkAreaOf(window).Height - titleBarAndEdge) / Math.Max(1, root.DesiredSize.Height), 1, scale);
    }

    private static void ClampToCurrentMonitor(Window window)
    {
        var area = WindowPlacement.WorkAreaOf(window);
        var maxWidth = Math.Max(window.MinWidth, area.Width - 24);
        var maxHeight = Math.Max(window.MinHeight, area.Height - 24);

        if (window.Width > maxWidth)
            window.Width = maxWidth;
        if (window.Height > maxHeight)
            window.Height = maxHeight;

        if (window.Left + window.Width > area.Right)
            window.Left = Math.Max(area.Left + 12, area.Right - window.Width - 12);
        if (window.Top + window.Height > area.Bottom)
            window.Top = Math.Max(area.Top + 12, area.Bottom - window.Height - 12);
    }

    private sealed record WindowScaleState(double Width, double Height, double MinWidth, double MinHeight)
    {
        public double LastAppliedScale { get; set; }
    }
}
