using System.Collections.Concurrent;

namespace OddSnap.Services;

/// <summary>Plays sounds one after the other on a thread of its own.</summary>
/// <param name="play">Plays one sound, and returns early when it is asked to and enough of it was heard.</param>
internal sealed class SoundQueue(Action<byte[], Func<bool>> play)
{
    private const int MaxWaiting = 8;
    private readonly BlockingCollection<(Lazy<byte[]> Wav, bool ToTheEnd)> _waiting = new(MaxWaiting);
    private readonly object _gate = new();
    private Thread? _thread;
    private volatile bool _closed;

    /// <param name="toTheEnd">A sound that waits does not cut this one short. Closing does.</param>
    public void Add(Lazy<byte[]> wav, bool toTheEnd = false)
    {
        lock (_gate)
        {
            if (_closed)
                return;
            if (_thread is null)
            {
                _thread = new Thread(PlayAll) { IsBackground = true, Name = "OddSnapSoundPlayback" };
                _thread.Start();
            }
            _waiting.TryAdd((wav, toTheEnd));
        }
    }

    private void PlayAll()
    {
        foreach (var (wav, toTheEnd) in _waiting.GetConsumingEnumerable())
        {
            if (_closed)
                return;
            try
            {
                play(wav.Value, () => _closed || !toTheEnd && _waiting.Count > 0);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("sound.playback", "Failed to play a queued OddSnap sound.", ex);
            }
        }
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
