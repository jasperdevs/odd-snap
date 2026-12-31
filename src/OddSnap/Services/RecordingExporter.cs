using System.Diagnostics;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.Text;
using System.Text.RegularExpressions;
using OddSnap.Capture;

namespace OddSnap.Services;

/// <summary>What a recording file contains.</summary>
internal sealed record RecordingInfo(TimeSpan Duration, Size Size, double Fps, bool HasSound);

/// <summary>A recording can't be made as small as was asked.</summary>
internal sealed class RecordingTooLongException(string message) : Exception(message);

/// <summary>Writes a recording with cuts, changed speed, captions and a size limit.</summary>
internal static partial class RecordingExporter
{
    private const int MaxTries = 5;

    /// <param name="MaxBytes">The file never gets larger than this, or saving fails.</param>
    public sealed record Plan(RecordingTimeline Timeline, IReadOnlyList<Caption> Captions, long? MaxBytes = null);

    /// <summary>How much a try gives up to become smaller.</summary>
    internal sealed record Squeeze(double Scale = 1, double? Fps = null, int VideoBitrate = 0, int AudioBitrate = 0);

    public static RecordingInfo? Read(string path)
    {
        if (VideoRecorder.FindFfmpeg() is not { } ffmpeg || VideoRecorder.DescribeMedia(ffmpeg, path) is not { } description ||
            !VideoRecorder.TryParseMediaDuration(description, out double seconds))
            return null;

        return Parse(description, TimeSpan.FromSeconds(seconds));
    }

    internal static RecordingInfo? Parse(string description, TimeSpan duration)
    {
        if (description.Split('\n').FirstOrDefault(line => line.Contains("Video:")) is not { } video || VideoSize().Match(video) is not { Success: true } size)
            return null;
        var fps = Rate().Match(video);
        return new RecordingInfo(
            duration,
            new Size(int.Parse(size.Groups[1].Value, CultureInfo.InvariantCulture), int.Parse(size.Groups[2].Value, CultureInfo.InvariantCulture)),
            fps.Success ? double.Parse(fps.Groups[1].Value, CultureInfo.InvariantCulture) : 30,
            description.Contains("Audio:"));
    }

