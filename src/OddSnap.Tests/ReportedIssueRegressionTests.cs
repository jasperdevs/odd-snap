using System.Drawing;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using OddSnap.Capture;
using OddSnap.Models;
using OddSnap.Services;
using OddSnap.UI;
using Vortice.DXGI;
using Xunit;

namespace OddSnap.Tests;

public sealed class ReportedIssueRegressionTests : IDisposable
{
    private readonly string _tempDirectory = Path.Combine(
        Path.GetTempPath(),
        "OddSnapReportedIssueTests_" + Guid.NewGuid().ToString("N"));

    public ReportedIssueRegressionTests() => Directory.CreateDirectory(_tempDirectory);

    [Fact]
    public void Issue111_ScrollingDragStopsAtSelectedMonitorEdges()
    {
        var client = new Rectangle(0, 0, 1920, 1080);
        Assert.Equal(new Rectangle(0, 120, 700, 960),
            ScrollingCaptureForm.SelectionWithin(new Point(700, 120), new Point(-250, 1240), client));
        Assert.Equal(new Rectangle(500, 0, 1420, 700),
            ScrollingCaptureForm.SelectionWithin(new Point(500, 700), new Point(2500, -200), client));
    }

    [Theory]
    [InlineData(AfterCaptureAction.CopyToClipboard, true, false)]
    [InlineData(AfterCaptureAction.PreviewAndCopy, true, true)]
    [InlineData(AfterCaptureAction.PreviewOnly, false, true)]
    [InlineData(AfterCaptureAction.Neither, false, false)]
    public void Issue110_CopyAndPreviewAreIndependent(AfterCaptureAction action, bool copy, bool preview)
    {
        Assert.Equal(copy, App.ShouldCopyAfterCapture(action));
        Assert.Equal(preview, App.ShouldPreviewAfterCapture(action, "capture.png", copy));
        Assert.Equal(preview || !copy, App.ShouldPreviewAfterCapture(action, null, copy));
        Assert.True(App.ShouldPreviewAfterCapture(action, null, false));
    }

    [Fact]
    public void Issue109_PenPreservesTapsAndTightCorners()
    {
        using var bitmap = new Bitmap(40, 40);
        using (var graphics = Graphics.FromImage(bitmap))
        {
            SketchRenderer.DrawFreehandStroke(graphics, [new Point(5, 5)], Color.Red, 4, preservePoints: true);
            SketchRenderer.DrawFreehandStroke(graphics, [new(10, 30), new(15, 10), new(20, 30)], Color.Red, 2, preservePoints: true);
        }
        Assert.True(bitmap.GetPixel(5, 5).A > 0);
        Assert.True(bitmap.GetPixel(15, 10).A > 0);
        Assert.Equal(0, bitmap.GetPixel(15, 25).A);
    }

    [Fact]
    public void Issue56_RetentionDeletesOnlyExpiredTrackedFiles()
    {
        var trackedExpired = CreateFile("tracked-expired.png");
        var trackedRecent = CreateFile("tracked-recent.png");
        var unrelatedNested = CreateFile(Path.Combine("unrelated", "keep.png"));
        var cutoff = DateTime.Now.AddDays(-1);
        var entries = new List<HistoryEntry>
        {
            CreateEntry(trackedExpired, cutoff.AddMinutes(-1)),
            CreateEntry(trackedRecent, cutoff.AddMinutes(1))
        };

        var removed = HistoryService.PruneExpiredEntries(
            entries,
            cutoff,
            entry => File.Delete(entry.FilePath));

        Assert.Equal(1, removed);
        Assert.False(File.Exists(trackedExpired));
        Assert.True(File.Exists(trackedRecent));
        Assert.True(File.Exists(unrelatedNested));
        Assert.Equal(trackedRecent, Assert.Single(entries).FilePath);
    }

    [Theory]
    [InlineData(false, false, false)]
    [InlineData(true, false, true)]
    [InlineData(false, true, true)]
    [InlineData(true, true, true)]
    public void Issue62_AdvancedColorOrCompatibilityModeSelectsGdiCapture(
        bool compatibilityMode,
        bool advancedColor,
        bool expected)
    {
        Assert.Equal(expected, ScreenCapture.RequiresGdiCapture(compatibilityMode, advancedColor));
    }

    [Fact]
    public void Issue64_CompositionFailureIsContainedAndCleanedUp()
    {
        var cleanupCalled = false;
        var reportCalled = false;

        var shown = ToastWindow.TryShowWithCompositionFallback(
            () => throw new COMException(
                "Desktop composition is disabled.",
                unchecked((int)0x80263001)),
            () => cleanupCalled = true,
            _ => reportCalled = true);

        Assert.False(shown);
        Assert.True(cleanupCalled);
        Assert.True(reportCalled);
    }

    [Fact]
    public void Issue64_NonCompositionProgrammingFailureStillPropagates()
    {
        Assert.Throws<InvalidOperationException>(() =>
            ToastWindow.TryShowWithCompositionFallback(
                () => throw new InvalidOperationException("Unexpected failure."),
                () => { }));
    }

