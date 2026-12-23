using System.Drawing;
using System.Windows.Threading;
using OddSnap.Capture;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;
using OddSnap.UI;

namespace OddSnap;

/// <summary>
/// Opens captures in the editor window. Saving replaces the file it came from, or makes a new one when asked to. The
/// editor does not get in the way of taking screenshots, and several can be open.
/// </summary>
public partial class App
{
    /// <summary>Opens a saved capture in the editor.</summary>
    internal void OpenImageEditor(string path)
    {
        // Not there yet when this is the second click of a double click.
        if (!_openImageEditors.TryAdd(path, null))
        {
            ShowOpenImageEditor(path);
            return;
        }

        try
        {
            if (DrawingStore.Load(path) is { } document)
                OpenImageEditor(document.Picture, path, document);
            else
                OpenImageEditor(BitmapPerf.LoadDetached(path), path);
        }
        catch (Exception ex)
        {
            _openImageEditors.TryRemove(path, out _);
            ToastWindow.ShowError("Edit failed", $"OddSnap could not open this image.\n{ex.Message}");
        }
    }

    /// <summary>Opens an image in the editor. Takes ownership of <paramref name="image"/>.</summary>
    /// <param name="originalPath">The saved capture it came from, if any.</param>
    /// <param name="document">The picture with its drawings apart. <paramref name="image"/> is its picture.</param>
    internal void OpenImageEditor(Bitmap image, string? originalPath = null, DrawingDocument? document = null)
    {
        try
        {
            CaptureOverlayThread.Post(() => ShowImageEditor(image, originalPath, document));
        }
        catch (Exception ex)
        {
            image.Dispose();
            if (originalPath is not null)
                _openImageEditors.TryRemove(originalPath, out _);
            ShowEditorFailed(ex);
        }
    }

    private void ShowImageEditor(Bitmap image, string? originalPath, DrawingDocument? document)
    {
        RegionOverlayForm? editor = null;
        try
        {
            Theme.Refresh();
            var settings = _settingsService!.Settings;
            UiChrome.SetUiScale(settings.UiScale);
            var workingArea = System.Windows.Forms.Screen.FromPoint(System.Windows.Forms.Cursor.Position).WorkingArea;
            editor = document is null ? RegionOverlayForm.CreateEditor(image, workingArea) : RegionOverlayForm.CreateEditor(document, workingArea);
            editor.CanSaveCopy = originalPath is not null && CaptureOutputService.CanReplace(originalPath);
            editor.SmoothFreehand = settings.SmoothFreehand;
            editor.AnnotationStrokeShadow = settings.AnnotationStrokeShadow;
            editor.SetEnabledTools(settings.EnabledTools);
            editor.SetShowToolNumberBadges(settings.ShowToolNumberBadges);
            editor.ApplyAnnotationPreferences(settings.Annotation);

            var opened = editor;
            editor.ConfirmDiscard = answer =>
            {
                if (!AskAbove(opened, () => ThemedConfirmDialog.Create("Discard changes?", "Your changes to this image have not been saved.", "Discard", "Cancel"), dialog => dialog.Confirmed, answer))
                    answer(true);
            };
            editor.ChooseBackdrop = (picture, look, answer) =>
            {
                if (!AskAbove(opened, () => CreateBackdropWindow(picture, look), ReadBackdropChoice, answer))
                {
                    picture.Dispose();
                    answer(default);
                }
            };
            editor.CopyRequested = picture =>
            {
                if (!TryPostToAppDispatcher(() => CopyFromEditor(picture), DispatcherPriority.Normal, "editor.copy-post"))
                    picture.Dispose();
            };
            editor.PdfRequested = picture =>
            {
                // On this thread, so the dialog belongs to the editor.
                using (picture)
                    SaveAsPdf(picture, originalPath, opened);
            };
            editor.PrintRequested = picture =>
            {
                // On this thread, so the Windows dialog can belong to the editor.
                try
                {
                    PrintService.Print(picture, opened);
                }
                catch (Exception ex)
                {
                    AppDiagnostics.LogError("print.open", ex);
                    ToastWindow.ShowError("Printing failed", ex.Message);
                }
            };
            editor.ChooseSize = (size, answer) =>
            {
                if (!AskAbove(opened, () => new ResizeWindow(size), window => window.Result, answer))
                    answer(null);
            };
            editor.PinRequested = picture =>
            {
                if (!TryPostToAppDispatcher(() => PinCapture(picture), DispatcherPriority.Normal, "editor.pin-post"))
                    picture.Dispose();
            };
            if (originalPath is not null && document?.Original is not null)
                editor.RestoreRequested = () => TryPostToAppDispatcher(() => RestoreOriginal(originalPath), DispatcherPriority.Normal, "editor.restore-post");
            editor.EditorSaved += saved =>
            {
                if (!TryPostToAppDispatcher(() =>
                {
                    bool replace = opened.CanSaveCopy && !saved.AsCopy;
                    saved.Document.Original = replace && !saved.BlackedOut ? document?.Original ?? ReadOriginal(originalPath!) : null;
                    // A saved capture already got its background, if it was meant to have one.
                    HandleCaptureResult(saved.Picture, addBackdrop: originalPath is null && saved.Document.Backdrop is null, document: saved.Document, replace: replace ? originalPath : null, finished: success =>
                    {
                        opened.FinishSaving(success);
                        if (success && !replace && saved.BlackedOut && originalPath is not null)
                            _ = TryPostToAppDispatcher(() => OfferToDeleteOriginal(originalPath), DispatcherPriority.Background, "editor.offer-delete-post");
                    });
                }, DispatcherPriority.Normal, "editor.saved-post"))
                {
                    saved.Picture.Dispose();
                    saved.Document.Dispose();
                    opened.FinishSaving(false);
                }
            };
            if (originalPath is not null)
                _openImageEditors[originalPath] = opened;
            _editors[opened] = true;
            editor.FormClosed += (_, _) =>
            {
                _editors.TryRemove(opened, out _);
                if (originalPath is not null)
                    _openImageEditors.TryRemove(new(originalPath, opened));
                SaveAnnotationPreferences(opened);
                _ = TryPostToAppDispatcher(ScheduleIdleMemoryTrim, DispatcherPriority.Background, "editor.closed-post");
            };
            editor.Show();
        }
        catch (Exception ex)
        {
            if (originalPath is not null)
                _openImageEditors.TryRemove(originalPath, out _);
            if (editor is null)
                image.Dispose();
            else
                editor.Dispose();
            _ = TryPostToAppDispatcher(() => ShowEditorFailed(ex), DispatcherPriority.Normal, "editor.failed-post");
        }
    }

