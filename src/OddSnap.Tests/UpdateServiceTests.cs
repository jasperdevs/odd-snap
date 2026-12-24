using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class UpdateServiceTests
{
    private const string Feed = """{"Assets":[{"PackageId":"JasperDevs.OddSnap","Version":"0.10.2","Type":"Full","FileName":"OddSnap-Update-0.10.2-win-x64-full.nupkg","SHA1":"2C3C4A7FB42E3B76F93548F4F31D93417623C762","Size":86778786}]}""";

    [Theory]
    [InlineData("win-x64", "App-OddSnap-Setup-x64.exe")]
    [InlineData("win-x86", "App-OddSnap-Setup-x86.exe")]
    [InlineData("win-arm64", "App-OddSnap-Setup-arm64.exe")]
    [InlineData("linux-x64", "App-OddSnap-Linux-x64.AppImage")]
    [InlineData("osx-arm64", "App-OddSnap-Mac-arm64.dmg")]
    public void TheManualDownloadIsTheInstallerForThisPc(string channel, string installer)
    {
        var result = UpdateService.ReadFeed(Feed, new Version(0, 10, 1, 0), channel);
        Assert.Equal("https://github.com/jasperdevs/odd-snap/releases/download/v0.10.2/" + installer, result.DownloadUrl);
    }

    [Theory]
    [InlineData("0.9.1.0", true)]
    [InlineData("0.10.1.0", true)]
    [InlineData("0.10.2.0", false)]
    [InlineData("0.11.0.0", false)]
    public void OnlyANewerReleaseIsAnUpdate(string current, bool expected)
    {
        var result = UpdateService.ReadFeed(Feed, Version.Parse(current), "win-x64");
        Assert.Equal(expected, result.IsUpdateAvailable);
        Assert.Equal("v0.10.2", result.LatestVersionLabel);
    }

    [Theory]
    [InlineData("")]
    [InlineData("<html></html>")]
    [InlineData("{}")]
    [InlineData("""{"Assets":[]}""")]
    public void AnUnusableResponseIsAFailedCheck(string feed)
        => Assert.Throws<InvalidOperationException>(() => UpdateService.ReadFeed(feed, new Version(0, 10, 1, 0), "win-x64"));
}
