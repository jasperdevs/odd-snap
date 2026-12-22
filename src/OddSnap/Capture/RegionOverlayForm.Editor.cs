using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>
/// The image editor: the capture tools in a normal window, working on a saved image instead of the screen.
/// Large images are shown smaller, but every change is applied to the image at its full size.
/// </summary>
public sealed partial class RegionOverlayForm
{
    /// <summary>The image at full size with all crops and cut outs, but without the drawings.</summary>
    private Bitmap? _editorImage;
    private EditorBar? _editorBar;
    private bool _editorClosing;
    private Size _editorClient;

    /// <summary>What saving hands over. The receiver owns the picture and the document.</summary>
    internal sealed record EditorResult(Bitmap Picture, DrawingDocument Document, bool BlackedOut, bool AsCopy);

    /// <summary>The window waits for <see cref="FinishSaving"/>, so nothing is lost when saving fails or is cancelled.</summary>
    internal event Action<EditorResult>? EditorSaved;

    /// <summary>Receives a copy of the finished picture.</summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public Action<Bitmap>? CopyRequested { get; set; }

    /// <inheritdoc cref="CopyRequested"/>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public Action<Bitmap>? PrintRequested { get; set; }

    /// <inheritdoc cref="CopyRequested"/>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public Action<Bitmap>? PdfRequested { get; set; }

    /// <summary>True for a capture that is already a file: saving replaces it, and there is a button to keep both.</summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public bool CanSaveCopy
    {
        get => _editorBar!.ShowsSaveCopy;
        set => _editorBar!.ShowsSaveCopy = value;
    }

    /// <summary>Asks whether unsaved changes may be thrown away, then calls back (from any thread).</summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public Action<Action<bool>>? ConfirmDiscard { get; set; }

    private bool IsEditor => _editorImage is not null;

    /// <summary>True when something was blacked out, also when it is part of the picture by now.</summary>
    internal bool HasBlackout => _past.SelectMany(state => state.Drawings).Concat(_drawings).Any(drawing => drawing is BlackoutRect);

    internal bool HasEditorChanges => _past.Count > 0;

    private static Color EditorCanvasBackground => Theme.IsDark ? Color.FromArgb(32, 32, 32) : Color.FromArgb(243, 243, 243);

    private static int EditorPadding => UiChrome.ScaleInt(24);

    /// <summary>Windows 10 can't color its title bar, so there the editor has its own on top of the canvas.</summary>
    private static int EditorTitleHeight => Native.Dwm.IsWindows11 ? 0 : EditorTitleBar.BarHeight;

    /// <summary>The window on the screen, without its own title bar.</summary>
    private Rectangle EditorArea => Rectangle.FromLTRB(_virtualBounds.Left, _virtualBounds.Top + EditorTitleHeight, _virtualBounds.Right, _virtualBounds.Bottom);

    private static int EditorToolbarSpace => EditorTitleHeight + UiChrome.ScaledToolbarTopMargin + UiChrome.ScaledToolbarHeight + EditorPadding;

    /// <summary>Creates the editor window for an image. Takes ownership of <paramref name="image"/>.</summary>
    public static RegionOverlayForm CreateEditor(Bitmap image, Rectangle workingArea)
    {
        int caption = Native.Dwm.IsWindows11 ? SystemInformation.CaptionHeight : 0, chrome = EditorBar.BarHeight + caption;
        var largest = new Size((int)(workingArea.Width * 0.92), (int)(workingArea.Height * 0.94) - chrome);
        var shown = FitInside(image.Size, new Size(largest.Width - EditorPadding * 2, largest.Height - EditorToolbarSpace - EditorPadding));
        var canvas = new Size(
            Math.Min(largest.Width, Math.Max(shown.Width + EditorPadding * 2, UiChrome.ScaleInt(940))),
            Math.Min(largest.Height, Math.Max(shown.Height, UiChrome.ScaleInt(260)) + EditorPadding + EditorToolbarSpace));
        var location = new Point(
            workingArea.X + (workingArea.Width - canvas.Width) / 2,
            workingArea.Y + (workingArea.Height - canvas.Height - chrome) / 2 + caption);

        var (bitmap, imageBounds) = BuildEditorCanvas(image, canvas);
        var editor = new RegionOverlayForm(bitmap, new Rectangle(location, canvas), CaptureMode.Arrow, WindowDetectionMode.Off,
            CenterSelectionAspectRatio.Free, image)
        {
            EditorBounds = imageBounds,
            DetectWindows = false,
        };
        editor._ownedPictures.Add(image);
        editor._ownedPictures.Add(bitmap);
        return editor;
    }

