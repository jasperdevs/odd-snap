using OddSnap.Platform.Linux;
using Xunit;

namespace OddSnap.Desktop.Tests;

public sealed class CosmicCursorTests : IDisposable
{
    private readonly string _dir = Path.Combine(Path.GetTempPath(), "oddsnap-cursor-" + Guid.NewGuid().ToString("N"));

    public CosmicCursorTests() => Directory.CreateDirectory(_dir);

    public void Dispose() => Directory.Delete(_dir, recursive: true);

    private (string? Theme, int? Size) Read(string? size, string? theme)
    {
        var sizeFile = Path.Combine(_dir, "cursor_size");
        var themeFile = Path.Combine(_dir, "index.theme");
        if (size is not null)
            File.WriteAllText(sizeFile, size);
        if (theme is not null)
            File.WriteAllText(themeFile, theme);
        return CosmicCursor.Read(sizeFile, themeFile);
    }

    [Fact]
    public void ReadsCosmicSizeAndDefaultTheme()
    {
        var (theme, size) = Read("Some(25)", "[Icon Theme]\nInherits=iPadOS-Cursor-Light\n");
        Assert.Equal("iPadOS-Cursor-Light", theme);
        Assert.Equal(25, size);
    }

    [Fact]
    public void ReadsFirstInheritedTheme() => Assert.Equal("Adwaita", Read(null, "[Icon Theme]\nInherits=Adwaita, breeze\n").Theme);

    [Theory]
    [InlineData("None")]
    [InlineData("Some(0)")]
    [InlineData("Some(999)")]
    [InlineData("")]
    public void NoSizeWithoutSome(string size) => Assert.Null(Read(size, null).Size);

    [Fact]
    public void NothingWhenFilesAreMissing()
    {
        var (theme, size) = Read(null, null);
        Assert.Null(theme);
        Assert.Null(size);
    }
}
