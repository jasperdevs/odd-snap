using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using OddSnap.Capture;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Native;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Tests;

/// <summary>Monitors with different scaling, also left of and above the main one. No window here is ever visible.</summary>
public sealed class MixedScalingTests
{
    // In real pixels, as Windows lists them: the main monitor at 100%, one at 150% to the left and one at 200% above.
    private static readonly Rectangle Main = new(0, 0, 1920, 1080);
    private static readonly Rectangle Left = new(-2560, -200, 2560, 1440);
    private static readonly Rectangle Above = new(300, -2160, 3840, 2160);
    private static readonly Rectangle Desktop = Rectangle.FromLTRB(-2560, -2160, 4140, 1240);

    private static readonly nint SystemAware = -2, PerMonitorV2 = -4;

    [Fact]
    public void Scope_MakesOnlyThisThreadPerMonitorAware_AndPutsItBack()
    {
        nint before = SetThreadDpiAwarenessContext(SystemAware);
        try
        {
            using (new PerMonitorDpiScope())
            {
                Assert.True(IsPerMonitorAware());
                using (new PerMonitorDpiScope())
                    Assert.True(IsPerMonitorAware());
                Assert.True(IsPerMonitorAware());
            }

            Assert.False(IsPerMonitorAware());
            _ = ScreenCapture.GetVirtualScreenBounds();
            Assert.False(IsPerMonitorAware());
        }
        finally
        {
            SetThreadDpiAwarenessContext(before);
        }
    }

    [Fact]
    public void OverlayThread_AndItsWindows_UseRealPixels()
    {
        bool thread = false, window = false;
        using var done = new ManualResetEventSlim();
        try
        {
            CaptureOverlayThread.Post(() =>
            {
                try
                {
                    thread = IsPerMonitorAware();
                    using var border = new RecordingBorder(new Rectangle(10, 10, 100, 100), Color.Red);
                    window = border.Windows.All(form => AreDpiAwarenessContextsEqual(GetWindowDpiAwarenessContext(form.Handle), PerMonitorV2));
                }
                finally { done.Set(); }
            });
            Assert.True(done.Wait(TimeSpan.FromSeconds(10), TestContext.Current.CancellationToken));
        }
        finally
        {
            CaptureOverlayThread.Stop();
        }

        Assert.True(thread);
        Assert.True(window);
    }

    [Fact]
    public void Overlay_StaysOverAllMonitors_WhenWindowsReportsAnotherScaling() => OnCaptureThread(() =>
    {
        // Smaller than Desktop: Windows makes no window larger than the screens the test runs on.
        var desktop = new Rectangle(-600, -400, 900, 600);
        using var screenshot = new Bitmap(16, 16, PixelFormat.Format32bppArgb);
        using var overlay = new RegionOverlayForm(screenshot, desktop, CaptureMode.Rectangle, WindowDetectionMode.Off);
        _ = overlay.Handle;
        SendScaling(overlay, 144);

        Assert.Equal(desktop, overlay.Bounds);
        Assert.Equal(desktop, WindowBounds(overlay));
        Assert.Equal(desktop.Location, overlay.PointToScreen(Point.Empty));
        // The top left corner of the main monitor.
        Assert.Equal(new Point(600, 400), overlay.PointToClient(Point.Empty));
    });

    [Fact]
    public void SmallCaptureWindows_KeepTheirSize_WhenTheyGetOntoAnotherMonitor() => OnCaptureThread(() =>
    {
        var area = new Rectangle(-1500, -150, 600, 400);
        using var border = new RecordingBorder(area, Color.Red);
        using var lens = new PickerMagnifierForm();
        foreach (var form in border.Windows.Append(lens))
        {
            _ = form.Handle;
            var before = WindowBounds(form);
            SendScaling(form, 144);
            Assert.Equal(before, WindowBounds(form));
        }

        // Beside the area on all sides, and never over it.
        Assert.Equal(4, border.Windows.Count);
        Assert.All(border.Windows, side => Assert.False(side.Bounds.IntersectsWith(area)));
        int width = 2 + UiChrome.ScaleInt(2);
        Assert.Equal(Rectangle.Inflate(area, width, width), border.Windows.Select(side => side.Bounds).Aggregate(Rectangle.Union));
    });

