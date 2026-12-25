using System.Diagnostics;
using System.Drawing;
using System.IO;
using OddSnap.Capture;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class RecordingPlayerTests
{
    private static readonly Rectangle Screen = new(0, 0, 2560, 1440), Second = new(2560, 0, 1920, 1080);

    [Fact]
    public void DraggingToTheLastPixelTakesTheWholeScreen()
    {
        Assert.Equal(Screen, ScreenEdges.Reach(new Rectangle(0, 0, 2559, 1439), new Point(2559, 1439), [Screen, Second]));
        Assert.Equal(new Rectangle(2600, 10, 1880, 1070), ScreenEdges.Reach(new Rectangle(2600, 10, 1879, 1069), new Point(4479, 1079), [Screen, Second]));
        // Only the side that the mouse is at.
        Assert.Equal(new Rectangle(100, 0, 2460, 500), ScreenEdges.Reach(new Rectangle(100, 0, 2459, 500), new Point(2559, 500), [Screen, Second]));
    }

    [Fact]
    public void OtherAreasStayAsTheyWereDragged()
    {
        foreach (var area in (Rectangle[])[new(5, 5, 100, 100), new(0, 0, 2558, 1438), new(2559, 0, 0, 0)])
            Assert.Equal(area, ScreenEdges.Reach(area, new Point(area.Right, area.Bottom), [Screen, Second]));

        // Dragged up and to the left from the corner: the far sides are where it began, not where the mouse is.
        var back = new Rectangle(10, 10, 2549, 1429);
        Assert.Equal(back, ScreenEdges.Reach(back, new Point(10, 10), [Screen, Second]));
        // Across two screens, past where the lower one ends: the mouse is on the taller one and not at its end.
        var across = new Rectangle(2000, 100, 1000, 979);
        Assert.Equal(across, ScreenEdges.Reach(across, new Point(2000, 1079), [Screen, Second]));
    }

    [Theory]
    [InlineData(-40, 10, 100, 50, 60, 50)] // a window partly beyond the left edge: no wider than what is on the screen
    [InlineData(10, -30, 50, 100, 50, 70)]
    [InlineData(150, 150, 100, 100, 50, 50)]
    [InlineData(20, 20, 30, 30, 30, 30)]
    [InlineData(-50, -50, 20, 20, 1, 1)]
    public void ACaptureIsOnlyWhatIsOnTheScreen(int x, int y, int width, int height, int expectedWidth, int expectedHeight)
    {
        using var screen = new Bitmap(200, 200);
        using var cut = ScreenCapture.CropRegion(screen, new Rectangle(x, y, width, height));
        Assert.Equal(new Size(expectedWidth, expectedHeight), cut.Size);
    }

    [Fact]
    public void OddSizesAreCutInsteadOfGettingABlackLine()
    {
        string arguments = VideoRecorder.BuildVideoCodecArguments(VideoRecorder.Format.MP4, 60, 2560, 1439, 2560, 1439, false);
        Assert.DoesNotContain("pad=", arguments);
        Assert.Contains("crop=floor(iw/2)*2:floor(ih/2)*2", arguments);
    }

    [Fact]
    public void TheSizeOfARecordingHasALimit()
    {
        Assert.Contains("-maxrate 35389440 -bufsize 70778880", VideoRecorder.BuildVideoCodecArguments(VideoRecorder.Format.MP4, 60, 2560, 1440, 2560, 1440, false));
        Assert.Equal(" -maxrate 8000000 -bufsize 16000000", VideoRecorder.LimitRate(320, 200, 30));
        Assert.Equal("", VideoRecorder.LimitRate(0, 0, 30));
        Assert.DoesNotContain("maxrate", RecordingExporter.WithoutQuality(VideoRecorder.GetRepairVideoCodecArguments(VideoRecorder.Format.MP4, 60, Screen.Size)));
    }

    [Theory]
    [InlineData(1000, 600, 1000, 562)]
    [InlineData(5000, 3000, 1920, 1080)]
    [InlineData(300, 2000, 300, 168)]
    public void PicturesAreAsLargeAsTheyAreShown(double width, double height, int expectedWidth, int expectedHeight) =>
        Assert.Equal(new Size(expectedWidth, expectedHeight), RecordingPlayer.FitInto(Screen.Size, width, height));

    [Fact]
    public async Task EveryPictureIsPlayedInTime()
    {
        if (VideoRecorder.FindFfmpeg() is not { } ffmpeg)
            return;
        string folder = Directory.CreateTempSubdirectory("oddsnap_player_").FullName, film = Path.Combine(folder, "film.mp4");
        try
        {
            using (var make = Process.Start(new ProcessStartInfo(ffmpeg, $"-v error -f lavfi -i testsrc2=size=640x360:rate=30:duration=3 -c:v libx264 -preset ultrafast -pix_fmt yuv420p \"{film}\"") { UseShellExecute = false, CreateNoWindow = true })!)
                make.WaitForExit();

            var size = new Size(320, 180);
            using var player = new RecordingPlayer(film, 30);
            var pictures = new HashSet<string>();
            var times = new List<TimeSpan>();
            player.Play(TimeSpan.FromSeconds(1), 1, size);
            // Without a clock: one picture after the other, however busy the PC is.
            var patience = Stopwatch.StartNew();
            for (int number = 0; number < 60 && patience.Elapsed.TotalSeconds < 60;)
            {
                if (player.Take(TimeSpan.FromSeconds(1 + number / 30d + 0.001)) is not { } frame)
                {
                    await Task.Delay(2, TestContext.Current.CancellationToken);
                    continue;
                }

                pictures.Add(Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(frame.Pixels)));
                times.Add(frame.Time);
                player.Return(frame);
                number++;
            }

            Assert.Equal(60, pictures.Count);
            Assert.Equal(1, times[0].TotalSeconds, 3);
            Assert.Equal(1 + 59 / 30d, times[^1].TotalSeconds, 2);

            var one = await RecordingPlayer.ReadOneAsync(film, TimeSpan.FromSeconds(2), size, 30, CancellationToken.None);
            Assert.Equal(320 * 180 * 4, one!.Pixels.Length);
            player.Stop();
            Assert.Null(player.Take(TimeSpan.MaxValue));
        }
        finally
        {
            for (int again = 0; again < 20; again++)
            {
                try { Directory.Delete(folder, recursive: true); break; }
                catch (IOException) { await Task.Delay(100, CancellationToken.None); }
            }
        }
    }
}
