using System.Drawing;
using System.IO;
using OddSnap.Capture;
using OddSnap.Models;

namespace OddSnap.Services;

/// <summary>How good a recording looks, in what each encoder calls it. A new level only needs its numbers here.</summary>
internal sealed record VideoQuality(int X264, int Vp9, int Nvenc, int MediaFoundation)
{
    public static readonly VideoQuality Standard = new(X264: 15, Vp9: 22, Nvenc: 23, MediaFoundation: 90);
}

/// <summary>Something in FFmpeg that turns pictures into video.</summary>
/// <param name="Name">Also what is remembered as the one that works.</param>
/// <param name="OnCard">Whether the graphics card does the work.</param>
/// <param name="WriteArguments">For a quality and pictures per second. The last one is whether it is encoded while recording.</param>
internal sealed record VideoEncoder(string Name, bool OnCard, Func<VideoQuality, int, bool, string> WriteArguments)
{
    // What the chips for H.264 can do at least and at most.
    private static readonly Size Smallest = new(160, 128), Largest = new(4096, 4096);

    /// <param name="nv12">Whether the pictures come as NV12. The graphics card always gets them like that: with the camera, another
    /// size or several monitors FFmpeg converts them first, or the card would do it with the wrong colors.</param>
    public string GetArguments(int fps, bool live = false, bool nv12 = false, VideoQuality? quality = null)
        => WriteArguments(quality ?? VideoQuality.Standard, Math.Clamp(fps, 1, 240), live) + $" -pix_fmt {(nv12 || OnCard ? "nv12" : "yuv420p")}" + VideoEncoders.ColorArguments;

    public bool CanEncode(Size size) => !OnCard ||
        (size.Width >= Smallest.Width && size.Height >= Smallest.Height && size.Width <= Largest.Width && size.Height <= Largest.Height);
}

/// <summary>Every encoder that recordings are made with, and which of them works on this PC.</summary>
internal static partial class VideoEncoders
{
    internal const string ColorArguments = " -color_range tv -colorspace bt709 -color_primaries bt709 -color_trc bt709";

    // While recording, keeping up matters more than the smallest file.
    public static readonly VideoEncoder X264 = new("x264", false, (quality, fps, live) =>
        $"-c:v libx264 -preset {(live ? "veryfast" : "faster")} -profile:v high -crf {quality.X264} -g {fps * 2} -threads 0");

    public static readonly VideoEncoder Vp9 = new("vp9", false, (quality, fps, live) =>
        $"-c:v libvpx-vp9 -deadline realtime -cpu-used {(live ? 8 : 4)} -row-mt 1 -threads 0 -crf {quality.Vp9} -b:v 0 -g {fps * 2}");

    /// <summary>H.264 by the graphics card, the best one first.</summary>
    public static readonly IReadOnlyList<VideoEncoder> OnCard =
    [
        new("nvenc", true, (quality, fps, _) => $"{Nvenc(quality, fps)} -bf 3 -b_ref_mode middle"),
        new("nvenc-older", true, (quality, fps, _) => $"{Nvenc(quality, fps)} -bf 0"),
        // AMD, Intel and everything else that Windows has a driver for.
        new("media-foundation", true, (quality, fps, _) => $"-c:v h264_mf -hw_encoding 1 -rate_control quality -quality {quality.MediaFoundation} -g {fps * 2}"),
    ];

    private static string Nvenc(VideoQuality quality, int fps)
        => $"-c:v h264_nvenc -profile:v high -preset p5 -tune hq -rc vbr -b:v 0 -cq {quality.Nvenc} -spatial-aq 1 -rc-lookahead 16 -g {fps * 2}";

