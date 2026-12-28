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

    [Theory]
    [InlineData(true, 7u, 2u)] // hidden, embedded and metadata are all there
    [InlineData(true, 1u, 1u)] // only hidden: no embedded cursor to ask for
    [InlineData(true, 4u, 4u)] // only metadata: ask for it, the stream itself carries no cursor pixels
    [InlineData(true, null, 2u)] // an older portal does not say: ask like before
    [InlineData(false, 2u, 1u)] // only embedded offered, but no cursor was wanted: never ask for embedded then
    [InlineData(true, 0u, 1u)] // advertises nothing: fall back to the base mode
    public void TheCursorModeThatIsAskedFor(bool pointer, uint? available, uint asked) => Assert.Equal(asked, Portal.ChooseCursorMode(pointer, available));
}
