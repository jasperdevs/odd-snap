using System.Windows;

namespace Wpf.Ui.Markup;

/// <summary>On Windows the colors of Windows 11. Here the look of the system is always there: see <see cref="SystemLook"/>.</summary>
public sealed class ThemesDictionary : ResourceDictionary
{
    public string Theme { get; set; } = "";
}

/// <summary>On Windows the controls of Windows 11.</summary>
public sealed class ControlsDictionary : ResourceDictionary;

internal static class PackAddresses
{
    /// <summary>pack://application:,,,/Assets/x.png is how WPF names a file in the program. The empty port in it needs this.</summary>
#pragma warning disable CA2255 // WPF does the same as soon as it is there
    [System.Runtime.CompilerServices.ModuleInitializer]
#pragma warning restore CA2255
    internal static void Register()
    {
        if (!UriParser.IsKnownScheme("pack"))
            UriParser.Register(new GenericUriParser(GenericUriParserOptions.GenericAuthority), "pack", -1);
    }
}
