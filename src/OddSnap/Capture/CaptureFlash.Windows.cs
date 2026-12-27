using System.Drawing.Drawing2D;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Native;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>
/// A short white flash over what a screenshot was taken of, like that of a camera. It has a window and a thread of its own,
/// so the capture goes on without waiting for it. Windows leaves it out of every picture of the screen, also of the next
/// capture.
/// </summary>
internal static partial class CaptureFlash
{
    private const double Strength = 0.6;
    private static readonly TimeSpan Length = TimeSpan.FromMilliseconds(140);

    /// <param name="area">In pixels of the screen.</param>
    /// <param name="outline">Of a freehand selection, from the corner of the area.</param>
    /// <param name="isWindow">Windows 11 rounds the corners of windows.</param>
    public static void Show(Rectangle area, Point[]? outline = null, bool isWindow = false)
    {
        try
        {
            if (UI.Motion.Disabled || !IsWanted(area, Screen.AllScreens.Select(screen => screen.Bounds), RecordingForm.Current is not null))
                return;

            bool rounded = isWindow && WindowShape.IsAvailable && !Screen.AllScreens.Any(screen => area.Contains(screen.WorkingArea));
            new Thread(() => Run(area, outline, rounded)) { IsBackground = true, Name = "OddSnap capture flash" }.Start();
        }
        catch (Exception ex)
        {
            // The screenshot matters, not this.
            AppDiagnostics.LogWarning("capture.flash", ex.Message, ex);
        }
    }

    /// <summary>
    /// A whole white screen is too much, whichever way it was selected. And on some computers a window that is left out of
    /// pictures leaves a hole in a recording.
    /// </summary>
    internal static bool IsWanted(Rectangle area, IEnumerable<Rectangle> screens, bool recording)
        => !recording && area is { Width: > 0, Height: > 0 } && !screens.Any(area.Contains);

    /// <summary>How white it is, from 0 to 1: at once, and then gone quickly at first and softly at the end.</summary>
    internal static double LevelAt(TimeSpan time)
        => Strength * Math.Pow(Math.Clamp(1 - time / Length, 0, 1), 1.6);

    private static void Run(Rectangle area, Point[]? outline, bool rounded)
    {
        try
        {
            using var pixels = new PerMonitorDpiScope();
            using var window = new FlashWindow(area, outline, rounded);
            if (!window.IsLeftOutOfPictures)
                return; // rather no flash than one in a picture

            window.Show(LevelAt(TimeSpan.Zero));
            WaitForFrame();
            for (var start = PerformanceTrace.Timestamp(); PerformanceTrace.ElapsedSince(start) is var time && time < Length;)
            {
                window.SetLevel(LevelAt(time));
                FlashWindow.HandleMessages();
                WaitForFrame();
            }
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("capture.flash", ex.Message, ex);
        }
    }

    private static void WaitForFrame()
    {
        long start = PerformanceTrace.Timestamp();
        if (Dwm.WaitForNextFrame() != 0 || PerformanceTrace.ElapsedSince(start).TotalMilliseconds < 1)
            Thread.Sleep(5);
    }

    /// <summary>White, above everything, and neither the mouse nor the keyboard notice it.</summary>
    internal sealed partial class FlashWindow : NativeWindow, IDisposable
    {
        private const int WM_ERASEBKGND = 0x0014, WM_NCHITTEST = 0x0084, HTTRANSPARENT = -1;
        private const uint LWA_ALPHA = 2;

        public FlashWindow(Rectangle area, Point[]? outline, bool rounded)
        {
            CreateHandle(new CreateParams
            {
                Caption = "",
                Style = unchecked((int)0x80000000), // WS_POPUP
                ExStyle = User32.WS_EX_TOPMOST | User32.WS_EX_TOOLWINDOW | User32.WS_EX_NOACTIVATE | User32.WS_EX_LAYERED | User32.WS_EX_TRANSPARENT,
                X = area.X,
                Y = area.Y,
                Width = area.Width,
                Height = area.Height
            });
            IsLeftOutOfPictures = User32.SetWindowDisplayAffinity(Handle, User32.WDA_EXCLUDEFROMCAPTURE);

            using var shape = new GraphicsPath(FillMode.Alternate);
            if (outline is { Length: > 2 })
                shape.AddPolygon(outline);
            else if (rounded)
                AddRounded(shape, area.Size, 8 * (float)UiChrome.DpiScaleAt(new Point(area.X + area.Width / 2, area.Y + area.Height / 2)));
            else
                return;
            using var region = new Region(shape);
            using var screen = Graphics.FromHwnd(IntPtr.Zero);
            nint handle = region.GetHrgn(screen);
            if (SetWindowRgn(Handle, handle, false) == 0) // otherwise it belongs to Windows now
                region.ReleaseHrgn(handle);
        }

        public bool IsLeftOutOfPictures { get; }

        public void Show(double level)
        {
            SetLevel(level);
            User32.ShowWindow(Handle, User32.SW_SHOWNOACTIVATE);
            UpdateWindow(Handle);
        }

        public void SetLevel(double level) => SetLayeredWindowAttributes(Handle, 0, (byte)Math.Round(level * 255), LWA_ALPHA);

        /// <summary>Of this thread. Application.DoEvents would keep something of every thread it was ever used on.</summary>
        public static void HandleMessages()
        {
            while (PeekMessageW(out var message, 0, 0, 0, 1 /* PM_REMOVE */))
                DispatchMessageW(message);
        }

        private static void AddRounded(GraphicsPath path, Size size, float radius)
        {
            float d = Math.Min(radius * 2, Math.Min(size.Width, size.Height));
            path.AddArc(0, 0, d, d, 180, 90);
            path.AddArc(size.Width - d, 0, d, d, 270, 90);
            path.AddArc(size.Width - d, size.Height - d, d, d, 0, 90);
            path.AddArc(0, size.Height - d, d, d, 90, 90);
            path.CloseFigure();
        }

        protected override void WndProc(ref Message m)
        {
            switch (m.Msg)
            {
                case WM_ERASEBKGND:
                    using (var g = Graphics.FromHdc(m.WParam))
                        g.Clear(Color.White);
                    m.Result = 1;
                    return;
                case WM_NCHITTEST:
                    m.Result = HTTRANSPARENT;
                    return;
            }
            base.WndProc(ref m);
        }

        public void Dispose() => DestroyHandle();

        [LibraryImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static partial bool SetLayeredWindowAttributes(nint window, uint colorKey, byte alpha, uint flags);

        [StructLayout(LayoutKind.Sequential)]
        private struct MSG
        {
            public nint Window;
            public uint Id;
            public nint WParam, LParam;
            public uint Time;
            public User32.POINT Point;
            public uint Private;
        }

        [LibraryImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static partial bool PeekMessageW(out MSG message, nint window, uint first, uint last, uint remove);

        [LibraryImport("user32.dll")]
        private static partial nint DispatchMessageW(in MSG message);

        [LibraryImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static partial bool UpdateWindow(nint window);

        [LibraryImport("user32.dll")]
        private static partial int SetWindowRgn(nint window, nint region, [MarshalAs(UnmanagedType.Bool)] bool redraw);
    }
}
