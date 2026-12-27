using System.Drawing;
using System.Windows.Media.Imaging;
using OddSnap.Helpers;
using OddSnap.Services;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Tests;

/// <summary>History and the recent captures show small pictures saved on disk, and must not show an old one.</summary>
public sealed class SavedThumbnailTests : IDisposable
{
    private readonly string _directory = Directory.CreateTempSubdirectory("oddsnap-thumbnails-").FullName;
    private readonly string _capture;

    public SavedThumbnailTests() => _capture = Path.Combine(_directory, "capture.png");

    public void Dispose()
    {
        foreach (var file in Saved())
            File.Delete(file);
        Directory.Delete(_directory, true);
    }

    [Fact]
    public void TheSavedOneIsReadInsteadOfTheWholePicture()
    {
        Draw(_capture, Color.Red);
        Assert.Equal(Color.Red.ToArgb(), Load(out var save));
        Assert.Empty(Saved()); // whoever shows it decides when
        save!();

        Draw(Assert.Single(Saved()), Color.Blue);
        Assert.Equal(Color.Blue.ToArgb(), Load(out save));
        Assert.Null(save);
    }

    [Fact]
    public void AnEditedCaptureGetsANewOne()
    {
        Draw(_capture, Color.Red);
        Load(out var save);
        save!();

        Draw(_capture, Color.Lime);
        Assert.Equal(Color.Lime.ToArgb(), Load(out save));
        Assert.NotNull(save);
    }

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void ACaptureEditedOrDeletedBeforeSavingKeepsNoOldOne(bool edited)
    {
        Draw(_capture, Color.Red);
        Load(out var save);
        if (edited)
            Draw(_capture, Color.Lime);
        else
            File.Delete(_capture);
        save!();
        Assert.Empty(Saved());
    }

    [Fact]
    public void ADamagedOneIsMadeAgain()
    {
        Draw(_capture, Color.Red);
        Load(out var save);
        save!();
        var saved = Assert.Single(Saved());
        File.WriteAllText(saved, "not a picture");

        Assert.Equal(Color.Red.ToArgb(), Load(out save));
        save!();
        Assert.Equal(saved, Assert.Single(Saved()));
        Assert.Equal(Color.Red.ToArgb(), Load(out save));
        Assert.Null(save);
    }

    [Fact]
    public void NothingIsSavedForAMissingOrDamagedCapture()
    {
        Assert.Null(Load(out var save));
        Assert.Null(save);
        File.WriteAllText(_capture, "not a picture");
        Assert.Null(Load(out save));
        Assert.Null(save);
    }

    private int? Load(out Action? save)
    {
        if (SettingsWindow.LoadThumbnailSource(_capture, _capture, HistoryKind.Image, out save) is not { } picture)
            return null;
        var pixel = new int[1];
        new FormatConvertedBitmap(picture, System.Windows.Media.PixelFormats.Bgra32, null, 0).CopyPixels(new System.Windows.Int32Rect(5, 5, 1, 1), pixel, 4, 0);
        return pixel[0];
    }

    private string[] Saved() => Directory.Exists(HistoryService.ImageThumbnailDir)
        ? Directory.GetFiles(HistoryService.ImageThumbnailDir, HistoryEntryUtilities.GetStablePathKey(_capture) + "*")
        : [];

    private static void Draw(string path, Color color)
    {
        using var picture = new Bitmap(400, 200);
        using (var graphics = Graphics.FromImage(picture))
            graphics.Clear(color);
        picture.Save(path, System.Drawing.Imaging.ImageFormat.Png);
        // Also when both are made within one tick of the clock of the disk, and as large.
        File.SetLastWriteTimeUtc(path, new DateTime(2026, 1, 1, 0, 0, 0, DateTimeKind.Utc).AddMinutes(color.G));
    }
}
