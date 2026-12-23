using System.Windows;
using System.Windows.Interop;
using System.Windows.Threading;
using OddSnap.Native;
using Rectangle = System.Drawing.Rectangle;

namespace OddSnap.UI;

/// <summary>
/// Puts OddSnap's own windows on monitors with different scaling. WPF counts Left, Top and the size of a window in
/// units of the monitor the window is on, and only learns about another monitor after the window got there. So areas are
/// kept in screen pixels here, and turned into the units of the window at the moment it is placed.
/// </summary>
internal static class WindowPlacement
{
    /// <summary>What the monitor with the mouse has free for windows, in screen pixels.</summary>
    public static Rectangle AreaUnderMouse()
        => System.Windows.Forms.Screen.FromPoint(System.Windows.Forms.Cursor.Position).WorkingArea;

    /// <summary>What the monitor of a window has free, in the units of that window. Before it is made, of the monitor with the mouse.</summary>
    public static Rect WorkAreaOf(Window window)
    {
        var handle = new WindowInteropHelper(window).Handle;
        return ToUnitsOf(window, handle != IntPtr.Zero ? System.Windows.Forms.Screen.FromHandle(handle).WorkingArea : AreaUnderMouse());
    }

    /// <summary>Screen pixels in the units that Left, Top and the size of this window have right now.</summary>
    public static Rect ToUnitsOf(Window window, Rectangle pixels)
        // By its handle: until it is first shown, PresentationSource.FromVisual does not find it.
        => SourceOf(window)?.CompositionTarget is { } target
            ? Rect.Transform(new Rect(pixels.X, pixels.Y, pixels.Width, pixels.Height), target.TransformFromDevice)
            : PopupWindowHelper.PhysicalPixelsToDips(pixels, pixels.Location);

    private static HwndSource? SourceOf(Window window)
        => new WindowInteropHelper(window).Handle is var handle && handle != IntPtr.Zero ? HwndSource.FromHwnd(handle) : null;

    /// <summary>Gets the window onto the monitor with this area, so that it has the scaling of that monitor.</summary>
    /// <returns>The area in the units of the window.</returns>
    public static Rect MoveTo(Window window, Rectangle area)
    {
        var handle = new WindowInteropHelper(window).EnsureHandle();
        if (!User32.GetWindowRect(handle, out var bounds) || !area.Contains(bounds.Left, bounds.Top))
            User32.SetWindowPos(handle, IntPtr.Zero, area.Left, area.Top, 0, 0, User32.SWP_NOSIZE | User32.SWP_NOZORDER | User32.SWP_NOACTIVATE);
        return ToUnitsOf(window, area);
    }

    /// <summary>
    /// Sets Left and Top. After a change of scaling they keep their old numbers although the window did not move, and
    /// setting the same numbers again would do nothing, so Windows is told the position as well.
    /// </summary>
    public static void Put(Window window, double left, double top)
    {
        window.Left = left;
        window.Top = top;
        if (SourceOf(window) is not { CompositionTarget: { } target } source)
            return;

        var at = target.TransformToDevice.Transform(new System.Windows.Point(left, top));
        User32.SetWindowPos(source.Handle, IntPtr.Zero, (int)Math.Round(at.X), (int)Math.Round(at.Y), 0, 0, User32.SWP_NOSIZE | User32.SWP_NOZORDER | User32.SWP_NOACTIVATE);
    }

    /// <summary>Places a window when it opens, and once more should it turn out that its monitor has another scaling.</summary>
    public static void PlaceWhileOpening(Window window, Action place)
    {
        window.SourceInitialized += (_, _) => place();
        window.Loaded += (_, _) => place();
        PlaceAgainWhileOpening(window, place);
    }

    /// <summary>
    /// WPF centers a window with the size it has before it gets to its monitor. Where that monitor has another scaling,
    /// the size changes and the window is no longer in the middle.
    /// </summary>
    public static void KeepCenteredWhileOpening(Window window) => PlaceAgainWhileOpening(window, () => Center(window));

    private static void PlaceAgainWhileOpening(Window window, Action place)
    {
        // Not inside of the event: the window gets its new size after it.
        HwndDpiChangedEventHandler again = (_, _) => window.Dispatcher.BeginInvoke(DispatcherPriority.Loaded, () =>
        {
            if (new WindowInteropHelper(window).Handle != IntPtr.Zero)
                place();
        });
        // Not Window.DpiChanged, which stays quiet until the window is first shown.
        window.SourceInitialized += (_, _) =>
        {
            if (SourceOf(window) is { } source)
                source.DpiChanged += again;
        };
        window.ContentRendered += (_, _) =>
        {
            if (SourceOf(window) is { } source)
                source.DpiChanged -= again;
        };
    }

    private static void Center(Window window)
    {
        var handle = new WindowInteropHelper(window).Handle;
        if (window.WindowStartupLocation == WindowStartupLocation.Manual || window.WindowState != WindowState.Normal || !User32.GetWindowRect(handle, out var bounds))
            return;

        var room = System.Windows.Forms.Screen.FromHandle(handle).WorkingArea;
        var owner = new WindowInteropHelper(window).Owner;
        bool overOwner = window.WindowStartupLocation == WindowStartupLocation.CenterOwner && owner != IntPtr.Zero && !User32.IsIconic(owner);
        var around = overOwner && User32.GetWindowRect(owner, out var ownerBounds) ? ownerBounds.ToRectangle() : room;
        var place = CenterIn(around, room, bounds.ToRectangle().Size);
        User32.SetWindowPos(handle, IntPtr.Zero, place.X, place.Y, 0, 0, User32.SWP_NOSIZE | User32.SWP_NOZORDER | User32.SWP_NOACTIVATE);
    }

    /// <summary>In the middle of one area without leaving another. One that is too large keeps its title bar on the screen.</summary>
    internal static System.Drawing.Point CenterIn(Rectangle around, Rectangle room, System.Drawing.Size size) => new(
        Math.Max(room.Left, Math.Min(around.Left + (around.Width - size.Width) / 2, room.Right - size.Width)),
        Math.Max(room.Top, Math.Min(around.Top + (around.Height - size.Height) / 2, room.Bottom - size.Height)));
}
