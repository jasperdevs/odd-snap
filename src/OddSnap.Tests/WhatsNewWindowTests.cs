using OddSnap.Models;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Tests;

public class WhatsNewWindowTests
{
    [Fact]
    public void AfterAnUpdate_IsShownOnce()
    {
        var settings = new AppSettings();

        Assert.True(WhatsNewWindow.IsDue(settings, "1.0", isNewHere: false, gameIsOpen: false));
        Assert.False(WhatsNewWindow.IsDue(settings, "1.0", isNewHere: false, gameIsOpen: false));
    }

    [Fact]
    public void ForSomeoneNew_IsNeverShown()
    {
        var settings = new AppSettings();

        Assert.False(WhatsNewWindow.IsDue(settings, "1.0", isNewHere: true, gameIsOpen: false));
        Assert.False(WhatsNewWindow.IsDue(settings, "1.0", isNewHere: false, gameIsOpen: false));
    }

    [Fact]
    public void DuringAGame_WaitsForTheNextStart()
    {
        var settings = new AppSettings();

        Assert.False(WhatsNewWindow.IsDue(settings, "1.0", isNewHere: false, gameIsOpen: true));
        Assert.True(WhatsNewWindow.IsDue(settings, "1.0", isNewHere: false, gameIsOpen: false));
    }

    [Fact]
    public void TurnedOff_IsNotShownAndTheVersionCountsAsSeen()
    {
        var settings = new AppSettings { ShowNewsAfterUpdate = false };

        Assert.False(WhatsNewWindow.IsDue(settings, "1.0", isNewHere: false, gameIsOpen: false));
        settings.ShowNewsAfterUpdate = true;
        Assert.False(WhatsNewWindow.IsDue(settings, "1.0", isNewHere: false, gameIsOpen: false));
    }

    [Fact]
    public void EveryUpdate_HasItsOwn()
    {
        var settings = new AppSettings { LastNewsSeen = "1.0" };

        Assert.True(WhatsNewWindow.IsDue(settings, "1.1", isNewHere: false, gameIsOpen: false));
    }

    [Fact]
    public void Notes_AreReadableWithoutMarkdown()
    {
        var notes = WhatsNewWindow.ParseNotes("## Changes\r\n- A new [website](https://example.com/).\r\n\r\n- Run `OddSnap.exe`.\n");

        Assert.Equal(["A new website.", "Run OddSnap.exe."], notes);
    }

    [Fact]
    public void Notes_OfThisVersionAreInTheApp() => Assert.NotEmpty(WhatsNewWindow.ReadNotes());
}