    /// <summary>
    /// Every way a recording can have been encoded, the likely ones first. Something that adds to a recording without
    /// encoding all of it again has to find the one that gives the same header.
    /// </summary>
    internal static IEnumerable<string> GetRecordingArguments(VideoRecorder.Format format, int fps, Size size, VideoEncoder? likely = null)
    {
        if (format == VideoRecorder.Format.WebM)
            return [Vp9.GetArguments(fps, live: true), Vp9.GetArguments(fps)];

        return OnCard.Where(encoder => encoder == likely)
            .Append(X264)
            .Concat(OnCard.Where(encoder => encoder != likely))
            .SelectMany(encoder => encoder.OnCard ? [encoder.GetArguments(fps)] : new[] { encoder.GetArguments(fps, live: true), encoder.GetArguments(fps) })
            .Select(arguments => arguments + VideoRecorder.LimitRate(size.Width, size.Height, fps));
    }

    /// <summary>The one that looks for an encoder on this PC. Tests put their own here.</summary>
    internal static EncoderFinder Finder { get; set; } = new(Try, DescribeCards, AppStoragePaths.RuntimeDirectory("video-encoder.txt"));

    /// <summary>Everything that decides whether an encoder works, or null where recordings are always encoded by the processor.</summary>
    private static string? DescribeCards()
    {
        string? cards = null;
        FindCards(ref cards);
        return cards;
    }

    static partial void FindCards(ref string? cards);

    /// <summary>Encodes half a second. It has to look at least about as good as what the processor makes of the same.</summary>
    private static bool Try(string ffmpeg, VideoEncoder encoder)
    {
        string? folder = null;
        try
        {
            folder = Directory.CreateTempSubdirectory("oddsnap_encoder_").FullName;
            string made = Path.Combine(folder, "card.mkv"), normal = Path.Combine(folder, "normal.mkv");
            const string pictures = "-f lavfi -i testsrc2=size=640x360:rate=30:duration=0.5";
            var result = VideoRecorder.RunProcessWithLimitedOutput(ffmpeg,
                $"-y -hide_banner -nostdin {pictures} -vf format=nv12 {encoder.GetArguments(30)} \"{made}\" -vf format=yuv420p {X264.GetArguments(30, live: true)} \"{normal}\"", timeoutMs: 20_000);
            if (result.TimedOut || result.ExitCode != 0)
                return false;

            double onCard = Measure(made), byProcessor = Measure(normal);
            bool good = onCard >= Math.Min(byProcessor - 1, 45);
            AppDiagnostics.LogInfo("recording.encoder-try", $"{encoder.Name}: {onCard:F1} dB, x264: {byProcessor:F1} dB");
            return good;

            double Measure(string video)
            {
                var measured = VideoRecorder.RunProcessWithLimitedOutput(ffmpeg, $"-hide_banner -nostdin -i \"{video}\" {pictures} -lavfi \"[1:v]settb=1/30,setpts=N,format=yuv420p[a];[0:v]settb=1/30,setpts=N,format=yuv420p[b];[b][a]psnr\" -f null -", timeoutMs: 20_000);
                return ReadPsnr(measured.StdErr);
            }
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("recording.encoder-try", $"{encoder.Name}: {ex.Message}", ex);
            return false;
        }
        finally
        {
            try
            {
                if (folder is not null)
                    Directory.Delete(folder, recursive: true);
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { }
        }
    }

    /// <summary>How close brightness comes to the original, or 0 when it does not say.</summary>
    internal static double ReadPsnr(string ffmpegOutput)
    {
        int at = ffmpegOutput.LastIndexOf("PSNR y:", StringComparison.Ordinal);
        if (at < 0)
            return 0;
        string value = ffmpegOutput[(at + 7)..].Split(' ', 2)[0];
        return value == "inf" ? 100 : double.TryParse(value, System.Globalization.CultureInfo.InvariantCulture, out double psnr) ? psnr : 0;
    }
}

/// <summary>
/// Finds the encoder of the graphics card by trying it. That takes a second or so, so it happens in the background, and
/// the answer is kept until FFmpeg or the graphics driver changes.
/// </summary>
/// <param name="works">Tries an encoder with an FFmpeg.</param>
/// <param name="describeCards">The graphics cards and their drivers, or null when none is to be used.</param>
/// <param name="cachePath">The file that keeps the answer.</param>
internal sealed class EncoderFinder(Func<string, VideoEncoder, bool> works, Func<string?> describeCards, string cachePath)
{
    /// <summary>Finding nothing can also mean that the graphics card was too busy, so that is looked at again.</summary>
    private static readonly TimeSpan NothingFoundLasts = TimeSpan.FromDays(3);
    private const string Nothing = "none";

