using System.Buffers.Binary;
using System.Diagnostics;
using System.IO;
using System.Net.Http;
using System.Security.Cryptography;
using OddSnap.Capture;
using Whisper.net;

namespace OddSnap.Services;

/// <summary>Which speech model writes the captions.</summary>
public enum CaptionModel
{
    Fast,
    Accurate
}

/// <summary>
/// Writes down what is said in a recording, with Whisper, on this PC. The model is downloaded once, when captions are
/// first used, and knows about 100 languages.
/// </summary>
internal static class CaptionService
{
    private const int SampleRate = 16_000;
    /// <summary>About one line on a video.</summary>
    private const int MaxLength = 42, ShortLine = 14;
    private const string Source = "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/";

    private sealed record ModelFile(string Name, long Bytes, string Hash);

    private static readonly HttpClient Http = new() { Timeout = Timeout.InfiniteTimeSpan };

    private static ModelFile FileOf(CaptionModel model) => model == CaptionModel.Accurate
        ? new("ggml-small-q5_1.bin", 190_085_487, "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb")
        : new("ggml-base-q5_1.bin", 59_707_625, "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898");

    internal static string PathOf(CaptionModel model) => Path.Combine(AppStoragePaths.RuntimeDirectory("captions"), FileOf(model).Name);

    public static int MegabytesOf(CaptionModel model) => (int)Math.Round(FileOf(model).Bytes / 1_000_000d);

    public static bool IsReady(CaptionModel model) => new FileInfo(PathOf(model)) is { Exists: true } file && file.Length == FileOf(model).Bytes;

    /// <summary>Downloads the model and checks that it is exactly the expected file.</summary>
    public static async Task DownloadAsync(CaptionModel model, IProgress<double>? progress, CancellationToken cancellation)
    {
        var file = FileOf(model);
        string path = PathOf(model), temporary = path + ".part";
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        try
        {
            using var response = await Http.GetAsync(Source + file.Name, HttpCompletionOption.ResponseHeadersRead, cancellation).ConfigureAwait(false);
            response.EnsureSuccessStatusCode();
            using var hash = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
            long done = 0;
            await using (var content = await response.Content.ReadAsStreamAsync(cancellation).ConfigureAwait(false))
            await using (var target = File.Create(temporary))
            {
                var buffer = new byte[128 * 1024];
                for (int read; (read = await content.ReadAsync(buffer, cancellation).ConfigureAwait(false)) > 0;)
                {
                    done += read;
                    if (done > file.Bytes)
                        break;
                    hash.AppendData(buffer, 0, read);
                    await target.WriteAsync(buffer.AsMemory(0, read), cancellation).ConfigureAwait(false);
                    progress?.Report((double)done / file.Bytes);
                }
            }

            if (done != file.Bytes || !Convert.ToHexString(hash.GetHashAndReset()).Equals(file.Hash, StringComparison.OrdinalIgnoreCase))
                throw new InvalidDataException(LocalizationService.Translate("The download was damaged. Try again."));
            File.Move(temporary, path, overwrite: true);
        }
        finally
        {
            try { File.Delete(temporary); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { }
        }
    }

    /// <summary>Everything that is said in a recording. Empty when nobody speaks.</summary>
    /// <param name="progress">From 0 to 1.</param>
    public static async Task<IReadOnlyList<Caption>> TranscribeAsync(string recording, CaptionModel model, IProgress<double>? progress, CancellationToken cancellation)
    {
        var samples = await Task.Run(() => ReadSound(recording, cancellation), cancellation).ConfigureAwait(false);
        if (samples.Length < SampleRate / 2 || Loudness(samples, TimeSpan.Zero, TimeSpan.MaxValue) < Quiet)
            return [];

        FindLibrary();
        using var factory = WhisperFactory.FromPath(PathOf(model));
        await using var processor = factory.CreateBuilder()
            .WithLanguage("auto")
            .WithThreads(Math.Clamp(Environment.ProcessorCount / 2, 1, 8))
            .WithTokenTimestamps()
            .WithMaxSegmentLength(MaxLength)
            .SplitOnWord()
            .WithProgressHandler(percent => progress?.Report(percent / 100d))
            .Build();

        var captions = new List<Caption>();
        await foreach (var segment in processor.ProcessAsync(samples, cancellation).ConfigureAwait(false))
            captions.Add(new Caption(segment.Start, segment.End, segment.Text));
        return Tidy(captions.Where(caption => Loudness(samples, caption.From, caption.To) >= Quiet), TimeSpan.FromSeconds((double)samples.Length / SampleRate));
    }

    /// <summary>Releases are a single file that unpacks its libraries into a folder Whisper does not look in by itself.</summary>
    private static void FindLibrary()
    {
        string[] folders = ((string?)AppContext.GetData("NATIVE_DLL_SEARCH_DIRECTORIES") ?? "").Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries);
        if (folders.FirstOrDefault(folder => Directory.Exists(Path.Combine(folder, "runtimes")) && Directory.EnumerateFiles(Path.Combine(folder, "runtimes"), "whisper.dll", SearchOption.AllDirectories).Any()) is { } unpacked)
            Whisper.net.LibraryLoader.RuntimeOptions.LibraryPath = Path.Combine(unpacked, "whisper.dll"); // it looks next to this
    }

