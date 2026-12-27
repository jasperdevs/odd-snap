using System.Drawing;
using OddSnap.Services;

namespace OddSnap.UI;

/// <summary>
/// Making the window is most of what a notification takes, and it can be done while an area is still being chosen.
/// The spare has never been on the screen and has no picture of the user. It goes when OddSnap gets idle.
/// </summary>
public partial class ToastWindow
{
    // What a window takes over only while it is made.
    private readonly record struct MadeFor(bool IsDark, object? Contrast, double Scale, string Language)
    {
        public static MadeFor Now => new(Theme.IsDark, Theme.Contrast, UiScale.Current, LocalizationService.CurrentLanguageCode);
    }

    // As in the .xaml.
    private const double MinTextWidth = 196;
    private const double MaxTextWidth = 360;

    private static ToastWindow? _spare;
    private static MadeFor _spareMadeFor;

    /// <param name="forPicture">What is expected next. The other kind works too, but has a bit more left to do.</param>
    internal static void PrepareNext(bool forPicture)
    {
        if (_spare is not null)
            return;

        try
        {
            // The path is never used. Without one, the picture would be written to a file for dragging.
            _spare = new ToastWindow(forPicture
                ? ToastSpec.ImagePreview(new Bitmap(160, 100), "", "", " ", autoPin: false, transparentShell: false, showOverlayButtons: true)
                : ToastSpec.Standard(" ", " "));
            _spareMadeFor = MadeFor.Now;
            WindowPlacement.MoveTo(_spare, WindowPlacement.AreaUnderMouse());
            _spare.UpdateLayout();
            _spare.LetGoOfPicture();
        }
        catch (Exception ex)
        {
            // It only saves time, and a capture is going on that must not be lost.
            AppDiagnostics.LogWarning("toast.prepare", ex.Message, ex);
            DropSpare();
        }
    }

    internal static void DropSpare()
    {
        var spare = _spare;
        _spare = null;
        try { spare?.Close(); }
        catch (Exception ex) { AppDiagnostics.LogWarning("toast.drop-spare", ex.Message, ex); }
    }

    private static ToastWindow Create(ToastSpec spec)
    {
        if (_spare is null || !_spare.CheckAccess())
            return new ToastWindow(spec);

        Theme.Refresh();
        if (_spareMadeFor != MadeFor.Now)
        {
            DropSpare();
            return new ToastWindow(spec);
        }

        var toast = _spare;
        _spare = null;
        toast._spec = spec;
        toast._placementPosition = _position;
        // A picture sets its own.
        toast.Root.MinWidth = MinTextWidth;
        toast.Root.MaxWidth = MaxTextWidth;
        toast.ApplySpec(spec);
        return toast;
    }

    private void LetGoOfPicture()
    {
        _previewBitmap?.Dispose();
        _previewBitmap = null;
        PreviewImage.Source = null;
    }
}
