using System.Drawing;
using System.Windows.Threading;
using OddSnap.Capture;
using OddSnap.Helpers;
using OddSnap.Services;
using OddSnap.UI;

namespace OddSnap;

/// <summary>
/// Opens saved captures in the editor window. Saving there makes a new capture. The editor does not get in
/// the way of taking screenshots, and several can be open.
/// </summary>
public partial class App
{
    /// <summary>Opens a saved capture in the editor.</summary>
    internal void OpenImageEditor(string path)
    {
        Bitmap image;
        try
        {
            image = BitmapPerf.LoadDetached(path);
        }
        catch (Exception ex)
        {
            ToastWindow.ShowError("Edit failed", $"OddSnap could not open this image.\n{ex.Message}");
            return;
        }

        OpenImageEditor(image, path);
    }

    /// <summary>Opens an image in the editor. Takes ownership of <paramref name="image"/>.</summary>
    /// <param name="originalPath">The saved capture it came from, if any.</param>
    internal void OpenImageEditor(Bitmap image, string? originalPath = null)
    {
        try
        {
            CaptureOverlayThread.Post(() => ShowImageEditor(image, originalPath));
        }
        catch (Exception ex)
        {
            image.Dispose();
            ShowEditorFailed(ex);
        }
    }

    private void ShowImageEditor(Bitmap image, string? originalPath)
    {
        RegionOverlayForm? editor = null;
        try
        {
            Theme.Refresh();
            var settings = _settingsService!.Settings;
            UiChrome.SetUiScale(settings.UiScale);
            editor = RegionOverlayForm.CreateEditor(image, System.Windows.Forms.Screen.FromPoint(System.Windows.Forms.Cursor.Position).WorkingArea);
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
            editor.ChooseBackdrop = (picture, answer) =>
            {
                if (!TryPostToAppDispatcher(() => answer(AskForBackdrop(picture)), DispatcherPriority.Normal, "editor.backdrop-post"))
                    answer(null);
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
            var opened = editor;
            editor.EditorSaved += (result, blackedOut) =>
            {
                if (!TryPostToAppDispatcher(() =>
                {
                    // A saved capture already got its background, if it was meant to have one.
                    HandleCaptureResult(result, addBackdrop: originalPath is null && !opened.HasBackdrop);
                    if (blackedOut && originalPath is not null)
                        OfferToDeleteOriginal(originalPath);
                }, DispatcherPriority.Normal, "editor.saved-post"))
                    result.Dispose();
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

    /// <summary>Takes ownership of <paramref name="picture"/>. Null when cancelled.</summary>
    private Bitmap? AskForBackdrop(Bitmap picture)
    {
        using (picture)
        {
            var settings = _settingsService!.Settings;
            var window = new BackdropWindow(picture, settings.Backdrop, "Apply");
            window.ShowDialog();
            if (!window.Accepted)
                return null;

            settings.Backdrop = window.Look;
            _settingsService.Save();
            return BackdropRenderer.Render(picture, window.Look);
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
