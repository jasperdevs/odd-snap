using System.Diagnostics;

namespace OddSnap.Capture;

/// <summary>Keeps track of paused time, so a recording continues where it stopped instead of showing a frozen gap.</summary>
internal sealed class RecordingPause
{
    private readonly object _gate = new();
    private bool _paused;
    private long _pausedSince;
    private long _pausedTicks;

    public bool IsPaused
    {
        get { lock (_gate) return _paused; }
    }

    /// <summary>All paused time so far, in <see cref="Stopwatch"/> ticks, including the current pause.</summary>
    public long TotalTicks
    {
        get { lock (_gate) return _pausedTicks + (_paused ? Stopwatch.GetTimestamp() - _pausedSince : 0); }
    }

    public void Set(bool paused)
    {
        lock (_gate)
        {
            if (_paused == paused)
                return;

            if (paused)
                _pausedSince = Stopwatch.GetTimestamp();
            else
                _pausedTicks += Stopwatch.GetTimestamp() - _pausedSince;
            _paused = paused;
            Monitor.PulseAll(_gate);
        }
    }

    public void WaitWhilePaused(CancellationToken cancellationToken)
    {
        lock (_gate)
        {
            while (_paused && !cancellationToken.IsCancellationRequested)
                Monitor.Wait(_gate, 50);
        }
    }

    /// <summary>Recorded time since <paramref name="startTicks"/>.</summary>
    public TimeSpan GetActiveTime(long startTicks) => Stopwatch.GetElapsedTime(startTicks + TotalTicks);
}
