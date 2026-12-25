using System.Diagnostics;
using System.Windows.Controls;
using System.Windows.Media.Imaging;
using OddSnap.Capture;
using OddSnap.Services;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Desktop.Tests;

/// <summary>A recording that is played in the window it is edited in.</summary>
public class RecordingPlaybackTests
{
    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void TheEditorPlaysTheRecordingItself(bool mac) => AppThread.Run(() =>
    {
        if (VideoRecorder.FindFfmpeg() is not { } ffmpeg)
            return;
        AppThread.UseLook(mac, dark: true);
        using var settings = AppThread.NewSettings(out var folder);
        string film = Path.Combine(folder, "film.mp4");
        using (var make = Process.Start(new ProcessStartInfo(ffmpeg, $"-v error -f lavfi -i testsrc2=size=640x480:rate=30:duration=6 -c:v libx264 -preset ultrafast -pix_fmt yuv420p \"{film}\"") { UseShellExecute = false, CreateNoWindow = true })!)
            make.WaitForExit();

        var window = new RecordingEditorWindow(film, RecordingExporter.Read(film)!, settings.Settings);
        try
        {
            window.Show();
            AppThread.Settle();
            var bar = AppThread.Inside<TimelineBar>(window).Single();
            window.GoTo(TimeSpan.FromSeconds(1));
            window.TogglePlaying();
            var patience = Stopwatch.StartNew();
            while (bar.Position < TimeSpan.FromSeconds(2.5) && patience.Elapsed.TotalSeconds < 40)
                AppThread.Wait(50);
            window.TogglePlaying();
            Assert.InRange(bar.Position.TotalSeconds, 2.5, 6);

            var picture = AppThread.Inside<Image>(window).Single(image => image.Source is WriteableBitmap);
            Assert.InRange(picture.ActualWidth / picture.ActualHeight, 1.32, 1.35); // no bars at the sides
            var stopped = bar.Position;
            AppThread.Wait(300);
            Assert.Equal(stopped, bar.Position);
            AppThread.Save(window, $"RecordingPlayed-{(mac ? "mac" : "linux")}");
        }
        finally
        {
            window.Close();
            AppThread.Settle();
        }
    });
}
