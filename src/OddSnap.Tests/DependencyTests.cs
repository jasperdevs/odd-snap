using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class DependencyTests
{
    [Theory]
    [InlineData("FFmpeg for yt-dlp yt-dlp.FFmpeg N-124716-g054dffd133-20260531 N-128251-g6d1bfd7609-20261031", "yt-dlp.FFmpeg", "N-128251-g6d1bfd7609-20261031")]
    [InlineData("Python 3.13.5 (64-bit) Python.Python.3.13 3.13.5 3.13.17", "Python.Python.3.13", "3.13.17")]
    [InlineData("FFmpeg Gyan.FFmpeg.Essentials < 8.0 9.0.2 winget", "Gyan.FFmpeg.Essentials", "9.0.2")]
    [InlineData("Python 3.13 Python.Python.3.13 3.13.17", "Python.Python.3.13", null)]
    [InlineData("Python 3.12 Python.Python.3.12 3.12.1 3.12.9", "Python.Python.3.13", null)]
    public void NewerVersionIsReadFromThePackageRow(string row, string id, string? expected)
        => Assert.Equal(expected, WingetPackages.ParseAvailableVersion($"Nom  ID  Version  Disponible\r\n-----\r\n{row}\r\n1 mise à niveau.\r\n", id));

    [Theory]
    [InlineData(@"C:\Users\a\AppData\Local\Microsoft\WinGet\Packages\Gyan.FFmpeg.Essentials_Microsoft.Winget.Source_8wekyb3d8bbwe\ffmpeg-9.0.2-essentials_build\bin\ffmpeg.exe", "Gyan.FFmpeg.Essentials")]
    [InlineData(@"C:\Users\a\scoop\shims\ffmpeg.exe", null)]
    [InlineData(@"C:\ffmpeg\bin\ffmpeg.exe", null)]
    public void OnlyWhatWingetUnpackedIsUpdatedWithWinget(string path, string? expected)
        => Assert.Equal(expected, WingetPackages.PackageIdFromPath(path));

    [Theory]
    [InlineData("ffmpeg version 9.0.2-essentials_build-www.gyan.dev Copyright (c) 2000-2026", "9.0.2")]
    [InlineData("ffmpeg version n8.0.1 Copyright (c) 2000-2026", "8.0.1")]
    [InlineData("ffmpeg version N-124716-g054dffd133-20260531 Copyright (c) 2000-2026", "N-124716-g054dffd133-20260531")]
    [InlineData("", null)]
    public void FfmpegVersionIsShort(string output, string? expected)
        => Assert.Equal(expected, DependencyService.ParseFfmpegVersion(output));

    [Theory]
    [InlineData("8.0", "9.0.2", UpdateState.Available)]
    [InlineData("9.0.2", "9.0.2", UpdateState.UpToDate)]
    [InlineData("10.0", "9.0.2", UpdateState.UpToDate)]
    [InlineData("N-124716-g054dffd133-20260531", "9.0.2", UpdateState.Unknown)]
    [InlineData("9.0.2", null, UpdateState.Unknown)]
    internal void ACopyFromElsewhereIsComparedWithTheNewest(string installed, string? newest, UpdateState expected)
        => Assert.Equal(expected, DependencyService.Compare(installed, newest));

    [Fact]
    public void NewestVersionIsReadFromThePackageRow()
        => Assert.Equal("9.0.2", WingetPackages.ParseVersion("Name  ID  Version\r\n-----\r\nFFmpeg (Essentials Build) Gyan.FFmpeg.Essentials 9.0.2\r\n", "Gyan.FFmpeg.Essentials"));

    [Fact]
    public void InstallsForThisUserAndNeverAsks()
    {
        var install = WingetPackages.InstallArguments("Python.Python.3.13", "InstallLauncherAllUsers=0");
        Assert.Equal("user", install[install.ToList().IndexOf("--scope") + 1]);
        Assert.Equal("InstallLauncherAllUsers=0", install[install.ToList().IndexOf("--custom") + 1]);
        Assert.Contains("--disable-interactivity", install);
        Assert.DoesNotContain("--custom", WingetPackages.InstallArguments("Gyan.FFmpeg.Essentials"));
        Assert.DoesNotContain("--scope", WingetPackages.UpdateArguments("Gyan.FFmpeg.Essentials"));
    }
}
