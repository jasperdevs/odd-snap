using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class WingetProgressTests : IDisposable
{
    private readonly string _root = Path.Combine(Path.GetTempPath(), "OddSnapWingetProgressTests_" + Guid.NewGuid().ToString("N"));

    [Fact]
    public void NothingIsKnownBeforeTheDownload()
    {
        Assert.Equal(default, WingetProgress.Read(_root, "Some.App"));
        Create("Some.App.1.0", "versionData.mszyml", 700);
        Assert.Equal(default, WingetProgress.Read(_root, "Some.App"));
    }

    [Fact]
    public void ADownloadThatJustGrowsHasNoPercentage()
    {
        Create("Some.App.1.0", "DO1234.tmp", 2_000_000);
        Assert.Equal(new InstallProgress(null, Replacing: false), WingetProgress.Read(_root, "Some.App"));
    }

    [Fact]
    public void AFinishedDownloadIsBeingInstalled()
    {
        Create("Some.App.1.0", "installer.zip", 2_000_000);
        Assert.True(WingetProgress.Read(_root, "Some.App").Replacing);
        Assert.False(WingetProgress.Read(_root, "Another.App").Replacing);
    }

    private void Create(string folder, string name, int bytes)
    {
        Directory.CreateDirectory(Path.Combine(_root, folder));
        File.WriteAllBytes(Path.Combine(_root, folder, name), new byte[bytes]);
    }

    public void Dispose()
    {
        if (Directory.Exists(_root))
            Directory.Delete(_root, recursive: true);
    }
}
