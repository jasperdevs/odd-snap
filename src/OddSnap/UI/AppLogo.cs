using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace OddSnap.UI;

/// <summary>The OddSnap logo in its own colors, which work on dark and light.</summary>
internal static class AppLogo
{
    /// <summary>For title bars and the taskbar. Windows picks the size it needs.</summary>
    public static BitmapFrame Icon { get; } = BitmapFrame.Create(new Uri("pack://application:,,,/Assets/oddsnap.ico"), BitmapCreateOptions.None, BitmapCacheOption.OnLoad);

    /// <summary>The largest size, for showing it inside a window.</summary>
    public static ImageSource Picture { get; } = Icon.Decoder.Frames.MaxBy(frame => frame.PixelWidth)!;
}