    [Theory]
    [InlineData(TrayIconAction.AreaCapture)]
    [InlineData(TrayIconAction.History)]
    [InlineData(TrayIconAction.Record)]
    [InlineData(TrayIconAction.Menu)]
    [InlineData(TrayIconAction.None)]
    public void Issue43_TrayLeftClickUsesConfiguredAction(TrayIconAction action)
    {
        var settings = new AppSettings { TrayLeftClickAction = action };

        Assert.Equal(action, TrayIcon.GetLeftClickAction(settings));
    }

    [Fact]
    public void Issue43_InvalidTrayLeftClickActionFallsBackToAreaCapture()
    {
        var settings = new AppSettings { TrayLeftClickAction = (TrayIconAction)99 };

        Assert.Equal(TrayIconAction.AreaCapture, TrayIcon.GetLeftClickAction(settings));
    }

    [Fact]
    public void Issue60_ClickSelectsDetectedWindowForRecording()
    {
        var detectedWindow = new Rectangle(25, 40, 800, 600);

        var selection = RecordingForm.ResolveRecordingSelection(
            hasDragged: false,
            draggedSelection: Rectangle.Empty,
            detectedWindow);

        Assert.Equal(detectedWindow, selection);
    }

    [Fact]
    public void Issue60_DragSelectionTakesPriorityOverDetectedWindow()
    {
        var draggedSelection = new Rectangle(100, 120, 640, 360);

        var selection = RecordingForm.ResolveRecordingSelection(
            hasDragged: true,
            draggedSelection,
            detectedWindow: new Rectangle(0, 0, 1920, 1080));

        Assert.Equal(draggedSelection, selection);
    }

    [Theory]
    [InlineData(Keys.Escape, ScrollingCaptureMode.Automatic, "Cancel")]
    [InlineData(Keys.Escape, ScrollingCaptureMode.Manual, "Cancel")]
    [InlineData(Keys.Enter, ScrollingCaptureMode.Automatic, "Finish")]
    [InlineData(Keys.Enter, ScrollingCaptureMode.Manual, "Finish")]
    [InlineData(Keys.Space, ScrollingCaptureMode.Manual, "CaptureFrame")]
    [InlineData(Keys.Space, ScrollingCaptureMode.Automatic, "None")]
    [InlineData(Keys.Down, ScrollingCaptureMode.Automatic, "Scroll")]
    [InlineData(Keys.Down, ScrollingCaptureMode.Manual, "Scroll")]
    [InlineData(Keys.Up, ScrollingCaptureMode.Automatic, "Scroll")]
    [InlineData(Keys.Left, ScrollingCaptureMode.Automatic, "Scroll")]
    [InlineData(Keys.Right, ScrollingCaptureMode.Automatic, "Scroll")]
    public void Issue65_ScrollingCaptureCommandsAreUnambiguous(
        Keys key,
        ScrollingCaptureMode mode,
        string expected)
    {
        Assert.Equal(expected, ScrollingCaptureForm.ResolveCaptureCommand(key, mode).ToString());
    }

    [Theory]
    [InlineData(ScrollingCaptureMode.Automatic, 0, "Hold \u2191\u2193\u2190\u2192 to scroll, or scroll slowly")]
    [InlineData(ScrollingCaptureMode.Manual, 0, "Scroll, then capture a frame")]
    [InlineData(ScrollingCaptureMode.Automatic, 1, "Hold \u2191\u2193\u2190\u2192 to scroll, or scroll slowly")]
    [InlineData(ScrollingCaptureMode.Manual, 3, "3 frames")]
    public void Issue65_ScrollingCaptureStatusExplainsWhatToDo(
        ScrollingCaptureMode mode,
        int frameCount,
        string expected)
    {
        // How to finish is a labeled Finish button, with Enter in its tooltip.
        Assert.Equal(expected, ScrollingCaptureForm.FormatCaptureStatus(mode, frameCount));
    }

    [Fact]
    public void Issue68_LocalTranslationRuntimeIncludesTorchForModelConversion()
    {
        Assert.Contains(
            OpenSourceTranslationRuntimeService.RequiredRuntimePackages,
            package => package.StartsWith("torch==", StringComparison.Ordinal));
    }

    private string CreateFile(string relativePath)
    {
        var path = Path.Combine(_tempDirectory, relativePath);
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        File.WriteAllText(path, "test");
        return path;
    }

    private static HistoryEntry CreateEntry(string filePath, DateTime capturedAt) =>
        new()
        {
            FileName = Path.GetFileName(filePath),
            FilePath = filePath,
            CapturedAt = capturedAt,
            Kind = HistoryKind.Image
        };

    public void Dispose()
    {
        try
        {
            Directory.Delete(_tempDirectory, recursive: true);
        }
        catch
        {
            // Test cleanup must not mask assertion failures.
        }
    }
}
