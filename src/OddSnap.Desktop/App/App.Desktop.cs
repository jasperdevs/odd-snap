using System.Windows;
using OddSnap.Toolkit;
using OddSnap.UI;

namespace OddSnap;

public partial class App
{
    /// <summary>The resources of the app take some of theirs from the look of the system, so that comes first.</summary>
    static partial void PrepareSystem()
    {
        Desktop.Current = Platform.Systems.Open();
        Theme.OnSystemThemeChanged();
        ApplyFluentControlTheme();
    }

    static partial void AskForScreen(ref bool isAllowed)
    {
        isAllowed = Desktop.Current.CanCapture;
        if (!isAllowed)
            Desktop.Current.AskToCapture();
    }

    static partial void PrepareRecording(bool showCursor) => Desktop.Current.PrepareRecording(showCursor);
    static partial void RecordingClosed() => Desktop.Current.CancelRecording();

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