    [Fact]
    public void Editor_KeepsTheRoomForThePicture_WhenDraggedToAnotherMonitor() => OnCaptureThread(() =>
    {
        using var editor = RegionOverlayForm.CreateEditor(new Bitmap(400, 300, PixelFormat.Format32bppArgb), Main);
        _ = editor.Handle;
        var room = editor.ClientSize;
        SendScaling(editor, 144);
        Assert.Equal(room, editor.ClientSize);

        // Someone who made it smaller keeps that size on the other monitor.
        editor.Height -= 16;
        var smaller = editor.ClientSize;
        Assert.Equal(room.Height - 16, smaller.Height);
        SendScaling(editor, 192);
        Assert.Equal(smaller, editor.ClientSize);
    });

    [Theory]
    [InlineData(-1, 500, -2560, -200, 2560, 1440)]
    [InlineData(-2560, -200, -2560, -200, 2560, 1440)]
    [InlineData(1000, -1, 300, -2160, 3840, 2160)]
    [InlineData(1000, 0, 0, 0, 1920, 1080)]
    public void Toolbar_GoesToTheMonitorWithTheMouse(int x, int y, int left, int top, int width, int height)
    {
        var monitor = new Rectangle(left, top, width, height);
        Assert.Equal(monitor, ToolbarLayout.ResolveToolbarAnchorArea(Desktop, new Point(x, y), Rectangle.Empty, [Main, Left, Above]));

        // The toolbar is placed relative to the overlay, which starts left of and above the main monitor.
        var toolbar = ToolbarLayout.GetToolbarRect(Desktop, monitor, 600, 72, CaptureDockSide.Top);
        toolbar.Offset(Desktop.Location);
        Assert.True(monitor.Contains(toolbar));
        Assert.Equal(monitor.Left + (monitor.Width - 600) / 2, toolbar.Left);
    }

    [Fact]
    public void ControlBar_StaysOnTheMonitorOfTheArea()
    {
        foreach (var (monitor, area) in new[] { (Left, new Rectangle(-2560, -200, 500, 300)), (Above, new Rectangle(3600, -300, 540, 300)), (Left, Left) })
        {
            var bar = CaptureControlBar.GetPlacement(area, monitor, new Size(480, 60), 21, 18);
            Assert.True(monitor.Contains(bar), $"{bar} is not on {monitor}");
            Assert.Equal(new Size(480, 60), bar.Size);
        }
    }

    [Fact]
    public void LastRegion_LeftOfAndAboveTheMainMonitor_IsKept()
    {
        var settings = new AppSettings();
        foreach (var region in new[] { new Rectangle(-2000, -150, 640, 480), new Rectangle(2500, -2100, 1600, 900) })
        {
            LastCaptureRegion.Store(settings, region);
            Assert.Equal(region, LastCaptureRegion.Resolve(settings, Desktop));
        }
    }

    [Fact]
    public void AreaAcrossMonitors_IsCovered_ButTheEmptyCornersAreNot()
    {
        Rectangle[] monitors = [Main, Left, Above];
        Assert.True(DxgiScreenCapture.IsRegionFullyCoveredByOutputs(new Rectangle(-400, 100, 800, 600), monitors));
        Assert.True(DxgiScreenCapture.IsRegionFullyCoveredByOutputs(new Rectangle(500, -300, 800, 600), monitors));
        Assert.False(DxgiScreenCapture.IsRegionFullyCoveredByOutputs(Desktop, monitors));
    }

    [Fact]
    public void MonitorAreas_CoverTheDesktop()
    {
        using var pixels = new PerMonitorDpiScope();
        var monitors = MonitorAreas.All();
        Assert.NotEmpty(monitors);
        Assert.Equal(ScreenCapture.GetVirtualScreenBounds(), monitors.Select(monitor => monitor.Bounds).Aggregate(Rectangle.Union));
        Assert.All(monitors, monitor => Assert.True(monitor.Bounds.Contains(monitor.WorkingArea)));
        Assert.Null(MonitorAreas.PixelBoundsOf(IntPtr.Zero));
    }