    internal static Size FitInside(Size image, Size room)
    {
        double scale = Math.Min(1d, Math.Min((double)room.Width / image.Width, (double)room.Height / image.Height));
        return new Size(Math.Max(1, (int)Math.Round(image.Width * scale)), Math.Max(1, (int)Math.Round(image.Height * scale)));
    }

    private static (Bitmap Canvas, Rectangle ImageBounds) BuildEditorCanvas(Bitmap image, Size canvas)
    {
        var room = new Rectangle(EditorPadding, EditorToolbarSpace, canvas.Width - EditorPadding * 2, canvas.Height - EditorToolbarSpace - EditorPadding);
        var size = FitInside(image.Size, room.Size);
        var bounds = new Rectangle(room.X + (room.Width - size.Width) / 2, room.Y + (room.Height - size.Height) / 2, size.Width, size.Height);

        var bitmap = new Bitmap(canvas.Width, canvas.Height, PixelFormat.Format32bppArgb);
        using var g = Graphics.FromImage(bitmap);
        g.Clear(EditorCanvasBackground);
        g.InterpolationMode = size == image.Size ? InterpolationMode.NearestNeighbor : InterpolationMode.HighQualityBicubic;
        g.PixelOffsetMode = PixelOffsetMode.Half;
        g.DrawImage(image, bounds);
        return (bitmap, bounds);
    }

