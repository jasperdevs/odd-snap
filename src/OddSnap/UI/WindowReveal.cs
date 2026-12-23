using System.Drawing;
using System.Drawing.Imaging;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using OddSnap.Native;

namespace OddSnap.UI;

/// <summary>
/// Windows shows a window before its content is drawn, which flashes white. This keeps the window out of sight until
/// its picture is there, when it opens and when it comes back after being hidden.
/// </summary>
internal static class WindowReveal
{
    public static void ShowWhenDrawn(Window window)
    {
        WindowPlacement.KeepCenteredWhileOpening(window);
        // Should drawing ever fail to report back, the window must still appear.
        var fallback = new DispatcherTimer { Interval = TimeSpan.FromSeconds(2) };
        var hwnd = IntPtr.Zero;
        bool waiting = false;

        void Hold()
        {
            if (waiting || !Dwm.TrySetCloak(hwnd, true))
                return;

            waiting = true;
            fallback.Start();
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

        // WPF saying that it has drawn only means that it asked to: another thread does it, and on a busy PC the window
        // would be there first. So before every next frame, look whether the picture has arrived.
        void Look(object? sender, EventArgs e)
        {
            if (!HasPicture(hwnd))
                return;

            Dwm.WaitForNextFrame();
            Reveal();
        }

        fallback.Tick += (_, _) => Reveal();
        window.SourceInitialized += (_, _) =>
        {
            hwnd = new WindowInteropHelper(window).Handle;
            Hold();
        };
        window.ContentRendered += (_, _) => CompositionTarget.Rendering += Look;
        window.IsVisibleChanged += (_, _) =>
        {
            // The first time there is no window yet, only when it comes back.
            if (!window.IsVisible || hwnd == IntPtr.Zero || !window.IsLoaded)
                return;

            Hold();
            CompositionTarget.Rendering += Look;
        };
        window.Closed += (_, _) =>
        {
            waiting = false;
            Reveal();
        };
    }

    /// <summary>
    /// Whether anything is drawn. Until then the window is a single color: white, black or gray, depending on the PC.
    /// Its own background would not do as a sign, because an HDR screen or a color profile changes what can be read.
    /// </summary>
    private static bool HasPicture(IntPtr hwnd)
    {
        if (!User32.GetWindowRect(hwnd, out var bounds) || bounds.Right <= bounds.Left || bounds.Bottom <= bounds.Top)
            return false;

        using var picture = new Bitmap(bounds.Right - bounds.Left, bounds.Bottom - bounds.Top, System.Drawing.Imaging.PixelFormat.Format32bppRgb);
        using (var g = Graphics.FromImage(picture))
        {
            var to = g.GetHdc();
            var from = User32.GetDC(hwnd);
            bool copied = Gdi32.BitBlt(to, 0, 0, picture.Width, picture.Height, from, 0, 0, 0x00CC0020 /* SRCCOPY */);
            _ = User32.ReleaseDC(hwnd, from);
            g.ReleaseHdc(to);
            if (!copied)
                return false;
        }

        var data = picture.LockBits(new Rectangle(System.Drawing.Point.Empty, picture.Size), ImageLockMode.ReadOnly, picture.PixelFormat);
        try
        {
            ReadOnlySpan<int> pixels;
            unsafe { pixels = new ReadOnlySpan<int>((void*)data.Scan0, picture.Width * picture.Height); }
            return pixels.ContainsAnyExcept(pixels[0]);
        }
        finally
        {
            picture.UnlockBits(data);
        }
    }
}