    [Fact]
    public void PointOverElement_CountsScreenPixels_NotTheSizeInLayout() => OnCaptureThread(() =>
    {
        // Enlarged like on a monitor at 150%: 100 by 40 in layout, 150 by 60 on the screen.
        var element = new System.Windows.Controls.Border
        {
            Width = 100,
            Height = 40,
            HorizontalAlignment = System.Windows.HorizontalAlignment.Left,
            VerticalAlignment = System.Windows.VerticalAlignment.Top,
            LayoutTransform = new System.Windows.Media.ScaleTransform(1.5, 1.5)
        };
        using var source = new System.Windows.Interop.HwndSource(new System.Windows.Interop.HwndSourceParameters("hidden", 400, 300)
        {
            WindowStyle = unchecked((int)0x80000000), // WS_POPUP, without WS_VISIBLE
            PositionX = -900,
            PositionY = -500
        })
        { RootVisual = new System.Windows.Controls.Grid { Children = { element } } };
        element.UpdateLayout();
        var corner = element.PointToScreen(new System.Windows.Point(0, 0));
        var end = element.PointToScreen(new System.Windows.Point(100, 40));
        Assert.True(end.X - corner.X >= 150);

        Assert.True(ToastWindow.IsScreenPointOver(element, At(corner.X + 1, corner.Y + 1)));
        Assert.True(ToastWindow.IsScreenPointOver(element, At(end.X - 1, end.Y - 1)));
        Assert.False(ToastWindow.IsScreenPointOver(element, At(end.X + 2, end.Y - 1)));
        Assert.False(ToastWindow.IsScreenPointOver(element, At(corner.X - 2, corner.Y + 1)));

        static User32.POINT At(double x, double y) => new((int)Math.Round(x), (int)Math.Round(y));
    });

    /// <summary>From app.manifest, which this test program shares with OddSnap.</summary>
    [Fact]
    public void EveryThread_IsPerMonitorAware_WithoutAsking()
    {
        bool aware = false;
        var thread = new Thread(() => aware = IsPerMonitorAware());
        thread.Start();
        thread.Join();
        Assert.True(aware);
    }

    [Theory]
    [InlineData(96)]
    [InlineData(144)]
    [InlineData(192)]
    public void WpfWindow_LandsOnThePixels_WhateverItsMonitorIsSetTo(int dpi) => OnCaptureThread(() =>
    {
        var area = new Rectangle(-300, -200, 900, 600);
        var window = HiddenWindow();
        SendScaling(HandleOf(window), dpi);
        var room = WindowPlacement.MoveTo(window, area);

        Assert.Equal(area.Width * 96.0 / dpi, room.Width, 6);
        WindowPlacement.Put(window, room.Left + 30, room.Top + 60);
        var bounds = WindowBounds(HandleOf(window));
        Assert.Equal(area.Left + 30 * dpi / 96, bounds.Left);
        Assert.Equal(area.Top + 60 * dpi / 96, bounds.Top);
        // Its size is meant to look the same everywhere.
        Assert.Equal(200 * dpi / 96, bounds.Width);
        window.Close();
    });

    [Fact]
    public void WpfWindow_IsPlacedAgain_WhenItsMonitorHasAnotherScaling() => OnCaptureThread(() =>
    {
        var area = new Rectangle(100, 50, 900, 600);
        var window = HiddenWindow();
        WindowPlacement.PlaceWhileOpening(window, () =>
        {
            var room = WindowPlacement.MoveTo(window, area);
            WindowPlacement.Put(window, room.Right - window.Width, room.Bottom - window.Height);
        });
        _ = HandleOf(window);
        foreach (int dpi in new[] { 192, 96, 144 })
        {
            SendScaling(HandleOf(window), dpi);
            RunQueued();
            var bounds = WindowBounds(HandleOf(window));
            Assert.Equal(new Size(200 * dpi / 96, 100 * dpi / 96), bounds.Size);
            Assert.Equal((area.Right, area.Bottom), (bounds.Right, bounds.Bottom));
        }

        window.Close();
    });

    [Fact]
    public void Position_IsSetAgain_EvenWithTheSameNumbers() => OnCaptureThread(() =>
    {
        var window = HiddenWindow();
        _ = HandleOf(window);
        WindowPlacement.Put(window, 8, 8);
        SendScaling(HandleOf(window), 192);
        WindowPlacement.Put(window, 8, 8);
        Assert.Equal(new Point(16, 16), WindowBounds(HandleOf(window)).Location);
        window.Close();
    });

    [Fact]
    public void CenteredWindow_StaysInTheMiddle_WhenItsMonitorHasAnotherScaling() => OnCaptureThread(() =>
    {
        var window = HiddenWindow();
        window.WindowStartupLocation = System.Windows.WindowStartupLocation.CenterScreen;
        WindowPlacement.KeepCenteredWhileOpening(window);
        var room = Screen.FromHandle(HandleOf(window)).WorkingArea;
        SendScaling(HandleOf(window), 192);
        RunQueued();
        var bounds = WindowBounds(HandleOf(window));
        Assert.Equal(new Size(400, 200), bounds.Size);
        Assert.Equal(room.Left + (room.Width - 400) / 2, bounds.Left);
        Assert.Equal(room.Top + (room.Height - 200) / 2, bounds.Top);
        window.Close();
    });

