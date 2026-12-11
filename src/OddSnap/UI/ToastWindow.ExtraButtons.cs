using System.Drawing;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using OddSnap.Helpers;
using OddSnap.Services;

namespace OddSnap.UI;

/// <summary>The preview buttons that are off until someone turns them on.</summary>
public partial class ToastWindow
{
    private (Border Button, System.Windows.Controls.Image Icon, ToastButtonKind Kind)[] _extraButtons = [];

    private void CreateExtraButtons()
    {
        if (_extraButtons.Length > 0)
            return;

        var area = (System.Windows.Controls.Panel)DeleteBtn.Parent;
        _extraButtons = ToastButtonLayout.Extras.Select(kind =>
        {
            var icon = new System.Windows.Controls.Image { Width = 20, Height = 20, Stretch = System.Windows.Media.Stretch.Uniform, HorizontalAlignment = System.Windows.HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
            System.Windows.Media.RenderOptions.SetBitmapScalingMode(icon, System.Windows.Media.BitmapScalingMode.HighQuality);
            var button = new Controls.ButtonBorder { Width = 32, Height = 32, CornerRadius = new CornerRadius(4), Focusable = true, Opacity = 0, Visibility = Visibility.Collapsed, Child = icon };
            button.MouseLeftButtonDown += (sender, e) =>
            {
                e.Handled = true;
                if (CanActivateMouseControl(sender))
                    RunExtraButton(kind);
            };
            button.KeyDown += (sender, e) =>
            {
                if (!CanActivateKeyboardControl(sender, e))
                    return;
                e.Handled = true;
                RunExtraButton(kind);
            };
            area.Children.Add(button);
            return ((Border)button, icon, kind);
        }).ToArray();
    }

    private bool CanUseExtraButton(ToastButtonKind kind) => kind switch
    {
        ToastButtonKind.Upload or ToastButtonKind.Folder or ToastButtonKind.Smaller or ToastButtonKind.CopyPath => HasSavedFileOnDisk(),
        ToastButtonKind.CopyText or ToastButtonKind.Print or ToastButtonKind.Pdf => !IsRecordingFile(_savedFilePath),
        _ => true,
    };

    private void RunExtraButton(ToastButtonKind kind)
    {
        if (System.Windows.Application.Current is not App app || _previewBitmap is null || !CanUseExtraButton(kind))
            return;

        switch (kind)
        {
            case ToastButtonKind.Upload:
                app.UploadCapture(_savedFilePath!);
                CloseToast();
                break;
            case ToastButtonKind.Folder:
                OpenFileLocation(_savedFilePath);
                break;
            case ToastButtonKind.CopyText:
                app.CopyTextOf(LoadFullSize());
                break;
            case ToastButtonKind.Print:
                PrintService.Print(LoadFullSize());
                break;
            case ToastButtonKind.Pdf:
                _ = app.SaveCaptureAsPdfAsync(LoadFullSize(), HasSavedFileOnDisk() ? _savedFilePath : null);
                break;
            case ToastButtonKind.Smaller:
                app.MakeSmaller(_savedFilePath!);
                CloseToast();
                break;
            case ToastButtonKind.CopyPath:
                try
                {
                    ClipboardService.CopyTextToClipboard(_savedFilePath!);
                    Show("Path copied", _savedFilePath!);
                }
                catch (Exception ex)
                {
                    ShowError("Copy failed", ex.Message);
                }

                break;
        }
    }

    /// <summary>The saved file, because the preview may have been made smaller.</summary>
    private Bitmap LoadFullSize()
    {
        try
        {
            if (HasSavedFileOnDisk())
                return BitmapPerf.LoadDetached(_savedFilePath!);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("toast.full-size", ex.Message, ex);
        }

        return new Bitmap(_previewBitmap!);
    }
}
