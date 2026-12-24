using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Models;

namespace OddSnap.Capture;

public sealed partial class RegionOverlayForm
{
    public CaptureMode CurrentMode => _mode;
    public void SetShowToolNumberBadges(bool show)
    {
        _showToolNumberBadges = show;
        RefreshToolbar();
    }
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public bool ShowCrosshairGuides { get; set; }
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public bool SmoothFreehand { get; set; } = true;
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public bool AnnotationStrokeShadow { get; set; } = true;

    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public bool DetectWindows { get; set; } = true;

    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public bool ShowCaptureMagnifier { get; set; }

    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public CaptureDockSide CaptureDockSide { get; set; } = CaptureDockSide.Top;

    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public double UiScale
    {
        get => Helpers.UiChrome.UiScale;
        set
        {
            Helpers.UiChrome.SetUiScale(value);
            RefreshToolbar();
        }
    }

    private bool IsVerticalDock => !IsEditor && CaptureDockSide is CaptureDockSide.Left or CaptureDockSide.Right;
    private bool IsBottomDock => CaptureDockSide == CaptureDockSide.Bottom;
    private bool IsRightDock => CaptureDockSide == CaptureDockSide.Right;

    public void SetEnabledTools(List<string>? enabledIds)
    {
        if (enabledIds == null)
        {
            var defaultEnabled = ToolDef.DefaultEnabledIds();
            _visibleTools = ToolDef.AllTools.Where(t => defaultEnabled.Contains(t.Id)).ToArray();
        }
        else
        {
            _visibleTools = ToolDef.AllTools.Where(t => enabledIds.Contains(t.Id)).ToArray();
        }

        RefreshToolHotkeyCache();
        RefreshToolbar();
    }

    public void SetToolbarLayout(List<string>? orderedIds, List<string>? pinnedIds)
    {
        _toolbarToolOrderIds = orderedIds;
        _toolbarPinnedToolIds = pinnedIds;
        RefreshToolbar();
    }

    private void RefreshToolHotkeyCache()
    {
        _toolHotkeysById.Clear();
        _annotationHotkeysByChord.Clear();

        var settings = Services.SettingsService.LoadStatic();
        if (settings is null)
            return;

        foreach (var tool in _visibleTools)
        {
            var (mod, key) = settings.GetToolHotkey(tool.Id);
            if (key == 0)
                continue;

            _toolHotkeysById[tool.Id] = (mod, key);

            if (tool.Group == 1 && tool.Mode.HasValue)
                _annotationHotkeysByChord.TryAdd((mod, key), tool);
        }
    }

    private (uint Modifiers, uint Key) GetCachedToolHotkey(string toolId)
        => _toolHotkeysById.TryGetValue(toolId, out var hotkey) ? hotkey : (0u, 0u);

    private string[] GetSelectionReadoutDetails(Point cursor)
    {
        // In the editor, places on the picture mean more than places on the screen.
        var at = IsEditor ? InPicturePixels(new Rectangle(cursor, Size.Empty)).Location : new Point(_virtualBounds.X + cursor.X, _virtualBounds.Y + cursor.Y);
        return [$"X {at.X}  Y {at.Y}"];
    }

    /// <summary>The editor shows large pictures smaller. This is what something on the canvas measures in the picture itself.</summary>
    private Rectangle InPicturePixels(Rectangle canvas)
    {
        if (!IsEditor || EditorBounds.IsEmpty)
            return canvas;

        double scale = (double)_editorImage!.Width / EditorBounds.Width;
        return new Rectangle((int)Math.Round((canvas.X - EditorBounds.X) * scale), (int)Math.Round((canvas.Y - EditorBounds.Y) * scale),
            (int)Math.Round(canvas.Width * scale), (int)Math.Round(canvas.Height * scale));
    }

    // All system fonts, cached once
    private static string[]? _allSystemFonts;
    private static string[] GetSystemFonts()
    {
        if (_allSystemFonts != null) return _allSystemFonts;
        using var fonts = new System.Drawing.Text.InstalledFontCollection();
        _allSystemFonts = fonts.Families
            .Select(f => f.Name)
            .Where(n => !string.IsNullOrWhiteSpace(n))
            .OrderBy(n => n, StringComparer.OrdinalIgnoreCase)
            .ToArray();
        return _allSystemFonts;
    }

