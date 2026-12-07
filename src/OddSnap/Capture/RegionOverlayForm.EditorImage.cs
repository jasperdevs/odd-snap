using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>Editor changes to the picture as a whole: turning, resizing, backgrounds and adding other pictures.</summary>
public sealed partial class RegionOverlayForm
{
    private const int MaxEditorEdge = 16_000;
    private ContextMenuStrip? _editorMenu;

    /// <summary>What came out of choosing a background. Both empty means cancelled.</summary>
    internal readonly record struct BackdropChoice(BackdropStyle? Look, bool Remove);

    /// <summary>Asks for something in a window of the app, then calls back (from any thread).</summary>
    /// <remarks>Gets the picture (and owns it) and the look it has now.</remarks>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    internal Action<Bitmap, BackdropStyle?, Action<BackdropChoice>>? ChooseBackdrop { get; set; }

    /// <inheritdoc cref="ChooseBackdrop"/>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public Action<Size, Action<Size?>>? ChooseSize { get; set; }

    /// <summary>Receives a copy of the picture as it is now.</summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public Action<Bitmap>? PinRequested { get; set; }

    /// <summary>True when a background was added by hand, so it does not get another one automatically.</summary>
    internal bool HasBackdrop => _addedBackdrop is not null;

    internal void TurnEditorImage(RotateFlipType turn)
    {
        FinishTyping();
        var next = new Bitmap(_editorImage!);
        next.RotateFlip(turn);
        var size = _editorImage!.Size;
        ChangePicture(next, p => Turn(p, size, turn), drawings: _drawings.Select(drawing => drawing is ImageAnnotation image ? image with { Picture = Turned(image.Picture, turn) } : drawing).ToArray());
        // Text stays upright, so next to an edge it may not fit where it was.
        for (int i = 0; i < _drawings.Count; i++)
        {
            if (_drawings[i] is not TextAnnotation text)
                continue;
            var bounds = GetAnnotationBounds(text);
            int left = Math.Clamp(bounds.X, EditorBounds.Left, Math.Max(EditorBounds.Left, EditorBounds.Right - bounds.Width));
            int top = Math.Clamp(bounds.Y, EditorBounds.Top, Math.Max(EditorBounds.Top, EditorBounds.Bottom - bounds.Height));
            _drawings[i] = MoveAnnotation(text, left - bounds.X, top - bounds.Y);
        }

        DrawingsChanged();
    }

    private Bitmap Turned(Bitmap picture, RotateFlipType turn)
    {
        var turned = new Bitmap(picture);
        turned.RotateFlip(turn);
        _ownedPictures.Add(turned);
        return turned;
    }

    /// <summary>Where a point of a picture of the given size goes when the picture is turned.</summary>
    internal static PointF Turn(PointF p, Size size, RotateFlipType turn) => turn switch
    {
        RotateFlipType.Rotate90FlipNone => new PointF(size.Height - p.Y, p.X),
        RotateFlipType.Rotate270FlipNone => new PointF(p.Y, size.Width - p.X),
        RotateFlipType.RotateNoneFlipX => new PointF(size.Width - p.X, p.Y),
        RotateFlipType.RotateNoneFlipY => new PointF(p.X, size.Height - p.Y),
        _ => p,
    };

    internal void ResizeEditorImage(Size size)
    {
        size = new Size(Math.Clamp(size.Width, 1, MaxEditorEdge), Math.Clamp(size.Height, 1, MaxEditorEdge));
        if (size == _editorImage!.Size)
            return;

        FinishTyping();
        float x = (float)size.Width / _editorImage.Width, y = (float)size.Height / _editorImage.Height;
        ChangePicture(Scale(_editorImage, size), p => new PointF(p.X * x, p.Y * y), x);
    }

    private static Bitmap Scale(Bitmap source, Size size)
    {
        var result = new Bitmap(size.Width, size.Height, PixelFormat.Format32bppArgb);
        using var g = Graphics.FromImage(result);
        g.InterpolationMode = InterpolationMode.HighQualityBicubic;
        g.PixelOffsetMode = PixelOffsetMode.Half;
        g.CompositingMode = CompositingMode.SourceCopy;
        using var attributes = new ImageAttributes();
        attributes.SetWrapMode(WrapMode.TileFlipXY); // or the edges fade out
        g.DrawImage(source, new Rectangle(Point.Empty, size), 0, 0, source.Width, source.Height, GraphicsUnit.Pixel, attributes);
        return result;
    }

    private void OpenBackdrop()
    {
        if (ChooseBackdrop is not { } choose)
            return;

        FinishTyping();
        var before = _addedBackdrop;
        var plain = RenderOn(before?.Picture ?? _editorImage!, before?.Placement.Location ?? Point.Empty);
        AskInWindow<BackdropChoice>(answer => choose(plain, before?.Look, answer), choice =>
        {
            if (choice.Remove)
                SetBackdrop(null);
            else if (choice.Look is { } look)
                SetBackdrop(look);
        });
    }

