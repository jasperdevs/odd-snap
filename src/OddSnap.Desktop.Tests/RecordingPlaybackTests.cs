using System.Diagnostics;
using System.Windows.Controls;
using System.Windows.Media.Imaging;
using Avalonia.Headless;
using Avalonia.Input;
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

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void TheTimelineCanBeDraggedWithTheMouse(bool mac) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac, dark: true);
        using var settings = AppThread.NewSettings(out var folder);
        string film = Path.Combine(folder, "picture.png");
        using (var picture = new System.Drawing.Bitmap(640, 360))
        {
            using var graphics = System.Drawing.Graphics.FromImage(picture);
            graphics.Clear(System.Drawing.Color.SteelBlue);
            picture.Save(film);
        }

        var window = new RecordingEditorWindow(film, new RecordingInfo(TimeSpan.FromSeconds(12), new System.Drawing.Size(640, 360), 30, HasSound: false), settings.Settings);
        try
        {
            window.Show();
            AppThread.Settle();
            var bar = AppThread.Inside<TimelineBar>(window).Single();
            Assert.True(bar.RenderSize.Width > 200, $"The timeline is {bar.RenderSize.Width} wide.");

            // The strip starts behind the 14 wide handle and runs to 14 before its end.
            double At(double fraction) => 14 + fraction * (bar.RenderSize.Width - 28);
            void Drag(double from, double to)
            {
                var (top, at) = AppThread.Place(bar, new System.Windows.Point(At(from), 20));
                var (_, there) = AppThread.Place(bar, new System.Windows.Point(At(to), 20));
                top.MouseMove(at);
                top.MouseDown(at, MouseButton.Left);
                top.MouseMove(there, RawInputModifiers.LeftMouseButton);
                top.MouseUp(there, MouseButton.Left);
                AppThread.Settle();
            }

            Drag(0.5, 0.75);
            Assert.InRange(bar.Position.TotalSeconds, 8.8, 9.2);

            Drag(0, 0.25);
            Assert.InRange(bar.Timeline.Start.TotalSeconds, 2.8, 3.2);
            Assert.InRange(bar.Position.TotalSeconds, 2.8, 3.2);

            Drag(1, 0.75);
            Assert.InRange(bar.Timeline.End.TotalSeconds, 8.8, 9.2);
            Assert.InRange(bar.Position.TotalSeconds, 8.8, 9.2);

            // The grip still trims when the current position sits on the handle, and the position follows the trim, as on Windows.
            void ResetAtStart()
            {
                bar.Timeline = RecordingTimeline.Whole(TimeSpan.FromSeconds(12)).WithStart(TimeSpan.FromSeconds(6)).WithEnd(TimeSpan.FromSeconds(10));
                bar.MoveTo(TimeSpan.FromSeconds(6));
            }

            ResetAtStart();
            Drag(0.5 - 7 / (bar.RenderSize.Width - 28), 0.25);
            Assert.InRange(bar.Timeline.Start.TotalSeconds, 2.8, 3.4);
            Assert.InRange(bar.Position.TotalSeconds, 2.8, 3.4);
            Assert.InRange(bar.Timeline.End.TotalSeconds, 9.8, 10.2);
        }
        finally
        {
            window.Close();
            AppThread.Settle();
        }
    });
}
