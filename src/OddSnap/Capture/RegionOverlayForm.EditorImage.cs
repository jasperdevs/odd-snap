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

    /// <summary>Asks for something in a window of the app, then calls back (from any thread). Null means cancelled.</summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public Action<Bitmap, Action<Bitmap?>>? ChooseBackdrop { get; set; }

    /// <inheritdoc cref="ChooseBackdrop"/>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public Action<Size, Action<Size?>>? ChooseSize { get; set; }

    /// <summary>Receives a copy of the picture as it is now.</summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public Action<Bitmap>? PinRequested { get; set; }

    /// <summary>True when a background was added by hand, so it does not get another one automatically.</summary>
    internal bool HasBackdrop { get; private set; }

    internal void TurnEditorImage(RotateFlipType turn)
    {
        FinishTyping();
        var next = RenderEditorImage();
        next.RotateFlip(turn);
        ReplaceEditorImage(next);
    }

    internal void ResizeEditorImage(Size size)
    {
        size = new Size(Math.Clamp(size.Width, 1, MaxEditorEdge), Math.Clamp(size.Height, 1, MaxEditorEdge));
        if (size == _editorImage!.Size)
            return;

        FinishTyping();
        using var full = RenderEditorImage();
        ReplaceEditorImage(Scale(full, size));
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
        AskInWindow<Bitmap?>(answer => choose(RenderEditorImage(), answer), result =>
        {
            if (result is null)
                return;
            ReplaceEditorImage(result);
            HasBackdrop = true;
        });
    }

    private void OpenResize()
    {
        if (ChooseSize is { } choose)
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
        ask(answer =>
        {
            if (IsDisposed)
            {
                (answer as IDisposable)?.Dispose();
                return;
            }

            BeginInvoke(() =>
            {
                Enabled = true;
                Activate();
                then(answer);
                EnsureToolbarReady();
                Invalidate();
            });
        });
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
        _cutOutBitmaps.Add(picture); // lives as long as the editor: undo and redo may need it
        AddAnnotation(new ImageAnnotation(new Rectangle(at, size), picture));
        if (ToolDef.AllTools.FirstOrDefault(tool => tool.Mode == CaptureMode.Select) is { } select)
            SetTool(select);
        _selectedAnnotationIndex = _undoStack.Count - 1;
        Invalidate();
    }

    /// <summary>Puts a picture next to this one, at the same height. Takes ownership.</summary>
    internal void AddImageBeside(Bitmap picture)
    {
        FinishTyping();
        using (picture)
        using (var full = RenderEditorImage())
        {
            int width = Math.Max(1, (int)Math.Round(picture.Width * (double)full.Height / picture.Height)), gap = Math.Max(8, full.Width / 60);
            var next = new Bitmap(Math.Min(MaxEditorEdge, full.Width + gap + width), full.Height, PixelFormat.Format32bppArgb);
            using var scaled = Scale(picture, new Size(width, full.Height));
            using (var g = Graphics.FromImage(next))
            {
                g.Clear(Color.White);
                g.DrawImage(full, new Rectangle(0, 0, full.Width, full.Height));
                g.DrawImage(scaled, new Rectangle(full.Width + gap, 0, width, full.Height));
            }

            ReplaceEditorImage(next);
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
        if (GetSelectedDrawing() is ImageAnnotation image)
            ReplaceSelectedDrawing(image with { Opacity = image.Opacity < 1f ? 1f : 0.5f });
    }

    private static void Add(Bitmap? picture, Action<Bitmap> how)
    {
        if (picture is not null)
            how(picture);
    }

    private void ShowTurnMenu(Control button) => ShowEditorMenu(button,
        ("Rotate right", "Ctrl+R", () => TurnEditorImage(RotateFlipType.Rotate90FlipNone)),
        ("Rotate left", "Ctrl+Shift+R", () => TurnEditorImage(RotateFlipType.Rotate270FlipNone)),
        ("Flip sideways", null, () => TurnEditorImage(RotateFlipType.RotateNoneFlipX)),
        ("Flip upside down", null, () => TurnEditorImage(RotateFlipType.RotateNoneFlipY)));

    private void ShowEditorMenu(Control button, params (string Label, string? Shortcut, Action Action)[] items)
    {
        _editorMenu?.Dispose();
        _editorMenu = WindowsMenuRenderer.Create(showImages: false);
        foreach (var (label, shortcut, action) in items)
        {
            var item = WindowsMenuRenderer.Item(LocalizationService.Translate(label), shortcut);
            item.Enabled = action != ToggleSeeThrough || GetSelectedDrawing() is ImageAnnotation;
            item.Click += (_, _) => AfterEditorButton(action);
            _editorMenu.Items.Add(item);
        }

        WindowsMenuRenderer.NormalizeItemWidths(_editorMenu);
        _editorMenu.Show(button, new Point(0, 0), ToolStripDropDownDirection.AboveRight);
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