    private static (byte[], string)? ReadOriginal(string path)
    {
        try
        {
            return (System.IO.File.ReadAllBytes(path), System.IO.Path.GetExtension(path));
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException)
        {
            return null;
        }
    }

    /// <summary>Puts back the file as it was before it was first edited.</summary>
    internal void RestoreOriginal(string path)
    {
        using var document = DrawingStore.Load(path);
        if (document?.Original is not { } original)
            return;

        try
        {
            var drawings = DrawingStore.FilesFor(path);
            System.IO.File.WriteAllBytes(path + ".tmp", original.File);
            System.IO.File.Move(path + ".tmp", path, overwrite: true);
            DrawingStore.DeleteFiles(drawings);
            using var picture = BitmapPerf.LoadDetached(path);
            SettingsMediaCache.ForgetThumb(path);
            if (_settingsService!.Settings.SaveHistory)
                EnsureHistoryService().TrackExistingCapture(path, picture.Width, picture.Height);
            ToastWindow.Show("Original restored", System.IO.Path.GetFileName(path), path);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("editor.restore-original", ex);
            ToastWindow.ShowError("Restore failed", ex.Message);
        }
    }

    /// <param name="name">A file it came from, for the suggested name.</param>
    private void SaveAsPdf(Bitmap picture, string? name, System.Windows.Forms.IWin32Window owner)
    {
        var settings = _settingsService!.Settings;
        using var dialog = new System.Windows.Forms.SaveFileDialog
        {
            Filter = "PDF|*.pdf",
            InitialDirectory = name is null ? settings.SaveDirectory : System.IO.Path.GetDirectoryName(name),
            FileName = name is null
                ? Helpers.FileNameTemplate.Format(settings.FileNameTemplate, picture.Width, picture.Height, null) + ".pdf"
                : System.IO.Path.GetFileNameWithoutExtension(name) + ".pdf",
            OverwritePrompt = true,
        };
        if (dialog.ShowDialog(owner) != System.Windows.Forms.DialogResult.OK)
            return;

        try
        {
            PdfWriter.Save(picture, dialog.FileName);
            var saved = dialog.FileName;
            TryPostToAppDispatcher(() => ToastWindow.Show("Saved", System.IO.Path.GetFileName(saved), saved), DispatcherPriority.Normal, "editor.pdf-saved-post");
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("editor.pdf", ex);
            TryPostToAppDispatcher(() => ToastWindow.ShowError("Save failed", ex.Message), DispatcherPriority.Normal, "editor.pdf-failed-post");
        }
    }

