using OddSnap.Platform.Linux;
using Xunit;

namespace OddSnap.Desktop.Tests;

public sealed class CosmicCursorTests
{
    [Theory]
    [InlineData("Some(25)", "[Icon Theme]\nInherits=Bibata\n", "Bibata", 25)]
    [InlineData("None", "[Icon Theme]\nInherits=Adwaita, breeze\n", "Adwaita", null)]
    [InlineData("Some(0)", "[Icon Theme]\n", null, null)]
    [InlineData("Some(999)", "Inherits=", null, null)]
    [InlineData(null, null, null, null)]
    public void TheCursorIsTheOneOfTheDesktop(string? sizeText, string? themeText, string? theme, int? size)
    {
        var folder = Directory.CreateTempSubdirectory("oddsnap-cursor");
        try
        {
            string sizeFile = Path.Combine(folder.FullName, "cursor_size"), themeFile = Path.Combine(folder.FullName, "index.theme");
            if (sizeText is not null)
                File.WriteAllText(sizeFile, sizeText);
            if (themeText is not null)
                File.WriteAllText(themeFile, themeText);
            Assert.Equal((theme, size), CosmicCursor.Read(sizeFile, themeFile));
        }
        finally
        {
            folder.Delete(recursive: true);
        }
    }
}
