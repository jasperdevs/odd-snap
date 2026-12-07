using OddSnap.Capture;
using OddSnap.Models;
using OddSnap.Native;
using Xunit;

namespace OddSnap.Tests;

public class RecordedKeysTests
{
    private const uint S = 0x53, Enter = 0x0D, Shift = 0x10;

    [Fact]
    public void ShortcutsOnlyNeverShowsTypedText()
    {
        var keys = new RecordedKeys(RecordingKeys.Shortcuts);
        Assert.False(keys.Add(0, S, null, fresh: true));
        Assert.False(keys.Add(User32.MOD_SHIFT, S, "S", fresh: true)); // a capital letter in a password
        Assert.Equal("", keys.Text);
    }

    [Fact]
    public void ShowsShortcutsAndCountsRepeats()
    {
        var keys = new RecordedKeys(RecordingKeys.Shortcuts);
        Assert.False(keys.Add(0, Shift, null, fresh: true));
        Assert.True(keys.Add(User32.MOD_CONTROL | User32.MOD_SHIFT, S, null, fresh: true));
        Assert.Equal("Ctrl + Shift + S", keys.Text);
        keys.Add(User32.MOD_CONTROL | User32.MOD_SHIFT, S, null, fresh: false);
        Assert.Equal("Ctrl + Shift + S ×2", keys.Text);
        keys.Add(0, Enter, null, fresh: false);
        Assert.Equal("Enter", keys.Text);
    }

    [Fact]
    public void AllKeysCollectsTypedTextUntilItIsGone()
    {
        var keys = new RecordedKeys(RecordingKeys.All);
        keys.Add(0, 0x48, "h", fresh: true);
        keys.Add(0, 0x49, "i", fresh: false);
        Assert.Equal("hi", keys.Text);
        keys.Add(User32.MOD_CONTROL | User32.MOD_ALT, 0x45, "€", fresh: false); // AltGr+E
        Assert.Equal("hi€", keys.Text);
        keys.Add(0, 0x48, "x", fresh: true);
        Assert.Equal("x", keys.Text);
        for (int i = 0; i < 60; i++)
            keys.Add(0, 0x41, "a", fresh: false);
        Assert.Equal(28, keys.Text.Length);
    }
}
