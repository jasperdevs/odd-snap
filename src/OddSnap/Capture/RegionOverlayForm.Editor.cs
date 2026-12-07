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
    /// <summary>The image at full size with all crops and cut outs, but without the current annotations.</summary>
    private Bitmap? _editorImage;
    private EditorBar? _editorBar;
    private bool _editorClosing;

    /// <summary>Raised after the window has closed, with the finished image (the receiver owns it) and whether something was blacked out.</summary>
    public event Action<Bitmap, bool>? EditorSaved;

    /// <summary>Asks whether unsaved changes may be thrown away, then calls back (from any thread).</summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public Action<Action<bool>>? ConfirmDiscard { get; set; }

    private bool IsEditor => _editorImage is not null;

    /// <summary>True when something was blacked out, also before a later crop or cut out.</summary>
    internal bool HasBlackout => _undoStack.Concat(_cutOutHistory.SelectMany(state => state.Annotations)).Any(annotation => annotation is BlackoutRect);

    internal bool HasEditorChanges => _undoStack.Count > 0 || _cutOutHistory.Count > 0;

    private static Color EditorCanvasBackground => Theme.IsDark ? Color.FromArgb(32, 32, 32) : Color.FromArgb(243, 243, 243);

    private static int EditorPadding => UiChrome.ScaleInt(24);

    private static int EditorToolbarSpace => UiChrome.ScaledToolbarTopMargin + UiChrome.ScaledToolbarHeight + EditorPadding;

    /// <summary>Creates the editor window for an image. Takes ownership of <paramref name="image"/>.</summary>
    public static RegionOverlayForm CreateEditor(Bitmap image, Rectangle workingArea)
    {
        int chrome = EditorBar.BarHeight + SystemInformation.CaptionHeight;
        var largest = new Size((int)(workingArea.Width * 0.92), (int)(workingArea.Height * 0.94) - chrome);
        var shown = FitInside(image.Size, new Size(largest.Width - EditorPadding * 2, largest.Height - EditorToolbarSpace - EditorPadding));
        var canvas = new Size(
            Math.Min(largest.Width, Math.Max(shown.Width + EditorPadding * 2, UiChrome.ScaleInt(940))),
            Math.Min(largest.Height, Math.Max(shown.Height, UiChrome.ScaleInt(260)) + EditorPadding + EditorToolbarSpace));
        var location = new Point(
            workingArea.X + (workingArea.Width - canvas.Width) / 2,
            workingArea.Y + (workingArea.Height - canvas.Height - chrome) / 2 + SystemInformation.CaptionHeight);

        var (bitmap, imageBounds) = BuildEditorCanvas(image, canvas);
        return new RegionOverlayForm(bitmap, new Rectangle(location, canvas), CaptureMode.Arrow, WindowDetectionMode.Off,
            CenterSelectionAspectRatio.Free, image)
        {
            EditorBounds = imageBounds,
            DetectWindows = false,
        };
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
        _editorBar.ResizeClicked += OpenResize;
        _editorBar.BackdropClicked += OpenBackdrop;
        _editorBar.PinClicked += PinEditorImage;
        AllowDrop = true;
        _editorBar.CloseClicked += Close;
        _editorBar.SaveClicked += SaveEditor;
        Controls.Add(_editorBar);

        ClientSize = new Size(_virtualBounds.Width, _virtualBounds.Height + EditorBar.BarHeight);
        // The client area is what was placed; put the frame around it.
        int side = (Width - ClientSize.Width) / 2;
        Location = new Point(_virtualBounds.X - side, _virtualBounds.Y - (Height - ClientSize.Height - side));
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
        FollowEditorWindow();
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
        _toolbarAnchorArea = _virtualBounds;
        if (_toolbarForm is null)
            return;

        CloseMoreToolsDropdown();
        PositionToolbarForm();
        _toolbarForm.UpdateSurface();
    }

    private void AfterEditorButton(Action action)
    {
        action();
        ActiveControl = null; // shortcuts go to the image again
        Focus();
    }

    private void RefreshEditorBar()
    {
        if (_editorBar is null)
            return;

        _editorBar.SetHistory(HasEditorChanges, _redoStack.Count > 0);
        if (!EditorBounds.IsEmpty)
            _editorBar.SetZoom(EditorZoomPercent, canZoomOut: IsEditorZoomed, canZoomIn: _editorZoom < MaxEditorZoom);
    }

    private void SaveEditor()
    {
        if (_isTyping)
            CommitText();
        var result = RenderEditorImage();
        bool hasBlackout = HasBlackout;
        _editorClosing = true;
        Close();
        EditorSaved?.Invoke(result, hasBlackout);
    }

    protected override void OnFormClosing(FormClosingEventArgs e)
    {
        if (IsEditor && !_editorClosing && e.CloseReason == CloseReason.UserClosing && HasEditorChanges && ConfirmDiscard is { } confirm)
        {
            e.Cancel = true;
            Enabled = false;
            confirm(discard => BeginInvoke(() =>
            {
                Enabled = true;
                Activate();
                if (!discard)
                    return;

                _editorClosing = true;
                Close();
            }));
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
        _selectedAnnotationIndex = -1;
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
            using var annotated = RenderAnnotatedBitmap();
            return annotated.Clone(EditorBounds, PixelFormat.Format32bppArgb);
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
            using var full = RenderEditorImage();
            ReplaceEditorImage(full.Clone(ToEditorImagePixels(part), PixelFormat.Format32bppArgb));
        }

        EnsureToolbarReady();
        Invalidate();
    }

    private void CutOutOfEditor(Rectangle band, bool horizontal)
    {
        var cut = ToEditorImagePixels(band);
        if (cut.Width < 1 || cut.Height < 1)
            return;

        using var full = RenderEditorImage();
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

        ReplaceEditorImage(next);
    }

    /// <summary>Continues with a changed image. Undo brings the old one back, annotations included.</summary>
    private void ReplaceEditorImage(Bitmap next)
    {
        var (canvas, bounds) = BuildEditorCanvas(next, new Size(_bmpW, _bmpH));
        PushCutOutState(canvas);
        _editorImage = next;
        EditorBounds = bounds;
        FitEditor();
    }

    private void DisposeEditorImages()
    {
        foreach (var state in _cutOutHistory)
            state.EditorImage?.Dispose();
        _editorImage?.Dispose();
        _editorMenu?.Dispose();
    }
}