    private void SetupEditorWindow()
    {
        FormBorderStyle = FormBorderStyle.FixedSingle;
        MinimizeBox = true;
        ShowInTaskbar = true;
        TopMost = false;
        Text = LocalizationService.Translate("Edit");
        if (System.Windows.Application.GetResourceStream(new Uri("pack://application:,,,/OddSnap;component/Assets/oddsnap.ico")) is { } icon)
        {
            using (icon.Stream)
                Icon = new Icon(icon.Stream);
        }

        _editorBar = new EditorBar();
        _editorBar.UndoClicked += () => AfterEditorButton(Undo);
        _editorBar.RedoClicked += () => AfterEditorButton(Redo);
        _editorBar.ZoomInClicked += () => AfterEditorButton(() => ZoomEditor(EditorZoomStep));
        _editorBar.ZoomOutClicked += () => AfterEditorButton(() => ZoomEditor(1 / EditorZoomStep));
        _editorBar.FitClicked += () => AfterEditorButton(FitEditor);
        _editorBar.TurnClicked += ShowTurnMenu;
        _editorBar.AddImageClicked += ShowAddImageMenu;
        _editorBar.ResizeClicked += () => AfterEditorButton(OpenResize);
        _editorBar.BackdropClicked += () => AfterEditorButton(OpenBackdrop);
        _editorBar.PinClicked += () => AfterEditorButton(PinEditorImage);
        AllowDrop = true;
        _editorBar.CopyClicked += () => AfterEditorButton(CopyEditorImage);
        _editorBar.PrintClicked += () => AfterEditorButton(PrintEditorImage);
        _editorBar.PdfClicked += () => AfterEditorButton(() =>
        {
            FinishTyping();
            PdfRequested?.Invoke(RenderEditorImage());
        });
        _editorBar.SaveCopyClicked += () => SaveEditor(asCopy: true);
        _editorBar.SaveClicked += () => SaveEditor();
        Controls.Add(_editorBar);
        if (!Native.Dwm.IsWindows11)
            Controls.Add(new EditorTitleBar());

        var client = _editorClient = new Size(_virtualBounds.Width, _virtualBounds.Height + EditorBar.BarHeight);
        if (Native.Dwm.IsWindows11)
        {
            ClientSize = client;
            // The client area is what was placed; put the frame around it.
            int side = (Width - ClientSize.Width) / 2;
            Location = new Point(_virtualBounds.X - side, _virtualBounds.Y - (Height - ClientSize.Height - side));
        }
        else
        {
            Bounds = new Rectangle(_virtualBounds.Location, client);
        }

        RefreshEditorBar();
    }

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
    }

    protected override void OnMonitorScaleChanged()
    {
        if (!IsEditor)
            return;

        Native.User32.SetWindowPos(Handle, IntPtr.Zero, 0, 0, 0, 0,
            Native.User32.SWP_NOMOVE | Native.User32.SWP_NOSIZE | Native.User32.SWP_NOZORDER | Native.User32.SWP_NOACTIVATE | Native.User32.SWP_FRAMECHANGED);
        KeepEditorClientSize();
        FollowEditorWindow();
    }

    /// <summary>The title bar is as high as the monitor wants it. That must not come out of the picture's room.</summary>
    private void KeepEditorClientSize()
    {
        if (_editorClient.IsEmpty || WindowState == FormWindowState.Minimized)
            return;

        var missing = _editorClient - ClientSize;
        if (!missing.IsEmpty)
            Size += missing;
    }

    protected override void WndProc(ref Message m)
    {
        const int WM_NCCALCSIZE = 0x0083, WM_NCHITTEST = 0x0084, HTCLIENT = 1, HTCAPTION = 2;
        if (IsEditor && !Native.Dwm.IsWindows11)
        {
            if (m.Msg == WM_NCCALCSIZE)
            {
                m.Result = IntPtr.Zero; // no frame: the whole window is ours
                return;
            }

            if (m.Msg == WM_NCHITTEST)
            {
                // Windows moves the window and shows its menu.
                var point = PointToClient(new Point(unchecked((int)m.LParam.ToInt64())));
                m.Result = point.Y < EditorTitleHeight ? HTCAPTION : HTCLIENT;
                return;
            }
        }

        base.WndProc(ref m);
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

    private void AfterEditorButton(Action action)
    {
        action();
        if (IsDisposed)
            return;
        ActiveControl = null; // shortcuts go to the image again
        Focus();
    }

    private void RefreshEditorBar()
    {
        if (_editorBar is null)
            return;

        _editorBar.SetHistory(_past.Count > 0, _future.Count > 0);
        if (!EditorBounds.IsEmpty)
            _editorBar.SetZoom(EditorZoomPercent, canZoomOut: IsEditorZoomed, canZoomIn: _editorZoom < MaxEditorZoom);
    }

    internal void SaveEditor(bool asCopy = false)
    {
        FinishTyping();
        if (EditorSaved is not { } saved)
            return;

        var result = new EditorResult(RenderEditorImage(), CreateDocument(), HasBlackout, asCopy);
        SetEditorEnabled(false);
        saved(result);
    }

    /// <summary>Closes the window, or gives it back to try again. Can be called from any thread.</summary>
    internal void FinishSaving(bool saved)
    {
        try
        {
            BeginInvoke(() =>
            {
                if (IsDisposed)
                    return;

                if (saved)
                {
                    _editorClosing = true;
                    Close();
                    return;
                }

                SetEditorEnabled(true);
                Activate();
            });
        }
        catch (InvalidOperationException)
        {
            // Already closed, because OddSnap is closing.
        }
    }

    private void SetEditorEnabled(bool enabled)
    {
        CloseMoreToolsDropdown();
        Enabled = enabled;
        if (_toolbarForm is not null)
            _toolbarForm.Enabled = enabled;
    }

    private void CopyEditorImage()
    {
        FinishTyping();
        CopyRequested?.Invoke(RenderEditorImage());
    }

    private void PrintEditorImage()
    {
        FinishTyping();
        PrintRequested?.Invoke(RenderEditorImage());
    }

    protected override void OnFormClosing(FormClosingEventArgs e)
    {
        if (IsEditor && !_editorClosing && e.CloseReason == CloseReason.UserClosing && HasEditorChanges && ConfirmDiscard is { } confirm)
        {
            e.Cancel = true;
            AskInWindow<bool>(answer => confirm(answer), discard =>
            {
                if (!discard)
                    return;

                _editorClosing = true;
                Close();
            });
        }

        base.OnFormClosing(e);
    }

    /// <summary>Escape backs out of whatever is going on, but never closes the window.</summary>
    private void EscapeEditor()
    {
        if (_isTyping)
            CommitText();
        _emojiPickerOpen = _fontPickerOpen = _colorPickerOpen = false;
        HideEmojiSearchBox();
        HideFontSearchBox();
        CloseMoreToolsDropdown();
        CancelActivePointerInteraction();
        Deselect();
        RefreshToolbar();
        EnsureToolbarReady();
        Invalidate();
    }

    /// <summary>The whole image at full size, annotations included.</summary>
    internal Bitmap RenderEditorImage()
    {
        var image = _editorImage!;
        if (EditorBounds.Size == image.Size)
        {
            var source = SelectionSource(out var temporary);
            using (temporary)
                return source.Clone(EditorBounds, PixelFormat.Format32bppArgb);
        }

        var result = new Bitmap(image.Width, image.Height, PixelFormat.Format32bppArgb);
        using var g = Graphics.FromImage(result);
        g.DrawImage(image, 0, 0, image.Width, image.Height);
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.InterpolationMode = InterpolationMode.HighQualityBicubic;
        g.ScaleTransform((float)image.Width / EditorBounds.Width, (float)image.Height / EditorBounds.Height);
        g.TranslateTransform(-EditorBounds.X, -EditorBounds.Y);
        RenderAnnotationsTo(g);
        return result;
    }

    /// <summary>A part of the shown image in pixels of the full-size one, rounded to whole pixels.</summary>
    private Rectangle ToEditorImagePixels(Rectangle shown)
    {
        double x = (double)_editorImage!.Width / EditorBounds.Width, y = (double)_editorImage.Height / EditorBounds.Height;
        return Rectangle.Intersect(new Rectangle(Point.Empty, _editorImage.Size), Rectangle.FromLTRB(
            (int)Math.Round((shown.Left - EditorBounds.X) * x), (int)Math.Round((shown.Top - EditorBounds.Y) * y),
            (int)Math.Round((shown.Right - EditorBounds.X) * x), (int)Math.Round((shown.Bottom - EditorBounds.Y) * y)));
    }

    private void CropEditor(Rectangle selection)
    {
        var part = Rectangle.Intersect(selection, EditorBounds);
        CancelActivePointerInteraction();
        if (part.Width > 3 && part.Height > 3 && part != EditorBounds)
        {
            var kept = ToEditorImagePixels(part);
            ChangePicture(_editorImage!.Clone(kept, PixelFormat.Format32bppArgb), p => new PointF(p.X - kept.X, p.Y - kept.Y), drawings: DrawingsWithin(part).ToArray());
        }

        EnsureToolbarReady();
        Invalidate();
    }

    private void CutOutOfEditor(Rectangle band, bool horizontal)
    {
        var cut = ToEditorImagePixels(band);
        if (cut.Width < 1 || cut.Height < 1)
            return;

        var full = _editorImage!;
        var next = horizontal
            ? new Bitmap(full.Width, full.Height - cut.Height, PixelFormat.Format32bppArgb)
            : new Bitmap(full.Width - cut.Width, full.Height, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(next))
        {
            g.CompositingMode = CompositingMode.SourceCopy;
            g.InterpolationMode = InterpolationMode.NearestNeighbor;
            g.PixelOffsetMode = PixelOffsetMode.Half;
            var before = horizontal ? new Rectangle(0, 0, full.Width, cut.Top) : new Rectangle(0, 0, cut.Left, full.Height);
            var after = horizontal
                ? Rectangle.FromLTRB(0, cut.Bottom, full.Width, full.Height)
                : Rectangle.FromLTRB(cut.Right, 0, full.Width, full.Height);
            if (before is { Width: > 0, Height: > 0 })
                g.DrawImage(full, before, before, GraphicsUnit.Pixel);
            if (after is { Width: > 0, Height: > 0 })
                g.DrawImage(full, new Rectangle(horizontal ? new Point(0, cut.Top) : new Point(cut.Left, 0), after.Size), after, GraphicsUnit.Pixel);
        }

        ChangePicture(next, p => CloseGap(p, cut, horizontal), drawings: DrawingsWithout(band, horizontal));
    }
}
