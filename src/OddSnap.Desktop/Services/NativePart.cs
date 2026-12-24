namespace OddSnap.Services;

/// <summary>The large libraries come with OddSnap here: packages for one system and processor are small enough with them.</summary>
internal sealed class NativePart
{
    public static readonly NativePart ModelRunner = new(), PictureLibrary = new();

    public Task EnsureAsync(CancellationToken cancellationToken = default) => Task.CompletedTask;
    public void Ensure() { }
    public void Prepare() { }
}
