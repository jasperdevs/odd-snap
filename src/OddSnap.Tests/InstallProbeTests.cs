using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class InstallProbeTests
{
    private static CancellationToken Token => TestContext.Current.CancellationToken;

    [Fact]
    public async Task FilesAloneAreNotEnough()
    {
        int tried = 0;
        var probe = new InstallProbe(() => true, _ => { tried++; return Task.FromResult(false); });
        Assert.Null(probe.Known);
        Assert.True(probe.LooksReady);
        Assert.False(await probe.CheckAsync(Token));
        Assert.False(probe.Known);
        Assert.False(probe.LooksReady);
        Assert.False(await probe.CheckAsync(Token));
        Assert.Equal(1, tried);

        probe.Set(true); // installed again
        Assert.True(await probe.CheckAsync(Token));
        Assert.Equal(1, tried);
    }

    [Fact]
    public async Task WithoutFilesNothingIsTried()
    {
        bool files = true;
        int tried = 0;
        var probe = new InstallProbe(() => files, _ => { tried++; return Task.FromResult(true); });
        Assert.True(await probe.CheckAsync(Token));
        files = false;
        Assert.False(probe.Known);
        Assert.False(await probe.CheckAsync(Token));
        Assert.Equal(1, tried);
    }

    [Fact]
    public async Task AnInstallThatEndsDuringTheCheckWins()
    {
        var answer = new TaskCompletionSource<bool>();
        var probe = new InstallProbe(() => true, _ => answer.Task);
        var check = probe.CheckAsync(Token);
        probe.Set(true);
        answer.SetResult(false);
        Assert.True(await check);
        Assert.True(probe.Known);
    }
}
