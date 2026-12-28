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

    /// <summary>Long enough that its small pictures and its sound are still being read when it is saved.</summary>
    private static void Edit(int seconds, Action<RecordingEditorWindow, TimelineBar, string> test) => AppThread.Run(() =>
    {
        if (VideoRecorder.FindFfmpeg() is not { } ffmpeg)
            return;
        AppThread.UseLook(mac: false, dark: true);
        using var settings = AppThread.NewSettings(out var folder);
        string film = Path.Combine(folder, "film.mp4");
        using (var make = Process.Start(new ProcessStartInfo(ffmpeg, $"-v error -f lavfi -i testsrc2=size=1280x720:rate=30:duration={seconds} -f lavfi -i sine=duration={seconds} -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac \"{film}\"") { UseShellExecute = false, CreateNoWindow = true })!)
            make.WaitForExit();

        var window = new RecordingEditorWindow(film, RecordingExporter.Read(film)!, settings.Settings);
        try
        {
            window.Show();
            AppThread.Settle();
            test(window, AppThread.Inside<TimelineBar>(window).Single(), film);
        }
        finally
        {
            window.Close();
            AppThread.Settle();
        }
    });

    private static void WaitUntil(Func<bool> done)
    {
        var patience = Stopwatch.StartNew();
        while (!done() && patience.Elapsed.TotalSeconds < 40)
            AppThread.Wait(50);
        Assert.True(done());
    }

    [Fact]
    public void ARecordingCanBeSavedAsSoonAsItIsOpen_AndLeavesNoFilesBehind() => Edit(40, (window, bar, film) =>
    {
        long before = new FileInfo(film).Length;
        bool closed = false;
        window.Closed += (_, _) => closed = true;
        window.Change(bar.Timeline.WithEnd(TimeSpan.FromSeconds(10)));
        Assert.True(Directory.Exists(window.Folder));
        _ = window.SaveAsync(copy: false);
        WaitUntil(() => closed);

        Assert.True(window.Saved);
        Assert.InRange(new FileInfo(film).Length, 1, before / 2);
        Assert.True(RecordingEditorWindow.CleanedUp.Wait(TimeSpan.FromSeconds(20)));
        Assert.False(Directory.Exists(window.Folder));
    });

    /// <summary>Saving a copy that failed asks for the sound again, while it may still be read.</summary>
    [Fact]
    public void TheSoundIsReadOnce_AndAgainOnlyAfterItWasStopped() => Edit(20, (window, _, film) =>
    {
        string folder = Directory.CreateDirectory(Path.Combine(Path.GetDirectoryName(film)!, "sound")).FullName;
        using var sound = new RecordingSound(film, folder, hasSound: true);
        sound.Prepare(new CancellationToken(canceled: true));
        var stopped = sound.Making;
        Assert.True(stopped.Wait(TimeSpan.FromSeconds(20)));

        sound.Prepare(CancellationToken.None);
        var reading = sound.Making;
        Assert.NotSame(stopped, reading);
        sound.Prepare(CancellationToken.None);
        var asked = sound.Making;
        Assert.True(Task.WaitAll([reading, asked], TimeSpan.FromSeconds(20)));
        Assert.Same(reading, asked);
    });

    [Fact]
    public void ClosingRightAfterTheRecordingWasReplaced_StillSaysSo() => Edit(4, (window, bar, film) =>
    {
        long before = new FileInfo(film).Length;
        bool closed = false;
        window.Closed += (_, _) => closed = true;
        window.Change(bar.Timeline.WithEnd(TimeSpan.FromSeconds(1)));
        WaitUntil(() => window.HasReadRecording); // so that nothing of saving waits for this thread
        var saving = window.SaveAsync(copy: false);

        // The window does not hear about it before it is closed.
        Assert.True(SpinWait.SpinUntil(() => new FileInfo(film) is { Exists: true } file && file.Length < before, TimeSpan.FromSeconds(30)));
        window.Close();
        WaitUntil(() => closed && saving.IsCompleted);
        Assert.True(window.Saved);
    });

    [Fact]
    public void ClosingWhileSaving_KeepsTheRecording() => Edit(20, (window, bar, film) =>
    {
        var before = File.ReadAllBytes(film);
        bool closed = false;
        window.Closed += (_, _) => closed = true;
        window.Change(bar.Timeline.WithStart(TimeSpan.FromSeconds(1))); // has to be encoded again
        _ = window.SaveAsync(copy: false);
        window.Close();
        WaitUntil(() => closed);
        Assert.False(window.Saved);
        Assert.Equal(before, File.ReadAllBytes(film));
    });

    [Fact]
    public void AltGrTypesALetterAndSavesNothing() => Edit(2, (window, bar, film) =>
    {
        window.Change(bar.Timeline.WithEnd(TimeSpan.FromSeconds(1)));
        long before = new FileInfo(film).Length;
        bool closed = false;
        window.Closed += (_, _) => closed = true;
        AppThread.Press(window, PhysicalKey.S, RawInputModifiers.Control | RawInputModifiers.Alt);
        AppThread.Wait(1500);
        Assert.False(closed);
        Assert.Equal(before, new FileInfo(film).Length);

        AppThread.Press(window, PhysicalKey.S, AppThread.CommandKey);
        WaitUntil(() => closed);
        Assert.True(window.Saved);
    });

    [Fact]
    public void ADragIsOneStepToUndo_AlsoWithAPauseInIt() => Edit(2, (window, bar, _) =>
    {
        void Drag(double from, double[] over)
        {
            (Avalonia.Controls.TopLevel Top, Avalonia.Point At) Place(double fraction) => AppThread.Place(bar, new System.Windows.Point(14 + fraction * (bar.RenderSize.Width - 28), 20));
            var (top, at) = Place(from);
            top.MouseMove(at);
            top.MouseDown(at, MouseButton.Left);
            foreach (double fraction in over)
            {
                top.MouseMove(Place(fraction).At, RawInputModifiers.LeftMouseButton);
                AppThread.Wait(1100);
            }

            top.MouseUp(Place(over[^1]).At, MouseButton.Left);
            AppThread.Settle();
        }

        Drag(1, [0.9, 0.8]);
        var once = bar.Timeline;
        Drag(0.8, [0.6]);
        Assert.NotEqual(once, bar.Timeline);
        AppThread.Press(window, PhysicalKey.Z, AppThread.CommandKey);
        Assert.Equal(once, bar.Timeline);
        AppThread.Press(window, PhysicalKey.Z, AppThread.CommandKey);
        Assert.True(bar.Timeline.IsWhole);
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
