using System.Collections.Concurrent;

namespace OddSnap.Services;

/// <summary>Plays sounds one after the other on a thread of its own.</summary>
/// <param name="play">Plays one sound, and returns early when it is asked to and enough of it was heard.</param>
/// <param name="isSilenced">While this is so nothing is played, and what was to be played is forgotten.</param>
internal sealed class SoundQueue(Action<byte[], Func<bool>> play, Func<bool>? isSilenced = null)
{
    private const int MaxWaiting = 8;
    private readonly BlockingCollection<(Lazy<byte[]> Wav, bool ToTheEnd, int Silences)> _waiting = new(MaxWaiting);
    private readonly object _gate = new();
    private Thread? _thread;
    private volatile bool _closed;
    private int _silences;
    private readonly ManualResetEventSlim _quiet = new(true);
    private bool IsSilenced => isSilenced?.Invoke() == true;

    /// <summary>Has to stop now, whether enough of it was heard or not.</summary>
    public bool MustStop => _closed || IsSilenced;

    /// <param name="toTheEnd">A sound that waits does not cut this one short. Closing does.</param>
    public void Add(Lazy<byte[]> wav, bool toTheEnd = false)
    {
        lock (_gate)
        {
            if (MustStop)
                return;
            if (_thread is null)
            {
                _thread = new Thread(PlayAll) { IsBackground = true, Name = "OddSnapSoundPlayback" };
                _thread.Start();
            }
            _waiting.TryAdd((wav, toTheEnd, Volatile.Read(ref _silences)));
        }
    }

    private void PlayAll()
    {
        foreach (var (wav, toTheEnd, silences) in _waiting.GetConsumingEnumerable())
        {
            if (_closed)
                return;
            try
            {
                var sound = wav.Value; // is made now when it is new
                _quiet.Reset();
                if (IsSilenced || silences != Volatile.Read(ref _silences))
                    continue;
                play(sound, () => MustStop || !toTheEnd && _waiting.Count > 0);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("sound.playback", "Failed to play a queued OddSnap sound.", ex);
            }
            finally
            {
                _quiet.Set();
            }
        }
    }

    /// <summary>Call when it was just silenced. Forgets what waits, and waits until what was playing has stopped.</summary>
    public bool Silence(TimeSpan patience)
    {
        Interlocked.Increment(ref _silences);
        return _thread == Thread.CurrentThread || _quiet.Wait(patience);
    }

    /// <summary>Stops what is playing and forgets what waits. The list is not disposed: a sound that will not stop still looks at it.</summary>
    /// <returns>Whether the thread ended in time.</returns>
    public bool Close(TimeSpan patience)
    {
        lock (_gate)
        {
            _closed = true;
            _waiting.CompleteAdding();
        }
        return _thread is null || _thread == Thread.CurrentThread || _thread.Join(patience);
    }
}
