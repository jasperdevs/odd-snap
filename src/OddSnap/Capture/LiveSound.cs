using System.Diagnostics;
using System.Globalization;
using System.IO;
using Microsoft.Win32.SafeHandles;
using NAudio.Wave;
using OddSnap.Helpers;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>
/// Encodes the sound of a recording while it is made, so that stopping only has to join it to the picture.
/// It reads the WAV files back in which the sound is kept, so a slow or broken encoder never holds up or loses any
/// sound: what this could not finish is encoded from those files afterwards.
/// </summary>
internal sealed class LiveSound : IDisposable
{
    /// <summary>
    /// Windows sends nothing while a PC is silent, and nothing comes from a device that was unplugged. After this long
    /// without sound there was none, or a long silence would leave everything to encode for later. A busy PC can
    /// deliver sound seconds late, and this much is encoded in a moment.
    /// </summary>
    internal static readonly TimeSpan SilentAfter = TimeSpan.FromSeconds(10);
    private static readonly TimeSpan Interval = TimeSpan.FromMilliseconds(500);
    private const int EncoderIdleLimitMs = 10_000;

    private readonly (RecordedSound Sound, SafeFileHandle File, int BlockAlign)[] _sources;
    private readonly int _sampleRate;
    private readonly Func<TimeSpan> _recorded;
    private readonly Process _ffmpeg;
    private readonly LimitedTextBuffer _stderr = new(8_192);
    private readonly Thread _thread;
    private readonly ManualResetEventSlim _stopped = new();
    private TimeSpan _length;
    private long _sent;
    private bool _complete;

    public string Path { get; }

    /// <summary>How much of the recording was given to the encoder so far.</summary>
    internal TimeSpan Encoded => TimeSpan.FromSeconds(Interlocked.Read(ref _sent) / (double)_sampleRate);

