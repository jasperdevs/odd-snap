using Windows.ApplicationModel.Store.Preview.InstallControl;

namespace OddSnap.Services;

/// <summary>Checks and updates one app of the Microsoft Store without opening the store.</summary>
internal static class StoreUpdates
{
    private const string ClientId = "OddSnap";
    private static readonly TimeSpan Interval = TimeSpan.FromMilliseconds(300);

    public static async Task<bool> HasUpdateAsync(string productId, CancellationToken cancellationToken)
        => await FindAsync(productId, install: false, cancellationToken).ConfigureAwait(false) is not null;

    /// <param name="report">How far it is, on any thread.</param>
    public static async Task UpdateAsync(string productId, Action<InstallProgress> report, CancellationToken cancellationToken)
    {
        if (await FindAsync(productId, install: true, cancellationToken).ConfigureAwait(false) is not { } update)
            return; // the store was faster

        InstallProgress last = default;
        while (true)
        {
            var status = update.GetCurrentStatus();
            switch (status.InstallState)
            {
                case AppInstallState.Completed:
                    return;
                case AppInstallState.Canceled:
                    throw new InvalidOperationException("The update was cancelled in the Microsoft Store.");
                case AppInstallState.Error:
                    throw status.ErrorCode ?? new InvalidOperationException("The Microsoft Store could not finish the update.");
            }

            bool replacing = status.InstallState == AppInstallState.Installing;
            var now = new InstallProgress(
                !replacing && status.PercentComplete > 0 ? Math.Round(Math.Clamp(status.PercentComplete / 100, 0, 0.99), 2) : null,
                replacing);
            if (now != last)
                report(last = now);

            await Task.Delay(Interval, cancellationToken).ConfigureAwait(ConfigureAwaitOptions.SuppressThrowing);
            if (cancellationToken.IsCancellationRequested)
            {
                update.Cancel();
                cancellationToken.ThrowIfCancellationRequested();
            }
        }
    }

    private static async Task<AppInstallItem?> FindAsync(string productId, bool install, CancellationToken cancellationToken)
        => await new AppInstallManager()
            .SearchForUpdatesAsync(productId, "", "", ClientId, new AppUpdateOptions { AutomaticallyDownloadAndInstallUpdateIfFound = install })
            .AsTask(cancellationToken)
            .ConfigureAwait(false);
}
