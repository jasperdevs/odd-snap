using System.Runtime.InteropServices;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Desktop.Tests;

public class FfmpegDownloadTests
{
    [Fact]
    public void EveryComputerWithADownloadOfOddSnapHasItsOwnFfmpeg()
    {
        var all = new[] { true, false }.SelectMany(mac => new[] { Architecture.X64, Architecture.Arm64 }.Select(processor => FfmpegDownload.Find(mac, processor))).ToList();
        Assert.Equal(4, all.Select(part => part.Address).Distinct().Count());
        Assert.Equal(4, all.Select(part => part.Hash).Distinct().Count());
        Assert.All(all, part => Assert.Equal(64, part.Hash.Length));
    }
}