    /// <param name="sources">What to encode as one sound: the desktop, the microphone, or both in that order.</param>
    /// <param name="recorded">How long the recording is by now.</param>
    public LiveSound(string ffmpegPath, IReadOnlyList<(RecordedSound Sound, string WavPath)> sources, string path, string codec, Func<TimeSpan> recorded)
    {
        Path = path;
        _recorded = recorded;
        _sampleRate = sources[0].Sound.Format.SampleRate;
        _sources = new (RecordedSound, SafeFileHandle, int)[sources.Count];
        try
        {
            for (int i = 0; i < sources.Count; i++)
            {
                var file = File.OpenHandle(sources[i].WavPath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
                _sources[i] = (sources[i].Sound, file, sources[i].Sound.Format.BlockAlign);
            }

            _ffmpeg = new Process
            {
                StartInfo = new ProcessStartInfo
                {
                    FileName = ffmpegPath,
                    Arguments = BuildArguments(sources.Select(source => source.Sound.Format).ToArray(), path, codec),
                    UseShellExecute = false,
                    CreateNoWindow = true,
                    RedirectStandardInput = true,
                    RedirectStandardError = true,
                }
            };
            _ffmpeg.ErrorDataReceived += (_, e) =>
            {
                if (!string.IsNullOrWhiteSpace(e.Data))
                    _stderr.AppendLine(e.Data);
            };
            _ffmpeg.Start();
            _ffmpeg.BeginErrorReadLine();
        }
        catch
        {
            CloseFiles();
            _ffmpeg?.Dispose();
            throw;
        }

        _thread = new Thread(Feed) { IsBackground = true, Name = "SoundEncoding" };
        _thread.Start();
    }

    /// <summary>
    /// Both sounds go through one pipe as the channels of one. With a pipe for each, FFmpeg could wait for one while the
    /// other is full.
    /// </summary>
    internal static string BuildArguments(IReadOnlyList<WaveFormat> formats, string path, string codec)
    {
        string mix = formats.Count == 1
            ? ""
            : $"-filter_complex \"[0:a]asplit[a0][a1];[a0]{TakeChannels(0, formats[0].Channels)}[d];[a1]{TakeChannels(formats[0].Channels, formats[1].Channels)}[m];" +
              $"[d][m]{VideoRecorder.MixSounds}[a]\" -map \"[a]\" ";
        return string.Create(CultureInfo.InvariantCulture,
            $"-hide_banner -loglevel warning -nostats -y -f s16le -ar {formats[0].SampleRate} -ac {formats.Sum(format => format.Channels)} -i pipe:0 {mix}-c:a {codec} \"{path}\"");
    }

    private static string TakeChannels(int first, int count)
        => count == 1 ? $"pan=mono|c0=c{first}" : $"pan=stereo|c0=c{first}|c1=c{first + 1}";

    private void Feed()
    {
        try
        {
            using var input = _ffmpeg.StandardInput.BaseStream;
            int frameSize = _sources.Sum(source => source.BlockAlign);
            var frames = new byte[_sampleRate / 4 * frameSize];
            var piece = new byte[frames.Length];
            for (bool last = false; !last;)
            {
                last = _stopped.Wait(Interval);
                long until = last
                    ? (long)Math.Ceiling(_length.TotalSeconds * _sampleRate)
                    : Math.Max(
                        _sources.Min(source => source.Sound.Length / source.BlockAlign),
                        (long)((_recorded() - SilentAfter).TotalSeconds * _sampleRate));
                while (_sent < until)
                {
                    int count = (int)Math.Min(frames.Length / frameSize, until - _sent);
                    int offset = 0;
                    foreach (var source in _sources)
                    {
                        Read(source, _sent, count, piece);
                        for (int i = 0; i < count; i++)
                            piece.AsSpan(i * source.BlockAlign, source.BlockAlign).CopyTo(frames.AsSpan(i * frameSize + offset));
                        offset += source.BlockAlign;
                    }

                    input.Write(frames, 0, count * frameSize);
                    Interlocked.Add(ref _sent, count);
                }
            }

            _complete = true;
        }
        catch (Exception ex) when (ex is IOException or ObjectDisposedException or InvalidOperationException or UnauthorizedAccessException)
        {
            AppDiagnostics.LogWarning("recording.live-sound", $"The sound is encoded after the recording instead. {ex.Message}", ex);
        }
    }

    private static void Read((RecordedSound Sound, SafeFileHandle File, int BlockAlign) source, long from, int count, byte[] piece)
    {
        long start = from * source.BlockAlign;
        int size = count * source.BlockAlign;
        int there = (int)Math.Max(0, source.Sound.Take(start + size) - start);
        for (int read = 0; read < there;)
        {
            int more = RandomAccess.Read(source.File, piece.AsSpan(read, there - read), source.Sound.DataStart + start + read);
            read += more > 0 ? more : throw new EndOfStreamException("The recorded sound is not all in its file.");
        }

        piece.AsSpan(there, size - there).Clear();
    }

    /// <summary>
    /// Encodes the rest once nothing is recorded any more. False when the result is not the whole sound.
    /// It can be longer than asked for, by what was recorded after the picture had stopped.
    /// </summary>
    public bool Finish(TimeSpan length)
    {
        _length = length;
        _stopped.Set();
        if (!VideoRecorder.WaitWhileWorking(_ffmpeg, _ffmpeg.WaitForExit, EncoderIdleLimitMs))
            Kill();
        _thread.Join();
        _ffmpeg.WaitForExit(); // for the last of what it said
        bool late = _sources.Any(source => source.Sound.CameTooLate);
        if (_complete && _ffmpeg.ExitCode == 0 && !late)
            return true;

        AppDiagnostics.LogWarning("recording.live-sound", $"The sound is encoded again. Complete={_complete} late={late} FFmpeg exit={_ffmpeg.ExitCode}. {_stderr}");
        return false;
    }

    private void Kill()
    {
        try { _ffmpeg.Kill(entireProcessTree: true); } catch { }
    }

    private void CloseFiles()
    {
        foreach (var source in _sources)
            source.File?.Dispose();
    }

    public void Dispose()
    {
        _stopped.Set();
        Kill(); // does nothing once it has finished
        _thread.Join();
        try { _ffmpeg.WaitForExit(2_000); } catch { } // it keeps its file open until then
        _ffmpeg.Dispose();
        CloseFiles();
        _stopped.Dispose();
    }
}
