using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace OddSnap.UI;

/// <summary>The OddSnap logo in its own colors.</summary>
internal static class AppLogo
{
    /// <summary>For title bars and the taskbar. Windows picks the size it needs.</summary>
    public static BitmapFrame Icon { get; } = BitmapFrame.Create(new Uri("pack://application:,,,/Assets/oddsnap.ico"), BitmapCreateOptions.None, BitmapCacheOption.OnLoad);

    /// <summary>Without the tile around it, for showing it inside a window: light on dark, and dark on light.</summary>
    public static ImageSource Picture => Theme.IsDark ? OnDark.Value : OnLight.Value;

    private static readonly Lazy<ImageSource> OnDark = new(() => Load("oddsnap_on_dark.png")), OnLight = new(() => Load("oddsnap_on_light.png"));

    private static ImageSource Load(string name) => BitmapFrame.Create(new Uri("pack://application:,,,/Assets/" + name), BitmapCreateOptions.None, BitmapCacheOption.OnLoad);
}
