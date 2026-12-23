using System.IO;
using System.Windows;
using System.Windows.Interop;
using Windows.ApplicationModel.DataTransfer;
using Windows.Storage;
using Windows.Storage.Streams;

namespace OddSnap.Services;

/// <summary>Opens the Windows share window (Nearby Sharing, Mail, Phone Link, other apps) for a file.</summary>
internal static class ShareService
{
    private static readonly Lazy<bool> Supported = new(() =>
    {
        try { return DataTransferManager.IsSupported(); }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("share.supported", ex.Message, ex);
            return false;
        }
    });

    public static bool IsSupported => Supported.Value;

    /// <param name="monitor">The share window opens in the middle of this area, in screen pixels.</param>
    public static void Show(string path, System.Drawing.Rectangle monitor)
    {
        // The share window belongs to whichever window asked for it. The preview goes away on its own,
        // so ask from an invisible one that stays until sharing is done.
        var host = new Window
        {
            Width = 1,
            Height = 1,
            WindowStyle = WindowStyle.None,
            AllowsTransparency = true,
            Background = System.Windows.Media.Brushes.Transparent,
            ShowInTaskbar = false,
            Title = LocalizationService.Translate("Share"),
        };
        var room = UI.WindowPlacement.MoveTo(host, monitor);
        host.Left = room.Left + room.Width / 2;
        host.Top = room.Top + room.Height / 2;
        host.Show();
        try
        {
            host.Activate();
            var hwnd = new WindowInteropHelper(host).Handle;
            DataTransferManagerInterop.GetForWindow(hwnd).DataRequested += (_, args) => FillAsync(args.Request, path, host);
            DataTransferManagerInterop.ShowShareUIForWindow(hwnd);
        }
        catch
        {
            host.Close();
            throw;
        }
    }

    private static async void FillAsync(DataRequest request, string path, Window host)
    {
        var deferral = request.GetDeferral();
        try
        {
            var file = await StorageFile.GetFileFromPathAsync(Path.GetFullPath(path));
            request.Data.Properties.Title = file.Name;
            request.Data.SetStorageItems([file]);
            if (file.ContentType.StartsWith("image/", StringComparison.OrdinalIgnoreCase))
                request.Data.SetBitmap(RandomAccessStreamReference.CreateFromFile(file));
            request.Data.ShareCompleted += (_, _) => host.Dispatcher.BeginInvoke(host.Close);
            request.Data.ShareCanceled += (_, _) => host.Dispatcher.BeginInvoke(host.Close);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("share.data", ex.Message, ex);
            request.FailWithDisplayText(LocalizationService.Translate("The saved file is no longer on disk."));
            _ = host.Dispatcher.BeginInvoke(host.Close);
        }
        finally
        {
            deferral.Complete();
        }
    }
}
