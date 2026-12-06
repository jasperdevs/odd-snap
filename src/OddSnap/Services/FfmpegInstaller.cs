using System.Diagnostics;
using OddSnap.Capture;
using OddSnap.UI;

namespace OddSnap.Services;

/// <summary>
/// Installs FFmpeg for video recording through winget, which ships with Windows and checks the download.
/// It lands in the user's own folder, so no administrator prompt is needed.
/// </summary>
internal static class FfmpegInstaller
{
    private const string PackageId = "Gyan.FFmpeg.Essentials";
    private const string ManualDownloadUrl = "https://ffmpeg.org/download.html";
    private static readonly TimeSpan Timeout = TimeSpan.FromMinutes(15);
    private static int _installing;

    public static bool IsInstalling => Volatile.Read(ref _installing) != 0;

    /// <summary>Raised on any thread when an install starts or ends.</summary>
    public static event Action? Changed;

    internal static IReadOnlyList<string> Arguments =>
    [
        "install", "--id", PackageId, "--exact", "--source", "winget", "--scope", "user", "--silent",
        "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"
    ];

    /// <summary>Installs in the background and reports the result in a toast.</summary>
    public static async Task InstallAsync()
    {
        if (Interlocked.Exchange(ref _installing, 1) != 0)
            return;

        Changed?.Invoke();
        ToastWindow.Show("Installing FFmpeg", "This can take a minute. You can keep working.");
        ProcessRunResult result;
        bool installed;
        try
        {
            using var timeout = new CancellationTokenSource(Timeout);
            result = await ProcessRunner.RunAsync("winget", Arguments, timeout.Token);
            installed = await Task.Run(() => VideoRecorder.FindFfmpeg() is not null);
        }
        catch (OperationCanceledException)
        {
            result = new ProcessRunResult(-1, "", "Timed out.");
            installed = false;
        }
        finally
        {
            Volatile.Write(ref _installing, 0);
            Changed?.Invoke();
        }

        if (installed)
        {
            ToastWindow.Show("FFmpeg is ready", "You can record MP4, WebM and MKV now.");
            return;
        }

        AppDiagnostics.LogWarning("ffmpeg.install", $"winget exit={result.ExitCode} {result.StdErr} {result.StdOut}");
        ToastWindow.ShowActionable(
            "FFmpeg was not installed",
            "Windows could not install it. You can download it yourself instead.",
            "Open download page",
            () => Process.Start(new ProcessStartInfo(ManualDownloadUrl) { UseShellExecute = true }),
            warning: false);
    }
}
