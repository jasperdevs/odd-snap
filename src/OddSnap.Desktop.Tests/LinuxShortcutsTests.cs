using OddSnap.Platform.Linux;
using Xunit;

namespace OddSnap.Desktop.Tests;

public sealed class LinuxShortcutsTests
{
    [Theory]
    [InlineData("ALT+SHIFT+s", "<Alt><Shift>s")]
    [InlineData("CTRL+LOGO+Print", "<Control><Super>Print")]
    [InlineData("F9", "F9")]
    public void Binding_IsWrittenLikeGnomeDoes(string trigger, string expected) => Assert.Equal(expected, GnomeShortcuts.ToBinding(trigger));

    [Theory]
    [InlineData(1 | 4, 'S', 0x0A000053)]
    [InlineData(0, 0x2C, 0x01000009)]
    [InlineData(2, 0x70, 0x05000030)]
    [InlineData(8, 0xBC, 0x1000002C)]
    public void KdeKeys_AreThoseOfQt(uint modifiers, uint key, int expected) => Assert.Equal(expected, KdeShortcuts.ToKey(modifiers, key));

    [Theory]
    [InlineData("capture", "capture")]
    [InlineData("picker", "color")]
    [InlineData("gif", "record")]
    [InlineData("record-gif", "gif")]
    [InlineData("toolbar", "toolbar")]
    [InlineData("recent", "recent")]
    public void Command_StartsOddSnapWithAWordItKnows(string id, string word)
    {
        string command = GnomeShortcuts.Command("/home/me/It's OddSnap.AppImage", id);

        Assert.EndsWith($" {id} {word}", command);
        Assert.Contains(@"'/home/me/It'\''s OddSnap.AppImage'", command);
        Assert.True(Services.SingleInstanceActivationService.TryParse(word, out _));
    }
}
