using OddSnap.Platform.Linux;
using Xunit;

namespace OddSnap.Desktop.Tests;

public sealed class PortalTests
{
    [Theory]
    [InlineData("file:///tmp/screenshot.png", "/tmp/screenshot.png")]
    [InlineData("file:////tmp/screenshot-Nr8Skw.png", "/tmp/screenshot-Nr8Skw.png")] // COSMIC
    [InlineData("file://localhost/tmp/screenshot.png", "/tmp/screenshot.png")]
    [InlineData("file:///home/me/Bilder/Bildschirmfoto%20%231%20f%C3%BCr%20dich.png", "/home/me/Bilder/Bildschirmfoto #1 für dich.png")]
    [InlineData("/usr/share/wallpapers/Next", "/usr/share/wallpapers/Next")]
    public void ThePathOfAFile(string uri, string path) => Assert.Equal(path, Portal.ToPath(uri));
}
