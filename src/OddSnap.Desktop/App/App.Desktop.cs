using System.Windows;
using OddSnap.Toolkit;
using OddSnap.UI;

namespace OddSnap;

public partial class App
{
    static partial void PrepareSystem() => Desktop.Current = Platform.Systems.Open();

    /// <summary>The controls look like those of the system, in its light or dark mode and its accent.</summary>
    internal static void ApplyFluentControlTheme()
    {
        SystemLook.Apply(Theme.IsDark, Theme.AccentFill);
        if (Current is null)
            return;
        Current.Resources[Look.OutlineKey] = Look.Outline;
        Theme.ApplyTo(Current.Resources);
    }
}
