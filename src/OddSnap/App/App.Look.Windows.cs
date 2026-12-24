using System.Windows;
using OddSnap.Services;
using OddSnap.UI;

namespace OddSnap;

public partial class App
{
    /// <summary>
    /// Uses the exact accent shades Windows generates for the user's accent color. WPF-UI only
    /// approximates them, so controls were a slightly different blue than the rest of Windows.
    /// </summary>
    private static void ApplyWindowsAccent()
    {
        bool dark = Theme.IsDark;
        System.Windows.Media.Color Shade(global::Windows.UI.ViewManagement.UIColorType type)
            => Theme.EnsureReadableAccent(Theme.GetWindowsColor(type), dark);

        Wpf.Ui.Appearance.ApplicationAccentColorManager.Apply(
            Theme.GetWindowsColor(global::Windows.UI.ViewManagement.UIColorType.Accent),
            Shade(dark ? global::Windows.UI.ViewManagement.UIColorType.AccentLight1 : global::Windows.UI.ViewManagement.UIColorType.AccentDark1),
            Shade(dark ? global::Windows.UI.ViewManagement.UIColorType.AccentLight2 : global::Windows.UI.ViewManagement.UIColorType.AccentDark1),
            Shade(dark ? global::Windows.UI.ViewManagement.UIColorType.AccentLight3 : global::Windows.UI.ViewManagement.UIColorType.AccentDark2));
    }

    private static System.Windows.ResourceDictionary? _contrastBrushes;

    private static ResourceDictionary? _flatBrushes;

    private static void ApplyFluentControlTheme()
    {
        if (Current is not null && _contrastBrushes is not null)
        {
            foreach (var key in _contrastBrushes.Keys)
                Current.Resources.Remove(key);
            _contrastBrushes = null;
        }
        if (Current is not null && _flatBrushes is not null)
        {
            foreach (var key in _flatBrushes.Keys)
                Current.Resources.Remove(key);
            _flatBrushes = null;
        }

        Wpf.Ui.Appearance.ApplicationThemeManager.Apply(
            Theme.IsDark ? Wpf.Ui.Appearance.ApplicationTheme.Dark : Wpf.Ui.Appearance.ApplicationTheme.Light,
            Wpf.Ui.Controls.WindowBackdropType.None,
            updateAccent: false);
        ApplyWindowsAccent();
        // Links are drawn on the window itself, so they need contrast with it, not with button text.
        if (Current is not null)
        {
            var link = new System.Windows.Media.SolidColorBrush(Theme.EnsureContrast(
                Theme.GetWindowsColor(Theme.IsDark
                    ? global::Windows.UI.ViewManagement.UIColorType.AccentLight3
                    : global::Windows.UI.ViewManagement.UIColorType.AccentDark2),
                against: Theme.SurfaceBackground,
                lighten: Theme.IsDark,
                minimum: 4.5));
            link.Freeze();
            Current.Resources["AccentTextFillColorPrimaryBrush"] = link;
        }

        if (Current is not null)
            Current.Resources[Look.OutlineKey] = Look.Outline;

        // A contrast theme replaces the accent and every control color.
        if (Current is not null && Theme.Contrast is { } contrast)
        {
            _contrastBrushes = contrast.CreateControlBrushes();
            foreach (var key in _contrastBrushes.Keys)
                Current.Resources[key] = _contrastBrushes[key];
        }
        else if (Current is not null)
        {
            _flatBrushes = Look.CreateControlBrushes(Theme.IsDark, (System.Windows.Media.Brush)Current.Resources["AccentFillColorDefaultBrush"]);
            foreach (var key in _flatBrushes.Keys)
                Current.Resources[key] = _flatBrushes[key];
        }

        // Re-publish OddSnap's brush keys now that the Windows 11 brushes are current.
        if (Current is not null)
            Theme.ApplyTo(Current.Resources);
        // WPF-UI's TextBox template reads this key but its theme doesn't define it,
        // so placeholders rendered as full-strength text. Use Windows' secondary text.
        if (Current?.TryFindResource("TextFillColorSecondaryBrush") is System.Windows.Media.Brush placeholder)
        {
            Current.Resources["TextControlPlaceholderForeground"] = placeholder;
            Current.Resources["TextPlaceholderColorBrush"] = placeholder;
        }
    }
}