    /// <summary>Puts a background around the picture, in place of the one it has.</summary>
    internal void SetBackdrop(BackdropStyle? look)
    {
        var before = _addedBackdrop;
        if (before is null && look is null)
            return;

        var from = before?.Placement.Location ?? Point.Empty;
        if (look is null)
        {
            ChangePicture(new Bitmap(before!.Picture), p => new PointF(p.X - from.X, p.Y - from.Y));
            return;
        }

        // Backgrounds that are made from the picture must not show what was blacked out.
        var (plain, rest) = BakeBlackouts(before?.Picture ?? _editorImage!, PictureArea, _drawings, GetAnnotationBounds);
        _ownedPictures.Add(plain);
        var placement = BackdropRenderer.Place(plain.Size, look);
        ChangePicture(BackdropRenderer.Render(plain, look), p => new PointF(p.X - from.X + placement.X, p.Y - from.Y + placement.Y),
            drawings: rest, backdrop: new AddedBackdrop(plain, look, placement));
    }

    private void OpenResize()
    {
        if (ChooseSize is not { } choose)
            return;

        FinishTyping();
        AskInWindow<Size?>(answer => choose(_editorImage!.Size, answer), size =>
        {
            if (size is { } chosen)
                ResizeEditorImage(chosen);
        });
    }

    /// <summary>The editor waits while another window asks something.</summary>
    private void AskInWindow<T>(Action<Action<T>> ask, Action<T> then)
    {
        Enabled = false;
        try
        {
            ask(answer =>
            {
                try
                {
                    BeginInvoke(() => Continue(() => then(answer)));
                }
                catch (InvalidOperationException)
                {
                    // The editor is gone, so nobody needs the answer.
                }
            });
        }
        catch
        {
            Enabled = true;
            throw;
        }

        void Continue(Action action)
        {
            Enabled = true;
            Activate();
            AfterEditorButton(action);
            if (IsDisposed)
                return;
            EnsureToolbarReady();
            Invalidate();
        }
    }

    private void PinEditorImage()
    {
        FinishTyping();
        PinRequested?.Invoke(RenderEditorImage());
    }

    private void FinishTyping()
    {
        if (_isTyping)
            CommitText();
        CancelActivePointerInteraction();
    }

    /// <summary>Puts a picture on top of this one, where it can be moved and resized. Takes ownership.</summary>
    internal void AddImageOnTop(Bitmap picture)
    {
        FinishTyping();
        // At its real size, unless that covers most of what is already here.
        double shown = (double)EditorBounds.Width / _editorImage!.Width;
        double scale = Math.Min(shown, Math.Min(EditorBounds.Width * 0.6 / picture.Width, EditorBounds.Height * 0.6 / picture.Height));
        var size = new Size(Math.Max(8, (int)(picture.Width * scale)), Math.Max(8, (int)(picture.Height * scale)));
        var at = new Point(EditorBounds.X + (EditorBounds.Width - size.Width) / 2, EditorBounds.Y + (EditorBounds.Height - size.Height) / 2);
        _ownedPictures.Add(picture);
        AddAnnotation(new ImageAnnotation(new Rectangle(at, size), picture));
        if (ToolDef.AllTools.FirstOrDefault(tool => tool.Mode == CaptureMode.Select) is { } select)
            SetTool(select);
        Pick(_drawings.Count - 1);
        Invalidate();
    }

    /// <summary>Puts a picture next to this one, at the same height. Takes ownership.</summary>
    internal void AddImageBeside(Bitmap picture)
    {
        FinishTyping();
        using (picture)
        {
            var full = _editorImage!;
            int width = Math.Max(1, (int)Math.Round(picture.Width * (double)full.Height / picture.Height)), gap = Math.Max(8, full.Width / 60);
            var next = new Bitmap(Math.Min(MaxEditorEdge, full.Width + gap + width), full.Height, PixelFormat.Format32bppArgb);
            using var scaled = Scale(picture, new Size(width, full.Height));
            using (var g = Graphics.FromImage(next))
            {
                g.Clear(Color.White);
                g.DrawImage(full, new Rectangle(0, 0, full.Width, full.Height));
                g.DrawImage(scaled, new Rectangle(full.Width + gap, 0, width, full.Height));
            }

            ChangePicture(next, p => p);
        }
    }

    private static Bitmap? ReadClipboardPicture()
    {
        try
        {
            if (Clipboard.GetData("PNG") is Stream png)
            {
                using (png)
                using (var loaded = new Bitmap(png))
                    return new Bitmap(loaded);
            }

            if (Clipboard.ContainsFileDropList() && Clipboard.GetFileDropList() is { Count: > 0 } files && files[0] is { } path)
                return LoadPicture(path);
            if (Clipboard.GetImage() is { } image)
            {
                using (image)
                    return new Bitmap(image);
            }
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("editor.paste", ex.Message, ex);
        }

        return null;
    }

    private static Bitmap? LoadPicture(string path)
    {
        try
        {
            return BitmapPerf.LoadDetached(path);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("editor.add-picture", ex.Message, ex);
            return null;
        }
    }

