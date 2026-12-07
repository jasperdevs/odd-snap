using System.Drawing;
using System.IO;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class RecordingEditingTests
{
    private static TimeSpan S(double seconds) => TimeSpan.FromSeconds(seconds);

    private static RecordingTimeline ThreeParts => RecordingTimeline.Whole(S(20)).SplitAt(S(5)).SplitAt(S(15));

    [Fact]
    public void TheEditorOpensAfterRecordingUnlessTurnedOff()
    {
        Assert.True(new OddSnap.Models.AppSettings().OpenEditorAfterRecording);
        Assert.False(System.Text.Json.JsonSerializer.Deserialize<OddSnap.Models.AppSettings>("""{"OpenEditorAfterRecording": false}""")!.OpenEditorAfterRecording);
    }

    [Fact]
    public void SplittingAloneChangesNothing()
    {
        Assert.Equal(3, ThreeParts.Parts.Count);
        Assert.True(ThreeParts.IsWhole);
        Assert.Equal(S(20), ThreeParts.ResultLength);
        Assert.Single(ThreeParts.Kept);
    }

    [Fact]
    public void RemovingTheMiddleMovesTheRestForward()
    {
        var cut = ThreeParts.WithPart(1, removed: true);
        Assert.Equal(S(10), cut.ResultLength);
        Assert.Equal(S(3), cut.ToResult(S(3)));
        Assert.Equal(S(5), cut.ToResult(S(9)));
        Assert.Equal(S(7), cut.ToResult(S(17)));
        Assert.Equal((S(15), 1d), cut.NextKept(S(8)));
        Assert.Null(cut.NextKept(S(20)));
        Assert.False(cut.OnlyEndsCut);
    }

    [Fact]
    public void SpeedAndEndsWorkTogether()
    {
        var edited = ThreeParts.WithPart(1, speed: 4).WithStart(S(1)).WithEnd(S(17));
        Assert.Equal(S(4 + 2.5 + 2), edited.ResultLength);
        Assert.Equal(S(4 + 1.25), edited.ToResult(S(10)));
        Assert.True(RecordingTimeline.Whole(S(20)).WithStart(S(2)).OnlyEndsCut);
    }

    [Fact]
    public void SomethingIsAlwaysLeft()
    {
        var one = ThreeParts.WithPart(0, removed: true).WithPart(2, removed: true);
        Assert.Same(one, one.WithPart(1, removed: true));
        Assert.True(one.WithStart(S(50)).ResultLength >= TimeSpan.Zero && one.WithStart(S(50)).Start < one.End);
    }

    [Fact]
    public void SeamsStayBetweenTheirNeighbors()
    {
        var moved = ThreeParts.MoveSeam(0, S(19));
        Assert.Equal(S(15) - RecordingTimeline.Shortest, moved.Parts[0].To);
        Assert.Equal(moved.Parts[0].To, moved.Parts[1].From);
        Assert.Equal(2, ThreeParts.RemoveSeam(0).Parts.Count);
        Assert.False(ThreeParts.CanSplitAt(S(5.01)));
    }

    [Fact]
    public void CaptionsFollowTheCuts()
    {
        Caption[] captions = [new(S(1), S(3), "one"), new(S(6), S(8), "gone"), new(S(16), S(18), " two "), new(S(18), S(19), "  ")];
        var result = CaptionTrack.ForResult(captions, ThreeParts.WithPart(1, removed: true));
        Assert.Equal([new(S(1), S(3), "one"), new(S(6), S(8), "two")], result);
        Assert.Equal("1\n00:00:01,000 --> 00:00:03,000\none\n\n2\n00:00:06,000 --> 00:00:08,000\ntwo\n\n", CaptionTrack.ToSrt(result));
    }

    [Theory]
    [InlineData("A caption that is far too long to fit on one line of a small video, so it has to wrap", 640, 360)]
    [InlineData("これはとても長い日本語の字幕で、空白がないので、どこでも改行できる必要があります。", 480, 852)]
    [InlineData("Hi", 3840, 2160)]
    public void CaptionsStayInsideTheVideo(string text, int width, int height)
    {
        var layout = CaptionTrack.Arrange(text, new Size(width, height));
        Assert.True(layout.Box.X >= 0 && layout.Box.Right <= width + 0.1f && layout.Box.Y > 0 && layout.Box.Bottom < height);
        Assert.Equal(text.Replace(" ", ""), string.Concat(layout.Lines).Replace(" ", ""));
    }

    [Fact]
    public void CaptionTextCantRunCommands() =>
        Assert.DoesNotContain(@"{\b1}", CaptionTrack.ToAss([new(S(0), S(1), @"{\b1}bold\N")], new Size(640, 360)));

    [Fact]
    public void NotesAreLeftOutAndShortLinesStayUp()
    {
        var tidy = CaptionService.Tidy([new(S(0), S(1), "[Music]"), new(S(1), S(3), " open the settings and choose a"), new(S(3), S(3.4), " shortcut."), new(S(5), S(5.2), " Yes."), new(S(9), S(12), "(laughs) Right, (so) anyway")], S(10));
        Assert.Equal(["open the settings and choose a shortcut.", "Yes.", "(laughs) Right, (so) anyway"], tidy.Select(caption => caption.Text));
        Assert.Equal(S(6), tidy[1].To);
        Assert.Equal(S(10), tidy[2].To);
    }

    [Fact]
    public void EverySentenceStartsANewCaption()
    {
        var tidy = CaptionService.Tidy([new(S(0), S(3), "Welcome to the club. This is what"), new(S(3), S(6), "we planted in June. The tomatoes need"), new(S(6), S(8), "water every morning.")], S(10));
        Assert.Equal(["Welcome to the club.", "This is what we planted in June.", "The tomatoes need water every morning."], tidy.Select(caption => caption.Text));
        Assert.All(tidy.Zip(tidy.Skip(1)), pair => Assert.True(pair.First.To <= pair.Second.From + TimeSpan.FromMilliseconds(1)));
    }

    [Fact]
    public void LongSentencesAreSplitEvenly()
    {
        string sentence = string.Join(' ', Enumerable.Repeat("garden", 18)) + ".";
        var tidy = CaptionService.Tidy([new(S(0), S(9), sentence)], S(10));
        Assert.Equal(2, tidy.Count);
        Assert.InRange(tidy[0].Text.Length - tidy[1].Text.Length, -10, 10);
        Assert.Equal(sentence, string.Join(' ', tidy.Select(caption => caption.Text)));
    }

    [Fact]
    public void ReadsWhatFfmpegSays()
    {
        const string Description = """
              Duration: 00:00:18.47, start: 0.000000, bitrate: 6621 kb/s
              Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(progressive), 1280x720 [SAR 1:1 DAR 16:9], 6557 kb/s, 29.97 fps, 30 tbr
              Stream #0:1[0x2](und): Audio: aac (LC)
            """;
        Assert.Equal(new RecordingInfo(S(18), new Size(1280, 720), 29.97, true), RecordingExporter.Parse(Description, S(18)));
        Assert.Null(RecordingExporter.Parse("Audio only", S(1)));
    }

    [Fact]
    public void AFixedSizeReplacesAFixedQuality() =>
        Assert.Equal("-c:v libvpx-vp9 -deadline good -g 60", RecordingExporter.WithoutQuality("-c:v libvpx-vp9 -deadline realtime -crf 30 -b:v 0 -g 60"));

    [Fact]
    public void PicturesFitIntoTheLimit()
    {
        using var noise = new Bitmap(500, 400);
        var random = new Random(1);
        for (int y = 0; y < noise.Height; y++)
        {
            for (int x = 0; x < noise.Width; x++)
                noise.SetPixel(x, y, Color.FromArgb(random.Next(256), random.Next(256), random.Next(256)));
        }

        Assert.Equal(".png", ImageFitter.Fit(noise, 5_000_000).Extension);
        var (file, extension) = ImageFitter.Fit(noise, 40_000);
        Assert.Equal(".jpg", extension);
        Assert.True(file.Length <= 40_000);
        using var stream = new MemoryStream(file);
        using var small = new Bitmap(stream);
        Assert.True(small.Width > 60);
    }
}
