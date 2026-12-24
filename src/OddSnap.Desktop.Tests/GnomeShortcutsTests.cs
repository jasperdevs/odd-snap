using OddSnap.Platform.Linux;
using Xunit;

namespace OddSnap.Desktop.Tests;

public sealed class GnomeShortcutsTests
{
    [Theory]
    [InlineData("ALT+SHIFT+s", "<Alt><Shift>s")]
    [InlineData("CTRL+LOGO+Print", "<Control><Super>Print")]
    [InlineData("F9", "F9")]
    public void Binding_IsWrittenLikeGnomeDoes(string trigger, string expected) => Assert.Equal(expected, GnomeShortcuts.ToBinding(trigger));

    [Theory]
    [InlineData("capture", "capture")]
    [InlineData("picker", "color")]
    [InlineData("gif", "record")]
    [InlineData("record-gif", "gif")]
    [InlineData("toolbar", "toolbar")]
    public void Command_StartsOddSnapWithAWordItKnows(string id, string word)
    {
        string command = GnomeShortcuts.Command("/home/me/It's OddSnap.AppImage", id);

        Assert.EndsWith($" {id} {word}", command);
        Assert.Contains(@"'/home/me/It'\''s OddSnap.AppImage'", command);
        Assert.True(Services.SingleInstanceActivationService.TryParse(word, out _));
    }
}
