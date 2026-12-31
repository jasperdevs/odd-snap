using System.Diagnostics;
using System.Globalization;
using System.IO;
using OddSnap.Capture;

namespace OddSnap.Services;

/// <summary>Cuts the start and end off finished recordings.</summary>
internal static class RecordingTrimmer
{
    /// <summary>Less than this is not worth calling a recording, so automatic trimming leaves those alone.</summary>
    private static readonly TimeSpan ShortestResult = TimeSpan.FromSeconds(0.5);

    private static readonly TimeSpan ReplacePatience = TimeSpan.FromSeconds(5);

    /// <summary>What to keep after cutting the given amounts, or null when too little would be left.</summary>
    internal static (TimeSpan Start, TimeSpan Length)? GetAutomaticRange(TimeSpan duration, double startSeconds, double endSeconds)
    {
        var start = TimeSpan.FromSeconds(Math.Max(0, startSeconds));
        var length = duration - start - TimeSpan.FromSeconds(Math.Max(0, endSeconds));
        return length >= ShortestResult && length < duration ? (start, length) : null;
    }

    public static TimeSpan? GetDuration(string path) =>
        VideoRecorder.FindFfmpeg() is { } ffmpeg && VideoRecorder.TryGetMediaDurationSeconds(ffmpeg, path, out double seconds)
            ? TimeSpan.FromSeconds(seconds)
            : null;

    /// <summary>Writes the chosen part of <paramref name="path"/> to <paramref name="output"/>, which may be the same file.</summary>
    /// <remarks>The original is only replaced once the new file is complete.</remarks>
    public static void Trim(string path, string output, TimeSpan start, TimeSpan length, CancellationToken cancellation = default)
    {
        string ffmpeg = VideoRecorder.FindFfmpeg() ?? throw new InvalidOperationException(LocalizationService.Translate("Trimming needs FFmpeg."));
        string temporary = Path.Combine(Path.GetDirectoryName(output)!, $".trim-{Guid.NewGuid():N}{Path.GetExtension(path)}");
        try
        {
            Run(ffmpeg, BuildArguments(path, temporary, start, length, start > TimeSpan.Zero ? RecordingExporter.Read(path) : null), cancellation);
            if (!File.Exists(temporary) || new FileInfo(temporary).Length == 0)
                throw new InvalidOperationException("FFmpeg made no file.");
            Replace(temporary, output, cancellation);
        }
        finally
        {
            try { File.Delete(temporary); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { }
        }
    }

    /// <summary>
    /// Puts the finished file in its place. Whatever still reads the one that is there, such as a preview that was just
    /// stopped or a virus scanner, gets a moment to let go of it.
    /// </summary>
    internal static void Replace(string made, string output, CancellationToken cancellation)
    {
        var patience = Stopwatch.StartNew();
        while (true)
        {
            cancellation.ThrowIfCancellationRequested();
            try
            {
                File.Move(made, output, overwrite: true);
                return;
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException && patience.Elapsed < ReplacePatience && File.Exists(made) && File.Exists(output))
            {
                Thread.Sleep(50);
            }
        }
    }

    internal static string BuildArguments(string path, string output, TimeSpan start, TimeSpan length, RecordingInfo? info = null)
    {
        string range = $"-ss {Seconds(start)} -t {Seconds(length)} -i \"{path}\"";
        if (Path.GetExtension(path).Equals(".gif", StringComparison.OrdinalIgnoreCase))
            return $"-y {range} -filter_complex \"split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=sierra2_4a:diff_mode=rectangle\" \"{output}\"";

        // Video can only be cut without encoding it again at its few complete frames, but the first frame is one.
        if (start <= TimeSpan.Zero)
            return $"-y {range} -map 0:v:0 -map 0:a? -c copy \"{output}\"";

        var format = Path.GetExtension(path).ToLowerInvariant() switch
        {
            ".webm" => VideoRecorder.Format.WebM,
            ".mkv" => VideoRecorder.Format.MKV,
            _ => VideoRecorder.Format.MP4,
        };
        return $"-y {range} -map 0:v:0 -map 0:a? {VideoRecorder.GetRepairVideoCodecArguments(format, (int)Math.Round(info?.Fps ?? 30), info?.Size ?? default)} -c:a {VideoRecorder.GetRepairAudioCodec(format)} \"{output}\"";
    }

    /// <summary>Small pictures of the whole recording, numbered from 1, for looking through it.</summary>
    public static Process StartMakingPictures(string path, string folder, double perSecond, int width)
    {
        string ffmpeg = VideoRecorder.FindFfmpeg() ?? throw new InvalidOperationException(LocalizationService.Translate("Trimming needs FFmpeg."));
        return StartProcess(ffmpeg,
            $"-y -i \"{path}\" -an -vf \"fps={perSecond.ToString("0.####", CultureInfo.InvariantCulture)},scale='min({width},iw)':-2\" -q:v 4 \"{Path.Combine(folder, "%05d.jpg")}\"");
    }

    private static void Run(string ffmpeg, string arguments, CancellationToken cancellation)
    {
        using var process = StartProcess(ffmpeg, arguments);
        var errors = process.StandardError.ReadToEndAsync(CancellationToken.None);
        while (!process.WaitForExit(100))
        {
            if (!cancellation.IsCancellationRequested)
                continue;
            process.Kill(entireProcessTree: true);
            process.WaitForExit(2000);
            cancellation.ThrowIfCancellationRequested();
        }

        if (process.ExitCode != 0)
            throw new InvalidOperationException(errors.Result.Trim().Split('\n').LastOrDefault() ?? "FFmpeg failed.");
    }

    private static Process StartProcess(string ffmpeg, string arguments) =>
        Process.Start(new ProcessStartInfo(ffmpeg, "-hide_banner -loglevel error -nostdin " + arguments)
        {
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardError = true,
        }) ?? throw new InvalidOperationException("FFmpeg did not start.");

    private static string Seconds(TimeSpan time) => time.TotalSeconds.ToString("0.###", CultureInfo.InvariantCulture);
}
