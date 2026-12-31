namespace OddSnap.Services;

/// <summary>
/// Whether something that needs Python packages works. Its files being there is not enough: the packages can be gone or broken.
/// Trying them takes seconds, so a good answer is kept while the files are there, and a bad one for a while.
/// </summary>
internal sealed class InstallProbe(Func<bool> hasFiles, Func<CancellationToken, Task<bool>> packagesWork)
{
    private static readonly TimeSpan KeepBroken = TimeSpan.FromMinutes(10);

    private readonly object _gate = new();
    private bool? _works;
    private long _since;
    private int _changes;

    /// <summary>What is known without trying the packages. Null when that has to be done first.</summary>
    public bool? Known => hasFiles() ? Remembered : false;

    /// <summary>False only when it surely does not work, for when trying it comes next anyway.</summary>
    public bool LooksReady => Known != false;

    private bool? Remembered
    {
        get
        {
            lock (_gate)
                return _works == false && Environment.TickCount64 - _since > KeepBroken.TotalMilliseconds ? null : _works;
        }
    }

    public async Task<bool> CheckAsync(CancellationToken cancellationToken)
    {
        if (Known is { } known)
            return known;

        int changes;
        lock (_gate)
            changes = _changes;
        bool works = await packagesWork(cancellationToken).ConfigureAwait(false);
        lock (_gate)
        {
            // Installed, removed or used meanwhile: that is newer.
            if (changes == _changes)
                Remember(works);
        }

        return Known ?? works;
    }

    public void Set(bool works)
    {
        lock (_gate)
        {
            _changes++;
            Remember(works);
        }
    }

    private void Remember(bool works)
    {
        _works = works;
        _since = Environment.TickCount64;
    }
}