    [Theory]
    // Over a window at the edge of the left monitor, without leaving that monitor.
    [InlineData(-2600, 900, 400, 500, 800, 400, -2560, 840)]
    // In the middle of the upper monitor.
    [InlineData(300, -2160, 3840, 2160, 1000, 1000, 1720, -1580)]
    // Too large: the title bar stays reachable.
    [InlineData(300, -2160, 3840, 2160, 5000, 3000, 300, -2160)]
    public void Centering_StaysOnTheMonitor(int x, int y, int width, int height, int windowWidth, int windowHeight, int left, int top)
        => Assert.Equal(new Point(left, top), WindowPlacement.CenterIn(new Rectangle(x, y, width, height), x < 0 ? Left : Above, new Size(windowWidth, windowHeight)));

    [Theory]
    [InlineData(96)]
    [InlineData(144)]
    [InlineData(192)]
    public void PixelsOfAPicture_StayPixels_OnAnyMonitor(int dpi) => OnCaptureThread(() =>
    {
        // How a pinned capture gets its real size.
        var window = HiddenWindow();
        SendScaling(HandleOf(window), dpi);
        var size = WindowPlacement.ToUnitsOf(window, new Rectangle(0, 0, 240, 120)).Size;
        (window.Width, window.Height) = (size.Width, size.Height);
        Assert.Equal(new Size(240, 120), WindowBounds(HandleOf(window)).Size);
        window.Close();
    });

    private static System.Windows.Window HiddenWindow() => new()
    {
        Width = 200,
        Height = 100,
        WindowStyle = System.Windows.WindowStyle.None,
        ResizeMode = System.Windows.ResizeMode.NoResize,
        ShowActivated = false,
    };

    /// <summary>Makes the window, but does not show it.</summary>
    private static nint HandleOf(System.Windows.Window window) => new System.Windows.Interop.WindowInteropHelper(window).EnsureHandle();

    private static void RunQueued() => System.Windows.Threading.Dispatcher.CurrentDispatcher.Invoke(() => { }, System.Windows.Threading.DispatcherPriority.Background);

    private static void OnCaptureThread(Action test)
    {
        Exception? failure = null;
        var thread = new Thread(() =>
        {
            using var pixels = new PerMonitorDpiScope();
            try { test(); }
            catch (Exception ex) { failure = ex; }
        });
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        Assert.True(thread.Join(TimeSpan.FromSeconds(30)));
        if (failure is not null)
            System.Runtime.ExceptionServices.ExceptionDispatchInfo.Throw(failure);
    }

    /// <summary>What Windows sends when a window gets onto a monitor with another scaling, with the size it suggests.</summary>
    private static void SendScaling(Form form, int dpi) => SendScaling(form.Handle, dpi);

    private static void SendScaling(nint window, int dpi)
    {
        var bounds = WindowBounds(window);
        double before = System.Windows.Interop.HwndSource.FromHwnd(window) is { CompositionTarget: { } target } ? target.TransformToDevice.M11 * 96 : 96;
        var suggested = new User32.RECT
        {
            Left = bounds.Left,
            Top = bounds.Top,
            Right = bounds.Left + (int)Math.Round(bounds.Width * dpi / before),
            Bottom = bounds.Top + (int)Math.Round(bounds.Height * dpi / before)
        };
        SendMessageW(window, ScreenPixelForm.WM_DPICHANGED, (dpi << 16) | dpi, ref suggested);
    }

    private static Rectangle WindowBounds(Form form) => WindowBounds(form.Handle);

    private static Rectangle WindowBounds(nint window)
    {
        Assert.True(User32.GetWindowRect(window, out var bounds));
        return bounds.ToRectangle();
    }

    private static bool IsPerMonitorAware() => AreDpiAwarenessContextsEqual(GetThreadDpiAwarenessContext(), PerMonitorV2);

    [DllImport("user32.dll")]
    private static extern nint SetThreadDpiAwarenessContext(nint context);

    [DllImport("user32.dll")]
    private static extern nint GetThreadDpiAwarenessContext();

    [DllImport("user32.dll")]
    private static extern nint GetWindowDpiAwarenessContext(nint window);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool AreDpiAwarenessContextsEqual(nint a, nint b);

    [DllImport("user32.dll")]
    private static extern nint SendMessageW(nint window, int message, nint wParam, ref User32.RECT lParam);
}
