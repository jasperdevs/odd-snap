using OddSnap.UI;
using Xunit;

namespace OddSnap.Tests;

public sealed class SettingsSearchMatcherTests
{
    private static int Score(string query, string title, params string[] details) => SettingsSearchMatcher.Score(query, [title], details);

    [Theory]
    [InlineData("hotkey", "Rectangle select", "Keyboard shortcuts")]
    [InlineData("webcam", "Show camera in recordings", "")]
    [InlineData("directory", "Save folder", "")]
    [InlineData("export", "Back up settings", "")]
    [InlineData("autostart", "Launch on startup", "")]
    [InlineData("folder save", "Save folder", "")]
    [InlineData("SAVE FOL", "Save folder", "")]
    public void FindsSettingsByOtherWordsAndAnyOrder(string query, string title, string details)
        => Assert.True(Score(query, title, details) > 0);

    [Theory]
    [InlineData("save banana", "Save folder")]
    [InlineData("", "Save folder")]
    [InlineData("xyz", "Save folder")]
    public void IgnoresSettingsThatDoNotMatchEveryWord(string query, string title)
        => Assert.Equal(0, Score(query, title));

    [Fact]
    public void TitleMatchesRankAboveDescriptions()
    {
        int start = Score("sound", "Sound pack");
        int inside = Score("sound", "Mute capture sounds");
        int description = Score("sound", "Custom file", "Choose the sounds OddSnap plays.");

        Assert.True(start > inside);
        Assert.True(inside > description);
        Assert.True(description > 0);
    }
}
