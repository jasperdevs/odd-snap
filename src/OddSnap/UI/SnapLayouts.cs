using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using Button = System.Windows.Controls.Button;
using Point = System.Windows.Point;

namespace OddSnap.UI;

/// <summary>
/// Windows shows its snap layouts over the maximize button only if it knows where that is. A window that draws its own
/// has to say so, and then Windows no longer tells the button about the mouse, so this does.
/// </summary>
public static class SnapLayouts
{
    private const int WM_MOUSEMOVE = 0x0200, WM_NCHITTEST = 0x0084, WM_NCMOUSEMOVE = 0x00A0, WM_NCMOUSELEAVE = 0x02A2,
        WM_NCLBUTTONDOWN = 0x00A1, WM_NCLBUTTONUP = 0x00A2, HTMAXBUTTON = 9;

    /// <summary>Whether the mouse is over the button.</summary>
    public static readonly DependencyProperty IsHotProperty =
        DependencyProperty.RegisterAttached("IsHot", typeof(bool), typeof(SnapLayouts), new PropertyMetadata(false));

    public static bool GetIsHot(DependencyObject button) => (bool)button.GetValue(IsHotProperty);

    public static void SetIsHot(DependencyObject button, bool hot) => button.SetValue(IsHotProperty, hot);

    /// <param name="window">Shown, with a button named Maximize in its template.</param>
    internal static void Attach(Window window)
    {
        if (window.ResizeMode is ResizeMode.NoResize or ResizeMode.CanMinimize ||
            window.Template.FindName("Maximize", window) is not Button button ||
            PresentationSource.FromVisual(window) is not HwndSource source)
            return;

        bool pressed = false;
        source.AddHook((IntPtr hwnd, int message, IntPtr wParam, IntPtr lParam, ref bool handled) =>
        {
            switch (message)
            {
                case WM_NCHITTEST when IsOver(button, lParam):
                    handled = true;
                    return HTMAXBUTTON;
                case WM_NCMOUSEMOVE:
                    SetIsHot(button, wParam == HTMAXBUTTON);
                    var track = new TrackMouse { Size = Marshal.SizeOf<TrackMouse>(), Flags = 0x12 /* leaving the frame */, Window = hwnd };
                    TrackMouseEvent(ref track);
                    break;
                case WM_NCMOUSELEAVE or WM_MOUSEMOVE:
                    SetIsHot(button, false);
                    pressed = false;
                    break;
                case WM_NCLBUTTONDOWN when wParam == HTMAXBUTTON:
                    pressed = handled = true;
                    break;
                case WM_NCLBUTTONUP when wParam == HTMAXBUTTON && pressed:
                    pressed = false;
                    handled = true;
                    if (window.WindowState == WindowState.Maximized)
                        SystemCommands.RestoreWindow(window);
                    else
                        SystemCommands.MaximizeWindow(window);
                    break;
            }

            return IntPtr.Zero;
        });
    }

    private static bool IsOver(Button button, IntPtr lParam)
    {
        if (!button.IsVisible)
            return false;

        var at = button.PointFromScreen(new Point((short)(lParam.ToInt64() & 0xFFFF), (short)(lParam.ToInt64() >> 16 & 0xFFFF)));
        return at.X >= 0 && at.Y >= 0 && at.X < button.ActualWidth && at.Y < button.ActualHeight;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct TrackMouse
    {
        public int Size, Flags;
        public IntPtr Window;
        public int HoverTime;
    }

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool TrackMouseEvent(ref TrackMouse track);
}
