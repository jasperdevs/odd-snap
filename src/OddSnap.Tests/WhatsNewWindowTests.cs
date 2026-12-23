using System.IO;
using OddSnap.Models;
using OddSnap.Services;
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
        settings.LastNewsSeen = "1.0";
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
    public void WithoutInternet_ComesAtTheNextStart()
    {
        var settings = new AppSettings();

        // Only what shows the notes marks them as seen.
        Assert.True(WhatsNewWindow.IsDue(settings, "1.0", isNewHere: false, gameIsOpen: false));
        Assert.True(WhatsNewWindow.IsDue(settings, "1.0", isNewHere: false, gameIsOpen: false));
    }

    [Fact]
    public void Notes_AreTheChangesOfTheReleaseWithoutMarkdown()
    {
        var notes = ReleaseNotes.Parse("""
            <p><a href="https://example.com/setup.exe">Setup</a></p>

            - A download, which is not a change.

            ## What's new

            ### New
            - **New website.** Visit [example.com](https://example.com/).
            - Run `OddSnap.exe`.

            Found a bug? [Report it here](https://example.com/).

            ## Other downloads
            - Not a change either.
            """.ReplaceLineEndings("\r\n"));

        Assert.Equal([new("New", IsHeading: true), new("Visit example.com.", "New website."), new("Run OddSnap.exe.")], notes);
    }

    [Theory]
    [InlineData("")]
    [InlineData("## Changes\n- From an older release.")]
    [InlineData("## What's new\n### New\n")]
    public void Notes_WithoutChanges_AreEmpty(string body) => Assert.Empty(ReleaseNotes.Parse(body));

    [Fact]
    public void TheNextRelease_HasNotesForTheApp()
    {
        var folder = new DirectoryInfo(AppContext.BaseDirectory);
        while (!File.Exists(Path.Combine(folder!.FullName, "docs", "CHANGELOG.md")))
            folder = folder.Parent;

        Assert.NotEmpty(ReleaseNotes.Parse("## What's new\n" + File.ReadAllText(Path.Combine(folder.FullName, "docs", "CHANGELOG.md"))));
    }
}
