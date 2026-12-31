using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class BackgroundRuntimeJobTests
{
    private static BackgroundRuntimeJobOptions Options(string key, bool canCancel)
        => new(key, "Test", "Installing", "Ready", "Installed", "Failed") { CanCancel = canCancel };

    [Fact]
    public async Task AnInstallCanBeCancelledAndIsNotReportedAsAFailure()
    {
        var key = $"test:{Guid.NewGuid():N}";
        Assert.True(BackgroundRuntimeJobService.Start(Options(key, canCancel: true), async (_, token) =>
        {
            try { await Task.Delay(Timeout.Infinite, token); }
            catch (OperationCanceledException) { throw new InvalidOperationException("the installer was stopped"); }
        }));

        // The second half of a double-click on Install does not cancel.
        Assert.True(BackgroundRuntimeJobService.Cancel(key));
        await Task.Delay(100, TestContext.Current.CancellationToken);
        Assert.True(BackgroundRuntimeJobService.CanCancel(key));

        await Task.Delay(750, TestContext.Current.CancellationToken);
        Assert.True(BackgroundRuntimeJobService.Cancel(key));
        for (int i = 0; i < 100 && BackgroundRuntimeJobService.TryGetSnapshot(key, out var running) && running.IsRunning; i++)
            await Task.Delay(20, TestContext.Current.CancellationToken);

        Assert.True(BackgroundRuntimeJobService.TryGetSnapshot(key, out var job));
        Assert.False(job.IsRunning);
        Assert.Null(job.LastSucceeded);
        Assert.Null(job.LastError);
        Assert.False(BackgroundRuntimeJobService.Cancel(key));
    }

    [Fact]
    public async Task AMessageAfterTheEndDoesNotReplaceTheResult()
    {
        var key = $"test:{Guid.NewGuid():N}";
        IProgress<string>? late = null;
        BackgroundRuntimeJobService.Start(Options(key, canCancel: false) with { SuccessStatus = "Installed" }, (progress, _) =>
        {
            late = progress;
            return Task.CompletedTask;
        });
        for (int i = 0; i < 100 && BackgroundRuntimeJobService.TryGetSnapshot(key, out var running) && running.IsRunning; i++)
            await Task.Delay(20, TestContext.Current.CancellationToken);

        late!.Report("Downloading");
        await Task.Delay(200, TestContext.Current.CancellationToken);
        Assert.True(BackgroundRuntimeJobService.TryGetSnapshot(key, out var job));
        Assert.Equal("Installed", job.Status);
    }

    [Fact]
    public async Task RemovingSomethingCannotBeCancelled()
    {
        var key = $"test:{Guid.NewGuid():N}";
        var done = new TaskCompletionSource();
        BackgroundRuntimeJobService.Start(Options(key, canCancel: false), (_, _) => done.Task);

        Assert.False(BackgroundRuntimeJobService.CanCancel(key));
        Assert.False(BackgroundRuntimeJobService.Cancel(key));
        done.SetResult();
        await Task.Delay(50, TestContext.Current.CancellationToken);
    }
}
