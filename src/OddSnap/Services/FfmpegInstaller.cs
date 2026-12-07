using System.Diagnostics;
using OddSnap.Capture;
using OddSnap.UI;

namespace OddSnap.Services;

/// <summary>
/// Installs and updates FFmpeg for video recording through winget, which ships with Windows and checks the download.
/// It lands in the user's own folder, so no administrator prompt is needed.
/// </summary>
internal static class FfmpegInstaller
{
    private const string PackageId = "Gyan.FFmpeg.Essentials";
    private const string ManualDownloadUrl = "https://ffmpeg.org/download.html";
    private static readonly TimeSpan Timeout = TimeSpan.FromMinutes(15);
    private static int _installing;
    private static bool _updating;
    private static CancellationTokenSource? _cancellation;
    private static long _startedAt;

    public static bool IsInstalling => Volatile.Read(ref _installing) != 0;
    public static bool IsUpdating => IsInstalling && Volatile.Read(ref _updating);

    public static void Cancel()
    {
        // Cancel takes the place of Install, so ignore the second half of a double-click.
        if (Environment.TickCount64 - Volatile.Read(ref _startedAt) < 700)
            return;

        try { Volatile.Read(ref _cancellation)?.Cancel(); }
        catch (ObjectDisposedException) { } // it finished just now
    }

    /// <summary>Raised on any thread when an install starts or ends.</summary>
    public static event Action? Changed;

    /// <summary>Installs in the background and reports the result in a toast.</summary>
    public static Task InstallAsync() => RunAsync(update: null);

    /// <param name="packageId">The package FFmpeg was installed as, which is not always the one OddSnap installs.</param>
    public static Task UpdateAsync(string packageId) => RunAsync(packageId);

    private static async Task RunAsync(string? update)
    {
        if (Interlocked.Exchange(ref _installing, 1) != 0)
            return;

        Volatile.Write(ref _updating, update is not null);

        using var cancellation = new CancellationTokenSource();
        Volatile.Write(ref _startedAt, Environment.TickCount64);
        Volatile.Write(ref _cancellation, cancellation);
        Changed?.Invoke();
        ToastWindow.Show(update is null ? "Installing FFmpeg" : "Updating FFmpeg", "This can take a minute. You can keep working.");
        ProcessRunResult result;
        bool installed;
        try
        {
            using var timeout = CancellationTokenSource.CreateLinkedTokenSource(cancellation.Token);
            timeout.CancelAfter(Timeout);
            result = await WingetPackages.RunAsync(update is null ? WingetPackages.InstallArguments(PackageId) : WingetPackages.UpdateArguments(update), timeout.Token);
            installed = (update is null || result.ExitCode == 0) && await Task.Run(() => VideoRecorder.FindFfmpeg() is not null);
        }
        catch (OperationCanceledException)
        {
            result = new ProcessRunResult(-1, "", "Timed out.");
            installed = false;
        }
        finally
        {
            Volatile.Write(ref _cancellation, null);
            Volatile.Write(ref _installing, 0);
            Changed?.Invoke();
        }

        if (cancellation.IsCancellationRequested && !installed)
            return;

        if (installed)
        {
            ToastWindow.Show("FFmpeg is ready", update is null ? "You can record MP4, WebM and MKV now." : "It is up to date.");
            return;
        }

        AppDiagnostics.LogWarning("ffmpeg.install", $"winget exit={result.ExitCode} {result.StdErr} {result.StdOut}");
        ToastWindow.ShowActionable(
            update is null ? "FFmpeg was not installed" : "FFmpeg was not updated",
            update is null ? "Windows could not install it. You can download it yourself instead." : "Windows could not update it. You can download it yourself instead.",
            "Open download page",
            () => Process.Start(new ProcessStartInfo(ManualDownloadUrl) { UseShellExecute = true }),
            warning: false);
    }
}