    private Bitmap? AskForPicture()
    {
        using var dialog = new OpenFileDialog { Filter = $"{LocalizationService.Translate("Pictures")}|*.png;*.jpg;*.jpeg;*.bmp;*.webp;*.gif" };
        return dialog.ShowDialog(this) == DialogResult.OK ? LoadPicture(dialog.FileName) : null;
    }

    private void PastePicture()
    {
        if (ReadClipboardPicture() is { } picture)
            AddImageOnTop(picture);
    }

    private void ShowAddImageMenu(Control button) => ShowEditorMenu(button,
        ("Paste on top", "Ctrl+V", () => PastePicture()),
        ("File on top...", null, () => Add(AskForPicture(), AddImageOnTop)),
        ("Paste beside", null, () => Add(ReadClipboardPicture(), AddImageBeside)),
        ("File beside...", null, () => Add(AskForPicture(), AddImageBeside)),
        ("See-through", null, ToggleSeeThrough));

    /// <summary>For lining up an added picture with the one below.</summary>
    private void ToggleSeeThrough()
    {
        if (SelectedDrawing is ImageAnnotation image)
            ReplaceSelectedDrawing(image with { Opacity = image.Opacity < 1f ? 1f : 0.5f });
    }

    private static void Add(Bitmap? picture, Action<Bitmap> how)
    {
        if (picture is not null)
            how(picture);
    }

    /// <summary>Asks to put the file back as it was before it was first edited. Null when that is not kept.</summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public Action? RestoreRequested { get; set; }

    private void ShowPictureMenu(Point at)
    {
        Deselect();
        Invalidate();
        var items = new List<(string, string?, Action)>
        {
            ("Copy", "Ctrl+C", CopyEditorImage),
            ("Paste on top", "Ctrl+V", PastePicture),
            ("Print", "Ctrl+P", PrintEditorImage),
        };
        if (RestoreRequested is { } restore)
            items.Add(("Go back to original", null, () => { _editorClosing = true; Close(); restore(); }));
        ShowEditorMenu(this, at, ToolStripDropDownDirection.BelowRight, [.. items]);
    }

    private void ShowTurnMenu(Control button) => ShowEditorMenu(button,
        ("Rotate right", "Ctrl+R", () => TurnEditorImage(RotateFlipType.Rotate90FlipNone)),
        ("Rotate left", "Ctrl+Shift+R", () => TurnEditorImage(RotateFlipType.Rotate270FlipNone)),
        ("Flip sideways", null, () => TurnEditorImage(RotateFlipType.RotateNoneFlipX)),
        ("Flip upside down", null, () => TurnEditorImage(RotateFlipType.RotateNoneFlipY)));

    private void ShowEditorMenu(Control button, params (string Label, string? Shortcut, Action Action)[] items) =>
        ShowEditorMenu(button, Point.Empty, ToolStripDropDownDirection.AboveRight, items);

    private void ShowEditorMenu(Control owner, Point at, ToolStripDropDownDirection direction, (string Label, string? Shortcut, Action Action)[] items)
    {
        _editorMenu?.Dispose();
        _editorMenu = WindowsMenuRenderer.Create(showImages: false);
        foreach (var (label, shortcut, action) in items)
        {
            var item = WindowsMenuRenderer.Item(LocalizationService.Translate(label), shortcut);
            item.Enabled = action != ToggleSeeThrough || SelectedDrawing is ImageAnnotation;
            item.Click += (_, _) => AfterEditorButton(action);
            _editorMenu.Items.Add(item);
        }

        WindowsMenuRenderer.NormalizeItemWidths(_editorMenu);
        _editorMenu.Show(owner, at, direction);
    }

    private bool HandleEditorImageKey(KeyEventArgs e)
    {
        if (!IsEditor || _isTyping || _emojiPickerOpen || _fontPickerOpen || !e.Control)
            return false;

        switch (e.KeyCode)
        {
            case Keys.V: PastePicture(); break;
            case Keys.R: TurnEditorImage(e.Shift ? RotateFlipType.Rotate270FlipNone : RotateFlipType.Rotate90FlipNone); break;
            case Keys.B: OpenBackdrop(); break;
            case Keys.C: CopyEditorImage(); break;
            case Keys.P: PrintEditorImage(); break;
            default: return false;
        }

        e.Handled = e.SuppressKeyPress = true;
        return true;
    }

    protected override void OnDragEnter(DragEventArgs e)
    {
        base.OnDragEnter(e);
        if (IsEditor && e.Data?.GetDataPresent(DataFormats.FileDrop) == true)
            e.Effect = DragDropEffects.Copy;
    }

    protected override void OnDragDrop(DragEventArgs e)
    {
        base.OnDragDrop(e);
        if (IsEditor && e.Data?.GetData(DataFormats.FileDrop) is string[] { Length: > 0 } files)
            Add(LoadPicture(files[0]), AddImageOnTop);
    }
}