    /// <summary>Writes the result to <paramref name="output"/>, which may be the same file. The original is only replaced once the new one is complete.</summary>
    /// <param name="progress">From 0 to 1.</param>
    public static void Export(string path, string output, Plan plan, IProgress<double>? progress = null, CancellationToken cancellation = default)
    {
        string ffmpeg = VideoRecorder.FindFfmpeg() ?? throw new InvalidOperationException(LocalizationService.Translate("This needs FFmpeg."));
        var info = Read(path) ?? throw new InvalidDataException(LocalizationService.Translate("OddSnap could not open this recording."));
        string folder = Directory.CreateTempSubdirectory("oddsnap_export_").FullName, made = Path.Combine(folder, "result" + Path.GetExtension(path).ToLowerInvariant());
        try
        {
            var captions = CaptionTrack.ForResult(plan.Captions, plan.Timeline);
            if (captions.Count > 0)
                File.WriteAllText(Path.Combine(folder, "captions.ass"), CaptionTrack.ToAss(captions, info.Size), new UTF8Encoding(false));

            // A recording that stays as it is can be measured where it is. It may be gigabytes.
            string result = path;
            if (captions.Count > 0 || !plan.Timeline.IsWhole)
                Encode(new Squeeze(), 0, plan.MaxBytes is null ? 1 : 0.5);

            if (plan.MaxBytes is { } limit)
                FitInto(limit);

            string temporary = Path.Combine(Path.GetDirectoryName(output)!, $".export-{Guid.NewGuid():N}{Path.GetExtension(output)}");
            try
            {
                File.Copy(result, temporary);
                RecordingTrimmer.Replace(temporary, output, cancellation);
            }
            finally
            {
                TryDelete(temporary);
            }

            progress?.Report(1);

            void Encode(Squeeze squeeze, double from, double to)
            {
                result = made;
                var length = plan.Timeline.ResultLength;
                bool twice = squeeze.VideoBitrate > 0;
                for (int pass = twice ? 1 : 0; pass <= (twice ? 2 : 0); pass++)
                {
                    double start = twice && pass == 2 ? (from + to) / 2 : from, share = twice ? (to - from) / 2 : to - from;
                    string arguments = BuildArguments(path, pass == 1 ? null : made, info, plan.Timeline, captions.Count > 0, squeeze, pass);
                    Run(ffmpeg, arguments, folder, done => progress?.Report(start + share * Math.Clamp(done / length, 0, 1)), cancellation);
                }
            }

            void FitInto(long limit)
            {
                bool gif = IsGif(path);
                double bits = limit * 8 * 0.96 / plan.Timeline.ResultLength.TotalSeconds;
                long size = new FileInfo(result).Length;
                var squeeze = gif ? new Squeeze() : Choose(bits, info);
                for (int attempt = 0; size > limit; attempt++)
                {
                    if (attempt == MaxTries || squeeze is null)
                        throw new RecordingTooLongException(LocalizationService.Translate("This recording is too long to fit. Cut it, or allow a larger file."));
                    if (gif)
                        squeeze = SqueezeGif(squeeze, info, (double)limit / size);
                    else if (attempt > 0)
                        squeeze = Choose(bits *= Math.Min(0.94, 0.95 * limit / size), info);
                    if (squeeze is null)
                        continue;
                    Encode(squeeze, 0.5, 1);
                    size = new FileInfo(made).Length;
                }
            }
        }
        finally
        {
            try { Directory.Delete(folder, recursive: true); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { AppDiagnostics.LogWarning("recording.export-cleanup", ex.Message, ex); }
        }
    }

    /// <summary>The sharpest picture that is still worth watching at a bitrate, or null when nothing is.</summary>
    private static Squeeze? Choose(double bits, RecordingInfo info)
    {
        int sound = !info.HasSound ? 0 : bits > 900_000 ? 128_000 : bits > 250_000 ? 64_000 : 32_000;
        double video = bits - sound;
        if (video < 24_000)
            return null;

        // Screens compress well, but below this they turn to mush, and a smaller sharp picture reads better.
        const double PerPixel = 0.028;
        double fps = Math.Min(info.Fps, video < 400_000 ? 12 : video < 1_200_000 ? 24 : video < 3_000_000 ? 30 : 60);
        double pixels = video / (PerPixel * fps), scale = Math.Min(1, Math.Sqrt(pixels / ((double)info.Size.Width * info.Size.Height)));
        scale = Math.Max(scale, Math.Min(1, 240d / Math.Min(info.Size.Width, info.Size.Height)));
        return new Squeeze(scale > 0.92 ? 1 : scale, fps < info.Fps - 0.5 ? fps : null, (int)video, sound);
    }

    private static Squeeze? SqueezeGif(Squeeze last, RecordingInfo info, double fits)
    {
        double fps = last.Fps ?? info.Fps;
        // Fewer frames first: text stays readable.
        if (fps > 12.5)
        {
            double slower = Math.Max(10, fps * Math.Max(0.5, fits));
            fits *= fps / slower;
            fps = slower;
        }

        double scale = last.Scale * Math.Min(1, Math.Sqrt(fits) * 0.94);
        return scale * Math.Min(info.Size.Width, info.Size.Height) < 60 ? null : last with { Fps = fps, Scale = scale };
    }

    private static bool IsGif(string path) => Path.GetExtension(path).Equals(".gif", StringComparison.OrdinalIgnoreCase);

    /// <param name="output">Null for the first of two passes, which only measures.</param>
    internal static string BuildArguments(string path, string? output, RecordingInfo info, RecordingTimeline timeline, bool captions, Squeeze squeeze, int pass)
    {
        var filter = new StringBuilder();
        var parts = timeline.Kept;
        bool sound = info.HasSound && !IsGif(path) && pass != 1;
        // Skips what comes before the first part instead of decoding it. The second before it is for sound, which needs what came just before
        // to decode the same, and whole seconds keep the times of all frames exact.
        double origin = Math.Floor(Math.Max(0, parts[0].From.TotalSeconds - 1));
        string input = $"{(origin > 0 ? $"-ss {Number(origin)} " : "")}-i \"{path}\"";
        for (int i = 0; i < parts.Count; i++)
        {
            string range = $"start={Number(parts[i].From.TotalSeconds - origin)}:end={Number(parts[i].To.TotalSeconds - origin)}", speed = Number(parts[i].Speed);
            filter.Append($"[0:v]trim={range},setpts=(PTS-STARTPTS)/{speed}[v{i}];");
            if (sound)
                filter.Append($"[0:a:0]atrim={range},asetpts=PTS-STARTPTS{(parts[i].Speed == 1 ? "" : $",atempo={speed}")},aresample=async=1:first_pts=0[a{i}];");
        }

        for (int i = 0; i < parts.Count; i++)
            filter.Append($"[v{i}]").Append(sound ? $"[a{i}]" : "");
        filter.Append($"concat=n={parts.Count}:v=1:a={(sound ? 1 : 0)}[joined]{(sound ? "[a]" : "")};[joined]fps={Number(squeeze.Fps ?? info.Fps)}");
        // Runs in the folder with the file, because paths in filters are a mess of escapes.
        if (captions)
            filter.Append(",ass=captions.ass");
        if (squeeze.Scale < 1)
            filter.Append($",scale={Even(info.Size.Width * squeeze.Scale)}:{Even(info.Size.Height * squeeze.Scale)}:flags=lanczos");

        if (IsGif(path))
            return $"-y {input} -filter_complex \"{filter},split[x][y];[x]palettegen=stats_mode=diff[p];[y][p]paletteuse=dither=sierra2_4a:diff_mode=rectangle\" \"{output}\"";

        var format = Path.GetExtension(path).ToLowerInvariant() switch { ".webm" => VideoRecorder.Format.WebM, ".mkv" => VideoRecorder.Format.MKV, _ => VideoRecorder.Format.MP4 };
        string codec = VideoRecorder.GetRepairVideoCodecArguments(format, (int)Math.Round(squeeze.Fps ?? info.Fps), info.Size);
        if (pass > 0)
            codec = $"{WithoutQuality(codec)} -b:v {squeeze.VideoBitrate} -pass:v {pass} -passlogfile:v pass"; // only the picture: the sound has no first pass to read back
        string audio = sound ? $"-map \"[a]\" -c:a {VideoRecorder.GetRepairAudioCodec(format)}{(squeeze.AudioBitrate > 0 ? $" -b:a {squeeze.AudioBitrate}" : "")} " : "";
        return $"-y {input} -filter_complex \"{filter}[v]\" -map \"[v]\" {audio}{codec} {(output is null ? "-f null NUL" : $"\"{output}\"")}";
    }

    /// <summary>A fixed quality and a fixed size don't go together.</summary>
    /// <remarks>VP9 can't measure first in the mode that is meant for recording live.</remarks>
    internal static string WithoutQuality(string codec) => QualityOptions().Replace(codec, "").Replace("-deadline realtime", "-deadline good").Trim();

    private static int Even(double value) => Math.Max(2, (int)Math.Round(value / 2) * 2);

    private static string Number(double value) => value.ToString("0.####", CultureInfo.InvariantCulture);

    private static void Run(string ffmpeg, string arguments, string folder, Action<TimeSpan> progress, CancellationToken cancellation)
    {
        using var process = Start(ffmpeg, "-hide_banner -loglevel error -nostdin -progress pipe:1 " + arguments, folder);
        var errors = process.StandardError.ReadToEndAsync(CancellationToken.None);
        using var stop = cancellation.Register(() =>
        {
            try { process.Kill(entireProcessTree: true); }
            catch (InvalidOperationException) { } // it just ended
        });
        while (process.StandardOutput.ReadLine() is { } line)
        {
            if (line.StartsWith("out_time_us=", StringComparison.Ordinal) && long.TryParse(line.AsSpan(12), NumberStyles.Integer, CultureInfo.InvariantCulture, out long done))
                progress(TimeSpan.FromMicroseconds(Math.Max(0, done)));
        }

        process.WaitForExit();
        cancellation.ThrowIfCancellationRequested();
        if (process.ExitCode != 0)
            throw new InvalidOperationException(errors.Result.Trim().Split('\n').LastOrDefault() is { Length: > 0 } reason ? reason : "FFmpeg failed.");
    }

    private static Process Start(string ffmpeg, string arguments, string? folder = null) =>
        Process.Start(new ProcessStartInfo(ffmpeg, arguments)
        {
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardError = true,
            RedirectStandardOutput = true,
            WorkingDirectory = folder ?? "",
        }) ?? throw new InvalidOperationException("FFmpeg did not start.");

    private static void TryDelete(string path)
    {
        try { File.Delete(path); }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { }
    }

    [GeneratedRegex(@"\b(\d{2,5})x(\d{2,5})\b", RegexOptions.CultureInvariant, 250)]
    private static partial Regex VideoSize();

    [GeneratedRegex(@"([\d.]+) fps", RegexOptions.CultureInvariant, 250)]
    private static partial Regex Rate();

    [GeneratedRegex(@"-(?:crf|b:v|maxrate|bufsize|qp|cq) \S+\s?", RegexOptions.CultureInvariant, 250)]
    private static partial Regex QualityOptions();
}