    /// <summary>Removes notes like "[Music]", and keeps short lines up long enough to read.</summary>
    internal static IReadOnlyList<Caption> Tidy(IEnumerable<Caption> captions, TimeSpan end)
    {
        var tidy = captions
            .Select(caption => caption with { Text = caption.Text.Trim(), From = caption.From < TimeSpan.Zero ? TimeSpan.Zero : caption.From, To = caption.To > end ? end : caption.To })
            .Where(caption => caption.Text.Any(char.IsLetterOrDigit) && caption.To > caption.From && !IsNote(caption.Text))
            .ToList();
        // A word or two on their own flash by. They belong to the line before.
        for (int i = tidy.Count - 1; i > 0; i--)
        {
            var (before, caption) = (tidy[i - 1], tidy[i]);
            if (caption.Text.Length > ShortLine || before.Text[^1] is '.' or '!' or '?' or '…' || caption.From - before.To > TimeSpan.FromSeconds(0.4))
                continue;
            tidy[i - 1] = new Caption(before.From, caption.To, $"{before.Text} {caption.Text}");
            tidy.RemoveAt(i);
        }

        var shortest = TimeSpan.FromSeconds(1);
        for (int i = 0; i < tidy.Count; i++)
        {
            var room = i + 1 < tidy.Count ? tidy[i + 1].From : end;
            if (tidy[i].To > room && room > tidy[i].From)
                tidy[i] = tidy[i] with { To = room };
            else if (tidy[i].To - tidy[i].From < shortest)
                tidy[i] = tidy[i] with { To = room - tidy[i].From < shortest ? Later(room, tidy[i].To) : tidy[i].From + shortest };
        }

        return tidy;

        static TimeSpan Later(TimeSpan a, TimeSpan b) => a > b ? a : b;
        static bool IsNote(string text) => text[0] is '[' or '(' or '*' or '♪' && text[^1] is ']' or ')' or '*' or '♪' && text.IndexOfAny([']', ')']) is var close && (close < 0 || close == text.Length - 1);
    }

    /// <summary>Below this there is only noise, which Whisper likes to turn into words.</summary>
    private const double Quiet = 0.0025;

    private static double Loudness(float[] samples, TimeSpan from, TimeSpan to)
    {
        int start = (int)Math.Clamp(from.TotalSeconds * SampleRate, 0, samples.Length), end = (int)Math.Clamp(to.TotalSeconds * SampleRate, start, samples.Length);
        double sum = 0;
        for (int i = start; i < end; i++)
            sum += samples[i] * samples[i];
        return end > start ? Math.Sqrt(sum / (end - start)) : 0;
    }

    private static float[] ReadSound(string recording, CancellationToken cancellation)
    {
        string ffmpeg = VideoRecorder.FindFfmpeg() ?? throw new InvalidOperationException(LocalizationService.Translate("This needs FFmpeg."));
        using var process = Process.Start(new ProcessStartInfo(ffmpeg, $"-hide_banner -loglevel error -nostdin -i \"{recording}\" -map 0:a:0? -ac 1 -ar {SampleRate} -f s16le pipe:1")
        {
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
        }) ?? throw new InvalidOperationException("FFmpeg did not start.");
        process.ErrorDataReceived += (_, _) => { };
        process.BeginErrorReadLine();
        using var stop = cancellation.Register(() =>
        {
            try { process.Kill(); }
            catch (InvalidOperationException) { } // it just ended
        });
        using var memory = new MemoryStream();
        process.StandardOutput.BaseStream.CopyTo(memory);
        process.WaitForExit();
        cancellation.ThrowIfCancellationRequested();

        var bytes = memory.GetBuffer().AsSpan(0, (int)memory.Length);
        var samples = new float[bytes.Length / 2];
        for (int i = 0; i < samples.Length; i++)
            samples[i] = BinaryPrimitives.ReadInt16LittleEndian(bytes[(i * 2)..]) / 32768f;
        return samples;
    }
}