    private string[] GetFilteredFonts()
    {
        if (_filteredFonts != null) return _filteredFonts;
        // Starred fonts first, then the rest, both alphabetical.
        var all = GetSystemFonts().OrderBy(f => IsFavoriteFont(f) ? 0 : 1).ToArray();
        if (string.IsNullOrEmpty(_fontSearch))
        {
            _filteredFonts = all;
            return _filteredFonts;
        }
        var terms = _fontSearch.Split(' ', StringSplitOptions.RemoveEmptyEntries);
        _filteredFonts = all.Where(f =>
        {
            foreach (var term in terms)
                if (f.IndexOf(term, StringComparison.OrdinalIgnoreCase) < 0)
                    return false;
            return true;
        }).ToArray();
        return _filteredFonts;
    }

    private Rectangle GetOverlayUiBounds()
    {
        Rectangle bounds = Rectangle.Empty;
        static Rectangle InflateIfNeeded(Rectangle r, int pad)
        {
            if (r.Width <= 0 || r.Height <= 0) return Rectangle.Empty;
            r.Inflate(pad, pad);
            return r;
        }

        void Add(Rectangle r)
        {
            if (r.IsEmpty) return;
            bounds = bounds.IsEmpty ? r : Rectangle.Union(bounds, r);
        }

        Add(InflateIfNeeded(_toolbarRect, Helpers.UiChrome.ScaleInt(12)));
        Add(InflateForRepaint(Rectangle.Round(GetTextToolbarBounds())));
        Add(InflateForRepaint(Rectangle.Round(GetActiveTextRect())));
        Add(InflateIfNeeded(GetColorPickerBounds(), Helpers.UiChrome.ScaleInt(12)));
        Add(InflateIfNeeded(GetFontPickerBounds(), Helpers.UiChrome.ScaleInt(12)));
        Add(InflateIfNeeded(GetEmojiPickerBounds(), Helpers.UiChrome.ScaleInt(12)));
        Add(InflateIfNeeded(GetTextStylePopupBounds(), Helpers.UiChrome.ScaleInt(12)));
        return bounds;
    }

    private bool IsPointInOverlayUi(Point p)
    {
        if (IsPointInToolbarChrome(p)) return true;
        if (_emojiPickerOpen && _emojiPickerRect.Contains(p)) return true;
        if (_fontPickerOpen && _fontPickerRect.Contains(p)) return true;
        if (_colorPickerOpen && _colorPickerRect.Contains(p)) return true;
        if (_textStylePopupOpen && _textStylePopupRect.Contains(p)) return true;
        return false;
    }

    private bool IsPointInToolbarChrome(Point p)
    {
        if (!IsToolbarInteractive())
            return false;

        var tbBounds = _toolbarRect;
        tbBounds.Inflate(Helpers.UiChrome.ScaleInt(8), Helpers.UiChrome.ScaleInt(8));
        if (IsVerticalDock)
            tbBounds.Width += Helpers.UiChrome.ScaleInt(10);
        else
            tbBounds.Height += Helpers.UiChrome.ScaleInt(10);
        return tbBounds.Contains(p);
    }

    /// <summary>Aligns a popup with a toolbar button but keeps it the standard gap away from the toolbar itself.</summary>
    private Rectangle GetToolbarPopupAnchor(int buttonIndex)
    {
        if (buttonIndex < 0 || buttonIndex >= _toolbarButtons.Length)
            return _toolbarRect;

        var button = _toolbarButtons[buttonIndex];
        return IsVerticalDock
            ? new Rectangle(_toolbarRect.X, button.Y, _toolbarRect.Width, button.Height)
            : new Rectangle(button.X, _toolbarRect.Y, button.Width, _toolbarRect.Height);
    }

