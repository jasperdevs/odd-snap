using System.Windows.Media;
using System.Windows.Media.Imaging;
using OddSnap.Services;

namespace OddSnap.UI;

/// <summary>The logos of the services OddSnap works with, without anything behind them.</summary>
internal static class ServiceLogo
{
    /// <summary>One color only, so it has to follow the theme.</summary>
    private static readonly string[] SingleColor = ["github_sq.png", "chatgpt_sq.png"];

    private static readonly Dictionary<string, BitmapImage?> Loaded = [];

    /// <summary>The logo from a file name such as "imgur_sq.png", also with "Assets/" in front of it.</summary>
    public static BitmapImage? Get(string? file)
    {
        if (string.IsNullOrWhiteSpace(file))
            return null;

        file = file.Replace("Assets/", "", StringComparison.OrdinalIgnoreCase);
        if (SingleColor.Contains(file))
            file = file.Replace("_sq", Theme.IsDark ? "_on_dark" : "_on_light");
        lock (Loaded)
        {
            if (Loaded.TryGetValue(file, out var logo))
                return logo;

            try
            {
                logo = new BitmapImage();
                logo.BeginInit();
                logo.UriSource = new Uri($"pack://application:,,,/OddSnap;component/Assets/{file}", UriKind.Absolute);
                logo.CacheOption = BitmapCacheOption.OnLoad;
                logo.EndInit();
                logo.Freeze();
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("logo.load", $"Failed to load {file}.", ex);
                logo = null;
            }
            return Loaded[file] = logo;
        }
    }

    public static System.Windows.Controls.Image? CreateImage(string? file, double size)
    {
        if (Get(file) is not { } logo)
            return null;
        var image = new System.Windows.Controls.Image { Width = size, Height = size, Stretch = Stretch.Uniform, Source = logo };
        RenderOptions.SetBitmapScalingMode(image, BitmapScalingMode.HighQuality);
        return image;
    }
}
