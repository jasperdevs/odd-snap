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
    private const double Strength = 0.18;
    private static readonly TimeSpan Length = TimeSpan.FromMilliseconds(110);

    // Made while the area is chosen: a window on a new thread takes a while, and holds up the picture.
    // Only for the thread of the overlay.
    private static Flash? _next;

    /// <summary>Call it when the overlay is shown.</summary>
    public static void Prepare(Form overlay)
    {
        if (UI.Motion.Disabled || RecordingForm.Current is not null)
            return;

        // Once the overlay has nothing left to do, so that its toolbar does not have to wait.
        EventHandler? idle = null;
        idle = (_, _) =>
        {
            System.Windows.Forms.Application.Idle -= idle;
            if (overlay.IsDisposed || !overlay.Visible)
                return;
            try
            {
                var flash = _next = new Flash().Start();
                overlay.FormClosed += (_, _) =>
                {
                    flash.Drop(); // does nothing to one that was shown
                    if (_next == flash)
                        _next = null;
                };
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("capture.flash", ex.Message, ex);
            }
        };
        System.Windows.Forms.Application.Idle += idle;
    }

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
            var flash = _next ?? new Flash().Start();
            _next = null;
            flash.Show(area, outline, rounded);
        }
        catch (Exception ex)
        {
            // The screenshot matters, not this.
            AppDiagnostics.LogWarning("capture.flash", ex.Message, ex);
        }
    }

    /// <summary>
    /// A whole white screen is too much, whichever way it was selected: dragged from corner to corner it misses a pixel.
    /// And on some computers a window that is left out of pictures leaves a hole in a recording.
    /// </summary>
    internal static bool IsWanted(Rectangle area, IEnumerable<Rectangle> screens, bool recording)
        => !recording && area is { Width: > 0, Height: > 0 } && !screens.Any(Rectangle.Inflate(area, 2, 2).Contains);

    /// <summary>How white it is, from 0 to 1: at once, and then gone quickly at first and softly at the end.</summary>
    /// <param name="mixesLight">See <see cref="DisplayWhiteLevel.MixesLight"/>.</param>
    internal static double LevelAt(TimeSpan time, bool mixesLight = false)
    {
        double level = Strength * Math.Pow(Math.Clamp(1 - time / Length, 0, 1), 1.6);
        return mixesLight ? Math.Pow(level, 1.5) : level;
    }

    private static bool MixesLight(Rectangle area)
    {
        try
        {
            return DisplayWhiteLevel.MixesLight(Screen.FromRectangle(area).DeviceName);
        }
        catch (InvalidOperationException)
        {
            return false; // the screen was unplugged just now
        }
    }

    /// <summary>One flash, on a thread of its own. The window waits, hidden, until <see cref="Show"/> or <see cref="Drop"/>.</summary>
    private sealed class Flash
    {
        private readonly object _gate = new();
        private nint _window;
        private bool _decided;
        private Rectangle _area;
        private Point[]? _outline;
        private bool _rounded;

        public Flash Start()
        {
            new Thread(Run) { IsBackground = true, Name = "OddSnap capture flash" }.Start();
            return this;
        }

        public void Show(Rectangle area, Point[]? outline, bool rounded)
        {
            lock (_gate)
            {
                (_area, _outline, _rounded) = (area, outline, rounded);
                Decide();
            }
        }

        public void Drop()
        {
            lock (_gate)
                Decide();
        }

        private void Decide()
        {
            _decided = true;
            if (_window != 0)
                User32.PostMessage(_window, 0, 0, 0); // only to wake it
        }

        private bool IsDecided(nint window)
        {
            lock (_gate)
            {
                _window = window;
                return _decided;
            }
        }

        private void Run()
        {
            try
            {
                using var pixels = new PerMonitorDpiScope();
                using var window = new FlashWindow();
                if (!window.IsLeftOutOfPictures)
                    return; // rather no flash than one in a picture

                while (!IsDecided(window.Handle))
                    FlashWindow.WaitForMessage();
                if (_area.IsEmpty)
                    return;

                bool mixesLight = MixesLight(_area);
                window.Place(_area, _outline, _rounded);
                window.Show(LevelAt(TimeSpan.Zero, mixesLight));
                WaitForFrame();
                for (var start = PerformanceTrace.Timestamp(); PerformanceTrace.ElapsedSince(start) is var time && time < Length;)
                {
                    window.SetLevel(LevelAt(time, mixesLight));
                    FlashWindow.HandleMessages();
                    WaitForFrame();
                }
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("capture.flash", ex.Message, ex);
            }
            finally
            {
                IsDecided(0);
            }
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

        public FlashWindow()
        {
            CreateHandle(new CreateParams
            {
                Caption = "",
                Style = unchecked((int)0x80000000), // WS_POPUP
                ExStyle = User32.WS_EX_TOPMOST | User32.WS_EX_TOOLWINDOW | User32.WS_EX_NOACTIVATE | User32.WS_EX_LAYERED | User32.WS_EX_TRANSPARENT
            });
            IsLeftOutOfPictures = User32.SetWindowDisplayAffinity(Handle, User32.WDA_EXCLUDEFROMCAPTURE);
        }

        public bool IsLeftOutOfPictures { get; }

        public void Place(Rectangle area, Point[]? outline, bool rounded)
        {
            User32.SetWindowPos(Handle, User32.HWND_TOPMOST, area.X, area.Y, area.Width, area.Height, User32.SWP_NOACTIVATE);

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

        public static void WaitForMessage()
        {
            if (GetMessageW(out var message, 0, 0, 0) > 0)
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
        private static partial int GetMessageW(out MSG message, nint window, uint first, uint last);

        [LibraryImport("user32.dll")]
        private static partial nint DispatchMessageW(in MSG message);

        [LibraryImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static partial bool UpdateWindow(nint window);

        [LibraryImport("user32.dll")]
        private static partial int SetWindowRgn(nint window, nint region, [MarshalAs(UnmanagedType.Bool)] bool redraw);
    }
}