    internal Func<string, VideoEncoder, bool> Works => works;

    private readonly object _gate = new();
    private (string Key, Task<VideoEncoder?> Search)? _search;
    private readonly HashSet<string> _failed = [];

    /// <summary>The encoder of the graphics card, or null when none works.</summary>
    public Task<VideoEncoder?> FindAsync(string ffmpeg)
    {
        lock (_gate)
        {
            string key = GetKey(ffmpeg);
            if (_search is { } known && known.Key == key)
                return known.Search;

            var search = Task.Run(() => Find(ffmpeg, key));
            _search = (key, search);
            return search;
        }
    }

    /// <summary>Which encoder to record with. While it is still being looked for, that is the processor.</summary>
    public VideoEncoder Choose(RecordingEncoder choice, string ffmpeg, Size size)
    {
        if (choice == RecordingEncoder.Processor)
            return VideoEncoders.X264;

        var search = FindAsync(ffmpeg);
        // Someone who asked for the graphics card rather waits a moment than gets something else.
        if (choice == RecordingEncoder.GraphicsCard)
            search.Wait(TimeSpan.FromSeconds(3));
        return search.IsCompletedSuccessfully && search.Result is { } found && found.CanEncode(size) ? found : VideoEncoders.X264;
    }

    /// <summary>An encoder that worked before did not start. It is left out until OddSnap starts again, and then tried anew.</summary>
    public void Forget(VideoEncoder encoder)
    {
        lock (_gate)
        {
            _failed.Add(encoder.Name);
            _search = null;
            try { File.Delete(cachePath); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { AppDiagnostics.LogWarning("recording.encoder-cache", ex.Message, ex); }
        }
    }

    private VideoEncoder? Find(string ffmpeg, string key)
    {
        if (describeCards() is not { } cards)
            return null;

        key += "\n" + cards.ReplaceLineEndings(" ");
        if (Read(key) is { } kept)
        {
            var known = VideoEncoders.OnCard.FirstOrDefault(encoder => encoder.Name == kept);
            if (known is null || !IsFailed(known))
                return known;
        }

        var found = VideoEncoders.OnCard.FirstOrDefault(encoder => !IsFailed(encoder) && works(ffmpeg, encoder));
        AppDiagnostics.LogInfo("recording.encoder", $"The graphics card encodes with {found?.Name ?? Nothing}.");
        // What failed in a recording may work the next time OddSnap runs.
        if (found is not null || _failed.Count == 0)
            Write(key, found?.Name ?? Nothing);
        return found;
    }

    private bool IsFailed(VideoEncoder encoder)
    {
        lock (_gate)
            return _failed.Contains(encoder.Name);
    }

    /// <summary>An update replaces the file, so its time and size stand for the version.</summary>
    private static string GetKey(string ffmpeg)
    {
        var file = new FileInfo(ffmpeg);
        return file.Exists ? $"{ffmpeg}|{file.LastWriteTimeUtc.Ticks}|{file.Length}" : ffmpeg;
    }

    private string? Read(string key)
    {
        try
        {
            if (!File.Exists(cachePath))
                return null;
            string text = File.ReadAllText(cachePath);
            int end = text.LastIndexOf('\n');
            if (end < 0 || text[..end] != key)
                return null;
            string name = text[(end + 1)..];
            if (name == Nothing)
                return DateTime.UtcNow - File.GetLastWriteTimeUtc(cachePath) < NothingFoundLasts ? name : null;
            return VideoEncoders.OnCard.Any(encoder => encoder.Name == name) ? name : null;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return null;
        }
    }

    private void Write(string key, string name)
    {
        try
        {
            Directory.CreateDirectory(Path.GetDirectoryName(cachePath)!);
            File.WriteAllText(cachePath, $"{key}\n{name}");
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            AppDiagnostics.LogWarning("recording.encoder-cache", ex.Message, ex);
        }
    }
}
