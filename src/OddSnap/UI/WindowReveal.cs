using System.Drawing;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using OddSnap.Native;

namespace OddSnap.UI;

/// <summary>
/// Windows shows a window before its content is drawn, which flashes white. This keeps the window out of sight until
/// its picture is there, when it opens and when it comes back after being hidden. Until then it also has its own
/// background color: a new window holds white, or on a graphics card whatever was left in its memory. Reading the
/// window to see whether its picture is there does not work, because those leftovers look like one.
/// </summary>
internal static class WindowReveal
{
    private const int WM_ERASEBKGND = 0x14;

    /// <summary>
    /// Call this before anything else that waits for the window to be made. Giving it its frame and title bar takes
    /// a tenth of a second, and Windows already plays its opening animation during that, with a white sheet.
    /// </summary>
    public static void ShowWhenDrawn(Window window)
    {
        WindowPlacement.KeepCenteredWhileOpening(window);
        // Should drawing ever fail to report back, the window must still appear.
        var fallback = new DispatcherTimer { Interval = TimeSpan.FromSeconds(2) };
        var hwnd = IntPtr.Zero;
        bool waiting = false, colored = false;
        int frames = 0;

        void Hold()
        {
            colored = false;
            if (waiting || !Dwm.TrySetCloak(hwnd, true))
                return;

            waiting = true;
            fallback.Start();
        }

        // Only the first time: after that it would wipe out the picture.
        IntPtr Color(IntPtr h, int message, IntPtr dc, IntPtr l, ref bool handled)
        {
            if (message != WM_ERASEBKGND || colored || window.Background is not SolidColorBrush { Color: var color })
                return IntPtr.Zero;

            colored = handled = true;
            using var g = Graphics.FromHdc(dc);
            g.Clear(System.Drawing.Color.FromArgb(color.R, color.G, color.B));
            return 1;
        }

        void Reveal()
        {
            fallback.Stop();
            CompositionTarget.Rendering -= Look;
            if (!waiting)
                return;

            waiting = false;
            Dwm.TrySetCloak(hwnd, false);
        }

        // WPF saying that it has drawn only means that it asked to: another thread does it. It starts on the next frame
        // when that one is done.
        void Look(object? sender, EventArgs e)
        {
            if (++frames < 2)
                return;

            Dwm.WaitForNextFrame();
            Reveal();
        }

        void RevealSoon()
        {
            frames = 0;
            CompositionTarget.Rendering -= Look;
            CompositionTarget.Rendering += Look;
        }

        fallback.Tick += (_, _) => Reveal();
        window.SourceInitialized += (_, _) =>
        {
            hwnd = new WindowInteropHelper(window).Handle;
            HwndSource.FromHwnd(hwnd)?.AddHook(Color);
            Hold();
        };
        window.ContentRendered += (_, _) => RevealSoon();
        window.IsVisibleChanged += (_, _) =>
        {
            // The first time there is no window yet, only when it comes back.
            if (!window.IsVisible || hwnd == IntPtr.Zero || !window.IsLoaded)
                return;

            Hold();
            RevealSoon();
        };
        window.Closed += (_, _) =>
        {
            waiting = false;
            Reveal();
        };
    }
}