    /// <summary>Drops a popup below the text toolbar, or above it when there is no room.</summary>
    private Rectangle PositionPopupFromTextToolbar(RectangleF button, Size size)
    {
        button = ToView(button);
        int gap = Helpers.UiChrome.ScaledPopupGap, margin = Helpers.UiChrome.ScaleInt(8);
        int x = Math.Clamp((int)button.X, margin, Math.Max(margin, ClientSize.Width - size.Width - margin));
        int y = (int)_textToolbarRect.Bottom + gap;
        if (y + size.Height > ClientSize.Height - margin)
            y = Math.Max(margin, (int)_textToolbarRect.Y - size.Height - gap);
        return new Rectangle(new Point(x, y), size);
    }

    private Rectangle PositionPopupFromAnchor(Rectangle anchor, int width, int height, int gap = -1)
    {
        if (gap < 0)
            gap = Helpers.UiChrome.ScaledPopupGap;
        var clampBounds = GetToolbarAnchorClientBounds();
        int x;
        int y;

        if (IsVerticalDock)
        {
            x = IsRightDock ? anchor.X - width - gap : anchor.Right + gap;
            y = anchor.Y + (anchor.Height / 2) - (height / 2);
            var margin = Helpers.UiChrome.ScaleInt(8);
            y = Math.Clamp(y, clampBounds.Top + margin, Math.Max(clampBounds.Top + margin, clampBounds.Bottom - height - margin));
            x = Math.Clamp(x, clampBounds.Left + margin, Math.Max(clampBounds.Left + margin, clampBounds.Right - width - margin));
        }
        else
        {
            x = anchor.X + (anchor.Width / 2) - (width / 2);
            y = IsBottomDock ? anchor.Y - height - gap : anchor.Bottom + gap;
            var margin = Helpers.UiChrome.ScaleInt(8);
            x = Math.Clamp(x, clampBounds.Left + margin, Math.Max(clampBounds.Left + margin, clampBounds.Right - width - margin));
            y = Math.Clamp(y, clampBounds.Top + margin, Math.Max(clampBounds.Top + margin, clampBounds.Bottom - height - margin));
        }

        return new Rectangle(x, y, width, height);
    }

    private bool ShouldShowCaptureMagnifierAt(Point p)
        => ShowCaptureMagnifier
           && ToolDef.ShowsMagnifier(_mode)
           && !IsPointInOverlayUi(p);

    private Point GetReadoutCursorPoint()
        => _selectionEnd != Point.Empty ? _selectionEnd : _lastCursorPos;

    private bool IsSelectionCaptureMode()
        => _mode is CaptureMode.Rectangle or CaptureMode.Center or CaptureMode.Ocr or CaptureMode.Scan or CaptureMode.Sticker;

    private void InvalidateAutoDetectChrome(Rectangle oldDetect, Rectangle newDetect)
    {
        if (!IsSelectionCaptureMode() || _isSelecting || _hasSelection)
            return;

        if (oldDetect.IsEmpty != newDetect.IsEmpty)
        {
            Invalidate(); // dark around it, or light again
            return;
        }

        // Invalidate the two highlights separately: their union can span the whole
        // screen when the cursor moves between distant windows.
        var oldDirty = InflateForRepaint(oldDetect);
        var newDirty = InflateForRepaint(newDetect);
        if (oldDirty == newDirty)
        {
            if (!newDirty.IsEmpty)
                Invalidate(newDirty);
            return;
        }

        if (!oldDirty.IsEmpty)
            Invalidate(oldDirty);
        if (!newDirty.IsEmpty)
            Invalidate(newDirty);
    }

    private void QueueAutoDetectRectUpdate(Point location)
    {
        if (_windowDetectionMode == WindowDetectionMode.Off)
        {
            var previousDetect = _autoDetectRect;
            ResetAutoDetectUpdateQueue();
            _autoDetectRect = Rectangle.Empty;
            _autoDetectActive = false;
            InvalidateAutoDetectChrome(previousDetect, Rectangle.Empty);
            return;
        }

        _pendingAutoDetectPoint = location;

        var now = Environment.TickCount64;
        if (_lastAutoDetectFrameMs == 0 || now - _lastAutoDetectFrameMs >= UiChrome.FrameIntervalMs)
        {
            _autoDetectQueued = false;
            _autoDetectTimer.Stop();
            UpdateAutoDetectRect(location);
            _lastAutoDetectFrameMs = now;
            return;
        }

        _autoDetectQueued = true;
        if (_autoDetectTimer.Enabled)
            return;

        var remaining = UiChrome.FrameIntervalMs - (int)Math.Min(int.MaxValue, now - _lastAutoDetectFrameMs);
        _autoDetectTimer.Interval = Math.Max(1, remaining);
        _autoDetectTimer.Start();
    }

