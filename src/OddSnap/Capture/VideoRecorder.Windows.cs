using System.Collections.Concurrent;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.Globalization;
using System.IO;
using NAudio.Wave;
using OddSnap.Helpers;
using OddSnap.Services;

namespace OddSnap.Capture;

public sealed partial class VideoRecorder
{
    private static string? ResolveFfmpegPath()
    {
        foreach (var candidate in GetFfmpegCandidates())
        {
            if (File.Exists(candidate))
                return candidate;
        }

        // Check PATH
        try
        {
            var result = RunProcessWithLimitedOutput("where", "ffmpeg.exe", timeoutMs: 3_000, captureStdOut: true);
            var output = result.StdOut.Trim();
            if (!result.TimedOut &&
                result.ExitCode == 0 &&
                !string.IsNullOrEmpty(output) &&
                File.Exists(output.Split('\n')[0].Trim()))
            {
                return output.Split('\n')[0].Trim();
            }
        }
        catch { }

        return null;
    }

    private static IEnumerable<string> GetFfmpegCandidates()
    {
        yield return Path.Combine(AppContext.BaseDirectory, "ffmpeg.exe");
        yield return Path.Combine(Services.AppStoragePaths.DataDirectory, "ffmpeg.exe");

        foreach (var pathEntry in GetPathEntries())
            yield return Path.Combine(pathEntry, "ffmpeg.exe");

        var localAppData = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        if (!string.IsNullOrWhiteSpace(localAppData))
        {
            var wingetPackages = Path.Combine(localAppData, "Microsoft", "WinGet", "Packages");
            foreach (var ffmpeg in FindFfmpegInDirectoryTree(wingetPackages))
                yield return ffmpeg;

            yield return Path.Combine(localAppData, "Microsoft", "WinGet", "Links", "ffmpeg.exe");
            yield return Path.Combine(localAppData, "Programs", "FFmpeg", "bin", "ffmpeg.exe");
            yield return Path.Combine(localAppData, "scoop", "shims", "ffmpeg.exe");
        }

        var programFiles = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
        if (!string.IsNullOrWhiteSpace(programFiles))
            yield return Path.Combine(programFiles, "ffmpeg", "bin", "ffmpeg.exe");

        var chocolateyInstall = Environment.GetEnvironmentVariable("ChocolateyInstall");
        if (!string.IsNullOrWhiteSpace(chocolateyInstall))
            yield return Path.Combine(chocolateyInstall, "bin", "ffmpeg.exe");
    }

    private static IEnumerable<string> GetPathEntries()
    {
        var path = Environment.GetEnvironmentVariable("PATH");
        if (string.IsNullOrWhiteSpace(path))
            yield break;

        foreach (var entry in path.Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries))
        {
            if (!string.IsNullOrWhiteSpace(entry))
                yield return entry;
        }
    }

    private static IEnumerable<string> FindFfmpegInDirectoryTree(string root)
    {
        if (string.IsNullOrWhiteSpace(root) || !Directory.Exists(root))
            yield break;

        IEnumerable<string> matches;
        try
        {
            matches = Directory.EnumerateFiles(root, "ffmpeg.exe", SearchOption.AllDirectories).ToArray();
        }
        catch
        {
            yield break;
        }

        foreach (var match in matches)
            yield return match;
    }
}
