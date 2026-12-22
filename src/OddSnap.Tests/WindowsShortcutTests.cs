using OddSnap.Native;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

/// <summary>Win+Shift+S and the like, which Windows would otherwise keep (#108).</summary>
public class WindowsShortcutTests
{
    private const uint S = 0x53, D = 0x44;
    private const uint WinShift = User32.MOD_WIN | User32.MOD_SHIFT;

    private static Func<int, bool> Down(params int[] keys) => keys.Contains;

    [Fact]
    public void TakesOnlyTheChosenShortcut_OncePerPress_UntilItsKeyIsReleased()
    {
        int presses = 0;
        var hook = new WindowsShortcutHook((modifiers, key) =>
        {
            if ((modifiers, key) != (WinShift, S))
                return false;
            presses++;
            return true;
        });
        var winShift = Down(User32.VK_LWIN, User32.VK_SHIFT);

        Assert.False(hook.Takes(S, down: true, Down()));                                  // typing
        Assert.False(hook.Takes(S, down: true, Down(User32.VK_LWIN)));                    // Win+S stays Windows' own
        Assert.False(hook.Takes(D, down: true, winShift));
        Assert.False(hook.Takes(S, down: true, Down(User32.VK_LWIN, User32.VK_SHIFT, User32.VK_CONTROL)));
        Assert.Equal(0, presses);

        Assert.True(hook.Takes(S, down: true, winShift));
        Assert.True(hook.Takes(S, down: true, winShift));                                 // repeats while held
        Assert.True(hook.Takes(S, down: true, Down()));                                   // Win let go first: no "s" is typed
        Assert.True(hook.Takes(S, down: false, Down()));
        Assert.Equal(1, presses);

        Assert.False(hook.Takes(S, down: false, Down()));
        Assert.True(hook.Takes(S, down: true, Down(User32.VK_RWIN, User32.VK_SHIFT)));
        Assert.True(hook.Takes(S, down: false, Down()));
        Assert.Equal(2, presses);
    }

    [Fact]
    public void ModifiersAlwaysPass_AndAClosedHookOnlyFinishesTheKeyInHand()
    {
        var everything = new WindowsShortcutHook((_, _) => true);
        var win = Down(User32.VK_LWIN);
        foreach (uint modifier in new uint[] { 0x10, 0x11, 0x12, 0x5B, 0x5C, 0xA0, 0xA3, 0xA5 })
            Assert.False(everything.Takes(modifier, down: true, win));

        // Chosen in Settings: the box's hook closes and the shortcut's own opens, with the keys still down.
        Assert.True(everything.Takes(D, down: true, win));
        everything.Dispose();
        int presses = 0;
        var inUse = new WindowsShortcutHook((_, _) => ++presses > 0);
        Assert.True(inUse.Takes(D, down: true, win));
        Assert.Equal(0, presses);
        Assert.True(inUse.Takes(D, down: false, win));
        Assert.False(everything.Takes(D, down: true, win));
    }
}