    /// <summary>From the preview, where nothing has to be asked: the PDF goes next to the picture.</summary>
    /// <param name="picture">Is disposed here.</param>
    internal async Task SaveCaptureAsPdfAsync(Bitmap picture, string? savedPath)
    {
        using (picture)
        {
            try
            {
                var settings = _settingsService!.Settings;
                string name = savedPath is null
                    ? FileNameTemplate.Format(settings.FileNameTemplate, picture.Width, picture.Height, null)
                    : System.IO.Path.GetFileNameWithoutExtension(savedPath);
                string path = savedPath is null
                    ? CaptureSavePath.BuildAvailablePath(settings.SaveDirectory, name + ".pdf", settings.SaveInMonthlyFolders)
                    : CaptureSavePath.GetAvailablePath(System.IO.Path.Combine(System.IO.Path.GetDirectoryName(savedPath)!, name + ".pdf"));
                await Task.Run(() =>
                {
                    System.IO.Directory.CreateDirectory(System.IO.Path.GetDirectoryName(path)!);
                    PdfWriter.Save(picture, path);
                });
                ToastWindow.Show("Saved", System.IO.Path.GetFileName(path), path);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("toast.pdf", ex);
                ToastWindow.ShowError("Save failed", ex.Message);
            }
        }
    }

    internal static void PrintCapture(string path)
    {
        try
        {
            PrintService.Print(BitmapPerf.LoadDetached(path));
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("print.open", ex);
            ToastWindow.ShowError("Printing failed", ex.Message);
        }
    }

    private static void CopyFromEditor(Bitmap picture)
    {
        using (picture)
        {
            try
            {
                ClipboardService.CopyToClipboard(picture);
                ToastWindow.Show("Copied", "");
            }
            catch (Exception ex)
            {
                ToastWindow.ShowError("Copy failed", ex.Message);
            }
        }
    }

    /// <summary>
    /// Asks something in a window that belongs to the editor. Without that it can open behind the editor, which waits for
    /// the answer and looks broken.
    /// </summary>
    /// <remarks>Not a modal dialog: those would also block the questions of other editors.</remarks>
    /// <returns>False when the app is closing. Otherwise there is always an answer.</returns>
    private bool AskAbove<TWindow, TAnswer>(System.Windows.Forms.Form editor, Func<TWindow> create, Func<TWindow, TAnswer> read, Action<TAnswer> answer)
        where TWindow : System.Windows.Window
    {
        var owner = editor.Handle;
        return TryPostToAppDispatcher(() =>
        {
            TWindow? window = null;
            try
            {
                window = create();
                new System.Windows.Interop.WindowInteropHelper(window).Owner = owner;
                // Windows goes back to the editor when this closes, but only if it accepts input by then.
                window.Closing += (_, _) => Native.User32.EnableWindow(owner, true);
                window.Closed += (_, _) => answer(read(window));
                window.Show();
                window.Activate();
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("editor.ask", ex);
                ToastWindow.ShowError("Something went wrong", ex.Message);
                if (window is { IsLoaded: true })
                    window.Close();
                else
                    answer(default!);
            }
        }, DispatcherPriority.Normal, "editor.ask-post");
    }

    /// <summary>Takes ownership of <paramref name="picture"/>.</summary>
    private BackdropWindow CreateBackdropWindow(Bitmap picture, BackdropStyle? current)
    {
        var settings = _settingsService!.Settings;
        using (picture)
            return new BackdropWindow(picture, current ?? settings.Backdrop, "Apply", canRemove: current is not null,
                forEveryScreenshot: settings.AddBackdrop && (current is null || current == settings.Backdrop));
    }

    private RegionOverlayForm.BackdropChoice ReadBackdropChoice(BackdropWindow window)
    {
        if (window.Removed)
            return new(null, Remove: true);
        if (!window.Accepted)
            return default;

        _settingsService!.Settings.RememberBackdrop(window.Look, window.ForEveryScreenshot, window.WasForEveryScreenshot);
        _settingsService.Save();
        return new(window.Look, Remove: false);
    }

    /// <summary>The edited capture is a new file, so the one it came from still shows what was blacked out.</summary>
    private void OfferToDeleteOriginal(string path)
    {
        var history = EnsureHistoryService();
        var entry = history.ImageEntries.FirstOrDefault(candidate => string.Equals(candidate.FilePath, path, StringComparison.OrdinalIgnoreCase));
        if (entry is null || !ThemedConfirmDialog.Confirm(
                null,
                LocalizationService.Translate("Delete the original too?"),
                LocalizationService.Translate("It still shows what you blacked out."),
                LocalizationService.Translate("Delete"),
                LocalizationService.Translate("Keep")))
            return;

        try
        {
            history.DeleteEntry(entry);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("editor.delete-original", ex.Message, ex);
            ToastWindow.ShowError("Delete failed", "The original could not be deleted. You can delete it in History.");
        }
    }

    private void ShowEditorFailed(Exception ex)
        => ShowCaptureProcessingFailed("Edit failed", "OddSnap could not open the editor. Try again.", ex.Message);
}
