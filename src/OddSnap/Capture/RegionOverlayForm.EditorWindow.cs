using System.Drawing;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using OddSnap.Helpers;

namespace OddSnap.Capture;

/// <summary>The editor as a window: its size, its title bar and moving it around.</summary>
public sealed partial class RegionOverlayForm
{
    private Size _editorClient, _editorWindow;
    private bool _keepsEditorClient = true; // while Windows puts its frame around the window

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        if (!IsEditor)
            return;

        RefreshEditorBar();

        var background = UiChrome.SurfaceWindowBackground;
        Native.Dwm.TrySetImmersiveDarkMode(Handle, Theme.IsDark);
        Native.Dwm.TryBlendTitleBar(Handle, Theme.Contrast is null
            ? System.Windows.Media.Color.FromRgb(background.R, background.G, background.B)
            : null);
        if (!Native.Dwm.IsWindows11)
            Native.Dwm.TryAddShadow(Handle);
        KeepEditorClientSize();
        FollowEditorWindow();
        _editorWindow = Size;
        _keepsEditorClient = false;
    }

    protected override void OnMonitorScaleChanged()
    {
        if (!IsEditor)
            return;

        _keepsEditorClient = true;
        Native.User32.SetWindowPos(Handle, IntPtr.Zero, 0, 0, 0, 0,
            Native.User32.SWP_NOMOVE | Native.User32.SWP_NOSIZE | Native.User32.SWP_NOZORDER | Native.User32.SWP_NOACTIVATE | Native.User32.SWP_FRAMECHANGED);
        KeepEditorClientSize();
        _editorWindow = Size;
        _keepsEditorClient = false;
        FollowEditorWindow();
    }

    /// <summary>The title bar is as high as the monitor wants it. That must not come out of the picture's room.</summary>
    private void KeepEditorClientSize()
    {
        if (_editorClient.IsEmpty || WindowState != FormWindowState.Normal)
            return;

        var missing = _editorClient - ClientSize;
        if (!missing.IsEmpty)
            Size += missing;
    }

    /// <summary>Room for every button of the bar at the bottom, but never larger than the window starts.</summary>
    private Size EditorMinimumSize()
    {
        var frame = Size - ClientSize;
        return new Size(
            Math.Min(Width, _editorBar!.NeededWidth + frame.Width),
            Math.Min(Height, EditorToolbarSpace + EditorPadding + EditorBar.BarHeight + UiChrome.ScaleInt(240) + frame.Height));
    }

    protected override void OnClientSizeChanged(EventArgs e)
    {
        base.OnClientSizeChanged(e);
        if (!IsEditor || _keepsEditorClient || WindowState == FormWindowState.Minimized || EditorBounds.IsEmpty)
            return;

        // The same window with less room: its title bar got higher. OnMonitorScaleChanged makes up for that.
        if (Size == _editorWindow && WindowState == FormWindowState.Normal)
            return;

        _editorWindow = Size;
        _editorClient = ClientSize;
        var picture = new Size(ClientSize.Width, Math.Max(1, ClientSize.Height - EditorBar.BarHeight));
        if (picture == _virtualBounds.Size)
            return;

        CancelActivePointerInteraction();
        CloseMoreToolsDropdown();
        _virtualBounds = new Rectangle(PointToScreen(Point.Empty), picture);
        _toolbarAnchorArea = EditorArea;
        FitEditorToWindow();
        RefreshToolbar();
        Update(); // the picture keeps up while the edge is dragged
    }

    protected override void OnLocationChanged(EventArgs e)
    {
        base.OnLocationChanged(e);
        FollowEditorWindow();
    }

    /// <summary>Keeps the floating toolbar and menus on the editor window when it is dragged around.</summary>
    private void FollowEditorWindow()
    {
        if (!IsEditor || !IsHandleCreated || WindowState == FormWindowState.Minimized)
            return;

        var origin = PointToScreen(Point.Empty);
        if (origin == _virtualBounds.Location)
            return;

        _virtualBounds.Location = origin;
        _toolbarAnchorArea = EditorArea;
        if (_toolbarForm is null)
            return;

        CloseMoreToolsDropdown();
        PositionToolbarForm();
        _toolbarForm.UpdateSurface();
    }

    protected override void WndProc(ref Message m)
    {
        const int WM_NCCALCSIZE = 0x0083, WM_NCHITTEST = 0x0084;
        if (IsEditor && !Native.Dwm.IsWindows11)
        {
            if (m.Msg == WM_NCCALCSIZE)
            {
                // No frame: the whole window is ours. Windows puts the edges of a maximized window outside the screen.
                if (WindowState == FormWindowState.Maximized && m.LParam != IntPtr.Zero)
                {
                    var area = Marshal.PtrToStructure<Native.User32.RECT>(m.LParam);
                    int edge = SystemInformation.FrameBorderSize.Width + SystemInformation.Border3DSize.Width * 2;
                    area.Left += edge;
                    area.Top += edge;
                    area.Right -= edge;
                    area.Bottom -= edge;
                    Marshal.StructureToPtr(area, m.LParam, false);
                }

                m.Result = IntPtr.Zero;
                return;
            }

            if (m.Msg == WM_NCHITTEST)
            {
                // Windows moves and resizes the window and shows its menu.
                m.Result = HitTestFrame(PointToClient(new Point(unchecked((int)m.LParam.ToInt64()))), ClientSize,
                    WindowState == FormWindowState.Maximized ? 0 : FrameGrip, EditorTitleHeight);
                return;
            }
        }

        base.WndProc(ref m);
    }

    /// <summary>How far from its edge a window without a frame can be resized.</summary>
    internal static int FrameGrip => UiChrome.ScaleInt(6);

    /// <summary>The part of a window a point is on, as Windows numbers them.</summary>
    internal static int HitTestFrame(Point point, Size window, int grip, int titleHeight)
    {
        const int client = 1, caption = 2, left = 10, right = 11, top = 12, bottom = 15;
        int side = point.X < grip ? 1 : point.X >= window.Width - grip ? 2 : 0;
        if (point.Y < grip)
            return top + side;
        if (point.Y >= window.Height - grip)
            return bottom + side;
        return side == 1 ? left : side == 2 ? right : point.Y < titleHeight ? caption : client;
    }
}
