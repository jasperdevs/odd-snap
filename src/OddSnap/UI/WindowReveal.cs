using System.Windows;
using System.Windows.Interop;
using System.Windows.Threading;
using OddSnap.Native;

namespace OddSnap.UI;

/// <summary>
/// Windows shows a new window before its content is drawn, which flashes white. This keeps the window
/// out of sight until the first frame is there.
/// </summary>
internal static class WindowReveal
{
    public static void ShowWhenDrawn(Window window)
    {
        WindowPlacement.KeepCenteredWhileOpening(window);
        window.SourceInitialized += (_, _) =>
        {
            var hwnd = new WindowInteropHelper(window).Handle;
            if (!Dwm.TrySetCloak(hwnd, true))
                return;

            // Should drawing ever fail to report back, the window must still appear.
            var fallback = new DispatcherTimer { Interval = TimeSpan.FromSeconds(2) };
            void Reveal()
            {
                fallback.Stop();
                Dwm.TrySetCloak(hwnd, false);
            }

            fallback.Tick += (_, _) => Reveal();
            fallback.Start();
            window.Closed += (_, _) => fallback.Stop();
            window.ContentRendered += (_, _) => window.Dispatcher.BeginInvoke(Reveal, DispatcherPriority.Background);
        };
    }
}
