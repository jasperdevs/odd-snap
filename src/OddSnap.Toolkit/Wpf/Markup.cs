using System.Windows;

namespace Wpf.Ui.Markup;

/// <summary>On Windows the colors of Windows 11. Here the look of the system is always there: see <see cref="SystemLook"/>.</summary>
public sealed class ThemesDictionary : ResourceDictionary
{
    public string Theme { get; set; } = "";
}

/// <summary>On Windows the controls of Windows 11.</summary>
public sealed class ControlsDictionary : ResourceDictionary;