    private void FlushPendingAutoDetectRectUpdate()
    {
        _autoDetectTimer.Stop();
        if (!_autoDetectQueued)
            return;

        _autoDetectQueued = false;
        if (_isSelecting ||
            !ToolDef.IsCaptureTool(_mode) ||
            _mode == CaptureMode.Center ||
            IsPointInOverlayUi(_pendingAutoDetectPoint))
        {
            return;
        }

        UpdateAutoDetectRect(_pendingAutoDetectPoint);
        _lastAutoDetectFrameMs = Environment.TickCount64;
    }

    private void ResetAutoDetectUpdateQueue()
    {
        _autoDetectTimer.Stop();
        _autoDetectQueued = false;
        _pendingAutoDetectPoint = Point.Empty;
        _lastAutoDetectFrameMs = 0;
    }

    private void UpdateAutoDetectRect(Point location)
    {
        if (_windowDetectionMode == WindowDetectionMode.Off)
        {
            var previousDetect = _autoDetectRect;
            _autoDetectRect = Rectangle.Empty;
            _autoDetectActive = false;
            InvalidateAutoDetectChrome(previousDetect, Rectangle.Empty);
            return;
        }

        if (!WindowDetector.TryGetSnapshotDetectionRectAtPoint(
                location, _virtualBounds, _windowDetectionMode, out var detected))
        {
            detected = WindowDetector.GetFastDetectionRectAtPoint(
                location,
                _virtualBounds,
                _windowDetectionMode);
        }

        detected = PartOrWindow(detected, location);
        var oldDetect = _autoDetectRect;
        _autoDetectRect = detected;
        _autoDetectActive = detected.Width > 0 && detected.Height > 0;

        if (oldDetect == detected)
            return;

        InvalidateAutoDetectChrome(oldDetect, detected);
    }

    private void MarkCommittedAnnotationsDirty()
    {
        _committedAnnotationsDirty = true;
    }

    private void AddAnnotation(Annotation annotation)
    {
        RememberState();
        _drawings.Add(WithToolStyle(annotation));
        _nextSeed = Random.Shared.Next();
        _selectedAnnotationIndex = StaysAtHand(annotation) ? _drawings.Count - 1 : -1;
        _pickedByHand = false;
        DrawingsChanged();
    }

    private bool ShouldCacheCommittedAnnotationsBitmap()
        => (long)_bmpW * _bmpH <= MaxCommittedAnnotationCachePixels;

    private void DisposeCommittedAnnotationsBitmap()
    {
        _committedAnnotationsBitmap?.Dispose();
        _committedAnnotationsBitmap = null;
    }

    private Bitmap GetCommittedAnnotationsBitmap()
    {
        if (_drawings.Count == 0 && _renderSkipIndex < 0)
        {
            DisposeCommittedAnnotationsBitmap();
            _committedAnnotationsDirty = false;
            return _screenshot;
        }

        if (!_committedAnnotationsDirty && _committedAnnotationsBitmap is not null)
            return _committedAnnotationsBitmap;

        DisposeCommittedAnnotationsBitmap();
        var bitmap = CreateCommittedAnnotationsBitmap();
        _committedAnnotationsBitmap = bitmap;
        _committedAnnotationsDirty = false;
        return bitmap;
    }

    private Bitmap CreateCommittedAnnotationsBitmap()
    {
        var bitmap = new Bitmap(_bmpW, _bmpH, PixelFormat.Format32bppPArgb);
        using var g = Graphics.FromImage(bitmap);
        g.CompositingMode = CompositingMode.SourceCopy;
        g.DrawImageUnscaled(_screenshot, 0, 0);
        g.CompositingMode = CompositingMode.SourceOver;
        RenderAnnotationsTo(g);
        return bitmap;
    }
}
