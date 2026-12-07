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
        try
        {
            if (DrawingStore.Load(path) is { } document)
                OpenImageEditor(document.Picture, path, document);
            else
                OpenImageEditor(BitmapPerf.LoadDetached(path), path);
        }
        catch (Exception ex)
        {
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
            editor.AnnotationStrokeShadow = settings.AnnotationStrokeShadow;
            editor.SetEnabledTools(settings.EnabledTools);
            editor.SetShowToolNumberBadges(settings.ShowToolNumberBadges);
            editor.ApplyAnnotationPreferences(settings.Annotation);

            editor.ConfirmDiscard = answer =>
            {
                if (!TryPostToAppDispatcher(() => answer(ThemedConfirmDialog.Confirm(
                        null,
                        LocalizationService.Translate("Discard changes?"),
                        LocalizationService.Translate("Your changes to this image have not been saved."),
                        LocalizationService.Translate("Discard"),
                        LocalizationService.Translate("Cancel"))), DispatcherPriority.Normal, "editor.confirm-discard-post"))
                    answer(true);
            };
            editor.ChooseBackdrop = (picture, look, answer) =>
            {
                if (!TryPostToAppDispatcher(() => answer(AskForBackdrop(picture, look)), DispatcherPriority.Normal, "editor.backdrop-post"))
                    answer(default);
            };
            editor.CopyRequested = picture =>
            {
                if (!TryPostToAppDispatcher(() => CopyFromEditor(picture), DispatcherPriority.Normal, "editor.copy-post"))
                    picture.Dispose();
            };
            editor.PrintRequested = picture =>
            {
                if (!TryPostToAppDispatcher(() => PrintService.Print(picture), DispatcherPriority.Normal, "editor.print-post"))
                    picture.Dispose();
            };
            editor.ChooseSize = (size, answer) =>
            {
                if (!TryPostToAppDispatcher(() =>
                {
                    var window = new ResizeWindow(size);
                    window.ShowDialog();
                    answer(window.Result);
                }, DispatcherPriority.Normal, "editor.resize-post"))
                    answer(null);
            };
            editor.PinRequested = picture =>
            {
                if (!TryPostToAppDispatcher(() => PinCapture(picture), DispatcherPriority.Normal, "editor.pin-post"))
                    picture.Dispose();
            };
            if (originalPath is not null && document?.Original is not null)
                editor.RestoreRequested = () => TryPostToAppDispatcher(() => RestoreOriginal(originalPath), DispatcherPriority.Normal, "editor.restore-post");
            var opened = editor;
            editor.EditorSaved += saved =>
            {
                if (!TryPostToAppDispatcher(() =>
                {
                    bool replace = opened.CanSaveCopy && !saved.AsCopy;
                    saved.Document.Original = replace && !saved.BlackedOut ? document?.Original ?? ReadOriginal(originalPath!) : null;
                    // A saved capture already got its background, if it was meant to have one.
                    HandleCaptureResult(saved.Picture, addBackdrop: originalPath is null && saved.Document.Backdrop is null, document: saved.Document, replace: replace ? originalPath : null);
                    if (!replace && saved.BlackedOut && originalPath is not null)
                        OfferToDeleteOriginal(originalPath);
                }, DispatcherPriority.Normal, "editor.saved-post"))
                {
                    saved.Picture.Dispose();
                    saved.Document.Dispose();
                }
            };
            editor.FormClosed += (_, _) =>
            {
                SaveAnnotationPreferences(opened.GetAnnotationPreferences());
                _ = TryPostToAppDispatcher(ScheduleIdleMemoryTrim, DispatcherPriority.Background, "editor.closed-post");
            };
            editor.Show();
        }
        catch (Exception ex)
        {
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
            DrawingStore.Delete(path);
            System.IO.File.WriteAllBytes(path, original.File);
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

    /// <summary>Takes ownership of <paramref name="picture"/>.</summary>
    private RegionOverlayForm.BackdropChoice AskForBackdrop(Bitmap picture, BackdropStyle? current)
    {
        using (picture)
        {
            var settings = _settingsService!.Settings;
            var window = new BackdropWindow(picture, current ?? settings.Backdrop, "Apply", canRemove: current is not null);
            window.ShowDialog();
            if (window.Removed)
                return new(null, Remove: true);
            if (!window.Accepted)
                return default;

            settings.Backdrop = window.Look;
            _settingsService.Save();
            return new(window.Look, Remove: false);
        }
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
