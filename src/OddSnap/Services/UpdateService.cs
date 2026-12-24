using System.Net;
using System.Net.Http;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
#if !STORE
using NuGet.Versioning;
using Velopack;
#endif

namespace OddSnap.Services;

/// <param name="DownloadUrl">The installer for this PC, for when OddSnap can't update itself.</param>
public sealed record UpdateCheckResult(
    string LatestVersionLabel,
    string DownloadUrl,
    bool IsUpdateAvailable,
    string StatusMessage);

public static class UpdateService
{
#if !STORE
    /// <summary>
    /// The files of the newest release. These are plain downloads: GitHub's API only allows 60 requests an hour
    /// for everyone behind the same address, which made updates fail.
    /// </summary>
    public const string LatestFilesUrl = ReleasesUrl + "/latest/download";

    private const string ReleasesUrl = "https://github.com/jasperdevs/odd-snap/releases";
    private const long MaxFeedBytes = 1L * 1024 * 1024;
    private static readonly TimeSpan CacheDuration = TimeSpan.FromMinutes(15);

    private static readonly HttpClient Http = CreateHttpClient();
    private static readonly SemaphoreSlim CheckGate = new(1, 1);
    private static UpdateCheckResult? _cached;
    private static DateTimeOffset _cachedAt;
#endif

    public static Version GetCurrentVersion()
    {
        var version = Assembly.GetExecutingAssembly().GetName().Version;
        return version is null
            ? new Version(0, 0, 0)
            : new Version(version.Major, version.Minor, Math.Max(version.Build, 0), Math.Max(version.Revision, 0));
    }

    public static string GetCurrentVersionLabel()
    {
        var v = GetCurrentVersion();
        // Show 3-part "v0.6.2" unless revision is non-zero
        return v.Revision > 0 ? $"v{v}" : $"v{v.Major}.{v.Minor}.{v.Build}";
    }

    public static string GetRuntimeChannel()
    {
        string system = OperatingSystem.IsWindows() ? "win" : OperatingSystem.IsMacOS() ? "osx" : "linux";
        return system + RuntimeInformation.ProcessArchitecture switch
        {
            Architecture.X86 when OperatingSystem.IsWindows() => "-x86",
            Architecture.Arm64 => "-arm64",
            _ => "-x64"
        };
    }

#if STORE
    public static Task<UpdateCheckResult> CheckForUpdatesAsync(bool forceRefresh = false, CancellationToken cancellationToken = default)
        => Task.FromException<UpdateCheckResult>(new NotSupportedException("The Microsoft Store updates this version of OddSnap."));
#else
    public static async Task<UpdateCheckResult> CheckForUpdatesAsync(bool forceRefresh = false, CancellationToken cancellationToken = default)
    {
        await CheckGate.WaitAsync(cancellationToken).ConfigureAwait(false);
        try
        {
            if (!forceRefresh && _cached is { } cached && DateTimeOffset.UtcNow - _cachedAt < CacheDuration)
                return cached;

            var feed = await DownloadFeedAsync(cancellationToken).ConfigureAwait(false);
            _cached = ReadFeed(feed, GetCurrentVersion(), GetRuntimeChannel());
            _cachedAt = DateTimeOffset.UtcNow;
            return _cached;
        }
        finally
        {
            CheckGate.Release();
        }
    }

    internal static UpdateCheckResult ReadFeed(string feed, Version currentVersion, string channel)
    {
        SemanticVersion? latest;
        try
        {
            latest = VelopackAssetFeed.FromJson(feed).Assets.Max(asset => asset.Version);
        }
        catch (Exception ex)
        {
            throw new InvalidOperationException("GitHub returned an unreadable update response. Try again later or open GitHub Releases manually.", ex);
        }

        if (latest is null)
            throw new InvalidOperationException("GitHub did not return a latest OddSnap release. Try again later or open GitHub Releases manually.");

        var label = $"v{latest}";
        var isUpdateAvailable = new Version(latest.Major, latest.Minor, latest.Patch, 0) > currentVersion;
        return new UpdateCheckResult(
            label,
            $"{ReleasesUrl}/download/{label}/{GetInstallerName(channel)}",
            isUpdateAvailable,
            isUpdateAvailable
                ? $"Update available: {label} (current {GetCurrentVersionLabel()})"
                : $"You're up to date on {GetCurrentVersionLabel()}");
    }

    /// <summary>As named in .github/workflows/release.yml and scripts/desktop/pack.sh.</summary>
    internal static string GetInstallerName(string channel) => channel.Split('-') switch
    {
        ["linux", var processor] => $"App-OddSnap-Linux-{processor}.AppImage",
        ["osx", var processor] => $"App-OddSnap-Mac-{processor}.dmg",
        [_, var processor] => $"App-OddSnap-Setup-{processor}.exe",
        _ => throw new ArgumentException($"Unknown channel {channel}.", nameof(channel))
    };

    private static async Task<string> DownloadFeedAsync(CancellationToken cancellationToken)
    {
        try
        {
            using var response = await Http.GetAsync(
                $"{LatestFilesUrl}/releases.{GetRuntimeChannel()}.json",
                HttpCompletionOption.ResponseHeadersRead,
                cancellationToken).ConfigureAwait(false);
            if (!response.IsSuccessStatusCode)
            {
                string detail = response.StatusCode switch
                {
                    HttpStatusCode.Forbidden or HttpStatusCode.TooManyRequests => "GitHub is rate-limiting update checks right now.",
                    HttpStatusCode.NotFound => "GitHub did not return a latest OddSnap release.",
                    HttpStatusCode.ServiceUnavailable => "GitHub Releases is temporarily unavailable.",
                    HttpStatusCode.GatewayTimeout => "GitHub Releases timed out.",
                    _ => LocalizationService.Format("GitHub returned HTTP {0}.", (int)response.StatusCode)
                };
                throw new InvalidOperationException(LocalizationService.Translate(detail) + " " + LocalizationService.Translate("Try again later or open GitHub Releases manually."));
            }

            var bytes = await HttpContentReader.ReadLimitedBytesAsync(response.Content, MaxFeedBytes, cancellationToken).ConfigureAwait(false);
            return Encoding.UTF8.GetString(bytes).TrimStart('\uFEFF');
        }
        catch (TaskCanceledException ex) when (!cancellationToken.IsCancellationRequested)
        {
            throw new InvalidOperationException("The update check timed out. Check your connection and try again.", ex);
        }
        catch (HttpRequestException ex)
        {
            throw new InvalidOperationException("OddSnap could not reach GitHub Releases. Check your internet connection and try again.", ex);
        }
    }

    private static HttpClient CreateHttpClient()
    {
        var client = new HttpClient
        {
            Timeout = TimeSpan.FromSeconds(8)
        };
        client.DefaultRequestHeaders.UserAgent.ParseAdd($"OddSnap/{GetCurrentVersionLabel()}");
        return client;
    }
#endif
}
