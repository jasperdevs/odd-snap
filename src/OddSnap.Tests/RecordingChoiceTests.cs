using OddSnap.Models;
using OddSnap.Services;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Tests;

public sealed class RecordingChoiceTests
{
    [Theory]
    [InlineData("clip.mp4", "MP4|*.mp4", 1)]
    [InlineData("clip.webm", "WEBM|*.webm", 1)]
    [InlineData("clip.MKV", "MKV|*.mkv", 1)]
    [InlineData("clip.gif", "GIF|*.gif", 1)]
    [InlineData("shot.png", "PNG|*.png|JPEG|*.jpg;*.jpeg|WebP|*.webp|BMP|*.bmp|PDF|*.pdf", 1)]
    [InlineData("shot.jpg", "PNG|*.png|JPEG|*.jpg;*.jpeg|WebP|*.webp|BMP|*.bmp|PDF|*.pdf", 2)]
    [InlineData("shot.webp", "PNG|*.png|JPEG|*.jpg;*.jpeg|WebP|*.webp|BMP|*.bmp|PDF|*.pdf", 3)]
    [InlineData("shot.bmp", "PNG|*.png|JPEG|*.jpg;*.jpeg|WebP|*.webp|BMP|*.bmp|PDF|*.pdf", 4)]
    [InlineData(null, "PNG|*.png|JPEG|*.jpg;*.jpeg|WebP|*.webp|BMP|*.bmp|PDF|*.pdf", 1)]
    public void Issue94_SavingOffersTheTypeTheCaptureHas(string? path, string filter, int index)
    {
        Assert.Equal((filter, index), ToastWindow.GetSaveDialogFilter(path));
        Assert.Equal(index == 1 && !filter.StartsWith("PNG", StringComparison.Ordinal), ToastWindow.IsRecordingFile(path));
    }

    [Fact]
    public void Issue95_GifHasItsOwnShortcutNextToRecord()
    {
        var settings = new AppSettings();
        settings.SetToolHotkey("_record", 2, 0x52);
        settings.SetToolHotkey("_recordGif", 2, 0x47);

        Assert.Contains(ToolDef.HotkeyOnlyActions, action => action.Id == "_recordGif");
        Assert.Equal((2u, 0x52u), settings.GetToolHotkey("_record"));
        Assert.Equal((2u, 0x47u), settings.GetToolHotkey("_recordGif"));
    }

    [Theory]
    [InlineData(new[] { "3.10", "3.13", "3.14" }, "-3.13")]
    [InlineData(new[] { "3.11", "3.14" }, "-3.11")]
    [InlineData(new[] { "3.14" }, "-3.14")]
    [InlineData(new[] { "3.10" }, null)]
    public void LocalTranslationPicksASupportedPython(string[] versions, string? expected)
        => Assert.Equal(expected, PrivatePythonEnvironment.SelectLauncherArgument(
            versions.Select(version => new PythonLauncherSelector.LauncherEntry($"-{version}", version, "", false)).ToList()));

    [Theory]
    [InlineData(10, 0)]
    [InlineData(23, 1)]
    [InlineData(70, 2)]
    [InlineData(500, 3)]
    public void ADraggedRowLandsWhereItsMiddleIs(double center, int expected)
        => Assert.Equal(expected, ToolRowDrag.GetInsertIndex(
            [new System.Windows.Rect(0, 0, 100, 44), new System.Windows.Rect(0, 44, 100, 44), new System.Windows.Rect(0, 88, 100, 44)], center));

    [Fact]
    public void DraggingOnlyScrollsNearAnEdge()
    {
        Assert.Equal(0, ToolRowDrag.GetScrollSpeed(300, 600));
        Assert.True(ToolRowDrag.GetScrollSpeed(10, 600) < ToolRowDrag.GetScrollSpeed(40, 600));
        Assert.True(ToolRowDrag.GetScrollSpeed(595, 600) > ToolRowDrag.GetScrollSpeed(560, 600));
    }
}
