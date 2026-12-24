namespace OddSnap.Platform;

/// <summary>Does something once when it is disposed.</summary>
internal sealed class Undo(Action undo) : IDisposable
{
    private Action? _undo = undo;
    public void Dispose() => Interlocked.Exchange(ref _undo, null)?.Invoke();
}
